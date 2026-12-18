#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod state;
mod tray;

// Platform backends: each module has the same small API on every OS, so the
// rest of the app (state machine, tray, commands, frontend) is shared.
//   input      — key presses / general activity
//   media      — "is music playing, and what"
//   voicechat  — "is a voice-chat app holding the mic open"
//   fullscreen — hide the pet while something is truly fullscreen
//   placement  — positioning the pet and region-picker windows
#[cfg(not(windows))]
mod layer_shell;

#[cfg(not(windows))]
#[path = "input_evdev.rs"]
mod input;
#[cfg(windows)]
#[path = "input_windows.rs"]
mod input;

#[cfg(not(windows))]
mod media;
#[cfg(windows)]
#[path = "media_windows.rs"]
mod media;

#[cfg(not(windows))]
mod voicechat;
#[cfg(windows)]
#[path = "voicechat_windows.rs"]
mod voicechat;

#[cfg(not(windows))]
#[path = "hyprland.rs"]
mod fullscreen;
#[cfg(windows)]
#[path = "fullscreen_windows.rs"]
mod fullscreen;

#[cfg(not(windows))]
#[path = "placement_linux.rs"]
mod placement;
#[cfg(windows)]
#[path = "placement_windows.rs"]
mod placement;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager};

use config::Config;
use state::Shared;

fn main() {
    // WebKitGTK's DMA-BUF compositing path crashes the whole process with
    // "Error 71 (Protocol error) dispatching to Wayland display" on
    // NVIDIA's proprietary Wayland driver. This env var (supported by
    // webkit2gtk >= 2.42) forces a compositing path that doesn't hit the
    // bug; harmless no-op on other GPUs. Must be set before the webview
    // is created, so it happens first thing here.
    //
    // On its own this trades the crash for a different bug: the
    // fallback path doesn't clear transparent regions correctly, so a
    // `transparent: true` window shows raw uninitialized framebuffer
    // memory (visible as static/noise) instead of the desktop behind
    // it. Pairing it with WEBKIT_DISABLE_COMPOSITING_MODE forces the
    // older plain-Cairo software path, which does handle alpha
    // correctly and fixes that.
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        if std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
    }

    let shared = Arc::new(Shared::new(Config::load()));

    tauri::Builder::default()
        // Must be the first plugin registered. Guards against exactly the
        // bug that caused a "two pets fighting over the same window,
        // config file and tray icon" mess: nothing previously stopped two
        // cyberpet processes running at once (e.g. a manual `cyberpet` launch
        // while the systemd unit is also running it). A second launch now
        // just focuses Settings on the existing instance and exits instead
        // of starting a duplicate.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            commands::open_settings_window(app);
        }))
        .plugin(tauri_plugin_shell::init())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::set_config,
            commands::get_state,
            commands::quit_app,
            commands::open_settings,
            commands::show_context_menu,
            commands::move_window,
            commands::resize_window,
            commands::get_monitor_size,
            commands::open_region_picker,
            commands::close_region_picker,
            commands::set_wander_bounds,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // The pet window is created with `visible: false` so this can
            // prepare it before it's ever shown — on Linux that converts it
            // into a layer-shell overlay surface (layer_shell.rs), which
            // only takes effect before the window is realized.
            if let Some(pet) = handle.get_webview_window("pet") {
                placement::init_pet(&pet);
                let _ = pet.show();
            }

            tray::setup(&handle, shared.clone())?;

            input::spawn_all(shared.clone());
            media::spawn(shared.clone());
            voicechat::spawn(shared.clone());
            fullscreen::spawn(handle.clone(), shared.clone());

            // Central ticker: computes the state machine and broadcasts
            // only when the observable state actually changes.
            let ticker_shared = shared.clone();
            let ticker_app = handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut last_json = String::new();
                loop {
                    let poll_ms = ticker_shared.config.lock().unwrap().poll_interval_ms;
                    let payload = ticker_shared.compute();
                    if let Ok(json) = serde_json::to_string(&payload) {
                        if json != last_json {
                            last_json = json;
                            let _ = ticker_app.emit("pet://state", &payload);
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(poll_ms.max(100))).await;
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running cyberpet");
}
