//! System widgets (native): CPU, memory, graphics, GPU temperature, storage, battery, the
//! overview, activity history, Wi-Fi, sound, brightness, PC health and power. Same ids and
//! looks as the old web library (`src/widgets/library/system.tsx`).

use crate::native_desk::kit::*;
use serde_json::Value;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

// —— Colours and words ——

const NONE_TINT: Col = (255, 255, 255, 0.5);
const TRACK: Col = (255, 255, 255, 0.14);
const SYS_BLUE: Col = (10, 132, 255, 1.0);
const HEAD: f32 = 16.0;

/// Green (or `calm`) when calm, then yellow, orange and red as load climbs.
fn load_tint(v: Option<f32>, calm: Col) -> Col {
    match v {
        None => NONE_TINT,
        Some(v) if v < 0.6 => calm,
        Some(v) if v < 0.8 => YELLOW,
        Some(v) if v < 0.92 => ORANGE,
        _ => RED,
    }
}

fn temp_tint(c: Option<f32>) -> Col {
    match c {
        None => NONE_TINT,
        Some(c) if c < 60.0 => TEAL,
        Some(c) if c < 75.0 => YELLOW,
        Some(c) if c < 85.0 => ORANGE,
        _ => RED,
    }
}

/// A 0–1 value as a whole percent without the sign ("—" when unknown).
fn p(v: Option<f32>) -> String {
    match v {
        Some(v) if v.is_finite() => format!("{}", (v * 100.0).round() as i32),
        _ => "—".into(),
    }
}

fn fmt_bytes(b: Option<u64>) -> String {
    let Some(b) = b else { return "—".into() };
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 10.0 || i == 0 {
        format!("{v:.0} {}", units[i])
    } else {
        format!("{v:.1} {}", units[i])
    }
}

fn pick(style: &str, styles: &[&'static str]) -> &'static str {
    styles.iter().copied().find(|s| *s == style).unwrap_or(styles[0])
}

/// A size relative to the card (the web look used container units of the card).
fn cq_h(cx: &Cx, k: f32) -> f32 {
    (cx.h + 28.0) * k
}
fn cq_w(cx: &Cx, k: f32) -> f32 {
    (cx.w + 32.0) * k
}

/// Short graphics-card name: "NVIDIA GeForce RTX 4070" → "GeForce RTX 4070".
fn short_gpu(name: Option<&str>) -> String {
    let Some(name) = name else { return "Graphics".into() };
    let mut s = name.to_string();
    for pat in ["(TM)", "(tm)", "(R)", "(r)"] {
        s = s.replace(pat, "");
    }
    let kept: Vec<&str> = s
        .split_whitespace()
        .filter(|w| !matches!(w.to_ascii_lowercase().as_str(), "nvidia" | "amd" | "intel" | "corporation"))
        .collect();
    if kept.is_empty() {
        name.to_string()
    } else {
        kept.join(" ")
    }
}

// —— Data ——

#[derive(Clone, Default)]
struct St {
    cpu: Option<f32>,
    ram: Option<f32>,
    ram_used: Option<u64>,
    ram_total: Option<u64>,
    gpu: Option<f32>,
    gpu_name: Option<String>,
    vram: Option<f32>,
    vram_used: Option<u64>,
    vram_total: Option<u64>,
    temp: Option<f32>,
    disk: Option<f32>,
    disk_used: Option<u64>,
    disk_total: Option<u64>,
    disk_label: Option<String>,
    battery: Option<f32>,
    battery_secs: Option<u64>,
    charging: Option<bool>,
}

impl St {
    fn ram_free(&self) -> Option<u64> {
        Some(self.ram_total?.saturating_sub(self.ram_used?))
    }
    fn disk_free(&self) -> Option<u64> {
        Some(self.disk_total?.saturating_sub(self.disk_used?))
    }
}

fn ratio(a: Option<u64>, b: Option<u64>) -> Option<f32> {
    match (a, b) {
        (Some(a), Some(b)) if b > 0 => Some((a as f64 / b as f64).clamp(0.0, 1.0) as f32),
        _ => None,
    }
}

fn sample() -> crate::sysmon::SystemStats {
    let g = 1_073_741_824.0_f64;
    crate::sysmon::SystemStats {
        cpu_pct: 23.0,
        ram_used: (11.2 * g) as u64,
        ram_total: (16.0 * g) as u64,
        gpu_name: Some("NVIDIA GeForce RTX 4070".into()),
        gpu_pct: Some(18.0),
        vram_used: Some((3.1 * g) as u64),
        vram_total: Some((12.0 * g) as u64),
        disk_label: Some("C:".into()),
        disk_used: Some((412.0 * g) as u64),
        disk_total: Some((1000.0 * g) as u64),
        battery_pct: Some(76.0),
        battery_secs_left: Some(3 * 3600 + 12 * 60),
        battery_charging: Some(false),
        gpu_temp_c: Some(52.0),
    }
}

/// The live readings (sample ones in the gallery); None until the first reading.
fn read(cx: &Cx) -> Option<St> {
    let s = if cx.preview { sample() } else { cx.data.stats.clone()? };
    let pc = |v: f32| (v / 100.0).clamp(0.0, 1.0);
    let mut st = St {
        cpu: Some(pc(s.cpu_pct)).filter(|v| v.is_finite()),
        ram: ratio(Some(s.ram_used), Some(s.ram_total)),
        ram_used: Some(s.ram_used),
        ram_total: Some(s.ram_total),
        gpu: s.gpu_pct.map(pc),
        gpu_name: s.gpu_name.clone(),
        vram: ratio(s.vram_used, s.vram_total),
        vram_used: s.vram_used,
        vram_total: s.vram_total,
        temp: s.gpu_temp_c,
        disk: ratio(s.disk_used, s.disk_total),
        disk_used: s.disk_used,
        disk_total: s.disk_total,
        disk_label: s.disk_label.clone(),
        battery: s.battery_pct.map(pc),
        battery_secs: s.battery_secs_left,
        charging: s.battery_charging,
    };
    if st.battery.is_none() && !cx.preview {
        if let Some(b) = cx.data.battery.0 {
            st.battery = Some(pc(b));
            st.battery_secs = cx.data.battery.1;
            st.charging = cx.data.battery.2;
        }
    }
    Some(st)
}

fn cpu_words(v: Option<f32>) -> &'static str {
    match v {
        None => "Waiting for data",
        Some(v) if v < 0.25 => "Mostly idle",
        Some(v) if v < 0.6 => "Working steadily",
        Some(v) if v < 0.85 => "Busy",
        _ => "Under heavy load",
    }
}

fn battery_words(st: &St) -> String {
    let Some(b) = st.battery else { return String::new() };
    if st.charging == Some(true) {
        return if b >= 0.995 { "Fully charged".into() } else { "Charging".into() };
    }
    match st.battery_secs {
        Some(s) if s > 0 => format!("{} left", dur(s as i64)),
        _ => "On battery".into(),
    }
}

/// A gentle made-up series for gallery previews.
fn sample_series(base: f32, seed: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let i = i as f32;
            (base + 0.12 * (i / 3.0 + seed).sin() + 0.06 * (i * 1.7 + seed * 2.0).sin()).clamp(0.0, 1.0)
        })
        .collect()
}

/// Recent values, sampled at most once a second while the widget is drawn.
#[derive(Default)]
struct Series {
    vals: Vec<f32>,
    at: Option<Instant>,
}

impl Series {
    fn feed(&mut self, cx: &Cx, v: Option<f32>, seed: f32, n: usize) -> Vec<f32> {
        if cx.preview {
            return sample_series(v.unwrap_or(0.3), seed, n);
        }
        if let Some(v) = v.filter(|v| v.is_finite()) {
            if self.at.is_none_or(|t| t.elapsed() >= Duration::from_millis(950)) {
                self.vals.push(v);
                self.at = Some(Instant::now());
                let extra = self.vals.len().saturating_sub(n);
                self.vals.drain(..extra);
            }
        }
        self.vals.clone()
    }
}

fn series_stats(v: &[f32]) -> (Option<f32>, Option<f32>, Option<f32>) {
    if v.is_empty() {
        return (None, None, None);
    }
    let min = v.iter().cloned().fold(f32::MAX, f32::min);
    let max = v.iter().cloned().fold(f32::MIN, f32::max);
    (Some(min), Some(v.iter().sum::<f32>() / v.len() as f32), Some(max))
}

/// Runs the newest value handed to it on a background thread (older pending values are
/// dropped), so dragging a slider never blocks drawing. The thread ends with the widget.
struct Sender<T: Send + 'static> {
    slot: Arc<Mutex<Option<T>>>,
}

impl<T: Send + 'static> Sender<T> {
    fn new(apply: fn(T)) -> Self {
        let slot = Arc::new(Mutex::new(None::<T>));
        let weak: Weak<Mutex<Option<T>>> = Arc::downgrade(&slot);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(60));
            let Some(s) = weak.upgrade() else { break };
            let v = s.lock().ok().and_then(|mut g| g.take());
            drop(s);
            if let Some(v) = v {
                apply(v);
            }
        });
        Self { slot }
    }
    fn send(&self, v: T) {
        if let Ok(mut g) = self.slot.lock() {
            *g = Some(v);
        }
    }
}

// —— Drawing parts ——

fn draw_icon(cx: &mut Cx, icon: &'static str, ccx: f32, ccy: f32, size: f32, col: Col) {
    if icon.is_ascii() {
        cx.icon(icon, ccx - size / 2.0, ccy - size / 2.0, size, col);
    } else {
        cx.emoji(icon, ccx, ccy, size);
    }
}

/// The small title row: icon, title, something on the right. Returns where content starts.
fn head_ex(cx: &mut Cx, icon: &'static str, title: &str, right: Option<(&str, Col, u32)>, reserve: f32) -> f32 {
    let fs = if cx.w < 140.0 { 10.5 } else { 11.5 };
    let mut rw = reserve;
    if let Some((t, col, wt)) = right {
        let tw = cx.text_w(t, fs, wt).min(cx.w * 0.55);
        cx.text(t, r(cx.w * 0.45, 0.0, cx.w * 0.55, HEAD), fs, wt, Al::Right, col);
        rw = rw.max(tw + 8.0);
    }
    draw_icon(cx, icon, 6.0, HEAD / 2.0, fs, alpha(WHITE, 0.8));
    cx.text(title, r(15.0, 0.0, (cx.w - 15.0 - rw).max(0.0), HEAD), fs, 600, Al::Left, alpha(WHITE, 0.7));
    HEAD + 5.0
}

fn head(cx: &mut Cx, icon: &'static str, title: &str, right: Option<(&str, Col, u32)>) -> f32 {
    head_ex(cx, icon, title, right, 0.0)
}

/// An icon then a label on one line.
fn icon_label(cx: &mut Cx, icon: &'static str, label: &str, area: D2D_RECT_F, size: f32, weight: u32, col: Col) {
    let h = area.bottom - area.top;
    draw_icon(cx, icon, area.left + size * 0.6, area.top + h / 2.0, size, col);
    let x = area.left + size * 1.45;
    cx.text(label, r(x, area.top, (area.right - x).max(0.0), h), size, weight, Al::Left, col);
}

