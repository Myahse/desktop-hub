//! Time widgets (native): clocks, timers, countdowns, calendars, the sun and the moon.
//! Same ids and looks as the old web library (`src/widgets/library/time.tsx`), so saved
//! layouts map 1:1. LockClock is the stateless example; Analog shows looks + settings;
//! Timer/Stopwatch/Pomodoro show saved state and controls.

use crate::native_desk::kit::*;
use crate::native_desk::weather;
use chrono::{DateTime, Datelike, Duration as CDur, Local, NaiveDate, NaiveDateTime, Timelike, Utc};
use serde_json::{json, Value};
use std::f32::consts::{PI, TAU};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

const ACCENT: Col = (255, 159, 10, 1.0);
const TODAY_RED: Col = (255, 69, 58, 1.0);
const TRACK: Col = (255, 255, 255, 0.16);
const GO: Col = (48, 209, 88, 1.0);
const STOP: Col = (255, 69, 58, 1.0);
const DAY_MS: i64 = 86_400_000;
/// "Hours: 24 / 12" chips in the settings strip.
const H24: u32 = SETTINGS_IDS + 90;
const H12: u32 = SETTINGS_IDS + 91;
const S: u32 = SETTINGS_IDS;

// —— The lock-screen clock: tall, thin, see-through digits; the date small on top ——

/// Monoline digit shapes in a 40×100 box (the same as the old web clock).
const DIGITS: [&str; 10] = [
    "M20 5C9 5 7 14 7 24V76C7 86 9 95 20 95C31 95 33 86 33 76V24C33 14 31 5 20 5Z",
    "M11 16L23 5V95",
    "M8 22C8 11 13 5 20 5C28 5 32 11 32 21C32 36 25 47 8 95H33",
    "M8 15C10 8 14 5 20 5C28 5 32 11 32 23C32 37 27 46 17 46C29 46 33 57 33 73C33 88 28 95 20 95C13 95 9 91 7 84",
    "M26 95V5L7 68H34",
    "M31 5H10L8 45C11 42 15 41 20 41C29 41 33 50 33 68C33 86 28 95 20 95C13 95 9 91 7 84",
    "M30 11C27 7 24 5 20 5C11 5 7 16 7 40V76C7 89 11 95 20 95C29 95 33 89 33 74C33 58 29 49 20 49C13 49 9 54 7 61",
    "M7 5H33L15 95",
    "M20 46C11 46 8 38 8 25C8 12 12 5 20 5C28 5 32 12 32 25C32 38 29 46 20 46C10 46 7 56 7 72C7 88 11 95 20 95C29 95 33 88 33 72C33 56 30 46 20 46Z",
    "M10 89C13 93 16 95 20 95C29 95 33 84 33 60V24C33 11 29 5 20 5C11 5 7 11 7 26C7 42 11 51 20 51C27 51 31 46 33 39",
];

pub fn digit_svg(d: usize, stroke: Col) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 100"><path d="{}" fill="none" stroke="rgb({},{},{})" stroke-opacity="{}" stroke-width="6.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
        DIGITS[d % 10],
        stroke.0,
        stroke.1,
        stroke.2,
        stroke.3
    )
}

struct LockClock;

