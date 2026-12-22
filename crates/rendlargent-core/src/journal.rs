//! Journal des modifications : quelles lignes une action a changées, avant et
//! après. Il sert à annuler / rétablir et à dater chaque ligne.
//!
//! Des déclencheurs temporaires (jamais enregistrés dans le fichier) notent
//! l'état d'une ligne avant sa première modification. L'état d'après est relu à
//! la fin. Aucune ligne n'est jamais effacée : elle est marquée `deleted`, pour
//! qu'une suppression puisse être annulée, et comprise par un autre ordinateur.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params_from_iter};

use crate::Result;

pub struct Table {
    pub name: &'static str,
    /// Colonnes de la clé primaire.
    pub key: &'static [&'static str],
    /// Autres colonnes, sauf `stamp`. `deleted` est toujours la dernière.
    pub cols: &'static [&'static str],
}

/// Dans l'ordre des dépendances : une ligne ne cite que des tables d'avant.
pub const TABLES: &[Table] = &[
    Table {
        name: "people",
        key: &["id"],
        cols: &["name", "color", "private", "code", "recovery", "deleted"],
    },
    Table {
        name: "categories",
        key: &["id"],
        cols: &["kind", "name", "color", "counted", "archived", "deleted"],
    },
    Table {
        name: "months",
        key: &["id"],
        cols: &["closed", "deleted"],
    },
    Table {
        name: "month_counted",
        key: &["month", "category_id"],
        cols: &["counted", "deleted"],
    },
    Table {
        name: "series",
        key: &["id"],
        cols: &["end_month", "deleted"],
    },
    Table {
        name: "ops",
        key: &["id"],
        cols: &[
            "month",
            "kind",
            "category_id",
            "name",
            "amount",
            "date",
            "day",
            "person",
            "series_id",
            "in_personal",
            "note",
            "auto",
            "deleted",
        ],
    },
    Table {
        name: "skips",
        key: &["series_id", "month"],
        cols: &["deleted"],
    },
    Table {
        name: "transfers",
        key: &["id"],
        cols: &["month", "person", "amount", "date", "deleted"],
    },
    Table {
        name: "goals",
        key: &["id"],
        cols: &[
            "name", "owner", "target", "deadline", "initial", "archived", "deleted",
        ],
    },
    Table {
        name: "savings",
        key: &["id"],
        cols: &["goal_id", "month", "person", "amount", "date", "deleted"],
    },
];

/// Une ligne modifiée. Le contenu est un objet JSON de toutes ses colonnes.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub table: &'static str,
    pub key: String,
    pub before: Option<String>,
    pub after: String,
}

pub fn table(name: &str) -> Option<&'static Table> {
    TABLES.iter().find(|t| t.name == name)
}

impl Table {
    fn all(&self) -> impl Iterator<Item = &'static str> {
        self.key.iter().chain(self.cols).copied()
    }

    /// Expression SQL de la clé en texte : « 12 » ou « 12|2026-12 ».
    pub fn key_sql(&self, prefix: &str) -> String {
        self.key
            .iter()
            .map(|c| format!("{prefix}{c}"))
            .collect::<Vec<_>>()
            .join(" || '|' || ")
    }

    /// Expression SQL de la ligne entière en JSON.
    pub fn json_sql(&self, prefix: &str) -> String {
        let pairs: Vec<String> = self.all().map(|c| format!("'{c}', {prefix}{c}")).collect();
        format!("json_object({})", pairs.join(", "))
    }

    fn filter(&self) -> String {
        let parts: Vec<String> = self
            .key
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{c} = ?{}", i + 1))
            .collect();
        parts.join(" AND ")
    }

    /// État actuel d'une ligne : contenu et date de modification.
    pub fn read(&self, conn: &Connection, key: &str) -> Result<Option<(String, String)>> {
        Ok(conn
            .prepare_cached(&format!(
                "SELECT {}, stamp FROM {} WHERE {}",
                self.json_sql(""),
                self.name,
                self.filter()
            ))?
            .query_row(params_from_iter(key.split('|')), |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?)
    }

    /// Écrit une ligne entière, qu'elle existe déjà ou non.
    pub fn write(&self, conn: &Connection, json: &str, stamp: &str) -> Result<()> {
        let cols: Vec<&str> = self.all().collect();
        let values: Vec<String> = cols
            .iter()
            .map(|c| format!("json_extract(?1, '$.{c}')"))
            .collect();
        let set: Vec<String> = self
            .cols
            .iter()
            .map(|c| format!("{c} = excluded.{c}"))
            .collect();
        conn.prepare_cached(&format!(
            "INSERT INTO {} ({}, stamp) SELECT {}, ?2 WHERE true
             ON CONFLICT ({}) DO UPDATE SET {}, stamp = excluded.stamp",
            self.name,
            cols.join(", "),
            values.join(", "),
            self.key.join(", "),
            set.join(", ")
        ))?
        .execute([json, stamp])?;
        Ok(())
    }

    pub fn set_stamp(&self, conn: &Connection, key: &str, stamp: &str) -> Result<()> {
        let mut values: Vec<&str> = key.split('|').collect();
        values.push(stamp);
        conn.prepare_cached(&format!(
            "UPDATE {} SET stamp = ?{} WHERE {}",
            self.name,
            values.len(),
            self.filter()
        ))?
        .execute(params_from_iter(values))?;
        Ok(())
    }
}

