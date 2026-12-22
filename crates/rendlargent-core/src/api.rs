//! Porte d'entrée unique de l'interface : une commande, des arguments JSON, une
//! réponse JSON. L'application Windows et le serveur de développement passent
//! tous les deux par ici : ce qui est essayé est ce qui est livré.

use std::path::{Path, PathBuf};

use jiff::{ZonedDateTime, civil::Date};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::journal::Change;
use crate::model::*;
use crate::month::Month;
use crate::store::Store;
use crate::{Error, Result, VERSION, backup, money, paths};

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

/// Une action annulable.
struct Action {
    /// « ajout de « Loyer » » : complète « Annuler : … ».
    label: String,
    /// Mois concerné : l'interface s'y rend pour montrer l'effet.
    month: Option<String>,
    changes: Vec<Change>,
}

/// Actions annulables gardées, jusqu'à la fermeture de l'application.
const MAX_UNDO: usize = 200;

pub struct Engine {
    dir: PathBuf,
    /// `Err` : la base est illisible, l'interface propose une récupération.
    store: std::result::Result<Store, String>,
    /// Date imposée (essais et démonstration).
    today: Option<Date>,
    undo: Vec<Action>,
    redo: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MonthArg {
    month: String,
}

#[derive(Deserialize)]
struct PeopleArg {
    people: [PersonInput; 2],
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
    pub fn open(dir: &Path, today: Option<Date>) -> Self {
        let mut e = Self {
            dir: dir.to_path_buf(),
            store: Store::open(&paths::database(dir)).map_err(|e| e.to_string()),
            today,
            undo: Vec::new(),
            redo: Vec::new(),
        };
        if let Err(m) = &e.store {
            log::error!("base illisible : {m}");
        } else if let Err(m) = e.daily_backup(false) {
            log::warn!("sauvegarde du jour impossible : {m}");
        }
        e.today_month();
        e
    }

