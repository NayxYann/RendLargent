//! Partage entre ordinateurs, par un dossier que iCloud, OneDrive ou un disque
//! réseau recopie. Aucun serveur, aucun compte.
//!
//! Chaque ordinateur n'écrit qu'**un seul fichier, le sien** : l'état complet de
//! ce qu'il partage, chiffré. Il lit ceux des autres et garde, ligne par ligne,
//! la version la plus récente. Conséquences :
//! - deux ordinateurs n'écrivent jamais dans le même fichier ;
//! - un fichier en retard, manquant ou à moitié copié ne casse rien : il est
//!   ignoré, et relu quand il est complet ;
//! - l'ordre d'arrivée ne compte pas : tout le monde finit au même état.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::Engine;
use crate::journal::{self, TABLES, random_bytes};
use crate::secret::{self, Key};
use crate::store::{SCHEMA, Store};
use crate::{Error, Result, VERSION};

const HOUSEHOLD_FILE: &str = "rendlargent-foyer.json";
const PREFIX: &str = "pc-";
const EXTENSION: &str = "rendlargent-partage";
const MAGIC: &[u8] = b"RLPART1\n";
/// Garde-fou : bien au-delà d'une vie de budget.
const MAX_SIZE: u64 = 200 * 1024 * 1024;

/// Lien de cet ordinateur avec un dossier partagé.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub folder: PathBuf,
    pub household: String,
    key: String,
    /// Gardé pour pouvoir le réafficher.
    pub code: String,
    /// La personne à qui appartient cet ordinateur.
    pub person: u8,
}

/// Ce que l'on sait d'un autre ordinateur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PeerInfo {
    pub device: String,
    pub name: String,
    pub person: u8,
    /// Date de son dernier envoi : « 2026-12-23T21:40 ».
    pub news: String,
}

/// La même ligne modifiée des deux côtés.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    pub id: String,
    pub table: String,
    pub key: String,
    /// La version gardée est celle saisie ici.
    pub mine: bool,
    pub person: u8,
    pub kept: String,
    pub lost: String,
}

/// Identité de cet ordinateur (`appareil.json`). Jamais dans une sauvegarde.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub link: Option<Link>,
    /// Dernière modification reçue de chaque ordinateur.
    pub seen: BTreeMap<String, String>,
    pub peers: Vec<PeerInfo>,
    pub conflicts: Vec<Conflict>,
    /// Dernière modification comprise dans notre dernier envoi, et son heure.
    pub sent_stamp: String,
    pub sent_at: String,
    /// Mois préparés ici, et combien l'étaient au dernier envoi. Leurs lignes
    /// gardent la date de celles qu'elles copient : la date ne suffit pas à voir
    /// qu'elles sont nouvelles.
    pub prepared: u64,
    pub sent_prepared: u64,
    /// Ordre des onglets. Ceux d'une fenêtre détachée y gardent leur place.
    pub tabs: Vec<String>,
    /// Fenêtres détachées : numéro (« 1 » à « 3 ») → onglets, dans leur ordre.
    pub windows: BTreeMap<String, Vec<String>>,
    /// Jusqu'à la 0.0.4, une fenêtre n'avait qu'un onglet.
    #[serde(skip_serializing)]
    detached: Vec<String>,
}

/// Onglets existants, dans leur ordre d'origine.
pub const TABS: [&str; 4] = ["couple", "perso", "ensemble", "epargne"];

impl Default for Device {
    fn default() -> Self {
        Self {
            id: secret::to_hex(&random_bytes::<4>()),
            name: std::env::var("COMPUTERNAME")
                .ok()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| "Ordinateur".into()),
            link: None,
            seen: BTreeMap::new(),
            peers: Vec::new(),
            conflicts: Vec::new(),
            sent_stamp: String::new(),
            sent_at: String::new(),
            prepared: 0,
            sent_prepared: 0,
            tabs: Vec::new(),
            windows: BTreeMap::new(),
            detached: Vec::new(),
        }
    }
}

impl Device {
    /// Remet la disposition au propre : tous les onglets, chacun à un seul
    /// endroit, aucune fenêtre vide.
    pub fn tidy_tabs(&mut self) {
        for (i, page) in std::mem::take(&mut self.detached).into_iter().enumerate() {
            self.windows
                .entry((i + 1).to_string())
                .or_insert_with(|| vec![page]);
        }
        let known = |seen: &mut Vec<String>, t: &str| {
            let new = TABS.contains(&t) && !seen.iter().any(|x| x == t);
            if new {
                seen.push(t.into());
            }
            new
        };
        let mut tabs = Vec::new();
        for t in self.tabs.iter().map(String::as_str).chain(TABS) {
            known(&mut tabs, t);
        }
        self.tabs = tabs;
        let mut seen = Vec::new();
        self.windows.retain(|slot, list| {
            list.retain(|t| ["1", "2", "3"].contains(&slot.as_str()) && known(&mut seen, t));
            !list.is_empty()
        });
        if self.main_tabs().next().is_none() {
            self.windows.clear();
        }
    }

