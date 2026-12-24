//! The song's words, big on black: a thin clock on top, and the words popping in as they are
//! sung, the strongest one huge. It is the player card on the Hub's Music page, and, full
//! screen, the sleep screen when music plays and you've been away for a few minutes (any key
//! or the mouse puts it away).
//!
//! Lyrics are timed by line, so a line's words are spread over it by their length.

use crate::lyrics::{LyricLine, Lyrics};
use crate::native_bar::gfx::{rect, rgba, Gfx, Layer};
use crate::system_control::MediaSessionInfo;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows_numerics::Matrix3x2;

/// Away this long, with music playing: the sleep screen comes up.
const AFTER_MS: u64 = 5 * 60_000;
/// A word takes this long to pop in.
const POP_MS: i64 = 240;
/// Nothing sung for this long after a line: the title comes back.
const REST_MS: i64 = 7000;
const INK: (u8, u8, u8) = (255, 238, 234);

// ——— what to show at a moment ———

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moment {
    /// The words together on screen, and how far each has popped in (0–1).
    words: Vec<(String, f32)>,
    /// Which one is the big one, and the sign next to it.
    hero: usize,
    sign: Option<&'static str>,
    /// The song's title and artist rather than its words.
    title: bool,
    /// Changes when something new shows.
    pub key: (usize, usize, usize),
    /// A word is popping in: draw every frame.
    pub busy: bool,
}

/// Words shown together: threes, without leaving one alone at the end.
fn phrases(words: usize) -> Vec<(usize, usize)> {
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

fn sign_for(word: &str) -> Option<&'static str> {
    let w: String = word.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    Some(match w.as_str() {
        "heart" | "hearts" | "love" | "loved" | "loving" | "lover" | "cœur" | "coeur" | "amour" | "aime" => "♥",
        "star" | "stars" | "étoile" | "étoiles" => "★",
        "moon" | "night" | "nights" | "tonight" | "nuit" | "lune" => "☾",
        "sun" | "sunshine" | "soleil" => "☀",
        "snow" | "winter" | "christmas" | "neige" | "hiver" | "noël" => "❄",
        "music" | "song" | "sing" | "musique" | "chanson" => "♪",
        _ => return None,
    })
}

fn title_moment(title: &str, artist: &str) -> Moment {
    let mut words = vec![(title.to_string(), 1.0)];
    if !artist.is_empty() {
        words.push((artist.to_string(), 1.0));
    }
    Moment { words, hero: 0, sign: None, title: true, key: (usize::MAX, title.len(), artist.len()), busy: false }
}

/// What shows `pos` milliseconds into the song.
pub fn moment(title: &str, artist: &str, lyrics: Option<&Lyrics>, pos: i64) -> Moment {
    let lines: &[LyricLine] = lyrics.map(|l| l.lines.as_slice()).unwrap_or_default();
    let Some(i) = lines.iter().rposition(|l| l.at_ms as i64 <= pos) else { return title_moment(title, artist) };
    let words: Vec<&str> = lines[i].text.split_whitespace().collect();
    if words.is_empty() {
        return title_moment(title, artist);
    }
    // how long the line is sung: until the next one, but not dragged out over a pause
    let start = lines[i].at_ms as i64;
    let most = 500 + 520 * words.len() as i64;
    let len = lines.get(i + 1).map(|n| n.at_ms as i64 - start).unwrap_or(most).clamp(200, most);
    let t = pos - start;
    if t > len + REST_MS {
        return title_moment(title, artist);
    }
    let weight = |w: &str| w.chars().count() as i64 + 2;
    let total: i64 = words.iter().map(|w| weight(w)).sum();
    let mut sung = 0;
    let starts: Vec<i64> = words
        .iter()
        .map(|w| {
            let at = len * 9 / 10 * sung / total.max(1);
            sung += weight(w);
            at
        })
        .collect();
    // the last phrase whose first word has started
    let groups = phrases(words.len());
    let g = groups.iter().rposition(|(a, _)| starts[*a] <= t).unwrap_or(0);
    let (a, b) = groups[g];
    let shown: Vec<(String, f32)> = (a..b).map(|k| (words[k].to_string(), ((t - starts[k]) as f32 / POP_MS as f32).clamp(0.0, 1.0))).collect();
    let hero = (0..shown.len()).max_by_key(|k| shown[*k].0.chars().filter(|c| c.is_alphanumeric()).count()).unwrap_or(0);
    let started = shown.iter().filter(|w| w.1 > 0.0).count();
    let full = shown.iter().filter(|w| w.1 >= 1.0).count();
    Moment { sign: sign_for(&shown[hero].0), busy: started != full, key: (i, g, started * 10 + full), words: shown, hero, title: false }
}

// ——— drawing it ———

/// Every size is one text size, stretched: big letters stay sharp (they are outlines), and
/// no new font has to be made for each word.
const FONT: f32 = 60.0;

struct Pen<'a> {
    gfx: &'a mut Gfx,
    dc: &'a ID2D1DeviceContext,
    base: Matrix3x2,
    alpha: f32,
}

