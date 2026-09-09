use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tokio::process::Command;

use crate::state::Shared;

/// Hyprland-specific: hides the pet window while the currently focused
/// window is truly fullscreen, and restores it otherwise. Window rules in
/// `hypr/cyberpet.conf` handle pinning across workspaces; this poller
/// handles the fullscreen-hide behavior explicitly via `hyprctl`, rather
/// than relying on undocumented compositor defaults.
///
/// No-ops entirely (and exits) if `hyprctl` isn't on PATH, so the rest of
/// the app still works fine on non-Hyprland compositors.
pub fn spawn(app: AppHandle, shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        if Command::new("hyprctl")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .await
            .is_err()
        {
            eprintln!("cyberpet: hyprctl not found, fullscreen auto-hide disabled");
            return;
        }

        let mut hidden = false;
        loop {
            let enabled = shared.config.lock().unwrap().hide_on_fullscreen;
            let should_hide = enabled && check_fullscreen().await.unwrap_or(false);

            if should_hide != hidden {
                if let Some(w) = app.get_webview_window("pet") {
                    let _ = if should_hide { w.hide() } else { w.show() };
                }
                hidden = should_hide;
            }

            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    });
}

async fn check_fullscreen() -> Option<bool> {
    let out = Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json: Value = serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).ok()?;

    // Hyprland has changed the shape of this field across versions; check
    // every variant we know of rather than assuming one.
    if let Some(b) = json.get("fullscreen").and_then(|v| v.as_bool()) {
        return Some(b);
    }
    if let Some(n) = json.get("fullscreen").and_then(|v| v.as_i64()) {
        return Some(n != 0);
    }
    if let Some(n) = json.get("fullscreenMode").and_then(|v| v.as_i64()) {
        return Some(n != 0);
    }
    None
}