/// A ring that fills an `s`×`s` square at (x, y), with text inside (sizes in a 100-unit box).
#[allow(clippy::too_many_arguments)]
fn dial(cx: &mut Cx, x: f32, y: f32, s: f32, v: Option<f32>, col: Col, text: &str, label: Option<&str>, thick: f32, vsize: f32) {
    if s < 8.0 {
        return;
    }
    let k = s / 100.0;
    let rad = (50.0 - thick / 2.0 - 1.0) * k;
    let (ccx, ccy) = (x + s / 2.0, y + s / 2.0);
    match v {
        Some(v) => cx.ring(ccx, ccy, rad, thick * k, v, col, TRACK),
        None => cx.ring_line(ccx, ccy, rad, TRACK, thick * k),
    }
    let inner = ((rad - thick * k / 2.0) * 2.0 * 0.9).max(4.0);
    let base = if label.is_some() { 52.0 } else { 57.0 };
    let fs = cx.fit(text, inner, vsize * k, 650);
    let cy_t = y + (base - vsize * 0.36) * k;
    cx.text(text, r(ccx - inner / 2.0, cy_t - fs * 0.75, inner, fs * 1.5), fs, 650, Al::Center, WHITE);
    if let Some(l) = label {
        let lw = inner * 0.85;
        let ls = cx.fit(l, lw, (10.5 * k).max(7.0), 600);
        let ly = y + (69.0 - 10.5 * 0.36) * k;
        cx.text(l, r(ccx - lw / 2.0, ly - ls * 0.75, lw, ls * 1.5), ls, 600, Al::Center, (255, 255, 255, 0.6));
    }
}

/// An emoji inside a ring (volume dial).
fn dial_glyph(cx: &mut Cx, x: f32, y: f32, s: f32, v: f32, col: Col, glyph: &str, label: Option<&str>, thick: f32) {
    let k = s / 100.0;
    let rad = (50.0 - thick / 2.0 - 1.0) * k;
    let (ccx, ccy) = (x + s / 2.0, y + s / 2.0);
    cx.ring(ccx, ccy, rad, thick * k, v, col, TRACK);
    let gy = if label.is_some() { y + 43.0 * k } else { ccy };
    cx.emoji(glyph, ccx, gy, 24.0 * k);
    if let Some(l) = label {
        let lw = (rad - thick * k) * 1.6;
        let ls = cx.fit(l, lw, (11.0 * k).max(7.0), 600);
        cx.text(l, r(ccx - lw / 2.0, y + 66.0 * k - ls * 0.75, lw, ls * 1.5), ls, 600, Al::Center, (255, 255, 255, 0.7));
    }
}

/// An area chart of one or more 0–1 series filling `a`.
fn area(cx: &mut Cx, a: D2D_RECT_F, series: &[(&[f32], Col)], grid: bool) {
    let (w, h) = (a.right - a.left, a.bottom - a.top);
    if w < 4.0 || h < 4.0 {
        return;
    }
    if grid {
        for g in [0.25, 0.5, 0.75] {
            let y = a.top + h * g;
            cx.line(a.left, y, a.right, y, (255, 255, 255, 0.08), 1.0);
        }
    }
    let fa = if series.len() > 1 { 0.12 } else { 0.22 };
    for (vals, col) in series {
        let n = vals.len();
        if n < 2 {
            continue;
        }
        let pts: Vec<(f32, f32)> = vals
            .iter()
            .enumerate()
            .map(|(i, v)| (a.left + w * i as f32 / (n - 1) as f32, a.bottom - v.clamp(0.0, 1.0) * (h - 2.0) - 1.0))
            .collect();
        let mut poly = pts.clone();
        poly.push((a.right, a.bottom));
        poly.push((a.left, a.bottom));
        cx.polygon(&poly, alpha(*col, fa));
        cx.polyline(&pts, *col, 1.8, None);
    }
}

/// Vertical columns of recent values, older ones fainter.
fn columns(cx: &mut Cx, a: D2D_RECT_F, vals: &[f32], col: impl Fn(f32) -> Col) {
    let (w, h) = (a.right - a.left, a.bottom - a.top);
    if w < 4.0 || h < 4.0 {
        return;
    }
    let n = vals.len().max(1) as f32;
    let cw = w / n;
    for (i, v) in vals.iter().enumerate() {
        let bh = (v.clamp(0.0, 1.0) * h * 0.96).max(h * 0.03).max(1.5);
        let op = 0.4 + 0.6 * ((i as f32 + 1.0) / n);
        cx.fill(r(a.left + i as f32 * cw + cw * 0.15, a.bottom - bh, cw * 0.7, bh), (cw * 0.2).min(1.5), alpha(col(*v), op));
    }
}

fn meter(cx: &mut Cx, a: D2D_RECT_F, v: Option<f32>, col: Col) {
    cx.bar(a, v.unwrap_or(0.0), col, TRACK);
}

fn meter_h(cx: &Cx) -> f32 {
    cq_h(cx, 0.05).clamp(6.0, 10.0)
}

/// Three label / value columns.
fn facts_row(cx: &mut Cx, x: f32, y: f32, w: f32, facts: &[(String, String)]) {
    let n = facts.len().max(1) as f32;
    let cw = (w - 6.0 * (n - 1.0)) / n;
    for (i, (label, value)) in facts.iter().enumerate() {
        let fx = x + i as f32 * (cw + 6.0);
        cx.text(label, r(fx, y, cw, 13.0), 10.5, 400, Al::Left, (255, 255, 255, 0.55));
        cx.text(value, r(fx, y + 13.0, cw, 17.0), 13.0, 650, Al::Left, WHITE);
    }
}

/// Coloured squares with labels, wrapping onto a second line. Returns its height.
fn legend(cx: &mut Cx, x: f32, y: f32, w: f32, items: &[(Col, String)], draw: bool) -> f32 {
    let (mut lx, mut ly) = (x, y);
    for (col, label) in items {
        let tw = cx.text_w(label, 11.0, 600);
        let iw = 8.0 + 5.0 + tw;
        if lx > x && lx + iw > x + w {
            lx = x;
            ly += 16.0;
        }
        if draw {
            cx.fill(r(lx, ly + 4.0, 8.0, 8.0), 3.0, *col);
            cx.text(label, r(lx + 13.0, ly, (x + w - lx - 13.0).max(0.0), 16.0), 11.0, 600, Al::Left, (255, 255, 255, 0.8));
        }
        lx += iw + 10.0;
    }
    ly - y + 16.0
}

/// An icon and a short message in the middle of what is left.
fn empty(cx: &mut Cx, top: f32, icon: &'static str, text: &str) {
    let es = cq_h(cx, 0.18).clamp(18.0, 30.0);
    let total = es * 1.2 + 6.0 + 16.0;
    let y = top + ((cx.h - top - total) / 2.0).max(0.0);
    cx.emoji(icon, cx.w / 2.0, y + es * 0.6, es);
    let fs = cx.fit(text, cx.w - 4.0, 12.0, 400).max(9.5);
    cx.text(text, r(0.0, y + es * 1.2 + 6.0, cx.w, 16.0), fs, 400, Al::Center, (255, 255, 255, 0.6));
}

fn waiting(cx: &mut Cx, icon: &'static str, title: &str) {
    let top = head(cx, icon, title, None);
    empty(cx, top, "⏳", "Reading your PC…");
}

/// A pill button in the web look (`lw-btn sy-btn`); `on` = the bright selected state.
fn pill(cx: &mut Cx, id: u32, a: D2D_RECT_F, label: &str, on: bool) {
    let hover = cx.hit(id, a);
    let pressed = cx.is_pressed(id);
    let h = a.bottom - a.top;
    let bg: Col = if on {
        (255, 255, 255, 0.9)
    } else if pressed {
        (255, 255, 255, 0.12)
    } else if hover {
        (255, 255, 255, 0.26)
    } else {
        (255, 255, 255, 0.16)
    };
    cx.fill(a, h / 2.0, bg);
    let fg: Col = if on { (17, 17, 17, 1.0) } else { WHITE };
    cx.text(label, a, 11.5, 600, Al::Center, fg);
}

fn pill_w(cx: &mut Cx, label: &str) -> f32 {
    cx.text_w(label, 11.5, 600) + 22.0
}

/// Slider segments: a click on segment i sets (i + ½)/SEGS; drags report x.
const SLIDER: u32 = 100;
const SEGS: u32 = 40;

/// A thick pill slider (0–100) with an emoji at its left end.
fn slider(cx: &mut Cx, a: D2D_RECT_F, v: f32, tint: Col, icon: &str) {
    let (w, h) = (a.right - a.left, a.bottom - a.top);
    cx.fill(a, h / 2.0, (255, 255, 255, 0.16));
    let fw = (w * v.clamp(0.0, 100.0) / 100.0).max(h);
    cx.fill(r(a.left, a.top, fw, h), h / 2.0, alpha(tint, 0.9));
    cx.emoji(icon, a.left + h / 2.0, a.top + h / 2.0, 14.0);
    let sw = w / SEGS as f32;
    for i in 0..SEGS {
        cx.hit(SLIDER + i, r(a.left + i as f32 * sw, a.top, sw, h));
    }
}

/// The value (0–100) a slider event points at, given the slider's (left, width).
fn slider_value(ev: &Ev, at: (f32, f32)) -> Option<f32> {
    match ev {
        Ev::Click(id) if (SLIDER..SLIDER + SEGS).contains(id) => Some((*id - SLIDER) as f32 / (SEGS - 1) as f32 * 100.0),
        Ev::Drag(id, x, _) if (SLIDER..SLIDER + SEGS).contains(id) && at.1 > 0.0 => Some(((x - at.0) / at.1 * 100.0).clamp(0.0, 100.0)),
        _ => None,
    }
}

/// The big light number with a small "%" after it.
fn big_number(cx: &mut Cx, x: f32, y: f32, w: f32, num: &str, unit: &str, size: f32) -> f32 {
    let uw = if unit.is_empty() { 0.0 } else { cx.text_w(unit, size * 0.5, 500) + 2.0 };
    let size = cx.fit(num, (w - uw).max(10.0), size, 300);
    let nw = cx.text_w(num, size, 300);
    cx.text(num, r(x, y, nw + 4.0, size * 1.2), size, 300, Al::Left, WHITE);
    if !unit.is_empty() {
        let us = size * 0.5;
        let base = y + size * 0.6 + size * 0.36;
        cx.text(unit, r(x + nw + 1.0, base - us * 0.36 - us * 0.75, uw + 2.0, us * 1.5), us, 500, Al::Left, (255, 255, 255, 0.7));
    }
    size * 1.2
}

fn number_size(cx: &Cx) -> f32 {
    cq_h(cx, 0.30).min(cq_w(cx, 0.24)).clamp(24.0, 64.0)
}

fn mid_size(cx: &Cx) -> f32 {
    cq_h(cx, 0.22).min(cq_w(cx, 0.15)).clamp(20.0, 40.0)
}

/// Settings strip for the temperature unit (°C / °F) on the head row while editing.
fn unit_toggle(cx: &mut Cx, fahrenheit: bool) -> f32 {
    if !cx.edit || cx.preview {
        return 0.0;
    }
    let (bw, bh) = (24.0, 15.0);
    let x = cx.w - bw * 2.0 - 4.0;
    cx.fill(r(x, 0.0, bw * 2.0 + 4.0, bh + 2.0), 8.0, (0, 0, 0, 0.3));
    for (i, (u, on)) in [("°C", !fahrenheit), ("°F", fahrenheit)].into_iter().enumerate() {
        let a = r(x + 2.0 + i as f32 * bw, 1.0, bw, bh);
        cx.hit(SETTINGS_IDS + i as u32, a);
        if on {
            cx.fill(a, 6.0, (255, 255, 255, 0.85));
        }
        cx.text(u, a, 11.0, 600, Al::Center, if on { (17, 17, 17, 1.0) } else { WHITE });
    }
    bw * 2.0 + 10.0
}

