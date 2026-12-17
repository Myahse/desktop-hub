//! Info widgets (native): weather in many looks, weather details, air quality, currency, the
//! top news story, on this day (births), quote, word, fact, country, holiday countdown and the
//! moon. Network: Open-Meteo, Frankfurter, Wikimedia and flagcdn only (free, no key); only what
//! the user typed (a city, currency codes) or a country code is sent. Every answer is cached and
//! fetched on a worker thread; the gallery (`cx.preview`) always shows sample data.

use crate::native_bar::gfx::{rounded, Gfx};
use crate::native_desk::kit::*;
use crate::native_desk::weather::{self, Weather as Wx};
use chrono::{Datelike, Duration as CDur, Local, NaiveDate, Timelike};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

// ————————————————————————————————————————————————————————————————————————————————
// Colours, small drawing helpers
// ————————————————————————————————————————————————————————————————————————————————

const fn hex(v: u32) -> Col {
    (((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8, 1.0)
}

#[derive(Clone, Copy)]
struct Ink {
    main: Col,
    dim: Col,
    rule: Col,
    track: Col,
    light: bool,
}

const GLASS: Ink = Ink { main: WHITE, dim: DIM, rule: (255, 255, 255, 0.14), track: (255, 255, 255, 0.16), light: false };
const LIGHT: Ink = Ink { main: (28, 28, 30, 1.0), dim: (28, 28, 30, 0.6), rule: (0, 0, 0, 0.08), track: (0, 0, 0, 0.08), light: true };
const SKYBLUE: Col = hex(0x6cc4ff);

fn rw(a: &D2D_RECT_F) -> f32 {
    a.right - a.left
}
fn rh(a: &D2D_RECT_F) -> f32 {
    a.bottom - a.top
}

/// The whole card (past the host's 16×14 inset; the host clips it to the rounded card).
fn card(cx: &Cx) -> D2D_RECT_F {
    r(-16.0, -14.0, cx.w + 32.0, cx.h + 28.0)
}
/// Card size (the old web container size).
fn card_wh(cx: &Cx) -> (f32, f32) {
    (cx.w + 32.0, cx.h + 28.0)
}

/// A gradient fill between two points with any number of stops.
fn grad(cx: &Cx, area: D2D_RECT_F, radius: f32, from: (f32, f32), to: (f32, f32), stops: &[(f32, Col)]) {
    let st: Vec<_> = stops.iter().map(|(p, col)| (*p, c(*col))).collect();
    if let Some(b) = cx.gfx.gradient(from, to, &st) {
        unsafe { cx.dc.FillRoundedRectangle(&rounded(area, radius), &b) };
    }
}
/// A diagonal card background (like CSS `linear-gradient(150–160deg, …)`).
fn card_grad(cx: &Cx, stops: &[(f32, Col)]) {
    let a = card(cx);
    let (w, h) = (rw(&a), rh(&a));
    grad(cx, a, 0.0, (a.left + w * 0.3, a.top), (a.right - w * 0.3, a.top + h), stops);
}
fn hbar_grad(cx: &Cx, area: D2D_RECT_F, stops: &[(f32, Col)]) {
    grad(cx, area, rh(&area) / 2.0, (area.left, 0.0), (area.right, 0.0), stops);
}

/// A rectangle of `aspect` (w/h) fitted and centred in `area`.
fn fit_box(area: D2D_RECT_F, aspect: f32) -> D2D_RECT_F {
    let (w, h) = (rw(&area), rh(&area));
    let (bw, bh) = if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) };
    r(area.left + (w - bw) / 2.0, area.top + (h - bh) / 2.0, bw, bh)
}

/// Wrapped text clamped to `area`: whole lines only, ending in "…" when cut. Returns the height used.
fn para_clamp(cx: &mut Cx, s: &str, area: D2D_RECT_F, size: f32, weight: u32, col: Col) -> f32 {
    let (w, maxh) = (rw(&area), rh(&area));
    if w < 4.0 || maxh < size {
        return 0.0;
    }
    let mut t = s.to_string();
    if cx.para_h(&t, size, weight, w) > maxh + 0.5 {
        let words: Vec<&str> = s.split(' ').collect();
        let (mut lo, mut hi) = (0usize, words.len());
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            let cand = format!("{}…", words[..mid].join(" "));
            if cx.para_h(&cand, size, weight, w) <= maxh + 0.5 {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        if lo > 0 {
            t = format!("{}…", words[..lo].join(" ").trim_end_matches([',', '.', ';', ':', ' ']));
        }
    }
    let h = cx.para_h(&t, size, weight, w).min(maxh);
    cx.para(&t, area, size, weight, col);
    h
}

/// Two runs of text on one line (the second dimmer), like `text <span class=dim>…</span>`.
fn two(cx: &mut Cx, a: &str, b: &str, area: D2D_RECT_F, size: f32, wa: u32, wb: u32, ca: Col, cb: Col) {
    let aw = cx.text_w(a, size, wa).min(rw(&area));
    cx.text(a, area, size, wa, Al::Left, ca);
    if area.left + aw + 4.0 < area.right && !b.is_empty() {
        cx.text(b, D2D_RECT_F { left: area.left + aw, ..area }, size, wb, Al::Left, cb);
    }
}

/// The small header row (icon, title, something on the right). Returns where content starts.
fn head(cx: &mut Cx, icon: &str, title: &str, right: &str, ink: Ink) -> f32 {
    let mut x = 0.0;
    if !icon.is_empty() {
        cx.emoji(icon, 7.0, 9.0, 12.0);
        x = 18.0;
    }
    let tw = cx.text_w(title, 12.0, 650).min(cx.w - x);
    cx.text(title, r(x, 0.0, cx.w - x, 18.0), 12.0, 650, Al::Left, alpha(ink.main, 0.85));
    if !right.is_empty() && x + tw + 30.0 < cx.w {
        let left = x + tw + 10.0;
        cx.text(right, r(left, 0.0, cx.w - left, 18.0), 11.5, 500, Al::Right, ink.dim);
    }
    24.0
}

/// A small round "another one" button (↻); inert while editing.
fn round_btn(cx: &mut Cx, id: u32, x: f32, y: f32, ink: Ink) {
    let rad = 11.0;
    let area = r(x - rad, y - rad, rad * 2.0, rad * 2.0);
    let hover = cx.hit(id, area);
    let pressed = cx.is_pressed(id);
    let base = if ink.light { (0, 0, 0, 0.07) } else { (255, 255, 255, 0.16) };
    let col = if hover { alpha(base, 1.8) } else { base };
    cx.circle(x, y, rad * if pressed { 0.9 } else { 1.0 }, col);
    cx.text("↻", r(x - rad, y - rad - 1.0, rad * 2.0, rad * 2.0), 13.0, 700, Al::Center, ink.main);
}

/// A country flag from flagcdn (only the two-letter code is sent); a code chip until loaded
/// (and always in the gallery, which never fetches).
fn flag(cx: &mut Cx, code: &str, area: D2D_RECT_F, radius: f32) {
    let cc = code.to_lowercase();
    if !cx.preview && cc.len() == 2 && cc.chars().all(|ch| ch.is_ascii_lowercase()) {
        if let Some(bmp) = cx.image(&format!("https://flagcdn.com/w80/{cc}.png")) {
            cx.draw_image(&bmp, area, radius);
            return;
        }
    }
    cx.fill(area, radius, (255, 255, 255, 0.2));
    let s = (rh(&area) * 0.5).clamp(7.0, 22.0);
    cx.text(&code.to_uppercase(), area, s, 700, Al::Center, WHITE);
}

// ————————————————————————————————————————————————————————————————————————————————
// Remote data: fetched on a worker thread, cached per key (never in the gallery)
// ————————————————————————————————————————————————————————————————————————————————

type Entry = (Instant, Option<Value>, bool);
static REMOTE: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None);

/// The cached value for `key` (and whether the last try failed); starts `load` on a thread when
/// missing or older than `max_age` (failures retry after 5 minutes). Never blocks.
fn remote<F>(key: &str, max_age: Duration, load: F) -> (Option<Value>, bool)
where
    F: FnOnce() -> Option<Value> + Send + 'static,
{
    let Ok(mut g) = REMOTE.lock() else { return (None, false) };
    let map = g.get_or_insert_with(HashMap::new);
    let (stale, cur, failed) = match map.get(key) {
        Some((at, v, f)) => (at.elapsed() > if *f { max_age.min(Duration::from_secs(300)) } else { max_age }, v.clone(), *f),
        None => (true, None, false),
    };
    if stale {
        map.insert(key.to_string(), (Instant::now() + Duration::from_secs(3600), cur.clone(), failed));
        let k = key.to_string();
        std::thread::spawn(move || {
            let v = load();
            if let Ok(mut g) = REMOTE.lock() {
                let m = g.get_or_insert_with(HashMap::new);
                let old = m.get(&k).and_then(|e| e.1.clone());
                let bad = v.is_none();
                m.insert(k, (Instant::now(), v.or(old), bad));
            }
            crate::native_desk::wake();
        });
    }
    (cur, failed)
}

fn http_json(url: &str, query: &[(&str, &str)]) -> Option<Value> {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).user_agent("WidgetDesktop/1.0").build().ok()?;
    let resp = client.get(url).query(query).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    serde_json::from_str(&resp.text().ok()?).ok()
}

fn geocode(city: &str) -> Option<(String, f64, f64)> {
    let geo = http_json("https://geocoding-api.open-meteo.com/v1/search", &[("count", "1"), ("name", city)])?;
    let g = geo.get("results")?.get(0)?;
    Some((g.get("name").and_then(|v| v.as_str()).unwrap_or(city).to_string(), g.get("latitude")?.as_f64()?, g.get("longitude")?.as_f64()?))
}

// ————————————————————————————————————————————————————————————————————————————————
// Settings fields (typing into options)
// ————————————————————————————————————————————————————————————————————————————————

/// Typing into option fields: (hit id, option key, max length).
fn type_opts(ev: &Ev, act: &mut Act, fields: &[(u32, &str, usize)]) {
    let (id, ch) = match ev {
        Ev::Char(id, ch) => (*id, Some(*ch)),
        Ev::Key(id, 8) => (*id, None),
        Ev::Key(_, 13) | Ev::Key(_, 27) => {
            act.focus(None);
            return;
        }
        _ => return,
    };
    let Some((_, key, max)) = fields.iter().find(|f| f.0 == id) else { return };
    let mut s = act.opts.get(*key).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match ch {
        Some(ch) if !ch.is_control() && s.chars().count() < *max => s.push(ch),
        Some(_) => return,
        None => {
            s.pop();
        }
    }
    act.set_opt(key, Value::String(s));
}

const CITY: u32 = SETTINGS_IDS;
const CITY_FIELDS: [(u32, &str, usize); 1] = [(CITY, "city", 60)];

// ————————————————————————————————————————————————————————————————————————————————
// Weather drawing
// ————————————————————————————————————————————————————————————————————————————————

/// 0 clear, 1 partly, 2 cloudy, 3 fog, 4 rain, 5 snow, 6 storm
fn sky_of(code: i32) -> u8 {
    match code {
        0 => 0,
        1..=2 => 1,
        3 => 2,
        4..=48 => 3,
        49..=67 => 4,
        68..=77 => 5,
        78..=82 => 4,
        83..=86 => 5,
        _ => 6,
    }
}

