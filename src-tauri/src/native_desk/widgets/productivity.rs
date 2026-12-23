//! Productivity widgets (native): lists, notes, events, habits, timers, mail, boards.
//! Same ids and looks as the old web library (`src/widgets/library/productivity.tsx`).

use crate::connections::MailMessage;
use crate::models::{EventItem, Note};
use crate::native_desk::kit::*;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::Manager;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

type Db = crate::db::DbState;

// —— Hit ids (rows use ROW + i*4 + k) ——

const INPUT: u32 = 1;
const INPUT2: u32 = 2;
const B1: u32 = 10;
const B2: u32 = 11;
const B3: u32 = 12;
const DAY: u32 = 50;
const RING: u32 = 60;
const ROW: u32 = 100;

fn row_id(i: usize, k: u32) -> u32 {
    ROW + i as u32 * 4 + k
}
fn row_of(id: u32) -> Option<(usize, u32)> {
    (ROW..SETTINGS_IDS).contains(&id).then(|| (((id - ROW) / 4) as usize, (id - ROW) % 4))
}
/// Plain index ids (ROW + i) for grids of single buttons.
fn idx_of(id: u32) -> Option<usize> {
    (ROW..SETTINGS_IDS).contains(&id).then(|| (id - ROW) as usize)
}

// —— Small helpers ——

fn today() -> NaiveDate {
    Local::now().date_naive()
}
fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}
fn key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
fn uid() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    format!("{:x}{:x}", now_ms(), N.fetch_add(1, Ordering::Relaxed))
}
fn pick(style: &str, ids: &[&'static str]) -> &'static str {
    ids.iter().copied().find(|s| *s == style).unwrap_or(ids[0])
}
/// A setting as text (numbers too).
fn ostr(opts: &Value, k: &str) -> String {
    match opts.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
/// A positive number setting, or `fallback`.
fn onum(opts: &Value, k: &str, fallback: f64) -> f64 {
    ostr(opts, k).trim().parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0).unwrap_or(fallback)
}
fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
fn hex(col: Col) -> String {
    format!("#{:02x}{:02x}{:02x}", col.0, col.1, col.2)
}
fn hsl(h: f32, s: f32, l: f32) -> Col {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (f(r1), f(g1), f(b1), 1.0)
}
fn short_date(d: NaiveDate) -> String {
    d.format("%b %-d").to_string()
}

/// Typing into one of the widget's own one-line fields.
#[derive(Default)]
struct Entry {
    s: String,
}

impl Entry {
    /// Some(text) when Enter submits a non-empty line.
    fn ev(&mut self, ev: &Ev, id: u32) -> Option<String> {
        match *ev {
            Ev::Char(h, ch) if h == id => {
                if self.s.chars().count() < 300 {
                    self.s.push(ch);
                }
                None
            }
            Ev::Key(h, 8) if h == id => {
                self.s.pop();
                None
            }
            Ev::Key(h, 13) if h == id => {
                let t = self.s.trim().to_string();
                self.s.clear();
                (!t.is_empty()).then_some(t)
            }
            _ => None,
        }
    }
}

/// Edits a setting typed into the edit-mode fields (SETTINGS_IDS + i ↔ keys[i]).
fn opt_edit(ev: &Ev, act: &mut Act, keys: &[&str]) -> bool {
    let (id, ch) = match *ev {
        Ev::Char(id, ch) => (id, Some(ch)),
        Ev::Key(id, 8) => (id, None),
        _ => return false,
    };
    if id < SETTINGS_IDS {
        return false;
    }
    let Some(k) = keys.get((id - SETTINGS_IDS) as usize) else { return false };
    let mut s = ostr(act.opts, k);
    match ch {
        Some(c) => s.push(c),
        None => {
            s.pop();
        }
    }
    act.set_opt(k, Value::String(s));
    true
}

/// The last part of `s` that fits `width` (so the caret end stays visible).
fn tail_fit(cx: &mut Cx, s: &str, size: f32, weight: u32, width: f32) -> String {
    if cx.text_w(s, size, weight) <= width {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut start = chars.len().saturating_sub((width / (size * 0.42)).max(1.0) as usize);
    loop {
        let t: String = chars[start..].iter().collect();
        if start + 1 >= chars.len() || cx.text_w(&t, size, weight) <= width {
            return t;
        }
        start += 1;
    }
}

/// Wrapped text that keeps its end in view (drops leading lines that do not fit).
fn para_tail(cx: &mut Cx, s: &str, area: Rect, size: f32, weight: u32, col: Col) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let mut text = s.to_string();
    while cx.para_h(&text, size, weight, w) > h {
        match text.find('\n') {
            Some(i) => text = text[i + 1..].to_string(),
            None => {
                // one long line: keep its tail
                let n = text.chars().count();
                if n < 8 {
                    break;
                }
                text = text.chars().skip(n / 6).collect();
            }
        }
    }
    cx.para(&text, area, size, weight, col);
}

// —— Shared drawing ——

/// The panel header: icon, title, and a dim note on the right. Returns where content starts.
fn head(cx: &mut Cx, icon: &str, title: &str, right: Option<&str>) -> f32 {
    let rw = right.map(|s| cx.text_w(s, 11.5, 500) + 8.0).unwrap_or(0.0);
    cx.emoji(icon, 7.0, 8.0, 10.5);
    cx.text(title, r(19.0, 0.0, (cx.w - 19.0 - rw).max(10.0), 16.0), 12.5, 650, Al::Left, WHITE);
    if let Some(s) = right {
        cx.text(s, r(0.0, 0.0, cx.w, 16.0), 11.5, 500, Al::Right, DIM);
    }
    22.0
}

/// A one-line text box (pw-input): hit `id`, text or placeholder, caret when focused.
fn input(cx: &mut Cx, id: u32, area: Rect, value: &str, ph: &str, bg: Col, ink: Col) {
    let focused = cx.focus == Some(id);
    let hover = cx.hit(id, area);
    let h = area.bottom - area.top;
    let rad = 9.0_f32.min(h / 2.0);
    cx.fill(area, rad, alpha(bg, if focused { 1.5 } else if hover { 1.25 } else { 1.0 }));
    if focused {
        cx.outline(area, rad, (90, 169, 255, 0.8), 1.4);
    }
    let size = if h < 26.0 { 12.0 } else { 13.0 };
    let iw = (area.right - area.left - 20.0).max(1.0);
    let inner = r(area.left + 10.0, area.top, iw, h);
    let shown = if value.is_empty() {
        cx.text(ph, inner, size, 400, Al::Left, alpha(ink, 0.5));
        String::new()
    } else {
        let t = tail_fit(cx, value, size, 500, iw - 3.0);
        cx.text(&t, inner, size, 500, Al::Left, ink);
        t
    };
    if focused && cx.caret_on {
        let x = (inner.left + cx.text_w(&shown, size, 500) + 1.0).min(inner.right);
        cx.fill(r(x, area.top + h * 0.22, 1.5, h * 0.56), 0.5, ink);
    }
}

const CHECK_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M2.5 6.4 5 8.8 9.6 3.4" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

/// The round check mark (pw-check).
fn check(cx: &mut Cx, x: f32, y: f32, on: bool, col: Col, dark: bool) {
    if on {
        cx.circle(x, y, 8.5, col);
        cx.svg(CHECK_SVG, r(x - 5.0, y - 5.0, 10.0, 10.0));
    } else {
        let ring = if dark { (0, 0, 0, 0.4) } else { (255, 255, 255, 0.55) };
        cx.ring_line(x, y, 7.7, ring, 1.6);
    }
}

/// A centred glyph.
fn glyph(cx: &mut Cx, s: &str, x: f32, y: f32, size: f32, col: Col) {
    cx.text(s, r(x - 30.0, y - size, 60.0, size * 2.0), size, 600, Al::Center, col);
}

/// A round button (pw-round). Draw the glyph yourself after; returns hover.
fn round_btn(cx: &mut Cx, id: u32, x: f32, y: f32, rad: f32, bg: Col) -> bool {
    let hover = cx.hit(id, r(x - rad, y - rad, rad * 2.0, rad * 2.0));
    let pressed = cx.is_pressed(id);
    let col = if !hover {
        bg
    } else if bg.3 < 0.5 {
        alpha(bg, 1.75)
    } else {
        shade(bg, 1.12)
    };
    cx.circle(x, y, rad * if pressed { 0.92 } else { 1.0 }, col);
    hover
}

/// − and + steppers side by side (pw-stepper), centred on (x, y).
fn stepper(cx: &mut Cx, x: f32, y: f32, rad: f32, vertical: bool) {
    let gap = rad + 4.0;
    let (a, b) = if vertical { ((x, y - gap), (x, y + gap)) } else { ((x - gap, y), (x + gap, y)) };
    round_btn(cx, B1, a.0, a.1, rad, (255, 255, 255, 0.16));
    glyph(cx, "−", a.0, a.1, rad, WHITE);
    round_btn(cx, B2, b.0, b.1, rad, (10, 132, 255, 1.0));
    glyph(cx, "+", b.0, b.1, rad, WHITE);
}

/// A pill with custom colours; returns hover.
fn pill(cx: &mut Cx, id: u32, area: Rect, label: &str, bg: Col, fg: Col) -> bool {
    let hover = cx.hit(id, area);
    let pressed = cx.is_pressed(id);
    let h = area.bottom - area.top;
    let col = if pressed {
        alpha(bg, 0.75)
    } else if hover {
        if bg.3 < 0.5 {
            alpha(bg, 1.6)
        } else {
            shade(bg, 1.08)
        }
    } else {
        bg
    };
    cx.fill(area, h / 2.0, col);
    cx.text(label, area, 12.0, 600, Al::Center, fg);
    hover
}

fn pill_w(cx: &mut Cx, label: &str) -> f32 {
    cx.text_w(label, 12.0, 600) + 24.0
}

/// A centred dim message.
fn empty(cx: &mut Cx, s: &str, area: Rect, ink: Col) {
    if area.bottom - area.top < 12.0 {
        return;
    }
    let mid = (area.top + area.bottom) / 2.0;
    let w = area.right - area.left;
    let size = 12.0;
    let ph = cx.para_h(s, size, 500, w - 8.0);
    if ph > size * 1.6 {
        let top = (mid - ph / 2.0).max(area.top);
        cx.para(s, r(area.left + 4.0, top, w - 8.0, area.bottom - top), size, 500, alpha(ink, 0.5));
    } else {
        cx.text(s, r(area.left, mid - 9.0, w, 18.0), size, 500, Al::Center, alpha(ink, 0.5));
    }
}

/// How many rows of `rh` fit from `top` to `bottom`, and the clamped scroll offset.
fn rows_fit(top: f32, bottom: f32, rh: f32, len: usize, scroll: &mut usize) -> usize {
    let vis = (((bottom - top) / rh).floor().max(0.0)) as usize;
    *scroll = (*scroll).min(len.saturating_sub(vis));
    vis
}

fn wheel(scroll: &mut usize, d: f32) {
    if d > 0.0 {
        *scroll = scroll.saturating_sub(1);
    } else if d < 0.0 {
        *scroll += 1;
    }
}

// —— Checklist rows (to-do, shopping, planner) ——

use crate::todo::Item;

fn items(list: &[(&str, bool)]) -> Vec<Item> {
    list.iter().enumerate().map(|(i, (t, d))| Item { id: format!("s{i}"), text: t.to_string(), done: *d }).collect()
}

/// One checklist row at row slot `i`: click toggles, × removes (shown on hover).
fn item_row(cx: &mut Cx, i: usize, y: f32, rh: f32, it: &Item, accent: Col, dark: bool) {
    let w = cx.w;
    let ink: Col = if dark { (43, 43, 43, 1.0) } else { WHITE };
    let (a, b) = (row_id(i, 0), row_id(i, 1));
    cx.hit(a, r(0.0, y, w - 24.0, rh));
    cx.hit(b, r(w - 24.0, y, 24.0, rh));
    let hover = cx.is_hover(a) || cx.is_hover(b);
    if hover {
        cx.fill(r(-3.0, y + 1.0, w + 6.0, rh - 2.0), 8.0, if dark { (0, 0, 0, 0.05) } else { (255, 255, 255, 0.07) });
    }
    let cy = y + rh / 2.0;
    check(cx, 11.0, cy, it.done, accent, dark);
    let tw = w - 26.0 - if hover { 24.0 } else { 2.0 };
    let col = if it.done { alpha(ink, 0.45) } else { ink };
    cx.text(&it.text, r(26.0, y, tw, rh), 12.5, 500, Al::Left, col);
    if it.done {
        let lw = cx.text_w(&it.text, 12.5, 500).min(tw);
        cx.line(26.0, cy + 0.5, 26.0 + lw, cy + 0.5, alpha(ink, 0.45), 1.0);
    }
    if hover {
        let xc = if cx.is_hover(b) { ink } else { alpha(ink, 0.55) };
        glyph(cx, "×", w - 11.0, cy, 15.0, xc);
    }
}

// —— To-do and shopping lists ——

struct ListCfg {
    title: &'static str,
    icon: &'static str,
    accent: Col,
    placeholder: &'static str,
    empty: &'static str,
    sample: &'static [(&'static str, bool)],
}

static TODO: ListCfg = ListCfg {
    title: "To-do",
    icon: "✅",
    accent: BLUE,
    placeholder: "Add a to-do…",
    empty: "Nothing to do. Enjoy it.",
    sample: &[("Reply to Sam", false), ("Book dentist", false), ("Review pull request", true), ("Plan weekend trip", false), ("Water the plants", true)],
};

static SHOPPING: ListCfg = ListCfg {
    title: "Shopping",
    icon: "🛒",
    accent: ORANGE,
    placeholder: "Add an item…",
    empty: "The list is empty.",
    sample: &[("Oat milk", false), ("Avocados ×3", false), ("Sourdough", true), ("Coffee beans", false), ("Lemons", false), ("Pasta", true)],
};

struct Checklist {
    cfg: &'static ListCfg,
    list: Vec<Item>,
    entry: Entry,
    scroll: usize,
    seeded: bool,
}