// —— One metric, many looks (CPU, memory, GPU) ——

struct Metric<'a> {
    title: &'a str,
    icon: &'static str,
    value: Option<f32>,
    color: Col,
    detail: String,
    series: &'a [f32],
    facts: Option<Vec<(String, String)>>,
}

fn metric_view(cx: &mut Cx, m: &Metric, look: &str) {
    let (w, h) = (cx.w, cx.h);
    let (mn, avg, mx) = series_stats(m.series);
    let pf = |v: Option<f32>| v.map(|v| format!("{}%", p(Some(v)))).unwrap_or_else(|| "—".into());
    let facts = m.facts.clone().unwrap_or_else(|| vec![("Low".into(), pf(mn)), ("Average".into(), pf(avg)), ("Peak".into(), pf(mx))]);
    let wide = cx.size != "small";
    let tall = matches!(cx.size, "large" | "xlarge");
    // the web look dropped facts on cards under 150 px tall
    let roomy = h >= 120.0;
    let val = format!("{}%", p(m.value));

    match look {
        "graph" => {
            let y0 = head(cx, m.icon, m.title, Some((&val, m.color, 700)));
            let fy = h - 15.0;
            area(cx, r(0.0, y0, w, (fy - 5.0 - y0).max(0.0)), &[(m.series, m.color)], true);
            let mut rw = 0.0;
            if wide {
                if let Some(mx) = mx {
                    let t = format!("Peak {}%", p(Some(mx)));
                    rw = cx.text_w(&t, 11.5, 400) + 8.0;
                    cx.text(&t, r(w - rw, fy, rw, 15.0), 11.5, 400, Al::Right, DIM);
                }
            }
            cx.text(&m.detail, r(0.0, fy, (w - rw).max(0.0), 15.0), 11.5, 400, Al::Left, DIM);
        }
        "number" | "bar" => {
            let mut y = head(cx, m.icon, m.title, None);
            let big = number_size(cx);
            y += big_number(cx, 0.0, y - big * 0.08, w, &p(m.value), "%", big) - big * 0.08 + 2.0;
            cx.text(&m.detail, r(0.0, y, w, 15.0), if h < 130.0 { 11.0 } else { 12.0 }, 400, Al::Left, DIM);
            y += 19.0;
            let mut b = h;
            if wide && tall && roomy {
                b -= 30.0;
                facts_row(cx, 0.0, b, w, &facts);
                b -= 6.0;
            }
            let mh = meter_h(cx);
            meter(cx, r(0.0, b - mh, w, mh), m.value, m.color);
            b -= mh + 6.0;
            if tall && b - y > 12.0 {
                area(cx, r(0.0, y, w, b - y), &[(m.series, m.color)], true);
            }
        }
        _ => {
            // ring
            if !wide {
                let s = w.min(h);
                dial(cx, (w - s) / 2.0, (h - s) / 2.0, s, m.value, m.color, &val, Some(m.title), 9.0, 21.0);
                return;
            }
            let top = if tall { head(cx, m.icon, m.title, None) } else { 0.0 };
            let avail = h - top;
            let s = avail.min(w * 0.48);
            dial(cx, 0.0, top + (avail - s) / 2.0, s, m.value, m.color, &val, if tall { None } else { Some(m.title) }, 9.0, 21.0);
            let gap = cq_w(cx, 0.05).clamp(10.0, 20.0);
            let ix = s + gap;
            let iw = (w - ix).max(0.0);
            let spark_h = if tall { cq_h(cx, 0.12).clamp(20.0, 48.0) } else { (avail - 40.0).clamp(18.0, 64.0) };
            let mut rows = 20.0 + spark_h;
            if !tall {
                rows += 20.0;
            }
            if tall && roomy {
                rows += 36.0;
            }
            let mut y = top + ((avail - rows) / 2.0).max(0.0);
            if !tall {
                icon_label(cx, m.icon, m.title, r(ix, y, iw, 16.0), 12.0, 650, (255, 255, 255, 0.72));
                y += 20.0;
            }
            cx.text(&m.detail, r(ix, y, iw, 16.0), 12.5, 400, Al::Left, (255, 255, 255, 0.66));
            y += 20.0;
            area(cx, r(ix, y, iw, spark_h.min(h - y)), &[(m.series, m.color)], false);
            y += spark_h + 6.0;
            if tall && roomy && y + 30.0 <= h + 1.0 {
                facts_row(cx, ix, y, iw, &facts);
            }
        }
    }
}

// —— CPU ——

#[derive(Default)]
struct Cpu {
    s: Series,
}

impl Widget for Cpu {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🧠", "Processor") };
        let series = self.s.feed(cx, st.cpu, 1.0, 40);
        let m = Metric {
            title: "CPU",
            icon: "🧠",
            value: st.cpu,
            color: load_tint(st.cpu, BLUE),
            detail: cpu_words(st.cpu).into(),
            series: &series,
            facts: None,
        };
        metric_view(cx, &m, pick(cx.style, &["ring", "graph", "number"]));
    }
}

// —— Memory ——

#[derive(Default)]
struct Ram {
    s: Series,
}

impl Widget for Ram {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🧩", "Memory") };
        let series = self.s.feed(cx, st.ram, 2.0, 40);
        let m = Metric {
            title: "Memory",
            icon: "🧩",
            value: st.ram,
            color: load_tint(st.ram, PURPLE),
            detail: format!("{} of {}", fmt_bytes(st.ram_used), fmt_bytes(st.ram_total)),
            series: &series,
            facts: Some(vec![
                ("Used".into(), fmt_bytes(st.ram_used)),
                ("Free".into(), fmt_bytes(st.ram_free())),
                ("Total".into(), fmt_bytes(st.ram_total)),
            ]),
        };
        metric_view(cx, &m, pick(cx.style, &["ring", "bar", "graph"]));
    }
}

// —— GPU ——

#[derive(Default)]
struct Gpu {
    s: Series,
    vram: Series,
}

impl Widget for Gpu {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🎮", "Graphics") };
        let series = self.s.feed(cx, st.gpu, 3.0, 40);
        let vseries = self.vram.feed(cx, st.vram, 4.0, 40);
        if st.gpu.is_none() && st.vram.is_none() {
            let top = head(cx, "🎮", "Graphics", None);
            return empty(cx, top, "🎮", "No graphics card readings");
        }
        let small = cx.small();
        let name = short_gpu(st.gpu_name.as_deref());
        let look = pick(cx.style, &["dual", "ring", "graph"]);
        if look != "dual" {
            let temp = st.temp.map(|t| format!("{}°", t.round() as i32)).unwrap_or_else(|| "—".into());
            let m = Metric {
                title: "GPU",
                icon: "🎮",
                value: st.gpu,
                color: load_tint(st.gpu, GREEN),
                detail: if small { format!("VRAM {}%", p(st.vram)) } else { format!("{name} · VRAM {}", fmt_bytes(st.vram_used)) },
                series: &series,
                facts: Some(vec![("VRAM".into(), fmt_bytes(st.vram_used)), ("Of".into(), fmt_bytes(st.vram_total)), ("Temp".into(), temp)]),
            };
            return metric_view(cx, &m, look);
        }
        // Load + VRAM (+ temperature) meters
        let (w, h) = (cx.w, cx.h);
        let tall = matches!(cx.size, "large" | "xlarge");
        let y0 = head(cx, "🎮", if small { "GPU" } else { &name }, None);
        let gpu_col = load_tint(st.gpu, GREEN);
        let mut rows: Vec<(&str, String, Col, Option<f32>)> = vec![
            ("Load", format!("{}%", p(st.gpu)), gpu_col, st.gpu),
            (
                "VRAM",
                if small { format!("{}%", p(st.vram)) } else { format!("{} / {}", fmt_bytes(st.vram_used), fmt_bytes(st.vram_total)) },
                PINK,
                st.vram,
            ),
        ];
        if let Some(t) = st.temp.filter(|_| !small) {
            rows.push(("Temperature", format!("{}°C", t.round() as i32), temp_tint(Some(t)), Some(((t - 20.0) / 80.0).clamp(0.0, 1.0))));
        }
        let vs = cq_h(cx, 0.09).clamp(12.0, 18.0);
        let lh = vs.max(15.0);
        let mh = meter_h(cx);
        let row_h = lh + 3.0 + mh;
        let n = rows.len() as f32;
        let (mut y, gap) = if tall {
            (y0, cq_h(cx, 0.04).clamp(4.0, 12.0))
        } else {
            let g = ((h - y0 - n * row_h) / (n + 1.0)).max(0.0);
            (y0 + g, g)
        };
        for (label, value, col, v) in rows {
            let vw = cx.text_w(&value, vs, 650).min(w * 0.7) + 2.0;
            cx.text(label, r(0.0, y, (w - vw - 6.0).max(0.0), lh), 12.0, 400, Al::Left, (255, 255, 255, 0.7));
            cx.text(&value, r(w - vw, y, vw, lh), vs, 650, Al::Right, col);
            meter(cx, r(0.0, y + lh + 3.0, w, mh), v, col);
            y += row_h + gap;
        }
        if tall && h - y > 16.0 {
            area(cx, r(0.0, y + 2.0, w, h - y - 2.0), &[(&series, GREEN), (&vseries, PINK)], true);
        }
    }
}

// —— GPU temperature ——

#[derive(Default)]
struct Temp {
    s: Series,
}

impl Widget for Temp {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🌡️", "GPU temperature") };
        let frac = st.temp.map(|t| ((t - 20.0) / 80.0).clamp(0.0, 1.0));
        let series = self.s.feed(cx, frac, 5.0, 40);
        let Some(temp) = st.temp else {
            let top = head(cx, "🌡️", "GPU temperature", None);
            return empty(cx, top, "🌡️", "No temperature sensor");
        };
        let fahrenheit = cx.opt("unit") == "F";
        let shown = if fahrenheit { temp * 1.8 + 32.0 } else { temp };
        let text = format!("{}°", shown.round() as i32);
        let frac = frac.unwrap_or(0.0);
        let color = temp_tint(Some(temp));
        let words = if temp < 60.0 {
            "Cool"
        } else if temp < 75.0 {
            "Warm"
        } else if temp < 85.0 {
            "Hot"
        } else {
            "Very hot"
        };
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();