    /// Onglets restés dans la fenêtre principale.
    fn main_tabs(&self) -> impl Iterator<Item = &String> {
        self.tabs
            .iter()
            .filter(|t| !self.windows.values().any(|w| w.contains(t)))
    }

    /// Déplace un onglet vers « main », une fenêtre (« 1 ») ou une nouvelle
    /// (« new »), juste avant `before` ou à la fin. Renvoie la fenêtre d'arrivée.
    /// `enabled` : onglets affichés ; la principale en garde toujours un.
    pub fn move_tab(
        &mut self,
        page: &str,
        to: &str,
        before: Option<&str>,
        enabled: &[&str],
    ) -> Result<String> {
        let old = self.clone();
        self.tidy_tabs();
        let from = self
            .windows
            .iter()
            .find(|(_, w)| w.iter().any(|t| t == page))
            .map(|(slot, w)| (slot.clone(), w.len()));
        // Seul dans sa fenêtre, un onglet n'en ouvre pas une autre.
        if let (Some((slot, 1)), "new") = (&from, to) {
            return Ok(slot.clone());
        }
        for w in self.windows.values_mut() {
            w.retain(|t| t != page);
        }
        let insert = |list: &mut Vec<String>| {
            list.retain(|t| t != page);
            let at = before
                .and_then(|b| list.iter().position(|t| t == b))
                .unwrap_or(list.len());
            list.insert(at, page.into());
        };
        let slot = match to {
            "main" => {
                insert(&mut self.tabs);
                "main".to_string()
            }
            "new" => {
                let free = ["1", "2", "3"]
                    .into_iter()
                    .find(|s| self.windows.get(*s).is_none_or(Vec::is_empty));
                let slot = free.unwrap_or("1").to_string();
                insert(self.windows.entry(slot.clone()).or_default());
                slot
            }
            slot => {
                match self.windows.get_mut(slot) {
                    Some(w) => insert(w),
                    None => {
                        *self = old;
                        return Err(Error::refused("Cette fenêtre n'existe plus."));
                    }
                }
                slot.to_string()
            }
        };
        if !TABS.contains(&page) || !self.main_tabs().any(|t| enabled.contains(&t.as_str())) {
            *self = old;
            return Err(Error::refused(
                "La fenêtre principale garde au moins un onglet.",
            ));
        }
        self.tidy_tabs();
        Ok(slot)
    }

    fn path(dir: &Path) -> PathBuf {
        dir.join("appareil.json")
    }

    pub fn load(dir: &Path) -> Self {
        let read = fs::read_to_string(Self::path(dir)).ok();
        let device: Option<Self> = read.and_then(|t| serde_json::from_str(&t).ok());
        device.unwrap_or_else(|| {
            let d = Self::default();
            if let Err(e) = d.save(dir) {
                log::warn!("appareil.json non enregistré : {e}");
            }
            d
        })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join("appareil.json.part");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, Self::path(dir))?;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Household {
    format: u32,
    household: String,
    salt: String,
    /// Texte connu, chiffré : il dit si un code est le bon.
    check: String,
}

/// Contenu du fichier d'un ordinateur.
#[derive(Serialize, Deserialize)]
struct Snapshot {
    schema: i32,
    version: String,
    device: String,
    name: String,
    person: u8,
    written: String,
    seen: BTreeMap<String, String>,
    /// Table → lignes `[date, contenu]`.
    rows: BTreeMap<String, Vec<(String, String)>>,
}

pub struct Peer(Snapshot);

impl Link {
    fn key(&self) -> Result<Key> {
        secret::from_hex(&self.key)
            .and_then(|k| k.try_into().ok())
            .ok_or_else(|| Error::refused("Le partage est à refaire sur cet ordinateur."))
    }

    fn file(&self, device: &str) -> PathBuf {
        self.folder.join(format!("{PREFIX}{device}.{EXTENSION}"))
    }

