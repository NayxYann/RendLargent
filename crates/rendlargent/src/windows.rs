//! Fenêtres : la principale, et une par onglet détaché (« page-perso »).
//!
//! Toutes partagent le même moteur. Quand l'une modifie le budget, les autres
//! reçoivent « changed » et se rafraîchissent.

use std::sync::atomic::{AtomicBool, Ordering};

use rendlargent_core::sync::TABS;
use serde_json::{Value, json};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent,
};

use crate::{Answer, App, refused};

const PREFIX: &str = "page-";
/// Hauteur de la barre de titre et des onglets, où l'on peut déposer un onglet.
const DROP_ZONE: f64 = 110.0;

/// Une fermeture est en cours : un second clic ferme sans attendre.
#[derive(Default)]
pub struct Closing(AtomicBool);

fn label(page: &str) -> Answer<String> {
    if TABS.contains(&page) {
        Ok(format!("{PREFIX}{page}"))
    } else {
        Err(refused("Onglet inconnu."))
    }
}

fn title(page: &str) -> &'static str {
    match page {
        "perso" => "Budget personnel",
        "ensemble" => "Vue d'ensemble",
        "epargne" => "Épargne",
        _ => "Budget couple",
    }
}

/// Prévient les fenêtres. `from` : celle qui vient d'agir est déjà à jour.
pub fn changed(app: &AppHandle, from: &str) {
    let _ = app.emit("changed", from);
}

fn technical(e: tauri::Error) -> rendlargent_core::api::ApiError {
    log::error!("fenêtre : {e}");
    refused("La fenêtre n'a pas pu s'ouvrir.")
}

/// Ouvre la fenêtre d'un onglet. Mêmes réglages que la principale : WebView2
/// l'exige pour toutes les fenêtres d'une application.
fn open(app: &AppHandle, page: &str) -> Answer<WebviewWindow> {
    let label = label(page)?;
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.set_focus();
        return Ok(w);
    }
    let mut config = app
        .config()
        .app
        .windows
        .first()
        .cloned()
        .ok_or_else(|| refused("Réglages de fenêtre absents."))?;
    config.label = label;
    config.title = format!("{} – RendLargent", title(page));
    config.width = 1040.0;
    config.height = 780.0;
    config.min_width = Some(640.0);
    config.min_height = Some(480.0);
    WebviewWindowBuilder::from_config(app, &config)
        .and_then(|b| b.build())
        .map_err(technical)
}

/// Au démarrage : les fenêtres de la dernière fois, à leur place.
pub fn reopen(app: &AppHandle, detached: &[String]) {
    for page in detached {
        if let Err(e) = open(app, page) {
            log::warn!("fenêtre {page} non rouverte : {}", e.message);
        }
    }
}

pub fn close_all_pages(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = w.destroy();
        }
    }
}

/// Place la fenêtre sous la souris, entière sur l'écran où elle se trouve.
fn under_cursor(app: &AppHandle, w: &WebviewWindow) -> tauri::Result<()> {
    let c = app.cursor_position()?;
    let Some(screen) = app.monitor_from_point(c.x, c.y)? else {
        return Ok(());
    };
    let (scale, size) = (screen.scale_factor(), w.outer_size()?);
    let fit = |wanted: f64, start: i32, room: u32, size: u32| {
        let start = f64::from(start);
        let last = start + f64::from(room) - f64::from(size);
        wanted.min(last).max(start)
    };
    let area = screen.work_area();
    w.set_position(PhysicalPosition::new(
        fit(
            c.x - 140.0 * scale,
            area.position.x,
            area.size.width,
            size.width,
        ),
        fit(
            c.y - 24.0 * scale,
            area.position.y,
            area.size.height,
            size.height,
        ),
    ))
}