        if pick(cx.style, &["gauge", "thermo"]) == "thermo" {
            let reserve = unit_toggle(cx, fahrenheit);
            let y0 = head_ex(cx, "🌡️", if small { "GPU temp" } else { "GPU temperature" }, None, reserve);
            let bh = h - y0;
            let k = (bh / 100.0).min(w * 0.3 / 30.0);
            let (bx, by) = (0.0, y0 + (bh - 100.0 * k) / 2.0);
            cx.fill(r(bx + 9.0 * k, by + 4.0 * k, 12.0 * k, 74.0 * k), 6.0 * k, TRACK);
            cx.fill(r(bx + 11.5 * k, by + (6.0 + 70.0 * (1.0 - frac)) * k, 7.0 * k, (70.0 * frac + 6.0) * k), 3.5 * k, color);
            cx.circle(bx + 15.0 * k, by + 84.0 * k, 11.0 * k, color);
            let tx = 30.0 * k + cq_w(cx, 0.05).clamp(8.0, 18.0);
            let tw = (w - tx).max(0.0);
            let big = number_size(cx);
            let spark = if small { 0.0 } else { cq_h(cx, 0.2).clamp(18.0, 52.0) };
            let total = big * 1.2 + 4.0 + 16.0 + if spark > 0.0 { 4.0 + spark } else { 0.0 };
            let mut y = y0 + ((bh - total) / 2.0).max(0.0);
            y += big_number(cx, tx, y, tw, &text, "", big) + 4.0;
            cx.text(words, r(tx, y, tw, 16.0), 12.0, 650, Al::Left, color);
            y += 20.0;
            if spark > 0.0 {
                area(cx, r(tx, y, tw, spark.min(h - y)), &[(&series, color)], false);
            }
            return;
        }

        // Gauge: a half dial from 20°C to 100°C.
        let mut y0 = 0.0;
        if !small || cx.edit {
            let reserve = unit_toggle(cx, fahrenheit);
            y0 = head_ex(cx, "🌡️", "GPU temperature", None, reserve);
        }
        let foot = 15.0;
        let (aw, ah) = (w, (h - y0 - foot - 3.0).max(10.0));
        let k = (aw / 100.0).min(ah / 66.0);
        let (ox, oy) = ((w - 100.0 * k) / 2.0, y0 + (ah - 66.0 * k) / 2.0);
        let at = |x: f32, y: f32| (ox + x * k, oy + y * k);
        // gradient arc, drawn in short pieces
        let stops: [(f32, Col); 4] = [(0.0, TEAL), (0.5, YELLOW), (0.8, ORANGE), (1.0, RED)];
        let grad = |t: f32| -> Col {
            for win in stops.windows(2) {
                let ((t0, c0), (t1, c1)) = (win[0], win[1]);
                if t <= t1 {
                    let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
                    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f) as u8;
                    return (mix(c0.0, c1.0), mix(c0.1, c1.1), mix(c0.2, c1.2), 1.0);
                }
            }
            RED
        };
        let segs = 40;
        for i in 0..segs {
            let (a0, a1) = (std::f32::consts::PI * (1.0 - i as f32 / segs as f32), std::f32::consts::PI * (1.0 - (i + 1) as f32 / segs as f32));
            let (x0, y0p) = at(50.0 + 38.0 * a0.cos(), 56.0 - 38.0 * a0.sin());
            let (x1, y1p) = at(50.0 + 38.0 * a1.cos(), 56.0 - 38.0 * a1.sin());
            let col = grad((i as f32 + 0.5) / segs as f32);
            cx.line(x0, y0p, x1, y1p, alpha(col, 0.9), 7.0 * k);
        }
        let a = (-90.0 + 180.0 * frac).to_radians();
        let (cxn, cyn) = at(50.0, 56.0);
        let (nx, ny) = at(50.0 + 30.0 * a.sin(), 56.0 - 30.0 * a.cos());
        cx.line(cxn, cyn, nx, ny, WHITE, 2.2 * k);
        cx.circle(cxn, cyn, 4.0 * k, WHITE);
        let vs = 19.0 * k;
        let (_, vy) = at(0.0, 45.0 - 19.0 * 0.36);
        cx.text(&text, r(ox, vy - vs * 0.75, 100.0 * k, vs * 1.5), vs, 600, Al::Center, WHITE);
        let ts = (6.5 * k).max(7.0);
        let (_, ty) = at(0.0, 65.5 - 6.5 * 0.36);
        for (x, t) in [(12.0, if fahrenheit { "68" } else { "20" }), (88.0, if fahrenheit { "212" } else { "100" })] {
            let (tx, _) = at(x, 0.0);
            cx.text(t, r(tx - 14.0, ty - ts * 0.75, 28.0, ts * 1.5), ts, 600, Al::Center, (255, 255, 255, 0.55));
        }
        // foot: words · card name, centred
        let fy = h - foot;
        let ww = cx.text_w(words, 11.5, 650);
        let name = if !small && st.gpu_name.is_some() { format!(" · {}", short_gpu(st.gpu_name.as_deref())) } else { String::new() };
        let nw = if name.is_empty() { 0.0 } else { cx.text_w(&name, 11.5, 400).min(w - ww - 2.0).max(0.0) };
        let x = ((w - ww - nw) / 2.0).max(0.0);
        cx.text(words, r(x, fy, ww + 2.0, foot), 11.5, 650, Al::Left, color);
        if !name.is_empty() {
            cx.text(&name, r(x + ww, fy, nw + 2.0, foot), 11.5, 400, Al::Left, DIM);
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(SETTINGS_IDS) => act.set_opt("unit", Value::String("C".into())),
            Ev::Click(id) if id == SETTINGS_IDS + 1 => act.set_opt("unit", Value::String("F".into())),
            _ => {}
        }
    }
}

// —— Storage ——

struct Disk;

impl Widget for Disk {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "💽", "Storage") };
        let Some(used) = st.disk else {
            let top = head(cx, "💽", "Storage", None);
            return empty(cx, top, "💽", "No disk readings");
        };
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let free = st.disk_free();
        let color = if used > 0.9 {
            RED
        } else if used > 0.75 {
            ORANGE
        } else {
            BLUE
        };
        let name = st.disk_label.as_ref().map(|l| format!("Disk {l}")).unwrap_or_else(|| "Disk".into());
        if pick(cx.style, &["bar", "ring"]) == "ring" {
            if small {
                let foot = 15.0;
                let s = w.min(h - foot - 2.0);
                dial(cx, (w - s) / 2.0, 0.0, s, Some(used), color, &fmt_bytes(free), Some("free"), 9.0, 21.0);
                cx.text(&name, r(0.0, h - foot, w, foot), 11.5, 400, Al::Center, DIM);
                return;
            }
            let s = h.min(w * 0.48);
            dial(cx, 0.0, (h - s) / 2.0, s, Some(used), color, &format!("{}%", p(Some(used))), Some("used"), 9.0, 21.0);
            let ix = s + cq_w(cx, 0.05).clamp(10.0, 20.0);
            let iw = (w - ix).max(0.0);
            let ms = mid_size(cx);
            let total = 16.0 + 4.0 + ms * 1.2 + 4.0 + 16.0;
            let mut y = ((h - total) / 2.0).max(0.0);
            icon_label(cx, "💽", &name, r(ix, y, iw, 16.0), 12.0, 650, (255, 255, 255, 0.72));
            y += 20.0;
            let fs = cx.fit(&fmt_bytes(free), iw, ms, 400);
            cx.text(&fmt_bytes(free), r(ix, y, iw, ms * 1.2), fs, 400, Al::Left, WHITE);
            y += ms * 1.2 + 4.0;
            cx.text(&format!("free of {}", fmt_bytes(st.disk_total)), r(ix, y, iw, 16.0), 12.5, 400, Al::Left, (255, 255, 255, 0.66));
            return;
        }
        let right = format!("{}% used", p(Some(used)));
        let mut y = head(cx, "💽", &name, if small { None } else { Some((&right, (255, 255, 255, 0.75), 600)) });
        let ms = mid_size(cx);
        let fs = cx.fit(&fmt_bytes(free), w, ms, 400);
        cx.text(&fmt_bytes(free), r(0.0, y, w, ms * 1.2), fs, 400, Al::Left, WHITE);
        y += ms * 1.2 + 2.0;
        cx.text(&format!("free of {}", fmt_bytes(st.disk_total)), r(0.0, y, w, 15.0), 12.0, 400, Al::Left, DIM);
        let mut b = h;
        let items = [(color, format!("Used {}", fmt_bytes(st.disk_used))), ((255, 255, 255, 0.25), format!("Free {}", fmt_bytes(free)))];
        if !small && h >= 120.0 {
            let lh = legend(cx, 0.0, 0.0, w, &items, false);
            b -= lh;
            legend(cx, 0.0, b, w, &items, true);
            b -= 5.0;
        }
        let sh = cq_h(cx, 0.09).clamp(8.0, 16.0);
        let bar = r(0.0, b - sh, w, sh);
        cx.fill(bar, 5.0, (255, 255, 255, 0.18));
        if used > 0.0 {
            cx.fill(r(0.0, b - sh, (w * used).max(sh), sh), 5.0, color);
        }
    }
}

// —— Battery ——

/// The battery outline (64×30 units) `hgt` tall at (x, y); returns its width.
fn batt_glyph(cx: &mut Cx, x: f32, y: f32, hgt: f32, v: f32, charging: bool, col: Col) -> f32 {
    let k = hgt / 30.0;
    cx.outline(r(x + 1.5 * k, y + 1.5 * k, 55.0 * k, 27.0 * k), 7.0 * k, (255, 255, 255, 0.55), 2.4 * k);
    cx.fill(r(x + 59.0 * k, y + 10.0 * k, 4.0 * k, 10.0 * k), 2.0 * k, (255, 255, 255, 0.55));
    cx.fill(r(x + 5.0 * k, y + 5.0 * k, (48.0 * v.clamp(0.0, 1.0)).max(3.0) * k, 20.0 * k), 4.0 * k, col);
    if charging {
        let pts: Vec<(f32, f32)> = [(31.0, 4.0), (22.0, 17.0), (29.0, 17.0), (26.0, 26.0), (36.0, 12.0), (29.0, 12.0)]
            .iter()
            .map(|(px, py)| (x + px * k, y + py * k))
            .collect();
        cx.polygon(&pts, WHITE);
    }
    64.0 * k
}

struct Battery;