    fn context(&self, device: &str) -> String {
        format!("{}/{device}", self.household)
    }
}

/// Un dossier contient-il déjà un partage ?
pub fn exists(folder: &Path) -> bool {
    folder.join(HOUSEHOLD_FILE).is_file()
}

/// Prépare un dossier vide et renvoie le lien, avec un code tout neuf.
pub fn create(folder: &Path, person: u8) -> Result<Link> {
    if !folder.is_dir() {
        return Err(Error::refused("Ce dossier est introuvable."));
    }
    if exists(folder) {
        return Err(Error::refused(
            "Ce dossier contient déjà un budget partagé. Choisissez « Rejoindre », ou un autre dossier.",
        ));
    }
    let code = secret::new_code();
    let salt = random_bytes::<16>();
    let key = secret::derive(&secret::clean_code(&code), &salt)?;
    let household = secret::to_hex(&random_bytes::<8>());
    let file = Household {
        format: 1,
        check: secret::to_hex(&secret::seal(&key, &household, b"rendlargent")?),
        household: household.clone(),
        salt: secret::to_hex(&salt),
    };
    write_file(
        &folder.join(HOUSEHOLD_FILE),
        &serde_json::to_vec_pretty(&file)?,
    )?;
    Ok(Link {
        folder: folder.into(),
        household,
        key: secret::to_hex(&key),
        code,
        person,
    })
}

/// Ouvre un partage existant avec son code.
pub fn open(folder: &Path, code: &str, person: u8) -> Result<Link> {
    let missing = || {
        Error::refused(
            "Ce dossier ne contient pas de budget partagé, ou il n'est pas encore téléchargé. Attendez quelques minutes, puis réessayez.",
        )
    };
    let text = fs::read(folder.join(HOUSEHOLD_FILE)).map_err(|_| missing())?;
    let h: Household = serde_json::from_slice(&text).map_err(|_| missing())?;
    if h.format != 1 {
        return Err(Error::refused(
            "Ce partage vient d'une version plus récente. Mettez RendLargent à jour.",
        ));
    }
    let clean = secret::clean_code(code);
    let salt = secret::from_hex(&h.salt).ok_or_else(missing)?;
    let check = secret::from_hex(&h.check).ok_or_else(missing)?;
    let wrong = || Error::field("code", "Ce n'est pas le code de ce partage.");
    if clean.len() != 16 {
        return Err(Error::field(
            "code",
            "Le code comporte 16 lettres et chiffres.",
        ));
    }
    let key = secret::derive(&clean, &salt)?;
    if secret::open(&key, &h.household, &check).as_deref() != Some(b"rendlargent") {
        return Err(wrong());
    }
    let groups: Vec<&str> = [0, 4, 8, 12].iter().map(|i| &clean[*i..i + 4]).collect();
    Ok(Link {
        folder: folder.into(),
        household: h.household,
        key: secret::to_hex(&key),
        code: groups.join("-"),
        person,
    })
}

/// Écrit à côté puis renomme : l'autre ordinateur ne voit jamais un fichier à
/// moitié écrit par nous.
fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    if fs::rename(&tmp, path).is_err() {
        // Certains dossiers synchronisés refusent le remplacement.
        fs::write(path, bytes)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

/// Vide le dossier de tout ce que RendLargent y a mis, et de rien d'autre.
pub fn wipe_folder(link: &Link) -> Result<()> {
    for entry in fs::read_dir(&link.folder)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == HOUSEHOLD_FILE
            || (name.starts_with(PREFIX) && name.ends_with(&format!(".{EXTENSION}")))
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

pub fn remove_own_file(link: &Link, device: &str) {
    let _ = fs::remove_file(link.file(device));
}

// --- Lecture des autres ordinateurs -----------------------------------------

/// Notre fichier, prêt à être écrit.
struct Parcel {
    path: PathBuf,
    bytes: Vec<u8>,
    /// Dernière modification qu'il contient.
    stamp: String,
    prepared: u64,
    at: String,
}

type Marks = HashMap<PathBuf, (Option<SystemTime>, u64)>;

/// Ce qu'il faut pour lire le dossier sans bloquer l'application.
pub struct Plan {
    link: Link,
    device: String,
    known: Marks,
}

pub struct Fetched {
    pub peers: Vec<Peer>,
    marks: Marks,
    /// Ordinateurs dont le fichier est présent.
    present: Vec<String>,
    /// Remarque à afficher (fichier illisible, version plus récente).
    pub warning: String,
}

/// Lit les fichiers qui ont changé. Peut être long si iCloud doit les
/// télécharger : toujours appelée sans tenir le moteur.
pub fn fetch(plan: &Plan) -> Result<Fetched> {
    let link = &plan.link;
    let gone = || Error::refused("Le dossier partagé est introuvable ou n'est pas synchronisé.");
    let text = fs::read(link.folder.join(HOUSEHOLD_FILE)).map_err(|_| gone())?;
    let h: Household = serde_json::from_slice(&text).map_err(|_| gone())?;
    if h.household != link.household {
        return Err(Error::refused(
            "Ce dossier contient maintenant un autre partage. Arrêtez le partage, puis rejoignez-le.",
        ));
    }
    let key = link.key()?;
    let mut out = Fetched {
        peers: Vec::new(),
        marks: plan.known.clone(),
        present: Vec::new(),
        warning: String::new(),
    };
    for entry in fs::read_dir(&link.folder)?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(device) = name
            .strip_prefix(PREFIX)
            .and_then(|n| n.strip_suffix(&format!(".{EXTENSION}")))
        else {
            continue;
        };
        if device == plan.device || device.len() != 8 {
            continue;
        }
        out.present.push(device.into());
        let Ok(meta) = entry.metadata() else { continue };
        let mark = (meta.modified().ok(), meta.len());
        if out.marks.get(&path) == Some(&mark) || meta.len() > MAX_SIZE {
            continue;
        }
        match read_peer(&path, &key, &link.context(device)) {
            Ok(p) if p.schema > SCHEMA => {
                out.warning = format!(
                    "{} utilise une version plus récente de RendLargent. Mettez cet ordinateur à jour pour recevoir ses saisies.",
                    p.name
                );
            }
            Ok(p) if p.device == device => {
                out.marks.insert(path, mark);
                out.peers.push(Peer(p));
            }
            // Pas encore complet : on y revient au prochain passage.
            _ => {
                out.warning =
                    "Des saisies de l'autre ordinateur sont en cours d'arrivée.".to_string();
            }
        }
    }
    Ok(out)
}

fn read_peer(path: &Path, key: &Key, context: &str) -> Result<Snapshot> {
    let bytes = fs::read(path)?;
    let broken = || Error::refused("Fichier de partage incomplet.");
    let sealed = bytes.strip_prefix(MAGIC).ok_or_else(broken)?;
    let packed = secret::open(key, context, sealed).ok_or_else(broken)?;
    let mut json = Vec::new();
    flate2::read::DeflateDecoder::new(packed.as_slice())
        .take(MAX_SIZE)
        .read_to_end(&mut json)?;
    Ok(serde_json::from_slice(&json)?)
}

fn peers_of(link: &Link) -> Result<Vec<Peer>> {
    let f = fetch(&Plan {
        link: link.clone(),
        device: String::new(),
        known: Marks::new(),
    })?;
    if f.peers.is_empty() {
        return Err(Error::refused(if f.warning.is_empty() {
            "Rien à recevoir pour l'instant : le premier ordinateur n'a pas encore envoyé son budget, ou le dossier n'est pas téléchargé.".into()
        } else {
            f.warning
        }));
    }
    Ok(f.peers)
}

/// La ligne la plus récente de chaque personne, tous ordinateurs confondus.
fn latest_people(link: &Link) -> Result<Vec<Value>> {
    let mut best: BTreeMap<i64, (String, Value)> = BTreeMap::new();
    for p in peers_of(link)? {
        for (stamp, json) in p.0.rows.get("people").into_iter().flatten() {
            let row: Value = serde_json::from_str(json)?;
            let id = row["id"].as_i64().unwrap_or(0);
            if best.get(&id).is_none_or(|b| b.0 < *stamp) {
                best.insert(id, (stamp.clone(), row));
            }
        }
    }
    Ok(best.into_values().map(|b| b.1).collect())
}

/// Ce que voit l'ordinateur qui veut rejoindre : prénoms et couleurs.
pub fn look(link: &Link) -> Result<Vec<Value>> {
    let people = latest_people(link)?;
    Ok(people
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p["id"], "name": p["name"], "color": p["color"],
                "protected": p["code"] != "", "private": p["private"] == 1,
            })
        })
        .collect())
}

