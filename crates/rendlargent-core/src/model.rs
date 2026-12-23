//! Données échangées avec l'interface (JSON, noms en camelCase).

use serde::{Deserialize, Serialize};

use crate::calc::{Couple, Personal};

/// Nature d'une opération. Les dépenses communes et personnelles sont deux
/// natures distinctes : aucun calcul ne les additionne ensemble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Revenu du budget couple.
    Revenu,
    /// Revenu visible seulement dans le budget personnel.
    RevenuPerso,
    /// Dépense commune.
    Commune,
    /// Dépense personnelle.
    Personnelle,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Revenu => "revenu",
            Kind::RevenuPerso => "revenu_perso",
            Kind::Commune => "commune",
            Kind::Personnelle => "personnelle",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "revenu" => Kind::Revenu,
            "revenu_perso" => Kind::RevenuPerso,
            "commune" => Kind::Commune,
            "personnelle" => Kind::Personnelle,
            _ => return None,
        })
    }

    /// Famille de catégories utilisée par cette nature.
    pub fn category_kind(self) -> CategoryKind {
        match self {
            Kind::Revenu | Kind::RevenuPerso => CategoryKind::Revenu,
            Kind::Commune => CategoryKind::Commune,
            Kind::Personnelle => CategoryKind::Personnelle,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryKind {
    Revenu,
    Commune,
    Personnelle,
}

impl CategoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CategoryKind::Revenu => "revenu",
            CategoryKind::Commune => "commune",
            CategoryKind::Personnelle => "personnelle",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "revenu" => CategoryKind::Revenu,
            "commune" => CategoryKind::Commune,
            "personnelle" => CategoryKind::Personnelle,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Qui utilise l'application (1 ou 2).
    pub me: u8,
    pub overview: bool,
    pub savings: bool,
    /// « systeme », « clair » ou « sombre ».
    pub theme: String,
    /// Vérifier les mises à jour au démarrage.
    pub auto_update: bool,
    /// Premier démarrage terminé.
    pub ready: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            me: 1,
            overview: true,
            savings: true,
            theme: "systeme".into(),
            auto_update: false,
            ready: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: u8,
    pub name: String,
    /// Une des couleurs de `store::PEOPLE_COLORS`.
    pub color: String,
    /// Garde son budget personnel pour elle.
    pub private: bool,
    /// Un mot de passe est demandé pour ouvrir sa session.
    pub protected: bool,
    /// Son budget personnel n'est pas consultable dans cette session.
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersonInput {
    pub name: String,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub kind: CategoryKind,
    pub name: String,
    /// Numéro de couleur dans la palette de l'interface.
    pub color: i64,
    /// Revenus : retenue par défaut dans la répartition des nouveaux mois.
    pub counted: bool,
    /// Masquée : elle a servi, on la garde pour l'historique.
    pub archived: bool,
    pub used: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CategoryInput {
    pub id: Option<i64>,
    pub kind: Option<CategoryKind>,
    pub name: Option<String>,
    pub color: Option<i64>,
    pub counted: Option<bool>,
    pub archived: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Op {
    pub id: i64,
    pub month: String,
    pub kind: Kind,
    pub category_id: i64,
    pub name: String,
    pub amount: i64,
    pub date: String,
    /// Revenu : qui le reçoit. Commune : qui a payé. Personnelle : à qui elle est.
    pub person: u8,
    pub recurring: bool,
    /// Revenu du couple : repris dans le budget personnel.
    pub in_personal: bool,
    pub note: String,
}

/// Ajout ou modification : en modification, un champ absent reste inchangé.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OpInput {
    pub id: Option<i64>,
    pub month: Option<String>,
    pub kind: Option<Kind>,
    pub category_id: Option<i64>,
    pub name: Option<String>,
    /// Texte tapé, lu par [`crate::money::parse`].
    pub amount: Option<String>,
    pub date: Option<String>,
    pub person: Option<u8>,
    pub recurring: Option<bool>,
    pub in_personal: Option<bool>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: i64,
    pub month: String,
    pub from: u8,
    pub amount: i64,
    pub date: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TransferInput {
    pub month: String,
    pub from: u8,
    pub amount: String,
    pub date: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthInfo {
    pub id: String,
    pub closed: bool,
}

/// Opération récurrente d'un mois précédent, absente du mois affiché.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Missing {
    pub series_id: i64,
    pub kind: Kind,
    pub name: String,
    pub amount: i64,
    pub person: u8,
}

/// Solde encore dû dans un autre mois (positif : la 2 doit à la 1).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Due {
    pub month: String,
    pub remaining: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthView {
    pub month: String,
    pub exists: bool,
    pub closed: bool,
    pub ops: Vec<Op>,
    pub transfers: Vec<Transfer>,
    pub savings: Vec<Saving>,
    /// Catégories de revenus retenues pour la répartition de ce mois.
    pub counted: Vec<i64>,
    pub couple: Couple,
    pub personal: [Personal; 2],
    pub missing: Vec<Missing>,
    pub due: Vec<Due>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTotal {
    pub category_id: i64,
    /// 0 pour les dépenses communes, sinon la personne.
    pub person: u8,
    pub amount: i64,
}

/// Un mois résumé, pour les graphiques et les comparaisons.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub month: String,
    pub closed: bool,
    pub couple: Couple,
    pub personal: [Personal; 2],
    pub common_by_category: Vec<CategoryTotal>,
    pub personal_by_category: Vec<CategoryTotal>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: i64,
    pub name: String,
    /// 0 : commun ; 1 ou 2 : personnel.
    pub owner: u8,
    pub target: Option<i64>,
    pub deadline: Option<String>,
    /// Déjà mis de côté avant d'utiliser l'application.
    pub initial: i64,
    pub saved: i64,
    pub by_person: [i64; 2],
    pub archived: bool,
    /// Au moins une somme y a été mise ou reprise.
    pub used: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GoalInput {
    pub id: Option<i64>,
    pub name: String,
    pub owner: u8,
    pub target: String,
    pub deadline: String,
    pub initial: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saving {
    pub id: i64,
    pub goal_id: i64,
    pub month: String,
    pub person: u8,
    /// Négatif : somme reprise.
    pub amount: i64,
    pub date: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavingInput {
    pub goal_id: i64,
    pub month: String,
    pub person: u8,
    pub amount: String,
    pub withdraw: bool,
    pub date: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub text: String,
    pub kind: Option<Kind>,
    pub category_id: Option<i64>,
    pub person: Option<u8>,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Comment supprimer une opération récurrente.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeleteMode {
    /// Seulement ce mois-ci : elle reviendra le mois suivant.
    #[default]
    Seul,
    /// Ce mois-ci et plus jamais ensuite.
    Suite,
}
