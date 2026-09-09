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

    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("CyberPet // Settings")
        .inner_size(420.0, 640.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .center()
        .build();
}

#[tauri::command]
pub fn show_context_menu(menu: State<'_, Menu<tauri::Wry>>, window: tauri::WebviewWindow) {
    let _ = window.popup_menu(&*menu);
}