/// The drawn weather icon (sun, moon, cloud, rain, snow, storm), as SVG in a 64×64 box.
fn sky_svg(code: i32, is_day: bool) -> String {
    let sky = sky_of(code);
    let sunny = sky <= 1;
    let wet = matches!(sky, 4..=6);
    let dark = matches!(sky, 4 | 6);
    let mut s = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><radialGradient id="s" cx="40%" cy="35%" r="70%"><stop offset="0" stop-color="#fff3a6"/><stop offset="0.55" stop-color="#ffd23f"/><stop offset="1" stop-color="#ffa91a"/></radialGradient>"##,
    );
    s += &format!(
        r##"<linearGradient id="c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"##,
        if dark { "#dfe5ee" } else { "#ffffff" },
        if dark { "#9aa7b9" } else { "#d6deea" }
    );
    if sunny && is_day {
        let t = if sky == 0 { "translate(32 32)" } else { "translate(23 23) scale(0.78)" };
        s += &format!(r#"<g transform="{t}">"#);
        for i in 0..8 {
            s += &format!(r##"<line x1="0" y1="-19" x2="0" y2="-24" stroke="#ffc531" stroke-width="3.2" stroke-linecap="round" transform="rotate({})"/>"##, i * 45);
        }
        s += r#"<circle r="14" fill="url(#s)"/></g>"#;
    }
    if sunny && !is_day {
        let d = if sky == 0 { "M38 12a20 20 0 1 0 16 30a16 16 0 1 1-16-30z" } else { "M28 8a15 15 0 1 0 12 22a12 12 0 1 1-12-22z" };
        s += &format!(r##"<path d="{d}" fill="#f6f1cf" stroke="#a0965a" stroke-opacity="0.35" stroke-width="0.8"/>"##);
    }
    if sky != 0 {
        let t = if sky == 1 {
            r#" transform="translate(9 7) scale(0.82)""#
        } else if wet {
            r#" transform="translate(0 -6)""#
        } else if sky == 3 {
            r#" transform="translate(0 -5)""#
        } else {
            ""
        };
        s += &format!(r##"<path d="M18 46h30a10 10 0 0 0 1-19.9a14 14 0 0 0-26.5-3.6A10 10 0 0 0 18 46z" fill="url(#c)" stroke="#6e82a0" stroke-opacity="0.28" stroke-width="0.8"{t}/>"##);
    }
    match sky {
        4 => s += r##"<g stroke="#4aa3ff" stroke-width="3" stroke-linecap="round"><line x1="24" y1="46" x2="21" y2="55"/><line x1="34" y1="46" x2="31" y2="55"/><line x1="44" y1="46" x2="41" y2="55"/></g>"##,
        5 => s += r##"<g fill="#e8f3ff" stroke="#6e8cb4" stroke-opacity="0.5" stroke-width="0.6"><circle cx="23" cy="49" r="2.6"/><circle cx="33" cy="54" r="2.6"/><circle cx="43" cy="49" r="2.6"/></g>"##,
        6 => s += r##"<path d="M35 38l-9 12h7l-4 11l12-15h-7l4-8z" fill="#ffd23f" stroke="#e8a200" stroke-width="0.8" stroke-linejoin="round"/>"##,
        3 => s += r##"<g stroke="#dce4f0" stroke-opacity="0.95" stroke-width="3" stroke-linecap="round"><line x1="14" y1="49" x2="50" y2="49"/><line x1="20" y1="56" x2="56" y2="56"/></g>"##,
        _ => {}
    }
    s += "</svg>";
    s
}

fn sky_icon(cx: &mut Cx, code: i32, is_day: bool, area: D2D_RECT_F) {
    cx.svg(&sky_svg(code, is_day), area);
}

/// The city's current hour (the hourly forecast starts at the city's current hour).
fn city_hm(w: &Wx, cx: &Cx) -> (u32, u32) {
    let h = if w.sample { if w.is_day { 10 } else { 22 } } else { w.hourly.first().and_then(|h| h.time.get(0..2)).and_then(|s| s.parse().ok()).unwrap_or(cx.now.hour()) };
    (h, cx.now.minute())
}

fn day_part(h: u32) -> &'static str {
    match h {
        5..=11 => "Morning",
        12..=16 => "Afternoon",
        17..=20 => "Evening",
        _ => "Night",
    }
}

fn to_min(hhmm: &str) -> i32 {
    let mut it = hhmm.split(':').map(|p| p.trim().parse::<i32>().unwrap_or(0));
    it.next().unwrap_or(0) * 60 + it.next().unwrap_or(0)
}

/// The weather for the widget's city, and the place text (or a hint).
fn city_weather(cx: &Cx) -> (Wx, String) {
    let city = cx.opt("city");
    let w = weather::get_or_sample(&city, cx.preview);
    let place = if cx.preview || !w.sample {
        w.place.clone()
    } else if city.trim().is_empty() {
        "Set a city".to_string()
    } else {
        "Loading…".to_string()
    };
    (w, place)
}

fn city_settings(cx: &mut Cx) {
    let v = cx.opt("city");
    cx.settings(&[(CITY, "City", v, "e.g. Jakarta")]);
}

/// The sky colours for the "Sky" card, by sky and day/night.
fn sky_tone(w: &Wx) -> (Col, Col) {
    let sky = sky_of(w.code);
    if !w.is_day {
        (hex(0x08142e), hex(0x243766))
    } else if matches!(sky, 4 | 6) {
        (hex(0x354357), hex(0x5c6c80))
    } else if matches!(sky, 2 | 3) {
        (hex(0x5a6f87), hex(0x8b9db1))
    } else if sky == 5 {
        (hex(0x7890ab), hex(0xb2c2d5))
    } else {
        (hex(0x2b7fe9), hex(0x5fb0f6))
    }
}

/// Hours along a strip: "Now", icon, temperature.
fn hour_strip(cx: &mut Cx, w: &Wx, area: D2D_RECT_F, ink: Ink) {
    let n = ((rw(&area) / 30.0).floor() as usize).min(12).min(w.hourly.len());
    if n == 0 || rh(&area) < 30.0 {
        return;
    }
    let cw = rw(&area) / n as f32;
    let is = (rh(&area) - 32.0).min(cw - 4.0).clamp(12.0, 26.0);
    let mid = area.top + (rh(&area) - (14.0 + is + 16.0)) / 2.0;
    for (i, h) in w.hourly.iter().take(n).enumerate() {
        let x = area.left + i as f32 * cw;
        let hour: u32 = h.time.get(0..2).and_then(|s| s.parse().ok()).unwrap_or(12);
        let t = if i == 0 { "Now".to_string() } else { h.time.get(0..2).unwrap_or("").to_string() };
        cx.text(&t, r(x, mid, cw, 14.0), 10.5, 600, Al::Center, ink.dim);
        sky_icon(cx, h.code, (6..19).contains(&hour), r(x + (cw - is) / 2.0, mid + 14.0, is, is));
        cx.text(&format!("{}°", h.temp), r(x, mid + 14.0 + is, cw, 16.0), 12.0, 600, Al::Center, ink.main);
    }
}

/// Days along a strip: day, icon, high and low.
fn day_strip(cx: &mut Cx, w: &Wx, area: D2D_RECT_F, ink: Ink) {
    let n = ((rw(&area) / 40.0).floor() as usize).min(w.daily.len());
    if n == 0 || rh(&area) < 30.0 {
        return;
    }
    let cw = rw(&area) / n as f32;
    let is = (rh(&area) - 32.0).min(cw - 6.0).clamp(12.0, 26.0);
    let mid = area.top + (rh(&area) - (14.0 + is + 16.0)) / 2.0;
    for (i, d) in w.daily.iter().take(n).enumerate() {
        let x = area.left + i as f32 * cw;
        let t = if i == 0 { "Today" } else { d.day.as_str() };
        cx.text(t, r(x, mid, cw, 14.0), 10.5, 600, Al::Center, ink.dim);
        sky_icon(cx, d.code, true, r(x + (cw - is) / 2.0, mid + 14.0, is, is));
        let hi = format!("{}° ", d.max);
        let lo = format!("{}°", d.min);
        let tw = cx.text_w(&hi, 11.5, 600) + cx.text_w(&lo, 11.5, 500);
        let lx = x + ((cw - tw) / 2.0).max(0.0);
        two(cx, &hi, &lo, r(lx, mid + 14.0 + is, cw - (lx - x), 16.0), 11.5, 600, 500, ink.main, ink.dim);
    }
}

/// The week as rows with a temperature range bar.
fn day_rows(cx: &mut Cx, w: &Wx, area: D2D_RECT_F, ink: Ink) {
    let n = ((rh(&area) / 16.0).floor() as usize).min(w.daily.len());
    if n == 0 {
        return;
    }
    let row = (rh(&area) / n as f32).min(26.0);
    let lo = w.daily.iter().map(|d| d.min).min().unwrap_or(0);
    let hi = w.daily.iter().map(|d| d.max).max().unwrap_or(1);
    let span = (hi - lo).max(1) as f32;
    let fs = (row * 0.6).clamp(10.5, 12.5);
    for (i, d) in w.daily.iter().take(n).enumerate() {
        let y = area.top + i as f32 * row;
        let mut x = area.left;
        let t = if i == 0 { "Today" } else { d.day.as_str() };
        cx.text(t, r(x, y, 44.0, row), fs, 600, Al::Left, if ink.light { ink.dim } else { ink.main });
        x += 44.0;
        let is = (row - 2.0).min(20.0);
        sky_icon(cx, d.code, true, r(x, y + (row - is) / 2.0, is, is));
        x += 22.0;
        if d.rain >= 20 {
            cx.text(&format!("{}%", d.rain), r(x, y, 30.0, row), 10.5, 600, Al::Left, SKYBLUE);
        }
        x += 30.0;
        cx.text(&format!("{}°", d.min), r(x, y, 28.0, row), fs, 500, Al::Right, ink.dim);
        x += 34.0;
        let bar_r = area.right - 34.0;
        if bar_r - x > 20.0 {
            let bw = bar_r - x;
            let by = y + row / 2.0 - 2.0;
            cx.fill(r(x, by, bw, 4.0), 2.0, ink.track);
            let a = x + bw * (d.min - lo) as f32 / span;
            let b = x + bw * (d.max - lo) as f32 / span;
            hbar_grad(cx, r(a, by, (b - a).max(4.0), 4.0), &[(0.0, SKYBLUE), (0.5, hex(0xffd23f)), (1.0, hex(0xff8a3d))]);
            if i == 0 {
                let p = x + bw * ((w.temp - lo) as f32 / span).clamp(0.0, 1.0);
                cx.circle(p, by + 2.0, 3.5, if ink.light { (28, 28, 30, 1.0) } else { WHITE });
            }
        }
        cx.text(&format!("{}°", d.max), r(area.right - 30.0, y, 30.0, row), fs, 600, Al::Right, ink.main);
    }
}

/// The location arrow before the place name.
fn pin(cx: &mut Cx, x: f32, y: f32, col: Col) {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 11L21 3L13 21L11 13Z" fill="rgb({},{},{})" fill-opacity="{}"/></svg>"#,
        col.0, col.1, col.2, col.3 * 0.85
    );
    cx.svg(&svg, r(x, y, 9.0, 9.0));
}

/// "Now": place, big temperature, one line of words; the sky icon on the right.
/// Returns the height it needs (for stacked layouts).
fn now_block(cx: &mut Cx, w: &Wx, place: &str, area: D2D_RECT_F, st: &str, ink: Ink, show_icon: bool, compact: bool, tall: bool) -> f32 {
    let (cw, ch) = card_wh(cx);
    let apple = st == "apple";
    let is = if tall { (ch * 0.2).clamp(34.0, 70.0) } else { (ch * 0.36).clamp(34.0, 64.0) }.min(rh(&area));
    let icon = show_icon && rw(&area) > is + 60.0;
    let tr = if icon { area.right - is - 6.0 } else { area.right };
    if icon {
        sky_icon(cx, w.code, w.is_day, r(area.right - is, area.top, is, is));
    }
    // place
    let (ps, pw, pc) = if apple { (13.0, 700, (28, 28, 30, 0.6)) } else { (12.5, 650, ink.main) };
    let mut px = area.left;
    if !apple {
        pin(cx, px, area.top + 4.0, ink.main);
        px += 13.0;
    }
    cx.text(place, r(px, area.top, tr - px, 17.0), ps, pw, Al::Left, pc);
    // temperature
    let mut ts = if compact {
        (ch * 0.28).clamp(26.0, 40.0)
    } else if tall {
        (ch * 0.19).clamp(30.0, 60.0)
    } else {
        (ch * 0.34).min(cw * 0.2).clamp(30.0, 56.0)
    };
    ts = ts.min(rh(&area) - 38.0).max(18.0);
    let tw = if apple { 500 } else if st == "gradient" { 250 } else { 300 };
    cx.text(&format!("{}°", w.temp), r(area.left - 1.0, area.top + 17.0, tr - area.left, ts * 1.12), ts, tw, Al::Left, ink.main);
    // the line of words
    let (_, words) = weather::look(w.code, w.is_day);
    let need = 17.0 + ts * 1.12 + 2.0 + 16.0;
    let ly = if tall { area.top + need - 16.0 } else { area.bottom - 16.0 };
    let line = r(area.left, ly, tr - area.left, 16.0);
    if apple {
        let (h, _) = city_hm(w, cx);
        two(cx, &format!("{} {}°, ", day_part(h), w.temp), words, line, 12.0, 700, 500, ink.main, (28, 28, 30, 0.78));
    } else {
        let hl = w.daily.first().map(|d| format!(" · H:{}° L:{}°", d.max, d.min)).unwrap_or_default();
        two(cx, words, &hl, line, 12.0, 550, 500, ink.main, ink.dim);
    }
    need
}

struct WeatherCard;

impl Widget for WeatherCard {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, place) = city_weather(cx);
        let st = match cx.style {
            "default" | "" => "current",
            s => s,
        }
        .to_string();
        let (cw, ch) = card_wh(cx);
        let (tall, wide) = (ch >= 170.0, cw >= 380.0);
        let (bw, bh) = (cx.w, cx.h);
        if st == "minimal" {
            let (_, words) = weather::look(w.code, w.is_day);
            let ts = (ch * 0.48).min(cw * 0.26).clamp(34.0, 120.0).min(bh);
            let temp = format!("{}°", w.temp);
            let tw = cx.text_w(&temp, ts, 300).min(bw * 0.6);
            cx.text(&temp, r(-2.0, (bh - ts * 1.15) / 2.0, tw + 4.0, ts * 1.15), ts, 300, Al::Left, WHITE);
            let x = tw + 10.0;
            let fs = (ch * 0.11).clamp(12.0, 20.0);
            let sub = format!("in {}{}", place, w.daily.first().map(|d| format!(" · {}°/{}°", d.max, d.min)).unwrap_or_default());
            let top = bh / 2.0 - fs * 1.3;
            cx.text(&words.to_lowercase(), r(x, top, bw - x, fs * 1.35), fs, 600, Al::Left, WHITE);
            cx.text(&sub, r(x, top + fs * 1.35, bw - x, fs * 1.3), (fs * 0.8).max(11.0), 500, Al::Left, DIM);
            city_settings(cx);
            return;
        }
        let ink = match st.as_str() {
            "apple" => {
                let a = card(cx);
                cx.fill_v(a, 0.0, hex(0xffffff), hex(0xf3f6fb));
                LIGHT
            }
            "gradient" => {
                let (t, b) = sky_tone(&w);
                let a = card(cx);
                cx.fill_v(a, 0.0, t, b);
                GLASS
            }
            _ => GLASS,
        };
        let rule = |cx: &mut Cx, y: f32| cx.fill(r(0.0, y, bw, 1.0), 0.0, ink.rule);
        match st.as_str() {
            "current" => {
                let stats_w = if bw >= 230.0 { 108.0 } else { 0.0 };
                let main_h = if tall { (bh * 0.55).min(100.0).max(70.0) } else { bh };
                let used = now_block(cx, &w, &place, r(0.0, 0.0, bw - stats_w - if stats_w > 0.0 { 12.0 } else { 0.0 }, main_h), &st, ink, true, false, tall);
                let main_h = if tall { used.min(main_h) } else { main_h };
                if stats_w > 0.0 {
                    let x = bw - stats_w;
                    cx.fill(r(x, 4.0, 1.0, main_h - 8.0), 0.0, (255, 255, 255, 0.16));
                    let rows = [("Feels", format!("{}°", w.feels)), ("Wind", format!("{} km/h", w.wind)), ("Humidity", format!("{}%", w.humidity))];
                    let y0 = (main_h - 3.0 * 18.0) / 2.0;
                    for (i, (k, v)) in rows.iter().enumerate() {
                        let y = y0 + i as f32 * 18.0;
                        cx.text(k, r(x + 12.0, y, stats_w - 12.0, 18.0), 12.0, 500, Al::Left, DIM);
                        cx.text(v, r(x + 12.0, y, stats_w - 12.0, 18.0), 12.0, 600, Al::Right, WHITE);
                    }
                }
                if tall {
                    let y = main_h + 8.0;
                    rule(cx, y);
                    let sh = (bh - y - 8.0).min(62.0);
                    hour_strip(cx, &w, r(0.0, y + 8.0, bw, sh), ink);
                    let y2 = y + 8.0 + sh + 8.0;
                    if bh - y2 >= 90.0 {
                        rule(cx, y2);
                        day_rows(cx, &w, r(0.0, y2 + 8.0, bw, bh - y2 - 8.0), ink);
                    }
                }
            }
            "hourly" | "apple" | "gradient" | "daily" => {
                let side_needs_wide = st == "apple" || st == "gradient";
                if !tall {
                    let has_side = !side_needs_wide || wide;
                    let now_w = if !has_side {
                        bw
                    } else if side_needs_wide {
                        (bw * 0.4).clamp(140.0, 230.0)
                    } else if wide {
                        (bw * 0.34).clamp(92.0, 190.0)
                    } else {
                        bw * 0.4
                    };
                    let compact = !side_needs_wide && !wide;
                    now_block(cx, &w, &place, r(0.0, 0.0, now_w, bh), &st, ink, wide || !has_side, compact, false);
                    if has_side && bw - now_w - 12.0 >= 30.0 {
                        let sh = bh.min(64.0);
                        let side = r(now_w + 12.0, (bh - sh) / 2.0, bw - now_w - 12.0, sh);
                        if st == "daily" {
                            day_strip(cx, &w, side, ink);
                        } else {
                            hour_strip(cx, &w, side, ink);
                        }
                    }
                } else {
                    let used = now_block(cx, &w, &place, r(0.0, 0.0, bw, bh.min(110.0)), &st, ink, true, false, true);
                    let y = used + 8.0;
                    rule(cx, y);
                    if st == "daily" {
                        day_rows(cx, &w, r(0.0, y + 8.0, bw, bh - y - 8.0), ink);
                    } else {
                        let sh = (bh - y - 8.0).min(62.0);
                        hour_strip(cx, &w, r(0.0, y + 8.0, bw, sh), ink);
                        let y2 = y + 8.0 + sh + 8.0;
                        if st != "hourly" && bh - y2 >= 90.0 {
                            rule(cx, y2);
                            day_rows(cx, &w, r(0.0, y2 + 8.0, bw, bh - y2 - 8.0), ink);
                        }
                    }
                }
            }
            _ => {
                now_block(cx, &w, &place, r(0.0, 0.0, bw, bh), &st, ink, true, false, tall);
            }
        }
        city_settings(cx);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        type_opts(&ev, act, &CITY_FIELDS);
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
    fn wants_text(&self, id: u32) -> bool {
        id == CITY
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// Weather detail: rain, wind, humidity, UV, sun, feels-like
// ————————————————————————————————————————————————————————————————————————————————

fn beaufort(kmh: i32) -> (usize, &'static str) {
    let steps = [1, 6, 12, 20, 29, 39, 50, 62, 75, 89, 103, 118];
    let names = ["Calm", "Light air", "Light breeze", "Gentle breeze", "Moderate breeze", "Fresh breeze", "Strong breeze", "Near gale", "Gale", "Strong gale", "Storm", "Violent storm", "Hurricane"];
    let b = steps.iter().position(|s| kmh < *s).unwrap_or(12);
    (b, names[b])
}

fn dew_point(t: i32, rh_: i32) -> i32 {
    let (a, b) = (17.62f64, 243.12f64);
    let g = ((rh_.max(1) as f64) / 100.0).ln() + (a * t as f64) / (b + t as f64);
    ((b * g) / (a - g)).round() as i32
}

fn uv_level(uv: i32) -> (&'static str, &'static str, Col) {
    match uv {
        i32::MIN..=2 => ("Low", "No protection needed.", hex(0x4ade80)),
        3..=5 => ("Moderate", "Sunglasses and SPF around midday.", hex(0xfacc15)),
        6..=7 => ("High", "Seek shade 11:00–16:00, use SPF 30+.", hex(0xfb923c)),
        8..=10 => ("Very high", "Avoid the midday sun; cover up.", hex(0xf87171)),
        _ => ("Extreme", "Stay indoors around midday.", hex(0xc084fc)),
    }
}

const UV_STOPS: [(f32, Col); 5] = [(0.0, hex(0x4ade80)), (0.3, hex(0xfacc15)), (0.55, hex(0xfb923c)), (0.78, hex(0xf87171)), (1.0, hex(0xc084fc))];
const AQI_STOPS: [(f32, Col); 6] = [(0.0, hex(0x4ade80)), (0.25, hex(0xfacc15)), (0.45, hex(0xfb923c)), (0.62, hex(0xf87171)), (0.82, hex(0xc084fc)), (1.0, hex(0xe11d48))];

/// A colour scale with a white marker at `v` (0–1).
fn scale(cx: &mut Cx, area: D2D_RECT_F, v: f32, stops: &[(f32, Col)]) {
    hbar_grad(cx, area, stops);
    let x = area.left + rw(&area) * v.clamp(0.0, 1.0);
    let y = (area.top + area.bottom) / 2.0;
    cx.circle(x, y, 5.5, (0, 0, 0, 0.35));
    cx.circle(x, y, 4.5, WHITE);
}

/// Big number size of the detail cards.
fn big_size(cx: &Cx) -> f32 {
    let (cw, ch) = card_wh(cx);
    (ch * 0.30).min(cw * 0.16).clamp(26.0, 54.0)
}

/// The text column: a big value, then sub lines. Returns the bottom.
fn detail_text(cx: &mut Cx, area: D2D_RECT_F, big: &str, small: &str, subs: &[(String, bool)]) {
    let bs = big_size(cx).min(rh(&area) * 0.55);
    let bw = cx.text_w(big, bs, 650).min(rw(&area));
    cx.text(big, r(area.left, area.top, rw(&area), bs * 1.15), bs, 650, Al::Left, WHITE);
    if !small.is_empty() && area.left + bw + 10.0 < area.right {
        cx.text(small, r(area.left + bw + 2.0, area.top + bs * 0.45, rw(&area) - bw - 2.0, bs * 0.6), (bs * 0.42).max(11.0), 600, Al::Left, WHITE);
    }
    let mut y = area.top + bs * 1.15 + 2.0;
    for (s, dim) in subs {
        if y + 16.0 > area.bottom + 1.0 {
            break;
        }
        cx.text(s, r(area.left, y, rw(&area), 16.0), 12.0, 500, Al::Left, if *dim { DIM } else { WHITE });
        y += 16.0;
    }
}

/// Splits the body into the text column and the picture on the right (None if too narrow).
fn detail_split(cx: &Cx, top: f32) -> (D2D_RECT_F, Option<D2D_RECT_F>) {
    let (w, h) = (cx.w, cx.h);
    let text_w = (w * 0.48).max(86.0);
    let vis_w = w - text_w - 10.0;
    if vis_w >= 44.0 {
        (r(0.0, top, text_w, h - top), Some(r(text_w + 10.0, top, vis_w, h - top)))
    } else {
        (r(0.0, top, w, h - top), None)
    }
}

/// A raindrop outline in a 48×64 box, as points.
fn drop_points() -> Vec<(f32, f32)> {
    let cubic = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32| {
        let u = 1.0 - t;
        (
            u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0,
            u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1,
        )
    };
    let mut pts = Vec::new();
    for i in 0..=16 {
        pts.push(cubic((24.0, 4.0), (24.0, 4.0), (6.0, 26.0), (6.0, 40.0), i as f32 / 16.0));
    }
    for i in 1..24 {
        let a = std::f32::consts::PI * i as f32 / 24.0;
        pts.push((24.0 - 18.0 * a.cos(), 40.0 + 18.0 * a.sin()));
    }
    for i in 0..16 {
        pts.push(cubic((42.0, 40.0), (42.0, 26.0), (24.0, 4.0), (24.0, 4.0), i as f32 / 16.0));
    }
    pts
}

/// The part of a convex polygon below `y`.
fn clip_below(pts: &[(f32, f32)], y: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (ain, bin) = (a.1 >= y, b.1 >= y);
        if ain {
            out.push(a);
        }
        if ain != bin {
            let t = (y - a.1) / (b.1 - a.1);
            out.push((a.0 + (b.0 - a.0) * t, y));
        }
    }
    out
}

struct WeatherDetail;

impl Widget for WeatherDetail {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, place) = city_weather(cx);
        let st = match cx.style {
            "default" | "" => "rain",
            s => s,
        }
        .to_string();
        let today = w.daily.first().cloned();
        let tall = card_wh(cx).1 >= 170.0;
        match st.as_str() {
            "rain" => {
                let top = head(cx, "☔", "Rain chance", &place, GLASS);
                let hours: Vec<_> = w.hourly.iter().take(24).cloned().collect();
                let now_rain = hours.first().map(|h| h.rain).unwrap_or(0);
                let peak = hours.iter().max_by_key(|h| h.rain);
                let msg = match peak {
                    Some(p) if p.rain >= 40 => format!("Rain likely around {}", p.time),
                    _ => "Mostly dry ahead".to_string(),
                };
                let mut subs = vec![(msg, false)];
                if tall {
                    subs.push((format!("Today max {}%", today.as_ref().map(|d| d.rain).unwrap_or(0)), true));
                }
                let (ta, vis) = detail_split(cx, top);
                detail_text(cx, ta, &format!("{now_rain}%"), "", &subs);
                if let Some(v) = vis {
                    let n = hours.len().max(1);
                    let colw = rw(&v) / n as f32;
                    let bh = rh(&v) - 13.0;
                    for (i, h) in hours.iter().enumerate() {
                        let x = v.left + i as f32 * colw;
                        let bw = (colw - 1.5).max(1.5);
                        cx.fill(r(x, v.top, bw, bh), bw / 2.0, (255, 255, 255, 0.08));
                        let fh = bh * (h.rain.max(4) as f32 / 100.0);
                        cx.fill(r(x, v.top + bh - fh, bw, fh), bw / 2.0, (74, 163, 255, 0.45 + h.rain as f32 / 180.0));
                        if i % 3 == 0 && colw * 3.0 >= 14.0 {
                            cx.text(h.time.get(0..2).unwrap_or(""), r(x - 4.0, v.bottom - 12.0, colw * 3.0, 12.0), 9.5, 500, Al::Left, DIM);
                        }
                    }
                }
            }
            "wind" => {
                let top = head(cx, "🌬️", "Wind", &place, GLASS);
                let (force, name) = beaufort(w.wind);
                let (ta, vis) = detail_split(cx, top);
                detail_text(cx, ta, &w.wind.to_string(), " km/h", &[(name.to_string(), false), (format!("Beaufort force {force}"), true)]);
                if let Some(v) = vis {
                    let b = fit_box(r(v.left, v.top, rw(&v), rh(&v) - 2.0), 100.0 / 60.0);
                    let val = (w.wind as f32 / 60.0).clamp(0.0, 1.0);
                    let a = std::f32::consts::PI * (1.0 - val);
                    let (ex, ey) = (50.0 + a.cos() * 40.0, 52.0 - a.sin() * 40.0);
                    let (nx, ny) = (50.0 + a.cos() * 32.0, 52.0 - a.sin() * 32.0);
                    let fill = if val > 0.01 {
                        format!(r##"<path d="M10 52A40 40 0 0 1 {ex:.2} {ey:.2}" fill="none" stroke="#6cc4ff" stroke-width="7" stroke-linecap="round"/>"##)
                    } else {
                        String::new()
                    };
                    let svg = format!(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 60"><path d="M10 52A40 40 0 0 1 90 52" fill="none" stroke="#ffffff" stroke-opacity="0.16" stroke-width="7" stroke-linecap="round"/>{fill}<line x1="50" y1="52" x2="{nx:.2}" y2="{ny:.2}" stroke="#ffffff" stroke-width="2.5" stroke-linecap="round"/><circle cx="50" cy="52" r="3.5" fill="#ffffff"/></svg>"##
                    );
                    cx.svg(&svg, b);
                    let k = rw(&b) / 100.0;
                    cx.text("0", r(b.left + 4.0 * k, b.bottom - 2.0, 20.0, 12.0), 9.0, 500, Al::Left, DIM);
                    cx.text("60", r(b.right - 30.0, b.bottom - 2.0, 30.0 - 4.0 * k, 12.0), 9.0, 500, Al::Right, DIM);
                }
            }
            "humidity" => {
                let top = head(cx, "💧", "Humidity", &place, GLASS);
                let level = match w.humidity {
                    i32::MIN..=29 => "Dry",
                    30..=59 => "Comfortable",
                    60..=79 => "Humid",
                    _ => "Very humid",
                };
                let (ta, vis) = detail_split(cx, top);
                detail_text(cx, ta, &format!("{}%", w.humidity), "", &[(level.to_string(), false), (format!("Dew point {}°", dew_point(w.temp, w.humidity)), true)]);
                if let Some(v) = vis {
                    let b = fit_box(v, 48.0 / 64.0);
                    let k = rw(&b) / 48.0;
                    let map = |p: &(f32, f32)| (b.left + p.0 * k, b.top + p.1 * k);
                    let shell = drop_points();
                    let fill_y = 8.0 + (1.0 - w.humidity as f32 / 100.0) * 50.0;
                    let s: Vec<_> = shell.iter().map(map).collect();
                    cx.polygon(&s, (255, 255, 255, 0.1));
                    let water: Vec<_> = clip_below(&shell, fill_y).iter().map(map).collect();
                    if water.len() >= 3 {
                        cx.polygon(&water, (74, 163, 255, 0.85));
                    }
                    let mut outline = s.clone();
                    outline.push(s[0]);
                    cx.polyline(&outline, (255, 255, 255, 0.5), 1.4, None);
                }
            }
            "uv" => {
                let top = head(cx, "🕶️", "UV index", &place, GLASS);
                let uv = today.as_ref().map(|d| d.uv).unwrap_or(0);
                let (name, tip, col) = uv_level(uv);
                let bs = big_size(cx).min((cx.h - top - 34.0).max(20.0));
                let num = uv.to_string();
                let nw = cx.text_w(&num, bs, 650);
                cx.text(&num, r(0.0, top, nw + 4.0, bs * 1.15), bs, 650, Al::Left, WHITE);
                cx.text(name, r(nw + 10.0, top, cx.w * 0.5, bs * 1.15), 14.0, 700, Al::Left, col);
                if card_wh(cx).0 >= 380.0 {
                    let wx = cx.w * 0.55;
                    let ww = cx.w - wx;
                    let n = w.daily.len().min(7).max(1);
                    let cw_ = ww / n as f32;
                    let bh = bs * 1.15 - 12.0;
                    for (i, d) in w.daily.iter().take(7).enumerate() {
                        let x = wx + i as f32 * cw_ + cw_ * 0.25;
                        let fh = bh * (d.uv as f32 / 11.0).clamp(0.08, 1.0);
                        cx.fill(r(x, top + bh - fh, cw_ * 0.5, fh), 2.0, uv_level(d.uv).2);
                        cx.text(d.day.get(0..1).unwrap_or(""), r(x - cw_ * 0.25, top + bh + 1.0, cw_, 11.0), 9.0, 600, Al::Center, DIM);
                    }
                }
                let y = top + bs * 1.15 + 6.0;
                scale(cx, r(2.0, y, cx.w - 4.0, 6.0), uv as f32 / 11.0, &UV_STOPS);
                para_clamp(cx, tip, r(0.0, y + 12.0, cx.w, cx.h - y - 12.0), 12.0, 500, WHITE);
            }
            "sun" => {
                let rise = today.as_ref().map(|d| d.sunrise.clone()).unwrap_or_else(|| "07:00".into());
                let set = today.as_ref().map(|d| d.sunset.clone()).unwrap_or_else(|| "17:00".into());
                let (h, m) = city_hm(&w, cx);
                let cur = (h * 60 + m) as i32;
                let (rm, sm) = (to_min(&rise), to_min(&set));
                let up = cur >= rm && cur <= sm;
                let t = ((cur - rm) as f32 / (sm - rm).max(1) as f32).clamp(0.0, 1.0);
                let len = (sm - rm).max(0);
                let top = head(cx, if up { "🌇" } else { "🌅" }, if up { "Sunset" } else { "Sunrise" }, &place, GLASS);
                let (ta, vis) = detail_split(cx, top);
                let other = if up { format!("Sunrise {rise}") } else { format!("Sunset {set}") };
                detail_text(cx, ta, if up { &set } else { &rise }, "", &[(other, false), (format!("Daylight {}h {:02}m", len / 60, len % 60), true)]);
                if let Some(v) = vis {
                    let b = fit_box(v, 100.0 / 58.0);
                    let ang = std::f32::consts::PI * (1.0 - t);
                    let (sx, sy) = (50.0 + ang.cos() * 42.0, 48.0 - ang.sin() * 36.0);
                    let done = if up && t > 0.01 { format!(r##"<path d="M8 48A42 36 0 0 1 {sx:.2} {sy:.2}" fill="none" stroke="#ffd23f" stroke-width="2.5" stroke-linecap="round"/>"##) } else { String::new() };
                    let sun = if up {
                        format!(r##"<circle cx="{sx:.2}" cy="{sy:.2}" r="5.5" fill="#ffd23f"/>"##)
                    } else {
                        format!(r##"<circle cx="{}" cy="48" r="4" fill="#ffd23f" fill-opacity="0.5"/>"##, if cur < rm { 8 } else { 92 })
                    };
                    let svg = format!(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 58"><path d="M8 48A42 36 0 0 1 92 48" fill="none" stroke="#ffffff" stroke-opacity="0.3" stroke-width="1.5" stroke-dasharray="3 3"/>{done}<line x1="2" y1="48" x2="98" y2="48" stroke="#ffffff" stroke-opacity="0.25" stroke-width="1"/>{sun}</svg>"##
                    );
                    cx.svg(&svg, b);
                }
            }
            _ => {
                let top = head(cx, "🌡️", "Feels like", &place, GLASS);
                let diff = w.feels - w.temp;
                let why = if diff.abs() <= 1 {
                    "Similar to the actual temperature."
                } else if diff < 0 {
                    if w.wind > 15 {
                        "Wind is making it feel cooler."
                    } else {
                        "It feels cooler than it is."
                    }
                } else if w.humidity > 60 {
                    "Humidity is making it feel warmer."
                } else {
                    "It feels warmer than it is."
                };
                let bs = big_size(cx).min((cx.h - top - 40.0).max(20.0));
                cx.text(&format!("{}°", w.feels), r(0.0, top, cx.w, bs * 1.15), bs, 650, Al::Left, WHITE);
                let sy = cx.h - 8.0;
                let wy = top + bs * 1.15;
                para_clamp(cx, why, r(0.0, wy, cx.w, (sy - 26.0 - wy).max(0.0)), 12.0, 500, WHITE);
                let lo = (w.temp.min(w.feels) - 8) as f32;
                let hi = (w.temp.max(w.feels) + 8) as f32;
                let bar = r(2.0, sy - 3.0, cx.w - 4.0, 6.0);
                hbar_grad(cx, bar, &[(0.0, SKYBLUE), (0.33, hex(0xa7f3d0)), (0.66, hex(0xffd23f)), (1.0, hex(0xff8a3d))]);
                let pos = |v: i32| bar.left + rw(&bar) * ((v as f32 - lo) / (hi - lo));
                let ax = pos(w.temp);
                cx.fill(r(ax - 1.0, sy - 8.0, 2.0, 16.0), 1.0, (255, 255, 255, 0.85));
                let label = format!("Actual {}°", w.temp);
                let lw = cx.text_w(&label, 10.0, 600) + 4.0;
                let lx = (ax - lw / 2.0).clamp(0.0, cx.w - lw);
                cx.text(&label, r(lx, sy - 24.0, lw, 14.0), 10.0, 600, Al::Center, DIM);
                let fx = pos(w.feels);
                cx.circle(fx, sy, 5.5, (0, 0, 0, 0.35));
                cx.circle(fx, sy, 4.5, WHITE);
            }
        }
        city_settings(cx);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        type_opts(&ev, act, &CITY_FIELDS);
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
    fn wants_text(&self, id: u32) -> bool {
        id == CITY
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// Air quality (Open-Meteo air quality)
// ————————————————————————————————————————————————————————————————————————————————

fn aqi_level(aqi: i32) -> (&'static str, &'static str, Col) {
    match aqi {
        i32::MIN..=50 => ("Good", "Air quality is great. Enjoy the outdoors.", hex(0x4ade80)),
        51..=100 => ("Moderate", "Acceptable; very sensitive people take care.", hex(0xfacc15)),
        101..=150 => ("Unhealthy for some", "Sensitive groups should limit time outside.", hex(0xfb923c)),
        151..=200 => ("Unhealthy", "Limit long outdoor effort.", hex(0xf87171)),
        201..=300 => ("Very unhealthy", "Avoid outdoor activity.", hex(0xc084fc)),
        _ => ("Hazardous", "Stay indoors.", hex(0xe11d48)),
    }
}

fn sample_air() -> Value {
    json!({ "place": "Your city", "aqi": 42, "pm25": 8, "pm10": 15, "o3": 61, "no2": 12, "hourly": [38, 40, 42, 45, 48, 52, 50, 46, 44, 41, 39, 37] })
}

fn load_air(city: String) -> Option<Value> {
    let (name, lat, lon) = geocode(&city)?;
    let (lat, lon) = (lat.to_string(), lon.to_string());
    let f = http_json(
        "https://air-quality-api.open-meteo.com/v1/air-quality",
        &[("latitude", &lat), ("longitude", &lon), ("timezone", "auto"), ("current", "us_aqi,pm2_5,pm10,ozone,nitrogen_dioxide"), ("hourly", "us_aqi"), ("forecast_hours", "12")],
    )?;
    let cur = f.get("current")?;
    let n = |k: &str| cur.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i64;
    let hourly: Vec<i64> = f.pointer("/hourly/us_aqi").and_then(|v| v.as_array()).map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0).round() as i64).collect()).unwrap_or_default();
    Some(json!({ "place": name, "aqi": n("us_aqi"), "pm25": n("pm2_5"), "pm10": n("pm10"), "o3": n("ozone"), "no2": n("nitrogen_dioxide"), "hourly": hourly }))
}

struct Air;

impl Widget for Air {
    fn paint(&mut self, cx: &mut Cx) {
        let city = cx.opt("city").trim().to_string();
        let (val, failed) = if cx.preview || city.is_empty() {
            (None, false)
        } else {
            let c2 = city.clone();
            remote(&format!("air:{}", city.to_lowercase()), Duration::from_secs(15 * 60), move || load_air(c2))
        };
        let a = val.clone().unwrap_or_else(sample_air);
        let place = if cx.preview {
            "Your city".to_string()
        } else if city.is_empty() {
            "Set a city".to_string()
        } else if failed && val.is_none() {
            "City not found".to_string()
        } else if val.is_none() {
            "Loading…".to_string()
        } else {
            a["place"].as_str().unwrap_or("").to_string()
        };
        let n = |k: &str| a[k].as_i64().unwrap_or(0) as i32;
        let aqi = n("aqi");
        let (name, tip, col) = aqi_level(aqi);
        let top = head(cx, "🍃", "Air quality", &place, GLASS);
        let wide = card_wh(cx).0 >= 380.0;
        if cx.style == "bar" {
            let bs = big_size(cx).min((cx.h - top - 34.0).max(20.0));
            let num = aqi.to_string();
            let nw = cx.text_w(&num, bs, 650);
            cx.text(&num, r(0.0, top, nw + 4.0, bs * 1.15), bs, 650, Al::Left, WHITE);
            cx.text(name, r(nw + 10.0, top, cx.w * 0.5 - nw, bs * 1.15), 14.0, 700, Al::Left, col);
            if wide {
                let hv: Vec<f32> = a["hourly"].as_array().map(|v| v.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default();
                let mx = hv.iter().cloned().fold(100.0, f32::max);
                cx.spark(r(cx.w * 0.55, top + 2.0, cx.w * 0.45, (bs * 1.15 - 4.0).min(30.0)), &hv, Some(mx), col);
            }
            let y = top + bs * 1.15 + 6.0;
            scale(cx, r(2.0, y, cx.w - 4.0, 6.0), aqi as f32 / 300.0, &AQI_STOPS);
            para_clamp(cx, tip, r(0.0, y + 12.0, cx.w, cx.h - y - 12.0), 12.0, 500, WHITE);
        } else {
            let size = (cx.h - top).min(68.0).max(30.0);
            let (rcx, rcy) = (size / 2.0, top + (cx.h - top) / 2.0);
            cx.ring(rcx, rcy, size / 2.0 - 4.0, 7.0, aqi as f32 / 300.0, col, (255, 255, 255, 0.16));
            cx.text(&aqi.to_string(), r(0.0, rcy - 13.0, size, 20.0), (size * 0.28).max(12.0), 700, Al::Center, WHITE);
            cx.text("AQI", r(0.0, rcy + 5.0, size, 12.0), 9.0, 600, Al::Center, DIM);
            let x = size + 12.0;
            let list_w = if wide { 96.0 } else { 0.0 };
            let tw = cx.w - x - list_w;
            if tw > 30.0 {
                let ty = rcy - 26.0;
                cx.text(name, r(x, ty.max(top), tw, 20.0), 15.0, 700, Al::Left, col);
                para_clamp(cx, tip, r(x, ty.max(top) + 21.0, tw, 34.0_f32.min(cx.h - ty.max(top) - 21.0)), 12.0, 500, WHITE);
            }
            if wide {
                let lx = cx.w - list_w + 8.0;
                let rows = [("PM2.5", n("pm25")), ("PM10", n("pm10")), ("O₃", n("o3")), ("NO₂", n("no2"))];
                let y0 = rcy - 2.0 * 16.0;
                cx.fill(r(lx - 8.0, y0, 1.0, 64.0), 0.0, (255, 255, 255, 0.16));
                for (i, (k, v)) in rows.iter().enumerate() {
                    let y = y0 + i as f32 * 16.0;
                    cx.text(k, r(lx, y, list_w - 8.0, 16.0), 11.0, 500, Al::Left, DIM);
                    cx.text(&v.to_string(), r(lx, y, list_w - 8.0, 16.0), 12.0, 600, Al::Right, WHITE);
                }
            }
        }
        city_settings(cx);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        type_opts(&ev, act, &CITY_FIELDS);
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
    fn wants_text(&self, id: u32) -> bool {
        id == CITY
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// Currency (Frankfurter)
// ————————————————————————————————————————————————————————————————————————————————

fn parse_codes(raw: &str) -> Vec<String> {
    raw.to_uppercase()
        .split(|ch: char| ch.is_whitespace() || ch == ',' || ch == ';')
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() == 3 && s.chars().all(|ch| ch.is_ascii_uppercase()))
        .collect()
}

fn currency_flag(code: &str) -> String {
    match code {
        "EUR" => "eu".into(),
        "ANG" => "cw".into(),
        "XAF" => "cm".into(),
        "XOF" => "sn".into(),
        "XCD" => "ag".into(),
        "XPF" => "pf".into(),
        _ => code.get(0..2).unwrap_or("").to_lowercase(),
    }
}

fn fmt_rate(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.1}")
    } else if v >= 10.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.4}")
    }
}

fn money(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let dec = if v.abs() >= 1.0 { 2 } else { 4 };
    let s = format!("{:.*}", dec, v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let frac = frac.trim_end_matches('0');
    let mut g = String::new();
    let len = int.len();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            g.push(',');
        }
        g.push(ch);
    }
    format!("{}{}{}", if v < 0.0 { "-" } else { "" }, g, if frac.is_empty() { String::new() } else { format!(".{frac}") })
}

fn sample_rates() -> (String, String, Vec<(String, Vec<f64>)>) {
    let s = |f: &dyn Fn(f64) -> f64| (0..22).map(|i| f(i as f64)).collect::<Vec<f64>>();
    (
        "EUR".into(),
        String::new(),
        vec![
            ("USD".into(), s(&|i| 1.07 + 0.012 * (i / 3.0).sin() + i * 0.0008)),
            ("GBP".into(), s(&|i| 0.85 + 0.004 * (i / 4.0).cos())),
            ("JPY".into(), s(&|i| 160.0 + 2.4 * (i / 5.0).sin() + i * 0.1)),
            ("CHF".into(), s(&|i| 0.94 - 0.003 * (i / 3.0).sin())),
        ],
    )
}

fn load_rates(base: String, targets: Vec<String>) -> Option<Value> {
    let start = (Local::now() - CDur::days(32)).format("%Y-%m-%d").to_string();
    let to = targets.join(",");
    let f = http_json(&format!("https://api.frankfurter.dev/v1/{start}.."), &[("from", &base), ("to", &to)])?;
    let rates = f.get("rates")?.as_object()?;
    let mut days: Vec<&String> = rates.keys().collect();
    days.sort();
    let mut series = serde_json::Map::new();
    for c in &targets {
        let v: Vec<f64> = days.iter().filter_map(|d| rates[*d].get(c).and_then(|x| x.as_f64())).collect();
        series.insert(c.clone(), json!(v));
    }
    Some(json!({ "base": base, "date": days.last().map(|s| s.as_str()).unwrap_or(""), "series": series }))
}

const FX_AMOUNT: u32 = 1;
const FX_SWAP: u32 = 2;
const FX_BASE: u32 = SETTINGS_IDS;
const FX_TARGETS: u32 = SETTINGS_IDS + 1;

struct Currency;

impl Widget for Currency {
    fn paint(&mut self, cx: &mut Cx) {
        let base_raw = if cx.opts.get("base").is_some() { cx.opt("base") } else { "EUR".into() };
        let targets_raw = if cx.opts.get("targets").is_some() { cx.opt("targets") } else { "USD, GBP, JPY, CHF".into() };
        let base = parse_codes(&base_raw).into_iter().next().unwrap_or_else(|| "EUR".into());
        let targets: Vec<String> = parse_codes(&targets_raw).into_iter().filter(|c| *c != base).take(6).collect();
        let (val, failed) = if cx.preview || targets.is_empty() {
            (None, false)
        } else {
            let (b, t) = (base.clone(), targets.clone());
            remote(&format!("fx:{}:{}", base, targets.join(",")), Duration::from_secs(3600), move || load_rates(b, t))
        };
        let (rbase, date, series) = match &val {
            Some(v) => (
                v["base"].as_str().unwrap_or("EUR").to_string(),
                v["date"].as_str().unwrap_or("").to_string(),
                targets.iter().map(|c| (c.clone(), v["series"][c].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default())).filter(|(_, s): &(String, Vec<f64>)| !s.is_empty()).collect(),
            ),
            None => sample_rates(),
        };
        let status = if failed && val.is_none() && !cx.preview {
            "Unavailable".to_string()
        } else if !date.is_empty() {
            format!("Rates of {date}")
        } else if cx.preview || targets.is_empty() {
            "Sample rates".to_string()
        } else {
            "Loading…".to_string()
        };
        let wide = card_wh(cx).0 >= 380.0;
        if cx.style == "rates" {
            let top = head(cx, "💱", &format!("{rbase} rates"), &status, GLASS);
            let n = series.len().max(1);
            let row = ((cx.h - top) / n as f32).min(26.0);
            let shown = ((cx.h - top) / row.max(14.0)).floor() as usize;
            for (i, (code, s)) in series.iter().take(shown).enumerate() {
                let y = top + i as f32 * row;
                let last = *s.last().unwrap_or(&0.0);
                let first = *s.first().unwrap_or(&0.0);
                let ch = if first != 0.0 { (last - first) / first * 100.0 } else { 0.0 };
                let fh = (row - 8.0).clamp(9.0, 14.0);
                flag(cx, &currency_flag(code), r(0.0, y + (row - fh) / 2.0, fh * 1.45, fh), 2.5);
                let mut x = fh * 1.45 + 8.0;
                cx.text(code, r(x, y, 40.0, row), 12.5, 700, Al::Left, WHITE);
                x += 42.0;
                let ch_w = 58.0;
                let rate_w = 64.0;
                let spark_r = cx.w - ch_w - rate_w - 6.0;
                if wide && spark_r - x > 30.0 {
                    let mn = s.iter().cloned().fold(f64::MAX, f64::min);
                    let range = { let r_ = s.iter().cloned().fold(f64::MIN, f64::max) - mn; if r_ == 0.0 { 1.0 } else { r_ } };
                    let sh = (row - 6.0).min(18.0);
                    let sy = y + (row - sh) / 2.0;
                    let pts: Vec<(f32, f32)> = s
                        .iter()
                        .enumerate()
                        .map(|(j, v)| (x + (spark_r - x) * j as f32 / (s.len().max(2) - 1) as f32, sy + sh - sh * (0.1 + ((v - mn) / range) as f32 * 0.85)))
                        .collect();
                    cx.polyline(&pts, if ch >= 0.0 { GREEN } else { RED }, 1.5, None);
                }
                cx.text(&fmt_rate(last), r(cx.w - ch_w - rate_w, y, rate_w, row), 12.5, 600, Al::Right, WHITE);
                let chs = format!("{} {:.1}%", if ch >= 0.0 { "▲" } else { "▼" }, ch.abs());
                cx.text(&chs, r(cx.w - ch_w, y, ch_w, row), 11.0, 600, Al::Right, if ch >= 0.0 { GREEN } else { RED });
            }
        } else {
            let top = head(cx, "💱", "Converter", &status, GLASS);
            let amount_raw = if cx.opts.get("amount").is_some() { cx.opt("amount") } else { "100".into() };
            let amount: f64 = amount_raw.replace(',', ".").parse().unwrap_or(0.0);
            let swap = cx.opt_b("swap", false);
            let main = series.first();
            let rate = main.and_then(|(_, s)| s.last().cloned()).unwrap_or(0.0);
            let main_code = main.map(|(c, _)| c.clone()).unwrap_or_else(|| "USD".into());
            let (from, to) = if swap { (main_code.clone(), rbase.clone()) } else { (rbase.clone(), main_code.clone()) };
            let k = if swap { if rate != 0.0 { 1.0 / rate } else { 0.0 } } else { rate };
            let base_amount = if swap { amount * k } else { amount };
            let bottom = cx.h - 16.0;
            let side = cx.w >= 230.0;
            let more_w = if wide { 110.0 } else { 0.0 };
            let pw = cx.w - more_w - if wide { 12.0 } else { 0.0 };
            let boxes = |cx: &mut Cx, area: D2D_RECT_F, code: &str, out: Option<String>| {
                let h = rh(&area);
                cx.fill(area, 10.0, if out.is_some() { (255, 255, 255, 0.12) } else { (0, 0, 0, 0.2) });
                let fh = (h * 0.42).clamp(9.0, 14.0);
                flag(cx, &currency_flag(code), r(area.left + 7.0, area.top + (h - fh) / 2.0, fh * 1.45, fh), 2.5);
                let fx = area.left + 7.0 + fh * 1.45 + 6.0;
                let cw_ = 34.0;
                cx.text(code, r(area.right - cw_ - 6.0, area.top, cw_, h), 11.5, 700, Al::Right, DIM);
                let inner = r(fx, area.top + 3.0, (area.right - cw_ - 10.0 - fx).max(10.0), h - 6.0);
                match out {
                    Some(v) => {
                        let s = cx.fit(&v, rw(&inner), 15.0, 700);
                        cx.text(&v, inner, s, 700, Al::Left, WHITE);
                    }
                    None => cx.field(FX_AMOUNT, inner, &amount_raw, "0"),
                }
            };
            let avail = bottom - top - 4.0;
            if side {
                let bh = avail.min(34.0);
                let y = top + (avail - bh) / 2.0;
                let bw = (pw - 34.0) / 2.0;
                boxes(cx, r(0.0, y, bw, bh), &from, None);
                swap_btn(cx, bw + 17.0, y + bh / 2.0);
                boxes(cx, r(bw + 34.0, y, bw, bh), &to, Some(money(amount * k)));
            } else {
                let bh = ((avail - 6.0) / 2.0).min(30.0);
                boxes(cx, r(0.0, top, pw - 28.0, bh), &from, None);
                swap_btn(cx, pw - 11.0, top + bh + 3.0);
                boxes(cx, r(0.0, top + bh + 6.0, pw - 28.0, bh), &to, Some(money(amount * k)));
            }
            if wide {
                let x = cx.w - more_w;
                let others: Vec<_> = series.iter().skip(1).collect();
                let row = 17.0;
                let y0 = top + (avail - others.len() as f32 * row).max(0.0) / 2.0;
                for (i, (code, s)) in others.iter().enumerate() {
                    let y = y0 + i as f32 * row;
                    if y + row > bottom {
                        break;
                    }
                    cx.text(code, r(x, y, 36.0, row), 11.5, 500, Al::Left, DIM);
                    cx.text(&money(base_amount * s.last().cloned().unwrap_or(0.0)), r(x + 36.0, y, more_w - 36.0, row), 12.0, 650, Al::Right, WHITE);
                }
            }
            cx.text(&format!("1 {} = {} {}", from, fmt_rate(k), to), r(0.0, bottom, cx.w, 16.0), 11.5, 500, Al::Left, DIM);
        }
        let (b, t) = (cx.opt("base"), if cx.opts.get("targets").is_some() { cx.opt("targets") } else { "USD, GBP, JPY, CHF".into() });
        cx.settings(&[(FX_BASE, "From", if cx.opts.get("base").is_some() { b } else { "EUR".into() }, "EUR"), (FX_TARGETS, "To (codes)", t, "USD, GBP")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(FX_SWAP) => {
                let s = act.opts.get("swap").and_then(|v| v.as_bool()).unwrap_or(false);
                act.set_opt("swap", Value::Bool(!s));
            }
            Ev::Char(FX_AMOUNT, ch) => {
                let mut s = act.opts.get("amount").and_then(|v| v.as_str()).unwrap_or("100").to_string();
                if (ch.is_ascii_digit() || ch == '.' || ch == ',') && s.len() < 12 {
                    s.push(ch);
                    act.set_opt("amount", Value::String(s));
                }
            }
            Ev::Key(FX_AMOUNT, 8) => {
                let mut s = act.opts.get("amount").and_then(|v| v.as_str()).unwrap_or("100").to_string();
                s.pop();
                act.set_opt("amount", Value::String(s));
            }
            _ => {
                // the settings fields start from the shown defaults
                for (id, key, def) in [(FX_BASE, "base", "EUR"), (FX_TARGETS, "targets", "USD, GBP, JPY, CHF")] {
                    let hit = matches!(ev, Ev::Char(i, _) | Ev::Key(i, _) if i == id);
                    if hit && act.opts.get(key).is_none() {
                        act.set_opt(key, Value::String(def.into()));
                    }
                }
                type_opts(&ev, act, &[(FX_BASE, "base", 8), (FX_TARGETS, "targets", 60)]);
                if let Ev::Key(FX_AMOUNT, 13 | 27) = ev {
                    act.focus(None);
                }
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
    fn wants_text(&self, id: u32) -> bool {
        matches!(id, FX_AMOUNT | FX_BASE | FX_TARGETS)
    }
}

fn swap_btn(cx: &mut Cx, x: f32, y: f32) {
    let rad = 12.0;
    let hover = cx.hit(FX_SWAP, r(x - rad, y - rad, rad * 2.0, rad * 2.0));
    let pressed = cx.is_pressed(FX_SWAP);
    cx.circle(x, y, rad * if pressed { 0.9 } else { 1.0 }, (255, 255, 255, if hover { 0.3 } else { 0.16 }));
    cx.text("⇅", r(x - rad, y - rad - 1.0, rad * 2.0, rad * 2.0), 13.0, 700, Al::Center, WHITE);
}

// ————————————————————————————————————————————————————————————————————————————————
// News (the app's own top article, read from its database on a worker)
// ————————————————————————————————————————————————————————————————————————————————

fn sample_article() -> Value {
    json!({
        "title": "Astronomers spot a rare double comet passing close to Earth this week",
        "source": "Lucent News",
        "summary": "The pair will be visible with binoculars just after sunset, low in the western sky, for the next few evenings.",
        "url": "", "image_url": null, "published_at": null
    })
}

fn load_article(app: tauri::AppHandle) -> Option<Value> {
    use tauri::Manager;
    let list = crate::commands::list_articles(app.state(), false, Some(1)).ok()?;
    let a = list.into_iter().next()?;
    Some(json!({ "title": a.title, "url": a.url, "source": a.source, "summary": a.summary, "image_url": a.image_url, "published_at": a.published_at }))
}

fn time_ago(iso: &str, now: chrono::DateTime<Local>) -> String {
    let t = chrono::DateTime::parse_from_rfc3339(iso)
        .or_else(|_| chrono::DateTime::parse_from_rfc2822(iso))
        .map(|d| d.with_timezone(&Local))
        .ok()
        .or_else(|| chrono::NaiveDateTime::parse_from_str(iso, "%Y-%m-%d %H:%M:%S").ok().and_then(|n| n.and_local_timezone(Local).single()));
    let Some(t) = t else { return String::new() };
    let m = ((now - t).num_seconds() as f64 / 60.0).round().max(0.0) as i64;
    if m < 1 {
        "now".into()
    } else if m < 60 {
        format!("{m}m ago")
    } else if m < 60 * 24 {
        format!("{}h ago", (m as f64 / 60.0).round() as i64)
    } else {
        format!("{}d ago", (m as f64 / 1440.0).round() as i64)
    }
}

const NEWS_OPEN: u32 = 1;

struct News {
    url: String,
    ticker: bool,
}

impl Widget for News {
    fn paint(&mut self, cx: &mut Cx) {
        let a = if cx.preview {
            sample_article()
        } else {
            let app = cx.app.clone();
            remote("news:top", Duration::from_secs(10 * 60), move || load_article(app)).0.unwrap_or_else(sample_article)
        };
        let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let (title, source, summary, img) = (s("title"), s("source"), s("summary"), s("image_url"));
        self.url = s("url");
        let ago = time_ago(&s("published_at"), cx.now);
        let tall = card_wh(cx).1 >= 170.0;
        self.ticker = cx.style == "ticker";
        if !self.url.is_empty() {
            let full = r(0.0, 0.0, cx.w, cx.h);
            cx.hit(NEWS_OPEN, full);
        }
        if self.ticker {
            // head: a red "TOP STORY" pill, then source · time
            let pill = "TOP STORY";
            let pw = cx.text_w(pill, 10.0, 800) + 12.0;
            cx.fill(r(0.0, 1.0, pw, 16.0), 4.0, hex(0xff3b30));
            cx.text(pill, r(0.0, 1.0, pw, 16.0), 10.0, 800, Al::Center, WHITE);
            let meta = [source.as_str(), ago.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
            cx.text(&meta, r(pw + 8.0, 0.0, cx.w - pw - 8.0, 18.0), 11.5, 500, Al::Left, DIM);
            // a scrolling headline
            let fs = (card_wh(cx).1 * 0.17).clamp(15.0, 26.0);
            let track_h = fs * 1.4;
            let ty = if tall { 26.0 } else { 18.0 + (cx.h - 18.0 - track_h) / 2.0 };
            let track = r(0.0, ty, cx.w, track_h);
            let tw = cx.text_w(&title, fs, 700) + 48.0;
            let off = ((cx.now.timestamp_millis() as f64 * 0.045) % tw as f64) as f32;
            if cx.gfx.push_rounded_clip(cx.dc, rounded(track, 0.0)) {
                for k in 0..3 {
                    let x = -off + k as f32 * tw;
                    if x < cx.w {
                        cx.text(&title, r(x, ty, tw + 2.0, track_h), fs, 700, Al::Left, WHITE);
                    }
                }
                Gfx::pop_clip(cx.dc);
            }
            if tall && !summary.is_empty() {
                let y = ty + track_h + 6.0;
                para_clamp(cx, &summary, r(0.0, y, cx.w, cx.h - y), 12.0, 500, DIM);
            }
            return;
        }
        let mut x = 0.0;
        if !img.is_empty() && !cx.preview && cx.w >= 220.0 {
            if let Some(bmp) = cx.image(&img) {
                let iw = (cx.w * 0.36).min(cx.h * 1.3);
                cx.draw_image(&bmp, r(0.0, 0.0, iw, cx.h), 10.0);
                x = iw + 12.0;
            }
        }
        let bw = cx.w - x;
        cx.emoji("📰", x + 7.0, 9.0, 12.0);
        let src = if source.is_empty() { "News".to_string() } else { source.clone() };
        let aw = if ago.is_empty() { 0.0 } else { cx.text_w(&ago, 11.5, 500) + 8.0 };
        cx.text(&src, r(x + 18.0, 0.0, bw - 18.0 - aw, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.85));
        if !ago.is_empty() {
            cx.text(&ago, r(x, 0.0, bw, 18.0), 11.5, 500, Al::Right, DIM);
        }
        let fs = (card_wh(cx).1 * 0.12).clamp(13.5, 19.0);
        let top = 24.0;
        let room = cx.h - top;
        let th = if tall && !summary.is_empty() { (room * 0.6).min(fs * 1.35 * 4.0) } else { room };
        let used = para_clamp(cx, &title, r(x, top, bw, th), fs, 700, WHITE);
        if tall && !summary.is_empty() {
            let y = top + used + 6.0;
            para_clamp(cx, &summary, r(x, y, bw, cx.h - y), 12.0, 500, DIM);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(NEWS_OPEN) = ev {
            if self.url.starts_with("http") {
                act.open(&self.url);
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.ticker {
            33
        } else {
            30_000
        }
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// On this day (Wikimedia "births" feed — people born today)
// ————————————————————————————————————————————————————————————————————————————————

fn sample_births() -> Vec<(i64, String)> {
    vec![
        (1770, "Ludwig van Beethoven, German composer and pianist".into()),
        (1775, "Jane Austen, English novelist".into()),
        (1917, "Arthur C. Clarke, English science-fiction writer".into()),
        (1928, "Philip K. Dick, American author".into()),
        (1938, "Liv Ullmann, Norwegian actress and director".into()),
    ]
}

fn load_births(mm: String, dd: String) -> Option<Value> {
    let f = http_json(&format!("https://api.wikimedia.org/feed/v1/wikipedia/en/onthisday/births/{mm}/{dd}"), &[])?;
    let list: Vec<Value> = f
        .get("births")?
        .as_array()?
        .iter()
        .take(40)
        .filter_map(|e| Some(json!({ "year": e.get("year")?.as_i64()?, "text": e.get("text")?.as_str()? })))
        .collect();
    if list.is_empty() {
        None
    } else {
        Some(Value::Array(list))
    }
}

struct OnThisDay;

impl Widget for OnThisDay {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now;
        let (mm, dd) = (format!("{:02}", now.month()), format!("{:02}", now.day()));
        let list: Vec<(i64, String)> = if cx.preview {
            sample_births()
        } else {
            remote(&format!("otd:{mm}-{dd}"), Duration::from_secs(24 * 3600), move || load_births(mm, dd))
                .0
                .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|e| Some((e["year"].as_i64()?, e["text"].as_str()?.to_string()))).collect::<Vec<_>>()))
                .filter(|l| !l.is_empty())
                .unwrap_or_else(sample_births)
        };
        let date = now.format("%B %-d").to_string();
        if cx.style == "list" {
            let top = head(cx, "📜", &format!("Born on this day · {date}"), "", GLASS);
            let mut sorted = list.clone();
            sorted.sort_by(|a, b| b.0.cmp(&a.0));
            let row = 18.0;
            let n = (((cx.h - top) / row).floor() as usize).min(8);
            for (i, (y, t)) in sorted.iter().take(n).enumerate() {
                let yy = top + i as f32 * row;
                cx.text(&y.to_string(), r(0.0, yy, 40.0, row), 12.0, 700, Al::Left, WHITE);
                cx.text(t, r(42.0, yy, cx.w - 42.0, row), 12.0, 500, Al::Left, alpha(WHITE, 0.88));
            }
            return;
        }
        let top = head(cx, "📜", "Born on this day", &date, GLASS);
        let idx = ((now.timestamp() / 45) as usize) % list.len().max(1);
        let Some((year, text)) = list.get(idx) else { return };
        let ago = now.year() as i64 - year;
        let ys = (card_wh(cx).1 * 0.17).clamp(15.0, 26.0);
        two(cx, &year.to_string(), &if ago > 0 { format!(" · {ago} years ago") } else { String::new() }, r(0.0, top, cx.w, ys * 1.3), ys, 750, 500, hex(0xffd23f), DIM);
        let y = top + ys * 1.3 + 2.0;
        para_clamp(cx, text, r(0.0, y, cx.w, cx.h - y), 12.5, 500, WHITE);
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// Local lists: quotes, words, facts, countries
// ————————————————————————————————————————————————————————————————————————————————

const QUOTES: [(&str, &str); 30] = [
    ("The journey of a thousand miles begins with one step.", "Lao Tzu"),
    ("Waste no more time arguing what a good man should be. Be one.", "Marcus Aurelius"),
    ("It does not matter how slowly you go as long as you do not stop.", "Confucius"),
    ("Luck is what happens when preparation meets opportunity.", "Seneca"),
    ("We suffer more often in imagination than in reality.", "Seneca"),
    ("Well done is better than well said.", "Benjamin Franklin"),
    ("Go confidently in the direction of your dreams.", "Henry David Thoreau"),
    ("The secret of getting ahead is getting started.", "Mark Twain"),
    ("The only true wisdom is in knowing you know nothing.", "Socrates"),
    ("Simplicity is the ultimate sophistication.", "Leonardo da Vinci"),
    ("Well begun is half done.", "Aristotle"),
    ("Adopt the pace of nature: her secret is patience.", "Ralph Waldo Emerson"),
    ("Our life is frittered away by detail. Simplify, simplify.", "Henry David Thoreau"),
    ("The best way out is always through.", "Robert Frost"),
    ("Energy and persistence conquer all things.", "Benjamin Franklin"),
    ("Fortune favors the bold.", "Virgil"),
    ("Hope is the thing with feathers that perches in the soul.", "Emily Dickinson"),
    ("Do what you can, with what you have, where you are.", "Theodore Roosevelt"),
    ("Happiness depends upon ourselves.", "Aristotle"),
    ("Dwell on the beauty of life. Watch the stars, and see yourself running with them.", "Marcus Aurelius"),
    ("To be, rather than to seem.", "Cicero"),
    ("I think, therefore I am.", "René Descartes"),
    ("Time is the wisest counselor of all.", "Pericles"),
    ("The most wasted of all days is one without laughter.", "Nicolas Chamfort"),
    ("Knowing is not enough; we must apply.", "Johann Wolfgang von Goethe"),
    ("Nature does not hurry, yet everything is accomplished.", "Lao Tzu"),
    ("What we achieve inwardly will change outer reality.", "Plutarch"),
    ("He who is not courageous enough to take risks will accomplish nothing in life.", "Muhammad Ali"),
    ("The obstacle is the path.", "Zen proverb"),
    ("Little by little, one travels far.", "Spanish proverb"),
];

/// (word, part of speech, how to say it, meaning, example)
const WORDS: [(&str, &str, &str, &str, &str); 30] = [
    ("serendipity", "noun", "ser·en·dip·i·ty", "Finding something good without looking for it.", "Meeting her there was pure serendipity."),
    ("ephemeral", "adjective", "e·phem·er·al", "Lasting for a very short time.", "The ephemeral glow of a sunset."),
    ("petrichor", "noun", "pet·ri·chor", "The pleasant earthy smell after rain falls on dry ground.", "The petrichor drifted through the open window."),
    ("luminous", "adjective", "lu·mi·nous", "Giving off light; bright or shining.", "A luminous full moon rose over the bay."),
    ("mellifluous", "adjective", "mel·lif·lu·ous", "Sweet or musical; pleasant to hear.", "Her mellifluous voice filled the hall."),
    ("halcyon", "adjective", "hal·cy·on", "Calm, peaceful and happy, often of a past time.", "The halcyon days of summer."),
    ("quintessential", "adjective", "quin·tes·sen·tial", "The most perfect or typical example of something.", "A quintessential seaside town."),
    ("ebullient", "adjective", "e·bul·lient", "Cheerful and full of energy.", "An ebullient crowd greeted the team."),
    ("sanguine", "adjective", "san·guine", "Optimistic, especially in a hard situation.", "She stayed sanguine about the results."),
    ("wanderlust", "noun", "wan·der·lust", "A strong desire to travel.", "Wanderlust took him across six continents."),
    ("solace", "noun", "sol·ace", "Comfort in a time of sadness.", "He found solace in music."),
    ("ineffable", "adjective", "in·ef·fa·ble", "Too great to be described in words.", "The ineffable beauty of the canyon."),
    ("laconic", "adjective", "la·con·ic", "Using very few words.", "His laconic reply: “Fine.”"),
    ("zenith", "noun", "ze·nith", "The highest point reached.", "The sun was at its zenith."),
    ("nebulous", "adjective", "neb·u·lous", "Unclear, vague or hazy.", "The plan was still nebulous."),
    ("aplomb", "noun", "a·plomb", "Calm self-confidence, especially under pressure.", "She handled the questions with aplomb."),
    ("candor", "noun", "can·dor", "Openness and honesty.", "I appreciated his candor."),
    ("ethereal", "adjective", "e·the·re·al", "Extremely light and delicate; heavenly.", "Ethereal mist hung over the lake."),
    ("gregarious", "adjective", "gre·gar·i·ous", "Fond of company; sociable.", "A gregarious host who knew every guest."),
    ("idyllic", "adjective", "i·dyl·lic", "Extremely happy, peaceful or picturesque.", "An idyllic village in the hills."),
    ("juxtapose", "verb", "jux·ta·pose", "To place side by side to compare or contrast.", "The gallery juxtaposes old and new art."),
    ("lucid", "adjective", "lu·cid", "Clear and easy to understand.", "A lucid explanation of the theory."),
    ("meander", "verb", "me·an·der", "To wander slowly without a fixed path.", "The river meanders through the valley."),
    ("penchant", "noun", "pen·chant", "A strong liking or habit.", "A penchant for late-night walks."),
    ("quixotic", "adjective", "quix·ot·ic", "Idealistic in a way that is not practical.", "A quixotic quest to read every book."),
    ("ubiquitous", "adjective", "u·biq·ui·tous", "Found everywhere.", "Phones have become ubiquitous."),
    ("verdant", "adjective", "ver·dant", "Green with grass or plants.", "Verdant hills rolled to the horizon."),
    ("whimsical", "adjective", "whim·si·cal", "Playful and unusual in an appealing way.", "A whimsical little teapot."),
    ("eloquent", "adjective", "el·o·quent", "Fluent and persuasive in speaking or writing.", "An eloquent speech moved the room."),
    ("resilience", "noun", "re·sil·ience", "The ability to recover quickly from difficulty.", "The town showed great resilience."),
];

const FACTS: [&str; 32] = [
    "Honey never spoils: edible honey has been found in ancient Egyptian tombs.",
    "Octopuses have three hearts and blue blood.",
    "A day on Venus is longer than a year on Venus.",
    "Bananas are berries, but strawberries are not.",
    "The Eiffel Tower can grow about 15 cm taller in summer heat.",
    "Sharks existed before trees did.",
    "A group of flamingos is called a flamboyance.",
    "Wombat droppings are cube-shaped.",
    "There are more possible games of chess than atoms in the observable universe.",
    "Sea otters hold hands while they sleep so they don't drift apart.",
    "The heart of a blue whale is about the size of a small car.",
    "Light from the Sun takes about 8 minutes to reach Earth.",
    "Butterflies taste with their feet.",
    "A bolt of lightning is about five times hotter than the Sun's surface.",
    "Koalas sleep up to 22 hours a day.",
    "The shortest war in history lasted around 38 minutes.",
    "Saturn would float in water if you had a bathtub big enough.",
    "Cows have best friends and get stressed when separated.",
    "Your brain uses about 20% of your body's energy.",
    "Hot water can freeze faster than cold water under some conditions.",
    "There are more trees on Earth than stars in the Milky Way.",
    "Snails can sleep for up to three years.",
    "The Moon drifts about 3.8 cm farther from Earth every year.",
    "Sloths can hold their breath longer than dolphins.",
    "Venus is the only planet that spins clockwise.",
    "A cloud can weigh more than a million kilograms.",
    "Pineapples take about two years to grow.",
    "Some turtles can breathe through their rear ends.",
    "The inventor of the Pringles can was buried in one.",
    "Hummingbirds are the only birds that can fly backwards.",
    "Antarctica is the largest desert in the world.",
    "An ostrich's eye is bigger than its brain.",
];

/// (code, name, capital, region, people, languages, currency)
const COUNTRIES: [(&str, &str, &str, &str, &str, &str, &str); 36] = [
    ("jp", "Japan", "Tokyo", "East Asia", "124M", "Japanese", "Yen"),
    ("br", "Brazil", "Brasília", "South America", "216M", "Portuguese", "Real"),
    ("ca", "Canada", "Ottawa", "North America", "40M", "English, French", "Dollar"),
    ("fr", "France", "Paris", "Western Europe", "68M", "French", "Euro"),
    ("id", "Indonesia", "Jakarta", "Southeast Asia", "278M", "Indonesian", "Rupiah"),
    ("ke", "Kenya", "Nairobi", "East Africa", "55M", "Swahili, English", "Shilling"),
    ("no", "Norway", "Oslo", "Northern Europe", "5.5M", "Norwegian", "Krone"),
    ("mx", "Mexico", "Mexico City", "North America", "129M", "Spanish", "Peso"),
    ("nz", "New Zealand", "Wellington", "Oceania", "5.2M", "English, Māori", "Dollar"),
    ("eg", "Egypt", "Cairo", "North Africa", "113M", "Arabic", "Pound"),
    ("in", "India", "New Delhi", "South Asia", "1.43B", "Hindi, English", "Rupee"),
    ("it", "Italy", "Rome", "Southern Europe", "59M", "Italian", "Euro"),
    ("pe", "Peru", "Lima", "South America", "34M", "Spanish, Quechua", "Sol"),
    ("kr", "South Korea", "Seoul", "East Asia", "52M", "Korean", "Won"),
    ("za", "South Africa", "Pretoria", "Southern Africa", "60M", "11 official", "Rand"),
    ("is", "Iceland", "Reykjavík", "Northern Europe", "0.39M", "Icelandic", "Króna"),
    ("ma", "Morocco", "Rabat", "North Africa", "37M", "Arabic, Berber", "Dirham"),
    ("au", "Australia", "Canberra", "Oceania", "27M", "English", "Dollar"),
    ("ar", "Argentina", "Buenos Aires", "South America", "46M", "Spanish", "Peso"),
    ("vn", "Vietnam", "Hanoi", "Southeast Asia", "99M", "Vietnamese", "Đồng"),
    ("gr", "Greece", "Athens", "Southern Europe", "10M", "Greek", "Euro"),
    ("ch", "Switzerland", "Bern", "Central Europe", "8.8M", "German, French, Italian", "Franc"),
    ("th", "Thailand", "Bangkok", "Southeast Asia", "72M", "Thai", "Baht"),
    ("ng", "Nigeria", "Abuja", "West Africa", "224M", "English", "Naira"),
    ("se", "Sweden", "Stockholm", "Northern Europe", "10.5M", "Swedish", "Krona"),
    ("tr", "Türkiye", "Ankara", "Western Asia", "85M", "Turkish", "Lira"),
    ("cl", "Chile", "Santiago", "South America", "20M", "Spanish", "Peso"),
    ("pt", "Portugal", "Lisbon", "Southern Europe", "10.4M", "Portuguese", "Euro"),
    ("np", "Nepal", "Kathmandu", "South Asia", "30M", "Nepali", "Rupee"),
    ("ie", "Ireland", "Dublin", "Northern Europe", "5.3M", "English, Irish", "Euro"),
    ("et", "Ethiopia", "Addis Ababa", "East Africa", "126M", "Amharic", "Birr"),
    ("fi", "Finland", "Helsinki", "Northern Europe", "5.6M", "Finnish, Swedish", "Euro"),
    ("ph", "Philippines", "Manila", "Southeast Asia", "117M", "Filipino, English", "Peso"),
    ("de", "Germany", "Berlin", "Central Europe", "84M", "German", "Euro"),
    ("co", "Colombia", "Bogotá", "South America", "52M", "Spanish", "Peso"),
    ("mn", "Mongolia", "Ulaanbaatar", "East Asia", "3.4M", "Mongolian", "Tögrög"),
];

/// Today's item index, moved on by the saved offset (the ↻ button).
fn daily(cx: &Cx, len: usize) -> usize {
    let off = cx.opt_f("offset", 0.0) as i64;
    let v = cx.now.ordinal() as i64 + cx.now.year() as i64 * 7 + off;
    v.rem_euclid(len.max(1) as i64) as usize
}

const NEXT: u32 = 1;

fn next_offset(ev: &Ev, act: &mut Act) {
    if let Ev::Click(NEXT) = ev {
        let o = act.opts.get("offset").and_then(|v| v.as_f64()).unwrap_or(0.0);
        act.set_opt("offset", json!(o as i64 + 1));
    }
}

/// Text size from the card height (like CSS `clamp(min, k·cqh, max)`).
fn cqh(cx: &Cx, min: f32, k: f32, max: f32) -> f32 {
    (card_wh(cx).1 * k).clamp(min, max)
}

const QUOTE_TEXT: u32 = SETTINGS_IDS;

struct Quote;

impl Widget for Quote {
    fn paint(&mut self, cx: &mut Cx) {
        let bold = cx.style == "bold";
        if bold {
            card_grad(cx, &[(0.0, hex(0x1f2937)), (1.0, hex(0x111827))]);
        }
        let own = cx.opt("quote").trim().to_string();
        let (text, who) = if own.is_empty() {
            let (t, w) = QUOTES[daily(cx, QUOTES.len())];
            (t.to_string(), format!("— {w}"))
        } else {
            (own, String::new())
        };
        // the big opening mark
        let (mc, mw) = if bold { (hex(0xffd23f), 900) } else { ((255, 255, 255, 0.45), 400) };
        cx.text("“", r(-2.0, -10.0, 40.0, 44.0), 44.0, mw, Al::Left, mc);
        if cx.opt("quote").trim().is_empty() {
            round_btn(cx, NEXT, cx.w - 11.0, 11.0, GLASS);
        }
        let fs = cqh(cx, 14.0, 0.13, 22.0);
        let who_h = if who.is_empty() { 0.0 } else { 18.0 };
        let top = 26.0;
        para_clamp(cx, &text, r(0.0, top, cx.w, cx.h - top - who_h - 2.0), fs, if bold { 800 } else { 450 }, WHITE);
        if !who.is_empty() {
            cx.text(&who, r(0.0, cx.h - 16.0, cx.w, 16.0), 11.5, 600, Al::Left, alpha(WHITE, 0.7));
        }
        let q = cx.opt("quote");
        cx.settings(&[(QUOTE_TEXT, "Your quote", q, "Empty: a quote a day")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        next_offset(&ev, act);
        type_opts(&ev, act, &[(QUOTE_TEXT, "quote", 400)]);
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
    fn wants_text(&self, id: u32) -> bool {
        id == QUOTE_TEXT
    }
}

struct Word;

impl Widget for Word {
    fn paint(&mut self, cx: &mut Cx) {
        let paper = cx.style == "paper";
        let ink = if paper {
            cx.fill_v(card(cx), 0.0, hex(0xfffaf0), hex(0xf6edd9));
            Ink { main: hex(0x3b2f22), dim: alpha(hex(0x3b2f22), 0.65), rule: (0, 0, 0, 0.08), track: (0, 0, 0, 0.08), light: true }
        } else {
            GLASS
        };
        let (w, pos, say, def, ex) = WORDS[daily(cx, WORDS.len())];
        cx.text("WORD OF THE DAY", r(0.0, 0.0, cx.w - 26.0, 18.0), 11.0, 700, Al::Left, alpha(ink.main, 0.62));
        round_btn(cx, NEXT, cx.w - 11.0, 9.0, ink);
        let ws = cqh(cx, 20.0, 0.2, 34.0);
        let mut y = 22.0;
        cx.text(w, r(0.0, y, cx.w, ws * 1.2), ws, 700, Al::Left, if paper { hex(0x7c2d12) } else { ink.main });
        y += ws * 1.2;
        two(cx, pos, &format!(" · {say}"), r(0.0, y, cx.w, 16.0), 11.5, 600, 400, ink.dim, ink.dim);
        y += 18.0;
        let tall = card_wh(cx).1 >= 170.0;
        let def_h = if tall { (cx.h - y - 36.0).max(17.0).min(17.0 * 3.0) } else { cx.h - y };
        let used = para_clamp(cx, def, r(0.0, y, cx.w, def_h), 12.5, 500, ink.main);
        if tall {
            let y2 = y + used + 4.0;
            para_clamp(cx, &format!("“{ex}”"), r(0.0, y2, cx.w, cx.h - y2), 12.0, 400, ink.dim);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        next_offset(&ev, act);
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

struct Fact;

impl Widget for Fact {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.style == "bubble" {
            card_grad(cx, &[(0.0, hex(0x7c3aed)), (0.55, hex(0x4f46e5)), (1.0, hex(0x2563eb))]);
        }
        let fact = FACTS[daily(cx, FACTS.len())];
        cx.emoji("💡", 7.0, 9.0, 12.0);
        cx.text("DID YOU KNOW?", r(18.0, 0.0, cx.w - 44.0, 18.0), 11.0, 700, Al::Left, alpha(WHITE, if cx.style == "bubble" { 0.85 } else { 0.62 }));
        round_btn(cx, NEXT, cx.w - 11.0, 9.0, GLASS);
        let fs = cqh(cx, 13.0, 0.12, 19.0);
        para_clamp(cx, fact, r(0.0, 26.0, cx.w, cx.h - 26.0), fs, 600, WHITE);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        next_offset(&ev, act);
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

struct Country;

impl Widget for Country {
    fn paint(&mut self, cx: &mut Cx) {
        let (code, name, cap, reg, pop, lang, cur) = COUNTRIES[daily(cx, COUNTRIES.len())];
        let ns = cqh(cx, 16.0, 0.16, 28.0);
        if cx.style == "card" {
            let fh = 22.0;
            flag(cx, code, r(0.0, 4.0, fh * 1.5, fh), 4.0);
            let x = fh * 1.5 + 10.0;
            cx.text(name, r(x, 0.0, cx.w - x - 26.0, ns * 1.15), ns.min(20.0), 700, Al::Left, WHITE);
            cx.text(reg, r(x, ns.min(20.0) * 1.15, cx.w - x - 26.0, 15.0), 12.0, 500, Al::Left, DIM);
            round_btn(cx, NEXT, cx.w - 11.0, 11.0, GLASS);
            let top = ns.min(20.0) * 1.15 + 22.0;
            let stats = [("Capital", cap), ("People", pop), ("Language", lang), ("Currency", cur)];
            let (cols, rows) = if cx.w >= 240.0 { (2, 2) } else { (1, 4) };
            let cell_w = (cx.w - 8.0 * (cols - 1) as f32) / cols as f32;
            let cell_h = ((cx.h - top) / rows as f32).min(36.0);
            for (i, (k, v)) in stats.iter().enumerate() {
                let (col, row) = (i % cols, i / cols);
                let (x, y) = (col as f32 * (cell_w + 8.0), top + row as f32 * cell_h);
                if y + 14.0 > cx.h + 1.0 {
                    break;
                }
                if cell_h >= 28.0 {
                    cx.fill(r(x, y, cell_w, cell_h - 4.0), 8.0, (255, 255, 255, 0.08));
                    cx.text(k, r(x + 8.0, y + 2.0, cell_w - 16.0, 13.0), 10.0, 600, Al::Left, DIM);
                    cx.text(v, r(x + 8.0, y + 14.0, cell_w - 16.0, cell_h - 20.0), 12.5, 650, Al::Left, WHITE);
                } else {
                    cx.text(k, r(x, y, cell_w, cell_h), 11.0, 500, Al::Left, DIM);
                    cx.text(v, r(x + 62.0, y, cell_w - 62.0, cell_h), 12.0, 650, Al::Left, WHITE);
                }
            }
            return;
        }
        // the flag, big, on the left
        let fh = (cx.h * 0.62).min(cx.w * 0.4 / 1.5);
        let fw = fh * 1.5;
        let show_flag = cx.w >= 200.0;
        let x = if show_flag {
            flag(cx, code, r(0.0, (cx.h - fh) / 2.0, fw, fh), 6.0);
            fw + 14.0
        } else {
            0.0
        };
        let tw = cx.w - x - 24.0;
        let tall = card_wh(cx).1 >= 170.0;
        let block = 16.0 + ns * 1.2 + 16.0 + if tall { 16.0 } else { 0.0 };
        let mut y = ((cx.h - block) / 2.0).max(0.0);
        if !show_flag {
            let fh2 = 18.0;
            flag(cx, code, r(0.0, 0.0, fh2 * 1.5, fh2), 3.0);
            y = y.max(24.0);
        }
        cx.text("COUNTRY OF THE DAY", r(x, y, tw, 16.0), 11.0, 700, Al::Left, alpha(WHITE, 0.62));
        y += 16.0;
        let fs = cx.fit(name, tw + 24.0, ns, 700);
        cx.text(name, r(x, y, tw + 24.0, ns * 1.2), fs, 700, Al::Left, WHITE);
        y += ns * 1.2;
        cx.text(&format!("{cap} · {reg}"), r(x, y, tw + 24.0, 16.0), 12.0, 500, Al::Left, WHITE);
        y += 16.0;
        if tall {
            cx.text(&format!("{pop} people · {lang}"), r(x, y, tw + 24.0, 16.0), 12.0, 500, Al::Left, DIM);
        }
        round_btn(cx, NEXT, cx.w - 11.0, 11.0, GLASS);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        next_offset(&ev, act);
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// Holiday countdown
// ————————————————————————————————————————————————————————————————————————————————

const HOLIDAYS: [(&str, u32, u32, &str); 4] = [("New Year's Day", 1, 1, "🎆"), ("Valentine's Day", 2, 14, "💝"), ("Halloween", 10, 31, "🎃"), ("Christmas", 12, 25, "🎄")];

fn next_holiday(today: NaiveDate) -> (&'static str, NaiveDate, &'static str) {
    let mut best: Option<(&'static str, NaiveDate, &'static str)> = None;
    for (name, m, d, icon) in HOLIDAYS {
        let mut date = NaiveDate::from_ymd_opt(today.year(), m, d).unwrap_or(today);
        if date < today {
            date = NaiveDate::from_ymd_opt(today.year() + 1, m, d).unwrap_or(today);
        }
        if best.map_or(true, |b| date < b.1) {
            best = Some((name, date, icon));
        }
    }
    best.unwrap_or(("Christmas", today, "🎄"))
}

const HOL_NAME: u32 = SETTINGS_IDS;
const HOL_DATE: u32 = SETTINGS_IDS + 1;

struct Holiday;

impl Widget for Holiday {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now;
        let today = now.date_naive();
        let raw = cx.opt("date").trim().to_string();
        let custom = NaiveDate::parse_from_str(&raw, "%Y-%m-%d").ok();
        let auto = next_holiday(today);
        let own_name = cx.opt("name").trim().to_string();
        let name = if !own_name.is_empty() {
            own_name
        } else if custom.is_some() {
            "The big day".to_string()
        } else {
            auto.0.to_string()
        };
        let target = custom.unwrap_or(auto.1);
        let icon = if custom.is_some() { "🎉" } else { auto.2 };
        let days = (target - today).num_days();
        let secs_left = target.and_hms_opt(0, 0, 0).and_then(|t| t.and_local_timezone(Local).single()).map(|t| (t - now).num_seconds()).unwrap_or(0);
        let hours = (secs_left.rem_euclid(86_400) / 3600).max(0);
        let label = match days {
            0 => "It's today!".to_string(),
            1 => "Tomorrow".to_string(),
            d if d < 0 => format!("{} day{} ago", -d, if d == -1 { "" } else { "s" }),
            d => format!("{d} days to go"),
        };
        let when = if target.year() != today.year() { target.format("%a, %b %-d, %Y").to_string() } else { target.format("%a, %b %-d").to_string() };
        let (cw, ch) = card_wh(cx);
        if cx.style == "ring" {
            let progress = if days <= 0 { 1.0 } else { (1.0 - days as f32 / 100.0).clamp(0.0, 1.0) };
            let size = cx.h.min(78.0).min(cx.w * 0.5);
            let (rcx, rcy) = (size / 2.0, cx.h / 2.0);
            cx.ring(rcx, rcy, size / 2.0 - 4.0, 7.0, progress, hex(0xff9f0a), (255, 255, 255, 0.16));
            cx.text(&days.max(0).to_string(), r(0.0, rcy - 14.0, size, 22.0), (size * 0.3).max(13.0), 750, Al::Center, WHITE);
            cx.text(if days == 1 { "day" } else { "days" }, r(0.0, rcy + 6.0, size, 12.0), 9.0, 600, Al::Center, DIM);
            let x = size + 12.0;
            let tw = cx.w - x;
            let extra = days > 0 && days < 3;
            let block = 26.0 + 20.0 + 16.0 + if extra { 16.0 } else { 0.0 };
            let mut y = ((cx.h - block) / 2.0).max(0.0);
            cx.emoji(icon, x + 11.0, y + 12.0, 18.0);
            y += 26.0;
            cx.text(&name, r(x, y, tw, 20.0), 15.0, 700, Al::Left, WHITE);
            y += 20.0;
            cx.text(&when, r(x, y, tw, 16.0), 12.0, 500, Al::Left, WHITE);
            y += 16.0;
            if extra {
                cx.text(&format!("{hours}h left today"), r(x, y, tw, 16.0), 12.0, 500, Al::Left, DIM);
            }
        } else {
            card_grad(cx, &[(0.0, hex(0xff8a3d)), (1.0, hex(0xff3d6e))]);
            let ds = (ch * 0.58).min(cw * 0.30).clamp(40.0, 130.0).min(cx.h * 0.95);
            let big = if days > 0 { days.to_string() } else { String::new() };
            let x;
            if days > 0 {
                let bw = cx.text_w(&big, ds, 800).min(cx.w * 0.55);
                cx.text(&big, r(-2.0, (cx.h - ds * 1.15) / 2.0, bw + 4.0, ds * 1.15), ds, 800, Al::Left, WHITE);
                x = bw + 10.0;
            } else {
                let es = (ds * 0.45).min(40.0);
                cx.emoji(icon, es, cx.h / 2.0, es);
                x = es * 2.0 + 8.0;
            }
            let tw = cx.w - x;
            let ns = (ch * 0.14).clamp(15.0, 24.0);
            let block = 16.0 + ns * 1.25 + 16.0;
            let mut y = ((cx.h - block) / 2.0).max(0.0);
            let lab = if days > 0 { if days == 1 { "day until".to_string() } else { "days until".to_string() } } else { label };
            cx.text(&lab, r(x, y, tw, 16.0), 12.0, 600, Al::Left, alpha(WHITE, 0.85));
            y += 16.0;
            let fs = cx.fit(&name, tw, ns, 750);
            cx.text(&name, r(x, y, tw, ns * 1.25), fs, 750, Al::Left, WHITE);
            y += ns * 1.25;
            if days > 0 && tw > 40.0 {
                cx.emoji(icon, x + 7.0, y + 8.0, 11.0);
                cx.text(&when, r(x + 17.0, y, tw - 17.0, 16.0), 12.0, 500, Al::Left, alpha(WHITE, 0.9));
            } else {
                cx.text(&when, r(x, y, tw, 16.0), 12.0, 500, Al::Left, alpha(WHITE, 0.9));
            }
        }
        let (n, d) = (cx.opt("name"), cx.opt("date"));
        cx.settings(&[(HOL_NAME, "Name", n, auto.0), (HOL_DATE, "Date", d, "YYYY-MM-DD")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Char(HOL_DATE, ch) = ev {
            if !(ch.is_ascii_digit() || ch == '-') {
                return;
            }
        }
        type_opts(&ev, act, &[(HOL_NAME, "name", 40), (HOL_DATE, "date", 10)]);
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
    fn wants_text(&self, id: u32) -> bool {
        id == HOL_NAME || id == HOL_DATE
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// Moon phase (computed, no network)
// ————————————————————————————————————————————————————————————————————————————————

const SYNODIC: f64 = 29.530588853;
const NEW_MOON_MS: i64 = 947_182_440_000; // 2000-01-06 18:14 UTC

/// (phase 0–1, lit fraction, name)
fn moon_at(ms: i64) -> (f64, f64, &'static str) {
    let age = ((ms - NEW_MOON_MS) as f64 / 86_400_000.0).rem_euclid(SYNODIC);
    let p = age / SYNODIC;
    let lit = (1.0 - (std::f64::consts::TAU * p).cos()) / 2.0;
    let names = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"];
    (p, lit, names[((p * 8.0 + 0.5) % 8.0).floor() as usize % 8])
}

fn moon_svg(p: f64) -> String {
    let (rr, c) = (30.0, 32.0);
    let waxing = p < 0.5;
    let crescent = !(0.25..=0.75).contains(&p);
    let rx = (std::f64::consts::TAU * p).cos().abs() * rr;
    let limb = if waxing { 1 } else { 0 };
    let term = if waxing { if crescent { 0 } else { 1 } } else if crescent { 1 } else { 0 };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="{c}" cy="{c}" r="{rr}" fill="#ffffff" fill-opacity="0.1" stroke="#ffffff" stroke-opacity="0.18" stroke-width="0.8"/><path d="M{c} {t}A{rr} {rr} 0 0 {limb} {c} {b}A{rx:.2} {rr} 0 0 {term} {c} {t}z" fill="#f4efd8"/><circle cx="24" cy="24" r="4" fill="#000000" fill-opacity="0.06"/><circle cx="38" cy="40" r="5" fill="#000000" fill-opacity="0.05"/></svg>"##,
        t = c - rr,
        b = c + rr
    )
}

struct Moon;

impl Widget for Moon {
    fn paint(&mut self, cx: &mut Cx) {
        card_grad(cx, &[(0.0, (20, 26, 52, 0.55)), (1.0, (8, 10, 24, 0.55))]);
        let now = cx.now;
        let ms = now.timestamp_millis();
        let (p, lit, name) = moon_at(ms);
        let to_full = ((0.5 - p + 1.0) % 1.0) * SYNODIC;
        let to_new = ((1.0 - p) % 1.0) * SYNODIC;
        let full = now + CDur::milliseconds((to_full * 86_400_000.0) as i64);
        let (cw, ch) = card_wh(cx);
        let wide = cw >= 380.0;
        let tall = ch >= 170.0;
        let week_h = if !wide && tall && cx.w >= 200.0 { 44.0 } else { 0.0 };
        let top_h = cx.h - week_h;
        let ds = top_h.min(cx.w * 0.42).min(110.0);
        cx.svg(&moon_svg(p), r(0.0, (top_h - ds) / 2.0, ds, ds));
        let x = ds + 12.0;
        let week_w = if wide { 7.0 * 26.0 } else { 0.0 };
        let tw = cx.w - x - week_w;
        let ns = (ch * 0.14).clamp(15.0, 24.0);
        let block = 16.0 + ns * 1.25 + 16.0 + 16.0;
        let mut y = ((top_h - block) / 2.0).max(0.0);
        cx.text("MOON", r(x, y, tw, 16.0), 11.0, 700, Al::Left, alpha(WHITE, 0.62));
        y += 16.0;
        let fs = cx.fit(name, tw, ns, 700);
        cx.text(name, r(x, y, tw, ns * 1.25), fs, 700, Al::Left, WHITE);
        y += ns * 1.25;
        cx.text(&format!("{}% lit", (lit * 100.0).round()), r(x, y, tw, 16.0), 12.0, 500, Al::Left, WHITE);
        y += 16.0;
        let mut line = if to_full < 0.6 { "Full moon tonight".to_string() } else { format!("Full moon {}", full.format("%b %-d")) };
        if to_new < to_full {
            line += &format!(" · New in {}d", to_new.round());
        }
        cx.text(&line, r(x, y, tw, 16.0), 12.0, 500, Al::Left, DIM);
        // the week ahead
        if wide || week_h > 0.0 {
            let (wx, wy, ww, wh) = if wide { (cx.w - week_w, (cx.h - 40.0) / 2.0, week_w, 40.0) } else { (0.0, cx.h - week_h + 4.0, cx.w, week_h - 4.0) };
            let cell = ww / 7.0;
            let ms_ = (wh - 14.0).min(cell - 4.0);
            for i in 0..7 {
                let d = now + CDur::days(i + 1);
                let (pp, _, _) = moon_at(d.timestamp_millis());
                let cx0 = wx + i as f32 * cell;
                cx.svg(&moon_svg(pp), r(cx0 + (cell - ms_) / 2.0, wy, ms_, ms_));
                let wd = d.format("%a").to_string();
                cx.text(wd.get(0..1).unwrap_or(""), r(cx0, wy + ms_ + 1.0, cell, 12.0), 9.5, 600, Al::Center, DIM);
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ————————————————————————————————————————————————————————————————————————————————
// The list
// ————————————————————————————————————————————————————————————————————————————————

pub fn defs() -> Vec<Def> {
    const ALL: &[&str] = &["small", "medium", "large", "xlarge"];
    const SML: &[&str] = &["small", "medium", "large"];
    const MSL: &[&str] = &["medium", "small", "large"];
    vec![
        Def {
            id: "info.weather",
            label: "Weather",
            blurb: "Now, hourly and the week ahead",
            icon: "🌤️",
            category: "info",
            sizes: ALL,
            styles: &[("current", "Current"), ("apple", "Light card"), ("gradient", "Sky"), ("hourly", "Hourly"), ("daily", "Forecast"), ("minimal", "Minimal")],
            glass: true,
            make: |_| Box::new(WeatherCard),
        },
        Def {
            id: "info.weather-detail",
            label: "Weather detail",
            blurb: "One reading, up close",
            icon: "🌡️",
            category: "info",
            sizes: SML,
            styles: &[("rain", "Rain chance"), ("wind", "Wind"), ("humidity", "Humidity"), ("uv", "UV index"), ("sun", "Sunrise & sunset"), ("feels", "Feels like")],
            glass: true,
            make: |_| Box::new(WeatherDetail),
        },
        Def {
            id: "info.air",
            label: "Air quality",
            blurb: "US AQI and pollutants for a city",
            icon: "🍃",
            category: "info",
            sizes: SML,
            styles: &[("ring", "Ring"), ("bar", "Scale")],
            glass: true,
            make: |_| Box::new(Air),
        },
        Def {
            id: "info.currency",
            label: "Currency",
            blurb: "Convert money and follow rates",
            icon: "💱",
            category: "info",
            sizes: SML,
            styles: &[("converter", "Converter"), ("rates", "Rates")],
            glass: true,
            make: |_| Box::new(Currency),
        },
        Def {
            id: "info.news",
            label: "Top story",
            blurb: "The latest headline from your feeds",
            icon: "📰",
            category: "info",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("card", "Card"), ("ticker", "Ticker")],
            glass: true,
            make: |_| Box::new(News { url: String::new(), ticker: false }),
        },
        Def {
            id: "info.onthisday",
            label: "On this day",
            blurb: "Who was born on today's date",
            icon: "📜",
            category: "info",
            sizes: MSL,
            styles: &[("card", "Card"), ("list", "Timeline")],
            glass: true,
            make: |_| Box::new(OnThisDay),
        },
        Def {
            id: "info.quote",
            label: "Quote of the day",
            blurb: "A short line to think about",
            icon: "💬",
            category: "info",
            sizes: MSL,
            styles: &[("serif", "Classic"), ("bold", "Bold")],
            glass: true,
            make: |_| Box::new(Quote),
        },
        Def {
            id: "info.word",
            label: "Word of the day",
            blurb: "A new word, its meaning and use",
            icon: "📖",
            category: "info",
            sizes: MSL,
            styles: &[("card", "Glass"), ("paper", "Paper")],
            glass: true,
            make: |_| Box::new(Word),
        },
        Def {
            id: "info.fact",
            label: "Random fact",
            blurb: "Something surprising, every day",
            icon: "💡",
            category: "info",
            sizes: MSL,
            styles: &[("card", "Glass"), ("bubble", "Bubble")],
            glass: true,
            make: |_| Box::new(Fact),
        },
        Def {
            id: "info.country",
            label: "Country of the day",
            blurb: "A flag and a few facts",
            icon: "🌐",
            category: "info",
            sizes: MSL,
            styles: &[("flag", "Flag"), ("card", "Facts")],
            glass: true,
            make: |_| Box::new(Country),
        },
        Def {
            id: "info.holiday",
            label: "Holiday countdown",
            blurb: "Days until the next big day",
            icon: "🎄",
            category: "info",
            sizes: SML,
            styles: &[("big", "Big number"), ("ring", "Ring")],
            glass: true,
            make: |_| Box::new(Holiday),
        },
        Def {
            id: "info.moon",
            label: "Moon phase",
            blurb: "Tonight's moon and the week ahead",
            icon: "🌙",
            category: "info",
            sizes: ALL,
            styles: &[],
            glass: true,
            make: |_| Box::new(Moon),
        },
    ]
}