impl Widget for Battery {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🔋", "Battery") };
        let Some(b) = st.battery else {
            let top = head(cx, "🔌", "Power", None);
            return empty(cx, top, "🔌", "Plugged in · no battery");
        };
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let charging = st.charging == Some(true);
        let color = if charging || b >= 0.4 {
            GREEN
        } else if b < 0.2 {
            RED
        } else {
            YELLOW
        };
        let words = battery_words(&st);
        let pv = format!("{}%", p(Some(b)));
        match pick(cx.style, &["ios", "ring", "bar"]) {
            "ring" => {
                if small {
                    let s = w.min(h);
                    dial(cx, (w - s) / 2.0, (h - s) / 2.0, s, Some(b), color, &pv, Some(if charging { "⚡ charging" } else { "battery" }), 9.0, 21.0);
                    return;
                }
                let s = h.min(w * 0.48);
                dial(cx, 0.0, (h - s) / 2.0, s, Some(b), color, &pv, Some(if charging { "⚡" } else { "🔋" }), 9.0, 21.0);
                let ix = s + cq_w(cx, 0.05).clamp(10.0, 20.0);
                let iw = (w - ix).max(0.0);
                let ms = mid_size(cx);
                let total = 20.0 + ms * 1.2 + 4.0 + 16.0;
                let mut y = ((h - total) / 2.0).max(0.0);
                icon_label(cx, "🔋", "Battery", r(ix, y, iw, 16.0), 12.0, 650, (255, 255, 255, 0.72));
                y += 20.0;
                cx.text(&pv, r(ix, y, iw, ms * 1.2), ms, 400, Al::Left, WHITE);
                y += ms * 1.2 + 4.0;
                cx.text(&words, r(ix, y, iw, 16.0), 12.5, 400, Al::Left, (255, 255, 255, 0.66));
            }
            "bar" => {
                let right = if !small && charging { Some(("⚡ Charging", (255, 255, 255, 0.75), 600)) } else { None };
                let y0 = head(cx, "🔋", "Battery", right);
                let gh = cq_h(cx, 0.26).clamp(22.0, 54.0).min(w * 0.55 * 30.0 / 64.0);
                let big = number_size(cx);
                let row_h = gh.max(big * 1.2);
                let avail = h - y0 - 18.0;
                let my = y0 + ((avail - row_h) / 2.0).max(0.0);
                let gw = batt_glyph(cx, 0.0, my + (row_h - gh) / 2.0, gh, b, charging, color);
                let nx = gw + cq_w(cx, 0.04).clamp(8.0, 16.0);
                big_number(cx, nx, my + (row_h - big * 1.2) / 2.0, (w - nx).max(0.0), &p(Some(b)), "%", big);
                cx.text(&words, r(0.0, h - 16.0, w, 16.0), 12.0, 400, Al::Left, DIM);
            }
            _ => {
                // "Batteries": a ring around the device, the percent under it.
                let ps = cq_h(cx, 0.12).clamp(14.0, 20.0);
                let s = (h - ps - 8.0).min(w);
                let cell_w = s.max(cx.text_w(&pv, ps, 650));
                let cell_x = if small { (w - cell_w) / 2.0 } else { 0.0 };
                let (rx, ry) = (cell_x + (cell_w - s) / 2.0, 0.0);
                let k = s / 100.0;
                let (ccx, ccy) = (rx + s / 2.0, ry + s / 2.0);
                cx.circle(ccx, ccy, 43.0 * k, (255, 255, 255, 0.08));
                cx.ring(ccx, ccy, 43.0 * k, 8.0 * k, b, color, TRACK);
                cx.emoji("💻", ccx, ry + 52.0 * k, 30.0 * k);
                if charging {
                    cx.emoji("⚡", rx + 80.0 * k, ry + 18.0 * k, 16.0 * k);
                }
                cx.text(&pv, r(cell_x, s + 6.0, cell_w, ps * 1.3), ps, 650, Al::Center, WHITE);
                if !small {
                    let sx = cell_x + cell_w + cq_w(cx, 0.06).clamp(10.0, 22.0);
                    let sw = (w - sx).max(0.0);
                    let gh = cq_h(cx, 0.2).clamp(18.0, 40.0);
                    let total = 16.0 + 6.0 + 16.0 + 6.0 + gh;
                    let mut y = ((h - total) / 2.0).max(0.0);
                    cx.text("This PC", r(sx, y, sw, 16.0), 12.0, 650, Al::Left, (255, 255, 255, 0.72));
                    y += 22.0;
                    cx.text(&words, r(sx, y, sw, 16.0), 12.5, 400, Al::Left, (255, 255, 255, 0.66));
                    y += 22.0;
                    batt_glyph(cx, sx, y, gh.min(sw * 30.0 / 64.0), b, charging, color);
                }
            }
        }
    }
}

// —— Overview ——

struct Overview;

impl Widget for Overview {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🖥️", "System") };
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let look = pick(cx.style, &["rings", "list"]);
        let bat_col = if st.charging == Some(true) {
            GREEN
        } else if st.battery.is_some_and(|b| b < 0.2) {
            RED
        } else {
            YELLOW
        };
        let gpu_detail = st.temp.map(|t| format!("{}°C", t.round() as i32)).unwrap_or_else(|| short_gpu(st.gpu_name.as_deref()));
        let items: Vec<(&str, &'static str, f32, Col, String)> = [
            ("CPU", "🧠", st.cpu, load_tint(st.cpu, BLUE), cpu_words(st.cpu).to_string()),
            ("Memory", "🧩", st.ram, load_tint(st.ram, PURPLE), format!("{} / {}", fmt_bytes(st.ram_used), fmt_bytes(st.ram_total))),
            ("GPU", "🎮", st.gpu, load_tint(st.gpu, GREEN), gpu_detail),
            ("Disk", "💽", st.disk, if st.disk.is_some_and(|d| d > 0.9) { RED } else { TEAL }, format!("{} free", fmt_bytes(st.disk_free()))),
            ("Battery", "🔋", st.battery, bat_col, battery_words(&st)),
        ]
        .into_iter()
        .filter_map(|(l, i, v, c, d)| v.map(|v| (l, i, v, c, d)))
        .collect();
        let count = if small || (look == "rings" && cx.size == "medium") { 4 } else { 5 };
        let shown: Vec<_> = items.into_iter().take(count).collect();
        if shown.is_empty() {
            return waiting(cx, "🖥️", "System");
        }
        let tall = matches!(cx.size, "large" | "xlarge");
        if look == "list" {
            let y0 = head(cx, "🖥️", "System", if cx.preview { Some(("Sample", (255, 255, 255, 0.75), 600)) } else { None });
            let n = shown.len() as f32;
            let row_h = ((h - y0) / n).min(if tall { 34.0 } else { 26.0 });
            let label_w = w * if tall { 0.30 } else { 0.34 };
            let val_w = 38.0;
            let mut y = y0 + ((h - y0 - row_h * n) / 2.0).max(0.0);
            for (label, icon, v, col, detail) in &shown {
                let line_h = if tall { 16.0 } else { row_h };
                let la = r(0.0, y, label_w, line_h);
                if small {
                    cx.text(label, la, 12.0, 400, Al::Left, (255, 255, 255, 0.78));
                } else {
                    icon_label(cx, icon, label, la, 12.0, 400, (255, 255, 255, 0.78));
                }
                let mx = label_w + 8.0;
                let mw = (w - mx - val_w - 8.0).max(0.0);
                meter(cx, r(mx, y + line_h / 2.0 - 3.0, mw, 6.0), Some(*v), *col);
                cx.text(&format!("{}%", p(Some(*v))), r(w - val_w, y, val_w, line_h), 12.0, 650, Al::Right, WHITE);
                if tall && row_h >= 28.0 {
                    cx.text(detail, r(0.0, y + 16.0, w, 13.0), 11.0, 400, Al::Left, (255, 255, 255, 0.5));
                }
                y += row_h;
            }
            return;
        }
        let top = if small { 0.0 } else { head(cx, "🖥️", "System", None) };
        let n = shown.len();
        let cols = if small || (cx.size == "large" && n == 4) {
            2
        } else if cx.size == "large" && (n == 5 || n == 3) {
            3
        } else {
            n
        };
        let rows = n.div_ceil(cols);
        let gap = cq_w(cx, 0.03).clamp(6.0, 14.0);
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = (h - top - gap * (rows as f32 - 1.0)) / rows as f32;
        let s = cw.min(ch - 15.0).max(0.0);
        for (i, (label, _, v, col, _)) in shown.iter().enumerate() {
            let (row, colm) = (i / cols, i % cols);
            let in_row = if row == rows - 1 { n - row * cols } else { cols };
            let row_x = (w - (in_row as f32 * cw + (in_row as f32 - 1.0) * gap)) / 2.0;
            let x = row_x + colm as f32 * (cw + gap);
            let y = top + row as f32 * (ch + gap);
            let dy = y + ((ch - s - 15.0) / 2.0).max(0.0);
            dial(cx, x + (cw - s) / 2.0, dy, s, Some(*v), *col, &p(Some(*v)), None, 11.0, 26.0);
            cx.text(label, r(x, dy + s + 1.0, cw, 14.0), 11.0, 600, Al::Center, (255, 255, 255, 0.7));
        }
    }
}

// —— Activity history ——

#[derive(Default)]
struct History {
    cpu: Series,
    ram: Series,
    gpu: Series,
}

impl Widget for History {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "📈", "Activity") };
        let cpu = self.cpu.feed(cx, st.cpu, 1.0, 60);
        let ram = self.ram.feed(cx, st.ram, 2.0, 60);
        let gpu = self.gpu.feed(cx, st.gpu, 3.0, 60);
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let tall = matches!(cx.size, "large" | "xlarge");
        if pick(cx.style, &["lines", "columns"]) == "columns" {
            let take = if small { 16 } else { 36 };
            let tail = |v: &[f32]| v[v.len().saturating_sub(take)..].to_vec();
            let right = format!("{}%", p(st.cpu));
            let y0 = head(cx, "📊", "CPU activity", Some((&right, load_tint(st.cpu, BLUE), 700)));
            let fy = h - 15.0;
            if tall {
                let half = (fy - 5.0 - y0 - HEAD - 5.0 - 6.0) / 2.0;
                columns(cx, r(0.0, y0, w, half), &tail(&cpu), |v| load_tint(Some(v), BLUE));
                let my = y0 + half + 6.0;
                let rr = format!("{}%", p(st.ram));
                head_at(cx, my, "🧩", "Memory", Some((&rr, PURPLE, 700)));
                columns(cx, r(0.0, my + HEAD + 5.0, w, half), &tail(&ram), |_| PURPLE);
            } else {
                columns(cx, r(0.0, y0, w, (fy - 5.0 - y0).max(0.0)), &tail(&cpu), |v| load_tint(Some(v), BLUE));
            }
            cx.text(&format!("Last {take} seconds"), r(0.0, fy, w, 15.0), 11.5, 400, Al::Left, DIM);
            return;
        }
        let y0 = head(cx, "📈", "Activity", if small { None } else { Some(("Last minute", (255, 255, 255, 0.75), 600)) });
        let mut series: Vec<(&[f32], Col)> = vec![(&cpu, BLUE), (&ram, PURPLE)];
        if !small && st.gpu.is_some() {
            series.push((&gpu, GREEN));
        }
        let mut b = h;
        if h >= 120.0 {
            let mut items = vec![(BLUE, format!("CPU {}%", p(st.cpu))), (PURPLE, format!("RAM {}%", p(st.ram)))];
            if st.gpu.is_some() && !small {
                items.push((GREEN, format!("GPU {}%", p(st.gpu))));
            }
            let lh = legend(cx, 0.0, 0.0, w, &items, false).min(32.0);
            b -= lh;
            legend(cx, 0.0, b, w, &items, true);
            b -= 5.0;
        }
        area(cx, r(0.0, y0, w, (b - y0).max(0.0)), &series, true);
    }
}

/// A head row drawn lower down (the second chart of the tall columns look).
fn head_at(cx: &mut Cx, y: f32, icon: &'static str, title: &str, right: Option<(&str, Col, u32)>) {
    let fs = if cx.w < 140.0 { 10.5 } else { 11.5 };
    let mut rw = 0.0;
    if let Some((t, col, wt)) = right {
        rw = cx.text_w(t, fs, wt).min(cx.w * 0.55) + 8.0;
        cx.text(t, r(cx.w * 0.45, y, cx.w * 0.55, HEAD), fs, wt, Al::Right, col);
    }
    draw_icon(cx, icon, 6.0, y + HEAD / 2.0, fs, alpha(WHITE, 0.8));
    cx.text(title, r(15.0, y, (cx.w - 15.0 - rw).max(0.0), HEAD), fs, 600, Al::Left, alpha(WHITE, 0.7));
}

// —— Wi-Fi ——

