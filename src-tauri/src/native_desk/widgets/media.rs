//! Media widgets (native): now playing (five looks), lyrics, a visualizer, volume, transport
//! controls, recently played, album art, song progress, a photo frame and a slideshow.
//!
//! Live data comes from `cx.data` (media session ~1 s, volume ~2 s). The audio meter is
//! sampled on a worker at ~10 Hz only while a visualizer with something playing is drawn;
//! lyrics are looked up once per song on a worker. Spinning things turn with the song's
//! position, so nothing moves while paused.

use crate::native_bar::gfx::{rounded, Gfx, SCRIPT};
use crate::native_desk::kit::*;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Manager;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, D2D1_ELLIPSE};
use windows_numerics::{Matrix3x2, Vector2};

/// The glass card's padding: content may bleed this far out to fill the card.
const BX: f32 = 16.0;
const BY: f32 = 14.0;

fn bleed(cx: &Cx) -> D2D_RECT_F {
    r(-BX, -BY, cx.w + 2.0 * BX, cx.h + 2.0 * BY)
}

// ———————————————————————————— Colour and brushes ————————————————————————————

fn hsl(h: f32, s: f32, l: f32, a: f32) -> Col {
    let h = h.rem_euclid(360.0) / 360.0;
    let (s, l) = (s / 100.0, l / 100.0);
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    (f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0), a)
}

fn hex(v: u32) -> Col {
    (((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8, 1.0)
}

/// The same hue the web widgets picked for a song.
fn hue_of(s: &str) -> f32 {
    let mut h: u32 = 7;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as u32);
    }
    (h % 360) as f32
}

fn lin_brush(cx: &Cx, from: (f32, f32), to: (f32, f32), stops: &[(f32, Col)]) -> Option<ID2D1Brush> {
    let s: Vec<_> = stops.iter().map(|(o, col)| (*o, c(*col))).collect();
    cx.gfx.gradient(from, to, &s).map(|b| b.into())
}

fn rad_brush(cx: &Cx, center: (f32, f32), rx: f32, ry: f32, stops: &[(f32, Col)]) -> Option<ID2D1Brush> {
    let s: Vec<_> = stops.iter().map(|(o, col)| (*o, c(*col))).collect();
    cx.gfx.radial(center, rx.max(0.5), ry.max(0.5), &s).map(|b| b.into())
}

fn paint_rr(cx: &Cx, area: D2D_RECT_F, radius: f32, brush: &ID2D1Brush) {
    unsafe { cx.dc.FillRoundedRectangle(&rounded(area, radius), brush) };
}

fn ellipse(cx: &Cx, x: f32, y: f32, rx: f32, ry: f32, col: Col) {
    if let Some(b) = cx.gfx.solid(c(col)) {
        unsafe { cx.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: rx, radiusY: ry }, &b) };
    }
}

/// A soft drop shadow under `area`.
fn shadow(cx: &Cx, area: D2D_RECT_F, radius: f32, k: f32) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    for (grow, dy, a) in [(9.0, 7.0, 0.05), (4.5, 4.5, 0.08), (1.2, 1.8, 0.12)] {
        cx.fill(r(area.left - grow, area.top - grow + dy, w + 2.0 * grow, h + 2.0 * grow), radius + grow, (0, 0, 0, a * k));
    }
}

/// Draws `f` turned `deg` degrees (clockwise) around (ox, oy).
fn rotated(cx: &mut Cx, deg: f32, ox: f32, oy: f32, f: impl FnOnce(&mut Cx)) {
    let dc = cx.dc;
    let mut base = Matrix3x2::identity();
    unsafe {
        dc.GetTransform(&mut base);
        dc.SetTransform(&(Matrix3x2::rotation_around(deg, Vector2 { X: ox, Y: oy }) * base));
    }
    f(cx);
    unsafe { dc.SetTransform(&base) };
}

/// Everything drawn until `Gfx::pop_clip` is see-through by `opacity` (cross-fades).
fn push_opacity(cx: &Cx, area: D2D_RECT_F, opacity: f32) {
    use windows::Win32::Graphics::Direct2D::{D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1};
    let params = D2D1_LAYER_PARAMETERS1 {
        contentBounds: area,
        geometricMask: std::mem::ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity: opacity.clamp(0.0, 1.0),
        opacityBrush: std::mem::ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    };
    unsafe { cx.dc.PushLayer(&params, None) };
}

/// A picture cropped to fill `area` (zoomed in by `zoom`, nudged by `shift` × its size).
fn cover(cx: &Cx, bmp: &ID2D1Bitmap1, area: D2D_RECT_F, opacity: f32, zoom: f32, shift: (f32, f32)) {
    let size = unsafe { bmp.GetSize() };
    let (aw, ah) = ((area.right - area.left).max(1.0), (area.bottom - area.top).max(1.0));
    let k = (size.width / aw).min(size.height / ah) / zoom.max(1.0);
    let (sw, sh) = (aw * k, ah * k);
    let x = ((size.width - sw) / 2.0 + shift.0 * size.width).clamp(0.0, (size.width - sw).max(0.0));
    let y = ((size.height - sh) / 2.0 + shift.1 * size.height).clamp(0.0, (size.height - sh).max(0.0));
    Gfx::draw_bitmap(cx.dc, bmp, area, opacity, Some(r(x, y, sw, sh)));
}

/// Greedy word wrap (for centred multi-line text).
fn wrap_lines(cx: &mut Cx, s: &str, size: f32, weight: u32, width: f32, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && cx.text_w(&next, size, weight) > width {
            out.push(std::mem::replace(&mut cur, word.to_string()));
            if out.len() == max {
                return out;
            }
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() && out.len() < max {
        out.push(cur);
    }
    out
}

// ———————————————————————————— Icons ————————————————————————————

#[derive(Clone, Copy)]
enum Glyph {
    Play,
    Pause,
    Next,
    Prev,
}

fn glyph_svg(g: Glyph, col: Col) -> String {
    let body = match g {
        Glyph::Play => r#"<path d="M7.5 4.8c0-.9 1-1.4 1.7-.9l10.3 6.9c.7.5.7 1.5 0 2l-10.3 6.9c-.7.5-1.7 0-1.7-.9z"/>"#,
        Glyph::Pause => r#"<rect x="6" y="4.5" width="4.2" height="15" rx="1.3"/><rect x="13.8" y="4.5" width="4.2" height="15" rx="1.3"/>"#,
        Glyph::Next => r#"<path d="M3 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z M12 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z"/>"#,
        Glyph::Prev => r#"<g transform="translate(24 0) scale(-1 1)"><path d="M3 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z M12 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z"/></g>"#,
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="rgb({},{},{})" fill-opacity="{:.2}">{}</g></svg>"#,
        col.0, col.1, col.2, col.3, body
    )
}

fn draw_glyph(cx: &mut Cx, g: Glyph, x: f32, y: f32, size: f32, col: Col) {
    cx.svg(&glyph_svg(g, col), r(x - size / 2.0, y - size / 2.0, size, size));
}

fn note_svg(col: Col) -> String {
    let rgb = format!("rgb({},{},{})", col.0, col.1, col.2);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M9 18.2V6.6l10-2.3v11.2" fill="none" stroke="{rgb}" stroke-opacity="{a:.2}" stroke-width="1.8" stroke-linejoin="round"/><ellipse cx="6.6" cy="18.3" rx="2.6" ry="2.1" fill="{rgb}" fill-opacity="{a:.2}"/><ellipse cx="16.6" cy="15.6" rx="2.6" ry="2.1" fill="{rgb}" fill-opacity="{a:.2}"/></svg>"#,
        a = col.3
    )
}

fn draw_note(cx: &mut Cx, x: f32, y: f32, size: f32, col: Col) {
    cx.svg(&note_svg(col), r(x - size / 2.0, y - size / 2.0, size, size));
}

fn speaker_svg(level: f32, muted: bool, col: Col) -> String {
    let rgb = format!("rgb({},{},{})", col.0, col.1, col.2);
    let line = |d: &str| format!(r#"<path d="{d}" fill="none" stroke="{rgb}" stroke-width="1.8" stroke-linecap="round"/>"#);
    let mut waves = String::new();
    if muted {
        waves.push_str(&line("M15.5 9.5l5 5m0-5l-5 5"));
    } else {
        if level > 0.02 {
            waves.push_str(&line("M15 9.3a4 4 0 0 1 0 5.4"));
        }
        if level > 0.4 {
            waves.push_str(&line("M17.6 6.8a7.6 7.6 0 0 1 0 10.4"));
        }
    }
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M4 9.2h3.2L12 5v14l-4.8-4.2H4z" fill="{rgb}"/>{waves}</svg>"#)
}

// ———————————————————————————— Playback ————————————————————————————

#[derive(Clone)]
struct Pb {
    title: String,
    artist: String,
    app: String,
    art: String,
    playing: bool,
    pos: f32,
    dur: f32,
}

impl Pb {
    fn progress(&self) -> f32 {
        if self.dur > 0.0 {
            (self.pos / self.dur).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
    fn seed(&self) -> String {
        format!("{}{}", self.title, self.artist)
    }
    fn hue(&self) -> f32 {
        hue_of(&self.seed())
    }
}

fn sample() -> Pb {
    Pb {
        title: "Golden Hour Drive".into(),
        artist: "Neon Coast".into(),
        app: "Spotify".into(),
        art: String::new(),
        playing: true,
        pos: 84_000.0,
        dur: 212_000.0,
    }
}

fn hue_for(pb: Option<&Pb>) -> f32 {
    pb.map(|p| p.hue()).unwrap_or_else(|| hue_of("music"))
}

/// Play/pause shown right away after a click, until a real read agrees (or 3 s pass).
static OPTIMISTIC: Mutex<Option<(bool, Instant)>> = Mutex::new(None);
static LAST_PLAYING: AtomicBool = AtomicBool::new(false);
/// The last artwork per song (some reads come without it).
static LAST_ART: Mutex<Option<(String, String)>> = Mutex::new(None);

fn playback(cx: &Cx) -> Option<Pb> {
    if cx.preview {
        return Some(sample());
    }
    let m = cx.data.media.as_ref()?;
    let title = m.title.trim();
    if title.is_empty() {
        return None;
    }
    note_track(cx.app, m);
    let artist = m.artist.as_deref().unwrap_or("").trim().to_string();
    let key = format!("{title}|{artist}");
    let mut art = m.artwork.clone().unwrap_or_default();
    if let Ok(mut g) = LAST_ART.lock() {
        if art.is_empty() {
            if let Some((k, a)) = g.as_ref() {
                if *k == key {
                    art = a.clone();
                }
            }
        } else {
            *g = Some((key, art.clone()));
        }
    }
    let mut playing = m.playing;
    if let Ok(mut o) = OPTIMISTIC.lock() {
        if let Some((p, until)) = *o {
            if Instant::now() > until || p == m.playing {
                *o = None;
            } else {
                playing = p;
            }
        }
    }
    LAST_PLAYING.store(playing, Ordering::SeqCst);
    let dur = m.duration_ms.unwrap_or(0).max(0) as f32;
    let mut pos = cx.data.media_pos().unwrap_or(0.0).max(0.0);
    if dur > 0.0 {
        pos = pos.min(dur);
    }
    Some(Pb { title: title.to_string(), artist, app: m.app.clone().unwrap_or_default(), art, playing, pos, dur })
}

const T_PREV: u32 = 1;
const T_PLAY: u32 = 2;
const T_NEXT: u32 = 3;

fn transport(action: &'static str) {
    if action == "toggle" {
        let p = !LAST_PLAYING.load(Ordering::SeqCst);
        LAST_PLAYING.store(p, Ordering::SeqCst);
        if let Ok(mut o) = OPTIMISTIC.lock() {
            *o = Some((p, Instant::now() + Duration::from_secs(3)));
        }
    }
    std::thread::spawn(move || {
        let _ = crate::system_control::media_transport(action.to_string());
        crate::native_desk::wake();
    });
}

fn click_transport(id: u32) {
    match id {
        T_PREV => transport("prev"),
        T_PLAY => transport("toggle"),
        T_NEXT => transport("next"),
        _ => {}
    }
}

// —— Recently played (kept in the settings database) ——

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct RecentTrack {
    title: String,
    artist: String,
    app: String,
    art: Option<String>,
    at: i64,
}

const RECENT_KEY: &str = "nwidget_recent_tracks";
static RECENT: Mutex<Option<Vec<RecentTrack>>> = Mutex::new(None);

fn recent_load(app: &tauri::AppHandle) -> Vec<RecentTrack> {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), RECENT_KEY).ok())
        .and_then(|raw| serde_json::from_str::<Vec<RecentTrack>>(&raw).ok())
        .unwrap_or_default()
}

fn recent_save(app: &tauri::AppHandle, list: Vec<RecentTrack>) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let (Some(db), Ok(json)) = (app.try_state::<crate::db::DbState>(), serde_json::to_string(&list)) {
            let _ = crate::db::set_setting(&db.lock(), RECENT_KEY, &json);
        }
    });
}

fn recent_list(app: &tauri::AppHandle) -> Vec<RecentTrack> {
    let Ok(mut g) = RECENT.lock() else { return Vec::new() };
    g.get_or_insert_with(|| recent_load(app)).clone()
}

