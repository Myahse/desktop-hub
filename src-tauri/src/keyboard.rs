//! Keyboard layout of the app in front, for the taskbar's layout chip ("FRA").
//!
//! Layouts are per thread on Windows, so the chip reads the foreground window's
//! thread. A click on the shell never takes the foreground (it is a no-activate
//! window), but if one of our own windows is in front the last outside window is
//! used, so the chip keeps naming the layout the user is typing with.

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardLayoutInfo {
    /// Layout handle, passed back to `switch_keyboard_layout`.
    pub id: i64,
    /// Three-letter tag shown on the chip, such as "FRA" or "ENG".
    pub short: String,
    /// Full language name, such as "French (France)".
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardLayouts {
    pub current: Option<KeyboardLayoutInfo>,
    pub layouts: Vec<KeyboardLayoutInfo>,
}

/// For the native taskbar (already off the main thread).
pub fn layouts_now() -> KeyboardLayouts {
    imp::layouts()
}

pub fn switch_now(id: Option<i64>) -> KeyboardLayouts {
    imp::switch(id);
    std::thread::sleep(std::time::Duration::from_millis(120));
    imp::layouts()
}

#[tauri::command]
pub async fn keyboard_layouts() -> Result<KeyboardLayouts, String> {
    tauri::async_runtime::spawn_blocking(imp::layouts)
        .await
        .map_err(|e| e.to_string())
}

/// Switches the app in front to `id`, or to the next layout when `id` is None.
#[tauri::command]
pub async fn switch_keyboard_layout(id: Option<i64>) -> Result<KeyboardLayouts, String> {
    tauri::async_runtime::spawn_blocking(move || {
        imp::switch(id);
        // The target thread applies the change when it pumps the message.
        std::thread::sleep(std::time::Duration::from_millis(120));
        imp::layouts()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Lets a text field in the taskbar (search) take typing. The shell never takes the
/// foreground on a click, so it is given focus explicitly, and on release the app
/// that was in front gets it back.
#[tauri::command]
pub async fn shell_keyboard_focus(app: AppHandle, take: bool, window: Option<String>) -> Result<(), String> {
    // the taskbar shell by default; desktop widgets (the "pin" layer) ask for themselves
    let shell = app.get_webview_window(window.as_deref().unwrap_or("shell"));
    if take {
        tauri::async_runtime::spawn_blocking(imp::remember_return_target)
            .await
            .map_err(|e| e.to_string())?;
        if let Some(win) = shell {
            win.set_focus().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(imp::return_focus)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
mod imp {
    use super::{KeyboardLayoutInfo, KeyboardLayouts};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::Globalization::{
        GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SABBREVLANGNAME, LOCALE_SLOCALIZEDDISPLAYNAME,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, GetKeyboardLayoutList, HKL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsWindow, PostMessageW,
        SetForegroundWindow, WM_INPUTLANGCHANGEREQUEST,
    };

    /// Last foreground window that was not ours.
    static TARGET: AtomicIsize = AtomicIsize::new(0);
    /// Window that had the foreground before the shell took it for typing.
    static RETURN_TO: AtomicIsize = AtomicIsize::new(0);
    /// `HKL_NEXT` for WM_INPUTLANGCHANGEREQUEST.
    const HKL_NEXT: isize = 1;
    const MAX_LAYOUTS: usize = 32;

    fn target() -> Option<HWND> {
        unsafe {
            let fg = GetForegroundWindow();
            if !fg.0.is_null() {
                let mut pid = 0u32;
                GetWindowThreadProcessId(fg, Some(&mut pid));
                if pid != std::process::id() {
                    TARGET.store(fg.0 as isize, Ordering::SeqCst);
                    return Some(fg);
                }
            }
            let last = HWND(TARGET.load(Ordering::SeqCst) as *mut _);
            if !last.0.is_null() && IsWindow(Some(last)).as_bool() {
                return Some(last);
            }
            None
        }
    }

    fn locale_string(name: &[u16], kind: u32) -> Option<String> {
        unsafe {
            let mut buf = [0u16; 96];
            let len = GetLocaleInfoEx(PCWSTR(name.as_ptr()), kind, Some(&mut buf));
            if len <= 1 {
                return None;
            }
            Some(String::from_utf16_lossy(&buf[..(len as usize - 1)]))
        }
    }

    fn describe(hkl: HKL) -> KeyboardLayoutInfo {
        let lang = (hkl.0 as usize & 0xffff) as u32;
        let mut name = [0u16; 86];
        let len = unsafe { LCIDToLocaleName(lang, Some(&mut name), 0) };
        let (short, full) = if len > 1 {
            (
                locale_string(&name, LOCALE_SABBREVLANGNAME).unwrap_or_default(),
                locale_string(&name, LOCALE_SLOCALIZEDDISPLAYNAME).unwrap_or_default(),
            )
        } else {
            (String::new(), String::new())
        };
        let short = if short.is_empty() { format!("{lang:04X}") } else { short.to_uppercase() };
        KeyboardLayoutInfo {
            id: hkl.0 as i64,
            name: if full.is_empty() { short.clone() } else { full },
            short,
        }
    }

    pub fn layouts() -> KeyboardLayouts {
        unsafe {
            let current = target().map(|hwnd| {
                let thread = GetWindowThreadProcessId(hwnd, None);
                describe(GetKeyboardLayout(thread))
            });
            let mut list = [HKL::default(); MAX_LAYOUTS];
            let count = GetKeyboardLayoutList(Some(&mut list)).max(0) as usize;
            let layouts = list[..count.min(MAX_LAYOUTS)].iter().map(|&hkl| describe(hkl)).collect();
            KeyboardLayouts { current, layouts }
        }
    }

    pub fn remember_return_target() {
        let hwnd = target().map(|h| h.0 as isize).unwrap_or(0);
        RETURN_TO.store(hwnd, Ordering::SeqCst);
    }

    pub fn return_focus() {
        unsafe {
            let fg = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            // Only hand focus back if the shell still has it; the user may have
            // clicked another app meanwhile.
            if pid != std::process::id() {
                return;
            }
            let back = HWND(RETURN_TO.swap(0, Ordering::SeqCst) as *mut _);
            if !back.0.is_null() && IsWindow(Some(back)).as_bool() {
                let _ = SetForegroundWindow(back);
            }
        }
    }

    pub fn switch(id: Option<i64>) {
        let Some(hwnd) = target() else { return };
        let lparam = id.map(|v| v as isize).unwrap_or(HKL_NEXT);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(lparam));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::KeyboardLayouts;

    pub fn layouts() -> KeyboardLayouts {
        KeyboardLayouts { current: None, layouts: Vec::new() }
    }

    pub fn switch(_id: Option<i64>) {}

    pub fn remember_return_target() {}

    pub fn return_focus() {}
}
