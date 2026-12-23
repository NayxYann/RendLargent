//! Base locale (SQLite, un seul fichier) : mois, opérations, récurrences.
//!
//! Toute écriture passe par une transaction et refuse un mois clôturé.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::calc::{self, Couple, Personal};
use crate::journal::{self, Change, carried_id, new_id};
use crate::model::*;
use crate::month::{Month, date_in, parse_date};
use crate::{Error, Result, money};

/// Signature de nos fichiers (« RLGT ») : une sauvegarde d'autre chose est refusée.
pub const APPLICATION_ID: i32 = 0x524C_4754;
pub const SCHEMA: i32 = 2;

const SCHEMA_V1: &str = "
CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL) STRICT;
CREATE TABLE categories (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('revenu','commune','personnelle')),
    name TEXT NOT NULL,
    color INTEGER NOT NULL DEFAULT 0,
    counted INTEGER NOT NULL DEFAULT 1,
    archived INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE months (
    id TEXT PRIMARY KEY CHECK (id GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'),
    closed INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE month_counted (
    month TEXT NOT NULL REFERENCES months(id) ON DELETE CASCADE,
    category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    counted INTEGER NOT NULL,
    PRIMARY KEY (month, category_id)
) STRICT;
CREATE TABLE series (id INTEGER PRIMARY KEY, end_month TEXT) STRICT;
CREATE TABLE ops (
    id INTEGER PRIMARY KEY,
    month TEXT NOT NULL REFERENCES months(id),
    kind TEXT NOT NULL CHECK (kind IN ('revenu','revenu_perso','commune','personnelle')),
    category_id INTEGER NOT NULL REFERENCES categories(id),
    name TEXT NOT NULL,
    amount INTEGER NOT NULL CHECK (amount >= 0),
    date TEXT NOT NULL CHECK (substr(date, 1, 7) = month),
    day INTEGER NOT NULL CHECK (day BETWEEN 1 AND 31),
    person INTEGER NOT NULL CHECK (person IN (1, 2)),
    series_id INTEGER REFERENCES series(id),
    in_personal INTEGER NOT NULL DEFAULT 1,
    note TEXT NOT NULL DEFAULT '',
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX ops_month ON ops(month);
CREATE UNIQUE INDEX ops_series ON ops(series_id, month) WHERE series_id IS NOT NULL AND deleted = 0;
CREATE TABLE skips (
    series_id INTEGER NOT NULL REFERENCES series(id),
    month TEXT NOT NULL REFERENCES months(id),
    PRIMARY KEY (series_id, month)
) STRICT;
CREATE TABLE transfers (
    id INTEGER PRIMARY KEY,
    month TEXT NOT NULL REFERENCES months(id),
    person INTEGER NOT NULL CHECK (person IN (1, 2)),
    amount INTEGER NOT NULL CHECK (amount > 0),
    date TEXT NOT NULL
) STRICT;
CREATE INDEX transfers_month ON transfers(month);
CREATE TABLE goals (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    owner INTEGER NOT NULL CHECK (owner IN (0, 1, 2)),
    target INTEGER,
    deadline TEXT,
    initial INTEGER NOT NULL DEFAULT 0 CHECK (initial >= 0),
    archived INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE savings (
    id INTEGER PRIMARY KEY,
    goal_id INTEGER NOT NULL REFERENCES goals(id),
    month TEXT NOT NULL REFERENCES months(id),
    person INTEGER NOT NULL CHECK (person IN (1, 2)),
    amount INTEGER NOT NULL CHECK (amount <> 0),
    date TEXT NOT NULL
) STRICT;
CREATE INDEX savings_month ON savings(month);
";

/// Version 2 : chaque ligne porte la date de sa dernière modification et une
/// marque de suppression ; les personnes ont leur table.
const SCHEMA_V2: &str = "
CREATE TABLE people (
    id INTEGER PRIMARY KEY CHECK (id IN (1, 2)),
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    private INTEGER NOT NULL DEFAULT 0,
    code TEXT NOT NULL DEFAULT '',
    recovery TEXT NOT NULL DEFAULT '',
    stamp TEXT NOT NULL DEFAULT '',
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
DELETE FROM ops WHERE deleted = 1;
ALTER TABLE ops ADD COLUMN auto INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ops ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
";

/// Couleurs proposées pour les personnes (`ui/src/lib/people.ts`).
pub const PEOPLE_COLORS: [&str; 12] = [
    "bleu",
    "orange",
    "vert",
    "violet",
    "rose",
    "rouge",
    "turquoise",
    "jaune",
    "indigo",
    "olive",
    "brun",
    "ardoise",
];

const DEFAULT_CATEGORIES: &[(CategoryKind, &str, i64)] = &[
    (CategoryKind::Revenu, "Salaire", 0),
    (CategoryKind::Revenu, "APL", 1),
    (CategoryKind::Revenu, "Prime d'activité", 2),
    (CategoryKind::Revenu, "Primes", 3),
    (CategoryKind::Revenu, "Autres revenus", 7),
    (CategoryKind::Commune, "Loyer", 0),
    (CategoryKind::Commune, "Électricité", 3),
    (CategoryKind::Commune, "Gaz", 1),
    (CategoryKind::Commune, "Eau", 2),
    (CategoryKind::Commune, "Internet", 4),
    (CategoryKind::Commune, "Assurances", 5),
    (CategoryKind::Commune, "Abonnements communs", 6),
    (CategoryKind::Commune, "Courses", 7),
    (CategoryKind::Commune, "Autres dépenses communes", 8),
    (CategoryKind::Personnelle, "Téléphone", 0),
    (CategoryKind::Personnelle, "Danse", 4),
    (CategoryKind::Personnelle, "Salle de sport", 1),
    (CategoryKind::Personnelle, "Abonnements personnels", 6),
    (CategoryKind::Personnelle, "Loisirs et sorties", 3),
    (CategoryKind::Personnelle, "Autres dépenses", 8),
];

/// Nombre de couleurs de la palette de l'interface.
const COLORS: i64 = 9;

pub struct Store {
    pub(crate) conn: Connection,
    /// Identifiant de cet ordinateur, dans la date de chaque modification.
    device: String,
    /// Dernière date donnée ou reçue.
    clock: String,
}

/// Réglages de sécurité communs à toutes les connexions.
pub(crate) fn configure(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA trusted_schema = OFF;
         PRAGMA synchronous = FULL;
         PRAGMA secure_delete = ON;",
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

/// Vérifie qu'un fichier est bien un budget RendLargent, sain et lisible par
/// cette version. Ne modifie rien.
pub(crate) fn verify(conn: &Connection) -> Result<()> {
    let app: i32 = conn.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    if app != APPLICATION_ID {
        return Err(Error::refused(
            "Ce fichier n'est pas une sauvegarde de RendLargent.",
        ));
    }
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > SCHEMA {
        return Err(Error::refused(
            "Ce fichier vient d'une version plus récente de RendLargent. Mettez l'application à jour, puis réessayez.",
        ));
    }
    let check: String = conn.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    let orphans = conn
        .query_row("PRAGMA foreign_key_check", [], |_| Ok(()))
        .optional()?;
    if check != "ok" || orphans.is_some() {
        return Err(Error::refused(
            "Ce fichier est abîmé : il ne peut pas être utilisé.",
        ));
    }
    // Nos fichiers ne contiennent que des tables et des index.
    let foreign: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type NOT IN ('table', 'index')",
        [],
        |r| r.get(0),
    )?;
    if foreign > 0 {
        return Err(Error::refused(
            "Ce fichier contient des éléments inattendus : il est refusé.",
        ));
    }
    // Chaque table attendue doit être lisible, colonnes comprises.
    for sql in [
        "SELECT json FROM settings",
        "SELECT id, kind, name, color, counted, archived FROM categories",
        "SELECT id, closed FROM months",
        "SELECT month, category_id, counted FROM month_counted",
        "SELECT id, end_month FROM series",
        "SELECT id, month, kind, category_id, name, amount, date, day, person, series_id, in_personal, note, deleted FROM ops",
        "SELECT series_id, month FROM skips",
        "SELECT id, month, person, amount, date FROM transfers",
        "SELECT id, name, owner, target, deadline, initial, archived FROM goals",
        "SELECT id, goal_id, month, person, amount, date FROM savings",
    ] {
        conn.prepare(sql).map_err(|_| {
            Error::refused("Ce fichier est incomplet : il ne peut pas être utilisé.")
        })?;
    }
    if version >= 2 {
        for t in journal::TABLES {
            conn.prepare(&format!("SELECT {}, stamp FROM {}", t.json_sql(""), t.name))
                .map_err(|_| {
                    Error::refused("Ce fichier est incomplet : il ne peut pas être utilisé.")
                })?;
        }
    }
    Ok(())
}

/// Amène une base d'une version précédente au format actuel.
pub(crate) fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= SCHEMA {
        return Ok(());
    }
    let tx = conn.transaction()?;
    if version < 2 {
        tx.execute_batch(SCHEMA_V2)?;
        for t in journal::TABLES {
            for col in [
                "stamp TEXT NOT NULL DEFAULT ''",
                "deleted INTEGER NOT NULL DEFAULT 0",
            ] {
                let name = col.split(' ').next().unwrap_or_default();
                let exists: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)",
                    [t.name, name],
                    |r| r.get(0),
                )?;
                if !exists {
                    tx.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {col};", t.name))?;
                }
            }
        }
        // Les prénoms quittent les réglages.
        let json: Option<String> = tx
            .query_row("SELECT json FROM settings", [], |r| r.get(0))
            .optional()?;
        let old: serde_json::Value = json
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        for (i, color) in ["bleu", "orange"].iter().enumerate() {
            let name = old["names"][i]
                .as_str()
                .map(clean)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("Personne {}", i + 1));
            tx.execute(
                "INSERT INTO people (id, name, color) VALUES (?1, ?2, ?3)",
                params![i as i64 + 1, name, color],
            )?;
        }
    }
    tx.pragma_update(None, "user_version", SCHEMA)?;
    tx.commit()?;
    Ok(())
}

impl Store {
    /// Ouvre la base, la crée au premier démarrage.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        configure(&conn)?;
        let empty: bool =
            conn.query_row("SELECT count(*) = 0 FROM sqlite_schema", [], |r| r.get(0))?;
        if empty {
            let tx = conn.transaction()?;
            tx.execute_batch(SCHEMA_V1)?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            tx.pragma_update(None, "user_version", 1)?;
            for (kind, name, color) in DEFAULT_CATEGORIES {
                tx.execute(
                    "INSERT INTO categories (kind, name, color) VALUES (?1, ?2, ?3)",
                    params![kind.as_str(), name, color],
                )?;
            }
            tx.commit()?;
        } else {
            verify(&conn)?;
        }
        migrate(&mut conn)?;
        let mut s = Self {
            conn,
            device: "00000000".into(),
            clock: String::new(),
        };
        s.ready()?;
        Ok(s)
    }

    /// À refaire quand le contenu de la base vient d'être remplacé.
    pub(crate) fn ready(&mut self) -> Result<()> {
        journal::install(&self.conn)?;
        self.clock.clear();
        for t in journal::TABLES {
            let max: Option<String> =
                self.conn
                    .query_row(&format!("SELECT max(stamp) FROM {}", t.name), [], |r| {
                        r.get(0)
                    })?;
            self.clock = std::mem::take(&mut self.clock).max(max.unwrap_or_default());
        }
        Ok(())
    }

    pub fn set_device(&mut self, device: &str) {
        self.device = device.into();
    }

    // --- Actions, annuler, rétablir -------------------------------------------

    /// Exécute une action d'un bloc : tout est enregistré, ou rien. Renvoie les
    /// lignes modifiées.
    ///
    /// `auto` : préparation automatique d'un mois. Les lignes créées gardent la
    /// date de celles qu'elles copient, si bien qu'une vraie saisie, faite sur un
    /// autre ordinateur, passe toujours devant.
    pub fn record<T>(
        &mut self,
        auto: bool,
        f: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<(T, Vec<Change>)> {
        self.conn
            .execute_batch("SAVEPOINT action; PRAGMA defer_foreign_keys = ON;")?;
        let result = (|| {
            journal::start(&self.conn)?;
            let value = f(self)?;
            let changes = journal::stop(&self.conn)?;
            let stamp = self.next_stamp(&self.clock);
            for c in &changes {
                if !(auto && c.before.is_none())
                    && let Some(t) = journal::table(c.table)
                {
                    t.set_stamp(&self.conn, &c.key, &stamp)?;
                }
            }
            self.conn.execute_batch("RELEASE action")?;
            if !changes.is_empty() {
                self.clock = stamp;
            }
            Ok((value, changes))
        })();
        if result.is_err() {
            self.conn
                .execute_batch("ROLLBACK TO action; RELEASE action")?;
        }
        result
    }

    /// Écrit d'un bloc sans rien noter : fusion avec un autre ordinateur.
    pub(crate) fn quietly<T>(&mut self, f: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        self.conn
            .execute_batch("SAVEPOINT quiet; PRAGMA defer_foreign_keys = ON;")?;
        let result = f(self).and_then(|v| {
            self.conn.execute_batch("RELEASE quiet")?;
            Ok(v)
        });
        if result.is_err() {
            self.conn
                .execute_batch("ROLLBACK TO quiet; RELEASE quiet")?;
        }
        result
    }

    pub(crate) fn clock(&self) -> &str {
        &self.clock
    }

    pub(crate) fn set_clock(&mut self, clock: String) {
        self.clock = std::mem::take(&mut self.clock).max(clock);
    }

    pub(crate) fn next_stamp(&self, after: &str) -> String {
        journal::next_stamp(after, &self.device)
    }

    /// Vide le budget, avant de recevoir celui d'un partage.
    pub(crate) fn empty(&mut self) -> Result<()> {
        self.quietly(|s| {
            for t in journal::TABLES.iter().rev() {
                s.conn.execute(&format!("DELETE FROM {}", t.name), [])?;
            }
            Ok(())
        })?;
        self.clock.clear();
        Ok(())
    }

    /// Annule (ou rétablit) les modifications d'une action. Refusé si une de ces
    /// lignes a changé depuis : on n'écrase jamais une saisie plus récente.
    pub fn replay(&mut self, changes: &[Change], redo: bool) -> Result<()> {
        self.record(false, |s| {
            let month_of = |json: &str| -> Option<String> {
                serde_json::from_str::<serde_json::Value>(json).ok()?["month"]
                    .as_str()
                    .map(String::from)
            };
            let own: HashSet<&str> = changes
                .iter()
                .filter(|c| c.table == "months")
                .map(|c| c.key.as_str())
                .collect();
            for c in changes {
                let t = journal::table(c.table).ok_or(Error::NotFound)?;
                let now = t.read(&s.conn, &c.key)?.map(|r| r.0);
                let erased = marked_deleted(&s.conn, &c.after)?;
                let expected = if redo {
                    c.before.as_ref().unwrap_or(&erased)
                } else {
                    &c.after
                };
                if now.as_ref() != Some(expected) {
                    return Err(Error::refused(
                        "Impossible : cette ligne a été modifiée entre-temps.",
                    ));
                }
                if let Some(m) = month_of(&c.after).filter(|m| !own.contains(m.as_str()))
                    && Self::month_state(&s.conn, m.parse()?)? == Some(true)
                {
                    return Err(Error::Closed(m.parse::<Month>()?.label()));
                }
                let target = if redo {
                    &c.after
                } else {
                    c.before.as_ref().unwrap_or(&erased)
                };
                t.write(&s.conn, target, "")?;
            }
            Ok(())
        })?;
        Ok(())
    }

    // --- Réglages -----------------------------------------------------------

    pub fn settings(&self) -> Result<Settings> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT json FROM settings", [], |r| r.get(0))
            .optional()?;
        Ok(match json {
            Some(j) => serde_json::from_str(&j)?,
            None => Settings::default(),
        })
    }

    pub fn set_settings(&self, mut s: Settings) -> Result<Settings> {
        if !(1..=2).contains(&s.me) {
            s.me = 1;
        }
        if !["systeme", "clair", "sombre"].contains(&s.theme.as_str()) {
            s.theme = "systeme".into();
        }
        self.conn.execute(
            "INSERT INTO settings (id, json) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET json = excluded.json",
            [serde_json::to_string(&s)?],
        )?;
        Ok(s)
    }

    // --- Personnes ------------------------------------------------------------

    pub fn people(&self) -> Result<Vec<Person>> {
        let mut st = self
            .conn
            .prepare("SELECT id, name, color, private, code <> '' FROM people ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(Person {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                private: r.get(3)?,
                protected: r.get(4)?,
                hidden: false,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Confidentialité et empreintes des mots de passe : `(privé, mot de passe,
    /// code de secours)`.
    pub(crate) fn guard_of(&self, person: u8) -> Result<(bool, String, String)> {
        Ok(self.conn.query_row(
            "SELECT private, code, recovery FROM people WHERE id = ?1",
            [person],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?)
    }

    pub(crate) fn set_guard(&self, person: u8, guard: &(bool, String, String)) -> Result<()> {
        self.conn.execute(
            "UPDATE people SET private = ?2, code = ?3, recovery = ?4 WHERE id = ?1",
            params![person, guard.0, guard.1, guard.2],
        )?;
        Ok(())
    }

    /// Refuse l'action en cours si elle touche au budget personnel d'une
    /// personne qui le garde pour elle.
    pub(crate) fn check_hidden(&self, hidden: [bool; 2]) -> Result<()> {
        for (i, _) in hidden.iter().enumerate().filter(|(_, h)| **h) {
            let touched: bool = self.conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM temp.journal j JOIN ops o ON j.tbl = 'ops' AND o.id = j.key
                        WHERE o.person = ?1 AND o.kind IN ('personnelle', 'revenu_perso'))
                     OR EXISTS (SELECT 1 FROM temp.journal j JOIN goals g ON j.tbl = 'goals' AND g.id = j.key
                        WHERE g.owner = ?1)
                     OR EXISTS (SELECT 1 FROM temp.journal j JOIN savings v ON j.tbl = 'savings' AND v.id = j.key
                        JOIN goals g ON g.id = v.goal_id WHERE g.owner = ?1)",
                [i as i64 + 1],
                |r| r.get(0),
            )?;
            if touched {
                return Err(Error::refused("Ce budget personnel est privé."));
            }
        }
        Ok(())
    }

    /// Enregistre les deux personnes : prénoms et couleurs doivent différer.
    pub fn set_people(&mut self, people: [PersonInput; 2]) -> Result<Vec<Person>> {
        let mut errors = BTreeMap::new();
        let names: Vec<String> = people.iter().map(|p| clean(&p.name)).collect();
        for (i, n) in names.iter().enumerate() {
            if n.is_empty() {
                errors.insert(format!("name{}", i + 1), "Indiquez un prénom.".to_string());
            } else if n.chars().count() > 30 {
                errors.insert(format!("name{}", i + 1), "30 caractères au plus.".into());
            }
            if !PEOPLE_COLORS.contains(&people[i].color.as_str()) {
                errors.insert(format!("color{}", i + 1), "Choisissez une couleur.".into());
            }
        }
        if errors.is_empty() {
            if fold(&names[0]) == fold(&names[1]) {
                errors.insert(
                    "name2".into(),
                    "Les deux prénoms doivent être différents.".into(),
                );
            }
            if people[0].color == people[1].color {
                errors.insert(
                    "color2".into(),
                    "Choisissez une couleur différente pour chacun.".into(),
                );
            }
        }
        if !errors.is_empty() {
            return Err(Error::Fields(errors));
        }
        for (i, p) in people.iter().enumerate() {
            self.conn.execute(
                "UPDATE people SET name = ?2, color = ?3 WHERE id = ?1 AND (name <> ?2 OR color <> ?3)",
                params![i as i64 + 1, names[i], p.color],
            )?;
        }
        self.people()
    }

    // --- Catégories ---------------------------------------------------------

    pub fn categories(&self) -> Result<Vec<Category>> {
        let mut st = self.conn.prepare(
            "SELECT id, kind, name, color, counted, archived OR deleted,
                    EXISTS (SELECT 1 FROM ops WHERE category_id = c.id AND deleted = 0)
             FROM categories c
             WHERE deleted = 0 OR EXISTS (SELECT 1 FROM ops WHERE category_id = c.id AND deleted = 0)
             ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Category {
                id: r.get(0)?,
                kind: CategoryKind::parse(&r.get::<_, String>(1)?).unwrap_or(CategoryKind::Commune),
                name: r.get(2)?,
                color: r.get(3)?,
                counted: r.get(4)?,
                archived: r.get(5)?,
                used: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn category(&self, id: i64) -> Result<Category> {
        self.categories()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or(Error::NotFound)
    }

    pub fn save_category(&mut self, input: CategoryInput) -> Result<Category> {
        let old = input.id.map(|id| self.category(id)).transpose()?;
        let kind = old
            .as_ref()
            .map(|c| c.kind)
            .or(input.kind)
            .ok_or_else(|| Error::refused("Type de catégorie manquant."))?;
        let name = match (&input.name, &old) {
            (Some(n), _) => clean(n),
            (None, Some(c)) => c.name.clone(),
            _ => String::new(),
        };
        if name.is_empty() {
            return Err(Error::field("name", "Indiquez un nom de catégorie."));
        }
        if name.chars().count() > 40 {
            return Err(Error::field("name", "40 caractères au plus."));
        }
        let all = self.categories()?;
        if let Some(twin) = all
            .iter()
            .find(|c| c.kind == kind && Some(c.id) != input.id && fold(&c.name) == fold(&name))
        {
            // Recréer une catégorie masquée la fait simplement réapparaître.
            if old.is_none() && twin.archived {
                return self.save_category(CategoryInput {
                    id: Some(twin.id),
                    archived: Some(false),
                    ..Default::default()
                });
            }
            return Err(Error::field("name", "Cette catégorie existe déjà."));
        }
        let color = input
            .color
            .or(old.as_ref().map(|c| c.color))
            .unwrap_or_else(|| {
                // La couleur la moins utilisée de cette famille.
                (0..COLORS)
                    .min_by_key(|k| {
                        all.iter()
                            .filter(|c| c.kind == kind && !c.archived && c.color == *k)
                            .count()
                    })
                    .unwrap_or(0)
            })
            .clamp(0, COLORS - 1);
        let counted = input
            .counted
            .or(old.as_ref().map(|c| c.counted))
            .unwrap_or(true);
        let archived = input
            .archived
            .or(old.as_ref().map(|c| c.archived))
            .unwrap_or(false);
        let tx = self.conn.savepoint()?;
        let id = if let Some(id) = input.id {
            tx.execute(
                "UPDATE categories SET name = ?2, color = ?3, counted = ?4, archived = ?5, deleted = 0 WHERE id = ?1",
                params![id, name, color, counted, archived],
            )?;
            id
        } else {
            tx.execute(
                "INSERT INTO categories (id, kind, name, color, counted) VALUES (?5, ?1, ?2, ?3, ?4)",
                params![kind.as_str(), name, color, counted, new_id()],
            )?;
            let id = tx.last_insert_rowid();
            if kind == CategoryKind::Revenu {
                // Chaque mois garde son propre choix : on l'écrit pour tous.
                tx.execute(
                    "INSERT INTO month_counted (month, category_id, counted) SELECT id, ?1, ?2 FROM months",
                    params![id, counted],
                )?;
            }
            id
        };
        tx.commit()?;
        self.category(id)
    }

    /// Masque une catégorie : l'historique reste intact. Renvoie vrai si elle a
    /// servi (l'interface propose alors de la réafficher).
    pub fn delete_category(&self, id: i64) -> Result<bool> {
        let c = self.category(id)?;
        let left = self
            .categories()?
            .iter()
            .filter(|o| o.kind == c.kind && !o.archived && o.id != id)
            .count();
        if left == 0 {
            return Err(Error::refused("Gardez au moins une catégorie de ce type."));
        }
        self.conn
            .execute("UPDATE categories SET archived = 1 WHERE id = ?1", [id])?;
        Ok(c.used)
    }

    // --- Mois ---------------------------------------------------------------

    pub fn months(&self) -> Result<Vec<MonthInfo>> {
        let mut st = self
            .conn
            .prepare("SELECT id, closed FROM months WHERE deleted = 0 ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(MonthInfo {
                id: r.get(0)?,
                closed: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn month_state(conn: &Connection, m: Month) -> Result<Option<bool>> {
        Ok(conn
            .query_row(
                "SELECT closed FROM months WHERE id = ?1 AND deleted = 0",
                [m.to_string()],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn ensure_open(conn: &Connection, m: Month) -> Result<()> {
        match Self::month_state(conn, m)? {
            None => Err(Error::refused(format!(
                "Le mois de {} n'est pas encore commencé.",
                m.label()
            ))),
            Some(true) => Err(Error::Closed(m.label())),
            Some(false) => Ok(()),
        }
    }

    /// Commence un mois, et ceux qui manquent depuis le dernier mois connu :
    /// les opérations récurrentes y sont reconduites, une seule fois chacune.
    pub fn create_month(&mut self, target: Month) -> Result<()> {
        let known: Vec<Month> = self
            .months()?
            .iter()
            .filter_map(|m| m.id.parse().ok())
            .collect();
        if known.contains(&target) {
            return Ok(());
        }
        let mut list = vec![target];
        if let Some(last) = known.iter().filter(|m| **m < target).max() {
            // Au-delà de deux ans d'absence (ou horloge déréglée), on ne comble pas.
            if last.until(target) <= 24 {
                let mut m = target.prev();
                while m > *last {
                    list.push(m);
                    m = m.prev();
                }
            }
        }
        list.reverse();
        let tx = self.conn.savepoint()?;
        for m in list {
            Self::insert_month(&tx, m)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn insert_month(tx: &Connection, m: Month) -> Result<()> {
        let id = m.to_string();
        // Le choix des revenus retenus suit le mois précédent (sinon le suivant).
        let model: Option<String> = tx
            .query_row(
                "SELECT id FROM months WHERE deleted = 0 ORDER BY (id < ?1) DESC,
                        CASE WHEN id < ?1 THEN id END DESC, id ASC LIMIT 1",
                [&id],
                |r| r.get(0),
            )
            .optional()?;
        // Un mois dont la création avait été annulée revient à neuf.
        tx.execute(
            "INSERT INTO months (id) VALUES (?1)
             ON CONFLICT (id) DO UPDATE SET closed = 0, deleted = 0",
            [&id],
        )?;
        tx.execute(
            "INSERT INTO month_counted (month, category_id, counted, stamp)
             SELECT ?1, c.id, coalesce(p.counted, c.counted), coalesce(p.stamp, '')
             FROM categories c
             LEFT JOIN month_counted p ON p.month = ?2 AND p.category_id = c.id AND p.deleted = 0
             WHERE c.kind = 'revenu' AND c.deleted = 0
             ON CONFLICT (month, category_id) DO UPDATE SET counted = excluded.counted, deleted = 0",
            params![id, model],
        )?;
        for s in Self::missing_series(tx, m)? {
            Self::carry(tx, s.series_id, m)?;
        }
        Ok(())
    }

    /// Séries actives qui existent avant ce mois mais pas dans ce mois.
    fn missing_series(conn: &Connection, m: Month) -> Result<Vec<Missing>> {
        let mut st = conn.prepare(
            "SELECT o.series_id, o.kind, o.name, o.amount, o.person
             FROM ops o JOIN series s ON s.id = o.series_id
             WHERE o.deleted = 0 AND o.month < ?1
               AND (s.end_month IS NULL OR s.end_month >= ?1)
               AND o.month = (SELECT max(month) FROM ops
                              WHERE series_id = o.series_id AND deleted = 0 AND month < ?1)
               AND NOT EXISTS (SELECT 1 FROM ops
                              WHERE series_id = o.series_id AND deleted = 0 AND month = ?1)
               AND NOT EXISTS (SELECT 1 FROM skips
                              WHERE series_id = o.series_id AND month = ?1 AND deleted = 0)
             ORDER BY o.day, o.id",
        )?;
        let rows = st.query_map([m.to_string()], |r| {
            Ok(Missing {
                series_id: r.get(0)?,
                kind: kind_col(r, 1)?,
                name: r.get(2)?,
                amount: r.get(3)?,
                person: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Copie dans `m` la dernière opération connue de la série.
    fn carry(conn: &Connection, series: i64, m: Month) -> Result<()> {
        let day: u32 = conn
            .query_row(
                "SELECT day FROM ops WHERE series_id = ?1 AND deleted = 0 AND month < ?2
                 ORDER BY month DESC LIMIT 1",
                params![series, m.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        // « day » garde le jour voulu : un prélèvement du 31 revient au 31
        // après être passé par le 28 février.
        conn.execute(
            "INSERT INTO ops (id, month, kind, category_id, name, amount, date, day, person,
                              series_id, in_personal, note, auto, stamp)
             SELECT ?4, ?2, kind, category_id, name, amount, ?3, day, person,
                    series_id, in_personal, note, 1, stamp
             FROM ops WHERE series_id = ?1 AND deleted = 0 AND month < ?2
             ORDER BY month DESC LIMIT 1
             ON CONFLICT (id) DO UPDATE SET kind = excluded.kind, category_id = excluded.category_id,
                 name = excluded.name, amount = excluded.amount, date = excluded.date,
                 day = excluded.day, person = excluded.person, in_personal = excluded.in_personal,
                 note = excluded.note, auto = 1, deleted = 0",
            params![
                series,
                m.to_string(),
                m.day(day).to_string(),
                carried_id(series, &m.to_string())
            ],
        )?;
        Ok(())
    }

    /// Ajoute au mois les récurrences manquantes choisies.
    pub fn add_missing(&mut self, m: Month, series: &[i64]) -> Result<()> {
        let tx = self.conn.savepoint()?;
        Self::ensure_open(&tx, m)?;
        for s in Self::missing_series(&tx, m)? {
            if series.contains(&s.series_id) {
                Self::carry(&tx, s.series_id, m)?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Ne plus proposer ces récurrences pour ce mois.
    pub fn skip_missing(&mut self, m: Month, series: &[i64]) -> Result<()> {
        let tx = self.conn.savepoint()?;
        Self::ensure_open(&tx, m)?;
        for s in series {
            tx.execute(
                "INSERT INTO skips (series_id, month) VALUES (?1, ?2)
                 ON CONFLICT (series_id, month) DO UPDATE SET deleted = 0",
                params![s, m.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_closed(&self, m: Month, closed: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE months SET closed = ?2 WHERE id = ?1 AND deleted = 0",
            params![m.to_string(), closed],
        )?;
        if n == 0 { Err(Error::NotFound) } else { Ok(()) }
    }

    pub fn set_counted(&mut self, m: Month, category: i64, counted: bool) -> Result<()> {
        let c = self.category(category)?;
        if c.kind != CategoryKind::Revenu {
            return Err(Error::refused("Ce n'est pas une catégorie de revenus."));
        }
        let tx = self.conn.savepoint()?;
        Self::ensure_open(&tx, m)?;
        tx.execute(
            "INSERT INTO month_counted (month, category_id, counted) VALUES (?1, ?2, ?3)
             ON CONFLICT (month, category_id) DO UPDATE SET counted = excluded.counted, deleted = 0",
            params![m.to_string(), category, counted],
        )?;
        tx.commit()?;
        Ok(())
    }

    // --- Opérations ---------------------------------------------------------

    fn op_from(r: &Row) -> rusqlite::Result<Op> {
        Ok(Op {
            id: r.get(0)?,
            month: r.get(1)?,
            kind: kind_col(r, 2)?,
            category_id: r.get(3)?,
            name: r.get(4)?,
            amount: r.get(5)?,
            date: r.get(6)?,
            person: r.get(7)?,
            recurring: r.get(8)?,
            in_personal: r.get(9)?,
            note: r.get(10)?,
        })
    }

    const OP: &'static str =
        "SELECT o.id, o.month, o.kind, o.category_id, o.name, o.amount, o.date,
        o.person, (s.id IS NOT NULL AND s.end_month IS NULL), o.in_personal, o.note
        FROM ops o LEFT JOIN series s ON s.id = o.series_id WHERE o.deleted = 0";

    pub fn ops(&self, m: Month) -> Result<Vec<Op>> {
        let mut st = self.conn.prepare(&format!(
            "{} AND o.month = ?1 ORDER BY o.date, o.id",
            Self::OP
        ))?;
        let rows = st.query_map([m.to_string()], Self::op_from)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn all_ops(&self) -> Result<Vec<Op>> {
        let mut st = self
            .conn
            .prepare(&format!("{} ORDER BY o.date DESC, o.id DESC", Self::OP))?;
        let rows = st.query_map([], Self::op_from)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn op(&self, id: i64) -> Result<Op> {
        self.conn
            .query_row(&format!("{} AND o.id = ?1", Self::OP), [id], Self::op_from)
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Ajoute (`id` absent) ou modifie une opération. Toutes les erreurs de
    /// saisie sont renvoyées ensemble, champ par champ.
    pub fn save_op(&mut self, input: OpInput) -> Result<Op> {
        let old = input.id.map(|id| self.op(id)).transpose()?;
        let (month, kind): (Month, Kind) = match &old {
            Some(o) => (o.month.parse()?, o.kind),
            None => (
                input.month.as_deref().unwrap_or_default().parse()?,
                input
                    .kind
                    .ok_or_else(|| Error::refused("Type d'opération manquant."))?,
            ),
        };
        Self::ensure_open(&self.conn, month)?;
        let mut errors = BTreeMap::new();

        let amount = match (&input.amount, &old) {
            (Some(t), _) => money::parse(t),
            (None, Some(o)) => Ok(o.amount),
            _ => Err("Indiquez un montant.".into()),
        };
        let date = match (&input.date, &old) {
            (Some(t), _) => date_in(month, t),
            (None, Some(o)) => date_in(month, &o.date),
            _ => Err("Indiquez une date.".into()),
        };
        let person = input.person.or(old.as_ref().map(|o| o.person)).unwrap_or(0);
        if !(1..=2).contains(&person) {
            errors.insert("person".into(), "Choisissez une personne.".to_string());
        }
        let category = input.category_id.or(old.as_ref().map(|o| o.category_id));
        let category = match category.map(|id| self.category(id)) {
            Some(Ok(c)) if c.kind == kind.category_kind() => Some(c),
            _ => {
                errors.insert("categoryId".into(), "Choisissez une catégorie.".into());
                None
            }
        };
        let mut name = match (&input.name, &old) {
            (Some(n), _) => clean(n),
            (None, Some(o)) => o.name.clone(),
            _ => String::new(),
        };
        if name.is_empty() {
            // Sans nom, l'opération prend celui de sa catégorie.
            name = category
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap_or_default();
        }
        if name.chars().count() > 80 {
            errors.insert("name".into(), "80 caractères au plus.".into());
        }
        let note = input
            .note
            .as_deref()
            .map(clean)
            .or(old.as_ref().map(|o| o.note.clone()))
            .unwrap_or_default();
        if note.chars().count() > 300 {
            errors.insert("note".into(), "300 caractères au plus.".into());
        }
        if let Err(e) = &amount {
            errors.insert("amount".into(), e.clone());
        }
        if let Err(e) = &date {
            errors.insert("date".into(), e.clone());
        }
        let (Ok(amount), Ok(date), Some(category), true) =
            (amount, date, category, errors.is_empty())
        else {
            return Err(Error::Fields(errors));
        };
        let recurring = input
            .recurring
            .or(old.as_ref().map(|o| o.recurring))
            .unwrap_or(false);
        let in_personal = input
            .in_personal
            .or(old.as_ref().map(|o| o.in_personal))
            .unwrap_or(true);

        let m = month.to_string();
        let tx = self.conn.savepoint()?;
        let id = if let Some(o) = &old {
            // Date inchangée : on garde le jour voulu d'origine (le 31, par exemple).
            let day_changed = o.date != date.to_string();
            tx.execute(
                "UPDATE ops SET category_id = ?2, name = ?3, amount = ?4, date = ?5,
                        day = CASE WHEN ?6 THEN ?7 ELSE day END,
                        person = ?8, in_personal = ?9, note = ?10, auto = 0 WHERE id = ?1",
                params![
                    o.id,
                    category.id,
                    name,
                    amount,
                    date.to_string(),
                    day_changed,
                    day_of(date),
                    person,
                    in_personal,
                    note
                ],
            )?;
            o.id
        } else {
            tx.execute(
                "INSERT INTO ops (id, month, kind, category_id, name, amount, date, day, person, in_personal, note)
                 VALUES (?11, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    m, kind.as_str(), category.id, name, amount, date.to_string(),
                    day_of(date), person, in_personal, note,
                    new_id()
                ],
            )?;
            tx.last_insert_rowid()
        };
        if recurring != old.as_ref().is_some_and(|o| o.recurring) {
            let series: Option<i64> =
                tx.query_row("SELECT series_id FROM ops WHERE id = ?1", [id], |r| {
                    r.get(0)
                })?;
            match (recurring, series) {
                (true, Some(s)) => {
                    tx.execute("UPDATE series SET end_month = NULL WHERE id = ?1", [s])?;
                }
                (true, None) => {
                    tx.execute("INSERT INTO series (id) VALUES (?1)", [new_id()])?;
                    let s = tx.last_insert_rowid();
                    tx.execute("UPDATE ops SET series_id = ?2 WHERE id = ?1", [id, s])?;
                }
                // Ce mois-ci la garde, les suivants ne la reprendront plus.
                (false, Some(s)) => {
                    tx.execute(
                        "UPDATE series SET end_month = ?2 WHERE id = ?1",
                        params![s, m],
                    )?;
                }
                (false, None) => {}
            }
        }
        tx.commit()?;
        self.op(id)
    }

    pub fn delete_op(&mut self, id: i64, mode: DeleteMode) -> Result<()> {
        let o = self.op(id)?;
        let month: Month = o.month.parse()?;
        let tx = self.conn.savepoint()?;
        Self::ensure_open(&tx, month)?;
        tx.execute("UPDATE ops SET deleted = 1 WHERE id = ?1", [id])?;
        let series: Option<i64> =
            tx.query_row("SELECT series_id FROM ops WHERE id = ?1", [id], |r| {
                r.get(0)
            })?;
        if let Some(s) = series {
            tx.execute(
                "INSERT INTO skips (series_id, month) VALUES (?1, ?2)
                 ON CONFLICT (series_id, month) DO UPDATE SET deleted = 0",
                params![s, o.month],
            )?;
            if mode == DeleteMode::Suite {
                tx.execute(
                    "UPDATE series SET end_month = ?2 WHERE id = ?1",
                    params![s, month.prev().to_string()],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn search(&self, q: &Query) -> Result<Vec<Op>> {
        let words: Vec<String> = fold(&q.text).split_whitespace().map(String::from).collect();
        let cats: BTreeMap<i64, String> = self
            .categories()?
            .into_iter()
            .map(|c| (c.id, fold(&c.name)))
            .collect();
        Ok(self
            .all_ops()?
            .into_iter()
            .filter(|o| q.kind.is_none_or(|k| k == o.kind))
            .filter(|o| q.category_id.is_none_or(|c| c == o.category_id))
            .filter(|o| q.person.is_none_or(|p| p == o.person))
            .filter(|o| q.from.as_ref().is_none_or(|m| *m <= o.month))
            .filter(|o| q.to.as_ref().is_none_or(|m| *m >= o.month))
            .filter(|o| {
                let hay = format!(
                    "{} {} {} {}",
                    fold(&o.name),
                    cats.get(&o.category_id).map(String::as_str).unwrap_or(""),
                    fold(&o.note),
                    money::plain(o.amount)
                );
                words.iter().all(|w| hay.contains(w.as_str()))
            })
            .take(500)
            .collect())
    }

    // --- Virements de régularisation ---------------------------------------

    pub fn add_transfer(&mut self, input: TransferInput) -> Result<Transfer> {
        let month: Month = input.month.parse()?;
        Self::ensure_open(&self.conn, month)?;
        let mut errors = BTreeMap::new();
        let amount = money::parse(&input.amount).and_then(|a| {
            if a == 0 {
                Err("Le montant doit être supérieur à zéro.".into())
            } else {
                Ok(a)
            }
        });
        if let Err(e) = &amount {
            errors.insert("amount".to_string(), e.clone());
        }
        // Un virement se fait souvent au début du mois suivant : date libre.
        let date = parse_date(&input.date);
        if let Err(e) = &date {
            errors.insert("date".into(), e.clone());
        }
        if !(1..=2).contains(&input.from) {
            errors.insert("from".into(), "Choisissez une personne.".into());
        }
        let (Ok(amount), Ok(date), true) = (amount, date, errors.is_empty()) else {
            return Err(Error::Fields(errors));
        };
        self.conn.execute(
            "INSERT INTO transfers (id, month, person, amount, date) VALUES (?5, ?1, ?2, ?3, ?4)",
            params![
                month.to_string(),
                input.from,
                amount,
                date.to_string(),
                new_id()
            ],
        )?;
        Ok(Transfer {
            id: self.conn.last_insert_rowid(),
            month: month.to_string(),
            from: input.from,
            amount,
            date: date.to_string(),
        })
    }

    pub fn delete_transfer(&self, id: i64) -> Result<()> {
        self.delete_in_month("transfers", id)
    }

    fn delete_in_month(&self, table: &str, id: i64) -> Result<()> {
        let month: String = self
            .conn
            .query_row(
                &format!("SELECT month FROM {table} WHERE id = ?1 AND deleted = 0"),
                [id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        Self::ensure_open(&self.conn, month.parse()?)?;
        self.conn.execute(
            &format!("UPDATE {table} SET deleted = 1 WHERE id = ?1"),
            [id],
        )?;
        Ok(())
    }

    pub fn transfers(&self, m: Option<Month>) -> Result<Vec<Transfer>> {
        let mut st = self.conn.prepare(
            "SELECT id, month, person, amount, date FROM transfers
             WHERE deleted = 0 AND (?1 IS NULL OR month = ?1) ORDER BY date, id",
        )?;
        let rows = st.query_map([m.map(|m| m.to_string())], |r| {
            Ok(Transfer {
                id: r.get(0)?,
                month: r.get(1)?,
                from: r.get(2)?,
                amount: r.get(3)?,
                date: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // --- Épargne ------------------------------------------------------------

    pub fn goals(&self) -> Result<Vec<Goal>> {
        let mut st = self.conn.prepare(
            "SELECT g.id, g.name, g.owner, g.target, g.deadline, g.initial, g.archived,
                    coalesce((SELECT sum(amount) FROM savings WHERE goal_id = g.id AND person = 1 AND deleted = 0), 0),
                    coalesce((SELECT sum(amount) FROM savings WHERE goal_id = g.id AND person = 2 AND deleted = 0), 0),
                    EXISTS (SELECT 1 FROM savings WHERE goal_id = g.id AND deleted = 0)
             FROM goals g WHERE g.deleted = 0 ORDER BY g.owner, g.id",
        )?;
        let rows = st.query_map([], |r| {
            let by_person: [i64; 2] = [r.get(7)?, r.get(8)?];
            let initial: i64 = r.get(5)?;
            Ok(Goal {
                id: r.get(0)?,
                name: r.get(1)?,
                owner: r.get(2)?,
                target: r.get(3)?,
                deadline: r.get(4)?,
                initial,
                saved: initial + by_person[0] + by_person[1],
                by_person,
                archived: r.get(6)?,
                used: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn goal(&self, id: i64) -> Result<Goal> {
        self.goals()?
            .into_iter()
            .find(|g| g.id == id)
            .ok_or(Error::NotFound)
    }

    pub fn save_goal(&self, input: GoalInput) -> Result<Goal> {
        let old = input.id.map(|id| self.goal(id)).transpose()?;
        let mut errors = BTreeMap::new();
        let name = clean(&input.name);
        if name.is_empty() {
            errors.insert(
                "name".to_string(),
                "Donnez un nom à cet objectif.".to_string(),
            );
        } else if name.chars().count() > 60 {
            errors.insert("name".into(), "60 caractères au plus.".into());
        }
        let mut optional = |field: &str, text: &str| -> i64 {
            if text.trim().is_empty() {
                return 0;
            }
            money::parse(text).unwrap_or_else(|e| {
                errors.insert(field.into(), e);
                0
            })
        };
        let target = Some(optional("target", &input.target)).filter(|t| *t > 0);
        let initial = optional("initial", &input.initial);
        let deadline = if input.deadline.trim().is_empty() {
            None
        } else {
            match parse_date(&input.deadline) {
                Ok(d) => Some(d.to_string()),
                Err(e) => {
                    errors.insert("deadline".into(), e);
                    None
                }
            }
        };
        // Le propriétaire est fixé à la création : le changer fausserait l'historique.
        let owner = old.as_ref().map_or(input.owner, |g| g.owner);
        if owner > 2 {
            errors.insert("owner".into(), "Choisissez à qui est cet objectif.".into());
        }
        if let Some(g) = &old
            && initial + g.by_person[0] + g.by_person[1] < 0
        {
            errors.entry("initial".into()).or_insert_with(|| {
                "Des sommes ont déjà été reprises : ce montant est trop bas.".into()
            });
        }
        if !errors.is_empty() {
            return Err(Error::Fields(errors));
        }
        let id = if let Some(g) = old {
            self.conn.execute(
                "UPDATE goals SET name = ?2, target = ?3, deadline = ?4, initial = ?5 WHERE id = ?1",
                params![g.id, name, target, deadline, initial],
            )?;
            g.id
        } else {
            self.conn.execute(
                "INSERT INTO goals (id, name, owner, target, deadline, initial) VALUES (?6, ?1, ?2, ?3, ?4, ?5)",
                params![name, owner, target, deadline, initial, new_id()],
            )?;
            self.conn.last_insert_rowid()
        };
        self.goal(id)
    }

    /// Range un objectif. Renvoie vrai s'il a servi : il reste alors listé parmi
    /// les objectifs rangés.
    pub fn delete_goal(&self, id: i64) -> Result<bool> {
        let g = self.goal(id)?;
        self.conn
            .execute("UPDATE goals SET archived = 1 WHERE id = ?1", [id])?;
        Ok(g.used)
    }

    pub fn unarchive_goal(&self, id: i64) -> Result<()> {
        self.goal(id)?;
        self.conn
            .execute("UPDATE goals SET archived = 0 WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn add_saving(&mut self, input: SavingInput) -> Result<Saving> {
        let month: Month = input.month.parse()?;
        Self::ensure_open(&self.conn, month)?;
        let goal = self.goal(input.goal_id)?;
        let person = if goal.owner == 0 {
            input.person
        } else {
            goal.owner
        };
        let mut errors = BTreeMap::new();
        if !(1..=2).contains(&person) {
            errors.insert("person".to_string(), "Choisissez une personne.".to_string());
        }
        let amount = money::parse(&input.amount).and_then(|a| {
            if a == 0 {
                Err("Le montant doit être supérieur à zéro.".into())
            } else if input.withdraw && a > goal.saved {
                Err("Il n'y a pas autant sur cet objectif.".into())
            } else {
                Ok(if input.withdraw { -a } else { a })
            }
        });
        if let Err(e) = &amount {
            errors.insert("amount".into(), e.clone());
        }
        let date = date_in(month, &input.date);
        if let Err(e) = &date {
            errors.insert("date".into(), e.clone());
        }
        let (Ok(amount), Ok(date), true) = (amount, date, errors.is_empty()) else {
            return Err(Error::Fields(errors));
        };
        self.conn.execute(
            "INSERT INTO savings (id, goal_id, month, person, amount, date) VALUES (?6, ?1, ?2, ?3, ?4, ?5)",
            params![
                goal.id,
                month.to_string(),
                person,
                amount,
                date.to_string(),
                new_id()
            ],
        )?;
        Ok(Saving {
            id: self.conn.last_insert_rowid(),
            goal_id: goal.id,
            month: month.to_string(),
            person,
            amount,
            date: date.to_string(),
        })
    }

    pub fn delete_saving(&self, id: i64) -> Result<()> {
        let s = self
            .savings(None)?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or(Error::NotFound)?;
        if self.goal(s.goal_id)?.saved - s.amount < 0 {
            return Err(Error::refused(
                "Impossible : des sommes de cet objectif ont déjà été reprises.",
            ));
        }
        self.delete_in_month("savings", id)
    }

    pub fn savings(&self, m: Option<Month>) -> Result<Vec<Saving>> {
        let mut st = self.conn.prepare(
            "SELECT id, goal_id, month, person, amount, date FROM savings
             WHERE deleted = 0 AND (?1 IS NULL OR month = ?1) ORDER BY date DESC, id DESC",
        )?;
        let rows = st.query_map([m.map(|m| m.to_string())], |r| {
            Ok(Saving {
                id: r.get(0)?,
                goal_id: r.get(1)?,
                month: r.get(2)?,
                person: r.get(3)?,
                amount: r.get(4)?,
                date: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // --- Vues calculées -----------------------------------------------------

    fn counted(&self, m: Month) -> Result<HashSet<i64>> {
        let mut st = self
            .conn
            .prepare("SELECT category_id FROM month_counted WHERE month = ?1 AND counted = 1 AND deleted = 0")?;
        let rows = st.query_map([m.to_string()], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn compute(&self, m: Month, ops: &[Op]) -> Result<(Couple, [Personal; 2])> {
        let counted = self.counted(m)?;
        let sum = |i: usize, keep: &dyn Fn(&Op) -> bool| -> i64 {
            ops.iter()
                .filter(|o| o.person as usize == i + 1 && keep(o))
                .map(|o| o.amount)
                .sum()
        };
        let pair = |keep: &dyn Fn(&Op) -> bool| [sum(0, keep), sum(1, keep)];
        let mut transferred = [0; 2];
        for t in self.transfers(Some(m))? {
            transferred[t.from as usize - 1] += t.amount;
        }
        let mut saved = [0; 2];
        for s in self.savings(Some(m))? {
            saved[s.person as usize - 1] += s.amount;
        }
        let couple = calc::couple(
            pair(&|o| o.kind == Kind::Revenu),
            pair(&|o| o.kind == Kind::Revenu && counted.contains(&o.category_id)),
            pair(&|o| o.kind == Kind::Commune),
            transferred,
        );
        let shared = pair(&|o| o.kind == Kind::Revenu && o.in_personal);
        let own = pair(&|o| o.kind == Kind::RevenuPerso);
        let expenses = pair(&|o| o.kind == Kind::Personnelle);
        let person = |i| calc::personal(i, &couple, shared[i], own[i], expenses[i], saved[i]);
        let personal = [person(0), person(1)];
        Ok((couple, personal))
    }

    pub fn month_view(&self, m: Month) -> Result<MonthView> {
        let state = Self::month_state(&self.conn, m)?;
        let ops = self.ops(m)?;
        let (couple, personal) = self.compute(m, &ops)?;
        let mut counted: Vec<i64> = self.counted(m)?.into_iter().collect();
        counted.sort_unstable();
        let mut due = Vec::new();
        for info in self.months()? {
            let other: Month = info.id.parse()?;
            if other != m {
                let remaining = self.compute(other, &self.ops(other)?)?.0.remaining;
                if remaining != 0 {
                    due.push(Due {
                        month: info.id,
                        remaining,
                    });
                }
            }
        }
        Ok(MonthView {
            month: m.to_string(),
            exists: state.is_some(),
            closed: state == Some(true),
            // Mois pas encore commencé : aperçu de ce qui y sera reconduit.
            missing: if state == Some(true) {
                Vec::new()
            } else {
                Self::missing_series(&self.conn, m)?
            },
            ops,
            transfers: self.transfers(Some(m))?,
            savings: self.savings(Some(m))?,
            counted,
            couple,
            personal,
            due,
        })
    }

    pub fn history(&self) -> Result<Vec<HistoryRow>> {
        let mut out = Vec::new();
        for info in self.months()? {
            let m: Month = info.id.parse()?;
            let ops = self.ops(m)?;
            let (couple, personal) = self.compute(m, &ops)?;
            let group = |kind: Kind| {
                let mut map: BTreeMap<(u8, i64), i64> = BTreeMap::new();
                for o in ops.iter().filter(|o| o.kind == kind) {
                    let person = if kind == Kind::Commune { 0 } else { o.person };
                    *map.entry((person, o.category_id)).or_default() += o.amount;
                }
                map.into_iter()
                    .map(|((person, category_id), amount)| CategoryTotal {
                        category_id,
                        person,
                        amount,
                    })
                    .collect::<Vec<_>>()
            };
            out.push(HistoryRow {
                month: info.id,
                closed: info.closed,
                common_by_category: group(Kind::Commune),
                personal_by_category: group(Kind::Personnelle),
                couple,
                personal,
            });
        }
        Ok(out)
    }
}

/// La même ligne, marquée supprimée.
fn marked_deleted(conn: &Connection, json: &str) -> Result<String> {
    Ok(conn.query_row("SELECT json_set(?1, '$.deleted', 1)", [json], |r| r.get(0))?)
}

fn kind_col(r: &Row, i: usize) -> rusqlite::Result<Kind> {
    let s: String = r.get(i)?;
    Kind::parse(&s)
        .ok_or_else(|| rusqlite::Error::InvalidColumnType(i, s, rusqlite::types::Type::Text))
}

fn day_of(d: Date) -> i8 {
    d.day()
}

/// Espaces superflus et caractères invisibles retirés.
fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Minuscules sans accents, pour chercher et comparer.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            '’' => '\'',
            c => c,
        })
        .collect::<String>()
        .replace('œ', "oe")
        .replace('æ', "ae")
        .trim()
        .to_string()
}