/// Installe les déclencheurs sur cette connexion.
pub fn install(conn: &Connection) -> Result<()> {
    let mut sql = String::from(
        "CREATE TEMP TABLE IF NOT EXISTS journal (n INTEGER PRIMARY KEY, tbl TEXT, key TEXT, before TEXT, UNIQUE (tbl, key));
         CREATE TEMP TABLE IF NOT EXISTS tracking (active INTEGER);
         DELETE FROM temp.tracking; INSERT INTO temp.tracking VALUES (0);",
    );
    for t in TABLES {
        for (event, row, before) in [
            ("INSERT", "NEW", "NULL".to_string()),
            ("UPDATE", "OLD", t.json_sql("OLD.")),
        ] {
            sql.push_str(&format!(
                "DROP TRIGGER IF EXISTS temp.note_{name}_{event};
                 CREATE TEMP TRIGGER note_{name}_{event} AFTER {event} ON main.{name}
                 WHEN (SELECT active FROM tracking) = 1
                 BEGIN
                   INSERT INTO journal (tbl, key, before)
                   SELECT '{name}', {key}, {before}
                   WHERE NOT EXISTS (SELECT 1 FROM journal WHERE tbl = '{name}' AND key = {key});
                 END;",
                name = t.name,
                key = t.key_sql(&format!("{row}.")),
            ));
        }
    }
    conn.execute_batch(&sql)?;
    Ok(())
}

pub fn start(conn: &Connection) -> Result<()> {
    conn.execute_batch("DELETE FROM temp.journal; UPDATE temp.tracking SET active = 1;")?;
    Ok(())
}

/// Arrête la prise de notes et renvoie ce qui a vraiment changé.
pub fn stop(conn: &Connection) -> Result<Vec<Change>> {
    conn.execute_batch("UPDATE temp.tracking SET active = 0;")?;
    let mut st = conn.prepare("SELECT tbl, key, before FROM temp.journal ORDER BY n")?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (name, key, before) in rows {
        let Some(t) = table(&name) else { continue };
        let Some((after, _)) = t.read(conn, &key)? else {
            continue;
        };
        if before.as_ref() != Some(&after) {
            out.push(Change {
                table: t.name,
                key,
                before,
                after,
            });
        }
    }
    Ok(out)
}

fn millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Date d'une modification, comparable entre ordinateurs : l'ordre du texte est
/// l'ordre du temps. L'horloge n'avance que vers l'avant, et suit celle de
/// l'autre ordinateur s'il est en avance.
pub fn next_stamp(last: &str, device: &str) -> String {
    let mut parts = last.split('-');
    let ms: i64 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let n = parts
        .next()
        .and_then(|p| u32::from_str_radix(p, 16).ok())
        .unwrap_or(0);
    let now = millis();
    if now > ms {
        format!("{now:013}-0000-{device}")
    } else if n < 0xffff {
        format!("{ms:013}-{:04x}-{device}", n + 1)
    } else {
        format!("{:013}-0000-{device}", ms + 1)
    }
}

/// Identifiant unique, même si deux ordinateurs créent des lignes en même
/// temps : l'heure à la milliseconde, puis 11 bits au hasard. Il tient dans un
/// entier JavaScript et suit l'ordre de création.
pub fn new_id() -> i64 {
    static LAST: AtomicI64 = AtomicI64::new(0);
    const START: i64 = 1_735_689_600_000; // 1er janvier 2025
    let random = random_bytes::<2>();
    let id = ((millis() - START).max(1) << 11) | (i64::from(u16::from_le_bytes(random)) & 0x7ff);
    let next = |last: i64| Some(id.max(last + 1));
    LAST.fetch_update(Ordering::SeqCst, Ordering::SeqCst, next)
        .map_or(id, |last| id.max(last + 1))
}

/// Identifiant de l'opération reconduite d'une série dans un mois. Il se déduit
/// des deux : deux ordinateurs qui préparent janvier chacun de leur côté créent
/// la même ligne, pas deux.
pub fn carried_id(series: i64, month: &str) -> i64 {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(format!("{series}|{month}"));
    let mut b = [0u8; 8];
    b.copy_from_slice(&h[..8]);
    let bits = i64::from_le_bytes(b) & ((1 << 52) - 1);
    // Le bit 52 sépare ces identifiants de ceux de `new_id`.
    bits | (1 << 52)
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    // Sans hasard du système, rien de sûr n'est possible : on s'arrête.
    getrandom::fill(&mut b).expect("générateur de nombres aléatoires du système");
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants_uniques_et_lisibles_en_javascript() {
        let ids: Vec<i64> = (0..5000).map(|_| new_id()).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        assert!(ids.iter().all(|i| *i < 1 << 52));
        let c = carried_id(ids[0], "2026-12");
        assert_eq!(c, carried_id(ids[0], "2026-12"));
        assert_ne!(c, carried_id(ids[0], "2027-01"));
        assert!(((1 << 52)..(1 << 53)).contains(&c));
    }

    #[test]
    fn les_dates_avancent_toujours() {
        let a = next_stamp("", "aaaaaaaa");
        let b = next_stamp(&a, "aaaaaaaa");
        assert!(a < b);
        // L'autre ordinateur a une heure d'avance : on passe après lui.
        let far = format!("{:013}-0003-bbbbbbbb", millis() + 3_600_000);
        assert!(next_stamp(&far, "aaaaaaaa") > far);
        let full = format!("{:013}-ffff-bbbbbbbb", millis() + 3_600_000);
        assert!(next_stamp(&full, "aaaaaaaa") > full);
    }
}