    pub fn today(&self) -> Date {
        self.today.unwrap_or_else(|| ZonedDateTime::now().date())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Commence le mois en cours s'il ne l'est pas (récurrences comprises).
    fn today_month(&mut self) {
        let m = Month::of(self.today());
        if let Ok(s) = &mut self.store
            && let Err(e) = s.record(true, |s| s.create_month(m))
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
            ZonedDateTime::now().strftime("%H%M%S%3f")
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
        self.forget_actions();
        backup::restore(self.store()?, source, &backups, &stamp)?;
        self.today_month();
        Ok(())
    }

    /// Le contenu vient d'être remplacé : plus rien à annuler.
    fn forget_actions(&mut self) {
        self.undo.clear();
        self.redo.clear();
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
        self.forget_actions();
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
                v["people"] = out(s.people()?)?;
                v["undo"] = json!(self.undo.last().map(|a| &a.label));
                v["redo"] = json!(self.redo.last().map(|a| &a.label));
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
        if cmd == "undo" || cmd == "redo" {
            return self.replay(cmd == "redo");
        }
        let s = self.store()?;
        match cmd {
            "settings" => return out(s.set_settings(args(a)?)?),
            "people" => {
                let x: PeopleArg = args(a)?;
                return out(s.record(false, |s| s.set_people(x.people))?.0);
            }
            "month" => return out(s.month_view(args::<MonthArg>(a)?.month.parse()?)?),
            "goals" => return out(s.goals()?),
            "history" => return out(s.history()?),
            "search" => return out(s.search(&args(a)?)?),
            _ => {}
        }
        // Tout le reste modifie le budget : enregistré d'un bloc, et annulable.
        let auto = cmd == "month_create" || cmd == "missing_add";
        let ((value, label, month), changes) = s.record(auto, |s| act(s, cmd, a))?;
        if !changes.is_empty() {
            self.redo.clear();
            self.undo.push(Action {
                label,
                month,
                changes,
            });
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
        }
        Ok(value)
    }

    fn replay(&mut self, redo: bool) -> Result<Value> {
        let from = if redo { &mut self.redo } else { &mut self.undo };
        let Some(action) = from.pop() else {
            return Ok(Value::Null);
        };
        // Refusée, l'action est oubliée : la suivante redevient possible.
        self.store()?.replay(&action.changes, redo)?;
        let answer = json!({ "label": action.label, "month": action.month });
        if redo {
            self.undo.push(action);
        } else {
            self.redo.push(action);
        }
        Ok(answer)
    }
}

/// Une action sur le budget : réponse, description, mois concerné.
fn act(s: &mut Store, cmd: &str, a: Value) -> Result<(Value, String, Option<String>)> {
    let label = |m: &str| -> Result<String> { Ok(m.parse::<Month>()?.label()) };
    Ok(match cmd {
        "month_create" => {
            let m = args::<MonthArg>(a)?.month;
            s.create_month(m.parse()?)?;
            (Value::Null, format!("création de {}", label(&m)?), Some(m))
        }
        "month_close" | "month_reopen" => {
            let m = args::<MonthArg>(a)?.month;
            let close = cmd == "month_close";
            s.set_closed(m.parse()?, close)?;
            let what = if close { "clôture" } else { "réouverture" };
            (Value::Null, format!("{what} de {}", label(&m)?), Some(m))
        }
        "missing_add" => {
            let x: SeriesArg = args(a)?;
            s.add_missing(x.month.parse()?, &x.series)?;
            let text = "ajout des opérations récurrentes".into();
            (Value::Null, text, Some(x.month))
        }
        "missing_skip" => {
            let x: SeriesArg = args(a)?;
            s.skip_missing(x.month.parse()?, &x.series)?;
            let text = "opérations récurrentes ignorées".into();
            (Value::Null, text, Some(x.month))
        }
        "counted" => {
            let x: CountedArg = args(a)?;
            s.set_counted(x.month.parse()?, x.category_id, x.counted)?;
            let text = "revenus pris en compte".into();
            (Value::Null, text, Some(x.month))
        }
        "op_save" => {
            let x: OpInput = args(a)?;
            let what = if x.id.is_some() {
                "modification"
            } else {
                "ajout"
            };
            let o = s.save_op(x)?;
            let text = format!("{what} de « {} »", o.name);
            (out(&o)?, text, Some(o.month))
        }
        "op_delete" => {
            let x: DeleteArg = args(a)?;
            let o = s.op(x.id)?;
            s.delete_op(x.id, x.mode)?;
            let text = format!("suppression de « {} »", o.name);
            (Value::Null, text, Some(o.month))
        }
        "transfer_add" => {
            let t = s.add_transfer(args(a)?)?;
            let text = format!("virement de {} €", money::plain(t.amount));
            (out(&t)?, text, Some(t.month))
        }
        "transfer_delete" => {
            let id = args::<IdArg>(a)?.id;
            let month = s.transfers(None)?.into_iter().find(|t| t.id == id);
            s.delete_transfer(id)?;
            let text = "suppression d'un virement".into();
            (Value::Null, text, month.map(|t| t.month))
        }
        "category_save" => {
            let c = s.save_category(args(a)?)?;
            (out(&c)?, format!("catégorie « {} »", c.name), None)
        }
        "category_delete" => {
            let kept = s.delete_category(args::<IdArg>(a)?.id)?;
            (out(kept)?, "suppression d'une catégorie".into(), None)
        }
        "goal_save" => {
            let g = s.save_goal(args(a)?)?;
            (out(&g)?, format!("objectif « {} »", g.name), None)
        }
        "goal_delete" => {
            let kept = s.delete_goal(args::<IdArg>(a)?.id)?;
            (out(kept)?, "retrait d'un objectif".into(), None)
        }
        "goal_unarchive" => {
            s.unarchive_goal(args::<IdArg>(a)?.id)?;
            (Value::Null, "reprise d'un objectif".into(), None)
        }
        "saving_add" => {
            let x = s.add_saving(args(a)?)?;
            let text = format!("épargne de {} €", money::plain(x.amount.abs()));
            (out(&x)?, text, Some(x.month))
        }
        "saving_delete" => {
            let id = args::<IdArg>(a)?.id;
            let month = s.savings(None)?.into_iter().find(|x| x.id == id);
            s.delete_saving(id)?;
            let text = "suppression d'une épargne".into();
            (Value::Null, text, month.map(|x| x.month))
        }
        _ => return Err(Error::refused(format!("Commande inconnue : {cmd}"))),
    })
}
