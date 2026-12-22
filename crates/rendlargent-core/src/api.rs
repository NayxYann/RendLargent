//! Porte d'entrée unique de l'interface : une commande, des arguments JSON, une
//! réponse JSON. L'application Windows et le serveur de développement passent
//! tous les deux par ici : ce qui est essayé est ce qui est livré.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::model::*;
use crate::month::Month;
use crate::store::Store;
use crate::{Error, Result, VERSION, backup, paths};

/// Erreur telle que l'interface la reçoit.
#[derive(Clone, Debug, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub fields: Value,
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        ApiError {
            code: e.code().into(),
            message: e.to_string(),
            fields: match &e {
                Error::Fields(f) => json!(f),
                _ => json!({}),
            },
        }
    }
}

pub struct Engine {
    dir: PathBuf,
    /// `Err` : la base est illisible, l'interface propose une récupération.
    store: std::result::Result<Store, String>,
    /// Date imposée (essais et démonstration).
    today: Option<NaiveDate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MonthArg {
    month: String,
}

#[derive(Deserialize)]
struct IdArg {
    id: i64,
}

#[derive(Deserialize)]
struct DeleteArg {
    id: i64,
    #[serde(default)]
    mode: DeleteMode,
}

#[derive(Deserialize)]
struct SeriesArg {
    month: String,
    series: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CountedArg {
    month: String,
    category_id: i64,
    counted: bool,
}

#[derive(Deserialize)]
struct NameArg {
    name: String,
}

fn args<T: DeserializeOwned>(v: Value) -> Result<T> {
    Ok(serde_json::from_value(v)?)
}

fn out<T: Serialize>(v: T) -> Result<Value> {
    Ok(serde_json::to_value(v)?)
}

impl Engine {
    pub fn open(dir: &Path, today: Option<NaiveDate>) -> Self {
        let mut e = Self {
            dir: dir.to_path_buf(),
            store: Store::open(&paths::database(dir)).map_err(|e| e.to_string()),
            today,
        };
        if let Err(m) = &e.store {
            log::error!("base illisible : {m}");
        } else if let Err(m) = e.daily_backup(false) {
            log::warn!("sauvegarde du jour impossible : {m}");
        }
        e.today_month();
        e
    }