/// Détache un onglet. `here` : la fenêtre apparaît sous la souris.
#[tauri::command(async)]
pub fn tab_open(app: AppHandle, state: State<App>, page: String, here: bool) -> Answer<()> {
    label(&page)?;
    if !state.engine().set_detached(&page, true)? {
        return Err(refused("La fenêtre principale garde au moins un onglet."));
    }
    let w = match open(&app, &page) {
        Ok(w) => w,
        Err(e) => {
            state.engine().set_detached(&page, false)?;
            return Err(e);
        }
    };
    if here {
        let _ = under_cursor(&app, &w);
    }
    let _ = w.set_focus();
    changed(&app, "");
    Ok(())
}

/// Remet un onglet dans la fenêtre principale.
#[tauri::command(async)]
pub fn tab_close(app: AppHandle, state: State<App>, page: String) -> Answer<()> {
    let label = label(&page)?;
    state.engine().set_detached(&page, false)?;
    changed(&app, "");
    let _ = app.emit("show", json!({ "window": "main", "page": page }));
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.destroy();
    }
    Ok(())
}

/// Un onglet détaché vient d'être lâché : au-dessus des onglets de la fenêtre
/// principale, il y retourne. Renvoie vrai dans ce cas.
#[tauri::command(async)]
pub fn tab_drop(app: AppHandle, state: State<App>, page: String) -> Answer<bool> {
    let over = || -> tauri::Result<bool> {
        let Some(main) = app.get_webview_window("main") else {
            return Ok(false);
        };
        if main.is_minimized()? {
            return Ok(false);
        }
        let (c, at, size) = (
            app.cursor_position()?,
            main.outer_position()?,
            main.outer_size()?,
        );
        let (x, y) = (c.x - f64::from(at.x), c.y - f64::from(at.y));
        Ok((0.0..f64::from(size.width)).contains(&x)
            && (0.0..DROP_ZONE * main.scale_factor()?).contains(&y))
    };
    if !over().unwrap_or(false) {
        return Ok(false);
    }
    tab_close(app.clone(), state, page)?;
    Ok(true)
}

/// Va à une page, dans la fenêtre où elle se trouve.
#[tauri::command(async)]
pub fn tab_show(app: AppHandle, state: State<App>, page: String, go: Value) -> Answer<()> {
    let detached = state.engine().detached();
    let target = if detached.contains(&page) {
        label(&page)?
    } else {
        "main".into()
    };
    let _ = app.emit("show", json!({ "window": target, "page": page, "go": go }));
    if let Some(w) = app.get_webview_window(&target) {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    Ok(())
}

/// Ferme l'application. `force` : même si l'envoi n'a pas pu se faire.
#[tauri::command(async)]
pub fn close_app(app: AppHandle, force: bool) {
    if force {
        app.exit(0);
    } else {
        close(&app);
    }
}

/// Envoie ce qui attend, puis ferme. En cas d'échec, rien ne se ferme sans
/// l'accord de l'utilisateur.
fn close(app: &AppHandle) {
    app.state::<Closing>().0.store(true, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let sent = app.state::<App>().engine().sync_farewell();
        match sent {
            Ok(()) => app.exit(0),
            Err(e) => {
                log::warn!("envoi avant fermeture impossible : {e}");
                app.state::<Closing>().0.store(false, Ordering::SeqCst);
                let _ = app.emit("close-blocked", e.to_string());
            }
        }
    });
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    let page = window.label().strip_prefix(PREFIX);
    match (event, page) {
        // Fermer une fenêtre détachée range son onglet dans la principale.
        (WindowEvent::CloseRequested { .. }, Some(page)) => {
            if let Some(state) = app.try_state::<App>()
                && let Err(e) = state.engine().set_detached(page, false)
            {
                log::warn!("onglet {page} non rangé : {e}");
            }
            changed(app, "");
        }
        (WindowEvent::CloseRequested { api, .. }, None) => {
            if !app.state::<Closing>().0.load(Ordering::SeqCst) {
                api.prevent_close();
                close(app);
            }
        }
        // La principale fermée, l'application s'arrête, fenêtres comprises.
        (WindowEvent::Destroyed, None) => app.exit(0),
        _ => {}
    }
}
