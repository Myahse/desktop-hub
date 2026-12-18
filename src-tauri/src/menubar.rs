//! Native side of the macOS-style menu bar. It reserves the bar's strip at the top of
//! the screen as a Windows AppBar and hands the hidden taskbar's strip back to windows,
//! so maximized windows run from under the menu bar to the bottom edge, as on a Mac
//! with the Dock hidden. It also reports which app is in front for the bold app name.
//! Explorer forgets an AppBar whose window is gone and the crash watchdog restores the
//! normal work area, so a crash never leaves the screen short or the taskbar covering
//! windows; `on_shell_released` does the same when desktop mode ends.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use tauri::{AppHandle, Manager};

/// Menu bar height in CSS pixels as last reported by the shell; 0 means no bar.
static BAR_CSS_HEIGHT: AtomicI32 = AtomicI32::new(0);
/// Height (CSS px) the taskbar keeps for itself at the bottom when it is always shown,
/// so maximized windows end above it; 0 lets windows reach the screen edge.
static DOCK_CSS_RESERVE: AtomicI32 = AtomicI32::new(0);
/// Desktop mode is on, so the strip may be reserved.
static SHELL_ACTIVE: AtomicBool = AtomicBool::new(false);
static REGISTERED: AtomicBool = AtomicBool::new(false);
/// A fullscreen window is in front: the bar hides and stops taking clicks.
static SUSPENDED: AtomicBool = AtomicBool::new(false);
static STRIP_LEFT: AtomicI32 = AtomicI32::new(-1);
static STRIP_TOP: AtomicI32 = AtomicI32::new(-1);
static STRIP_RIGHT: AtomicI32 = AtomicI32::new(-1);
static STRIP_BOTTOM: AtomicI32 = AtomicI32::new(-1);
/// While desktop mode is on we own the work area; these hold the one we keep in place.
static WORK_AREA_OWNED: AtomicBool = AtomicBool::new(false);
static WORK_LEFT: AtomicI32 = AtomicI32::new(0);
static WORK_TOP: AtomicI32 = AtomicI32::new(0);
static WORK_RIGHT: AtomicI32 = AtomicI32::new(0);
static WORK_BOTTOM: AtomicI32 = AtomicI32::new(0);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundApp {
    pub name: String,
    /// Window the app menu acts on; None for the desktop and the Hub.
    pub hwnd: Option<i64>,
    pub fullscreen: bool,
}

