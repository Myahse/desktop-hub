//! The native taskbar: a real Win32 window drawn on the GPU (DirectComposition +
//! Direct2D + DirectWrite), with no WebView. It shows the Start button, the apps,
//! the music chip, the clock and the show-desktop line, and runs on its own thread
//! with its own message loop, so nothing the web layers do can make it stutter.
//!
//! Its popovers are native windows too, and so is the island at the top of the
//! screen (imp/island.rs), which shares this thread, its devices and its data.

#[cfg(windows)]
pub(crate) mod gfx;
#[cfg(windows)]
pub(crate) mod icons;
#[cfg(windows)]
pub(crate) mod genie;
pub(crate) mod overview;
mod calc;
pub mod live;
mod style;

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use tauri::AppHandle;

/// Whether the big notch panel was open at the last tick.
pub(crate) static PANEL_WAS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Notes when the taskbar's thread is stuck in one message for long (Windows would call it
/// "not responding"): which message, written to boot.log, so a freeze can be found.
mod watch {
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};
    static T0: OnceLock<Instant> = OnceLock::new();
    /// When the message being handled started (ms since T0; 0: none).
    static SINCE: AtomicU64 = AtomicU64::new(0);
    static MSG: AtomicU32 = AtomicU32::new(0);

    fn now() -> u64 {
        T0.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
    }

    pub fn enter(msg: u32) {
        MSG.store(msg, Ordering::SeqCst);
        // a message inside a message (a nested call) keeps the outer start
        let _ = SINCE.compare_exchange(0, now(), Ordering::SeqCst, Ordering::SeqCst);
        start();
    }

    pub fn leave() {
        SINCE.store(0, Ordering::SeqCst);
    }

    fn start() {
        static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if ON.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = std::thread::Builder::new().name("bar-watch".into()).spawn(|| {
            let mut told = 0u64;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let since = SINCE.load(Ordering::SeqCst);
                if since != 0 && since != told && now() - since > 4000 {
                    told = since;
                    crate::boot_log::step(&format!("taskbar stuck {} s in message 0x{:04x}", (now() - since) / 1000, MSG.load(Ordering::SeqCst)));
                }
            }
        });
    }
}
static BAR_HWND: AtomicIsize = AtomicIsize::new(0);
/// A popover of the bar is open in the shell: stay up until it closes.
static HOLD: AtomicBool = AtomicBool::new(false);
/// Widget edit mode: the shell shows its own edit bar, so this one steps aside.
static SUSPEND: AtomicBool = AtomicBool::new(false);
static RELOAD: AtomicBool = AtomicBool::new(true);
/// Desktop mode was left while the bar was still starting: its window did not
/// exist yet to hear it, so the bar checks this once it does.
static STOP_ASKED: AtomicBool = AtomicBool::new(false);

/// Where the bar is on screen (physical pixels), for anything that stands or sits on it.
#[derive(Clone, Copy, Debug, Default)]
pub struct BarGeom {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    /// 0 hidden … 1 fully shown.
    pub reveal: f32,
    /// The music chip's span (left, right), when it shows.
    pub music: Option<(i32, i32)>,
}

static BAR_GEOM: std::sync::Mutex<Option<BarGeom>> = std::sync::Mutex::new(None);

#[allow(dead_code)] // kept for a future desktop pet
pub fn geometry() -> Option<BarGeom> {
    if !RUNNING.load(Ordering::SeqCst) {
        return None;
    }
    BAR_GEOM.lock().ok().and_then(|g| *g)
}

fn set_geometry(g: Option<BarGeom>) {
    if let Ok(mut slot) = BAR_GEOM.lock() {
        *slot = g;
    }
}

pub fn is_active() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

fn enabled(app: &AppHandle) -> bool {
    use crate::db::{get_setting, DbState};
    use tauri::Manager;
    app.try_state::<DbState>()
        .and_then(|db| get_setting(&db.lock(), "dock_native").ok())
        .map(|v| v != "0")
        .unwrap_or(true)
}

fn wake() {
    #[cfg(windows)]
    imp::post(imp::WM_APP_WAKE);
}

/// What Momo has just pushed on the bar: (kind, which one, how hard, up is less).
static NUDGES: std::sync::Mutex<Vec<(String, String, f32)>> = std::sync::Mutex::new(Vec::new());
/// The app icons he and his friend play with: their places stay empty (a click there still works).
static LENT: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
/// (never longer than this, whatever becomes of them)
const LENT_FOR: std::time::Duration = std::time::Duration::from_secs(100);
/// An icon whose picture he asks for, and the picture.
static PICTURE: std::sync::Mutex<(Option<String>, Option<String>)> = std::sync::Mutex::new((None, None));

/// Momo pushes something of the bar (or the island): it gives way and swings back.
pub fn nudge(kind: &str, id: &str, push: f32) {
    if let Ok(mut n) = NUDGES.lock() {
        if n.len() < 16 {
            n.push((kind.to_string(), id.to_string(), push));
        }
    }
    wake();
}

pub fn lend(id: &str, on: bool) {
    if let Ok(mut l) = LENT.lock() {
        l.retain(|(i, _)| i != id);
        if on && !id.is_empty() && l.len() < 4 {
            l.push((id.to_string(), std::time::Instant::now()));
        }
    }
    if !on {
        nudge("app", id, 1.0); // (it drops into its place)
    }
    wake();
}

/// He and his friend want to play on the bar: it stays out until they are done (and never longer than this).
static STAYS: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
const STAYS_FOR: std::time::Duration = std::time::Duration::from_secs(140);

pub fn stay(on: bool) {
    if let Ok(mut s) = STAYS.lock() {
        *s = on.then(std::time::Instant::now);
    }
    wake();
}

fn stays() -> bool {
    STAYS.lock().is_ok_and(|s| s.is_some_and(|t| t.elapsed() < STAYS_FOR))
}

fn lent() -> Vec<String> {
    let Ok(mut l) = LENT.lock() else { return Vec::new() };
    l.retain(|(_, at)| at.elapsed() < LENT_FOR);
    l.iter().map(|(id, _)| id.clone()).collect()
}

/// The picture of an app on the bar, as it is drawn there (a data URI).
pub fn picture(id: &str) -> Option<String> {
    *PICTURE.lock().ok()? = (Some(id.to_string()), None);
    wake();
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        // (too big for one message: he looks for it himself)
        if let Some(p) = PICTURE.lock().ok()?.1.take() {
            return Some(p).filter(|p| p.len() < 60_000);
        }
    }
    None
}

