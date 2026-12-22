use std::collections::BTreeMap;

/// Erreurs du cœur. Les messages sont affichés tels quels : en français, et
/// ils disent quoi faire.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Saisie refusée : un message par champ du formulaire.
    #[error("{}", .0.values().next().map(String::as_str).unwrap_or("Saisie incorrecte."))]
    Fields(BTreeMap<String, String>),

    #[error("{0}")]
    Refused(String),

    #[error("{} est clôturé. Rouvrez-le pour le modifier.", capital(.0))]
    Closed(String),

    #[error("Cet élément n'existe plus. Actualisez la page.")]
    NotFound,

    #[error("Base de données : {0}")]
    Db(#[from] rusqlite::Error),

    #[error("Fichier : {0}")]
    Io(#[from] std::io::Error),

    #[error("Données illisibles : {0}")]
    Json(#[from] serde_json::Error),

    #[error("Réseau : {0}")]
    Http(String),

    #[error("Version illisible : {0}")]
    Version(#[from] semver::Error),

    #[error("Le fichier téléchargé {0} est abîmé (somme de contrôle différente). Réessayez.")]
    Checksum(String),

    #[error("Aucun installeur disponible pour cette version.")]
    NoAsset,
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

impl Error {
    pub fn field(name: &str, message: impl Into<String>) -> Self {
        Error::Fields(BTreeMap::from([(name.to_string(), message.into())]))
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Error::Refused(message.into())
    }

    /// Code court lu par l'interface.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Fields(_) => "saisie",
            Error::Closed(_) => "cloture",
            Error::NotFound => "introuvable",
            Error::Refused(_) => "refus",
            _ => "technique",
        }
    }
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Http(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