pub fn password_of(link: &Link, person: u8) -> Result<String> {
    let people = latest_people(link)?;
    let p = people.iter().find(|p| p["id"] == i64::from(person));
    Ok(p.and_then(|p| p["code"].as_str()).unwrap_or("").into())
}

// --- Écriture de notre fichier ------------------------------------------------

/// Lignes privées d'une personne : elles ne quittent pas son ordinateur.
struct Privacy {
    people: Vec<i64>,
    goals: Vec<i64>,
}

impl Privacy {
    fn read(conn: &Connection, except: Option<u8>) -> Result<Self> {
        let list = |sql: &str| -> Result<Vec<i64>> {
            let mut st = conn.prepare(sql)?;
            let rows = st.query_map([except.unwrap_or(0)], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        Ok(Self {
            people: list("SELECT id FROM people WHERE private = 1 AND id <> ?1")?,
            goals: list(
                "SELECT id FROM goals WHERE owner IN
                 (SELECT id FROM people WHERE private = 1 AND id <> ?1)",
            )?,
        })
    }

    fn covers(&self, table: &str, row: &Value) -> bool {
        let person = |f: &str| row[f].as_i64().is_some_and(|p| self.people.contains(&p));
        match table {
            "ops" => {
                matches!(row["kind"].as_str(), Some("personnelle" | "revenu_perso"))
                    && person("person")
            }
            "goals" => person("owner"),
            "savings" => row["goal_id"]
                .as_i64()
                .is_some_and(|g| self.goals.contains(&g)),
            _ => false,
        }
    }
}

/// Une ligne partageable a-t-elle été modifiée ici depuis cette date ?
fn unsent(conn: &Connection, device: &str, since: &str) -> Result<bool> {
    let privacy = Privacy::read(conn, None)?;
    for t in TABLES {
        let mut st = conn.prepare_cached(&format!(
            "SELECT {} FROM {} WHERE stamp > ?1 AND substr(stamp, -8) = ?2",
            t.json_sql(""),
            t.name
        ))?;
        let mut rows = st.query([since, device])?;
        while let Some(r) = rows.next()? {
            let row: Value = serde_json::from_str(&r.get::<_, String>(0)?)?;
            if !privacy.covers(t.name, &row) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Toutes les lignes d'une table : clé → (contenu, date).
fn rows_of(conn: &Connection, t: &journal::Table) -> Result<HashMap<String, (String, String)>> {
    let mut st = conn.prepare(&format!(
        "SELECT '' || {}, {}, stamp FROM {}",
        t.key_sql(""),
        t.json_sql(""),
        t.name
    ))?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn snapshot(store: &Store, device: &Device, link: &Link, written: &str) -> Result<Snapshot> {
    let privacy = Privacy::read(&store.conn, None)?;
    let mut rows = BTreeMap::new();
    for t in TABLES {
        let mut list = Vec::new();
        for (_, (json, stamp)) in rows_of(&store.conn, t)? {
            let row: Value = serde_json::from_str(&json)?;
            if !privacy.covers(t.name, &row) {
                list.push((stamp, json));
            }
        }
        list.sort_unstable();
        rows.insert(t.name.to_string(), list);
    }
    Ok(Snapshot {
        schema: SCHEMA,
        version: VERSION.into(),
        device: device.id.clone(),
        name: device.name.clone(),
        person: link.person,
        written: written.into(),
        seen: device.seen.clone(),
        rows,
    })
}

fn pack(link: &Link, s: &Snapshot) -> Result<Vec<u8>> {
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&serde_json::to_vec(s)?)?;
    let sealed = secret::seal(&link.key()?, &link.context(&s.device), &z.finish()?)?;
    Ok([MAGIC, &sealed].concat())
}

// --- Fusion -------------------------------------------------------------------

struct Merged {
    /// Quelque chose a changé ici.
    changed: bool,
    /// Une ligne reçue a été corrigée : l'autre ordinateur doit l'apprendre.
    corrected: bool,
}

/// Fusionne ce qu'un autre ordinateur connaît.
fn merge(store: &mut Store, device: &mut Device, person: u8, peer: &Peer) -> Result<Merged> {
    let peer = &peer.0;
    let mut seen = device.seen.clone();
    let mut conflicts = Vec::new();
    let (changed, corrected, clock) = store.quietly(|store| {
        let conn = &store.conn;
        let months: Vec<String> = store.months()?.into_iter().map(|m| m.id).collect();
        let mut changed = false;
        let mut corrected = false;
        let mut clock = store.clock().to_string();
        for t in TABLES {
            // Relue à chaque table : les personnes, fusionnées en premier,
            // disent ce qui est privé.
            let privacy = Privacy::read(conn, Some(person))?;
            let local = rows_of(conn, t)?;
            for (stamp, json) in peer.rows.get(t.name).into_iter().flatten() {
                let row: Value = serde_json::from_str(json)?;
                if privacy.covers(t.name, &row) {
                    continue;
                }
                let key = t
                    .key
                    .iter()
                    .map(|c| match &row[c] {
                        Value::String(s) => s.clone(),
                        v => v.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                clock = clock.max(stamp.clone());
                let from = origin(stamp).to_string();
                let is_new = seen_before(&device.seen, &from) < stamp.as_str();
                if !from.is_empty() {
                    let s = seen.entry(from.clone()).or_default();
                    *s = std::mem::take(s).max(stamp.clone());
                }
                let Some((mine, my_stamp)) = local.get(&key) else {
                    if t.name == "ops" && unwanted(conn, &row, &months)? {
                        // Reconduite par un ordinateur qui ignorait encore
                        // l'arrêt de la récurrence : on la retire partout.
                        clock = store.next_stamp(&clock);
                        t.write(conn, &deleted(json)?, &clock)?;
                        corrected = true;
                    } else {
                        t.write(conn, &detached(conn, t.name, &row, json)?, stamp)?;
                    }
                    changed = true;
                    continue;
                };
                if mine == json {
                    // Même contenu : on s'accorde sur la date la plus récente.
                    if stamp > my_stamp {
                        t.set_stamp(conn, &key, stamp)?;
                    }
                    continue;
                }
                let wins = (stamp, json) > (my_stamp, mine);
                let unseen_there = my_stamp.as_str() > seen_before(&peer.seen, &device.id);
                if ["ops", "transfers", "goals", "savings"].contains(&t.name)
                    && origin(my_stamp) == device.id
                    && from != device.id
                    && is_new
                    && unseen_there
                {
                    let (kept, lost) = if wins { (json, mine) } else { (mine, json) };
                    conflicts.push(Conflict {
                        id: secret::to_hex(&random_bytes::<8>()),
                        table: t.name.into(),
                        key: key.clone(),
                        mine: !wins,
                        person: peer.person,
                        kept: kept.clone(),
                        lost: lost.clone(),
                    });
                }
                if wins {
                    t.write(conn, &detached(conn, t.name, &row, json)?, stamp)?;
                    changed = true;
                }
            }
        }
        forget_private(conn, person)?;
        Ok((changed, corrected, clock))
    })?;
    store.set_clock(clock);
    device.seen = seen;
    device.conflicts.retain(|c| {
        !conflicts
            .iter()
            .any(|n| n.table == c.table && n.key == c.key)
    });
    device.conflicts.extend(conflicts);
    Ok(Merged { changed, corrected })
}

/// L'ordinateur d'où vient une modification.
fn origin(stamp: &str) -> &str {
    stamp.rsplit('-').next().unwrap_or("")
}

fn seen_before<'a>(seen: &'a BTreeMap<String, String>, device: &str) -> &'a str {
    seen.get(device).map_or("", String::as_str)
}

fn deleted(json: &str) -> Result<String> {
    let mut row: Value = serde_json::from_str(json)?;
    row["deleted"] = 1.into();
    Ok(row.to_string())
}

/// Opération reconduite automatiquement ailleurs, dans un mois qui existe déjà
/// ici, alors que la récurrence y est arrêtée ou ignorée.
fn unwanted(conn: &Connection, row: &Value, months: &[String]) -> Result<bool> {
    let (Some(month), Some(series)) = (row["month"].as_str(), row["series_id"].as_i64()) else {
        return Ok(false);
    };
    if row["auto"] != 1 || row["deleted"] == 1 || !months.iter().any(|m| m == month) {
        return Ok(false);
    }
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM series WHERE id = ?1 AND end_month < ?2)
             OR EXISTS (SELECT 1 FROM skips WHERE series_id = ?1 AND month = ?2 AND deleted = 0)",
        params![series, month],
        |r| r.get(0),
    )?)
}

/// Une série n'a qu'une opération par mois. Si, par extraordinaire, deux lignes
/// différentes se réclament de la même, la nouvelle devient ponctuelle : aucune
/// saisie n'est perdue.
fn detached(conn: &Connection, table: &str, row: &Value, json: &str) -> Result<String> {
    if table != "ops" || row["series_id"].is_null() || row["deleted"] == 1 {
        return Ok(json.into());
    }
    let taken: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM ops WHERE series_id = ?1 AND month = ?2 AND deleted = 0 AND id <> ?3)",
        params![row["series_id"].as_i64(), row["month"].as_str(), row["id"].as_i64()],
        |r| r.get(0),
    )?;
    if !taken {
        return Ok(json.into());
    }
    let mut row = row.clone();
    row["series_id"] = Value::Null;
    Ok(row.to_string())
}

