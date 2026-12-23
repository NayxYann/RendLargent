//! Sauvegardes (un fichier `.rendlargent`), restauration et export tableur.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::model::Kind;
use crate::store::{Store, configure, migrate, verify};
use crate::{Error, Result, money};

pub const EXTENSION: &str = "rendlargent";
/// Copies quotidiennes conservées.
const KEEP_AUTO: usize = 14;
/// Copies de sécurité (avant restauration, remise à zéro) conservées.
const KEEP_SAFETY: usize = 5;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub name: String,
    /// « auto » (copie du jour) ou « avant » (copie de sécurité).
    pub kind: String,
    /// Date lue dans le nom : « 2026-12-22 ».
    pub date: String,
    pub size: u64,
}

/// Copie complète et vérifiée de la base vers `target`. Le fichier existant
/// n'est remplacé qu'une fois la copie terminée et relue.
pub fn export(store: &Store, target: &Path) -> Result<()> {
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = target.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);
    let _ = fs::remove_file(&tmp);
    let result = (|| {
        store
            .conn
            .execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
        check(&tmp)?;
        fs::rename(&tmp, target)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn open_read_only(path: &Path) -> Result<Connection> {
    let refuse = || Error::refused("Ce fichier n'est pas une sauvegarde de RendLargent.");
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| refuse())?;
    configure(&conn).map_err(|_| refuse())?;
    // Fichier qui n'est pas une base SQLite : l'erreur arrive à la première lecture.
    conn.query_row("SELECT count(*) FROM sqlite_schema", [], |r| {
        r.get::<_, i64>(0)
    })
    .map_err(|_| refuse())?;
    Ok(conn)
}

/// Vérifie une sauvegarde sans rien modifier.
pub fn check(path: &Path) -> Result<()> {
    verify(&open_read_only(path)?)
}

/// Remplace les données par celles de `source`, après vérification et après
/// une copie de sécurité des données actuelles.
pub fn restore(store: &mut Store, source: &Path, backups: &Path, stamp: &str) -> Result<()> {
    check(source)?;
    safety_copy(store, backups, stamp)?;
    load(store, source)
}

/// Charge une sauvegarde vérifiée à la place du contenu de `store`.
pub fn load(store: &mut Store, source: &Path) -> Result<()> {
    let src = open_read_only(source)?;
    verify(&src)?;
    {
        let b = rusqlite::backup::Backup::new(&src, &mut store.conn)?;
        b.run_to_completion(1000, Duration::from_millis(5), None)?;
    }
    configure(&store.conn)?;
    verify(&store.conn)?;
    migrate(&mut store.conn)?;
    store.ready()
}

pub fn safety_path(backups: &Path, stamp: &str) -> PathBuf {
    backups.join(format!("avant-{stamp}.{EXTENSION}"))
}

pub fn safety_copy(store: &Store, backups: &Path, stamp: &str) -> Result<()> {
    export(store, &safety_path(backups, stamp))?;
    prune(backups, "avant", KEEP_SAFETY);
    Ok(())
}

/// Copie du jour. `refresh` : la refaire même si elle existe (à la fermeture).
pub fn daily(store: &Store, backups: &Path, today: &str, refresh: bool) -> Result<()> {
    let target = backups.join(format!("auto-{today}.{EXTENSION}"));
    if refresh || !target.exists() {
        export(store, &target)?;
        prune(backups, "auto", KEEP_AUTO);
    }
    Ok(())
}

fn prune(backups: &Path, kind: &str, keep: usize) {
    for old in list(backups).iter().filter(|b| b.kind == kind).skip(keep) {
        let _ = fs::remove_file(backups.join(&old.name));
    }
}

/// Sauvegardes locales, de la plus récente à la plus ancienne.
pub fn list(backups: &Path) -> Vec<BackupFile> {
    let mut out: Vec<BackupFile> = fs::read_dir(backups)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(&format!(".{EXTENSION}"))?;
            let (kind, rest) = stem.split_once('-')?;
            if !["auto", "avant"].contains(&kind) {
                return None;
            }
            let date = rest.get(..10)?.to_string();
            crate::month::parse_date(&date).ok()?;
            Some(BackupFile {
                kind: kind.into(),
                date,
                size: e.metadata().ok()?.len(),
                name,
            })
        })
        .collect();
    // La partie après le type commence par la date : l'ordre du texte suffit.
    let key = |b: &BackupFile| b.name.split_once('-').map(|x| x.1.to_string());
    out.sort_by_key(|b| std::cmp::Reverse(key(b)));
    out
}

