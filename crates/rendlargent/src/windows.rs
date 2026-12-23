//! Fenêtres : la principale, et jusqu'à trois autres qui portent les onglets
//! détachés (« page-1 »…). La disposition est tenue par le moteur ; ici, on ouvre
//! et on ferme les fenêtres pour qu'elles lui correspondent.
//!
//! Quand l'une modifie le budget, les autres reçoivent « changed ».

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent,
};

use crate::{Answer, App, refused};

const PREFIX: &str = "page-";
/// On dépose un onglet du haut de la fenêtre jusqu'un peu sous les siens.
const BELOW: f64 = 75.0;

/// Une fermeture est en cours : un second clic ferme sans attendre.
#[derive(Default)]
pub struct Closing(AtomicBool);

/// Fenêtres, de la dernière utilisée à la plus ancienne : quand deux se
/// chevauchent, c'est celle du dessus qui reçoit l'onglet.
#[derive(Default)]
pub struct Recent(Mutex<Vec<String>>);

fn label(slot: &str) -> String {
    if slot == "main" {
        "main".into()
    } else {
        format!("{PREFIX}{slot}")
    }
}

/// Titre d'une fenêtre détachée, pour la barre des tâches.
fn title(tabs: &[String]) -> String {
    let names: Vec<&str> = tabs
        .iter()
        .map(|t| match t.as_str() {
            "perso" => "Budget personnel",
            "ensemble" => "Vue d'ensemble",
            "epargne" => "Épargne",
            _ => "Budget couple",
        })
        .collect();
    format!("{} – RendLargent", names.join(", "))
}

/// La fenêtre où se trouve un onglet.
fn place_of(windows: &BTreeMap<String, Vec<String>>, page: &str) -> String {
    windows
        .iter()
        .find(|(_, tabs)| tabs.iter().any(|t| t == page))
        .map_or_else(|| label("main"), |(slot, _)| label(slot))
}

/// Prévient les fenêtres. `from` : celle qui vient d'agir est déjà à jour.
pub fn changed(app: &AppHandle, from: &str) {
    let _ = app.emit("changed", from);
}

/// Mêmes réglages que la principale : WebView2 l'exige pour toutes les fenêtres
/// d'une application.
fn open(app: &AppHandle, slot: &str) -> tauri::Result<()> {
    let mut config = app
        .config()
        .app
        .windows
        .first()
        .cloned()
        .unwrap_or_default();
    config.label = label(slot);
    config.width = 1040.0;
    config.height = 780.0;
    config.min_width = Some(640.0);
    config.min_height = Some(480.0);
    WebviewWindowBuilder::from_config(app, &config)?.build()?;
    Ok(())
}

/// Ouvre et ferme ce qu'il faut pour suivre la disposition des onglets.
pub fn arrange(app: &AppHandle) {
    let wanted = app.state::<App>().engine().windows();
    for (slot, tabs) in &wanted {
        if app.get_webview_window(&label(slot)).is_none()
            && let Err(e) = open(app, slot)
        {
            // Plutôt un onglet dans la principale qu'un onglet introuvable.
            log::error!("fenêtre {slot} non ouverte : {e}");
            let _ = app.state::<App>().engine().collect_tabs(slot);
        }
        if let Some(w) = app.get_webview_window(&label(slot)) {
            let _ = w.set_title(&title(tabs));
        }
    }
    for (name, w) in app.webview_windows() {
        if name
            .strip_prefix(PREFIX)
            .is_some_and(|slot| !wanted.contains_key(slot))
        {
            let _ = w.destroy();
        }
    }
    changed(app, "");
}

fn raise(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.unminimize();
        let _ = w.set_focus();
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
            c.y - 55.0 * scale,
            area.position.y,
            area.size.height,
            size.height,
        ),
    ))
}

