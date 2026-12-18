use std::sync::Arc;
use std::time::Duration;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};

use crate::state::Shared;

/// Windows counterpart of `voicechat.rs` (pactl capture streams).
///
/// Windows records which apps are using the microphone right now under
/// CapabilityAccessManager\ConsentStore\microphone — that's what powers the
/// mic icon in the taskbar. An entry whose `LastUsedTimeStop` is 0 (and
/// whose `LastUsedTimeStart` isn't) is an app holding the mic open. Desktop
/// apps live under `NonPackaged` with their exe path as the key name
/// (`C:#Users#…#Discord.exe`), Store apps directly under `microphone` with
/// their package name. Like the Linux heuristic, this means "the mic is
/// open in a known voice-chat app", not "someone is talking".
const MIC_STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

pub fn spawn(shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let (enabled, apps) = {
                let cfg = shared.config.lock().unwrap();
                (cfg.vc_enabled, cfg.vc_apps.clone())
            };
            if enabled {
                let (active, app) = detect(&apps);
                let mut vc = shared.vc.lock().unwrap();
                vc.active = active;
                vc.app = app;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

fn detect(apps: &[String]) -> (bool, Option<String>) {
    let mut in_use = mic_users(MIC_STORE);
    in_use.extend(mic_users(&format!(r"{MIC_STORE}\NonPackaged")));

    for key_name in in_use {
        let lower = key_name.to_lowercase();
        for app in apps {
            if lower.contains(&app.to_lowercase()) {
                return (true, Some(display_name(&key_name)));
            }
        }
    }
    (false, None)
}

/// `C:#Users#matt#AppData#Local#Discord#app-1.0.9#Discord.exe` -> `Discord`,
/// `MicrosoftTeams_8wekyb3d8bbwe` -> `MicrosoftTeams`
fn display_name(key_name: &str) -> String {
    let last = key_name.rsplit('#').next().unwrap_or(key_name);
    let last = last.strip_suffix(".exe").or_else(|| last.strip_suffix(".EXE")).unwrap_or(last);
    last.split('_').next().unwrap_or(last).to_string()
}

/// Names of the subkeys under `path` whose app currently has the mic open.
fn mic_users(path: &str) -> Vec<String> {
    let Some(parent) = RegKey::open(HKEY_CURRENT_USER, path) else {
        return Vec::new();
    };
    parent
        .subkey_names()
        .into_iter()
        .filter(|name| name != "NonPackaged")
        .filter(|name| {
            RegKey::open(parent.0, name).is_some_and(|key| {
                let start = key.read_u64("LastUsedTimeStart").unwrap_or(0);
                let stop = key.read_u64("LastUsedTimeStop").unwrap_or(1);
                start != 0 && stop == 0
            })
        })
        .collect()
}

/// Owned registry key handle, closed on drop.
struct RegKey(HKEY);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl RegKey {
    fn open(parent: HKEY, path: &str) -> Option<Self> {
        let path = wide(path);
        let mut key = HKEY::default();
        let status = unsafe { RegOpenKeyExW(parent, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
        (status == ERROR_SUCCESS).then_some(Self(key))
    }

    fn subkey_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut buffer = [0u16; 512];
        for index in 0.. {
            let mut len = buffer.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(&buffer[..len as usize]));
        }
        names
    }

    fn read_u64(&self, value: &str) -> Option<u64> {
        let value = wide(value);
        let mut data = 0u64;
        let mut size = std::mem::size_of::<u64>() as u32;
        let status = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(value.as_ptr()),
                None,
                None,
                Some(&mut data as *mut u64 as *mut u8),
                Some(&mut size),
            )
        };
        (status == ERROR_SUCCESS).then_some(data)
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::display_name;

    #[test]
    fn display_names_are_readable() {
        assert_eq!(
            display_name(r"C:#Users#matt#AppData#Local#Discord#app-1.0.9#Discord.exe"),
            "Discord"
        );
        assert_eq!(display_name("MicrosoftTeams_8wekyb3d8bbwe"), "MicrosoftTeams");
        assert_eq!(display_name("zoom"), "zoom");
    }
}
