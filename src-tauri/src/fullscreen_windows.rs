use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowRect, GetWindowThreadProcessId,
};

use crate::state::Shared;

/// Windows counterpart of `hyprland.rs`: hides the pet while something is
/// truly fullscreen, and shows it again afterwards.
///
/// Two signals, either one hides the pet:
/// - the shell's own notification state (exclusive-fullscreen games,
///   presentations, "busy" fullscreen apps), and
/// - the foreground window covering its whole monitor, taskbar included —
///   borderless-fullscreen games, F11 browsers and video players. A
///   maximized window doesn't count: it stops at the taskbar.
pub fn spawn(app: AppHandle, shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        let mut hidden = false;
        loop {
            let enabled = shared.config.lock().unwrap().hide_on_fullscreen;
            let should_hide = enabled && is_fullscreen_active();

            if should_hide != hidden {
                if let Some(w) = app.get_webview_window("pet") {
                    let _ = if should_hide { w.hide() } else { w.show() };
                }
                hidden = should_hide;
            }

            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    });
}

fn is_fullscreen_active() -> bool {
    let shell_says_fullscreen = matches!(
        unsafe { SHQueryUserNotificationState() },
        Ok(state) if state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE
    );
    shell_says_fullscreen || foreground_covers_monitor()
}

fn foreground_covers_monitor() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() || hwnd == unsafe { GetShellWindow() } || is_shell_surface(hwnd) {
        return false;
    }

    // our own windows (the pet, Settings) never count
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == std::process::id() {
        return false;
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return false;
    }
    let screen = info.rcMonitor;
    rect.left <= screen.left && rect.top <= screen.top && rect.right >= screen.right && rect.bottom >= screen.bottom
}

/// The desktop and taskbar windows cover the screen too, but aren't "fullscreen apps".
fn is_shell_surface(hwnd: HWND) -> bool {
    let mut buffer = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
    if len <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buffer[..len as usize]);
    matches!(
        class.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}
