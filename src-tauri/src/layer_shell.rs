//! Direct FFI bindings to libgtk-layer-shell, used to make the pet window
//! freely, arbitrarily positionable on Wayland.
//!
//! Why this exists: on Wayland, a regular top-level window (xdg_toplevel —
//! what Tauri creates by default) cannot be positioned by the client at
//! all. `WebviewWindow::set_position()`/`outer_position()` are silent
//! no-ops there (confirmed empirically: outerPosition() always reports
//! (0,0), and setPosition() never throws but never moves anything either).
//! This is a Wayland protocol restriction, not a bug — only the
//! compositor is allowed to place a plain toplevel. Hyprland's own
//! scripting API on this system (a Lua config layer, `hl.dsp.*`) doesn't
//! expose working pixel-exact window movement either (extensively
//! probed; see git history/PR discussion).
//!
//! The actual, portable, Wayland-native fix is the wlr-layer-shell
//! protocol extension (zwlr_layer_shell_v1), via the gtk-layer-shell C
//! library: it explicitly grants the client control over an overlay
//! surface's position through anchor + margin. Anchoring to the top-left
//! corner and treating (margin-left, margin-top) as (x, y) gives free 2D
//! positioning, updatable at any time — which is exactly the "walk
//! anywhere on screen" behavior this app needs. No Rust crate for this is
//! actively maintained, so these are minimal direct bindings to the
//! handful of C functions actually needed.

use std::os::raw::c_int;

#[allow(non_camel_case_types)]
type GtkWindowPtr = *mut gtk_sys::GtkWindow;

#[repr(C)]
#[derive(Clone, Copy)]
pub enum Edge {
    Left = 0,
    Right = 1,
    Top = 2,
    Bottom = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub enum Layer {
    Overlay = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub enum KeyboardMode {
    None = 0,
    OnDemand = 2,
}

#[link(name = "gtk-layer-shell")]
extern "C" {
    fn gtk_layer_init_for_window(window: GtkWindowPtr);
    fn gtk_layer_set_layer(window: GtkWindowPtr, layer: c_int);
    fn gtk_layer_set_anchor(window: GtkWindowPtr, edge: c_int, anchor: c_int);
    fn gtk_layer_set_margin(window: GtkWindowPtr, edge: c_int, margin_size: c_int);
    fn gtk_layer_set_keyboard_mode(window: GtkWindowPtr, mode: c_int);
}

/// Converts `window` into a layer-shell overlay surface anchored at its
/// top-left corner. Must run before the window is first shown (layer-shell
/// requires init before realize) — call this with a window created with
/// `visible: false`, then show it yourself afterward.
pub fn init(gtk_window: &gtk::ApplicationWindow) {
    use glib::translate::ToGlibPtr;
    use glib::Cast;
    let ptr: GtkWindowPtr = gtk_window.upcast_ref::<gtk::Window>().to_glib_none().0;
    unsafe {
        gtk_layer_init_for_window(ptr);
        gtk_layer_set_layer(ptr, Layer::Overlay as c_int);
        gtk_layer_set_keyboard_mode(ptr, KeyboardMode::None as c_int);
        gtk_layer_set_anchor(ptr, Edge::Left as c_int, 1);
        gtk_layer_set_anchor(ptr, Edge::Top as c_int, 1);
        gtk_layer_set_anchor(ptr, Edge::Right as c_int, 0);
        gtk_layer_set_anchor(ptr, Edge::Bottom as c_int, 0);
    }
}

/// Converts `window` into a layer-shell surface that fills its entire
/// output (all four edges anchored, zero margins) and can take keyboard
/// input on demand — used for the region-picker overlay (draw-a-wander-
/// box), which needs to cover the whole screen and read Escape/clicks,
/// unlike the pet itself which never wants keyboard focus.
pub fn init_fill_monitor(gtk_window: &gtk::ApplicationWindow) {
    use glib::translate::ToGlibPtr;
    use glib::Cast;
    let ptr: GtkWindowPtr = gtk_window.upcast_ref::<gtk::Window>().to_glib_none().0;
    unsafe {
        gtk_layer_init_for_window(ptr);
        gtk_layer_set_layer(ptr, Layer::Overlay as c_int);
        gtk_layer_set_keyboard_mode(ptr, KeyboardMode::OnDemand as c_int);
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            gtk_layer_set_anchor(ptr, edge as c_int, 1);
            gtk_layer_set_margin(ptr, edge as c_int, 0);
        }
    }
}

/// Repositions the surface within its current output by setting the
/// left/top margins. This is what actually makes wandering possible.
pub fn set_position(gtk_window: &gtk::ApplicationWindow, x: i32, y: i32) {
    use glib::translate::ToGlibPtr;
    use glib::Cast;
    let ptr: GtkWindowPtr = gtk_window.upcast_ref::<gtk::Window>().to_glib_none().0;
    unsafe {
        gtk_layer_set_margin(ptr, Edge::Left as c_int, x);
        gtk_layer_set_margin(ptr, Edge::Top as c_int, y);
    }
}

/// The size of whichever monitor this surface actually landed on.
///
/// Tauri's own `currentMonitor()` (JS) can't be trusted here anymore —
/// it has no idea this window got converted to a layer-shell surface
/// behind its back, and gtk-layer-shell picks its own output
/// independently. Querying it directly through GDK keeps the wander
/// bounds consistent with wherever the surface actually is (mismatched
/// bounds were making the wander area tiny — pet visibly stuck pacing
/// a small box).
pub fn monitor_size(gtk_window: &gtk::ApplicationWindow) -> (i32, i32) {
    use gdk::prelude::*;
    use gtk::prelude::*;

    gtk_window
        .window()
        .and_then(|gdk_window| gdk_window.display().monitor_at_window(&gdk_window))
        .map(|monitor| {
            let geo = monitor.geometry();
            (geo.width(), geo.height())
        })
        .unwrap_or((1920, 1080))
}
