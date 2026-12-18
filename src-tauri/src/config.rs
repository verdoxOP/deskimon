use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub active_pokemon_id: u32,
    pub wander_enabled: bool,
    pub typing_enabled: bool,
    pub music_enabled: bool,
    pub vc_enabled: bool,
    pub hide_on_fullscreen: bool,
    pub sleep_after_secs: u64,
    pub typing_decay_ms: u64,
    pub poll_interval_ms: u64,
    pub walk_speed: f64,
    pub scale: u32,
    pub vc_apps: Vec<String>,
    /// User-drawn wander area (x, y, width, height), in the same
    /// monitor-local pixel space as `move_window`/`get_monitor_size`.
    /// `None` means "wander the whole monitor" (the old default).
    /// `#[serde(default)]` so existing config.toml files saved before this
    /// field existed still load instead of silently resetting to defaults.
    #[serde(default)]
    pub wander_bounds: Option<(i32, i32, i32, i32)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            // Pikachu: electric type, fits a cyberpunk rice.
            active_pokemon_id: 25,
            wander_enabled: true,
            typing_enabled: true,
            music_enabled: true,
            vc_enabled: true,
            hide_on_fullscreen: true,
            sleep_after_secs: 180,
            typing_decay_ms: 1800,
            poll_interval_ms: 500,
            walk_speed: 40.0,
            scale: 150,
            wander_bounds: None,
            vc_apps: default_vc_apps(),
        }
    }
}

/// Matched (case-insensitively) against the app that holds the mic: the
/// PipeWire process/app name on Linux, the exe path or Store package name
/// on Windows.
fn default_vc_apps() -> Vec<String> {
    let apps: &[&str] = if cfg!(windows) {
        &["discord", "teams", "zoom", "slack", "teamspeak", "mumble", "skype", "whatsapp"]
    } else {
        &["discord", "webcord", "vesktop", "mumble", "teams-for-linux", "teamspeak"]
    };
    apps.iter().map(|app| app.to_string()).collect()
}

fn config_path() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("cyberpet");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.toml")
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        match std::fs::read_to_string(&path) {
            Ok(s) => toml::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = config_path();
        if let Ok(s) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }
}
