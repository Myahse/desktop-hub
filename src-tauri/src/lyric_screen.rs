//! The sleep screen: the song's words, full screen, when music plays and you've been away for
//! a few minutes (any key or the mouse puts it away). How the words look is in
//! `lyric_styles`; the Music window shows the same.
//!
//! Lyrics are timed by line, so a line's words are spread over it by their length.

use crate::lyric_styles::Stage;
use crate::lyrics::Lyrics;
use crate::native_bar::gfx::{rect, rgba, Gfx, Layer};
use crate::system_control::MediaSessionInfo;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;

/// Away this long, with music playing: the sleep screen comes up.
const AFTER_MS: u64 = 5 * 60_000;
const INK: (u8, u8, u8) = (255, 238, 234);

/// Words shown together: threes, without leaving one alone at the end.
pub(crate) fn phrases(words: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < words {
        let left = words - at;
        let n = if left == 4 { 2 } else { left.min(3) };
        out.push((at, at + n));
        at += n;
    }
    out
}

/// When each word of a line starts (ms from the line's own start); `next`: the line after it.
pub(crate) fn word_starts(words: &[&str], next: Option<i64>) -> Vec<i64> {
    // how long the line is sung: until the next one, but not dragged out over a pause
    let most = 500 + 520 * words.len() as i64;
    let len = next.unwrap_or(most).clamp(200, most);
    let weight = |w: &str| w.chars().count() as i64 + 2;
    let total: i64 = words.iter().map(|w| weight(w)).sum();
    let mut sung = 0;
    words
        .iter()
        .map(|w| {
            let at = len * 9 / 10 * sung / total.max(1);
            sung += weight(w);
            at
        })
        .collect()
}

/// The date and tall, narrow digits at the top of `area`. Returns where they end.
pub fn draw_clock(gfx: &mut Gfx, dc: &ID2D1DeviceContext, area: D2D_RECT_F, alpha: f32) -> f32 {
    let h = area.bottom - area.top;
    let cx = (area.left + area.right) / 2.0;
    let now = chrono::Local::now();
    let size = (h * 0.17).clamp(44.0, 170.0);
    let small = (size * 0.15).clamp(11.0, 24.0);
    if let Some(b) = gfx.solid(rgba(INK.0, INK.1, INK.2, alpha * 0.75)) {
        let px = small.round();
        gfx.draw_text(dc, &now.format("%a %-d %b").to_string(), rect(area.left, area.top + small - px, area.right - area.left, px * 2.0), px, 600, true, &b.into());
    }
    // the desktop clock's digits: drawn tall, with one even, round line
    let (top, dh) = (area.top + small * 2.3, size * 1.12);
    let (dw, gap, dots) = (dh * 0.4, dh * 0.045, dh * 0.13);
    // (in steps: a drawing is kept for each)
    let a = (alpha * 0.92 * 20.0).round() / 20.0;
    let mut x = cx - (dw * 4.0 + dots + gap * 4.0) / 2.0;
    for (i, c) in now.format("%H%M").to_string().bytes().enumerate() {
        if i == 2 {
            if let Some(b) = gfx.solid(rgba(INK.0, INK.1, INK.2, a)) {
                for y in [0.4, 0.62] {
                    let dot = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x + dots / 2.0, Y: top + dh * y }, radiusX: dh * 0.036, radiusY: dh * 0.036 };
                    unsafe { dc.FillEllipse(&dot, &b) };
                }
            }
            x += dots + gap;
        }
        gfx.svg(dc, &crate::native_desk::widgets::time::digit_svg((c - b'0') as usize, (INK.0, INK.1, INK.2, a)), x, top, dw, dh);
        x += dw + gap;
    }
    top + dh
}

// ——— the sleep screen ———

static OPEN: AtomicBool = AtomicBool::new(false);

/// What the sleep screen plays, read once a second by its own thread.
#[derive(Default)]
struct Song {
    media: Option<MediaSessionInfo>,
    at: Option<Instant>,
    lyrics: Option<Lyrics>,
    /// Its cover: which one, and the file.
    cover: String,
    bytes: Option<std::sync::Arc<Vec<u8>>>,
}

static SONG: Mutex<Song> = Mutex::new(Song { media: None, at: None, lyrics: None, cover: String::new(), bytes: None });

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// (LUCENT_PROBE_AWAY: other seconds, for testing)
fn after_ms() -> u64 {
    std::env::var("LUCENT_PROBE_AWAY").ok().and_then(|v| v.parse::<u64>().ok()).map_or(AFTER_MS, |s| s * 1000)
}

fn switched_on(app: &AppHandle) -> bool {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "dock_bar_prefs").ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("sleepScreen").and_then(|s| s.as_bool()))
        .unwrap_or(true)
}

