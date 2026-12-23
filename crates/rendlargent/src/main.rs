//! RendLargent : fenêtre Windows autour du cœur (`rendlargent-core`).
//!
//! L'interface (dossier `ui/`) est intégrée à l'exécutable. Elle ne peut ni
//! lire un fichier, ni ouvrir une adresse : elle demande, et c'est ici que se
//! trouvent les seules actions possibles.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod journal;
mod uninstall;
mod updater;
mod windows;

use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rendlargent_core::api::{ApiError, Engine};
use rendlargent_core::{Error, backup, demo, paths, store::Store, sync};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

const PROJECT: &str = "https://github.com/NayxYann/RendLargent";

pub struct App {
    engine: Mutex<Engine>,
    /// Réveille le partage : un envoi est demandé.
    wake: Mutex<Sender<()>>,
}

impl App {
    fn engine(&self) -> MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wake(&self) {
        let _ = self.wake.lock().unwrap_or_else(|e| e.into_inner()).send(());
    }
}

type Answer<T> = Result<T, ApiError>;

/// Commandes qui ne changent rien : inutile de rafraîchir les autres fenêtres.
const READS: [&str; 8] = [
    "boot",
    "month",
    "goals",
    "history",
    "search",
    "backups",
    "share_folder",
    "share_look",
];

pub fn refused(message: impl Into<String>) -> ApiError {
    Error::refused(message).into()
}

#[tauri::command(async)]
fn api(window: WebviewWindow, app: State<App>, cmd: String, args: Value) -> Answer<Value> {
    let (answer, sending) = {
        let mut engine = app.engine();
        (engine.dispatch(&cmd, args), engine.sync_sending())
    };
    if sending {
        app.wake();
    }
    if answer.is_ok() && !READS.contains(&cmd.as_str()) {
        if cmd == "reset" {
            windows::arrange(window.app_handle());
        }
        windows::changed(window.app_handle(), window.label());
    }
    answer
}

/// Partage : un passage toutes les dix secondes pour recevoir, et un aussitôt
/// qu'un envoi est demandé. Lire le dossier ne sollicite pas iCloud.
/// Dans son propre fil : iCloud peut mettre longtemps à livrer un fichier.
fn share_in_background(app: AppHandle, wake: std::sync::mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        loop {
            if let Some(state) = app.try_state::<App>()
                && sync::cycle(&state.engine)
            {
                let _ = app.emit("shared", ());
            }
            match wake.recv_timeout(Duration::from_secs(10)) {
                Ok(()) => {
                    std::thread::sleep(Duration::from_millis(200));
                    while wake.try_recv().is_ok() {}
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

/// Choisir le dossier partagé. Le chemin reste côté moteur : l'interface ne peut
/// pas en inventer un.
#[tauri::command(async)]
fn pick_folder(app: AppHandle, state: State<App>) -> Answer<bool> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let start = home
        .iter()
        .flat_map(|h| ["iCloudDrive", "OneDrive"].map(|d| h.join(d)))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| documents(&app));
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choisir le dossier partagé")
        .set_directory(start);
    if let Some(w) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&w);
    }
    let folder = dialog
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok());
    let picked = folder.is_some();
    if let Some(f) = folder {
        state.engine().set_picked(f);
    }
    Ok(picked)
}

/// L'interface est affichée (repère du journal, lu par l'essai automatique).
#[tauri::command]
fn ready(window: WebviewWindow) {
    match window.label() {
        "main" => log::info!("interface prête"),
        page => log::info!("fenêtre prête : {page}"),
    }
}

fn documents(app: &AppHandle) -> PathBuf {
    app.path()
        .document_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
}

/// Demande où enregistrer. `None` : l'utilisateur a annulé.
fn save_as(app: &AppHandle, title: &str, name: String, label: &str, ext: &str) -> Option<PathBuf> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title(title)
        .set_directory(documents(app))
        .set_file_name(name)
        .add_filter(label, &[ext]);
    if let Some(w) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&w);
    }
    dialog.blocking_save_file().and_then(|p| p.into_path().ok())
}

