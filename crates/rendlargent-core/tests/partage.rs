//! Sessions et partage : plusieurs ordinateurs simulés autour d'un dossier.

use std::path::Path;
use std::sync::Mutex;

use rendlargent_core::api::{ApiError, Engine};
use rendlargent_core::{journal, sync};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Pc {
    e: Mutex<Engine>,
    dir: TempDir,
}

const M: &str = "2026-12";

impl Pc {
    fn new(day: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self {
            e: Mutex::new(Engine::open(dir.path(), Some(day.parse().unwrap()))),
            dir,
        }
    }

    fn reopen(self, day: &str) -> Self {
        let Self { e, dir } = self;
        drop(e);
        Self {
            e: Mutex::new(Engine::open(dir.path(), Some(day.parse().unwrap()))),
            dir,
        }
    }

    fn try_run(&self, cmd: &str, a: Value) -> Result<Value, ApiError> {
        self.e.lock().unwrap().dispatch(cmd, a)
    }

    fn run(&self, cmd: &str, a: Value) -> Value {
        self.try_run(cmd, a)
            .unwrap_or_else(|e| panic!("{cmd} : {e:?}"))
    }

    fn fails(&self, cmd: &str, a: Value) -> ApiError {
        self.try_run(cmd, a).expect_err(cmd)
    }

    fn boot(&self) -> Value {
        self.run("boot", json!({}))
    }

    fn month(&self, m: &str) -> Value {
        self.run("month", json!({ "month": m }))
    }

    /// Reçoit, et envoie s'il y a quelque chose à envoyer.
    fn sync(&self) -> bool {
        let mut e = self.e.lock().unwrap();
        if e.sync_unsent() {
            e.sync_send();
        }
        drop(e);
        sync::cycle(&self.e)
    }

    /// Un passage ordinaire, en arrière-plan : reçoit seulement.
    fn listen(&self) -> bool {
        sync::cycle(&self.e)
    }

    /// Notre fichier dans le dossier : contenu exact.
    fn parcel(&self, folder: &Path) -> Vec<u8> {
        let id = rendlargent_core::sync::Device::load(self.dir.path()).id;
        std::fs::read(folder.join(format!("pc-{id}.rendlargent-partage"))).unwrap()
    }

