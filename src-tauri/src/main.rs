#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod hyprland;
mod input_evdev;
mod media;
mod state;
mod tray;
mod voicechat;

use std::sync::Arc;
use std::time::Duration;

use tauri::Emitter;

use config::Config;
use state::Shared;

fn main() {
    // WebKitGTK's DMA-BUF compositing path crashes the whole process with
    // "Error 71 (Protocol error) dispatching to Wayland display" on
    // NVIDIA's proprietary Wayland driver. This env var (supported by
    // webkit2gtk >= 2.42) forces a compositing path that doesn't hit the
    // bug; harmless no-op on other GPUs. Must be set before the webview
    // is created, so it happens first thing here.
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    let shared = Arc::new(Shared::new(Config::load()));

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::set_config,
            commands::get_state,
            commands::quit_app,
            commands::open_settings,
            commands::show_context_menu,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            tray::setup(&handle, shared.clone())?;

            input_evdev::spawn_all(shared.clone());
            media::spawn(shared.clone());
            voicechat::spawn(shared.clone());
            hyprland::spawn(handle.clone(), shared.clone());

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
