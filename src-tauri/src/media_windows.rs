use std::sync::Arc;
use std::time::Duration;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use crate::state::Shared;

/// Windows counterpart of `media.rs` (playerctl/MPRIS).
///
/// Reads the System Media Transport Controls: the same sessions Windows
/// shows in its volume/media flyout, so Spotify, browsers (YouTube, SoundCloud,
/// …), the Media Player app and anything else that reports what it's playing
/// all count. Polled every 2s on its own thread, like the Linux version.
pub fn spawn(shared: Arc<Shared>) {
    let spawned = std::thread::Builder::new()
        .name("cyberpet-media".into())
        .spawn(move || {
            // WinRT needs the thread in a COM apartment; "already
            // initialized" is fine, so the result is ignored.
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            loop {
                let enabled = shared.config.lock().unwrap().music_enabled;
                if enabled {
                    let (playing, track) = now_playing().unwrap_or((false, None));
                    let mut m = shared.music.lock().unwrap();
                    m.playing = playing;
                    m.track = track;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    if let Err(e) = spawned {
        eprintln!("cyberpet: could not start the media watcher ({e}), music reactions disabled");
    }
}

fn now_playing() -> windows::core::Result<(bool, Option<String>)> {
    let manager = SessionManager::RequestAsync()?.get()?;
    let sessions = manager.GetSessions()?;
    for session in sessions {
        let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
        if status != PlaybackStatus::Playing {
            continue;
        }
        let track = session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
            .ok()
            .and_then(|props| {
                let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
                let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
                match (artist.trim(), title.trim()) {
                    ("", "") => None,
                    ("", title) => Some(title.to_string()),
                    (artist, "") => Some(artist.to_string()),
                    (artist, title) => Some(format!("{artist} - {title}")),
                }
            });
        return Ok((true, track));
    }
    Ok((false, None))
}