fn wifi_svg(lit: u8, connected: bool) -> String {
    let c = |on: bool| if on { "stroke=\"#ffffff\"" } else { "stroke=\"#ffffff\" stroke-opacity=\"0.22\"" };
    let dot = if connected { "fill=\"#ffffff\"" } else { "fill=\"#ffffff\" fill-opacity=\"0.22\"" };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 40" width="48" height="40"><path d="M4 14 A30 30 0 0 1 44 14" fill="none" {} stroke-width="5" stroke-linecap="round"/><path d="M11 22 A19 19 0 0 1 37 22" fill="none" {} stroke-width="5" stroke-linecap="round"/><path d="M18 30 A8.5 8.5 0 0 1 30 30" fill="none" {} stroke-width="5" stroke-linecap="round"/><circle cx="24" cy="36" r="3" {}/></svg>"#,
        c(lit >= 3),
        c(lit >= 2),
        c(lit >= 1),
        dot
    )
}

struct Network;

impl Widget for Network {
    fn paint(&mut self, cx: &mut Cx) {
        let net = if cx.preview {
            Some((true, true, Some("Home Wi-Fi".to_string()), Some(82u32)))
        } else {
            cx.data.net.as_ref().map(|n| (n.connected, n.wifi, n.ssid.clone(), if n.wifi { Some(n.bars as u32 * 20) } else { None }))
        };
        let Some((connected, wifi, ssid, signal)) = net else { return waiting(cx, "📶", "Network") };
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let name = if !connected {
            "Offline".to_string()
        } else if wifi {
            ssid.filter(|s| !s.is_empty()).unwrap_or_else(|| "Wi-Fi".into())
        } else {
            "Ethernet".into()
        };
        let words = if !connected {
            "Not connected"
        } else if !wifi {
            "Wired connection"
        } else {
            match signal {
                None => "Connected",
                Some(s) if s > 66 => "Strong signal",
                Some(s) if s > 33 => "Good signal",
                _ => "Weak signal",
            }
        };
        let ns = cq_h(cx, 0.13).clamp(14.0, 22.0);
        let name_h = ns * 1.2;
        if pick(cx.style, &["card", "signal"]) == "signal" {
            let right = signal.filter(|_| connected).map(|s| format!("{s}%"));
            let y0 = head(cx, "📶", if wifi { "Wi-Fi" } else { "Network" }, right.as_deref().map(|r| (r, (255, 255, 255, 0.75), 600)));
            let dy = h - 16.0;
            let ny = dy - name_h;
            let bh = (ny - 4.0 - y0).clamp(0.0, 64.0);
            let bw = bh * 1.1;
            let lvl = if !connected { 0 } else if wifi { signal.unwrap_or(0) } else { 100 };
            let lit = ((lvl as f32 / 100.0) * 4.0).ceil() as u32;
            let gap = 5.0;
            let barw = ((bw - gap * 3.0) / 4.0).max(1.0);
            let base = ny - 4.0;
            for b in 1..=4u32 {
                let hh = bh * 0.25 * b as f32;
                let x = (b - 1) as f32 * (barw + gap);
                cx.fill(r(x, base - hh, barw, hh), 3.0, (255, 255, 255, if b <= lit { 1.0 } else { 0.22 }));
            }
            cx.text(&name, r(0.0, ny, w, name_h), ns, 650, Al::Left, WHITE);
            cx.text(words, r(0.0, dy, w, 16.0), 12.0, 400, Al::Left, DIM);
            return;
        }
        // card
        let bs = cq_h(cx, 0.3).clamp(34.0, 54.0).min(h - name_h - 20.0).max(20.0);
        cx.circle(bs / 2.0, bs / 2.0, bs / 2.0, if connected { SYS_BLUE } else { (255, 255, 255, 0.16) });
        if wifi || !connected {
            let lit = if !connected {
                0
            } else {
                match signal {
                    None => 3,
                    Some(s) if s > 66 => 3,
                    Some(s) if s > 33 => 2,
                    _ => 1,
                }
            };
            let gw = bs * 0.64;
            let gh = gw * 40.0 / 48.0;
            cx.svg(&wifi_svg(lit, connected), r((bs - gw) / 2.0, (bs - gh) / 2.0, gw, gh));
        } else {
            cx.emoji("🔌", bs / 2.0, bs / 2.0, bs * 0.45);
        }
        if !small {
            let lw = pill_w(cx, "Settings");
            pill(cx, 1, r(w - lw, (bs - 24.0) / 2.0, lw, 24.0), "Settings", false);
        }
        let dy = h - 16.0;
        let ny = dy - name_h;
        cx.text(&name, r(0.0, ny, w, name_h), ns, 650, Al::Left, WHITE);
        let detail = match signal {
            Some(s) if !small && connected => format!("{words} · {s}%"),
            _ => words.to_string(),
        };
        cx.text(&detail, r(0.0, dy, w, 16.0), 12.0, 400, Al::Left, DIM);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(1) = ev {
            act.open("ms-settings:network-wifi");
        }
    }
    fn interval_ms(&self) -> u32 {
        3000
    }
}

// —— Sound ——

const VOL_MUTE: u32 = 1;
const VOL_DOWN: u32 = 2;
const VOL_UP: u32 = 3;

#[derive(Default)]
struct Volume {
    sender: Option<Sender<f32>>,
    /// What the user just set (shown until the system reports it back).
    local: Option<(f32, Instant)>,
    local_mute: Option<(bool, Instant)>,
    /// Last drawn level (0–100), mute state and the slider's (left, width).
    level: f32,
    muted: bool,
    slider: (f32, f32),
    step: f32,
    inert: bool,
}

impl Volume {
    fn set(&mut self, v: f32) {
        let v = v.clamp(0.0, 100.0).round();
        self.local = Some((v, Instant::now()));
        self.level = v;
        self.sender.get_or_insert_with(|| {
            Sender::new(|v: f32| {
                let _ = crate::system_control::set_master_volume(v / 100.0);
            })
        });
        if let Some(s) = &self.sender {
            s.send(v);
        }
    }
}

impl Widget for Volume {
    fn paint(&mut self, cx: &mut Cx) {
        self.inert = cx.edit || cx.preview;
        if self.local.is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(1500)) {
            self.local = None;
        }
        if self.local_mute.is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(3000)) {
            self.local_mute = None;
        }
        let live = if cx.preview { Some((0.64, false)) } else { cx.data.volume };
        let Some((lv, lm)) = live else { return waiting(cx, "🔊", "Sound") };
        let volume = self.local.map(|l| l.0).unwrap_or(lv * 100.0);
        let muted = self.local_mute.map(|l| l.0).unwrap_or(lm);
        self.level = volume;
        self.muted = muted;
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let icon = if muted || volume < 0.5 {
            "🔇"
        } else if volume < 34.0 {
            "🔈"
        } else if volume < 67.0 {
            "🔉"
        } else {
            "🔊"
        };
        let shown = if muted { "Muted".to_string() } else { format!("{}%", volume.round() as i32) };
        if pick(cx.style, &["slider", "ring"]) == "ring" {
            self.step = 5.0;
            let top = if small { 0.0 } else { head(cx, "🔊", "Sound", Some((&shown, (255, 255, 255, 0.75), 600))) };
            let rs = cq_h(cx, 0.18).clamp(24.0, 34.0);
            let gap = cq_w(cx, 0.05).clamp(6.0, 18.0);
            let ds = (h - top).min(w * 0.6).min(w - 2.0 * rs - 2.0 * gap).max(0.0);
            let total = 2.0 * rs + ds + 2.0 * gap;
            let x0 = (w - total) / 2.0;
            let cy = top + (h - top) / 2.0;
            for (id, x, glyph) in [(VOL_DOWN, x0, "−"), (VOL_UP, x0 + rs + gap + ds + gap, "+")] {
                let a = r(x, cy - rs / 2.0, rs, rs);
                let hover = cx.hit(id, a);
                cx.circle(x + rs / 2.0, cy, rs / 2.0, (255, 255, 255, if hover { 0.26 } else { 0.16 }));
                cx.text(glyph, a, 16.0, 600, Al::Center, WHITE);
            }
            let dx = x0 + rs + gap;
            cx.hit(VOL_MUTE, r(dx, cy - ds / 2.0, ds, ds));
            let col = if muted { (255, 255, 255, 0.4) } else { BLUE };
            dial_glyph(cx, dx, cy - ds / 2.0, ds, if muted { 0.0 } else { volume / 100.0 }, col, icon, if small { Some(&shown) } else { None }, 10.0);
            return;
        }
        self.step = 10.0;
        head(cx, "🔊", "Sound", Some((&shown, (255, 255, 255, 0.75), 600)));
        let bh = if h < 130.0 { 22.0 } else { 24.0 };
        let sh = cq_h(cx, 0.24).clamp(30.0, 44.0);
        let by = h - bh;
        let sy = by - 6.0 - sh;
        self.slider = (0.0, w);
        slider(cx, r(0.0, sy, w, sh), if muted { 0.0 } else { volume }, if muted { (255, 255, 255, 0.4) } else { WHITE }, icon);
        let ml = if muted { "Unmute" } else { "Mute" };
        let mw = pill_w(cx, ml);
        pill(cx, VOL_MUTE, r(0.0, by, mw, bh), ml, muted);
        if !small {
            let dw = pill_w(cx, "−10");
            pill(cx, VOL_DOWN, r(mw + 6.0, by, dw, bh), "−10", false);
            let uw = pill_w(cx, "+10");
            pill(cx, VOL_UP, r(mw + 12.0 + dw, by, uw, bh), "+10", false);
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if self.inert {
            return;
        }
        if let Some(v) = slider_value(&ev, self.slider) {
            return self.set(v);
        }
        match ev {
            Ev::Click(VOL_DOWN) => self.set(self.level - self.step),
            Ev::Click(VOL_UP) => self.set(self.level + self.step),
            Ev::Click(VOL_MUTE) => {
                let m = !self.muted;
                self.local_mute = Some((m, Instant::now()));
                self.muted = m;
                std::thread::spawn(move || {
                    let _ = crate::system_control::set_mute(m);
                });
            }
            Ev::Wheel(_, d) => self.set(self.level + d * 2.0),
            _ => {}
        }
    }
}

// —— Brightness ——

#[derive(Default)]
struct BrShared {
    read: bool,
    level: Option<u8>,
    want: Option<u8>,
}

#[derive(Default)]
struct Brightness {
    sh: Option<Arc<Mutex<BrShared>>>,
    local: Option<(f32, Instant)>,
    level: f32,
    slider: (f32, f32),
    inert: bool,
}

