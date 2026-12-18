//! Window placement on Linux/Wayland: plain toplevels can't position
//! themselves, so the pet and the region picker become gtk-layer-shell
//! surfaces (see layer_shell.rs).

use tauri::{AppHandle, WebviewWindow};

use crate::layer_shell;

/// Called once, before the pet window is first shown.
pub fn init_pet(window: &WebviewWindow) {
    if let Ok(gtk_window) = window.gtk_window() {
        layer_shell::init(&gtk_window);
    }
}

/// `x`/`y` are monitor-local, the same space as `monitor_size`.
pub fn move_pet(window: &WebviewWindow, x: i32, y: i32) {
    if let Ok(gtk_window) = window.gtk_window() {
        layer_shell::set_position(&gtk_window, x, y);
    }
}

pub fn monitor_size(window: &WebviewWindow) -> (i32, i32) {
    window
        .gtk_window()
        .map(|gtk_window| layer_shell::monitor_size(&gtk_window))
        .unwrap_or((1920, 1080))
}

/// Makes the (still hidden) region picker cover the whole monitor.
pub fn init_region_picker(_app: &AppHandle, window: &WebviewWindow) {
    if let Ok(gtk_window) = window.gtk_window() {
        layer_shell::init_fill_monitor(&gtk_window);
    }
}
