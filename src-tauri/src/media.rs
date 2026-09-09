use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::process::Command;

use crate::state::Shared;

/// Polls `playerctl` for any actively-playing media player (MPRIS-backed:
/// Spotify, browsers, VLC, etc). Trivial to swap for a PipeWire/D-Bus MPRIS
/// subscription later; polling every 2s is cheap and simple.
pub fn spawn(shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let enabled = shared.config.lock().unwrap().music_enabled;
            if enabled {
                poll_once(&shared).await;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn poll_once(shared: &Arc<Shared>) {
    let output = Command::new("playerctl")
        .args([
            "-a",
            "metadata",
            "--format",
            "{{status}}\t{{artist}} - {{title}}",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    let mut playing = false;
    let mut track = None;

    if let Ok(out) = output {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if let Some((status, meta)) = line.split_once('\t') {
                if status.eq_ignore_ascii_case("Playing") {
                    playing = true;
                    track = Some(meta.trim().to_string());
                    break;
                }
            }
        }
    }

    let mut m = shared.music.lock().unwrap();
    m.playing = playing;
    m.track = track;
}
