//! Mises à jour : liaison entre le cœur et l'interface.

use std::sync::Mutex;

use rendlargent_core::update::{self, UpdateInfo};
use rendlargent_core::{VERSION, paths};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, State};

use crate::{Answer, App, refused};

/// Dernière mise à jour trouvée : c'est elle, et aucune autre, qui s'installe.
#[derive(Default)]
pub struct Found(Mutex<Option<UpdateInfo>>);

#[tauri::command(async)]
pub fn update_check(found: State<Found>) -> Answer<Value> {
    let info = update::check(VERSION).map_err(|e| {
        log::warn!("vérification des mises à jour impossible : {e}");
        refused("Vérification impossible. Êtes-vous connecté à Internet ?")
    })?;
    let answer = json!({
        "status": if info.is_some() { "disponible" } else { "ajour" },
        "version": info.as_ref().map(|i| i.version.to_string()).unwrap_or_default(),
        "notes": info.as_ref().map(|i| i.notes.clone()).unwrap_or_default(),
        "progress": 0,
        "message": "",
    });
    *found.0.lock().unwrap_or_else(|e| e.into_inner()) = info;
    Ok(answer)
}

#[tauri::command(async)]
pub fn update_install(app: AppHandle, state: State<App>, found: State<Found>) -> Answer<()> {
    let info = found
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| refused("Recherchez d'abord une mise à jour."))?;
    let dir = {
        let mut engine = state.engine();
        // Les données sont copiées avant toute nouvelle version.
        engine.daily_backup(true)?;
        paths::downloads(engine.dir())
    };
    // Anciens installeurs : inutiles dès qu'un nouveau arrive.
    let _ = std::fs::remove_dir_all(&dir);
    let mut last = 0.0;
    let file = update::download(&info, &dir, |got, total| {
        let p = got as f64 / total.max(1) as f64;
        if p - last >= 0.01 || p >= 1.0 {
            last = p;
            let _ = app.emit("update-progress", p.min(1.0));
        }
    })?;
    update::apply(&file)?;
    log::info!("installation de la version {}", info.version);
    app.exit(0);
    Ok(())
}
