use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Size, WebviewWindow};
use tauri::window::{Color, Effect, EffectsBuilder};

static SHELL_OVERLAY_HINT: AtomicBool = AtomicBool::new(false);
/// Desktop mode is on. Pollers (media, notifications, downloads) idle while it is off:
/// the shell page is pre-loaded at startup and would otherwise poll all day.
static DESKTOP_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn desktop_active() -> bool {
    DESKTOP_ACTIVE.load(Ordering::SeqCst)
}
static SHELL_PANEL_HINT: AtomicBool = AtomicBool::new(false);
static SHELL_GALLERY_HINT: AtomicBool = AtomicBool::new(false);
static SHELL_EDIT_HINT: AtomicBool = AtomicBool::new(false);
static SHELL_MENUBAR_VISIBLE: AtomicBool = AtomicBool::new(true);
static SHELL_MENU_EXPANDED: AtomicBool = AtomicBool::new(false);
static SHELL_CONTROLS_OPEN: AtomicBool = AtomicBool::new(false);
static SHELL_POINTER_LOCK: AtomicBool = AtomicBool::new(false);
static SHELL_CAPTURE: AtomicBool = AtomicBool::new(false);
static PIN_CAPTURE: AtomicBool = AtomicBool::new(false);
static PIN_WIDGET_RECTS: Mutex<Vec<(i32, i32, i32, i32)>> = Mutex::new(Vec::new());
static DOCK_LEFT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static DOCK_TOP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static DOCK_RIGHT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static DOCK_BOTTOM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static NOW_PLAYING_LEFT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static NOW_PLAYING_TOP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static NOW_PLAYING_RIGHT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static NOW_PLAYING_BOTTOM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static ISLAND_LEFT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static ISLAND_TOP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static ISLAND_RIGHT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static ISLAND_BOTTOM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static WIDGET_LAYER_VISIBLE: AtomicBool = AtomicBool::new(true);
static WIDGET_PIN_Z_TARGET: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(-1);
static WIDGET_HIDE_STREAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static WIDGET_SHOW_STREAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static WIDGET_RAW_HIDE: AtomicBool = AtomicBool::new(false);
static LAST_EXTERNAL_FG: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static EXTERNAL_SCAN_CACHE: AtomicBool = AtomicBool::new(false);
static EXTERNAL_SCAN_AT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static VOICE_LISTENING_HINT: AtomicBool = AtomicBool::new(false);

#[allow(dead_code)]
pub fn set_shell_pointer_hints(overlay: bool, panel: bool, edit: bool) {
    SHELL_OVERLAY_HINT.store(overlay, Ordering::SeqCst);
    SHELL_PANEL_HINT.store(panel, Ordering::SeqCst);
    SHELL_EDIT_HINT.store(edit, Ordering::SeqCst);
}

/// A desktop icon is being dragged: the widget layer keeps the pointer everywhere until
/// it is dropped. Unlike edit mode this raises no window, so nothing takes focus.
static PIN_DRAG_HINT: AtomicBool = AtomicBool::new(false);

pub fn set_pin_drag_hint(active: bool) {
    PIN_DRAG_HINT.store(active, Ordering::SeqCst);
}

pub fn set_shell_edit_hint(edit: bool) {
    SHELL_EDIT_HINT.store(edit, Ordering::SeqCst);
}

pub fn set_shell_overlay_hint(overlay: bool) {
    SHELL_OVERLAY_HINT.store(overlay, Ordering::SeqCst);
}

pub fn set_shell_panel_hint(panel: bool) {
    SHELL_PANEL_HINT.store(panel, Ordering::SeqCst);
}

pub fn set_shell_gallery_hint(gallery: bool) {
    SHELL_GALLERY_HINT.store(gallery, Ordering::SeqCst);
}

pub fn set_voice_listening_hint(listening: bool) {
    VOICE_LISTENING_HINT.store(listening, Ordering::SeqCst);
}

pub fn set_shell_menubar_hint(visible: bool, expanded: bool) {
    SHELL_MENUBAR_VISIBLE.store(visible, Ordering::SeqCst);
    SHELL_MENU_EXPANDED.store(expanded, Ordering::SeqCst);
}

pub fn set_shell_controls_open(open: bool) {
    SHELL_CONTROLS_OPEN.store(open, Ordering::SeqCst);
}

pub fn set_shell_pointer_lock(locked: bool) {
    SHELL_POINTER_LOCK.store(locked, Ordering::SeqCst);
}

pub fn set_shell_dock_hint(left: i32, top: i32, right: i32, bottom: i32) {
    DOCK_LEFT.store(left, Ordering::SeqCst);
    DOCK_TOP.store(top, Ordering::SeqCst);
    DOCK_RIGHT.store(right, Ordering::SeqCst);
    DOCK_BOTTOM.store(bottom, Ordering::SeqCst);
}

