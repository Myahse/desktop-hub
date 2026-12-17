//! Fun & tools widgets (native): calculator, converter, tip, dice, coin, decider, 8-ball,
//! colors, passwords, counter, breathing, tic-tac-toe, memory, sketch pad, New Year,
//! quote, fortune cookie, mood — and the Shijima switch.

use crate::native_desk::kit::*;
use chrono::{Datelike, Duration as CDur, Local, NaiveDate, TimeZone};
use rand::Rng;
use serde_json::{json, Value};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows_numerics::Matrix3x2;

type R = D2D_RECT_F;

// ———————————————————————————————— helpers ————————————————————————————————

fn rw(a: &R) -> f32 {
    a.right - a.left
}
fn rh(a: &R) -> f32 {
    a.bottom - a.top
}
fn inset(a: R, dx: f32, dy: f32) -> R {
    R { left: a.left + dx, top: a.top + dy, right: a.right - dx, bottom: a.bottom - dy }
}
fn rnd(n: usize) -> usize {
    if n == 0 {
        0
    } else {
        rand::thread_rng().gen_range(0..n)
    }
}
/// A stable pseudo-random number for an animation frame slot.
fn hash(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 29)
}
fn hexcol(hex: &str) -> Col {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    (((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8, 1.0)
}
fn lift(col: Col, on: bool) -> Col {
    if on {
        shade(col, 1.15)
    } else {
        col
    }
}
fn ease_io(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
fn ms_since(t: Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.0
}

/// Draws with an extra transform: scale (sx, sy) and rotation (radians) about (ox, oy), then
/// a move by (tx, ty). Returns the transform to put back.
fn push_xf(cx: &Cx, sx: f32, sy: f32, rot: f32, ox: f32, oy: f32, tx: f32, ty: f32) -> Matrix3x2 {
    let (s, c) = rot.sin_cos();
    let (m11, m12, m21, m22) = (sx * c, sx * s, -sy * s, sy * c);
    let m = Matrix3x2 { M11: m11, M12: m12, M21: m21, M22: m22, M31: ox + tx - (ox * m11 + oy * m21), M32: oy + ty - (ox * m12 + oy * m22) };
    let mut base = Matrix3x2::identity();
    unsafe {
        cx.dc.GetTransform(&mut base);
        cx.dc.SetTransform(&(m * base));
    }
    base
}
fn pop_xf(cx: &Cx, base: Matrix3x2) {
    unsafe { cx.dc.SetTransform(&base) };
}

/// The small uppercase label (".fx-label").
fn label(cx: &mut Cx, s: &str, area: R, al: Al) {
    cx.text(&s.to_uppercase(), area, 10.5, 650, al, DIM);
}
fn sub(cx: &mut Cx, s: &str, area: R, al: Al) {
    cx.text(s, area, 11.5, 500, al, DIM);
}
/// A text link ("Reset").
fn link(cx: &mut Cx, id: u32, area: R, s: &str, al: Al) {
    let hot = cx.hit(id, area);
    cx.text(s, area, 11.0, 500, al, if hot { WHITE } else { (255, 255, 255, 0.6) });
}
/// A round button with a text glyph.
fn glyph_btn(cx: &mut Cx, id: u32, ccx: f32, ccy: f32, rad: f32, glyph: &str, bg: Col, fg: Col) -> bool {
    let hot = cx.hit(id, r(ccx - rad, ccy - rad, rad * 2.0, rad * 2.0));
    let pressed = cx.is_pressed(id);
    let bgc = if hot { (bg.0.saturating_add(30), bg.1.saturating_add(30), bg.2.saturating_add(30), (bg.3 * 1.6).min(1.0)) } else { bg };
    cx.circle(ccx, ccy, rad * if pressed { 0.92 } else { 1.0 }, bgc);
    cx.text(glyph, r(ccx - rad, ccy - rad, rad * 2.0, rad * 2.0), (rad * 1.05).min(18.0), 600, Al::Center, fg);
    hot
}
/// ".fx-icon-btn": a faint round glyph button.
fn icon_btn(cx: &mut Cx, id: u32, ccx: f32, ccy: f32, rad: f32, glyph: &str) -> bool {
    glyph_btn(cx, id, ccx, ccy, rad, glyph, (255, 255, 255, 0.14), WHITE)
}
/// ".fx-btn": a pill button (accent = blue).
fn pill(cx: &mut Cx, id: u32, area: R, s: &str, accent: bool) -> bool {
    let hot = cx.hit(id, area);
    let pressed = cx.is_pressed(id);
    let col: Col = if accent {
        if hot {
            (42, 148, 255, 1.0)
        } else {
            (10, 132, 255, 0.92)
        }
    } else if hot {
        (255, 255, 255, 0.26)
    } else {
        (255, 255, 255, 0.16)
    };
    let a = if pressed { inset(area, 1.0, 1.0) } else { area };
    cx.fill(a, rh(&a).min(24.0) / 2.0, col);
    let fs = (rh(&area) * 0.46).clamp(10.0, 12.5);
    cx.text(s, a, fs, 600, Al::Center, WHITE);
    hot
}
/// ".fx-stepper": − label +
fn stepper(cx: &mut Cx, minus: u32, plus: u32, area: R, s: &str, dark: bool) {
    let h = rh(&area);
    let ink: Col = if dark { (43, 43, 43, 1.0) } else { WHITE };
    cx.fill(area, h / 2.0, if dark { (0, 0, 0, 0.06) } else { (255, 255, 255, 0.12) });
    let rad = h / 2.0 - 2.0;
    let hover_bg: Col = if dark { (0, 0, 0, 0.1) } else { (255, 255, 255, 0.2) };
    for (id, x, g) in [(minus, area.left + h / 2.0, "−"), (plus, area.right - h / 2.0, "+")] {
        let hot = cx.hit(id, r(x - rad, area.top + 2.0, rad * 2.0, rad * 2.0));
        if hot {
            cx.circle(x, area.top + h / 2.0, rad, hover_bg);
        }
        cx.text(g, r(x - rad, area.top, rad * 2.0, h), (h * 0.6).min(14.0), 500, Al::Center, ink);
    }
    let fs = (h * 0.5).clamp(10.0, 11.5);
    cx.text(s, r(area.left + h, area.top, rw(&area) - 2.0 * h, h), fs, 600, Al::Center, ink);
}
fn copy_later(s: String) {
    std::thread::spawn(move || {
        let _ = crate::shelf::copy_text_now(0, &s);
    });
}
/// A setting as text (stored as a string or a number).
fn opt_s(opts: &Value, key: &str, def: &str) -> String {
    match opts.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => def.to_string(),
    }
}
/// Typing into a settings field bound to `key`.
fn type_opt(act: &mut Act, key: &str, def: &str, ev: &Ev, numeric: bool) {
    let cur = opt_s(act.opts, key, def);
    match ev {
        Ev::Char(_, ch) => {
            if numeric && !(ch.is_ascii_digit() || *ch == '-' || *ch == '.') {
                return;
            }
            if ch.is_control() {
                return;
            }
            let mut s = cur;
            s.push(*ch);
            act.set_opt(key, Value::String(s));
        }
        Ev::Key(_, 8) => {
            let mut s = cur;
            s.pop();
            act.set_opt(key, Value::String(s));
        }
        Ev::Key(_, 13) | Ev::Key(_, 27) => act.focus(None),
        _ => {}
    }
}

/// Greedy word wrap.
fn wrap(cx: &mut Cx, s: &str, size: f32, weight: u32, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if cur.is_empty() || cx.text_w(&next, size, weight) <= width {
            cur = next;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}
/// The biggest size (≤ max) at which `s` wraps into `area` (at most `max_lines`).
fn fit_wrap(cx: &mut Cx, s: &str, area: &R, max: f32, min: f32, weight: u32, max_lines: usize) -> f32 {
    let mut size = max;
    while size > min {
        let lines = wrap(cx, s, size, weight, rw(area));
        let widest = lines.iter().map(|l| cx.text_w(l, size, weight)).fold(0.0, f32::max);
        if lines.len() <= max_lines && lines.len() as f32 * size * 1.25 <= rh(area) && widest <= rw(area) + 0.5 {
            return size;
        }
        size -= 0.5;
    }
    min
}
/// Wrapped lines, centred (or left-aligned) as a block in `area`.
fn wrapped(cx: &mut Cx, s: &str, area: R, size: f32, weight: u32, al: Al, col: Col, max_lines: usize) {
    let mut lines = wrap(cx, s, size, weight, rw(&area));
    let lh = size * 1.25;
    let fit = ((rh(&area) / lh).floor() as usize).clamp(1, max_lines.max(1));
    if lines.len() > fit {
        lines.truncate(fit);
        if let Some(l) = lines.last_mut() {
            l.push('…');
        }
    }
    let total = lines.len() as f32 * lh;
    let mut y = area.top + ((rh(&area) - total) / 2.0).max(0.0);
    for l in lines {
        cx.text(&l, r(area.left, y, rw(&area), lh), size, weight, al, col);
        y += lh;
    }
}

/// 1,234.5 — grouped thousands, `min..=max` decimals.
fn group(x: f64, min_frac: usize, max_frac: usize) -> String {
    let s = format!("{:.*}", max_frac, x.abs());
    let (ip, fp) = match s.split_once('.') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (s.clone(), String::new()),
    };
    let mut fp = fp;
    while fp.len() > min_frac && fp.ends_with('0') {
        fp.pop();
    }
    let mut out = String::new();
    for (i, ch) in ip.chars().enumerate() {
        if i > 0 && (ip.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let neg = x < 0.0 && (ip.chars().any(|c| c != '0') || fp.chars().any(|c| c != '0'));
    format!("{}{}{}{}", if neg { "-" } else { "" }, out, if fp.is_empty() { "" } else { "." }, fp)
}
/// JavaScript's toExponential(d): "1.2346e+5".
fn js_exp(n: f64, d: usize) -> String {
    let s = format!("{:.*e}", d, n);
    match s.split_once('e') {
        Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
        _ => s,
    }
}
fn fmt_num(n: f64) -> String {
    if !n.is_finite() {
        return "—".into();
    }
    if n != 0.0 && (n.abs() >= 1e9 || n.abs() < 1e-4) {
        return js_exp(n, 3);
    }
    let p: f64 = format!("{:.5e}", n).parse().unwrap_or(n);
    group(p, 0, 6)
}
fn money(n: f64) -> String {
    if n.is_finite() {
        group(n, 2, 2)
    } else {
        "—".into()
    }
}
fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok()
}

/// mulberry32 — the same numbers as the web version for the same seed.
struct Mul(u32);
impl Mul {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4_294_967_296.0
    }
}
fn day_seed(d: NaiveDate) -> u32 {
    (d.year() as u32) * 1000 + d.ordinal()
}

// ———————————————————————————————— Calculator ————————————————————————————————

#[derive(Clone)]
struct CalcS {
    cur: String,
    acc: Option<f64>,
    op: Option<&'static str>,
    fresh: bool,
}
fn calc0() -> CalcS {
    CalcS { cur: "0".into(), acc: None, op: None, fresh: false }
}
fn js_num(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    format!("{x}")
}
fn calc_fmt(n: f64) -> String {
    if !n.is_finite() {
        return "Error".into();
    }
    let p: f64 = format!("{:.9e}", n).parse().unwrap_or(n);
    let s = js_num(p);
    if s.len() > 11 {
        js_exp(n, 4)
    } else {
        s
    }
}
fn calc_apply(a: f64, op: &str, b: f64) -> f64 {
    match op {
        "+" => a + b,
        "−" => a - b,
        "×" => a * b,
        "÷" => a / b,
        _ => b,
    }
}
fn calc_press(prev: &CalcS, k: &'static str) -> CalcS {
    let s = if prev.cur == "Error" && k != "C" { calc0() } else { prev.clone() };
    let num = |c: &str| c.parse::<f64>().unwrap_or(0.0);
    if k.len() == 1 && (k.chars().all(|c| c.is_ascii_digit()) || k == ".") {
        if s.fresh || s.cur == "0" {
            return CalcS { cur: if k == "." { "0.".into() } else { k.into() }, fresh: false, ..s };
        }
        if k == "." && s.cur.contains('.') {
            return s;
        }
        if s.cur.chars().filter(|c| *c != '-' && *c != '.').count() >= 10 {
            return s;
        }
        return CalcS { cur: format!("{}{k}", s.cur), ..s };
    }
    match k {
        "C" => calc0(),
        "±" => {
            let cur = if let Some(x) = s.cur.strip_prefix('-') {
                x.to_string()
            } else if s.cur == "0" {
                "0".into()
            } else {
                format!("-{}", s.cur)
            };
            CalcS { cur, ..s }
        }
        "%" => CalcS { cur: calc_fmt(num(&s.cur) / 100.0), ..s },
        "⌫" => {
            if s.fresh {
                return s;
            }
            let mut c = s.cur.clone();
            c.pop();
            CalcS { cur: if c.is_empty() || c == "-" { "0".into() } else { c }, ..s }
        }
        "=" => match (s.op, s.acc) {
            (Some(op), Some(acc)) => CalcS { cur: calc_fmt(calc_apply(acc, op, num(&s.cur))), acc: None, op: None, fresh: true },
            _ => CalcS { fresh: true, ..s },
        },
        _ => {
            if let (Some(op), Some(acc), false) = (s.op, s.acc, s.fresh) {
                let res = calc_apply(acc, op, num(&s.cur));
                return CalcS { cur: calc_fmt(res), acc: Some(res), op: Some(k), fresh: true };
            }
            CalcS { acc: Some(num(&s.cur)), op: Some(k), fresh: true, ..s }
        }
    }
}
const CALC_KEYS: [&str; 20] = ["C", "±", "%", "÷", "⌫", "7", "8", "9", "×", "−", "4", "5", "6", "+", "=", "1", "2", "3", "0", "."];

struct Calculator {
    s: CalcS,
}

impl Widget for Calculator {
    fn paint(&mut self, cx: &mut Cx) {
        let s = if cx.preview { CalcS { cur: "1284.5".into(), acc: Some(642.25), op: Some("×"), fresh: false } } else { self.s.clone() };
        let ios = cx.style != "minimal";
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let keys_w = (w * 0.66).min(card_h * 1.65 - 46.0).max(w * 0.5);
        let kx = w - keys_w;
        let gap = 4.0;
        let (kw, kh) = ((keys_w - gap * 4.0) / 5.0, (h - gap * 3.0) / 4.0);
        let key_fs = (card_h * 0.085).clamp(11.0, 17.0).min(kh * 0.6);
        for (i, k) in CALC_KEYS.iter().enumerate() {
            let (col, row) = ((i % 5) as f32, (i / 5) as f32);
            let area = r(kx + col * (kw + gap), row * (kh + gap), kw, kh);
            let id = i as u32;
            let hot = cx.hit(id, area);
            let pressed = cx.is_pressed(id);
            let is_op = matches!(*k, "÷" | "×" | "−" | "+" | "=");
            let is_fn = matches!(*k, "C" | "±" | "%" | "⌫");
            let on = s.op == Some(*k) && s.fresh && *k != "=";
            let (bg, fg): (Col, Col) = if ios {
                if is_op {
                    if on {
                        (WHITE, (255, 159, 10, 1.0))
                    } else {
                        ((255, 159, 10, 1.0), WHITE)
                    }
                } else if is_fn {
                    ((212, 212, 210, 0.85), (17, 17, 17, 1.0))
                } else {
                    ((60, 60, 64, 0.72), WHITE)
                }
            } else if is_op {
                (if on { (124, 196, 255, 0.28) } else { (255, 255, 255, 0.07) }, (124, 196, 255, 1.0))
            } else if is_fn {
                ((255, 255, 255, 0.07), (255, 255, 255, 0.6))
            } else {
                ((255, 255, 255, 0.07), WHITE)
            };
            let bg = if pressed { alpha(bg, 0.7) } else { lift(bg, hot) };
            let radius = if ios { kw.min(kh) / 2.0 } else { 8.0 };
            cx.fill(area, radius, bg);
            if hot && !ios {
                cx.fill(area, radius, (255, 255, 255, 0.06));
            }
            let label = if *k == "C" { if s.cur != "0" || s.acc.is_some() { "C" } else { "AC" } } else { *k };
            let fs = if is_op && ios { (key_fs * 1.15).min(kh * 0.7) } else { key_fs };
            cx.text(label, area, fs, 500, Al::Center, fg);
        }
        // the screen
        let sw = (kx - 10.0).max(20.0);
        let len = s.cur.chars().count();
        let base = if len > 10 {
            (card_h * 0.14).clamp(15.0, 28.0)
        } else if len > 7 {
            (card_h * 0.19).clamp(18.0, 38.0)
        } else {
            (card_h * 0.26).clamp(22.0, 52.0)
        };
        let weight = if ios { 300 } else { 200 };
        let fs = cx.fit(&s.cur, sw, base, weight).min(h * 0.5);
        let cur_h = fs * 1.15;
        cx.text(&s.cur, r(0.0, h - cur_h - 2.0, sw, cur_h), fs, weight, Al::Right, WHITE);
        if let (Some(acc), Some(op)) = (s.acc, s.op) {
            let expr = format!("{} {op}", calc_fmt(acc));
            cx.text(&expr, r(0.0, h - cur_h - 18.0, sw, 15.0), 12.0, 500, Al::Right, (255, 255, 255, 0.55));
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(k) = CALC_KEYS.get(id as usize) {
                self.s = calc_press(&self.s, k);
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ———————————————————————————————— Unit converter ————————————————————————————————

struct UnitKind {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    from: &'static str,
    to: &'static str,
    units: &'static [(&'static str, f64)],
}
const UNIT_KINDS: [UnitKind; 4] = [
    UnitKind {
        id: "length",
        label: "Length",
        icon: "📏",
        from: "km",
        to: "mi",
        units: &[("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("km", 1000.0), ("in", 0.0254), ("ft", 0.3048), ("yd", 0.9144), ("mi", 1609.344)],
    },
    UnitKind {
        id: "weight",
        label: "Weight",
        icon: "⚖️",
        from: "kg",
        to: "lb",
        units: &[("mg", 0.001), ("g", 1.0), ("kg", 1000.0), ("t", 1e6), ("oz", 28.349523125), ("lb", 453.59237), ("st", 6350.29318)],
    },
    UnitKind { id: "temp", label: "Temp", icon: "🌡️", from: "°C", to: "°F", units: &[("°C", 1.0), ("°F", 1.0), ("K", 1.0)] },
    UnitKind {
        id: "speed",
        label: "Speed",
        icon: "💨",
        from: "km/h",
        to: "mph",
        units: &[("m/s", 1.0), ("km/h", 1.0 / 3.6), ("mph", 0.44704), ("knot", 0.514444), ("ft/s", 0.3048)],
    },
];
fn kind_of(id: &str) -> &'static UnitKind {
    UNIT_KINDS.iter().find(|k| k.id == id).unwrap_or(&UNIT_KINDS[0])
}
fn convert_unit(kind: &str, v: f64, from: &str, to: &str) -> f64 {
    if kind == "temp" {
        let c = match from {
            "°C" => v,
            "°F" => (v - 32.0) * 5.0 / 9.0,
            _ => v - 273.15,
        };
        return match to {
            "°C" => c,
            "°F" => c * 9.0 / 5.0 + 32.0,
            _ => c + 273.15,
        };
    }
    let units = kind_of(kind).units;
    let a = units.iter().find(|u| u.0 == from).map(|u| u.1).unwrap_or(1.0);
    let b = units.iter().find(|u| u.0 == to).map(|u| u.1).unwrap_or(1.0);
    v * a / b
}

#[derive(Clone)]
struct ConvS {
    kind: String,
    v: String,
    from: String,
    to: String,
}
fn conv_default(kind: &str) -> ConvS {
    let k = kind_of(kind);
    ConvS { kind: k.id.into(), v: if k.id == "temp" { "21".into() } else { "10".into() }, from: k.from.into(), to: k.to.into() }
}

const CV_TAB: u32 = 0;
const CV_FIELD: u32 = 10;
const CV_FROM: u32 = 11;
const CV_TO: u32 = 12;
const CV_SWAP: u32 = 13;

struct Converter {
    s: Option<ConvS>,
}

impl Converter {
    fn cycle(&mut self, which: u32, dir: i32) {
        let Some(s) = self.s.as_mut() else { return };
        let units = kind_of(&s.kind).units;
        let cur = if which == CV_FROM { &mut s.from } else { &mut s.to };
        let i = units.iter().position(|u| u.0 == cur.as_str()).unwrap_or(0) as i32;
        let n = units.len() as i32;
        *cur = units[((i + dir).rem_euclid(n)) as usize].0.to_string();
    }
    fn save(&self, act: &mut Act) {
        if let Some(s) = &self.s {
            act.save(json!({ "kind": s.kind, "v": s.v, "from": s.from, "to": s.to }));
        }
    }
}

impl Widget for Converter {
    fn paint(&mut self, cx: &mut Cx) {
        if self.s.is_none() && !cx.preview {
            self.s = Some(conv_default(cx.style));
        }
        let st = if cx.preview { conv_default(cx.style) } else { self.s.clone().unwrap_or_else(|| conv_default(cx.style)) };
        let (w, h) = (cx.w, cx.h);
        // tabs
        let tabs = r(0.0, 0.0, w, 24.0);
        cx.fill(tabs, 9.0, (0, 0, 0, 0.2));
        let tw = (w - 4.0) / 4.0;
        for (i, k) in UNIT_KINDS.iter().enumerate() {
            let a = r(2.0 + i as f32 * tw, 2.0, tw, 20.0);
            let id = CV_TAB + i as u32;
            let hot = cx.hit(id, a);
            let on = k.id == st.kind;
            if on {
                cx.fill(a, 7.0, (255, 255, 255, 0.22));
            } else if hot {
                cx.fill(a, 7.0, (255, 255, 255, 0.08));
            }
            let col = if on { WHITE } else { (255, 255, 255, 0.7) };
            if tw >= 64.0 {
                let lw = cx.text_w(k.label, 11.0, 600);
                let total = 14.0 + 3.0 + lw;
                let x0 = a.left + (tw - total) / 2.0;
                cx.emoji(k.icon, x0 + 7.0, a.top + 10.0, 10.0);
                cx.text(k.label, r(x0 + 17.0, a.top, lw + 2.0, 20.0), 11.0, 600, Al::Left, col);
            } else {
                cx.emoji(k.icon, a.left + tw / 2.0, a.top + 10.0, 11.0);
            }
        }
        let n = parse_num(&st.v);
        let out = n.map(|v| convert_unit(&st.kind, v, &st.from, &st.to)).unwrap_or(f64::NAN);
        let top = 30.0;
        let card_h = h + 28.0;
        let (b1, b2, swap, srad) = if w >= 220.0 {
            let bh = (h - top).min(56.0);
            let y = top + (h - top - bh) / 2.0;
            let bw = (w - 36.0) / 2.0;
            (r(0.0, y, bw, bh), r(w - bw, y, bw, bh), (w / 2.0, y + bh / 2.0), 12.0)
        } else {
            let bh = (h - top - 6.0) / 2.0;
            (r(0.0, top, w, bh), r(0.0, top + bh + 6.0, w, bh), (w / 2.0, top + bh + 3.0), 9.0)
        };
        let focused = cx.focus == Some(CV_FIELD);
        for (bi, area) in [b1, b2].into_iter().enumerate() {
            let input = bi == 0;
            cx.fill(area, 10.0, (255, 255, 255, if input { 0.08 } else { 0.15 }));
            if input && focused {
                cx.outline(area, 10.0, (10, 132, 255, 0.9), 1.4);
            }
            let unit = if input { st.from.clone() } else { st.to.clone() };
            let uw = cx.text_w(&unit, 11.5, 600) + 16.0;
            let ua = r(area.right - uw - 6.0, area.top + (rh(&area) - 20.0) / 2.0, uw, 20.0);
            let uid = if input { CV_FROM } else { CV_TO };
            let hot = cx.hit(uid, ua);
            cx.fill(ua, 6.0, (255, 255, 255, if hot { 0.24 } else { 0.14 }));
            cx.text(&unit, ua, 11.5, 600, Al::Center, WHITE);
            let va = r(area.left + 9.0, area.top, (ua.left - area.left - 14.0).max(10.0), rh(&area));
            let value = if input { st.v.clone() } else { fmt_num(out) };
            let max = (card_h * 0.17).clamp(16.0, 30.0).min(rh(&area) * 0.6);
            let fs = cx.fit(if value.is_empty() { "0" } else { &value }, rw(&va), max, 600);
            if input {
                cx.hit(CV_FIELD, r(area.left, area.top, ua.left - area.left - 2.0, rh(&area)));
            }
            cx.text(&value, va, fs, 600, Al::Left, WHITE);
            if input && focused && cx.caret_on {
                let x = (va.left + cx.text_w(&value, fs, 600) + 1.0).min(va.right);
                cx.fill(r(x, area.top + rh(&area) * 0.25, 1.5, rh(&area) * 0.5), 0.5, WHITE);
            }
        }
        icon_btn(cx, CV_SWAP, swap.0, swap.1, srad, "⇄");
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if self.s.is_none() {
            return;
        }
        match ev {
            Ev::Click(id) if (CV_TAB..CV_TAB + 4).contains(&id) => {
                self.s = Some(conv_default(UNIT_KINDS[(id - CV_TAB) as usize].id));
                act.focus(None);
            }
            Ev::Click(CV_FROM) | Ev::Click(CV_TO) => {
                if let Ev::Click(id) = ev {
                    self.cycle(id, 1);
                }
            }
            Ev::Wheel(id @ (CV_FROM | CV_TO), d) => self.cycle(id, if d > 0.0 { -1 } else { 1 }),
            Ev::Click(CV_SWAP) => {
                if let Some(s) = self.s.as_mut() {
                    std::mem::swap(&mut s.from, &mut s.to);
                }
            }
            Ev::Char(CV_FIELD, ch) => {
                if ch.is_ascii_digit() || matches!(ch, '.' | ',' | '-' | 'e') {
                    if let Some(s) = self.s.as_mut() {
                        if s.v.len() < 16 {
                            s.v.push(ch);
                        }
                    }
                } else {
                    return;
                }
            }
            Ev::Key(CV_FIELD, 8) => {
                if let Some(s) = self.s.as_mut() {
                    s.v.pop();
                }
            }
            Ev::Key(CV_FIELD, 13) | Ev::Key(CV_FIELD, 27) => {
                act.focus(None);
                return;
            }
            _ => return,
        }
        self.save(act);
    }
    fn wants_text(&self, id: u32) -> bool {
        id == CV_FIELD
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ———————————————————————————————— Tip & split ————————————————————————————————

const TIPS: [u32; 5] = [10, 15, 18, 20, 25];
const TP_FIELD: u32 = 1;
const TP_CHIP: u32 = 10;
const TP_MINUS: u32 = 20;
const TP_PLUS: u32 = 21;

struct TipSplit {
    bill: String,
    tip: u32,
    people: u32,
}

impl Widget for TipSplit {
    fn paint(&mut self, cx: &mut Cx) {
        let (bill_s, tip_pct, people) = if cx.preview { ("64.80".to_string(), 18, 2) } else { (self.bill.clone(), self.tip, self.people) };
        let receipt = cx.style == "receipt";
        let (w, h) = (cx.w, cx.h);
        let inner = if receipt {
            cx.fill(r(0.0, 0.0, w, h), 8.0, (251, 248, 241, 1.0));
            cx.fill(r(0.0, 0.0, w, 6.0), 4.0, (251, 248, 241, 1.0));
            r(10.0, 8.0, w - 20.0, h - 16.0)
        } else {
            r(0.0, 0.0, w, h)
        };
        let ink: Col = if receipt { (43, 43, 43, 1.0) } else { WHITE };
        let dim: Col = if receipt { (107, 102, 93, 1.0) } else { (255, 255, 255, 0.65) };
        let lab: Col = if receipt { (138, 132, 120, 1.0) } else { DIM };
        let soft: Col = if receipt { (0, 0, 0, 0.06) } else { (255, 255, 255, 0.1) };
        let (iw, ih) = (rw(&inner), rh(&inner));
        let card_h = h + 28.0;
        let bill = parse_num(&bill_s).unwrap_or(0.0);
        let tip = bill * tip_pct as f64 / 100.0;
        let total = bill + tip;
        let each = total / people.max(1) as f64;
        // the inputs
        let lw = iw * 0.56;
        let bh = ((ih - 12.0) * 0.38).clamp(26.0, 40.0);
        let ch = (ih * 0.2).clamp(18.0, 26.0);
        let sh = (ih * 0.22).clamp(20.0, 28.0);
        let block = bh + ch + sh + 10.0;
        let y0 = inner.top + ((ih - block) / 2.0).max(0.0);
        let ba = r(inner.left, y0, lw, bh);
        let focused = cx.focus == Some(TP_FIELD);
        cx.hit(TP_FIELD, ba);
        cx.fill(ba, 8.0, soft);
        if focused {
            cx.outline(ba, 8.0, (10, 132, 255, 0.9), 1.4);
        }
        cx.text("BILL", r(ba.left + 8.0, ba.top, 30.0, bh), 10.5, 650, Al::Left, lab);
        let va = r(ba.left + 38.0, ba.top, lw - 46.0, bh);
        let fs = cx.fit(if bill_s.is_empty() { "0" } else { &bill_s }, rw(&va), (card_h * 0.14).clamp(15.0, 24.0).min(bh * 0.62), 600);
        cx.text(&bill_s, va, fs, 600, Al::Left, ink);
        if focused && cx.caret_on {
            let x = (va.left + cx.text_w(&bill_s, fs, 600) + 1.0).min(va.right);
            cx.fill(r(x, ba.top + bh * 0.25, 1.5, bh * 0.5), 0.5, ink);
        }
        let cy = y0 + bh + 5.0;
        let cw = (lw - 4.0 * 4.0) / 5.0;
        for (i, t) in TIPS.iter().enumerate() {
            let a = r(inner.left + i as f32 * (cw + 4.0), cy, cw, ch);
            let id = TP_CHIP + i as u32;
            let hot = cx.hit(id, a);
            let on = *t == tip_pct;
            let (bg, fg): (Col, Col) = if on {
                if receipt {
                    ((43, 43, 43, 1.0), (251, 248, 241, 1.0))
                } else {
                    ((10, 132, 255, 1.0), WHITE)
                }
            } else {
                (if hot { alpha(soft, 1.8) } else { soft }, ink)
            };
            cx.fill(a, 7.0, bg);
            let fs = cx.fit(&format!("{t}%"), cw - 2.0, 11.0, 600);
            cx.text(&format!("{t}%"), a, fs, 600, Al::Center, fg);
        }
        let sa = r(inner.left, cy + ch + 5.0, lw, sh);
        let pl = if lw < 120.0 { format!("{people}") } else { format!("{people} {}", if people == 1 { "person" } else { "people" }) };
        stepper(cx, TP_MINUS, TP_PLUS, sa, &pl, receipt);
        // the result
        let ox = inner.left + lw + 12.0;
        let ow = inner.right - ox;
        let ef = cx.fit(&money(each), ow, (card_h * 0.24).clamp(20.0, 44.0).min(ih * 0.4), 700);
        let oblock = 14.0 + ef * 1.15 + 2.0 * 16.0;
        let oy = inner.top + ((ih - oblock) / 2.0).max(0.0);
        cx.text("EACH PAYS", r(ox, oy, ow, 14.0), 10.5, 650, Al::Left, lab);
        cx.text(&money(each), r(ox, oy + 14.0, ow, ef * 1.15), ef, 700, Al::Left, ink);
        let ly = oy + 14.0 + ef * 1.15;
        for (i, (k, v)) in [("Tip", money(tip)), ("Total", money(total))].into_iter().enumerate() {
            let a = r(ox, ly + i as f32 * 16.0, ow, 16.0);
            cx.text(k, a, 11.5, 500, Al::Left, dim);
            cx.text(&v, a, 11.5, 700, Al::Right, ink);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(id) if (TP_CHIP..TP_CHIP + 5).contains(&id) => self.tip = TIPS[(id - TP_CHIP) as usize],
            Ev::Click(TP_MINUS) => self.people = self.people.saturating_sub(1).max(1),
            Ev::Click(TP_PLUS) => self.people = (self.people + 1).min(50),
            Ev::Char(TP_FIELD, ch) if ch.is_ascii_digit() || ch == '.' || ch == ',' => {
                if self.bill.len() < 12 {
                    self.bill.push(ch);
                }
            }
            Ev::Key(TP_FIELD, 8) => {
                self.bill.pop();
            }
            Ev::Key(TP_FIELD, 13) | Ev::Key(TP_FIELD, 27) => {
                act.focus(None);
                return;
            }
            _ => return,
        }
        act.save(json!({ "bill": self.bill, "tip": self.tip, "people": self.people }));
    }
    fn wants_text(&self, id: u32) -> bool {
        id == TP_FIELD
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ———————————————————————————————— Dice ————————————————————————————————

const PIPS: [&[usize]; 7] = [&[], &[4], &[0, 8], &[0, 4, 8], &[0, 2, 6, 8], &[0, 2, 4, 6, 8], &[0, 2, 3, 5, 6, 8]];
const DC_TRAY: u32 = 1;
const DC_ROLL: u32 = 2;
const DC_MINUS: u32 = 3;
const DC_PLUS: u32 = 4;

struct Dice {
    n: usize,
    vals: [u32; 3],
    roll: Option<Instant>,
}

impl Dice {
    fn rolling(&self) -> bool {
        self.roll.is_some_and(|t| ms_since(t) < 700.0 + 140.0)
    }
}

fn draw_die(cx: &mut Cx, x: f32, y: f32, d: f32, v: u32, neon: bool) {
    let a = r(x, y, d, d);
    if neon {
        cx.outline(inset(a, -2.0, -2.0), d * 0.22, (255, 79, 216, 0.25), 4.0);
        cx.fill(a, d * 0.2, (10, 10, 20, 0.35));
        cx.outline(inset(a, 1.0, 1.0), d * 0.2, (255, 79, 216, 1.0), 2.0);
    } else {
        cx.fill(r(x, y + 3.0, d, d), d * 0.2, (0, 0, 0, 0.22));
        cx.fill_v(a, d * 0.2, (255, 255, 255, 1.0), (220, 220, 226, 1.0));
        cx.fill(r(x, y + d - d * 0.2, d, d * 0.2), d * 0.1, (0, 0, 0, 0.0));
    }
    let p = d * 0.14;
    let cell = (d - 2.0 * p) / 3.0;
    let pr = cell * 0.36;
    for k in PIPS[(v as usize).min(6)] {
        let (cxp, cyp) = (x + p + (k % 3) as f32 * cell + cell / 2.0, y + p + (k / 3) as f32 * cell + cell / 2.0);
        if neon {
            cx.circle(cxp, cyp, pr * 1.6, (124, 249, 255, 0.25));
            cx.circle(cxp, cyp, pr, (124, 249, 255, 1.0));
        } else {
            cx.circle(cxp, cyp, pr, (29, 29, 34, 1.0));
        }
    }
}

impl Widget for Dice {
    fn paint(&mut self, cx: &mut Cx) {
        let (n, vals) = if cx.preview { (2, [5, 3, 6]) } else { (self.n.clamp(1, 3), self.vals) };
        let neon = cx.style == "neon";
        let (w, h) = (cx.w, cx.h);
        let small = w < 200.0;
        let tray = if small { r(0.0, 0.0, w, h - 26.0) } else { r(0.0, 0.0, w - 102.0, h) };
        cx.hit(DC_TRAY, tray);
        let gap = 8.0;
        let d = (rh(&tray) * 0.8).min((rw(&tray) - gap * 2.0) / 3.0 * if n < 3 { 1.4 } else { 1.0 }).min(76.0).min((rw(&tray) - gap * (n as f32 - 1.0)) / n as f32 * 0.95);
        let total_w = d * n as f32 + gap * (n as f32 - 1.0);
        let x0 = tray.left + (rw(&tray) - total_w) / 2.0;
        let y0 = tray.top + (rh(&tray) - d) / 2.0;
        let roll_ms = if cx.preview { None } else { self.roll.map(ms_since) };
        let rolling = !cx.preview && self.rolling();
        for i in 0..n {
            let x = x0 + i as f32 * (d + gap);
            let mut face = vals[i];
            let (mut rot, mut dy, mut sc) = (0.0, 0.0, 1.0);
            if let Some(ms) = roll_ms {
                let t = (ms - i as f32 * 70.0) / 700.0;
                if t < 1.0 {
                    let p = t.max(0.0);
                    rot = ease_out(p) * std::f32::consts::TAU;
                    dy = if p < 0.3 {
                        -0.18 * (p / 0.3)
                    } else if p < 0.6 {
                        -0.18 + 0.22 * ((p - 0.3) / 0.3)
                    } else if p < 0.8 {
                        0.04 - 0.08 * ((p - 0.6) / 0.2)
                    } else {
                        -0.04 + 0.04 * ((p - 0.8) / 0.2)
                    } * d;
                    sc = if p < 0.3 { 1.0 - 0.08 * (p / 0.3) } else if p < 0.6 { 0.92 + 0.08 * ((p - 0.3) / 0.3) } else { 1.0 };
                    face = 1 + (hash((ms / 90.0) as u64, i as u64) % 6) as u32;
                }
            }
            let base = push_xf(cx, sc, sc, rot, x + d / 2.0, y0 + d / 2.0, 0.0, dy);
            draw_die(cx, x, y0, d, face, neon);
            pop_xf(cx, base);
        }
        let total: u32 = vals[..n].iter().sum();
        let total_s = if rolling { "…".to_string() } else { total.to_string() };
        let card_h = h + 28.0;
        if small {
            let sa = r(0.0, h - 22.0, 70.0, 22.0);
            stepper(cx, DC_MINUS, DC_PLUS, sa, &format!("{n}"), false);
            cx.text(&format!("Total {total_s}"), r(74.0, h - 22.0, w - 74.0, 22.0), 12.0, 600, Al::Right, WHITE);
            return;
        }
        let sx = w - 92.0;
        let fs = (card_h * 0.22).clamp(20.0, 40.0);
        let block = 12.0 + 2.0 + fs * 1.1 + 4.0 + 22.0 + 5.0 + 26.0;
        let mut y = ((h - block) / 2.0).max(0.0);
        label(cx, "Total", r(sx, y, 92.0, 12.0), Al::Center);
        y += 14.0;
        cx.text(&total_s, r(sx, y, 92.0, fs * 1.1), fs, 300, Al::Center, WHITE);
        y += fs * 1.1 + 4.0;
        stepper(cx, DC_MINUS, DC_PLUS, r(sx, y, 92.0, 22.0), &format!("{n} dice"), false);
        y += 27.0;
        pill(cx, DC_ROLL, r(sx + 6.0, y, 80.0, 26.0), "Roll", true);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(DC_TRAY) | Ev::Click(DC_ROLL) => {
                if self.rolling() {
                    return;
                }
                self.roll = Some(Instant::now());
                self.vals = [1 + rnd(6) as u32, 1 + rnd(6) as u32, 1 + rnd(6) as u32];
            }
            Ev::Click(DC_MINUS) => self.n = self.n.saturating_sub(1).max(1),
            Ev::Click(DC_PLUS) => self.n = (self.n + 1).min(3),
            _ => return,
        }
        act.save(json!({ "n": self.n, "vals": self.vals }));
    }
    fn interval_ms(&self) -> u32 {
        if self.rolling() {
            16
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Coin flip ————————————————————————————————

const CN_COIN: u32 = 1;
const CN_RESET: u32 = 2;

struct CoinFlip {
    side: char,
    h: u32,
    t: u32,
    /// (started, result, side/heads/tails shown before)
    anim: Option<(Instant, char, (char, u32, u32))>,
}

impl CoinFlip {
    fn flipping(&self) -> bool {
        self.anim.as_ref().is_some_and(|a| ms_since(a.0) < 1100.0)
    }
}

fn coin_svg(silver: bool) -> &'static str {
    if silver {
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><radialGradient id="g" cx="0.35" cy="0.3" r="0.8"><stop offset="0" stop-color="#ffffff"/><stop offset="0.45" stop-color="#d4d7dd"/><stop offset="1" stop-color="#8c929c"/></radialGradient></defs><circle cx="50" cy="50" r="49" fill="url(#g)"/><circle cx="50" cy="50" r="41" fill="none" stroke="#5a606a" stroke-opacity="0.35" stroke-width="2"/></svg>"##
    } else {
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><radialGradient id="g" cx="0.35" cy="0.3" r="0.8"><stop offset="0" stop-color="#fff3b0"/><stop offset="0.45" stop-color="#f5c542"/><stop offset="1" stop-color="#c8901a"/></radialGradient></defs><circle cx="50" cy="50" r="49" fill="url(#g)"/><circle cx="50" cy="50" r="41" fill="none" stroke="#784800" stroke-opacity="0.35" stroke-width="2"/></svg>"##
    }
}

impl Widget for CoinFlip {
    fn paint(&mut self, cx: &mut Cx) {
        let silver = cx.style == "silver";
        let (w, h) = (cx.w, cx.h);
        let flipping = !cx.preview && self.flipping();
        let (side, hh, tt) = if cx.preview {
            ('H', 7, 5)
        } else if let (true, Some(a)) = (flipping, self.anim.as_ref()) {
            a.2
        } else {
            (self.side, self.h, self.t)
        };
        let small = w < 200.0;
        let d = (h * 0.82).min(w * if small { 0.5 } else { 0.42 }).min(96.0);
        let area_w = if small { d + 8.0 } else { (w * 0.42).max(d + 8.0) };
        let (ccx, ccy) = (area_w / 2.0, h / 2.0);
        let hot = cx.hit(CN_COIN, r(ccx - d / 2.0, ccy - d / 2.0, d, d));
        // shadow
        cx.circle(ccx, ccy + d * 0.06, d / 2.0, (0, 0, 0, 0.18));
        let mut angle = if side == 'T' { std::f32::consts::PI } else { 0.0 };
        let mut hop = 0.0;
        if let (true, Some(a)) = (flipping, self.anim.as_ref()) {
            let p = (ms_since(a.0) / 1100.0).clamp(0.0, 1.0);
            let a0 = angle;
            let end = 8.0 * std::f32::consts::PI + if a.1 == 'T' { std::f32::consts::PI } else { 0.0 };
            angle = a0 + (end - a0) * ease_out(p);
            hop = -(p * std::f32::consts::PI).sin() * d * 0.3;
        }
        let cos = angle.cos();
        let sx = cos.abs().max(0.03) * if hot && !flipping { 1.04 } else { 1.0 };
        let sy = if hot && !flipping { 1.04 } else { 1.0 };
        let base = push_xf(cx, sx, sy, 0.0, ccx, ccy, 0.0, hop);
        cx.svg(coin_svg(silver), r(ccx - d / 2.0, ccy - d / 2.0, d, d));
        let ink: Col = if silver { (60, 64, 72, 0.7) } else { (120, 72, 0, 0.75) };
        cx.text(if cos >= 0.0 { "★" } else { "◆" }, r(ccx - d / 2.0, ccy - d / 2.0, d, d), d * 0.42, 700, Al::Center, ink);
        pop_xf(cx, base);
        // the side
        let x = area_w + 8.0;
        let sw = w - x;
        let total = hh + tt;
        let result = if flipping {
            "Flipping…"
        } else if total == 0 {
            "Tap to flip"
        } else if side == 'H' {
            "Heads"
        } else {
            "Tails"
        };
        let fs = cx.fit(result, sw, ((h + 28.0) * 0.18).clamp(16.0, 30.0), 650).min(if small { 15.0 } else { 30.0 });
        let tally = if small { format!("H {hh} · T {tt}") } else { format!("Heads {hh} · Tails {tt}") };
        let block = fs * 1.2 + 16.0 + if total > 0 { 18.0 } else { 0.0 };
        let y = ((h - block) / 2.0).max(0.0);
        cx.text(result, r(x, y, sw, fs * 1.2), fs, 650, Al::Left, WHITE);
        let sfs = cx.fit(&tally, sw, 11.5, 500);
        cx.text(&tally, r(x, y + fs * 1.2, sw, 16.0), sfs, 500, Al::Left, DIM);
        if total > 0 {
            link(cx, CN_RESET, r(x, y + fs * 1.2 + 17.0, 40.0, 16.0), "Reset", Al::Left);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(CN_COIN) => {
                if self.flipping() {
                    return;
                }
                let side = if rnd(2) == 0 { 'H' } else { 'T' };
                self.anim = Some((Instant::now(), side, (self.side, self.h, self.t)));
                self.side = side;
                if side == 'H' {
                    self.h += 1;
                } else {
                    self.t += 1;
                }
            }
            Ev::Click(CN_RESET) => {
                self.h = 0;
                self.t = 0;
                self.anim = None;
            }
            _ => return,
        }
        act.save(json!({ "side": self.side.to_string(), "h": self.h, "t": self.t }));
    }
    fn interval_ms(&self) -> u32 {
        if self.flipping() {
            16
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Decision maker ————————————————————————————————

const DM_RESULT: u32 = 1;
const DM_GO: u32 = 2;
const DM_DEF_LIST: &str = "Pizza, Sushi, Tacos, Burgers, Salad";

struct Decider {
    result: String,
    spin: Option<Instant>,
    /// Filled in by paint: what a draw can give (for the click to pick from).
    choices: Vec<String>,
    range: (i64, i64),
    style: String,
}

impl Decider {
    fn spinning(&self) -> bool {
        self.spin.is_some_and(|t| ms_since(t) < 850.0)
    }
    fn draw_with(&self, k: u64) -> String {
        if self.style == "number" {
            let (lo, hi) = self.range;
            let span = (hi - lo + 1).max(1) as u64;
            (lo + (k % span) as i64).to_string()
        } else if self.choices.is_empty() {
            String::new()
        } else {
            self.choices[(k % self.choices.len() as u64) as usize].clone()
        }
    }
}

impl Widget for Decider {
    fn paint(&mut self, cx: &mut Cx) {
        let style = match cx.style {
            "list" | "number" => cx.style.to_string(),
            _ => "yesno".to_string(),
        };
        let list_s = opt_s(cx.opts, "list", DM_DEF_LIST);
        let list: Vec<String> = list_s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        let min = opt_s(cx.opts, "min", "1").trim().parse::<f64>().unwrap_or(0.0) as i64;
        let max = opt_s(cx.opts, "max", "100").trim().parse::<f64>().unwrap_or(0.0) as i64;
        let (lo, hi) = (min.min(max), min.max(max));
        self.choices = match style.as_str() {
            "list" => {
                if list.is_empty() {
                    vec!["Add choices".into()]
                } else {
                    list
                }
            }
            "yesno" => vec!["Yes".into(), "No".into(), "Maybe".into()],
            _ => vec![],
        };
        self.range = (lo, hi);
        self.style = style.clone();
        let spinning = !cx.preview && self.spinning();
        let shown = if cx.preview {
            match style.as_str() {
                "number" => "42".to_string(),
                "list" => self.choices.get(1).or(self.choices.first()).cloned().unwrap_or_default(),
                _ => "Yes".to_string(),
            }
        } else if let (true, Some(t)) = (spinning, self.spin) {
            self.draw_with(hash((ms_since(t) / 70.0) as u64, 7))
        } else {
            self.result.clone()
        };
        let tone: Col = if style == "yesno" {
            match shown.as_str() {
                "Yes" => GREEN,
                "No" => RED,
                "Maybe" => YELLOW,
                _ => WHITE,
            }
        } else {
            WHITE
        };
        let prompt = match style.as_str() {
            "yesno" => "Should I…?".to_string(),
            "list" => format!("Pick from {}", self.choices.len()),
            _ => format!("{lo} – {hi}"),
        };
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let show_label = card_h > 116.0;
        let top = if show_label {
            label(cx, &prompt, r(0.0, 0.0, w, 14.0), Al::Center);
            16.0
        } else {
            0.0
        };
        let go_h = 26.0;
        let ra = r(0.0, top, w, h - top - go_h - 6.0);
        let hot = cx.hit(DM_RESULT, ra);
        if hot {
            cx.fill(ra, 12.0, (255, 255, 255, 0.06));
        }
        let text = if shown.is_empty() {
            if style == "number" {
                "?".to_string()
            } else {
                "Tap to decide".to_string()
            }
        } else {
            shown
        };
        let max = (card_h * 0.24).clamp(18.0, 46.0).min(rh(&ra) * 0.8);
        let max = if self.result.is_empty() && !cx.preview && !spinning && style != "number" { max.min(16.0) } else { max };
        let fs = cx.fit(&text, w - 8.0, max, 700);
        cx.text(&text, ra, fs, 700, Al::Center, if spinning { alpha(tone, 0.6) } else { tone });
        let go = match style.as_str() {
            "number" => "Roll",
            "list" => "Pick one",
            _ => "Decide",
        };
        let gw = 96.0f32.max(w * 0.5).min(w);
        pill(cx, DM_GO, r((w - gw) / 2.0, h - go_h, gw, go_h), go, true);
        match style.as_str() {
            "list" => cx.settings(&[(SETTINGS_IDS, "Choices", list_s, "Pizza, Sushi, Tacos")]),
            "number" => cx.settings(&[(SETTINGS_IDS, "From", opt_s(cx.opts, "min", "1"), "1"), (SETTINGS_IDS + 1, "To", opt_s(cx.opts, "max", "100"), "100")]),
            _ => {}
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(DM_RESULT) | Ev::Click(DM_GO) => {
                if self.spinning() {
                    return;
                }
                self.spin = Some(Instant::now());
                self.result = self.draw_with(rand::thread_rng().gen::<u64>());
                act.save(json!(self.result));
            }
            Ev::Char(SETTINGS_IDS, _) | Ev::Key(SETTINGS_IDS, _) => {
                if self.style == "list" {
                    type_opt(act, "list", DM_DEF_LIST, &ev, false);
                } else {
                    type_opt(act, "min", "1", &ev, true);
                }
            }
            Ev::Char(id, _) | Ev::Key(id, _) if id == SETTINGS_IDS + 1 => type_opt(act, "max", "100", &ev, true),
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        if self.spinning() {
            35
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Magic 8-ball ————————————————————————————————

const EIGHT: [&str; 15] = [
    "It is certain",
    "Without a doubt",
    "Yes, definitely",
    "You may rely on it",
    "Most likely",
    "Outlook good",
    "Signs point to yes",
    "Ask again later",
    "Cannot predict now",
    "Better not tell you now",
    "Concentrate and ask again",
    "Don't count on it",
    "My reply is no",
    "Very doubtful",
    "Outlook not so good",
];
const EB_BALL: u32 = 1;
const BALL_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><radialGradient id="b" cx="0.32" cy="0.26" r="0.85"><stop offset="0" stop-color="#6b6b78"/><stop offset="0.38" stop-color="#1b1b22"/><stop offset="1" stop-color="#050507"/></radialGradient><radialGradient id="w" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#10143a"/><stop offset="0.75" stop-color="#05061a"/></radialGradient></defs><circle cx="50" cy="50" r="50" fill="url(#b)"/><circle cx="50" cy="50" r="26" fill="url(#w)"/><circle cx="50" cy="50" r="25" fill="none" stroke="#ffffff" stroke-opacity="0.12" stroke-width="2"/></svg>"##;

struct EightBall {
    answer: Option<&'static str>,
    shake: Option<Instant>,
}

impl EightBall {
    fn shaking(&self) -> bool {
        self.shake.is_some_and(|t| ms_since(t) < 750.0)
    }
    fn surfacing(&self) -> bool {
        self.shake.is_some_and(|t| ms_since(t) < 750.0 + 900.0)
    }
}

impl Widget for EightBall {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, h) = (cx.w, cx.h);
        let side = w >= 250.0;
        let b = if side { (h - 2.0).min(w * 0.46).min(150.0) } else { (h - 2.0).min(w - 4.0) };
        let bx = if side { 0.0 } else { (w - b) / 2.0 };
        let by = (h - b) / 2.0;
        let (ccx, ccy) = (bx + b / 2.0, by + b / 2.0);
        cx.hit(EB_BALL, r(bx, by, b, b));
        let shaking = !cx.preview && self.shaking();
        let answer = if cx.preview { Some("Signs point to yes") } else if shaking { None } else { self.answer };
        // shake
        let (mut tx, mut ty, mut rot) = (0.0, 0.0, 0.0);
        if let (true, Some(t)) = (shaking, self.shake) {
            let p = ms_since(t) / 750.0;
            let keys: [(f32, f32, f32, f32); 7] = [(0.0, 0.0, 0.0, 0.0), (0.15, -6.0, 2.0, -8.0), (0.3, 6.0, -2.0, 7.0), (0.45, -5.0, -3.0, -6.0), (0.6, 5.0, 3.0, 5.0), (0.8, -2.0, 0.0, -2.0), (1.0, 0.0, 0.0, 0.0)];
            for win in keys.windows(2) {
                let (a, z) = (win[0], win[1]);
                if p >= a.0 && p <= z.0 {
                    let k = ease_io((p - a.0) / (z.0 - a.0));
                    tx = (a.1 + (z.1 - a.1) * k) * b / 100.0;
                    ty = (a.2 + (z.2 - a.2) * k) * b / 100.0;
                    rot = (a.3 + (z.3 - a.3) * k).to_radians();
                }
            }
        }
        cx.circle(ccx, ccy + b * 0.05, b / 2.0, (0, 0, 0, 0.3));
        let base = push_xf(cx, 1.0, 1.0, rot, ccx, ccy, tx, ty);
        cx.svg(BALL_SVG, r(bx, by, b, b));
        let wr = b * 0.26;
        match answer {
            None => {
                cx.circle(ccx, ccy, wr * 0.78, (244, 244, 246, 1.0));
                cx.text("8", r(ccx - wr, ccy - wr, wr * 2.0, wr * 2.0), b * 0.24, 800, Al::Center, (17, 17, 17, 1.0));
            }
            Some(ans) => {
                // surfacing: grow and turn into place
                let p = if cx.preview { 1.0 } else { self.shake.map(|t| ((ms_since(t) - 750.0) / 900.0).clamp(0.0, 1.0)).unwrap_or(1.0) };
                let k = ease_out(p);
                let sc = 0.6 + 0.4 * k;
                let inner = push_xf(cx, sc, sc, (-12.0f32 * (1.0 - k)).to_radians(), ccx, ccy, 0.0, 0.0);
                let wd = wr * 2.0;
                let (wx, wy) = (ccx - wr, ccy - wr);
                let tri_top = wy + wd * 0.04;
                let th = wd * 0.92;
                let pts = [(wx + wd * 0.5, tri_top + th), (wx + wd * 0.06, tri_top + th * 0.08), (wx + wd * 0.94, tri_top + th * 0.08)];
                cx.polygon(&pts, alpha((37, 62, 200, 1.0), 0.3 + 0.7 * k));
                let fs = (b * 0.062).max(6.0);
                let ta = r(wx + wd * 0.2, tri_top + th * 0.12, wd * 0.6, th * 0.46);
                wrapped(cx, &ans.to_uppercase(), ta, fs, 700, Al::Center, alpha((223, 230, 255, 1.0), k), 4);
                pop_xf(cx, inner);
            }
        }
        pop_xf(cx, base);
        if side {
            let x = b + 12.0;
            let sw = w - x;
            let msg = if shaking {
                "Consulting the spirits…".to_string()
            } else if let Some(a) = answer {
                format!("“{a}.”")
            } else {
                "Think of a question, then tap the ball.".to_string()
            };
            let sub_h = 3.0 * 11.5 * 1.25;
            let y = ((h - 20.0 - sub_h) / 2.0).max(0.0);
            cx.text("Magic 8-ball", r(x, y, sw, 20.0), 15.0, 650, Al::Left, WHITE);
            wrapped(cx, &msg, r(x, y + 22.0, sw, sub_h), 11.5, 500, Al::Left, DIM, 3);
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if let Ev::Click(EB_BALL) = ev {
            if self.shaking() {
                return;
            }
            self.shake = Some(Instant::now());
            self.answer = Some(EIGHT[rnd(EIGHT.len())]);
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.surfacing() {
            16
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Colors ————————————————————————————————

#[derive(Clone, Copy)]
struct Hsl {
    h: f64,
    s: f64,
    l: f64,
}
fn make_palette(seed: u32) -> Vec<Hsl> {
    let mut m = Mul(seed);
    let base = m.next() * 360.0;
    let mode = (m.next() * 4.0).floor() as u32;
    let j = |n: f64, m: &mut Mul| n + (m.next() - 0.5) * n * 0.12;
    match mode {
        0 => [-30.0, -15.0, 0.0, 15.0, 30.0].iter().enumerate().map(|(i, o)| Hsl { h: (base + o + 360.0) % 360.0, s: j(58.0, &mut m), l: 28.0 + i as f64 * 12.0 }).collect(),
        1 => vec![
            Hsl { h: base, s: j(50.0, &mut m), l: 24.0 },
            Hsl { h: base, s: j(62.0, &mut m), l: 46.0 },
            Hsl { h: (base + 150.0) % 360.0, s: j(58.0, &mut m), l: 60.0 },
            Hsl { h: (base + 210.0) % 360.0, s: j(52.0, &mut m), l: 56.0 },
            Hsl { h: base, s: 22.0, l: 90.0 },
        ],
        2 => (0..5).map(|i| Hsl { h: base, s: j(48.0, &mut m), l: 18.0 + i as f64 * 16.0 }).collect(),
        _ => (0..5)
            .map(|i| {
                let s = j(68.0, &mut m);
                let l = j(80.0, &mut m);
                Hsl { h: (base + i as f64 * 38.0) % 360.0, s, l }
            })
            .collect(),
    }
}
fn hsl_hex(h: f64, s: f64, l: f64) -> String {
    let (s, l) = (s / 100.0, l / 100.0);
    let k = |n: f64| (n + h / 30.0) % 12.0;
    let a = s * l.min(1.0 - l);
    let f = |n: f64| l - a * (-1.0f64).max((k(n) - 3.0).min((9.0 - k(n)).min(1.0)));
    format!("#{:02X}{:02X}{:02X}", (f(0.0) * 255.0).round() as u8, (f(8.0) * 255.0).round() as u8, (f(4.0) * 255.0).round() as u8)
}
fn is_light(hex: &str) -> bool {
    let c = hexcol(hex);
    0.299 * c.0 as f32 + 0.587 * c.1 as f32 + 0.114 * c.2 as f32 > 165.0
}
const HUE_NAMES: [(f64, &str); 15] = [
    (12.0, "Red"),
    (28.0, "Coral"),
    (42.0, "Orange"),
    (55.0, "Amber"),
    (68.0, "Yellow"),
    (95.0, "Lime"),
    (145.0, "Green"),
    (172.0, "Teal"),
    (198.0, "Cyan"),
    (225.0, "Blue"),
    (252.0, "Indigo"),
    (280.0, "Violet"),
    (315.0, "Magenta"),
    (345.0, "Pink"),
    (361.0, "Red"),
];
fn color_name(h: f64, l: f64) -> String {
    let base = HUE_NAMES.iter().find(|(max, _)| h < *max).map(|x| x.1).unwrap_or("Red");
    format!("{}{base}", if l < 40.0 { "Deep " } else if l > 66.0 { "Soft " } else { "" })
}

const CL_SW: u32 = 1;
const CL_NEW: u32 = 10;

struct ColorWidget {
    seed: u32,
    flash: Option<(String, Instant)>,
    hexes: Vec<String>,
}

impl ColorWidget {
    fn msg(&self) -> Option<String> {
        self.flash.as_ref().filter(|f| f.1.elapsed().as_millis() < 1200).map(|f| f.0.clone())
    }
}

impl Widget for ColorWidget {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let msg = if cx.preview { None } else { self.msg() };
        if cx.style == "day" {
            let seed = if cx.preview { 2_026_350 } else { day_seed(cx.now.date_naive()) };
            let mut m = Mul(seed);
            let (ch, cs, cl) = (m.next() * 360.0, 55.0 + m.next() * 30.0, 46.0 + m.next() * 18.0);
            let hex = hsl_hex(ch, cs, cl);
            let dark = hsl_hex(ch, cs, (cl - 14.0).max(20.0));
            let pair = hsl_hex((ch + 180.0) % 360.0, cs * 0.7, (cl + 22.0).min(88.0));
            self.hexes = vec![hex.clone()];
            let sw = h.min(w * 0.45);
            let sa = r(0.0, 0.0, sw, h);
            let hot = cx.hit(CL_SW, sa);
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {sw} {h}"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{hex}"/><stop offset="1" stop-color="{dark}"/></linearGradient></defs><rect width="{sw}" height="{h}" rx="14" fill="url(#g)"/></svg>"##
            );
            cx.svg(&svg, sa);
            if hot {
                cx.fill(sa, 14.0, (255, 255, 255, 0.08));
            }
            let pr = (sw * 0.14).clamp(8.0, 16.0);
            cx.circle(sw - pr - 8.0, h - pr - 8.0, pr + 2.0, (255, 255, 255, 0.85));
            cx.circle(sw - pr - 8.0, h - pr - 8.0, pr, hexcol(&pair));
            let x = sw + 12.0;
            let iw = w - x;
            let nf = cx.fit(&color_name(ch, cl), iw, (card_h * 0.17).clamp(16.0, 30.0), 700);
            let block = 14.0 + nf * 1.2 + 18.0 + 16.0;
            let y = ((h - block) / 2.0).max(0.0);
            label(cx, "Color of the day", r(x, y, iw, 14.0), Al::Left);
            cx.text(&color_name(ch, cl), r(x, y + 14.0, iw, nf * 1.2), nf, 700, Al::Left, WHITE);
            let hx = msg.unwrap_or(hex);
            let hf = cx.fit(&hx, iw, 13.0, 600);
            cx.text(&hx, r(x, y + 14.0 + nf * 1.2, iw, 18.0), hf, 600, Al::Left, WHITE);
            let pt = format!("Pairs with {pair}");
            let pf = cx.fit(&pt, iw, 11.5, 500);
            cx.text(&pt, r(x, y + 32.0 + nf * 1.2, iw, 16.0), pf, 500, Al::Left, DIM);
            return;
        }
        let pal = make_palette(if cx.preview { 20_261_216 } else { self.seed });
        let bar_h = 24.0;
        let st = r(0.0, 0.0, w, h - bar_h - 4.0);
        let n = pal.len() as f32;
        let sw = w / n;
        self.hexes.clear();
        let clipped = cx.gfx.push_rounded_clip(cx.dc, crate::native_bar::gfx::rounded(st, 12.0));
        for (i, c) in pal.iter().enumerate() {
            let hex = hsl_hex(c.h, c.s, c.l);
            let a = r(i as f32 * sw, 0.0, sw + 0.5, rh(&st));
            let id = CL_SW + i as u32;
            let hot = cx.hit(id, a);
            cx.fill(a, 0.0, hexcol(&hex));
            if hot {
                cx.fill(a, 0.0, (255, 255, 255, 0.12));
            }
            let ink: Col = if is_light(&hex) { (0, 0, 0, 0.7) } else { (255, 255, 255, 0.92) };
            if sw >= 30.0 {
                let fs = cx.fit(&hex[1..], sw - 4.0, 10.0, 600);
                cx.text(&hex[1..], r(a.left, a.bottom - 18.0, sw, 14.0), fs, 600, Al::Center, ink);
            }
            self.hexes.push(hex);
        }
        if clipped {
            crate::native_bar::gfx::Gfx::pop_clip(cx.dc);
        }
        let by = h - bar_h;
        let m = msg.unwrap_or_else(|| "Tap a color to copy".into());
        sub(cx, &m, r(0.0, by, w - 30.0, bar_h), Al::Left);
        icon_btn(cx, CL_NEW, w - 12.0, by + bar_h / 2.0, 12.0, "↻");
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(CL_NEW) => {
                self.seed = rand::thread_rng().gen_range(0..1_000_000_000);
                act.save(json!(self.seed));
            }
            Ev::Click(id) if (CL_SW..CL_SW + 5).contains(&id) => {
                if let Some(hex) = self.hexes.get((id - CL_SW) as usize).cloned() {
                    copy_later(hex.clone());
                    self.flash = Some((format!("Copied {hex}"), Instant::now()));
                }
            }
            _ => {}
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.msg().is_some() {
            200
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Password ————————————————————————————————

const WORDS: [&str; 112] = [
    "apple", "river", "cloud", "tiger", "maple", "piano", "rocket", "candle", "pepper", "falcon", "harbor", "velvet", "comet", "meadow", "lemon", "puzzle", "silver", "orbit", "cactus", "willow", "pixel", "summit", "breeze", "canyon", "ember", "glacier", "honey", "island", "jungle", "koala", "lantern", "marble", "nectar", "ocean", "pebble", "quartz", "raven", "saffron", "thunder", "umbra", "violet", "walnut", "yonder", "zephyr", "anchor", "bamboo", "copper", "dragon", "eclipse", "fossil", "garnet", "hazel", "igloo", "jasper", "kettle", "lotus", "mango", "nimbus", "otter", "prism", "quill", "ripple", "sparrow", "tulip", "acorn", "badger", "biscuit", "blossom", "cobalt", "coral", "crimson", "dune", "echo", "fable", "fern", "galaxy", "ginger", "harvest", "horizon", "indigo", "ivory", "juniper", "kayak", "kiwi", "lagoon", "lilac", "magnet", "meteor", "mosaic", "nebula", "noodle", "oasis", "olive", "orchid", "paddle", "panda", "parrot", "plume", "pumpkin", "quasar", "radar", "rainbow", "reef", "saddle", "sequoia", "sketch", "sorbet", "tango", "timber", "topaz", "tundra", "valley",
];
const LOWER: &str = "abcdefghijkmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &str = "23456789";
const SYMBOLS: &str = "!@#$%^&*-_=+?";

fn gen_password(kind: &str, len: usize) -> String {
    let mut g = rand::thread_rng();
    if kind == "pin" {
        return (0..len).map(|_| char::from(b'0' + g.gen_range(0..10u8))).collect();
    }
    if kind == "memorable" {
        let mut words: Vec<String> = (0..len).map(|_| WORDS[g.gen_range(0..WORDS.len())].to_string()).collect();
        let cap = g.gen_range(0..words.len().max(1));
        if let Some(wd) = words.get_mut(cap) {
            let mut c = wd.chars();
            if let Some(f) = c.next() {
                *wd = f.to_uppercase().collect::<String>() + c.as_str();
            }
        }
        return format!("{}{}", words.join("-"), g.gen_range(0..10));
    }
    let all: Vec<char> = format!("{LOWER}{UPPER}{DIGITS}{SYMBOLS}").chars().collect();
    loop {
        let p: String = (0..len).map(|_| all[g.gen_range(0..all.len())]).collect();
        if [LOWER, UPPER, DIGITS, SYMBOLS].iter().all(|set| p.chars().any(|ch| set.contains(ch))) {
            return p;
        }
    }
}
fn pw_bits(kind: &str, len: usize) -> f64 {
    let l = len as f64;
    match kind {
        "pin" => l * 10f64.log2(),
        "memorable" => l * (WORDS.len() as f64).log2() + 10f64.log2() + l.log2(),
        _ => l * ((LOWER.len() + UPPER.len() + DIGITS.len() + SYMBOLS.len()) as f64).log2(),
    }
}
fn pw_limits(kind: &str) -> (usize, usize, usize, &'static str) {
    match kind {
        "memorable" => (3, 10, 6, "words"),
        "pin" => (4, 12, 6, "digits"),
        _ => (8, 40, 16, "chars"),
    }
}

const PW_VALUE: u32 = 1;
const PW_MINUS: u32 = 2;
const PW_PLUS: u32 = 3;
const PW_NEW: u32 = 4;

struct PasswordGen {
    pw: String,
    kind: String,
    len: usize,
    flash: Option<Instant>,
}

impl PasswordGen {
    fn flashing(&self) -> bool {
        self.flash.is_some_and(|t| t.elapsed().as_millis() < 1200)
    }
}

impl Widget for PasswordGen {
    fn paint(&mut self, cx: &mut Cx) {
        let kind = match cx.style {
            "memorable" | "pin" => cx.style.to_string(),
            _ => "strong".to_string(),
        };
        let (lo, hi, def, unit) = pw_limits(&kind);
        let len = (cx.opt_f("length", opt_s(cx.opts, "length", "").parse::<f64>().unwrap_or(def as f64)) as usize).clamp(lo, hi);
        if !cx.preview && (self.pw.is_empty() || self.kind != kind || self.len != len) {
            self.pw = gen_password(&kind, len);
        }
        self.kind = kind.clone();
        self.len = len;
        let pw = if cx.preview {
            match kind.as_str() {
                "memorable" => "Comet-velvet-harbor-maple-kiwi-fern7".to_string(),
                "pin" => "482913".to_string(),
                _ => "q7#Lm9-vTz2!Kd4e".to_string(),
            }
        } else {
            self.pw.clone()
        };
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let ctrl_h = 24.0;
        let meter_h = 14.0;
        let vh = (h - ctrl_h - meter_h - 10.0).max(24.0);
        let va = r(0.0, 0.0, w, vh);
        let hot = cx.hit(PW_VALUE, va);
        cx.fill(va, 10.0, (0, 0, 0, if hot { 0.3 } else { 0.22 }));
        let max = if pw.chars().count() > 22 { (card_h * 0.095).clamp(11.0, 17.0) } else { (card_h * 0.13).clamp(13.0, 22.0) };
        let inner_w = w - 16.0;
        let fs = cx.fit(&pw, inner_w, max, 600);
        if fs < 10.5 && vh >= 34.0 {
            // two lines
            let chars: Vec<char> = pw.chars().collect();
            let half = chars.len().div_ceil(2);
            let (a, b): (String, String) = (chars[..half].iter().collect(), chars[half..].iter().collect());
            let f2 = cx.fit(&a, inner_w, max, 600).min(vh * 0.4);
            cx.text(&a, r(8.0, vh / 2.0 - f2 * 1.2, inner_w, f2 * 1.2), f2, 600, Al::Center, WHITE);
            cx.text(&b, r(8.0, vh / 2.0, inner_w, f2 * 1.2), f2, 600, Al::Center, WHITE);
        } else {
            cx.text(&pw, r(8.0, 0.0, inner_w, vh), fs, 600, Al::Center, WHITE);
        }
        // strength
        let bits = pw_bits(&kind, len);
        let (grade, gc) = if bits < 40.0 {
            ("Weak", RED)
        } else if bits < 64.0 {
            ("Fair", ORANGE)
        } else if bits < 90.0 {
            ("Strong", YELLOW)
        } else {
            ("Very strong", GREEN)
        };
        let my = vh + 5.0;
        let gtxt = if !cx.preview && self.flashing() { "Copied to clipboard" } else { grade };
        let gw = cx.text_w(gtxt, 11.0, 650).min(w * 0.6);
        cx.bar(r(0.0, my + meter_h / 2.0 - 2.0, (w - gw - 8.0).max(10.0), 4.0), (bits / 110.0) as f32, gc, (255, 255, 255, 0.16));
        cx.text(gtxt, r(w - gw - 2.0, my, gw + 2.0, meter_h), 11.0, 650, Al::Right, gc);
        // controls
        let cy = h - ctrl_h;
        let small = w < 200.0;
        let sw = if small { 72.0 } else { 120.0 };
        let sl = if small { format!("{len}") } else { format!("{len} {unit}") };
        stepper(cx, PW_MINUS, PW_PLUS, r(0.0, cy, sw, ctrl_h), &sl, false);
        let nw = if small { 50.0 } else { 70.0 };
        pill(cx, PW_NEW, r(w - nw, cy, nw, ctrl_h), "↻ New", false);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let (lo, hi, _, _) = pw_limits(&self.kind);
        match ev {
            Ev::Click(PW_VALUE) => {
                copy_later(self.pw.clone());
                self.flash = Some(Instant::now());
            }
            Ev::Click(PW_NEW) => self.pw = gen_password(&self.kind, self.len),
            Ev::Click(PW_MINUS) | Ev::Click(PW_PLUS) => {
                let next = if matches!(ev, Ev::Click(PW_PLUS)) { self.len + 1 } else { self.len.saturating_sub(1) };
                let next = next.clamp(lo, hi);
                act.set_opt("length", json!(next));
                self.len = next;
                self.pw = gen_password(&self.kind, next);
            }
            _ => {}
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.flashing() {
            200
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Counter ————————————————————————————————

const CT_MINUS: u32 = 1;
const CT_PLUS: u32 = 2;
const CT_NUM: u32 = 3;
const CT_RESET: u32 = 4;
const CT_UNDO: u32 = 5;

struct Counter {
    n: u64,
    style: String,
}

fn draw_tally(cx: &mut Cx, n: u64, area: R) -> f32 {
    let max = 45u64;
    let shown = n.min(max);
    let groups = shown.div_ceil(5) as usize;
    let gh = (rh(&area) * 0.42).clamp(12.0, 26.0);
    let k = gh / 26.0;
    let gw = 30.0 * k;
    let per_row = ((rw(&area) + 4.0) / (gw + 4.0)).floor().max(1.0) as usize;
    let rows = groups.div_ceil(per_row).max(1);
    let total_h = rows as f32 * (gh + 4.0) - 4.0;
    let y0 = area.top + (rh(&area) - total_h).max(0.0) / 2.0;
    let ink: Col = (255, 255, 255, 0.85);
    let lw = 2.2 * k.max(0.7);
    for g in 0..groups {
        let (col, row) = ((g % per_row) as f32, (g / per_row) as f32);
        let (x, y) = (area.left + col * (gw + 4.0), y0 + row * (gh + 4.0));
        if y + gh > area.bottom + 1.0 {
            break;
        }
        let kk = (shown as usize - g * 5).min(5);
        for i in 0..kk.min(4) {
            let lx = 4.0 + i as f32 * 6.5;
            let off = if i % 2 == 1 { 0.6 } else { -0.4 };
            cx.line(x + lx * k, y + 3.0 * k, x + (lx + off) * k, y + 23.0 * k, ink, lw);
        }
        if kk == 5 {
            cx.line(x + 1.0 * k, y + 19.0 * k, x + 27.0 * k, y + 6.0 * k, ink, lw);
        }
    }
    if n > max {
        let last_y = y0 + (rows as f32 - 1.0) * (gh + 4.0);
        let x = area.left + ((groups - 1) % per_row) as f32 * (gw + 4.0) + gw + 4.0;
        cx.text(&format!("+{}", n - max), r(x, last_y, 40.0, gh), 12.0, 600, Al::Left, (255, 255, 255, 0.7));
    }
    total_h
}

impl Widget for Counter {
    fn paint(&mut self, cx: &mut Cx) {
        let tally = cx.style == "tally";
        self.style = cx.style.to_string();
        let n = if cx.preview { if tally { 17 } else { 6 } } else { self.n };
        let lab = opt_s(cx.opts, "label", if tally { "Tally" } else { "Glasses of water" });
        let goal = opt_s(cx.opts, "goal", "").trim().parse::<f64>().unwrap_or(0.0).max(0.0) as u64;
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        // head
        let chip = if goal > 0 { Some(format!("{}%", ((n as f64 / goal as f64) * 100.0).round().min(100.0) as u32)) } else { None };
        let cw = chip.as_ref().map(|c| cx.text_w(c, 10.5, 650) + 12.0).unwrap_or(0.0);
        label(cx, &lab, r(0.0, 0.0, w - cw - 4.0, 16.0), Al::Left);
        if let Some(c) = &chip {
            let a = r(w - cw, 1.0, cw, 15.0);
            cx.fill(a, 7.5, (255, 255, 255, 0.16));
            cx.text(c, a, 10.5, 650, Al::Center, WHITE);
        }
        // foot
        let fy = h - 16.0;
        link(cx, CT_RESET, r(w - 40.0, fy, 40.0, 16.0), "Reset", Al::Right);
        if tally {
            link(cx, CT_UNDO, r(w - 84.0, fy, 40.0, 16.0), "Undo", Al::Right);
        }
        let main = r(0.0, 18.0, w, fy - 20.0);
        if tally {
            let hot = cx.hit(CT_PLUS, main);
            if hot {
                cx.fill(main, 10.0, (255, 255, 255, 0.05));
            }
            let num = n.to_string();
            let nf = (card_h * 0.22).clamp(20.0, 40.0).min(rh(&main) * 0.7);
            let nw = cx.text_w(&num, nf, 300) + 6.0;
            cx.text(&num, r(main.right - nw - 4.0, main.top, nw, rh(&main)), nf, 300, Al::Right, WHITE);
            draw_tally(cx, n, r(4.0, main.top + 2.0, rw(&main) - nw - 14.0, rh(&main) - 4.0));
        } else {
            let rad = (rh(&main) * 0.3).clamp(11.0, 18.0);
            let cyy = main.top + rh(&main) / 2.0;
            glyph_btn(cx, CT_MINUS, rad + 2.0, cyy, rad, "−", (255, 255, 255, 0.16), WHITE);
            glyph_btn(cx, CT_PLUS, w - rad - 2.0, cyy, rad, "+", (10, 132, 255, 1.0), WHITE);
            let na = r(rad * 2.0 + 8.0, main.top, w - rad * 4.0 - 16.0, rh(&main));
            cx.hit(CT_NUM, na);
            let num = n.to_string();
            let goal_s = if goal > 0 { format!("/{goal}") } else { String::new() };
            let max = (card_h * 0.4).clamp(26.0, 72.0).min(rh(&main) * 1.0);
            let gs = max * 0.4;
            let gw = if goal_s.is_empty() { 0.0 } else { cx.text_w(&goal_s, gs, 500) };
            let nf = cx.fit(&num, (rw(&na) - gw).max(10.0), max, 300);
            let nw = cx.text_w(&num, nf, 300);
            let x0 = na.left + (rw(&na) - nw - gw) / 2.0;
            cx.text(&num, r(x0, na.top, nw + 2.0, rh(&na)), nf, 300, Al::Left, WHITE);
            if gw > 0.0 {
                cx.text(&goal_s, r(x0 + nw + 1.0, na.top + nf * 0.18, gw + 2.0, rh(&na)), gs, 500, Al::Left, (255, 255, 255, 0.55));
            }
        }
        cx.settings(&[(SETTINGS_IDS, "Label", lab.clone(), "Label"), (SETTINGS_IDS + 1, "Goal", if goal > 0 { goal.to_string() } else { opt_s(cx.opts, "goal", "") }, "none")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let tally = self.style == "tally";
        match ev {
            Ev::Click(CT_PLUS) | Ev::Click(CT_NUM) => self.n += 1,
            Ev::Click(CT_MINUS) | Ev::Click(CT_UNDO) => self.n = self.n.saturating_sub(1),
            Ev::Click(CT_RESET) => self.n = 0,
            Ev::Char(SETTINGS_IDS, _) | Ev::Key(SETTINGS_IDS, _) => {
                type_opt(act, "label", if tally { "Tally" } else { "Glasses of water" }, &ev, false);
                return;
            }
            Ev::Char(id, _) | Ev::Key(id, _) if id == SETTINGS_IDS + 1 => {
                type_opt(act, "goal", "", &ev, true);
                return;
            }
            _ => return,
        }
        act.save(json!(self.n));
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ———————————————————————————————— Breathing ————————————————————————————————

const BR_STAGE: u32 = 1;
const BR_BTN: u32 = 2;

fn breath(style: &str) -> (&'static str, &'static [(&'static str, f32)]) {
    if style == "relax" {
        ("4-7-8 relax", &[("Breathe in", 4.0), ("Hold", 7.0), ("Breathe out", 8.0)])
    } else {
        ("Box breathing", &[("Breathe in", 4.0), ("Hold", 4.0), ("Breathe out", 4.0), ("Hold", 4.0)])
    }
}
const ORB_BOX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><radialGradient id="o" cx="0.4" cy="0.35" r="0.75"><stop offset="0" stop-color="#b9f3ff"/><stop offset="0.45" stop-color="#5ac8fa"/><stop offset="1" stop-color="#3a7bd5"/></radialGradient></defs><circle cx="50" cy="50" r="50" fill="url(#o)"/></svg>"##;
const ORB_RELAX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><radialGradient id="o" cx="0.4" cy="0.35" r="0.75"><stop offset="0" stop-color="#f3dcff"/><stop offset="0.45" stop-color="#b38cff"/><stop offset="1" stop-color="#6a5ae0"/></radialGradient></defs><circle cx="50" cy="50" r="50" fill="url(#o)"/></svg>"##;

struct Breathe {
    start: Option<Instant>,
    sessions: u32,
}

impl Widget for Breathe {
    fn paint(&mut self, cx: &mut Cx) {
        let relax = cx.style == "relax";
        let (name, phases) = breath(cx.style);
        let cycle: f32 = phases.iter().map(|p| p.1).sum();
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let sessions = if cx.preview { 12 } else { self.sessions };
        let start = if cx.preview { None } else { self.start };
        let mut phase = "Tap to begin";
        let mut left = 0;
        let mut cycles = 0;
        let mut scale = 0.55;
        if let Some(st) = start {
            let t = st.elapsed().as_secs_f32();
            cycles = (t / cycle).floor() as u32;
            let mut within = t % cycle;
            for (nm, secs) in phases {
                if within < *secs {
                    phase = nm;
                    left = (secs - within).ceil() as u32;
                    break;
                }
                within -= secs;
            }
            let p = (t % cycle) / cycle;
            let (a, b) = if relax { (4.0 / 19.0, 11.0 / 19.0) } else { (0.25, 0.5) };
            let c = if relax { 1.0 } else { 0.75 };
            scale = if p < a {
                0.5 + 0.5 * ease_io(p / a)
            } else if p < b {
                1.0
            } else if p < c {
                1.0 - 0.5 * ease_io((p - b) / (c - b))
            } else {
                0.5
            };
        }
        let s = (h - 2.0).min(w * 0.44).min(150.0);
        let (ccx, ccy) = (s / 2.0, h / 2.0);
        cx.hit(BR_STAGE, r(0.0, ccy - s / 2.0, s, s));
        // the dashed halo
        let segs = 36;
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = a0 + std::f32::consts::TAU / segs as f32 * 0.5;
            let rr = s / 2.0 - 1.0;
            cx.line(ccx + a0.cos() * rr, ccy + a0.sin() * rr, ccx + a1.cos() * rr, ccy + a1.sin() * rr, (255, 255, 255, 0.28), 1.5);
        }
        let glow: Col = if relax { (167, 139, 250, 1.0) } else { (90, 200, 250, 1.0) };
        let orb_r = s / 2.0 * scale;
        for k in 0..4 {
            cx.circle(ccx, ccy, orb_r + 3.0 + k as f32 * 3.0, alpha(glow, 0.09));
        }
        let base = push_xf(cx, scale, scale, 0.0, ccx, ccy, 0.0, 0.0);
        cx.svg(if relax { ORB_RELAX } else { ORB_BOX }, r(ccx - s / 2.0, ccy - s / 2.0, s, s));
        pop_xf(cx, base);
        if start.is_some() {
            let fs = s * 0.2;
            cx.text(&left.to_string(), r(ccx - s / 2.0, ccy - fs, s, fs * 2.0), fs, 600, Al::Center, WHITE);
        }
        // the side
        let x = s + 14.0;
        let sw = w - x;
        let show_label = card_h > 132.0;
        let show_sub = w + 32.0 > 250.0;
        let pf = cx.fit(phase, sw, (card_h * 0.16).min(w * 0.075 + 2.0).clamp(14.0, 28.0), 600);
        let block = if show_label { 15.0 } else { 0.0 } + pf * 1.2 + if show_sub { 16.0 } else { 0.0 } + 4.0 + 24.0;
        let mut y = ((h - block) / 2.0).max(0.0);
        if show_label {
            label(cx, name, r(x, y, sw, 14.0), Al::Left);
            y += 15.0;
        }
        cx.text(phase, r(x, y, sw, pf * 1.2), pf, 600, Al::Left, WHITE);
        y += pf * 1.2;
        if show_sub {
            let st = if start.is_some() { format!("Cycle {}", cycles + 1) } else { format!("{sessions} session{} done", if sessions == 1 { "" } else { "s" }) };
            sub(cx, &st, r(x, y, sw, 16.0), Al::Left);
            y += 16.0;
        }
        y += 4.0;
        pill(cx, BR_BTN, r(x, y, sw.min(80.0), 24.0), if start.is_some() { "Stop" } else { "Start" }, start.is_none());
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(BR_STAGE) | Ev::Click(BR_BTN) = ev {
            match self.start.take() {
                None => self.start = Some(Instant::now()),
                Some(t) => {
                    if t.elapsed().as_secs() > 30 {
                        self.sessions += 1;
                        act.save(json!(self.sessions));
                    }
                }
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.start.is_some() {
            33
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Tic-tac-toe ————————————————————————————————

const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
const TT_CELL: u32 = 0;
const TT_NEW: u32 = 20;

fn winner_of(b: &[u8; 9]) -> Option<(u8, [usize; 3])> {
    LINES.iter().find(|l| b[l[0]] != 0 && b[l[0]] == b[l[1]] && b[l[0]] == b[l[2]]).map(|l| (b[l[0]], *l))
}
fn ai_move(b: &[u8; 9]) -> usize {
    let free: Vec<usize> = (0..9).filter(|i| b[*i] == 0).collect();
    let try_for = |who: u8| {
        free.iter().copied().find(|i| {
            let mut c = *b;
            c[*i] = who;
            winner_of(&c).is_some_and(|w| w.0 == who)
        })
    };
    if let Some(m) = try_for(2) {
        return m;
    }
    if let Some(m) = try_for(1) {
        return m;
    }
    if b[4] == 0 {
        return 4;
    }
    if rnd(4) == 0 {
        return free[rnd(free.len())];
    }
    let corners: Vec<usize> = [0, 2, 6, 8].into_iter().filter(|i| b[*i] == 0).collect();
    if corners.is_empty() {
        free[rnd(free.len())]
    } else {
        corners[rnd(corners.len())]
    }
}

struct TicTacToe {
    board: [u8; 9],
    score: (u32, u32, u32),
    /// The computer's move, shown after a short think.
    reveal: Option<(Instant, usize)>,
}

impl TicTacToe {
    fn thinking(&self) -> bool {
        self.reveal.is_some_and(|r| r.0.elapsed().as_millis() < 380)
    }
    fn shown(&self) -> [u8; 9] {
        let mut b = self.board;
        if let (true, Some((_, m))) = (self.thinking(), self.reveal) {
            b[m] = 0;
        }
        b
    }
    fn finish(&mut self) -> bool {
        if let Some((who, _)) = winner_of(&self.board) {
            if who == 1 {
                self.score.0 += 1;
            } else {
                self.score.1 += 1;
            }
            return true;
        }
        if self.board.iter().all(|c| *c != 0) {
            self.score.2 += 1;
            return true;
        }
        false
    }
}

impl Widget for TicTacToe {
    fn paint(&mut self, cx: &mut Cx) {
        let (board, score) = if cx.preview { ([1, 2, 0, 0, 1, 0, 2, 0, 0], (3, 2, 4)) } else { (self.shown(), self.score) };
        let thinking = !cx.preview && self.thinking();
        let win = winner_of(&board);
        let full = board.iter().all(|c| *c != 0);
        let (w, h) = (cx.w, cx.h);
        let small = w < 200.0;
        let t = if small { (h - 18.0).min(w) } else { (h - 2.0).min(w * 0.52) };
        let bx = if small { (w - t) / 2.0 } else { 0.0 };
        let by = if small { 0.0 } else { (h - t) / 2.0 };
        let gap = 3.0;
        let cs = (t - gap * 2.0) / 3.0;
        for i in 0..9 {
            let a = r(bx + (i % 3) as f32 * (cs + gap), by + (i / 3) as f32 * (cs + gap), cs, cs);
            let id = TT_CELL + i as u32;
            let hot = cx.hit(id, a);
            let in_win = win.is_some_and(|w| w.1.contains(&i));
            let bg: Col = if in_win { (74, 222, 128, 0.35) } else if hot { (255, 255, 255, 0.2) } else { (255, 255, 255, 0.12) };
            cx.fill(a, 6.0, bg);
            let (mx, my, m) = (a.left + cs / 2.0, a.top + cs / 2.0, cs * 0.22);
            match board[i] {
                1 => {
                    let c: Col = (124, 196, 255, 1.0);
                    cx.line(mx - m, my - m, mx + m, my + m, c, (cs * 0.09).max(2.0));
                    cx.line(mx + m, my - m, mx - m, my + m, c, (cs * 0.09).max(2.0));
                }
                2 => cx.ring_line(mx, my, m * 1.15, (255, 179, 107, 1.0), (cs * 0.085).max(2.0)),
                _ => {}
            }
        }
        let status = match win {
            Some((1, _)) => "You win! 🎉",
            Some(_) => "I win 🤖",
            None if full => "Draw",
            None if thinking => "Thinking…",
            None => "Your move",
        };
        if small {
            cx.text(status, r(0.0, h - 16.0, w, 16.0), 11.5, 600, Al::Center, WHITE);
            return;
        }
        let x = t + 12.0;
        let sw = w - x;
        let card_h = h + 28.0;
        let sf = cx.fit(status, sw, (card_h * 0.13).min(w * 0.065 + 2.0).clamp(13.0, 22.0), 650);
        let block = sf * 1.25 + 4.0 + 18.0 + 6.0 + 24.0;
        let mut y = ((h - block) / 2.0).max(0.0);
        cx.text(status, r(x, y, sw, sf * 1.25), sf, 650, Al::Left, WHITE);
        y += sf * 1.25 + 4.0;
        let mut sx = x;
        for (v, l) in [(score.0, "You"), (score.1, "Me"), (score.2, "Draw")] {
            let vs = v.to_string();
            let vw = cx.text_w(&vs, 13.0, 700);
            cx.text(&vs, r(sx, y, vw + 2.0, 18.0), 13.0, 700, Al::Left, WHITE);
            let lw = cx.text_w(l, 11.0, 500);
            cx.text(l, r(sx + vw + 3.0, y, lw + 2.0, 18.0), 11.0, 500, Al::Left, DIM);
            sx += vw + lw + 12.0;
        }
        y += 24.0;
        pill(cx, TT_NEW, r(x, y, sw.min(96.0), 24.0), "New game", false);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let Ev::Click(id) = ev else { return };
        if id == TT_NEW {
            self.board = [0; 9];
            self.reveal = None;
            return;
        }
        if id >= 9 {
            return;
        }
        if self.thinking() {
            return;
        }
        let i = id as usize;
        if winner_of(&self.board).is_some() || self.board.iter().all(|c| *c != 0) {
            self.board = [0; 9];
            self.reveal = None;
            return;
        }
        if self.board[i] != 0 {
            return;
        }
        self.board[i] = 1;
        if !self.finish() {
            let m = ai_move(&self.board);
            self.board[m] = 2;
            self.reveal = Some((Instant::now(), m));
            self.finish();
        }
        act.save(json!({ "w": self.score.0, "l": self.score.1, "d": self.score.2 }));
    }
    fn interval_ms(&self) -> u32 {
        if self.thinking() {
            40
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Memory pairs ————————————————————————————————

const MEM_EMOJI: [&str; 8] = ["🍓", "🐙", "🚀", "🌵", "🎧", "🦊", "🍩", "⚡"];
const MEM_COLORS: [Col; 8] = [RED, ORANGE, YELLOW, GREEN, TEAL, BLUE, PURPLE, PINK];
const MM_CARD: u32 = 0;
const MM_NEW: u32 = 30;

fn new_deck(pairs: usize) -> Vec<u8> {
    let mut d: Vec<u8> = (0..pairs * 2).map(|i| (i % pairs) as u8).collect();
    for i in (1..d.len()).rev() {
        let j = rnd(i + 1);
        d.swap(i, j);
    }
    d
}

struct Memory {
    deck: Vec<u8>,
    open: Vec<usize>,
    done: Vec<usize>,
    moves: u32,
    close_at: Option<Instant>,
    /// When each card last turned (for the flip).
    turned: Vec<Option<Instant>>,
    best: serde_json::Map<String, Value>,
}

impl Memory {
    fn reset(&mut self, pairs: usize) {
        self.deck = new_deck(pairs);
        self.open.clear();
        self.done.clear();
        self.moves = 0;
        self.close_at = None;
        self.turned = vec![None; pairs * 2];
    }
    fn turn(&mut self, i: usize) {
        if let Some(t) = self.turned.get_mut(i) {
            *t = Some(Instant::now());
        }
    }
    fn animating(&self) -> bool {
        self.close_at.is_some() || self.turned.iter().flatten().any(|t| t.elapsed().as_millis() < 360)
    }
}

impl Widget for Memory {
    fn paint(&mut self, cx: &mut Cx) {
        let pairs = if cx.size == "large" || cx.size == "xlarge" { 8 } else { 6 };
        if !cx.preview {
            if self.deck.len() != pairs * 2 {
                self.reset(pairs);
            }
            if let Some(t) = self.close_at {
                if t.elapsed().as_millis() >= 750 {
                    self.close_at = None;
                    let open = std::mem::take(&mut self.open);
                    for i in open {
                        self.turn(i);
                    }
                }
            }
        }
        let (deck, open, done, moves): (Vec<u8>, Vec<usize>, Vec<usize>, u32) = if cx.preview {
            ([0u8, 3, 1, 5, 2, 4, 3, 0, 5, 2, 4, 1, 6, 7, 6, 7][..pairs * 2].to_vec(), vec![1, 4], vec![0, 7], 5)
        } else {
            (self.deck.clone(), self.open.clone(), self.done.clone(), self.moves)
        };
        let colors = cx.style == "colors";
        let (w, h) = (cx.w, cx.h);
        let won = done.len() == deck.len() && !deck.is_empty();
        let head = if won { format!("Solved in {moves} moves 🎉") } else { format!("Moves {moves}") };
        label(cx, &head, r(0.0, 0.0, w - 90.0, 18.0), Al::Left);
        let best = if cx.preview { None } else { self.best.get(&pairs.to_string()).and_then(|v| v.as_u64()) };
        if let Some(b) = best {
            sub(cx, &format!("Best {b}"), r(w - 110.0, 0.0, 84.0, 18.0), Al::Right);
        }
        icon_btn(cx, MM_NEW, w - 10.0, 9.0, 9.0, "↻");
        let top = 22.0;
        let gap = 4.0;
        let cols = pairs as f32;
        let cw = (w - gap * (cols - 1.0)) / cols;
        let ch = (h - top - gap) / 2.0;
        for (i, v) in deck.iter().enumerate() {
            let a = r((i % pairs) as f32 * (cw + gap), top + (i / pairs) as f32 * (ch + gap), cw, ch);
            let id = MM_CARD + i as u32;
            let hot = cx.hit(id, a);
            let up = open.contains(&i) || done.contains(&i);
            // the flip: shrink to an edge, then open on the other side
            let p = if cx.preview { 1.0 } else { self.turned.get(i).copied().flatten().map(|t| ms_since(t) / 350.0).unwrap_or(1.0).min(1.0) };
            let (face_up, sx) = if p < 0.5 { (!up, 1.0 - p * 2.0) } else { (up, (p - 0.5) * 2.0) };
            let (mx, my) = (a.left + cw / 2.0, a.top + ch / 2.0);
            let base = push_xf(cx, sx.max(0.02), 1.0, 0.0, mx, my, 0.0, 0.0);
            if face_up {
                let is_done = done.contains(&i);
                cx.fill(a, 7.0, (255, 255, 255, if is_done { 0.5 } else { 0.9 }));
                if colors {
                    cx.circle(mx, my, cw.min(ch) * 0.3, alpha(MEM_COLORS[*v as usize % 8], if is_done { 0.55 } else { 1.0 }));
                } else {
                    let es = (cw.min(ch) * 0.34).clamp(9.0, 22.0);
                    cx.emoji(MEM_EMOJI[*v as usize % 8], mx, my, es);
                }
            } else {
                cx.fill_h(a, 7.0, (91, 108, 255, 1.0), (138, 77, 255, 1.0));
                if hot {
                    cx.fill(a, 7.0, (255, 255, 255, 0.1));
                }
                cx.outline(inset(a, 0.5, 0.5), 7.0, (255, 255, 255, 0.25), 1.0);
            }
            pop_xf(cx, base);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let Ev::Click(id) = ev else { return };
        let pairs = self.deck.len() / 2;
        if id == MM_NEW {
            self.reset(pairs.max(6));
            return;
        }
        let i = (id - MM_CARD) as usize;
        if i >= self.deck.len() || self.open.len() >= 2 || self.open.contains(&i) || self.done.contains(&i) {
            return;
        }
        self.open.push(i);
        self.turn(i);
        if self.open.len() < 2 {
            return;
        }
        self.moves += 1;
        let (a, b) = (self.open[0], self.open[1]);
        if self.deck[a] == self.deck[b] {
            self.done.push(a);
            self.done.push(b);
            self.open.clear();
            if self.done.len() == self.deck.len() {
                let key = pairs.to_string();
                let prev = self.best.get(&key).and_then(|v| v.as_u64()).unwrap_or(u64::MAX);
                if (self.moves as u64) < prev {
                    self.best.insert(key, json!(self.moves));
                    act.save(Value::Object(self.best.clone()));
                }
            }
        } else {
            self.close_at = Some(Instant::now());
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.animating() {
            16
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Sketch pad ————————————————————————————————

const SK_PAD: u32 = 1;
const SK_INK: u32 = 10;
const SK_ERASER: u32 = 20;
const SK_CLEAR: u32 = 21;
const SK_MAX_POINTS: usize = 8000;

fn inks(paper: bool) -> [Col; 4] {
    if paper {
        [hexcol("#1f2937"), hexcol("#ef4444"), hexcol("#2563eb"), hexcol("#16a34a")]
    } else {
        [hexcol("#ffffff"), hexcol("#facc15"), hexcol("#5aa9ff"), hexcol("#f472b6")]
    }
}

struct Sketch {
    /// (ink, points in 0–1000 of the board)
    strokes: Vec<(u8, Vec<(u16, u16)>)>,
    ink: u8,
    eraser: bool,
    drawing: bool,
    unsaved: bool,
    board: (f32, f32, f32, f32),
}

impl Sketch {
    fn load(v: &Value) -> Vec<(u8, Vec<(u16, u16)>)> {
        let mut out = Vec::new();
        for s in v.get("s").and_then(|x| x.as_array()).into_iter().flatten() {
            let Some(a) = s.as_array() else { continue };
            let nums: Vec<u64> = a.iter().filter_map(|x| x.as_u64()).collect();
            if nums.len() < 3 {
                continue;
            }
            let pts = nums[1..].chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].min(1000) as u16, c[1].min(1000) as u16)).collect();
            out.push(((nums[0] % 4) as u8, pts));
        }
        out
    }
    fn state(&self) -> Value {
        let s: Vec<Value> = self
            .strokes
            .iter()
            .map(|(ink, pts)| {
                let mut v = vec![*ink as u32];
                for (x, y) in pts {
                    v.push(*x as u32);
                    v.push(*y as u32);
                }
                json!(v)
            })
            .collect();
        json!({ "s": s })
    }
    fn total(&self) -> usize {
        self.strokes.iter().map(|s| s.1.len()).sum()
    }
    fn norm(&self, x: f32, y: f32) -> (u16, u16) {
        let (bx, by, bw, bh) = self.board;
        (((x - bx) / bw.max(1.0) * 1000.0).clamp(0.0, 1000.0) as u16, ((y - by) / bh.max(1.0) * 1000.0).clamp(0.0, 1000.0) as u16)
    }
    fn erase(&mut self, x: f32, y: f32) {
        let (bx, by, bw, bh) = self.board;
        let rad = 8.0;
        let near = |p: &(u16, u16)| {
            let (px, py) = (bx + p.0 as f32 / 1000.0 * bw, by + p.1 as f32 / 1000.0 * bh);
            (px - x).powi(2) + (py - y).powi(2) <= rad * rad
        };
        let mut out = Vec::new();
        let mut changed = false;
        for (ink, pts) in self.strokes.drain(..) {
            let mut cur = Vec::new();
            for p in pts {
                if near(&p) {
                    changed = true;
                    if !cur.is_empty() {
                        out.push((ink, std::mem::take(&mut cur)));
                    }
                } else {
                    cur.push(p);
                }
            }
            if !cur.is_empty() {
                out.push((ink, cur));
            }
        }
        self.strokes = out;
        if changed {
            self.unsaved = true;
        }
    }
}

impl Widget for Sketch {
    fn paint(&mut self, cx: &mut Cx) {
        let paper = cx.style == "paper";
        let ink_cols = inks(paper);
        let (w, h) = (cx.w, cx.h);
        if self.drawing && cx.pressed != Some(SK_PAD) {
            self.drawing = false;
        }
        let tools_w = 24.0;
        let board = r(0.0, 0.0, w - tools_w - 8.0, h);
        self.board = (board.left, board.top, rw(&board), rh(&board));
        cx.hit(SK_PAD, board);
        cx.fill(board, 12.0, if paper { hexcol("#fbfaf5") } else { (20, 30, 26, 0.42) });
        if !paper {
            cx.outline(inset(board, 0.5, 0.5), 12.0, (255, 255, 255, 0.08), 1.0);
        }
        let (bw, bh) = (rw(&board), rh(&board));
        if cx.preview {
            let pts: Vec<(f32, f32)> = (0..=((bw * 0.8) / 4.0) as i32).map(|k| {
                let x = k as f32 * 4.0;
                (bw * 0.1 + x, bh / 2.0 + (x / 18.0).sin() * bh * 0.22)
            }).collect();
            cx.polyline(&pts, ink_cols[0], 3.0, None);
            cx.circle(bw * 0.82, bh * 0.28, 7.0, ink_cols[1]);
        } else {
            for (ink, pts) in &self.strokes {
                let col = ink_cols[*ink as usize % 4];
                let p: Vec<(f32, f32)> = pts.iter().map(|(x, y)| (board.left + *x as f32 / 1000.0 * bw, board.top + *y as f32 / 1000.0 * bh)).collect();
                if p.len() == 1 {
                    cx.circle(p[0].0, p[0].1, 1.6, col);
                } else {
                    cx.polyline(&p, col, 3.0, None);
                }
            }
            if self.strokes.is_empty() {
                cx.text("Draw here", board, 12.0, 500, Al::Center, if paper { (0, 0, 0, 0.3) } else { (255, 255, 255, 0.4) });
            }
        }
        // tools, in a column
        let tx = w - tools_w / 2.0;
        let n_tools = 6.0;
        let step = ((h - 4.0) / n_tools).min(26.0);
        let mut y = (h - step * n_tools) / 2.0 + step / 2.0;
        for (i, col) in ink_cols.iter().enumerate() {
            let id = SK_INK + i as u32;
            let hot = cx.hit(id, r(tx - 11.0, y - 11.0, 22.0, 22.0));
            let on = !self.eraser && self.ink as usize == i && !cx.preview || cx.preview && i == 0;
            let rad = if on { 8.0 } else if hot { 9.5 } else { 9.0 };
            if on {
                cx.circle(tx, y, rad + 4.0, WHITE);
                cx.circle(tx, y, rad + 2.0, (20, 20, 26, 0.6));
            }
            cx.circle(tx, y, rad, *col);
            cx.ring_line(tx, y, rad - 0.5, (0, 0, 0, 0.25), 1.0);
            y += step;
        }
        for (id, g, on) in [(SK_ERASER, "⌫", self.eraser && !cx.preview), (SK_CLEAR, "✕", false)] {
            let a = r(tx - 12.0, y - 10.0, 24.0, 20.0);
            let hot = cx.hit(id, a);
            cx.fill(a, 6.0, if on { (10, 132, 255, 1.0) } else if hot { (255, 255, 255, 0.24) } else { (255, 255, 255, 0.14) });
            cx.text(g, a, 11.0, 600, Al::Center, WHITE);
            y += step;
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Drag(SK_PAD, x, y) => {
                let (bx, by, bw, bh) = self.board;
                let (x, y) = (x.clamp(bx, bx + bw), y.clamp(by, by + bh));
                if self.eraser {
                    self.erase(x, y);
                    self.drawing = true;
                    return;
                }
                if !self.drawing {
                    if self.unsaved {
                        act.save(self.state());
                        self.unsaved = false;
                    }
                    self.strokes.push((self.ink, Vec::new()));
                    self.drawing = true;
                }
                if self.total() >= SK_MAX_POINTS {
                    return;
                }
                let p = self.norm(x, y);
                if let Some(last) = self.strokes.last_mut() {
                    let close = last.1.last().is_some_and(|q| {
                        let dx = (q.0 as f32 - p.0 as f32) / 1000.0 * bw;
                        let dy = (q.1 as f32 - p.1 as f32) / 1000.0 * bh;
                        dx * dx + dy * dy < 2.0
                    });
                    if !close {
                        last.1.push(p);
                        self.unsaved = true;
                    }
                }
            }
            Ev::Click(id) => {
                match id {
                    SK_PAD => self.drawing = false,
                    SK_ERASER => self.eraser = !self.eraser,
                    SK_CLEAR => {
                        self.strokes.clear();
                        self.unsaved = true;
                    }
                    _ if (SK_INK..SK_INK + 4).contains(&id) => {
                        self.ink = (id - SK_INK) as u8;
                        self.eraser = false;
                    }
                    _ => {}
                }
                if self.unsaved {
                    act.save(self.state());
                    self.unsaved = false;
                }
            }
            _ => {}
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.drawing {
            16
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— New Year countdown ————————————————————————————————

struct NewYear;

impl Widget for NewYear {
    fn paint(&mut self, cx: &mut Cx) {
        let now = if cx.preview { Local.with_ymd_and_hms(2026, 12, 16, 14, 25, 30).single().unwrap_or(cx.now) } else { cx.now };
        let year = now.year();
        let start = Local.with_ymd_and_hms(year, 1, 1, 0, 0, 0).single().unwrap_or(now);
        let target = Local.with_ymd_and_hms(year + 1, 1, 1, 0, 0, 0).single().unwrap_or(now + CDur::days(1));
        let left = (target - now).num_milliseconds().max(0);
        let done = (now - start).num_milliseconds() as f64 / (target - start).num_milliseconds().max(1) as f64;
        let d = left / 86_400_000;
        let hh = (left % 86_400_000) / 3_600_000;
        let mm = (left % 3_600_000) / 60_000;
        let ss = (left % 60_000) / 1000;
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        if now.month() == 1 && now.day() == 1 {
            let fs = (card_h * 0.18).clamp(16.0, 30.0);
            cx.emoji("🎆", w / 2.0, h / 2.0 - fs * 0.9, fs * 1.4);
            cx.text(&format!("Happy {year}!"), r(0.0, h / 2.0 + fs * 0.2, w, fs * 1.3), fs, 700, Al::Center, WHITE);
            return;
        }
        if cx.style == "ring" {
            let small = w < 200.0;
            let ring = if cx.size == "large" || cx.size == "xlarge" { 118.0f32 } else { 84.0 }.min(h - 2.0);
            let rx = if small { w / 2.0 } else { ring / 2.0 };
            let ry = if small { ring / 2.0 + ((h - ring - if small { 14.0 } else { 0.0 }) / 2.0).max(0.0) } else { h / 2.0 };
            cx.ring(rx, ry, ring / 2.0 - 4.0, 8.0, done as f32, YELLOW, (255, 255, 255, 0.12));
            let pct = format!("{}%", (done * 100.0).floor() as i32);
            cx.text(&pct, r(rx - ring / 2.0, ry - 12.0, ring, 24.0), 16.0, 700, Al::Center, WHITE);
            if small {
                cx.text(&format!("{d} days to {}", year + 1), r(0.0, h - 14.0, w, 14.0), 11.0, 500, Al::Center, DIM);
                return;
            }
            let x = ring + 14.0;
            let iw = w - x;
            let big = format!("{:.1}% done", done * 100.0);
            let bf = cx.fit(&big, iw, (card_h * 0.15).clamp(15.0, 26.0), 700);
            let block = 14.0 + bf * 1.25 + 16.0;
            let y = ((h - block) / 2.0).max(0.0);
            label(cx, &format!("{year} is"), r(x, y, iw, 14.0), Al::Left);
            cx.text(&big, r(x, y + 14.0, iw, bf * 1.25), bf, 700, Al::Left, WHITE);
            let s = format!("{d} day{} to {} 🎆", if d == 1 { "" } else { "s" }, year + 1);
            let sf = cx.fit(&s, iw, 11.5, 500);
            cx.text(&s, r(x, y + 14.0 + bf * 1.25, iw, 16.0), sf, 500, Al::Left, DIM);
            return;
        }
        label(cx, &format!("Until {} 🎆", year + 1), r(0.0, 0.0, w, 14.0), Al::Left);
        let units = [(d, "days"), (hh, "hrs"), (mm, "min"), (ss, "sec")];
        let gap = 6.0;
        let tw = (w - gap * 3.0) / 4.0;
        let top = 20.0;
        let th = h - top;
        for (i, (v, l)) in units.iter().enumerate() {
            let a = r(i as f32 * (tw + gap), top, tw, th);
            cx.fill(a, 10.0, (255, 255, 255, 0.1));
            let s = if *l == "days" { v.to_string() } else { format!("{v:02}") };
            let fs = cx.fit(&s, tw - 6.0, (card_h * 0.24).clamp(18.0, 44.0).min(th * 0.55), 700);
            let block = fs * 1.1 + 12.0;
            let y = a.top + (th - block) / 2.0;
            cx.text(&s, r(a.left, y, tw, fs * 1.1), fs, 700, Al::Center, WHITE);
            cx.text(l, r(a.left, y + fs * 1.1, tw, 12.0), 10.0, 600, Al::Center, (255, 255, 255, 0.6));
        }
    }
    fn interval_ms(&self) -> u32 {
        1000
    }
}

// ———————————————————————————————— Quote of the day ————————————————————————————————

const QUOTES: [(&str, &str); 28] = [
    ("The journey of a thousand miles begins with one step.", "Lao Tzu"),
    ("It does not matter how slowly you go as long as you do not stop.", "Confucius"),
    ("Well done is better than well said.", "Benjamin Franklin"),
    ("Luck is what happens when preparation meets opportunity.", "Seneca"),
    ("Waste no more time arguing what a good man should be. Be one.", "Marcus Aurelius"),
    ("Do what you can, with what you have, where you are.", "Theodore Roosevelt"),
    ("Simplicity is the ultimate sophistication.", "Leonardo da Vinci"),
    ("Nothing is impossible to a willing heart.", "John Heywood"),
    ("Act as if what you do makes a difference. It does.", "William James"),
    ("Go confidently in the direction of your dreams.", "Henry David Thoreau"),
    ("Little by little, one travels far.", "Proverb"),
    ("Fall seven times, stand up eight.", "Japanese proverb"),
    ("Begin, be bold, and venture to be wise.", "Horace"),
    ("Knowing is not enough; we must apply.", "Goethe"),
    ("Whatever you are, be a good one.", "Abraham Lincoln"),
    ("He who has a why to live can bear almost any how.", "Nietzsche"),
    ("Patience is bitter, but its fruit is sweet.", "Rousseau"),
    ("Energy and persistence conquer all things.", "Benjamin Franklin"),
    ("To be prepared is half the victory.", "Cervantes"),
    ("Dwell on the beauty of life.", "Marcus Aurelius"),
    ("The best time to plant a tree was twenty years ago. The second best time is now.", "Proverb"),
    ("Hope is a waking dream.", "Aristotle"),
    ("Keep your face always toward the sunshine.", "Walt Whitman"),
    ("The best way out is always through.", "Robert Frost"),
    ("Well begun is half done.", "Aristotle"),
    ("He who is brave is free.", "Seneca"),
    ("Every day is a new life to a wise man.", "Dale Carnegie"),
    ("What we think, we become.", "Buddha"),
];
const QT_NEXT: u32 = 1;

struct Quote {
    offset: u32,
}

impl Widget for Quote {
    fn paint(&mut self, cx: &mut Cx) {
        let bold = cx.style == "bold";
        let idx = if cx.preview { 9 } else { (day_seed(cx.now.date_naive()) + self.offset) as usize % QUOTES.len() };
        let (text, who) = QUOTES[idx];
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let foot = 20.0;
        let ta = r(0.0, 0.0, w, h - foot - 4.0);
        let weight = if bold { 700 } else { 400 };
        let shown = if bold { text.to_string() } else { format!("“{text}”") };
        let max = if text.len() > 60 { (card_h * 0.12).clamp(12.0, 22.0) } else if bold { (card_h * 0.16).clamp(14.0, 28.0) } else { (card_h * 0.15).clamp(14.0, 26.0) };
        let fs = fit_wrap(cx, &shown, &ta, max, 9.0, weight, 4);
        wrapped(cx, &shown, ta, fs, weight, Al::Left, WHITE, 4);
        let wtxt = if bold { format!("— {}", who.to_uppercase()) } else { format!("— {who}") };
        let wf = if bold { 10.5 } else { 11.5 };
        cx.text(&wtxt, r(0.0, h - foot, w - 28.0, foot), wf, if bold { 700 } else { 500 }, Al::Left, (255, 255, 255, 0.65));
        icon_btn(cx, QT_NEXT, w - 10.0, h - foot / 2.0, 10.0, "↻");
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(QT_NEXT) = ev {
            self.offset += 1;
            act.save(json!(self.offset));
        }
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ———————————————————————————————— Fortune cookie ————————————————————————————————

const FORTUNES: [&str; 20] = [
    "A pleasant surprise is waiting for you.",
    "Your next idea will be a good one. Write it down.",
    "Today is a great day to finish something small.",
    "Someone is quietly grateful you exist.",
    "A short walk will bring a big thought.",
    "The bug you're hunting is in the last place you look.",
    "Good news will travel a long way to reach you.",
    "Your patience is about to pay off.",
    "Say yes to the next small adventure.",
    "What you lost will turn up somewhere unexpected.",
    "A clear desk invites a clear mind.",
    "Laughter is in your near future.",
    "The best snack is the one you share.",
    "An old friend is thinking of you.",
    "Ship it. It's better than you think.",
    "Rest is part of the work.",
    "A new skill is closer than it looks.",
    "Fortune favors the well-hydrated.",
    "Kindness you give returns to you doubled.",
    "Tomorrow's you will thank today's you.",
];
const FC_COOKIE: u32 = 1;

struct Fortune {
    st: Option<(String, Vec<u32>)>,
    crack: Option<Instant>,
}

impl Fortune {
    fn cracking(&self) -> bool {
        self.crack.is_some_and(|t| ms_since(t) < 550.0)
    }
}

impl Widget for Fortune {
    fn paint(&mut self, cx: &mut Cx) {
        let st = if cx.preview { Some((FORTUNES[0].to_string(), vec![7, 14, 23, 31, 42])) } else { self.st.clone() };
        let cracking = !cx.preview && self.cracking();
        let (w, h) = (cx.w, cx.h);
        let card_h = h + 28.0;
        let small = w < 200.0;
        let size = if small { (h * 0.32).clamp(22.0, 34.0) } else { (card_h * 0.4).clamp(30.0, 70.0).min(h * 0.8) };
        let (ccx, ccy) = if small { (w / 2.0, size * 0.6) } else { (size * 0.75, h / 2.0) };
        let ca = r(ccx - size * 0.75, ccy - size * 0.6, size * 1.5, size * 1.2);
        let hot = cx.hit(FC_COOKIE, ca);
        let mut rot = 0.0;
        let mut sc = if hot { 1.08 } else { 1.0 };
        if let (true, Some(t)) = (cracking, self.crack) {
            let p = ms_since(t) / 550.0;
            rot = (p * std::f32::consts::TAU * 3.0).sin() * 12.0f32.to_radians() * (1.0 - p);
            sc = 1.0 + 0.12 * (p * std::f32::consts::PI).sin();
        }
        let base = push_xf(cx, sc, sc, rot, ccx, ccy, 0.0, 0.0);
        cx.emoji("🥠", ccx, ccy, size * 0.5);
        pop_xf(cx, base);
        let slip = if small { r(0.0, size * 1.2 + 2.0, w, h - size * 1.2 - 2.0) } else { r(size * 1.5 + 8.0, 0.0, w - size * 1.5 - 8.0, h) };
        match st {
            Some((text, nums)) if !cracking => {
                let nh = 14.0;
                let pa_max = r(slip.left, slip.top, rw(&slip), rh(&slip) - nh - 4.0);
                let fs = fit_wrap(cx, &text, &inset(pa_max, 7.0, 5.0), (card_h * 0.1).clamp(11.5, 16.0), 9.0, 500, 4);
                let lines = wrap(cx, &text, fs, 500, rw(&pa_max) - 14.0).len().max(1);
                let ph = (lines as f32 * fs * 1.25 + 10.0).min(rh(&pa_max));
                let py = slip.top + ((rh(&slip) - ph - nh - 4.0) / 2.0).max(0.0);
                let pa = r(slip.left, py, rw(&slip), ph);
                cx.fill(r(pa.left, pa.top + 2.0, rw(&pa), ph), 4.0, (0, 0, 0, 0.18));
                cx.fill(pa, 4.0, hexcol("#fdfbf3"));
                wrapped(cx, &text, inset(pa, 7.0, 5.0), fs, 500, Al::Left, hexcol("#3a332a"), 4);
                let ns = format!("Lucky {}", nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" · "));
                let nf = cx.fit(&ns, rw(&slip), 10.5, 500);
                cx.text(&ns, r(slip.left, py + ph + 4.0, rw(&slip), nh), nf, 500, Al::Left, (255, 255, 255, 0.65));
            }
            _ => {
                let msg = if cracking { "Cracking…" } else { "Tap the cookie for your fortune." };
                wrapped(cx, msg, slip, 11.5, 500, if small { Al::Center } else { Al::Left }, DIM, 3);
            }
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(FC_COOKIE) = ev {
            if self.cracking() {
                return;
            }
            self.crack = Some(Instant::now());
            let mut nums: Vec<u32> = Vec::new();
            while nums.len() < 5 {
                let n = 1 + rnd(49) as u32;
                if !nums.contains(&n) {
                    nums.push(n);
                }
            }
            nums.sort_unstable();
            let pool: Vec<&str> = FORTUNES.iter().copied().filter(|f| self.st.as_ref().is_none_or(|s| s.0 != *f)).collect();
            let text = pool[rnd(pool.len())].to_string();
            act.save(json!({ "text": text, "nums": nums }));
            self.st = Some((text, nums));
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.cracking() || self.crack.is_some_and(|t| ms_since(t) < 700.0) {
            16
        } else {
            60_000
        }
    }
}

// ———————————————————————————————— Mood ————————————————————————————————

const MOODS: [&str; 5] = ["😞", "😕", "😐", "🙂", "😄"];
const MOOD_TINT: [Col; 5] = [PURPLE, BLUE, TEAL, GREEN, YELLOW];
const MD_PICK: u32 = 0;

struct Mood {
    log: serde_json::Map<String, Value>,
    today: String,
}

fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

impl Widget for Mood {
    fn paint(&mut self, cx: &mut Cx) {
        let today_d = cx.now.date_naive();
        self.today = day_key(today_d);
        let log: serde_json::Map<String, Value> = if cx.preview {
            let mut m = serde_json::Map::new();
            for (i, v) in [3, 4, 2, 3, 4, 1, 3].iter().enumerate() {
                m.insert(day_key(today_d - CDur::days(i as i64)), json!(v));
            }
            m
        } else {
            self.log.clone()
        };
        let cur = log.get(&self.today).and_then(|v| v.as_u64()).map(|v| v as usize);
        let (w, h) = (cx.w, cx.h);
        label(cx, if cur.is_some() { "Today you feel" } else { "How are you today?" }, r(0.0, 0.0, w, 14.0), Al::Left);
        let pick_h = (h * 0.3).clamp(24.0, 40.0);
        let gap = 4.0;
        let bw = (w - gap * 4.0) / 5.0;
        for (i, m) in MOODS.iter().enumerate() {
            let a = r(i as f32 * (bw + gap), 17.0, bw, pick_h);
            let id = MD_PICK + i as u32;
            let hot = cx.hit(id, a);
            let on = cur == Some(i);
            if on {
                cx.fill(a, 10.0, (255, 255, 255, 0.2));
            } else if hot {
                cx.fill(a, 10.0, (255, 255, 255, 0.1));
            }
            let es = (pick_h * 0.36).min(bw * 0.4).clamp(8.0, 14.0) * if on || hot { 1.12 } else { 1.0 };
            cx.emoji(m, a.left + bw / 2.0, a.top + pick_h / 2.0, es);
        }
        // the week
        let wy = 17.0 + pick_h + 6.0;
        let letter_h = 12.0;
        let bar_h = (h - wy - letter_h - 2.0).max(6.0);
        let cw = w / 7.0;
        for i in 0..7 {
            let day = today_d - CDur::days(6 - i as i64);
            let key = day_key(day);
            let v = log.get(&key).and_then(|v| v.as_u64()).map(|v| (v as usize).min(4));
            let x = i as f32 * cw + cw / 2.0;
            let bwid = (cw * 0.5).min(14.0);
            let track = r(x - bwid / 2.0, wy, bwid, bar_h);
            match v {
                Some(v) => {
                    let fh = bar_h * (30.0 + v as f32 * 17.5) / 100.0;
                    cx.fill(r(track.left, track.bottom - fh, bwid, fh), 3.0, MOOD_TINT[v]);
                }
                None => cx.fill(r(track.left, track.bottom - 4.0, bwid, 4.0), 2.0, (255, 255, 255, 0.15)),
            }
            let letter = day.format("%a").to_string().chars().next().unwrap_or(' ').to_string();
            let is_today = key == self.today;
            cx.text(&letter, r(x - cw / 2.0, wy + bar_h + 2.0, cw, letter_h), 9.5, if is_today { 700 } else { 500 }, Al::Center, if is_today { WHITE } else { (255, 255, 255, 0.55) });
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if (MD_PICK..MD_PICK + 5).contains(&id) && !self.today.is_empty() {
                self.log.insert(self.today.clone(), json!(id - MD_PICK));
                act.save(Value::Object(self.log.clone()));
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        60_000
    }
}

// ———————————————————————————————— Shijima ————————————————————————————————

const SJ_TOGGLE: u32 = 1;

fn momo_uri(sit: bool) -> &'static str {
    use base64::Engine;
    use std::sync::OnceLock;
    static UP: OnceLock<String> = OnceLock::new();
    static SIT: OnceLock<String> = OnceLock::new();
    let enc = |b: &[u8]| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b));
    if sit {
        SIT.get_or_init(|| enc(include_bytes!("../../../../public/shijima/momo-sit.png")))
    } else {
        UP.get_or_init(|| enc(include_bytes!("../../../../public/shijima/momo.png")))
    }
}

struct Shijima {
    on: bool,
    names: String,
    read_at: Option<Instant>,
}

impl Widget for Shijima {
    fn paint(&mut self, cx: &mut Cx) {
        if !cx.preview && self.read_at.is_none_or(|t| t.elapsed().as_secs() >= 4) {
            let s = crate::shimeji::shijima_status(cx.app.clone());
            self.on = s.enabled;
            self.names = s.mascots.join(", ");
            self.read_at = Some(Instant::now());
        }
        let on = !cx.preview && self.on;
        let names = if self.names.is_empty() || cx.preview { "Momo".to_string() } else { self.names.clone() };
        let (w, h) = (cx.w, cx.h);
        let btn_h = 28.0;
        let art = (h - btn_h - 8.0).min(64.0).max(24.0);
        let top_h = h - btn_h - 6.0;
        let ay = (top_h - art) / 2.0;
        // a hop now and then while out
        let mut hop = 0.0;
        let mut tilt = 0.0;
        if on {
            let p = (cx.now.timestamp_millis() % 2400) as f32 / 2400.0;
            if p > 0.7 && p < 0.86 {
                let k = if p < 0.78 { (p - 0.7) / 0.08 } else { 1.0 - (p - 0.78) / 0.08 };
                hop = -8.0 * k;
                tilt = (-4.0f32 * k).to_radians();
            }
        }
        if let Some(bmp) = cx.image(momo_uri(!on)) {
            let sz = unsafe { bmp.GetSize() };
            let k = (art / sz.width.max(1.0)).min(art / sz.height.max(1.0));
            let (iw, ih) = (sz.width * k, sz.height * k);
            let (ix, iy) = (2.0 + (art - iw) / 2.0, ay + (art - ih) / 2.0);
            let base = push_xf(cx, 1.0, 1.0, tilt, ix + iw / 2.0, iy + ih, 0.0, hop);
            cx.draw_image(&bmp, r(ix, iy, iw, ih), 0.0);
            pop_xf(cx, base);
        } else {
            cx.emoji("🐾", 2.0 + art / 2.0, ay + art / 2.0, art * 0.4);
        }
        let x = art + 12.0;
        let tw = w - x;
        let status = if on { "Out on your desktop" } else { "Napping" };
        let sf = cx.fit(status, tw, 14.0, 700);
        cx.text(status, r(x, top_h / 2.0 - 18.0, tw, 19.0), sf, 700, Al::Left, WHITE);
        cx.text(&names, r(x, top_h / 2.0 + 1.0, tw, 16.0), 11.5, 500, Al::Left, alpha(WHITE, 0.65));
        let ba = r(0.0, h - btn_h, w, btn_h);
        let hot = cx.hit(SJ_TOGGLE, ba);
        let pressed = cx.is_pressed(SJ_TOGGLE);
        let bg: Col = if on { (255, 255, 255, if hot { 0.16 } else { 0.08 }) } else { lift(hexcol("#e2643e"), hot) };
        cx.fill(if pressed { inset(ba, 1.0, 1.0) } else { ba }, 14.0, bg);
        cx.text(if on { "Put away" } else { "Let them out" }, ba, 12.5, 600, Al::Center, WHITE);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(SJ_TOGGLE) = ev {
            let next = !self.on;
            self.on = next;
            self.read_at = Some(Instant::now());
            let app = act.app.clone();
            std::thread::spawn(move || {
                let _ = crate::shimeji::shijima_set_enabled(app, next);
            });
        }
    }
    fn interval_ms(&self) -> u32 {
        // only its words change (on/off, names): no need to redraw the desktop often
        if self.read_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
            250
        } else {
            4000
        }
    }
}

// ———————————————————————————————— registry ————————————————————————————————

fn u(v: &Value, k: &str, d: u64) -> u64 {
    v.get(k).and_then(|x| x.as_u64()).unwrap_or(d)
}

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "fun.calculator",
            label: "Calculator",
            blurb: "A pocket calculator",
            icon: "🧮",
            category: "fun",
            sizes: &["large", "xlarge", "medium"],
            styles: &[("ios", "Classic"), ("minimal", "Minimal")],
            glass: true,
            make: |_| Box::new(Calculator { s: calc0() }),
        },
        Def {
            id: "fun.converter",
            label: "Unit converter",
            blurb: "Length, weight, temperature and speed",
            icon: "📐",
            category: "fun",
            sizes: &["medium", "large", "small"],
            styles: &[("length", "Length"), ("weight", "Weight"), ("temp", "Temperature"), ("speed", "Speed")],
            glass: true,
            make: |v| {
                let s = v.get("kind").and_then(|k| k.as_str()).map(|k| {
                    let d = conv_default(k);
                    ConvS {
                        kind: d.kind,
                        v: v.get("v").and_then(|x| x.as_str()).unwrap_or(&d.v).to_string(),
                        from: v.get("from").and_then(|x| x.as_str()).unwrap_or(&d.from).to_string(),
                        to: v.get("to").and_then(|x| x.as_str()).unwrap_or(&d.to).to_string(),
                    }
                });
                Box::new(Converter { s })
            },
        },
        Def {
            id: "fun.tip",
            label: "Tip & split",
            blurb: "Work out the tip and who pays what",
            icon: "🧾",
            category: "fun",
            sizes: &["medium", "large", "xlarge"],
            styles: &[("glass", "Glass"), ("receipt", "Receipt")],
            glass: true,
            make: |v| {
                Box::new(TipSplit {
                    bill: v.get("bill").and_then(|x| x.as_str()).unwrap_or("64.80").to_string(),
                    tip: u(&v, "tip", 18) as u32,
                    people: u(&v, "people", 2).clamp(1, 50) as u32,
                })
            },
        },
        Def {
            id: "fun.dice",
            label: "Dice",
            blurb: "Roll one to three dice",
            icon: "🎲",
            category: "fun",
            sizes: &["small", "medium", "large"],
            styles: &[("classic", "Classic"), ("neon", "Neon")],
            glass: true,
            make: |v| {
                let mut vals = [5, 3, 6];
                if let Some(a) = v.get("vals").and_then(|x| x.as_array()) {
                    for (i, x) in a.iter().take(3).enumerate() {
                        vals[i] = x.as_u64().unwrap_or(1).clamp(1, 6) as u32;
                    }
                }
                Box::new(Dice { n: u(&v, "n", 2).clamp(1, 3) as usize, vals, roll: None })
            },
        },
        Def {
            id: "fun.coin",
            label: "Coin flip",
            blurb: "Heads or tails, with a tally",
            icon: "🪙",
            category: "fun",
            sizes: &["small", "medium"],
            styles: &[("gold", "Gold"), ("silver", "Silver")],
            glass: true,
            make: |v| {
                let side = if v.get("side").and_then(|x| x.as_str()) == Some("T") { 'T' } else { 'H' };
                Box::new(CoinFlip { side, h: u(&v, "h", 0) as u32, t: u(&v, "t", 0) as u32, anim: None })
            },
        },
        Def {
            id: "fun.decide",
            label: "Decision maker",
            blurb: "Let chance decide",
            icon: "🤔",
            category: "fun",
            sizes: &["small", "medium"],
            styles: &[("yesno", "Yes / No"), ("list", "Pick from a list"), ("number", "Random number")],
            glass: true,
            make: |v| Box::new(Decider { result: v.as_str().unwrap_or("").to_string(), spin: None, choices: vec![], range: (1, 100), style: String::new() }),
        },
        Def {
            id: "fun.8ball",
            label: "Magic 8-ball",
            blurb: "Ask a question, shake for an answer",
            icon: "🎱",
            category: "fun",
            sizes: &["small", "medium", "large"],
            styles: &[],
            glass: true,
            make: |_| Box::new(EightBall { answer: None, shake: None }),
        },
        Def {
            id: "fun.color",
            label: "Colors",
            blurb: "A color of the day and palettes; tap to copy",
            icon: "🎨",
            category: "fun",
            sizes: &["medium", "small", "large"],
            styles: &[("palette", "Palette"), ("day", "Color of the day")],
            glass: true,
            make: |v| Box::new(ColorWidget { seed: v.as_u64().unwrap_or(20_261_216) as u32, flash: None, hexes: vec![] }),
        },
        Def {
            id: "fun.password",
            label: "Password generator",
            blurb: "Made on this computer; tap to copy",
            icon: "🔐",
            category: "fun",
            sizes: &["medium", "small", "large"],
            styles: &[("strong", "Strong"), ("memorable", "Memorable"), ("pin", "PIN")],
            glass: true,
            make: |_| Box::new(PasswordGen { pw: String::new(), kind: String::new(), len: 0, flash: None }),
        },
        Def {
            id: "fun.counter",
            label: "Counter",
            blurb: "Count anything with a tap",
            icon: "🔢",
            category: "fun",
            sizes: &["small", "medium"],
            styles: &[("big", "Big number"), ("tally", "Tally marks")],
            glass: true,
            make: |v| Box::new(Counter { n: v.as_u64().unwrap_or(0), style: String::new() }),
        },
        Def {
            id: "fun.breathe",
            label: "Breathe",
            blurb: "A guided breathing exercise",
            icon: "🫧",
            category: "fun",
            sizes: &["small", "medium", "large"],
            styles: &[("box", "Box 4-4-4-4"), ("relax", "Relax 4-7-8")],
            glass: true,
            make: |v| Box::new(Breathe { start: None, sessions: v.as_u64().unwrap_or(0) as u32 }),
        },
        Def {
            id: "fun.tictactoe",
            label: "Tic-tac-toe",
            blurb: "Play against the computer",
            icon: "❌",
            category: "fun",
            sizes: &["medium", "large", "small"],
            styles: &[],
            glass: true,
            make: |v| Box::new(TicTacToe { board: [0; 9], score: (u(&v, "w", 0) as u32, u(&v, "l", 0) as u32, u(&v, "d", 0) as u32), reveal: None }),
        },
        Def {
            id: "fun.memory",
            label: "Memory pairs",
            blurb: "Find the matching cards",
            icon: "🃏",
            category: "fun",
            sizes: &["medium", "large", "xlarge"],
            styles: &[("emoji", "Emoji"), ("colors", "Colors")],
            glass: true,
            make: |v| {
                Box::new(Memory {
                    deck: vec![],
                    open: vec![],
                    done: vec![],
                    moves: 0,
                    close_at: None,
                    turned: vec![],
                    best: v.as_object().cloned().unwrap_or_default(),
                })
            },
        },
        Def {
            id: "fun.sketch",
            label: "Sketch pad",
            blurb: "Doodle on your desktop",
            icon: "✏️",
            category: "fun",
            sizes: &["large", "xlarge", "medium"],
            styles: &[("chalk", "Chalkboard"), ("paper", "Paper")],
            glass: true,
            make: |v| Box::new(Sketch { strokes: Sketch::load(&v), ink: 0, eraser: false, drawing: false, unsaved: false, board: (0.0, 0.0, 1.0, 1.0) }),
        },
        Def {
            id: "fun.newyear",
            label: "New Year countdown",
            blurb: "Time left until next year",
            icon: "🎆",
            category: "fun",
            sizes: &["small", "medium", "large"],
            styles: &[("digits", "Countdown"), ("ring", "Year progress")],
            glass: true,
            make: |_| Box::new(NewYear),
        },
        Def {
            id: "fun.quote",
            label: "Quote of the day",
            blurb: "A little motivation each day",
            icon: "💬",
            category: "fun",
            sizes: &["medium", "large", "small"],
            styles: &[("serif", "Serif"), ("bold", "Bold")],
            glass: true,
            make: |v| Box::new(Quote { offset: v.as_u64().unwrap_or(0) as u32 }),
        },
        Def {
            id: "fun.fortune",
            label: "Fortune cookie",
            blurb: "Crack one open",
            icon: "🥠",
            category: "fun",
            sizes: &["small", "medium"],
            styles: &[],
            glass: true,
            make: |v| {
                let st = v.get("text").and_then(|t| t.as_str()).map(|t| {
                    let nums = v.get("nums").and_then(|n| n.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x as u32).collect()).unwrap_or_default();
                    (t.to_string(), nums)
                });
                Box::new(Fortune { st, crack: None })
            },
        },
        Def {
            id: "fun.mood",
            label: "Mood tracker",
            blurb: "Log how you feel, see your week",
            icon: "🙂",
            category: "fun",
            sizes: &["small", "medium"],
            styles: &[],
            glass: true,
            make: |v| Box::new(Mood { log: v.as_object().cloned().unwrap_or_default(), today: String::new() }),
        },
        Def {
            id: "fun.shijima",
            label: "Shijima",
            blurb: "Desktop mascots: switch Momo and friends on",
            icon: "🐾",
            category: "fun",
            sizes: &["small", "medium"],
            styles: &[],
            glass: true,
            make: |_| Box::new(Shijima { on: false, names: String::new(), read_at: None }),
        },
    ]
}