/// Chemin d'une sauvegarde locale choisie dans la liste (jamais un chemin libre).
pub fn local(backups: &Path, name: &str) -> Result<PathBuf> {
    list(backups)
        .iter()
        .find(|b| b.name == name)
        .map(|b| backups.join(&b.name))
        .ok_or(Error::NotFound)
}

/// Toutes les opérations dans un fichier lisible par Excel (français) :
/// point-virgule, virgule décimale, UTF-8 avec marque d'ordre.
///
/// `hidden` : budgets personnels privés, laissés de côté.
pub fn export_csv(store: &Store, target: &Path, hidden: [bool; 2]) -> Result<()> {
    let hides = |p: u8| p > 0 && hidden[usize::from(p) - 1];
    let people = store.people()?;
    let who = |p: u8| {
        people
            .iter()
            .find(|x| x.id == p)
            .map(|x| x.name.clone())
            .unwrap_or_default()
    };
    let cats: std::collections::HashMap<i64, String> = store
        .categories()?
        .into_iter()
        .map(|c| (c.id, c.name))
        .collect();
    let goals: std::collections::HashMap<i64, String> = store
        .goals()?
        .into_iter()
        .filter(|g| !hides(g.owner))
        .map(|g| (g.id, g.name))
        .collect();
    let mut rows = vec![
        [
            "Mois",
            "Date",
            "Type",
            "Catégorie",
            "Nom",
            "Montant",
            "Personne",
            "Récurrente",
            "Note",
        ]
        .map(String::from),
    ];
    let mut ops = store.all_ops()?;
    ops.reverse();
    ops.retain(|o| !matches!(o.kind, Kind::Personnelle | Kind::RevenuPerso) || !hides(o.person));
    for o in ops {
        let kind = match o.kind {
            Kind::Revenu => "Revenu du couple",
            Kind::RevenuPerso => "Revenu personnel",
            Kind::Commune => "Dépense commune",
            Kind::Personnelle => "Dépense personnelle",
        };
        rows.push([
            o.month,
            o.date,
            kind.into(),
            cats.get(&o.category_id).cloned().unwrap_or_default(),
            o.name,
            money::plain(o.amount),
            who(o.person),
            if o.recurring { "oui" } else { "non" }.into(),
            o.note,
        ]);
    }
    for t in store.transfers(None)? {
        rows.push([
            t.month,
            t.date,
            "Virement de régularisation".into(),
            String::new(),
            format!("{} vers {}", who(t.from), who(3 - t.from)),
            money::plain(t.amount),
            who(t.from),
            "non".into(),
            String::new(),
        ]);
    }
    for v in store.savings(None)? {
        if !goals.contains_key(&v.goal_id) {
            continue;
        }
        rows.push([
            v.month,
            v.date,
            "Épargne".into(),
            String::new(),
            goals.get(&v.goal_id).cloned().unwrap_or_default(),
            money::plain(v.amount),
            who(v.person),
            "non".into(),
            String::new(),
        ]);
    }
    let mut text = String::from("\u{feff}");
    for row in rows {
        text.push_str(&row.iter().map(|c| cell(c)).collect::<Vec<_>>().join(";"));
        text.push_str("\r\n");
    }
    fs::write(target, text)?;
    Ok(())
}

/// Un texte qui commence comme une formule est neutralisé : Excel ne
/// l'exécutera pas. Les montants négatifs restent des nombres.
fn cell(s: &str) -> String {
    let number = s
        .chars()
        .all(|c| c.is_ascii_digit() || c == '-' || c == ',');
    let safe = if !number && s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if safe.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cellules_sans_danger() {
        assert_eq!(cell("=1+1"), "'=1+1");
        assert_eq!(cell("-12,50"), "-12,50");
        assert_eq!(cell("a;\"b\""), "\"a;\"\"b\"\"\"");
    }
}
