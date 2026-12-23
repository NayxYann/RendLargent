//! Scénarios du cahier des charges, joués par la même porte d'entrée que
//! l'interface.

use rendlargent_core::api::{ApiError, Engine};
use serde_json::{Value, json};
use tempfile::TempDir;

struct App {
    e: Engine,
    dir: TempDir,
}

impl App {
    fn at(day: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::open(dir.path(), Some(day.parse().unwrap()));
        Self { e, dir }
    }

    /// Fermer puis rouvrir l'application, un autre jour.
    fn reopen(self, day: &str) -> Self {
        let Self { e, dir } = self;
        drop(e);
        let e = Engine::open(dir.path(), Some(day.parse().unwrap()));
        Self { e, dir }
    }

    fn run(&mut self, cmd: &str, a: Value) -> Value {
        self.e
            .dispatch(cmd, a)
            .unwrap_or_else(|e| panic!("{cmd} : {e:?}"))
    }

    fn fails(&mut self, cmd: &str, a: Value) -> ApiError {
        self.e.dispatch(cmd, a).expect_err(cmd)
    }

    fn cat(&mut self, kind: &str, name: &str) -> i64 {
        let b = self.run("boot", json!({}));
        b["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == kind && c["name"] == name)
            .unwrap_or_else(|| panic!("catégorie {name}"))["id"]
            .as_i64()
            .unwrap()
    }

    fn op(
        &mut self,
        month: &str,
        kind: &str,
        cat: &str,
        person: u8,
        amount: &str,
        recurring: bool,
    ) -> i64 {
        let family = if kind == "revenu_perso" {
            "revenu"
        } else {
            kind
        };
        let category = self.cat(family, cat);
        self.run(
            "op_save",
            json!({ "month": month, "kind": kind, "categoryId": category, "name": cat,
                    "amount": amount, "date": format!("{month}-05"), "person": person,
                    "recurring": recurring }),
        )["id"]
            .as_i64()
            .unwrap()
    }

    fn month(&mut self, m: &str) -> Value {
        self.run("month", json!({ "month": m }))
    }

    /// L'exemple du cahier des charges.
    fn example(day: &str) -> (Self, String) {
        let mut a = Self::at(day);
        let m = day[..7].to_string();
        a.op(&m, "revenu", "Salaire", 1, "2000", true);
        a.op(&m, "revenu", "Salaire", 2, "1500", true);
        a.op(&m, "commune", "Loyer", 1, "1360", true);
        a.op(&m, "commune", "Internet", 2, "40", true);
        a.op(&m, "personnelle", "Danse", 1, "200", true);
        (a, m)
    }
}

fn names(v: &Value) -> Vec<String> {
    v["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn exemple_complet() {
    let (mut a, m) = App::example("2026-12-22");
    let v = a.month(&m);
    let c = &v["couple"];
    assert_eq!(c["percent"], json!([5714, 4286]));
    assert_eq!(c["share"], json!([80000, 60000]));
    assert_eq!(c["paid"], json!([136000, 4000]));
    assert_eq!(c["remaining"], 56000);
    let p = &v["personal"][0];
    assert_eq!(
        (&p["income"], &p["share"], &p["expenses"], &p["rest"]),
        (&json!(200000), &json!(80000), &json!(20000), &json!(100000))
    );
}

#[test]
fn les_revenus_changent() {
    let (mut a, m) = App::example("2026-12-22");
    let salary = a.month(&m)["ops"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "revenu" && o["person"] == 2)
        .unwrap()["id"]
        .clone();
    a.run("op_save", json!({ "id": salary, "amount": "2 000,00 €" }));
    let c = a.month(&m)["couple"].clone();
    assert_eq!(c["percent"], json!([5000, 5000]));
    assert_eq!(c["share"], json!([70000, 70000]));
    assert_eq!(c["remaining"], 66000);
}

#[test]
fn apl_incluses_ou_non() {
    let (mut a, m) = App::example("2026-12-22");
    a.op(&m, "revenu", "APL", 2, "500", false);
    assert_eq!(a.month(&m)["couple"]["percent"], json!([5000, 5000]));
    let apl = a.cat("revenu", "APL");
    a.run(
        "counted",
        json!({ "month": m, "categoryId": apl, "counted": false }),
    );
    let v = a.month(&m);
    assert_eq!(v["couple"]["share"], json!([80000, 60000]));
    // Exclues du calcul, elles restent un revenu.
    assert_eq!(v["couple"]["income"], json!([200000, 200000]));
    assert_eq!(v["personal"][1]["income"], 200000);
    // Le choix suit au mois suivant, sans toucher aux autres mois.
    a.run("month_create", json!({ "month": "2027-01" }));
    assert!(
        !a.month("2027-01")["counted"]
            .as_array()
            .unwrap()
            .contains(&json!(apl))
    );
    a.run(
        "counted",
        json!({ "month": "2027-01", "categoryId": apl, "counted": true }),
    );
    assert!(
        !a.month(&m)["counted"]
            .as_array()
            .unwrap()
            .contains(&json!(apl))
    );
}

#[test]
fn chacun_avance_plus_que_sa_part() {
    let mut a = App::at("2026-12-22");
    let m = "2026-12";
    a.op(m, "revenu", "Salaire", 1, "2000", false);
    a.op(m, "revenu", "Salaire", 2, "1500", false);
    a.op(m, "commune", "Loyer", 2, "1000", false);
    a.op(m, "commune", "Gaz", 1, "400", false);
    // Part de 1 : 800, payé 400 → 1 doit 400 à 2.
    assert_eq!(a.month(m)["couple"]["remaining"], -40000);
    // Le reste disponible ne dépend pas de qui a payé.
    assert_eq!(a.month(m)["personal"][0]["rest"], 120000);
    assert_eq!(a.month(m)["personal"][1]["rest"], 90000);
}

#[test]
fn virement_puis_correction() {
    let (mut a, m) = App::example("2026-12-22");
    let before = a.month(&m);
    a.run(
        "transfer_add",
        json!({ "month": m, "from": 2, "amount": "560", "date": "2027-01-03" }),
    );
    let v = a.month(&m);
    assert_eq!(v["couple"]["remaining"], 0);
    assert_eq!(v["couple"]["total"], before["couple"]["total"]);
    assert_eq!(
        v["personal"], before["personal"],
        "un virement n'est pas une dépense"
    );
    // Une facture ajoutée après coup rouvre un petit solde.
    a.op(&m, "commune", "Eau", 1, "70", false);
    assert_eq!(a.month(&m)["couple"]["remaining"], 3000);
}

#[test]
fn les_depenses_personnelles_n_influencent_pas_le_couple() {
    let (mut a, m) = App::example("2026-12-22");
    let c = a.month(&m)["couple"].clone();
    a.op(&m, "personnelle", "Téléphone", 1, "999", false);
    a.op(&m, "personnelle", "Téléphone", 2, "555", false);
    a.op(&m, "revenu_perso", "Primes", 1, "5000", false);
    let v = a.month(&m);
    assert_eq!(v["couple"], c);
    assert_eq!(v["personal"][0]["rest"], 100000 - 99900 + 500000);
    // Une catégorie personnelle est refusée pour une dépense commune.
    let danse = a.cat("personnelle", "Danse");
    let e = a.fails(
        "op_save",
        json!({ "month": m, "kind": "commune", "categoryId": danse,
        "amount": "5", "date": "2026-12-01", "person": 1 }),
    );
    assert!(e.fields["categoryId"].is_string());
}

#[test]
fn revenu_du_couple_non_repris() {
    let (mut a, m) = App::example("2026-12-22");
    let id = a.op(&m, "revenu", "Autres revenus", 1, "100", false);
    assert_eq!(a.month(&m)["personal"][0]["income"], 210000);
    a.run("op_save", json!({ "id": id, "inPersonal": false }));
    assert_eq!(a.month(&m)["personal"][0]["income"], 200000);
}

#[test]
fn recurrences_sans_doublon() {
    let (mut a, m) = App::example("2026-11-15");
    a.op(&m, "commune", "Courses", 1, "80", false);
    let mut a = a.reopen("2026-12-01");
    let v = a.month("2026-12");
    assert_eq!(
        v["ops"].as_array().unwrap().len(),
        5,
        "la ponctuelle n'est pas reprise"
    );
    assert_eq!(v["couple"]["remaining"], 56000);
    // Rouvrir, recréer, redemander : jamais de doublon.
    for _ in 0..3 {
        a = a.reopen("2026-12-02");
        a.run("month_create", json!({ "month": "2026-12" }));
        a.run(
            "missing_add",
            json!({ "month": "2026-12", "series": [1, 2, 3, 4, 5] }),
        );
    }
    assert_eq!(a.month("2026-12")["ops"].as_array().unwrap().len(), 5);
    assert_eq!(a.month("2026-11")["ops"].as_array().unwrap().len(), 6);
}

#[test]
fn absence_de_plusieurs_mois() {
    let (a, _) = App::example("2026-09-10");
    let mut a = a.reopen("2026-12-20");
    for m in ["2026-10", "2026-11", "2026-12"] {
        assert_eq!(a.month(m)["ops"].as_array().unwrap().len(), 5, "{m}");
    }
}

#[test]
fn prelevement_du_31() {
    let mut a = App::at("2027-01-31");
    let c = a.cat("commune", "Loyer");
    a.run(
        "op_save",
        json!({ "month": "2027-01", "kind": "commune", "categoryId": c, "name": "Loyer",
        "amount": "700", "date": "2027-01-31", "person": 1, "recurring": true }),
    );
    let mut a = a.reopen("2027-03-01");
    assert_eq!(a.month("2027-02")["ops"][0]["date"], "2027-02-28");
    assert_eq!(a.month("2027-03")["ops"][0]["date"], "2027-03-31");
}

#[test]
fn un_mois_ne_modifie_pas_les_autres() {
    let (a, _) = App::example("2026-10-10");
    let mut a = a.reopen("2026-12-10");
    let (oct, dec) = (a.month("2026-10"), a.month("2026-12"));
    // Correction de novembre : montant, suppression, ajout.
    let nov = a.month("2026-11")["ops"].clone();
    a.run("op_save", json!({ "id": nov[0]["id"], "amount": "2500" }));
    a.run("op_delete", json!({ "id": nov[3]["id"], "mode": "seul" }));
    a.op("2026-11", "commune", "Gaz", 2, "123,45", false);
    for (m, old) in [("2026-10", oct), ("2026-12", dec)] {
        let v = a.month(m);
        for k in ["ops", "couple", "personal", "missing", "transfers"] {
            assert_eq!(v[k], old[k], "{m} {k}");
        }
    }
}

#[test]
fn modifier_puis_reconduire() {
    let (mut a, m) = App::example("2026-11-15");
    let rent = a.month(&m)["ops"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "Loyer")
        .unwrap()["id"]
        .clone();
    a.run("op_save", json!({ "id": rent, "amount": "1400" }));
    let mut a = a.reopen("2026-12-01");
    let v = a.month("2026-12");
    let o = v["ops"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "Loyer")
        .unwrap()
        .clone();
    assert_eq!(o["amount"], 140000, "le dernier montant connu est repris");
}

#[test]
fn supprimer_une_recurrente() {
    let (mut a, m) = App::example("2026-11-15");
    let id = |v: &Value, n: &str| {
        v["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == n)
            .map(|o| o["id"].clone())
    };
    let v = a.month(&m);
    let (net, danse) = (id(&v, "Internet").unwrap(), id(&v, "Danse").unwrap());
    let mut a = a.reopen("2026-12-01");
    // « Seulement ce mois-ci » en décembre : absente, pas re-proposée, de retour en janvier.
    let v = a.month("2026-12");
    a.run(
        "op_delete",
        json!({ "id": id(&v, "Internet"), "mode": "seul" }),
    );
    a.run(
        "op_delete",
        json!({ "id": id(&v, "Danse"), "mode": "suite" }),
    );
    assert_eq!(a.month("2026-12")["missing"], json!([]));
    a.run("month_create", json!({ "month": "2027-01" }));
    let jan = names(&a.month("2027-01"));
    assert!(
        jan.contains(&"Internet".into()) && !jan.contains(&"Danse".into()),
        "{jan:?}"
    );
    // Novembre n'a pas bougé.
    let nov = a.month(&m);
    assert_eq!(
        (id(&nov, "Internet"), id(&nov, "Danse")),
        (Some(net), Some(danse))
    );
}

#[test]
fn annuler_et_retablir_chaque_action() {
    let (mut a, m) = App::example("2026-12-22");
    let apl = a.cat("revenu", "APL");
    let gaz = a.cat("commune", "Gaz");
    let ids = a.month(&m)["ops"].clone();
    let goal = a.run("goal_save", json!({ "name": "Voyage", "owner": 0 }));
    let actions = [
        (
            "op_save",
            json!({ "month": m, "kind": "commune", "categoryId": gaz, "amount": "50", "date": "2026-12-03", "person": 2, "recurring": true }),
        ),
        (
            "op_save",
            json!({ "id": ids[0]["id"], "amount": "2100", "recurring": false }),
        ),
        ("op_delete", json!({ "id": ids[2]["id"], "mode": "seul" })),
        ("op_delete", json!({ "id": ids[3]["id"], "mode": "suite" })),
        (
            "counted",
            json!({ "month": m, "categoryId": apl, "counted": false }),
        ),
        (
            "transfer_add",
            json!({ "month": m, "from": 2, "amount": "10", "date": "2026-12-20" }),
        ),
        (
            "saving_add",
            json!({ "goalId": goal["id"], "month": m, "person": 1, "amount": "25", "date": "2026-12-02" }),
        ),
        ("goal_delete", json!({ "id": goal["id"] })),
        ("goal_unarchive", json!({ "id": goal["id"] })),
        (
            "category_save",
            json!({ "kind": "commune", "name": "Jardin" }),
        ),
        ("category_delete", json!({ "id": gaz })),
        ("month_create", json!({ "month": "2027-01" })),
        ("month_close", json!({ "month": m })),
        ("month_reopen", json!({ "month": m })),
    ];
    fn state(a: &mut App) -> Value {
        let b = a.run("boot", json!({}));
        json!([
            a.month("2026-12"),
            a.month("2027-01"),
            a.run("goals", json!({})),
            b["categories"],
            b["months"],
            a.run("history", json!({}))
        ])
    }
    // On joue tout, en notant l'état à chaque étape…
    let mut states = vec![state(&mut a)];
    for (cmd, x) in &actions {
        a.run(cmd, x.clone());
        states.push(state(&mut a));
        assert_ne!(
            states[states.len() - 1],
            states[states.len() - 2],
            "{cmd} ne change rien"
        );
    }
    // … puis on revient en arrière et en avant, deux fois, sans aucun écart.
    for _ in 0..2 {
        for i in (0..actions.len()).rev() {
            a.run("undo", json!({}));
            assert_eq!(state(&mut a), states[i], "annuler {}", actions[i].0);
        }
        for i in 0..actions.len() {
            a.run("redo", json!({}));
            assert_eq!(state(&mut a), states[i + 1], "rétablir {}", actions[i].0);
        }
    }
    assert_eq!(a.run("redo", json!({})), Value::Null, "rien à rétablir");
}

#[test]
fn une_nouvelle_action_efface_ce_qui_etait_a_retablir() {
    let (mut a, m) = App::example("2026-12-22");
    assert_eq!(a.run("boot", json!({}))["undo"], "ajout de « Danse »");
    a.run("undo", json!({}));
    assert_eq!(a.run("boot", json!({}))["redo"], "ajout de « Danse »");
    a.op(&m, "commune", "Eau", 1, "20", false);
    let b = a.run("boot", json!({}));
    assert_eq!(
        (&b["undo"], &b["redo"]),
        (&json!("ajout de « Eau »"), &Value::Null)
    );
    // Une saisie refusée ne laisse aucune trace.
    a.fails(
        "op_save",
        json!({ "month": m, "kind": "commune", "amount": "x", "date": "", "person": 1 }),
    );
    assert_eq!(a.run("boot", json!({}))["undo"], "ajout de « Eau »");
}

#[test]
fn donnees_de_la_version_0_0_1() {
    // Vraie base écrite par l'Alpha 0.0.1 (budget fictif).
    let old = include_bytes!("fixtures/budget-v1.sqlite");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("budget.db"), old).unwrap();
    let mut a = App {
        e: Engine::open(dir.path(), Some("2026-12-22".parse().unwrap())),
        dir,
    };
    let b = a.run("boot", json!({}));
    assert_eq!(
        b["people"],
        json!([{ "id": 1, "name": "Alex", "color": "bleu", "private": false, "protected": false, "hidden": false }, { "id": 2, "name": "Camille", "color": "orange", "private": false, "protected": false, "hidden": false }])
    );
    assert_eq!(b["settings"]["ready"], true);
    let v = a.month("2026-12");
    assert_eq!(v["couple"]["total"], 126053);
    assert_eq!(v["couple"]["remaining"], 28501);
    assert_eq!(v["personal"][0]["rest"], 124498);
    assert_eq!(
        a.run("search", json!({ "text": "" }))
            .as_array()
            .unwrap()
            .len(),
        153
    );
    // Ces données restent modifiables, annulables et reconductibles.
    a.run("month_create", json!({ "month": "2027-01" }));
    assert_eq!(a.month("2027-01")["ops"].as_array().unwrap().len(), 17);
    a.run("undo", json!({}));
    assert_eq!(a.month("2027-01")["exists"], false);
    // Une sauvegarde de la 0.0.1 se restaure aussi.
    let p = a.dir.path().join("ancienne.rendlargent");
    std::fs::write(&p, old).unwrap();
    a.e.restore(&p).unwrap();
    assert_eq!(a.month("2026-12"), v);
    a.run("undo", json!({}));
}

#[test]
fn prenoms_et_couleurs() {
    let mut a = App::at("2026-12-22");
    let set = |n1: &str, c1: &str, n2: &str, c2: &str| json!({ "people": [{ "name": n1, "color": c1 }, { "name": n2, "color": c2 }] });
    let p = a.run("people", set(" Alex ", "violet", "Sacha", "vert"));
    assert_eq!(
        (&p[0]["name"], &p[0]["color"]),
        (&json!("Alex"), &json!("violet"))
    );
    for (x, field) in [
        (set("Alex", "violet", "alex", "vert"), "name2"),
        (set("Alex", "violet", "Sacha", "violet"), "color2"),
        (set("", "violet", "Sacha", "vert"), "name1"),
        (set("Alex", "fluo", "Sacha", "vert"), "color1"),
    ] {
        assert!(a.fails("people", x).fields[field].is_string(), "{field}");
    }
    assert_eq!(
        a.run("undo", json!({})),
        Value::Null,
        "les profils ne s'annulent pas"
    );
}

#[test]
fn recurrence_ajoutee_apres_coup() {
    let (a, m) = App::example("2026-11-15");
    let mut a = a.reopen("2026-12-01");
    a.op(&m, "commune", "Gaz", 1, "50", true);
    // Décembre n'est pas modifié en douce : l'ajout est proposé.
    let v = a.month("2026-12");
    assert_eq!(v["ops"].as_array().unwrap().len(), 5);
    assert_eq!(v["missing"][0]["name"], "Gaz");
    let s = v["missing"][0]["seriesId"].clone();
    a.run("missing_add", json!({ "month": "2026-12", "series": [s] }));
    let v = a.month("2026-12");
    assert_eq!(v["ops"].as_array().unwrap().len(), 6);
    assert_eq!(v["missing"], json!([]));
}

#[test]
fn arreter_puis_reprendre_une_recurrence() {
    let mut a = App::at("2026-12-01");
    let id = a.op("2026-12", "personnelle", "Danse", 1, "42", true);
    a.run("op_save", json!({ "id": id, "recurring": false }));
    a.run("month_create", json!({ "month": "2027-01" }));
    assert_eq!(a.month("2027-01")["ops"], json!([]));
    a.run("op_save", json!({ "id": id, "recurring": true }));
    a.run("month_create", json!({ "month": "2027-02" }));
    assert_eq!(names(&a.month("2027-02")), ["Danse"]);
}

#[test]
fn mois_cloture() {
    let (mut a, m) = App::example("2026-12-22");
    let v = a.month(&m);
    let id = v["ops"][0]["id"].clone();
    let apl = a.cat("revenu", "APL");
    a.run("month_close", json!({ "month": m }));
    for (cmd, x) in [
        ("op_save", json!({ "id": id, "amount": "1" })),
        (
            "op_save",
            json!({ "month": m, "kind": "revenu", "categoryId": apl, "amount": "1", "date": "2026-12-01", "person": 1 }),
        ),
        ("op_delete", json!({ "id": id })),
        (
            "counted",
            json!({ "month": m, "categoryId": apl, "counted": false }),
        ),
        (
            "transfer_add",
            json!({ "month": m, "from": 2, "amount": "1", "date": "2026-12-01" }),
        ),
        ("missing_add", json!({ "month": m, "series": [1] })),
    ] {
        assert_eq!(a.fails(cmd, x).code, "cloture", "{cmd}");
    }
    assert_eq!(a.month(&m)["ops"], v["ops"]);
    a.run("month_reopen", json!({ "month": m }));
    a.run("op_save", json!({ "id": id, "amount": "1" }));
}

#[test]
fn solde_des_autres_mois() {
    let (a, _) = App::example("2026-11-15");
    let mut a = a.reopen("2026-12-01");
    assert_eq!(
        a.month("2026-12")["due"],
        json!([{ "month": "2026-11", "remaining": 56000 }])
    );
}

#[test]
fn erreurs_de_saisie_claires() {
    let mut a = App::at("2026-12-22");
    let e = a.fails(
        "op_save",
        json!({ "month": "2026-12", "kind": "commune",
        "amount": "12,345", "date": "2026-11-30", "person": 0 }),
    );
    assert_eq!(e.code, "saisie");
    for f in ["amount", "date", "person", "categoryId"] {
        assert!(e.fields[f].is_string(), "{f}");
    }
    assert!(e.fields["date"].as_str().unwrap().contains("décembre 2026"));
    assert_eq!(
        a.month("2026-12")["ops"],
        json!([]),
        "rien n'est enregistré"
    );
}

#[test]
fn categories() {
    let mut a = App::at("2026-12-22");
    let c = a.run(
        "category_save",
        json!({ "kind": "personnelle", "name": "  Chat  " }),
    );
    assert_eq!(c["name"], "Chat");
    let e = a.fails(
        "category_save",
        json!({ "kind": "personnelle", "name": "chat" }),
    );
    assert!(e.fields["name"].is_string());
    a.op("2026-12", "personnelle", "Chat", 1, "30", false);
    // Utilisée : masquée, l'historique reste ; la recréer la fait réapparaître.
    assert_eq!(
        a.run("category_delete", json!({ "id": c["id"] })),
        json!(true)
    );
    assert_eq!(a.month("2026-12")["personal"][0]["expenses"], 3000);
    let again = a.run(
        "category_save",
        json!({ "kind": "personnelle", "name": "Chat" }),
    );
    assert_eq!(
        (again["id"].clone(), again["archived"].clone()),
        (c["id"].clone(), json!(false))
    );
    let d = a.run(
        "category_save",
        json!({ "kind": "commune", "name": "Jardin" }),
    );
    assert_eq!(
        a.run("category_delete", json!({ "id": d["id"] })),
        json!(false)
    );
    // Nouveau revenu : son réglage par défaut vaut pour les mois existants.
    let r = a.run(
        "category_save",
        json!({ "kind": "revenu", "name": "Loyers perçus", "counted": false }),
    );
    assert!(
        !a.month("2026-12")["counted"]
            .as_array()
            .unwrap()
            .contains(&r["id"])
    );
}

#[test]
fn recherche_sans_accents() {
    let (mut a, m) = App::example("2026-12-22");
    a.op(&m, "commune", "Électricité", 1, "74,90", false);
    for (q, n) in [
        ("electricite", 1),
        ("ELEC 74,9", 1),
        ("internet", 1),
        ("introuvable", 0),
        ("", 6),
    ] {
        assert_eq!(
            a.run("search", json!({ "text": q }))
                .as_array()
                .unwrap()
                .len(),
            n,
            "{q}"
        );
    }
    assert_eq!(
        a.run(
            "search",
            json!({ "text": "", "kind": "commune", "person": 2 })
        )
        .as_array()
        .unwrap()
        .len(),
        1
    );
}

#[test]
fn epargne_a_part() {
    let (mut a, m) = App::example("2026-12-22");
    let rest = a.month(&m)["personal"][0]["rest"].clone();
    let g = a.run(
        "goal_save",
        json!({ "name": "Voyage", "owner": 0, "target": "1000", "initial": "100" }),
    );
    let s = a.run("saving_add", json!({ "goalId": g["id"], "month": m, "person": 1, "amount": "150", "date": "2026-12-02" }));
    let v = a.month(&m);
    assert_eq!(
        v["personal"][0]["rest"], rest,
        "la formule du reste disponible ne change pas"
    );
    assert_eq!(v["personal"][0]["saved"], 15000);
    assert_eq!(a.run("goals", json!({}))[0]["saved"], 25000);
    let e = a.fails("saving_add", json!({ "goalId": g["id"], "month": m, "person": 1, "amount": "251", "withdraw": true, "date": "2026-12-03" }));
    assert!(e.fields["amount"].is_string());
    a.run("saving_add", json!({ "goalId": g["id"], "month": m, "person": 1, "amount": "250", "withdraw": true, "date": "2026-12-03" }));
    assert_eq!(
        a.fails("saving_delete", json!({ "id": s["id"] })).code,
        "refus"
    );
}

#[test]
fn sauvegarde_et_restauration() {
    let (mut a, m) = App::example("2026-12-22");
    let before = a.month(&m);
    let file = a.dir.path().join("mon budget.rendlargent");
    rendlargent_core::backup::export(a.e.store().unwrap(), &file).unwrap();
    a.op(&m, "commune", "Gaz", 1, "999", false);
    a.run(
        "category_save",
        json!({ "kind": "commune", "name": "Erreur" }),
    );
    a.e.restore(&file).unwrap();
    assert_eq!(a.month(&m), before);
    // Une copie de sécurité d'avant la restauration existe, et se restaure aussi.
    let list = a.run("backups", json!({}));
    let safety = list
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kind"] == "avant")
        .unwrap()
        .clone();
    a.run("restore_local", json!({ "name": safety["name"] }));
    assert_eq!(a.month(&m)["ops"].as_array().unwrap().len(), 6);
    // Et tout tient après redémarrage.
    let mut a = a.reopen("2026-12-23");
    assert_eq!(a.month(&m)["ops"].as_array().unwrap().len(), 6);
}

#[test]
fn mauvais_fichiers_refuses() {
    let (mut a, m) = App::example("2026-12-22");
    let before = a.month(&m);
    let p = a.dir.path().join("x.rendlargent");
    std::fs::write(&p, b"bonjour").unwrap();
    assert!(a.e.restore(&p).is_err());
    std::fs::write(&p, b"").unwrap();
    assert!(a.e.restore(&p).is_err());
    // Une vraie sauvegarde tronquée.
    rendlargent_core::backup::export(a.e.store().unwrap(), &p).unwrap();
    let mut bytes = std::fs::read(&p).unwrap();
    bytes.truncate(bytes.len() / 2);
    std::fs::write(&p, bytes).unwrap();
    assert!(a.e.restore(&p).is_err());
    assert!(a.e.restore(&a.dir.path().join("absent")).is_err());
    assert_eq!(
        a.fails("restore_local", json!({ "name": "../budget.db" }))
            .code,
        "introuvable"
    );
    assert_eq!(a.month(&m), before);
}

#[test]
fn base_abimee_recuperable() {
    let (mut a, m) = App::example("2026-12-22");
    a.e.daily_backup(true).unwrap();
    let App { e, dir } = a;
    drop(e);
    std::fs::write(dir.path().join("budget.db"), vec![7u8; 9000]).unwrap();
    let mut a = App {
        e: Engine::open(dir.path(), Some("2026-12-23".parse().unwrap())),
        dir,
    };
    assert!(a.run("boot", json!({}))["broken"].is_string());
    let list = a.run("backups", json!({}));
    a.run("restore_local", json!({ "name": list[0]["name"] }));
    assert_eq!(a.month(&m)["couple"]["remaining"], 56000);
    // Le fichier abîmé est gardé de côté.
    assert!(std::fs::read_dir(a.dir.path()).unwrap().flatten().any(|f| {
        f.file_name()
            .to_string_lossy()
            .starts_with("budget-illisible")
    }));
}

#[test]
fn remise_a_zero_avec_filet() {
    let (mut a, m) = App::example("2026-12-22");
    a.run("reset", json!({ "confirm": "tout effacer" }));
    assert_eq!(a.month(&m)["ops"], json!([]));
    let list = a.run("backups", json!({}));
    let b = list
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kind"] == "avant")
        .unwrap()
        .clone();
    a.run("restore_local", json!({ "name": b["name"] }));
    assert_eq!(a.month(&m)["couple"]["remaining"], 56000);
}

#[test]
fn copies_quotidiennes_limitees() {
    let mut a = App::at("2026-01-01");
    for d in 2..=28 {
        a = a.reopen(&format!("2026-01-{d:02}"));
    }
    let list = a.run("backups", json!({}));
    assert_eq!(list.as_array().unwrap().len(), 14);
    assert_eq!(list[0]["date"], "2026-01-28");
}

#[test]
fn export_tableur() {
    let (mut a, _) = App::example("2026-12-22");
    let p = a.dir.path().join("export.csv");
    rendlargent_core::backup::export_csv(a.e.store().unwrap(), &p, [false; 2]).unwrap();
    let t = std::fs::read_to_string(p).unwrap();
    assert!(t.starts_with('\u{feff}'));
    assert!(t.contains("Dépense commune;Loyer;Loyer;1360,00;Personne 1;oui;"));
}

#[test]
fn historique_coherent_avec_les_mois() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = rendlargent_core::store::Store::open(&dir.path().join("budget.db")).unwrap();
    rendlargent_core::demo::fill(&mut s, "2026-12-22".parse().unwrap()).unwrap();
    drop(s);
    let mut a = App {
        e: Engine::open(dir.path(), Some("2026-12-22".parse().unwrap())),
        dir,
    };
    let h = a.run("history", json!({}));
    let rows = h.as_array().unwrap();
    assert_eq!(rows.len(), 8);
    for r in rows {
        let v = a.month(r["month"].as_str().unwrap());
        assert_eq!(v["couple"], r["couple"]);
        assert_eq!(v["personal"], r["personal"]);
        let sum: i64 = r["commonByCategory"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["amount"].as_i64().unwrap())
            .sum();
        assert_eq!(json!(sum), r["couple"]["total"]);
    }
}
