//! Window placement on Windows: ordinary top-level windows can be moved
//! freely, so this is plain Tauri positioning. Coordinates are
//! monitor-local physical pixels, the same space the Linux layer-shell
//! version and the frontend (`move_window`, `get_monitor_size`, the
//! region picker's devicePixelRatio maths) already use.

use tauri::{AppHandle, Manager, Monitor, PhysicalPosition, WebviewWindow};

fn monitor_of(window: &WebviewWindow) -> Option<Monitor> {
    window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
}

/// Nothing to convert: the window config (transparent, undecorated,
/// always on top, no taskbar entry, never focused) already makes the pet
/// an overlay on Windows.
pub fn init_pet(_window: &WebviewWindow) {}

pub fn move_pet(window: &WebviewWindow, x: i32, y: i32) {
    if let Some(monitor) = monitor_of(window) {
        let origin = monitor.position();
        let _ = window.set_position(PhysicalPosition::new(origin.x + x, origin.y + y));
    }
}

pub fn monitor_size(window: &WebviewWindow) -> (i32, i32) {
    monitor_of(window)
        .map(|monitor| {
            let size = monitor.size();
            (size.width as i32, size.height as i32)
        })
        .unwrap_or((1920, 1080))
}

/// Covers the monitor the pet is on, so the drawn box is in that monitor's space.
pub fn init_region_picker(app: &AppHandle, window: &WebviewWindow) {
    let monitor = app
        .get_webview_window("pet")
        .and_then(|pet| monitor_of(&pet))
        .or_else(|| monitor_of(window));
    if let Some(monitor) = monitor {
        let _ = window.set_position(*monitor.position());
        let _ = window.set_size(*monitor.size());
    }
    let _ = window.set_always_on_top(true);
    let _ = window.set_skip_taskbar(true);
}