    fn cat(&self, kind: &str, name: &str) -> Value {
        self.boot()["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == kind && c["name"] == name)
            .unwrap()["id"]
            .clone()
    }

    fn op(
        &self,
        m: &str,
        kind: &str,
        cat: &str,
        person: u8,
        amount: &str,
        recurring: bool,
    ) -> Value {
        let family = if kind == "revenu_perso" {
            "revenu"
        } else {
            kind
        };
        self.run("op_save", json!({ "month": m, "kind": kind, "categoryId": self.cat(family, cat), "name": cat,
            "amount": amount, "date": format!("{m}-05"), "person": person, "recurring": recurring }))["id"].clone()
    }

    fn find(&self, m: &str, name: &str) -> Option<Value> {
        self.month(m)["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == name)
            .cloned()
    }

    /// Tout le contenu partageable, lu directement dans le fichier.
    fn dump(&self) -> Vec<String> {
        let c = rusqlite::Connection::open(self.dir.path().join("budget.db")).unwrap();
        let mut out = Vec::new();
        for t in journal::TABLES {
            let mut st = c
                .prepare(&format!(
                    "SELECT '{} ' || {} || ' ' || stamp FROM {}",
                    t.name,
                    t.json_sql(""),
                    t.name
                ))
                .unwrap();
            out.extend(
                st.query_map([], |r| r.get::<_, String>(0))
                    .unwrap()
                    .map(Result::unwrap),
            );
        }
        out.sort();
        out
    }

    /// Mêmes données des deux côtés ; sinon, seulement les lignes en désaccord.
    fn same(&self, other: &Pc, what: &str) {
        let (a, b) = (self.dump(), other.dump());
        let only = |x: &[String], y: &[String]| {
            x.iter()
                .filter(|l| !y.contains(l))
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert!(
            a == b,
            "{what}\n  ici : {:#?}\n  là-bas : {:#?}",
            only(&a, &b),
            only(&b, &a)
        );
    }

    /// Budget complet : profils, exemple du cahier des charges.
    fn example(day: &str) -> Self {
        let a = Self::new(day);
        a.run("people", json!({ "people": [{ "name": "Alex", "color": "bleu" }, { "name": "Camille", "color": "orange" }] }));
        a.run("settings", json!({ "me": 1, "ready": true }));
        let m = &day[..7];
        a.op(m, "revenu", "Salaire", 1, "2000", true);
        a.op(m, "revenu", "Salaire", 2, "1500", true);
        a.op(m, "commune", "Loyer", 1, "1360", true);
        a.op(m, "commune", "Internet", 2, "40", true);
        a.op(m, "personnelle", "Danse", 1, "200", true);
        a.op(m, "personnelle", "Salle de sport", 2, "30", true);
        a
    }

    fn pick(&self, folder: &Path) {
        self.e.lock().unwrap().set_picked(folder.to_path_buf());
    }

    fn share(&self, folder: &Path) -> String {
        self.pick(folder);
        self.run("share_create", json!({}));
        self.sync();
        self.boot()["share"]["code"].as_str().unwrap().to_string()
    }

    fn join(&self, folder: &Path, code: &str, person: u8) {
        self.pick(folder);
        self.run("share_join", json!({ "code": code, "person": person }));
        self.sync();
    }
}

/// Deux ordinateurs reliés : Alex a créé, Camille a rejoint.
fn pair(day: &str) -> (Pc, Pc, TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let a = Pc::example(day);
    let code = a.share(folder.path());
    let b = Pc::new(day);
    b.join(folder.path(), &code, 2);
    a.sync();
    (a, b, folder)
}

fn settle(pcs: &[&Pc]) {
    for _ in 0..4 {
        for p in pcs {
            p.sync();
        }
    }
    for p in pcs {
        let s = p.boot()["share"].clone();
        assert_eq!((&s["error"], &s["warning"]), (&json!(""), &json!("")));
        assert!(!p.sync(), "le partage doit finir par se calmer");
    }
}

#[test]
fn rejoindre_et_echanger() {
    let (a, b, _f) = pair("2026-12-22");
    assert_eq!(b.month(M)["couple"], a.month(M)["couple"]);
    assert_eq!(b.month(M)["couple"]["remaining"], 56000);
    let boot = b.boot();
    assert_eq!(
        (
            &boot["session"],
            &boot["settings"]["me"],
            &boot["settings"]["ready"]
        ),
        (&json!(2), &json!(2), &json!(true))
    );
    // Chacun saisit de son côté, en même temps.
    a.op(M, "commune", "Gaz", 1, "70", false);
    b.op(M, "commune", "Eau", 2, "35", false);
    b.run(
        "transfer_add",
        json!({ "month": M, "from": 2, "amount": "500", "date": "2026-12-22" }),
    );
    settle(&[&a, &b]);
    a.same(&b, "contenus différents");
    // 1 505 € au total, part de Camille 645 €, payé 75 €, viré 500 €.
    assert_eq!(a.month(M)["couple"]["remaining"], 7000);
    assert_eq!(a.boot()["share"]["peers"][0]["person"], 2);
    assert_eq!(a.boot()["share"]["conflicts"], json!([]));
}

#[test]
fn la_meme_ligne_modifiee_des_deux_cotes() {
    let (a, b, _f) = pair("2026-12-22");
    let rent = a.find(M, "Loyer").unwrap()["id"].clone();
    a.run("op_save", json!({ "id": rent, "amount": "1370" }));
    std::thread::sleep(std::time::Duration::from_millis(5));
    b.run("op_save", json!({ "id": rent, "amount": "1380" }));
    settle(&[&a, &b]);
    // La plus récente gagne partout, et quelqu'un est prévenu.
    assert_eq!(
        (
            a.find(M, "Loyer").unwrap()["amount"].clone(),
            b.find(M, "Loyer").unwrap()["amount"].clone()
        ),
        (json!(138000), json!(138000))
    );
    let told: Vec<(&Pc, Value)> = [&a, &b]
        .into_iter()
        .flat_map(|p| {
            p.boot()["share"]["conflicts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| (p, c.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(!told.is_empty(), "une modification croisée est signalée");
    let (who, c) = &told[0];
    assert_eq!(
        (&c["kept"]["amount"], &c["lost"]["amount"]),
        (&json!(138000), &json!(137000))
    );
    // On peut reprendre l'autre version ; elle repart chez les deux.
    who.run("share_swap", json!({ "id": c["id"] }));
    settle(&[&a, &b]);
    assert_eq!(a.find(M, "Loyer").unwrap()["amount"], 137000);
    a.same(&b, "contenus différents");
}

#[test]
fn des_modifications_qui_se_suivent_ne_sont_pas_un_conflit() {
    let (a, b, _f) = pair("2026-12-22");
    let rent = a.find(M, "Loyer").unwrap()["id"].clone();
    for i in 0..4 {
        a.run(
            "op_save",
            json!({ "id": rent, "amount": format!("{}", 1000 + i) }),
        );
        settle(&[&a, &b]);
        b.run(
            "op_save",
            json!({ "id": rent, "amount": format!("{}", 2000 + i) }),
        );
        settle(&[&a, &b]);
    }
    for p in [&a, &b] {
        assert_eq!(p.boot()["share"]["conflicts"], json!([]));
        assert_eq!(p.find(M, "Loyer").unwrap()["amount"], 200300);
    }
}

#[test]
fn le_nouveau_mois_prepare_des_deux_cotes() {
    let (a, b, _f) = pair("2026-12-22");
    // Alex corrige le loyer en décembre ; Camille ne le sait pas encore.
    let rent = a.find(M, "Loyer").unwrap()["id"].clone();
    a.run("op_save", json!({ "id": rent, "amount": "1400" }));
    let (a, b) = (a.reopen("2027-01-02"), b.reopen("2027-01-02"));
    assert_eq!(b.find("2027-01", "Loyer").unwrap()["amount"], 136000);
    settle(&[&a, &b]);
    for p in [&a, &b] {
        assert_eq!(
            p.month("2027-01")["ops"].as_array().unwrap().len(),
            6,
            "aucun doublon"
        );
        assert_eq!(
            p.find("2027-01", "Loyer").unwrap()["amount"],
            140000,
            "la correction d'Alex l'emporte"
        );
        assert_eq!(p.boot()["share"]["conflicts"], json!([]));
    }
    a.same(&b, "contenus différents");
}

#[test]
fn une_recurrence_arretee_ne_revient_pas_par_l_autre() {
    let (a, b, _f) = pair("2026-12-22");
    let net = a.find(M, "Internet").unwrap()["id"].clone();
    a.run("op_delete", json!({ "id": net, "mode": "suite" }));
    // Janvier commence chez les deux avant tout échange.
    let (a, b) = (a.reopen("2027-01-02"), b.reopen("2027-01-02"));
    assert!(a.find("2027-01", "Internet").is_none() && b.find("2027-01", "Internet").is_some());
    settle(&[&a, &b]);
    for p in [&a, &b] {
        assert!(p.find("2027-01", "Internet").is_none());
        assert!(p.find(M, "Internet").is_none());
    }
    a.same(&b, "contenus différents");
}

#[test]
fn budget_personnel_prive() {
    let (a, b, f) = pair("2026-12-22");
    assert_eq!(
        b.month(M)["personal"][0]["expenses"],
        20000,
        "partagé au départ"
    );
    a.run("private", json!({ "value": true }));
    a.op(M, "revenu_perso", "Primes", 1, "777", false);
    let g = a.run("goal_save", json!({ "name": "Surprise", "owner": 1 }));
    a.run(
        "saving_add",
        json!({ "goalId": g["id"], "month": M, "person": 1, "amount": "50", "date": "2026-12-02" }),
    );
    settle(&[&a, &b]);
    // Chez Camille : plus rien, même dans le fichier de la base.
    assert_eq!(b.boot()["people"][0]["hidden"], true);
    let v = b.month(M);
    assert_eq!(v["personal"][0]["income"], 0);
    assert!(b.find(M, "Danse").is_none());
    assert_eq!(b.run("goals", json!({})), json!([]));
    assert!(
        !b.dump()
            .iter()
            .any(|l| l.contains("\"name\":\"Danse\",\"amount\"")
                || l.contains("Surprise")
                || l.contains("77700"))
    );
    // Le budget commun, lui, est intact et complet.
    assert_eq!(v["couple"], a.month(M)["couple"]);
    // Camille ne peut rien y écrire.
    let cat = b.cat("personnelle", "Danse");
    let e = b.fails("op_save", json!({ "month": M, "kind": "personnelle", "categoryId": cat, "amount": "1", "date": "2026-12-01", "person": 1 }));
    assert!(e.message.contains("privé"));
    // Alex garde tout, y compris le mois suivant.
    let (a, b) = (a.reopen("2027-01-02"), b.reopen("2027-01-02"));
    settle(&[&a, &b]);
    assert_eq!(a.month("2027-01")["personal"][0]["expenses"], 20000);
    assert!(b.find("2027-01", "Danse").is_none());
    // Il change d'avis : tout revient.
    a.run("private", json!({ "value": false }));
    settle(&[&a, &b]);
    assert_eq!(b.month(M)["personal"], a.month(M)["personal"]);
    a.same(&b, "contenus différents");
    drop(f);
}

#[test]
fn les_fichiers_du_dossier_sont_illisibles_sans_le_code() {
    let (a, _b, f) = pair("2026-12-22");
    a.op(M, "commune", "Gaz", 1, "70", false);
    a.sync();
    let mut n = 0;
    for e in std::fs::read_dir(f.path()).unwrap().flatten() {
        let bytes = std::fs::read(e.path()).unwrap();
        let text = String::from_utf8_lossy(&bytes).to_string();
        for w in ["Alex", "Camille", "Loyer", "136000"] {
            assert!(!text.contains(w), "{w} lisible dans {:?}", e.file_name());
        }
        n += 1;
    }
    assert_eq!(n, 3, "le foyer et un fichier par ordinateur");
    let c = Pc::new("2026-12-22");
    c.pick(f.path());
    assert!(
        c.fails("share_look", json!({ "code": "AAAA-BBBB-CCCC-DDDD" }))
            .fields["code"]
            .is_string()
    );
    assert!(c.fails("share_look", json!({ "code": "AAAA" })).fields["code"].is_string());
}

#[test]
fn fichiers_abimes_ou_absents() {
    let (a, b, f) = pair("2026-12-22");
    let before = b.dump();
    let file = std::fs::read_dir(f.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            let id = rendlargent_core::sync::Device::load(a.dir.path()).id;
            p.file_name().unwrap().to_string_lossy().contains(&id)
        })
        .unwrap();
    a.op(M, "commune", "Gaz", 1, "70", false);
    a.sync();
    let whole = std::fs::read(&file).unwrap();
    // iCloud n'a encore copié qu'un morceau.
    for bytes in [
        &whole[..whole.len() / 2],
        &whole[..0],
        b"RLPART1\nn'importe quoi",
    ] {
        std::fs::write(&file, bytes).unwrap();
        b.sync();
        assert_eq!(b.dump(), before, "rien n'est touché");
        assert!(
            b.boot()["share"]["warning"]
                .as_str()
                .unwrap()
                .contains("arrivée")
        );
    }
    std::fs::write(&file, &whole).unwrap();
    b.sync();
    assert!(b.find(M, "Gaz").is_some());
    assert_eq!(b.boot()["share"]["warning"], "");
    // Le dossier disparaît : on continue à travailler, et on le dit.
    let away = f.path().with_extension("ailleurs");
    std::fs::rename(f.path(), &away).unwrap();
    b.op(M, "commune", "Eau", 2, "20", false);
    assert!(b.sync(), "l'écran est prévenu");
    assert!(
        b.boot()["share"]["error"]
            .as_str()
            .unwrap()
            .contains("introuvable")
    );
    std::fs::rename(&away, f.path()).unwrap();
    settle(&[&a, &b]);
    assert!(
        a.find(M, "Eau").is_some(),
        "la saisie faite pendant la coupure arrive"
    );
}

#[test]
fn restaurer_une_sauvegarde_vaut_pour_les_deux() {
    let (a, b, _f) = pair("2026-12-22");
    let file = a.dir.path().join("x.rendlargent");
    rendlargent_core::backup::export(a.e.lock().unwrap().store().unwrap(), &file).unwrap();
    let before = a.month(M);
    let rent = a.find(M, "Loyer").unwrap()["id"].clone();
    b.run("op_save", json!({ "id": rent, "amount": "1" }));
    b.op(M, "commune", "Gaz", 1, "70", false);
    settle(&[&a, &b]);
    a.e.lock().unwrap().restore(&file).unwrap();
    settle(&[&a, &b]);
    for p in [&a, &b] {
        assert_eq!(p.month(M)["ops"], before["ops"]);
        assert_eq!(p.month(M)["couple"], before["couple"]);
    }
    a.same(&b, "contenus différents");
}

#[test]
fn annuler_n_ecrase_pas_l_autre() {
    let (a, b, _f) = pair("2026-12-22");
    let rent = a.find(M, "Loyer").unwrap()["id"].clone();
    a.run("op_save", json!({ "id": rent, "amount": "1400" }));
    settle(&[&a, &b]);
    b.run("op_save", json!({ "id": rent, "amount": "1500" }));
    settle(&[&a, &b]);
    assert!(a.fails("undo", json!({})).message.contains("entre-temps"));
    assert_eq!(a.find(M, "Loyer").unwrap()["amount"], 150000);
}

#[test]
fn arreter_le_partage() {
    let (a, b, f) = pair("2026-12-22");
    b.run("share_stop", json!({}));
    assert_eq!(b.boot()["share"], Value::Null);
    assert_eq!(
        b.month(M)["couple"]["remaining"],
        56000,
        "les données restent"
    );
    settle(&[&a]);
    assert_eq!(a.boot()["share"]["peers"], json!([]));
    // On peut revenir.
    let code = a.boot()["share"]["code"].as_str().unwrap().to_string();
    a.op(M, "commune", "Gaz", 1, "70", false);
    a.sync();
    b.join(f.path(), &code, 2);
    assert!(b.find(M, "Gaz").is_some());
    // Un dossier déjà partagé n'est jamais écrasé.
    let c = Pc::example("2026-12-22");
    c.pick(f.path());
    assert!(c.fails("share_create", json!({})).message.contains("déjà"));
}

#[test]
fn rejoindre_un_dossier_encore_vide_ne_perd_rien() {
    let f = tempfile::tempdir().unwrap();
    let a = Pc::example("2026-12-22");
    a.pick(f.path());
    a.run("share_create", json!({}));
    let code = a.boot()["share"]["code"].clone();
    let b = Pc::example("2026-12-22");
    let before = b.month(M);
    b.pick(f.path());
    assert!(
        b.fails("share_join", json!({ "code": code, "person": 2 }))
            .message
            .contains("pour l'instant")
    );
    assert_eq!(b.month(M), before);
}

#[test]
fn sessions_et_mots_de_passe() {
    let a = Pc::example("2026-12-22");
    assert!(a.fails("password", json!({ "new": "abc" })).fields["new"].is_string());
    let rescue = a.run("password", json!({ "new": "chat noir" }));
    a.run("private", json!({ "value": true }));
    // Au démarrage, plus rien n'est lisible sans choisir sa session.
    let a = a.reopen("2026-12-23");
    let boot = a.boot();
    assert_eq!(boot["session"], Value::Null);
    assert_eq!(boot["people"][0]["protected"], true);
    assert!(boot["categories"].is_null() && boot["months"].is_null());
    for (cmd, x) in [
        ("month", json!({ "month": M })),
        ("history", json!({})),
        ("search", json!({})),
        ("goals", json!({})),
        ("undo", json!({})),
        ("op_delete", json!({ "id": 1 })),
        ("backups", json!({})),
        ("reset", json!({})),
        ("settings", json!({})),
        ("private", json!({ "value": false })),
        ("share_create", json!({})),
    ] {
        assert!(a.fails(cmd, x).message.contains("session"), "{cmd}");
    }
    assert!(
        a.e.lock().unwrap().store().is_err(),
        "ni sauvegarde, ni export"
    );
    assert!(
        a.fails("login", json!({ "person": 1, "password": "chat" }))
            .fields["password"]
            .is_string()
    );
    // Camille n'a pas de mot de passe : elle entre, sans voir le budget d'Alex.
    a.run("login", json!({ "person": 2 }));
    assert_eq!(a.boot()["people"][0]["hidden"], true);
    let v = a.month(M);
    assert_eq!(
        (&v["personal"][0]["expenses"], &v["personal"][1]["expenses"]),
        (&json!(0), &json!(3000))
    );
    assert_eq!(v["couple"]["remaining"], 56000);
    assert!(
        a.run("search", json!({ "text": "danse" }))
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(a.run("history", json!({}))[0]["personal"][0]["income"], 0);
    let csv = a.dir.path().join("x.csv");
    a.e.lock().unwrap().export_csv(&csv).unwrap();
    assert!(!std::fs::read_to_string(&csv).unwrap().contains("Danse"));
    // Alex revient avec son mot de passe et retrouve tout.
    a.run("login", json!({ "person": 1, "password": "chat noir" }));
    assert_eq!(a.month(M)["personal"][0]["expenses"], 20000);
    // Mot de passe oublié.
    a.run("logout", json!({}));
    assert!(
        a.fails(
            "recover",
            json!({ "person": 1, "password": "AAAA-AAAA-AAAA-AAAA" })
        )
        .fields["password"]
            .is_string()
    );
    a.run(
        "recover",
        json!({ "person": 1, "password": rescue.as_str().unwrap().to_lowercase() }),
    );
    assert_eq!(a.boot()["people"][0]["protected"], false);
    assert_eq!(a.reopen("2026-12-24").boot()["session"], 1);
}

#[test]
fn trop_d_essais() {
    let a = Pc::example("2026-12-22");
    a.run("password", json!({ "new": "secret" }));
    a.run("logout", json!({}));
    for _ in 0..5 {
        a.fails("login", json!({ "person": 1, "password": "non" }));
    }
    let e = a.fails("login", json!({ "person": 1, "password": "secret" }));
    assert!(e.fields["password"].as_str().unwrap().contains("Trop"));
}

#[test]
fn une_vieille_sauvegarde_ne_retire_pas_le_mot_de_passe() {
    let a = Pc::example("2026-12-22");
    let file = a.dir.path().join("x.rendlargent");
    rendlargent_core::backup::export(a.e.lock().unwrap().store().unwrap(), &file).unwrap();
    a.run("password", json!({ "new": "secret" }));
    a.run("private", json!({ "value": true }));
    a.run("login", json!({ "person": 2 }));
    a.e.lock().unwrap().restore(&file).unwrap();
    let p = &a.boot()["people"][0];
    assert_eq!(
        (&p["protected"], &p["private"], &p["hidden"]),
        (&json!(true), &json!(true), &json!(true))
    );
}

#[test]
fn mot_de_passe_partage() {
    let folder = tempfile::tempdir().unwrap();
    let a = Pc::example("2026-12-22");
    a.run("login", json!({ "person": 2 }));
    a.run("password", json!({ "new": "camille!" }));
    a.run("login", json!({ "person": 1 }));
    let code = a.share(folder.path());
    let b = Pc::new("2026-12-22");
    b.pick(folder.path());
    let look = b.run("share_look", json!({ "code": code }));
    assert_eq!(look["people"][1]["protected"], true);
    assert!(
        b.fails("share_join", json!({ "code": code, "person": 2 }))
            .fields["password"]
            .is_string()
    );
    b.run(
        "share_join",
        json!({ "code": code, "person": 2, "password": "camille!" }),
    );
    // Chez Alex, sans mot de passe, la session s'ouvre toute seule.
    assert_eq!(a.reopen("2026-12-23").boot()["session"], 1);
    assert_eq!(b.reopen("2026-12-23").boot()["session"], Value::Null);
}

/// Trois ordinateurs, des centaines d'actions au hasard, des échanges au hasard :
/// à la fin, tout le monde a exactement la même chose.
#[test]
fn convergence_au_hasard() {
    for round in 0..6u64 {
        let folder = tempfile::tempdir().unwrap();
        let a = Pc::example("2026-12-22");
        let code = a.share(folder.path());
        let (b, c) = (Pc::new("2026-12-22"), Pc::new("2026-12-22"));
        b.join(folder.path(), &code, 2);
        c.join(folder.path(), &code, 1);
        let mut pcs = [a, b, c];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(round + 1);
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let kinds = [
            ("commune", "Gaz"),
            ("personnelle", "Danse"),
            ("revenu", "APL"),
            ("revenu_perso", "Primes"),
        ];
        let mut accepted = 0;
        for step in 0..240 {
            let i = next(3);
            if step % 80 == 79 {
                // Un nouveau mois commence, pas forcément au même moment.
                let day = ["2027-01-03", "2027-02-03", "2027-03-03"][step / 80];
                pcs = pcs.map(|p| p.reopen(day));
            }
            let p = &pcs[i];
            let months: Vec<String> = p.boot()["months"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["id"].as_str().unwrap().into())
                .collect();
            let m = &months[next(months.len())];
            let ops = p.month(m)["ops"].as_array().unwrap().clone();
            let one = (!ops.is_empty()).then(|| ops[next(ops.len())]["id"].clone());
            // Refusées parfois (mois clôturé…) : c'est normal.
            let done = match next(12) {
                0..=2 => {
                    let (k, n) = kinds[next(4)];
                    let family = if k == "revenu_perso" { "revenu" } else { k };
                    p.try_run("op_save", json!({ "month": m, "kind": k, "categoryId": p.cat(family, n), "name": n,
                        "amount": next(500).to_string(), "date": format!("{m}-0{}", 1 + next(9)), "person": 1 + next(2), "recurring": next(2) == 0 }))
                }
                3 | 4 => p.try_run("op_save", json!({ "id": one, "amount": next(900).to_string() })),
                5 => p.try_run("op_save", json!({ "id": one, "recurring": next(2) == 0 })),
                6 => p.try_run("op_delete", json!({ "id": one, "mode": if next(2) == 0 { "seul" } else { "suite" } })),
                7 => p.try_run("transfer_add", json!({ "month": m, "from": 1 + next(2), "amount": "12", "date": "2026-12-20" })),
                8 => p.try_run(if next(3) == 0 { "month_close" } else { "month_reopen" }, json!({ "month": m })),
                9 => p.try_run(if next(3) == 0 { "redo" } else { "undo" }, json!({})),
                10 => p.try_run("counted", json!({ "month": m, "categoryId": p.cat("revenu", "APL"), "counted": next(2) == 0 })),
                _ => p.try_run("category_save", json!({ "kind": "commune", "name": format!("C{}", next(6)) })),
            };
            accepted += usize::from(done.is_ok());
            if next(3) == 0 {
                pcs[next(3)].sync();
            }
        }
        for _ in 0..6 {
            pcs.iter().for_each(|p| {
                p.sync();
            });
        }
        settle(&[&pcs[0], &pcs[1], &pcs[2]]);
        pcs[0].same(&pcs[1], &format!("tour {round}"));
        pcs[1].same(&pcs[2], &format!("tour {round}"));
        assert_eq!(
            pcs[0].run("history", json!({})),
            pcs[1].run("history", json!({}))
        );
        eprintln!(
            "tour {round} : {accepted} actions, {} lignes",
            pcs[0].dump().len()
        );
        assert!(accepted > 150, "les actions ont bien eu lieu : {accepted}");
        // Et la base reste saine.
        pcs[0].e.lock().unwrap().daily_backup(true).unwrap();
        // Une récurrence n'a jamais deux opérations dans un mois.
        let c = rusqlite::Connection::open(pcs[0].dir.path().join("budget.db")).unwrap();
        let twice: i64 = c.query_row("SELECT count(*) FROM (SELECT 1 FROM ops WHERE deleted = 0 AND series_id IS NOT NULL GROUP BY series_id, month HAVING count(*) > 1)", [], |r| r.get(0)).unwrap();
        assert_eq!(twice, 0);
    }
}

#[test]
fn rien_ne_part_sans_le_demander() {
    let (a, b, f) = pair("2026-12-22");
    settle(&[&a, &b]);
    let before = a.parcel(f.path());
    assert_eq!(a.boot()["share"]["unsent"], false);
    // Dix saisies, vingt passages : le fichier n'est pas touché.
    for i in 0..10 {
        a.op(M, "commune", "Gaz", 1, &format!("{i}"), false);
        a.listen();
        a.listen();
    }
    assert_eq!(a.parcel(f.path()), before, "aucun envoi");
    assert_eq!(a.boot()["share"]["unsent"], true);
    b.listen();
    assert!(b.find(M, "Gaz").is_none());
    // Un clic, un seul envoi.
    a.run("share_send", json!({}));
    assert_eq!(a.boot()["share"]["sending"], true);
    assert!(a.listen(), "l'écran est rafraîchi");
    let share = a.boot()["share"].clone();
    assert_eq!(
        (&share["unsent"], &share["sending"]),
        (&json!(false), &json!(false))
    );
    let sent = a.parcel(f.path());
    assert_ne!(sent, before);
    a.listen();
    assert_eq!(a.parcel(f.path()), sent, "pas de second envoi");
    b.listen();
    assert!(b.find(M, "Gaz").is_some());
    // Recevoir n'est pas une modification à envoyer.
    assert_eq!(b.boot()["share"]["unsent"], false);
}

#[test]
fn fermer_envoie_ce_qui_reste() {
    let (a, b, f) = pair("2026-12-22");
    settle(&[&a, &b]);
    let before = a.parcel(f.path());
    a.e.lock().unwrap().sync_farewell().unwrap();
    assert_eq!(
        a.parcel(f.path()),
        before,
        "rien à envoyer : rien n'est écrit"
    );
    a.op(M, "commune", "Gaz", 1, "70", false);
    // Dossier absent : la fermeture prévient, et rien n'est perdu.
    let away = f.path().with_extension("ailleurs");
    std::fs::rename(f.path(), &away).unwrap();
    assert!(a.e.lock().unwrap().sync_farewell().is_err());
    assert_eq!(a.boot()["share"]["unsent"], true);
    std::fs::rename(&away, f.path()).unwrap();
    a.e.lock().unwrap().sync_farewell().unwrap();
    b.listen();
    assert!(b.find(M, "Gaz").is_some());
    // Arrêt brutal : l'envoi se fait au démarrage suivant.
    a.op(M, "commune", "Eau", 1, "35", false);
    let a = a.reopen("2026-12-23");
    assert_eq!(a.boot()["share"]["sending"], true);
    a.listen();
    b.listen();
    assert!(b.find(M, "Eau").is_some());
    assert_eq!(a.boot()["share"]["unsent"], false);
}

#[test]
fn le_budget_prive_quitte_le_dossier_aussitot() {
    let (a, b, _f) = pair("2026-12-22");
    settle(&[&a, &b]);
    a.run("private", json!({ "value": true }));
    a.listen();
    b.listen();
    assert!(b.find(M, "Danse").is_none());
    // Une saisie privée n'a rien à envoyer.
    a.op(M, "personnelle", "Danse", 1, "12", false);
    assert_eq!(a.boot()["share"]["unsent"], false);
}

#[test]
fn remise_a_neuf_avec_partage() {
    let (a, b, f) = pair("2026-12-22");
    a.run("tab_move", json!({ "page": "perso", "to": "new" }));
    assert!(a.fails("reset", json!({ "confirm": "oui" })).fields["confirm"].is_string());
    assert!(
        a.find(M, "Loyer").is_some(),
        "rien n'est effacé sans la phrase"
    );
    a.run("reset", json!({ "confirm": " Tout Effacer " }));
    let boot = a.boot();
    assert_eq!(
        (&boot["share"], &boot["settings"]["ready"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(
        boot["layout"],
        json!({ "tabs": ["couple", "perso", "ensemble", "epargne"], "windows": {} })
    );
    assert_eq!(boot["people"][0]["name"], "Personne 1");
    assert_eq!(
        a.run("backups", json!({}))
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["kind"] == "avant")
            .count(),
        1
    );
    // L'autre ordinateur garde tout, et l'on peut encore le rejoindre.
    settle(&[&b]);
    assert_eq!(b.month(M)["couple"]["remaining"], 56000);
    let code = b.boot()["share"]["code"].as_str().unwrap().to_string();
    a.join(f.path(), &code, 1);
    assert_eq!(a.month(M)["couple"]["remaining"], 56000);
    // En vidant aussi le dossier et les copies, il ne reste rien nulle part.
    std::fs::write(f.path().join("photo.jpg"), b"x").unwrap();
    a.run(
        "reset",
        json!({ "confirm": "tout effacer", "backups": true, "folder": true }),
    );
    assert_eq!(a.run("backups", json!({})), json!([]));
    let left: Vec<String> = std::fs::read_dir(f.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into())
        .collect();
    assert_eq!(
        left,
        ["photo.jpg"],
        "les autres fichiers du dossier ne sont pas touchés"
    );
    a.run("people", json!({ "people": [{ "name": "Alex", "color": "bleu" }, { "name": "Camille", "color": "orange" }] }));
    a.share(f.path());
}

#[test]
fn disposition_des_onglets() {
    let a = Pc::example("2026-12-22");
    let go = |page: &str, to: &str, before: Value| {
        a.run(
            "tab_move",
            json!({ "page": page, "to": to, "before": before }),
        )
    };
    let layout = |a: &Pc| a.boot()["layout"].clone();
    // Deux onglets détachés, puis réunis dans l'ordre voulu.
    assert_eq!(go("ensemble", "new", Value::Null), "1");
    assert_eq!(go("epargne", "new", Value::Null), "2");
    assert_eq!(go("epargne", "1", json!("ensemble")), "1");
    assert_eq!(
        layout(&a)["windows"],
        json!({ "1": ["epargne", "ensemble"] })
    );
    // La fenêtre principale garde toujours un onglet.
    go("perso", "1", Value::Null);
    assert!(
        a.fails("tab_move", json!({ "page": "couple", "to": "1" }))
            .message
            .contains("au moins un")
    );
    assert!(
        a.fails("tab_move", json!({ "page": "couple", "to": "9" }))
            .message
            .contains("n'existe plus")
    );
    let before = layout(&a);
    let a = a.reopen("2026-12-23");
    assert_eq!(layout(&a), before, "retrouvée au démarrage");
    // Tout remettre d'un coup : chacun retrouve sa place.
    a.run("tab_collect", json!({ "to": "1" }));
    assert_eq!(
        layout(&a),
        json!({ "tabs": ["couple", "perso", "ensemble", "epargne"], "windows": {} })
    );
    a.run(
        "tab_move",
        json!({ "page": "epargne", "to": "main", "before": "couple" }),
    );
    assert_eq!(
        layout(&a)["tabs"],
        json!(["epargne", "couple", "perso", "ensemble"])
    );
}

#[test]
fn commencer_un_mois_est_une_modification() {
    let (a, b, _f) = pair("2026-12-22");
    settle(&[&a, &b]);
    a.run("month_create", json!({ "month": "2027-01" }));
    assert_eq!(a.boot()["share"]["unsent"], true);
    a.run("share_send", json!({}));
    a.listen();
    b.listen();
    assert_eq!(b.month("2027-01")["ops"].as_array().unwrap().len(), 6);
    assert_eq!(a.boot()["share"]["unsent"], false);
}

/// Sans aucun clic : au changement de mois, les deux ordinateurs s'accordent
/// d'eux-mêmes, puis se taisent.
#[test]
fn le_changement_de_mois_se_regle_seul() {
    let (a, b, f) = pair("2026-12-22");
    let net = a.find(M, "Internet").unwrap()["id"].clone();
    a.run("op_delete", json!({ "id": net, "mode": "suite" }));
    a.run("share_send", json!({}));
    a.listen();
    let (a, b) = (a.reopen("2027-01-02"), b.reopen("2027-01-02"));
    for _ in 0..4 {
        b.listen();
        a.listen();
    }
    a.same(&b, "après le changement de mois");
    let (x, y) = (a.parcel(f.path()), b.parcel(f.path()));
    for _ in 0..5 {
        a.listen();
        b.listen();
    }
    assert_eq!(
        (a.parcel(f.path()), b.parcel(f.path())),
        (x, y),
        "plus aucun envoi"
    );
}
