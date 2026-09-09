use std::sync::Arc;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::config::Config;
use crate::state::Shared;

/// Builds the single Menu instance shared by the tray icon and the pet
/// window's right-click context menu, and registers the one app-wide
/// menu-event handler that reacts to clicks from either.
pub fn setup(app: &AppHandle, shared: Arc<Shared>) -> tauri::Result<()> {
    let cfg = shared.config.lock().unwrap().clone();

    let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let wander = CheckMenuItem::with_id(
        app,
        "toggle-wander",
        "Idle wandering / sleep",
        true,
        cfg.wander_enabled,
        None::<&str>,
    )?;
    let typing = CheckMenuItem::with_id(
        app,
        "toggle-typing",
        "Typing reaction",
        true,
        cfg.typing_enabled,
        None::<&str>,
    )?;
    let music = CheckMenuItem::with_id(
        app,
        "toggle-music",
        "Music reaction",
        true,
        cfg.music_enabled,
        None::<&str>,
    )?;
    let vc = CheckMenuItem::with_id(
        app,
        "toggle-vc",
        "Voice-chat reaction",
        true,
        cfg.vc_enabled,
        None::<&str>,
    )?;
    let fullscreen = CheckMenuItem::with_id(
        app,
        "toggle-fullscreen",
        "Hide during fullscreen",
        true,
        cfg.hide_on_fullscreen,
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit CyberPet", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &settings_item,
            &sep1,
            &wander,
            &typing,
            &music,
            &vc,
            &fullscreen,
            &sep2,
            &quit_item,
        ],
    )?;

    // Managed so `commands::show_context_menu` can pop the same menu at
    // the cursor when the pet window is right-clicked.
    app.manage(menu.clone());

    let app_for_handler = app.clone();
    app.on_menu_event(move |app_handle, event| {
        match event.id().0.as_str() {
            "settings" => crate::commands::open_settings_window(&app_for_handler),
            "quit" => app_handle.exit(0),
            "toggle-wander" => apply(&shared, |c| &mut c.wander_enabled, wander.is_checked()),
            "toggle-typing" => apply(&shared, |c| &mut c.typing_enabled, typing.is_checked()),
            "toggle-music" => apply(&shared, |c| &mut c.music_enabled, music.is_checked()),
            "toggle-vc" => apply(&shared, |c| &mut c.vc_enabled, vc.is_checked()),
            "toggle-fullscreen" => {
                apply(&shared, |c| &mut c.hide_on_fullscreen, fullscreen.is_checked())
            }
            _ => {}
        }
    });

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .tooltip("CyberPet")
        .show_menu_on_left_click(true);
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;

    Ok(())
}

fn apply(
    shared: &Arc<Shared>,
    field: impl FnOnce(&mut Config) -> &mut bool,
    checked: tauri::Result<bool>,
) {
    let Ok(value) = checked else { return };
    let mut cfg = shared.config.lock().unwrap();
    *field(&mut cfg) = value;
    cfg.save();
}
