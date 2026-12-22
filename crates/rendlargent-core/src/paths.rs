//! Emplacements des données : `%APPDATA%\RendLargent` sous Windows.

use std::path::{Path, PathBuf};

pub const APP_DIR: &str = "RendLargent";
pub const DATABASE: &str = "budget.db";

/// Dossier des données (base, sauvegardes, journal).
pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR)
}

pub fn database(dir: &Path) -> PathBuf {
    dir.join(DATABASE)
}

pub fn backups(dir: &Path) -> PathBuf {
    dir.join("sauvegardes")
}

/// Téléchargements temporaires des mises à jour.
pub fn downloads(dir: &Path) -> PathBuf {
    dir.join("telechargements")
}