/// Starts the bar with desktop mode (does nothing if it is off in settings or running).
pub fn start(app: &AppHandle) {
    if std::env::var_os("LUCENT_PROBE_NO_BAR").is_some() {
        return;
    }
    #[cfg(windows)]
    {
        if !enabled(app) {
            return;
        }
        // Started again before a pending stop landed: keep running.
        STOP_ASKED.store(false, Ordering::SeqCst);
        if RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        imp::genie_start();
        let spawned = std::thread::Builder::new().name("native-bar".into()).spawn(move || {
            if let Err(e) = imp::run(app.clone()) {
                eprintln!("[native-bar] {e}");
            }
            RUNNING.store(false, Ordering::SeqCst);
            genie::stop();
            imp::emit_state(&app, false);
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    #[cfg(not(windows))]
    let _ = app;
}

pub fn stop() {
    #[cfg(windows)]
    {
        if RUNNING.load(Ordering::SeqCst) {
            STOP_ASKED.store(true, Ordering::SeqCst);
        }
        imp::post(imp::WM_APP_QUIT);
        genie::stop();
    }
}

#[tauri::command]
pub fn native_bar_active() -> bool {
    is_active()
}

#[tauri::command]
pub fn native_bar_hold(hold: bool) {
    HOLD.store(hold, Ordering::SeqCst);
    wake();
}

#[tauri::command]
pub fn native_bar_suspend(suspend: bool) {
    SUSPEND.store(suspend, Ordering::SeqCst);
    wake();
}

/// The taskbar's settings changed in the shell: read them again.
#[tauri::command]
pub fn native_bar_refresh() {
    RELOAD.store(true, Ordering::SeqCst);
    wake();
}

/// The mouse swept snow off the bar: draw it at once.
pub fn snow_swept() {
    #[cfg(windows)]
    imp::post(imp::WM_APP_SNOW);
}

#[cfg(windows)]
pub use imp::{device_card, hear, momo_toast, notch_toast, notch_toast_action};

#[cfg(windows)]
mod imp {
    pub use island::{device_card, momo_toast, notch_toast, notch_toast_action};
    mod bulge;
    mod chips;
    mod clear;
    mod dragout;
    mod drop;
    mod glow;
    mod island;
    mod popover;

    /// Windows' "current monitor brightness" power setting (its changes come to the bar).
    const BRIGHTNESS_GUID: windows::core::GUID = windows::core::GUID::from_u128(0x8ffee2c6_2d01_46be_adb9_398addc5b4ff);

    use super::gfx::{rect, rgba, rounded, Gfx, Layer};
    use popover::{Action, Ctx, Kind, Popover, PreviewData, ShelfRow, StartGroup, StartTile, PREVIEW_MAX};
    use tauri_plugin_opener::OpenerExt;
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize, RegisterDragDrop, RevokeDragDrop};
    use super::style::{clear_glass, metrics, parse_prefs, start_color, theme, Metrics, Prefs, Rgba, Theme};
    use std::sync::atomic::{AtomicBool, AtomicU32};
    use tauri_plugin_notification::NotificationExt;
    use super::{BAR_HWND, HOLD, RELOAD, RUNNING, STOP_ASKED, SUSPEND};
    use crate::system_control::MediaSessionInfo;
    use crate::taskbar_apps::DockApp;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::cell::RefCell;
    use std::collections::hash_map::DefaultHasher;
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Emitter, Manager};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_LONGDATE, DATE_SHORTDATE, TIME_FORMAT_FLAGS, TIME_NOSECONDS};
    use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
    use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, D2D1_ELLIPSE};
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, SetWindowsHookExW, WM_CHAR,
        WM_KEYDOWN,
        UnhookWindowsHookEx, HHOOK, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_MBUTTONDOWN, WM_RBUTTONDOWN, GetClassNameW, GetForegroundWindow,
        GetMessageW, GetWindowRect, GetWindowThreadProcessId, IsZoomed, KillTimer, LoadCursorW, PeekMessageW,
        PostMessageW, PostQuitMessage, RegisterClassW, SetCursor, SetLayeredWindowAttributes, SetTimer,
        SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, LWA_ALPHA,
        MA_NOACTIVATE, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
        WM_APP, WM_CAPTURECHANGED, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
        WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    pub const WM_APP_DATA: u32 = WM_APP + 41;
    pub const WM_APP_WAKE: u32 = WM_APP + 42;
    pub const WM_APP_QUIT: u32 = WM_APP + 43;
    /// Snow was swept off the bar.
    pub const WM_APP_SNOW: u32 = WM_APP + 58;
    /// A button went down somewhere on screen while a popover is open.
    const WM_APP_OUTSIDE: u32 = WM_APP + 44;
    /// A hot corner asks for Start (wparam 1) or Spotlight (2).
    const WM_APP_CORNER: u32 = WM_APP + 46;
    pub(super) const WM_APP_CORNER_PUB: u32 = WM_APP_CORNER;
    /// The notifications were read again: repaint the centre.
    const WM_APP_NOTIFS: u32 = WM_APP + 47;
    /// Alt+Space opens Spotlight.
    /// The shortcuts' ids: HOTKEY_BASE + their place in `shortcuts::ACTIONS`.
    const HOTKEY_BASE: i32 = 0xB100;

    /// Whether a song that plays now is a new start: none before, or after some silence (a pause
    /// or the gap between two songs isn't one).
    fn starts_anew(silence: Option<Duration>) -> bool {
        silence.is_none_or(|s| s > Duration::from_secs(120))
    }

    #[test]
    fn music_opens_once() {
        assert!(starts_anew(None) && starts_anew(Some(Duration::from_secs(300))));
        assert!(!starts_anew(Some(Duration::from_secs(1))) && !starts_anew(Some(Duration::from_secs(60))));
    }

    /// A hot corner fired (on its own thread): Start and Spotlight open on the bar's thread.
    fn corner_act(c: super::overview::Corner) {
        let w = match c {
            super::overview::Corner::Start => 1,
            super::overview::Corner::Search => 2,
            super::overview::Corner::Notifications => 3,
            _ => return,
        };
        let h = BAR_HWND.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP_CORNER, WPARAM(w), LPARAM(0));
            }
        }
    }

    /// Sound level for the music popover's bars (f32 bits), and whether to keep reading it.
    static LEVEL: AtomicU32 = AtomicU32::new(0);
    static LEVEL_ON: AtomicBool = AtomicBool::new(false);
    use crate::spectrum::{BANDS, BANDS_ON};
    /// A GPU chip is on the bar, or the System panel is open (they show GPU numbers).
    static GPU_CHIPS: AtomicBool = AtomicBool::new(false);
    static SYSTEM_PANEL: AtomicBool = AtomicBool::new(false);
    fn self_popover_system() -> bool {
        SYSTEM_PANEL.load(Ordering::SeqCst)
    }
    /// Music is playing (as Windows reports it), for the level reader's stand-in beat.
    static MEDIA_PLAYING: AtomicBool = AtomicBool::new(false);
    /// The stand-in beat's tempo (beats a minute), picked per song.
    static MEDIA_BPM: AtomicU32 = AtomicU32::new(118);
    const TIMER_TICK: usize = 1;

    /// A volume read-out finished on a worker thread: (app index or -1 for music, text).
    static BADGE_IN: Mutex<Option<(i64, String)>> = Mutex::new(None);

    /// Hover growth by distance from the pointer, in slots (stays inside the tile).
    const PROFILE: [f32; 4] = [1.22, 1.09, 1.03, 1.0];

    pub fn genie_start() {
        super::genie::start();
    }

    pub fn post(msg: u32) {
        let h = BAR_HWND.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn emit_state(app: &AppHandle, active: bool) {
        let _ = app.emit_to("shell", "native-bar-state", serde_json::json!({ "active": active }));
    }

    fn setting(app: &AppHandle, key: &str) -> Option<String> {
        use crate::db::{get_setting, DbState};
        app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), key).ok())
    }

    fn col(c: Rgba) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
        rgba(c.0, c.1, c.2, c.3)
    }

    fn with_alpha(c: Rgba, a: f32) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
        rgba(c.0, c.1, c.2, a)
    }

    fn hash(s: &str) -> u64 {
        let mut h = DefaultHasher::new();
        s.hash(&mut h);
        h.finish()
    }

    /// A readable name for a media app's id, e.g.
    /// "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic" → "Media Player".
    pub(super) fn app_label(app: &str) -> String {
        let lower = app.to_lowercase();
        for (needle, name) in [
            ("zunemusic", "Media Player"),
            ("zunevideo", "Films & TV"),
            ("spotify", "Spotify"),
            ("msedge", "Edge"),
            ("chrome", "Chrome"),
            ("brave", "Brave"),
            ("firefox", "Firefox"),
            ("opera", "Opera"),
            ("vlc", "VLC"),
            ("applemusic", "Apple Music"),
            ("deezer", "Deezer"),
            ("tidal", "TIDAL"),
        ] {
            if lower.contains(needle) {
                return name.into();
            }
        }
        let tail = app.rsplit('!').next().unwrap_or(app);
        let tail = tail.rsplit(['\\', '/']).next().unwrap_or(tail).trim_end_matches(".exe");
        let tail = tail.split('_').next().unwrap_or(tail);
        let tail = tail.rsplit('.').next().unwrap_or(tail);
        let mut c = tail.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }

    /// The track's title, or the player's name while Windows only knows its id.
    pub(super) fn media_title(m: &MediaSessionInfo) -> String {
        let title = m.title.trim();
        if m.app.as_deref().is_some_and(|a| a.trim() == title) || (title.contains('!') && !title.contains(' ')) {
            app_label(title)
        } else {
            title.to_string()
        }
    }

    fn data_uri_bytes(uri: &str) -> Option<Vec<u8>> {
        let (_, data) = uri.split_once(";base64,")?;
        STANDARD.decode(data.trim()).ok()
    }

    fn wide_out(buf: &[u16], len: i32) -> String {
        if len <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..(len as usize - 1)])
    }

    /// Time and date as the user's Windows settings write them.
    fn clock_strings() -> (String, String) {
        unsafe {
            let mut t = [0u16; 64];
            let tl = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut t));
            let mut d = [0u16; 64];
            let dl = GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, None, PCWSTR::null(), Some(&mut d), PCWSTR::null());
            (wide_out(&t, tl), wide_out(&d, dl))
        }
    }

    /// The time with seconds and the long date, for the clock popover.
    fn clock_long() -> (String, String) {
        unsafe {
            let mut t = [0u16; 64];
            let tl = GetTimeFormatEx(PCWSTR::null(), TIME_FORMAT_FLAGS(0), None, PCWSTR::null(), Some(&mut t));
            let mut d = [0u16; 96];
            let dl = GetDateFormatEx(PCWSTR::null(), DATE_LONGDATE, None, PCWSTR::null(), Some(&mut d), PCWSTR::null());
            (wide_out(&t, tl), wide_out(&d, dl))
        }
    }

    fn local_hms() -> (u32, u32, f32) {
        use chrono::Timelike;
        let now = chrono::Local::now();
        (now.hour(), now.minute(), now.second() as f32 + now.nanosecond() as f32 / 1e9)
    }

    /// A drum pattern for when the real level can't be read (Bluetooth offload): kick on
    /// 1 and 3, snare on 2 and 4, hi-hats on the eighths, a fill closing every fourth
    /// bar, and a slow swell over eight bars so it never feels like a metronome.
    fn stand_in_beat(t: f32, bpm: f32) -> f32 {
        let beats = t * bpm.clamp(70.0, 160.0) / 60.0;
        let in_bar = beats % 4.0;
        let bar = (beats / 4.0).floor() as i64;
        let hit = |phase: f32, decay: i32| (1.0 - phase.fract()).max(0.0).powi(decay);
        let step = in_bar.floor() as i32;
        let frac = in_bar.fract();
        let kick = if step == 0 || step == 2 { hit(frac, 4) } else { 0.0 };
        let snare = if step == 1 || step == 3 { hit(frac, 3) * 0.7 } else { 0.0 };
        let hats = hit(beats * 2.0 + 0.0, 8) * 0.22;
        // the last beat of every fourth bar rolls in sixteenths
        let fill = if bar % 4 == 3 && step == 3 { hit(beats * 4.0, 5) * 0.55 } else { 0.0 };
        // a little push on the "and" of 3, every other bar
        let push = if bar % 2 == 1 && step == 2 && frac > 0.5 { hit(frac * 2.0, 4) * 0.45 } else { 0.0 };
        let swell = 0.82 + 0.18 * (t * std::f32::consts::TAU / (8.0 * 4.0 * 60.0 / bpm.max(1.0))).sin();
        ((0.12 + kick * 0.62 + snare + hats + fill + push) * swell).clamp(0.0, 1.0)
    }

    /// LUCENT_PROBE_FRAMES=1 (testing): every 10 s, how many frames were drawn and what
    /// each part cost (island, glow, bar), in the boot log.
    fn probe_frames(full: u32, island: Duration, glow: Duration, bar: Duration) {
        use std::sync::Mutex;
        static ACC: Mutex<Option<(Instant, u32, u32, Duration, Duration, Duration)>> = Mutex::new(None);
        if std::env::var_os("LUCENT_PROBE_FRAMES").is_none() {
            return;
        }
        let Ok(mut g) = ACC.lock() else { return };
        let a = g.get_or_insert((Instant::now(), 0, 0, Duration::ZERO, Duration::ZERO, Duration::ZERO));
        a.1 += 1;
        a.2 += full;
        a.3 += island;
        a.4 += glow;
        a.5 += bar;
        if a.0.elapsed() >= Duration::from_secs(10) {
            let n = a.1.max(1) as f32;
            crate::boot_log::step(&format!(
                "frames {}/s ({} with the bar) - per frame: island {:.2} ms, glow {:.2} ms, bar {:.2} ms",
                a.1 / 10, a.2 / 10, a.3.as_secs_f32() * 1000.0 / n, a.4.as_secs_f32() * 1000.0 / n, a.5.as_secs_f32() * 1000.0 / n
            ));
            *g = None;
        }
    }

    /// When the big lyrics last asked to hear the music (they cover the bar, which would stop it).
    static WORDS_AT: Mutex<Option<Instant>> = Mutex::new(None);

    fn words_listen() -> bool {
        WORDS_AT.lock().ok().and_then(|t| *t).is_some_and(|t| t.elapsed() < Duration::from_secs(2))
    }

    /// The big lyrics want to hear the music: called for every picture of them.
    pub fn hear() {
        if let Ok(mut t) = WORDS_AT.lock() {
            *t = Some(Instant::now());
        }
        if RUNNING.load(Ordering::SeqCst) {
            spawn_level_thread();
        }
    }

    /// Reads the sound level for the music popover while it is open.
    fn spawn_level_thread() {
        if LEVEL_ON.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = std::thread::Builder::new().name("sound-level".into()).spawn(|| {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            // Bluetooth earphones on Intel Smart Sound (and other "offloaded" outputs)
            // send the sound past Windows' meter, which then reads exactly 0 while the
            // music plays. After a moment of that, a soft beat stands in so the
            // pulse keeps going.
            let started = Instant::now();
            let mut heard = Instant::now();
            // Windows measures the sound before it reaches your ears: Bluetooth adds about
            // a fifth of a second. The level is held back by that much, so the wave moves
            // when you hear the beat, not before.
            let mut queue: std::collections::VecDeque<(Instant, f32, Option<crate::spectrum::Bands>)> = std::collections::VecDeque::new();
            // what the music sounds like (bass to treble), when Windows lets us hear it
            let mut spectrum = crate::spectrum::Spectrum::open();
            let mut reopen = Instant::now();
            while LEVEL_ON.load(Ordering::SeqCst) && RUNNING.load(Ordering::SeqCst) {
                let (mut peak, bluetooth) = crate::system_control::audio_level_fast();
                let mut bands = None;
                if let Some(sp) = spectrum.as_mut() {
                    match sp.read() {
                        Ok(b) if sp.hearing() => bands = Some(b),
                        Ok(_) => {}
                        Err(()) => spectrum = None,
                    }
                }
                // the output changed (earbuds, speakers…), or it never opened: listen again
                if bands.is_none() && peak > 0.01 && reopen.elapsed() > Duration::from_secs(2) {
                    reopen = Instant::now();
                    spectrum = crate::spectrum::Spectrum::open();
                }
                if peak > 0.0005 {
                    heard = Instant::now();
                } else if MEDIA_PLAYING.load(Ordering::SeqCst) && heard.elapsed() > Duration::from_millis(1500) {
                    // playing, yet silent here: maybe on another device (Spotify Connect)
                    crate::spotify_here::silence(heard.elapsed());
                    peak = stand_in_beat(started.elapsed().as_secs_f32(), MEDIA_BPM.load(Ordering::SeqCst) as f32);
                }
                let now = Instant::now();
                // test switch: the bands, ten times a second, for a few seconds
                if std::env::var_os("LUCENT_PROBE_BANDS").is_some() && started.elapsed() < Duration::from_secs(8) && started.elapsed().as_millis() % 100 < 16 {
                    let line = match bands {
                        Some(b) => format!("bands {:.2} {:.2} {:.2} {:.2} {:.2} beat {:.2} db {:.0} {:.0} {:.0}", b.bars[0], b.bars[1], b.bars[2], b.bars[3], b.bars[4], b.beat, b.db[0], b.db[2], b.db[4]),
                        None => format!("bands none, peak {peak:.2}, open {}", spectrum.is_some()),
                    };
                    crate::boot_log::step(&line);
                }
                queue.push_back((now, peak, bands));
                // Bluetooth earbuds play about a quarter second late; the user can nudge it
                let base = if bluetooth { 250 } else { 40 };
                let delay = Duration::from_millis((base + crate::spectrum::OFFSET_MS.load(Ordering::SeqCst)).clamp(0, 800) as u64);
                let mut out = None;
                while let Some(&(t, v, b)) = queue.front() {
                    if now.duration_since(t) >= delay {
                        out = Some(v);
                        crate::spectrum::publish(b);
                        queue.pop_front();
                    } else {
                        break;
                    }
                }
                if let Some(v) = out {
                    LEVEL.store(v.to_bits(), Ordering::SeqCst);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            LEVEL.store(0f32.to_bits(), Ordering::SeqCst);
            crate::spectrum::publish(None);
        });
    }

    /// Low-level mouse hook, installed only while a popover is open: a click
    /// anywhere outside the popover and the bar closes it.
    unsafe extern "system" fn outside_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
            let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            let h = BAR_HWND.load(Ordering::SeqCst);
            if h != 0 {
                let _ = PostMessageW(
                    Some(HWND(h as *mut _)),
                    WM_APP_OUTSIDE,
                    WPARAM(info.pt.x as isize as usize),
                    LPARAM(info.pt.y as isize),
                );
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    // —— Animation ——

    /// cubic-bezier(x1, y1, x2, y2) as CSS defines it.
    fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let cx = 3.0 * x1;
        let bx = 3.0 * (x2 - x1) - cx;
        let ax = 1.0 - cx - bx;
        let cy = 3.0 * y1;
        let by = 3.0 * (y2 - y1) - cy;
        let ay = 1.0 - cy - by;
        let mut u = t;
        for _ in 0..8 {
            let x = ((ax * u + bx) * u + cx) * u - t;
            let dx = (3.0 * ax * u + 2.0 * bx) * u + cx;
            if dx.abs() < 1e-5 {
                break;
            }
            u -= x / dx;
        }
        ((ay * u + by) * u + cy) * u
    }

    struct Tween {
        from: f32,
        to: f32,
        start: Instant,
        dur: f32,
        curve: (f32, f32, f32, f32),
    }

    impl Tween {
        fn value(&self) -> (f32, bool) {
            let t = (self.start.elapsed().as_secs_f32() / self.dur).min(1.0);
            let (a, b, c, d) = self.curve;
            (self.from + (self.to - self.from) * bezier(a, b, c, d, t), t >= 1.0)
        }
    }

    fn profile(distance: f32) -> f32 {
        if distance >= (PROFILE.len() - 1) as f32 {
            return 1.0;
        }
        let i = distance.floor() as usize;
        let frac = distance - i as f32;
        let k = (1.0 - (std::f32::consts::PI * frac).cos()) / 2.0;
        PROFILE[i] + (PROFILE[i + 1] - PROFILE[i]) * k
    }

    // —— Data ——

    #[derive(Default)]
    struct Snapshot {
        apps: Option<Vec<DockApp>>,
        media: Option<Option<MediaSessionInfo>>,
        fullscreen: bool,
        shelf: Option<Vec<ShelfEntry>>,
        stats: Option<crate::sysmon::SystemStats>,
        volume: Option<(f32, bool)>,
        layouts: Option<crate::keyboard::KeyboardLayouts>,
        events: Option<Vec<crate::models::EventItem>>,
        tray: Option<Vec<crate::taskbar_apps::DockTrayIcon>>,
        net: Option<crate::network::NetQuick>,
        battery: Option<(Option<f32>, Option<u64>, Option<bool>)>,
        conn: Option<crate::network::ConnectivitySnapshot>,
        brightness: Option<Option<u8>>,
        /// Quick settings tiles whose change finished (bit per tile).
        quick_done: u32,
        /// The game being played (Some(None): none any more).
        game: Option<Option<crate::game::GameInfo>>,
        /// What "Free up RAM" did.
        ram: Option<crate::memory::FreeResult>,
    }

    /// A file on the shelf, with its icon.
    #[derive(Clone)]
    struct ShelfEntry {
        name: String,
        path: String,
        size: u64,
        is_dir: bool,
        icon: Option<String>,
    }

    /// A shelf confirmation or error from a worker thread, for the popover header.
    static SHELF_NOTE: Mutex<Option<String>> = Mutex::new(None);

    fn read_shelf(app: &AppHandle) -> Vec<ShelfEntry> {
        crate::shelf::list_now(app)
            .into_iter()
            .map(|item| ShelfEntry {
                icon: crate::taskbar_apps::file_icon_data_uri_sized(&item.path, 32),
                name: item.name,
                path: item.path,
                size: item.size,
                is_dir: item.is_dir,
            })
            .collect()
    }

    /// Reads the shelf again on a worker thread and hands it to the bar.
    fn refresh_shelf(app: AppHandle, slot: Arc<Mutex<Snapshot>>) {
        let shelf = read_shelf(&app);
        if let Ok(mut s) = slot.lock() {
            s.shelf = Some(shelf);
        }
        post(WM_APP_DATA);
    }

    fn shelf_note(text: impl Into<String>) {
        if let Ok(mut n) = SHELF_NOTE.lock() {
            *n = Some(text.into());
        }
        post(WM_APP_WAKE);
    }

    fn fullscreen_in_front() -> bool {
        // the sleep screen covers everything, without taking the keyboard
        if crate::lyric_screen::is_open() || crate::native_hub::covers_screen() {
            return true;
        }
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == std::process::id() {
                return false;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(fg, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "MomoSnip") {
                return false;
            }
            if IsZoomed(fg).as_bool() {
                return false;
            }
            let mut wr = RECT::default();
            if GetWindowRect(fg, &mut wr).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(mon, &mut info).as_bool() {
                return false;
            }
            let m = info.rcMonitor;
            wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom
        }
    }

    fn spawn_data_thread(app: AppHandle, slot: Arc<Mutex<Snapshot>>) {
        let _ = std::thread::Builder::new().name("bar-data".into()).spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut tick = 0u32;
            let mut gaming = false;
            while RUNNING.load(Ordering::SeqCst) {
                // The game being played: every other tick (a registry value and the window in front).
                let game = (tick % 2 == 0).then(crate::game::detect);
                if let Some(g) = &game {
                    gaming = g.is_some();
                }
                let dock = crate::taskbar_apps::list_dock_items().ok();
                let tray = dock.as_ref().map(|d| d.tray_icons.clone());
                let apps = dock.map(|d| d.apps);
                let bits = chips::CHIP_BITS.load(Ordering::SeqCst);
                // System load for the CPU chip, and for the island while a game runs.
                // GPU numbers only when something on the bar shows them (they cost ~25 MB)
                let gpu = gaming || GPU_CHIPS.load(Ordering::SeqCst) || self_popover_system();
                let stats = (bits & chips::BIT_SYSTEM != 0 || (gaming && tick % 2 == 1)).then(|| {
                    if gpu {
                        crate::sysmon::get_system_stats(app.state())
                    } else {
                        crate::sysmon::light_stats(app.state())
                    }
                });
                let volume = (bits & chips::BIT_VOLUME != 0 && tick % 2 == 0).then(|| {
                    let c = crate::system_control::get_system_controls_quick();
                    (c.volume, c.muted)
                });
                let layouts = (bits & chips::BIT_KEYBOARD != 0).then(crate::keyboard::layouts_now);
                // The status chip: the network every other tick, the battery every tenth.
                let net = (bits & chips::BIT_STATUS != 0 && tick % 2 == 0).then(crate::network::quick_net);
                let battery = (bits & chips::BIT_STATUS != 0 && tick % 10 == 0).then(crate::sysmon::battery_now);
                let events = (bits & chips::BIT_CALENDAR != 0 && tick % 25 == 0)
                    .then(|| crate::commands::list_events(app.state()).unwrap_or_default());
                let media = if tick % 2 == 0 {
                    Some(crate::system_control::media_cached(Duration::from_millis(2500)))
                } else {
                    None
                };
                // what you use lately (apps, songs), for the Hub's Tasks and Music pages
                if let Some(a) = &apps {
                    crate::recent::note_apps(&app, a);
                }
                if let Some(m) = &media {
                    crate::recent::note_song(&app, m.as_ref());
                }
                let fullscreen = fullscreen_in_front();
                if let Some(m) = &media {
                    crate::lyric_desk::watch(m.as_ref(), fullscreen);
                    // (our own Music window filling the screen is no reason to stay awake)
                    crate::lyric_screen::watch(&app, m.as_ref(), fullscreen && !crate::native_hub::covers_screen());
                }
                // The shelf changes rarely (and the bar refreshes it after its own edits).
                let shelf = if tick % 5 == 0 { Some(read_shelf(&app)) } else { None };
                if let Ok(mut s) = slot.lock() {
                    if shelf.is_some() {
                        s.shelf = shelf;
                    }
                    if stats.is_some() {
                        s.stats = stats;
                    }
                    if volume.is_some() {
                        s.volume = volume;
                    }
                    if layouts.is_some() {
                        s.layouts = layouts;
                    }
                    if net.is_some() {
                        s.net = net;
                    }
                    if game.is_some() {
                        s.game = game;
                    }
                    if battery.is_some() {
                        s.battery = battery;
                    }
                    if events.is_some() {
                        s.events = events;
                    }
                    if tray.is_some() {
                        s.tray = tray;
                    }
                    s.apps = apps.or(s.apps.take());
                    if media.is_some() {
                        s.media = media;
                    }
                    s.fullscreen = fullscreen;
                }
                post(WM_APP_DATA);
                tick = tick.wrapping_add(1);
                // running out of RAM: the island says so (every ~6 s; not over a game or video)
                if tick % 5 == 0 && !fullscreen {
                    crate::memory::watch_low();
                }
                // background apps set to close by themselves (every minute)
                if tick % 50 == 0 && !fullscreen {
                    crate::background::tidy(&app);
                    crate::background::tell_momo(&app);
                }
                // see-through apps: their newly opened windows too (every few seconds)
                if tick % 2 == 0 {
                    crate::seethrough::keep_applied(&app);
                }
                std::thread::sleep(Duration::from_millis(1200));
            }
        });
    }

    // —— The bar ——

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Hit {
        None,
        Start,
        App(usize),
        Music,
        Prev,
        Play,
        Next,
        Clock,
        Line,
        Shelf,
        /// The Recycle Bin.
        Trash,
        Search,
        Calendar,
        System,
        Volume,
        Tray,
        Keyboard,
        Status,
        /// A live chip, by its place in the list.
        Live(usize),
    }

    struct AppItem {
        id: String,
        exe: String,
        launch: Option<String>,
        icon: Option<String>,
        hwnds: Vec<i64>,
        titles: Vec<String>,
        focused_hwnd: Option<i64>,
        focused: bool,
        minimized: bool,
        running: bool,
        scale: f32,
    }

    #[derive(Default)]
    struct Rects {
        start: D2D_RECT_F,
        apps: Vec<D2D_RECT_F>,
        sep: Option<D2D_RECT_F>,
        music: Option<D2D_RECT_F>,
        shelf: Option<D2D_RECT_F>,
        trash: Option<D2D_RECT_F>,
        search: Option<D2D_RECT_F>,
        calendar: Option<D2D_RECT_F>,
        system: Option<D2D_RECT_F>,
        volume: Option<D2D_RECT_F>,
        tray: Option<D2D_RECT_F>,
        keyboard: Option<D2D_RECT_F>,
        status: Option<D2D_RECT_F>,
        /// Live chips (their values are in the bar's `live_vals`).
        live: Vec<D2D_RECT_F>,
        prev: D2D_RECT_F,
        play: D2D_RECT_F,
        next: D2D_RECT_F,
        clock: D2D_RECT_F,
        line: D2D_RECT_F,
        width: f32,
    }

    fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    fn center(r: &D2D_RECT_F) -> (f32, f32) {
        ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
    }

    struct Bar {
        app: AppHandle,
        hwnd: HWND,
        edge: HWND,
        gfx: Gfx,
        layer: Layer,
        m: Metrics,
        th: Theme,
        prefs: Prefs,
        popover: Option<Popover>,
        hook: Option<HHOOK>,
        shelf: Vec<ShelfEntry>,
        dropping: bool,
        /// Files being dragged are over the Recycle Bin.
        trash_drop: bool,
        /// The Recycle Bin: (items, bytes), and when it was last read.
        trash: (u64, u64),
        trash_at: Instant,
        /// The Recycle Bin's lid: 0 shut … 1 wide open.
        trash_lid: f32,
        /// A Recycle Bin animation playing: (1 = something went in, 2 = emptied, since).
        trash_fx: Option<(u8, Instant)>,
        /// What was just dropped on the bin: the first file's icon and how many files.
        trash_drop_icon: Option<(Option<ID2D1Bitmap1>, usize)>,
        /// When files were last dropped on it (the next read of the bin is not a new gulp).
        trash_dropped_at: Option<Instant>,
        note: Option<(String, Instant)>,
        drop_target: Option<windows::Win32::System::Ole::IDropTarget>,
        /// The app icon under the pointer and since when (a preview opens after a moment).
        hover_since: Option<(usize, Instant)>,
        /// The app whose preview is open.
        preview_app: Option<String>,
        /// Close the preview at this time unless the pointer comes back to it or its icon.
        preview_grace: Option<Instant>,
        /// A click on this app hides its preview until the pointer leaves the icon.
        preview_quiet: Option<usize>,
        stats: Option<crate::sysmon::SystemStats>,
        cpu_history: Vec<f32>,
        volume: Option<(f32, bool)>,
        net: Option<crate::network::NetQuick>,
        battery: (Option<f32>, Option<u64>, Option<bool>),
        conn: Option<crate::network::ConnectivitySnapshot>,
        brightness: Option<u8>,
        /// Quick settings tiles still being switched (bit per tile).
        quick_busy: u32,
        /// Sound outputs and other Bluetooth devices (read when the sound or quick card opens).
        outputs: Vec<crate::audio_out::Output>,
        bt_others: Vec<crate::bluetooth::BtDevice>,
        /// The game being played, and since when.
        game: Option<crate::game::GameInfo>,
        game_since: Option<Instant>,
        /// when Momo was last told that one is on
        game_told: Option<Instant>,
        ram_busy: bool,
        ram_note: Option<String>,
        layouts: Option<crate::keyboard::KeyboardLayouts>,
        events: Vec<crate::models::EventItem>,
        /// The first brightness event (sent right away on registering) has come.
        brightness_seen: bool,
        tray: Vec<crate::taskbar_apps::DockTrayIcon>,
        search_hits: Vec<crate::app_search::AppHit>,
        /// Start menu: your apps (name, path, type) and their folders with icons ready to draw.
        start_apps: Vec<crate::desktop_icons::InstalledApp>,
        start_groups: Vec<StartGroup>,
        start_loading: bool,
        /// Live chips' current icon and text, in the order of prefs.live.
        live_vals: Vec<(&'static str, String)>,
        live_ids: Vec<String>,
        /// Taskbar settings: showing the list of live chips to add.
        settings_adding: bool,
        /// The wallpaper, blurred, for the cards' frosted glass (loaded once, by path).
        wall: Option<(String, Option<ID2D1Bitmap1>)>,
        wall_checked: Option<Instant>,
        clear: clear::Clear,
        /// Start menu icons already decoded (by app path), and when the list was last read.
        start_icons: std::collections::HashMap<String, Option<ID2D1Bitmap1>>,
        start_read: Option<Instant>,
        search_selected: usize,
        search_armed: Option<usize>,
        search_seq: u64,
        /// What the search lists now: made when something changes, not for every picture.
        search_list: Vec<chips::SearchItem>,
        /// No app hits for this text yet; Enter pressed meanwhile waits for them.
        search_waiting: bool,
        search_enter: bool,
        /// Where the mouse was at the last key: rows moving under a still mouse choose nothing.
        search_mouse: (i32, i32),
        /// The window that had the keyboard before a popover's text field took it.
        focus_return: isize,
        scale: f32,
        mon: RECT,
        /// "follow": the screen the pointer rested on, and how many ticks it has been elsewhere.
        follow_mon: isize,
        follow_wait: u8,
        /// When memory was last handed back, and when the bar started.
        trimmed: Option<Instant>,
        started: Instant,
        /// The contents' own picture (see `render`), and when/at what size it was drawn.
        content: Option<crate::native_bar::gfx::ChildLayer>,
        content_drawn: Option<(Instant, u32, u32)>,
        apps: Vec<AppItem>,
        media: Option<MediaSessionInfo>,
        media_at: Instant,
        icons: HashMap<u64, Option<ID2D1Bitmap1>>,
        cover: Option<(u64, Option<ID2D1Bitmap1>)>,
        rects: Rects,
        pointer: Option<(f32, f32)>,
        hover: Hit,
        pressed: Hit,
        tracking: bool,
        shown: bool,
        reveal: f32,
        tween: Option<Tween>,
        auto_hide: bool,
        fullscreen: bool,
        hide_at: Option<Instant>,
        /// The bar stays down until the island's hello is over.
        intro_until: Option<Instant>,
        badge: Option<(Hit, String, Instant)>,
        hover_mix: HashMap<u8, f32>,
        last: Instant,
        moving: bool,
        data: Arc<Mutex<Snapshot>>,
        last_wheel: Instant,
        clock: (String, String),
        placed: Option<(i32, i32, i32, i32)>,
        visible: bool,
        island: Option<island::Island>,
        glow: Option<glow::Glow>,
        /// The liquid bulge under the pointer: position and height, each a spring.
        bulge_x: f32,
        bulge_xv: f32,
        bulge_a: f32,
        bulge_av: f32,
        /// The music wave: how far it swells (follows the sound level) and its clock.
        wave_a: f32,
        wave_t: f32,
        /// Beats running out from the music chip: (when, strength), see bulge.rs.
        wave_beats: Vec<(f32, f32)>,
        /// Running average of the level (to hear beats against) and the last beat time.
        wave_avg: f32,
        wave_last_beat: f32,
        /// Which of the Christmas lights are out now: the next ones at every step.
        lights_step: u32,
        /// When a music app was last playing: a song after a silence opens Music.
        song_at: Option<Instant>,
        /// The last note of `mem_tick` (testing).
        mem_at: u64,
        lights_at: Instant,
        /// The crest's flash on a beat (0..1, fades).
        wave_flash: f32,
        /// When the click-through outline was last handed to Windows (see bulge.rs).
        region_at: Option<Instant>,
        /// A fingerprint of what the bar shows: new data only redraws it when this changes.
        drawn_sig: u64,
        /// The only thing moving is the music (wave, glow): 30 frames a second is enough.
        wave_only: bool,
        /// The loudest level lately (falls slowly): the wave measures the music against
        /// it, so quiet and loud songs both use the wave's whole range.
        /// The level, quickly smoothed (no flicker, but no lag you can see).
        wave_level: f32,
        region_key: Option<(i32, i32, i32, i32)>,
        /// An app being pulled up off the bar onto the desktop, and its ghost.
        drag_out: Option<dragout::DragOut>,
        ghost: Option<dragout::Ghost>,
        /// Pinned apps pulled out of the bar (their shortcut paths, lower case).
        removed: std::collections::HashSet<String>,
        /// What Momo has pushed: how far it is from its place (down is more), and how fast it goes.
        sway: HashMap<String, (f32, f32)>,
        /// The icons he has.
        lent: Vec<String>,
    }

    fn hit_key(hit: Hit) -> u8 {
        match hit {
            Hit::None => 0,
            Hit::Start => 1,
            Hit::App(_) => 2,
            Hit::Music => 3,
            Hit::Prev => 4,
            Hit::Play => 5,
            Hit::Next => 6,
            Hit::Clock => 7,
            Hit::Line => 8,
            Hit::Shelf => 9,
            Hit::Search => 10,
            Hit::Calendar => 11,
            Hit::System => 12,
            Hit::Volume => 13,
            Hit::Tray => 14,
            Hit::Keyboard => 15,
            Hit::Status => 16,
            Hit::Trash => 17,
            Hit::Live(i) => 40u8.saturating_add(i as u8),
        }
    }

    impl Bar {
        fn monitor(&mut self) {
            unsafe {
                let mon = self.target_monitor();
                let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(mon, &mut info).as_bool() {
                    self.mon = info.rcMonitor;
                }
                // the scale of the screen it's going to (it may differ from the one it's on)
                let (mut dx, mut dy) = (0u32, 0u32);
                let _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(mon, windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let dpi = if dx > 0 { dx } else { GetDpiForWindow(self.hwnd) };
                self.scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
                crate::menubar::set_bar_monitor(&self.app, self.mon.left, self.mon.top, self.mon.right, self.mon.bottom);
            }
        }

        /// Every minute while the bar is still (no panel open, nothing animating), and once
        /// soon after start, hand unused memory back (see `gfx::trim`).
        fn idle_trim(&mut self) {
            let due = match self.trimmed {
                None => self.started.elapsed() > Duration::from_secs(25),
                Some(t) => t.elapsed() > Duration::from_secs(60),
            };
            if due {
                self.trimmed = Some(Instant::now());
                if self.popover.is_none() && !self.moving {
                    std::thread::spawn(crate::native_bar::gfx::trim);
                } else {
                    // music animating: at least drop Direct2D's cached images
                    std::thread::spawn(crate::native_bar::gfx::clear_cache);
                }
            }
        }

        fn prefs_live_gpu(&self) -> bool {
            let p = parse_prefs(setting(&self.app, "dock_always"), setting(&self.app, "dock_bar_prefs"));
            p.live.iter().any(|c| c.starts_with("sys.gpu") || c == "sys.vram")
        }

        /// The notification centre, above the right end of the bar (or closes it).
        fn open_notifications(&mut self) {
            if self.popover.as_ref().is_some_and(|p| p.kind == Kind::Notifications && p.closing.is_none()) {
                self.close_popover();
                return;
            }
            let w = self.rects.width;
            let anchor = D2D_RECT_F { left: w - 2.0, top: 0.0, right: w, bottom: 1.0 };
            self.open_popover(Kind::Notifications, anchor, 0);
            self.refresh_notifications();
        }

        /// Reads the notifications again (off this thread), then repaints the centre.
        fn refresh_notifications(&self) {
            let h = self.hwnd.0 as isize;
            std::thread::spawn(move || {
                let _ = crate::system_notifications::notifications_cached(Duration::from_secs(2));
                unsafe {
                    let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP_NOTIFS, WPARAM(0), LPARAM(0));
                }
            });
        }

        fn notif_action(&mut self, action: Action) {
            // test mode shows made-up notifications: never touch real ones
            if std::env::var("LUCENT_PROBE_NOTIF").is_ok_and(|v| v == "1") {
                return;
            }
            let groups: Vec<_> = crate::system_notifications::peek().map(|s| s.badges.into_iter().filter(|b| b.count > 0).collect()).unwrap_or_default();
            let clear = |b: &crate::system_notifications::SystemNotificationBadge, ids: Vec<u32>| {
                let id = b.app_id.clone();
                std::thread::spawn(move || {
                    let _ = crate::system_notifications::clear_system_app_notifications(id, ids);
                });
            };
            match action {
                Action::NotifOpen(g, i) => {
                    if let Some(b) = groups.get(g) {
                        crate::system_notifications::open_app(&b.app_id);
                        let id = b.recent.get(i).map(|t| t.id).or_else(|| b.notification_ids.first().copied());
                        if let Some(id) = id {
                            clear(b, vec![id]);
                        }
                    }
                    self.close_popover();
                    return;
                }
                Action::NotifClear(g) => {
                    if let Some(b) = groups.get(g) {
                        clear(b, b.notification_ids.clone());
                    }
                }
                Action::NotifClearAll => {
                    for b in &groups {
                        clear(b, b.notification_ids.clone());
                    }
                }
                Action::NotifAccess => {
                    std::thread::spawn(|| {
                        let _ = crate::system_notifications::request_system_notification_access();
                    });
                }
                _ => {}
            }
            // read again a moment later, so the cleared ones go away
            let h = self.hwnd.0 as isize;
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(400));
                let _ = crate::system_notifications::notifications_cached(Duration::ZERO);
                unsafe {
                    let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP_NOTIFS, WPARAM(0), LPARAM(0));
                }
            });
        }

        /// (Re)registers every shortcut from the settings.
        fn register_shortcuts(&self) {
            use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS};
            if self.hwnd.is_invalid() {
                return;
            }
            for (i, (id, _, _)) in crate::shortcuts::ACTIONS.iter().enumerate() {
                let hk = HOTKEY_BASE + i as i32;
                unsafe {
                    let _ = UnregisterHotKey(Some(self.hwnd), hk);
                    let taken = match crate::shortcuts::parse(&crate::shortcuts::get(&self.app, id)) {
                        Some((mods, vk)) => RegisterHotKey(Some(self.hwnd), hk, HOT_KEY_MODIFIERS(mods), vk).is_err(),
                        None => false,
                    };
                    crate::shortcuts::set_taken(id, taken);
                }
            }
        }

        /// The screen the taskbar belongs on: the main one, the one the pointer rests on
        /// ("follow"), or a chosen one ("1", "2"…, left to right).
        unsafe fn target_monitor(&self) -> windows::Win32::Graphics::Gdi::HMONITOR {
            use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, MonitorFromPoint, HDC, HMONITOR};
            let primary = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            match self.prefs.screen.as_str() {
                "follow" => {
                    if self.follow_mon != 0 {
                        HMONITOR(self.follow_mon as *mut _)
                    } else {
                        primary
                    }
                }
                n if n.parse::<usize>().is_ok() => {
                    unsafe extern "system" fn each(m: HMONITOR, _: HDC, r: *mut RECT, lp: LPARAM) -> windows::core::BOOL {
                        let v = &mut *(lp.0 as *mut Vec<(i32, HMONITOR)>);
                        v.push(((*r).left, m));
                        windows::core::BOOL(1)
                    }
                    let mut all: Vec<(i32, HMONITOR)> = Vec::new();
                    let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize));
                    all.sort_by_key(|(l, _)| *l);
                    let i = n.parse::<usize>().unwrap_or(1).saturating_sub(1);
                    all.get(i).map(|(_, m)| *m).unwrap_or(primary)
                }
                _ => primary,
            }
        }

        /// While the search field is open, Momo (the pet app) may come and sit on it.
        fn momo_perch(&mut self) {
            static SENT: Mutex<Option<[i32; 4]>> = Mutex::new(None);
            let now = self.popover.as_ref().filter(|p| matches!(p.kind, Kind::Search | Kind::Start) && p.closing.is_none()).and_then(|p| unsafe {
                let mut r = RECT::default();
                GetWindowRect(p.hwnd, &mut r).ok()?;
                let m = (crate::native_bar::imp::popover::MARGIN * self.scale).round() as i32;
                Some([r.left + m, r.top + m, r.right - m, r.bottom - m])
            });
            let Ok(mut sent) = SENT.lock() else { return };
            if *sent != now {
                *sent = now;
                crate::momo_link::search_field(now);
            }
        }

        /// What is on the bar, for Momo: while it shows and nothing is open on it.
        fn momo_bar(&mut self) {
            if super::lent() != self.lent {
                self.moving = true; // (he had it too long)
            }
            let s = self.scale;
            let (left, top) = self.placed.map_or((0, 0), |p| (p.0, p.1));
            let at = |r: &D2D_RECT_F| [left + (r.left * s) as i32, top + (r.top * s) as i32, left + (r.right * s) as i32, top + (r.bottom * s) as i32];
            let mut all: Vec<([i32; 4], (String, String))> = Vec::new();
            if self.visible && self.reveal > 0.99 && !self.fullscreen && self.drag_out.is_none() {
                // (the glass itself first: its upper edge is their floor)
                all.push(([left, top, left + self.size_px().0, top + self.size_px().1], ("glass".into(), String::new())));
                all.extend(self.apps.iter().zip(&self.rects.apps).filter(|(a, _)| a.icon.is_some()).map(|(a, r)| (at(r), ("app".into(), a.id.clone()))));
                all.push((at(&self.rects.start), ("start".into(), String::new())));
                all.extend(self.rects.trash.iter().map(|r| (at(r), ("bin".into(), String::new()))));
                all.extend(self.rects.music.iter().map(|r| (at(r), ("music".into(), String::new()))));
                if let Some((w, h)) = self.island.as_ref().and_then(|i| i.spot()) {
                    // (it hangs from the middle of the top)
                    let (cx, half) = ((self.mon.left + self.mon.right) / 2, (w * s / 2.0) as i32);
                    all.push(([cx - half, self.mon.top, cx + half, self.mon.top + (h * s) as i32], ("island".into(), String::new())));
                }
            }
            let (rects, what): (Vec<_>, Vec<_>) = all.into_iter().unzip();
            crate::momo_link::bar(&rects, &what);
        }

        /// What he pushed gives way and swings back; true while it does.
        fn momo_step(&mut self, dt: f32) -> bool {
            self.lent = super::lent();
            if let Ok(mut p) = super::PICTURE.lock() {
                if let Some(id) = p.0.take() {
                    // (one that has none, or is gone: nothing comes)
                    p.1 = self.apps.iter().find(|a| a.id == id).and_then(|a| a.icon.clone());
                }
            }
            for (kind, id, push) in super::NUDGES.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default() {
                match kind.as_str() {
                    "app" => self.sway.entry(id).or_default().1 += if push < 0.0 { 420.0 } else { 150.0 } * push,
                    "start" | "music" => self.sway.entry(format!("*{kind}")).or_default().1 += 130.0 * push,
                    // something light falls in (nothing is thrown away)
                    "bin" => {
                        if self.trash_fx.is_none() {
                            self.trash_fx = Some((1, Instant::now()));
                        }
                    }
                    "bin_rim" => self.sway.entry("*bin".into()).or_default().1 += 130.0 * push,
                    "island" => {
                        if let Some(i) = self.island.as_mut() {
                            i.pushed(push);
                        }
                    }
                    _ => {}
                }
            }
            self.sway.retain(|_, (x, v)| {
                for _ in 0..4 {
                    *v += (-520.0 * *x - 13.0 * *v) * dt / 4.0;
                    *x += *v * dt / 4.0;
                }
                // (it stays on the glass)
                *x = x.clamp(-14.0, 5.5);
                x.abs() > 0.05 || v.abs() > 1.5
            });
            !self.sway.is_empty()
        }

        fn swayed(&self, what: &str) -> f32 {
            self.sway.get(what).map_or(0.0, |s| s.0)
        }

        /// Draws one thing of the bar where Momo has pushed it.
        fn pushed(&mut self, dc: &ID2D1DeviceContext, what: &str, paint: fn(&mut Bar, &ID2D1DeviceContext)) {
            let y = self.swayed(what);
            if y == 0.0 {
                return paint(self, dc);
            }
            unsafe {
                let mut base = windows_numerics::Matrix3x2::default();
                dc.GetTransform(&mut base);
                dc.SetTransform(&(windows_numerics::Matrix3x2::translation(0.0, y) * base));
                paint(self, dc);
                dc.SetTransform(&base);
            }
        }

        /// "follow": the pointer rested a second on another screen: the bar moves there.
        fn follow_pointer(&mut self) {
            if self.prefs.screen != "follow" || self.popover.is_some() || self.dropping {
                return;
            }
            unsafe {
                use windows::Win32::Graphics::Gdi::MonitorFromPoint;
                let mut p = POINT::default();
                if windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p).is_err() || windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x01) < 0 {
                    return;
                }
                let m = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY).0 as isize;
                let current = if self.follow_mon != 0 { self.follow_mon } else { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY).0 as isize };
                if m == current {
                    self.follow_wait = 0;
                    return;
                }
                self.follow_wait += 1;
                if self.follow_wait >= 2 {
                    self.follow_wait = 0;
                    self.follow_mon = m;
                    self.monitor();
                    self.layout();
                    self.moving = true;
                }
            }
        }

        fn reload_settings(&mut self) {
            let screen_was = self.prefs.screen.clone();
            GPU_CHIPS.store(self.prefs_live_gpu(), Ordering::SeqCst);
            if let Some(ms) = setting(&self.app, "bars_offset").and_then(|v| v.trim_matches('"').parse::<i32>().ok()) {
                crate::spectrum::OFFSET_MS.store(ms, Ordering::SeqCst);
            }
            self.prefs = parse_prefs(setting(&self.app, "dock_always"), setting(&self.app, "dock_bar_prefs"));
            super::overview::set_corners(&self.prefs.corners);
            self.register_shortcuts();
            if self.prefs.screen != screen_was && !self.hwnd.is_invalid() {
                self.follow_mon = 0;
                self.monitor();
            }
            self.auto_hide = self.prefs.auto_hide;
            self.m = metrics(&self.prefs.size);
            self.th = if self.prefs.theme == "glass" { clear_glass(self.clear.pale(clear::BAR)) } else { theme(&self.prefs.theme) };
            let c = self.prefs.chips;
            let bits = (if c.system { chips::BIT_SYSTEM } else { 0 })
                | (if c.volume { chips::BIT_VOLUME } else { 0 })
                | (if c.keyboard { chips::BIT_KEYBOARD } else { 0 })
                | (if c.calendar { chips::BIT_CALENDAR } else { 0 })
                | (if c.status { chips::BIT_STATUS | chips::BIT_VOLUME } else { 0 });
            self.island_reload();
            self.live_vals.clear();
            self.refresh_live();
            let was = chips::CHIP_BITS.swap(bits, Ordering::SeqCst);
            if bits & !was & chips::BIT_CALENDAR != 0 {
                // Calendar just switched on: read events now rather than in 30 s.
                let (app, slot) = (self.app.clone(), self.data.clone());
                std::thread::spawn(move || chips::refresh_events(app, slot));
            }
            self.layout();
            self.placed = None;
            if !self.auto_hide && !self.intro_until.is_some_and(|t| Instant::now() < t) {
                self.set_shown(true);
            }
            self.moving = true;
        }

        /// Lays the bar out, never wider than the screen: when everything doesn't fit
        /// (many open apps, many live chips), the last app icons are left off.
        fn layout(&mut self) {
            let mon_w = (self.mon.right - self.mon.left) as f32 / self.scale.max(0.5);
            let max_w = if mon_w > 200.0 { mon_w - 24.0 } else { f32::MAX };
            let mut cap = self.apps.len();
            loop {
                let r = self.layout_with(cap);
                if r.width <= max_w || cap == 0 {
                    self.rects = r;
                    break;
                }
                let per = (self.m.slot + self.m.app_gap).max(1.0);
                let over = ((r.width - max_w) / per).ceil().max(1.0) as usize;
                cap = cap.saturating_sub(over);
            }
        }

        fn layout_with(&mut self, cap: usize) -> Rects {
            let mut r = Rects::default();
            let mut x = self.m.padx;
            r.start = rect(x, (self.m.h - self.m.start) / 2.0, self.m.start, self.m.start);
            x += self.m.start + self.m.gap;
            for _ in self.apps.iter().take(cap) {
                r.apps.push(rect(x, self.m.pad, self.m.slot, self.m.tile));
                x += self.m.slot + self.m.app_gap;
            }
            if cap > 0 {
                x += self.m.gap - self.m.app_gap;
                r.sep = Some(rect(x, self.m.h * 0.225, 1.0, self.m.h * 0.55));
                x += 1.0 + self.m.gap;
            }
            if !self.shelf.is_empty() || self.dropping {
                r.shelf = Some(rect(x, self.m.pad, self.m.shelf_w, self.m.tile));
                x += self.m.shelf_w + self.m.gap;
            }
            // the Recycle Bin, like the end of a Mac dock
            r.trash = Some(rect(x, self.m.pad, self.m.tile, self.m.tile));
            x += self.m.tile + self.m.gap;
            // (while the player floats on its own, the bar leaves its chip out)
            if self.media.is_some() && self.prefs.chips.music && !crate::notch_native::mini_is_open() {
                let m = rect(x, self.m.pad, self.m.music_w, self.m.tile);
                let cy = self.m.pad + self.m.tile / 2.0 - 3.0;
                r.next = rect(m.right - 12.0 - 26.0, cy - 13.0, 26.0, 26.0);
                r.play = rect(r.next.left - 30.0, cy - 13.0, 26.0, 26.0);
                r.prev = rect(r.play.left - 30.0, cy - 13.0, 26.0, 26.0);
                r.music = Some(m);
                x += self.m.music_w + self.m.gap;
            }
            x = self.layout_chips(x, &mut r);
            if self.prefs.clock {
                let (time, date) = self.clock.clone();
                let (f, fs) = (self.m.font + 1.0, self.m.font_small);
                let tw = self.gfx.text_width(&time, f, 700).max(self.gfx.text_width(&date, fs, 400));
                let cw = (tw + 28.0).max(self.m.tile * 2.2);
                r.clock = rect(x, self.m.pad, cw, self.m.tile);
                x += cw + 2.0;
            } else {
                // No clock: an empty rect that nothing hits or draws.
                r.clock = rect(x, self.m.pad, 0.0, 0.0);
            }
            r.line = rect(x, self.m.pad, self.m.line_w, self.m.tile);
            x += self.m.line_w + self.m.padx * 0.6;
            r.width = x;
            r
        }

        fn size_px(&self) -> (i32, i32) {
            ((self.rects.width * self.scale).ceil() as i32, (self.m.h * self.scale).ceil() as i32)
        }

        /// Puts the window where `reveal` says: from just below the screen to its place.
        fn place(&mut self) {
            let (w, h) = self.size_px();
            let mw = self.mon.right - self.mon.left;
            let left = self.mon.left + (mw - w) / 2;
            let shown_top = self.mon.bottom - ((self.m.h + self.m.offset) * self.scale).round() as i32;
            let hidden_top = self.mon.bottom + 6;
            let eased = self.reveal;
            let top = hidden_top + ((shown_top - hidden_top) as f32 * eased).round() as i32;
            let want_visible = self.reveal > 0.001 && !SUSPEND.load(Ordering::SeqCst);
            let pos = (left, top, w, h);
            // Always shown: keep its strip, so maximized windows stop above the bar
            // (like the macOS Dock). Auto-hiding or under a full-screen app: no strip.
            let keep = if !self.auto_hide && !self.fullscreen && !crate::game_mode::active() && !SUSPEND.load(Ordering::SeqCst) {
                (self.m.h + self.m.offset + 6.0).round() as i32
            } else {
                0
            };
            crate::menubar::reserve_bottom(&self.app, keep);
            // Publish where the glass is (its top edge is ground a desktop pet can stand on).
            let s = self.scale;
            super::set_geometry(Some(super::BarGeom {
                left,
                top,
                width: w,
                reveal: if want_visible { self.reveal } else { 0.0 },
                music: self.rects.music.map(|m| (left + (m.left * s) as i32, left + (m.right * s) as i32)),
            }));
            // Each app icon on screen, for windows growing out of / into it (genie.rs).
            if want_visible {
                let icons = self
                    .apps
                    .iter()
                    .zip(self.rects.apps.iter())
                    .map(|(a, r)| super::genie::Icon {
                        hwnds: a.hwnds.iter().map(|h| *h as isize).collect(),
                        exe: a.exe.clone(),
                        rect: RECT {
                            left: left + (r.left * s) as i32,
                            top: top + (r.top * s) as i32,
                            right: left + (r.right * s) as i32,
                            bottom: top + (r.bottom * s) as i32,
                        },
                    })
                    .collect();
                super::genie::publish(self.hwnd.0 as isize, icons);
            } else {
                super::genie::publish(self.hwnd.0 as isize, Vec::new());
            }
            // The window reaches above the glass for the bulge (see bulge.rs).
            let head = self.head_px();
            self.bulge_region(w, h + head);
            unsafe {
                if want_visible {
                    if self.placed != Some(pos) || !self.visible {
                        let mut flags = SWP_NOACTIVATE;
                        if self.visible {
                            flags |= SWP_NOZORDER;
                        } else {
                            flags |= SWP_SHOWWINDOW;
                        }
                        let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), left, top - head, w, h + head, flags);
                        if !self.visible {
                            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                        }
                        if !self.visible {
                            post(clear::WM_APP_WINDOWS);
                        }
                        self.visible = true;
                        self.placed = Some(pos);
                    }
                } else if self.visible {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    self.visible = false;
                }
                // The wake strip: the last pixels at the bottom edge under the bar.
                let edge_on = (self.auto_hide || self.fullscreen || crate::game_mode::active()) && !SUSPEND.load(Ordering::SeqCst);
                if edge_on {
                    let _ = SetWindowPos(self.edge, Some(HWND_TOPMOST), left, self.mon.bottom - 2, w, 2, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                } else {
                    let _ = ShowWindow(self.edge, SW_HIDE);
                }
            }
            self.layer.set_opacity((self.reveal * 1.6).min(1.0));
        }

        fn set_shown(&mut self, shown: bool) {
            if self.shown == shown {
                match &self.tween {
                    // Already on its way: restarting it every frame would keep it
                    // at its first step, half shown.
                    Some(_) => return,
                    None if shown && self.reveal >= 1.0 => return,
                    None if !shown && self.reveal <= 0.0 => return,
                    None => {}
                }
            }
            self.shown = shown;
            self.tween = Some(if shown {
                // Rises with a small overshoot.
                Tween { from: self.reveal, to: 1.0, start: Instant::now(), dur: 0.46, curve: (0.22, 1.18, 0.36, 1.0) }
            } else {
                // Drops away quickly.
                Tween { from: self.reveal, to: 0.0, start: Instant::now(), dur: 0.26, curve: (0.4, 0.0, 1.0, 1.0) }
            });
            self.moving = true;
        }

        fn wants_up(&self) -> bool {
            if SUSPEND.load(Ordering::SeqCst) {
                return false;
            }
            if HOLD.load(Ordering::SeqCst) || self.pointer.is_some() || self.popover.is_some() {
                return true;
            }
            if self.fullscreen {
                return false;
            }
            // A game is on: the bar keeps out of the way (the bottom edge still brings it up).
            if crate::game_mode::active() {
                return false;
            }
            // Desktop mode just started: the notch says hello first, then the bar rises.
            if self.intro_until.is_some_and(|t| Instant::now() < t) {
                return false;
            }
            !self.auto_hide || super::stays() || self.shown && self.at_edge()
        }

        /// The pointer rests on the bottom edge, where it called the bar.
        fn at_edge(&self) -> bool {
            let mut p = POINT::default();
            let Some((left, _, w, _)) = self.placed else { return false };
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) }.is_ok() && p.y >= self.mon.bottom - 2 && p.y < self.mon.bottom && p.x >= left && p.x < left + w
        }

        fn update_visibility(&mut self) {
            let up = self.wants_up();
            if up {
                self.hide_at = None;
                self.set_shown(true);
            } else if self.shown {
                let at = *self.hide_at.get_or_insert(Instant::now() + Duration::from_millis(650));
                if Instant::now() >= at {
                    self.hide_at = None;
                    self.set_shown(false);
                }
            } else {
                // (hidden already, by something else: nothing to wait for)
                self.hide_at = None;
            }
        }

        fn apply_snapshot(&mut self) {
            let snap = {
                let Ok(mut s) = self.data.lock() else { return };
                Snapshot {
                    apps: s.apps.take(),
                    media: s.media.take(),
                    fullscreen: s.fullscreen,
                    shelf: s.shelf.take(),
                    stats: s.stats.take(),
                    volume: s.volume.take(),
                    layouts: s.layouts.take(),
                    events: s.events.take(),
                    tray: s.tray.take(),
                    net: s.net.take(),
                    battery: s.battery.take(),
                    conn: s.conn.take(),
                    brightness: s.brightness.take(),
                    quick_done: std::mem::take(&mut s.quick_done),
                    game: s.game.take(),
                    ram: s.ram.take(),
                }
            };
            if let Some(r) = snap.ram {
                self.ram_busy = false;
                let gb = |b: u64| b as f64 / 1024f64.powi(3);
                self.ram_note = Some(if r.freed >= 32 * 1024 * 1024 {
                    format!("Freed {:.1} GB · {:.1} GB free now", gb(r.freed), gb(r.available))
                } else {
                    format!("Already lean · {:.1} GB free", gb(r.available))
                });
                // Show the new memory use straight away.
                let app = self.app.clone();
                let slot = self.data.clone();
                std::thread::spawn(move || {
                    let stats = crate::sysmon::get_system_stats(app.state());
                    if let Ok(mut s) = slot.lock() {
                        s.stats = Some(stats);
                    }
                    post(WM_APP_DATA);
                });
            }
            if let Some(g) = snap.game {
                self.set_game(g);
            }
            if let Some(n) = snap.net {
                self.net = Some(n);
            }
            if let Some(b) = snap.battery {
                let had = self.battery.0.is_some();
                self.battery = b;
                if had != self.battery.0.is_some() {
                    self.layout();
                }
            }
            if let Some(c) = snap.conn {
                self.conn = Some(c);
                // the networks arrived: the open card grows to list them
                if self.popover.as_ref().is_some_and(|p| p.kind == Kind::Quick) {
                    let rows = self.quick_rows();
                    if let Some(p) = self.popover.as_mut() {
                        p.set_rows(rows);
                    }
                }
            }
            self.quick_busy &= !snap.quick_done;
            if let Some(b) = snap.brightness {
                let dragging = self.popover.as_ref().is_some_and(|p| p.dragging);
                if !dragging {
                    self.brightness = b;
                }
            }
            if let Some(stats) = snap.stats {
                self.cpu_history.push(stats.cpu_pct);
                if self.cpu_history.len() > 48 {
                    self.cpu_history.remove(0);
                }
                self.stats = Some(stats);
            }
            let dragging = self.popover.as_ref().is_some_and(|p| p.dragging);
            if let Some(v) = snap.volume {
                if !dragging {
                    self.volume = Some(v);
                }
            }
            if let Some(l) = snap.layouts {
                let before = self.layouts.as_ref().and_then(|x| x.current.as_ref()).map(|c| c.short.clone());
                let after = l.current.as_ref().map(|c| c.short.clone());
                self.layouts = Some(l);
                if before != after {
                    self.layout();
                }
            }
            if let Some(e) = snap.events {
                self.events = e;
            }
            if let Some(t) = snap.tray {
                if t.is_empty() != self.tray.is_empty() {
                    self.tray = t;
                    self.layout();
                } else {
                    self.tray = t;
                }
            }
            let mut relayout = false;
            if let Some(shelf) = snap.shelf {
                if shelf.is_empty() != self.shelf.is_empty() {
                    relayout = true;
                }
                self.shelf = shelf;
                let rows = self.shelf.len();
                if let Some(p) = self.popover.as_mut() {
                    p.set_rows(rows);
                }
                self.moving = true;
            }
            if let Some(mut apps) = snap.apps {
                // Apps pulled out of the bar stay out, unless they run.
                if !self.removed.is_empty() {
                    apps.retain(|a| !a.windows.is_empty() || !dragout::is_removed(&self.removed, a.launch_path.as_deref()));
                }
                let ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
                let same = ids.len() == self.apps.len() && ids.iter().zip(&self.apps).all(|(a, b)| *a == b.id);
                let old: HashMap<String, f32> = self.apps.iter().map(|a| (a.id.clone(), a.scale)).collect();
                self.apps = apps
                    .into_iter()
                    .map(|a| {
                        let focused_hwnd = a.windows.iter().find(|w| w.focused).map(|w| w.hwnd);
                        AppItem {
                            scale: old.get(&a.id).copied().unwrap_or(1.0),
                            running: !a.windows.is_empty(),
                            hwnds: a.windows.iter().map(|w| w.hwnd).collect(),
                            titles: a.windows.iter().map(|w| w.title.clone()).collect(),
                            focused_hwnd,
                            focused: a.focused,
                            minimized: a.minimized,
                            id: a.id,
                            exe: a.exe_name,
                            launch: a.launch_path,
                            icon: a.icon,
                        }
                    })
                    .collect();
                if !same {
                    relayout = true;
                    // An app that moves under the pointer must not stay "hovered".
                    self.hover = Hit::None;
                }
            }
            // the floating player came or went: the music chip leaves or comes back
            let wanted = self.prefs.chips.music && !crate::notch_native::mini_is_open();
            if wanted == self.rects.music.is_none() && self.media.is_some() {
                self.layout();
                self.moving = true;
            }
            if let Some(media) = snap.media {
                let had = self.media.is_some();
                let media = media.filter(|m| !m.title.trim().is_empty());
                if had != media.is_some() {
                    relayout = true;
                }
                self.media = media;
                MEDIA_PLAYING.store(self.media.as_ref().is_some_and(|m| m.playing), Ordering::SeqCst);
                match self.media.as_ref() {
                    Some(m) => crate::spotify_here::set_now(m.app.as_deref(), &m.title, m.playing),
                    None => crate::spotify_here::set_now(None, "", false),
                }
                if let Some(m) = self.media.as_ref() {
                    // each song gets its own tempo for the stand-in beat
                    let mut h = DefaultHasher::new();
                    m.title.hash(&mut h);
                    MEDIA_BPM.store(92 + (h.finish() % 38) as u32, Ordering::SeqCst);
                }
                self.media_at = Instant::now();
            }
            if snap.fullscreen != self.fullscreen {
                self.fullscreen = snap.fullscreen;
            }
            if relayout {
                self.layout();
            }
            self.update_visibility();
            self.place();
            // Most ticks bring nothing new to look at: redraw only when something shown changed.
            let sig = self.draw_sig();
            if relayout || sig != self.drawn_sig {
                self.drawn_sig = sig;
                self.render();
                if let Some(isl) = self.island.as_mut() {
                    isl.busy = true;
                }
            }
        }

        /// LUCENT_PROBE_MEM (testing): what the pictures weigh, every 3 s; with
        /// LUCENT_PROBE_PANELS also opens each panel once, and closes it again.
        fn mem_tick(&mut self) {
            if std::env::var_os("LUCENT_PROBE_MEM").is_none() {
                return;
            }
            let t = self.started.elapsed().as_secs();
            let panels = std::env::var_os("LUCENT_PROBE_PANELS").is_some();
            if panels {
                (self.auto_hide, self.fullscreen) = (false, false);
                self.set_shown(true);
            }
            if t % 3 != 0 || self.mem_at == t {
                return;
            }
            self.mem_at = t;
            let mut what = String::new();
            if std::env::var_os("LUCENT_PROBE_PANELS").is_some() && t >= 15 {
                let all = [Kind::Start, Kind::Search, Kind::Music, Kind::Calendar, Kind::System, Kind::Volume, Kind::Quick, Kind::Notifications, Kind::Settings];
                // "Start,System": those, over and over; "1": each once
                let asked = std::env::var("LUCENT_PROBE_PANELS").unwrap_or_default();
                let some: Vec<Kind> = all.iter().copied().filter(|k| asked.split(',').any(|a| a == format!("{k:?}"))).collect();
                let kinds: Vec<Kind> = if some.is_empty() { all.to_vec() } else { (0..12).map(|i| some[i % some.len()]).collect() };
                // (with LUCENT_PROBE_DEVICES they stay longer: what is connected is read first)
                let hold = if std::env::var_os("LUCENT_PROBE_DEVICES").is_some() { 9 } else { 3 };
                if (t - 15) % hold != 0 {
                    return;
                }
                let step = (t - 15) / hold;
                if asked == "tasks" {
                    use crate::native_hub::own_window::TASKS;
                    match step {
                        0 => TASKS.open_beside(&self.app),
                        5 => TASKS.leave(),
                        _ => {}
                    }
                    what = format!("open/closed step {step}");
                } else if asked == "big" {
                    use crate::native_hub::own_window::{MUSIC, TASKS};
                    let n = self.apps.iter().position(|a| !a.hwnds.is_empty());
                    let (name, act): (&str, Box<dyn Fn(&mut Self)>) = match step {
                        0 => ("preview", Box::new(move |b| if let Some(n) = n { b.open_preview(n) })),
                        2 => ("preview closed", Box::new(|b| b.close_popover())),
                        3 => ("music", Box::new(|b| MUSIC.open_beside(&b.app))),
                        6 => ("music closed", Box::new(|_| MUSIC.leave())),
                        8 => ("tasks", Box::new(|b| TASKS.open_beside(&b.app))),
                        11 => ("tasks closed", Box::new(|_| TASKS.leave())),
                        13 => ("hub", Box::new(|b| crate::native_hub::open(&b.app))),
                        15 => ("hub closed", Box::new(|_| crate::native_hub::hide())),
                        18 => ("full clean-up", Box::new(|_| crate::native_bar::gfx::trim())),
                        _ => ("", Box::new(|_| {})),
                    };
                    what = format!("open/closed {name}");
                    act(self);
                } else if let Some(k) = kinds.get(step as usize / 2) {
                    let at = self.rects.start;
                    if step % 2 == 0 {
                        self.open_popover(*k, at, 0); self.probe_outputs();
                        what = format!("open {k:?}");
                    } else {
                        self.close_popover();
                        what = format!("closed {k:?}");
                    }
                } else if step == 2 * kinds.len() as u64 + 1 {
                    crate::native_bar::gfx::trim();
                    what = "after a full clean-up".into();
                }
            }
            let small = crate::native_bar::gfx::weigh(self.icons.values().flatten());
            let start = crate::native_bar::gfx::weigh(self.start_icons.values().flatten());
            let cover = crate::native_bar::gfx::weigh(self.cover.iter().filter_map(|c| c.1.as_ref()));
            crate::native_bar::gfx::mem_note(&format!("{}icons {small}, start {start}, cover {cover} {what}", if self.placed.is_none() || !self.visible { "HIDDEN " } else { "" }));
        }

        /// Twice a second: music starts, and its window comes by itself (one you closed stays
        /// closed until the music has stopped for a while); long after it ends, the window goes
        /// again if you never used it.
        fn music_tick(&mut self) {
            if self.media.as_ref().is_some_and(|m| m.playing && m.app.as_deref().is_some_and(crate::media_native::is_music_app)) {
                let new = starts_anew(self.song_at.map(|t| t.elapsed()));
                // a game or a full-screen app: it waits until you leave it
                if new && (self.fullscreen || crate::game_mode::active()) {
                    return;
                }
                self.song_at = Some(Instant::now());
                if new && self.prefs.music_opens && !crate::notch_native::mini_is_open() && !crate::lyric_screen::is_open() {
                    crate::native_hub::music_started(&self.app);
                }
            } else if self.song_at.is_some_and(|t| t.elapsed() > Duration::from_secs(300)) {
                self.song_at = None;
                crate::native_hub::music_ended();
            }
        }

        /// What the bar shows, as one number (see `apply_snapshot`).
        fn draw_sig(&self) -> u64 {
            let mut h = DefaultHasher::new();
            for a in &self.apps {
                (&a.id, a.running, a.focused, a.minimized, a.hwnds.len(), a.icon.as_ref().map(|i| i.len())).hash(&mut h);
            }
            if let Some(m) = &self.media {
                (&m.title, &m.artist, m.playing, m.artwork.as_ref().map(|a| a.len())).hash(&mut h);
                // the progress hairline moves while it plays
                if m.playing {
                    ((self.progress().unwrap_or(0.0) * 250.0) as i32).hash(&mut h);
                }
            }
            if let Some(s) = &self.stats {
                // (only what is there to see: an open card shows all of it)
                if self.rects.system.is_some() || self.popover.is_some() {
                    (s.cpu_pct.round() as i32).hash(&mut h);
                }
                if self.popover.is_some() {
                    (s.gpu_pct.map(|g| g.round() as i32), s.ram_used >> 24).hash(&mut h);
                }
            }
            self.volume.map(|(v, m)| ((v * 100.0).round() as i32, m)).hash(&mut h);
            format!("{:?}", self.net).hash(&mut h);
            serde_json::to_string(&self.layouts).unwrap_or_default().hash(&mut h);
            format!("{:?}", self.battery).hash(&mut h);
            (self.events.len(), self.tray.len(), self.shelf.len(), self.fullscreen).hash(&mut h);
            self.clock.hash(&mut h);
            crate::native_desk::snow::changed(crate::native_desk::snow::On::Bar).hash(&mut h);
            format!("{:?}", self.live_vals).hash(&mut h);
            // (a timer counts down in the clock)
            crate::notch_native::timer().map(|(end, _)| end.saturating_duration_since(Instant::now()).as_secs()).hash(&mut h);
            (self.trash, self.badge.is_some(), self.note.is_some(), self.visible, chrono::Local::now().date_naive()).hash(&mut h);
            h.finish()
        }

        fn hit(&self, x: f32, y: f32) -> Hit {
            let r = &self.rects;
            if inside(&r.start, x, y) {
                return Hit::Start;
            }
            for (i, a) in r.apps.iter().enumerate() {
                if inside(a, x, y) {
                    return Hit::App(i);
                }
            }
            if let Some(sh) = &r.shelf {
                if inside(sh, x, y) {
                    return Hit::Shelf;
                }
            }
            if let Some(t) = &r.trash {
                if inside(t, x, y) {
                    return Hit::Trash;
                }
            }
            if let Some(m) = &r.music {
                if inside(&r.prev, x, y) {
                    return Hit::Prev;
                }
                if inside(&r.play, x, y) {
                    return Hit::Play;
                }
                if inside(&r.next, x, y) {
                    return Hit::Next;
                }
                if inside(m, x, y) {
                    return Hit::Music;
                }
            }
            if let Some(h) = self.hit_chips(x, y) {
                return h;
            }
            if inside(&r.clock, x, y) {
                return Hit::Clock;
            }
            if inside(&r.line, x, y) {
                return Hit::Line;
            }
            Hit::None
        }

        /// Steps springs and tweens; true while anything still moves.
        fn step(&mut self) -> bool {
            let now = Instant::now();
            let dt = now.duration_since(self.last).as_secs_f32().min(0.05);
            self.last = now;
            let k = 1.0 - (-dt * 18.0).exp();
            let mut moving = false;
            if self.poof_step() {
                moving = true;
            }

            if let Some(t) = &self.tween {
                let (v, done) = t.value();
                self.reveal = v;
                if done {
                    self.tween = None;
                } else {
                    moving = true;
                }
            }

            let px = self.pointer.map(|p| p.0);
            for (i, item) in self.apps.iter_mut().enumerate() {
                let target = match (px, self.rects.apps.get(i)) {
                    (Some(x), Some(r)) if self.pointer.map(|p| p.1 > 0.0).unwrap_or(false) => {
                        let (cx, _) = center(r);
                        profile((x - cx).abs() / (self.m.slot + self.m.app_gap))
                    }
                    _ => 1.0,
                };
                let next = item.scale + (target - item.scale) * k;
                if (next - target).abs() > 0.0008 {
                    moving = true;
                    item.scale = next;
                } else {
                    item.scale = target;
                }
            }

            for key in 1..=15u8 {
                let target = if hit_key(self.hover) == key { 1.0 } else { 0.0 };
                let cur = self.hover_mix.get(&key).copied().unwrap_or(0.0);
                let next = cur + (target - cur) * (1.0 - (-dt * 22.0).exp());
                if (next - target).abs() > 0.004 {
                    moving = true;
                    self.hover_mix.insert(key, next);
                } else {
                    self.hover_mix.insert(key, target);
                }
            }

            if let Some((_, _, until)) = &self.badge {
                if Instant::now() >= *until {
                    self.badge = None;
                } else {
                    moving = true;
                }
            }
            if self.hide_at.is_some() {
                moving = true;
            }
            if let Some(t) = self.intro_until {
                if Instant::now() >= t {
                    self.intro_until = None;
                    self.update_visibility();
                }
                moving = true;
            }
            if self.clear.step(dt) {
                moving = true;
                if let Some(i) = self.island.as_mut() {
                    i.busy = true;
                }
            }
            if self.trash_step(dt) {
                moving = true;
            }
            if self.momo_step(dt) {
                moving = true;
            }
            let others = moving;
            if self.bulge_step(dt) {
                moving = true;
            }
            if others || self.pointer.is_some() || self.popover.is_some() {
                self.wave_only = false;
            }
            moving
        }

        fn frame(&mut self) {
            let t0 = Instant::now();
            self.update_visibility();
            self.moving = self.step();
            self.update_preview();
            // (waiting for a preview to open says so itself; resting on an icon that has none doesn't)
            if self.preview_grace.is_some() {
                self.moving = true;
            }
            self.place();
            self.render();
            self.render_popover();
            let t1 = Instant::now();
            self.island_frame();
            let t2 = Instant::now();
            self.glow_frame();
            probe_frames(1, t2 - t1, t2.elapsed(), t1 - t0);
        }

        fn popover_ctx(&mut self) -> (Option<ID2D1Bitmap1>, Option<(f32, f32)>) {
            let cover = self.cover_bitmap();
            let progress = self.media.as_ref().and_then(|m| {
                let dur = m.duration_ms? as f32;
                if dur <= 0.0 {
                    return None;
                }
                let mut pos = m.position_ms.unwrap_or(0) as f32;
                if m.playing {
                    pos += self.media_at.elapsed().as_millis() as f32;
                }
                Some((pos.min(dur), dur))
            });
            (cover, progress)
        }

        fn render_popover(&mut self) {
            let finished = self.popover.as_ref().is_some_and(|p| p.finished());
            if finished {
                if let Some(p) = self.popover.take() {
                    p.destroy();
                }
                if !self.island_is_open() {
                    self.unhook();
                }
                if !self.island_wants_level() && !self.glow_wants_level() && !words_listen() {
                    LEVEL_ON.store(false, Ordering::SeqCst);
                }
                return;
            }
            if self.popover.is_none() {
                return;
            }
            // Shelf rows first: decoding their icons needs the bar mutably.
            let mut shelf_rows = Vec::new();
            if self.popover.as_ref().is_some_and(|p| p.kind == Kind::Shelf) {
                for e in self.shelf.clone() {
                    shelf_rows.push(ShelfRow {
                        icon: e.icon.as_deref().and_then(|uri| self.icon_bitmap(uri)),
                        name: e.name,
                        size: e.size,
                        is_dir: e.is_dir,
                    });
                }
                if self.note.as_ref().is_some_and(|(_, at)| at.elapsed() < Duration::from_millis(1900)) {
                    self.moving = true;
                }
            }
            let preview_data = if self.popover.as_ref().is_some_and(|p| p.kind == Kind::Preview) { self.preview_data() } else { None };
            let kind_now = self.popover.as_ref().map(|p| p.kind);
            let search_rows = if matches!(kind_now, Some(Kind::Search | Kind::Start)) { self.search_rows() } else { Vec::new() };
            let tray_tiles = if kind_now == Some(Kind::Tray) { self.tray_tiles() } else { Vec::new() };
            // Keep the card's size in step with what it lists (results arrive late).
            let rows = match kind_now {
                Some(Kind::Search) => Some(search_rows.len()),
                Some(Kind::Shelf) => Some(self.shelf.len()),
                Some(Kind::Tray) => Some(tray_tiles.len()),
                Some(Kind::Keyboard) => self.layouts.as_ref().map(|l| l.layouts.len()),
                Some(Kind::System) => self.stats.as_ref().map(Popover::system_rows),
                Some(Kind::Quick) => Some(self.quick_rows()),
                _ => None,
            };
            if let (Some(rows), Some(p)) = (rows, self.popover.as_mut()) {
                if p.closing.is_none() {
                    p.set_rows(rows);
                }
            }
            if !self.th.glass {
                self.ensure_wall();
            }
            self.panel_edges(false);
            let (cover, progress) = self.popover_ctx();
            let (time_long, date_long) = clock_long();
            let ctx = Ctx {
                media: self.media.as_ref(),
                progress,
                cover,
                level: f32::from_bits(LEVEL.load(Ordering::SeqCst)),
                timer: crate::notch_native::timer(),
                time_long,
                date_long,
                local: local_hms(),
                theme: if self.th.glass { clear_glass(self.clear.pale(clear::PANEL)) } else { self.th },
                shelf: shelf_rows,
                preview: preview_data,
                stats: self.stats.clone(),
                cpu_history: self.cpu_history.clone(),
                volume: self.volume,
                net: self.net.clone(),
                battery: self.battery,
                conn: self.conn.as_ref(),
                brightness: self.brightness,
                outputs: &self.outputs,
                bt_others: &self.bt_others,
                quick_busy: self.quick_busy,
                ram_busy: self.ram_busy,
                ram_note: self.ram_note.clone(),
                start: &self.start_groups,
                settings: if kind_now == Some(Kind::Settings) { Some(self.settings_view()) } else { None },
                wall: if self.th.glass { None } else { self.wall.as_ref().and_then(|(_, b)| b.as_ref()) },
                thick: self.clear.thick(clear::PANEL),
                layouts: self.layouts.clone(),
                events: self.events.clone(),
                tray: tray_tiles,
                search: search_rows,
                selected: self.search_selected,
                note: self.note.as_ref().filter(|(_, at)| at.elapsed() < Duration::from_millis(1800)).map(|(t, _)| t.clone()),
            };
            let Some(p) = self.popover.as_mut() else { return };
            p.render(&mut self.gfx, &ctx);
            // Keep frames coming while it moves, sweeps a hand or plays music.
            let live = p.animating()
                || p.input_focus
                || p.kind == Kind::Clock
                || (p.kind == Kind::Music && self.media.as_ref().is_some_and(|m| m.playing));
            if live {
                self.moving = true;
            }
        }

        fn unhook(&mut self) {
            if let Some(hook) = self.hook.take() {
                unsafe {
                    let _ = UnhookWindowsHookEx(hook);
                }
            }
        }

        fn close_popover(&mut self) {
            SYSTEM_PANEL.store(false, Ordering::SeqCst);
            if let Some(p) = self.popover.as_mut() {
                p.close();
                self.moving = true;
            }
            self.end_drag();
            self.return_keyboard();
        }

        /// Opens `kind` above `anchor` (bar DIPs), or closes it if it is the one open.
        fn toggle_popover(&mut self, kind: Kind, anchor: D2D_RECT_F) {
            if let Some(p) = self.popover.as_mut() {
                if p.kind == kind && p.closing.is_none() {
                    p.close();
                    self.moving = true;
                    return;
                }
            }
            self.open_popover(kind, anchor, self.shelf.len());
        }

        /// Opens a popover of `kind` above `anchor` (bar DIPs), replacing any other.
        fn open_popover(&mut self, kind: Kind, anchor: D2D_RECT_F, rows: usize) -> bool {
            if let Some(p) = self.popover.take() {
                p.destroy();
            }
            self.preview_app = None;
            self.preview_grace = None;
            let Some((left, top, _, _)) = self.placed else { return false };
            let s = self.scale;
            let screen = RECT {
                left: left + (anchor.left * s) as i32,
                top: top + (anchor.top * s) as i32,
                right: left + (anchor.right * s) as i32,
                bottom: top + (anchor.bottom * s) as i32,
            };
            unsafe {
                let Ok(hinstance) = GetModuleHandleW(None) else { return false };
                let Ok(hwnd) = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                    w!("DesktopHubNativePopover"),
                    w!("Desktop Hub popover"),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    Some(hinstance.into()),
                    None,
                ) else {
                    return false;
                };
                self.popover = Popover::open(&self.gfx, hwnd, kind, screen, top, self.mon, s, rows);
                if self.popover.is_none() {
                    let _ = DestroyWindow(hwnd);
                    return false;
                }
                if self.hook.is_none() {
                    self.hook = SetWindowsHookExW(WH_MOUSE_LL, Some(outside_hook), Some(hinstance.into()), 0).ok();
                }
            }
            if kind == Kind::Music {
                spawn_level_thread();
            }
            SYSTEM_PANEL.store(kind == Kind::System, Ordering::SeqCst);
            post(clear::WM_APP_WINDOWS);
            self.moving = true;
            true
        }

        /// Shows live thumbnails of app `i`'s windows above its icon.
        fn open_preview(&mut self, i: usize) {
            let Some(item) = self.apps.get(i) else { return };
            if item.hwnds.is_empty() {
                return;
            }
            let (id, hwnds) = (item.id.clone(), item.hwnds.clone());
            let Some(anchor) = self.rects.apps.get(i).copied() else { return };
            let rows = hwnds.len().min(PREVIEW_MAX);
            if self.open_popover(Kind::Preview, anchor, rows) {
                if let Some(p) = self.popover.as_mut() {
                    p.attach_windows(&hwnds);
                }
                self.preview_app = Some(id);
            }
        }

        fn preview_open(&self) -> bool {
            self.popover.as_ref().is_some_and(|p| p.kind == Kind::Preview && p.closing.is_none())
        }

        /// Opens, switches or closes the preview as the pointer moves.
        fn update_preview(&mut self) {
            let now = Instant::now();
            if let Some(at) = self.preview_grace {
                if now >= at {
                    // (also when it closed by itself: this keeps the bar drawing)
                    self.preview_grace = None;
                    if self.preview_open() {
                        self.preview_app = None;
                        self.close_popover();
                    }
                }
            }
            let Some((i, since)) = self.hover_since else { return };
            if self.preview_quiet == Some(i) {
                return;
            }
            let Some(item) = self.apps.get(i) else { return };
            if item.hwnds.is_empty() {
                return;
            }
            let other_popover = self.popover.as_ref().is_some_and(|p| p.kind != Kind::Preview && p.closing.is_none());
            if other_popover {
                return;
            }
            if self.preview_open() {
                // Moving along the icons swaps the preview at once.
                if self.preview_app.as_deref() != Some(item.id.as_str()) {
                    self.open_preview(i);
                }
                self.preview_grace = None;
            } else if now.duration_since(since) >= Duration::from_millis(450) {
                self.open_preview(i);
            } else {
                self.moving = true;
            }
        }

        fn preview_data(&mut self) -> Option<PreviewData> {
            let id = self.preview_app.clone()?;
            let item = self.apps.iter().find(|a| a.id == id)?;
            let name = item.exe.trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
            let mut c = name.chars();
            let app = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(name);
            let titles = item.titles.clone();
            let icon_uri = item.icon.clone();
            let icon = icon_uri.as_deref().and_then(|uri| self.icon_bitmap(uri));
            Some(PreviewData { app, icon, titles })
        }

        fn web_action(&self, action: &str) {
            // the desktop widgets are native now
            match action {
                "edit" => return crate::native_desk::edit(true),
                "gallery" => return crate::native_desk::open_gallery(),
                "hub" => return crate::native_hub::open(&self.app),
                "music" => return crate::native_hub::open_music(&self.app),
                "folder" => {
                    let _ = crate::desktop_icons::open_desktop_folder(self.app.clone());
                    return;
                }
                "today" => return crate::notch_panel::toggle(&self.app, "home"),
                "detach" => return crate::notch_native::mini_toggle(&self.app),
                "leave" => {
                    let app = self.app.clone();
                    std::thread::spawn(move || {
                        if let Some(db) = app.try_state::<crate::db::DbState>() {
                            let _ = crate::db::set_setting(&db.lock(), "pin_active", "0");
                            crate::pin::keep_desktop(&db, false);
                        }
                        crate::pin::shutdown_desktop_layer(&app);
                    });
                    return;
                }
                _ => {}
            }
            let start = self.rects.start;
            let bar = rect(0.0, 0.0, self.rects.width, self.m.h);
            let _ = self.app.emit_to(
                "shell",
                "native-bar-action",
                serde_json::json!({ "action": action, "anchor": self.anchor_css(start), "bar": self.anchor_css(bar) }),
            );
        }

        fn run_action(&mut self, action: Action) {
            match action {
                Action::Web(name) => {
                    self.close_popover();
                    if name == "settings" {
                        // the taskbar settings card (as with a right-click on the bar)
                        let bar = rect(0.0, 0.0, self.rects.width, self.m.h);
                        self.popover("settings", bar);
                    } else {
                        self.web_action(name);
                    }
                }
                Action::Power(power) => {
                    let needs_confirm = matches!(power, "restart" | "shutdown");
                    if needs_confirm && self.popover.as_ref().and_then(|p| p.armed) != Some(action) {
                        if let Some(p) = self.popover.as_mut() {
                            p.armed = Some(action);
                        }
                        self.moving = true;
                        return;
                    }
                    self.close_popover();
                    std::thread::spawn(move || {
                        let _ = crate::system_control::power_action(power.to_string());
                    });
                }
                Action::Media(name) => {
                    if name == "toggle" {
                        if let Some(m) = self.media.as_mut() {
                            m.playing = !m.playing;
                            MEDIA_PLAYING.store(m.playing, Ordering::SeqCst);
                        }
                    }
                    std::thread::spawn(move || {
                        let _ = crate::system_control::media_transport(name.to_string());
                    });
                    self.moving = true;
                }
                Action::Timer(minutes) => {
                    crate::notch_native::timer_start(minutes * 60);
                    self.layout();
                    self.moving = true;
                }
                Action::CancelTimer => {
                    crate::notch_native::timer_cancel();
                    self.layout();
                    self.moving = true;
                }
                Action::Window(i) => {
                    let hwnd = self.popover.as_ref().and_then(|p| p.window_at(i));
                    self.close_popover();
                    if let Some(hwnd) = hwnd {
                        let app = self.app.clone();
                        std::thread::spawn(move || {
                            let _ = crate::taskbar_apps::activate_dock_app(app, Some(hwnd), None);
                        });
                    }
                }
                Action::CloseWindow(i) => {
                    let hwnd = self.popover.as_ref().and_then(|p| p.window_at(i));
                    self.close_popover();
                    if let Some(hwnd) = hwnd {
                        std::thread::spawn(move || {
                            let _ = crate::taskbar_apps::set_dock_window_state(hwnd, "close".to_string());
                        });
                    }
                }
                Action::SearchRun(i) => self.run_search(i),
                Action::Input => self.take_keyboard(),
                Action::CalPrev | Action::CalNext | Action::CalToday | Action::CalDay(_) => self.calendar_action(action),
                Action::VolumeMute => self.toggle_mute(),
                Action::Output(i) => self.output_action(i, false),
                Action::Disconnect(i) => self.output_action(i, true),
                Action::VolumeSlider => {}
                Action::Layout(id) => self.switch_layout(id),
                Action::QuickToggle(i) => self.quick_toggle(i),
                Action::BrightnessSlider => {}
                Action::QuickSettings => self.open_network_settings(),
                Action::WifiNet(i) => self.wifi_pick(i),
                Action::BtSettings => self.open_bluetooth_settings(),
                Action::FreeRam => self.free_ram(),
                Action::SetTheme(_)
                | Action::SetStart(_)
                | Action::SetIsland(_)
                | Action::CycleCorner(_)
                | Action::SetSize(_)
                | Action::SetAlways(_)
                | Action::ToggleChip(_)
                | Action::ToggleOpt(_)
                | Action::LiveMove(..)
                | Action::LiveRemove(_)
                | Action::LiveAdd(_)
                | Action::LiveAdding
                | Action::RestoreApp(_) => self.settings_action(action),
                Action::StartFolder(g) => {
                    if let Some(p) = self.popover.as_mut() {
                        p.set_folder(Some(g));
                    }
                    self.moving = true;
                }
                Action::StartBack => {
                    if let Some(p) = self.popover.as_mut() {
                        p.set_folder(None);
                    }
                    self.moving = true;
                }
                Action::StartApp(i) => {
                    if let Some(app) = self.start_apps.get(i) {
                        crate::desktop_icons::open_app(&self.app, &app.path);
                    }
                    self.focus_return = 0;
                    self.close_popover();
                }
                Action::TrayIcon(i) => self.click_tray(i),
                Action::NotifOpen(..) | Action::NotifClear(_) | Action::NotifClearAll | Action::NotifAccess => self.notif_action(action),
                Action::ShelfOpen(_)
                | Action::ShelfCopy(_)
                | Action::ShelfReveal(_)
                | Action::ShelfRemove(_)
                | Action::ShelfPaste
                | Action::ShelfCopyAll
                | Action::ShelfClear => self.shelf_action(action),
            }
        }

        fn popover_msg(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
            let x = (lparam.0 & 0xffff) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
            match msg {
                WM_MOUSEWHEEL => {
                    let p = self.popover.as_mut()?;
                    if p.kind != Kind::Start && p.kind != Kind::Settings {
                        return None;
                    }
                    let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                    p.scroll_by(-delta / 120.0 * 56.0);
                    self.moving = true;
                    Some(LRESULT(0))
                }
                WM_MOUSEMOVE => {
                    let p = self.popover.as_mut()?;
                    if !p.tracking {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: p.hwnd,
                            dwHoverTime: 0,
                        };
                        unsafe {
                            let _ = TrackMouseEvent(&mut tme);
                        }
                        p.tracking = true;
                    }
                    if p.kind == Kind::Preview {
                        self.preview_grace = None;
                    }
                    if self.popover.as_ref().is_some_and(|p| p.dragging) {
                        self.drag_volume(x, y);
                        return Some(LRESULT(0));
                    }
                    let Some(p) = self.popover.as_mut() else { return Some(LRESULT(0)) };
                    let hover = p.hit(x, y);
                    if let Some(Action::SearchRun(i)) = hover.and_then(|h| p.action(h)) {
                        if self.search_selected != i && self.search_mouse != chips::mouse_at() {
                            self.search_selected = i;
                            self.search_armed = None;
                        }
                    }
                    let Some(p) = self.popover.as_mut() else { return Some(LRESULT(0)) };
                    if hover != p.hover {
                        // Moving off an armed power button disarms it.
                        if p.armed.is_some() && hover.and_then(|i| p.action(i)) != p.armed {
                            p.armed = None;
                        }
                        p.hover = hover;
                        self.moving = true;
                    }
                    Some(LRESULT(0))
                }
                WM_MOUSELEAVE => {
                    let p = self.popover.as_mut()?;
                    p.tracking = false;
                    p.hover = None;
                    p.pressed = None;
                    p.armed = None;
                    if p.kind == Kind::Preview {
                        self.preview_grace = Some(Instant::now() + Duration::from_millis(350));
                    }
                    self.moving = true;
                    Some(LRESULT(0))
                }
                WM_LBUTTONDOWN => {
                    let p = self.popover.as_mut()?;
                    if !p.on_card(x, y) {
                        self.close_popover();
                        return Some(LRESULT(0));
                    }
                    p.pressed = p.hit(x, y);
                    let slider = matches!(p.pressed.and_then(|i| p.action(i)), Some(Action::VolumeSlider | Action::BrightnessSlider));
                    self.moving = true;
                    if slider {
                        self.start_drag();
                        self.drag_volume(x, y);
                    }
                    Some(LRESULT(0))
                }
                WM_LBUTTONUP => {
                    if self.end_drag() {
                        if let Some(p) = self.popover.as_mut() {
                            p.pressed = None;
                        }
                        self.moving = true;
                        return Some(LRESULT(0));
                    }
                    let p = self.popover.as_mut()?;
                    let hit = p.hit(x, y);
                    let pressed = p.pressed.take();
                    let action = if hit.is_some() && hit == pressed { hit.and_then(|i| p.action(i)) } else { None };
                    self.moving = true;
                    if let Some(action) = action {
                        self.run_action(action);
                    }
                    Some(LRESULT(0))
                }
                _ => None,
            }
        }

        fn mix(&self, hit: Hit) -> f32 {
            self.hover_mix.get(&hit_key(hit)).copied().unwrap_or(0.0)
        }

        /// Loads (once per wallpaper) a small blurred copy of the wallpaper for the cards' glass.
        fn ensure_wall(&mut self) {
            // the wallpaper rarely changes: look again at most every few seconds, not every frame
            if self.wall.is_some() && self.wall_checked.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                return;
            }
            self.wall_checked = Some(Instant::now());
            let Some(path) = crate::desktop_icons::wallpaper_path() else { return };
            if self.wall.as_ref().is_some_and(|(p, _)| *p == path) {
                return;
            }
            let bmp = std::fs::read(&path).ok().and_then(|bytes| self.gfx.decode_max(&bytes, 960)).and_then(|full| {
                // a 480-wide copy, blurred: plenty for glass, cheap to draw
                let (mw, mh) = ((self.mon.right - self.mon.left) as f32, (self.mon.bottom - self.mon.top) as f32);
                self.gfx.blurred(&full, 480.0, 480.0 * mh / mw.max(1.0), 9.0)
            });
            self.wall = Some((path, bmp));
        }

        fn icon_bitmap(&mut self, uri: &str) -> Option<ID2D1Bitmap1> {
            let key = hash(uri);
            if let Some(found) = self.icons.get(&key) {
                return found.clone();
            }
            let bitmap = data_uri_bytes(uri).and_then(|bytes| self.gfx.decode(&bytes));
            if self.icons.len() > 256 {
                self.icons.clear();
            }
            self.icons.insert(key, bitmap.clone());
            bitmap
        }

        fn cover_bitmap(&mut self) -> Option<ID2D1Bitmap1> {
            let uri = self.media.as_ref()?.artwork.clone()?;
            let key = hash(&uri);
            if let Some((k, bmp)) = &self.cover {
                if *k == key {
                    return bmp.clone();
                }
            }
            let bmp = data_uri_bytes(&uri).and_then(|bytes| self.gfx.decode(&bytes));
            self.cover = Some((key, bmp.clone()));
            bmp
        }

        fn progress(&self) -> Option<f32> {
            let m = self.media.as_ref()?;
            let dur = m.duration_ms? as f32;
            if dur <= 0.0 {
                return None;
            }
            let mut pos = m.position_ms.unwrap_or(0) as f32;
            if m.playing {
                pos += self.media_at.elapsed().as_millis() as f32;
            }
            Some((pos / dur).clamp(0.0, 1.0))
        }

        fn render(&mut self) {
            if !self.visible {
                return;
            }
            self.bar_edges(false);
            let (w, h) = self.size_px();
            let scale = self.scale;
            let (pw, ph) = (w as u32, (h + self.head_px()) as u32);
            // The glass (it moves with the music) and what sits on it (icons, chips, text) are
            // two pictures: while only the music moves, the contents aren't redrawn (twice
            // a second at most, for the clock and the chips).
            if self.content.is_none() {
                self.content = self.layer.child(&self.gfx).ok();
            }
            let contents_too = !self.wave_only
                || self.content_drawn.is_none_or(|(t, sw, sh)| t.elapsed() > Duration::from_millis(500) || sw != pw || sh != ph)
                || self.content.is_none();
            let shift = |dc: &ID2D1DeviceContext| unsafe {
                let mut base = windows_numerics::Matrix3x2::identity();
                dc.GetTransform(&mut base);
                dc.SetTransform(&(windows_numerics::Matrix3x2::translation(0.0, bulge::HEAD) * base));
            };
            let Ok(dc) = self.layer.begin(&self.gfx, pw, ph, scale) else { return };
            shift(&dc);
            if self.content.is_some() {
                self.paint_glass(&dc);
            } else {
                // no second picture: everything on the one
                self.paint_glass(&dc);
                self.paint_contents(&dc);
            }
            let _ = self.layer.end(&self.gfx);
            if contents_too {
                if let Some(mut c) = self.content.take() {
                    if let Ok(dc) = c.begin(&self.gfx, pw, ph, scale) {
                        shift(&dc);
                        self.paint_contents(&dc);
                        let _ = c.end(&self.gfx);
                        self.content_drawn = Some((Instant::now(), pw, ph));
                    }
                    self.content = Some(c);
                }
            }
        }

        /// What sits on the glass: Start, the apps, the shelf, the bin, music, chips, clock.
        fn paint_contents(&mut self, dc: &ID2D1DeviceContext) {
            self.pushed(dc, "*start", Bar::paint_start);
            self.paint_apps(dc);
            if let Some(sep) = self.rects.sep {
                if let Some(b) = self.gfx.solid(col(self.th.track)) {
                    unsafe { dc.FillRectangle(&sep, &b) };
                }
            }
            self.paint_shelf(dc);
            self.pushed(dc, "*bin", Bar::paint_trash);
            self.pushed(dc, "*music", Bar::paint_music);
            self.paint_chips(dc);
            self.paint_clock(dc);
            self.paint_line(dc);
        }

        /// The glass: its outline (bent by the music's wave), fills, rims and tint.
        fn paint_glass(&mut self, dc: &ID2D1DeviceContext) {
            use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
            // `a` laid over `b`, as one colour
            fn over(a: D2D1_COLOR_F, b: D2D1_COLOR_F) -> D2D1_COLOR_F {
                let out = a.a + b.a * (1.0 - a.a);
                let mix = |x: f32, y: f32| if out > 0.0 { (x * a.a + y * b.a * (1.0 - a.a)) / out } else { 0.0 };
                D2D1_COLOR_F { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: out }
            }
            let th = self.th;
            // The glass as one outline, so it can rise in the bulge under the pointer.
            let shape = self.tube_path(0.5);
            let rim = self.tube_path(1.5);
            // Still bar: the outline is worked out once and reused for every fill and line.
            // While the wave or the bump moves it changes every frame, so it's drawn directly.
            let still = self.wave_a <= 0.0 && self.wave_beats.is_empty() && self.bulge_a.abs() < 0.002;
            let fill_r = if still { shape.as_ref().and_then(|s| Gfx::realize(dc, s, None)) } else { None };
            let edge_r = if still { shape.as_ref().and_then(|s| Gfx::realize(dc, s, Some(1.0))) } else { None };
            let rim_r = if still { rim.as_ref().and_then(|s| Gfx::realize(dc, s, Some(1.0))) } else { None };
            let g = &self.gfx;
            let fill = |b: &ID2D1Brush| match (&fill_r, &shape) {
                (Some(r), _) => Gfx::draw_realized(dc, r, b),
                (None, Some(s)) => unsafe { dc.FillGeometry(s, b, None) },
                _ => {}
            };
            let line = |r: &Option<windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization>, s: &Option<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry1>, b: &ID2D1Brush, w: f32| match (r, s) {
                (Some(r), _) => Gfx::draw_realized(dc, r, b),
                (None, Some(s)) => unsafe { dc.DrawGeometry(s, b, w, None) },
                _ => {}
            };
            // The tube: theme-coloured glass, a bright upper rim, a faint lower one.
            // Clear glass: a sheet of tint only where the writing needs it.
            let thick = if th.glass { self.clear.thick(clear::BAR) } else { 0.0 };
            if thick > 0.0 {
                if let Some(b) = g.solid(if th.light { rgba(255, 255, 255, thick) } else { rgba(8, 20, 52, thick) }) {
                    fill(&b.into());
                }
            }
            let (gloss, shade) = if th.glass { (0.28, 0.0) } else if th.light { (0.45, 0.06) } else { (0.08, 0.18) };
            if let Some(b) = g.gradient((0.0, -6.0), (0.0, self.m.h), &[
                // the theme's colour with the light on it, in one go
                (0.0, over(rgba(255, 255, 255, gloss), col(th.surface))),
                (0.46, over(rgba(255, 255, 255, gloss * 0.2), col(th.surface))),
                (1.0, over(rgba(0, 0, 0, shade), col(th.surface))),
            ]) {
                fill(&b.into());
            }
            let edge = if th.glass { rgba(255, 255, 255, 0.42) } else { col(th.edge) };
            if let Some(b) = g.solid(edge) {
                line(&edge_r, &shape, &b.into(), 1.0);
            }
            if let Some(b) = g.gradient((0.0, -6.0), (0.0, self.m.h - 1.0), &[
                (0.0, rgba(255, 255, 255, 0.3)),
                (0.32, rgba(255, 255, 255, 0.0)),
                (0.86, rgba(255, 255, 255, 0.0)),
                (1.0, rgba(255, 255, 255, 0.06)),
            ]) {
                line(&rim_r, &rim, &b.into(), 1.0);
            }
            if let Some(s) = &shape {
                self.paint_tint(dc, s, fill_r.as_ref(), edge_r.as_ref());
            }
            self.paint_wave_colour(dc);
            self.paint_lights(dc);
            self.paint_snow(dc);
        }


        fn paint_shelf(&mut self, dc: &ID2D1DeviceContext) {
            let Some(r) = self.rects.shelf else { return };
            let th = self.th;
            let hover = self.mix(Hit::Shelf);
            let chip = rounded(r, self.m.tile_r);
            let g = &self.gfx;
            unsafe {
                let fill = if self.dropping { with_alpha(th.accent, 0.3) } else { col(th.card) };
                if let Some(b) = g.solid(fill) {
                    dc.FillRoundedRectangle(&chip, &b);
                }
                if hover > 0.01 && !self.dropping {
                    if let Some(b) = g.solid(with_alpha(th.card_hover, hover)) {
                        dc.FillRoundedRectangle(&chip, &b);
                    }
                }
                let border = if self.dropping { col(th.accent) } else { with_alpha(th.edge, th.edge.3 * 0.5) };
                if let Some(b) = g.solid(border) {
                    dc.DrawRoundedRectangle(&chip, &b, if self.dropping { 1.5 } else { 1.0 }, None);
                }
            }
            let t = self.m.tile;
            let glyph = t * 0.68;
            let gx = r.left + (t - glyph) / 2.0;
            let gy = r.top + (t - glyph) / 2.0;
            if let Some(b) = self.gfx.solid(col(th.card_hover)) {
                unsafe { dc.FillRoundedRectangle(&rounded(rect(gx, gy, glyph, glyph), glyph * 0.3), &b) };
            }
            let icon = glyph * 0.62;
            self.gfx.icon(dc, "shelf", gx + (glyph - icon) / 2.0, gy + (glyph - icon) / 2.0, icon, (th.text.0, th.text.1, th.text.2, 0.7));
            let n = self.shelf.len();
            let (title, sub) = if self.dropping {
                ("Drop to keep".to_string(), "Copies go on the shelf".to_string())
            } else {
                ("File Shelf".to_string(), format!("{n} {}", if n == 1 { "item" } else { "items" }))
            };
            let left = gx + glyph + 8.0;
            if let Some(b) = self.gfx.solid(col(th.text)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, &title, D2D_RECT_F { left, top: r.top + t * 0.07, right: r.right - 6.0, bottom: r.top + t * 0.55 }, self.m.font, 600, false, &brush);
            }
            if let Some(b) = self.gfx.solid(col(th.muted)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, &sub, D2D_RECT_F { left, top: r.top + t * 0.5, right: r.right - 6.0, bottom: r.top + t * 0.87 }, self.m.font_small, 400, false, &brush);
            }
        }

        /// The Recycle Bin: a bin, papers in it when it's full, the count; lit while files
        /// are dragged over it.
        fn paint_trash(&mut self, dc: &ID2D1DeviceContext) {
            let Some(r) = self.rects.trash else { return };
            let th = self.th;
            let hover = self.mix(Hit::Trash);
            let chip = rounded(r, self.m.tile_r);
            unsafe {
                let fill = if self.trash_drop { rgba(255, 69, 58, 0.35) } else if self.dropping { with_alpha(th.accent, 0.15) } else { col(th.card) };
                if let Some(b) = self.gfx.solid(fill) {
                    dc.FillRoundedRectangle(&chip, &b);
                }
                if hover > 0.01 && !self.dropping {
                    if let Some(b) = self.gfx.solid(with_alpha(th.card_hover, hover)) {
                        dc.FillRoundedRectangle(&chip, &b);
                    }
                }
            }
            let t = self.m.tile;
            let icon = t * 0.5;
            let (ix, iy) = (r.left + (t - icon) / 2.0, r.top + (t - icon) / 2.0);
            let full = self.trash.0 > 0 && self.trash.0 != u64::MAX;
            self.draw_bin(dc, ix, iy, icon, full);
            if full {
                // the count, small, in the corner
                let n = if self.trash.0 > 99 { "99+".to_string() } else { self.trash.0.to_string() };
                let bw = self.gfx.text_width(&n, 9.0, 700) + 8.0;
                let badge = rect(r.right - bw - 2.0, r.top + 2.0, bw, 14.0);
                if let Some(b) = self.gfx.solid(rgba(255, 69, 58, 0.95)) {
                    unsafe { dc.FillRoundedRectangle(&rounded(badge, 7.0), &b) };
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                    let brush: ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, &n, badge, 9.0, 700, true, &brush);
                }
            }
        }

        /// The lid and the gulp / shake / drop: true while something moves.
        fn trash_step(&mut self, dt: f32) -> bool {
            let fx_t = self.trash_fx.map(|(kind, at)| (kind, at.elapsed().as_secs_f32()));
            let mut moving = false;
            if let Some((kind, t)) = fx_t {
                if t > if kind == 3 { 1.3 } else { 1.0 } {
                    self.trash_fx = None;
                    self.trash_drop_icon = None;
                } else {
                    moving = true;
                }
            }
            let target = if self.trash_drop {
                1.0
            } else if matches!(fx_t, Some((1, t)) if t < 0.38) || matches!(fx_t, Some((3, t)) if t < 0.62) {
                1.0 // open for what is falling in
            } else if self.hover == Hit::Trash && !self.dropping {
                0.3
            } else {
                0.0
            };
            // quick to open, snaps shut
            let speed = if target > self.trash_lid { 16.0 } else { 22.0 };
            let next = self.trash_lid + (target - self.trash_lid) * (1.0 - (-dt * speed).exp());
            if (next - target).abs() > 0.003 {
                self.trash_lid = next;
                moving = true;
            } else {
                self.trash_lid = target;
            }
            moving
        }

        /// The bin, drawn in two parts so the lid can open (on a 24-unit grid, like the icons).
        fn draw_bin(&mut self, dc: &ID2D1DeviceContext, x: f32, y: f32, size: f32, full: bool) {
            use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN};
            use windows_numerics::Matrix3x2;
            let th = self.th;
            let u = size / 24.0;
            let ink = rgba(th.text.0, th.text.1, th.text.2, if full || self.trash_drop { 0.92 } else { 0.62 });
            let paper = rgba(th.text.0, th.text.1, th.text.2, 0.5);
            let w = 1.7 * u;
            let fx = self.trash_fx.map(|(kind, at)| (kind, at.elapsed().as_secs_f32()));
            unsafe {
                let mut base = Matrix3x2::default();
                dc.GetTransform(&mut base);
                // the whole bin: a squash and stretch when something lands in it, a shake when emptied
                let (cx, bottom) = (x + 12.0 * u, y + 20.0 * u);
                let mut body = Matrix3x2::identity();
                match fx {
                    Some((1, t)) if (0.3..0.75).contains(&t) => {
                        let p = (t - 0.3) / 0.45;
                        let s = (p * std::f32::consts::PI * 2.0).sin() * (1.0 - p) * 0.14;
                        body = Matrix3x2::translation(-cx, -bottom)
                            * Matrix3x2 { M11: 1.0 + s * 0.7, M12: 0.0, M21: 0.0, M22: 1.0 - s, M31: 0.0, M32: 0.0 }
                            * Matrix3x2::translation(cx, bottom);
                    }
                    // dropped files: a bigger gulp once they are in
                    Some((3, t)) if (0.55..1.15).contains(&t) => {
                        let p = (t - 0.55) / 0.6;
                        let s = (p * std::f32::consts::PI * 2.0).sin() * (1.0 - p) * 0.2;
                        body = Matrix3x2::translation(-cx, -bottom)
                            * Matrix3x2 { M11: 1.0 + s * 0.7, M12: 0.0, M21: 0.0, M22: 1.0 - s, M31: 0.0, M32: 0.0 }
                            * Matrix3x2::translation(cx, bottom);
                    }
                    Some((2, t)) if t < 0.6 => {
                        let a = (t * 55.0).sin() * (1.0 - t / 0.6) * 0.16;
                        let (c, s) = (a.cos(), a.sin());
                        body = Matrix3x2::translation(-cx, -bottom) * Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: 0.0, M32: 0.0 } * Matrix3x2::translation(cx, bottom);
                    }
                    _ => {}
                }
                dc.SetTransform(&(body * base));
                let p = |px: f32, py: f32| (x + px * u, y + py * u);
                // papers peeking over the rim (they rise a little when the lid lifts)
                let lift = self.trash_lid * 2.5;
                let emptied = matches!(fx, Some((2, _)));
                if full && !emptied {
                    if let Some(b) = self.gfx.solid(paper) {
                        let (ax, ay) = p(9.2, 5.4 - lift);
                        dc.FillRectangle(&rect(ax, ay, 2.6 * u, 3.0 * u), &b);
                        let (bx, by) = p(12.6, 4.6 - lift);
                        dc.FillRectangle(&rect(bx, by, 2.6 * u, 3.6 * u), &b);
                    }
                }
                // a sheet falling in
                if let Some((1, t)) = fx {
                    if t < 0.45 {
                        let k = (t / 0.45).powi(2);
                        let (px, py) = p(10.8, -6.0 + 15.0 * k);
                        let a = 1.0 - ((k - 0.7) / 0.3).clamp(0.0, 1.0);
                        if let Some(b) = self.gfx.solid(rgba(th.text.0, th.text.1, th.text.2, 0.75 * a)) {
                            dc.FillRectangle(&rect(px, py, 3.0 * u, 3.6 * u), &b);
                        }
                    }
                }
                // dropped files: the file's own icon arcs down into the open bin, shrinking
                if let Some((3, t)) = fx {
                    if t < 0.62 {
                        let k = t / 0.62;
                        let ease = k * k * (3.0 - 2.0 * k);
                        let (count, bmp) = match &self.trash_drop_icon {
                            Some((b, n)) => (*n, b.clone()),
                            None => (1, None),
                        };
                        let fade = 1.0 - ((k - 0.78) / 0.22).clamp(0.0, 1.0);
                        for copy in (0..count.min(2)).rev() {
                            let lag = copy as f32 * 0.12;
                            let kk = (ease - lag).clamp(0.0, 1.0);
                            let side = 6.0 + copy as f32 * 3.0;
                            // from up and to the side, over the rim, into the opening
                            let px = 12.0 + side * (1.0 - kk);
                            let py = -15.0 + 25.0 * kk - 6.0 * (kk * std::f32::consts::PI).sin();
                            let sz = (15.0 - 10.0 * kk) * u;
                            let (qx, qy) = p(px, py);
                            let r = rect(qx - sz / 2.0, qy - sz / 2.0, sz, sz);
                            let ang = -0.5 * kk;
                            let (c, s) = (ang.cos(), ang.sin());
                            let m = Matrix3x2::translation(-qx, -qy) * Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: 0.0, M32: 0.0 } * Matrix3x2::translation(qx, qy);
                            dc.SetTransform(&(m * body * base));
                            let alpha = fade * if copy == 0 { 1.0 } else { 0.55 };
                            match &bmp {
                                Some(b) => Gfx::draw_bitmap(dc, b, r, alpha, None),
                                None => {
                                    // no icon: a little page with a folded corner
                                    if let Some(b) = self.gfx.solid(rgba(th.text.0, th.text.1, th.text.2, 0.8 * alpha)) {
                                        dc.FillRoundedRectangle(&rounded(rect(r.left + sz * 0.15, r.top, sz * 0.7, sz), sz * 0.08), &b);
                                    }
                                }
                            }
                            dc.SetTransform(&(body * base));
                        }
                    }
                }
                // emptied: the papers fly up and out, fading
                if let Some((2, t)) = fx {
                    let k = (t / 0.9).clamp(0.0, 1.0);
                    for (i, (dx, spin)) in [(-7.0f32, -1.0f32), (0.0, 0.4), (7.0, 1.0)].iter().enumerate() {
                        let px = 10.8 + dx * k;
                        let py = 6.0 - (14.0 + i as f32 * 3.0) * k + 18.0 * k * k;
                        let (qx, qy) = p(px, py);
                        let a = (1.0 - k) * 0.7;
                        if let Some(b) = self.gfx.solid(rgba(th.text.0, th.text.1, th.text.2, a)) {
                            let r = rect(qx, qy, 2.6 * u, 3.2 * u);
                            let ang = spin * k * 2.4;
                            let (c, s) = (ang.cos(), ang.sin());
                            let (mx, my) = (qx + 1.3 * u, qy + 1.6 * u);
                            let m = Matrix3x2::translation(-mx, -my) * Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: 0.0, M32: 0.0 } * Matrix3x2::translation(mx, my);
                            dc.SetTransform(&(m * body * base));
                            dc.FillRectangle(&r, &b);
                            dc.SetTransform(&(body * base));
                        }
                    }
                }
                // the body: tapered sides and two ribs
                self.gfx.stroke_path(dc, &[p(6.5, 7.6), p(7.5, 19.0), p(8.6, 20.4), p(15.4, 20.4), p(16.5, 19.0), p(17.5, 7.6)], ink, w, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
                self.gfx.stroke_path(dc, &[p(10.2, 10.5), p(10.4, 17.4)], ink, w * 0.8, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
                self.gfx.stroke_path(dc, &[p(13.8, 10.5), p(13.6, 17.4)], ink, w * 0.8, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
                // the lid: hinged at its right end, tips up and back
                let lid = self.trash_lid;
                let (hx, hy) = p(19.5, 7.0);
                let ang = -lid * 0.75;
                let (c, s) = (ang.cos(), ang.sin());
                let hinge = Matrix3x2::translation(-hx, -hy)
                    * Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: 0.0, M32: 0.0 }
                    * Matrix3x2::translation(hx, hy - lid * 1.5 * u);
                dc.SetTransform(&(hinge * body * base));
                self.gfx.stroke_path(dc, &[p(4.5, 7.0), p(19.5, 7.0)], ink, w, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
                self.gfx.stroke_path(dc, &[p(10.0, 7.0), p(10.0, 5.0), p(14.0, 5.0), p(14.0, 7.0)], ink, w, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
                dc.SetTransform(&base);
            }
        }

        /// Reads the Recycle Bin again (every few seconds, and after it changes).
        fn refresh_trash(&mut self, force: bool) {
            // (Windows reads every drive's bin for this, which can stall on a sleeping or cloud
            // drive: it is read on a worker, and the answer is picked up on a later tick)
            static READ: Mutex<Option<(u64, u64)>> = Mutex::new(None);
            static BUSY: AtomicBool = AtomicBool::new(false);
            if (force || self.trash_at.elapsed() > Duration::from_secs(4)) && !BUSY.swap(true, Ordering::SeqCst) {
                self.trash_at = Instant::now();
                std::thread::spawn(|| {
                    let s = crate::trash::state();
                    if let Ok(mut r) = READ.lock() {
                        *r = Some(s);
                    }
                    BUSY.store(false, Ordering::SeqCst);
                    post(WM_APP_WAKE);
                });
            }
            if let Some(now) = READ.lock().ok().and_then(|mut r| r.take()) {
                if self.trash.0 == u64::MAX {
                    self.trash = now;
                    self.moving = true;
                } else if now != self.trash {
                    // something went in: it gulps; emptied: it shakes the papers out
                    let just_dropped = self.trash_dropped_at.is_some_and(|at| at.elapsed() < Duration::from_secs(12));
                    if now.0 > self.trash.0 && !just_dropped {
                        self.trash_drop_icon = None;
                        self.trash_fx = Some((1, Instant::now()));
                    } else if now.0 == 0 && self.trash.0 > 0 {
                        self.trash_fx = Some((2, Instant::now()));
                    }
                    self.trash = now;
                    self.moving = true;
                }
            }
        }

        // —— File Shelf: drag and drop ——

        fn drag_enter(&mut self) {
            self.dropping = true;
            self.hide_at = None;
            self.set_shown(true);
            self.layout();
            self.moving = true;
        }

        fn drag_leave(&mut self) {
            self.dropping = false;
            self.trash_drop = false;
            self.layout();
            self.hide_at = Some(Instant::now() + Duration::from_millis(900));
            self.moving = true;
        }

        /// Files dragged over the bar: is it the Recycle Bin they're over?
        pub(super) fn drag_over(&mut self, sx: i32, sy: i32) {
            // (`placed` is where the glass is; the head room above it is not part of it)
            let Some((left, top, _, _)) = self.placed else { return };
            let (x, y) = ((sx - left) as f32 / self.scale, (sy - top) as f32 / self.scale);
            let over = self.rects.trash.as_ref().is_some_and(|t| inside(t, x, y));
            if over != self.trash_drop {
                self.trash_drop = over;
                self.moving = true;
            }
        }

        fn drag_drop(&mut self, paths: Vec<String>) {
            if std::mem::take(&mut self.trash_drop) {
                // dropped on the Recycle Bin: in they go
                self.dropping = false;
                self.layout();
                self.moving = true;
                if !paths.is_empty() {
                    // the file's own icon flies in (and the bar stays up to see it)
                    // its type's icon: never opens the file (a cloud file would have to download)
                    let first = std::path::Path::new(&paths[0]);
                    let ext = if first.is_dir() { "folder".to_string() } else { first.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default() };
                    // (not waited for: the bar must not stand still)
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || tx.send(crate::taskbar_apps::file_type_icon_data_uri(&ext, 48)));
                    let icon = rx
                        .recv_timeout(Duration::from_millis(250))
                        .ok()
                        .flatten()
                        .and_then(|uri| data_uri_bytes(&uri))
                        .and_then(|bytes| self.gfx.decode(&bytes));
                    self.trash_drop_icon = Some((icon, paths.len()));
                    crate::trash::recycle(paths);
                    self.trash_fx = Some((3, Instant::now()));
                    self.trash_dropped_at = Some(Instant::now());
                    self.hide_at = Some(Instant::now() + Duration::from_millis(1800));
                }
                self.trash_at = Instant::now() - Duration::from_secs(10);
                return;
            }
            self.dropping = false;
            self.layout();
            self.hide_at = Some(Instant::now() + Duration::from_millis(1500));
            self.moving = true;
            if paths.is_empty() {
                return;
            }
            let (app, slot) = (self.app.clone(), self.data.clone());
            std::thread::spawn(move || {
                if let Err(e) = crate::shelf::add_now(&app, &paths) {
                    shelf_note(e);
                }
                refresh_shelf(app, slot);
            });
        }

        fn shelf_action(&mut self, action: Action) {
            let (app, slot) = (self.app.clone(), self.data.clone());
            let owner = self.hwnd.0 as isize;
            let path_of = |i: usize| self.shelf.get(i).map(|e| e.path.clone());
            match action {
                Action::ShelfOpen(i) => {
                    if let Some(path) = path_of(i) {
                        let _ = self.app.opener().open_path(path, None::<&str>);
                    }
                    self.close_popover();
                }
                Action::ShelfReveal(i) => {
                    if let Some(path) = path_of(i) {
                        let _ = crate::shelf::shelf_reveal(path);
                    }
                    self.close_popover();
                }
                Action::ShelfCopy(i) => {
                    if let Some(path) = path_of(i) {
                        std::thread::spawn(move || match crate::shelf::copy_now(owner, &[path]) {
                            Ok(()) => shelf_note("Copied — paste it in File Explorer"),
                            Err(e) => shelf_note(e),
                        });
                    }
                }
                Action::ShelfCopyAll => {
                    let paths: Vec<String> = self.shelf.iter().map(|e| e.path.clone()).collect();
                    std::thread::spawn(move || match crate::shelf::copy_now(owner, &paths) {
                        Ok(()) => shelf_note("All copied"),
                        Err(e) => shelf_note(e),
                    });
                }
                Action::ShelfRemove(i) => {
                    if let Some(name) = self.shelf.get(i).map(|e| e.name.clone()) {
                        std::thread::spawn(move || {
                            if let Err(e) = crate::shelf::remove_now(&app, &name) {
                                shelf_note(e);
                            }
                            refresh_shelf(app, slot);
                        });
                    }
                }
                Action::ShelfClear => {
                    std::thread::spawn(move || {
                        if let Err(e) = crate::shelf::clear_now(&app) {
                            shelf_note(e);
                        }
                        refresh_shelf(app, slot);
                    });
                }
                Action::ShelfPaste => {
                    std::thread::spawn(move || {
                        match crate::shelf::paste_now(&app) {
                            Ok(()) => shelf_note("Pasted"),
                            Err(e) => shelf_note(e),
                        }
                        refresh_shelf(app, slot);
                    });
                }
                _ => {}
            }
        }

        fn paint_start(&mut self, dc: &ID2D1DeviceContext) {
            let r = self.rects.start;
            let size = r.right - r.left;
            let hover = self.mix(Hit::Start);
            let pressed = self.pressed == Hit::Start && self.hover == Hit::Start;
            let g = &self.gfx;
            // The Start square's colour: chosen in settings, or the theme's own.
            let (fill, ink) = start_color(&self.prefs.start_color).unwrap_or(if self.th.light {
                (self.th.card_hover, self.th.text)
            } else {
                ((18, 18, 20, 1.0), (255, 255, 255, 1.0))
            });
            let light_square = (fill.0 as u32 + fill.1 as u32 + fill.2 as u32) > 500;
            unsafe {
                let s = if pressed { 0.93 } else { 1.0 };
                let (cx, cy) = center(&r);
                let half = size * s / 2.0;
                let sq = rounded(rect(cx - half, cy - half, half * 2.0, half * 2.0), size * 0.3 * s);
                if let Some(b) = g.solid(col(fill)) {
                    dc.FillRoundedRectangle(&sq, &b);
                }
                if let Some(b) = g.gradient((sq.rect.left, sq.rect.top), (sq.rect.right, sq.rect.bottom), &[
                    (0.0, rgba(255, 255, 255, 0.15 + 0.06 * hover)),
                    (0.42, rgba(255, 255, 255, 0.02 + 0.04 * hover)),
                    (1.0, rgba(255, 255, 255, 0.08 + 0.05 * hover)),
                ]) {
                    dc.FillRoundedRectangle(&sq, &b);
                }
                // The glint across the glass.
                if g.push_rounded_clip(dc, sq) {
                    if let Some(b) = g.gradient((sq.rect.left, sq.rect.top), (sq.rect.right, sq.rect.bottom), &[
                        (0.36, rgba(255, 255, 255, 0.0)),
                        (0.45, rgba(255, 255, 255, 0.14)),
                        (0.52, rgba(255, 255, 255, 0.0)),
                        (0.62, rgba(255, 255, 255, 0.0)),
                        (0.66, rgba(255, 255, 255, 0.07)),
                        (0.71, rgba(255, 255, 255, 0.0)),
                    ]) {
                        dc.FillRectangle(&sq.rect, &b);
                    }
                    Gfx::pop_clip(dc);
                }
                let rim = if light_square { rgba(0, 0, 0, 0.16 + 0.08 * hover) } else { rgba(255, 255, 255, 0.34 + 0.1 * hover) };
                if let Some(b) = g.solid(rim) {
                    dc.DrawRoundedRectangle(&sq, &b, 1.5, None);
                }
                // The capsule: a glass pill with a bright rim, in the square's ink.
                let pw = size * 0.66 * s;
                let ph = pw * 0.48;
                let pill = rounded(rect(cx - pw / 2.0, cy - ph / 2.0, pw, ph), ph / 2.0);
                if let Some(b) = g.solid(with_alpha(ink, 0.09)) {
                    dc.FillRoundedRectangle(&pill, &b);
                }
                if let Some(b) = g.gradient((0.0, pill.rect.top), (0.0, pill.rect.bottom), &[
                    (0.0, with_alpha(ink, 1.0)),
                    (1.0, with_alpha(ink, 0.5)),
                ]) {
                    dc.DrawRoundedRectangle(&pill, &b, 2.0, None);
                }
                let shine = rounded(rect(cx - pw * 0.3, cy - ph * 0.28, pw * 0.6, ph * 0.18), ph * 0.09);
                if let Some(b) = g.solid(with_alpha(ink, 0.5)) {
                    dc.FillRoundedRectangle(&shine, &b);
                }
            }
        }

        fn paint_apps(&mut self, dc: &ID2D1DeviceContext) {
            let lifted = self.dragged_app();
            for i in 0..self.apps.len() {
                let Some(slot) = self.rects.apps.get(i).copied() else { continue };
                if lifted == Some(i) {
                    // its icon is up in the air (dragout.rs)
                    continue;
                }
                if self.lent.contains(&self.apps[i].id) {
                    continue; // (Momo has it)
                }
                let (cx, _) = center(&slot);
                let mut s = self.apps[i].scale;
                if self.pressed == Hit::App(i) && self.hover == Hit::App(i) {
                    s *= 0.92;
                }
                let size = self.m.icon * s;
                let grow = (self.apps[i].scale - 1.0) / (PROFILE[0] - 1.0);
                let sway = self.swayed(&self.apps[i].id);
                // (pushed down it gets a little flatter, too)
                let (size, flat) = (size * (1.0 + 0.012 * sway), 0.03 * sway);
                let bottom = self.m.pad + (self.m.tile + self.m.icon) / 2.0 - 2.0 - 2.0 * grow.max(0.0) + sway;
                let dest = rect(cx - size / 2.0, bottom - size * (1.0 - flat), size, size * (1.0 - flat));
                let icon = self.apps[i].icon.clone();
                let bitmap = icon.as_deref().and_then(|uri| self.icon_bitmap(uri));
                let minimized = self.apps[i].minimized;
                let g = &self.gfx;
                unsafe {
                    match bitmap {
                        Some(bmp) => Gfx::draw_bitmap(dc, &bmp, dest, if minimized { 0.72 } else { 1.0 }, None),
                        None => {
                            if let Some(b) = g.solid(rgba(255, 255, 255, 0.14)) {
                                dc.FillRoundedRectangle(&rounded(dest, size * 0.28), &b);
                            }
                        }
                    }
                }
                if icon.is_none() {
                    let letter: String = self.apps[i].exe.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                    if let Some(b) = self.gfx.solid(col(self.th.text)) {
                        let brush: ID2D1Brush = b.into();
                        self.gfx.draw_text(dc, &letter, dest, 14.0 * s, 700, true, &brush);
                    }
                }
                if self.apps[i].running {
                    let a = if self.apps[i].focused { 0.95 } else { 0.55 };
                    if let Some(b) = self.gfx.solid(with_alpha(self.th.text, if self.th.light { a * 0.8 } else { a })) {
                        let dot = D2D1_ELLIPSE {
                            point: windows_numerics::Vector2 { X: cx, Y: self.m.pad + self.m.tile - 1.0 },
                            radiusX: 2.0,
                            radiusY: 2.0,
                        };
                        unsafe { dc.FillEllipse(&dot, &b) };
                    }
                }
                if let Some((Hit::App(j), text, _)) = self.badge.clone() {
                    if j == i {
                        self.paint_volume_circle(dc, cx, bottom - size / 2.0, &text);
                    }
                }
            }
        }

        fn paint_volume_circle(&mut self, dc: &ID2D1DeviceContext, cx: f32, cy: f32, text: &str) {
            let g = &self.gfx;
            unsafe {
                let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: cx, Y: cy }, radiusX: 15.0, radiusY: 15.0 };
                if let Some(b) = g.solid(rgba(10, 10, 14, 0.82)) {
                    dc.FillEllipse(&e, &b);
                }
                if let Some(b) = g.solid(rgba(10, 132, 255, 1.0)) {
                    dc.DrawEllipse(&e, &b, 2.0, None);
                }
            }
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, text, rect(cx - 15.0, cy - 15.0, 30.0, 30.0), 11.0, 700, true, &brush);
            }
        }

        fn paint_music(&mut self, dc: &ID2D1DeviceContext) {
            if self.dragging_music() {
                // it is up in the air, on its way to floating (dragout.rs)
                return;
            }
            let Some(m) = self.rects.music else { return };
            let Some(media) = self.media.clone() else { return };
            let cover = self.cover_bitmap();
            let chip = rounded(m, self.m.tile_r);
            let g = &self.gfx;
            unsafe {
                if let Some(b) = g.solid(rgba(6, 6, 7, 1.0)) {
                    dc.FillRoundedRectangle(&chip, &b);
                }
                if g.push_rounded_clip(dc, chip) {
                    if let Some(bmp) = &cover {
                        // Fill the right part with the cover, cropped to keep its shape.
                        let area = D2D_RECT_F { left: m.left + (m.right - m.left) * 0.3, ..m };
                        let size = bmp.GetSize();
                        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
                        let src_scale = (size.width / aw).min(size.height / ah);
                        let (sw, sh) = (aw * src_scale, ah * src_scale);
                        let src = rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh);
                        Gfx::draw_bitmap(dc, bmp, area, 0.8, Some(src));
                    }
                    if let Some(b) = g.gradient((m.left, 0.0), (m.right, 0.0), &[
                        (0.0, rgba(6, 6, 7, 1.0)),
                        (0.3, rgba(6, 6, 7, 0.92)),
                        (0.7, rgba(6, 6, 7, 0.35)),
                        (1.0, rgba(6, 6, 7, 0.55)),
                    ]) {
                        dc.FillRectangle(&m, &b);
                    }
                    Gfx::pop_clip(dc);
                }
                if let Some(b) = g.solid(rgba(255, 255, 255, 0.07 + 0.06 * self.mix(Hit::Music))) {
                    dc.DrawRoundedRectangle(&chip, &b, 1.0, None);
                }
            }
            let text_right = self.rects.prev.left - 6.0;
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                let brush: ID2D1Brush = b.into();
                let t = self.m.tile;
                self.gfx.draw_text(dc, media_title(&media).as_str(), D2D_RECT_F { left: m.left + 14.0, top: m.top + t * 0.07, right: text_right, bottom: m.top + t * 0.55 }, self.m.font + 1.0, 700, false, &brush);
            }
            let artist = media.artist.clone().filter(|a| !a.trim().is_empty()).or(media.app.as_deref().map(app_label)).unwrap_or_default();
            if let Some(b) = self.gfx.solid(rgba(235, 235, 245, 0.62)) {
                let brush: ID2D1Brush = b.into();
                let t = self.m.tile;
                self.gfx.draw_text(dc, artist.trim(), D2D_RECT_F { left: m.left + 14.0, top: m.top + t * 0.5, right: text_right, bottom: m.top + t * 0.87 }, self.m.font_small, 400, false, &brush);
            }
            self.paint_transport(dc, media.playing);
            // Progress under the words.
            if let Some(pct) = self.progress() {
                let track = rect(m.left + 12.0, m.bottom - 5.5, (m.right - m.left) - 26.0, 2.5);
                let g = &self.gfx;
                unsafe {
                    if let Some(b) = g.solid(rgba(255, 255, 255, 0.16)) {
                        dc.FillRoundedRectangle(&rounded(track, 1.25), &b);
                    }
                    if let Some(b) = g.solid(rgba(255, 255, 255, 1.0)) {
                        let fill = D2D_RECT_F { right: track.left + (track.right - track.left) * pct, ..track };
                        dc.FillRoundedRectangle(&rounded(fill, 1.25), &b);
                    }
                }
            }
            if let Some((Hit::Music, text, _)) = self.badge.clone() {
                let tw = self.gfx.text_width(&text, 11.0, 600) + 18.0;
                let (cx, cy) = center(&m);
                let pill = rounded(rect(cx - tw / 2.0, cy - 10.0, tw, 20.0), 10.0);
                if let Some(b) = self.gfx.solid(rgba(10, 10, 14, 0.86)) {
                    unsafe { dc.FillRoundedRectangle(&pill, &b) };
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                    let brush: ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, &text, pill.rect, 11.0, 600, true, &brush);
                }
            }
        }

        fn paint_transport(&mut self, dc: &ID2D1DeviceContext, playing: bool) {
            for (hit, r) in [(Hit::Prev, self.rects.prev), (Hit::Play, self.rects.play), (Hit::Next, self.rects.next)] {
                let hover = self.mix(hit);
                let pressed = self.pressed == hit && self.hover == hit;
                let g = &self.gfx;
                let (cx, cy) = center(&r);
                unsafe {
                    if hover > 0.01 {
                        if let Some(b) = g.solid(rgba(255, 255, 255, 0.12 * hover)) {
                            let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: cx, Y: cy }, radiusX: 13.0, radiusY: 13.0 };
                            dc.FillEllipse(&e, &b);
                        }
                    }
                }
                let s = if pressed { 0.85 } else { 1.0 };
                let Some(b) = g.solid(rgba(255, 255, 255, 1.0)) else { continue };
                let brush: ID2D1Brush = b.into();
                let u = 5.5 * s;
                match hit {
                    Hit::Play if playing => unsafe {
                        for dx in [-3.2 * s, 1.4 * s] {
                            g_bar(dc, &brush, cx + dx, cy - u * 1.05, 1.9 * s, u * 2.1);
                        }
                    },
                    Hit::Play => g.fill_polygon(dc, &[(cx - u * 0.75, cy - u), (cx + u, cy), (cx - u * 0.75, cy + u)], &brush),
                    Hit::Next => {
                        g.fill_polygon(dc, &[(cx - u, cy - u * 0.85), (cx + u * 0.55, cy), (cx - u, cy + u * 0.85)], &brush);
                        unsafe { g_bar(dc, &brush, cx + u * 0.55, cy - u * 0.85, 1.8 * s, u * 1.7) };
                    }
                    Hit::Prev => {
                        g.fill_polygon(dc, &[(cx + u, cy - u * 0.85), (cx - u * 0.55, cy), (cx + u, cy + u * 0.85)], &brush);
                        unsafe { g_bar(dc, &brush, cx - u * 0.55 - 1.8 * s, cy - u * 0.85, 1.8 * s, u * 1.7) };
                    }
                    _ => {}
                }
            }
        }

        fn paint_clock(&mut self, dc: &ID2D1DeviceContext) {
            let r = self.rects.clock;
            let hover = self.mix(Hit::Clock);
            if r.right <= r.left {
                return;
            }
            let chip = rounded(r, self.m.tile_r);
            let g = &self.gfx;
            let th = self.th;
            unsafe {
                if let Some(b) = g.solid(col(th.card)) {
                    dc.FillRoundedRectangle(&chip, &b);
                }
                if hover > 0.01 {
                    if let Some(b) = g.solid(with_alpha(th.card_hover, hover)) {
                        dc.FillRoundedRectangle(&chip, &b);
                    }
                }
                let rim = if th.light { 0.5 } else { 0.10 };
                if let Some(b) = g.gradient((0.0, r.top), (0.0, r.bottom), &[
                    (0.0, rgba(255, 255, 255, rim)),
                    (0.2, with_alpha(th.edge, th.edge.3 * 0.4)),
                    (1.0, with_alpha(th.edge, th.edge.3 * 0.4)),
                ]) {
                    dc.DrawRoundedRectangle(&chip, &b, 1.0, None);
                }
            }
            let (time, mut date) = self.clock.clone();
            let mut date_color = col(th.muted);
            if let Some((end, _)) = crate::notch_native::timer() {
                // A running timer counts down where the date was.
                let left = end.saturating_duration_since(Instant::now()).as_secs();
                date = format!("⏱ {}:{:02}", left / 60, left % 60);
                date_color = col(th.accent);
            }
            let t = self.m.tile;
            if let Some(b) = self.gfx.solid(col(th.text)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, &time, D2D_RECT_F { top: r.top + t * 0.07, bottom: r.top + t * 0.55, ..r }, self.m.font + 1.0, 700, true, &brush);
            }
            if let Some(b) = self.gfx.solid(date_color) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, &date, D2D_RECT_F { top: r.top + t * 0.52, bottom: r.top + t * 0.89, ..r }, self.m.font_small, 400, true, &brush);
            }
        }

        fn paint_line(&mut self, dc: &ID2D1DeviceContext) {
            let r = self.rects.line;
            let hover = self.mix(Hit::Line);
            let (cx, _) = center(&r);
            let inset = self.m.tile * (0.26 - 0.08 * hover);
            let line = rect(cx - 1.0, r.top + inset, 2.0, self.m.tile - 2.0 * inset);
            if let Some(b) = self.gfx.solid(with_alpha(self.th.text, 0.35 + 0.45 * hover)) {
                unsafe { dc.FillRoundedRectangle(&rounded(line, 1.0), &b) };
            }
        }

        // —— Input ——

        fn local(&self, lparam: LPARAM) -> (f32, f32) {
            let x = (lparam.0 & 0xffff) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            (x / self.scale, y / self.scale - bulge::HEAD)
        }

        fn on_move(&mut self, x: f32, y: f32) {
            if !self.tracking {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut tme);
                }
                self.tracking = true;
            }
            self.pointer = Some((x, y));
            self.hover = self.hit(x, y);
            match self.hover {
                Hit::App(i) => {
                    if self.hover_since.map(|(j, _)| j) != Some(i) {
                        self.hover_since = Some((i, Instant::now()));
                    }
                }
                _ => {
                    self.hover_since = None;
                    self.preview_quiet = None;
                    if self.preview_open() && self.preview_grace.is_none() {
                        self.preview_grace = Some(Instant::now() + Duration::from_millis(350));
                    }
                }
            }
            if !matches!(self.hover, Hit::App(i) if Some(i) == self.preview_quiet) {
                self.preview_quiet = None;
            }
            self.moving = true;
        }

        fn on_leave(&mut self) {
            self.tracking = false;
            self.pointer = None;
            self.hover = Hit::None;
            self.pressed = Hit::None;
            self.hover_since = None;
            self.preview_quiet = None;
            if self.preview_open() {
                // A moment to reach the preview above.
                self.preview_grace = Some(Instant::now() + Duration::from_millis(350));
            }
            self.moving = true;
        }

        fn anchor_css(&self, r: D2D_RECT_F) -> serde_json::Value {
            let (left, top, _, _) = self.placed.unwrap_or((0, 0, 0, 0));
            let ox = (left - self.mon.left) as f32 / self.scale;
            let oy = (top - self.mon.top) as f32 / self.scale;
            serde_json::json!({
                "left": ox + r.left, "top": oy + r.top, "right": ox + r.right, "bottom": oy + r.bottom,
            })
        }

        fn popover(&mut self, id: &str, r: D2D_RECT_F) {
            if id == "settings" {
                // native now
                self.open_settings();
                return;
            }
            let bar = rect(0.0, 0.0, self.rects.width, self.m.h);
            let _ = self.app.emit_to(
                "shell",
                "native-bar-popover",
                serde_json::json!({ "id": id, "anchor": self.anchor_css(r), "bar": self.anchor_css(bar) }),
            );
        }

        fn click(&mut self, hit: Hit) {
            match hit {
                Hit::Start => self.open_start(),
                Hit::Clock => self.toggle_popover(Kind::Clock, self.rects.clock),
                Hit::Trash => crate::trash::open(),
                Hit::Shelf => {
                    if let Some(r) = self.rects.shelf {
                        self.toggle_popover(Kind::Shelf, r);
                    }
                }
                Hit::Search | Hit::Calendar | Hit::System | Hit::Volume | Hit::Tray | Hit::Keyboard | Hit::Status => self.click_chip(hit),
                Hit::Live(i) => self.click_live(i),
                Hit::Music => {
                    self.close_popover();
                    crate::native_hub::toggle_music(&self.app);
                }
                Hit::Prev | Hit::Play | Hit::Next => {
                    let action = match hit {
                        Hit::Prev => "previous",
                        Hit::Next => "next",
                        _ => "toggle",
                    };
                    if hit == Hit::Play {
                        if let Some(m) = self.media.as_mut() {
                            // Answer at once; the next read confirms.
                            m.playing = !m.playing;
                        }
                    }
                    std::thread::spawn(move || {
                        let _ = crate::system_control::media_transport(action.to_string());
                    });
                }
                Hit::Line => {
                    std::thread::spawn(crate::bar_native::show_desktop_now);
                }
                Hit::App(i) => {
                    if self.preview_open() {
                        self.close_popover();
                    }
                    self.preview_quiet = Some(i);
                    let Some(item) = self.apps.get(i) else { return };
                    let hwnd = if item.hwnds.len() > 1 { item.focused_hwnd.or(item.hwnds.first().copied()) } else { item.hwnds.first().copied() };
                    let launch = if hwnd.is_none() { item.launch.clone() } else { None };
                    let app = self.app.clone();
                    std::thread::spawn(move || {
                        let _ = crate::taskbar_apps::activate_dock_app(app, hwnd, launch);
                    });
                }
                Hit::None => {}
            }
        }

        fn wheel(&mut self, hit: Hit, delta: i16) {
            if matches!(hit, Hit::Volume | Hit::Status) {
                self.wheel_volume(delta);
                return;
            }
            let now = Instant::now();
            let step = if now.duration_since(self.last_wheel) < Duration::from_millis(60) { 0.04 } else { 0.02 };
            self.last_wheel = now;
            let delta = if delta > 0 { step } else { -step };
            let (target, label) = match hit {
                Hit::App(i) => match self.apps.get(i) {
                    Some(a) => (a.exe.clone(), None),
                    None => return,
                },
                Hit::Music | Hit::Prev | Hit::Play | Hit::Next => match self.media.as_ref().and_then(|m| m.app.clone()) {
                    Some(app) => {
                        let pretty = app_label(&app);
                        (app, Some(pretty))
                    }
                    None => return,
                },
                _ => return,
            };
            let slot = match hit {
                Hit::App(i) => i as i64,
                _ => -1,
            };
            // Audio sessions are COM objects that want a multithreaded apartment, and
            // the bar's thread must stay free to draw: ask on a worker thread.
            std::thread::spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let vol = crate::bar_native::adjust_volume_now(&target, delta);
                let text = match (vol, label) {
                    (Some(v), Some(l)) => format!("{l} {}%", (v.level * 100.0).round()),
                    (Some(v), None) => format!("{}", (v.level * 100.0).round()),
                    (None, Some(l)) => format!("{l}: silent"),
                    (None, None) => "–".into(),
                };
                if let Ok(mut b) = BADGE_IN.lock() {
                    *b = Some((slot, text));
                }
                post(WM_APP_WAKE);
            });
        }

        fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
            match msg {
                WM_MOUSEMOVE => {
                    crate::native_desk::snow::sweep();
                    let (x, y) = self.local(lparam);
                    if self.drag_move(x, y) {
                        return Some(LRESULT(0));
                    }
                    self.on_move(x, y);
                    Some(LRESULT(0))
                }
                WM_MOUSELEAVE => {
                    self.on_leave();
                    Some(LRESULT(0))
                }
                // WM_POWERBROADCAST / PBT_APMPOWERSTATUSCHANGE: plugged in or out
                0x0218 if wparam.0 == 0x000A => {
                    island::power_changed();
                    Some(LRESULT(1))
                }
                // WM_POWERBROADCAST / PBT_POWERSETTINGCHANGE: the brightness changed
                0x0218 if wparam.0 == 0x8013 => {
                    let ps = lparam.0 as *const windows::Win32::System::Power::POWERBROADCAST_SETTING;
                    if !ps.is_null() {
                        unsafe {
                            if (*ps).PowerSetting == BRIGHTNESS_GUID && (*ps).DataLength >= 4 {
                                let level = *((*ps).Data.as_ptr() as *const u32);
                                if self.brightness_seen {
                                    island::brightness_changed(level);
                                }
                                self.brightness_seen = true;
                            }
                        }
                    }
                    Some(LRESULT(1))
                }
                // WM_DEVICECHANGE: something was plugged in or out
                0x0219 => {
                    crate::island_signals::devices_changed();
                    None
                }
                WM_CAPTURECHANGED => {
                    self.drag_cancel();
                    None
                }
                WM_LBUTTONDOWN => {
                    let (x, y) = self.local(lparam);
                    self.pressed = self.hit(x, y);
                    self.drag_press(x, y);
                    self.moving = true;
                    Some(LRESULT(0))
                }
                WM_LBUTTONUP => {
                    if self.drag_release() {
                        self.pressed = Hit::None;
                        return Some(LRESULT(0));
                    }
                    let (x, y) = self.local(lparam);
                    let hit = self.hit(x, y);
                    let pressed = std::mem::replace(&mut self.pressed, Hit::None);
                    if hit == pressed {
                        self.click(hit);
                    }
                    self.moving = true;
                    Some(LRESULT(0))
                }
                WM_RBUTTONUP if self.hover == Hit::Trash => {
                    // right-click the Recycle Bin: empty it (Windows asks first)
                    if self.trash.0 > 0 && self.trash.0 != u64::MAX {
                        crate::trash::empty();
                        self.trash_at = Instant::now() - Duration::from_secs(10);
                    }
                    Some(LRESULT(0))
                }
                WM_RBUTTONUP if self.hover == Hit::Music => {
                    // the small player: lyrics, volume, detach
                    if let Some(m) = self.rects.music {
                        self.toggle_popover(Kind::Music, m);
                    }
                    Some(LRESULT(0))
                }
                WM_RBUTTONUP => {
                    self.close_popover();
                    let bar = rect(0.0, 0.0, self.rects.width, self.m.h);
                    self.popover("settings", bar);
                    Some(LRESULT(0))
                }
                WM_MOUSEWHEEL => {
                    let mut pt = POINT {
                        x: (lparam.0 & 0xffff) as i16 as i32,
                        y: ((lparam.0 >> 16) & 0xffff) as i16 as i32,
                    };
                    unsafe {
                        let _ = ScreenToClient(self.hwnd, &mut pt);
                    }
                    let hit = self.hit(pt.x as f32 / self.scale, pt.y as f32 / self.scale - bulge::HEAD);
                    let delta = ((wparam.0 >> 16) & 0xffff) as i16;
                    self.wheel(hit, delta);
                    Some(LRESULT(0))
                }
                clear::WM_APP_WINDOWS | crate::native_hub::behind::WM_CHANGED => {
                    self.glass_message(msg, wparam.0);
                    Some(LRESULT(0))
                }
                WM_TIMER => {
                    if self.glass_look() {
                        self.glass_again(true);
                    }
                    self.refresh_trash(false);
                    self.lights_tick();
                    self.music_tick();
                    self.mem_tick();
                    self.follow_pointer();
                    self.idle_trim();
                    self.momo_perch();
                        self.momo_bar();
                    // the island's timer counts down each second
                    // (the big panel opening or closing moves the island aside or back)
                    let panel = crate::notch_native::panel_is_open();
                    let panel_moved = crate::native_bar::PANEL_WAS.swap(panel, Ordering::SeqCst) != panel;
                    if panel_moved || crate::notch_native::timer().is_some() || crate::screen_rec::recording().is_some() || crate::screen_rec::take_done_peek() {
                        if let Some(i) = self.island.as_mut() {
                            i.busy = true;
                        }
                    }
                    if let Some(len) = crate::notch_native::timer_take_done() {
                        self.layout();
                        let minutes = (len + 30) / 60;
                        if self.island.as_ref().is_some_and(|i| i.is_enabled()) {
                            crate::native_bar::notch_toast("Time's up", &format!("Your {minutes}-minute timer is done"), "bell");
                        } else {
                            let _ = self
                                .app
                                .notification()
                                .builder()
                                .title("Timer done")
                                .body(format!("Your {minutes}-minute timer has finished."))
                                .show();
                        }
                    }
                    self.refresh_live();
                    let clock = clock_strings();
                    if clock != self.clock {
                        let wider = clock.0.len() != self.clock.0.len();
                        self.clock = clock;
                        if wider {
                            self.layout();
                        }
                    }
                    if RELOAD.swap(false, Ordering::SeqCst) {
                        self.reload_settings();
                    }
                    if let Some(isl) = self.island.as_mut() {
                        isl.busy = true;
                    }
                    self.update_visibility();
                    self.place();
                    // (nothing new to see: the picture that is there stays; now and then it is
                    // drawn again all the same)
                    let sig = self.draw_sig();
                    if sig != self.drawn_sig || self.badge.is_some() || self.note.is_some() || self.popover.is_some() || self.content_drawn.is_none_or(|c| c.0.elapsed() > Duration::from_secs(5)) {
                        self.drawn_sig = sig;
                        self.render();
                    }
                    Some(LRESULT(0))
                }
                WM_APP_DATA => {
                    self.apply_snapshot();
                    Some(LRESULT(0))
                }
                WM_APP_OUTSIDE => {
                    let (x, y) = (wparam.0 as isize as i32, lparam.0 as i32);
                    let on_popover = self.popover.as_ref().is_some_and(|p| p.contains_screen(x, y));
                    let on_bar = self.visible
                        && self.placed.is_some_and(|(l, t, w, h)| x >= l && x < l + w && y >= t && y < t + h);
                    if !on_popover && !on_bar {
                        self.close_popover();
                    }
                    self.island_outside(x, y);
                    Some(LRESULT(0))
                }
                island::WM_APP_ISLAND => {
                    self.island_take_feed();
                    Some(LRESULT(0))
                }
                // WM_HOTKEY
                // WM_HOTKEY: one of the shortcuts (Hub → Settings → Shortcuts)
                0x0312 if (HOTKEY_BASE..HOTKEY_BASE + 16).contains(&(wparam.0 as i32)) => {
                    let i = (wparam.0 as i32 - HOTKEY_BASE) as usize;
                    match crate::shortcuts::ACTIONS.get(i).map(|(id, _, _)| *id) {
                        Some("spotlight") => self.open_spotlight(),
                        Some("overview") => super::overview::toggle(),
                        Some("record") => crate::screen_rec::toggle(),
                        Some("clip") => crate::gamer::clip(),
                        Some("focus") => self.toggle_focus(),
                        Some("momo") => {
                            // he comes to you, wherever you are (keep the keys down to talk)
                            if crate::pet::is_running() {
                                unsafe {
                                    let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
                                }
                                crate::momo_link::send("call");
                            }
                        }
                        Some("snip") => {
                            // the screen stands still: you draw a box, he holds what was in it
                            if crate::pet::is_running() {
                                unsafe {
                                    let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
                                }
                                crate::momo_link::send("snip");
                            }
                        }
                        Some("ruler") => crate::design::ruler(),
                        Some("overlay") => crate::gamer::toggle_overlay(),
                        Some("notifications") => self.open_notifications(),
                        Some("seethrough") => crate::seethrough::cycle_foreground(&self.app),
                        Some("clipboard") => self.open_clipboard_history(),
                        _ => {}
                    }
                    Some(LRESULT(0))
                }
                WM_APP_NOTIFS => {
                    self.moving = true;
                    Some(LRESULT(0))
                }
                WM_APP_CORNER => {
                    match wparam.0 {
                        1 => self.open_start(),
                        2 => self.open_spotlight(),
                        3 => self.open_notifications(),
                        _ => {}
                    }
                    Some(LRESULT(0))
                }
                WM_APP_SNOW => {
                    // only the glass (and the snow on it), not the icons
                    let before = std::mem::replace(&mut self.wave_only, true);
                    self.render();
                    self.wave_only = before;
                    Some(LRESULT(0))
                }
                WM_APP_WAKE => {
                    self.take_outputs();
                    self.take_search_results();
                    self.take_start_apps();
                    self.island_take_lyrics();
                    if let Some(text) = SHELF_NOTE.lock().ok().and_then(|mut n| n.take()) {
                        self.note = Some((text, Instant::now()));
                        self.moving = true;
                    }
                    if let Some((slot, text)) = BADGE_IN.lock().ok().and_then(|mut b| b.take()) {
                        let hit = if slot >= 0 { Hit::App(slot as usize) } else { Hit::Music };
                        self.badge = Some((hit, text, Instant::now() + Duration::from_millis(1200)));
                    }
                    if RELOAD.swap(false, Ordering::SeqCst) {
                        self.reload_settings();
                    }
                    self.update_visibility();
                    self.moving = true;
                    Some(LRESULT(0))
                }
                WM_DISPLAYCHANGE | WM_DPICHANGED => {
                    self.monitor();
                    self.layout();
                    self.placed = None;
                    self.place();
                    self.render();
                    Some(LRESULT(0))
                }
                _ => None,
            }
        }
    }

    unsafe fn g_bar(dc: &ID2D1DeviceContext, brush: &ID2D1Brush, x: f32, y: f32, w: f32, h: f32) {
        dc.FillRoundedRectangle(&rounded(rect(x, y, w, h), w / 2.0), brush);
    }

    thread_local! {
        static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
    }

    fn with_bar<R>(f: impl FnOnce(&mut Bar) -> R) -> Option<R> {
        BAR.with(|cell| match cell.try_borrow_mut() {
            Ok(mut guard) => guard.as_mut().map(f),
            // Re-entered from inside a handler (SetWindowPos sends messages): skip.
            Err(_) => None,
        })
    }

    extern "system" fn bar_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                WM_SETCURSOR => {
                    if let Ok(cursor) = LoadCursorW(None, IDC_ARROW) {
                        SetCursor(Some(cursor));
                    }
                    return LRESULT(1);
                }
                WM_APP_QUIT => {
                    PostQuitMessage(0);
                    return LRESULT(0);
                }
                _ => {}
            }
            crate::native_bar::watch::enter(msg);
            let handled = with_bar(|bar| bar.handle(msg, wparam, lparam));
            crate::native_bar::watch::leave();
            if let Some(Some(result)) = handled {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }

    extern "system" fn popover_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                WM_SETCURSOR => {
                    if let Ok(cursor) = LoadCursorW(None, IDC_ARROW) {
                        SetCursor(Some(cursor));
                    }
                    return LRESULT(1);
                }
                _ => {}
            }
            if msg == WM_KEYDOWN || msg == WM_CHAR {
                with_bar(|bar| bar.popover_key(msg, wparam));
                return LRESULT(0);
            }
            if let Some(Some(result)) = with_bar(|bar| bar.popover_msg(msg, wparam, lparam)) {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }

    extern "system" fn edge_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                WM_MOUSEMOVE => {
                    // (Windows also says so when the strip itself is put in its place, under a pointer
                    // that rests there: taken for a move, the bar would draw without end)
                    let mut p = POINT::default();
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
                    thread_local!(static WAS: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((i32::MIN, 0)) });
                    if WAS.replace((p.x, p.y)) == (p.x, p.y) && with_bar(|bar| bar.shown).unwrap_or(false) {
                        return LRESULT(0);
                    }
                    // The pointer reached the bottom edge: bring the bar up.
                    with_bar(|bar| {
                        bar.set_shown(true);
                        // A moment to reach the bar before auto-hide counts again.
                        bar.hide_at = Some(Instant::now() + Duration::from_millis(1400));
                        bar.moving = true;
                    });
                    LRESULT(0)
                }
                WM_SETCURSOR => {
                    if let Ok(cursor) = LoadCursorW(None, IDC_ARROW) {
                        SetCursor(Some(cursor));
                    }
                    LRESULT(1)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    pub fn run(app: AppHandle) -> Result<(), String> {
        unsafe {
            // OLE (not just COM): drag and drop needs it.
            let _ = OleInitialize(None);
            let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let cursor = LoadCursorW(None, IDC_ARROW).ok();
            let bar_class = w!("DesktopHubNativeBar");
            let edge_class = w!("DesktopHubNativeBarEdge");
            for (name, proc_) in [
                (bar_class, bar_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
                (edge_class, edge_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
                (w!("DesktopHubNativePopover"), popover_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
                (w!("DesktopHubNativeIsland"), island::island_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
                (w!("DesktopHubNativeBarGlow"), glow::glow_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
            ] {
                let wc = WNDCLASSW {
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfnWndProc: Some(proc_),
                    hInstance: hinstance.into(),
                    hCursor: cursor.unwrap_or_default(),
                    lpszClassName: name,
                    ..Default::default()
                };
                RegisterClassW(&wc);
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                bar_class,
                w!("Desktop Hub taskbar"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            let edge = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                edge_class,
                w!("Desktop Hub taskbar edge"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            // Nearly invisible, but it still receives the pointer.
            let _ = SetLayeredWindowAttributes(edge, COLORREF(0), 1, LWA_ALPHA);

            let gfx = Gfx::new().map_err(|e| format!("graphics: {e}"))?;
            let layer = Layer::over_glass(&gfx, hwnd).map_err(|e| format!("composition: {e}"))?;
            let island = island::Island::create(&gfx);
            let glow = glow::Glow::create(&gfx);
            let ghost = dragout::Ghost::create(&gfx);
            let data = Arc::new(Mutex::new(Snapshot::default()));
            let mut bar = Bar {
                app: app.clone(),
                hwnd,
                edge,
                gfx,
                layer,
                m: metrics("medium"),
                th: theme("obsidian"),
                prefs: Prefs::default(),
                popover: None,
                hook: None,
                shelf: Vec::new(),
                dropping: false,
                trash_drop: false,
                // not read yet (u64::MAX): the first read comes from a worker, without a gulp
                trash: (u64::MAX, 0),
                trash_at: Instant::now() - Duration::from_secs(10),
                trash_lid: 0.0,
                trash_fx: None,
                trash_drop_icon: None,
                trash_dropped_at: None,
                note: None,
                drop_target: None,
                hover_since: None,
                preview_app: None,
                preview_grace: None,
                preview_quiet: None,
                stats: None,
                cpu_history: Vec::new(),
                volume: None,
                net: None,
                battery: (None, None, None),
                conn: None,
                brightness: None,
                quick_busy: 0,
                outputs: Vec::new(),
                bt_others: Vec::new(),
                game: None,
                game_since: None,
                game_told: None,
                ram_busy: false,
                ram_note: None,
                layouts: None,
                events: Vec::new(),
                brightness_seen: false,
                tray: Vec::new(),
                search_hits: Vec::new(),
                search_selected: 0,
                search_armed: None,
                search_seq: 0,
                search_list: Vec::new(),
                search_waiting: false,
                search_enter: false,
                search_mouse: (0, 0),
                start_apps: Vec::new(),
                start_groups: Vec::new(),
                start_loading: false,
                live_vals: Vec::new(),
                live_ids: Vec::new(),
                settings_adding: false,
                wall: None,
                wall_checked: None,
                clear: Default::default(),
                start_icons: std::collections::HashMap::new(),
                start_read: None,
                focus_return: 0,
                scale: 1.0,
                mon: RECT::default(),
                follow_mon: 0,
                follow_wait: 0,
                trimmed: None,
                started: Instant::now(),
                content: None,
                content_drawn: None,
                apps: Vec::new(),
                media: None,
                media_at: Instant::now(),
                icons: HashMap::new(),
                cover: None,
                rects: Rects::default(),
                pointer: None,
                hover: Hit::None,
                pressed: Hit::None,
                tracking: false,
                shown: false,
                reveal: 0.0,
                tween: None,
                auto_hide: true,
                fullscreen: false,
                hide_at: None,
                intro_until: Some(Instant::now() + Duration::from_secs_f32(island::HELLO_TOTAL - 0.3)),
                badge: None,
                hover_mix: HashMap::new(),
                last: Instant::now(),
                moving: true,
                data: data.clone(),
                last_wheel: Instant::now(),
                clock: clock_strings(),
                placed: None,
                visible: false,
                island,
                glow,
                bulge_x: 0.0,
                bulge_xv: 0.0,
                bulge_a: 0.0,
                bulge_av: 0.0,
                wave_a: 0.0,
                wave_t: 0.0,
                wave_beats: Vec::new(),
                wave_avg: 0.0,
                wave_last_beat: -1.0,
                lights_step: 0,
                song_at: None,
                mem_at: 0,
                lights_at: Instant::now(),
                wave_flash: 0.0,
                region_at: None,
                drawn_sig: 0,
                wave_only: false,
                wave_level: 0.0,
                region_key: None,
                drag_out: None,
                ghost,
                removed: dragout::load_removed(&app),
                sway: HashMap::new(),
                lent: Vec::new(),
            };
            let target = drop::into_target(drop::DropTarget::new());
            let _ = RegisterDragDrop(hwnd, &target);
            let _ = RegisterDragDrop(edge, &target);
            bar.drop_target = Some(target);
            bar.monitor();
            bar.reload_settings();
            RELOAD.store(false, Ordering::SeqCst);
            bar.layout();
            // After the hello: rise once, then auto-hide (if it's set to) takes over.
            bar.hide_at = Some(Instant::now() + Duration::from_secs_f32(island::HELLO_TOTAL + 2.5));
            BAR.with(|cell| *cell.borrow_mut() = Some(bar));
            BAR_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
            if STOP_ASKED.swap(false, Ordering::SeqCst) {
                // Desktop mode ended while this window was being made.
                post(WM_APP_QUIT);
            }
            emit_state(&app, true);
            spawn_data_thread(app.clone(), data);
            let feed = island::start_feeds(&app);
            SetTimer(Some(hwnd), TIMER_TICK, 500, None);
            // the clipboard history (in memory only, for Spotlight's "clip")
            crate::notch_panel::start_clipboard_history();
            // the hot corners (the shortcuts are registered with the settings)
            super::overview::start_corners(corner_act);
            // the screen's brightness, as Windows changes it (for the island)
            let _ = windows::Win32::System::Power::RegisterPowerSettingNotification(
                windows::Win32::Foundation::HANDLE(hwnd.0),
                &BRIGHTNESS_GUID,
                windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE,
            );

            let mut msg = MSG::default();
            let mut frame_at = Instant::now();
            'run: loop {
                let (bar_moves, island_moves) = with_bar(|b| {
                    let light = b.island.as_ref().is_some_and(|i| i.busy) || b.glow.as_ref().is_some_and(|g| g.busy);
                    (b.moving || b.tween.is_some(), light)
                })
                .unwrap_or((false, false));
                // (a window is moved about behind the glass: that is followed at every picture
                // the screen shows, whatever else moves)
                let follows = with_bar(|b| b.glass_follows()).unwrap_or(false);
                if bar_moves || island_moves || follows {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        if msg.message == WM_QUIT {
                            break 'run;
                        }
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    // Only the island moves: leave the bar's picture alone.
                    with_bar(|b| {
                        if bar_moves {
                            b.frame();
                        } else if island_moves {
                            let t0 = Instant::now();
                            b.island_frame();
                            let t1 = Instant::now();
                            b.glow_frame();
                            probe_frames(0, t1 - t0, t1.elapsed(), Duration::ZERO);
                        }
                    });
                    // Pace by time, not by the screen (a 165 Hz screen would draw 165 frames a
                    // second): about 60 a second while you interact, 30 when only the music
                    // moves. Each wait lines up with a composition pass.
                    let music_only = with_bar(|b| {
                        (b.wave_only || !bar_moves && b.island.as_ref().is_some_and(|i| i.calm))
                            && b.island.as_ref().is_none_or(|i| i.resting())
                            && b.drag_out.is_none()
                    })
                    .unwrap_or(false);
                    // only the music moving: 25 frames a second is smooth enough for bars and waves
                    let budget = Duration::from_micros(if music_only { 40_000 } else { 16_600 });
                    loop {
                        let _ = DwmFlush();
                        with_bar(|b| b.glass_follow());
                        if !(bar_moves || island_moves) || frame_at.elapsed() + Duration::from_millis(2) >= budget {
                            break;
                        }
                    }
                    frame_at = Instant::now();
                } else {
                    let got = GetMessageW(&mut msg, None, 0, 0);
                    if got.0 <= 0 {
                        break 'run;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            let _ = KillTimer(Some(hwnd), TIMER_TICK);
            island::stop_feeds(&app, feed);
            BAR_HWND.store(0, Ordering::SeqCst);
            RUNNING.store(false, Ordering::SeqCst);
            LEVEL_ON.store(false, Ordering::SeqCst);
            let _ = RevokeDragDrop(hwnd);
            let _ = RevokeDragDrop(edge);
            if let Some(mut bar) = BAR.with(|cell| cell.borrow_mut().take()) {
                if let Some(p) = bar.popover.take() {
                    p.destroy();
                }
                if let Some(isl) = bar.island.take() {
                    isl.destroy();
                }
                if let Some(g) = bar.glow.take() {
                    g.destroy();
                }
                if let Some(g) = bar.ghost.take() {
                    g.destroy();
                }
                bar.unhook();
            }
            let _ = DestroyWindow(edge);
            let _ = DestroyWindow(hwnd);
            OleUninitialize();
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::app_label;

        #[test]
        fn app_ids_read_as_names() {
            assert_eq!(app_label("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Media Player");
            assert_eq!(app_label("Spotify.exe"), "Spotify");
            assert_eq!(app_label("C:\\Apps\\foobar2000.exe"), "Foobar2000");
            assert_eq!(app_label("Contoso.Player_abc123!App"), "App");
        }
    }
}