impl Pen<'_> {
    fn width(&mut self, s: &str, size: f32, weight: u32) -> f32 {
        self.gfx.text_width(s, FONT, weight) * size / FONT
    }

    /// `s` centred on (cx, cy), `size` DIPs tall.
    fn word(&mut self, s: &str, cx: f32, cy: f32, size: f32, weight: u32, alpha: f32) {
        let a = alpha * self.alpha;
        if a <= 0.01 {
            return;
        }
        let k = size / FONT;
        let w = self.gfx.text_width(s, FONT, weight) + 40.0;
        let Some(b) = self.gfx.solid(rgba(INK.0, INK.1, INK.2, a)) else { return };
        unsafe {
            self.dc.SetTransform(&(Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx, M32: cy } * self.base));
            self.gfx.draw_text(self.dc, s, rect(-w / 2.0, -FONT, w, FONT * 2.0), FONT, weight, true, &b.into());
            self.dc.SetTransform(&self.base);
        }
    }
}

/// Pops in with a small overshoot.
fn pop(p: f32) -> f32 {
    let q = p - 1.0;
    1.0 + 2.2 * q * q * q + 1.2 * q * q
}

/// The date and tall, narrow digits at the top of `area`. Returns where they end.
pub fn draw_clock(gfx: &mut Gfx, dc: &ID2D1DeviceContext, area: D2D_RECT_F, alpha: f32) -> f32 {
    let mut base = Matrix3x2::identity();
    unsafe { dc.GetTransform(&mut base) };
    let h = area.bottom - area.top;
    let cx = (area.left + area.right) / 2.0;
    let now = chrono::Local::now();
    let size = (h * 0.17).clamp(44.0, 170.0);
    let small = (size * 0.15).clamp(11.0, 24.0);
    let mut pen = Pen { gfx, dc, base, alpha };
    pen.word(&now.format("%a %-d %b").to_string(), cx, area.top + small, small, 600, 0.75);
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

/// Draws the clock and `m` in `area` (on whatever black is behind).
pub fn draw(gfx: &mut Gfx, dc: &ID2D1DeviceContext, area: D2D_RECT_F, m: &Moment, alpha: f32) {
    // a little air under the clock
    let top = draw_clock(gfx, dc, area, alpha) + (area.bottom - area.top) * 0.05;
    draw_words(gfx, dc, rect(area.left, top, area.right - area.left, area.bottom - top), m, alpha);
}

/// Draws the words of `m`, glowing, in `area`.
pub fn draw_words(gfx: &mut Gfx, dc: &ID2D1DeviceContext, area: D2D_RECT_F, m: &Moment, alpha: f32) {
    let mut base = Matrix3x2::identity();
    unsafe { dc.GetTransform(&mut base) };
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let cx = (area.left + area.right) / 2.0;
    let mut pen = Pen { gfx, dc, base, alpha };
    let top = area.top;
    let room = area.bottom - top - h * 0.05;
    let cy = top + room / 2.0;
    let Some((hero, p)) = m.words.get(m.hero).cloned() else { return };
    let small = room * if m.title { 0.11 } else { 0.19 };
    let most = w * 0.86;
    let mut size = room * if m.title { 0.34 } else { 0.46 };
    let sign_gap = if m.sign.is_some() { 1.05 } else { 0.0 };
    let wide = pen.width(&hero, size, 800) + size * sign_gap;
    if wide > most {
        size *= most / wide;
    }
    let hw = pen.width(&hero, size, 800);
    let hx = cx - size * sign_gap / 2.0;
    // light around the big word
    let (gx, gy) = (hw * 0.5 + size * 0.9, size * 1.15);
    let glow = if m.title { 0.08 } else { 0.2 } * p * alpha;
    if let Some(b) = pen.gfx.radial((hx, cy), gx, gy, &[(0.0, rgba(255, 236, 230, glow)), (0.55, rgba(255, 236, 230, glow * 0.35)), (1.0, rgba(255, 236, 230, 0.0))]) {
        unsafe { dc.FillRectangle(&rect(hx - gx, cy - gy, gx * 2.0, gy * 2.0), &b) };
    }
    pen.word(&hero, hx, cy, size * pop(p), 800, p);
    if let Some(s) = m.sign {
        pen.word(s, hx + hw / 2.0 + size * 0.58, cy + size * 0.04, size * 0.72 * pop(p), 400, p);
    }
    let row = size * 0.5 + small * 0.75;
    let before = &m.words[..m.hero];
    let after = &m.words[m.hero + 1..];
    for (words, y) in [(before, cy - row), (after, cy + row)] {
        let weight = if m.title { 600 } else { 700 };
        let gap = small * 0.28;
        let widths: Vec<f32> = words.iter().map(|(s, _)| pen.width(s, small, weight)).collect();
        let total = widths.iter().sum::<f32>() + gap * words.len().saturating_sub(1) as f32;
        let k = (most / total.max(1.0)).min(1.0);
        let mut x = cx - total * k / 2.0;
        for ((s, p), ww) in words.iter().zip(widths) {
            pen.word(s, x + ww * k / 2.0, y, small * k * pop(*p), weight, *p * if m.title { 0.7 } else { 1.0 });
            x += (ww + gap) * k;
        }
    }
}

// ——— the sleep screen ———

static OPEN: AtomicBool = AtomicBool::new(false);

/// What the sleep screen plays, read once a second by its own thread.
#[derive(Default)]
struct Song {
    media: Option<MediaSessionInfo>,
    at: Option<Instant>,
    lyrics: Option<Lyrics>,
}

static SONG: Mutex<Song> = Mutex::new(Song { media: None, at: None, lyrics: None });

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

fn read_songs() {
    let mut key = String::new();
    while is_open() {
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

/// Opens the sleep screen now.
pub fn open() {
    if OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("lyric-songs".into()).spawn(read_songs);
    let made = std::thread::Builder::new().name("lyric-screen".into()).spawn(|| {
        let _ = win::run();
        OPEN.store(false, Ordering::SeqCst);
        crate::native_bar::gfx::trim();
    });
    if made.is_err() {
        OPEN.store(false, Ordering::SeqCst);
    }
}

/// Made-up words that go on for ever (testing).
pub fn demo(t: i64) -> Moment {
    win::demo(t)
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

    pub(super) fn demo(t: i64) -> Moment {
        let line = |at_ms, text: &str| LyricLine { at_ms, text: text.into() };
        let l = Lyrics { lines: vec![line(3000, "my heart waits here"), line(6000, "until the snow falls tonight")], instrumental: false };
        moment("Demo song", "Desktop Hub", Some(&l), t % 14_000)
    }

    unsafe fn play(hwnd: HWND, gfx: &mut Gfx, layer: &mut Layer, w: u32, h: u32, scale: f32) {
        let test = testing();
        let opened = Instant::now();
        let mut closing: Option<Instant> = None;
        let mut silent: Option<Instant> = None;
        let mut drawn: Option<((usize, usize, usize), String)> = None;
        let mut raised = Instant::now();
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
            let (m, playing) = if test {
                (demo(up.as_millis() as i64), true)
            } else {
                match SONG.lock() {
                    Ok(s) => match &s.media {
                        Some(i) => {
                            let run = if i.playing { s.at.map(|a| a.elapsed().as_millis() as i64).unwrap_or(0) } else { 0 };
                            (moment(&i.title, i.artist.as_deref().unwrap_or(""), s.lyrics.as_ref(), i.position_ms.unwrap_or(0) + run), i.playing)
                        }
                        None => (Moment::default(), false),
                    },
                    Err(_) => break,
                }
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
            let minute = chrono::Local::now().format("%H:%M").to_string();
            let fading = closing.is_some() || up < Duration::from_millis(900);
            let key = (m.key, minute);
            if fading || m.busy || drawn.as_ref() != Some(&key) {
                if let Ok(dc) = layer.begin(gfx, w, h, scale) {
                    dc.Clear(Some(&rgba(0, 0, 0, fade)));
                    let (dw, dh) = (w as f32 / scale, h as f32 / scale);
                    // never quite in the same place, so nothing burns into the screen
                    let min = (up.as_secs() / 60) as f32;
                    let (ox, oy) = ((min * 1.3).sin() * 14.0, (min * 0.9).cos() * 8.0 - 8.0);
                    draw(gfx, &dc, rect(dw * 0.08 + ox, dh * 0.08 + oy, dw * 0.84, dh * 0.84), &m, fade);
                    let _ = layer.end(gfx);
                }
                drawn = Some(key);
            }
            // stay above things that put themselves on top
            if !test && raised.elapsed() > Duration::from_secs(1) {
                raised = Instant::now();
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            std::thread::sleep(Duration::from_millis(if fading || m.busy { 16 } else { 40 }));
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

    fn song(lines: &[(u64, &str)]) -> Lyrics {
        Lyrics { lines: lines.iter().map(|(at_ms, t)| LyricLine { at_ms: *at_ms, text: t.to_string() }).collect(), instrumental: false }
    }

    #[test]
    fn words_come_in_as_they_are_sung() {
        let l = song(&[(1000, "one little demo line here"), (4000, "")]);
        let at = |t| moment("Title", "Artist", Some(&l), t);
        assert!(at(0).title);
        let first = at(1100);
        assert_eq!((first.words.len(), first.words[first.hero].0.as_str(), first.busy), (3, "little", true));
        assert!(first.words[0].1 > 0.0 && first.words[2].1 == 0.0);
        let last = at(3900);
        assert_eq!(last.words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["line", "here"]);
        assert!(!last.busy && last.key != first.key);
        assert!(at(4100).title); // a pause
        assert!(moment("Title", "", None, 5000).title);
    }

    #[test]
    fn no_word_is_left_alone() {
        for n in 2..30 {
            let p = phrases(n);
            assert_eq!((p[0].0, p[p.len() - 1].1), (0, n));
            assert!(p.iter().all(|(a, b)| b - a >= 2 && b - a <= 3), "{n} {p:?}");
        }
        assert_eq!(sign_for("Heart,"), Some("♥"));
        assert!((pop(1.0) - 1.0).abs() < 1e-6 && pop(0.0).abs() < 1e-6);
    }
}