fn note_track(app: &tauri::AppHandle, m: &crate::system_control::MediaSessionInfo) {
    let title = m.title.trim();
    if title.is_empty() {
        return;
    }
    let artist = m.artist.as_deref().unwrap_or("").trim();
    let art = m.artwork.as_ref().filter(|a| !a.is_empty() && a.len() < 90_000).cloned();
    let Ok(mut g) = RECENT.lock() else { return };
    let list = g.get_or_insert_with(|| recent_load(app));
    if let Some(head) = list.first_mut() {
        if head.title == title && head.artist == artist {
            if head.art.is_none() && art.is_some() {
                head.art = art;
                recent_save(app, list.clone());
            }
            return;
        }
    }
    list.retain(|t| !(t.title == title && t.artist == artist));
    list.insert(
        0,
        RecentTrack { title: title.to_string(), artist: artist.to_string(), app: m.app.clone().unwrap_or_default(), art, at: chrono::Local::now().timestamp_millis() },
    );
    list.truncate(14);
    recent_save(app, list.clone());
}

fn recent_clear(app: &tauri::AppHandle) {
    if let Ok(mut g) = RECENT.lock() {
        *g = Some(Vec::new());
    }
    recent_save(app, Vec::new());
}

// —— Lyrics (one lookup per song, on a worker) ——

#[derive(Clone)]
enum LyState {
    Loading,
    Done(Option<crate::lyrics::Lyrics>),
}

static LYRICS: Mutex<Option<HashMap<String, LyState>>> = Mutex::new(None);

/// (loading, lines as (ms, text), instrumental)
fn lyrics_for(pb: &Pb) -> (bool, Vec<(u64, String)>, bool) {
    let key = format!("{}|{}", pb.title, pb.artist);
    let Ok(mut g) = LYRICS.lock() else { return (false, Vec::new(), false) };
    let map = g.get_or_insert_with(HashMap::new);
    match map.get(&key) {
        None => {
            if map.len() > 200 {
                map.clear();
            }
            map.insert(key.clone(), LyState::Loading);
            let (title, artist) = (pb.title.clone(), pb.artist.clone());
            let dur = if pb.dur > 0.0 { Some(pb.dur as u64) } else { None };
            std::thread::spawn(move || {
                let found = crate::lyrics::lookup(&title, &artist, dur);
                if let Ok(mut g) = LYRICS.lock() {
                    g.get_or_insert_with(HashMap::new).insert(key, LyState::Done(found));
                }
                crate::native_desk::wake();
            });
            (true, Vec::new(), false)
        }
        Some(LyState::Loading) => (true, Vec::new(), false),
        Some(LyState::Done(found)) => match found {
            Some(l) => (false, l.lines.iter().filter(|x| !x.text.trim().is_empty()).map(|x| (x.at_ms, x.text.clone())).collect(), l.instrumental),
            None => (false, Vec::new(), false),
        },
    }
}

fn sample_lyrics() -> Vec<(u64, String)> {
    [
        "City lights are fading out",
        "We keep driving into gold",
        "Radio low and windows down",
        "Every song we used to know",
        "Hold the moment, hold it still",
        "Till the morning finds the road",
        "Nothing left for us to prove",
        "Only miles and open sky",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| (60_000 + i as u64 * 6_000, t.to_string()))
    .collect()
}

fn line_at(lines: &[(u64, String)], pos: f32) -> isize {
    let mut found = -1isize;
    for (i, (at, _)) in lines.iter().enumerate() {
        if (*at as f32) <= pos + 300.0 {
            found = i as isize;
        } else {
            break;
        }
    }
    found
}

// —— Audio meter (~10 Hz, only while wanted) ——

#[derive(Clone, Default)]
struct Meter {
    peak: f32,
    channels: Vec<f32>,
    history: VecDeque<f32>,
    t: f32,
    /// The music's five bands (bass first) when they're heard.
    bands: Option<[f32; 5]>,
}

static METER: Mutex<Option<Meter>> = Mutex::new(None);
static METER_WANT: Mutex<Option<Instant>> = Mutex::new(None);
static METER_RUN: AtomicBool = AtomicBool::new(false);

fn meter_live() -> Meter {
    if let Ok(mut w) = METER_WANT.lock() {
        *w = Some(Instant::now());
    }
    if !METER_RUN.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            // the desktop's own ear, used when the taskbar isn't already listening
            let mut ear: Option<crate::spectrum::Spectrum> = None;
            let mut tried = Instant::now() - Duration::from_secs(10);
            loop {
                let want = METER_WANT.lock().ok().and_then(|w| *w);
                if want.map_or(true, |t| t.elapsed() > Duration::from_millis(1500)) {
                    break;
                }
                let s = crate::system_control::get_audio_meter();
                if let Ok(mut g) = METER.lock() {
                    let m = g.get_or_insert_with(Meter::default);
                    m.peak = if s.peak.is_finite() { s.peak.clamp(0.0, 1.0) } else { 0.0 };
                    m.channels = s.channels;
                    m.bands = crate::spectrum::now();
                    if m.bands.is_none() {
                        if ear.is_none() && m.peak > 0.01 && tried.elapsed() > Duration::from_secs(3) {
                            tried = Instant::now();
                            ear = crate::spectrum::Spectrum::open();
                        }
                        if let Some(e) = ear.as_mut() {
                            match e.read() {
                                Ok(b) if e.hearing() => m.bands = Some(b.bars),
                                Ok(_) => {}
                                Err(()) => ear = None,
                            }
                        }
                    } else {
                        ear = None;
                    }
                    m.history.push_back(m.peak);
                    while m.history.len() > 48 {
                        m.history.pop_front();
                    }
                    m.t += 1.0;
                }
                // quicker while the music's bands are moving the bars
                let fast = METER.lock().ok().and_then(|g| g.as_ref().map(|m| m.bands.is_some())).unwrap_or(false);
                std::thread::sleep(Duration::from_millis(if fast { 33 } else { 100 }));
            }
            METER_RUN.store(false, Ordering::SeqCst);
        });
    }
    METER.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

/// Fake levels for the gallery preview.
fn meter_fake(now_ms: i64) -> Meter {
    let fake = |t: f32| (0.42 + 0.3 * (t * 0.45).sin() * (t * 0.13 + 1.0).sin() + 0.18 * (t * 1.7).sin().abs()).clamp(0.0, 1.0);
    let t = ((now_ms / 140) % 1_000_000) as f32;
    let history: VecDeque<f32> = (0..48).map(|i| fake(t - 47.0 + i as f32)).collect();
    Meter { peak: fake(t), channels: Vec::new(), history, t, bands: None }
}

/// Spread one level into `n` lively bars (a hump in the low-mids, a bit of jitter).
fn bar_levels(m: &Meter, n: usize, active: bool) -> Vec<f32> {
    // the real music, bass on the left, when it's heard
    if let Some(b) = m.bands.filter(|_| active) {
        return (0..n)
            .map(|i| {
                let x = if n > 1 { i as f32 / (n - 1) as f32 * 4.0 } else { 2.0 };
                let (k, f) = ((x as usize).min(3), x - (x as usize).min(3) as f32);
                (b[k] * (1.0 - f) + b[k + 1] * f).max(0.05)
            })
            .collect();
    }
    (0..n)
        .map(|i| {
            if !active {
                return 0.05;
            }
            let x = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
            let env = 0.5 + 0.5 * (std::f32::consts::PI * (0.12 + x * 0.8)).sin();
            let ch = if m.channels.is_empty() { m.peak } else { m.channels[i % m.channels.len()] };
            let hl = m.history.len();
            let lag = if hl > i % 5 { m.history[hl - 1 - (i % 5)] } else { m.peak };
            let fi = i as f32;
            let jitter = 0.4 + 0.6 * (m.t * 0.83 + fi * 2.17 + (m.t * 0.31 + fi * 0.7).sin()).sin().abs();
            let level = ch.max(lag) * env * jitter;
            (level.powf(0.6) * 1.2).clamp(0.0, 1.0).max(0.05)
        })
        .collect()
}

// —— System volume ——

static VOL_HOLD: Mutex<Option<(f32, bool, Instant)>> = Mutex::new(None);
static VOL_PENDING: Mutex<Option<f32>> = Mutex::new(None);
static VOL_SENDING: AtomicBool = AtomicBool::new(false);
static LAST_VOL: Mutex<(f32, bool)> = Mutex::new((0.5, false));

fn vol_now(cx: &Cx) -> (f32, bool) {
    if cx.preview {
        return (0.64, false);
    }
    let held = VOL_HOLD.lock().ok().and_then(|g| *g).filter(|(_, _, at)| at.elapsed() < Duration::from_millis(1500));
    let v = match held {
        Some((v, m, _)) => (v, m),
        None => cx.data.volume.map(|(v, m)| (v.clamp(0.0, 1.0), m)).unwrap_or((0.5, false)),
    };
    if let Ok(mut l) = LAST_VOL.lock() {
        *l = v;
    }
    v
}

fn last_vol() -> (f32, bool) {
    LAST_VOL.lock().map(|g| *g).unwrap_or((0.5, false))
}

fn set_volume(v: f32) {
    let level = ((v.clamp(0.0, 1.0)) * 100.0).round() / 100.0;
    let (_, muted) = last_vol();
    let muted = if level == 0.0 { muted } else { false };
    if let Ok(mut h) = VOL_HOLD.lock() {
        *h = Some((level, muted, Instant::now()));
    }
    if let Ok(mut l) = LAST_VOL.lock() {
        *l = (level, muted);
    }
    if let Ok(mut p) = VOL_PENDING.lock() {
        *p = Some(level);
    }
    if VOL_SENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        loop {
            let next = VOL_PENDING.lock().ok().and_then(|mut p| p.take());
            let Some(x) = next else { break };
            let _ = crate::system_control::set_master_volume(x);
        }
        VOL_SENDING.store(false, Ordering::SeqCst);
        crate::native_desk::wake();
    });
}

fn toggle_mute() {
    let (v, muted) = last_vol();
    if let Ok(mut h) = VOL_HOLD.lock() {
        *h = Some((v, !muted, Instant::now()));
    }
    if let Ok(mut l) = LAST_VOL.lock() {
        *l = (v, !muted);
    }
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let _ = crate::system_control::set_mute(!muted);
        crate::native_desk::wake();
    });
}

// ———————————————————————————— Drawing parts ————————————————————————————

/// The song's gradient (no cover yet), like the web widgets.
fn art_gradient(cx: &Cx, seed: &str, area: D2D_RECT_F, radius: f32) {
    let h = hue_of(if seed.is_empty() { "music" } else { seed });
    let (w, hh) = (area.right - area.left, area.bottom - area.top);
    let (mx, my) = (area.left + w / 2.0, area.top + hh / 2.0);
    let a = 140f32.to_radians();
    let (dx, dy) = (a.sin(), -a.cos());
    let len = (w * dx).abs() + (hh * dy).abs();
    if let Some(b) = lin_brush(cx, (mx - dx * len / 2.0, my - dy * len / 2.0), (mx + dx * len / 2.0, my + dy * len / 2.0), &[(0.0, hsl(h, 75.0, 55.0, 1.0)), (1.0, hsl(h + 300.0, 70.0, 32.0, 1.0))]) {
        paint_rr(cx, area, radius, &b);
    }
    let glow = hsl(h + 40.0, 85.0, 68.0, 0.95);
    if let Some(b) = rad_brush(cx, (area.left + w * 0.2, area.top + hh * 0.1), w * 1.2, hh * 0.9, &[(0.0, glow), (0.6, alpha(glow, 0.0)), (1.0, alpha(glow, 0.0))]) {
        paint_rr(cx, area, radius, &b);
    }
}

