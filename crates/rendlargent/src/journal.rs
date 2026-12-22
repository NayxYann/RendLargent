//! Journal technique (`rendlargent.log`, dans le dossier des données) : dates et
//! erreurs seulement, jamais de montants ni de noms d'opérations.

use std::fs::{self, OpenOptions};
use std::path::Path;

const MAX: u64 = 512 * 1024;

pub fn start(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let path = dir.join("rendlargent.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX) {
        let _ = fs::rename(&path, dir.join("rendlargent.ancien.log"));
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = env_logger::Builder::new()
        .filter_level(log::LevelFilter::Warn)
        .filter_module("rendlargent", log::LevelFilter::Info)
        .filter_module("rendlargent_core", log::LevelFilter::Info)
        .target(env_logger::Target::Pipe(Box::new(file)))
        .try_init();
    std::panic::set_hook(Box::new(|p| log::error!("arrêt imprévu : {p}")));
}
