use std::sync::Arc;

use tauri::menu::Menu;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::config::Config;
use crate::state::{Shared, StatePayload};

#[tauri::command]
pub fn get_config(shared: State<'_, Arc<Shared>>) -> Config {
    shared.config.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_config(app: AppHandle, shared: State<'_, Arc<Shared>>, new_config: Config) {
    {
        let mut cfg = shared.config.lock().unwrap();
        *cfg = new_config.clone();
        cfg.save();
    }
    let _ = app.emit("pet://config", new_config);
}

#[tauri::command]
pub fn get_state(shared: State<'_, Arc<Shared>>) -> StatePayload {
    shared.compute()
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    open_settings_window(&app);
}

pub fn open_settings_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }

    // No .transparent(true) here: settings.css already paints a fully
    // opaque dark panel, so this window doesn't need real alpha
    // compositing — and requesting it anyway hit a WebKitGTK/NVIDIA bug
    // where a transparent regular toplevel (unlike the pet's layer-shell
    // surface, a different Wayland surface role) never painted any
    // content at all, showing pure see-through nothing instead.
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("CyberPet // Settings")
        .inner_size(560.0, 640.0)
        .resizable(false)
        .decorations(false)
        .center()
        .build();
}

#[tauri::command]
pub fn show_context_menu(menu: State<'_, Menu<tauri::Wry>>, window: tauri::WebviewWindow) {
    let _ = window.popup_menu(&*menu);
}

#[tauri::command]
pub fn move_window(window: tauri::WebviewWindow, x: i32, y: i32) {
    if let Ok(gtk_window) = window.gtk_window() {
        crate::layer_shell::set_position(&gtk_window, x, y);
    }
}

// Different animations for the same species can need very different
// native canvas sizes (Idle/Walk are small, ~32x40; Attack/QuickStrike
// use much bigger canvases, e.g. 80x80 or 120x136, for a lunge/swing).
// The window itself is only anchored top-left in layer_shell.rs (not
// stretched to fill), so a normal resize still works and this is called
// whenever the active animation changes, resizing the window to fit the
// sprite at the user's chosen scale instead of clamping the sprite down
// to fit a fixed window (which was shrinking reactive animations back
// toward the base size regardless of the scale setting).
#[tauri::command]
pub fn resize_window(window: tauri::WebviewWindow, width: f64, height: f64) {
    let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }));
}

#[tauri::command]
pub fn get_monitor_size(window: tauri::WebviewWindow) -> (i32, i32) {
    window
        .gtk_window()
        .map(|gtk_window| crate::layer_shell::monitor_size(&gtk_window))
        .unwrap_or((1920, 1080))
}

#[tauri::command]
pub fn open_region_picker(app: AppHandle) {
    if let Some(w) = app.get_webview_window("region-picker") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }

    if let Ok(window) = WebviewWindowBuilder::new(
        &app,
        "region-picker",
        WebviewUrl::App("region.html".into()),
    )
    .title("CyberPet // Draw Wander Area")
    .decorations(false)
    .transparent(true)
    .visible(false)
    .build()
    {
        // Fills the whole monitor via layer-shell anchoring (see
        // layer_shell.rs) rather than sizing/positioning it ourselves,
        // which — same as the pet window — Wayland wouldn't let a
        // regular toplevel do from the client side anyway.
        if let Ok(gtk_window) = window.gtk_window() {
            crate::layer_shell::init_fill_monitor(&gtk_window);
        }
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn close_region_picker(app: AppHandle) {
    if let Some(w) = app.get_webview_window("region-picker") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn set_wander_bounds(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    bounds: Option<(i32, i32, i32, i32)>,
) {
    let new_config = {
        let mut cfg = shared.config.lock().unwrap();
        cfg.wander_bounds = bounds;
        cfg.save();
        cfg.clone()
    };
    let _ = app.emit("pet://config", new_config);
    if let Some(w) = app.get_webview_window("region-picker") {
        let _ = w.hide();
    }
}
