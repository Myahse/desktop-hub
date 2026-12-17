use std::path::PathBuf;

/// Prevent overlapping Hub instances (common cause of WebView2 access violations on Windows).
pub fn acquire_or_focus_existing() -> bool {
    let Some(path) = instance_lock_path() else {
        return true;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    if path.is_file() {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(pid) = raw.trim().parse::<u32>() {
                #[cfg(windows)]
                if crate::shell_recovery::process_alive(pid) {
                    focus_existing_window();
                    return false;
                }
            }
        }
    }

    let _ = std::fs::write(&path, std::process::id().to_string());
    true
}

pub fn release_lock() {
    if let Some(path) = instance_lock_path() {
        let _ = std::fs::remove_file(path);
    }
}

fn instance_lock_path() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(|dir| PathBuf::from(dir).join("com.widgetdesktop.app").join("instance.lock"))
}

#[cfg(windows)]
fn focus_existing_window() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    unsafe {
        if let Ok(hwnd) = FindWindowW(None, w!("Desktop Hub")) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

#[cfg(not(windows))]
fn focus_existing_window() {}