impl Brightness {
    /// Starts the worker that reads the level every 8 s and applies changes.
    fn start(&mut self) -> Arc<Mutex<BrShared>> {
        if let Some(s) = &self.sh {
            return s.clone();
        }
        let sh = Arc::new(Mutex::new(BrShared::default()));
        let weak = Arc::downgrade(&sh);
        std::thread::spawn(move || {
            let mut next_read = Instant::now();
            loop {
                let Some(s) = weak.upgrade() else { break };
                let want = s.lock().ok().and_then(|mut g| g.want.take());
                drop(s);
                if let Some(v) = want {
                    let _ = crate::system_control::set_brightness_only(v);
                    next_read = Instant::now() + Duration::from_millis(1500);
                }
                if Instant::now() >= next_read {
                    let level = crate::system_control::brightness_now();
                    let Some(s) = weak.upgrade() else { break };
                    if let Ok(mut g) = s.lock() {
                        g.read = true;
                        g.level = level;
                    }
                    next_read = Instant::now() + Duration::from_secs(8);
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        });
        self.sh = Some(sh.clone());
        sh
    }
    fn set(&mut self, v: f32) {
        let v = v.clamp(0.0, 100.0).round();
        self.local = Some((v, Instant::now()));
        self.level = v;
        let sh = self.start();
        if let Ok(mut g) = sh.lock() {
            g.want = Some(v as u8);
        };
    }
}

const PRESETS: [u32; 4] = [25, 50, 75, 100];

impl Widget for Brightness {
    fn paint(&mut self, cx: &mut Cx) {
        self.inert = cx.edit || cx.preview;
        if self.local.is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(2000)) {
            self.local = None;
        }
        let snap = if cx.preview {
            Some(Some(72u8))
        } else {
            let sh = self.start();
            let got = match sh.lock() {
                Ok(g) if g.read => Some(g.level),
                _ => None,
            };
            got
        };
        let Some(level) = snap else { return waiting(cx, "☀️", "Display") };
        let Some(level) = self.local.map(|l| l.0).or(level.map(|l| l as f32)) else {
            let top = head(cx, "☀️", "Display", None);
            return empty(cx, top, "🖥️", "This display has no brightness control");
        };
        self.level = level;
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let right = format!("{}%", level.round() as i32);
        head(cx, "☀️", "Brightness", Some((&right, (255, 255, 255, 0.75), 600)));
        let bh = if h < 130.0 { 22.0 } else { 24.0 };
        let sh = cq_h(cx, 0.24).clamp(30.0, 44.0);
        let sy = if small { h - sh } else { h - bh - 6.0 - sh };
        self.slider = (0.0, w);
        slider(cx, r(0.0, sy, w, sh), level, YELLOW, if level < 40.0 { "🔅" } else { "🔆" });
        if !small {
            let mut x = 0.0;
            for (i, pv) in PRESETS.iter().enumerate() {
                let label = format!("{pv}%");
                let bw = pill_w(cx, &label);
                if x + bw > w {
                    break;
                }
                pill(cx, 1 + i as u32, r(x, h - bh, bw, bh), &label, level.round() as u32 == *pv);
                x += bw + 6.0;
            }
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if self.inert {
            return;
        }
        if let Some(v) = slider_value(&ev, self.slider) {
            return self.set(v);
        }
        match ev {
            Ev::Click(id) if (1..=4).contains(&id) => self.set(PRESETS[id as usize - 1] as f32),
            Ev::Wheel(_, d) => self.set(self.level + d * 5.0),
            _ => {}
        }
    }
    fn interval_ms(&self) -> u32 {
        1000
    }
}

// —— PC health ——

struct Check {
    label: &'static str,
    icon: &'static str,
    ok: bool,
    warn: bool,
    note: String,
}

fn health(st: &St) -> (Vec<Check>, i32, String, Col) {
    let mut checks = Vec::new();
    if let Some(c) = st.cpu {
        checks.push(Check { label: "Processor", icon: "🧠", ok: c < 0.8, warn: (0.8..0.95).contains(&c), note: format!("{}% busy", p(Some(c))) });
    }
    if let Some(m) = st.ram {
        checks.push(Check { label: "Memory", icon: "🧩", ok: m < 0.85, warn: (0.85..0.95).contains(&m), note: format!("{}% used", p(Some(m))) });
    }
    if let Some(d) = st.disk {
        checks.push(Check { label: "Storage", icon: "💽", ok: d < 0.9, warn: (0.9..0.97).contains(&d), note: format!("{} free", fmt_bytes(st.disk_free())) });
    }
    if let Some(t) = st.temp {
        checks.push(Check { label: "Temperature", icon: "🌡️", ok: t < 80.0, warn: (80.0..90.0).contains(&t), note: format!("{}°C", t.round() as i32) });
    }
    if let Some(b) = st.battery {
        let ch = st.charging == Some(true);
        checks.push(Check { label: "Battery", icon: "🔋", ok: ch || b >= 0.2, warn: !ch && (0.08..0.2).contains(&b), note: format!("{}%", p(Some(b))) });
    }
    let mut score = 100i32;
    for c in &checks {
        score -= if c.ok {
            0
        } else if c.warn {
            12
        } else {
            25
        };
    }
    if let Some(c) = st.cpu {
        score -= (c * 8.0).round() as i32;
    }
    if let Some(m) = st.ram {
        score -= (m * 6.0).round() as i32;
    }
    let score = score.clamp(0, 100);
    let bad: Vec<&Check> = checks.iter().filter(|c| !c.ok).collect();
    let words = match bad.len() {
        0 => "Running smoothly".to_string(),
        1 => format!("Check {}", bad[0].label.to_lowercase()),
        n => format!("{n} things need a look"),
    };
    let color = if score >= 80 {
        GREEN
    } else if score >= 60 {
        YELLOW
    } else {
        RED
    };
    (checks, score, words, color)
}

struct Health;

impl Widget for Health {
    fn paint(&mut self, cx: &mut Cx) {
        let Some(st) = read(cx) else { return waiting(cx, "🩺", "PC health") };
        let (checks, score, words, color) = health(&st);
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        if pick(cx.style, &["score", "checklist"]) == "checklist" {
            let sc = score.to_string();
            let y0 = head(cx, "🩺", "PC health", Some((&sc, color, 700)));
            let rows: Vec<&Check> = checks.iter().take(if small { 3 } else { 5 }).collect();
            if rows.is_empty() {
                return;
            }
            let n = rows.len() as f32;
            let row_h = ((h - y0) / n).min(26.0);
            let mut y = y0 + ((h - y0 - row_h * n) / 2.0).max(0.0);
            for c in rows {
                let (bg, fg, mark): (Col, Col, &str) = if c.ok {
                    (GREEN, (6, 33, 15, 1.0), "✓")
                } else if c.warn {
                    (YELLOW, (43, 32, 0, 1.0), "!")
                } else {
                    (RED, (43, 5, 5, 1.0), "!")
                };
                let cy = y + row_h / 2.0;
                cx.circle(8.5, cy, 8.5, bg);
                cx.text(mark, r(0.0, cy - 8.5, 17.0, 17.0), 10.0, 800, Al::Center, fg);
                let mut nw = 0.0;
                if !small {
                    nw = cx.text_w(&c.note, 11.5, 400).min(w * 0.45) + 8.0;
                    cx.text(&c.note, r(w - nw, y, nw, row_h), 11.5, 400, Al::Right, (255, 255, 255, 0.6));
                }
                let la = r(25.0, y, (w - 25.0 - nw).max(0.0), row_h);
                if small {
                    cx.text(c.label, la, 12.5, 400, Al::Left, WHITE);
                } else {
                    icon_label(cx, c.icon, c.label, la, 12.5, 400, WHITE);
                }
                y += row_h;
            }
            return;
        }
        let frac = score as f32 / 100.0;
        if small {
            let foot = 15.0;
            let s = w.min(h - foot - 2.0);
            dial(cx, (w - s) / 2.0, 0.0, s, Some(frac), color, &score.to_string(), Some("health"), 9.0, 21.0);
            cx.text(&words, r(0.0, h - foot, w, foot), 11.5, 400, Al::Center, DIM);
            return;
        }
        let s = h.min(w * 0.48);
        dial(cx, 0.0, (h - s) / 2.0, s, Some(frac), color, &score.to_string(), Some("score"), 9.0, 21.0);
        let ix = s + cq_w(cx, 0.05).clamp(10.0, 20.0);
        let iw = (w - ix).max(0.0);
        let ws = cq_h(cx, 0.12).clamp(14.0, 19.0);
        let wh = cx.para_h(&words, ws, 650, iw).min(ws * 2.6);
        let chips = h >= 120.0 && !checks.is_empty();
        let total = 20.0 + wh + if chips { 6.0 + 24.0 } else { 0.0 };
        let mut y = ((h - total) / 2.0).max(0.0);
        icon_label(cx, "🩺", "PC health", r(ix, y, iw, 16.0), 12.0, 650, (255, 255, 255, 0.72));
        y += 20.0;
        cx.para(&words, r(ix, y, iw, wh), ws, 650, color);
        y += wh + 6.0;
        if chips {
            let mut x = ix;
            for c in &checks {
                if x + 24.0 > w {
                    break;
                }
                let (bg, line): (Col, Col) = if c.ok {
                    ((74, 222, 128, 0.22), (74, 222, 128, 0.5))
                } else if c.warn {
                    ((250, 204, 21, 0.22), (250, 204, 21, 0.6))
                } else {
                    ((248, 113, 113, 0.25), (248, 113, 113, 0.65))
                };
                cx.fill(r(x, y, 24.0, 24.0), 8.0, bg);
                cx.outline(r(x + 0.5, y + 0.5, 23.0, 23.0), 7.5, line, 1.0);
                cx.emoji(c.icon, x + 12.0, y + 12.0, 12.0);
                x += 29.0;
            }
        }
    }
}

// —— Power ——

struct PowerItem {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    confirm: bool,
}

const POWER: [PowerItem; 5] = [
    PowerItem { id: "lock", label: "Lock", icon: "🔒", confirm: false },
    PowerItem { id: "sleep", label: "Sleep", icon: "🌙", confirm: false },
    PowerItem { id: "restart", label: "Restart", icon: "🔄", confirm: true },
    PowerItem { id: "shutdown", label: "Shut down", icon: "power", confirm: true },
    PowerItem { id: "signout", label: "Sign out", icon: "🚪", confirm: true },
];

#[derive(Default)]
struct Power {
    armed: Option<(usize, Instant)>,
    inert: bool,
}

impl Power {
    /// Which buttons show: the saved choice of the old power module, else by size.
    fn items(cx: &Cx, look: &str) -> Vec<usize> {
        if let Some(list) = cx.opts.get("powerActions").and_then(|v| v.as_array()) {
            let want: Vec<&str> = list
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| if matches!(s, "logout" | "sign-out") { "signout" } else if s == "shut-down" { "shutdown" } else { s })
                .collect();
            let picked: Vec<usize> = (0..POWER.len()).filter(|i| want.contains(&POWER[*i].id)).collect();
            if !picked.is_empty() {
                return picked;
            }
        }
        let big = matches!(cx.size, "large" | "xlarge");
        (0..POWER.len()).filter(|i| POWER[*i].id != "signout" || big || (look == "pills" && !cx.small())).collect()
    }
}

impl Widget for Power {
    fn paint(&mut self, cx: &mut Cx) {
        self.inert = cx.edit || cx.preview;
        if self.armed.is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(3500)) {
            self.armed = None;
        }
        let armed = self.armed.map(|a| a.0);
        let (w, h) = (cx.w, cx.h);
        let small = cx.small();
        let look = pick(cx.style, &["grid", "pills"]);
        let items = Power::items(cx, look);
        let top = if small {
            0.0
        } else {
            head(cx, "power", "Power", armed.map(|_| ("Click again to confirm", (255, 255, 255, 0.75), 600)))
        };
        let n = items.len();
        if n == 0 {
            return;
        }
        let gap = cq_h(cx, 0.04).clamp(6.0, 10.0);
        // rows of item indexes
        let rows: Vec<Vec<usize>> = if look == "pills" {
            if small {
                items.chunks(2).map(|c| c.to_vec()).collect()
            } else {
                vec![items.clone()]
            }
        } else if n == 5 && matches!(cx.size, "large" | "xlarge") {
            vec![items[..3].to_vec(), items[3..].to_vec()]
        } else {
            let cols = if cx.size == "medium" { 4 } else { 2 };
            items.chunks(cols).map(|c| c.to_vec()).collect()
        };
        let cols_full = rows.iter().map(|r| r.len()).max().unwrap_or(1);
        let nrows = rows.len() as f32;
        let ch = ((h - top - gap * (nrows - 1.0)) / nrows).max(0.0);
        let fixed_grid = look == "grid" && !(n == 5 && matches!(cx.size, "large" | "xlarge"));
        for (ri, row) in rows.iter().enumerate() {
            let k = if fixed_grid { cols_full } else { row.len() } as f32;
            let cw = (w - gap * (k - 1.0)) / k;
            let y = top + ri as f32 * (ch + gap);
            for (ci, &idx) in row.iter().enumerate() {
                let item = &POWER[idx];
                let x = ci as f32 * (cw + gap);
                let id = 1 + idx as u32;
                let is_armed = armed == Some(idx);
                let bg = |hover: bool| -> Col {
                    if is_armed {
                        if item.id == "shutdown" {
                            (255, 69, 58, 0.9)
                        } else {
                            (255, 159, 10, 0.85)
                        }
                    } else if hover {
                        (255, 255, 255, 0.26)
                    } else if look == "pills" {
                        (255, 255, 255, 0.16)
                    } else {
                        (255, 255, 255, 0.14)
                    }
                };
                if look == "pills" {
                    let d = cw.min(ch).min(64.0);
                    let (ccx, ccy) = (x + cw / 2.0, y + ch / 2.0);
                    let hover = cx.hit(id, r(ccx - d / 2.0, ccy - d / 2.0, d, d));
                    let sc = if cx.is_pressed(id) { 0.96 } else { 1.0 };
                    cx.circle(ccx, ccy, d / 2.0 * sc, bg(hover));
                    let is = cq_h(cx, 0.14).clamp(16.0, 26.0).min(d * 0.5);
                    draw_icon(cx, item.icon, ccx, ccy, is, WHITE);
                    continue;
                }
                let a = r(x, y, cw, ch);
                let hover = cx.hit(id, a);
                let a = if cx.is_pressed(id) { r(x + cw * 0.02, y + ch * 0.02, cw * 0.96, ch * 0.96) } else { a };
                cx.fill(a, 14.0f32.min(ch / 2.0), bg(hover));
                let is = cq_h(cx, 0.12).clamp(14.0, 24.0);
                let ls = if h < 130.0 { 10.5 } else { 11.5 };
                let label = if is_armed { "Sure?" } else { item.label };
                let show_label = ch >= is * 1.1 + ls * 1.3 + 8.0;
                let total = is * 1.1 + if show_label { 4.0 + ls * 1.3 } else { 0.0 };
                let ty = y + (ch - total) / 2.0;
                draw_icon(cx, item.icon, x + cw / 2.0, ty + is * 0.55, is, WHITE);
                if show_label {
                    cx.text(label, r(x + 4.0, ty + is * 1.1 + 4.0, (cw - 8.0).max(0.0), ls * 1.3), ls, 600, Al::Center, WHITE);
                }
            }
        }
    }
    fn event(&mut self, ev: Ev, _act: &mut Act) {
        if self.inert {
            return;
        }
        let Ev::Click(id) = ev else { return };
        let Some(idx) = (id as usize).checked_sub(1).filter(|i| *i < POWER.len()) else { return };
        let item = &POWER[idx];
        let armed_here = self.armed.is_some_and(|(i, t)| i == idx && t.elapsed() <= Duration::from_millis(3500));
        if item.confirm && !armed_here {
            self.armed = Some((idx, Instant::now()));
            return;
        }
        self.armed = None;
        let action = item.id.to_string();
        std::thread::spawn(move || {
            let _ = crate::system_control::power_action(action);
        });
    }
    fn interval_ms(&self) -> u32 {
        if self.armed.is_some() {
            500
        } else {
            5000
        }
    }
}

