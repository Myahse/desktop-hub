//! Small native helpers for the taskbar: per-app volume (scroll on an app icon or on
//! the music chip) and "show desktop" (the line at the end of the bar).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppVolume {
    /// 0.0–1.0; the loudest of the app's audio sessions.
    pub level: f32,
    pub muted: bool,
}

/// Changes the volume of every audio session belonging to `target` by `delta`.
///
/// `target` is an exe name ("Discord.exe") or a media app id as Windows reports it
/// ("Spotify.exe", "SpotifyAB.SpotifyMusic_…!Spotify", "chrome"); sessions match when
/// their process's exe name appears in it. None when the app is not playing sound.
#[tauri::command]
pub async fn app_volume_adjust(target: String, delta: f32) -> Result<Option<AppVolume>, String> {
    tauri::async_runtime::spawn_blocking(move || imp::adjust(&target, delta))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn app_volume_get(target: String) -> Result<Option<AppVolume>, String> {
    tauri::async_runtime::spawn_blocking(move || imp::adjust(&target, 0.0))
        .await
        .map_err(|e| e.to_string())
}

/// Minimizes every window to show the desktop, or brings them back (Win+D).
#[tauri::command]
pub async fn show_desktop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(imp::show_desktop)
        .await
        .map_err(|e| e.to_string())
}

/// For the native taskbar, which already runs off the main thread.
pub fn adjust_volume_now(target: &str, delta: f32) -> Option<AppVolume> {
    imp::adjust(target, delta)
}

/// The apps with sound now: (exe name without .exe, volume). Call it off the UI thread.
#[cfg(windows)]
pub fn mixer() -> Vec<(String, AppVolume)> {
    imp::stems().into_iter().filter_map(|s| imp::adjust(&s, 0.0).map(|v| (s, v))).collect()
}

pub fn show_desktop_now() {
    imp::show_desktop();
}

/// The exe stem a session must have to belong to `target`.
fn matches(target: &str, exe_stem: &str) -> bool {
    if exe_stem.is_empty() {
        return false;
    }
    let target = target.to_ascii_lowercase();
    let target = target.trim_end_matches(".exe");
    if target == exe_stem {
        return true;
    }
    // App ids like "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify" or "Spotify.exe".
    target
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == exe_stem)
}

#[cfg(windows)]
mod imp {
    use super::{matches, AppVolume};
    use std::path::Path;
    use std::sync::Mutex;
    use windows::core::{Interface, PWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN,
    };

    static LOCK: Mutex<()> = Mutex::new(());

    fn exe_stem(pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return String::new();
            };
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(handle);
            if !ok {
                return String::new();
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        }
    }

    /// The programs that have a sound session (once each), Windows' own sounds left out.
    pub fn stems() -> Vec<String> {
        let read = || -> windows::core::Result<Vec<String>> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let manager = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                let mut out: Vec<String> = Vec::new();
                for i in 0..sessions.GetCount()? {
                    let Ok(control) = sessions.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                    let stem = exe_stem(control.GetProcessId().unwrap_or(0));
                    if !stem.is_empty() && !stem.eq_ignore_ascii_case("desktop-hub") && !out.contains(&stem) {
                        out.push(stem);
                    }
                }
                out.sort();
                Ok(out)
            }
        };
        read().unwrap_or_default()
    }

    pub fn adjust(target: &str, delta: f32) -> Option<AppVolume> {
        let _guard = LOCK.lock().ok()?;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let manager = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok()?;
            let sessions = manager.GetSessionEnumerator().ok()?;
            let count = sessions.GetCount().ok()?;

            let mut found: Vec<ISimpleAudioVolume> = Vec::new();
            for i in 0..count {
                let Ok(control) = sessions.GetSession(i) else { continue };
                let Ok(control2) = control.cast::<IAudioSessionControl2>() else { continue };
                let pid = control2.GetProcessId().unwrap_or(0);
                if !matches(target, &exe_stem(pid)) {
                    continue;
                }
                if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
                    found.push(volume);
                }
            }
            if found.is_empty() {
                return None;
            }
            // All of an app's sessions move together, from the loudest one's level.
            let current = found
                .iter()
                .filter_map(|v| v.GetMasterVolume().ok())
                .fold(0.0f32, f32::max);
            let level = (current + delta).clamp(0.0, 1.0);
            if delta != 0.0 {
                for volume in &found {
                    let _ = volume.SetMasterVolume(level, std::ptr::null());
                    if level > 0.0 {
                        let _ = volume.SetMute(false, std::ptr::null());
                    }
                }
            }
            let muted = found.iter().all(|v| v.GetMute().map(|m| m.as_bool()).unwrap_or(false));
            Some(AppVolume { level, muted })
        }
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                    ..Default::default()
                },
            },
        }
    }

    pub fn show_desktop() {
        let d = VIRTUAL_KEY(b'D' as u16);
        let inputs = [key(VK_LWIN, false), key(d, false), key(d, true), key(VK_LWIN, true)];
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::AppVolume;

    pub fn adjust(_target: &str, _delta: f32) -> Option<AppVolume> {
        None
    }

    pub fn show_desktop() {}
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn matches_exe_names_and_app_ids() {
        assert!(matches("Discord.exe", "discord"));
        assert!(matches("Spotify.exe", "spotify"));
        assert!(matches("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "spotify"));
        assert!(matches("chrome", "chrome"));
        assert!(!matches("Spotify.exe", "spot"));
        assert!(!matches("Discord.exe", ""));
    }
}