/// Retire de cet ordinateur ce que l'autre personne garde pour elle.
pub(crate) fn forget_private(conn: &Connection, person: u8) -> Result<()> {
    conn.execute(
        "DELETE FROM savings WHERE goal_id IN (SELECT id FROM goals WHERE owner IN
            (SELECT id FROM people WHERE private = 1 AND id <> ?1))",
        [person],
    )?;
    conn.execute(
        "DELETE FROM goals WHERE owner IN (SELECT id FROM people WHERE private = 1 AND id <> ?1)",
        [person],
    )?;
    conn.execute(
        "DELETE FROM ops WHERE kind IN ('personnelle', 'revenu_perso')
            AND person IN (SELECT id FROM people WHERE private = 1 AND id <> ?1)",
        [person],
    )?;
    Ok(())
}

/// Remplace le contenu par celui d'une sauvegarde, comme une suite de
/// modifications datées d'aujourd'hui : l'autre ordinateur la recevra, au lieu
/// de remettre ses propres lignes par-dessus.
pub(crate) fn restore_shared(store: &mut Store, old: &Store, person: u8) -> Result<()> {
    store.record(false, |s| {
        let mut writes = Vec::new();
        for t in TABLES.iter().filter(|t| t.name != "people") {
            let now = rows_of(&s.conn, t)?;
            let then = rows_of(&old.conn, t)?;
            for (key, (json, _)) in &now {
                if !then.contains_key(key) {
                    t.write(&s.conn, &deleted(json)?, "")?;
                }
            }
            for (key, (json, _)) in then {
                if now.get(&key).is_none_or(|n| n.0 != json) {
                    writes.push((t, json));
                }
            }
        }
        // D'abord retirer, puis remettre : une série n'a jamais deux lignes.
        for only_deleted in [true, false] {
            for (t, json) in &writes {
                let row: Value = serde_json::from_str(json)?;
                if (row["deleted"] == 1) == only_deleted {
                    t.write(&s.conn, json, "")?;
                }
            }
        }
        Ok(())
    })?;
    store.quietly(|s| forget_private(&s.conn, person))
}