/// La fenêtre dont la barre d'onglets est sous la souris, et l'endroit visé
/// (en pixels de cette fenêtre). `source` : celle d'où part l'onglet.
fn target(app: &AppHandle, source: &str) -> Option<(String, f64)> {
    let c = app.cursor_position().ok()?;
    let recent = app.state::<Recent>();
    let order = recent.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut list: Vec<(String, WebviewWindow)> = app.webview_windows().into_iter().collect();
    list.sort_by_key(|(l, _)| order.iter().position(|o| o == l).unwrap_or(usize::MAX));
    let inside = |at: PhysicalPosition<i32>, size: PhysicalSize<u32>| {
        let (x, y) = (c.x - f64::from(at.x), c.y - f64::from(at.y));
        (0.0..f64::from(size.width)).contains(&x) && (0.0..f64::from(size.height)).contains(&y)
    };
    for (name, w) in list {
        if w.is_minimized().unwrap_or(true) {
            continue;
        }
        let (Ok(at), Ok(size)) = (w.outer_position(), w.outer_size()) else {
            continue;
        };
        if !inside(at, size) {
            continue;
        }
        // Celle du dessus seulement : on ne dépose rien dans une fenêtre cachée.
        let (Ok(at), Ok(scale)) = (w.inner_position(), w.scale_factor()) else {
            return None;
        };
        let x = (c.x - f64::from(at.x)) / scale;
        let y = (c.y - f64::from(at.y)) / scale;
        return (name != source && y < BELOW).then_some((name, x));
    }
    None
}

/// Déplace un onglet et montre-le là où il arrive. `here` : une nouvelle
/// fenêtre apparaît sous la souris.
#[tauri::command(async)]
pub fn tab_move(
    app: AppHandle,
    state: State<App>,
    page: String,
    to: String,
    before: Option<String>,
    here: bool,
) -> Answer<()> {
    let from = place_of(&state.engine().windows(), &page);
    let label = label(&state.engine().move_tab(&page, &to, before.as_deref())?);
    arrange(&app);
    if label == from {
        return Ok(());
    }
    let _ = app.emit("show", json!({ "window": label, "page": page }));
    if here && let Some(w) = app.get_webview_window(&label) {
        let _ = under_cursor(&app, &w);
    }
    raise(&app, &label);
    Ok(())
}

/// Remet tous les onglets d'une fenêtre dans la principale.
#[tauri::command(async)]
pub fn tab_collect(app: AppHandle, state: State<App>, window: String) -> Answer<()> {
    state.engine().collect_tabs(&window)?;
    raise(&app, "main");
    arrange(&app);
    Ok(())
}

/// Pendant le glissement : montre où l'onglet se poserait dans une autre fenêtre.
#[tauri::command(async)]
pub fn tab_hover(app: AppHandle, window: WebviewWindow, page: String) -> bool {
    let found = target(&app, window.label());
    let (to, x) = found.clone().unwrap_or_default();
    let _ = app.emit("hover", json!({ "window": to, "page": page, "x": x }));
    found.is_some()
}

/// Onglet lâché : la fenêtre survolée le reçoit. Renvoie faux s'il n'y en a pas.
#[tauri::command(async)]
pub fn tab_drop(app: AppHandle, window: WebviewWindow, page: String) -> bool {
    let found = target(&app, window.label());
    let _ = app.emit("hover", json!({ "window": "", "page": page, "x": 0 }));
    if let Some((to, x)) = &found {
        let _ = app.emit("dropped", json!({ "window": to, "page": page, "x": x }));
    }
    found.is_some()
}

/// Fenêtre d'un seul onglet, lâchée ailleurs : elle suit la souris.
#[tauri::command(async)]
pub fn window_here(app: AppHandle, window: WebviewWindow) -> Answer<()> {
    under_cursor(&app, &window).map_err(|_| refused("La fenêtre n'a pas pu être déplacée."))
}

/// Va à une page, dans la fenêtre où elle se trouve.
#[tauri::command(async)]
pub fn tab_show(app: AppHandle, state: State<App>, page: String, go: Value) -> Answer<()> {
    let target = place_of(&state.engine().windows(), &page);
    let _ = app.emit("show", json!({ "window": target, "page": page, "go": go }));
    raise(&app, &target);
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
    let slot = window.label().strip_prefix(PREFIX);
    match (event, slot) {
        (WindowEvent::Focused(true), _) => {
            if let Some(recent) = app.try_state::<Recent>() {
                let mut list = recent.0.lock().unwrap_or_else(|e| e.into_inner());
                list.retain(|l| l != window.label());
                list.insert(0, window.label().into());
            }
        }
        // Fermer une fenêtre détachée range tous ses onglets dans la principale.
        (WindowEvent::CloseRequested { .. }, Some(slot)) => {
            if let Some(state) = app.try_state::<App>()
                && let Err(e) = state.engine().collect_tabs(slot)
            {
                log::warn!("onglets de la fenêtre {slot} non rangés : {e}");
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