/// From the taskbar's data thread: opens the sleep screen when music plays and nobody has
/// touched the PC for a while. Only for music apps: a video in a browser is being watched.
pub fn watch(app: &AppHandle, media: Option<&MediaSessionInfo>, fullscreen: bool) {
    let music = media.is_some_and(|m| m.playing && m.app.as_deref().is_some_and(crate::media_native::is_music_app));
    // (looked at every time: it has to be, to know)
    let idle = crate::island_extras::idle_ms();
    if !music || fullscreen || is_open() || idle < after_ms() || crate::game_mode::active() || !switched_on(app) {
        return;
    }
    open();
}

/// A name for a cover (some players give the whole picture as its address).
fn short(art: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    art.hash(&mut h);
    format!("{:x}", h.finish())
}

fn read_songs() {
    let mut key = String::new();
    let mut cover = String::new();
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().ok();
    while is_open() || crate::lyric_desk::is_open() {
        let media = crate::system_control::media_cached(Duration::from_millis(900));
        let at = Instant::now();
        let new = media.as_ref().map(|m| format!("{}\u{1}{}", m.title, m.artist.as_deref().unwrap_or(""))).unwrap_or_default();
        let changed = new != key;
        if let Ok(mut s) = SONG.lock() {
            s.media = media.clone();
            s.at = Some(at);
            if changed {
                s.lyrics = None;
            }
        }
        // (the cover can come a little after the song)
        let art = media.as_ref().and_then(|m| m.artwork.clone()).unwrap_or_default();
        if art != cover {
            let bytes = if art.is_empty() { None } else { crate::native_hub::ui::fetch(&client, &art) };
            if let Ok(mut s) = SONG.lock() {
                (s.cover, s.bytes) = (short(&art), bytes.map(std::sync::Arc::new));
            }
            cover = art;
        }
        if changed {
            key = new;
            if let Some(m) = &media {
                let found = crate::lyrics::lookup(&m.title, m.artist.as_deref().unwrap_or(""), m.duration_ms.map(|d| d.max(0) as u64));
                if let Ok(mut s) = SONG.lock() {
                    s.lyrics = found;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1000));
    }
    if let Ok(mut s) = SONG.lock() {
        *s = Song::default();
    }
}

/// Reads what plays, for the sleep screen and the desktop, as long as one of them is there.
pub(crate) fn follow_songs() {
    static READING: AtomicBool = AtomicBool::new(false);
    if READING.swap(true, Ordering::SeqCst) {
        return;
    }
    let made = std::thread::Builder::new().name("lyric-songs".into()).spawn(|| loop {
        read_songs();
        READING.store(false, Ordering::SeqCst);
        // (one of them opened just as this ended)
        if !(is_open() || crate::lyric_desk::is_open()) || READING.swap(true, Ordering::SeqCst) {
            break;
        }
    });
    if made.is_err() {
        READING.store(false, Ordering::SeqCst);
    }
}

/// Where the song is, without the little jumps between two answers of the player.
#[derive(Default)]
pub(crate) struct Steady(Option<(Instant, f64)>);

impl Steady {
    fn at(&mut self, told: i64, playing: bool) -> i64 {
        let now = Instant::now();
        let to = told as f64;
        let pos = match self.0 {
            Some((then, was)) if playing => {
                let dt = (now - then).as_secs_f64() * 1000.0;
                let here = was + dt;
                // a small difference is made up for bit by bit, never going back
                if (to - here).abs() < 700.0 { (here + (to - here) * (dt / 900.0).min(0.2)).max(was) } else { to }
            }
            Some((_, was)) if (to - was).abs() < 700.0 => was,
            _ => to,
        };
        self.0 = Some((now, pos));
        pos as i64
    }
}

/// Gives the stage what plays; where the song is, and whether it plays.
pub(crate) fn song_now(stage: &mut Stage, gfx: &mut Gfx, steady: &mut Steady) -> (i64, bool) {
    let Ok(s) = SONG.lock() else { return (0, false) };
    let bytes = (!stage.has_cover(&s.cover)).then(|| (s.cover.clone(), s.bytes.clone()));
    let now = s.media.as_ref().map(|i| {
        let run = if i.playing { s.at.map_or(0, |a| a.elapsed().as_millis() as i64) } else { 0 };
        stage.song(&i.title, i.artist.as_deref().unwrap_or(""), s.lyrics.as_ref());
        (i.position_ms.unwrap_or(0) + run, i.playing)
    });
    drop(s);
    if let Some((key, file)) = bytes {
        let art = file.and_then(|b| gfx.decode_max(&b, 640));
        stage.cover(gfx, &key, art);
    }
    now.map_or((0, false), |(pos, playing)| (steady.at(pos, playing), playing))
}

/// Opens the sleep screen now.
pub fn open() {
    if OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    follow_songs();
    let made = std::thread::Builder::new().name("lyric-screen".into()).spawn(|| {
        let _ = win::run();
        OPEN.store(false, Ordering::SeqCst);
        crate::native_bar::gfx::trim();
    });
    if made.is_err() {
        OPEN.store(false, Ordering::SeqCst);
    }
}

mod win {
    use super::*;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// LUCENT_PROBE_SLEEP=1 (testing): a small one, behind every window, with made-up words.
    pub(super) fn testing() -> bool {
        std::env::var_os("LUCENT_PROBE_SLEEP").is_some()
    }

    pub(super) fn run() -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let hinst = GetModuleHandleW(None)?;
            let class = w!("DesktopHubSleepScreen");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst.into(), lpszClassName: class, ..Default::default() });
            // the screen you were last on
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut info);
            let r = info.rcMonitor;
            let test = testing();
            let (w, h) = if test { (1200, 750) } else { (r.right - r.left, r.bottom - r.top) };
            let over = if test { WINDOW_EX_STYLE(0) } else { WS_EX_TOPMOST };
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | over,
                class,
                w!("Desktop Hub sleep screen"),
                WS_POPUP,
                r.left,
                r.top,
                w,
                h,
                None,
                None,
                Some(hinst.into()),
                None,
            )?;
            let made = Gfx::apart().and_then(|g| Layer::new(&g, hwnd).map(|l| (g, l)));
            if let Ok((mut gfx, mut layer)) = made {
                let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                if test {
                    let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                play(hwnd, &mut gfx, &mut layer, w as u32, h as u32, scale);
                crate::native_bar::gfx::forget_copies();
                drop(layer);
                gfx.settle();
            }
            let _ = DestroyWindow(hwnd);
        }
        Ok(())
    }

    unsafe fn play(hwnd: HWND, gfx: &mut Gfx, layer: &mut Layer, w: u32, h: u32, scale: f32) {
        let test = testing();
        let opened = Instant::now();
        let mut closing: Option<Instant> = None;
        let mut silent: Option<Instant> = None;
        let mut stage = Stage::new();
        let made_up = crate::lyric_styles::demo();
        let mut raised = Instant::now();
        let mut steady = Steady::default();
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // you're back: any key, click or move of the mouse (the click that opened it aside)
            let up = opened.elapsed();
            let idle = crate::island_extras::idle_ms();
            let back = !test && up > Duration::from_millis(1500) && idle < up.as_millis() as u64 - 1400;
            let (pos, playing) = if test {
                stage.song("Paper Houses", "The Demo Band", Some(&made_up));
                (up.as_millis() as i64 % 36_000, true)
            } else {
                song_now(&mut stage, gfx, &mut steady)
            };
            silent = if playing { None } else { silent.or(Some(Instant::now())) };
            let over = silent.is_some_and(|t| t.elapsed() > Duration::from_secs(60)) || (test && up > Duration::from_secs(40));
            if closing.is_none() && (back || over) {
                closing = Some(Instant::now());
            }
            let fade = match closing {
                Some(t) => 1.0 - t.elapsed().as_secs_f32() / 0.18,
                None => (up.as_secs_f32() / 0.8).min(1.0),
            };
            if fade <= 0.0 {
                break;
            }
            let fading = closing.is_some() || up < Duration::from_millis(900);
            if playing {
                crate::native_bar::hear();
            }
            let mut busy = fading;
            if let Ok(dc) = layer.begin(gfx, w, h, scale) {
                let all = rect(0.0, 0.0, w as f32 / scale, h as f32 / scale);
                dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
                let faded = fade < 1.0 && Gfx::push_opacity(&dc, all, fade);
                busy |= stage.paint(gfx, &dc, all, pos, playing, crate::lyric_styles::choice());
                if faded {
                    Gfx::pop_clip(&dc);
                }
                let _ = layer.end(gfx);
            }
            // stay above things that put themselves on top
            if !test && raised.elapsed() > Duration::from_secs(1) {
                raised = Instant::now();
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            std::thread::sleep(Duration::from_millis(if busy { 15 } else if playing { 30 } else { 200 }));
        }
    }

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            // no pointer on it
            WM_SETCURSOR => {
                let _ = SetCursor(None);
                LRESULT(1)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_never_jumps_back_a_little() {
        let mut s = Steady::default();
        assert_eq!(s.at(10_000, true), 10_000);
        // the player says a bit less than it did: no word is sung twice
        assert!(s.at(9_800, true) >= 10_000);
        // but it follows when you go somewhere else in the song
        assert_eq!(s.at(60_000, true), 60_000);
        assert_eq!(s.at(5_000, false), 5_000);
    }

    #[test]
    fn words_are_spread_over_their_line() {
        let w = ["one", "little", "demo", "line", "here"];
        let v = word_starts(&w, Some(3000));
        assert!(v[0] == 0 && v.windows(2).all(|x| x[0] < x[1]) && v[4] < 3000);
        // a pause after the line doesn't drag it out
        assert_eq!(word_starts(&w, Some(60_000)), word_starts(&w, None));
    }

    #[test]
    fn no_word_is_left_alone() {
        for n in 2..30 {
            let p = phrases(n);
            assert_eq!((p[0].0, p[p.len() - 1].1), (0, n));
            assert!(p.iter().all(|(a, b)| b - a >= 2 && b - a <= 3), "{n} {p:?}");
        }
    }
}