/// Remplace la version gardée par l'autre, si rien n'a changé depuis.
pub(crate) fn swap(store: &Store, c: &Conflict) -> Result<()> {
    let t = journal::table(&c.table).ok_or(Error::NotFound)?;
    let now = t.read(&store.conn, &c.key)?.map(|r| r.0);
    if now.as_ref() != Some(&c.kept) {
        return Err(Error::refused(
            "Cette ligne a encore été modifiée depuis : corrigez-la directement.",
        ));
    }
    t.write(&store.conn, &c.lost, "")
}

pub(crate) fn name_of(json: &str) -> String {
    let row: Value = serde_json::from_str(json).unwrap_or_default();
    row["name"].as_str().unwrap_or("virement").into()
}

// --- Passage complet ------------------------------------------------------------

/// Ce que le moteur retient entre deux passages.
#[derive(Default)]
pub struct State {
    marks: Marks,
    /// Un envoi est demandé. Reste vrai tant qu'il n'a pas réussi.
    pub send: bool,
    pub error: String,
    pub warning: String,
    /// Dernier passage réussi.
    pub last: String,
}

fn guard(engine: &Mutex<Engine>) -> MutexGuard<'_, Engine> {
    engine.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reçoit et fusionne ; envoie seulement si c'est demandé. Renvoie vrai si
