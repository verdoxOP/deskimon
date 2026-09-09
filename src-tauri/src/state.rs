use serde::Serialize;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PetState {
    Wander,
    Sleep,
    Typing,
    Dance,
    Vc,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateMeta {
    pub track: Option<String>,
    pub vc_app: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatePayload {
    pub state: PetState,
    pub meta: Option<StateMeta>,
}

#[derive(Default)]
pub struct MusicInfo {
    pub playing: bool,
    pub track: Option<String>,
}

#[derive(Default)]
pub struct VcInfo {
    pub active: bool,
    pub app: Option<String>,
}

/// Shared, cross-thread engine state. System pollers (evdev, playerctl,
/// pactl, hyprctl) each write into this from their own background task;
/// the ticker in `main.rs` reads it to compute the current `PetState`
/// on a fixed interval and broadcasts changes to the webviews.
pub struct Shared {
    pub config: Mutex<Config>,
    pub last_input_at: AtomicI64,
    pub last_key_at: AtomicI64,
    pub music: Mutex<MusicInfo>,
    pub vc: Mutex<VcInfo>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

impl Shared {
    pub fn new(config: Config) -> Self {
        Self {
            config: Mutex::new(config),
            last_input_at: AtomicI64::new(now_ms()),
            last_key_at: AtomicI64::new(0),
            music: Mutex::new(MusicInfo::default()),
            vc: Mutex::new(VcInfo::default()),
        }
    }

    pub fn touch_input(&self) {
        self.last_input_at.store(now_ms(), Ordering::Relaxed);
    }

    pub fn touch_key(&self) {
        let t = now_ms();
        self.last_input_at.store(t, Ordering::Relaxed);
        self.last_key_at.store(t, Ordering::Relaxed);
    }

    /// Priority, highest first: voice chat > typing > music > wander/sleep.
    pub fn compute(&self) -> StatePayload {
        let cfg = self.config.lock().unwrap().clone();
        let now = now_ms();

        if cfg.vc_enabled {
            let vc = self.vc.lock().unwrap();
            if vc.active {
                return StatePayload {
                    state: PetState::Vc,
                    meta: Some(StateMeta {
                        track: None,
                        vc_app: vc.app.clone(),
                    }),
                };
            }
        }

        if cfg.typing_enabled {
            let last_key = self.last_key_at.load(Ordering::Relaxed);
            if last_key > 0 && now - last_key < cfg.typing_decay_ms as i64 {
                return StatePayload {
                    state: PetState::Typing,
                    meta: None,
                };
            }
        }

        if cfg.music_enabled {
            let music = self.music.lock().unwrap();
            if music.playing {
                return StatePayload {
                    state: PetState::Dance,
                    meta: Some(StateMeta {
                        track: music.track.clone(),
                        vc_app: None,
                    }),
                };
            }
        }

        let last_input = self.last_input_at.load(Ordering::Relaxed);
        let idle_too_long = now - last_input > (cfg.sleep_after_secs as i64) * 1000;
        if !cfg.wander_enabled || idle_too_long {
            StatePayload {
                state: PetState::Sleep,
                meta: None,
            }
        } else {
            StatePayload {
                state: PetState::Wander,
                meta: None,
            }
        }
    }
}