impl Checklist {
    fn new(cfg: &'static ListCfg, state: Value) -> Self {
        let list = serde_json::from_value(state).unwrap_or_default();
        Checklist { cfg, list, entry: Entry::default(), scroll: 0, seeded: false }
    }
    /// Indexes, open ones first.
    /// The to-do list is shared with the Hub's Tasks page (a shopping list is its own).
    fn shared(&self) -> bool {
        self.cfg.title == TODO.title
    }
    fn read(&mut self, app: &tauri::AppHandle) {
        if self.shared() {
            match crate::todo::list(app) {
                Some(l) => self.list = l,
                // the first time: this widget's own list becomes the shared one
                None if !self.list.is_empty() => crate::todo::save(app, &self.list),
                None => {}
            }
        }
    }
    fn keep(&self, act: &mut Act) {
        if self.shared() {
            crate::todo::save(act.app, &self.list);
        }
        act.save(json!(self.list));
    }
    fn ordered(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.list.len()).filter(|&i| !self.list[i].done).collect();
        v.extend((0..self.list.len()).filter(|&i| self.list[i].done));
        v
    }
}

impl Widget for Checklist {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && !self.seeded {
            self.list = items(self.cfg.sample);
            self.seeded = true;
        }
        if !cx.preview {
            self.read(cx.app);
        }
        let style = pick(cx.style, &["list", "card", "receipt"]);
        let receipt = style == "receipt";
        let (w, h) = (cx.w, cx.h);
        let total = self.list.len();
        let done = self.list.iter().filter(|i| i.done).count();
        let left = total - done;
        let ink: Col = if receipt { (43, 43, 43, 1.0) } else { WHITE };
        let mut y;
        if receipt {
            cx.fill(r(-6.0, -6.0, w + 12.0, h + 12.0), 12.0, (255, 255, 255, 0.92));
            cx.emoji(self.cfg.icon, 7.0, 8.0, 10.5);
            let lt = format!("{left} to get");
            let lw = cx.text_w(&lt, 12.0, 600) + 8.0;
            cx.text(&self.cfg.title.to_uppercase(), r(19.0, 0.0, w - 19.0 - lw, 16.0), 12.0, 700, Al::Left, ink);
            cx.text(&lt, r(0.0, 0.0, w, 16.0), 12.0, 600, Al::Right, (0, 0, 0, 0.5));
            let mut x = 0.0;
            while x < w {
                cx.line(x, 21.0, (x + 3.5).min(w), 21.0, (0, 0, 0, 0.25), 1.5);
                x += 6.5;
            }
            // the torn bottom edge
            let mut x = 6.0;
            while x < w + 6.0 {
                cx.circle(x, h + 6.0, 4.0, (40, 40, 48, 0.55));
                x += 12.0;
            }
            y = 26.0;
        } else {
            let right = (total > 0).then(|| format!("{done}/{total}"));
            y = head(cx, self.cfg.icon, self.cfg.title, right.as_deref());
        }
        if style == "card" {
            let frac = if total > 0 { done as f32 / total as f32 } else { 0.0 };
            cx.ring(20.0, y + 20.0, 17.0, 5.0, frac, self.cfg.accent, (255, 255, 255, 0.15));
            glyph(cx, &format!("{}%", (frac * 100.0).round() as i32), 20.0, y + 20.0, 10.0, WHITE);
            let big = if left == 0 && total > 0 { "All done".to_string() } else { format!("{left} left") };
            let tw = w - 46.0 - if done > 0 { 60.0 } else { 0.0 };
            cx.text(&big, r(46.0, y + 3.0, tw, 20.0), 15.0, 700, Al::Left, WHITE);
            cx.text(&format!("{done} completed"), r(46.0, y + 21.0, tw, 16.0), 11.0, 500, Al::Left, DIM);
            if done > 0 {
                pill(cx, B1, r(w - 54.0, y + 8.0, 54.0, 24.0), "Clear", (255, 255, 255, 0.16), WHITE);
            }
            y += 46.0;
        }
        let ih = if h <= 170.0 { 24.0 } else { 28.0 };
        let bottom = h - ih - 4.0;
        let rh = 24.0;
        let order = self.ordered();
        let vis = rows_fit(y, bottom, rh, order.len(), &mut self.scroll);
        if order.is_empty() {
            empty(cx, self.cfg.empty, r(0.0, y, w, bottom - y), ink);
        }
        for (slot, &ix) in order.iter().enumerate().skip(self.scroll).take(vis) {
            let it = self.list[ix].clone();
            item_row(cx, slot, y, rh, &it, self.cfg.accent, receipt);
            y += rh;
        }
        let bg = if receipt { (0, 0, 0, 0.06) } else { (255, 255, 255, 0.12) };
        let v = self.entry.s.clone();
        input(cx, INPUT, r(0.0, h - ih, w, ih), &v, self.cfg.placeholder, bg, ink);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        self.read(act.app);
        if let Some(t) = self.entry.ev(&ev, INPUT) {
            self.list.push(Item { id: uid(), text: t, done: false });
            self.keep(act);
            return;
        }
        match ev {
            Ev::Wheel(_, d) => wheel(&mut self.scroll, d),
            Ev::Click(B1) => {
                self.list.retain(|i| !i.done);
                self.keep(act);
            }
            Ev::Click(id) => {
                let Some((slot, k)) = row_of(id) else { return };
                let order = self.ordered();
                let Some(&ix) = order.get(slot) else { return };
                if k == 0 {
                    self.list[ix].done = !self.list[ix].done;
                } else {
                    self.list.remove(ix);
                }
                self.keep(act);
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// —— Calendar events ——

fn has_time(ev: &EventItem) -> bool {
    ev.occurs_on.trim().len() > 10
}

/// When an event next happens (annual ones roll over to this or next year).
fn occurrence(ev: &EventItem, today: NaiveDate) -> Option<NaiveDateTime> {
    let raw = ev.occurs_on.trim().replace(' ', "T");
    let at = if raw.len() <= 10 {
        NaiveDate::parse_from_str(&raw, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0)?
    } else {
        NaiveDateTime::parse_from_str(raw.get(..16).unwrap_or(&raw), "%Y-%m-%dT%H:%M").ok()?
    };
    if ev.annual {
        let mut d = at.with_year(today.year())?;
        if d.date() < today {
            d = at.with_year(today.year() + 1)?;
        }
        return Some(d);
    }
    Some(at)
}

fn upcoming(list: &[EventItem], today: NaiveDate, days: i64) -> Vec<(EventItem, NaiveDateTime)> {
    let from = today.and_hms_opt(0, 0, 0).unwrap_or_default();
    let to = from + Duration::days(days);
    let mut v: Vec<(EventItem, NaiveDateTime)> = list
        .iter()
        .filter(|e| !e.done)
        .filter_map(|e| occurrence(e, today).map(|at| (e.clone(), at)))
        .filter(|(_, at)| *at >= from && *at < to)
        .collect();
    v.sort_by_key(|(_, at)| *at);
    v
}

fn ev_icon(ev: &EventItem) -> &'static str {
    match ev.event_type.as_str() {
        "birthday" => "🎂",
        "reminder" => "🔔",
        _ => "📅",
    }
}
fn ev_color(ev: &EventItem) -> Col {
    match ev.event_type.as_str() {
        "birthday" => PINK,
        "reminder" => ORANGE,
        _ => BLUE,
    }
}

fn sample_events(t: NaiveDate) -> Vec<EventItem> {
    let mk = |id: i64, ty: &str, title: &str, d: NaiveDate, time: Option<&str>| EventItem {
        id,
        event_type: ty.into(),
        title: title.into(),
        occurs_on: match time {
            Some(tm) => format!("{}T{tm}", key(d)),
            None => key(d),
        },
        annual: false,
        notify_minutes_before: 15,
        done: false,
        last_notified_on: None,
        created_at: String::new(),
    };
    vec![
        mk(1, "event", "Team stand-up", t, Some("10:00")),
        mk(2, "event", "Lunch with Mia", t, Some("13:00")),
        mk(3, "reminder", "Send invoice", t, Some("17:30")),
        mk(4, "birthday", "Alex's birthday", t + Duration::days(1), None),
        mk(5, "event", "Design review", t + Duration::days(2), Some("15:00")),
        mk(6, "event", "Yoga class", t + Duration::days(4), Some("18:30")),
    ]
}

struct Agenda;

impl Widget for Agenda {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now;
        let today = now.date_naive();
        let events = if cx.preview { sample_events(today) } else { cx.data.events.clone() };
        let timeline = pick(cx.style, &["list", "timeline"]) == "timeline";
        let span = if cx.size == "large" || cx.size == "xlarge" { 7 } else { 3 };
        let list = upcoming(&events, today, span);
        let (w, h) = (cx.w, cx.h);
        let (x0, mut y) = if cx.wide() {
            cx.text(&now.format("%A").to_string().to_uppercase(), r(0.0, 0.0, 80.0, 16.0), 11.0, 700, Al::Left, RED);
            let ds = if cx.tall() { 44.0 } else { 38.0 };
            cx.text(&now.format("%-d").to_string(), r(0.0, 14.0, 80.0, ds * 1.15), ds, 600, Al::Left, WHITE);
            cx.text(&now.format("%B").to_string(), r(0.0, 14.0 + ds * 1.15, 80.0, 16.0), 12.0, 500, Al::Left, DIM);
            (90.0, 0.0)
        } else {
            let dow = now.format("%a").to_string().to_uppercase();
            let dw = cx.text_w(&dow, 12.0, 700) + 5.0;
            cx.text(&dow, r(0.0, 0.0, w, 18.0), 12.0, 700, Al::Left, RED);
            cx.text(&now.format("%-d %B").to_string(), r(dw, 0.0, w - dw, 18.0), 12.0, 600, Al::Left, WHITE);
            (0.0, 22.0)
        };
        let lw = w - x0;
        if list.is_empty() {
            empty(cx, &format!("No events in the next {span} days"), r(x0, y, lw, h - y), WHITE);
            return;
        }
        let tomorrow = today + Duration::days(1);
        let mut last_day: Option<NaiveDate> = None;
        let rh = if timeline { 26.0 } else { 30.0 };
        let mut line_top = 0.0;
        for (ev, at) in &list {
            let d = at.date();
            if last_day != Some(d) {
                if y + 14.0 + rh > h {
                    break;
                }
                let label = if d == today {
                    "Today".to_string()
                } else if d == tomorrow {
                    "Tomorrow".to_string()
                } else {
                    d.format("%A, %-d %b").to_string()
                };
                cx.text(&label, r(x0, y, lw, 14.0), 11.0, 700, Al::Left, DIM);
                y += 15.0;
                line_top = y;
                last_day = Some(d);
            }
            if y + rh > h + 1.0 {
                break;
            }
            let col = ev_color(ev);
            let when = if has_time(ev) {
                at.format("%H:%M").to_string()
            } else if ev.event_type == "birthday" {
                "Birthday".to_string()
            } else {
                "All day".to_string()
            };
            let show_icon = lw > 150.0;
            let tx;
            if timeline {
                cx.line(x0 + 4.0, line_top, x0 + 4.0, y + rh, (255, 255, 255, 0.2), 1.5);
                cx.circle(x0 + 4.0, y + rh / 2.0, 6.0, (0, 0, 0, 0.25));
                cx.circle(x0 + 4.0, y + rh / 2.0, 4.5, col);
                tx = x0 + 14.0;
            } else {
                cx.fill(r(x0, y + 1.0, lw, rh - 3.0), 7.0, (255, 255, 255, 0.08));
                cx.fill(r(x0 + 5.0, y + 6.0, 3.0, rh - 13.0), 1.5, col);
                tx = x0 + 13.0;
            }
            let tw = x0 + lw - tx - if show_icon { 22.0 } else { 4.0 };
            cx.text(&ev.title, r(tx, y + 2.0, tw, 14.0), 12.0, 600, Al::Left, WHITE);
            cx.text(&when, r(tx, y + 14.0, tw, 12.0), 10.5, 500, Al::Left, DIM);
            if show_icon {
                cx.emoji(ev_icon(ev), x0 + lw - 11.0, y + rh / 2.0 - 1.0, 10.0);
            }
            y += rh;
        }
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Countdown ——

fn fmt_until(ms: i64) -> String {
    if ms <= 0 {
        return "Now".into();
    }
    let d = ms / 86_400_000;
    if d >= 1 {
        return format!("{d}d {}h", (ms % 86_400_000) / 3_600_000);
    }
    dur(ms / 1000)
}

fn parse_when(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim().replace(' ', "T");
    if s.len() <= 10 {
        NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0)
    } else {
        NaiveDateTime::parse_from_str(s.get(..16).unwrap_or(&s), "%Y-%m-%dT%H:%M").ok()
    }
}

struct Countdown;

impl Widget for Countdown {
    fn paint(&mut self, cx: &mut Cx) {
        let now = cx.now.naive_local();
        let today = now.date();
        let ring_style = pick(cx.style, &["ring", "big"]) == "ring";
        let ctitle = cx.opt("title").trim().to_string();
        let cdate = cx.opt("date").trim().to_string();
        let mut target: Option<(String, NaiveDateTime, &'static str)> = None;
        if !cdate.is_empty() {
            if let Some(at) = parse_when(&cdate) {
                target = Some((if ctitle.is_empty() { "Countdown".into() } else { ctitle.clone() }, at, "⏳"));
            }
        } else if cx.preview {
            target = Some(("Summer holiday".into(), (today + Duration::days(12)).and_hms_opt(0, 0, 0).unwrap_or(now), "🏖️"));
        } else if let Some((ev, at)) = upcoming(&cx.data.events, today, 366).into_iter().find(|(e, at)| *at > now || !has_time(e)) {
            target = Some((ev.title.clone(), at, ev_icon(&ev)));
        }
        let (w, h) = (cx.w, cx.h);
        if let Some((title, at, icon)) = target {
            let ms = (at - now).num_milliseconds();
            let days = (at.date() - today).num_days().max(0);
            let frac = if days >= 1 { 1.0 - days.min(30) as f32 / 30.0 } else { 1.0 - (ms.max(0) as f32 / 86_400_000.0) };
            let until = fmt_until(ms);
            if ring_style {
                let num = if days >= 1 { days.to_string() } else { until.split(' ').next().unwrap_or("").to_string() };
                let unit = if days >= 1 {
                    if days == 1 {
                        "day"
                    } else {
                        "days"
                    }
                } else {
                    "left"
                };
                let (rcx, rcy, rad) = if cx.wide() {
                    let rad = ((h - 6.0) / 2.0).min(37.0);
                    (rad + 3.0, h / 2.0, rad)
                } else {
                    let rad = ((h - 22.0) / 2.0).min(37.0);
                    (w / 2.0, rad + 2.0, rad)
                };
                cx.ring(rcx, rcy, rad - 3.5, 7.0, frac, PURPLE, (255, 255, 255, 0.15));
                let ns = cx.fit(&num, rad * 1.3, (rad * 0.62).min(24.0), 700);
                cx.text(&num, r(rcx - rad, rcy - ns * 0.85, rad * 2.0, ns * 1.2), ns, 700, Al::Center, WHITE);
                cx.text(unit, r(rcx - rad, rcy + ns * 0.3, rad * 2.0, 13.0), 10.0, 600, Al::Center, DIM);
                if cx.wide() {
                    let mx = rcx + rad + 14.0;
                    let mw = w - mx;
                    let my = h / 2.0 - 26.0;
                    cx.emoji(icon, mx + 7.0, my + 9.0, 11.0);
                    cx.text(&title, r(mx + 20.0, my, mw - 20.0, 18.0), 14.0, 650, Al::Left, WHITE);
                    cx.text(&at.format("%a, %-d %b").to_string(), r(mx, my + 20.0, mw, 16.0), 12.0, 500, Al::Left, DIM);
                    cx.text(&until, r(mx, my + 36.0, mw, 16.0), 12.0, 500, Al::Left, FAINT);
                } else {
                    cx.text(&title, r(0.0, h - 18.0, w, 18.0), 12.0, 650, Al::Center, WHITE);
                }
            } else {
                cx.emoji(icon, 7.0, 8.0, 10.5);
                cx.text(&title, r(19.0, 0.0, w - 19.0, 16.0), 12.0, 600, Al::Left, DIM);
                let big = if days >= 1 { days.to_string() } else { until.clone() };
                let bs = cx.fit(&big, w, (h - 40.0).clamp(24.0, 64.0), 700);
                cx.text(&big, r(0.0, 18.0, w, h - 36.0), bs, 700, Al::Left, WHITE);
                let sub = if days >= 1 {
                    format!("{} to go · {}", if days == 1 { "day" } else { "days" }, at.format("%-d %b"))
                } else {
                    "today".to_string()
                };
                cx.text(&sub, r(0.0, h - 18.0, w, 18.0), 12.0, 500, Al::Left, DIM);
            }
        } else {
            empty(cx, "No upcoming events. Set a date in edit mode.", r(0.0, 0.0, w, h), WHITE);
        }
        cx.settings(&[(SETTINGS_IDS, "Title", ctitle, "e.g. Holiday"), (SETTINGS_IDS + 1, "Date", cdate, "YYYY-MM-DD")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        opt_edit(&ev, act, &["title", "date"]);
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Sticky note (coloured paper, no glass) ——

struct Paper {
    bg: Col,
    edge: Col,
    ink: Col,
}

fn paper(style: &str) -> Paper {
    match style {
        "pink" => Paper { bg: (251, 207, 232, 1.0), edge: (245, 179, 215, 1.0), ink: (74, 29, 53, 1.0) },
        "blue" => Paper { bg: (191, 219, 254, 1.0), edge: (163, 200, 251, 1.0), ink: (22, 48, 79, 1.0) },
        "green" => Paper { bg: (187, 247, 208, 1.0), edge: (158, 238, 187, 1.0), ink: (18, 61, 36, 1.0) },
        _ => Paper { bg: (253, 230, 138, 1.0), edge: (245, 213, 101, 1.0), ink: (61, 50, 20, 1.0) },
    }
}

struct Sticky {
    text: String,
    seeded: bool,
}

impl Widget for Sticky {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && !self.seeded {
            self.text = "Call mum 📞\nPick up parcel before 6\n\nIdea: weekend hike up the ridge — check the weather first!".into();
            self.seeded = true;
        }
        let p = paper(pick(cx.style, &["yellow", "pink", "blue", "green"]));
        let (w, h) = (cx.w, cx.h);
        // shadow, paper, the darker top edge, the folded corner
        cx.fill(r(3.0, 8.0, w - 6.0, h - 6.0), 14.0, (0, 0, 0, 0.16));
        cx.fill(r(1.0, 3.0, w - 2.0, h - 2.0), 13.0, (0, 0, 0, 0.12));
        cx.fill(r(0.0, 0.0, w, h), 12.0, p.bg);
        cx.fill_v(r(0.0, 0.0, w, 26.0), 12.0, p.edge, p.bg);
        cx.fill(r(0.0, 18.0, w, 10.0), 0.0, p.bg);
        cx.fill_v(r(0.0, 14.0, w, 8.0), 0.0, alpha(p.bg, 0.0), p.bg);
        let fold = shade(p.edge, 0.86);
        cx.polygon(&[(w - 18.0, h - 18.0), (w, h - 18.0), (w - 18.0, h)], fold);
        let focused = cx.focus == Some(INPUT);
        cx.hit(INPUT, r(0.0, 0.0, w, h));
        let area = r(14.0, 13.0, w - 28.0, h - 25.0);
        let size = if cx.small() { 13.0 } else { 14.0 };
        if self.text.is_empty() && !focused {
            cx.para("Write something…", area, size, 500, alpha(p.ink, 0.45));
        } else {
            let mut s = self.text.clone();
            if focused && cx.caret_on {
                s.push('▏');
            }
            para_tail(cx, &s, area, size, 500, p.ink);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let changed = match ev {
            Ev::Char(INPUT, ch) if self.text.chars().count() < 4000 => {
                self.text.push(ch);
                true
            }
            Ev::Key(INPUT, 13) => {
                self.text.push('\n');
                true
            }
            Ev::Key(INPUT, 8) => self.text.pop().is_some(),
            _ => false,
        };
        if changed {
            act.save(Value::String(self.text.clone()));
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
}

// —— App notes ——

fn load_notes(app: &tauri::AppHandle) -> Option<Vec<Note>> {
    let st = app.try_state::<Db>()?;
    crate::commands::list_notes(st).ok()
}

fn save_note(app: &tauri::AppHandle, id: Option<i64>, title: String, body: String, pinned: bool, checklist: String) -> Option<Note> {
    let st = app.try_state::<Db>()?;
    crate::commands::upsert_note(st, id, title, body, pinned, checklist).ok()
}

fn sample_notes() -> Vec<Note> {
    let n = |id: i64, title: &str, body: &str, pinned: bool| Note {
        id,
        title: title.into(),
        body: body.into(),
        pinned,
        checklist_json: "[]".into(),
        updated_at: String::new(),
        created_at: String::new(),
    };
    vec![
        n(1, "Ideas", "A widget that shows the sunrise as a gradient.\nDark mode for the dock.", true),
        n(2, "Meeting notes", "Ship v2 on Friday. Ana owns the release notes.", false),
        n(3, "Books", "Piranesi · The Overstory · Klara and the Sun", false),
        n(4, "Recipes", "Lemon pasta: zest, butter, parmesan, pepper.", false),
    ]
}

/// Notes read from the app's database, refreshed each minute.
#[derive(Default)]
struct NoteCache {
    notes: Vec<Note>,
    at: Option<Instant>,
    sample: bool,
}

impl NoteCache {
    fn refresh(&mut self, cx: &Cx) {
        if cx.preview {
            if !self.sample {
                self.notes = sample_notes();
                self.sample = true;
                self.at = Some(Instant::now());
            }
            return;
        }
        if self.at.is_none_or(|t| t.elapsed().as_secs() >= 60) {
            if let Some(n) = load_notes(cx.app) {
                self.notes = n;
            }
            self.at = Some(Instant::now());
        }
    }
    fn reload(&mut self, app: &tauri::AppHandle) {
        if let Some(n) = load_notes(app) {
            self.notes = n;
        }
        self.at = Some(Instant::now());
    }
}

struct NotesList {
    cache: NoteCache,
    open: Option<i64>,
    entry: Entry,
    scroll: usize,
}

impl Widget for NotesList {
    fn paint(&mut self, cx: &mut Cx) {
        self.cache.refresh(cx);
        let (w, h) = (cx.w, cx.h);
        let n = self.cache.notes.len();
        let right = (n > 0).then(|| n.to_string());
        let mut y = head(cx, "🗒️", "Notes", right.as_deref());
        let ih = if h <= 170.0 { 24.0 } else { 28.0 };
        let bottom = h - ih - 4.0;
        if n == 0 {
            empty(cx, "No notes yet", r(0.0, y, w, bottom - y), WHITE);
        }
        self.scroll = self.scroll.min(n.saturating_sub(1));
        for (i, note) in self.cache.notes.clone().iter().enumerate().skip(self.scroll) {
            let open = self.open == Some(note.id);
            let body = if note.body.trim().is_empty() { "No text".to_string() } else { note.body.clone() };
            let extra = if open { cx.para_h(&body, 11.0, 400, w - 40.0).min(44.0) } else { 0.0 };
            let rh = 32.0 + if open { extra - 13.0 } else { 0.0 };
            if y + rh > bottom + 0.5 {
                break;
            }
            let (a, b) = (row_id(i, 0), row_id(i, 1));
            let ha = cx.hit(a, r(0.0, y, w - 28.0, rh - 3.0));
            let hb = cx.hit(b, r(w - 28.0, y, 28.0, rh - 3.0));
            cx.fill(r(0.0, y, w, rh - 3.0), 8.0, (255, 255, 255, if ha || hb || open { 0.12 } else { 0.07 }));
            let title = if note.title.trim().is_empty() { "Untitled" } else { note.title.as_str() };
            cx.text(title, r(8.0, y + 2.0, w - 40.0, 15.0), 12.0, 650, Al::Left, WHITE);
            if open {
                cx.para(&body, r(8.0, y + 16.0, w - 40.0, extra), 11.0, 400, DIM);
            } else {
                let one = body.replace('\n', " · ");
                cx.text(&one, r(8.0, y + 15.0, w - 40.0, 13.0), 11.0, 400, Al::Left, DIM);
            }
            let pc = if note.pinned { YELLOW } else if hb { DIM } else { FAINT };
            cx.icon("pin", w - 21.0, y + (rh - 3.0) / 2.0 - 7.0, 14.0, pc);
            y += rh;
        }
        let v = self.entry.s.clone();
        input(cx, INPUT, r(0.0, h - ih, w, ih), &v, "New note title…", (255, 255, 255, 0.12), WHITE);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Some(t) = self.entry.ev(&ev, INPUT) {
            save_note(act.app, None, t, String::new(), false, "[]".into());
            self.cache.reload(act.app);
            self.scroll = 0;
            return;
        }
        match ev {
            Ev::Wheel(_, d) => wheel(&mut self.scroll, d),
            Ev::Click(id) => {
                let Some((i, k)) = row_of(id) else { return };
                let Some(note) = self.cache.notes.get(i).cloned() else { return };
                if k == 0 {
                    self.open = if self.open == Some(note.id) { None } else { Some(note.id) };
                } else {
                    save_note(act.app, Some(note.id), note.title, note.body, !note.pinned, note.checklist_json);
                    self.cache.reload(act.app);
                }
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
}

// —— Quick note editor ——

struct NoteEditor {
    cache: NoteCache,
    cur: Option<i64>,
    title: String,
    body: String,
    init: bool,
}

impl NoteEditor {
    fn show(&mut self, idx: usize) {
        if let Some(n) = self.cache.notes.get(idx) {
            self.cur = Some(n.id);
            self.title = n.title.clone();
            self.body = n.body.clone();
        } else {
            self.cur = None;
            self.title.clear();
            self.body.clear();
        }
    }
    fn index(&self) -> usize {
        self.cur.and_then(|id| self.cache.notes.iter().position(|n| n.id == id)).unwrap_or(0)
    }
    fn persist(&mut self, app: &tauri::AppHandle) {
        let existing = self.cur.and_then(|id| self.cache.notes.iter().find(|n| n.id == id)).cloned();
        let title = if self.title.trim().is_empty() {
            let first: String = self.body.lines().next().unwrap_or("").chars().take(40).collect();
            if first.trim().is_empty() {
                "Note".to_string()
            } else {
                first
            }
        } else {
            self.title.clone()
        };
        let pinned = existing.as_ref().is_some_and(|n| n.pinned);
        let checklist = existing.map(|n| n.checklist_json).unwrap_or_else(|| "[]".into());
        if let Some(saved) = save_note(app, self.cur, title, self.body.clone(), pinned, checklist) {
            self.cur = Some(saved.id);
            match self.cache.notes.iter_mut().find(|n| n.id == saved.id) {
                Some(n) => *n = saved,
                None => self.cache.notes.insert(0, saved),
            }
        }
    }
}

impl Widget for NoteEditor {
    fn paint(&mut self, cx: &mut Cx) {
        self.cache.refresh(cx);
        if !self.init && self.cache.at.is_some() {
            self.show(0);
            self.init = true;
        }
        let (w, h) = (cx.w, cx.h);
        let n = self.cache.notes.len();
        let mut y = head(cx, "📝", "Note", None);
        if n > 1 {
            let label = format!("{}/{}", self.index() + 1, n);
            let lw = cx.text_w(&label, 11.5, 600);
            let rx = w - 9.0;
            round_btn(cx, B2, rx, 8.0, 9.0, (255, 255, 255, 0.06));
            glyph(cx, "›", rx, 7.0, 14.0, WHITE);
            cx.text(&label, r(rx - 12.0 - lw, 0.0, lw + 2.0, 16.0), 11.5, 600, Al::Left, DIM);
            let lx = rx - 22.0 - lw;
            round_btn(cx, B1, lx, 8.0, 9.0, (255, 255, 255, 0.06));
            glyph(cx, "‹", lx, 7.0, 14.0, WHITE);
        }
        let ph = if self.init { "Title" } else { "Loading…" };
        let t = self.title.clone();
        input(cx, INPUT, r(0.0, y, w, 24.0), &t, ph, (255, 255, 255, 0.08), WHITE);
        y += 28.0;
        let area = r(0.0, y, w, (h - y).max(1.0));
        let focused = cx.focus == Some(INPUT2);
        let hover = cx.hit(INPUT2, area);
        cx.fill(area, 8.0, (255, 255, 255, if focused { 0.1 } else if hover { 0.07 } else { 0.04 }));
        if focused {
            cx.outline(area, 8.0, (90, 169, 255, 0.6), 1.2);
        }
        let inner = r(8.0, y + 5.0, w - 16.0, (h - y - 8.0).max(1.0));
        if self.body.is_empty() && !focused {
            cx.para("Start typing — it saves to your notes.", inner, 12.5, 400, FAINT);
        } else {
            let mut s = self.body.clone();
            if focused && cx.caret_on {
                s.push('▏');
            }
            para_tail(cx, &s, inner, 12.5, 400, WHITE);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let n = self.cache.notes.len();
        match ev {
            Ev::Click(B1) | Ev::Click(B2) if n > 0 => {
                let i = self.index();
                let next = if matches!(ev, Ev::Click(B1)) { (i + n - 1) % n } else { (i + 1) % n };
                self.show(next);
            }
            Ev::Char(INPUT, ch) if self.title.chars().count() < 200 => {
                self.title.push(ch);
                self.persist(act.app);
            }
            Ev::Key(INPUT, 8) => {
                if self.title.pop().is_some() {
                    self.persist(act.app);
                }
            }
            Ev::Key(INPUT, 13) => act.focus(Some(INPUT2)),
            Ev::Char(INPUT2, ch) if self.body.chars().count() < 20_000 => {
                self.body.push(ch);
                self.persist(act.app);
            }
            Ev::Key(INPUT2, 13) => {
                self.body.push('\n');
                self.persist(act.app);
            }
            Ev::Key(INPUT2, 8) => {
                if self.body.pop().is_some() {
                    self.persist(act.app);
                }
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT || id == INPUT2
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
}

// —— Habits ——

const DEFAULT_HABITS: &str = "💧 Water, 📚 Read, 🏃 Move, 🧘 Meditate";

fn habit_names(raw: &str) -> Vec<String> {
    raw.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(8).collect()
}

/// (emoji or initial, label)
fn split_habit(n: &str) -> (String, String) {
    let mut chars = n.chars();
    let Some(first) = chars.next() else { return (String::new(), String::new()) };
    if !first.is_alphanumeric() && first as u32 > 0x2000 {
        let mut e = first.to_string();
        let mut rest: String = chars.collect();
        if rest.starts_with('\u{FE0F}') {
            e.push('\u{FE0F}');
            rest = rest['\u{FE0F}'.len_utf8()..].to_string();
        }
        let label = rest.trim().to_string();
        let label = if label.is_empty() { e.clone() } else { label };
        (e, label)
    } else {
        (first.to_uppercase().to_string(), n.to_string())
    }
}

fn habits_raw(opts: &Value) -> String {
    match opts.get("habits") {
        Some(Value::String(s)) => s.clone(),
        _ => DEFAULT_HABITS.to_string(),
    }
}

struct Habits {
    done: HashMap<String, Vec<String>>,
    seeded: bool,
}

impl Widget for Habits {
    fn paint(&mut self, cx: &mut Cx) {
        let today = cx.now.date_naive();
        let raw = habits_raw(cx.opts);
        let names = habit_names(&raw);
        if cx.preview && !self.seeded {
            for (hi, n) in names.iter().enumerate() {
                let days = (0..7i64).filter(|i| (i * 3 + hi as i64 * 5) % 7 < 5 - (hi as i64 % 2)).map(|i| key(today - Duration::days(i))).collect();
                self.done.insert(n.clone(), days);
            }
            self.seeded = true;
        }
        let tk = key(today);
        let has = |m: &HashMap<String, Vec<String>>, n: &str, k: &str| m.get(n).is_some_and(|l| l.iter().any(|x| x == k));
        let today_n = names.iter().filter(|n| has(&self.done, n, &tk)).count();
        let (w, h) = (cx.w, cx.h);
        let y = head(cx, "🗓️", "Habits", Some(&format!("{today_n}/{} today", names.len())));
        let rows = names.len().max(1) as f32;
        if pick(cx.style, &["grid", "rings"]) == "grid" {
            let name_w = if w > 240.0 { 84.0 } else { 20.0 };
            let x0 = name_w + 4.0;
            let colw = (w - x0) / 7.0;
            for di in 0..7 {
                let d = today - Duration::days(6 - di);
                let l: String = d.format("%a").to_string().chars().take(1).collect();
                let is_today = di == 6;
                cx.text(&l, r(x0 + di as f32 * colw, y - 2.0, colw, 12.0), 9.5, if is_today { 800 } else { 600 }, Al::Center, if is_today { WHITE } else { DIM });
            }
            let top = y + 12.0;
            let rh = ((h - top) / rows).min(26.0);
            let cell = (rh - 3.0).min(colw - 3.0).min(22.0);
            for (hi, n) in names.iter().enumerate() {
                let ry = top + hi as f32 * rh;
                let (e, label) = split_habit(n);
                let es = (cell * 0.62).clamp(7.0, 11.0);
                cx.emoji(&e, 9.0, ry + rh / 2.0, es);
                if name_w > 30.0 {
                    cx.text(&label, r(21.0, ry, name_w - 21.0, rh), 11.5, 500, Al::Left, WHITE);
                }
                for di in 0..7 {
                    let k = key(today - Duration::days(6 - di));
                    let on = has(&self.done, n, &k);
                    let id = ROW + (hi * 8) as u32 + di as u32;
                    let cxm = x0 + di as f32 * colw + colw / 2.0;
                    let area = r(cxm - cell / 2.0, ry + (rh - cell) / 2.0, cell, cell);
                    let hover = cx.hit(id, area);
                    let col = if on { (52, 199, 89, 1.0) } else if hover { (255, 255, 255, 0.2) } else { (255, 255, 255, 0.1) };
                    cx.fill(area, 6.0_f32.min(cell / 3.0), col);
                    if di == 6 {
                        cx.outline(area, 6.0_f32.min(cell / 3.0), (255, 255, 255, 0.45), 1.5);
                    }
                    if on {
                        glyph(cx, "✓", cxm, ry + rh / 2.0, (cell * 0.5).clamp(7.0, 11.0), WHITE);
                    }
                }
            }
        } else {
            let colw = w / rows;
            let rad = ((colw - 8.0) / 2.0).min((h - y - 16.0) / 2.0).min(22.0).max(6.0);
            let colors = [BLUE, GREEN, ORANGE, PURPLE, PINK, TEAL, YELLOW, RED];
            for (hi, n) in names.iter().enumerate() {
                let (e, label) = split_habit(n);
                let count = (0..7).filter(|i| has(&self.done, n, &key(today - Duration::days(*i)))).count();
                let on = has(&self.done, n, &tk);
                let cxm = colw * hi as f32 + colw / 2.0;
                let cym = y + 2.0 + rad + ((h - y - 16.0) - rad * 2.0).max(0.0) / 2.0;
                let id = RING + hi as u32;
                let hover = cx.hit(id, r(colw * hi as f32, y, colw, h - y));
                if hover {
                    cx.fill(r(colw * hi as f32 + 2.0, y, colw - 4.0, h - y), 10.0, (255, 255, 255, 0.07));
                }
                cx.ring(cxm, cym, rad - 2.5, 5.0, count as f32 / 7.0, colors[hi % 8], (255, 255, 255, 0.15));
                if on {
                    glyph(cx, "✓", cxm, cym, (rad * 0.7).min(15.0), WHITE);
                } else {
                    cx.emoji(&e, cxm, cym, (rad * 0.6).min(14.0));
                }
                cx.text(&label, r(colw * hi as f32, cym + rad + 1.0, colw, 13.0), 10.0, 500, Al::Center, DIM);
            }
        }
        cx.settings(&[(SETTINGS_IDS, "Habits", raw, "💧 Water, 📚 Read")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if opt_edit(&ev, act, &["habits"]) {
            return;
        }
        let Ev::Click(id) = ev else { return };
        let names = habit_names(&habits_raw(act.opts));
        let today = today();
        // grid cells are ROW + habit*8 + day; rings are RING + habit (today)
        let (hi, k) = if (RING..RING + 8).contains(&id) {
            ((id - RING) as usize, key(today))
        } else if let Some(i) = idx_of(id).filter(|i| i % 8 < 7) {
            (i / 8, key(today - Duration::days(6 - (i % 8) as i64)))
        } else {
            return;
        };
        let Some(name) = names.get(hi) else { return };
        let l = self.done.entry(name.clone()).or_default();
        if let Some(p) = l.iter().position(|x| *x == k) {
            l.remove(p);
        } else {
            l.push(k);
            if l.len() > 120 {
                l.remove(0);
            }
        }
        act.save(json!(self.done));
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Goal ——

struct Goal {
    count: f64,
    seeded: bool,
}

impl Widget for Goal {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && !self.seeded {
            self.count = 68.0;
            self.seeded = true;
        }
        let topt = ostr(cx.opts, "title");
        let title = if topt.is_empty() { "Pages read".to_string() } else { topt.clone() };
        let target = onum(cx.opts, "target", 100.0);
        let unit = ostr(cx.opts, "unit");
        let frac = (self.count / target) as f32;
        let (w, h) = (cx.w, cx.h);
        let right = if frac >= 1.0 { "Done 🎉".to_string() } else { format!("{}%", (frac * 100.0).round() as i32) };
        let y = head(cx, "🎯", &title, Some(&right));
        let col = if frac >= 1.0 { GREEN } else { TEAL };
        let togo = (target - self.count).max(0.0);
        if pick(cx.style, &["ring", "bar"]) == "ring" {
            let size = (h - y).min(78.0);
            let rad = size / 2.0;
            let (rcx, rcy) = (rad + 2.0, y + (h - y) / 2.0);
            let sw = (size / 78.0 * 8.0).max(5.0);
            cx.ring(rcx, rcy, rad - sw / 2.0, sw, frac, col, (255, 255, 255, 0.15));
            let num = fmt_num(self.count);
            let ns = cx.fit(&num, rad * 1.3, (rad * 0.5).min(20.0), 700);
            cx.text(&num, r(rcx - rad, rcy - ns * 0.85, rad * 2.0, ns * 1.2), ns, 700, Al::Center, WHITE);
            cx.text(&format!("of {}", fmt_num(target)), r(rcx - rad, rcy + ns * 0.3, rad * 2.0, 12.0), 9.5, 500, Al::Center, DIM);
            let sx = rcx + rad + 10.0;
            let sw_ = w - sx;
            if sw_ >= 110.0 {
                let sub = if frac >= 1.0 {
                    "Goal reached".to_string()
                } else if unit.is_empty() {
                    format!("{} to go", fmt_num(togo))
                } else {
                    format!("{} {unit} to go", fmt_num(togo))
                };
                cx.text(&sub, r(sx, rcy - 26.0, sw_, 16.0), 12.0, 500, Al::Left, DIM);
                stepper(cx, sx + 34.0, rcy + 12.0, 15.0, false);
            } else {
                stepper(cx, sx + sw_ / 2.0 - 2.0, rcy, (sw_ / 2.0 - 4.0).min(13.0).max(8.0), true);
            }
        } else {
            let num = fmt_num(self.count);
            let ns = if cx.wide() { 26.0 } else { 22.0 };
            let nw = cx.text_w(&num, ns, 700);
            let line_y = y + 2.0;
            cx.text(&num, r(0.0, line_y, w, ns * 1.25), ns, 700, Al::Left, WHITE);
            cx.text(&format!("/ {} {unit}", fmt_num(target)), r(nw + 6.0, line_y + ns * 0.35, (w - nw - 6.0).max(1.0), 16.0), 12.0, 500, Al::Left, DIM);
            let by = line_y + ns * 1.3 + 2.0;
            cx.bar(r(0.0, by, w, 8.0), frac, col, (255, 255, 255, 0.15));
            let ry = (h - 15.0).max(by + 24.0);
            let sub = if frac >= 1.0 { "Goal reached".to_string() } else { format!("{}% complete", (frac * 100.0).round() as i32) };
            if cx.wide() {
                cx.text(&sub, r(0.0, ry - 8.0, w - 80.0, 16.0), 12.0, 500, Al::Left, DIM);
            }
            stepper(cx, w - 34.0, ry, 14.0, false);
        }
        cx.settings(&[
            (SETTINGS_IDS, "Goal", topt, "Pages read"),
            (SETTINGS_IDS + 1, "Target", ostr(cx.opts, "target"), "100"),
            (SETTINGS_IDS + 2, "Step", ostr(cx.opts, "step"), "1"),
            (SETTINGS_IDS + 3, "Unit", unit, "pages"),
        ]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if opt_edit(&ev, act, &["title", "target", "step", "unit"]) {
            return;
        }
        let step = onum(act.opts, "step", 1.0);
        let d = match ev {
            Ev::Click(B1) => -step,
            Ev::Click(B2) => step,
            _ => return,
        };
        self.count = (((self.count + d) * 100.0).round() / 100.0).max(0.0);
        act.save(json!(self.count));
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Water ——

#[derive(Serialize, Deserialize, Default, Clone)]
struct DayCount {
    #[serde(default)]
    day: String,
    #[serde(default)]
    count: u32,
}

struct Water {
    st: DayCount,
    seeded: bool,
}

fn water_goal(opts: &Value) -> u32 {
    onum(opts, "goal", 8.0).round().clamp(1.0, 16.0) as u32
}

fn drop_svg(fill: Col, stroke: Col) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 26"><path d="M10 1.5 C10 1.5 2 11 2 16.5 A8 8 0 0 0 18 16.5 C18 11 10 1.5 10 1.5 Z" fill="{}" fill-opacity="{}" stroke="{}" stroke-opacity="{}" stroke-width="1.2"/></svg>"#,
        hex(fill),
        fill.3,
        hex(stroke),
        stroke.3
    )
}

impl Widget for Water {
    fn paint(&mut self, cx: &mut Cx) {
        let tk = key(cx.now.date_naive());
        if cx.preview && !self.seeded {
            self.st = DayCount { day: tk.clone(), count: 5 };
            self.seeded = true;
        }
        let goal = water_goal(cx.opts);
        let count = if self.st.day == tk { self.st.count } else { 0 };
        let frac = (count as f32 / goal as f32).min(1.0);
        let (w, h) = (cx.w, cx.h);
        let y = head(cx, "💧", "Water", Some(&format!("{count}/{goal}")));
        if pick(cx.style, &["glass", "drops"]) == "glass" {
            let gh = (h - y - 2.0).min(90.0);
            let gw = gh * 0.75;
            let gy = y + (h - y - gh) / 2.0;
            let yw = 6.0 + 68.0 * (1.0 - frac);
            let (xl, xr) = (8.0 + 6.0 * (yw - 6.0) / 68.0, 52.0 - 6.0 * (yw - 6.0) / 68.0);
            let water = if frac > 0.0 { format!(r##"<path d="M{xl} {yw} L{xr} {yw} L46 74 L14 74 Z" fill="#5aa9ff" fill-opacity="0.85"/>"##) } else { String::new() };
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 80"><path d="M8 6 H52 L46 74 H14 Z" fill="#ffffff" fill-opacity="0.08"/>{water}<path d="M8 6 H52 L46 74 H14 Z" fill="none" stroke="#ffffff" stroke-opacity="0.55" stroke-width="2" stroke-linejoin="round"/></svg>"##
            );
            cx.svg(&svg, r(0.0, gy, gw, gh));
            let sx = gw + 10.0;
            let sw = w - sx;
            let mid = y + (h - y) / 2.0;
            let ns = if cx.wide() { 26.0 } else { 20.0 };
            let num = count.to_string();
            let nw = cx.text_w(&num, ns, 700);
            cx.text(&num, r(sx, mid - 34.0, sw, ns * 1.2), ns, 700, Al::Left, WHITE);
            if sw > nw + 50.0 {
                cx.text(" glasses", r(sx + nw, mid - 34.0 + ns * 0.35, sw - nw, 14.0), 11.0, 500, Al::Left, DIM);
            }
            let sub = if count >= goal { "Goal reached 🎉".to_string() } else { format!("{} to go", goal - count) };
            cx.text(&sub, r(sx, mid - 34.0 + ns * 1.2, sw, 14.0), 11.0, 500, Al::Left, DIM);
            let rad = if sw >= 80.0 { 14.0 } else { ((sw - 8.0) / 4.0).clamp(8.0, 13.0) };
            stepper(cx, sx + rad * 2.0 + 2.0, (mid + 24.0).min(h - rad - 1.0), rad, false);
        } else {
            let n = goal as usize;
            let avail_h = h - y;
            let mut cols = n;
            let mut dh = 0.0;
            // the most columns (fewest rows) that still give drops a good height
            for c in (1..=n).rev() {
                let rows = n.div_ceil(c) as f32;
                let cw = w / c as f32;
                let hh = ((avail_h - (rows - 1.0) * 6.0) / rows).min(cw * 1.3 - 4.0).min(34.0);
                if hh > dh + 0.5 {
                    dh = hh;
                    cols = c;
                }
            }
            let rows = n.div_ceil(cols);
            let cw = w / cols as f32;
            let total_h = rows as f32 * dh + (rows as f32 - 1.0) * 6.0;
            let top = y + (avail_h - total_h).max(0.0) / 2.0;
            for i in 0..n {
                let (c, rr) = ((i % cols) as f32, (i / cols) as f32);
                let area = r(c * cw, top + rr * (dh + 6.0), cw, dh);
                let hover = cx.hit(ROW + i as u32, area);
                let on = (i as u32) < count;
                let (fill, stroke) = if on { ((90, 169, 255, 1.0), (142, 197, 255, 1.0)) } else { ((255, 255, 255, 0.14), (255, 255, 255, 0.35)) };
                let stroke = if hover { WHITE } else { stroke };
                let dw = dh * 20.0 / 26.0;
                cx.svg(&drop_svg(fill, stroke), r(c * cw + (cw - dw) / 2.0, area.top, dw, dh));
            }
        }
        cx.settings(&[(SETTINGS_IDS, "Glasses a day", ostr(cx.opts, "goal"), "8")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if opt_edit(&ev, act, &["goal"]) {
            return;
        }
        let goal = water_goal(act.opts);
        let tk = key(today());
        let count = if self.st.day == tk { self.st.count } else { 0 };
        let n = match ev {
            Ev::Click(B1) => count.saturating_sub(1),
            Ev::Click(B2) => count + 1,
            Ev::Click(id) => match idx_of(id) {
                Some(i) => {
                    let i = i as u32;
                    if i + 1 == count {
                        i
                    } else {
                        i + 1
                    }
                }
                None => return,
            },
            _ => return,
        };
        self.st = DayCount { day: tk, count: n.min(goal * 2) };
        act.save(json!(self.st));
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Focus timer (pomodoro) ——

#[derive(Serialize, Deserialize, Clone)]
struct FocusSt {
    #[serde(default = "focus_mode")]
    mode: String,
    #[serde(default, rename = "endAt")]
    end_at: Option<i64>,
    /// Paused time left (ms); None = a full period.
    #[serde(default)]
    left: Option<i64>,
    #[serde(default)]
    rounds: u32,
}

fn focus_mode() -> String {
    "focus".into()
}

impl Default for FocusSt {
    fn default() -> Self {
        FocusSt { mode: focus_mode(), end_at: None, left: None, rounds: 0 }
    }
}

impl FocusSt {
    fn len(&self, opts: &Value) -> i64 {
        let min = if self.mode == "focus" { onum(opts, "focus", 25.0) } else { onum(opts, "break", 5.0) };
        (min * 60_000.0) as i64
    }
    fn left_ms(&self, now: i64, opts: &Value) -> i64 {
        match self.end_at {
            Some(e) => (e - now).max(0),
            None => self.left.unwrap_or_else(|| self.len(opts)).max(0),
        }
    }
    fn next(&mut self) {
        if self.mode == "focus" {
            self.rounds += 1;
            self.mode = "break".into();
        } else {
            self.mode = "focus".into();
        }
        self.end_at = None;
        self.left = None;
    }
    /// A running period that has ended moves on to the next one.
    fn settle(&mut self, now: i64) -> bool {
        if self.end_at.is_some_and(|e| now >= e) {
            self.next();
            return true;
        }
        false
    }
}

struct Focus {
    st: FocusSt,
    seeded: bool,
}

impl Widget for Focus {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && !self.seeded {
            self.st = FocusSt { mode: "focus".into(), end_at: None, left: Some(17 * 60_000 + 42_000), rounds: 2 };
            self.seeded = true;
        }
        let now = cx.now.timestamp_millis();
        self.st.settle(now);
        let left = self.st.left_ms(now, cx.opts);
        let len = self.st.len(cx.opts).max(1);
        let frac = 1.0 - left as f32 / len as f32;
        let running = self.st.end_at.is_some();
        let focus = self.st.mode == "focus";
        let color: Col = if focus { (255, 69, 58, 1.0) } else { (52, 199, 89, 1.0) };
        let secs = (left + 999) / 1000;
        let mm = format!("{:02}:{:02}", secs / 60, secs % 60);
        let (w, h) = (cx.w, cx.h);
        cx.text(if focus { "● Focus" } else { "● Break" }, r(0.0, 0.0, w, 16.0), 12.0, 700, Al::Left, color);
        let lit = if self.st.rounds > 0 && self.st.rounds % 4 == 0 { 4 } else { self.st.rounds % 4 };
        for i in 0..4u32 {
            let x = w - 4.0 - (3 - i) as f32 * 10.0;
            cx.circle(x, 8.0, 3.0, if i < lit { color } else { (255, 255, 255, 0.22) });
        }
        let y = 20.0;
        // controls: reset, play/pause, skip
        let controls = |cx: &mut Cx, x: f32, yc: f32, s: f32| {
            let (r1, r2) = (13.0 * s, 18.0 * s);
            let gap = r1 + r2 + 8.0 * s;
            round_btn(cx, B1, x - gap, yc, r1, (255, 255, 255, 0.16));
            let is = r1 * 1.05;
            cx.icon("restart", x - gap - is / 2.0, yc - is / 2.0, is, WHITE);
            round_btn(cx, B2, x, yc, r2, color);
            if running {
                let (bw, bh) = (r2 * 0.18, r2 * 0.7);
                cx.fill(r(x - bw * 1.6, yc - bh / 2.0, bw, bh), 1.0, WHITE);
                cx.fill(r(x + bw * 0.6, yc - bh / 2.0, bw, bh), 1.0, WHITE);
            } else {
                let t = r2 * 0.42;
                cx.polygon(&[(x - t * 0.7, yc - t), (x - t * 0.7, yc + t), (x + t, yc)], WHITE);
            }
            round_btn(cx, B3, x + gap, yc, r1, (255, 255, 255, 0.16));
            let t = r1 * 0.38;
            let sx = x + gap - t * 0.5;
            cx.polygon(&[(sx - t * 0.6, yc - t), (sx - t * 0.6, yc + t), (sx + t * 0.6, yc)], WHITE);
            cx.fill(r(sx + t * 0.6, yc - t, t * 0.35, t * 2.0), 0.5, WHITE);
        };
        if pick(cx.style, &["ring", "minimal"]) == "ring" {
            if cx.wide() {
                let rad = ((h - y) / 2.0).min(48.0);
                let rcx = rad + 6.0;
                let rcy = y + (h - y) / 2.0;
                cx.ring(rcx, rcy, rad - 3.5, 7.0, frac, color, (255, 255, 255, 0.15));
                let ts = cx.fit(&mm, rad * 1.4, (rad * 0.46).min(22.0), 650);
                cx.text(&mm, r(rcx - rad, rcy - ts * 0.65, rad * 2.0, ts * 1.3), ts, 650, Al::Center, WHITE);
                let s = if cx.tall() { 1.1 } else { 1.0 };
                let cxc = rcx + rad + (w - rcx - rad) / 2.0;
                controls(cx, cxc, rcy, s);
            } else {
                let rad = ((h - y - 32.0) / 2.0).min(40.0);
                let rcy = y + rad;
                cx.ring(w / 2.0, rcy, rad - 2.5, 5.0, frac, color, (255, 255, 255, 0.15));
                let ts = cx.fit(&mm, rad * 1.5, (rad * 0.5).min(18.0), 650);
                cx.text(&mm, r(0.0, rcy - ts * 0.65, w, ts * 1.3), ts, 650, Al::Center, WHITE);
                controls(cx, w / 2.0, h - 14.0, 0.8);
            }
        } else {
            let ts = cx.fit(&mm, w, ((h - y - 40.0) * 0.9).clamp(20.0, 52.0), 300);
            cx.text(&mm, r(0.0, y, w, ts * 1.15), ts, 300, Al::Left, WHITE);
            let by = y + ts * 1.15 + 2.0;
            cx.bar(r(0.0, by, w, 4.0), frac, color, (255, 255, 255, 0.15));
            let s = if cx.wide() { 0.9 } else { 0.8 };
            controls(cx, w / 2.0, (h - 18.0 * s).max(by + 22.0), s);
        }
        cx.settings(&[(SETTINGS_IDS, "Focus (min)", ostr(cx.opts, "focus"), "25"), (SETTINGS_IDS + 1, "Break (min)", ostr(cx.opts, "break"), "5")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if opt_edit(&ev, act, &["focus", "break"]) {
            return;
        }
        let now = now_ms();
        self.st.settle(now);
        match ev {
            Ev::Click(B1) => {
                self.st.end_at = None;
                self.st.left = None;
            }
            Ev::Click(B2) => {
                if let Some(e) = self.st.end_at {
                    self.st.left = Some((e - now).max(0));
                    self.st.end_at = None;
                } else {
                    self.st.end_at = Some(now + self.st.left_ms(now, act.opts));
                }
            }
            Ev::Click(B3) => self.st.next(),
            _ => return,
        }
        act.save(json!(self.st));
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        if self.st.end_at.is_some() {
            1000
        } else {
            10_000
        }
    }
}

// —— One thing today ——

#[derive(Serialize, Deserialize, Default, Clone)]
struct OneSt {
    #[serde(default)]
    day: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    done: bool,
}

struct OneThing {
    st: OneSt,
    entry: Entry,
    seeded: bool,
}

impl Widget for OneThing {
    fn paint(&mut self, cx: &mut Cx) {
        let tk = key(cx.now.date_naive());
        if cx.preview && !self.seeded {
            self.st = OneSt { day: tk.clone(), text: "Finish the quarterly report".into(), done: false };
            self.seeded = true;
        }
        let bold = pick(cx.style, &["glass", "bold"]) == "bold";
        let (w, h) = (cx.w, cx.h);
        if bold {
            let area = r(-6.0, -4.0, w + 12.0, h + 8.0);
            cx.fill_h(area, 14.0, (255, 122, 89, 1.0), (139, 92, 246, 1.0));
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {aw} {ah}"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff7a59"/><stop offset="0.55" stop-color="#ff4f8b"/><stop offset="1" stop-color="#8b5cf6"/></linearGradient></defs><rect width="{aw}" height="{ah}" rx="14" fill="url(#g)"/></svg>"##,
                aw = w + 12.0,
                ah = h + 8.0
            );
            cx.svg(&svg, area);
        }
        cx.emoji("⭐", 7.0, 8.0, 10.5);
        cx.text("TODAY'S ONE THING", r(19.0, 0.0, w - 19.0, 16.0), 11.5, 700, Al::Left, if bold { (255, 255, 255, 0.85) } else { (255, 255, 255, 0.7) });
        let active = self.st.day == tk && !self.st.text.is_empty();
        if active {
            let size = if cx.small() { 15.0 } else { (h * 0.15).clamp(16.0, 22.0) };
            let area = r(0.0, 22.0, w, (h - 22.0 - 32.0).max(size * 1.3));
            let col = if self.st.done { (255, 255, 255, 0.6) } else { WHITE };
            let fs = if cx.para_h(&self.st.text, size, 650, w) > area.bottom - area.top { size * 0.85 } else { size };
            cx.para(&self.st.text, area, fs, 650, col);
            if self.st.done && cx.para_h(&self.st.text, fs, 650, w) < fs * 1.6 {
                let lw = cx.text_w(&self.st.text, fs, 650).min(w);
                let ly = area.top + fs * 0.68;
                cx.line(0.0, ly, lw, ly, col, 1.4);
            }
            let l1 = if self.st.done { "✓ Done" } else { "Mark done" };
            let w1 = pill_w(cx, l1);
            let (bg1, fg1) = if bold { (WHITE, (217, 55, 95, 1.0)) } else { ((10, 132, 255, 1.0), WHITE) };
            pill(cx, B1, r(0.0, h - 26.0, w1, 26.0), l1, bg1, fg1);
            let w2 = pill_w(cx, "Change");
            if w1 + 6.0 + w2 <= w {
                pill(cx, B2, r(w1 + 6.0, h - 26.0, w2, 26.0), "Change", (255, 255, 255, 0.16), WHITE);
            }
        } else {
            cx.text("What matters most today?", r(0.0, 24.0, w, 20.0), if cx.small() { 13.0 } else { 15.0 }, 600, Al::Left, (255, 255, 255, 0.85));
            let bg = if bold { (255, 255, 255, 0.22) } else { (255, 255, 255, 0.12) };
            let v = self.entry.s.clone();
            input(cx, INPUT, r(0.0, h - 28.0, w, 28.0), &v, "Type it and press Enter", bg, WHITE);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Some(t) = self.entry.ev(&ev, INPUT) {
            self.st = OneSt { day: key(today()), text: t, done: false };
            act.save(json!(self.st));
            act.focus(None);
            return;
        }
        match ev {
            Ev::Click(B1) => self.st.done = !self.st.done,
            Ev::Click(B2) => self.st = OneSt::default(),
            _ => return,
        }
        act.save(json!(self.st));
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Streak ——

fn streak_of(days: &[String], today: NaiveDate) -> u32 {
    let has = |d: NaiveDate| days.iter().any(|k| *k == key(d));
    let mut d = if has(today) { today } else { today - Duration::days(1) };
    let mut n = 0;
    while has(d) {
        n += 1;
        d -= Duration::days(1);
    }
    n
}

fn best_of(days: &[String]) -> u32 {
    let mut ds: Vec<NaiveDate> = days.iter().filter_map(|k| NaiveDate::parse_from_str(k, "%Y-%m-%d").ok()).collect();
    ds.sort();
    ds.dedup();
    let (mut best, mut run) = (0, 0);
    let mut prev: Option<NaiveDate> = None;
    for d in ds {
        run = if prev.is_some_and(|p| p + Duration::days(1) == d) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(d);
    }
    best
}

struct Streak {
    days: Vec<String>,
    seeded: bool,
}

impl Widget for Streak {
    fn paint(&mut self, cx: &mut Cx) {
        let today = cx.now.date_naive();
        if cx.preview && !self.seeded {
            self.days = (0..40i64).filter(|i| *i < 12 || (i % 3 != 0 && *i > 13)).map(|i| key(today - Duration::days(i))).collect();
            self.seeded = true;
        }
        let topt = ostr(cx.opts, "title");
        let title = if topt.is_empty() { "Workout".to_string() } else { topt.clone() };
        let tk = key(today);
        let done_today = self.days.contains(&tk);
        let streak = streak_of(&self.days, today);
        let best = best_of(&self.days);
        let (w, h) = (cx.w, cx.h);
        let y = head(cx, "🔥", &title, Some(&format!("Best {best}")));
        let bottom = h - 30.0;
        if pick(cx.style, &["flame", "calendar"]) == "flame" {
            let mid = y + (bottom - y) / 2.0;
            let fs = ((bottom - y) * 0.42).clamp(12.0, 26.0);
            let num = streak.to_string();
            let ns = ((bottom - y) * 0.75).clamp(18.0, 40.0);
            let nw = cx.text_w(&num, ns, 750);
            let sub = "day streak";
            let sw = cx.text_w(sub, 12.0, 500);
            let total = fs * 1.5 + 6.0 + nw + 6.0 + sw;
            let x = ((w - total) / 2.0).max(0.0);
            if streak > 0 {
                cx.circle(x + fs * 0.75, mid, fs * 0.9, (255, 159, 10, 0.18));
            }
            cx.emoji("🔥", x + fs * 0.75, mid, fs);
            cx.text(&num, r(x + fs * 1.5 + 6.0, mid - ns * 0.62, nw + 4.0, ns * 1.25), ns, 750, Al::Left, WHITE);
            if total <= w {
                cx.text(sub, r(x + fs * 1.5 + 12.0 + nw, mid - 2.0, sw + 4.0, 16.0), 12.0, 500, Al::Left, DIM);
            }
        } else {
            let weeks = 5i64;
            let start = today - Duration::days(today.weekday().num_days_from_monday() as i64 + (weeks - 1) * 7);
            let gap = 3.0;
            let cw = (w - gap * 6.0) / 7.0;
            let ch = (((bottom - y - 2.0) - gap * 4.0) / 5.0).clamp(4.0, 18.0);
            let top = y + ((bottom - y - 2.0) - (ch * 5.0 + gap * 4.0)).max(0.0) / 2.0;
            for i in 0..weeks * 7 {
                let d = start + Duration::days(i);
                let k = key(d);
                let area = r((i % 7) as f32 * (cw + gap), top + (i / 7) as f32 * (ch + gap), cw, ch);
                let future = d > today;
                if self.days.contains(&k) {
                    cx.fill_h(area, 3.0, (255, 159, 10, 1.0), (255, 69, 58, 1.0));
                } else {
                    cx.fill(area, 3.0, (255, 255, 255, if future { 0.04 } else { 0.12 }));
                }
                if d == today {
                    cx.outline(area, 3.0, WHITE, 1.5);
                }
            }
        }
        let label = if done_today { "✓ Done today".to_string() } else { format!("Check in · {streak} day{}", if streak == 1 { "" } else { "s" }) };
        let bg = if done_today { (255, 159, 10, 0.85) } else { (255, 255, 255, 0.16) };
        pill(cx, B1, r(0.0, h - 26.0, w, 26.0), &label, bg, WHITE);
        cx.settings(&[(SETTINGS_IDS, "Tracking", topt, "Workout")]);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if opt_edit(&ev, act, &["title"]) {
            return;
        }
        if let Ev::Click(B1) = ev {
            let tk = key(today());
            if let Some(p) = self.days.iter().position(|k| *k == tk) {
                self.days.remove(p);
            } else {
                self.days.push(tk);
                if self.days.len() > 400 {
                    self.days.remove(0);
                }
            }
            act.save(json!(self.days));
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id >= SETTINGS_IDS
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Mail ——

#[derive(Default)]
struct MailCache {
    list: Option<Vec<MailMessage>>,
    at: Option<Instant>,
    busy: bool,
}

fn sample_mail(now: chrono::DateTime<Local>) -> Vec<MailMessage> {
    let m = |i: u32, from: &str, subject: &str, preview: &str, unread: bool, mins: i64| MailMessage {
        id: format!("s{i}"),
        provider: "sample".into(),
        subject: subject.into(),
        from: from.into(),
        preview: preview.into(),
        received_at: (now - Duration::minutes(mins)).to_rfc3339(),
        is_unread: unread,
        web_link: None,
    };
    vec![
        m(1, "Ana Silva", "Release notes draft", "Here's the first pass — let me know what you think about…", true, 12),
        m(2, "GitHub", "[lucent] PR #214 merged", "Your pull request was merged into main.", true, 48),
        m(3, "Mia", "Lunch tomorrow?", "There's a new ramen place near the office.", true, 95),
        m(4, "Calendar", "Design review moved", "The design review is now on Thursday at 3 PM.", false, 180),
    ]
}

fn ago(raw: &str, now: chrono::DateTime<Local>) -> String {
    let t = chrono::DateTime::parse_from_rfc3339(raw).or_else(|_| chrono::DateTime::parse_from_rfc2822(raw));
    let Ok(t) = t else { return String::new() };
    let m = (now.timestamp() - t.timestamp()).max(0) / 60;
    if m < 60 {
        format!("{m}m")
    } else if m < 60 * 24 {
        format!("{}h", (m as f32 / 60.0).round() as i64)
    } else {
        t.with_timezone(&Local).format("%-d %b").to_string()
    }
}

struct Mail {
    cache: Arc<Mutex<MailCache>>,
    shown: Vec<MailMessage>,
}

impl Mail {
    /// Reads the inbox on a worker thread (network), every five minutes.
    fn fetch(&self, app: &tauri::AppHandle) {
        {
            let mut c = match self.cache.lock() {
                Ok(c) => c,
                Err(_) => return,
            };
            if c.busy || c.at.is_some_and(|t| t.elapsed().as_secs() < 300) {
                return;
            }
            c.busy = true;
            c.at = Some(Instant::now());
        }
        let (app, cache) = (app.clone(), self.cache.clone());
        std::thread::spawn(move || {
            let got = match app.try_state::<Db>() {
                Some(st) => tauri::async_runtime::block_on(crate::connections::get_mail_inbox(st, "all".into(), Some(10))).ok(),
                None => None,
            };
            if let Ok(mut c) = cache.lock() {
                c.busy = false;
                if let Some(l) = got {
                    c.list = Some(l);
                } else if c.list.is_none() {
                    c.list = Some(Vec::new());
                }
            }
        });
    }
}

impl Widget for Mail {
    fn paint(&mut self, cx: &mut Cx) {
        let loading;
        if cx.preview {
            self.shown = sample_mail(cx.now);
            loading = false;
        } else {
            self.fetch(cx.app);
            let c = self.cache.lock().ok();
            loading = c.as_ref().is_some_and(|c| c.list.is_none());
            self.shown = c.and_then(|c| c.list.clone()).unwrap_or_default();
        }
        let unread = self.shown.iter().filter(|m| m.is_unread).count();
        let (w, h) = (cx.w, cx.h);
        if pick(cx.style, &["count", "latest"]) == "count" {
            let y = head(cx, "✉️", "Mail", None);
            let peek_h = 34.0;
            let mid = y + (h - y - peek_h - 4.0) / 2.0;
            let num = unread.to_string();
            let ns = ((h - y - peek_h) * 0.62).clamp(22.0, 40.0);
            let nw = cx.text_w(&num, ns, 700);
            cx.text(&num, r(0.0, mid - ns * 0.62, nw + 4.0, ns * 1.25), ns, 700, Al::Left, WHITE);
            let sub = if unread == 1 { "unread message" } else { "unread messages" };
            cx.text(sub, r(nw + 8.0, mid - 4.0, (w - nw - 8.0).max(1.0), 16.0), 12.0, 500, Al::Left, DIM);
            let area = r(0.0, h - peek_h, w, peek_h);
            if let Some(top) = self.shown.first().cloned() {
                let hover = cx.hit(row_id(0, 0), area);
                cx.fill(area, 9.0, (255, 255, 255, if hover { 0.16 } else { 0.09 }));
                cx.text(&top.from, r(8.0, area.top + 2.0, w - 16.0, 15.0), 11.5, 650, Al::Left, WHITE);
                cx.text(&top.subject, r(8.0, area.top + 16.0, w - 16.0, 15.0), 11.0, 500, Al::Left, DIM);
            } else {
                let s = if loading { "Checking inbox…" } else { "Inbox zero ✨" };
                cx.text(s, area, 12.0, 500, Al::Left, DIM);
            }
            return;
        }
        let right = (unread > 0).then(|| format!("{unread} unread"));
        let mut y = head(cx, "✉️", "Inbox", right.as_deref());
        let max = match cx.size {
            "small" => 2,
            "medium" => 3,
            _ => 7,
        };
        if self.shown.is_empty() {
            let s = if loading { "Checking inbox…" } else { "No mail. Connect an account in Settings." };
            empty(cx, s, r(0.0, y, w, h - y), WHITE);
            return;
        }
        let rich = cx.tall();
        let rh = if rich { 42.0 } else { 27.0 };
        let now = cx.now;
        for (i, m) in self.shown.clone().iter().enumerate().take(max) {
            if y + rh > h + 1.0 {
                break;
            }
            let hover = cx.hit(row_id(i, 0), r(0.0, y, w, rh - 1.0));
            if hover {
                cx.fill(r(-3.0, y, w + 6.0, rh - 1.0), 8.0, (255, 255, 255, 0.08));
            }
            if m.is_unread {
                cx.circle(4.0, y + 8.0, 3.5, BLUE);
            }
            let x = 12.0;
            let a = ago(&m.received_at, now);
            let aw = cx.text_w(&a, 10.5, 500) + 6.0;
            let fw = if m.is_unread { 700 } else { 550 };
            cx.text(&m.from, r(x, y, w - x - aw, 15.0), 12.0, fw, Al::Left, WHITE);
            cx.text(&a, r(0.0, y, w, 15.0), 10.5, 500, Al::Right, FAINT);
            cx.text(&m.subject, r(x, y + 13.0, w - x, 13.0), 11.0, 500, Al::Left, if m.is_unread { (255, 255, 255, 0.85) } else { DIM });
            if rich {
                cx.text(&m.preview, r(x, y + 26.0, w - x, 13.0), 10.5, 400, Al::Left, FAINT);
            }
            y += rh;
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some((i, _)) = row_of(id) {
                if let Some(link) = self.shown.get(i).and_then(|m| m.web_link.clone()) {
                    act.open(&link);
                }
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        if self.cache.lock().is_ok_and(|c| c.busy) {
            1000
        } else {
            30_000
        }
    }
}

// —— Reading list ——

#[derive(Serialize, Deserialize, Clone, Default)]
struct LinkItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    read: bool,
}

fn host(url: &str) -> String {
    let s = url.split("://").nth(1).unwrap_or(url);
    let h = s.split(['/', '?', '#']).next().unwrap_or(s);
    h.strip_prefix("www.").unwrap_or(h).to_string()
}

fn parse_link(text: &str) -> Option<LinkItem> {
    let tok = text.split_whitespace().find(|t| {
        t.starts_with("http://") || t.starts_with("https://") || {
            let core = t.split('/').next().unwrap_or("");
            let parts: Vec<&str> = core.split('.').collect();
            parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'))
        }
    })?;
    let url = if tok.starts_with("http://") || tok.starts_with("https://") { tok.to_string() } else { format!("https://{tok}") };
    let rest = text.replacen(tok, "", 1).trim().to_string();
    let title = if rest.is_empty() { host(&url) } else { rest };
    Some(LinkItem { id: uid(), url, title, read: false })
}

fn sample_links() -> Vec<LinkItem> {
    let l = |id: &str, url: &str, title: &str, read: bool| LinkItem { id: id.into(), url: url.into(), title: title.into(), read };
    vec![
        l("a", "https://developer.mozilla.org", "CSS container queries guide", false),
        l("b", "https://tauri.app", "Tauri 2 release notes", false),
        l("c", "https://www.nytimes.com", "The weekend long read", true),
        l("d", "https://github.com", "Trending repositories", false),
    ]
}

fn hue_of(s: &str) -> f32 {
    s.encode_utf16().fold(7u32, |h, c| (h * 31 + c as u32) % 360) as f32
}

fn badge(cx: &mut Cx, h: &str, x: f32, y: f32, size: f32) {
    cx.fill(r(x, y, size, size), size * 0.3, hsl(hue_of(h), 0.55, 0.45));
    let l: String = h.chars().take(1).collect::<String>().to_uppercase();
    cx.text(&l, r(x, y, size, size), size * 0.55, 700, Al::Center, WHITE);
}

struct Links {
    list: Vec<LinkItem>,
    entry: Entry,
    scroll: usize,
    seeded: bool,
}

impl Links {
    fn ordered(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.list.len()).filter(|&i| !self.list[i].read).collect();
        v.extend((0..self.list.len()).filter(|&i| self.list[i].read));
        v
    }
}

impl Widget for Links {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && !self.seeded {
            self.list = sample_links();
            self.seeded = true;
        }
        let (w, h) = (cx.w, cx.h);
        let unread = self.list.iter().filter(|l| !l.read).count();
        let right = (!self.list.is_empty()).then(|| format!("{unread} unread"));
        let mut y = head(cx, "🔖", "Reading list", right.as_deref());
        let ih = if h <= 170.0 { 24.0 } else { 28.0 };
        let bottom = h - ih - 4.0;
        let order = self.ordered();
        if order.is_empty() {
            empty(cx, "Type a link below to save it", r(0.0, y, w, bottom - y), WHITE);
        }
        if pick(cx.style, &["list", "tiles"]) == "tiles" {
            let cols = if w >= 300.0 { 3 } else { 2 };
            let gap = 6.0;
            let tw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let th = 46.0;
            let rows = order.len().div_ceil(cols);
            let mut srow = self.scroll;
            let vis_rows = rows_fit(y, bottom + gap, th + gap, rows, &mut srow);
            self.scroll = srow;
            for (slot, &ix) in order.iter().enumerate().skip(self.scroll * cols).take(vis_rows * cols) {
                let l = self.list[ix].clone();
                let k = slot - self.scroll * cols;
                let area = r((k % cols) as f32 * (tw + gap), y + (k / cols) as f32 * (th + gap), tw, th);
                let hover = cx.hit(row_id(slot, 0), area);
                cx.fill(area, 9.0, (255, 255, 255, if hover { 0.16 } else { 0.09 }));
                let hs = host(&l.url);
                badge(cx, &hs, area.left + 6.0, area.top + 6.0, 16.0);
                let a = if l.read { 0.5 } else { 1.0 };
                cx.text(&hs, r(area.left + 26.0, area.top + 5.0, tw - 30.0, 16.0), 10.0, 500, Al::Left, alpha(DIM, a));
                cx.text(&l.title, r(area.left + 6.0, area.top + 25.0, tw - 12.0, 16.0), 11.5, 600, Al::Left, alpha(WHITE, a));
            }
        } else {
            let rh = 30.0;
            let vis = rows_fit(y, bottom, rh, order.len(), &mut self.scroll);
            for (slot, &ix) in order.iter().enumerate().skip(self.scroll).take(vis) {
                let l = self.list[ix].clone();
                let (a, b, c) = (row_id(slot, 0), row_id(slot, 1), row_id(slot, 2));
                cx.hit(a, r(0.0, y, w - 48.0, rh));
                cx.hit(b, r(w - 48.0, y, 24.0, rh));
                cx.hit(c, r(w - 24.0, y, 24.0, rh));
                let hover = cx.is_hover(a) || cx.is_hover(b) || cx.is_hover(c);
                if hover {
                    cx.fill(r(-3.0, y + 1.0, w + 6.0, rh - 2.0), 8.0, (255, 255, 255, 0.07));
                }
                let hs = host(&l.url);
                badge(cx, &hs, 2.0, y + 5.0, 20.0);
                let al = if l.read { 0.5 } else { 1.0 };
                let tw = w - 30.0 - if hover { 50.0 } else { 2.0 };
                cx.text(&l.title, r(30.0, y + 1.0, tw, 15.0), 12.0, 600, Al::Left, alpha(WHITE, al));
                cx.text(&hs, r(30.0, y + 15.0, tw, 13.0), 10.5, 500, Al::Left, alpha(DIM, al));
                if hover {
                    let my = y + rh / 2.0;
                    glyph(cx, if l.read { "↩" } else { "✓" }, w - 36.0, my, 12.0, if cx.is_hover(b) { WHITE } else { DIM });
                    glyph(cx, "×", w - 12.0, my, 15.0, if cx.is_hover(c) { WHITE } else { DIM });
                }
                y += rh;
            }
        }
        let v = self.entry.s.clone();
        input(cx, INPUT, r(0.0, h - ih, w, ih), &v, "Add a link (optional title)…", (255, 255, 255, 0.12), WHITE);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Some(t) = self.entry.ev(&ev, INPUT) {
            if let Some(l) = parse_link(&t) {
                self.list.insert(0, l);
                self.list.truncate(60);
                act.save(json!(self.list));
            }
            return;
        }
        match ev {
            Ev::Wheel(_, d) => wheel(&mut self.scroll, d),
            Ev::Click(id) => {
                let Some((slot, k)) = row_of(id) else { return };
                let order = self.ordered();
                let Some(&ix) = order.get(slot) else { return };
                match k {
                    0 => {
                        let url = self.list[ix].url.clone();
                        act.open(&url);
                        self.list[ix].read = true;
                    }
                    1 => self.list[ix].read = !self.list[ix].read,
                    _ => {
                        self.list.remove(ix);
                    }
                }
                act.save(json!(self.list));
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
}

// —— Mood ——

const MOODS: [(&str, &str, Col); 5] = [
    ("😞", "Rough", (139, 156, 247, 1.0)),
    ("😕", "Meh", (124, 196, 245, 1.0)),
    ("😐", "Okay", (156, 163, 175, 1.0)),
    ("🙂", "Good", (134, 239, 172, 1.0)),
    ("😄", "Great", (252, 211, 77, 1.0)),
];

struct Mood {
    log: HashMap<String, usize>,
    seeded: bool,
}

impl Mood {
    fn picker(&self, cx: &mut Cx, y: f32, cur: Option<usize>) {
        let w = cx.w;
        let bw = (w / 5.0 - 4.0).min(32.0);
        let total = bw * 5.0 + 4.0 * 4.0;
        let x0 = (w - total) / 2.0;
        for (i, (e, _, _)) in MOODS.iter().enumerate() {
            let area = r(x0 + i as f32 * (bw + 4.0), y, bw, 26.0);
            let hover = cx.hit(ROW + i as u32, area);
            let on = cur == Some(i);
            if on || hover {
                cx.fill(area, 9.0, (255, 255, 255, if on { 0.24 } else { 0.12 }));
            }
            if on {
                cx.outline(area, 9.0, (255, 255, 255, 0.5), 1.2);
            }
            cx.emoji(e, area.left + bw / 2.0, y + 13.0, (bw * 0.45).min(13.0));
        }
    }
}

impl Widget for Mood {
    fn paint(&mut self, cx: &mut Cx) {
        let today = cx.now.date_naive();
        if cx.preview && !self.seeded {
            for (i, m) in [3usize, 4, 2, 3, 1, 4, 3].iter().enumerate() {
                self.log.insert(key(today - Duration::days(i as i64)), *m);
            }
            self.seeded = true;
        }
        let tk = key(today);
        let cur = self.log.get(&tk).copied().filter(|m| *m < 5);
        let (w, h) = (cx.w, cx.h);
        let y = head(cx, "🌈", "Mood", Some(cur.map(|m| MOODS[m].1).unwrap_or("Not logged")));
        let py = h - 26.0;
        if pick(cx.style, &["today", "week"]) == "today" {
            let avail = py - y;
            let es = (avail * 0.32).clamp(10.0, 24.0);
            let mid = y + (avail - 14.0) / 2.0;
            match cur {
                Some(m) => cx.emoji(MOODS[m].0, w / 2.0, mid, es),
                None => {
                    cx.ring_line(w / 2.0, mid, es * 0.72, (255, 255, 255, 0.35), 1.5);
                }
            }
            let q = if cur.is_some() { "Logged for today" } else { "How are you feeling?" };
            cx.text(q, r(0.0, py - 17.0, w, 14.0), 11.0, 500, Al::Center, DIM);
        } else {
            let colw = w / 7.0;
            let bar_bottom = py - 24.0;
            let bar_top = y;
            let bh = (bar_bottom - bar_top).max(4.0);
            for di in 0..7i64 {
                let d = today - Duration::days(6 - di);
                let k = key(d);
                let m = self.log.get(&k).copied().filter(|m| *m < 5);
                let x = di as f32 * colw;
                let bw = (colw * 0.42).min(14.0);
                let bx = x + (colw - bw) / 2.0;
                cx.fill(r(bx, bar_top, bw, bh), bw / 2.0, (255, 255, 255, 0.08));
                let (frac, col) = match m {
                    Some(m) => ((m + 1) as f32 / 5.0, MOODS[m].2),
                    None => (0.06, (255, 255, 255, 0.18)),
                };
                let fh = (bh * frac).max(bw.min(4.0));
                cx.fill(r(bx, bar_bottom - fh, bw, fh), bw / 2.0, col);
                match m {
                    Some(m) => cx.emoji(MOODS[m].0, x + colw / 2.0, bar_bottom + 7.0, 7.5),
                    None => glyph(cx, "·", x + colw / 2.0, bar_bottom + 7.0, 10.0, DIM),
                }
                let l: String = d.format("%a").to_string().chars().take(1).collect();
                let is_today = di == 6;
                cx.text(&l, r(x, bar_bottom + 14.0, colw, 10.0), 9.0, if is_today { 800 } else { 600 }, Al::Center, if is_today { WHITE } else { DIM });
            }
        }
        self.picker(cx, py, cur);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(i) = idx_of(id).filter(|i| *i < 5) {
                self.log.insert(key(today()), i);
                act.save(json!(self.log));
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Kanban ——

#[derive(Serialize, Deserialize, Clone, Default)]
struct Card {
    #[serde(default)]
    id: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    col: u8,
}

const COLS: [(&str, Col); 3] = [("To do", BLUE), ("Doing", ORANGE), ("Done", GREEN)];

fn sample_cards() -> Vec<Card> {
    let c = |id: &str, text: &str, col: u8| Card { id: id.into(), text: text.into(), col };
    vec![
        c("1", "Write onboarding copy", 0),
        c("2", "Fix dock flicker", 0),
        c("3", "Widget gallery search", 1),
        c("4", "Weather icons", 2),
        c("5", "App icon export", 2),
    ]
}

struct Kanban {
    cards: Vec<Card>,
    entry: Entry,
    scroll: usize,
    seeded: bool,
}

impl Widget for Kanban {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && !self.seeded {
            self.cards = sample_cards();
            self.seeded = true;
        }
        let (w, h) = (cx.w, cx.h);
        let done = self.cards.iter().filter(|c| c.col == 2).count();
        let y = head(cx, "📋", "Board", Some(&format!("{done}/{} done", self.cards.len())));
        let ih = if h <= 170.0 { 24.0 } else { 28.0 };
        let bottom = h - ih - 4.0;
        let gap = 6.0;
        let colw = (w - gap * 2.0) / 3.0;
        let ch = 22.0;
        let lists: Vec<Vec<usize>> = (0..3u8).map(|ci| (0..self.cards.len()).filter(|&i| self.cards[i].col == ci).collect()).collect();
        let most = lists.iter().map(|l| l.len()).max().unwrap_or(0);
        let vis = rows_fit(y + 18.0, bottom, ch + 3.0, most, &mut self.scroll);
        for (ci, (name, col)) in COLS.iter().enumerate() {
            let x = ci as f32 * (colw + gap);
            cx.fill(r(x, y, colw, bottom - y), 8.0, (255, 255, 255, 0.05));
            cx.circle(x + 7.0, y + 8.0, 3.0, *col);
            cx.text(name, r(x + 13.0, y, colw - 30.0, 16.0), 11.0, 700, Al::Left, WHITE);
            cx.text(&lists[ci].len().to_string(), r(x, y, colw - 6.0, 16.0), 10.5, 600, Al::Right, DIM);
            let mut cy = y + 18.0;
            for &i in lists[ci].iter().skip(self.scroll).take(vis) {
                let card = self.cards[i].clone();
                let area = r(x + 3.0, cy, colw - 6.0, ch);
                cx.fill(area, 6.0, (255, 255, 255, 0.11));
                let nb = if ci == 0 { 1.0 } else { 2.0 };
                let tw = colw - 12.0 - nb * 15.0;
                cx.text(&card.text, r(x + 8.0, cy, tw, ch), 11.0, 500, Al::Left, WHITE);
                let mut bx = x + colw - 5.0 - 7.5;
                // the right button: move on, or remove when done
                let (rid, rl) = if ci < 2 { (row_id(i, 1), "›") } else { (row_id(i, 2), "×") };
                let hv = cx.hit(rid, r(bx - 7.5, cy + 3.5, 15.0, 15.0));
                cx.fill(r(bx - 7.5, cy + 3.5, 15.0, 15.0), 4.0, (255, 255, 255, if hv { 0.28 } else { 0.12 }));
                glyph(cx, rl, bx, cy + ch / 2.0, 11.0, WHITE);
                if ci > 0 {
                    bx -= 16.0;
                    let hv = cx.hit(row_id(i, 0), r(bx - 7.5, cy + 3.5, 15.0, 15.0));
                    cx.fill(r(bx - 7.5, cy + 3.5, 15.0, 15.0), 4.0, (255, 255, 255, if hv { 0.28 } else { 0.12 }));
                    glyph(cx, "‹", bx, cy + ch / 2.0, 11.0, WHITE);
                }
                cy += ch + 3.0;
            }
            let more = lists[ci].len().saturating_sub(self.scroll + vis);
            if more > 0 && cy + 10.0 <= bottom {
                cx.text(&format!("+{more}"), r(x, cy - 2.0, colw, 12.0), 9.5, 600, Al::Center, DIM);
            }
        }
        let v = self.entry.s.clone();
        input(cx, INPUT, r(0.0, h - ih, w, ih), &v, "Add a card to To do…", (255, 255, 255, 0.12), WHITE);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Some(t) = self.entry.ev(&ev, INPUT) {
            self.cards.push(Card { id: uid(), text: t, col: 0 });
            act.save(json!(self.cards));
            return;
        }
        match ev {
            Ev::Wheel(_, d) => wheel(&mut self.scroll, d),
            Ev::Click(id) => {
                let Some((i, k)) = row_of(id) else { return };
                if i >= self.cards.len() {
                    return;
                }
                match k {
                    0 => self.cards[i].col = self.cards[i].col.saturating_sub(1),
                    1 => self.cards[i].col = (self.cards[i].col + 1).min(2),
                    _ => {
                        self.cards.remove(i);
                    }
                }
                act.save(json!(self.cards));
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
}

// —— Week planner ——

struct Planner {
    plan: HashMap<String, Vec<Item>>,
    sel: Option<NaiveDate>,
    entry: Entry,
    scroll: usize,
    seeded: bool,
}

fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

impl Planner {
    fn sel_day(&self, today: NaiveDate) -> NaiveDate {
        let mon = monday_of(today);
        self.sel.filter(|d| *d >= mon && *d < mon + Duration::days(7)).unwrap_or(today)
    }
}

impl Widget for Planner {
    fn paint(&mut self, cx: &mut Cx) {
        let today = cx.now.date_naive();
        let mon = monday_of(today);
        if cx.preview && !self.seeded {
            let d = |i: i64| key(mon + Duration::days(i));
            self.plan.insert(d(0), items(&[("Gym", true), ("Call bank", true)]));
            self.plan.insert(d(1), items(&[("Dentist 9:30", true)]));
            self.plan.insert(d(2), items(&[("Team lunch", false), ("Ship v2", false)]));
            self.plan.insert(d(3), items(&[("Piano lesson", false)]));
            self.plan.insert(d(4), items(&[("Date night", false)]));
            self.plan.insert(d(5), items(&[("Farmers market", false), ("Hike", false)]));
            self.seeded = true;
        }
        let sel = self.sel_day(today);
        let (w, h) = (cx.w, cx.h);
        let tall = cx.tall();
        let mut y = if tall {
            let right = format!("{} – {}", short_date(mon), short_date(mon + Duration::days(6)));
            head(cx, "🗓️", "This week", Some(&right))
        } else {
            0.0
        };
        let dw = w / 7.0;
        let dh = 36.0;
        for i in 0..7i64 {
            let d = mon + Duration::days(i);
            let area = r(i as f32 * dw + 1.5, y, dw - 3.0, dh);
            let hover = cx.hit(DAY + i as u32, area);
            let is_sel = d == sel;
            if is_sel || hover {
                cx.fill(area, 9.0, (255, 255, 255, if is_sel { 0.22 } else { 0.1 }));
            }
            let a = if d < today { 0.5 } else { 1.0 };
            cx.text(&d.format("%a").to_string(), r(area.left, y + 1.0, dw - 3.0, 12.0), 9.5, 600, Al::Center, alpha(DIM, a));
            let nc = if d == today { (255, 159, 10, 1.0) } else { alpha(WHITE, a) };
            cx.text(&d.day().to_string(), r(area.left, y + 11.0, dw - 3.0, 17.0), 13.0, 700, Al::Center, nc);
            if let Some(l) = self.plan.get(&key(d)) {
                let n = l.len().min(4);
                let x0 = area.left + (dw - 3.0) / 2.0 - (n as f32 - 1.0) * 3.0;
                for (j, it) in l.iter().take(4).enumerate() {
                    cx.circle(x0 + j as f32 * 6.0, y + 31.0, 2.0, if it.done { (255, 255, 255, 0.35) } else { PURPLE });
                }
            }
        }
        y += dh + 4.0;
        if tall {
            let label = if sel == today { "Today".to_string() } else { sel.format("%A, %-d %b").to_string() };
            cx.text(&label, r(0.0, y, w, 14.0), 11.0, 700, Al::Left, DIM);
            y += 15.0;
        }
        let ih = if h <= 170.0 { 24.0 } else { 28.0 };
        let bottom = h - ih - 3.0;
        let list = self.plan.get(&key(sel)).cloned().unwrap_or_default();
        let rh = if tall { 24.0 } else { 21.0 };
        let vis = rows_fit(y, bottom, rh, list.len(), &mut self.scroll);
        if list.is_empty() {
            empty(cx, "Nothing planned", r(0.0, y, w, bottom - y), WHITE);
        }
        for (i, it) in list.iter().enumerate().skip(self.scroll).take(vis) {
            item_row(cx, i, y, rh, it, PURPLE, false);
            y += rh;
        }
        let v = self.entry.s.clone();
        input(cx, INPUT, r(0.0, h - ih, w, ih), &v, "Add a plan…", (255, 255, 255, 0.12), WHITE);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        let today = today();
        let k = key(self.sel_day(today));
        if let Some(t) = self.entry.ev(&ev, INPUT) {
            self.plan.entry(k).or_default().push(Item { id: uid(), text: t, done: false });
            act.save(json!(self.plan));
            return;
        }
        match ev {
            Ev::Wheel(_, d) => wheel(&mut self.scroll, d),
            Ev::Click(id) if (DAY..DAY + 7).contains(&id) => {
                self.sel = Some(monday_of(today) + Duration::days((id - DAY) as i64));
                self.scroll = 0;
            }
            Ev::Click(id) => {
                let Some((i, kk)) = row_of(id) else { return };
                let Some(list) = self.plan.get_mut(&k) else { return };
                if i >= list.len() {
                    return;
                }
                if kk == 0 {
                    list[i].done = !list[i].done;
                } else {
                    list.remove(i);
                }
                // keep only this year's worth of days
                if self.plan.len() > 120 {
                    let cut = key(today - Duration::days(60));
                    self.plan.retain(|d, l| *d >= cut && !l.is_empty());
                }
                act.save(json!(self.plan));
            }
            _ => {}
        }
    }
    fn wants_text(&self, id: u32) -> bool {
        id == INPUT
    }
    fn interval_ms(&self) -> u32 {
        30_000
    }
}

// —— Gallery ——

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "productivity.todo",
            label: "To-do",
            blurb: "Check off, add and clear tasks",
            icon: "✅",
            category: "productivity",
            sizes: &["medium", "small", "large"],
            styles: &[("list", "List"), ("card", "Progress card")],
            glass: true,
            make: |s| Box::new(Checklist::new(&TODO, s)),
        },
        Def {
            id: "productivity.agenda",
            label: "Agenda",
            blurb: "Today's and upcoming events",
            icon: "📆",
            category: "productivity",
            sizes: &["medium", "small", "large"],
            styles: &[("list", "List"), ("timeline", "Timeline")],
            glass: true,
            make: |_| Box::new(Agenda),
        },
        Def {
            id: "productivity.countdown",
            label: "Countdown",
            blurb: "Days until your next event or a date",
            icon: "⏳",
            category: "productivity",
            sizes: &["small", "medium"],
            styles: &[("ring", "Ring"), ("big", "Big number")],
            glass: true,
            make: |_| Box::new(Countdown),
        },
        Def {
            id: "productivity.sticky",
            label: "Sticky note",
            blurb: "A paper note that saves as you type",
            icon: "🟨",
            category: "productivity",
            sizes: &["small", "medium", "large"],
            styles: &[("yellow", "Yellow"), ("pink", "Pink"), ("blue", "Blue"), ("green", "Green")],
            glass: false,
            make: |s| Box::new(Sticky { text: s.as_str().unwrap_or("").to_string(), seeded: false }),
        },
        Def {
            id: "productivity.notes",
            label: "Notes",
            blurb: "Your app notes, pinned first",
            icon: "🗒️",
            category: "productivity",
            sizes: &["medium", "large", "small"],
            styles: &[],
            glass: true,
            make: |_| Box::new(NotesList { cache: NoteCache::default(), open: None, entry: Entry::default(), scroll: 0 }),
        },
        Def {
            id: "productivity.note-editor",
            label: "Quick note",
            blurb: "Edit your notes right on the desktop",
            icon: "📝",
            category: "productivity",
            sizes: &["medium", "large", "small"],
            styles: &[],
            glass: true,
            make: |_| Box::new(NoteEditor { cache: NoteCache::default(), cur: None, title: String::new(), body: String::new(), init: false }),
        },
        Def {
            id: "productivity.habits",
            label: "Habit tracker",
            blurb: "A week of check marks for each habit",
            icon: "🗓️",
            category: "productivity",
            sizes: &["medium", "large", "small"],
            styles: &[("grid", "Week grid"), ("rings", "Rings")],
            glass: true,
            make: |s| Box::new(Habits { done: serde_json::from_value(s).unwrap_or_default(), seeded: false }),
        },
        Def {
            id: "productivity.goal",
            label: "Goal",
            blurb: "Count your way to a target",
            icon: "🎯",
            category: "productivity",
            sizes: &["small", "medium"],
            styles: &[("ring", "Ring"), ("bar", "Bar")],
            glass: true,
            make: |s| Box::new(Goal { count: s.as_f64().unwrap_or(0.0), seeded: false }),
        },
        Def {
            id: "productivity.water",
            label: "Water",
            blurb: "Glasses of water today",
            icon: "💧",
            category: "productivity",
            sizes: &["small", "medium"],
            styles: &[("glass", "Glass"), ("drops", "Drops")],
            glass: true,
            make: |s| Box::new(Water { st: serde_json::from_value(s).unwrap_or_default(), seeded: false }),
        },
        Def {
            id: "productivity.focus",
            label: "Focus timer",
            blurb: "25/5 pomodoro cycles",
            icon: "🍅",
            category: "productivity",
            sizes: &["small", "medium", "large"],
            styles: &[("ring", "Ring"), ("minimal", "Minimal")],
            glass: true,
            make: |s| {
                let mut st: FocusSt = serde_json::from_value(s).unwrap_or_default();
                st.settle(now_ms());
                Box::new(Focus { st, seeded: false })
            },
        },
        Def {
            id: "productivity.one-thing",
            label: "One thing",
            blurb: "The single thing that matters today",
            icon: "⭐",
            category: "productivity",
            sizes: &["medium", "small"],
            styles: &[("glass", "Glass"), ("bold", "Bold")],
            glass: true,
            make: |s| Box::new(OneThing { st: serde_json::from_value(s).unwrap_or_default(), entry: Entry::default(), seeded: false }),
        },
        Def {
            id: "productivity.streak",
            label: "Streak",
            blurb: "Keep a daily chain going",
            icon: "🔥",
            category: "productivity",
            sizes: &["small", "medium"],
            styles: &[("flame", "Flame"), ("calendar", "Calendar")],
            glass: true,
            make: |s| Box::new(Streak { days: serde_json::from_value(s).unwrap_or_default(), seeded: false }),
        },
        Def {
            id: "productivity.mail",
            label: "Mail",
            blurb: "Unread count and latest messages",
            icon: "✉️",
            category: "productivity",
            sizes: &["small", "medium", "large"],
            styles: &[("count", "Unread"), ("latest", "Latest")],
            glass: true,
            make: |_| Box::new(Mail { cache: Arc::new(Mutex::new(MailCache::default())), shown: Vec::new() }),
        },
        Def {
            id: "productivity.links",
            label: "Reading list",
            blurb: "Links to read later",
            icon: "🔖",
            category: "productivity",
            sizes: &["medium", "large", "small"],
            styles: &[("list", "List"), ("tiles", "Tiles")],
            glass: true,
            make: |s| Box::new(Links { list: serde_json::from_value(s).unwrap_or_default(), entry: Entry::default(), scroll: 0, seeded: false }),
        },
        Def {
            id: "productivity.mood",
            label: "Mood",
            blurb: "Log how you feel each day",
            icon: "🌈",
            category: "productivity",
            sizes: &["small", "medium"],
            styles: &[("today", "Today"), ("week", "Week")],
            glass: true,
            make: |s| Box::new(Mood { log: serde_json::from_value(s).unwrap_or_default(), seeded: false }),
        },
        Def {
            id: "productivity.kanban",
            label: "Board",
            blurb: "A mini kanban: to do, doing, done",
            icon: "📋",
            category: "productivity",
            sizes: &["large", "medium"],
            styles: &[],
            glass: true,
            make: |s| Box::new(Kanban { cards: serde_json::from_value(s).unwrap_or_default(), entry: Entry::default(), scroll: 0, seeded: false }),
        },
        Def {
            id: "productivity.planner",
            label: "Week planner",
            blurb: "Plans for each day of this week",
            icon: "🗓️",
            category: "productivity",
            sizes: &["large", "medium"],
            styles: &[],
            glass: true,
            make: |s| Box::new(Planner { plan: serde_json::from_value(s).unwrap_or_default(), sel: None, entry: Entry::default(), scroll: 0, seeded: false }),
        },
        Def {
            id: "productivity.shopping",
            label: "Shopping list",
            blurb: "Things to buy, ticked off as you go",
            icon: "🛒",
            category: "productivity",
            sizes: &["small", "medium", "large"],
            styles: &[("list", "List"), ("receipt", "Receipt")],
            glass: true,
            make: |s| Box::new(Checklist::new(&SHOPPING, s)),
        },
    ]
}