/// l'écran doit être rafraîchi. Le dossier est lu et écrit sans bloquer le
/// moteur.
pub fn cycle(engine: &Mutex<Engine>) -> bool {
    let Some(plan) = guard(engine).sync_plan() else {
        return false;
    };
    let result = fetch(&plan).and_then(|f| {
        let (changed, parcel) = guard(engine).sync_merge(f)?;
        let Some(p) = parcel else {
            return Ok(changed);
        };
        write_file(&p.path, &p.bytes)?;
        guard(engine).sync_sent(p)?;
        Ok(true)
    });
    guard(engine).sync_done(result)
}

impl Engine {
    fn sync_plan(&mut self) -> Option<Plan> {
        Some(Plan {
            link: self.device.link.clone()?,
            device: self.device.id.clone(),
            known: self.sync.marks.clone(),
        })
    }

    /// Fusionne ce qui a été lu, puis prépare notre fichier s'il a changé.
    fn sync_merge(&mut self, f: Fetched) -> Result<(bool, Option<Parcel>)> {
        let Some(link) = self.device.link.clone() else {
            return Ok((false, None));
        };
        let mut device = self.device.clone();
        let mut changed = false;
        for p in &f.peers {
            let m = merge(self.db()?, &mut device, link.person, p)?;
            changed |= m.changed;
            self.sync.send |= m.corrected;
            device.peers.retain(|i| i.device != p.0.device);
            device.peers.push(PeerInfo {
                device: p.0.device.clone(),
                name: p.0.name.clone(),
                person: p.0.person,
                news: p.0.written.clone(),
            });
        }
        device.peers.retain(|p| f.present.contains(&p.device));
        let news = device.peers != self.device.peers
            || device.conflicts != self.device.conflicts
            || self.sync.warning != f.warning;
        self.sync.marks = f.marks;
        self.sync.warning = f.warning;
        if !f.peers.is_empty() || news {
            device.save(self.dir())?;
        }
        self.device = device;
        if changed {
            self.today_month();
        }
        let parcel = match self.sync.send {
            true => Some(self.sync_parcel(&link)?),
            false => None,
        };
        Ok((changed || news, parcel))
    }

