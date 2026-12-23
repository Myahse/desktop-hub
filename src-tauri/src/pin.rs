use crate::db::{get_setting, set_setting, DbState};
use crate::feed_service::refresh_all_feeds;
use crate::native::{
    self, activate_desktop_shell, desktop_edit_mode,
    raise_overlay, refresh_desktop_shell, refresh_shell_pointer_passthrough, release_desktop_shell,
    set_pin_widget_hints, set_shell_dock_hint, set_shell_edit_hint, set_shell_gallery_hint,
    set_shell_controls_open, set_shell_island_hint, set_shell_menubar_hint,
    set_shell_now_playing_hint, set_shell_overlay_hint, set_shell_panel_hint, set_shell_pointer_lock,
    show_widgets_layer,
};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PinSource {
    News,
    Mail,
    Youtube,
    Spotify,
}

impl PinSource {
    fn as_str(&self) -> &'static str {
        match self {
            Self::News => "news",
            Self::Mail => "mail",
            Self::Youtube => "youtube",
            Self::Spotify => "spotify",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "mail" => Self::Mail,
            "youtube" => Self::Youtube,
            "spotify" => Self::Spotify,
            _ => Self::News,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinSettings {
    pub source: PinSource,
    pub notifications: bool,
    pub pinned: bool,
    pub layer: String,
    pub top_bar: String,
}

fn normalize_top_bar(mode: &str) -> &'static str {
    if mode == "minimal_bar" {
        "minimal_bar"
    } else {
        "dynamic_island"
    }
}

fn load_pin_settings(db: &DbState) -> PinSettings {
    let conn = db.lock();
    let source = get_setting(&conn, "pin_source")
        .map(|s| PinSource::parse(&s))
        .unwrap_or(PinSource::News);
    let notifications = get_setting(&conn, "pin_notifications")
        .map(|v| v != "0")
        .unwrap_or(true);
    let pinned = get_setting(&conn, "pin_active")
        .map(|v| v == "1")
        .unwrap_or(false);
    let layer = get_setting(&conn, "pin_layer").unwrap_or_else(|_| "float".into());
    let top_bar = get_setting(&conn, "shell_top_bar")
        .map(|s| normalize_top_bar(&s).to_string())
        .unwrap_or_else(|_| "dynamic_island".into());
    PinSettings {
        source,
        notifications,
        pinned,
        layer,
        top_bar,
    }
}

#[tauri::command]
pub fn get_pin_settings(db: State<DbState>) -> Result<PinSettings, String> {
    Ok(load_pin_settings(&db))
}

#[tauri::command]
pub fn set_pin_settings(
    app: AppHandle,
    db: State<DbState>,
    source: String,
    notifications: bool,
) -> Result<PinSettings, String> {
    let src = PinSource::parse(&source);
    {
        let conn = db.lock();
        set_setting(&conn, "pin_source", src.as_str())?;
        set_setting(
            &conn,
            "pin_notifications",
            if notifications { "1" } else { "0" },
        )?;
    }
    // If pin window is open, keep it; settings are read by the frontend
    let _ = app;
    Ok(load_pin_settings(&db))
}

#[tauri::command]
pub fn set_shell_top_bar(app: AppHandle, db: State<DbState>, mode: String) -> Result<PinSettings, String> {
    {
        let conn = db.lock();
        set_setting(&conn, "shell_top_bar", normalize_top_bar(&mode))?;
    }
    emit_desktop_event(&app, "shell-top-bar-changed");
    crate::native_bar::native_bar_refresh();
    Ok(load_pin_settings(&db))
}

fn emit_desktop_event(app: &AppHandle, event: &str) {
    let _ = app.emit(event, ());
}

fn emit_hub_module(app: &AppHandle, module: &str) {
    crate::native_hub::open_page(app, module);
}

/// Desktop mode is entirely native now (taskbar, notch, widgets, mascots): switching it
/// on starts those parts directly — there are no web windows to create or wait for.
fn finish_desktop_layers(app: &AppHandle, _db: &DbState, hide_hub: bool) -> Result<(), String> {
    activate_desktop_shell(app);
    if hide_hub {
        native::focus_desktop_mode(app);
    }
    start_taskbar_guard(app.clone());
    Ok(())
}

static DESKTOP_BUILD: Mutex<()> = Mutex::new(());
static TASKBAR_GUARD: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> =
    std::sync::Mutex::new(None);

fn stabilize_desktop_layers(_app: &AppHandle, _full: bool) {
    refresh_desktop_shell();
}

/// Kept for old callers: the web layers used to report when their page had loaded.
#[tauri::command]
pub fn desktop_shell_ready() {}

#[tauri::command]
pub fn desktop_pin_ready() {}

fn start_taskbar_guard(app: AppHandle) {
    let mut slot = TASKBAR_GUARD.lock().unwrap();
    let _ = slot.take();
    // About once a second: Explorer can quietly take the taskbar's strip back.
    const TICK_MS: u64 = 1000;
    let handle = std::thread::spawn(move || {
        while pin_layer_active(&app) {
            crate::menubar::maintain_work_area();
            // Desktop Hub replaces the Windows taskbar and desktop icons: Explorer shows
            // them again now and then (Win key, a restart of Explorer), so hide them again.
            refresh_desktop_shell();
            std::thread::sleep(std::time::Duration::from_millis(TICK_MS));
        }
    });
    *slot = Some(handle);
}

fn stop_taskbar_guard() {
    let handle = TASKBAR_GUARD.lock().unwrap().take();
    if let Some(handle) = handle {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1200);
        while !handle.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// Desktop-layer changes touch other windows; keep them off the main thread.
async fn off_main_thread<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

pub fn release_pin_shell(app: &AppHandle) {
    stop_taskbar_guard();
    release_desktop_shell(app);
}

fn pin_layer_active(app: &AppHandle) -> bool {
    app.try_state::<DbState>()
        .and_then(|db| get_setting(&db.lock(), "pin_active").ok())
        .map(|v| v == "1")
        .unwrap_or(false)
}

#[tauri::command]
pub async fn restore_native_shell(app: AppHandle) -> Result<(), String> {
    if let Some(db) = app.try_state::<DbState>() {
        keep_desktop(&db, false);
    }
    off_main_thread(move || {
        shutdown_desktop_layer(&app);
        Ok(())
    })
    .await
}

pub fn shutdown_desktop_layer(app: &AppHandle) {
    if let Some(state) = app.try_state::<DbState>() {
        let _ = set_setting(&state.lock(), "pin_active", "0");
    }
    release_pin_shell(app);
}

fn build_pin_window(app: &AppHandle, db: &DbState, hide_hub: bool) -> Result<(), String> {
    let _guard = DESKTOP_BUILD.lock().unwrap();
    if crate::native::desktop_active() {
        stabilize_desktop_layers(app, true);
        return Ok(());
    }
    finish_desktop_layers(app, db, hide_hub)
}

fn ensure_desktop_visible(app: &AppHandle, db: &DbState) -> Result<(), String> {
    if crate::native::desktop_active() {
        stabilize_desktop_layers(app, false);
        return Ok(());
    }
    finish_desktop_layers(app, db, false)
}

/// Whether you were in desktop mode, so a start without `--desktop` (from the Start menu, or
/// after an update) brings your bar and widgets back. Only leaving desktop mode clears it.
pub fn keep_desktop(db: &DbState, on: bool) {
    let _ = set_setting(&db.lock(), "desktop_last", if on { "1" } else { "0" });
}

pub fn was_desktop(db: &DbState) -> bool {
    get_setting(&db.lock(), "desktop_last").is_ok_and(|v| v == "1")
}

pub fn open_pin(
    app: &AppHandle,
    db: &DbState,
    source: Option<&str>,
    hide_hub: bool,
) -> Result<PinSettings, String> {
    if let Some(src) = source {
        let parsed = PinSource::parse(src);
        set_setting(&db.lock(), "pin_source", parsed.as_str())?;
    }
    set_setting(&db.lock(), "pin_layer", "desktop")?;
    // on before the start, so the upkeep loop sees it
    set_setting(&db.lock(), "pin_active", "1")?;
    if let Err(e) = build_pin_window(app, db, hide_hub) {
        let _ = set_setting(&db.lock(), "pin_active", "0");
        release_desktop_shell(app);
        crate::native_hub::open(app);
        return Err(e);
    }
    keep_desktop(db, true);
    Ok(load_pin_settings(db))
}

#[tauri::command]
pub fn set_pin_layer(app: AppHandle, db: State<DbState>, layer: String) -> Result<PinSettings, String> {
    let value = if layer == "float" { "float" } else { "desktop" };
    set_setting(&db.lock(), "pin_layer", value)?;
    let _ = app;
    Ok(load_pin_settings(&db))
}

#[tauri::command]
pub fn set_desktop_interactive(app: AppHandle, interactive: bool) -> Result<(), String> {
    set_shell_edit_hint(interactive);
    if let Some(win) = app.get_webview_window("shell") {
        desktop_edit_mode(&win, interactive);
        raise_overlay(&win);
    }
    if let Some(win) = app.get_webview_window("pin") {
        if win.is_visible().unwrap_or(false) {
            show_widgets_layer(&win);
        }
    }
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_pin_drag(app: AppHandle, active: bool) -> Result<(), String> {
    crate::native::set_pin_drag_hint(active);
    crate::native::refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn raise_desktop_overlay(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("shell") {
        raise_overlay(&win);
    }
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_overlay_hint_cmd(app: AppHandle, overlay: bool) -> Result<(), String> {
    set_shell_overlay_hint(overlay);
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_panel_hint_cmd(app: AppHandle, panel: bool) -> Result<(), String> {
    set_shell_panel_hint(panel);
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_gallery_hint_cmd(app: AppHandle, gallery: bool) -> Result<(), String> {
    set_shell_gallery_hint(gallery);
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_menubar_hint_cmd(
    app: AppHandle,
    visible: bool,
    expanded: bool,
) -> Result<(), String> {
    set_shell_menubar_hint(visible, expanded);
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_controls_open_cmd(app: AppHandle, open: bool) -> Result<(), String> {
    set_shell_controls_open(open);
    refresh_shell_pointer_passthrough(&app);
    if let Some(pin) = app.get_webview_window("pin") {
        native::maintain_widgets_layer(&pin);
    }
    Ok(())
}

#[tauri::command]
pub fn set_shell_pointer_lock_cmd(app: AppHandle, locked: bool) -> Result<(), String> {
    set_shell_pointer_lock(locked);
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn menubar_under_cursor() -> bool {
    native::menubar_under_cursor()
}

#[tauri::command]
pub fn menubar_peek_under_cursor() -> bool {
    native::menubar_peek_under_cursor()
}

#[tauri::command]
pub fn dock_under_cursor(include_preview: bool) -> bool {
    native::dock_under_cursor(include_preview)
}

#[tauri::command]
pub fn set_shell_island_hint_cmd(
    app: AppHandle,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Result<(), String> {
    if left < 0 || top < 0 || right <= left || bottom <= top {
        set_shell_island_hint(-1, -1, -1, -1);
    } else {
        let (left, top, right, bottom) = viewport_rect_to_screen(&app, left, top, right, bottom);
        set_shell_island_hint(left, top, right, bottom);
    }
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

fn viewport_rect_to_screen(
    app: &AppHandle,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> (i32, i32, i32, i32) {
    let Some(shell) = app.get_webview_window("shell") else {
        return (left, top, right, bottom);
    };
    let scale = shell.scale_factor().unwrap_or(1.0);
    let pos = shell
        .inner_position()
        .or_else(|_| shell.outer_position())
        .unwrap_or(tauri::PhysicalPosition { x: 0, y: 0 });
    let to_screen_x = |v: i32| pos.x + (v as f64 * scale).round() as i32;
    let to_screen_y = |v: i32| pos.y + (v as f64 * scale).round() as i32;
    (
        to_screen_x(left),
        to_screen_y(top),
        to_screen_x(right),
        to_screen_y(bottom),
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

fn viewport_rects_to_screen(
    app: &AppHandle,
    window_label: &str,
    rects: &[ScreenRect],
) -> Vec<(i32, i32, i32, i32)> {
    let Some(win) = app.get_webview_window(window_label) else {
        return Vec::new();
    };
    let scale = win.scale_factor().unwrap_or(1.0);
    let pos = win
        .inner_position()
        .or_else(|_| win.outer_position())
        .unwrap_or(tauri::PhysicalPosition { x: 0, y: 0 });
    let to_screen_x = |v: i32| pos.x + (v as f64 * scale).round() as i32;
    let to_screen_y = |v: i32| pos.y + (v as f64 * scale).round() as i32;

    rects
        .iter()
        .filter(|r| r.right > r.left && r.bottom > r.top)
        .map(|r| {
            (
                to_screen_x(r.left),
                to_screen_y(r.top),
                to_screen_x(r.right),
                to_screen_y(r.bottom),
            )
        })
        .collect()
}

#[tauri::command]
pub fn set_pin_widget_hints_cmd(
    app: AppHandle,
    rects: Vec<ScreenRect>,
) -> Result<(), String> {
    let screen = viewport_rects_to_screen(&app, "pin", &rects);
    set_pin_widget_hints(screen);
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_dock_hint_cmd(
    app: AppHandle,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Result<(), String> {
    if left == 0 && top == 0 && right == 0 && bottom == 0 {
        set_shell_dock_hint(-1, -1, -1, -1);
    } else if right > left && bottom > top {
        let (left, top, right, bottom) =
            viewport_rect_to_screen(&app, left, top, right, bottom);
        set_shell_dock_hint(left, top, right, bottom);
    }
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub fn set_shell_now_playing_hint_cmd(
    app: AppHandle,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Result<(), String> {
    if left == 0 && top == 0 && right == 0 && bottom == 0 {
        set_shell_now_playing_hint(-1, -1, -1, -1);
    } else if right > left && bottom > top {
        let (left, top, right, bottom) =
            viewport_rect_to_screen(&app, left, top, right, bottom);
        set_shell_now_playing_hint(left, top, right, bottom);
    }
    refresh_shell_pointer_passthrough(&app);
    Ok(())
}

#[tauri::command]
pub async fn open_pin_widget(
    app: AppHandle,
    db: State<'_, DbState>,
    source: Option<String>,
) -> Result<PinSettings, String> {
    let db = db.inner().clone();
    off_main_thread(move || open_pin(&app, &db, source.as_deref(), true)).await
}

#[tauri::command]
pub async fn close_pin_widget(app: AppHandle, db: State<'_, DbState>) -> Result<(), String> {
    keep_desktop(&db, false);
    set_setting(&db.lock(), "pin_active", "0")?;
    off_main_thread(move || {
        shutdown_desktop_layer(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn send_user_notification(
    app: AppHandle,
    title: String,
    body: String,
) -> Result<(), String> {
    app.notification()
        .builder()
        .title(&title)
        .body(&body)
        .show()
        .map_err(|e| format!("Notification failed: {e}"))?;
    Ok(())
}

/// Make sure the desktop layer is up (off the main thread), then tell it what to open.
async fn show_desktop_then_emit(
    app: AppHandle,
    db: State<'_, DbState>,
    event: &'static str,
) -> Result<(), String> {
    let db = db.inner().clone();
    off_main_thread(move || {
        ensure_desktop_visible(&app, &db)?;
        emit_desktop_event(&app, event);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn enter_desktop_edit(app: AppHandle, db: State<'_, DbState>) -> Result<(), String> {
    set_setting(&db.lock(), "desktop_edit", "1")?;
    show_desktop_then_emit(app, db, "desktop-enter-edit").await
}

#[tauri::command]
pub async fn open_widget_gallery(app: AppHandle, db: State<'_, DbState>) -> Result<(), String> {
    show_desktop_then_emit(app, db, "desktop-open-gallery").await
}

#[tauri::command]
pub async fn toggle_widget_panel(app: AppHandle, db: State<'_, DbState>) -> Result<(), String> {
    show_desktop_then_emit(app, db, "desktop-toggle-panel").await
}

#[tauri::command]
pub fn show_hub(app: AppHandle) -> Result<(), String> {
    crate::native_hub::open(&app);
    Ok(())
}

#[tauri::command]
pub fn open_morning_brief(app: AppHandle) -> Result<(), String> {
    show_hub(app.clone())?;
    emit_hub_module(&app, "brief");
    Ok(())
}

#[tauri::command]
pub fn focus_desktop() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow};
        unsafe {
            if let Ok(progman) = FindWindowW(windows::core::w!("Progman"), None) {
                if !progman.0.is_null() {
                    let _ = SetForegroundWindow(progman);
                }
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn pin_is_open(app: AppHandle) -> bool {
    app.get_webview_window("pin")
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false)
}

/// Background: notify when fresh news arrives while pin notifications are enabled.
pub fn start_pin_notifier(app: AppHandle, db: DbState) {
    std::thread::spawn(move || {
        let mut last_news_id: i64 = 0;
        std::thread::sleep(std::time::Duration::from_secs(12));
        loop {
            let settings = load_pin_settings(&db);
            if settings.notifications && settings.source == PinSource::News {
                let _ = refresh_all_feeds(&db);
                if let Ok(id) = latest_news_id(&db) {
                    if last_news_id != 0 && id != last_news_id {
                        if let Ok(title) = latest_news_title(&db) {
                            let _ = app
                                .notification()
                                .builder()
                                .title("Hub · News")
                                .body(&title)
                                .show();
                        }
                    }
                    last_news_id = id;
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(90));
        }
    });
}

fn latest_news_id(db: &DbState) -> Result<i64, String> {
    db.lock()
        .query_row(
            "SELECT id FROM articles WHERE feed_id IS NOT NULL ORDER BY fetched_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())
}

fn latest_news_title(db: &DbState) -> Result<String, String> {
    db.lock()
        .query_row(
            "SELECT title FROM articles WHERE feed_id IS NOT NULL ORDER BY fetched_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())
}