impl Widget for LockClock {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now;
        let date = now.format("%A, %B %-d").to_string();
        let ds = (cx.h * 0.13).clamp(13.0, 22.0);
        cx.text(&date, r(0.0, 0.0, cx.w, ds * 1.4), ds, 500, Al::Center, (255, 255, 255, 0.92));
        // digits taller than the box, like the reference (they may run past its bottom)
        let dh = (cx.h * 1.18).max(80.0);
        let dw = dh * 0.4;
        let colon_w = dh * 0.14;
        let s = format!("{:02}{:02}", now.hour(), now.minute());
        let total = dw * 4.0 + colon_w + dh * 0.03 * 4.0;
        let mut x = (cx.w - total) / 2.0;
        let y = ds * 1.25;
        let ink: Col = (255, 255, 255, 0.62);
        for (i, ch) in s.chars().enumerate() {
            if i == 2 {
                let cxm = x + colon_w / 2.0;
                cx.circle(cxm, y + dh * 0.4, dh * 0.036, ink);
                cx.circle(cxm, y + dh * 0.62, dh * 0.036, ink);
                x += colon_w + dh * 0.03;
            }
            let d = ch.to_digit(10).unwrap_or(0) as usize;
            cx.svg(&digit_svg(d, ink), r(x, y, dw, dh));
            x += dw + dh * 0.03;
        }
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// —— Analog clock: classic, minimal, neon; optional time zone ——

struct Analog;

impl Widget for Analog {
    fn paint(&mut self, cx: &mut Cx) {
        let zone = cx.opt("zone");
        let (h, m, s) = zone_hms(cx, &zone);
        let size = cx.w.min(cx.h);
        let (ccx, ccy, rad) = (cx.w / 2.0, cx.h / 2.0, size / 2.0 - 2.0);
        let neon = cx.style == "neon";
        let minimal = cx.style == "minimal";
        let hand: Col = if neon { (124, 249, 255, 1.0) } else { WHITE };
        let accent: Col = if neon { (255, 79, 216, 1.0) } else { (255, 159, 10, 1.0) };
        if !minimal {
            cx.circle(ccx, ccy, rad, (255, 255, 255, 0.06));
            cx.ring_line(ccx, ccy, rad, if neon { alpha(hand, 0.8) } else { (255, 255, 255, 0.25) }, 1.0);
        }
        for i in 0..12 {
            let long = i % 3 == 0;
            if minimal && !long {
                continue;
            }
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            let (r1, r2) = (rad * if long { 0.76 } else { 0.84 }, rad * 0.92);
            let col = if neon { accent } else { (255, 255, 255, 0.75) };
            cx.line(ccx + a.sin() * r1, ccy - a.cos() * r1, ccx + a.sin() * r2, ccy - a.cos() * r2, col, if long { 2.4 } else { 1.2 });
        }
        let hand_at = |turn: f32, len: f32| (ccx + (turn * std::f32::consts::TAU).sin() * len, ccy - (turn * std::f32::consts::TAU).cos() * len);
        let (hx, hy) = hand_at(((h % 12) as f32 + m as f32 / 60.0) / 12.0, rad * 0.5);
        cx.line(ccx, ccy, hx, hy, hand, (rad * 0.075).max(2.5));
        let (mx, my) = hand_at((m as f32 + s as f32 / 60.0) / 60.0, rad * 0.75);
        cx.line(ccx, ccy, mx, my, hand, (rad * 0.05).max(1.8));
        if !minimal {
            let (sx, sy) = hand_at(s as f32 / 60.0, rad * 0.82);
            cx.line(ccx, ccy, sx, sy, accent, 1.2);
        }
        cx.circle(ccx, ccy, (rad * 0.055).max(2.5), accent);
        cx.settings(&[(SETTINGS_IDS, "Time zone", zone, "e.g. Asia/Tokyo")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Char(SETTINGS_IDS, ch) = ev {
            let mut z = act.opts.get("zone").and_then(|v| v.as_str()).unwrap_or("").to_string();
            z.push(ch);
            act.set_opt("zone", Value::String(z));
        } else if let Ev::Key(SETTINGS_IDS, 8) = ev {
            let mut z = act.opts.get("zone").and_then(|v| v.as_str()).unwrap_or("").to_string();
            z.pop();
            act.set_opt("zone", Value::String(z));
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == SETTINGS_IDS
    }
}

/// Hours, minutes, seconds now — locally, or in a time zone ("Asia/Tokyo", "Tokyo Standard Time", "UTC+2").
pub fn zone_hms(cx: &Cx, zone: &str) -> (u32, u32, u32) {
    if !zone.trim().is_empty() {
        if let Some(off) = zone_offset(zone) {
            let t = zoned(cx.now, off);
            return (t.hour(), t.minute(), t.second());
        }
    }
    (cx.now.hour(), cx.now.minute(), cx.now.second())
}

// —— Time zones (IANA names mapped to Windows ones; no tz database needed) ——

const IANA: &[(&str, &str)] = &[
    ("America/New_York", "Eastern Standard Time"),
    ("America/Toronto", "Eastern Standard Time"),
    ("America/Detroit", "Eastern Standard Time"),
    ("America/Chicago", "Central Standard Time"),
    ("America/Denver", "Mountain Standard Time"),
    ("America/Phoenix", "US Mountain Standard Time"),
    ("America/Los_Angeles", "Pacific Standard Time"),
    ("America/Vancouver", "Pacific Standard Time"),
    ("America/Anchorage", "Alaskan Standard Time"),
    ("Pacific/Honolulu", "Hawaiian Standard Time"),
    ("America/Halifax", "Atlantic Standard Time"),
    ("America/Mexico_City", "Central Standard Time (Mexico)"),
    ("America/Bogota", "SA Pacific Standard Time"),
    ("America/Lima", "SA Pacific Standard Time"),
    ("America/Caracas", "Venezuela Standard Time"),
    ("America/Santiago", "Pacific SA Standard Time"),
    ("America/Sao_Paulo", "E. South America Standard Time"),
    ("America/Argentina/Buenos_Aires", "Argentina Standard Time"),
    ("America/Buenos_Aires", "Argentina Standard Time"),
    ("Atlantic/Reykjavik", "Greenwich Standard Time"),
    ("Europe/London", "GMT Standard Time"),
    ("Europe/Dublin", "GMT Standard Time"),
    ("Europe/Lisbon", "GMT Standard Time"),
    ("Europe/Paris", "Romance Standard Time"),
    ("Europe/Madrid", "Romance Standard Time"),
    ("Europe/Brussels", "Romance Standard Time"),
    ("Europe/Copenhagen", "Romance Standard Time"),
    ("Europe/Amsterdam", "W. Europe Standard Time"),
    ("Europe/Berlin", "W. Europe Standard Time"),
    ("Europe/Rome", "W. Europe Standard Time"),
    ("Europe/Zurich", "W. Europe Standard Time"),
    ("Europe/Vienna", "W. Europe Standard Time"),
    ("Europe/Stockholm", "W. Europe Standard Time"),
    ("Europe/Oslo", "W. Europe Standard Time"),
    ("Europe/Warsaw", "Central European Standard Time"),
    ("Europe/Prague", "Central Europe Standard Time"),
    ("Europe/Budapest", "Central Europe Standard Time"),
    ("Europe/Athens", "GTB Standard Time"),
    ("Europe/Bucharest", "GTB Standard Time"),
    ("Europe/Helsinki", "FLE Standard Time"),
    ("Europe/Kiev", "FLE Standard Time"),
    ("Europe/Kyiv", "FLE Standard Time"),
    ("Europe/Istanbul", "Turkey Standard Time"),
    ("Europe/Moscow", "Russian Standard Time"),
    ("Africa/Cairo", "Egypt Standard Time"),
    ("Africa/Johannesburg", "South Africa Standard Time"),
    ("Africa/Lagos", "W. Central Africa Standard Time"),
    ("Africa/Nairobi", "E. Africa Standard Time"),
    ("Africa/Casablanca", "Morocco Standard Time"),
    ("Asia/Jerusalem", "Israel Standard Time"),
    ("Asia/Dubai", "Arabian Standard Time"),
    ("Asia/Riyadh", "Arab Standard Time"),
    ("Asia/Tehran", "Iran Standard Time"),
    ("Asia/Karachi", "Pakistan Standard Time"),
    ("Asia/Kolkata", "India Standard Time"),
    ("Asia/Calcutta", "India Standard Time"),
    ("Asia/Kathmandu", "Nepal Standard Time"),
    ("Asia/Dhaka", "Bangladesh Standard Time"),
    ("Asia/Bangkok", "SE Asia Standard Time"),
    ("Asia/Jakarta", "SE Asia Standard Time"),
    ("Asia/Ho_Chi_Minh", "SE Asia Standard Time"),
    ("Asia/Singapore", "Singapore Standard Time"),
    ("Asia/Kuala_Lumpur", "Singapore Standard Time"),
    ("Asia/Manila", "Singapore Standard Time"),
    ("Asia/Hong_Kong", "China Standard Time"),
    ("Asia/Shanghai", "China Standard Time"),
    ("Asia/Taipei", "Taipei Standard Time"),
    ("Asia/Seoul", "Korea Standard Time"),
    ("Asia/Tokyo", "Tokyo Standard Time"),
    ("Australia/Perth", "W. Australia Standard Time"),
    ("Australia/Adelaide", "Cen. Australia Standard Time"),
    ("Australia/Darwin", "AUS Central Standard Time"),
    ("Australia/Brisbane", "E. Australia Standard Time"),
    ("Australia/Sydney", "AUS Eastern Standard Time"),
    ("Australia/Melbourne", "AUS Eastern Standard Time"),
    ("Pacific/Auckland", "New Zealand Standard Time"),
];

/// The Windows zone key for a zone name: an IANA name, a city ("Tokyo"), or a Windows key as is.
fn zone_key(z: &str) -> String {
    if let Some((_, win)) = IANA.iter().find(|(iana, _)| iana.eq_ignore_ascii_case(z)) {
        return win.to_string();
    }
    let city = z.rsplit('/').next().unwrap_or(z).replace('_', " ").to_lowercase();
    if let Some((_, win)) = IANA.iter().find(|(iana, _)| iana.rsplit('/').next().unwrap_or(iana).replace('_', " ").to_lowercase() == city) {
        return win.to_string();
    }
    z.to_string()
}

/// Minutes ahead of UTC in `zone` ("" or "local" = this PC), or None if unknown.
pub fn zone_offset(zone: &str) -> Option<i32> {
    let z = zone.trim();
    if z.is_empty() || z.eq_ignore_ascii_case("local") || z.eq_ignore_ascii_case("here") {
        return Some(Local::now().offset().local_minus_utc() / 60);
    }
    let up = z.to_uppercase();
    if up == "UTC" || up == "GMT" || up == "Z" {
        return Some(0);
    }
    if let Some(rest) = up.strip_prefix("UTC").or_else(|| up.strip_prefix("GMT")) {
        let rest = rest.trim();
        let (sign, num) = if let Some(n) = rest.strip_prefix('+') {
            (1, n)
        } else if let Some(n) = rest.strip_prefix('-') {
            (-1, n)
        } else {
            return None;
        };
        let (hh, mm) = num.split_once(':').unwrap_or((num, "0"));
        let v = hh.trim().parse::<i32>().ok()? * 60 + mm.trim().parse::<i32>().ok()?;
        return Some(sign * v);
    }
    let (h, m) = crate::native_bar::live::zone_hm(&zone_key(z))?;
    let u = Utc::now();
    let mut d = h as i32 * 60 + m as i32 - (u.hour() * 60 + u.minute()) as i32;
    while d < -720 {
        d += 1440;
    }
    while d >= 840 {
        d -= 1440;
    }
    Some(((d as f32 / 15.0).round() * 15.0) as i32)
}

/// The wall time in a zone `off` minutes ahead of UTC.
fn zoned(now: DateTime<Local>, off: i32) -> NaiveDateTime {
    now.naive_utc() + CDur::minutes(off as i64)
}

/// The wall time in `zone` (local if empty/unknown).
fn time_in(now: DateTime<Local>, zone: &str) -> NaiveDateTime {
    if zone.trim().is_empty() {
        return now.naive_local();
    }
    zone_offset(zone).map(|o| zoned(now, o)).unwrap_or_else(|| now.naive_local())
}

// —— Shared helpers ——

fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

/// "mm:ss" or "h:mm:ss" (rounded up, like a timer).
fn clock_dur(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    let (h, m) = (s / 3600, (s % 3600) / 60);
    if h > 0 {
        format!("{h}:{m:02}:{:02}", s % 60)
    } else {
        format!("{m:02}:{:02}", s % 60)
    }
}

/// "3d 4h", else "4h 12m" / "12m 05s".
fn long_dur(ms: i64) -> String {
    let ms = ms.max(0);
    let d = ms / DAY_MS;
    if d > 0 {
        format!("{d}d {}h", (ms % DAY_MS) / 3_600_000)
    } else {
        dur(ms / 1000)
    }
}

/// "25m", "1h 30m", "45s".
fn short_dur(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    match (h, m, sec) {
        (0, 0, s) => format!("{s}s"),
        (0, m, 0) => format!("{m}m"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, 0, _) => format!("{h}h"),
        (h, m, _) => format!("{h}h {m}m"),
    }
}

/// ("HH:MM" or "h:MM", "ss", "AM"/"PM"/"").
fn hm_parts(h: u32, m: u32, s: u32, h12: bool) -> (String, String, &'static str) {
    if !h12 {
        return (format!("{h:02}:{m:02}"), format!("{s:02}"), "");
    }
    let hh = if h % 12 == 0 { 12 } else { h % 12 };
    (format!("{hh}:{m:02}"), format!("{s:02}"), if h < 12 { "AM" } else { "PM" })
}

fn fmt_min(min: i32, h12: bool) -> String {
    let (a, _, p) = hm_parts((min / 60) as u32, (min % 60) as u32, 0, h12);
    if p.is_empty() {
        a
    } else {
        format!("{a} {p}")
    }
}

/// "HH:MM" at the start of `s` → (minutes since midnight, bytes used).
fn parse_hm_len(s: &str) -> Option<(i32, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && i < 2 && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= b.len() || !matches!(b[i], b':' | b'.' | b'h') {
        return None;
    }
    let mm = s.get(i + 1..i + 3)?;
    if !mm.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let h: i32 = s[..i].parse().ok()?;
    let m: i32 = mm.parse().ok()?;
    (h < 24 && m < 60).then_some((h * 60 + m, i + 3))
}

fn parse_hm(s: &str) -> Option<i32> {
    parse_hm_len(s.trim()).map(|x| x.0)
}

/// "2027-01-01" or "2027-01-01 18:30" → local date-time.
fn parse_date(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    let (d, t) = match s.find([' ', 'T']) {
        Some(i) => (&s[..i], Some(s[i + 1..].trim())),
        None => (s, None),
    };
    let mut it = d.split('-');
    let y: i32 = it.next()?.trim().parse().ok()?;
    let mo: u32 = it.next()?.trim().parse().ok()?;
    let da: u32 = it.next()?.trim().parse().ok()?;
    if y < 1000 {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(y, mo, da)?;
    let min = t.and_then(parse_hm).unwrap_or(0);
    date.and_hms_opt((min / 60) as u32, (min % 60) as u32, 0)
}

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).or_else(|| NaiveDate::from_ymd_opt(y, m, 28)).unwrap_or_default()
}

fn first_of_next(y: i32, m: u32) -> NaiveDate {
    if m == 12 {
        ymd(y + 1, 1, 1)
    } else {
        ymd(y, m + 1, 1)
    }
}

fn at_min(d: NaiveDate, min: i32) -> NaiveDateTime {
    d.and_hms_opt((min / 60).clamp(0, 23) as u32, (min % 60).clamp(0, 59) as u32, 0).unwrap_or_default()
}

fn days_in_year(y: i32) -> i64 {
    (ymd(y + 1, 1, 1) - ymd(y, 1, 1)).num_days()
}

/// A setting as text (strings and numbers).
fn ostr(opts: &Value, key: &str) -> Option<String> {
    match opts.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn onum(opts: &Value, key: &str, def: i64) -> i64 {
    ostr(opts, key).and_then(|s| s.trim().parse::<f64>().ok()).filter(|v| *v > 0.0).map(|v| v as i64).unwrap_or(def)
}

fn notify(app: &tauri::AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Text-field typing for settings `map` (id → option key, default shown when unset).
fn edit_opts(ev: &Ev, act: &mut Act, map: &[(u32, &str, &str)], digits: bool) -> bool {
    let (id, ch) = match ev {
        Ev::Char(id, ch) => (*id, Some(*ch)),
        Ev::Key(id, 8) => (*id, None),
        Ev::Key(_, 13) | Ev::Key(_, 27) => {
            act.focus(None);
            return true;
        }
        _ => return false,
    };
    let Some((_, key, def)) = map.iter().find(|(i, _, _)| *i == id) else { return false };
    let mut v = ostr(act.opts, key).unwrap_or_else(|| def.to_string());
    match ch {
        None => {
            v.pop();
        }
        Some(c) if c.is_control() || (digits && !c.is_ascii_digit()) => return true,
        Some(c) => v.push(c),
    }
    act.set_opt(key, Value::String(v));
    true
}

fn hours_click(ev: &Ev, act: &mut Act) -> bool {
    match ev {
        Ev::Click(id) if *id == H24 => act.set_opt("hours", json!("24")),
        Ev::Click(id) if *id == H12 => act.set_opt("hours", json!("12")),
        _ => return false,
    }
    true
}

/// A settings row: a text field, or the 24/12-hour choice.
enum F<'a> {
    T(u32, &'a str, String, &'a str),
    Hours(bool),
}

/// The edit-mode settings strip (like `cx.settings`, plus the hours choice; rows shrink to fit).
fn strip(cx: &mut Cx, fields: &[F]) {
    if !cx.edit || cx.preview || fields.is_empty() {
        return;
    }
    let n = fields.len() as f32;
    let row = ((cx.h - 6.0) / n - 4.0).clamp(15.0, 24.0);
    let h = n * (row + 4.0) + 4.0;
    let top = (cx.h - h).max(0.0);
    cx.fill(r(-6.0, top - 2.0, cx.w + 12.0, cx.h - top + 8.0), 10.0, (12, 12, 16, 0.9));
    let lw = (cx.w * 0.3).min(92.0);
    for (i, f) in fields.iter().enumerate() {
        let y = top + 2.0 + i as f32 * (row + 4.0);
        match f {
            F::T(id, label, value, ph) => {
                cx.text(label, r(2.0, y, lw, row), 11.0, 600, Al::Left, DIM);
                cx.field(*id, r(lw + 6.0, y, cx.w - lw - 8.0, row), value, ph);
            }
            F::Hours(h12) => {
                cx.text("Hours", r(2.0, y, lw, row), 11.0, 600, Al::Left, DIM);
                let cw = ((cx.w - lw - 14.0) / 2.0).min(84.0);
                chip(cx, H24, r(lw + 6.0, y, cw, row), "24-hour", !h12);
                chip(cx, H12, r(lw + 12.0 + cw, y, cw, row), "12-hour", *h12);
            }
        }
    }
}

/// A small pill chip; `on` is white with dark text.
fn chip(cx: &mut Cx, id: u32, a: D2D_RECT_F, label: &str, on: bool) -> bool {
    let hov = cx.hit(id, a);
    let h = a.bottom - a.top;
    let bg = if on {
        (255, 255, 255, 0.9)
    } else if hov {
        (255, 255, 255, 0.26)
    } else {
        (255, 255, 255, 0.14)
    };
    cx.fill(a, h / 2.0, bg);
    cx.text(label, a, (h * 0.52).min(12.0), 600, Al::Center, if on { (17, 17, 17, 1.0) } else { WHITE });
    hov
}

/// A button: plain, the blue accent, or a colour of its own.
struct Btn {
    id: u32,
    label: String,
    bg: Option<Col>,
    accent: bool,
}

fn btn(id: u32, label: &str, bg: Option<Col>, accent: bool) -> Btn {
    Btn { id, label: label.to_string(), bg, accent }
}

fn pill(cx: &mut Cx, b: &Btn, a: D2D_RECT_F) {
    match b.bg {
        Some(col) => {
            let hov = cx.hit(b.id, a);
            let pressed = cx.is_pressed(b.id);
            let h = a.bottom - a.top;
            cx.fill(a, h / 2.0, if pressed { alpha(col, 0.7) } else if hov { shade(col, 1.12) } else { col });
            cx.text(&b.label, a, (h * 0.45).min(13.0), 600, Al::Center, WHITE);
        }
        None => {
            cx.button(b.id, a, &b.label, b.accent);
        }
    }
}

/// A row of buttons sharing `area`.
fn controls(cx: &mut Cx, area: D2D_RECT_F, btns: &[Btn]) {
    if btns.is_empty() {
        return;
    }
    let n = btns.len() as f32;
    let gap = 6.0;
    let bw = (area.right - area.left - gap * (n - 1.0)) / n;
    for (i, b) in btns.iter().enumerate() {
        pill(cx, b, r(area.left + i as f32 * (bw + gap), area.top, bw, area.bottom - area.top));
    }
}

/// A progress ring `d` across centred on (x, y); `k` is the stroke as a share of `d`.
fn dial(cx: &mut Cx, x: f32, y: f32, d: f32, value: f32, col: Col, k: f32) {
    let sw = (d * k).max(2.0);
    cx.ring(x, y, d / 2.0 - sw / 2.0, sw, value, col, TRACK);
}

/// Text runs that share a baseline: (text, size, weight, colour).
type Part<'a> = (&'a str, f32, u32, Col);

fn run_w(cx: &mut Cx, parts: &[Part]) -> f32 {
    parts.iter().map(|p| cx.text_w(p.0, p.1, p.2)).sum()
}

fn run(cx: &mut Cx, parts: &[Part], mut x: f32, base: f32) {
    for p in parts {
        let w = cx.text_w(p.0, p.1, p.2);
        cx.text(p.0, r(x, base - p.1 * 1.08, w + 3.0, p.1 * 1.34), p.1, p.2, Al::Left, p.3);
        x += w;
    }
}

/// The size (≤ `max`) at which runs made by `mk` fit `width`.
fn fit_run<'a>(cx: &mut Cx, mk: &dyn Fn(f32) -> Vec<Part<'a>>, max: f32, width: f32) -> f32 {
    let w = run_w(cx, &mk(max)).max(1.0);
    if w <= width {
        max
    } else {
        (max * width / w).max(6.0)
    }
}

/// Greedy word wrap.
fn wrap(cx: &mut Cx, text: &str, size: f32, weight: u32, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && cx.text_w(&cand, size, weight) > width {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Lines of (text, size, weight, colour) stacked and centred vertically in the box's `x..x+w`.
fn stack(cx: &mut Cx, lines: &[(String, f32, u32, Col)], x: f32, w: f32, al: Al) {
    let total: f32 = lines.iter().map(|l| l.1 * 1.3).sum();
    let mut y = ((cx.h - total) / 2.0).max(0.0);
    for (s, size, weight, col) in lines {
        cx.text(s, r(x, y, w, size * 1.3), *size, *weight, al, *col);
        y += size * 1.3;
    }
}

// —— World clock ——

const DEFAULT_CITIES: &str = "New York=America/New_York, London=Europe/London, Dubai=Asia/Dubai, Tokyo=Asia/Tokyo";

fn parse_cities(raw: &str) -> Vec<(String, String)> {
    raw.split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((n, z)) => (n.trim().to_string(), if z.trim().is_empty() { n.trim().to_string() } else { z.trim().to_string() }),
            None => (p.to_string(), p.to_string()),
        })
        .collect()
}

struct WorldClock;

impl Widget for WorldClock {
    fn paint(&mut self, cx: &mut Cx) {
        let raw = cx.opt("cities");
        let cities = parse_cities(if raw.trim().is_empty() { DEFAULT_CITIES } else { &raw });
        let max = match cx.size {
            "small" => 2,
            "medium" => 4,
            _ => 8,
        };
        let shown: Vec<_> = cities.into_iter().take(max).collect();
        let top = cx.title("World clock", None);
        let (w, h) = (cx.w, cx.h - top);
        let local_day = cx.now.date_naive();
        if shown.is_empty() {
            cx.text("Edit to add cities", r(0.0, top, w, h), 12.0, 500, Al::Center, DIM);
        } else if cx.style == "analog" {
            let n = shown.len() as f32;
            let colw = w / n;
            let d = (colw - 10.0).min(h - 18.0).max(16.0);
            for (i, (name, zone)) in shown.iter().enumerate() {
                let t = time_in(cx.now, zone);
                let (hh, mm) = (t.hour(), t.minute());
                let night = !(6..19).contains(&hh);
                let ccx = colw * (i as f32 + 0.5);
                let ccy = top + (h - 16.0 - d) / 2.0 + d / 2.0;
                let rad = d / 2.0;
                cx.circle(ccx, ccy, rad, if night { (0, 0, 0, 0.35) } else { (255, 255, 255, 0.92) });
                cx.ring_line(ccx, ccy, rad, (255, 255, 255, 0.3), 1.0);
                let ink: Col = if night { WHITE } else { (20, 20, 24, 1.0) };
                let ha = ((hh % 12) as f32 + mm as f32 / 60.0) / 12.0 * TAU;
                let ma = mm as f32 / 60.0 * TAU;
                cx.line(ccx, ccy, ccx + ha.sin() * rad * 0.5, ccy - ha.cos() * rad * 0.5, ink, (d * 0.065).max(1.8));
                cx.line(ccx, ccy, ccx + ma.sin() * rad * 0.78, ccy - ma.cos() * rad * 0.78, ink, (d * 0.04).max(1.2));
                cx.circle(ccx, ccy, (d * 0.05).max(1.5), ACCENT);
                cx.text(name, r(colw * i as f32 + 2.0, ccy + rad + 2.0, colw - 4.0, 15.0), 11.0, 500, Al::Center, DIM);
            }
        } else {
            let n = shown.len();
            let two_cols = w >= 280.0 && (n as f32) * 34.0 > h && n > 2;
            let cols = if two_cols { 2 } else { 1 };
            let per = n.div_ceil(cols);
            let rh = (h / per as f32).min(40.0);
            let colw = w / cols as f32;
            for (i, (name, zone)) in shown.iter().enumerate() {
                let (c, row) = (i / per, i % per);
                let x = c as f32 * colw + if c > 0 { 8.0 } else { 0.0 };
                let cw = colw - if cols > 1 { 8.0 } else { 0.0 };
                let y = top + row as f32 * rh;
                let t = time_in(cx.now, zone);
                let night = !(6..19).contains(&t.hour());
                let diff = (t.date() - local_day).num_days();
                let tag = match diff {
                    0 => "Today",
                    d if d > 0 => "Tomorrow",
                    _ => "Yesterday",
                };
                let tsize = (rh * 0.48).clamp(12.0, 18.0);
                let time = format!("{:02}:{:02}", t.hour(), t.minute());
                let tw = cx.text_w(&time, tsize, 600) + 4.0;
                cx.emoji(if night { "🌙" } else { "☀️" }, x + 8.0, y + rh / 2.0, 11.0);
                let nx = x + 22.0;
                let nw = cw - 22.0 - tw - 4.0;
                if rh >= 30.0 {
                    cx.text(name, r(nx, y + rh / 2.0 - 15.0, nw, 16.0), 13.0, 600, Al::Left, WHITE);
                    cx.text(tag, r(nx, y + rh / 2.0, nw, 14.0), 11.0, 400, Al::Left, DIM);
                } else {
                    cx.text(name, r(nx, y, nw, rh), 12.5, 600, Al::Left, WHITE);
                }
                cx.text(&time, r(x + cw - tw, y, tw, rh), tsize, 600, Al::Right, WHITE);
            }
        }
        let shown_raw = if raw.is_empty() && cx.opts.get("cities").is_none() { DEFAULT_CITIES.to_string() } else { raw };
        strip(cx, &[F::T(S, "Cities", shown_raw, "Name=Zone, …")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        edit_opts(&ev, act, &[(S, "cities", DEFAULT_CITIES)], false);
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// —— Digital clock ——

struct Digital;

impl Widget for Digital {
    fn paint(&mut self, cx: &mut Cx) {
        let zone = cx.opt("zone");
        let h12 = cx.opt("hours") == "12";
        let label = cx.opt("label");
        let t = time_in(cx.now, &zone);
        let (main, sec, ampm) = hm_parts(t.hour(), t.minute(), t.second(), h12);
        let sec = format!(":{sec}");
        let ampm = if ampm.is_empty() { String::new() } else { format!(" {ampm}") };
        let (w, h) = (cx.w, cx.h);
        let thin: u32 = 250;
        let soft = alpha(WHITE, 0.7);
        if cx.style == "date" {
            let wd = t.format("%A").to_string();
            let full = t.format("%B %-d, %Y").to_string();
            let mk = |s: f32| { vec![(main.as_str(), s, thin, WHITE), (ampm.as_str(), s * 0.3, 600, soft)] };
            if w >= 260.0 {
                let side_w = (w * 0.4).min(190.0);
                let s = fit_run(cx, &mk, (h * 0.62).min(120.0), w - side_w - w * 0.08);
                let tw = run_w(cx, &mk(s));
                run(cx, &mk(s), 0.0, h / 2.0 + s * 0.36);
                let lx = tw + w * 0.04;
                cx.fill(r(lx, h / 2.0 - s * 0.42, 1.0, s * 0.84), 0.5, alpha(WHITE, 0.25));
                let sx = lx + w * 0.04;
                let wds = (h * 0.16).clamp(12.0, 26.0);
                let subs = (h * 0.11).clamp(10.0, 15.0);
                let mut lines = vec![(wd, wds, 650, ACCENT), (full, subs, 400, DIM)];
                if !label.is_empty() {
                    lines.push((label.clone(), subs, 400, DIM));
                }
                stack(cx, &lines, sx, w - sx, Al::Left);
            } else {
                let wds = (h * 0.13).clamp(11.0, 16.0);
                let s = fit_run(cx, &mk, (h * 0.46).min(100.0), w * 0.96);
                let tw = run_w(cx, &mk(s));
                let block = s * 0.74 + 6.0 + wds * 1.3;
                let top = (h - block) / 2.0;
                run(cx, &mk(s), (w - tw) / 2.0, top + s * 0.74);
                cx.text(&wd, r(0.0, top + s * 0.74 + 6.0, w, wds * 1.3), wds, 650, Al::Center, ACCENT);
            }
        } else {
            let secs = cx.style == "seconds";
            let mk = |s: f32| {
                let mut v = vec![(main.as_str(), s, thin, WHITE)];
                if secs {
                    v.push((sec.as_str(), s * 0.55, thin, alpha(WHITE, 0.6)));
                }
                v.push((ampm.as_str(), s * 0.3, 600, soft));
                v
            };
            let show_date = h >= 64.0;
            let ds = (h * 0.12).clamp(11.0, 17.0);
            let date = if label.is_empty() { t.format("%A, %B %-d").to_string() } else { label.clone() };
            let s = fit_run(cx, &mk, (h * if show_date { 0.6 } else { 0.8 }).min(150.0), w * 0.96);
            let tw = run_w(cx, &mk(s));
            let block = s * 0.74 + if show_date { s * 0.14 + ds * 1.3 } else { 0.0 };
            let top = (h - block) / 2.0;
            let base = top + s * 0.74;
            run(cx, &mk(s), (w - tw) / 2.0, base);
            if show_date {
                cx.text(&date, r(0.0, base + s * 0.14, w, ds * 1.3), ds, 500, Al::Center, DIM);
            }
        }
        strip(cx, &[F::Hours(h12), F::T(S, "Zone", zone, "e.g. Europe/Paris"), F::T(S + 1, "Caption", label, "e.g. Home")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if !hours_click(&ev, act) {
            edit_opts(&ev, act, &[(S, "zone", ""), (S + 1, "label", "")], false);
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S || id == S + 1
    }
}

// —— Flip clock ——

fn flip_card(cx: &mut Cx, x: f32, y: f32, f: f32, d: &str, glass: bool) {
    let (cw, ch, rad) = (0.72 * f, 1.12 * f, 0.12 * f);
    let a = r(x, y, cw, ch);
    if glass {
        cx.fill_v(a, rad, (255, 255, 255, 0.2), (255, 255, 255, 0.13));
        cx.outline(a, rad, (255, 255, 255, 0.18), 1.0);
    } else {
        cx.fill_v(a, rad, (50, 50, 56, 1.0), (24, 24, 28, 1.0));
    }
    cx.text(d, r(x, y - f * 0.04, cw, ch), 0.86 * f, 650, Al::Center, (244, 244, 246, 1.0));
    cx.fill(r(x, y + ch / 2.0 - 0.5, cw, 1.0), 0.0, if glass { (255, 255, 255, 0.22) } else { (0, 0, 0, 0.55) });
}

struct Flip;

impl Widget for Flip {
    fn paint(&mut self, cx: &mut Cx) {
        let h12 = cx.opt("hours") == "12";
        let (h, m, s) = (cx.now.hour(), cx.now.minute(), cx.now.second());
        let hh = if h12 { format!("{:02}", if h % 12 == 0 { 12 } else { h % 12 }) } else { format!("{h:02}") };
        let mm = format!("{m:02}");
        let ss = format!("{s:02}");
        let glass = cx.style == "glass";
        let (w, bh) = (cx.w, cx.h);
        let wide = w > 400.0;
        let tall = bh > 150.0;
        let mut f = if tall {
            (bh * 0.48).min(if wide { w * 0.15 } else { w * 0.2 }).min(120.0)
        } else if wide {
            (bh * 0.5).min(w * 0.15)
        } else {
            (bh * 0.56).min(w * 0.2)
        };
        let group = |f: f32| 0.72 * f * 2.0 + 0.06 * f;
        let width = |f: f32| group(f) * 2.0 + 0.1 * f * 2.0 + 0.28 * f + if wide { 0.14 * f + group(0.55 * f) } else { 0.0 };
        if width(f) > w * 0.98 {
            f *= w * 0.98 / width(f);
        }
        let ds = (bh * 0.08).clamp(10.0, 15.0);
        let block = 1.12 * f + if tall { 8.0 + ds * 1.35 } else { 0.0 };
        let y = (bh - block) / 2.0;
        let mut x = (w - width(f)) / 2.0;
        let d = |s: &str, i: usize| s.chars().nth(i).map(|c| c.to_string()).unwrap_or_default();
        flip_card(cx, x, y, f, &d(&hh, 0), glass);
        flip_card(cx, x + 0.78 * f, y, f, &d(&hh, 1), glass);
        x += group(f) + 0.1 * f;
        let cc = x + 0.14 * f;
        cx.circle(cc, y + 1.12 * f * 0.36, f * 0.055, alpha(WHITE, 0.7));
        cx.circle(cc, y + 1.12 * f * 0.64, f * 0.055, alpha(WHITE, 0.7));
        x += 0.28 * f + 0.1 * f;
        flip_card(cx, x, y, f, &d(&mm, 0), glass);
        flip_card(cx, x + 0.78 * f, y, f, &d(&mm, 1), glass);
        x += group(f);
        if wide {
            let sf = 0.55 * f;
            x += 0.14 * f;
            let sy = y + 1.12 * f - 1.12 * sf;
            flip_card(cx, x, sy, sf, &d(&ss, 0), glass);
            flip_card(cx, x + 0.78 * sf, sy, sf, &d(&ss, 1), glass);
        }
        if tall {
            let pre = if h12 { if h < 12 { "AM · " } else { "PM · " } } else { "" };
            let date = format!("{pre}{}", cx.now.format("%A, %b %-d"));
            cx.text(&date, r(0.0, y + 1.12 * f + 8.0, w, ds * 1.35), ds, 500, Al::Center, DIM);
        }
        strip(cx, &[F::Hours(h12)]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        hours_click(&ev, act);
    }
}

// —— Word clock ——

const WORD_GRID: [&str; 10] = ["ITLISASAMPM", "ACQUARTERDC", "TWENTYFIVEX", "HALFSTENFTO", "PASTERUNINE", "ONESIXTHREE", "FOURFIVETWO", "EIGHTELEVEN", "SEVENTWELVE", "TENSEOCLOCK"];
const HOUR_POS: [(usize, usize, usize); 12] = [(8, 5, 6), (5, 0, 3), (6, 8, 3), (5, 6, 5), (6, 0, 4), (6, 4, 4), (5, 3, 3), (8, 0, 5), (7, 0, 5), (4, 7, 4), (9, 0, 3), (7, 5, 6)];
const HOUR_NAMES: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];

fn word_pos(k: &str) -> (usize, usize, usize) {
    match k {
        "IT" => (0, 0, 2),
        "IS" => (0, 3, 2),
        "A" => (1, 0, 1),
        "QUARTER" => (1, 2, 7),
        "TWENTY" => (2, 0, 6),
        "FIVE_M" => (2, 6, 4),
        "HALF" => (3, 0, 4),
        "TEN_M" => (3, 5, 3),
        "TO" => (3, 9, 2),
        "PAST" => (4, 0, 4),
        _ => (9, 5, 6),
    }
}

fn min_words(r: u32) -> (&'static [&'static str], &'static str) {
    match r {
        5 => (&["FIVE_M", "PAST"], "five past"),
        10 => (&["TEN_M", "PAST"], "ten past"),
        15 => (&["A", "QUARTER", "PAST"], "quarter past"),
        20 => (&["TWENTY", "PAST"], "twenty past"),
        25 => (&["TWENTY", "FIVE_M", "PAST"], "twenty-five past"),
        30 => (&["HALF", "PAST"], "half past"),
        35 => (&["TWENTY", "FIVE_M", "TO"], "twenty-five to"),
        40 => (&["TWENTY", "TO"], "twenty to"),
        45 => (&["A", "QUARTER", "TO"], "quarter to"),
        50 => (&["TEN_M", "TO"], "ten to"),
        55 => (&["FIVE_M", "TO"], "five to"),
        _ => (&["OCLOCK"], "o'clock"),
    }
}

struct WordClock;

impl Widget for WordClock {
    fn paint(&mut self, cx: &mut Cx) {
        let (mut rr, mut h) = ((((cx.now.minute() as f32 + cx.now.second() as f32 / 60.0) / 5.0).round() * 5.0) as u32, cx.now.hour());
        if rr == 60 {
            rr = 0;
            h += 1;
        }
        let hour = ((if rr > 30 { h + 1 } else { h }) % 12) as usize;
        let (keys, text) = min_words(rr);
        let (w, bh) = (cx.w, cx.h);
        if cx.style == "grid" && bh > 150.0 {
            let mut lit = [[false; 11]; 10];
            let mut mark = |(row, col, len): (usize, usize, usize)| {
                for i in 0..len {
                    lit[row][(col + i).min(10)] = true;
                }
            };
            mark(word_pos("IT"));
            mark(word_pos("IS"));
            for k in keys {
                mark(word_pos(k));
            }
            mark(HOUR_POS[hour]);
            let (cw, ch) = (w / 11.0, bh / 10.0);
            let fs = (ch * 0.62).min(cw * 0.72);
            for (ri, row) in WORD_GRID.iter().enumerate() {
                for (ci, c) in row.chars().enumerate() {
                    let on = lit[ri][ci];
                    let a = r(ci as f32 * cw, ri as f32 * ch, cw, ch);
                    let s = c.to_string();
                    if on {
                        cx.text(&s, a, fs * 1.04, 700, Al::Center, (255, 255, 255, 0.35));
                    }
                    cx.text(&s, a, fs, if on { 700 } else { 500 }, Al::Center, if on { WHITE } else { (255, 255, 255, 0.16) });
                }
            }
            return;
        }
        let name = HOUR_NAMES[hour].to_uppercase();
        let segs: Vec<(String, bool)> = if rr == 0 {
            vec![("It's".into(), false), (name, true), ("o'clock".into(), false)]
        } else {
            vec![(format!("It's {text}"), false), (name, true)]
        };
        let mut fs = (bh * 0.22).min(40.0);
        let mut lines: Vec<(String, f32, u32, Col)>;
        loop {
            lines = Vec::new();
            for (s, bold) in &segs {
                let (size, weight) = if *bold { (fs * 1.15, 700) } else { (fs, 300) };
                for l in wrap(cx, s, size, weight, w) {
                    lines.push((l, size, weight, WHITE));
                }
            }
            let total: f32 = lines.iter().map(|l| l.1 * 1.3).sum();
            let widest = lines.iter().map(|l| (l.0.clone(), l.1, l.2)).map(|(s, z, wt)| cx.text_w(&s, z, wt)).fold(0.0, f32::max);
            if (total <= bh && widest <= w) || fs <= 8.0 {
                break;
            }
            fs = (fs * 0.92).max(8.0);
        }
        stack(cx, &lines, 0.0, w, Al::Center);
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// —— Binary clock ——

fn bit(cx: &mut Cx, x: f32, y: f32, b: f32, on: bool) {
    if on {
        cx.circle(x, y, b * 0.8, (255, 179, 64, 0.22));
        cx.circle(x, y, b / 2.0, (255, 179, 64, 1.0));
    } else {
        cx.circle(x, y, b / 2.0, (255, 255, 255, 0.14));
    }
}

struct Binary;

impl Widget for Binary {
    fn paint(&mut self, cx: &mut Cx) {
        let (h, m, s) = (cx.now.hour(), cx.now.minute(), cx.now.second());
        let (w, bh) = (cx.w, cx.h);
        if cx.style == "rows" {
            let b = (bh / 4.8).min(w / 12.6).min(26.0);
            let gap = b * 0.45;
            let row_h = b * 1.5;
            let total_w = b * 1.4 + 6.0 * b + 5.0 * gap + b * 2.6;
            let x0 = (w - total_w) / 2.0;
            let y0 = (bh - row_h * 3.0) / 2.0;
            for (i, (k, v)) in [("H", h), ("M", m), ("S", s)].iter().enumerate() {
                let cy = y0 + row_h * (i as f32 + 0.5);
                cx.text(k, r(x0, cy - b, b * 1.2, b * 2.0), b * 0.75, 700, Al::Left, DIM);
                for (j, bv) in [32u32, 16, 8, 4, 2, 1].iter().enumerate() {
                    bit(cx, x0 + b * 1.4 + j as f32 * (b + gap) + b / 2.0, cy, b, v & bv != 0);
                }
                cx.text(&format!("{v:02}"), r(x0 + total_w - b * 2.2, cy - b, b * 2.2, b * 2.0), b * 0.8, 600, Al::Right, WHITE);
            }
            return;
        }
        let digits: Vec<u32> = format!("{h:02}{m:02}{s:02}").chars().map(|c| c.to_digit(10).unwrap_or(0)).collect();
        let bits_for = [2usize, 4, 3, 4, 3, 4];
        let b = (bh / 6.8).min(w / 9.8).min(26.0);
        let gap = b * 0.45;
        let extra = b * 0.55;
        let vgap = b * 0.35;
        let total_w = 6.0 * b + 5.0 * gap + 2.0 * extra;
        let col_h = 4.0 * b + 3.0 * vgap + vgap + b * 1.1;
        let mut x = (w - total_w) / 2.0;
        let y0 = (bh - col_h) / 2.0;
        for (i, d) in digits.iter().enumerate() {
            for (bi, bv) in [8u32, 4, 2, 1].iter().enumerate() {
                if bi < 4 - bits_for[i] {
                    continue;
                }
                bit(cx, x + b / 2.0, y0 + bi as f32 * (b + vgap) + b / 2.0, b, d & bv != 0);
            }
            cx.text(&d.to_string(), r(x - b * 0.3, y0 + 4.0 * (b + vgap), b * 1.6, b * 1.1), b * 0.8, 600, Al::Center, DIM);
            x += b + gap;
            if i % 2 == 1 && i < 5 {
                x += extra;
            }
        }
    }
}

// —— Timer / Pomodoro: the ring layout they share ——

/// Dial with the time inside, then name, status, an extra row and controls beside it.
#[allow(clippy::too_many_arguments)]
fn ring_lay(cx: &mut Cx, frac: f32, col: Col, big: &str, name: &str, status: &str, status_col: Col, extra: &dyn Fn(&mut Cx, D2D_RECT_F), btns: &[Btn]) {
    let (w, h) = (cx.w, cx.h);
    if w < 220.0 {
        // small: the dial alone; clicking it starts/pauses
        let d = h.min(w);
        let (ccx, ccy) = (w / 2.0, h / 2.0);
        dial(cx, ccx, ccy, d, frac, col, 0.08);
        if let Some(b) = btns.first() {
            if cx.hit(b.id, r(ccx - d / 2.0, ccy - d / 2.0, d, d)) {
                cx.circle(ccx, ccy, d / 2.0 - d * 0.08, (255, 255, 255, 0.06));
            }
        }
        let fs = cx.fit(big, d * 0.66, d * 0.22, 500);
        cx.text(big, r(0.0, ccy - fs * 0.78, w, fs * 1.34), fs, 500, Al::Center, WHITE);
        let ss = (d * 0.1).clamp(9.0, 12.0);
        cx.text(status, r(ccx - d * 0.34, ccy + fs * 0.5, d * 0.68, ss * 1.3), ss, 500, Al::Center, status_col);
        return;
    }
    let d = h.min(w * 0.42);
    let (ccx, ccy) = (d / 2.0, h / 2.0);
    dial(cx, ccx, ccy, d, frac, col, 0.08);
    let fs = cx.fit(big, d * 0.66, d * 0.22, 500);
    cx.text(big, r(0.0, ccy - fs * 0.67, d, fs * 1.34), fs, 500, Al::Center, WHITE);
    let sx = d + 14.0;
    let sw = w - sx;
    let show_extra = h >= 96.0;
    let total = 18.0 + 16.0 + if show_extra { 26.0 } else { 0.0 } + 8.0 + 26.0;
    let mut y = ((h - total) / 2.0).max(0.0);
    cx.text(name, r(sx, y, sw, 18.0), 14.0, 650, Al::Left, WHITE);
    y += 18.0;
    cx.text(status, r(sx, y, sw, 16.0), 12.0, 500, Al::Left, status_col);
    y += 16.0;
    if show_extra {
        extra(cx, r(sx, y + 4.0, sw, 20.0));
        y += 26.0;
    }
    let keep = if sw < 160.0 { 2 } else { 3 };
    controls(cx, r(sx, y + 8.0, sw, 26.0), &btns[..btns.len().min(keep)]);
}

// —— Timer ——

const TIMER_PRESETS: [i64; 4] = [1, 5, 10, 25];

#[derive(Clone, Copy)]
struct TimerSt {
    total: i64,
    left: i64,
    end_at: Option<i64>,
    done: bool,
}

struct Timer {
    st: TimerSt,
}

impl Timer {
    fn make(v: Value) -> Self {
        let total = v.get("total").and_then(|x| x.as_i64()).filter(|t| *t > 0).unwrap_or(300_000);
        Timer {
            st: TimerSt {
                total,
                left: v.get("left").and_then(|x| x.as_i64()).unwrap_or(total),
                end_at: v.get("endAt").and_then(|x| x.as_i64()),
                done: v.get("done").and_then(|x| x.as_bool()).unwrap_or(false),
            },
        }
    }
    fn json(&self) -> Value {
        json!({ "total": self.st.total, "left": self.st.left, "endAt": self.st.end_at, "done": self.st.done })
    }
}

impl Widget for Timer {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now.timestamp_millis();
        let name = { let n = cx.opt("name"); if n.trim().is_empty() { "Timer".to_string() } else { n } };
        if !cx.preview {
            if let Some(e) = self.st.end_at.filter(|e| now >= *e) {
                self.st = TimerSt { end_at: None, left: 0, done: true, ..self.st };
                if now - e < 60_000 {
                    notify(cx.app, &format!("{name} done"), &format!("{} is up.", short_dur(self.st.total)));
                }
            }
        }
        let st = self.st;
        let running = st.end_at.is_some() && !cx.preview;
        let left = if cx.preview { 14 * 60_000 + 32_000 } else if let Some(e) = st.end_at { (e - now).max(0) } else { st.left };
        let total = if cx.preview { 25 * 60_000 } else { st.total };
        let frac = if total > 0 { left as f32 / total as f32 } else { 0.0 };
        let shown_running = cx.preview || running;
        let done = st.done && !cx.preview;
        let status = if done { "Done!".to_string() } else if shown_running { format!("of {}", short_dur(total)) } else { "Paused".to_string() };
        let status_col = if done { ACCENT } else { DIM };
        let toggle = if shown_running { "Pause" } else if st.left > 0 && st.left < st.total { "Resume" } else { "Start" };
        let btns = [btn(1, toggle, None, !shown_running), btn(2, "Reset", None, false), btn(3, "+1m", None, false)];
        let presets = move |cx: &mut Cx, a: D2D_RECT_F| {
            let n = TIMER_PRESETS.len() as f32;
            let cw = ((a.right - a.left - 4.0 * (n - 1.0)) / n).min(44.0);
            for (i, p) in TIMER_PRESETS.iter().enumerate() {
                chip(cx, 10 + i as u32, r(a.left + i as f32 * (cw + 4.0), a.top, cw, a.bottom - a.top), &format!("{p}m"), total == p * 60_000);
            }
        };
        let big = clock_dur(left);
        if cx.style == "bar" {
            let (w, h) = (cx.w, cx.h);
            cx.text(&name, r(0.0, 0.0, w * 0.6, 18.0), 13.0, 650, Al::Left, WHITE);
            cx.text(&status, r(0.0, 0.0, w, 18.0), 12.0, 500, Al::Right, status_col);
            let foot = 26.0;
            let big_h = (h - 18.0 - foot - 6.0 - 16.0).max(14.0);
            let fs = cx.fit(&big, w, big_h * 0.95, 300);
            cx.text(&big, r(0.0, 20.0, w, big_h), fs, 300, Al::Left, WHITE);
            let by = 20.0 + big_h + 2.0;
            cx.bar(r(0.0, by, w, 6.0), frac, ACCENT, TRACK);
            let fy = h - foot;
            if w >= 260.0 {
                let pw = (w * 0.42).min(190.0);
                presets(cx, r(0.0, fy + 3.0, pw, foot - 6.0));
                controls(cx, r(pw + 10.0, fy, w - pw - 10.0, foot), &btns[..if w - pw > 200.0 { 3 } else { 2 }]);
            } else {
                controls(cx, r(0.0, fy, w, foot), &btns[..2]);
            }
        } else {
            ring_lay(cx, frac, ACCENT, &big, &name, &status, status_col, &presets, &btns);
        }
        let n = cx.opt("name");
        strip(cx, &[F::T(S, "Name", n, "Timer"), F::T(S + 1, "Minutes", (st.total / 60_000).to_string(), "5")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let now = now_ms();
        let st = &mut self.st;
        match &ev {
            Ev::Click(1) => {
                if let Some(e) = st.end_at {
                    st.left = (e - now).max(0);
                    st.end_at = None;
                } else {
                    let l = if st.left > 0 { st.left } else { st.total };
                    st.done = false;
                    st.left = l;
                    st.end_at = Some(now + l);
                }
            }
            Ev::Click(2) => {
                st.left = st.total;
                st.end_at = None;
                st.done = false;
            }
            Ev::Click(3) => {
                st.total += 60_000;
                if let Some(e) = st.end_at {
                    st.end_at = Some(e + 60_000);
                } else {
                    st.left += 60_000;
                    st.done = false;
                }
            }
            Ev::Click(id) if (10..14).contains(id) => {
                let m = TIMER_PRESETS[(*id - 10) as usize] * 60_000;
                *st = TimerSt { total: m, left: m, end_at: None, done: false };
            }
            Ev::Char(id, c) if *id == S + 1 => {
                let Some(d) = c.to_digit(10) else { return };
                let mins = ((st.total / 60_000) * 10 + d as i64).clamp(1, 24 * 60);
                *st = TimerSt { total: mins * 60_000, left: mins * 60_000, end_at: None, done: false };
            }
            Ev::Key(id, 8) if *id == S + 1 => {
                let mins = (st.total / 60_000 / 10).max(1);
                *st = TimerSt { total: mins * 60_000, left: mins * 60_000, end_at: None, done: false };
            }
            _ => {
                edit_opts(&ev, act, &[(S, "name", "")], false);
                return;
            }
        }
        act.save(self.json());
    }
    fn interval_ms(&self) -> u32 {
        if self.st.end_at.is_some() {
            250
        } else {
            1000
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S || id == S + 1
    }
}

// —— Stopwatch ——

struct Stopwatch {
    start: Option<i64>,
    acc: i64,
    laps: Vec<i64>,
}

fn sw_fmt(ms: i64) -> String {
    let t = ms.max(0) / 100;
    let tenth = t % 10;
    let s = t / 10;
    let (h, m) = (s / 3600, (s % 3600) / 60);
    if h > 0 {
        format!("{h}:{m:02}:{:02}.{tenth}", s % 60)
    } else {
        format!("{m:02}:{:02}.{tenth}", s % 60)
    }
}

impl Widget for Stopwatch {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now.timestamp_millis().max(now_ms());
        let sample = [182_400i64, 371_900, 560_200];
        let (start, acc, laps): (Option<i64>, i64, &[i64]) = if cx.preview { (None, 754_300, &sample) } else { (self.start, self.acc, &self.laps) };
        let elapsed = acc + start.map(|s| now - s).unwrap_or(0);
        let running = cx.preview || start.is_some();
        let toggle = if running { "Stop" } else if elapsed > 0 { "Resume" } else { "Start" };
        let btns = [btn(1, toggle, Some(if running { STOP } else { GO }), false), btn(2, if running { "Lap" } else { "Reset" }, None, false)];
        let (w, h) = (cx.w, cx.h);
        let with_laps = cx.style == "laps" && w >= 250.0;
        let mw = if with_laps { w * 0.56 } else { w };
        let big = sw_fmt(elapsed);
        let ctrl_h = 26.0;
        let fs = cx.fit(&big, mw * 0.96, ((h - ctrl_h - 10.0) * 0.8).min(72.0), 300);
        let block = fs * 1.2 + 10.0 + ctrl_h;
        let y = (h - block) / 2.0;
        cx.text(&big, r(0.0, y, mw, fs * 1.2), fs, 300, Al::Center, WHITE);
        let cw = (mw * 0.9).min(220.0);
        controls(cx, r((mw - cw) / 2.0, y + fs * 1.2 + 10.0, cw, ctrl_h), &btns);
        if with_laps {
            let lx = mw + 10.0;
            let lw = w - lx;
            cx.fill(r(mw + 2.0, 4.0, 1.0, h - 8.0), 0.0, alpha(WHITE, 0.15));
            if laps.is_empty() {
                cx.text("Laps show here", r(lx, 0.0, lw, h), 12.0, 500, Al::Center, DIM);
            } else {
                let splits: Vec<i64> = laps.iter().enumerate().map(|(i, t)| t - if i > 0 { laps[i - 1] } else { 0 }).collect();
                let (best, worst) = if splits.len() > 1 { (*splits.iter().min().unwrap_or(&0), *splits.iter().max().unwrap_or(&0)) } else { (-1, -1) };
                let rh = 18.0;
                let fit = ((h / rh) as usize).max(1);
                for (row, i) in (0..laps.len()).rev().take(fit).enumerate() {
                    let yy = row as f32 * rh + (h - fit.min(laps.len()) as f32 * rh).max(0.0) / 2.0;
                    let col = if splits[i] == best { GO } else if splits[i] == worst { STOP } else { WHITE };
                    cx.text(&format!("Lap {}", i + 1), r(lx, yy, lw, rh), 12.0, 500, Al::Left, DIM);
                    cx.text(&sw_fmt(splits[i]), r(lx, yy, lw, rh), 12.5, 600, Al::Right, col);
                }
            }
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let now = now_ms();
        match ev {
            Ev::Click(1) => match self.start {
                Some(s) => {
                    self.acc += now - s;
                    self.start = None;
                }
                None => self.start = Some(now),
            },
            Ev::Click(2) => match self.start {
                Some(s) => {
                    self.laps.push(self.acc + now - s);
                    if self.laps.len() > 99 {
                        self.laps.remove(0);
                    }
                }
                None => {
                    self.acc = 0;
                    self.laps.clear();
                }
            },
            _ => return,
        }
        act.save(json!({ "start": self.start, "acc": self.acc, "laps": self.laps }));
    }
    fn interval_ms(&self) -> u32 {
        if self.start.is_some() {
            100
        } else {
            1000
        }
    }
}

// —— Countdown ——

struct Countdown;

impl Widget for Countdown {
    fn paint(&mut self, cx: &mut Cx) {
        let nowl = cx.now.naive_local();
        let set = parse_date(&cx.opt("date"));
        let title_opt = cx.opt("title");
        let (target, title) = match set.filter(|_| !cx.preview) {
            Some(t) => (t, if title_opt.is_empty() { "Countdown".to_string() } else { title_opt.clone() }),
            None => (at_min(ymd(nowl.year() + 1, 1, 1), 0), if title_opt.is_empty() { "New Year".to_string() } else { title_opt.clone() }),
        };
        let diff = (target - nowl).num_milliseconds();
        let past = diff < 0;
        let abs = diff.abs();
        let (days, hrs, mins, secs) = (abs / DAY_MS, (abs % DAY_MS) / 3_600_000, (abs % 3_600_000) / 60_000, (abs % 60_000) / 1000);
        let when = if target.year() == nowl.year() { target.format("%a, %b %-d").to_string() } else { target.format("%a, %b %-d, %Y").to_string() };
        let hint = set.is_none() && !cx.preview && !cx.edit;
        let (w, h) = (cx.w, cx.h);
        if cx.style == "full" {
            let top = 20.0;
            cx.text(&title, r(0.0, 0.0, w * 0.6, 18.0), 13.0, 650, Al::Left, WHITE);
            cx.text(&format!("{}{when}", if past { "since " } else { "" }), r(w * 0.6, 0.0, w * 0.4, 18.0), 11.0, 500, Al::Right, DIM);
            let hint_h = if hint && h > 120.0 { 16.0 } else { 0.0 };
            let bh = (h - top - 4.0 - hint_h).min(110.0);
            let gap = 6.0;
            let bw = (w - gap * 3.0) / 4.0;
            let by = top + 4.0 + (h - top - 4.0 - hint_h - bh) / 2.0;
            let items = [(days.to_string(), "days"), (format!("{hrs:02}"), "hours"), (format!("{mins:02}"), "min"), (format!("{secs:02}"), "sec")];
            for (i, (v, k)) in items.iter().enumerate() {
                let x = i as f32 * (bw + gap);
                cx.fill(r(x, by, bw, bh), 10.0, (255, 255, 255, 0.1));
                let us = (bh * 0.16).clamp(9.0, 12.0);
                let ns = cx.fit(v, bw - 8.0, bh * 0.5, 650);
                cx.text(v, r(x, by + bh * 0.08, bw, bh * 0.62), ns, 650, Al::Center, WHITE);
                cx.text(k, r(x, by + bh * 0.66, bw, bh * 0.28), us, 500, Al::Center, DIM);
            }
            if hint_h > 0.0 {
                cx.text("Edit to set your own date", r(0.0, h - 15.0, w, 15.0), 10.0, 500, Al::Right, FAINT);
            }
        } else {
            let unit = format!("{} {}", if days == 1 { "day" } else { "days" }, if past { "since" } else { "until" });
            let sub = format!("{when} · {hrs:02}:{mins:02}:{secs:02}");
            let ds = days.to_string();
            if w >= 200.0 {
                let bs = cx.fit(&ds, w * 0.42, h * 0.72, 700);
                let bw = cx.text_w(&ds, bs, 700) + 4.0;
                cx.text(&ds, r(0.0, 0.0, bw, h), bs, 700, Al::Left, WHITE);
                let x = bw + 12.0;
                let mut lines = vec![(unit, 12.0, 600, ACCENT), (title.clone(), 16.0, 650, WHITE), (sub, 11.0, 500, DIM)];
                if hint && h >= 84.0 {
                    lines.push(("Edit to set your own date".to_string(), 10.0, 500, FAINT));
                }
                stack(cx, &lines, x, w - x, Al::Left);
            } else {
                let bs = cx.fit(&ds, w * 0.6, h * 0.46, 700);
                let bw = cx.text_w(&ds, bs, 700) + 4.0;
                cx.text(&ds, r(0.0, 0.0, bw, h * 0.5), bs, 700, Al::Left, WHITE);
                cx.text(&unit, r(bw + 6.0, 0.0, w - bw - 6.0, h * 0.5), 11.0, 600, Al::Left, ACCENT);
                cx.text(&title, r(0.0, h * 0.5, w, 18.0), 13.0, 650, Al::Left, WHITE);
                if h >= 90.0 {
                    cx.text(&sub, r(0.0, h * 0.5 + 18.0, w, 15.0), 10.0, 500, Al::Left, DIM);
                }
            }
        }
        let date = cx.opt("date");
        strip(cx, &[F::T(S, "Event", title_opt, "e.g. Holidays"), F::T(S + 1, "Date", date, "2027-07-14 09:00")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        edit_opts(&ev, act, &[(S, "title", ""), (S + 1, "date", "")], false);
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S || id == S + 1
    }
}

// —— Alarms ——

const DEFAULT_ALARMS: &str = "07:00 Wake up, 12:30 Lunch, 18:00 Go home";

struct Alarm {
    id: String,
    min: i32,
    label: String,
}

fn parse_alarms(raw: &str) -> Vec<Alarm> {
    let mut v: Vec<Alarm> = raw
        .split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            let (min, used) = parse_hm_len(p)?;
            let label = p[used..].trim();
            let label = if label.is_empty() { "Alarm" } else { label };
            Some(Alarm { id: format!("{min}-{label}"), min, label: label.to_string() })
        })
        .collect();
    v.sort_by_key(|a| a.min);
    v
}

fn alarms_raw(opts: &Value) -> String {
    ostr(opts, "alarms").unwrap_or_else(|| DEFAULT_ALARMS.to_string())
}

struct Alarms {
    off: Vec<String>,
    fired: String,
}

impl Alarms {
    fn json(&self) -> Value {
        json!({ "off": self.off, "fired": self.fired })
    }
}

impl Widget for Alarms {
    fn paint(&mut self, cx: &mut Cx) {
        let raw = alarms_raw(cx.opts);
        let alarms = parse_alarms(&raw);
        let h12 = cx.opt("hours") == "12";
        let now = cx.now;
        let now_min = (now.hour() * 60 + now.minute()) as i32;
        let preview = cx.preview;
        let off = self.off.clone();
        let enabled = |a: &Alarm| preview || !off.contains(&a.id);
        let on: Vec<&Alarm> = alarms.iter().filter(|a| enabled(a)).collect();
        let ringing = if preview { None } else { on.iter().find(|a| a.min == now_min).copied() };
        if let Some(a) = ringing {
            let key = format!("{}|{}", now.date_naive(), a.id);
            if self.fired != key {
                self.fired = key;
                notify(cx.app, &format!("⏰ {}", a.label), &format!("It's {}", fmt_min(now_min, h12)));
            }
        }
        let until = |min: i32| {
            let mut d = (min - now_min) as i64 * 60_000 - now.second() as i64 * 1000;
            if d <= 0 {
                d += DAY_MS;
            }
            d
        };
        let next = on.iter().min_by_key(|a| until(a.min)).copied();
        let (w, h) = (cx.w, cx.h);
        if cx.style == "list" {
            let right = next.map(|n| format!("next in {}", long_dur(until(n.min))));
            let top = cx.title("Alarms", right.as_deref());
            if alarms.is_empty() {
                cx.text("Edit to add alarms", r(0.0, top, w, h - top), 12.0, 500, Al::Center, DIM);
            }
            let rh = ((h - top) / alarms.len().max(1) as f32).clamp(18.0, 30.0);
            let fit = ((h - top) / rh).floor() as usize;
            let tw = if h12 { 72.0 } else { 50.0 };
            for (i, a) in alarms.iter().take(fit).enumerate() {
                let y = top + i as f32 * rh;
                let en = enabled(a);
                let k = if en { 1.0 } else { 0.45 };
                cx.text(&fmt_min(a.min, h12), r(0.0, y, tw, rh), (rh * 0.55).min(15.0), 600, Al::Left, alpha(WHITE, k));
                cx.text(&a.label, r(tw + 4.0, y, w - tw - 44.0, rh), 12.0, 500, Al::Left, alpha(DIM, k));
                // switch
                let sh = (rh * 0.66).min(18.0);
                let sw = sh * 1.66;
                let sa = r(w - sw, y + (rh - sh) / 2.0, sw, sh);
                cx.hit(100 + i as u32, sa);
                cx.fill(sa, sh / 2.0, if en { (52, 199, 89, 1.0) } else { (255, 255, 255, 0.22) });
                let kx = if en { sa.right - sh / 2.0 } else { sa.left + sh / 2.0 };
                cx.circle(kx, y + rh / 2.0, sh / 2.0 - 2.0, WHITE);
            }
        } else if let Some(n) = next {
            let es = (h * 0.24).clamp(14.0, 34.0);
            cx.emoji(if ringing.is_some() { "🔔" } else { "⏰" }, es, h / 2.0, es);
            let x = es * 2.0 + 6.0;
            let iw = w - x;
            let big = fmt_min(n.min, h12);
            let bs = cx.fit(&big, iw, (h * 0.36).min(48.0), 300);
            let label = match ringing {
                Some(r) => format!("{} — now!", r.label),
                None => n.label.clone(),
            };
            let sub = format!("{} · {} on", if ringing.is_some() { "Ringing".to_string() } else { format!("in {}", long_dur(until(n.min))) }, on.len());
            let mut lines = vec![(big, bs, 300, WHITE), (label, 13.0, 600, if ringing.is_some() { ACCENT } else { WHITE })];
            if h >= 80.0 {
                lines.push((sub, 11.0, 500, DIM));
            }
            stack(cx, &lines, x, iw, Al::Left);
        } else {
            cx.text("No alarms on", r(0.0, 0.0, w, h), 13.0, 500, Al::Center, DIM);
        }
        strip(cx, &[F::T(S, "Alarms", raw, "07:00 Wake up, …"), F::Hours(h12)]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if (100..200).contains(&id) {
                let alarms = parse_alarms(&alarms_raw(act.opts));
                if let Some(a) = alarms.get((id - 100) as usize) {
                    if let Some(p) = self.off.iter().position(|x| *x == a.id) {
                        self.off.remove(p);
                    } else {
                        self.off.push(a.id.clone());
                    }
                    act.save(self.json());
                }
                return;
            }
        }
        if !hours_click(&ev, act) {
            edit_opts(&ev, act, &[(S, "alarms", DEFAULT_ALARMS)], false);
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S
    }
}

// —— Pomodoro ——

const PHASES: [(&str, &str, Col, &str); 3] = [("focus", "Focus", (255, 107, 94, 1.0), "🍅"), ("short", "Short break", (74, 222, 128, 1.0), "☕"), ("long", "Long break", (90, 169, 255, 1.0), "🌿")];

struct Pomodoro {
    phase: usize,
    /// None = the whole phase.
    left: Option<i64>,
    end_at: Option<i64>,
    done: i64,
}

/// ([focus, short, long] in ms, rounds before a long break).
fn pomo_cfg(opts: &Value) -> ([i64; 3], i64) {
    (
        [onum(opts, "focus", 25).max(1) * 60_000, onum(opts, "short", 5).max(1) * 60_000, onum(opts, "long", 15).max(1) * 60_000],
        onum(opts, "rounds", 4).clamp(2, 8),
    )
}

impl Pomodoro {
    fn advance(&mut self, rounds: i64) {
        if self.phase == 0 {
            self.done += 1;
            self.phase = if self.done % rounds == 0 { 2 } else { 1 };
        } else {
            self.phase = 0;
        }
        self.left = None;
        self.end_at = None;
    }
    fn json(&self) -> Value {
        json!({ "phase": PHASES[self.phase].0, "left": self.left, "endAt": self.end_at, "done": self.done })
    }
}

impl Widget for Pomodoro {
    fn paint(&mut self, cx: &mut Cx) {
        let (lens, rounds) = pomo_cfg(cx.opts);
        let now = cx.now.timestamp_millis();
        if !cx.preview {
            if let Some(e) = self.end_at.filter(|e| now >= *e) {
                let was = self.phase;
                self.advance(rounds);
                if now - e < 60_000 {
                    let (t, b) = if was == 0 { ("Focus done 🍅".to_string(), format!("Time for a {}.", PHASES[self.phase].1.to_lowercase())) } else { ("Break over".to_string(), "Back to focus.".to_string()) };
                    notify(cx.app, &t, &b);
                }
            }
        }
        let (phase, done, running) = if cx.preview { (0, 2, true) } else { (self.phase, self.done, self.end_at.is_some()) };
        let len = lens[phase];
        let left = if cx.preview { 17 * 60_000 + 48_000 } else if let Some(e) = self.end_at { (e - now).max(0) } else { self.left.unwrap_or(len) };
        let (_, label, col, icon) = PHASES[phase];
        let in_round = done % rounds;
        let btns = [btn(1, if running { "Pause" } else { "Start" }, Some(col), false), btn(2, "Skip", None, false), btn(3, "Reset", None, false)];
        let dots = move |cx: &mut Cx, a: D2D_RECT_F| {
            let d = ((a.bottom - a.top) * 0.4).min(8.0);
            let cy = (a.top + a.bottom) / 2.0;
            for i in 0..rounds {
                let x = a.left + d / 2.0 + i as f32 * (d + 5.0);
                if x + d / 2.0 > a.right {
                    break;
                }
                let is_done = i < in_round || (phase == 2 && done > 0);
                let is_now = i == in_round && phase == 0;
                if is_now {
                    cx.circle(x, cy, d / 2.0, col);
                } else {
                    cx.circle(x, cy, d / 2.0, if is_done { alpha(WHITE, 0.9) } else { (255, 255, 255, 0.22) });
                }
            }
        };
        let big = clock_dur(left);
        let name = format!("{icon} {label}");
        if cx.style == "ring" {
            let status = format!("{done} done today");
            ring_lay(cx, left as f32 / len.max(1) as f32, col, &big, &name, &status, DIM, &dots, &btns);
        } else {
            let (w, h) = (cx.w, cx.h);
            let dw = (rounds as f32 * 13.0).min(w * 0.4);
            cx.text(&name, r(0.0, 0.0, w - dw - 6.0, 18.0), 13.0, 650, Al::Left, col);
            dots(cx, r(w - dw, 0.0, dw, 18.0));
            let foot = 26.0;
            let big_h = (h - 18.0 - foot - 8.0).max(14.0);
            let fs = cx.fit(&big, w, big_h * 0.95, 300);
            cx.text(&big, r(0.0, 20.0, w, big_h), fs, 300, Al::Center, WHITE);
            controls(cx, r(0.0, h - foot, w, foot), &btns[..if w >= 220.0 { 3 } else { 2 }]);
        }
        let v = |k: &str, d: i64| onum(cx.opts, k, d).to_string();
        let (f, s, l, ro) = (v("focus", 25), v("short", 5), v("long", 15), rounds.to_string());
        strip(cx, &[F::T(S, "Focus min", f, "25"), F::T(S + 1, "Short min", s, "5"), F::T(S + 2, "Long min", l, "15"), F::T(S + 3, "Rounds", ro, "4")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let (lens, rounds) = pomo_cfg(act.opts);
        let now = now_ms();
        match ev {
            Ev::Click(1) => {
                if let Some(e) = self.end_at {
                    self.left = Some((e - now).max(0));
                    self.end_at = None;
                } else {
                    let l = self.left.filter(|l| *l > 0).unwrap_or(lens[self.phase]);
                    self.end_at = Some(now + l);
                }
            }
            Ev::Click(2) => self.advance(rounds),
            Ev::Click(3) => {
                *self = Pomodoro { phase: 0, left: None, end_at: None, done: 0 };
            }
            _ => {
                edit_opts(&ev, act, &[(S, "focus", ""), (S + 1, "short", ""), (S + 2, "long", ""), (S + 3, "rounds", "")], true);
                return;
            }
        }
        act.save(self.json());
    }
    fn interval_ms(&self) -> u32 {
        if self.end_at.is_some() {
            250
        } else {
            1000
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        (S..S + 4).contains(&id)
    }
}

// —— Sunrise & sunset ——

fn sun_min(s: &str) -> Option<i32> {
    parse_hm(s.rsplit('T').next().unwrap_or(s))
}

fn len_hm(m: i32) -> String {
    let m = m.max(0);
    format!("{}h {:02}m", m / 60, m % 60)
}

struct SunTimes;

impl Widget for SunTimes {
    fn paint(&mut self, cx: &mut Cx) {
        let city = cx.opt("city");
        let wx = weather::get_or_sample(&city, cx.preview);
        let today = wx.daily.first();
        let tomorrow = wx.daily.get(1);
        let rise = today.and_then(|d| sun_min(&d.sunrise)).unwrap_or(7 * 60);
        let set = today.and_then(|d| sun_min(&d.sunset)).unwrap_or(19 * 60);
        let now_min = (cx.now.hour() * 60 + cx.now.minute()) as i32;
        let t = (now_min - rise) as f32 / (set - rise).max(1) as f32;
        let day = (0.0..=1.0).contains(&t);
        let day_len = set - rise;
        let t_rise = tomorrow.and_then(|d| sun_min(&d.sunrise));
        let t_set = tomorrow.and_then(|d| sun_min(&d.sunset));
        let delta = match (t_rise, t_set) {
            (Some(a), Some(b)) => Some(b - a - day_len),
            _ => None,
        };
        let (nk, nat) = if now_min < rise { ("Sunrise", rise) } else if now_min < set { ("Sunset", set) } else { ("Sunrise", t_rise.unwrap_or(rise) + 24 * 60) };
        let place = if cx.preview || !wx.sample { wx.place.clone() } else if city.is_empty() { "Set a city".to_string() } else { city.clone() };
        let right = format!("{nk} in {}", len_hm(nat - now_min));
        let top = cx.title(&place, Some(right.as_str()));
        let (w, h) = (cx.w, cx.h);
        let fmt = |m: i32| format!("{:02}:{:02}", m / 60, m % 60);
        if cx.style == "list" {
            let items = [
                ("🌅", fmt(rise), "Sunrise".to_string()),
                ("🌇", fmt(set), "Sunset".to_string()),
                ("⏳", len_hm(day_len), match delta {
                    None => "Daylight".to_string(),
                    Some(d) => format!("{}{}m tomorrow", if d >= 0 { "+" } else { "−" }, d.abs()),
                }),
            ];
            let cw = w / 3.0;
            let ah = h - top;
            let es = (ah * 0.2).clamp(10.0, 20.0);
            let vs = (ah * 0.2).clamp(11.0, 20.0);
            let block = es * 2.0 + 4.0 + vs * 1.3 + 14.0;
            let y = top + ((ah - block) / 2.0).max(0.0);
            for (i, (e, v, k)) in items.iter().enumerate() {
                let x = i as f32 * cw;
                cx.emoji(e, x + cw / 2.0, y + es, es);
                let fs = cx.fit(v, cw - 6.0, vs, 650);
                cx.text(v, r(x, y + es * 2.0 + 4.0, cw, vs * 1.3), fs, 650, Al::Center, WHITE);
                cx.text(k, r(x + 2.0, y + es * 2.0 + 4.0 + vs * 1.3, cw - 4.0, 14.0), 10.5, 500, Al::Center, DIM);
            }
        } else {
            let ends_h = 18.0;
            let (aw, ah) = (w, (h - top - ends_h - 2.0).max(10.0));
            let k = (aw / 200.0).min(ah / 74.0);
            let area = r((aw - 200.0 * k) / 2.0, top + ah - 74.0 * k, 200.0 * k, 74.0 * k);
            let tc = t.clamp(0.0, 1.0);
            let px = 100.0 - 90.0 * (PI * tc).cos();
            let py = 64.0 - 54.0 * (PI * tc).sin();
            let mut svg = String::from(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 74"><line x1="0" y1="64" x2="200" y2="64" stroke="white" stroke-opacity="0.25" stroke-width="1"/><path d="M10 64 A90 54 0 0 1 190 64" fill="none" stroke="white" stroke-opacity="0.35" stroke-width="1.5" stroke-dasharray="3 4"/>"#,
            );
            if day {
                svg.push_str(&format!(
                    r##"<path d="M10 64 A90 54 0 0 1 {px:.1} {py:.1}" fill="none" stroke="#ffcc4d" stroke-width="2.4" stroke-linecap="round"/><circle cx="{px:.1}" cy="{py:.1}" r="11" fill="#ffb703" fill-opacity="0.28"/><circle cx="{px:.1}" cy="{py:.1}" r="7" fill="#ffd25a"/>"##
                ));
            }
            svg.push_str("</svg>");
            cx.svg(&svg, area);
            let y = h - ends_h;
            let third = w / 3.0;
            let rise_s = format!("Sunrise {}", fmt(rise));
            let set_s = format!("Sunset {}", fmt(set));
            if w >= 240.0 {
                cx.text(&rise_s, r(0.0, y, third + 10.0, ends_h), 12.0, 600, Al::Left, WHITE);
                cx.text(&format!("{} of light", len_hm(day_len)), r(third, y, third, ends_h), 11.0, 500, Al::Center, DIM);
                cx.text(&set_s, r(third * 2.0 - 10.0, y, third + 10.0, ends_h), 12.0, 600, Al::Right, WHITE);
            } else {
                cx.text(&fmt(rise), r(0.0, y, w / 2.0, ends_h), 12.0, 600, Al::Left, WHITE);
                cx.text(&fmt(set), r(w / 2.0, y, w / 2.0, ends_h), 12.0, 600, Al::Right, WHITE);
            }
        }
        strip(cx, &[F::T(S, "City", city, "e.g. Lisbon")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        edit_opts(&ev, act, &[(S, "city", "")], false);
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// —— Moon phase ——

const SYNODIC: f64 = 29.530588853;
/// 2000-01-06 18:14 UTC, a new moon.
const NEW_MOON_REF: i64 = 947_182_440_000;
const MOON_NAMES: [&str; 8] = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"];

/// (phase 0–1, lit share, name, age in days).
fn moon_phase(ms: i64) -> (f64, f64, &'static str, f64) {
    let days = (ms - NEW_MOON_REF) as f64 / DAY_MS as f64;
    let p = ((days / SYNODIC) % 1.0 + 1.0) % 1.0;
    let illum = (1.0 - (std::f64::consts::TAU * p).cos()) / 2.0;
    (p, illum, MOON_NAMES[((p * 8.0 + 0.5).floor() as usize) % 8], p * SYNODIC)
}

fn moon_svg(p: f64) -> String {
    let rr = 46.0;
    let rx = ((std::f64::consts::TAU * p).cos().abs() * rr * 100.0).round() / 100.0;
    let waxing = p < 0.5;
    let outer = if waxing { 1 } else { 0 };
    let inner = if waxing { if p < 0.25 { 0 } else { 1 } } else if p < 0.75 { 0 } else { 1 };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="46" fill="rgb(30,32,44)" fill-opacity="0.75" stroke="white" stroke-opacity="0.14"/><path d="M50 4 A46 46 0 0 {outer} 50 96 A{rx} 46 0 0 {inner} 50 4 Z" fill="rgb(240,236,220)"/><circle cx="36" cy="38" r="6" fill="black" fill-opacity="0.07"/><circle cx="60" cy="62" r="9" fill="black" fill-opacity="0.06"/><circle cx="62" cy="34" r="4" fill="black" fill-opacity="0.06"/></svg>"#,
    )
}

struct MoonPhase;

impl Widget for MoonPhase {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now;
        let ms = now.timestamp_millis();
        let (p, illum, name, age) = moon_phase(ms);
        let until = |target: f64| ((((target - p) % 1.0) + 1.0) % 1.0 * SYNODIC * DAY_MS as f64) as i64;
        let at = |d: i64| (now + CDur::milliseconds(d)).format("%a, %b %-d").to_string();
        let mut events = vec![
            ("New moon", { let u = until(0.0); if u == 0 { (SYNODIC * DAY_MS as f64) as i64 } else { u } }),
            ("First quarter", until(0.25)),
            ("Full moon", until(0.5)),
            ("Last quarter", until(0.75)),
        ];
        events.sort_by_key(|e| e.1);
        let (w, h) = (cx.w, cx.h);
        let svg = moon_svg(p);
        if w < 200.0 {
            let d = (h - 32.0).min(w).max(20.0);
            cx.svg(&svg, r((w - d) / 2.0, 0.0, d, d));
            let (a, b) = if cx.style == "next" {
                (events[0].0.to_string(), at(events[0].1))
            } else {
                (name.to_string(), format!("{}% lit", (illum * 100.0).round()))
            };
            cx.text(&a, r(0.0, d + 1.0, w, 16.0), 12.5, 650, Al::Center, WHITE);
            cx.text(&b, r(0.0, d + 16.0, w, 14.0), 10.5, 500, Al::Center, DIM);
            return;
        }
        let d = h.min(w * 0.42);
        cx.svg(&svg, r(0.0, (h - d) / 2.0, d, d));
        let x = d + 14.0;
        let iw = w - x;
        if cx.style == "next" {
            let rh = (h / 4.0).min(24.0);
            let y0 = (h - rh * 4.0) / 2.0;
            for (i, (k, ms)) in events.iter().enumerate() {
                let y = y0 + i as f32 * rh;
                cx.text(k, r(x, y, iw * 0.55, rh), 12.5, 600, Al::Left, WHITE);
                cx.text(&at(*ms), r(x + iw * 0.5, y, iw * 0.5, rh), 11.5, 500, Al::Right, DIM);
            }
        } else {
            let mut lines = vec![
                (name.to_string(), (h * 0.16).clamp(14.0, 20.0), 650, WHITE),
                (format!("{}% lit", (illum * 100.0).round()), 13.0, 600, (255, 236, 179, 1.0)),
                (format!("Day {} of {}", age.floor() as i64 + 1, SYNODIC.round() as i64), 11.5, 500, DIM),
            ];
            if h >= 90.0 {
                lines.push((format!("Full moon {}", at(until(0.5))), 11.5, 500, DIM));
            }
            stack(cx, &lines, x, iw, Al::Left);
        }
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// —— Day / week / month / year progress ——

/// (label, share gone, colour, ms left).
fn progress_of(now: DateTime<Local>) -> [(&'static str, f32, Col, i64); 4] {
    let n = now.naive_local();
    let d = n.date();
    let d0 = at_min(d, 0);
    let w0 = d0 - CDur::days(d.weekday().num_days_from_monday() as i64);
    let m0 = at_min(ymd(d.year(), d.month(), 1), 0);
    let m1 = at_min(first_of_next(d.year(), d.month()), 0);
    let y0 = at_min(ymd(d.year(), 1, 1), 0);
    let y1 = at_min(ymd(d.year() + 1, 1, 1), 0);
    let part = |a: NaiveDateTime, b: NaiveDateTime| ((n - a).num_milliseconds() as f64 / (b - a).num_milliseconds().max(1) as f64) as f32;
    let left = |b: NaiveDateTime| (b - n).num_milliseconds();
    [
        ("Day", part(d0, d0 + CDur::days(1)), (255, 210, 90, 1.0), left(d0 + CDur::days(1))),
        ("Week", part(w0, w0 + CDur::days(7)), (74, 222, 128, 1.0), left(w0 + CDur::days(7))),
        ("Month", part(m0, m1), (90, 169, 255, 1.0), left(m1)),
        ("Year", part(y0, y1), (244, 114, 182, 1.0), left(y1)),
    ]
}

struct Progress;

impl Widget for Progress {
    fn paint(&mut self, cx: &mut Cx) {
        let rows = progress_of(cx.now);
        let (w, h) = (cx.w, cx.h);
        let style = cx.style;
        match style {
            "year" => {
                let y = rows[3].1;
                let d = cx.now.date_naive();
                let doy = d.ordinal() as i64;
                let total = days_in_year(d.year());
                let ys = (h * 0.3).clamp(16.0, 44.0);
                let block = ys * 1.2 + 8.0 + 10.0 + 8.0 + 16.0;
                let top = (h - block) / 2.0;
                cx.text(&d.year().to_string(), r(0.0, top, w * 0.6, ys * 1.2), ys, 700, Al::Left, WHITE);
                cx.text(&format!("{:.1}%", y * 100.0), r(w * 0.4, top, w * 0.6, ys * 1.2), ys * 0.62, 400, Al::Right, DIM);
                let by = top + ys * 1.2 + 8.0;
                cx.fill(r(0.0, by, w, 10.0), 5.0, TRACK);
                if y > 0.0 {
                    cx.fill_h(r(0.0, by, (w * y).max(10.0), 10.0), 5.0, PURPLE, PINK);
                }
                cx.text(&format!("Day {doy} of {total} · {} days left", total - doy), r(0.0, by + 18.0, w, 16.0), 11.5, 500, Al::Left, DIM);
            }
            "rings" => {
                let (cols, rws) = if w >= 250.0 { (4, 1) } else { (2, 2) };
                let cw = w / cols as f32;
                let ch = h / rws as f32;
                let d = (cw - 10.0).min(ch - 16.0).max(16.0);
                for (i, (k, v, col, _)) in rows.iter().enumerate() {
                    let (c, rr) = (i % cols, i / cols);
                    let ccx = cw * (c as f32 + 0.5);
                    let ccy = ch * rr as f32 + (ch - d - 14.0) / 2.0 + d / 2.0;
                    dial(cx, ccx, ccy, d, *v, *col, 0.1);
                    let pct = format!("{}%", (v * 100.0).floor());
                    let fs = cx.fit(&pct, d * 0.62, d * 0.26, 650);
                    cx.text(&pct, r(ccx - d / 2.0, ccy - fs * 0.67, d, fs * 1.34), fs, 650, Al::Center, WHITE);
                    cx.text(k, r(ccx - cw / 2.0, ccy + d / 2.0 + 1.0, cw, 13.0), 10.5, 500, Al::Center, DIM);
                }
            }
            _ => {
                let rh = h / 4.0;
                let kw = if w < 200.0 { 40.0 } else { 46.0 };
                let pw = 36.0;
                let lw = if w >= 260.0 { 86.0 } else { 0.0 };
                let bt = (rh * 0.26).clamp(4.0, 8.0);
                for (i, (k, v, col, left)) in rows.iter().enumerate() {
                    let y = i as f32 * rh;
                    cx.text(k, r(0.0, y, kw, rh), 12.0, 600, Al::Left, WHITE);
                    let bx = kw + 4.0;
                    let bw = w - bx - pw - lw - 6.0;
                    cx.bar(r(bx, y + (rh - bt) / 2.0, bw, bt), *v, *col, TRACK);
                    cx.text(&format!("{}%", (v * 100.0).floor()), r(bx + bw + 4.0, y, pw, rh), 12.0, 600, Al::Right, WHITE);
                    if lw > 0.0 {
                        cx.text(&format!("{} left", long_dur(*left)), r(w - lw, y, lw, rh), 11.0, 500, Al::Right, DIM);
                    }
                }
            }
        }
    }
}

// —— Calendar: week strip / month (also the old web Calendar tile) ——

/// The next to-do/event (title, date) from the app's events.
fn next_event(cx: &Cx) -> Option<(String, NaiveDate)> {
    let today = cx.now.date_naive();
    if cx.preview {
        let wd = today.weekday().num_days_from_monday() as i64;
        return Some(("Team lunch".to_string(), today + CDur::days((4 - wd).rem_euclid(7))));
    }
    cx.data
        .events
        .iter()
        .filter(|e| !e.done)
        .filter_map(|e| {
            let mut d = NaiveDate::parse_from_str(e.occurs_on.get(..10)?, "%Y-%m-%d").ok()?;
            if e.annual {
                d = d.with_year(today.year()).unwrap_or(d);
                if d < today {
                    d = d.with_year(today.year() + 1).unwrap_or(d);
                }
            }
            (d >= today).then(|| (e.title.clone(), d))
        })
        .min_by_key(|x| x.1)
}

struct Calendar;

impl Widget for Calendar {
    fn paint(&mut self, cx: &mut Cx) {
        let today = cx.now.date_naive();
        let (w, h) = (cx.w, cx.h);
        if cx.style == "week" {
            let wd = today.weekday().num_days_from_monday() as i64;
            let monday = today - CDur::days(wd);
            let title = today.format("%B %Y").to_string();
            let top = cx.title(&title, Some(format!("Week {}", today.iso_week().week()).as_str()));
            let ev = next_event(cx);
            let ev_h = if ev.is_some() && h - top >= 70.0 { 20.0 } else { 0.0 };
            let sh = (h - top - ev_h).min(80.0);
            let cw = w / 7.0;
            for i in 0..7 {
                let d = monday + CDur::days(i);
                let x = i as f32 * cw;
                let a = r(x + 1.5, top, cw - 3.0, sh);
                let is_today = d == today;
                if is_today {
                    cx.fill(a, 10.0, TODAY_RED);
                }
                let k = if is_today { 1.0 } else if d < today { 0.45 } else { 1.0 };
                let dname = if cw < 30.0 { d.format("%a").to_string().chars().next().map(|c| c.to_string()).unwrap_or_default() } else { d.format("%a").to_string() };
                let dcol = if is_today { alpha(WHITE, 0.9) } else if i >= 5 { alpha(FAINT, k) } else { alpha(DIM, k) };
                let ns = (sh * 0.3).min(cw * 0.5).clamp(10.0, 22.0);
                cx.text(&dname, r(x, top + sh * 0.12, cw, sh * 0.3), (sh * 0.16).clamp(9.0, 12.0), 600, Al::Center, dcol);
                cx.text(&d.day().to_string(), r(x, top + sh * 0.42, cw, sh * 0.45), ns, 600, Al::Center, alpha(WHITE, k));
            }
            if let Some((t, d)) = ev.filter(|_| ev_h > 0.0) {
                let y = h - ev_h + 4.0;
                cx.circle(4.0, y + 8.0, 3.5, TODAY_RED);
                let when = format!(" · {}", d.format("%a %-d %b"));
                let ww = cx.text_w(&when, 11.0, 500) + 2.0;
                let tw = (cx.text_w(&t, 12.0, 600) + 2.0).min(w - 12.0 - ww);
                cx.text(&t, r(12.0, y, tw, 16.0), 12.0, 600, Al::Left, WHITE);
                cx.text(&when, r(12.0 + tw, y, ww, 16.0), 11.0, 500, Al::Left, DIM);
            }
            return;
        }
        // month
        let first = ymd(today.year(), today.month(), 1);
        let lead = first.weekday().num_days_from_monday() as usize;
        let count = (first_of_next(today.year(), today.month()) - first).num_days() as usize;
        let weeks = (lead + count).div_ceil(7);
        let mut gx = 0.0;
        if w >= 240.0 {
            let pw = (w * 0.34).min(150.0);
            let ns = (h * 0.42).min(pw * 0.6).min(64.0);
            let lines = vec![
                (today.format("%A").to_string(), (h * 0.12).clamp(11.0, 15.0), 650, TODAY_RED),
                (today.day().to_string(), ns, 300, WHITE),
                (today.format("%B %Y").to_string(), 11.0, 500, DIM),
            ];
            stack(cx, &lines, 0.0, pw, Al::Left);
            gx = pw + 8.0;
        }
        let gw = w - gx;
        let small_rows = h / (weeks as f32 + 1.0) < 11.0;
        let today_row = (lead + today.day() as usize - 1) / 7;
        let shown: Vec<usize> = if small_rows { vec![today_row] } else { (0..weeks).collect() };
        let rh = h / (shown.len() as f32 + 1.0);
        let cw = gw / 7.0;
        let fs = (rh * 0.6).min(cw * 0.5).clamp(8.0, 14.0);
        for (i, l) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            cx.text(l, r(gx + i as f32 * cw, 0.0, cw, rh), fs * 0.9, 650, Al::Center, FAINT);
        }
        for (ri, row) in shown.iter().enumerate() {
            let y = rh * (ri as f32 + 1.0);
            for c in 0..7 {
                let idx = row * 7 + c;
                if idx < lead || idx >= lead + count {
                    continue;
                }
                let day = (idx - lead + 1) as u32;
                let x = gx + c as f32 * cw;
                let is_today = day == today.day();
                if is_today {
                    let s = (fs * 1.75).min(rh).min(cw);
                    cx.fill(r(x + (cw - s) / 2.0, y + (rh - s) / 2.0, s, s), s / 2.0, TODAY_RED);
                }
                let col = if is_today {
                    WHITE
                } else if day < today.day() {
                    alpha(WHITE, if c >= 5 { 0.35 } else { 0.5 })
                } else if c >= 5 {
                    DIM
                } else {
                    WHITE
                };
                cx.text(&day.to_string(), r(x, y, cw, rh), fs, if is_today { 700 } else { 500 }, Al::Center, col);
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Time-zone converter ——

const DEFAULT_CONVERT: &str = "Here=local, London=Europe/London, New York=America/New_York, Tokyo=Asia/Tokyo";

struct Converter {
    offset: i32,
}

impl Widget for Converter {
    fn paint(&mut self, cx: &mut Cx) {
        let raw = cx.opt("zones");
        let zones = parse_cities(if raw.trim().is_empty() { DEFAULT_CONVERT } else { &raw });
        let off = if cx.preview { 3 } else { self.offset };
        let h12 = cx.opt("hours") == "12";
        let at = cx.now + CDur::minutes(off as i64 * 30);
        let (w, h) = (cx.w, cx.h);
        // header: title + − / shift / + controls
        let shift = if off == 0 { "Now".to_string() } else { format!("{}{}{}", if off > 0 { "+" } else { "−" }, off.abs() / 2, if off.abs() % 2 == 1 { ":30" } else { "h" }) };
        let (bh, mw, sw) = (18.0, 20.0, 44.0);
        let cw = mw * 2.0 + sw + 8.0;
        if w - cw > 70.0 {
            cx.text("TIME CONVERTER", r(0.0, 0.0, w - cw - 6.0, 16.0), 11.0, 650, Al::Left, alpha(WHITE, 0.7));
        }
        let x0 = w - cw;
        chip(cx, 1, r(x0, 0.0, mw, bh), "−", false);
        chip(cx, 2, r(x0 + mw + 4.0, 0.0, sw, bh), &shift, off == 0);
        chip(cx, 3, r(x0 + mw + sw + 8.0, 0.0, mw, bh), "+", false);
        let top = 24.0;
        cx.hit(4, r(0.0, top, w, h - top));
        let max = if cx.size == "small" { 3 } else { 8 };
        let rh = ((h - top) / zones.len().clamp(1, max) as f32).clamp(16.0, 24.0);
        let fit = (((h - top) / rh).floor() as usize).min(max);
        let local_day = at.date_naive();
        for (i, (name, zone)) in zones.iter().take(fit).enumerate() {
            let y = top + i as f32 * rh;
            let local = zone.eq_ignore_ascii_case("local");
            let t = if local { at.naive_local() } else { time_in(at, zone) };
            let hh = t.hour();
            let dot: Col = if (9..18).contains(&hh) { GREEN } else if (7..22).contains(&hh) { YELLOW } else { (255, 255, 255, 0.3) };
            cx.circle(4.0, y + rh / 2.0, 4.0, dot);
            let (main, _, ampm) = hm_parts(hh, t.minute(), 0, h12);
            let ts = (rh * 0.6).min(14.0);
            let tw = cx.text_w(&main, ts, 600) + if ampm.is_empty() { 2.0 } else { cx.text_w(ampm, ts * 0.72, 600) + 6.0 };
            let tag = match (t.date() - local_day).num_days() {
                0 => "",
                d if d > 0 => "+1 day",
                _ => "−1 day",
            };
            let gw = if tag.is_empty() { 0.0 } else { cx.text_w(tag, 10.5, 500) + 6.0 };
            cx.text(name, r(14.0, y, w - 14.0 - tw - gw - 4.0, rh), 12.5, 500, Al::Left, WHITE);
            if !tag.is_empty() {
                cx.text(tag, r(w - tw - gw, y, gw, rh), 10.5, 500, Al::Left, DIM);
            }
            let base = y + rh / 2.0 + ts * 0.36;
            let parts: Vec<Part> = if ampm.is_empty() { vec![(main.as_str(), ts, 600, WHITE)] } else { vec![(main.as_str(), ts, 600, WHITE), (" ", ts * 0.72, 600, DIM), (ampm, ts * 0.72, 600, DIM)] };
            let pw = run_w(cx, &parts);
            run(cx, &parts, w - pw, base);
        }
        let shown_raw = if raw.is_empty() && cx.opts.get("zones").is_none() { DEFAULT_CONVERT.to_string() } else { raw };
        strip(cx, &[F::T(S, "Zones", shown_raw, "Name=Zone, …"), F::Hours(h12)]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let before = self.offset;
        match ev {
            Ev::Click(1) => self.offset = (self.offset - 1).max(-48),
            Ev::Click(2) => self.offset = 0,
            Ev::Click(3) => self.offset = (self.offset + 1).min(48),
            Ev::Wheel(4, d) => self.offset = (self.offset + if d > 0.0 { 1 } else { -1 }).clamp(-48, 48),
            _ => {
                if !hours_click(&ev, act) {
                    edit_opts(&ev, act, &[(S, "zones", DEFAULT_CONVERT)], false);
                }
                return;
            }
        }
        if self.offset != before {
            act.save(json!({ "offset": self.offset }));
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S
    }
}

// —— Until the weekend ——

struct Weekend;

impl Widget for Weekend {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now.naive_local();
        let start_o = cx.opt("start");
        let end_o = cx.opt("end");
        let end_min = parse_hm(&end_o).unwrap_or(17 * 60);
        let start_min = parse_hm(&start_o).unwrap_or(9 * 60);
        let today = now.date();
        let wd = today.weekday().num_days_from_monday() as i64;
        let monday = today - CDur::days(wd);
        let fri_end = at_min(monday + CDur::days(4), end_min);
        let next_mon = at_min(monday + CDur::days(7), start_min);
        let weekend = now >= fri_end;
        let target = if weekend { next_mon } else { fri_end };
        let left = (target - now).num_milliseconds();
        let (w, h) = (cx.w, cx.h);
        if cx.style == "dots" {
            let headline = if weekend { "It's the weekend 🎉" } else if wd == 4 { "It's Friday!" } else { "Until the weekend" };
            let ls = long_dur(left);
            let lw = cx.text_w(&ls, 13.0, 650) + 4.0;
            cx.text(headline, r(0.0, 0.0, w - lw - 6.0, 18.0), 13.0, 650, Al::Left, WHITE);
            cx.text(&ls, r(w - lw, 0.0, lw, 18.0), 13.0, 650, Al::Right, ACCENT);
            let gap = 6.0;
            let dw = (w - gap * 4.0) / 5.0;
            let sub_h = if h >= 80.0 { 16.0 } else { 0.0 };
            let by = 18.0 + ((h - 18.0 - sub_h) - 24.0) / 2.0;
            for (i, d) in ["Mon", "Tue", "Wed", "Thu", "Fri"].iter().enumerate() {
                let x = i as f32 * (dw + gap);
                let s = at_min(monday + CDur::days(i as i64), start_min);
                let e = at_min(monday + CDur::days(i as i64), end_min);
                let v = if weekend { 1.0 } else { ((now - s).num_milliseconds() as f32 / (e - s).num_milliseconds().max(1) as f32).clamp(0.0, 1.0) };
                cx.bar(r(x, by, dw, 8.0), v, if weekend { GREEN } else { BLUE }, TRACK);
                cx.text(d, r(x, by + 10.0, dw, 14.0), 10.5, 500, Al::Center, DIM);
            }
            if sub_h > 0.0 {
                let sub = format!("{} {} {}", if weekend { "Back to work" } else { "Weekend starts" }, target.format("%a"), fmt_min((target.hour() * 60 + target.minute()) as i32, false));
                cx.text(&sub, r(0.0, h - sub_h, w, sub_h), 11.0, 500, Al::Left, DIM);
            }
        } else {
            let emoji = if weekend { "🏖️" } else if wd == 4 { "🥳" } else { "💼" };
            let head = if weekend { "of weekend left" } else if wd == 4 { "to go — it's Friday!" } else { "until the weekend" };
            let big = long_dur(left);
            if w >= 200.0 {
                let es = (h * 0.26).clamp(14.0, 36.0);
                cx.emoji(emoji, es, h / 2.0, es);
                let x = es * 2.0 + 8.0;
                let bs = cx.fit(&big, w - x, (h * 0.34).min(44.0), 700);
                stack(cx, &[(big, bs, 700, WHITE), (head.to_string(), 13.0, 500, DIM)], x, w - x, Al::Left);
            } else {
                let es = (h * 0.16).clamp(12.0, 20.0);
                cx.emoji(emoji, es, es * 0.9, es);
                let bs = cx.fit(&big, w, (h * 0.28).min(30.0), 700);
                let y = es * 1.9;
                cx.text(&big, r(0.0, y, w, bs * 1.3), bs, 700, Al::Left, WHITE);
                cx.para(head, r(0.0, y + bs * 1.3, w, h - y - bs * 1.3), 11.5, 500, DIM);
            }
        }
        strip(cx, &[F::T(S, "Work starts", start_o, "09:00"), F::T(S + 1, "Friday ends", end_o, "17:00")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        edit_opts(&ev, act, &[(S, "start", ""), (S + 1, "end", "")], false);
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S || id == S + 1
    }
}

// —— Birthday / age ——

struct Birthday;

impl Widget for Birthday {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now.naive_local();
        let today = now.date();
        let bday_o = cx.opt("birthday");
        let name_o = cx.opt("name");
        let saved = parse_date(&bday_o);
        let born = saved.filter(|_| !cx.preview).unwrap_or_else(|| at_min(ymd(1995, 6, 15), 0));
        let unset = saved.is_none() && !cx.preview;
        let name = if !name_o.is_empty() { name_o.clone() } else if cx.preview || saved.is_none() { "You".to_string() } else { String::new() };
        let years = (now - born).num_milliseconds() as f64 / (365.2425 * DAY_MS as f64);
        let on = |y: i32| NaiveDate::from_ymd_opt(y, born.month(), born.day()).unwrap_or_else(|| ymd(y, 3, 1));
        let mut next = on(today.year());
        if next < today {
            next = on(today.year() + 1);
        }
        let days = (next - today).num_days();
        let turning = next.year() - born.year();
        let prev = on(next.year() - 1);
        let frac = (now - at_min(prev, 0)).num_milliseconds() as f32 / (at_min(next, 0) - at_min(prev, 0)).num_milliseconds().max(1) as f32;
        let is_today = days == 0;
        let (w, h) = (cx.w, cx.h);
        if cx.style == "age" {
            let head = if name.is_empty() { "Age".to_string() } else { format!("{name} {}", if name == "You" { "are" } else { "is" }) };
            let whole = format!("{}", years.floor() as i64);
            let dec = format!("{:.7}", years.fract());
            let dec = dec.get(1..).unwrap_or("").to_string();
            let mk = |s: f32| { vec![(whole.as_str(), s, 700, WHITE), (dec.as_str(), s * 0.42, 400, DIM)] };
            let s = fit_run(cx, &mk, (h * 0.42).min(64.0), w);
            let block = 16.0 + s * 0.95 + 16.0;
            let top = (h - block) / 2.0;
            cx.text(&head, r(0.0, top, w, 16.0), 11.5, 500, Al::Left, DIM);
            run(cx, &mk(s), 0.0, top + 16.0 + s * 0.8);
            let tail = format!("years old{}", if is_today { " — happy birthday! 🎉" } else { "" });
            cx.text(&tail, r(0.0, top + 16.0 + s * 0.95, w, 16.0), 11.5, 500, Al::Left, DIM);
        } else {
            let d = h.min(w * 0.4);
            dial(cx, d / 2.0, h / 2.0, d, frac, PINK, 0.08);
            cx.emoji(if is_today { "🎉" } else { "🎂" }, d / 2.0, h / 2.0, d * 0.26);
            let x = d + 12.0;
            let iw = w - x;
            let big = if is_today { "Today!".to_string() } else { format!("{days} {}", if days == 1 { "day" } else { "days" }) };
            let bs = cx.fit(&big, iw, (h * 0.26).min(32.0), 700);
            let who = format!("{} {} {turning}", if name.is_empty() { "Birthday" } else { name.as_str() }, if name == "You" { "turn" } else { "turns" });
            let mut lines = vec![(big, bs, 700, WHITE), (who, 12.5, 500, WHITE)];
            if h >= 80.0 {
                lines.push((next.format(if w >= 260.0 { "%A, %B %-d" } else { "%a, %b %-d" }).to_string(), 11.0, 500, DIM));
            }
            if unset && !cx.edit && h >= 100.0 {
                lines.push(("Edit to set a birthday".to_string(), 10.0, 500, FAINT));
            }
            stack(cx, &lines, x, iw, Al::Left);
        }
        strip(cx, &[F::T(S, "Name", name_o, "e.g. Sam"), F::T(S + 1, "Birthday", bday_o, "1995-06-15")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        edit_opts(&ev, act, &[(S, "name", ""), (S + 1, "birthday", "")], false);
    }
    fn wants_text(&self, id: u32) -> bool {
        id == S || id == S + 1
    }
}

// —— Day of the year ——

struct DayOfYear;

impl Widget for DayOfYear {
    fn paint(&mut self, cx: &mut Cx) {
        let d = cx.now.date_naive();
        let y = d.year();
        let doy = d.ordinal() as i64;
        let total = days_in_year(y);
        let (w, h) = (cx.w, cx.h);
        if cx.style == "dots" {
            let top = cx.title(&format!("{y} · day {doy}"), Some(format!("{} left", total - doy).as_str()));
            let lead = ymd(y, 1, 1).weekday().num_days_from_monday() as i64;
            let cols = (lead + total + 6) / 7;
            let ah = h - top;
            let step = (w / cols as f32).min(ah / 7.0);
            let x0 = (w - step * cols as f32) / 2.0;
            let y0 = top + (ah - step * 7.0) / 2.0;
            for i in 0..total {
                let k = i + lead;
                let (c, rr) = (k / 7, k % 7);
                let day = i + 1;
                let (rad, col) = if day == doy {
                    (step * 0.42, ACCENT)
                } else if day < doy {
                    (step * 0.34, (255, 255, 255, 0.88))
                } else {
                    (step * 0.34, (255, 255, 255, 0.18))
                };
                cx.circle(x0 + (c as f32 + 0.5) * step, y0 + (rr as f32 + 0.5) * step, rad, col);
            }
            return;
        }
        let ds = doy.to_string();
        let bs = cx.fit(&ds, w * 0.5, (h * 0.46).min(72.0), 700);
        let bw = cx.text_w(&ds, bs, 700) + 4.0;
        let block = bs * 1.05 + 8.0 + 6.0 + 6.0 + 15.0;
        let top = (h - block) / 2.0;
        cx.text(&ds, r(0.0, top, bw, bs * 1.1), bs, 700, Al::Left, WHITE);
        let sx = bw + 8.0;
        let cy = top + bs * 0.55;
        cx.text(&format!("day of {y}"), r(sx, cy - 17.0, w - sx, 17.0), 13.0, 600, Al::Left, WHITE);
        cx.text(&format!("Week {} · {}%", d.iso_week().week(), (doy as f32 / total as f32 * 100.0).round()), r(sx, cy, w - sx, 15.0), 11.0, 500, Al::Left, DIM);
        let by = top + bs * 1.05 + 8.0;
        cx.bar(r(0.0, by, w, 6.0), doy as f32 / total as f32, ACCENT, TRACK);
        cx.text(&format!("{} days until {}", total - doy, y + 1), r(0.0, by + 12.0, w, 15.0), 11.0, 500, Al::Left, DIM);
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "time.lockscreen",
            label: "Clock",
            blurb: "Tall see-through digits, the date on top",
            icon: "🕒",
            category: "time",
            sizes: &["medium", "small", "large"],
            styles: &[],
            glass: false,
            make: |_| Box::new(LockClock),
        },
        Def {
            id: "time.analog",
            label: "Analog clock",
            blurb: "A clock face with hands",
            icon: "🕰️",
            category: "time",
            sizes: &["small", "medium", "large"],
            styles: &[("classic", "Classic"), ("minimal", "Minimal"), ("neon", "Neon")],
            glass: true,
            make: |_| Box::new(Analog),
        },
        Def {
            id: "time.world",
            label: "World clock",
            blurb: "The time in cities around the world",
            icon: "🌍",
            category: "time",
            sizes: &["medium", "small", "large"],
            styles: &[("list", "List"), ("analog", "Dials")],
            glass: true,
            make: |_| Box::new(WorldClock),
        },
        Def {
            id: "time.digital",
            label: "Digital clock",
            blurb: "Big, clean digits with the date",
            icon: "🕐",
            category: "time",
            sizes: &["small", "medium", "large", "xlarge"],
            styles: &[("big", "Big"), ("seconds", "Seconds"), ("date", "With date")],
            glass: true,
            make: |_| Box::new(Digital),
        },
        Def {
            id: "time.flip",
            label: "Flip clock",
            blurb: "Retro flip cards that turn each minute",
            icon: "🎴",
            category: "time",
            sizes: &["small", "medium", "large", "xlarge"],
            styles: &[("dark", "Dark"), ("glass", "Glass")],
            glass: true,
            make: |_| Box::new(Flip),
        },
        Def {
            id: "time.words",
            label: "Word clock",
            blurb: "Tells the time in words",
            icon: "🔤",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("sentence", "Sentence"), ("grid", "Letter grid")],
            glass: true,
            make: |_| Box::new(WordClock),
        },
        Def {
            id: "time.binary",
            label: "Binary clock",
            blurb: "The time in lit-up bits",
            icon: "💡",
            category: "time",
            sizes: &["small", "medium", "large"],
            styles: &[("bcd", "Columns"), ("rows", "Rows")],
            glass: true,
            make: |_| Box::new(Binary),
        },
        Def {
            id: "time.timer",
            label: "Timer",
            blurb: "Count down with presets and an alert",
            icon: "⏲️",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("ring", "Ring"), ("bar", "Bar")],
            glass: true,
            make: |v| Box::new(Timer::make(v)),
        },
        Def {
            id: "time.stopwatch",
            label: "Stopwatch",
            blurb: "Time anything, with laps",
            icon: "⏱️",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("laps", "Laps"), ("simple", "Simple")],
            glass: true,
            make: |v| {
                Box::new(Stopwatch {
                    start: v.get("start").and_then(|x| x.as_i64()),
                    acc: v.get("acc").and_then(|x| x.as_i64()).unwrap_or(0),
                    laps: v.get("laps").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default(),
                })
            },
        },
        Def {
            id: "time.countdown",
            label: "Countdown",
            blurb: "Days left until a date that matters",
            icon: "🎯",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("days", "Days"), ("full", "Full")],
            glass: true,
            make: |_| Box::new(Countdown),
        },
        Def {
            id: "time.alarms",
            label: "Alarms",
            blurb: "Your alarms and the next one up",
            icon: "⏰",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("next", "Next alarm"), ("list", "List")],
            glass: true,
            make: |v| {
                Box::new(Alarms {
                    off: v.get("off").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                    fired: v.get("fired").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                })
            },
        },
        Def {
            id: "time.pomodoro",
            label: "Pomodoro",
            blurb: "Focus sprints with breaks in between",
            icon: "🍅",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("ring", "Ring"), ("plain", "Plain")],
            glass: true,
            make: |v| {
                let phase = match v.get("phase").and_then(|x| x.as_str()) {
                    Some("short") => 1,
                    Some("long") => 2,
                    _ => 0,
                };
                Box::new(Pomodoro {
                    phase,
                    left: v.get("left").and_then(|x| x.as_i64()),
                    end_at: v.get("endAt").and_then(|x| x.as_i64()),
                    done: v.get("done").and_then(|x| x.as_i64()).unwrap_or(0),
                })
            },
        },
        Def {
            id: "time.sun",
            label: "Sunrise & sunset",
            blurb: "Daylight today where you are",
            icon: "🌅",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("arc", "Sun arc"), ("list", "Times")],
            glass: true,
            make: |_| Box::new(SunTimes),
        },
        Def {
            id: "time.moon",
            label: "Moon phase",
            blurb: "Tonight's moon and the next phases",
            icon: "🌙",
            category: "time",
            sizes: &["small", "medium", "large"],
            styles: &[("phase", "Phase"), ("next", "Upcoming")],
            glass: true,
            make: |_| Box::new(MoonPhase),
        },
        Def {
            id: "time.progress",
            label: "Time progress",
            blurb: "How much of the day, week, month and year is gone",
            icon: "📊",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("bars", "Bars"), ("rings", "Rings"), ("year", "Year")],
            glass: true,
            make: |_| Box::new(Progress),
        },
        Def {
            id: "time.calendar",
            label: "Calendar",
            blurb: "This week or this month at a glance",
            icon: "📅",
            category: "time",
            sizes: &["medium", "small", "large", "xlarge"],
            styles: &[("week", "Week"), ("month", "Month")],
            glass: true,
            make: |_| Box::new(Calendar),
        },
        Def {
            id: "time.converter",
            label: "Time converter",
            blurb: "Slide the time across zones to plan calls",
            icon: "🔁",
            category: "time",
            sizes: &["medium", "large", "small", "xlarge"],
            styles: &[],
            glass: true,
            make: |v| Box::new(Converter { offset: v.get("offset").and_then(|x| x.as_i64()).unwrap_or(0) as i32 }),
        },
        Def {
            id: "time.weekend",
            label: "Until the weekend",
            blurb: "How long until Friday evening",
            icon: "🏖️",
            category: "time",
            sizes: &["small", "medium", "large"],
            styles: &[("count", "Countdown"), ("dots", "Work week")],
            glass: true,
            make: |_| Box::new(Weekend),
        },
        Def {
            id: "time.birthday",
            label: "Birthday",
            blurb: "Your age ticking up, or days to the party",
            icon: "🎂",
            category: "time",
            sizes: &["small", "medium", "large"],
            styles: &[("next", "Next birthday"), ("age", "Live age")],
            glass: true,
            make: |_| Box::new(Birthday),
        },
        Def {
            id: "time.dayofyear",
            label: "Day of the year",
            blurb: "Which day of the year it is",
            icon: "🗓️",
            category: "time",
            sizes: &["small", "medium", "large", "xlarge"],
            styles: &[("number", "Number"), ("dots", "Dots")],
            glass: true,
            make: |_| Box::new(DayOfYear),
        },
    ]
}
