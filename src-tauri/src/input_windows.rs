use std::sync::Arc;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO};

use crate::state::Shared;

/// Windows counterpart of `input_evdev.rs`.
///
/// Typing: polls the async key state of every keyboard virtual-key code
/// (0x08..=0xFE, so the mouse buttons 0x01..=0x06 are skipped) and counts a
/// key going from up to down as a key press. Only that single "a key was
/// pressed" fact ever leaves this module: which key it was is never stored
/// or sent anywhere.
///
/// General activity (mouse included): `GetLastInputInfo`, the same counter
/// Windows uses for its own idle timeout.
///
/// Neither needs elevated rights or a global hook, and polling every 30ms
/// catches normal typing (a key stays down for ~80ms or more).
const POLL: Duration = Duration::from_millis(30);
const FIRST_KEY: usize = 0x08;
const LAST_KEY: usize = 0xFE;

pub fn spawn_all(shared: Arc<Shared>) {
    let spawned = std::thread::Builder::new()
        .name("cyberpet-input".into())
        .spawn(move || {
            let mut was_down = [false; 256];
            let mut last_input_tick = 0u32;
            loop {
                let mut pressed = false;
                for (vk, was) in was_down.iter_mut().enumerate().take(LAST_KEY + 1).skip(FIRST_KEY) {
                    // High bit set = the key is currently down.
                    let state = unsafe { GetAsyncKeyState(vk as i32) } as u16;
                    let down = state & 0x8000 != 0;
                    if down && !*was {
                        pressed = true;
                    }
                    *was = down;
                }
                if pressed {
                    shared.touch_key();
                }

                let mut info = LASTINPUTINFO {
                    cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                    dwTime: 0,
                };
                if unsafe { GetLastInputInfo(&mut info) }.as_bool() && info.dwTime != last_input_tick {
                    last_input_tick = info.dwTime;
                    shared.touch_input();
                }

                std::thread::sleep(POLL);
            }
        });
    if let Err(e) = spawned {
        eprintln!("cyberpet: could not start the input watcher ({e}), typing reactions disabled");
    }
}
