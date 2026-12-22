//! Désinstallation depuis les réglages : en gardant le budget, ou en supprimant
//! tout.
//!
//! On lance le désinstalleur (`unins000.exe`). Pour tout supprimer, un fichier
//! repère est d'abord posé dans le dossier des données : le désinstalleur le
//! voit et supprime ce dossier à la fin (`packaging/windows/rendlargent.iss`).

use std::path::{Path, PathBuf};

use rendlargent_core::paths;
use tauri::{AppHandle, State};

use crate::{Answer, App, refused};

/// Même nom que dans `rendlargent.iss`.
pub const PURGE_MARKER: &str = "desinstallation-complete";

/// Le désinstalleur, à côté du programme. `None` : version non installée.
fn uninstaller() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_uninstaller(p))
        .collect();
    found.sort();
    found.into_iter().next()
}

fn is_uninstaller(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|n| n.starts_with("unins") && n.ends_with(".exe"))
}

#[tauri::command]
pub fn can_uninstall() -> bool {
    uninstaller().is_some()
}

#[tauri::command(async)]
pub fn uninstall(app: AppHandle, state: State<App>, full: bool) -> Answer<()> {
    let program = uninstaller()
        .ok_or_else(|| refused("Cette version n'a pas été installée par l'installeur."))?;
    let dir = state.engine().dir().to_path_buf();
    // Jamais de repère ailleurs que dans notre propre dossier (mode démonstration).
    if full && dir != paths::data_dir() {
        return Err(refused("Indisponible en mode démonstration."));
    }
    let marker = dir.join(PURGE_MARKER);
    if full {
        std::fs::write(&marker, b"1").map_err(rendlargent_core::Error::from)?;
    } else {
        let _ = std::fs::remove_file(&marker);
    }
    // Confirmation déjà donnée : seulement la barre de progression.
    if let Err(e) = std::process::Command::new(program).arg("/SILENT").spawn() {
        let _ = std::fs::remove_file(&marker);
        return Err(rendlargent_core::Error::from(e).into());
    }
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISS: &str = include_str!("../../../packaging/windows/rendlargent.iss");

    #[test]
    fn reconnait_le_desinstalleur() {
        assert!(is_uninstaller(Path::new("C:/RendLargent/unins000.exe")));
        assert!(!is_uninstaller(Path::new("rendlargent.exe")));
        assert!(!is_uninstaller(Path::new("unins000.dat")));
    }

    #[test]
    fn memes_noms_que_l_installeur() {
        assert!(ISS.contains(&format!("\\{PURGE_MARKER}'")));
        assert!(ISS.contains(&format!("{{userappdata}}\\{}'", paths::APP_DIR)));
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let id = conf["identifier"].as_str().unwrap();
        assert!(ISS.contains(&format!("#define Identifier \"{id}\"")));
    }
}