#[tauri::command]
pub async fn set_menubar_reserve(app: AppHandle, height: i32) -> Result<(), String> {
    BAR_CSS_HEIGHT.store(height.max(0), Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || apply(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_dock_reserve(app: AppHandle, height: i32) -> Result<(), String> {
    DOCK_CSS_RESERVE.store(height.max(0), Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || apply(&app))
        .await
        .map_err(|e| e.to_string())
}

/// The native bar keeps this much room (DIP) at the bottom when it's always shown, so
/// maximized windows stop above it; 0 when it hides. Applied only when it changes.
pub fn reserve_bottom(app: &AppHandle, height: i32) {
    if DOCK_CSS_RESERVE.swap(height.max(0), Ordering::SeqCst) != height.max(0) {
        let app = app.clone();
        std::thread::spawn(move || apply(&app));
    }
}

#[tauri::command]
pub async fn menubar_foreground_app(app: AppHandle) -> Result<ForegroundApp, String> {
    let own = |label: &str| {
        app.get_webview_window(label)
            .and_then(|w| w.hwnd().ok())
            .map(|h| h.0 as isize)
    };
    let (pin, main) = (own("pin"), crate::native_hub::hwnd());
    tauri::async_runtime::spawn_blocking(move || foreground_app(pin, main))
        .await
        .map_err(|e| e.to_string())
}

/// The screen the taskbar is on (physical pixels); unset: the main screen.
static BAR_MON: std::sync::Mutex<Option<(i32, i32, i32, i32)>> = std::sync::Mutex::new(None);

/// The taskbar moved to another screen: that screen keeps the room for it, and the one it
/// left gets all of its space back.
pub fn set_bar_monitor(app: &AppHandle, left: i32, top: i32, right: i32, bottom: i32) {
    let new = (left, top, right, bottom);
    let old = BAR_MON.lock().ok().and_then(|mut m| m.replace(new));
    if old == Some(new) {
        return;
    }
    #[cfg(windows)]
    if let Some((l, t, r, b)) = old {
        windows_impl::set_work_area(windows::Win32::Foundation::RECT { left: l, top: t, right: r, bottom: b });
    }
    let app = app.clone();
    std::thread::spawn(move || apply(&app));
}

pub fn on_shell_activated(app: &AppHandle) {
    SHELL_ACTIVE.store(true, Ordering::SeqCst);
    apply(app);
}

pub fn on_shell_released(app: &AppHandle) {
    SHELL_ACTIVE.store(false, Ordering::SeqCst);
    remove(app);
}

/// Whether a screen point falls on the visible menu bar strip.
pub fn strip_contains(x: i32, y: i32) -> bool {
    if SUSPENDED.load(Ordering::SeqCst) || !REGISTERED.load(Ordering::SeqCst) {
        return false;
    }
    x >= STRIP_LEFT.load(Ordering::SeqCst)
        && x < STRIP_RIGHT.load(Ordering::SeqCst)
        && y >= STRIP_TOP.load(Ordering::SeqCst)
        && y < STRIP_BOTTOM.load(Ordering::SeqCst)
}

fn store_strip(left: i32, top: i32, right: i32, bottom: i32) {
    STRIP_LEFT.store(left, Ordering::SeqCst);
    STRIP_TOP.store(top, Ordering::SeqCst);
    STRIP_RIGHT.store(right, Ordering::SeqCst);
    STRIP_BOTTOM.store(bottom, Ordering::SeqCst);
}

/// Re-asserts the work area: Explorer recalculates it on its own (display changes,
/// other apps' AppBars) and would bring the taskbar's strip back. The taskbar guard
/// calls this about once a second while desktop mode is on.
pub fn maintain_work_area() {
    if !WORK_AREA_OWNED.load(Ordering::SeqCst) {
        return;
    }
    #[cfg(windows)]
    windows_impl::set_work_area(windows::Win32::Foundation::RECT {
        left: WORK_LEFT.load(Ordering::SeqCst),
        top: WORK_TOP.load(Ordering::SeqCst),
        right: WORK_RIGHT.load(Ordering::SeqCst),
        bottom: WORK_BOTTOM.load(Ordering::SeqCst),
    });
}

/// Puts back the work area Explorer keeps with the taskbar shown. Also run by the crash
/// watchdog, which has no app state to go on.
pub fn restore_default_work_area() {
    #[cfg(windows)]
    if let Some(rc) = windows_impl::default_work_area() {
        windows_impl::set_work_area(rc);
    }
}

fn apply(app: &AppHandle) {
    if !SHELL_ACTIVE.load(Ordering::SeqCst) {
        remove(app);
        return;
    }
    #[cfg(windows)]
    {
        // The screen the taskbar is on (the main one) and its scale. (This used to come
        // from the web shell window, which no longer exists: without it nothing was
        // reserved, so maximized windows ran under the bar.)
        let Some((mon, scale)) = BAR_MON
            .lock()
            .ok()
            .and_then(|m| *m)
            .and_then(|(l, t, r, b)| windows_impl::monitor_of(windows::Win32::Foundation::RECT { left: l, top: t, right: r, bottom: b }))
            .or_else(windows_impl::primary_monitor)
        else {
            return;
        };
        let (left, top, right, bottom) = (mon.left, mon.top, mon.right, mon.bottom);
        remove_appbar(app);
        // The Windows taskbar is hidden in desktop mode, so its strip goes back to
        // windows, minus whatever our own taskbar keeps when it is always shown (none
        // when it hides or steps aside: windows then use the whole screen).
        let dock = DOCK_CSS_RESERVE.load(Ordering::SeqCst);
        let windows_bottom = bottom - (dock as f64 * scale).round() as i32;
        WORK_LEFT.store(left, Ordering::SeqCst);
        WORK_TOP.store(top, Ordering::SeqCst);
        WORK_RIGHT.store(right, Ordering::SeqCst);
        WORK_BOTTOM.store(windows_bottom.max(top + 100), Ordering::SeqCst);
        WORK_AREA_OWNED.store(true, Ordering::SeqCst);
        maintain_work_area();
    }
    #[cfg(not(windows))]
    let _ = app;
}

fn remove(app: &AppHandle) {
    remove_appbar(app);
    if WORK_AREA_OWNED.swap(false, Ordering::SeqCst) {
        restore_default_work_area();
    }
}

fn remove_appbar(app: &AppHandle) {
    store_strip(-1, -1, -1, -1);
    if !REGISTERED.swap(false, Ordering::SeqCst) {
        return;
    }
    #[cfg(windows)]
    if let Some(hwnd) = app.get_webview_window("shell").and_then(|w| w.hwnd().ok()) {
        windows_impl::remove(hwnd);
    }
    #[cfg(not(windows))]
    let _ = app;
}

fn foreground_app(pin: Option<isize>, main: Option<isize>) -> ForegroundApp {
    #[cfg(windows)]
    {
        windows_impl::foreground_app(pin, main)
    }
    #[cfg(not(windows))]
    {
        let _ = (pin, main);
        ForegroundApp {
            name: "Desktop".into(),
            hwnd: None,
            fullscreen: false,
        }
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{ForegroundApp, SUSPENDED};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::path::Path;
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;
    use windows::core::{w, BOOL, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, HMONITOR, MONITORINFO,
        MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::{
        SHAppBarMessage, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS, ABM_NEW,
        ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABS_AUTOHIDE, APPBARDATA,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GetClassNameW, GetForegroundWindow, GetWindowRect,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        IsZoomed, SetWindowPos, SystemParametersInfoW, SPI_GETWORKAREA, SPI_SETWORKAREA,
        SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    /// The app in front before one of our own windows (the menu bar itself) took focus,
    /// so clicking the bar keeps naming the app the user was working in.
    static LAST_APP: Mutex<Option<ForegroundApp>> = Mutex::new(None);
    /// Display names by executable path; reading version info touches the file.
    static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

    fn appbar(hwnd: HWND) -> APPBARDATA {
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            ..Default::default()
        }
    }

    pub fn reserve_top(hwnd: HWND, first: bool, left: i32, top: i32, right: i32, height: i32) -> RECT {
        unsafe {
            let mut data = appbar(hwnd);
            if first {
                SHAppBarMessage(ABM_NEW, &mut data);
            }
            data.uEdge = ABE_TOP;
            data.rc = RECT { left, top, right, bottom: top + height };
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            // QUERYPOS moves the rect below any other top AppBar; keep our height.
            data.rc.bottom = data.rc.top + height;
            SHAppBarMessage(ABM_SETPOS, &mut data);
            data.rc
        }
    }

    pub fn remove(hwnd: HWND) {
        unsafe {
            let mut data = appbar(hwnd);
            SHAppBarMessage(ABM_REMOVE, &mut data);
        }
    }

    fn work_area() -> Option<RECT> {
        let mut rc = RECT::default();
        unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut rc as *mut RECT as *mut c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .ok()?;
        Some(rc)
    }

    /// Sets the work area (runtime only, nothing is saved). Explorer answers the usual
    /// change broadcast by putting its own area back, so the change goes out silently
    /// and maximized windows on that monitor are refitted here instead.
    /// The main screen (physical pixels) and its scale (1.0 = 96 dpi).
    pub fn primary_monitor() -> Option<(RECT, f64)> {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::MonitorFromPoint;
        use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        unsafe {
            let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return None;
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            Some((mi.rcMonitor, dx.max(48) as f64 / 96.0))
        }
    }

    /// A screen's full rectangle and scale, from any rectangle on it.
    pub fn monitor_of(rc: RECT) -> Option<(RECT, f64)> {
        use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        unsafe {
            let mon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return None;
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            Some((mi.rcMonitor, dx.max(48) as f64 / 96.0))
        }
    }

    pub fn set_work_area(rc: RECT) {
        // the work area of the screen this rectangle is on (not always the main one)
        let old = unsafe {
            let mon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut mi).as_bool() { Some(mi.rcWork) } else { work_area() }
        };
        let Some(old) = old else {
            return;
        };
        if old == rc {
            return;
        }
        let mut new = rc;
        unsafe {
            if SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some(&mut new as *mut RECT as *mut c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_err()
            {
                return;
            }
            let refit = Refit {
                monitor: MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST),
                old,
                new: rc,
            };
            let _ = EnumWindows(Some(refit_maximized), LPARAM(&refit as *const Refit as isize));
        }
    }

    struct Refit {
        monitor: HMONITOR,
        old: RECT,
        new: RECT,
    }

    /// How far a maximized window's frame may hang past the work area edges.
    const FRAME_OVERHANG: i32 = 24;

    /// Moves each edge of a maximized window by as much as the work area edge moved, so
    /// its frame keeps the same overhang past the new area. Windows not fitted to the
    /// old area (it changed without them following) are left alone.
    unsafe extern "system" fn refit_maximized(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let refit = &*(lparam.0 as *const Refit);
        if !IsWindowVisible(hwnd).as_bool()
            || !IsZoomed(hwnd).as_bool()
            || MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL) != refit.monitor
        {
            return BOOL(1);
        }
        let mut r = RECT::default();
        let old = refit.old;
        let fitted = |win: i32, area: i32| (win - area).abs() <= FRAME_OVERHANG;
        if GetWindowRect(hwnd, &mut r).is_ok()
            && fitted(r.left, old.left)
            && fitted(r.top, old.top)
            && fitted(r.right, old.right)
            && fitted(r.bottom, old.bottom)
        {
            let left = r.left + refit.new.left - refit.old.left;
            let top = r.top + refit.new.top - refit.old.top;
            let right = r.right + refit.new.right - refit.old.right;
            let bottom = r.bottom + refit.new.bottom - refit.old.bottom;
            let _ = SetWindowPos(
                hwnd,
                None,
                left,
                top,
                right - left,
                bottom - top,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
        BOOL(1)
    }

    /// The taskbar's monitor minus the taskbar strip (all of it when it auto-hides).
    pub fn default_work_area() -> Option<RECT> {
        unsafe {
            let tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok()?;
            let monitor = MonitorFromWindow(tray, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return None;
            }
            let mut rc = info.rcMonitor;
            let mut data = appbar(HWND::default());
            if SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE != 0 {
                return Some(rc);
            }
            let mut data = appbar(HWND::default());
            if SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) == 0 {
                return None;
            }
            let bar = data.rc;
            match data.uEdge {
                ABE_LEFT => rc.left = bar.right,
                ABE_TOP => rc.top = bar.bottom,
                ABE_RIGHT => rc.right = bar.left,
                _ => rc.bottom = bar.top,
            }
            Some(rc)
        }
    }

    fn named(name: &str) -> ForegroundApp {
        ForegroundApp {
            name: name.into(),
            hwnd: None,
            fullscreen: false,
        }
    }

    fn remember(app: ForegroundApp) -> ForegroundApp {
        SUSPENDED.store(app.fullscreen, Ordering::SeqCst);
        if let Ok(mut last) = LAST_APP.lock() {
            *last = Some(app.clone());
        }
        app
    }

    pub fn foreground_app(pin: Option<isize>, main: Option<isize>) -> ForegroundApp {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return remember(named("Desktop"));
            }
            let id = fg.0 as isize;
            if Some(id) == pin {
                return remember(named("Desktop"));
            }
            if Some(id) == main {
                return remember(named("Hub"));
            }
            if matches!(
                class_name(fg).as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return remember(named("Desktop"));
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == std::process::id() {
                // The menu bar or another of our overlays: keep the last app.
                let last = LAST_APP.lock().ok().and_then(|l| l.clone());
                return last.unwrap_or_else(|| named("Desktop"));
            }
            let path = process_path(pid);
            let exe = path
                .as_deref()
                .and_then(|p| Path::new(p).file_name())
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let name = match exe.as_str() {
                // UWP apps all run in ApplicationFrameHost; their window title is the app name.
                "applicationframehost.exe" => window_title(fg),
                // explorer.exe still describes itself as "Windows Explorer".
                "explorer.exe" => Some("File Explorer".to_string()),
                _ => path.as_deref().map(display_name),
            }
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "App".into());
            remember(ForegroundApp {
                name,
                hwnd: Some(id as i64),
                fullscreen: covers_monitor(fg),
            })
        }
    }

    /// A borderless window spanning its whole monitor: a game, a video, F11.
    unsafe fn covers_monitor(hwnd: HWND) -> bool {
        if IsZoomed(hwnd).as_bool() {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let m = info.rcMonitor;
        rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom
    }

    unsafe fn class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf);
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    unsafe fn window_title(hwnd: HWND) -> Option<String> {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return None;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut buf);
        (read > 0).then(|| String::from_utf16_lossy(&buf[..read as usize]))
    }

    unsafe fn process_path(pid: u32) -> Option<String> {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(handle);
        ok.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }

    fn display_name(path: &str) -> String {
        if let Ok(mut cache) = NAMES.lock() {
            let map = cache.get_or_insert_with(HashMap::new);
            if let Some(name) = map.get(path) {
                return name.clone();
            }
            let name = unsafe { file_description(path) }.unwrap_or_else(|| exe_stem(path));
            map.insert(path.to_string(), name.clone());
            return name;
        }
        exe_stem(path)
    }

    /// "brave.exe" → "Brave": the fallback when an exe carries no description.
    fn exe_stem(path: &str) -> String {
        let stem = Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut chars = stem.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => stem,
        }
    }

    /// The exe's FileDescription ("Brave Browser", "Microsoft Edge").
    unsafe fn file_description(path: &str) -> Option<String> {
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let file = PCWSTR(wide.as_ptr());
        let size = GetFileVersionInfoSizeW(file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(file, None, size, data.as_mut_ptr() as *mut c_void).ok()?;
        let block = data.as_ptr() as *const c_void;

        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(block, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool()
            || len < 4
        {
            return None;
        }
        let lang = *(ptr as *const u16);
        let codepage = *(ptr as *const u16).add(1);
        let key: Vec<u16> = format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\FileDescription")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        if !VerQueryValueW(block, PCWSTR(key.as_ptr()), &mut ptr, &mut len).as_bool() || len == 0 {
            return None;
        }
        let text = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let name = String::from_utf16_lossy(text).trim_end_matches('\0').trim().to_string();
        (!name.is_empty()).then_some(name)
    }
}