    fn sync_parcel(&mut self, link: &Link) -> Result<Parcel> {
        let device = self.device.clone();
        let at = self.now();
        let store = self.db()?;
        Ok(Parcel {
            path: link.file(&device.id),
            stamp: store.clock().to_string(),
            prepared: device.prepared,
            bytes: pack(link, &snapshot(store, &device, link, &at)?)?,
            at,
        })
    }

    fn sync_sent(&mut self, p: Parcel) -> Result<()> {
        // Une saisie faite pendant l'écriture reste à envoyer.
        self.device.sent_stamp = p.stamp;
        self.device.sent_prepared = p.prepared;
        self.device.sent_at = p.at;
        self.sync.send = false;
        self.device.save(self.dir())
    }

    /// Demande un envoi : fait au prochain passage, et retenté jusqu'à réussir.
    pub fn sync_send(&mut self) {
        self.sync.send = self.device.link.is_some();
    }

    pub fn sync_sending(&self) -> bool {
        self.sync.send
    }

    /// Un mois vient d'être préparé sur cet ordinateur.
    pub(crate) fn sync_prepared(&mut self) {
        if self.device.link.is_some() {
            self.device.prepared += 1;
            if let Err(e) = self.device.save(self.dir()) {
                log::warn!("appareil.json non enregistré : {e}");
            }
        }
    }

    /// Des modifications faites ici attendent-elles d'être envoyées ? Déduit
    /// des lignes elles-mêmes : vrai aussi après un arrêt brutal.
    pub fn sync_unsent(&mut self) -> bool {
        if self.device.link.is_none() {
            return false;
        }
        if self.device.prepared != self.device.sent_prepared {
            return true;
        }
        let (id, sent) = (self.device.id.clone(), self.device.sent_stamp.clone());
        self.db()
            .and_then(|s| unsent(&s.conn, &id, &sent))
            .unwrap_or(false)
    }

    fn sync_done(&mut self, result: Result<bool>) -> bool {
        let before = std::mem::take(&mut self.sync.error);
        match result {
            Ok(changed) => {
                self.sync.last = self.now();
                changed || !before.is_empty()
            }
            Err(e) => {
                self.sync.error = e.to_string();
                if before != self.sync.error {
                    log::warn!("partage : {e}");
                }
                before != self.sync.error
            }
        }
    }

    /// Avant la fermeture : envoie ce qui attend. Une erreur veut dire que les
    /// modifications sont sur cet ordinateur, mais pas dans le dossier.
    pub fn sync_farewell(&mut self) -> Result<()> {
        let Some(link) = self.device.link.clone() else {
            return Ok(());
        };
        if !self.sync.send && !self.sync_unsent() {
            return Ok(());
        }
        if !exists(&link.folder) {
            return Err(Error::refused("Le dossier partagé est introuvable."));
        }
        let p = self.sync_parcel(&link)?;
        write_file(&p.path, &p.bytes)?;
        self.sync_sent(p)
    }

    /// Rejoint un partage : les données du dossier remplacent celles d'ici.
    pub(crate) fn sync_join(&mut self, link: Link) -> Result<()> {
        let peers = peers_of(&link)?;
        self.db()?.empty()?;
        let mut device = Device {
            seen: BTreeMap::new(),
            conflicts: Vec::new(),
            ..self.device.clone()
        };
        for p in &peers {
            merge(self.db()?, &mut device, link.person, p)?;
        }
        device.link = Some(link);
        self.device = device;
        // L'autre ordinateur nous voit dès maintenant.
        self.sync = State {
            send: true,
            ..Default::default()
        };
        self.device.save(self.dir())
    }
}
