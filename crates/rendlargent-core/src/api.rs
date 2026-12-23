//! Porte d'entrée unique de l'interface : une commande, des arguments JSON, une
//! réponse JSON. L'application Windows et le serveur de développement passent
//! tous les deux par ici : ce qui est essayé est ce qui est livré.

use std::path::{Path, PathBuf};

use jiff::{ZonedDateTime, civil::Date};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::calc::Personal;
use crate::journal::Change;
use crate::model::*;
use crate::month::Month;
use crate::store::Store;
use crate::sync::{self, Device};
use crate::{Error, Result, VERSION, backup, money, paths, secret};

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

/// À recopier pour tout effacer, comme on recopie le nom d'un dépôt.
pub const RESET_WORDS: &str = "tout effacer";

/// Actions annulables gardées, jusqu'à la fermeture de l'application.
const MAX_UNDO: usize = 200;

pub struct Engine {
    dir: PathBuf,
    pub(crate) device: Device,
    pub(crate) sync: sync::State,
    /// Personne connectée. `None` : écran « Qui êtes-vous ? ».
    session: Option<u8>,
    /// Mots de passe refusés d'affilée, et heure du dernier.
    failures: (u32, Option<std::time::Instant>),
    /// Dossier choisi dans la boîte de dialogue de Windows.
    picked: Option<PathBuf>,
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

#[derive(Default, Deserialize)]
#[serde(default)]
struct SessionArg {
    person: u8,
    password: String,
    new: String,
    value: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ShareArg {
    id: String,
    code: String,
    person: u8,
    password: String,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ResetArg {
    confirm: String,
    /// Effacer aussi les copies automatiques.
    backups: bool,
    /// Vider aussi le dossier partagé.
    folder: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TabArg {
    page: String,
    /// « main », « new » ou le numéro d'une fenêtre.
    to: String,
    before: Option<String>,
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
        let device = Device::load(dir);
        let mut e = Self {
            dir: dir.to_path_buf(),
            store: Store::open(&paths::database(dir))
                .map(|mut s| {
                    s.set_device(&device.id);
                    s
                })
                .map_err(|e| e.to_string()),
            device,
            sync: sync::State::default(),
            session: None,
            failures: (0, None),
            picked: None,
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
        e.start_session();
        // Ce qu'un arrêt brutal avait empêché d'envoyer part maintenant.
        e.sync.send = e.sync_unsent();
        e
    }

    /// Ouvre la session habituelle, sauf si un mot de passe est à donner ou si
    /// l'on ne sait pas qui est devant l'écran.
    fn start_session(&mut self) {
        let linked = self.device.link.is_some();
        self.session = self.db().ok().and_then(|s| {
            let me = s.settings().ok()?.me;
            let people = s.people().ok()?;
            let protected = |p: &Person| p.protected;
            let mine = people.iter().find(|p| p.id == me).is_some_and(protected);
            (!mine && (linked || !people.iter().any(protected))).then_some(me)
        });
    }

    fn open_session(&mut self, person: u8) -> Result<()> {
        // Ce que l'un a fait ne s'annule pas dans la session de l'autre.
        if self.session != Some(person) {
            self.forget_actions();
        }
        let s = self.db()?;
        let settings = s.settings()?;
        s.set_settings(Settings {
            me: person,
            ..settings
        })?;
        self.session = Some(person);
        self.failures = (0, None);
        Ok(())
    }

    /// Vérifie un secret, en ralentissant les essais répétés.
    fn check_secret(&mut self, given: &str, stored: &str, field: &str, wrong: &str) -> Result<()> {
        if let (5.., Some(last)) = self.failures
            && last.elapsed().as_secs() < 30
        {
            return Err(Error::field(
                field,
                "Trop d'essais. Attendez trente secondes, puis réessayez.",
            ));
        }
        if secret::verify(given, stored) {
            return Ok(());
        }
        self.failures = (self.failures.0 + 1, Some(std::time::Instant::now()));
        Err(Error::field(field, wrong))
    }

    /// Budgets personnels à cacher dans cette session. Sur un ordinateur relié,
    /// un budget privé n'existe que chez son propriétaire.
    fn hidden(&mut self) -> Result<[bool; 2]> {
        let (session, owner) = (self.session, self.device.link.as_ref().map(|l| l.person));
        let people = self.db()?.people()?;
        Ok([0, 1].map(|i| {
            let id = i as u8 + 1;
            people.get(i).is_some_and(|p| p.private)
                && (session != Some(id) || owner.is_some_and(|o| o != id))
        }))
    }

    pub(crate) fn now(&self) -> String {
        format!(
            "{}T{}",
            self.today(),
            ZonedDateTime::now().strftime("%H:%M")
        )
    }

    /// Fenêtres détachées et leurs onglets.
    pub fn windows(&mut self) -> std::collections::BTreeMap<String, Vec<String>> {
        self.device.tidy_tabs();
        self.device.windows.clone()
    }

    /// Déplace un onglet ; renvoie la fenêtre où il se trouve maintenant.
    pub fn move_tab(&mut self, page: &str, to: &str, before: Option<&str>) -> Result<String> {
        let s = self.db()?.settings()?;
        let mut enabled = vec!["couple", "perso"];
        enabled.extend(s.overview.then_some("ensemble"));
        enabled.extend(s.savings.then_some("epargne"));
        let slot = self.device.move_tab(page, to, before, &enabled)?;
        self.device.save(&self.dir)?;
        Ok(slot)
    }

    /// Remet tous les onglets d'une fenêtre dans la principale, à leur place.
    pub fn collect_tabs(&mut self, slot: &str) -> Result<()> {
        if self.device.windows.remove(slot).is_some() {
            self.device.save(&self.dir)?;
        }
        Ok(())
    }

    /// Dossier choisi par l'utilisateur, pour créer ou rejoindre un partage.
    pub fn set_picked(&mut self, folder: PathBuf) {
        self.picked = Some(folder);
    }

    pub fn today(&self) -> Date {
        self.today.unwrap_or_else(|| ZonedDateTime::now().date())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Commence le mois en cours s'il ne l'est pas (récurrences comprises).
    pub(crate) fn today_month(&mut self) {
        let m = Month::of(self.today());
        let Ok(s) = &mut self.store else { return };
        match s.record(true, |s| s.create_month(m)) {
            Ok((_, changes)) if !changes.is_empty() => {
                // Un seul envoi, au début du mois : les deux ordinateurs
                // s'accordent sur ce qui a été reconduit.
                self.sync_prepared();
                self.sync_send();
            }
            Ok(_) => {}
            Err(e) => log::error!("mois {m} non créé : {e}"),
        }
    }

    /// La base, pour les actions demandées par l'utilisateur connecté.
    pub fn store(&mut self) -> Result<&mut Store> {
        if self.store.is_ok() && self.session.is_none() {
            return Err(Error::refused("Ouvrez d'abord une session."));
        }
        self.db()
    }

    pub(crate) fn db(&mut self) -> Result<&mut Store> {
        self.store
            .as_mut()
            .map_err(|m| Error::refused(format!("Vos données n'ont pas pu être ouvertes. {m}")))
    }

    fn backups(&self) -> PathBuf {
        paths::backups(&self.dir)
    }

    pub fn daily_backup(&mut self, refresh: bool) -> Result<()> {
        let (dir, today) = (self.backups(), self.today().to_string());
        backup::daily(self.db()?, &dir, &today, refresh)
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
            self.session = Some(1);
        }
        self.store()?;
        self.forget_actions();
        let known = self.db()?.settings()?.ready;
        // Une vieille sauvegarde ne rouvre pas ce qui a été protégé depuis.
        let guards = [self.db()?.guard_of(1)?, self.db()?.guard_of(2)?];
        if let Some(link) = self.device.link.clone() {
            let mut old = Store::memory()?;
            backup::load(&mut old, source)?;
            let s = self.db()?;
            backup::safety_copy(s, &backups, &stamp)?;
            sync::restore_shared(s, &old, link.person)?;
        } else {
            backup::restore(self.db()?, source, &backups, &stamp)?;
            if known {
                for (i, g) in guards.iter().enumerate() {
                    self.db()?.set_guard(i as u8 + 1, g)?;
                }
            } else {
                self.start_session();
            }
        }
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
        let mut s = Store::open(&db)?;
        s.set_device(&self.device.id);
        self.store = Ok(s);
        Ok(())
    }

    /// Remise à neuf : budget, profils, mots de passe, réglages, onglets, lien
    /// avec le partage. Une copie de sécurité est faite, sauf demande contraire.
    fn reset(&mut self, x: ResetArg) -> Result<()> {
        if self.store.is_ok() {
            self.store()?;
        }
        if crate::store::fold(&x.confirm) != RESET_WORDS {
            return Err(Error::field(
                "confirm",
                format!("Écrivez « {RESET_WORDS} » pour confirmer."),
            ));
        }
        let (backups, stamp) = (self.backups(), self.stamp());
        if self.store.is_ok() && !x.backups {
            backup::safety_copy(self.db()?, &backups, &stamp)?;
        }
        if let Some(link) = self.device.link.take() {
            if x.folder {
                sync::wipe_folder(&link)?;
            } else {
                sync::remove_own_file(&link, &self.device.id);
            }
        }
        if self.store.is_ok() {
            // Ferme la connexion avant de retirer le fichier (obligatoire sous Windows).
            self.store = Err("remise à zéro".into());
            std::fs::remove_file(paths::database(&self.dir))?;
        }
        if x.backups {
            for b in backup::list(&backups) {
                std::fs::remove_file(backups.join(b.name))?;
            }
        }
        self.device = Device::default();
        self.device.save(&self.dir)?;
        self.sync = sync::State::default();
        self.picked = None;
        self.forget_actions();
        self.set_aside()?;
        self.today_month();
        self.start_session();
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
        let hidden = self.hidden().unwrap_or_default();
        let share = self.share_view();
        let windows = self.windows();
        v["layout"] = json!({ "tabs": self.device.tabs, "windows": windows });
        match &self.store {
            Ok(s) => {
                let mut people = s.people()?;
                for (p, h) in people.iter_mut().zip(hidden) {
                    p.hidden = h;
                }
                v["people"] = out(people)?;
                v["settings"] = out(s.settings()?)?;
                v["session"] = json!(self.session);
                if self.session.is_some() {
                    v["months"] = out(s.months()?)?;
                    v["categories"] = out(s.categories()?)?;
                    v["undo"] = json!(self.undo.last().map(|a| &a.label));
                    v["redo"] = json!(self.redo.last().map(|a| &a.label));
                    v["share"] = share;
                }
            }
            Err(m) => v["broken"] = json!(m),
        }
        Ok(v)
    }

    fn share_view(&mut self) -> Value {
        let unsent = self.sync_unsent();
        let Some(link) = &self.device.link else {
            return Value::Null;
        };
        json!({
            "folder": link.folder.to_string_lossy(),
            "code": link.code,
            "person": link.person,
            "name": self.device.name,
            "last": self.sync.last,
            "unsent": unsent,
            "sending": self.sync.send,
            "sentAt": self.device.sent_at,
            "error": self.sync.error,
            "warning": self.sync.warning,
            "peers": self.device.peers,
            "conflicts": self.device.conflicts.iter().map(|c| json!({
                "id": c.id,
                "table": c.table,
                "mine": c.mine,
                "person": c.person,
                "kept": serde_json::from_str::<Value>(&c.kept).unwrap_or_default(),
                "lost": serde_json::from_str::<Value>(&c.lost).unwrap_or_default(),
            })).collect::<Vec<_>>(),
        })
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
            "backups" => {
                if self.store.is_ok() {
                    self.store()?;
                }
                return out(backup::list(&self.backups()));
            }
            "login" | "recover" | "logout" | "password" | "private" => {
                return self.session_command(cmd, a);
            }
            _ if cmd.starts_with("share_") => return self.share_command(cmd, a),
            "restore_local" => {
                let path = backup::local(&self.backups(), &args::<NameArg>(a)?.name)?;
                self.restore(&path)?;
                return Ok(Value::Null);
            }
            "reset" => {
                self.reset(args(a)?)?;
                return Ok(Value::Null);
            }
            // Disposition des onglets, propre à cet ordinateur.
            "tab_move" => {
                let x: TabArg = args(a)?;
                return out(self.move_tab(&x.page, &x.to, x.before.as_deref())?);
            }
            "tab_collect" => return out(self.collect_tabs(&args::<TabArg>(a)?.to)?),
            _ => {}
        }
        if cmd == "undo" || cmd == "redo" {
            return self.replay(cmd == "redo");
        }
        let hidden = self.hidden()?;
        let s = self.store()?;
        match cmd {
            "settings" => return out(s.set_settings(args(a)?)?),
            "people" => {
                let x: PeopleArg = args(a)?;
                return out(s.record(false, |s| s.set_people(x.people))?.0);
            }
            "month" => {
                let mut v = s.month_view(args::<MonthArg>(a)?.month.parse()?)?;
                let secret = secret_goals(s, hidden)?;
                v.ops.retain(|o| visible(o, hidden));
                v.savings.retain(|x| !secret.contains(&x.goal_id));
                v.missing
                    .retain(|m| !personal_kind(m.kind) || !hides(hidden, m.person));
                mask(&mut v.personal, hidden);
                return out(v);
            }
            "goals" => {
                let mut list = s.goals()?;
                list.retain(|g| !hides(hidden, g.owner));
                return out(list);
            }
            "history" => {
                let mut list = s.history()?;
                for h in &mut list {
                    mask(&mut h.personal, hidden);
                    h.personal_by_category.retain(|c| !hides(hidden, c.person));
                }
                return out(list);
            }
            "search" => {
                let mut list = s.search(&args(a)?)?;
                list.retain(|o| visible(o, hidden));
                return out(list);
            }
            _ => {}
        }
        // Tout le reste modifie le budget : enregistré d'un bloc, et annulable.
        let auto = cmd == "month_create" || cmd == "missing_add";
        let ((value, label, month), changes) = s.record(auto, |s| {
            let done = act(s, cmd, a)?;
            // Préparer un mois reconduit aussi les opérations privées.
            if !auto {
                s.check_hidden(hidden)?;
            }
            Ok(done)
        })?;
        if !changes.is_empty() {
            if auto {
                self.sync_prepared();
            }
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

    pub fn export_csv(&mut self, target: &Path) -> Result<()> {
        let hidden = self.hidden()?;
        backup::export_csv(self.store()?, target, hidden)
    }

    // --- Sessions -------------------------------------------------------------

    fn session_command(&mut self, cmd: &str, a: Value) -> Result<Value> {
        let x: SessionArg = args(a)?;
        match cmd {
            "login" => {
                let (_, code, _) = self.db()?.guard_of(x.person)?;
                if !code.is_empty() && self.session != Some(x.person) {
                    self.check_secret(
                        &x.password,
                        &code,
                        "password",
                        "Ce n'est pas le bon mot de passe.",
                    )?;
                }
                self.open_session(x.person)?;
            }
            // Mot de passe oublié : le code de secours l'efface.
            "recover" => {
                let (private, _, recovery) = self.db()?.guard_of(x.person)?;
                self.check_secret(
                    &secret::clean_code(&x.password),
                    &recovery,
                    "password",
                    "Ce n'est pas le bon code de secours.",
                )?;
                self.set_guard(x.person, (private, String::new(), String::new()))?;
                self.open_session(x.person)?;
            }
            "logout" => {
                self.forget_actions();
                self.session = None;
            }
            "private" => {
                let me = self.me()?;
                let (_, code, recovery) = self.db()?.guard_of(me)?;
                self.set_guard(me, (x.value, code, recovery))?;
            }
            _ => {
                let me = self.me()?;
                let (private, code, _) = self.db()?.guard_of(me)?;
                if !code.is_empty() {
                    self.check_secret(
                        &x.password,
                        &code,
                        "password",
                        "Ce n'est pas votre mot de passe actuel.",
                    )?;
                }
                if x.new.is_empty() {
                    self.set_guard(me, (private, String::new(), String::new()))?;
                    return Ok(Value::Null);
                }
                if x.new.chars().count() < 4 {
                    return Err(Error::field("new", "Quatre caractères au moins."));
                }
                let recovery = secret::new_code();
                let guard = (
                    private,
                    secret::hash(&x.new)?,
                    secret::hash(&secret::clean_code(&recovery))?,
                );
                self.set_guard(me, guard)?;
                return Ok(json!(recovery));
            }
        }
        Ok(Value::Null)
    }

    fn me(&self) -> Result<u8> {
        self.session
            .ok_or_else(|| Error::refused("Ouvrez d'abord une session."))
    }

    fn set_guard(&mut self, person: u8, guard: (bool, String, String)) -> Result<()> {
        self.db()?.record(false, |s| s.set_guard(person, &guard))?;
        // Rendre son budget privé doit le retirer du dossier tout de suite.
        self.sync_send();
        Ok(())
    }

    // --- Partage --------------------------------------------------------------

    fn share_command(&mut self, cmd: &str, a: Value) -> Result<Value> {
        let picked = |e: &Self| {
            e.picked
                .clone()
                .ok_or_else(|| Error::field("folder", "Choisissez un dossier."))
        };
        // Rejoindre est possible dès le premier démarrage, sans session.
        let fresh = self.db().and_then(|s| s.settings()).is_ok_and(|s| !s.ready);
        if !fresh {
            self.store()?;
        }
        let not_linked = |e: &Self| match e.device.link {
            Some(_) => Err(Error::refused("Cet ordinateur est déjà relié.")),
            None => Ok(()),
        };
        match cmd {
            "share_folder" => {
                let folder = picked(self)?;
                Ok(json!({ "folder": folder.to_string_lossy(), "exists": sync::exists(&folder) }))
            }
            "share_create" => {
                not_linked(self)?;
                let link = sync::create(&picked(self)?, self.me()?)?;
                self.sync = sync::State::default();
                self.device.link = Some(link);
                self.device.sent_stamp.clear();
                self.device.sent_at.clear();
                self.device.save(&self.dir)?;
                // Sans ce premier envoi, personne ne peut rejoindre.
                self.sync_send();
                Ok(Value::Null)
            }
            // Le code est-il bon, et qui trouve-t-on de l'autre côté ?
            "share_look" => {
                not_linked(self)?;
                let x: ShareArg = args(a)?;
                let link = sync::open(&picked(self)?, &x.code, 1)?;
                Ok(json!({ "people": sync::look(&link)? }))
            }
            "share_join" => {
                not_linked(self)?;
                let x: ShareArg = args(a)?;
                if !(1..=2).contains(&x.person) {
                    return Err(Error::field("person", "Dites qui vous êtes."));
                }
                let link = sync::open(&picked(self)?, &x.code, x.person)?;
                let stored = sync::password_of(&link, x.person)?;
                if !stored.is_empty() {
                    self.check_secret(
                        &x.password,
                        &stored,
                        "password",
                        "Ce n'est pas le bon mot de passe.",
                    )?;
                }
                let (backups, stamp) = (self.backups(), self.stamp());
                backup::safety_copy(self.db()?, &backups, &stamp)?;
                if let Err(e) = self.sync_join(link) {
                    // Rien n'est perdu : on remet ce qu'il y avait.
                    let copy = backup::safety_path(&backups, &stamp);
                    backup::load(self.db()?, &copy)?;
                    return Err(e);
                }
                let s = self.db()?;
                let settings = s.settings()?;
                s.set_settings(Settings {
                    ready: true,
                    ..settings
                })?;
                self.forget_actions();
                self.open_session(x.person)?;
                self.today_month();
                Ok(Value::Null)
            }
            "share_send" => {
                self.sync_send();
                Ok(Value::Null)
            }
            "share_stop" => {
                if let Some(link) = self.device.link.take() {
                    sync::remove_own_file(&link, &self.device.id);
                }
                self.device.peers.clear();
                self.device.conflicts.clear();
                self.sync = sync::State::default();
                self.device.save(&self.dir)?;
                Ok(Value::Null)
            }
            "share_rename" => {
                let x: ShareArg = args(a)?;
                let name: String = x.name.trim().chars().take(40).collect();
                if name.is_empty() {
                    return Err(Error::field("name", "Donnez un nom à cet ordinateur."));
                }
                self.device.name = name;
                self.device.save(&self.dir)?;
                self.sync_send();
                Ok(Value::Null)
            }
            // Modification croisée : garder ce qui l'est, ou prendre l'autre.
            "share_keep" | "share_swap" => {
                let x: ShareArg = args(a)?;
                let list = &self.device.conflicts;
                let c = list.iter().find(|c| c.id == x.id).cloned();
                let c = c.ok_or(Error::NotFound)?;
                self.device.conflicts.retain(|o| o.id != x.id);
                self.device.save(&self.dir)?;
                if cmd == "share_swap" {
                    let (((), label), changes) = self
                        .db()?
                        .record(false, |s| Ok((sync::swap(s, &c)?, sync::name_of(&c.lost))))?;
                    self.redo.clear();
                    self.undo.push(Action {
                        label: format!("autre version de « {label} »"),
                        month: None,
                        changes,
                    });
                }
                Ok(Value::Null)
            }
            _ => Err(Error::refused(format!("Commande inconnue : {cmd}"))),
        }
    }

    fn replay(&mut self, redo: bool) -> Result<Value> {
        self.store()?;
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

fn personal_kind(k: Kind) -> bool {
    matches!(k, Kind::Personnelle | Kind::RevenuPerso)
}

fn hides(hidden: [bool; 2], person: u8) -> bool {
    person > 0 && hidden[usize::from(person) - 1]
}

fn visible(o: &Op, hidden: [bool; 2]) -> bool {
    !personal_kind(o.kind) || !hides(hidden, o.person)
}

fn secret_goals(s: &Store, hidden: [bool; 2]) -> Result<Vec<i64>> {
    Ok(s.goals()?
        .iter()
        .filter(|g| hides(hidden, g.owner))
        .map(|g| g.id)
        .collect())
}

/// Un budget personnel privé ne laisse voir aucun montant.
fn mask(personal: &mut [Personal; 2], hidden: [bool; 2]) {
    for (p, h) in personal.iter_mut().zip(hidden) {
        if h {
            *p = Personal::default();
        }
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