// —— Gallery ——

// —— Bluetooth: connected devices and their batteries ——

#[derive(Default)]
struct Bluetooth;

impl Widget for Bluetooth {
    fn paint(&mut self, cx: &mut Cx) {
        let list = if cx.preview {
            vec![
                crate::bluetooth::BtDevice {
                    name: "AirPods Pro".into(),
                    battery: None,
                    charging: false,
                    kind: "audio",
                    pods: Some(crate::bluetooth::Pods { left: Some(80), right: Some(70), case: Some(50), charging: (false, false, true), model: "AirPods Pro" }),
                    look: crate::device_art::Look::PodsPro,
                    apple: None,
                },
                crate::bluetooth::BtDevice { name: "MX Master 3".into(), battery: Some(60), charging: false, kind: "input", pods: None, look: crate::device_art::Look::Mouse, apple: None },
            ]
        } else {
            crate::bluetooth::start();
            crate::bluetooth::devices()
        };
        cx.text("Bluetooth", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.7));
        if list.is_empty() {
            cx.text("No Bluetooth devices connected", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.75));
            return;
        }
        let mut y = 24.0;
        let rows = ((cx.h - 24.0) / 34.0).floor().max(1.0) as usize;
        for d in list.iter().take(rows) {
            // (as it looks: AirPods, an Xbox controller, a mouse...)
            cx.device(d, -2.0, y, 30.0);
            match &d.pods {
                Some(p) => {
                    cx.text(&d.name, r(34.0, y, cx.w - 34.0, 15.0), 12.0, 600, Al::Left, WHITE);
                    // left, right, case: three small bars
                    let parts = [("L", p.left), ("R", p.right), ("Case", p.case)];
                    let bw = (cx.w - 34.0) / 3.0;
                    for (i, (tag, v)) in parts.iter().enumerate() {
                        let x = 34.0 + i as f32 * bw;
                        let label = v.map(|v| format!("{tag} {v}%")).unwrap_or_else(|| format!("{tag} —"));
                        cx.text(&label, r(x, y + 15.0, bw - 4.0, 13.0), 10.0, 550, Al::Left, alpha(WHITE, 0.8));
                    }
                }
                None => {
                    // (room for the ⚡ while it charges)
                    let more = if d.charging { 14.0 } else { 0.0 };
                    let right = if d.battery.is_some() { 76.0 + more } else { 0.0 };
                    cx.text(&d.name, r(34.0, y, cx.w - 34.0 - right, 30.0), 12.0, 600, Al::Left, WHITE);
                    if let Some(b) = d.battery {
                        let col = if b <= 20 { (255, 105, 97, 1.0) } else { (48, 209, 88, 1.0) };
                        cx.bar(r(cx.w - 72.0 - more, y + 12.0, 38.0, 6.0), b as f32 / 100.0, col, (255, 255, 255, 0.18));
                        cx.text(&format!("{b}%{}", if d.charging { " ⚡" } else { "" }), r(cx.w - 32.0 - more, y, 32.0 + more, 30.0), 11.0, 600, Al::Right, WHITE);
                    }
                }
            }
            y += 34.0;
        }
    }

    fn interval_ms(&self) -> u32 {
        5000
    }
}

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "system.bluetooth",
            label: "Bluetooth devices",
            blurb: "Your earbuds, headset, mouse… and their batteries (AirPods: left, right, case)",
            icon: "🎧",
            category: "system",
            sizes: &["medium", "small", "large"],
            styles: &[],
            glass: true,
            make: |_| Box::<Bluetooth>::default(),
        },
        Def {
            id: "system.cpu",
            label: "CPU",
            blurb: "How busy your processor is",
            icon: "🧠",
            category: "system",
            sizes: &["small", "medium", "large"],
            styles: &[("ring", "Ring"), ("graph", "Graph"), ("number", "Big number")],
            glass: true,
            make: |_| Box::new(Cpu::default()),
        },
        Def {
            id: "system.ram",
            label: "Memory",
            blurb: "RAM in use and free",
            icon: "🧩",
            category: "system",
            sizes: &["small", "medium", "large"],
            styles: &[("ring", "Ring"), ("bar", "Bar"), ("graph", "Graph")],
            glass: true,
            make: |_| Box::new(Ram::default()),
        },
        Def {
            id: "system.gpu",
            label: "Graphics",
            blurb: "GPU load and video memory",
            icon: "🎮",
            category: "system",
            sizes: &["small", "medium", "large"],
            styles: &[("dual", "Load + VRAM"), ("ring", "Ring"), ("graph", "Graph")],
            glass: true,
            make: |_| Box::new(Gpu::default()),
        },
        Def {
            id: "system.gpu-temp",
            label: "GPU temperature",
            blurb: "How hot your graphics card runs",
            icon: "🌡️",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("gauge", "Gauge"), ("thermo", "Thermometer")],
            glass: true,
            make: |_| Box::new(Temp::default()),
        },
        Def {
            id: "system.disk",
            label: "Storage",
            blurb: "Space used and free on your disk",
            icon: "💽",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("bar", "Bar"), ("ring", "Ring")],
            glass: true,
            make: |_| Box::new(Disk),
        },
        Def {
            id: "system.battery",
            label: "Battery",
            blurb: "Charge and time left",
            icon: "🔋",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("ios", "Batteries"), ("ring", "Ring"), ("bar", "Bar")],
            glass: true,
            make: |_| Box::new(Battery),
        },
        Def {
            id: "system.overview",
            label: "System",
            blurb: "CPU, memory, GPU, disk and battery together",
            icon: "🖥️",
            category: "system",
            sizes: &["medium", "small", "large"],
            styles: &[("rings", "Rings"), ("list", "List")],
            glass: true,
            make: |_| Box::new(Overview),
        },
        Def {
            id: "system.history",
            label: "Activity",
            blurb: "CPU and memory over the last minute",
            icon: "📈",
            category: "system",
            sizes: &["medium", "small", "large"],
            styles: &[("lines", "Lines"), ("columns", "Columns")],
            glass: true,
            make: |_| Box::new(History::default()),
        },
        Def {
            id: "system.network",
            label: "Wi-Fi",
            blurb: "Your network and signal strength",
            icon: "📶",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("card", "Card"), ("signal", "Signal bars")],
            glass: true,
            make: |_| Box::new(Network),
        },
        Def {
            id: "system.volume",
            label: "Sound",
            blurb: "Change the volume or mute",
            icon: "🔊",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("slider", "Slider"), ("ring", "Dial")],
            glass: true,
            make: |_| Box::new(Volume::default()),
        },
        Def {
            id: "system.brightness",
            label: "Brightness",
            blurb: "Change your screen brightness",
            icon: "☀️",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("slider", "Slider")],
            glass: true,
            make: |_| Box::new(Brightness::default()),
        },
        Def {
            id: "system.health",
            label: "PC health",
            blurb: "One score for how your PC is doing",
            icon: "🩺",
            category: "system",
            sizes: &["small", "medium"],
            styles: &[("score", "Score"), ("checklist", "Checklist")],
            glass: true,
            make: |_| Box::new(Health),
        },
        Def {
            id: "system.power",
            label: "Power",
            blurb: "Lock, sleep, restart or shut down",
            icon: "⏻",
            category: "system",
            sizes: &["small", "medium", "large"],
            styles: &[("grid", "Grid"), ("pills", "Row")],
            glass: true,
            make: |_| Box::new(Power::default()),
        },
    ]
}