pub fn set_shell_now_playing_hint(left: i32, top: i32, right: i32, bottom: i32) {
    NOW_PLAYING_LEFT.store(left, Ordering::SeqCst);
    NOW_PLAYING_TOP.store(top, Ordering::SeqCst);
    NOW_PLAYING_RIGHT.store(right, Ordering::SeqCst);
    NOW_PLAYING_BOTTOM.store(bottom, Ordering::SeqCst);
}

pub fn set_shell_island_hint(left: i32, top: i32, right: i32, bottom: i32) {
    ISLAND_LEFT.store(left, Ordering::SeqCst);
    ISLAND_TOP.store(top, Ordering::SeqCst);
    ISLAND_RIGHT.store(right, Ordering::SeqCst);
    ISLAND_BOTTOM.store(bottom, Ordering::SeqCst);
}

pub fn set_pin_widget_hints(rects: Vec<(i32, i32, i32, i32)>) {
    if let Ok(mut slot) = PIN_WIDGET_RECTS.lock() {
        *slot = rects;
    }
}

fn pin_should_capture_pointer() -> bool {
    if SHELL_EDIT_HINT.load(Ordering::SeqCst) || PIN_DRAG_HINT.load(Ordering::SeqCst) {
        return true;
    }
    #[cfg(windows)]
    {
        return windows_impl::cursor_in_widget_zone();
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn menubar_under_cursor() -> bool {
    #[cfg(windows)]
    {
        return windows_impl::cursor_in_island_zone()
            || windows_impl::cursor_in_island_peek_zone();
    }
    #[cfg(not(windows))]
    {
        let _ = ();
        false
    }
}

/// Whether the cursor is over the dock (or, with `include_preview`, the preview band
/// above it). The shell turns click-through as soon as the cursor leaves, so a fast
/// exit can skip the DOM mouseleave; the dock polls this to release its hover state.
pub fn dock_under_cursor(include_preview: bool) -> bool {
    #[cfg(windows)]
    {
        return windows_impl::cursor_in_dock_zone()
            || (include_preview && windows_impl::cursor_in_overlay_zone());
    }
    #[cfg(not(windows))]
    {
        let _ = include_preview;
        false
    }
}

/// Narrow top band only — used for hover-to-expand without locking expanded when the pill grows.
pub fn menubar_peek_under_cursor() -> bool {
    #[cfg(windows)]
    {
        return windows_impl::cursor_in_island_peek_zone();
    }
    #[cfg(not(windows))]
    {
        let _ = ();
        false
    }
}

pub fn refresh_shell_pointer_passthrough(app: &AppHandle) {
    let Some(shell) = app.get_webview_window("shell") else {
        return;
    };
    let interactive = shell_should_capture_pointer();
    if SHELL_CAPTURE.swap(interactive, Ordering::SeqCst) != interactive {
        let _ = shell.set_ignore_cursor_events(!interactive);
    }

    if let Some(pin) = app.get_webview_window("pin") {
        let pin_interactive = pin_should_capture_pointer();
        if PIN_CAPTURE.swap(pin_interactive, Ordering::SeqCst) != pin_interactive {
            let _ = pin.set_ignore_cursor_events(!pin_interactive);
        }
    }
}

fn shell_should_capture_pointer() -> bool {
    if SHELL_CONTROLS_OPEN.load(Ordering::SeqCst) {
        return true;
    }
    if SHELL_GALLERY_HINT.load(Ordering::SeqCst) {
        return true;
    }
    if SHELL_EDIT_HINT.load(Ordering::SeqCst) {
        #[cfg(windows)]
        {
            return windows_impl::cursor_in_shell_chrome();
        }
        #[cfg(not(windows))]
        return true;
    }
    if SHELL_PANEL_HINT.load(Ordering::SeqCst) {
        #[cfg(windows)]
        {
            return windows_impl::cursor_in_panel_zone()
                || windows_impl::cursor_in_shell_chrome();
        }
        #[cfg(not(windows))]
        return true;
    }
    if SHELL_OVERLAY_HINT.load(Ordering::SeqCst) {
        #[cfg(windows)]
        {
            return windows_impl::cursor_in_overlay_zone();
        }
        #[cfg(not(windows))]
        return true;
    }
    #[cfg(windows)]
    {
        windows_impl::cursor_in_shell_chrome()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn apply_glass(win: &WebviewWindow) {
    let _ = win.set_shadow(true);
    if win
        .set_effects(EffectsBuilder::new().effect(Effect::Mica).build())
        .is_err()
    {
        let _ = win.set_effects(
            EffectsBuilder::new()
                .effect(Effect::Acrylic)
                .color(Color(18, 22, 20, 180))
                .build(),
        );
    }
}

pub fn prepare_desktop_window(win: &WebviewWindow) {
    let _ = win.set_shadow(false);
}

pub fn layout_widgets_layer(win: &WebviewWindow) {
    let _ = win.set_skip_taskbar(true);
    fill_full_screen(win);
    let _ = win.set_always_on_top(false);
    let _ = win.set_always_on_bottom(false);
}

pub fn show_widgets_layer(win: &WebviewWindow) {
    layout_widgets_layer(win);
    let _ = win.set_ignore_cursor_events(true);
    PIN_CAPTURE.store(false, Ordering::SeqCst);
    maintain_widgets_layer(win);
}

pub fn maintain_widgets_layer(win: &WebviewWindow) {
    sync_widget_layer_visibility(win);
}

pub fn widget_layer_is_visible() -> bool {
    WIDGET_LAYER_VISIBLE.load(Ordering::SeqCst)
}

pub fn foreground_context(app: &AppHandle) -> (String, Option<String>) {
    #[cfg(windows)]
    {
        return windows_impl::foreground_context(app);
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        ("desktop".into(), None)
    }
}

pub fn cursor_screen_edges(bottom_px: i32, top_px: i32) -> (bool, bool) {
    #[cfg(windows)]
    {
        return windows_impl::cursor_screen_edges(bottom_px, top_px);
    }
    #[cfg(not(windows))]
    {
        let _ = (bottom_px, top_px);
        (false, false)
    }
}

pub fn sync_widget_layer_visibility(win: &WebviewWindow) {
    #[cfg(windows)]
    {
        let app = win.app_handle();
        windows_impl::sync_widget_layer_visibility(&app, win);
    }
    #[cfg(not(windows))]
    {
        let _ = win;
    }
}

pub fn show_shell_layer(win: &WebviewWindow) {
    let _ = win.set_skip_taskbar(true);
    fill_full_screen(win);
    raise_overlay(win);
    let _ = win.set_ignore_cursor_events(true);
    SHELL_CAPTURE.store(false, Ordering::SeqCst);
}

pub fn prepare_overlay_windows(app: &AppHandle) {
    for label in ["pin", "shell"] {
        let Some(win) = app.get_webview_window(label) else {
            continue;
        };
        prepare_desktop_window(&win);
        let _ = win.set_skip_taskbar(true);
        let _ = win.hide();
    }
}

pub fn focus_desktop_mode(app: &AppHandle) {
    let _ = app;
    crate::native_hub::hide();
}

pub fn raise_overlay(win: &WebviewWindow) {
    let _ = win.set_always_on_bottom(false);
    let _ = win.set_always_on_top(true);
    #[cfg(windows)]
    windows_impl::ensure_topmost(win);
}

pub fn activate_desktop_shell(app: &AppHandle) {
    DESKTOP_ACTIVE.store(true, Ordering::SeqCst);
    if let Ok(data_dir) = app.path().app_data_dir() {
        crate::shell_recovery::on_shell_hidden(&data_dir);
    }
    #[cfg(windows)]
    windows_impl::hide_taskbar();
    crate::menubar::on_shell_activated(app);
    crate::native_bar::start(app);
    crate::native_desk::start(app);
    crate::native_hub::restore_windows(app);
    crate::pet::start(app);
}

/// Restore Windows taskbar and desktop icons without needing a full app context.
pub fn force_restore_windows_shell() {
    #[cfg(windows)]
    windows_impl::show_taskbar();
    crate::menubar::restore_default_work_area();
}

pub fn release_desktop_shell(app: &AppHandle) {
    DESKTOP_ACTIVE.store(false, Ordering::SeqCst);
    WIDGET_LAYER_VISIBLE.store(true, Ordering::SeqCst);
    WIDGET_PIN_Z_TARGET.store(-1, Ordering::SeqCst);
    WIDGET_HIDE_STREAK.store(0, Ordering::SeqCst);
    WIDGET_SHOW_STREAK.store(0, Ordering::SeqCst);
    WIDGET_RAW_HIDE.store(false, Ordering::SeqCst);
    set_shell_dock_hint(-1, -1, -1, -1);
    set_shell_now_playing_hint(-1, -1, -1, -1);
    set_shell_island_hint(-1, -1, -1, -1);
    set_shell_gallery_hint(false);
    set_pin_widget_hints(Vec::new());
    if let Some(pin) = app.get_webview_window("pin") {
        #[cfg(windows)]
        windows_impl::unpin_from_desktop(&pin);
    }
    if let Ok(data_dir) = app.path().app_data_dir() {
        crate::shell_recovery::on_shell_released(&data_dir);
    }
    crate::native_bar::stop();
    crate::native_desk::stop();
    crate::pet::stop();
    crate::menubar::on_shell_released(app);
    #[cfg(windows)]
    windows_impl::show_taskbar();
}

pub fn refresh_desktop_shell() {
    #[cfg(windows)]
    windows_impl::refresh_taskbar_hide();
}

pub fn desktop_edit_mode(win: &WebviewWindow, _editing: bool) {
    if win.label() == "shell" {
        raise_overlay(win);
    }
}

pub fn fill_work_area(win: &WebviewWindow) {
    let Ok(Some(monitor)) = win.current_monitor() else {
        return;
    };
    let wa = monitor.work_area();
    let _ = win.set_size(Size::Physical(PhysicalSize {
        width: wa.size.width,
        height: wa.size.height,
    }));
    let _ = win.set_position(PhysicalPosition::new(wa.position.x, wa.position.y));
}

pub fn fill_full_screen(win: &WebviewWindow) {
    let monitor = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.app_handle().primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        fill_work_area(win);
        return;
    };
    let size = monitor.size();
    let pos = monitor.position();
    let _ = win.set_size(Size::Physical(PhysicalSize {
        width: size.width,
        height: size.height,
    }));
    let _ = win.set_position(PhysicalPosition::new(pos.x, pos.y));
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
        GetSystemMetrics, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetParent, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, GWL_EXSTYLE, GW_OWNER, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, SW_SHOWNA, HWND_NOTOPMOST, HWND_TOPMOST,
        WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    fn cursor_monitor_rect() -> Option<RECT> {
        unsafe {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt).ok()?;
            let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return None;
            }
            Some(info.rcMonitor)
        }
    }

    fn cursor_point() -> Option<POINT> {
        unsafe {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt).ok()?;
            Some(pt)
        }
    }

    pub fn cursor_in_shell_chrome() -> bool {
        if cursor_in_dock_zone() || cursor_in_now_playing_zone() || cursor_in_island_zone() {
            return true;
        }
        if cursor_point().is_some_and(|pt| crate::menubar::strip_contains(pt.x, pt.y)) {
            return true;
        }
        // Hover-expand keeps the cursor in the peek band while the pill grows downward —
        // treat that as interactive so buttons inside the expanded island receive clicks.
        if super::SHELL_MENU_EXPANDED.load(Ordering::SeqCst) && cursor_in_island_peek_zone() {
            return true;
        }
        false
    }

    /// Narrow top-center band for idle expand detection only — not used for click capture.
    pub fn cursor_in_island_peek_zone() -> bool {
        if !super::SHELL_MENUBAR_VISIBLE.load(Ordering::SeqCst) {
            return false;
        }
        let Some(pt) = cursor_point() else {
            return false;
        };
        let Some(mon) = cursor_monitor_rect() else {
            return false;
        };
        // Keep the hover band narrow so expanded hit rects do not lock the island open.
        let top_band = 36;
        const HALF_W: i32 = 120;
        let cx = (mon.left + mon.right) / 2;
        pt.y >= mon.top
            && pt.y <= mon.top + top_band
            && pt.x >= cx - HALF_W
            && pt.x <= cx + HALF_W
    }

    pub fn cursor_in_island_zone() -> bool {
        let Some(pt) = cursor_point() else {
            return false;
        };
        let left = super::ISLAND_LEFT.load(Ordering::SeqCst);
        let top = super::ISLAND_TOP.load(Ordering::SeqCst);
        let right = super::ISLAND_RIGHT.load(Ordering::SeqCst);
        let bottom = super::ISLAND_BOTTOM.load(Ordering::SeqCst);
        if left < 0 || top < 0 || right <= left || bottom <= top {
            return false;
        }
        let pad = if super::SHELL_MENU_EXPANDED.load(Ordering::SeqCst) {
            32
        } else {
            8
        };
        pt.x >= left - pad
            && pt.x <= right + pad
            && pt.y >= top - pad
            && pt.y <= bottom + pad
    }

    pub fn cursor_in_now_playing_zone() -> bool {
        let Some(pt) = cursor_point() else {
            return false;
        };
        let left = super::NOW_PLAYING_LEFT.load(Ordering::SeqCst);
        let top = super::NOW_PLAYING_TOP.load(Ordering::SeqCst);
        let right = super::NOW_PLAYING_RIGHT.load(Ordering::SeqCst);
        let bottom = super::NOW_PLAYING_BOTTOM.load(Ordering::SeqCst);
        if left < 0 || top < 0 || right <= left || bottom <= top {
            return false;
        }
        const PAD: i32 = 12;
        pt.x >= left - PAD
            && pt.x <= right + PAD
            && pt.y >= top - PAD
            && pt.y <= bottom + PAD
    }

    pub fn cursor_in_dock_zone() -> bool {
        // The native taskbar is its own window and takes its own clicks.
        if crate::native_bar::is_active() {
            return false;
        }
        let Some(pt) = cursor_point() else {
            return false;
        };
        let left = super::DOCK_LEFT.load(Ordering::SeqCst);
        let top = super::DOCK_TOP.load(Ordering::SeqCst);
        let right = super::DOCK_RIGHT.load(Ordering::SeqCst);
        let bottom = super::DOCK_BOTTOM.load(Ordering::SeqCst);
        if left >= 0 && top >= 0 && right > left && bottom > top {
            const PAD: i32 = 20;
            if pt.x >= left - PAD
                && pt.x <= right + PAD
                && pt.y >= top - PAD
                && pt.y <= bottom + PAD
            {
                return true;
            }
        }
        // Fallback until the shell reports the dock tray bounds.
        let Some(rect) = cursor_monitor_rect() else {
            return false;
        };
        const DOCK_H: i32 = 120;
        const MARGIN: i32 = 8;
        if pt.y <= rect.bottom - DOCK_H {
            return false;
        }
        pt.x >= rect.left + MARGIN && pt.x <= rect.right - MARGIN
    }

    pub fn cursor_in_overlay_zone() -> bool {
        let Some(rect) = cursor_monitor_rect() else {
            return false;
        };
        let Some(pt) = cursor_point() else {
            return false;
        };
        // Preview cards float above the dock — only capture while a preview is open.
        const PREVIEW_H: i32 = 340;
        pt.y > rect.bottom - PREVIEW_H
    }

    pub fn cursor_in_panel_zone() -> bool {
        let Some(rect) = cursor_monitor_rect() else {
            return false;
        };
        let Some(pt) = cursor_point() else {
            return false;
        };
        const PANEL_W: i32 = 440;
        pt.x >= rect.right - PANEL_W
    }

    pub fn cursor_in_widget_zone() -> bool {
        let Some(pt) = cursor_point() else {
            return false;
        };
        let Ok(rects) = super::PIN_WIDGET_RECTS.lock() else {
            return false;
        };
        rects.iter().any(|(left, top, right, bottom)| {
            pt.x >= *left && pt.x <= *right && pt.y >= *top && pt.y <= *bottom
        })
    }

    pub fn cursor_screen_edges(bottom_px: i32, top_px: i32) -> (bool, bool) {
        let Some(pt) = cursor_point() else {
            return (false, false);
        };
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        (
            pt.y >= screen_h - bottom_px,
            pt.y <= top_px,
        )
    }

    pub fn foreground_context(app: &AppHandle) -> (String, Option<String>) {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return ("unknown".into(), None);
            }
            if let Some(shell) = app.get_webview_window("shell") {
                if let Ok(shell_hwnd) = shell.hwnd() {
                    if fg == shell_hwnd {
                        return ("shell".into(), None);
                    }
                }
            }
            if let Some(pin) = app.get_webview_window("pin") {
                if let Ok(pin_hwnd) = pin.hwnd() {
                    if fg == pin_hwnd {
                        return ("desktop".into(), None);
                    }
                }
            }
            let class = class_name(fg);
            if matches!(class.as_str(), "Progman" | "WorkerW") {
                return ("desktop".into(), None);
            }
            // (only Desktop Hub's own windows; other Tauri apps are apps like any other)
            let mut pid = 0u32;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == std::process::id() && (class.contains("WebView") || class.starts_with("Tauri")) {
                return ("shell".into(), None);
            }
            if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
                return ("unknown".into(), None);
            }
            let title_len = GetWindowTextLengthW(fg);
            let title = if title_len > 0 {
                let mut buf = vec![0u16; (title_len + 1) as usize];
                let read = GetWindowTextW(fg, &mut buf);
                if read > 0 {
                    Some(String::from_utf16_lossy(&buf[..read as usize]))
                } else {
                    None
                }
            } else {
                None
            };
            ("app".into(), title)
        }
    }

    unsafe fn class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf);
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    fn hwnd_process_id(hwnd: HWND) -> u32 {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            pid
        }
    }

    fn overlay_hwnd(app: &AppHandle, label: &str) -> Option<HWND> {
        app.get_webview_window(label)
            .and_then(|win| win.hwnd().ok())
    }

    fn is_shell_foreground(app: &AppHandle, fg: HWND) -> bool {
        overlay_hwnd(app, "shell")
            .map(|shell_hwnd| fg == shell_hwnd)
            .unwrap_or(false)
    }

    fn is_external_app_fg(app: &AppHandle, fg: HWND, pin_hwnd: HWND) -> bool {
        if fg.0.is_null() || fg == pin_hwnd {
            return false;
        }
        if is_shell_foreground(app, fg) {
            return false;
        }
        if hwnd_process_id(fg) == std::process::id() {
            return false;
        }
        let class = unsafe { class_name(fg) };
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        unsafe { IsWindowVisible(fg).as_bool() && !IsIconic(fg).as_bool() }
    }

    fn remember_external_fg(app: &AppHandle, fg: HWND, pin_hwnd: HWND) {
        if is_external_app_fg(app, fg, pin_hwnd) {
            super::LAST_EXTERNAL_FG.store(fg.0 as isize, Ordering::SeqCst);
        }
    }

    fn clear_external_fg() {
        super::LAST_EXTERNAL_FG.store(0, Ordering::SeqCst);
    }

    fn external_app_still_active(app: &AppHandle, pin_hwnd: HWND) -> bool {
        unsafe {
            let stored = super::LAST_EXTERNAL_FG.load(Ordering::SeqCst);
            if stored == 0 {
                return false;
            }
            let hwnd = HWND(stored as *mut _);
            if hwnd.0.is_null() || !IsWindow(Some(hwnd)).as_bool() {
                clear_external_fg();
                return false;
            }
            if hwnd == pin_hwnd || is_shell_foreground(app, hwnd) {
                return false;
            }
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return false;
            }
            true
        }
    }

    fn skip_external_app_scan(app: &AppHandle, hwnd: HWND, pin_hwnd: HWND) -> bool {
        unsafe {
            if hwnd.0.is_null() || !IsWindow(Some(hwnd)).as_bool() {
                return true;
            }
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return true;
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
                return true;
            }
            if hwnd == pin_hwnd {
                return true;
            }
            if overlay_hwnd(app, "shell")
                .map(|shell| hwnd == shell)
                .unwrap_or(false)
            {
                return true;
            }
            if overlay_hwnd(app, "pin")
                .map(|pin| hwnd == pin)
                .unwrap_or(false)
            {
                return true;
            }
            if overlay_hwnd(app, "main")
                .map(|main| hwnd == main)
                .unwrap_or(false)
            {
                return true;
            }
            if hwnd_process_id(hwnd) == std::process::id() {
                return true;
            }
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                if !owner.0.is_null() && IsWindowVisible(owner).as_bool() {
                    return true;
                }
            }
            let class = class_name(hwnd);
            if matches!(
                class.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Shell_DualDelegateWindow"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return true;
            }
            let title_len = GetWindowTextLengthW(hwnd);
            if title_len <= 0 && ex_style & WS_EX_APPWINDOW.0 == 0 {
                return true;
            }
            false
        }
    }

    fn now_millis() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn any_external_app_visible(app: &AppHandle, pin_hwnd: HWND) -> bool {
        let now = now_millis();
        let last = super::EXTERNAL_SCAN_AT_MS.load(Ordering::SeqCst);
        if now.saturating_sub(last) < 1500 {
            return super::EXTERNAL_SCAN_CACHE.load(Ordering::SeqCst);
        }

        struct Scan {
            app: AppHandle,
            pin_hwnd: HWND,
            found: bool,
        }

        unsafe extern "system" fn enum_visible(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let scan = &mut *(lparam.0 as *mut Scan);
            if scan.found {
                return BOOL(1);
            }
            if skip_external_app_scan(&scan.app, hwnd, scan.pin_hwnd) {
                return BOOL(1);
            }
            scan.found = true;
            super::LAST_EXTERNAL_FG.store(hwnd.0 as isize, Ordering::SeqCst);
            BOOL(0)
        }

        let found = unsafe {
            let mut scan = Scan {
                app: app.clone(),
                pin_hwnd,
                found: false,
            };
            let _ = EnumWindows(Some(enum_visible), LPARAM(&mut scan as *mut Scan as isize));
            scan.found
        };
        super::EXTERNAL_SCAN_CACHE.store(found, Ordering::SeqCst);
        super::EXTERNAL_SCAN_AT_MS.store(now, Ordering::SeqCst);
        found
    }

    unsafe fn pin_z_insert_after(_pin_hwnd: HWND) -> Option<HWND> {
        // Keep widgets at desktop level — never stack above a foreground app window.
        Some(HWND_NOTOPMOST)
    }

    static TASKBAR_HIDDEN: AtomicBool = AtomicBool::new(false);
    static DESKTOP_ICONS_HIDDEN: AtomicBool = AtomicBool::new(false);

    pub fn hide_taskbar() {
        TASKBAR_HIDDEN.store(true, Ordering::SeqCst);
        set_taskbars_visible(false);
        hide_native_desktop_icons();
    }

    pub fn show_taskbar() {
        TASKBAR_HIDDEN.store(false, Ordering::SeqCst);
        set_taskbars_visible(true);
        show_native_desktop_icons();
        notify_work_area_changed();
    }

    fn desktop_listview_hwnd() -> Option<HWND> {
        unsafe {
            if let Ok(progman) = FindWindowW(windows::core::w!("Progman"), None) {
                if !progman.0.is_null() {
                    if let Some(lv) = listview_in_parent(progman) {
                        return Some(lv);
                    }
                }
            }
            let mut after: Option<HWND> = None;
            loop {
                let Ok(worker) =
                    FindWindowExW(None, after, windows::core::w!("WorkerW"), None)
                else {
                    break;
                };
                if worker.0.is_null() {
                    break;
                }
                if let Some(lv) = listview_in_parent(worker) {
                    return Some(lv);
                }
                after = Some(worker);
            }
        }
        None
    }

    unsafe fn listview_in_parent(parent: HWND) -> Option<HWND> {
        let Ok(defview) = FindWindowExW(
            Some(parent),
            None,
            windows::core::w!("SHELLDLL_DefView"),
            None,
        ) else {
            return None;
        };
        if defview.0.is_null() {
            return None;
        }
        let Ok(listview) = FindWindowExW(
            Some(defview),
            None,
            windows::core::w!("SysListView32"),
            None,
        ) else {
            return None;
        };
        if listview.0.is_null() {
            return None;
        }
        Some(listview)
    }

    fn hide_native_desktop_icons() {
        DESKTOP_ICONS_HIDDEN.store(true, Ordering::SeqCst);
        set_native_desktop_icons_visible(false);
    }

    fn show_native_desktop_icons() {
        DESKTOP_ICONS_HIDDEN.store(false, Ordering::SeqCst);
        set_native_desktop_icons_visible(true);
    }

    fn set_native_desktop_icons_visible(visible: bool) {
        let cmd = if visible { SW_SHOW } else { SW_HIDE };
        unsafe {
            if let Some(listview) = desktop_listview_hwnd() {
                if windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(listview).as_bool() != visible {
                    let _ = ShowWindow(listview, cmd);
                }
            }
        }
    }

    pub fn refresh_desktop_icons_hide() {
        if DESKTOP_ICONS_HIDDEN.load(Ordering::SeqCst) {
            set_native_desktop_icons_visible(false);
        }
    }

    fn notify_work_area_changed() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
        };
        unsafe {
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                1000,
                None,
            );
        }
    }

    pub fn refresh_taskbar_hide() {
        if TASKBAR_HIDDEN.load(Ordering::SeqCst) {
            set_taskbars_visible(false);
        }
        refresh_desktop_icons_hide();
    }

    fn set_taskbars_visible(visible: bool) {
        let cmd = if visible { SW_SHOW } else { SW_HIDE };
        unsafe {
            for hwnd in taskbar_hwnds() {
                if windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() != visible {
                    let _ = ShowWindow(hwnd, cmd);
                }
            }
        }
    }

    fn taskbar_hwnds() -> Vec<HWND> {
        let mut hwnds = Vec::new();
        unsafe {
            if let Ok(primary) = FindWindowW(windows::core::w!("Shell_TrayWnd"), None) {
                if !primary.0.is_null() {
                    hwnds.push(primary);
                }
            }
            let mut after: Option<HWND> = None;
            loop {
                let Ok(child) = FindWindowExW(
                    None,
                    after,
                    windows::core::w!("Shell_SecondaryTrayWnd"),
                    None,
                ) else {
                    break;
                };
                if child.0.is_null() {
                    break;
                }
                hwnds.push(child);
                after = Some(child);
            }
        }
        hwnds
    }

    pub fn unpin_from_desktop(win: &WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else {
            return;
        };
        unsafe {
            let _ = SetParent(hwnd, None);
        }
    }

    pub fn widget_layer_should_hide(app: &AppHandle, pin_win: &WebviewWindow) -> bool {
        if super::VOICE_LISTENING_HINT.load(Ordering::SeqCst) {
            return true;
        }
        // Control Center / expanded menus — keep desktop widgets visible and stable.
        if super::SHELL_CONTROLS_OPEN.load(Ordering::SeqCst)
            || super::SHELL_MENU_EXPANDED.load(Ordering::SeqCst)
        {
            return false;
        }
        if super::SHELL_EDIT_HINT.load(Ordering::SeqCst)
            || super::SHELL_GALLERY_HINT.load(Ordering::SeqCst)
            || super::PIN_DRAG_HINT.load(Ordering::SeqCst)
        {
            return false;
        }
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let Ok(pin_hwnd) = pin_win.hwnd() else {
                return false;
            };
            if fg == pin_hwnd {
                return false;
            }
            if is_shell_foreground(app, fg) {
                if super::SHELL_CONTROLS_OPEN.load(Ordering::SeqCst) {
                    return false;
                }
                // Menu bar / mic — hide widgets whenever another app window exists.
                return any_external_app_visible(app, pin_hwnd)
                    || external_app_still_active(app, pin_hwnd);
            }
            // Hide widgets only when the Hub window has focus — not shell/pin overlays.
            if hwnd_process_id(fg) == std::process::id() {
                if let Some(h) = crate::native_hub::hwnd() {
                    if fg.0 as isize == h {
                        return true;
                    }
                }
                return false;
            }
            let class = class_name(fg);
            if matches!(class.as_str(), "Progman" | "WorkerW") {
                clear_external_fg();
                return false;
            }
            remember_external_fg(app, fg, pin_hwnd);
            if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
                return false;
            }
            true
        }
    }

    fn pin_z_target(pin_hwnd: HWND) -> isize {
        unsafe {
            pin_z_insert_after(pin_hwnd)
                .map(|h| h.0 as isize)
                .unwrap_or(HWND_NOTOPMOST.0 as isize)
        }
    }

    fn debounced_widget_hide(raw_hide: bool) -> bool {
        let prev_raw = super::WIDGET_RAW_HIDE.swap(raw_hide, Ordering::SeqCst);
        if raw_hide != prev_raw {
            super::WIDGET_HIDE_STREAK.store(0, Ordering::SeqCst);
            super::WIDGET_SHOW_STREAK.store(0, Ordering::SeqCst);
        }

        let visible = super::WIDGET_LAYER_VISIBLE.load(Ordering::SeqCst);
        if raw_hide {
            if !visible {
                return true;
            }
            let streak = super::WIDGET_HIDE_STREAK.fetch_add(1, Ordering::SeqCst) + 1;
            streak >= 2
        } else {
            super::WIDGET_HIDE_STREAK.store(0, Ordering::SeqCst);
            super::WIDGET_SHOW_STREAK.store(0, Ordering::SeqCst);
            false
        }
    }

    pub fn sync_widget_layer_visibility(app: &AppHandle, win: &WebviewWindow) {
        let hide = debounced_widget_hide(widget_layer_should_hide(app, win));
        let Ok(hwnd) = win.hwnd() else {
            return;
        };
        let want_visible = !hide;
        // Ask the window itself: other paths (preparing the overlays, a restart of
        // desktop mode) hide it without touching the flag, and a stale "visible" flag
        // would keep the layer hidden for good.
        let was_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        super::WIDGET_LAYER_VISIBLE.store(was_visible, Ordering::SeqCst);

        if want_visible != was_visible {
            super::WIDGET_LAYER_VISIBLE.store(want_visible, Ordering::SeqCst);
            unsafe {
                if want_visible {
                    // SW_SHOWNA: plain SW_SHOW would also activate the layer, pulling focus
                    // away from the app in front whenever the shell or bar is clicked.
                    let _ = ShowWindow(hwnd, SW_SHOWNA);
                } else {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    super::WIDGET_PIN_Z_TARGET.store(-1, Ordering::SeqCst);
                    return;
                }
            }
        } else if !want_visible {
            return;
        }

        let z_target = pin_z_target(hwnd);
        if super::WIDGET_PIN_Z_TARGET
            .compare_exchange(z_target, z_target, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            return;
        }
        super::WIDGET_PIN_Z_TARGET.store(z_target, Ordering::SeqCst);
        pin_on_desktop(win);
    }

    pub fn pin_on_desktop(win: &WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else {
            return;
        };
        unsafe {
            let _ = SetParent(hwnd, None);
            style_as_desktop_gadget(hwnd);
            let insert_after = pin_z_insert_after(hwnd);
            // Top-level, non-topmost — sits on the desktop; drops behind the active app when one is open.
            let _ = SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn ensure_topmost(win: &WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else {
            return;
        };
        unsafe {
            let _ = SetParent(hwnd, None);
            style_as_desktop_gadget(hwnd);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
        }
    }

    unsafe fn style_as_desktop_gadget(hwnd: HWND) {
        let mut ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        ex |= WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
        ex &= !WS_EX_APPWINDOW.0;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex as isize);
    }
}

#[cfg(not(windows))]
mod windows_impl {
    use super::*;
    pub fn pin_on_desktop(_win: &WebviewWindow) {}
    pub fn unpin_from_desktop(_win: &WebviewWindow) {}
    pub fn ensure_topmost(_win: &WebviewWindow) {}
    pub fn cursor_in_widget_zone() -> bool {
        false
    }
}
