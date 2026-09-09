use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;

use crate::state::Shared;

/// Polls PipeWire's PulseAudio-compat layer for active microphone capture
/// streams (`pactl ... source-outputs`) belonging to a known voice-chat
/// app (Discord, WebCord, Vesktop, Mumble, ...). The presence of an open
/// capture stream from one of those apps is treated as "in a call" — this
/// is a heuristic (it can't tell whether the mic is actually being talked
/// into), not a true voice-activity detector.
pub fn spawn(shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let (enabled, apps) = {
                let cfg = shared.config.lock().unwrap();
                (cfg.vc_enabled, cfg.vc_apps.clone())
            };
            if enabled {
                let (active, app) = detect(&apps).await.unwrap_or((false, None));
                let mut vc = shared.vc.lock().unwrap();
                vc.active = active;
                vc.app = app;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn detect(apps: &[String]) -> Option<(bool, Option<String>)> {
    if let Some(r) = detect_json(apps).await {
        return Some(r);
    }
    detect_text_fallback(apps).await
}

async fn detect_json(apps: &[String]) -> Option<(bool, Option<String>)> {
    let out = Command::new("pactl")
        .args(["-f", "json", "list", "source-outputs"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json: Value = serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).ok()?;
    let arr = json.as_array()?;

    for entry in arr {
        let Some(props) = entry.get("properties") else {
            continue;
        };
        let bin = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();

        for app in apps {
            let needle = app.to_lowercase();
            if bin.contains(&needle) || name.contains(&needle) {
                let label = if name.is_empty() { bin.clone() } else { name.clone() };
                return Some((true, Some(label)));
            }
        }
    }
    Some((false, None))
}

async fn detect_text_fallback(apps: &[String]) -> Option<(bool, Option<String>)> {
    let out = Command::new("pactl")
        .args(["list", "source-outputs"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    for app in apps {
        if text.contains(&app.to_lowercase()) {
            return Some((true, Some(app.clone())));
        }
    }
    Some((false, None))
}