/// The cover (or the song's gradient with a note). Returns whether a real cover was drawn.
fn art(cx: &mut Cx, src: &str, seed: &str, area: D2D_RECT_F, radius: f32, note_k: f32) -> bool {
    if let Some(bmp) = cx.image(src) {
        cx.draw_image(&bmp, area, radius);
        cx.outline(area, radius, (255, 255, 255, 0.18), 0.5);
        return true;
    }
    art_gradient(cx, seed, area, radius);
    if note_k > 0.0 {
        let s = (area.right - area.left).min(area.bottom - area.top) * note_k;
        draw_note(cx, (area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0, s, (255, 255, 255, 0.85));
    }
    false
}

/// A round button with a glyph. Disabled ones are dim and take no clicks.
#[allow(clippy::too_many_arguments)]
fn btn(cx: &mut Cx, id: u32, x: f32, y: f32, d: f32, g: Glyph, bg: Col, fg: Col, enabled: bool) -> bool {
    let area = r(x - d / 2.0, y - d / 2.0, d, d);
    let hover = enabled && cx.hit(id, area);
    let k = if enabled && cx.is_pressed(id) { 0.9 } else { 1.0 };
    if bg.3 > 0.0 {
        cx.circle(x, y, d / 2.0 * k, bg);
    }
    if hover {
        cx.circle(x, y, d / 2.0 * k, (255, 255, 255, 0.16));
    }
    let fg = if !enabled { alpha(fg, 0.4) } else if cx.edit { alpha(fg, 0.75) } else { fg };
    draw_glyph(cx, g, x, y, d * 0.62 * k, fg);
    hover
}

const SKIP_D: f32 = 30.0;

fn transport_w(skip: bool, gap: f32, play_d: f32) -> f32 {
    if skip {
        play_d + 2.0 * (SKIP_D + gap)
    } else {
        play_d
    }
}

/// Previous / play-pause / next from `x`, centred on `cy`.
#[allow(clippy::too_many_arguments)]
fn transport_row(cx: &mut Cx, x: f32, cy: f32, playing: bool, skip: bool, gap: f32, play_d: f32, play_bg: Col) {
    let mut xx = x;
    if skip {
        btn(cx, T_PREV, xx + SKIP_D / 2.0, cy, SKIP_D, Glyph::Prev, (0, 0, 0, 0.0), WHITE, true);
        xx += SKIP_D + gap;
    }
    btn(cx, T_PLAY, xx + play_d / 2.0, cy, play_d, if playing { Glyph::Pause } else { Glyph::Play }, play_bg, WHITE, true);
    xx += play_d + gap;
    if skip {
        btn(cx, T_NEXT, xx + SKIP_D / 2.0, cy, SKIP_D, Glyph::Next, (0, 0, 0, 0.0), WHITE, true);
    }
}

/// The thin song bar (and times under it). Returns its height.
fn progress_bar(cx: &mut Cx, x: f32, y: f32, w: f32, pb: &Pb, times: bool) -> f32 {
    cx.bar(r(x, y, w, 4.0), pb.progress(), (255, 255, 255, 0.92), (255, 255, 255, 0.2));
    if times && pb.dur > 0.0 {
        let col = (255, 255, 255, 0.6);
        cx.text(&mmss(pb.pos), r(x, y + 7.0, w, 12.0), 10.0, 600, Al::Left, col);
        cx.text(&format!("-{}", mmss(pb.dur - pb.pos)), r(x, y + 7.0, w, 12.0), 10.0, 600, Al::Right, col);
        return 19.0;
    }
    4.0
}

/// Three little bouncing bars ("playing"), 10×9, bottom at `bottom`.
fn eq_icon(cx: &Cx, x: f32, bottom: f32, col: Col) {
    let t = (cx.now.timestamp_millis() % 1_000_000) as f32 / 1000.0;
    for (i, (dur, delay)) in [(0.9f32, 0.0f32), (0.7, 0.35), (1.1, 0.6)].iter().enumerate() {
        let k = 0.25 + 0.75 * ((t + delay) / dur * std::f32::consts::PI).sin().abs();
        let bh = 9.0 * k;
        cx.fill(r(x + i as f32 * 3.8, bottom - bh, 2.3, bh), 1.0, col);
    }
}

#[derive(Clone, Copy)]
struct MetaStyle {
    app: bool,
    title: f32,
    lines: u32,
    artist: f32,
    center: bool,
}

/// App line, title (up to `lines`), artist. Returns its height; draws only when `draw`.
fn meta(cx: &mut Cx, x: f32, y: f32, w: f32, pb: &Pb, st: MetaStyle, draw: bool) -> f32 {
    let mut yy = y;
    let al = if st.center { Al::Center } else { Al::Left };
    if st.app {
        if draw {
            let label = if !pb.app.is_empty() {
                pb.app.to_uppercase()
            } else if pb.playing {
                "NOW PLAYING".into()
            } else {
                "PAUSED".into()
            };
            let mut tx = x;
            if pb.playing && !st.center {
                eq_icon(cx, x, yy + 11.0, (255, 255, 255, 0.62));
                tx += 15.0;
            }
            cx.text(&label, r(tx, yy, (w - (tx - x)).max(1.0), 14.0), 10.5, 650, al, (255, 255, 255, 0.62));
        }
        yy += 14.0;
    }
    let one_line = st.lines <= 1 || st.center;
    let th = if one_line {
        (st.title * 1.32).ceil()
    } else {
        let one = cx.para_h("Ag", st.title, 700, w).max(1.0);
        let full = cx.para_h(&pb.title, st.title, 700, w);
        full.min(one * st.lines as f32).max(one)
    };
    if draw {
        if one_line {
            cx.text(&pb.title, r(x, yy, w, th), st.title, 700, al, WHITE);
        } else {
            cx.para(&pb.title, r(x, yy, w, th + 0.5), st.title, 700, WHITE);
        }
    }
    yy += th;
    if !pb.artist.is_empty() {
        let ah = (st.artist * 1.32).ceil();
        if draw {
            cx.text(&pb.artist, r(x, yy, w, ah), st.artist, 400, al, (255, 255, 255, 0.7));
        }
        yy += ah;
    }
    yy - y
}

/// "Title · Artist" on one line (the title bold).
fn title_artist(cx: &mut Cx, area: D2D_RECT_F, title: &str, artist: &str, size: f32) {
    let w = area.right - area.left;
    let tw = (cx.text_w(title, size, 700) + 1.0).min(w);
    cx.text(title, D2D_RECT_F { right: area.left + tw, ..area }, size, 700, Al::Left, WHITE);
    if !artist.is_empty() && tw < w - 12.0 {
        cx.text(&format!(" · {artist}"), D2D_RECT_F { left: area.left + tw, ..area }, size, 400, Al::Left, (255, 255, 255, 0.6));
    }
}

/// The resting look: a record (or an emoji), a title and a hint.
fn idle(cx: &mut Cx, title: &str, hint: &str, emoji: Option<&str>) {
    let (w, h) = (cx.w, cx.h);
    let disc = h > 130.0;
    let show_hint = h > 100.0;
    let d = (w.min(h) * 0.30).clamp(34.0, 64.0);
    let lines = if show_hint { wrap_lines(cx, hint, 11.5, 400, w.min(220.0), 2) } else { Vec::new() };
    let total = if disc { d + 8.0 } else { 0.0 } + 19.0 + lines.len() as f32 * 15.0 + if lines.is_empty() { 0.0 } else { 3.0 };
    let mut y = ((h - total) / 2.0).max(0.0);
    if disc {
        let (ccx, ccy, rr) = (w / 2.0, y + d / 2.0, d / 2.0);
        cx.circle(ccx, ccy, rr, (255, 255, 255, 0.1));
        let mut g = rr * 0.3;
        while g < rr - 1.0 {
            cx.ring_line(ccx, ccy, g, (255, 255, 255, 0.1), 1.0);
            g += 4.0;
        }
        cx.circle(ccx, ccy, rr * 0.2, (255, 255, 255, 0.28));
        cx.ring_line(ccx, ccy, rr - 0.25, (255, 255, 255, 0.3), 0.5);
        match emoji {
            Some(e) => cx.emoji(e, ccx, ccy, d * 0.36),
            None => draw_note(cx, ccx, ccy, d * 0.46, (255, 255, 255, 0.85)),
        }
        y += d + 8.0;
    }
    cx.text(title, r(0.0, y, w, 19.0), 13.5, 700, Al::Center, WHITE);
    y += 22.0;
    for l in &lines {
        cx.text(l, r(0.0, y, w, 15.0), 11.5, 400, Al::Center, (255, 255, 255, 0.6));
        y += 15.0;
    }
}

/// Typing into a text setting stored under `key`. Returns whether it changed.
fn type_into(act: &mut Act, key: &str, current: &str, ev: &Ev) -> bool {
    let mut s = current.to_string();
    match ev {
        Ev::Char(_, ch) if !ch.is_control() => s.push(*ch),
        Ev::Key(_, 8) => {
            s.pop();
        }
        Ev::Key(_, 13) | Ev::Key(_, 27) => {
            act.focus(None);
            return false;
        }
        _ => return false,
    }
    act.set_opt(key, Value::String(s));
    true
}

fn opt_str(opts: &Value, key: &str) -> String {
    opts.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

// ———————————————————————————— Now playing ————————————————————————————

struct NowPlaying {
    fast: bool,
}

impl Widget for NowPlaying {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(pb) = playback(cx) else {
            self.fast = false;
            idle(cx, "Not playing", "Play music or a video and it shows here", None);
            return;
        };
        let style = cx.style;
        let look = match style {
            "vinyl" | "cassette" | "minimal" | "big" => style,
            _ => "card",
        };
        self.fast = pb.playing && !cx.preview && (look == "vinyl" || look == "cassette");
        match look {
            "vinyl" => np_vinyl(cx, &pb),
            "cassette" => np_cassette(cx, &pb),
            "minimal" => np_minimal(cx, &pb),
            "big" => np_big(cx, &pb),
            _ => np_card(cx, &pb),
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if let Ev::Click(id) = ev {
            click_transport(id);
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.fast {
            100
        } else {
            1000
        }
    }
}

fn np_card(cx: &mut Cx, pb: &Pb) {
    let (w, h) = (cx.w, cx.h);
    let seed = pb.seed();
    if w <= 240.0 {
        // art top-left, play in the corner, title and bar under
        let a = (w * 0.44).min(h * 0.46);
        shadow(cx, r(0.0, 0.0, a, a), 10.0, 0.8);
        art(cx, &pb.art, &seed, r(0.0, 0.0, a, a), 10.0, 0.42);
        btn(cx, T_PLAY, w - 15.0, 19.0, 38.0, if pb.playing { Glyph::Pause } else { Glyph::Play }, (255, 255, 255, 0.16), WHITE, true);
        progress_bar(cx, 0.0, h - 4.0, w, pb, false);
        let mut y = h - 4.0 - 5.0;
        if !pb.artist.is_empty() {
            y -= 16.0;
            cx.text(&pb.artist, r(0.0, y, w, 16.0), 12.0, 400, Al::Left, (255, 255, 255, 0.7));
        }
        cx.text(&pb.title, r(0.0, y - 18.0, w, 18.0), 13.5, 700, Al::Left, WHITE);
        return;
    }
    let short = h <= 120.0;
    let a = h.min(w * 0.46);
    let ay = (h - a) / 2.0;
    shadow(cx, r(0.0, ay, a, a), 10.0, 1.0);
    art(cx, &pb.art, &seed, r(0.0, ay, a, a), 10.0, 0.42);
    let x = a + 12.0;
    let iw = w - x;
    meta(cx, x, 0.0, iw, pb, MetaStyle { app: true, title: 14.5, lines: if short { 1 } else { 2 }, artist: 12.5, center: false }, true);
    transport_row(cx, x - 6.0, h - 18.0, pb.playing, true, 6.0, 36.0, (0, 0, 0, 0.0));
    let ph = if short || pb.dur <= 0.0 { 4.0 } else { 19.0 };
    progress_bar(cx, x, h - 36.0 - 6.0 - ph, iw, pb, !short);
}

fn vinyl_disc(cx: &mut Cx, ox: f32, oy: f32, rad: f32, pb: &Pb) {
    // shadow, grooves, a sheen; the label (the cover) turns with the song
    for (grow, dy, a) in [(5.0, 5.0, 0.06), (2.5, 3.0, 0.1), (0.8, 1.2, 0.16)] {
        cx.circle(ox, oy + dy, rad + grow, (0, 0, 0, a));
    }
    cx.circle(ox, oy, rad, hex(0x1f1f23));
    let label = rad * 0.36;
    let mut g = label + 2.6;
    while g < rad - 1.0 {
        cx.ring_line(ox, oy, g, hex(0x121214), 1.2);
        g += 2.6;
    }
    let deg = pb.pos / 3400.0 * 360.0;
    let seed = pb.seed();
    let src = pb.art.clone();
    rotated(cx, deg, ox, oy, |cx| {
        for (a0, a1) in [(40.0f32, 88.0f32), (220.0, 268.0)] {
            let mut pts = vec![(ox, oy)];
            let mut a = a0;
            while a <= a1 {
                let t = a.to_radians();
                pts.push((ox + t.sin() * rad, oy - t.cos() * rad));
                a += 4.0;
            }
            cx.polygon(&pts, (255, 255, 255, 0.07));
        }
        cx.circle(ox, oy, label + 2.0, (0, 0, 0, 0.5));
        art(cx, &src, &seed, r(ox - label, oy - label, label * 2.0, label * 2.0), label, 0.0);
        cx.circle(ox, oy, label * 0.12, hex(0x0d0d0f));
    });
    cx.ring_line(ox, oy, rad - 0.5, (255, 255, 255, 0.06), 1.0);
}

fn np_vinyl(cx: &mut Cx, pb: &Pb) {
    let (w, h) = (cx.w, cx.h);
    if w <= 240.0 {
        let side_h = 38.0;
        let d = (h - side_h - 6.0).min(w).max(20.0);
        vinyl_disc(cx, w / 2.0, d / 2.0, d / 2.0, pb);
        let y0 = h - side_h;
        let mw = w - 42.0;
        let mut ty = y0 + (side_h - if pb.artist.is_empty() { 17.0 } else { 32.0 }) / 2.0;
        cx.text(&pb.title, r(0.0, ty, mw, 17.0), 12.5, 700, Al::Left, WHITE);
        ty += 17.0;
        if !pb.artist.is_empty() {
            cx.text(&pb.artist, r(0.0, ty, mw, 15.0), 11.0, 400, Al::Left, (255, 255, 255, 0.7));
        }
        btn(cx, T_PLAY, w - 18.0, y0 + side_h / 2.0, 36.0, if pb.playing { Glyph::Pause } else { Glyph::Play }, (0, 0, 0, 0.0), WHITE, true);
        return;
    }
    let short = h <= 120.0;
    let deck_h = h.min(w * 0.56 / 1.42);
    let deck_w = deck_h * 1.42;
    let y0 = (h - deck_h) / 2.0;
    let d = deck_h * 0.94;
    vinyl_disc(cx, deck_w - d / 2.0, y0 + deck_h / 2.0, d / 2.0, pb);
    let sleeve = r(0.0, y0, deck_h, deck_h);
    shadow(cx, sleeve, 6.0, 1.0);
    art(cx, &pb.art.clone(), &pb.seed(), sleeve, 6.0, 0.42);
    let x = deck_w + 12.0;
    let iw = w - x;
    let st = MetaStyle { app: true, title: 14.5, lines: if short { 1 } else { 2 }, artist: 12.5, center: false };
    let mh = meta(cx, x, 0.0, iw, pb, st, false);
    let times = !short && pb.dur > 0.0;
    let ph = if times { 19.0 } else { 4.0 };
    let total = mh + 7.0 + ph + 7.0 + 36.0;
    let mut y = ((h - total) / 2.0).max(0.0);
    meta(cx, x, y, iw, pb, st, true);
    y += mh + 7.0;
    progress_bar(cx, x, y, iw, pb, times);
    y += ph + 7.0;
    transport_row(cx, x - 6.0, y + 18.0, pb.playing, true, 6.0, 36.0, (0, 0, 0, 0.0));
}

fn reel(cx: &mut Cx, ox: f32, oy: f32, rr: f32, wound: f32, deg: f32) {
    let ww = (1.0 + wound * 5.0).min(rr * 0.6);
    cx.ring_line(ox, oy, rr + ww / 2.0, hex(0x4b2f1f), ww);
    let light = hex(0xe8e8ea);
    rotated(cx, deg, ox, oy, |cx| {
        for k in 0..3 {
            let a0 = k as f32 * 120.0;
            let mut pts = vec![(ox, oy)];
            let mut a = a0;
            while a <= a0 + 43.2 {
                let t = a.to_radians();
                pts.push((ox + t.sin() * rr, oy - t.cos() * rr));
                a += 7.2;
            }
            cx.polygon(&pts, light);
        }
    });
    cx.circle(ox, oy, rr * 0.31, light);
}

fn tape(cx: &mut Cx, t: D2D_RECT_F, pb: &Pb) {
    let (tw, th) = (t.right - t.left, t.bottom - t.top);
    let rad = (tw * 0.06).clamp(4.0, 10.0);
    shadow(cx, t, rad, 1.2);
    if let Some(b) = lin_brush(cx, (t.left, t.top), (t.left + tw * 0.17, t.bottom), &[(0.0, hex(0x34343a)), (1.0, hex(0x1c1c21))]) {
        paint_rr(cx, t, rad, &b);
    }
    cx.outline(t, rad, (255, 255, 255, 0.08), 1.0);
    let pad = tw * 0.07;
    let (ix, iw, iy) = (t.left + pad, tw - 2.0 * pad, t.top + pad);
    let ch = th - pad;
    // the label: the song on a coloured sticker
    let hue = pb.hue();
    let lh = ch * 0.30;
    let label = r(ix, iy, iw, lh);
    if let Some(b) = lin_brush(cx, (0.0, iy), (0.0, iy + lh), &[(0.0, hsl(hue, 75.0, 70.0, 1.0)), (1.0, hsl(hue + 40.0, 70.0, 58.0, 1.0))]) {
        paint_rr(cx, label, (lh * 0.18).min(5.0), &b);
    }
    let m = cx.w.min(cx.h);
    let ts = (m * 0.054).clamp(10.0, 15.0).min(lh * 0.46);
    let as_ = (m * 0.042).clamp(9.0, 12.0).min(lh * 0.36);
    let sub = if !pb.artist.is_empty() {
        pb.artist.clone()
    } else if !pb.app.is_empty() {
        pb.app.clone()
    } else {
        "Side A".into()
    };
    let both = ts * 1.15 + as_ * 1.2;
    let ty = iy + (lh - both) / 2.0;
    let tx = ix + iw * 0.08;
    let tww = iw * 0.84;
    let ink = hex(0x1a1a1e);
    cx.text(&pb.title, r(tx, ty, tww, ts * 1.15), ts, 800, Al::Center, ink);
    cx.text(&sub, r(tx, ty + ts * 1.15, tww, as_ * 1.2), as_, 600, Al::Center, alpha(ink, 0.75));
    // the window with its two reels
    let wy = iy + lh + iw * 0.06;
    let wh = ch * 0.34;
    let wx = ix + iw * 0.12;
    let wwd = iw * 0.76;
    cx.fill(r(wx, wy, wwd, wh), wh / 2.0, (0, 0, 0, 0.55));
    cx.outline(r(wx, wy, wwd, wh), wh / 2.0, (255, 255, 255, 0.07), 1.0);
    if let Some(b) = lin_brush(cx, (wx + wwd * 0.3, 0.0), (wx + wwd * 0.7, 0.0), &[(0.0, alpha(hex(0x3a2418), 0.85)), (0.5, alpha(hex(0x4b2f1f), 0.85)), (1.0, alpha(hex(0x3a2418), 0.85))]) {
        paint_rr(cx, r(wx + wwd * 0.3, wy + wh * 0.22, wwd * 0.4, wh * 0.56), 3.0, &b);
    }
    let rr = wh * 0.43;
    let deg = -pb.pos / 2600.0 * 360.0;
    let p = pb.progress();
    reel(cx, wx + wwd * 0.04 + rr, wy + wh / 2.0, rr, 1.0 - p, deg);
    reel(cx, wx + wwd * 0.96 - rr, wy + wh / 2.0, rr, p, deg);
    // the screws strip at the bottom
    let sh = th * 0.09;
    cx.fill(r(t.left + tw * 0.24, t.bottom - th * 0.05 - sh, tw * 0.52, sh), 3.0, (255, 255, 255, 0.07));
}

fn np_cassette(cx: &mut Cx, pb: &Pb) {
    let (w, h) = (cx.w, cx.h);
    let narrow = w <= 240.0;
    let deck_h = 36.0;
    let tape_h0 = (h - deck_h - 8.0).max(30.0);
    let tw = w.min(tape_h0 * 1.58);
    let th = tw / 1.58;
    let total = th + 8.0 + deck_h;
    let y0 = ((h - total) / 2.0).max(0.0);
    tape(cx, r((w - tw) / 2.0, y0, tw, th), pb);
    let dw = w.min(320.0);
    let dx = (w - dw) / 2.0;
    let dy = y0 + th + 8.0;
    let trw = transport_w(!narrow, 2.0, 36.0);
    progress_bar(cx, dx, dy + deck_h / 2.0 - 2.0, dw - trw - 8.0, pb, false);
    transport_row(cx, dx + dw - trw, dy + deck_h / 2.0, pb.playing, !narrow, 2.0, 36.0, (0, 0, 0, 0.0));
}

fn np_minimal(cx: &mut Cx, pb: &Pb) {
    let (w, h) = (cx.w, cx.h);
    let narrow = w <= 240.0;
    let short = h <= 120.0;
    let st = MetaStyle { app: true, title: (h * 0.11).clamp(15.0, 26.0), lines: 2, artist: (h * 0.07).clamp(12.0, 16.0), center: false };
    meta(cx, 0.0, 0.0, w, pb, st, true);
    let trw = transport_w(!narrow, 0.0, 36.0);
    let foot = h - 18.0;
    transport_row(cx, w - trw + 6.0, foot, pb.playing, !narrow, 0.0, 36.0, (0, 0, 0, 0.0));
    let times = !narrow && !short && pb.dur > 0.0;
    let pw = w - trw + 6.0 - 10.0;
    let ph = if times { 19.0 } else { 4.0 };
    progress_bar(cx, 0.0, foot - ph / 2.0 + if times { 6.0 } else { 0.0 }, pw, pb, times);
}

fn np_big(cx: &mut Cx, pb: &Pb) {
    let (w, h) = (cx.w, cx.h);
    let b = bleed(cx);
    let seed = pb.seed();
    if !art(cx, &pb.art.clone(), &seed, b, 0.0, 0.0) {
        let s = (b.right - b.left).min(b.bottom - b.top) * 0.30;
        let (mx, my) = ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0 - s * 0.18);
        draw_note(cx, mx, my, s, (255, 255, 255, 0.85));
    }
    if let Some(br) = lin_brush(cx, (0.0, b.top), (0.0, b.bottom), &[(0.0, (0, 0, 0, 0.0)), (0.3, (0, 0, 0, 0.0)), (0.6, (0, 0, 0, 0.35)), (1.0, (0, 0, 0, 0.72))]) {
        paint_rr(cx, b, 0.0, &br);
    }
    if w <= 240.0 {
        btn(cx, T_PLAY, w - 14.0, h - 18.0, 36.0, if pb.playing { Glyph::Pause } else { Glyph::Play }, (255, 255, 255, 0.2), WHITE, true);
        let st = MetaStyle { app: false, title: 13.5, lines: 2, artist: 12.0, center: false };
        let mw = w - 40.0;
        let mh = meta(cx, 0.0, 0.0, mw, pb, st, false);
        meta(cx, 0.0, h - mh, mw, pb, st, true);
        return;
    }
    let short = h <= 120.0;
    progress_bar(cx, 0.0, h - 4.0, w, pb, false);
    let trw = transport_w(true, 6.0, 36.0);
    let row_bottom = h - 4.0 - 8.0;
    transport_row(cx, w - trw + 6.0, row_bottom - 18.0, pb.playing, true, 6.0, 36.0, (0, 0, 0, 0.0));
    let st = MetaStyle { app: false, title: 14.5, lines: if short { 1 } else { 2 }, artist: 12.5, center: false };
    let mw = w - trw - 2.0;
    let mh = meta(cx, 0.0, 0.0, mw, pb, st, false);
    meta(cx, 0.0, row_bottom - mh, mw, pb, st, true);
}

// ———————————————————————————— Lyrics ————————————————————————————

struct LyricsW;

impl Widget for LyricsW {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(pb) = playback(cx) else {
            idle(cx, "Lyrics", "Play a song to see its words here", None);
            return;
        };
        let (w, h) = (cx.w, cx.h);
        let (loading, lines, instrumental) = if cx.preview { (false, sample_lyrics(), false) } else { lyrics_for(&pb) };
        let mut top = 0.0;
        if h > 120.0 {
            art(cx, &pb.art.clone(), &pb.seed(), r(0.0, 0.0, 22.0, 22.0), 5.0, 0.6);
            title_artist(cx, r(30.0, 0.0, w - 30.0, 22.0), &pb.title, &pb.artist, 11.5);
            top = 30.0;
        }
        let body = r(0.0, top, w, h - top);
        let note = if loading {
            Some("Finding lyrics…")
        } else if instrumental {
            Some("♪ Instrumental")
        } else if lines.is_empty() {
            Some("No lyrics for this song")
        } else {
            None
        };
        if let Some(n) = note {
            cx.text(n, body, 13.0, 600, Al::Center, (255, 255, 255, 0.6));
            return;
        }
        let synced = lines.iter().any(|l| l.0 > 0);
        let idx = if synced { line_at(&lines, pb.pos) } else { 0 };
        if cx.style == "scroll" {
            lyrics_scroll(cx, body, &lines, idx);
        } else {
            lyrics_focus(cx, body, &lines, idx);
        }
    }
    fn interval_ms(&self) -> u32 {
        500
    }
}

fn lyrics_focus(cx: &mut Cx, body: D2D_RECT_F, lines: &[(u64, String)], idx: isize) {
    let w = body.right - body.left;
    let bh = body.bottom - body.top;
    let narrow = w <= 240.0;
    let roomy = bh > 150.0;
    let now_size = if narrow { (w * 0.09).clamp(14.0, 18.0) } else { ((cx.h) * 0.10).clamp(15.0, 26.0) };
    let max_lines = if narrow { 3.0 } else { 2.0 };
    let cur = if idx >= 0 { lines.get(idx as usize).map(|l| l.1.clone()) } else { None };
    let cur = cur.unwrap_or_else(|| "♪".into());
    let prev = if roomy && idx > 0 { lines.get(idx as usize - 1).map(|l| l.1.clone()) } else { None };
    let n_next = if roomy { 2 } else { 1 };
    let start = (idx + 1).max(0) as usize;
    let next: Vec<String> = lines.iter().skip(start).take(n_next).map(|l| l.1.clone()).collect();
    let one = cx.para_h("Ag", now_size, 800, w).max(1.0);
    let now_h = cx.para_h(&cur, now_size, 800, w).min(one * max_lines).max(one);
    let row = 16.0;
    let mut avail_next = next.len();
    let mut total = now_h + if prev.is_some() { row + 4.0 } else { 0.0 } + avail_next as f32 * (row + 4.0);
    while total > bh && avail_next > 0 {
        avail_next -= 1;
        total -= row + 4.0;
    }
    let mut y = body.top + ((bh - total) / 2.0).max(0.0);
    if let Some(p) = prev {
        cx.text(&p, r(body.left, y, w, row), 12.0, 600, Al::Left, (255, 255, 255, 0.42));
        y += row + 4.0;
    }
    cx.para(&cur, r(body.left, y, w, now_h + 0.5), now_size, 800, WHITE);
    y += now_h + 4.0;
    for (i, l) in next.iter().take(avail_next).enumerate() {
        cx.text(l, r(body.left, y, w, row), 12.0, 600, Al::Left, (255, 255, 255, if i == 0 { 0.42 } else { 0.26 }));
        y += row + 4.0;
    }
}

fn lyrics_scroll(cx: &mut Cx, body: D2D_RECT_F, lines: &[(u64, String)], idx: isize) {
    let row = 24.0;
    let bh = body.bottom - body.top;
    let mid = body.top + bh / 2.0;
    let at = idx.max(0);
    let clipped = cx.gfx.push_rounded_clip(cx.dc, rounded(body, 0.0));
    for (i, (_, text)) in lines.iter().enumerate() {
        let d = i as isize - at;
        let y = mid - row / 2.0 + d as f32 * row;
        if y + row < body.top || y > body.bottom {
            continue;
        }
        let dist = ((y + row / 2.0 - mid).abs() / (bh / 2.0)).min(1.0);
        let fade = if dist < 0.44 { 1.0 } else { ((1.0 - dist) / 0.56).clamp(0.0, 1.0) };
        let (size, col) = if i as isize == idx {
            (13.0 * 1.12, WHITE)
        } else if (i as isize) < idx {
            (13.0, (255, 255, 255, 0.28))
        } else {
            (13.0, (255, 255, 255, 0.4))
        };
        cx.text(text, r(body.left, y, body.right - body.left, row), size, 650, Al::Left, alpha(col, fade));
    }
    if clipped {
        Gfx::pop_clip(cx.dc);
    }
}

// ———————————————————————————— Visualizer ————————————————————————————

struct Viz {
    active: bool,
}

impl Widget for Viz {
    fn paint(&mut self, cx: &mut Cx) {
        let pb = playback(cx);
        let active = pb.as_ref().is_some_and(|p| p.playing);
        self.active = active && !cx.preview;
        let hue = hue_for(pb.as_ref());
        let meter = if cx.preview {
            meter_fake(cx.now.timestamp_millis())
        } else if active {
            meter_live()
        } else {
            Meter::default()
        };
        let style = cx.style;
        let look = match style {
            "mirror" | "wave" | "circle" => style,
            _ => "bars",
        };
        let n = if look == "circle" {
            40
        } else if cx.size == "small" {
            12
        } else if cx.size == "large" {
            28
        } else {
            32
        };
        let levels = bar_levels(&meter, n, active);
        let (w, h) = (cx.w, cx.h);
        let foot = h > 120.0;
        let stage = r(0.0, 0.0, w, if foot { h - 16.0 - 8.0 } else { h });
        match look {
            "wave" => viz_wave(cx, stage, &meter, active, hue),
            "circle" => viz_circle(cx, stage, &levels, pb.as_ref(), hue),
            _ => viz_bars(cx, stage, &levels, look == "mirror", hue, w <= 240.0),
        }
        if foot {
            let fy = h - 16.0;
            match &pb {
                Some(p) => {
                    let x = 16.0;
                    if p.playing {
                        eq_icon(cx, 0.0, fy + 12.5, WHITE);
                    } else {
                        cx.text("❚❚", r(0.0, fy, 14.0, 16.0), 8.0, 400, Al::Left, (255, 255, 255, 0.6));
                    }
                    title_artist(cx, r(x, fy, w - x, 16.0), &p.title, &p.artist, 11.5);
                }
                None => cx.text("Not playing", r(0.0, fy, w, 16.0), 11.5, 400, Al::Left, (255, 255, 255, 0.6)),
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.active {
            100
        } else {
            1000
        }
    }
}

fn viz_bars(cx: &mut Cx, stage: D2D_RECT_F, levels: &[f32], mirror: bool, hue: f32, narrow: bool) {
    let n = levels.len().max(1);
    let gap = if narrow { 2.0 } else { 3.0 };
    let sw = stage.right - stage.left;
    let sh = stage.bottom - stage.top;
    let bw = ((sw - gap * (n - 1) as f32) / n as f32).max(1.0);
    for (i, v) in levels.iter().enumerate() {
        let xk = i as f32 / (n.max(2) - 1) as f32;
        let x = stage.left + i as f32 * (bw + gap);
        let bh = (v * sh).max(2.0);
        let base = hsl(hue + xk * 90.0, 90.0, 64.0, 1.0);
        if mirror {
            let y = stage.top + (sh - bh) / 2.0;
            let area = r(x, y, bw, bh);
            if let Some(b) = lin_brush(cx, (0.0, y + bh), (0.0, y), &[(0.0, base), (0.5, WHITE), (1.0, base)]) {
                paint_rr(cx, area, bw / 2.0, &b);
            }
        } else {
            let y = stage.bottom - bh;
            let area = r(x, y, bw, bh);
            cx.fill(r(x - 1.5, y - 1.5, bw + 3.0, bh + 3.0), 4.0, hsl(hue + xk * 90.0, 90.0, 60.0, 0.12));
            let top = hsl(hue + xk * 90.0 + 30.0, 95.0, 80.0, 1.0);
            if let Some(b) = lin_brush(cx, (0.0, stage.bottom), (0.0, y), &[(0.0, base), (1.0, top)]) {
                paint_rr(cx, area, 3f32.min(bw / 2.0), &b);
            }
        }
    }
}

fn viz_wave(cx: &mut Cx, stage: D2D_RECT_F, m: &Meter, active: bool, hue: f32) {
    let sw = stage.right - stage.left;
    let sh = stage.bottom - stage.top;
    let mid = stage.top + sh / 2.0;
    let hl = m.history.len();
    let pts: Vec<f32> = (0..40)
        .map(|i| {
            let v = if active && hl + i >= 40 { m.history.get(hl + i - 40).copied().unwrap_or(0.0) } else { 0.0 };
            (v.powf(0.6) * 1.15).clamp(0.0, 1.0).max(0.02)
        })
        .collect();
    let mut poly: Vec<(f32, f32)> = pts.iter().enumerate().map(|(i, v)| (stage.left + sw * i as f32 / 39.0, mid - v * sh * 0.45)).collect();
    poly.extend(pts.iter().enumerate().rev().map(|(i, v)| (stage.left + sw * i as f32 / 39.0, mid + v * sh * 0.45)));
    if let Some(b) = lin_brush(cx, (stage.left, 0.0), (stage.right, 0.0), &[(0.0, hsl(hue, 90.0, 70.0, 0.85)), (1.0, hsl(hue + 80.0, 90.0, 68.0, 0.85))]) {
        cx.gfx.fill_polygon(cx.dc, &poly, &b);
    }
    cx.line(stage.left, mid, stage.right, mid, (255, 255, 255, 0.35), 1.0);
}

fn viz_circle(cx: &mut Cx, stage: D2D_RECT_F, levels: &[f32], pb: Option<&Pb>, hue: f32) {
    let s = (stage.right - stage.left).min(stage.bottom - stage.top);
    let (ox, oy) = ((stage.left + stage.right) / 2.0, (stage.top + stage.bottom) / 2.0);
    let bh = s * 0.19;
    let n = levels.len().max(1);
    for (i, v) in levels.iter().enumerate() {
        let a = i as f32 * 360.0 / n as f32;
        let t = a.to_radians();
        let (r0, r1) = (bh * 1.5, bh * 1.5 + v * bh);
        cx.line(ox + t.sin() * r0, oy - t.cos() * r0, ox + t.sin() * r1, oy - t.cos() * r1, hsl(hue + a / 4.0, 90.0, 72.0, 1.0), 3.0);
    }
    let ar = s * 0.25;
    let area = r(ox - ar, oy - ar, ar * 2.0, ar * 2.0);
    match pb {
        Some(p) => {
            let deg = p.pos / 14_000.0 * 360.0;
            let (src, seed) = (p.art.clone(), p.seed());
            shadow(cx, area, ar, 0.8);
            rotated(cx, deg, ox, oy, |cx| {
                art(cx, &src, &seed, area, ar, 0.42);
            });
        }
        None => art_gradient(cx, "idle", area, ar),
    }
}

// ———————————————————————————— Volume ————————————————————————————

const V_MUTE: u32 = 4;
const V_KNOB: u32 = 6;
const V_DOWN: u32 = 7;
const V_UP: u32 = 8;
const V_PRESET: u32 = 10;
const V_SEG: u32 = 100;

struct Volume {
    edit: bool,
    knob: (f32, f32),
    track: (f32, f32),
    segs: u32,
}

fn mute_btn(cx: &mut Cx, x: f32, y: f32, vol: f32, muted: bool) {
    let d = 28.0;
    let hover = cx.hit(V_MUTE, r(x - d / 2.0, y - d / 2.0, d, d));
    let k = if cx.is_pressed(V_MUTE) { 0.9 } else { 1.0 };
    let (bg, fg) = if muted { ((255, 255, 255, 0.9), (34, 34, 34, 1.0)) } else { ((255, 255, 255, if hover { 0.22 } else { 0.12 }), WHITE) };
    cx.circle(x, y, d / 2.0 * k, bg);
    let s = 18.0 * k;
    cx.svg(&speaker_svg(vol, muted, fg), r(x - s / 2.0, y - s / 2.0, s, s));
}

fn text_btn(cx: &mut Cx, id: u32, x: f32, y: f32, d: f32, label: &str) {
    let hover = cx.hit(id, r(x - d / 2.0, y - d / 2.0, d, d));
    let k = if cx.is_pressed(id) { 0.9 } else { 1.0 };
    cx.circle(x, y, d / 2.0 * k, (255, 255, 255, if hover { 0.22 } else { 0.12 }));
    cx.text(label, r(x - d / 2.0, y - d / 2.0 - 1.0, d, d), 17.0, 600, Al::Center, WHITE);
}

impl Widget for Volume {
    fn paint(&mut self, cx: &mut Cx) {
        self.edit = cx.edit;
        let (vol, muted) = vol_now(cx);
        let shown = if muted { 0.0 } else { vol };
        let pct = (vol * 100.0).round() as i32;
        let (w, h) = (cx.w, cx.h);
        let narrow = w <= 240.0;
        match cx.style {
            "knob" => {
                let s = if narrow { w.min(h) } else { h.min(w * 0.5) };
                let (kx, ky) = (if narrow { (w - s) / 2.0 } else { 0.0 }, (h - s) / 2.0);
                self.knob = (kx + s / 2.0, ky + s / 2.0);
                let a0 = 135.0f32;
                let ang = a0 + 270.0 * shown;
                let arc = |from: f32, to: f32, rr: f32| {
                    let p = |deg: f32| (50.0 + rr * deg.to_radians().cos(), 50.0 + rr * deg.to_radians().sin());
                    let (x1, y1) = p(from);
                    let (x2, y2) = p(to);
                    format!("M{x1:.2} {y1:.2} A{rr} {rr} 0 {} 1 {x2:.2} {y2:.2}", if to - from > 180.0 { 1 } else { 0 })
                };
                let t1 = (ang.to_radians().cos(), ang.to_radians().sin());
                let mut svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path d="{}" fill="none" stroke="white" stroke-opacity="0.16" stroke-width="6" stroke-linecap="round"/>"#,
                    arc(a0, a0 + 270.0, 44.0)
                );
                if shown > 0.005 {
                    let a = arc(a0, ang, 44.0);
                    svg.push_str(&format!(r#"<path d="{a}" fill="none" stroke="white" stroke-opacity="0.22" stroke-width="10" stroke-linecap="round"/><path d="{a}" fill="none" stroke="white" stroke-width="6" stroke-linecap="round"/>"#));
                }
                svg.push_str(&format!(
                    r#"<circle cx="50" cy="50" r="33" fill="white" fill-opacity="0.1" stroke="white" stroke-opacity="0.24" stroke-width="0.8"/><line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="white" stroke-width="3.4" stroke-linecap="round"/></svg>"#,
                    50.0 + 20.0 * t1.0,
                    50.0 + 20.0 * t1.1,
                    50.0 + 29.0 * t1.0,
                    50.0 + 29.0 * t1.1
                ));
                let area = r(kx, ky, s, s);
                cx.svg(&svg, area);
                cx.hit(V_KNOB, area);
                let vs = (w.min(h) * 0.09).clamp(11.0, 20.0);
                let label = if muted { "Muted".to_string() } else { format!("{pct}%") };
                cx.text(&label, r(kx, ky + s * 0.5 - vs * 0.7 + s * 0.06, s, vs * 1.4), vs, 700, Al::Center, WHITE);
                if !narrow {
                    let x = s + 14.0;
                    let total = 16.0 + 6.0 + 15.0 + 6.0 + 28.0;
                    let y = (h - total) / 2.0;
                    cx.text("VOLUME", r(x, y, w - x, 16.0), 11.5, 650, Al::Left, (255, 255, 255, 0.66));
                    cx.text("Drag or scroll the knob", r(x, y + 22.0, w - x, 15.0), 11.0, 400, Al::Left, (255, 255, 255, 0.55));
                    mute_btn(cx, x + 14.0, y + 43.0 + 14.0, vol, muted);
                }
            }
            "ring" => {
                let (s, ox, oy) = if narrow {
                    let avail = h - 28.0 - 6.0;
                    let s = avail.min(w);
                    (s, w / 2.0, s / 2.0)
                } else {
                    let s = h;
                    let total = s + 16.0 + 28.0;
                    let x0 = (w - total) / 2.0;
                    (s, x0 + s / 2.0, h / 2.0)
                };
                let stroke = s * 0.09;
                let col = if muted { (255, 255, 255, 0.3) } else { WHITE };
                cx.ring(ox, oy, s / 2.0 - stroke / 2.0, stroke, shown, col, (255, 255, 255, 0.15));
                let vs = (w.min(h) * 0.13).clamp(14.0, 30.0);
                let label = if muted { "—".to_string() } else { pct.to_string() };
                cx.text(&label, r(ox - s / 2.0, oy - vs * 0.7, s, vs * 1.4), vs, 700, Al::Center, WHITE);
                if narrow {
                    let by = h - 14.0;
                    let mx = w / 2.0;
                    text_btn(cx, V_DOWN, mx - 36.0, by, 28.0, "−");
                    mute_btn(cx, mx, by, vol, muted);
                    text_btn(cx, V_UP, mx + 36.0, by, 28.0, "+");
                } else {
                    let bx = ox + s / 2.0 + 16.0 + 14.0;
                    let my = h / 2.0;
                    text_btn(cx, V_UP, bx, my - 36.0, 28.0, "+");
                    mute_btn(cx, bx, my, vol, muted);
                    text_btn(cx, V_DOWN, bx, my + 36.0, 28.0, "−");
                }
            }
            _ => {
                // slider
                let ps = (h * 0.13).clamp(16.0, 28.0);
                let top_h = ps * 1.3;
                cx.text("SOUND", r(0.0, 0.0, w, top_h), 11.5, 650, Al::Left, (255, 255, 255, 0.66));
                let label = if muted { "Muted".to_string() } else { format!("{pct}%") };
                cx.text(&label, r(0.0, 0.0, w, top_h), ps, 700, Al::Right, WHITE);
                let presets = h > 150.0;
                let bottom = if presets { h - 24.0 - 10.0 } else { h };
                let my = top_h + (bottom - top_h) / 2.0;
                let th = (h * 0.16).clamp(12.0, 26.0);
                mute_btn(cx, 14.0, my, vol, muted);
                let tx = 36.0;
                let tw = (w - tx).max(10.0);
                self.track = (tx, tw);
                let track = r(tx, my - th / 2.0, tw, th);
                cx.fill(track, th / 2.0, (255, 255, 255, 0.16));
                cx.outline(track, th / 2.0, (255, 255, 255, 0.2), 0.5);
                if shown > 0.0 {
                    cx.fill(r(tx, my - th / 2.0, (tw * shown).max(th), th), th / 2.0, (255, 255, 255, 0.92));
                }
                let segs = ((tw / 4.0).floor() as u32).clamp(10, 99);
                self.segs = segs;
                let sw = tw / segs as f32;
                for i in 0..segs {
                    cx.hit(V_SEG + i, r(tx + i as f32 * sw, my - th / 2.0 - 4.0, sw, th + 8.0));
                }
                if presets {
                    let gap = 5.0;
                    let bw = (w - gap * 3.0) / 4.0;
                    for (i, x) in [0.25f32, 0.5, 0.75, 1.0].iter().enumerate() {
                        let area = r(i as f32 * (bw + gap), h - 24.0, bw, 24.0);
                        let on = !muted && (vol - x).abs() < 0.03;
                        let hover = cx.hit(V_PRESET + i as u32, area);
                        let bg = if on { (255, 255, 255, 0.9) } else { (255, 255, 255, if hover { 0.22 } else { 0.14 }) };
                        cx.fill(area, 12.0, bg);
                        let fg = if on { (29, 29, 31, 1.0) } else { WHITE };
                        cx.text(&format!("{}", (x * 100.0) as i32), area, 11.5, 650, Al::Center, fg);
                    }
                }
            }
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if self.edit {
            return;
        }
        let (vol, _) = last_vol();
        match ev {
            Ev::Click(V_MUTE) => toggle_mute(),
            Ev::Click(V_DOWN) => set_volume(vol - 0.05),
            Ev::Click(V_UP) => set_volume(vol + 0.05),
            Ev::Click(id) if (V_PRESET..V_PRESET + 4).contains(&id) => set_volume([0.25, 0.5, 0.75, 1.0][(id - V_PRESET) as usize]),
            Ev::Click(id) if id >= V_SEG && id < V_SEG + self.segs => set_volume((id - V_SEG) as f32 / (self.segs - 1).max(1) as f32),
            Ev::Drag(id, x, _) if id >= V_SEG && id < V_SEG + self.segs => {
                if self.track.1 > 0.0 {
                    set_volume((x - self.track.0) / self.track.1);
                }
            }
            Ev::Drag(V_KNOB, x, y) => {
                let deg = (y - self.knob.1).atan2(x - self.knob.0).to_degrees();
                let mut rel = (deg - 135.0).rem_euclid(360.0);
                if rel > 270.0 {
                    rel = if rel > 315.0 { 0.0 } else { 270.0 };
                }
                set_volume(rel / 270.0);
            }
            Ev::Wheel(_, d) if d != 0.0 => set_volume(vol + if d > 0.0 { 0.02 } else { -0.02 }),
            _ => {}
        }
    }
}

// ———————————————————————————— Controls only ————————————————————————————

struct Controls;

impl Widget for Controls {
    fn paint(&mut self, cx: &mut Cx) {
        let pb = playback(cx);
        let (w, h) = (cx.w, cx.h);
        let round = cx.style == "round";
        let live = pb.is_some();
        let extra = h > 110.0;
        let m = w.min(h);
        let bd = (m * 0.22).clamp(32.0, 52.0);
        let pd = (m * 0.30).clamp(40.0, 66.0);
        let gap = (w * 0.05).clamp(4.0, 22.0);
        let (padx, pady) = if round { (0.0, 0.0) } else { (8.0, 4.0) };
        let gw = bd * 2.0 + pd + gap * 2.0 + padx * 2.0;
        let gh = pd + pady * 2.0;
        let total = gh + if extra { 16.0 + 8.0 + 8.0 + 3.0 } else { 0.0 };
        let mut y = ((h - total) / 2.0).max(0.0);
        if extra {
            match &pb {
                Some(p) => {
                    let tw = (cx.text_w(&p.title, 12.0, 700) + if p.artist.is_empty() { 0.0 } else { cx.text_w(&format!(" · {}", p.artist), 12.0, 400) } + if p.playing { 16.0 } else { 0.0 }).min(w);
                    let mut x = (w - tw) / 2.0;
                    if p.playing {
                        eq_icon(cx, x, y + 12.5, WHITE);
                        x += 16.0;
                    }
                    title_artist(cx, r(x, y, w - x, 16.0), &p.title, &p.artist, 12.0);
                }
                None => cx.text("Nothing playing", r(0.0, y, w, 16.0), 12.0, 400, Al::Center, (255, 255, 255, 0.6)),
            }
            y += 24.0;
        }
        let gx = (w - gw) / 2.0;
        if !round {
            let area = r(gx, y, gw, gh);
            cx.fill(area, gh / 2.0, (255, 255, 255, 0.12));
            cx.outline(area, gh / 2.0, (255, 255, 255, 0.22), 0.5);
        }
        let cy = y + gh / 2.0;
        let playing = pb.as_ref().is_some_and(|p| p.playing);
        let skip_bg = if round { (255, 255, 255, 0.14) } else { (0, 0, 0, 0.0) };
        let mut x = gx + padx;
        if round {
            shadow(cx, r(x, cy - bd / 2.0, bd, bd), bd / 2.0, 0.5);
        }
        btn(cx, T_PREV, x + bd / 2.0, cy, bd, Glyph::Prev, skip_bg, WHITE, live);
        x += bd + gap;
        let (play_bg, play_fg) = if round { ((255, 255, 255, 0.92), (29, 29, 31, 1.0)) } else { ((0, 0, 0, 0.0), WHITE) };
        if round {
            shadow(cx, r(x, cy - pd / 2.0, pd, pd), pd / 2.0, 0.5);
        }
        btn(cx, T_PLAY, x + pd / 2.0, cy, pd, if playing { Glyph::Pause } else { Glyph::Play }, play_bg, play_fg, live);
        x += pd + gap;
        if round {
            shadow(cx, r(x, cy - bd / 2.0, bd, bd), bd / 2.0, 0.5);
        }
        btn(cx, T_NEXT, x + bd / 2.0, cy, bd, Glyph::Next, skip_bg, WHITE, live);
        if extra {
            if let Some(p) = pb.as_ref().filter(|p| p.dur > 0.0) {
                let lw = w * 0.7;
                cx.bar(r((w - lw) / 2.0, y + gh + 8.0, lw, 3.0), p.progress(), WHITE, (255, 255, 255, 0.18));
            }
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if let Ev::Click(id) = ev {
            click_transport(id);
        }
    }
}

// ———————————————————————————— Recently played ————————————————————————————

const CLEAR_ID: u32 = SETTINGS_IDS + 50;

struct RecentW;

fn ago(at: i64, now: i64) -> String {
    let m = ((now - at) as f64 / 60_000.0).round() as i64;
    if m < 1 {
        return "now".into();
    }
    if m < 60 {
        return format!("{m}m");
    }
    let h = (m as f64 / 60.0).round() as i64;
    if h < 24 {
        return format!("{h}h");
    }
    format!("{}d", (h as f64 / 24.0).round() as i64)
}

fn sample_recent(now: i64) -> Vec<RecentTrack> {
    [
        ("Golden Hour Drive", "Neon Coast", "Spotify", 0),
        ("Paper Planets", "Lumen Bay", "Spotify", 4 * 60_000),
        ("Low Tide", "The Quiet Hours", "YouTube", 11 * 60_000),
        ("Velvet Static", "Mira Sol", "Spotify", 26 * 60_000),
        ("North of Here", "Atlas Youth", "Apple Music", 58 * 60_000),
        ("Glass Garden", "Opaline", "Spotify", 2 * 3_600_000),
    ]
    .iter()
    .map(|(t, a, app, ago)| RecentTrack { title: t.to_string(), artist: a.to_string(), app: app.to_string(), art: None, at: now - ago })
    .collect()
}

impl Widget for RecentW {
    fn paint(&mut self, cx: &mut Cx) {
        let _ = playback(cx); // records what plays while this is shown
        let now = cx.now.timestamp_millis();
        let list = if cx.preview { sample_recent(now) } else { recent_list(cx.app) };
        let (w, h) = (cx.w, cx.h);
        cx.emoji("🕘", 7.0, 9.0, 11.0);
        cx.text("Recently played", r(20.0, 0.0, w - 20.0, 18.0), 12.5, 650, Al::Left, (255, 255, 255, 0.9));
        if cx.edit && !cx.preview && !list.is_empty() {
            cx.button(CLEAR_ID, r(w - 52.0, -3.0, 52.0, 24.0), "Clear", false);
        }
        let top = 26.0;
        if list.is_empty() {
            cx.text("Songs you play will be listed here", r(0.0, top, w, h - top), 12.0, 400, Al::Center, (255, 255, 255, 0.55));
            return;
        }
        if cx.style == "grid" {
            let gap = 8.0;
            let cols = (((w + gap) / (62.0 + gap)).floor() as usize).max(1);
            let tile = (w - gap * (cols - 1) as f32) / cols as f32;
            let caps = h > 180.0;
            let row_h = tile + if caps { 17.0 } else { 0.0 };
            for (i, t) in list.iter().take(12).enumerate() {
                let (col, row) = (i % cols, i / cols);
                let y = top + row as f32 * (row_h + gap);
                if y + tile > h + 1.0 {
                    break;
                }
                let x = col as f32 * (tile + gap);
                let area = r(x, y, tile, tile);
                art(cx, t.art.as_deref().unwrap_or(""), &format!("{}{}", t.title, t.artist), area, 8.0, 0.5);
                if caps {
                    cx.text(&t.title, r(x, y + tile + 3.0, tile, 14.0), 10.5, 600, Al::Left, (255, 255, 255, 0.75));
                }
            }
        } else {
            let narrow = w <= 240.0;
            let mut y = top;
            for (i, t) in list.iter().enumerate() {
                if y + 30.0 > h + 1.0 {
                    break;
                }
                art(cx, t.art.as_deref().unwrap_or(""), &format!("{}{}", t.title, t.artist), r(0.0, y, 30.0, 30.0), 6.0, 0.5);
                let x = 39.0;
                let ago_w = if narrow { 0.0 } else { 34.0 };
                let tw = w - x - ago_w;
                cx.text(&t.title, r(x, y, tw, 16.0), 12.5, 650, Al::Left, if i == 0 { WHITE } else { (255, 255, 255, 0.88) });
                let sub = if !t.artist.is_empty() {
                    t.artist.as_str()
                } else if !t.app.is_empty() {
                    t.app.as_str()
                } else {
                    "Unknown artist"
                };
                cx.text(sub, r(x, y + 15.0, tw, 15.0), 11.0, 400, Al::Left, (255, 255, 255, 0.58));
                if !narrow {
                    cx.text(&ago(t.at, now), r(w - ago_w, y, ago_w, 30.0), 10.5, 400, Al::Right, (255, 255, 255, 0.5));
                }
                y += 36.0;
            }
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(CLEAR_ID) = ev {
            recent_clear(act.app);
        }
    }
}

// ———————————————————————————— Album art ————————————————————————————

const A_HOVER: u32 = 60;

struct AlbumArt {
    bg: Option<(String, ID2D1Bitmap1)>,
}

impl Widget for AlbumArt {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(pb) = playback(cx) else {
            idle(cx, "Album art", "The cover of what's playing shows here", None);
            return;
        };
        let (w, h) = (cx.w, cx.h);
        let seed = pb.seed();
        let b = bleed(cx);
        if cx.style == "full" {
            art(cx, &pb.art, &seed, b, 0.0, 0.3);
            let hover = cx.hit(A_HOVER, r(0.0, 0.0, w, h));
            if hover {
                let cap_h = 26.0 + 16.0 + if pb.artist.is_empty() { 0.0 } else { 15.0 } + 12.0;
                let area = r(b.left, b.bottom - cap_h, b.right - b.left, cap_h);
                if let Some(br) = lin_brush(cx, (0.0, area.top), (0.0, area.bottom), &[(0.0, (0, 0, 0, 0.0)), (1.0, (0, 0, 0, 0.6))]) {
                    paint_rr(cx, area, 0.0, &br);
                }
                let mut y = b.bottom - 12.0 - if pb.artist.is_empty() { 0.0 } else { 15.0 } - 16.0;
                cx.text(&pb.title, r(0.0, y, w, 16.0), 12.0, 700, Al::Left, WHITE);
                y += 16.0;
                if !pb.artist.is_empty() {
                    cx.text(&pb.artist, r(0.0, y, w, 15.0), 12.0, 400, Al::Left, (255, 255, 255, 0.75));
                }
            }
            return;
        }
        // framed: the cover blurred behind, the cover on top
        let bmp = cx.image(&pb.art);
        match &bmp {
            Some(full) => {
                let fresh = self.bg.as_ref().is_none_or(|(k, _)| *k != pb.art);
                if fresh {
                    self.bg = cx.gfx.blurred(full, 160.0, 160.0, 10.0).map(|bb| (pb.art.clone(), bb));
                }
                if let Some((_, bb)) = &self.bg {
                    cover(cx, bb, r(b.left - 44.0, b.top - 44.0, b.right - b.left + 88.0, b.bottom - b.top + 88.0), 0.9, 1.0, (0.0, 0.0));
                    cx.fill(b, 0.0, (0, 0, 0, 0.15));
                }
            }
            None => art_gradient(cx, &seed, b, 0.0),
        }
        let s = w.min(h) * if pb.playing { 1.0 } else { 0.92 };
        let area = r((w - s) / 2.0, (h - s) / 2.0, s, s);
        shadow(cx, area, 12.0, 2.0);
        art(cx, &pb.art, &seed, area, 12.0, 0.42);
        cx.outline(area, 12.0, (255, 255, 255, 0.25), 0.5);
    }
}

// ———————————————————————————— Song progress ————————————————————————————

const P_DIAL: u32 = 41;

struct ProgressW;

impl Widget for ProgressW {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(pb) = playback(cx) else {
            idle(cx, "Not playing", "Play music or a video and it shows here", None);
            return;
        };
        let (w, h) = (cx.w, cx.h);
        let hue = pb.hue();
        if cx.style == "arc" {
            let show_artist = h > 130.0;
            let meta_h = 17.0 + if show_artist { 15.0 } else { 0.0 };
            let gh0 = (h - meta_h - 4.0).max(20.0);
            let gw = w.min(gh0 * 100.0 / 56.0);
            let gh = gw * 0.56;
            let (gx, gy) = ((w - gw) / 2.0, 0.0);
            let p = pb.progress();
            let t = std::f32::consts::PI * p;
            let (ex, ey) = (50.0 - 42.0 * t.cos(), 50.0 - 42.0 * t.sin());
            let fill = hsl(hue, 95.0, 74.0, 1.0);
            let rgb = format!("rgb({},{},{})", fill.0, fill.1, fill.2);
            let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 56"><path d="M8 50 A42 42 0 0 1 92 50" fill="none" stroke="white" stroke-opacity="0.16" stroke-width="7" stroke-linecap="round"/>"#);
            if p > 0.002 {
                let d = format!("M8 50 A42 42 0 0 1 {ex:.2} {ey:.2}");
                svg.push_str(&format!(r#"<path d="{d}" fill="none" stroke="{rgb}" stroke-opacity="0.3" stroke-width="11" stroke-linecap="round"/><path d="{d}" fill="none" stroke="{rgb}" stroke-width="7" stroke-linecap="round"/>"#));
            }
            svg.push_str("</svg>");
            cx.svg(&svg, r(gx, gy, gw, gh));
            let ts = (w.min(h) * 0.12).clamp(14.0, 30.0);
            let of_y = gy + gh * 0.96 - 12.0;
            cx.text(&format!("of {}", mmss(pb.dur)), r(gx, of_y, gw, 12.0), 10.5, 400, Al::Center, (255, 255, 255, 0.6));
            cx.text(&mmss(pb.pos), r(gx, of_y - ts * 1.1, gw, ts * 1.1), ts, 700, Al::Center, WHITE);
            let my = h - meta_h;
            cx.text(&pb.title, r(0.0, my, w, 17.0), 12.5, 700, Al::Center, WHITE);
            if show_artist {
                let sub = if pb.artist.is_empty() { pb.app.clone() } else { pb.artist.clone() };
                cx.text(&sub, r(0.0, my + 17.0, w, 15.0), 11.0, 400, Al::Center, (255, 255, 255, 0.62));
            }
            return;
        }
        // ring
        let narrow = w <= 240.0;
        let d = h.min(w);
        let (dx, dy) = (if narrow { (w - d) / 2.0 } else { 0.0 }, (h - d) / 2.0);
        let (ox, oy) = (dx + d / 2.0, dy + d / 2.0);
        let stroke = d * 0.05;
        let rad = d * 0.46;
        let col = hsl(hue, 95.0, 75.0, 1.0);
        cx.ring(ox, oy, rad, stroke * 2.2, pb.progress(), alpha(hsl(hue, 90.0, 65.0, 1.0), 0.25), (0, 0, 0, 0.0));
        cx.ring(ox, oy, rad, stroke, pb.progress(), col, (255, 255, 255, 0.16));
        let ar = d * 0.4;
        art(cx, &pb.art.clone(), &pb.seed(), r(ox - ar, oy - ar, ar * 2.0, ar * 2.0), ar, 0.42);
        let pd = d * 0.34;
        let play_area = r(ox - pd / 2.0, oy - pd / 2.0, pd, pd);
        let hover_play = cx.hit(T_PLAY, play_area);
        let hover_dial = cx.hit(P_DIAL, r(dx, dy, d, d));
        if !pb.playing || hover_play || hover_dial {
            let k = if cx.is_pressed(T_PLAY) { 0.9 } else { 1.0 };
            cx.circle(ox, oy, pd / 2.0 * k, (0, 0, 0, if hover_play { 0.5 } else { 0.35 }));
            draw_glyph(cx, if pb.playing { Glyph::Pause } else { Glyph::Play }, ox, oy, pd * 0.62 * k, if cx.edit { alpha(WHITE, 0.75) } else { WHITE });
        }
        if narrow {
            return;
        }
        let x = d + 14.0;
        let iw = w - x;
        let short = h <= 120.0;
        let st = MetaStyle { app: true, title: 14.5, lines: if short { 1 } else { 2 }, artist: 12.5, center: false };
        let mh = meta(cx, x, 0.0, iw, &pb, st, false);
        let total = mh + 6.0 + 15.0 + 6.0 + 36.0;
        let mut y = ((h - total) / 2.0).max(0.0);
        meta(cx, x, y, iw, &pb, st, true);
        y += mh + 6.0;
        cx.text(&format!("{} / {}", mmss(pb.pos), mmss(pb.dur)), r(x, y, iw, 15.0), 11.5, 600, Al::Left, (255, 255, 255, 0.65));
        y += 15.0 + 6.0;
        transport_row(cx, x - 6.0, y + 18.0, pb.playing, true, 6.0, 36.0, (0, 0, 0, 0.0));
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if let Ev::Click(id) = ev {
            click_transport(id);
        }
    }
}

// ———————————————————————————— Photos ————————————————————————————

/// A web link or a data URI stays as it is; `file:///` links become paths.
fn pic_src(raw: &str) -> String {
    let s = raw.trim().trim_matches('"').trim();
    if s.is_empty() {
        return String::new();
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("file://") {
        let p = s[7..].trim_start_matches('/');
        return p.replace("%20", " ").replace('/', "\\");
    }
    s.to_string()
}

enum Pic {
    Sample(usize),
    Bmp(ID2D1Bitmap1),
    Loading,
    Bad,
}

fn load_pic(cx: &mut Cx, src: &str) -> Pic {
    if let Some(b) = cx.image(src) {
        return Pic::Bmp(b);
    }
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Pic::Loading
    } else {
        Pic::Bad
    }
}

/// A soft made-up landscape (gallery previews).
fn sample_pic(cx: &mut Cx, n: usize, area: D2D_RECT_F, radius: f32) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let (bg, sun, hills): ([u32; 3], u32, [u32; 2]) = match n % 4 {
        1 => ([0x8fd3ff, 0xc9ecff, 0xfff2d9], 0xfff3c4, [0x4fae7a, 0x2f7d5a]),
        2 => ([0x0f1f45, 0x2a3f8f, 0x6f7fd8], 0xf3f5ff, [0x141a35, 0x0b0f22]),
        3 => ([0xffd6e7, 0xffc2a8, 0xffe8b0], 0xfff3c4, [0xe07a8f, 0xb85873]),
        _ => ([0xffb37a, 0xff7b8f, 0x7b5cff], 0xfff3c4, [0x4b2f6b, 0x2c1d4a]),
    };
    let clipped = cx.gfx.push_rounded_clip(cx.dc, rounded(area, radius));
    let mid = if n % 4 == 0 { 0.55 } else { 0.6 };
    if let Some(b) = lin_brush(cx, (0.0, area.top), (0.0, area.bottom), &[(0.0, hex(bg[0])), (mid, hex(bg[1])), (1.0, hex(bg[2]))]) {
        paint_rr(cx, area, radius, &b);
    }
    let (sw, sl, st) = if n % 4 == 2 { (0.14, 0.22, 0.18) } else { (0.22, 0.58, 0.26) };
    let sr = w * sw / 2.0;
    let (sx, sy) = (area.left + w * sl + sr, area.top + h * st + sr);
    let glow = hex(sun);
    if let Some(b) = rad_brush(cx, (sx, sy), sr * 2.2, sr * 2.2, &[(0.0, alpha(glow, 0.6)), (0.45, alpha(glow, 0.35)), (1.0, alpha(glow, 0.0))]) {
        unsafe { cx.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: sx, Y: sy }, radiusX: sr * 2.2, radiusY: sr * 2.2 }, &b) };
    }
    cx.circle(sx, sy, sr, glow);
    // hills: left -20% right -10% bottom -34% height 70%; then left 30% right -40% bottom -44%
    let (l1, r1) = (area.left - 0.2 * w, area.right + 0.1 * w);
    let (t1, b1) = (area.bottom + 0.34 * h - 0.7 * h, area.bottom + 0.34 * h);
    ellipse(cx, (l1 + r1) / 2.0, (t1 + b1) / 2.0, (r1 - l1) / 2.0, (b1 - t1) / 2.0, hex(hills[0]));
    let (l2, r2) = (area.left + 0.3 * w, area.right + 0.4 * w);
    let (t2, b2) = (area.bottom + 0.44 * h - 0.7 * h, area.bottom + 0.44 * h);
    ellipse(cx, (l2 + r2) / 2.0, (t2 + b2) / 2.0, (r2 - l2) / 2.0, (b2 - t2) / 2.0, hex(hills[1]));
    if clipped {
        Gfx::pop_clip(cx.dc);
    }
}

fn draw_pic(cx: &mut Cx, pic: &Pic, area: D2D_RECT_F, radius: f32) {
    match pic {
        Pic::Sample(n) => sample_pic(cx, *n, area, radius),
        Pic::Bmp(b) => cx.draw_image(b, area, radius),
        Pic::Loading => cx.fill(area, radius, (0, 0, 0, 0.25)),
        Pic::Bad => {
            cx.fill(area, radius, (0, 0, 0, 0.25));
            let inner = r(area.left + 8.0, area.top, area.right - area.left - 16.0, area.bottom - area.top);
            let w = inner.right - inner.left;
            let lines = wrap_lines(cx, "Can't open this picture", 11.5, 400, w.max(20.0), 3);
            let mut y = (area.top + area.bottom) / 2.0 - lines.len() as f32 * 7.5;
            for l in &lines {
                cx.text(l, r(inner.left, y, w, 15.0), 11.5, 400, Al::Center, (255, 255, 255, 0.7));
                y += 15.0;
            }
        }
    }
}

const PH_SRC: u32 = SETTINGS_IDS;
const PH_CAPTION: u32 = SETTINGS_IDS + 1;

struct Photo;

fn photo_raw(opts: &Value) -> String {
    let s = opt_str(opts, "src");
    if s.is_empty() {
        opt_str(opts, "photoUrl")
    } else {
        s
    }
}

impl Widget for Photo {
    fn paint(&mut self, cx: &mut Cx) {
        let style = cx.style;
        let look = match style {
            "borderless" | "round" => style,
            _ => "polaroid",
        };
        let raw = photo_raw(cx.opts);
        let caption = cx.opt("caption");
        let src = pic_src(&raw);
        let pic = if cx.preview {
            Some(Pic::Sample(1))
        } else if src.is_empty() {
            None
        } else {
            Some(load_pic(cx, &src))
        };
        let (w, h) = (cx.w, cx.h);
        match pic {
            None => {
                let hint = if cx.edit { "Add a picture below" } else { "Edit widgets to choose a picture" };
                idle(cx, "Photo frame", hint, Some("🖼️"));
            }
            Some(pic) => match look {
                "borderless" => {
                    let b = bleed(cx);
                    draw_pic(cx, &pic, b, 0.0);
                }
                "round" => {
                    let s = w.min(h) - 8.0;
                    let area = r((w - s) / 2.0, (h - s) / 2.0, s, s);
                    shadow(cx, area, s / 2.0, 1.6);
                    cx.circle(w / 2.0, h / 2.0, s / 2.0 + 4.0, (255, 255, 255, 0.85));
                    draw_pic(cx, &pic, area, s / 2.0);
                }
                _ => {
                    let aspect = if w >= 300.0 && h <= 240.0 { 1.3 } else { 0.86 };
                    let mut ph = h - 4.0;
                    let mut pw = ph * aspect;
                    if pw > w - 4.0 {
                        pw = w - 4.0;
                        ph = pw / aspect;
                    }
                    let frame = r((w - pw) / 2.0, (h - ph) / 2.0, pw, ph);
                    let cap = if cx.preview { "Summer, 2026".to_string() } else { caption.clone() };
                    rotated(cx, -2.2, w / 2.0, h / 2.0, |cx| {
                        shadow(cx, frame, 3.0, 1.6);
                        cx.fill(frame, 3.0, hex(0xfbfaf7));
                        let pad = pw * 0.06;
                        let cap_h = ph * 0.22;
                        let inner = r(frame.left + pad, frame.top + pad, pw - 2.0 * pad, (ph - pad - cap_h).max(4.0));
                        cx.fill(inner, 0.0, hex(0x222222));
                        draw_pic(cx, &pic, inner, 0.0);
                        if !cap.is_empty() {
                            let fs = (w.min(h) * 0.06).clamp(10.0, 16.0).min(cap_h * 0.55);
                            cx.text(&cap, r(frame.left + 4.0, frame.bottom - cap_h, pw - 8.0, cap_h), fs, SCRIPT, Al::Center, hex(0x3b3b40));
                        }
                    });
                }
            },
        }
        let mut fields = vec![(PH_SRC, "Picture", raw, "Click the folder, or paste a link")];
        if look == "polaroid" {
            fields.push((PH_CAPTION, "Caption", caption, "A few words"));
        }
        cx.settings_with(&fields, &[PH_SRC]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(id) if id == PH_SRC + BROWSE => pick_pictures(act.tile.to_string(), "src", false),
            Ev::Char(PH_SRC, _) | Ev::Key(PH_SRC, _) => {
                let cur = photo_raw(act.opts);
                type_into(act, "src", &cur, &ev);
            }
            Ev::Char(PH_CAPTION, _) | Ev::Key(PH_CAPTION, _) => {
                let cur = opt_str(act.opts, "caption");
                type_into(act, "caption", &cur, &ev);
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == PH_SRC || id == PH_CAPTION
    }
}

// —— Slideshow ——

const SL_SRCS: u32 = SETTINGS_IDS;
const SL_SECS: u32 = SETTINGS_IDS + 1;
const SL_PREV: u32 = 30;
const SL_NEXT: u32 = 31;
const SL_STAGE: u32 = 39;

struct Slides {
    idx: usize,
    prev: Option<usize>,
    since: Option<Instant>,
    count: usize,
    fast: u32,
}

fn split_pics(raw: &str) -> Vec<String> {
    raw.split([';', '\n']).map(|s| s.trim()).filter(|s| !s.is_empty()).take(40).map(str::to_string).collect()
}

fn slide_secs(opts: &Value) -> f32 {
    let v = opts.get("seconds").and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))).unwrap_or(8.0);
    let v = if v > 0.0 { v } else { 8.0 };
    v.clamp(3.0, 600.0) as f32
}

impl Slides {
    fn go(&mut self, to: usize) {
        if self.count == 0 {
            return;
        }
        self.prev = Some(self.idx % self.count);
        self.idx = to % self.count;
        self.since = Some(Instant::now());
    }
}

impl Widget for Slides {
    fn paint(&mut self, cx: &mut Cx) {
        let raw = cx.opt("srcs");
        let secs = slide_secs(cx.opts);
        let list = if cx.preview { Vec::new() } else { split_pics(&raw) };
        let count = if cx.preview { 4 } else { list.len() };
        self.count = count;
        let secs_text = cx.opts.get("seconds").map(|v| v.as_f64().map(|f| format!("{}", f as i64)).or_else(|| v.as_str().map(str::to_string)).unwrap_or_default()).unwrap_or_else(|| "8".into());
        let fields = [(SL_SRCS, "Pictures", raw.clone(), "Click the folder, or paste links"), (SL_SECS, "Seconds", secs_text, "8")];
        if count == 0 {
            self.fast = 1000;
            let hint = if cx.edit { "Add pictures below" } else { "Edit widgets to add pictures" };
            idle(cx, "Slideshow", hint, Some("🎞️"));
            cx.settings_with(&fields, &[SL_SRCS]);
            return;
        }
        let period = if cx.preview { 4.0 } else { secs };
        let since = *self.since.get_or_insert_with(Instant::now);
        if count >= 2 && since.elapsed().as_secs_f32() >= period {
            let next = (self.idx + 1) % count;
            self.go(next);
        }
        self.idx %= count;
        let el = self.since.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);
        let ken = cx.style == "kenburns";
        let b = bleed(cx);
        let fade = (el / 1.2).clamp(0.0, 1.0);
        let fading = fade < 1.0 && self.prev.is_some_and(|p| p < count && p != self.idx);
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        let zoom_at = |t: f32| if ken { (1.02 + 0.12 * ease(t), (-0.02 * ease(t), -0.015 * ease(t))) } else { (1.0, (0.0, 0.0)) };
        let draw_slide = |cx: &mut Cx, i: usize, t: f32| {
            let (z, sh) = zoom_at(t);
            if cx.preview {
                // sample pictures: zoom by drawing a slightly larger area
                let (bw, bh) = (b.right - b.left, b.bottom - b.top);
                let area = r(b.left - bw * (z - 1.0) / 2.0 + sh.0 * bw, b.top - bh * (z - 1.0) / 2.0 + sh.1 * bh, bw * z, bh * z);
                sample_pic(cx, i, area, 0.0);
                return;
            }
            let src = pic_src(&list[i]);
            match load_pic(cx, &src) {
                Pic::Bmp(bmp) => cover(cx, &bmp, b, 1.0, z, sh),
                other => draw_pic(cx, &other, b, 0.0),
            }
        };
        if fading {
            let p = self.prev.unwrap_or(0);
            draw_slide(cx, p, (period + el) / (period + 1.2));
            push_opacity(cx, b, fade);
            draw_slide(cx, self.idx, el / (period + 1.2));
            Gfx::pop_clip(cx.dc);
        } else {
            draw_slide(cx, self.idx, el / (period + 1.2));
        }
        self.fast = if fading { 50 } else if ken { 200 } else { 1000 };
        let (w, h) = (cx.w, cx.h);
        if count > 1 {
            let show_nav = cx.is_hover(SL_STAGE) || cx.is_hover(SL_PREV) || cx.is_hover(SL_NEXT);
            for (id, x, label) in [(SL_PREV, b.left + 22.0, "‹"), (SL_NEXT, b.right - 22.0, "›")] {
                let area = r(x - 14.0, h / 2.0 - 14.0, 28.0, 28.0);
                let hover = cx.hit(id, area);
                if show_nav {
                    cx.circle(x, h / 2.0, 14.0, (0, 0, 0, if hover { 0.45 } else { 0.3 }));
                    cx.text(label, r(x - 14.0, h / 2.0 - 16.0, 28.0, 28.0), 20.0, 400, Al::Center, WHITE);
                }
            }
            if w > 240.0 {
                let n = count.min(12);
                let dot_y = b.bottom - 9.0 - 2.5;
                let total = n as f32 * 5.0 + (n - 1) as f32 * 5.0;
                let mut x = (w - total) / 2.0 + 2.5;
                for i in 0..n {
                    let on = i == self.idx % 12;
                    let rr = if on { 2.5 * 1.3 } else { 2.5 };
                    cx.circle(x, dot_y + 0.6, rr + 0.6, (0, 0, 0, 0.15));
                    cx.circle(x, dot_y, rr, if on { WHITE } else { (255, 255, 255, 0.45) });
                    x += 10.0;
                }
            }
            cx.hit(SL_STAGE, r(b.left, b.top, b.right - b.left, b.bottom - b.top));
        }
        cx.settings_with(&fields, &[SL_SRCS]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(SL_PREV) => {
                let to = (self.idx + self.count.max(1) - 1) % self.count.max(1);
                self.go(to);
            }
            Ev::Click(SL_NEXT) => {
                let to = self.idx + 1;
                self.go(to);
            }
            Ev::Click(id) if id == SL_SRCS + BROWSE => pick_pictures(act.tile.to_string(), "srcs", true),
            Ev::Char(SL_SRCS, _) | Ev::Key(SL_SRCS, _) => {
                let cur = opt_str(act.opts, "srcs");
                type_into(act, "srcs", &cur, &ev);
            }
            Ev::Char(SL_SECS, ch) => {
                if ch.is_ascii_digit() {
                    let cur = act.opts.get("seconds").and_then(|v| v.as_f64()).map(|f| format!("{}", f as i64)).unwrap_or_default();
                    if let Ok(n) = format!("{cur}{ch}").parse::<i64>() {
                        act.set_opt("seconds", Value::from(n.min(600)));
                    }
                }
            }
            Ev::Key(SL_SECS, 8) => {
                let cur = act.opts.get("seconds").and_then(|v| v.as_f64()).map(|f| format!("{}", f as i64)).unwrap_or_default();
                let mut s = cur;
                s.pop();
                match s.parse::<i64>() {
                    Ok(n) => act.set_opt("seconds", Value::from(n)),
                    Err(_) => act.set_opt("seconds", Value::Null),
                }
            }
            Ev::Key(SL_SECS, 13) | Ev::Key(SL_SECS, 27) => act.focus(None),
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == SL_SRCS || id == SL_SECS
    }
    fn interval_ms(&self) -> u32 {
        self.fast.max(50)
    }
}

// ———————————————————————————— Registry ————————————————————————————

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "media.now-playing",
            label: "Now playing",
            blurb: "The song or video playing, with controls",
            icon: "🎵",
            category: "media",
            sizes: &["medium", "small", "large"],
            styles: &[("card", "Card"), ("vinyl", "Vinyl"), ("cassette", "Cassette"), ("minimal", "Minimal"), ("big", "Big cover")],
            glass: true,
            make: |_| Box::new(NowPlaying { fast: false }),
        },
        Def {
            id: "media.lyrics",
            label: "Lyrics",
            blurb: "The words of the song, line by line",
            icon: "🎤",
            category: "media",
            sizes: &["medium", "large", "small"],
            styles: &[("focus", "Focus"), ("scroll", "Scrolling")],
            glass: true,
            make: |_| Box::new(LyricsW),
        },
        Def {
            id: "media.visualizer",
            label: "Visualizer",
            blurb: "Bars and waves that move with the sound",
            icon: "📊",
            category: "media",
            sizes: &["medium", "small", "large"],
            styles: &[("bars", "Bars"), ("mirror", "Mirror"), ("wave", "Wave"), ("circle", "Circle")],
            glass: true,
            make: |_| Box::new(Viz { active: false }),
        },
        Def {
            id: "media.volume",
            label: "Volume",
            blurb: "Turn the sound up or down",
            icon: "🔊",
            category: "media",
            sizes: &["small", "medium"],
            styles: &[("slider", "Slider"), ("knob", "Knob"), ("ring", "Ring")],
            glass: true,
            make: |_| Box::new(Volume { edit: false, knob: (0.0, 0.0), track: (0.0, 0.0), segs: 0 }),
        },
        Def {
            id: "media.controls",
            label: "Media controls",
            blurb: "Play, pause and skip",
            icon: "⏯️",
            category: "media",
            sizes: &["small", "medium"],
            styles: &[("pill", "Pill"), ("round", "Round")],
            glass: true,
            make: |_| Box::new(Controls),
        },
        Def {
            id: "media.recent",
            label: "Recently played",
            blurb: "The last songs you listened to",
            icon: "🕘",
            category: "media",
            sizes: &["medium", "large", "small"],
            styles: &[("list", "List"), ("grid", "Covers")],
            glass: true,
            make: |_| Box::new(RecentW),
        },
        Def {
            id: "media.album-art",
            label: "Album art",
            blurb: "The cover of what's playing, framed",
            icon: "💿",
            category: "media",
            sizes: &["small", "medium", "large"],
            styles: &[("framed", "Framed"), ("full", "Full bleed")],
            glass: true,
            make: |_| Box::new(AlbumArt { bg: None }),
        },
        Def {
            id: "media.progress",
            label: "Song progress",
            blurb: "How far into the song you are",
            icon: "⏱️",
            category: "media",
            sizes: &["small", "medium", "large"],
            styles: &[("ring", "Ring"), ("arc", "Arc")],
            glass: true,
            make: |_| Box::new(ProgressW),
        },
        Def {
            id: "media.photo",
            label: "Photo frame",
            blurb: "A picture you love on the desktop",
            icon: "🖼️",
            category: "media",
            sizes: &["small", "medium", "large", "xlarge"],
            styles: &[("polaroid", "Polaroid"), ("borderless", "Borderless"), ("round", "Round")],
            glass: true,
            make: |_| Box::new(Photo),
        },
        Def {
            id: "media.slideshow",
            label: "Slideshow",
            blurb: "Your pictures, one after another",
            icon: "🎞️",
            category: "media",
            sizes: &["medium", "large", "small", "xlarge"],
            styles: &[("fade", "Fade"), ("kenburns", "Slow zoom")],
            glass: true,
            make: |_| Box::new(Slides { idx: 0, prev: None, since: None, count: 0, fast: 1000 }),
        },
    ]
}