    pub fn today(&self) -> NaiveDate {
        self.today
            .unwrap_or_else(|| chrono::Local::now().date_naive())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Commence le mois en cours s'il ne l'est pas (récurrences comprises).
    fn today_month(&mut self) {
        let m = Month::of(self.today());
        if let Ok(s) = &mut self.store
            && let Err(e) = s.create_month(m)
        {
            log::error!("mois {m} non créé : {e}");
        }
    }

    pub fn store(&mut self) -> Result<&mut Store> {
        self.store
            .as_mut()
            .map_err(|m| Error::refused(format!("Vos données n'ont pas pu être ouvertes. {m}")))
    }

    fn backups(&self) -> PathBuf {
        paths::backups(&self.dir)
    }

    pub fn daily_backup(&mut self, refresh: bool) -> Result<()> {
        let (dir, today) = (self.backups(), self.today().to_string());
        backup::daily(self.store()?, &dir, &today, refresh)
    }

    fn stamp(&self) -> String {
        format!(
            "{}-{}",
            self.today(),
            chrono::Local::now().format("%H%M%S%3f")
        )
    }

    /// Restaure un fichier choisi par l'utilisateur. Fonctionne aussi quand la
    /// base actuelle est illisible : elle est alors mise de côté, pas effacée.
    pub fn restore(&mut self, source: &Path) -> Result<()> {
        backup::check(source)?;
        let (backups, stamp) = (self.backups(), self.stamp());
        if self.store.is_err() {
            self.set_aside()?;
        }
        backup::restore(self.store()?, source, &backups, &stamp)?;
        self.today_month();
        Ok(())
    }

    /// Base illisible : on la renomme et on repart d'une base neuve.
    fn set_aside(&mut self) -> Result<()> {
        let db = paths::database(&self.dir);
        if db.exists() {
            std::fs::rename(
                &db,
                self.dir
                    .join(format!("budget-illisible-{}.db", self.stamp())),
            )?;
        }
        self.store = Ok(Store::open(&db)?);
        Ok(())
    }

    /// Tout effacer, après une copie de sécurité.
    fn reset(&mut self) -> Result<()> {
        let (backups, stamp) = (self.backups(), self.stamp());
        if self.store.is_ok() {
            backup::safety_copy(self.store()?, &backups, &stamp)?;
            // Ferme la connexion avant de retirer le fichier (obligatoire sous Windows).
            self.store = Err("remise à zéro".into());
            std::fs::remove_file(paths::database(&self.dir))?;
        }
        self.set_aside()?;
        self.today_month();
        Ok(())
    }

    fn boot(&mut self) -> Result<Value> {
        self.today_month();
        let common = json!({
            "version": VERSION,
            "today": self.today().to_string(),
            "currentMonth": Month::of(self.today()).to_string(),
        });
        let mut v = common;
        match &self.store {
            Ok(s) => {
                v["settings"] = out(s.settings()?)?;
                v["months"] = out(s.months()?)?;
                v["categories"] = out(s.categories()?)?;
            }
            Err(m) => v["broken"] = json!(m),
        }
        Ok(v)
    }

    pub fn dispatch(&mut self, cmd: &str, a: Value) -> std::result::Result<Value, ApiError> {
        self.run(cmd, a).map_err(|e| {
            if e.code() == "technique" {
                log::error!("{cmd} : {e}");
            }
            e.into()
        })
    }

    fn run(&mut self, cmd: &str, a: Value) -> Result<Value> {
        match cmd {
            "boot" => return self.boot(),
            "backups" => return out(backup::list(&self.backups())),
            "restore_local" => {
                let path = backup::local(&self.backups(), &args::<NameArg>(a)?.name)?;
                self.restore(&path)?;
                return Ok(Value::Null);
            }
            "reset" => {
                self.reset()?;
                return Ok(Value::Null);
            }
            _ => {}
        }
        let s = self.store()?;
        match cmd {
            "settings" => out(s.set_settings(args(a)?)?),

            "month" => out(s.month_view(args::<MonthArg>(a)?.month.parse()?)?),
            "month_create" => out(s.create_month(args::<MonthArg>(a)?.month.parse()?)?),
            "month_close" => out(s.set_closed(args::<MonthArg>(a)?.month.parse()?, true)?),
            "month_reopen" => out(s.set_closed(args::<MonthArg>(a)?.month.parse()?, false)?),
            "missing_add" => {
                let x: SeriesArg = args(a)?;
                out(s.add_missing(x.month.parse()?, &x.series)?)
            }
            "missing_skip" => {
                let x: SeriesArg = args(a)?;
                out(s.skip_missing(x.month.parse()?, &x.series)?)
            }
            "counted" => {
                let x: CountedArg = args(a)?;
                out(s.set_counted(x.month.parse()?, x.category_id, x.counted)?)
            }

            "op_save" => out(s.save_op(args(a)?)?),
            "op_delete" => {
                let x: DeleteArg = args(a)?;
                out(s.delete_op(x.id, x.mode)?)
            }
            "op_restore" => {
                let x: DeleteArg = args(a)?;
                out(s.restore_op(x.id, x.mode)?)
            }

            "transfer_add" => out(s.add_transfer(args(a)?)?),
            "transfer_delete" => out(s.delete_transfer(args::<IdArg>(a)?.id)?),

            "category_save" => out(s.save_category(args(a)?)?),
            "category_delete" => out(s.delete_category(args::<IdArg>(a)?.id)?),

            "goals" => out(s.goals()?),
            "goal_save" => out(s.save_goal(args(a)?)?),
            "goal_delete" => out(s.delete_goal(args::<IdArg>(a)?.id)?),
            "goal_unarchive" => out(s.unarchive_goal(args::<IdArg>(a)?.id)?),
            "saving_add" => out(s.add_saving(args(a)?)?),
            "saving_delete" => out(s.delete_saving(args::<IdArg>(a)?.id)?),

            "history" => out(s.history()?),
            "search" => out(s.search(&args(a)?)?),

            _ => Err(Error::refused(format!("Commande inconnue : {cmd}"))),
        }
    }
}
