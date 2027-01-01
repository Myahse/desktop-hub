//! The Hub as a native window: no WebView. Drawn with the bar's engine
//! (DirectComposition + Direct2D + DirectWrite) over the system's acrylic glass, on
//! its own thread with its own message loop, like the bar and the island.
//!
//! - `ui.rs`: the small immediate-mode toolkit (text, buttons, fields, scrolling, images).
//! - `pages/`: the channels (Brief, News, Topics, YouTube, Mail, Notes, Music, Events,
//!   Ambient, Connect), each reading and writing through the app's own Rust code.
//!
//! It runs beside the web Hub until it is complete: open it with `open`.

#[cfg(windows)]
mod imp;
#[cfg(windows)]
pub(crate) mod own_window;
#[cfg(windows)]
pub(crate) mod pages;
#[cfg(windows)]
pub(crate) mod behind;
#[cfg(windows)]
pub(crate) mod lens;
#[cfg(windows)]
pub(crate) mod ui;

use tauri::AppHandle;

/// Shows the Hub (starting its thread the first time).
pub fn open(app: &AppHandle) {
    #[cfg(windows)]
    imp::open(app, imp::Start::Show);
    #[cfg(not(windows))]
    let _ = app;
}

/// Shows the Hub on one channel ("brief", "news", "notes"…).
pub fn open_page(app: &AppHandle, page: &str) {
    #[cfg(windows)]
    {
        if let Some(own) = pages::Page::from_id(page).and_then(|p| p.window()) {
            return own.open(app);
        }
        let i = pages::Page::from_id(page).map(|p| pages::PAGES.iter().position(|(q, _, _)| *q == p).unwrap_or(0)).unwrap_or(0);
        imp::open(app, imp::Start::Page(i));
    }
    #[cfg(not(windows))]
    let _ = (app, page);
}

/// The tray icon: shows the Hub, or hides it when it is already in front.
pub fn toggle(app: &AppHandle) {
    #[cfg(windows)]
    imp::open(app, imp::Start::Toggle);
    #[cfg(not(windows))]
    let _ = app;
}

pub fn hide() {
    #[cfg(windows)]
    imp::hide();
}

/// "Glass windows" was switched.
#[cfg(windows)]
pub fn glass_changed() {
    imp::glass_changed();
}

/// Asks the Hub to draw again (for its pages' background work).
pub fn imp_wake() {
    #[cfg(windows)]
    imp::wake();
}

/// Opens Music: a window of its own, beside the Hub.
pub fn open_music(app: &AppHandle) {
    #[cfg(windows)]
    own_window::MUSIC.open(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Shows Music, or puts it away when it is in front (the taskbar's music card).
pub fn toggle_music(app: &AppHandle) {
    #[cfg(windows)]
    own_window::MUSIC.toggle(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// A song starts: Music opens beside what you are doing, your keyboard left alone.
pub fn music_started(app: &AppHandle) {
    #[cfg(windows)]
    own_window::MUSIC.open_beside(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// The music ended a while ago: Music goes if it came by itself and nobody used it.
pub fn music_ended() {
    #[cfg(windows)]
    own_window::MUSIC.leave();
}

/// Opens Games: a window of its own too.
pub fn open_games(app: &AppHandle) {
    #[cfg(windows)]
    own_window::GAMES.open(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Opens Tasks: a window of its own as well.
pub fn open_tasks(app: &AppHandle) {
    #[cfg(windows)]
    own_window::TASKS.open(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Opens Goals: your year, and the to-do list beside it.
pub fn open_goals(app: &AppHandle) {
    #[cfg(windows)]
    own_window::GOALS.open(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Opens Code: learning Python, in a window of its own.
pub fn open_code(app: &AppHandle) {
    #[cfg(windows)]
    own_window::CODE.open(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Brings Music, Games, Tasks, Goals and Code back when they are pinned to the desktop.
pub fn restore_windows(app: &AppHandle) {
    #[cfg(windows)]
    own_window::restore_all(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Whether that window is Music, Games, Tasks, Goals or Code, open as an app.
pub fn is_app_window(hwnd: isize) -> bool {
    #[cfg(windows)]
    return own_window::is_app(hwnd);
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// One of them fills the screen (and is in front).
pub fn covers_screen() -> bool {
    #[cfg(windows)]
    return own_window::covers_screen();
    #[cfg(not(windows))]
    false
}

/// The Hub's window handle, while it exists.
pub fn hwnd() -> Option<isize> {
    #[cfg(windows)]
    return imp::hwnd();
    #[cfg(not(windows))]
    None
}

#[tauri::command]
pub fn show_native_hub(app: AppHandle) {
    open(&app);
}

#[tauri::command]
pub fn hide_native_hub() {
    hide();
}

/// Plays a YouTube video in its own small window (just the video, kept on top).
pub fn play_youtube(app: &AppHandle, id: &str, title: &str) {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return;
    }
    let url = format!("yt-player.html?v={id}");
    let title = format!("{title} — YouTube");
    if let Some(w) = app.get_webview_window("yt-player") {
        if let Ok(base) = w.url() {
            if let Ok(next) = base.join(&format!("/{url}")) {
                let _ = w.navigate(next);
            }
        }
        let _ = w.set_title(&title);
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = WebviewWindowBuilder::new(&app, "yt-player", WebviewUrl::App(url.into()))
            .title(title)
            .inner_size(854.0, 480.0)
            .min_inner_size(400.0, 225.0)
            .always_on_top(true)
            .theme(Some(tauri::Theme::Dark))
            .build();
    });
}

#[tauri::command]
pub fn open_native_hub(app: AppHandle) {
    open(&app);
}