#[tauri::command(async)]
fn backup_export(app: AppHandle, state: State<App>) -> Answer<bool> {
    let today = state.engine().today();
    let Some(path) = save_as(
        &app,
        "Enregistrer une sauvegarde",
        format!("RendLargent {today}.{}", backup::EXTENSION),
        "Sauvegarde RendLargent",
        backup::EXTENSION,
    ) else {
        return Ok(false);
    };
    backup::export(state.engine().store()?, &path)?;
    Ok(true)
}

#[tauri::command(async)]
fn csv_export(app: AppHandle, state: State<App>) -> Answer<bool> {
    let today = state.engine().today();
    let Some(path) = save_as(
        &app,
        "Exporter pour Excel",
        format!("RendLargent {today}.csv"),
        "Tableau CSV",
        "csv",
    ) else {
        return Ok(false);
    };
    state.engine().export_csv(&path)?;
    Ok(true)
}

#[tauri::command(async)]
fn backup_restore(app: AppHandle, state: State<App>) -> Answer<bool> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choisir une sauvegarde")
        .set_directory(documents(&app))
        .add_filter("Sauvegarde RendLargent", &[backup::EXTENSION]);
    if let Some(w) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&w);
    }
    let Some(path) = dialog.blocking_pick_file().and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    state.engine().restore(&path)?;
    log::info!("sauvegarde restaurée");
    windows::changed(&app, "");
    Ok(true)
}

#[tauri::command(async)]
fn open_data_dir(state: State<App>) -> Answer<()> {
    let dir = state.engine().dir().to_path_buf();
    open::that_detached(dir).map_err(|e| Error::from(e).into())
}

#[tauri::command(async)]
fn open_project() -> Answer<()> {
    open::that_detached(PROJECT).map_err(|e| Error::from(e).into())
}

fn main() {
    let demo = std::env::args().any(|a| a == "--demo");
    // Démonstration : tout se passe dans un dossier temporaire, effacé ensuite.
    let temp = demo.then(|| tempfile::tempdir().expect("dossier temporaire"));
    let dir = temp
        .as_ref()
        .map_or_else(paths::data_dir, |t| t.path().to_path_buf());

    let mut builder = tauri::Builder::default();
    if !demo {
        // En premier : un second lancement réaffiche la fenêtre et s'arrête là,
        // avant d'avoir touché aux données.
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _, _| {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }))
            .plugin(tauri_plugin_window_state::Builder::default().build());
    }
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(windows::on_event)
        .invoke_handler(tauri::generate_handler![
            api,
            ready,
            backup_export,
            backup_restore,
            csv_export,
            pick_folder,
            open_data_dir,
            open_project,
            windows::tab_move,
            windows::tab_collect,
            windows::tab_hover,
            windows::tab_drop,
            windows::window_here,
            windows::tab_show,
            windows::close_app,
            updater::update_check,
            updater::update_install,
            uninstall::can_uninstall,
            uninstall::uninstall,
        ])
        .setup(move |app| {
            journal::start(&dir);
            log::info!("RendLargent {}", rendlargent_core::VERSION);
            if demo {
                let today = Engine::open(&dir, None).today();
                std::fs::remove_file(paths::database(&dir))?;
                demo::fill(&mut Store::open(&paths::database(&dir))?, today)?;
            }
            let (wake, sleeper) = channel();
            app.manage(App {
                engine: Mutex::new(Engine::open(&dir, None)),
                wake: Mutex::new(wake),
            });
            share_in_background(app.handle().clone(), sleeper);
            app.manage(updater::Found::default());
            app.manage(windows::Closing::default());
            app.manage(windows::Recent::default());
            windows::arrange(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("démarrage de RendLargent");

    app.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(state) = app.try_state::<App>()
        {
            // La copie du jour contient ainsi tout ce qui a été saisi.
            if let Err(e) = state.engine().daily_backup(true) {
                log::warn!("sauvegarde de fermeture impossible : {e}");
            }
            if let Err(e) = state.engine().sync_farewell() {
                log::warn!("dernier envoi impossible : {e}");
            }
            log::info!("fermeture");
        }
    });
    drop(temp);
}
