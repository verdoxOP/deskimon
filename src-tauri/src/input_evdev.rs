use std::sync::Arc;

use evdev::{EventType, Key};

use crate::state::Shared;

/// Enumerates `/dev/input/event*` and spawns one listener task per device
/// that exposes key events. Keyboards (identified by supporting common
/// letter keys) drive the "typing" state; anything else (mice, touchpads)
/// only resets the general idle timer.
///
/// Requires read access to /dev/input/event*, which on most distros means
/// the user must be a member of the `input` group (see scripts/setup.sh).
/// If a device can't be opened (permission denied), it is skipped with a
/// warning rather than failing the whole app.
pub fn spawn_all(shared: Arc<Shared>) {
    let devices = evdev::enumerate().collect::<Vec<_>>();

    if devices.is_empty() {
        eprintln!("cyberpet: no /dev/input/event* devices could be enumerated");
    }

    for (path, device) in devices {
        let has_keys = device.supported_events().contains(EventType::KEY);
        if !has_keys {
            continue;
        }
        let is_keyboard = device
            .supported_keys()
            .map(|keys| keys.contains(Key::KEY_SPACE) && keys.contains(Key::KEY_ENTER))
            .unwrap_or(false);

        let shared = shared.clone();
        let path_dbg = path.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = listen_device(device, is_keyboard, &shared).await {
                eprintln!(
                    "cyberpet: input device {:?} stopped ({e}). \
                     If this is a permission error, add your user to the `input` group \
                     (see scripts/setup.sh) and restart.",
                    path_dbg
                );
            }
        });
    }
}

async fn listen_device(
    device: evdev::Device,
    is_keyboard: bool,
    shared: &Arc<Shared>,
) -> std::io::Result<()> {
    let mut stream = device.into_event_stream()?;
    loop {
        let ev = stream.next_event().await?;
        match ev.event_type() {
            EventType::KEY if ev.value() == 1 => {
                if is_keyboard {
                    shared.touch_key();
                } else {
                    shared.touch_input();
                }
            }
            EventType::RELATIVE | EventType::ABSOLUTE => {
                shared.touch_input();
            }
            _ => {}
        }
    }
}
