use std::sync::Arc;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::config::Config;
use crate::state::Shared;

/// One built menu (items + the assembled Menu). The tray icon and the pet
/// window's right-click popup each get their OWN independent instance —
/// tray-icon's native status-icon menu and muda's direct popup_menu() are
/// different native subsystems, and sharing one Menu object between them
/// causes a fatal "RefCell already borrowed" panic in muda when both try
/// to touch it around the same time. Toggling a checkbox in either menu
/// flips the shared Config and then explicitly re-syncs both menus'
/// visual checked state, so they never drift apart.
struct MenuItems {
    menu: Menu<tauri::Wry>,
    wander: CheckMenuItem<tauri::Wry>,
    typing: CheckMenuItem<tauri::Wry>,
    music: CheckMenuItem<tauri::Wry>,
    vc: CheckMenuItem<tauri::Wry>,
    fullscreen: CheckMenuItem<tauri::Wry>,
}

impl MenuItems {
    fn build(app: &AppHandle, cfg: &Config) -> tauri::Result<Self> {
        let settings = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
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
        let quit = MenuItem::with_id(app, "quit", "Quit CyberPet", true, None::<&str>)?;

        let menu = Menu::with_items(
            app,
            &[
                &settings, &sep1, &wander, &typing, &music, &vc, &fullscreen, &sep2, &quit,
            ],
        )?;

        Ok(Self {
            menu,
            wander,
            typing,
            music,
            vc,
            fullscreen,
        })
    }

    fn sync(&self, cfg: &Config) {
        let _ = self.wander.set_checked(cfg.wander_enabled);
        let _ = self.typing.set_checked(cfg.typing_enabled);
        let _ = self.music.set_checked(cfg.music_enabled);
        let _ = self.vc.set_checked(cfg.vc_enabled);
        let _ = self.fullscreen.set_checked(cfg.hide_on_fullscreen);
    }
}

pub fn setup(app: &AppHandle, shared: Arc<Shared>) -> tauri::Result<()> {
    let cfg = shared.config.lock().unwrap().clone();

    let tray_items = MenuItems::build(app, &cfg)?;
    let popup_items = MenuItems::build(app, &cfg)?;

    // Managed so `commands::show_context_menu` can pop this (separate!)
    // menu at the cursor when the pet window is right-clicked.
    app.manage(popup_items.menu.clone());
    // Cloned out before tray_items is moved into the closure below.
    let tray_menu = tray_items.menu.clone();

    let app_for_handler = app.clone();
    app.on_menu_event(move |app_handle, event| {
        match event.id().0.as_str() {
            "settings" => crate::commands::open_settings_window(&app_for_handler),
            "quit" => app_handle.exit(0),
            "toggle-wander" => toggle(&shared, &tray_items, &popup_items, |c| &mut c.wander_enabled),
            "toggle-typing" => toggle(&shared, &tray_items, &popup_items, |c| &mut c.typing_enabled),
            "toggle-music" => toggle(&shared, &tray_items, &popup_items, |c| &mut c.music_enabled),
            "toggle-vc" => toggle(&shared, &tray_items, &popup_items, |c| &mut c.vc_enabled),
            "toggle-fullscreen" => {
                toggle(&shared, &tray_items, &popup_items, |c| &mut c.hide_on_fullscreen)
            }
            _ => {}
        }
    });

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&tray_menu)
        .tooltip("CyberPet")
        .show_menu_on_left_click(true);
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;

    Ok(())
}

fn toggle(
    shared: &Arc<Shared>,
    tray: &MenuItems,
    popup: &MenuItems,
    field: impl FnOnce(&mut Config) -> &mut bool,
) {
    let updated = {
        let mut cfg = shared.config.lock().unwrap();
        let flag = field(&mut cfg);
        *flag = !*flag;
        cfg.save();
        cfg.clone()
    };
    tray.sync(&updated);
    popup.sync(&updated);
}
