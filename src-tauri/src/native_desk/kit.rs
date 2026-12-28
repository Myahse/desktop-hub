//! The toolkit every native desktop widget uses: what it gets to draw with (`Cx`), the events
//! it receives (`Ev`), how it saves things (`Act`), and how it is listed (`Def`).
//!
//! A widget draws in DIPs inside its own box: (0, 0) is its top-left corner, `cx.w × cx.h`
//! its size. It registers clickable areas with `cx.hit(id, rect)` (or the `button` helper);
//! a click on one arrives later as `Ev::Click(id)`. Text fields: register a hit, and say
//! `wants_text(id) == true`; while focused, typed characters arrive as `Ev::Char`.

use crate::native_bar::gfx::{rect, rgba, rounded, Gfx};
use chrono::{DateTime, Local};
use serde_json::Value;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, D2D1_ELLIPSE};
use windows_numerics::Vector2;

pub type Col = (u8, u8, u8, f32);
pub const WHITE: Col = (255, 255, 255, 1.0);
pub const DIM: Col = (255, 255, 255, 0.62);
pub const FAINT: Col = (255, 255, 255, 0.38);
pub const BLUE: Col = (90, 169, 255, 1.0);
pub const GREEN: Col = (74, 222, 128, 1.0);
pub const ORANGE: Col = (251, 146, 60, 1.0);
pub const RED: Col = (248, 113, 113, 1.0);
pub const PURPLE: Col = (167, 139, 250, 1.0);
pub const PINK: Col = (244, 114, 182, 1.0);
pub const TEAL: Col = (45, 212, 191, 1.0);
pub const YELLOW: Col = (250, 204, 21, 1.0);

pub fn c(col: Col) -> D2D1_COLOR_F {
    rgba(col.0, col.1, col.2, col.3)
}
pub fn alpha(col: Col, a: f32) -> Col {
    (col.0, col.1, col.2, col.3 * a)
}
pub use crate::native_bar::gfx::rect as r;

/// Horizontal alignment for text.
#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    Left,
    Center,
    Right,
}

/// Live data shared by all widgets (refreshed about once a second).
#[derive(Default, Clone)]
pub struct Data {
    pub stats: Option<crate::sysmon::SystemStats>,
    pub media: Option<crate::system_control::MediaSessionInfo>,
    /// When `media` was read (to advance the song position between reads).
    pub media_at: Option<std::time::Instant>,
    pub net: Option<crate::network::NetQuick>,
    /// (level 0–1, muted)
    pub volume: Option<(f32, bool)>,
    /// (percent, seconds left, charging)
    pub battery: (Option<f32>, Option<u64>, Option<bool>),
    pub events: Vec<crate::models::EventItem>,
    /// Audio level 0–1 (for visualizers), refreshed faster while one is shown.
    pub level: f32,
}

impl Data {
    /// The song position right now (ms), advanced since the last read while playing.
    pub fn media_pos(&self) -> Option<f32> {
        let m = self.media.as_ref()?;
        let mut p = m.position_ms? as f32;
        if m.playing {
            if let Some(at) = self.media_at {
                p += at.elapsed().as_millis() as f32;
            }
        }
        Some(p)
    }
}

/// What a widget gets to draw itself.
pub struct Cx<'a> {
    /// The app (database, settings, other parts) — read-only use while drawing.
    pub app: &'a tauri::AppHandle,
    pub gfx: &'a mut Gfx,
    pub dc: &'a ID2D1DeviceContext,
    /// The widget's box, in DIPs (origin at its top-left).
    pub w: f32,
    pub h: f32,
    pub data: &'a Data,
    pub now: DateTime<Local>,
    /// "small" | "medium" | "large" | "xlarge"
    pub size: &'a str,
    /// The look picked in the gallery ("default" if the widget has none).
    pub style: &'a str,
    /// The widget's settings (from the gallery defaults and the user's edits).
    pub opts: &'a Value,
    /// Arranging widgets: controls must be inert; settings may show.
    pub edit: bool,
    /// Drawn as a gallery preview: use sample data, never ask for anything.
    pub preview: bool,
    /// The hit under the pointer, the one being pressed, and the text field with the caret.
    pub hover: Option<u32>,
    pub pressed: Option<u32>,
    pub focus: Option<u32>,
    /// Whether the caret is in its visible half-second.
    pub caret_on: bool,
    pub(crate) hits: Vec<(D2D_RECT_F, u32)>,
    pub(crate) images: &'a mut std::collections::HashMap<String, Option<ID2D1Bitmap1>>,
}

impl<'a> Cx<'a> {
    // —— sizes ——
    pub fn small(&self) -> bool {
        self.size == "small"
    }
    pub fn wide(&self) -> bool {
        self.w >= 300.0
    }
    pub fn tall(&self) -> bool {
        self.h >= 150.0
    }
    /// A string setting (empty if unset).
    pub fn opt(&self, key: &str) -> String {
        self.opts.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
    }
    pub fn opt_f(&self, key: &str, default: f64) -> f64 {
        self.opts.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
    }
    pub fn opt_b(&self, key: &str, default: bool) -> bool {
        self.opts.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    // —— hits ——
    /// A clickable area. Returns whether it is hovered.
    pub fn hit(&mut self, id: u32, area: D2D_RECT_F) -> bool {
        if !self.edit || id >= SETTINGS_IDS {
            self.hits.push((area, id));
        }
        self.hover == Some(id)
    }
    pub fn is_hover(&self, id: u32) -> bool {
        self.hover == Some(id)
    }
    pub fn is_pressed(&self, id: u32) -> bool {
        self.pressed == Some(id) && self.hover == Some(id)
    }

    // —— drawing ——
    pub fn fill(&self, area: D2D_RECT_F, radius: f32, col: Col) {
        if let Some(b) = self.gfx.solid(c(col)) {
            unsafe { self.dc.FillRoundedRectangle(&rounded(area, radius), &b) };
        }
    }
    pub fn outline(&self, area: D2D_RECT_F, radius: f32, col: Col, width: f32) {
        if let Some(b) = self.gfx.solid(c(col)) {
            unsafe { self.dc.DrawRoundedRectangle(&rounded(area, radius), &b, width, None) };
        }
    }
    /// A vertical gradient fill.
    pub fn fill_v(&self, area: D2D_RECT_F, radius: f32, top: Col, bottom: Col) {
        if let Some(b) = self.gfx.gradient((0.0, area.top), (0.0, area.bottom), &[(0.0, c(top)), (1.0, c(bottom))]) {
            unsafe { self.dc.FillRoundedRectangle(&rounded(area, radius), &b) };
        }
    }
    /// A horizontal gradient fill.
    pub fn fill_h(&self, area: D2D_RECT_F, radius: f32, left: Col, right: Col) {
        if let Some(b) = self.gfx.gradient((area.left, 0.0), (area.right, 0.0), &[(0.0, c(left)), (1.0, c(right))]) {
            unsafe { self.dc.FillRoundedRectangle(&rounded(area, radius), &b) };
        }
    }
    pub fn circle(&self, cx: f32, cy: f32, radius: f32, col: Col) {
        if let Some(b) = self.gfx.solid(c(col)) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: radius, radiusY: radius }, &b) };
        }
    }
    pub fn ring_line(&self, cx: f32, cy: f32, radius: f32, col: Col, width: f32) {
        if let Some(b) = self.gfx.solid(c(col)) {
            unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: radius, radiusY: radius }, &b, width, None) };
        }
    }
    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, col: Col, width: f32) {
        if let Some(b) = self.gfx.solid(c(col)) {
            unsafe { self.dc.DrawLine(Vector2 { X: x1, Y: y1 }, Vector2 { X: x2, Y: y2 }, &b, width, self.gfx.round_caps().as_ref()) };
        }
    }
    /// A polyline (charts); `fill_to` closes it down to that y and fills it faintly.
    pub fn polyline(&self, pts: &[(f32, f32)], col: Col, width: f32, fill_to: Option<f32>) {
        use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN};
        if pts.len() < 2 {
            return;
        }
        if let Some(base) = fill_to {
            let mut poly = pts.to_vec();
            poly.push((pts[pts.len() - 1].0, base));
            poly.push((pts[0].0, base));
            if let Some(b) = self.gfx.solid(c(alpha(col, 0.18))) {
                let brush: ID2D1Brush = b.into();
                self.gfx.fill_polygon(self.dc, &poly, &brush);
            }
        }
        self.gfx.stroke_path(self.dc, pts, c(col), width, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
    }
    pub fn polygon(&self, pts: &[(f32, f32)], col: Col) {
        if let Some(b) = self.gfx.solid(c(col)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.fill_polygon(self.dc, pts, &brush);
        }
    }
    /// A progress ring (0–1) around (cx, cy), starting at the top.
    pub fn ring(&mut self, cx: f32, cy: f32, radius: f32, width: f32, value: f32, col: Col, track: Col) {
        self.ring_line(cx, cy, radius, track, width);
        let v = value.clamp(0.0, 1.0);
        if v <= 0.001 {
            return;
        }
        if v >= 0.999 {
            self.ring_line(cx, cy, radius, col, width);
            return;
        }
        let a = v * std::f32::consts::TAU;
        let (ex, ey) = (cx + radius * a.sin(), cy - radius * a.cos());
        let large = if v > 0.5 { 1 } else { 0 };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><path d="M{sx} {sy} A{r} {r} 0 {large} 1 {ex} {ey}" fill="none" stroke="rgb({cr},{cg},{cb})" stroke-opacity="{ca}" stroke-width="{sw}" stroke-linecap="round"/></svg>"#,
            w = cx + radius + width,
            h = cy + radius + width,
            sx = cx,
            sy = cy - radius,
            r = radius,
            ex = ex,
            ey = ey,
            cr = col.0,
            cg = col.1,
            cb = col.2,
            ca = col.3,
            sw = width
        );
        self.gfx.svg(self.dc, &svg, 0.0, 0.0, cx + radius + width, cy + radius + width);
    }
    /// A thin rounded bar (0–1).
    pub fn bar(&self, area: D2D_RECT_F, value: f32, col: Col, track: Col) {
        let h = area.bottom - area.top;
        self.fill(area, h / 2.0, track);
        let v = value.clamp(0.0, 1.0);
        if v > 0.0 {
            let w = ((area.right - area.left) * v).max(h);
            self.fill(D2D_RECT_F { right: area.left + w, ..area }, h / 2.0, col);
        }
    }
    /// A line chart of `values` in `area`, scaled to `max` (or to the values).
    pub fn spark(&self, area: D2D_RECT_F, values: &[f32], max: Option<f32>, col: Col) {
        if values.len() < 2 {
            return;
        }
        let top = max.unwrap_or_else(|| values.iter().cloned().fold(1.0, f32::max));
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let pts: Vec<(f32, f32)> = values
            .iter()
            .enumerate()
            .map(|(i, v)| (area.left + w * i as f32 / (values.len() - 1) as f32, area.bottom - (v / top).clamp(0.0, 1.0) * (h - 2.0) - 1.0))
            .collect();
        self.polyline(&pts, col, 1.6, Some(area.bottom));
    }

    // —— text ——
    /// One line of text in `area` (vertically centred), trimmed with "…" if too long.
    pub fn text(&mut self, s: &str, area: D2D_RECT_F, size: f32, weight: u32, al: Al, col: Col) {
        let area = match al {
            Al::Right => {
                let tw = self.gfx.text_width(s, size, weight).min(area.right - area.left);
                D2D_RECT_F { left: area.right - tw - 1.0, ..area }
            }
            _ => area,
        };
        if let Some(b) = self.gfx.solid(c(col)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text(self.dc, s, area, size, weight, al == Al::Center, &brush);
        }
    }
    /// One line of text in a given font family (falls back to the usual one).
    pub fn gfx_font_text(&mut self, family: &str, s: &str, area: D2D_RECT_F, size: f32, col: Col) {
        use windows::Win32::Graphics::DirectWrite::*;
        unsafe {
            let fam = windows::core::HSTRING::from(family);
            let Ok(format) = self.gfx.dwrite.CreateTextFormat(&fam, None, DWRITE_FONT_WEIGHT(600), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, windows::core::w!("en-us")) else {
                return self.text(s, area, size, 600, Al::Left, col);
            };
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let wide: Vec<u16> = s.encode_utf16().collect();
            if let Some(b) = self.gfx.solid(c(col)) {
                let brush: ID2D1Brush = b.into();
                self.dc.DrawText(&wide, &format, &area, &brush, windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP, windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
            }
        }
    }

    /// Wrapped text from the top of `area` (clipped to it).
    pub fn para(&mut self, s: &str, area: D2D_RECT_F, size: f32, weight: u32, col: Col) {
        if let Some(b) = self.gfx.solid(c(col)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_wrapped(self.dc, s, area, size, weight, &brush);
        }
    }
    pub fn text_w(&mut self, s: &str, size: f32, weight: u32) -> f32 {
        self.gfx.text_width(s, size, weight)
    }
    pub fn para_h(&mut self, s: &str, size: f32, weight: u32, width: f32) -> f32 {
        self.gfx.wrapped_height(s, size, weight, width)
    }
    /// The biggest font size (≤ `max`) at which `s` fits `width`.
    pub fn fit(&mut self, s: &str, width: f32, max: f32, weight: u32) -> f32 {
        let w = self.gfx.text_width(s, max, weight).max(1.0);
        if w <= width {
            max
        } else {
            (max * width / w).max(6.0)
        }
    }
    /// A small title row at the top ("WORLD CLOCK"); returns the y where content starts.
    pub fn title(&mut self, s: &str, right: Option<&str>) -> f32 {
        self.text(&s.to_uppercase(), r(0.0, 0.0, self.w, 16.0), 11.0, 650, Al::Left, alpha(WHITE, 0.7));
        if let Some(rt) = right {
            self.text(rt, r(0.0, 0.0, self.w, 16.0), 11.0, 500, Al::Right, DIM);
        }
        22.0
    }
    /// An emoji or symbol (colour glyphs drawn by the system font).
    pub fn emoji(&mut self, s: &str, cx: f32, cy: f32, size: f32) {
        let area = r(cx - size, cy - size * 0.75, size * 2.0, size * 1.5);
        if let Some(b) = self.gfx.solid(c(WHITE)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text_color(self.dc, s, area, size, &brush);
        }
    }

    // —— controls ——
    /// A pill button; returns whether it is hovered.
    pub fn button(&mut self, id: u32, area: D2D_RECT_F, label: &str, accent: bool) -> bool {
        let hover = self.hit(id, area);
        let pressed = self.is_pressed(id);
        let h = area.bottom - area.top;
        let base = if accent { (10, 132, 255, 1.0) } else { (255, 255, 255, 0.16) };
        let col = if pressed { alpha(base, 0.7) } else if hover { if accent { (43, 149, 255, 1.0) } else { (255, 255, 255, 0.26) } } else { base };
        self.fill(area, h / 2.0, col);
        self.text(label, area, (h * 0.45).min(13.0), 600, Al::Center, WHITE);
        hover
    }
    /// A round icon button (an SVG line icon from the bar's set, or a text glyph).
    pub fn icon_button(&mut self, id: u32, cx: f32, cy: f32, radius: f32, icon: &'static str, filled: bool) -> bool {
        let area = r(cx - radius, cy - radius, radius * 2.0, radius * 2.0);
        let hover = self.hit(id, area);
        let pressed = self.is_pressed(id);
        let bg = if filled { (255, 255, 255, if hover { 0.3 } else { 0.18 }) } else if hover { (255, 255, 255, 0.12) } else { (0, 0, 0, 0.0) };
        self.circle(cx, cy, radius * if pressed { 0.92 } else { 1.0 }, bg);
        let s = radius * 1.1;
        self.icon(icon, cx - s / 2.0, cy - s / 2.0, s, WHITE);
        hover
    }
    /// One of the bar's line icons ("play", "chip", "calendar"…).
    pub fn icon(&mut self, name: &'static str, x: f32, y: f32, size: f32, col: Col) {
        self.gfx.icon(self.dc, name, x, y, size, col);
    }
    /// Any SVG markup scaled into `area`.
    pub fn svg(&mut self, markup: &str, area: D2D_RECT_F) {
        self.gfx.svg(self.dc, markup, area.left, area.top, area.right - area.left, area.bottom - area.top);
    }
    /// The picture of a wireless device.
    pub fn device(&mut self, d: &crate::bluetooth::BtDevice, x: f32, y: f32, size: f32) {
        self.gfx.device(self.dc, d.look(), &d.name, false, x, y, size, 1.0);
    }
    /// A text field: draws the box, the text (or placeholder) and the caret when focused.
    pub fn field(&mut self, id: u32, area: D2D_RECT_F, value: &str, placeholder: &str) {
        let focused = self.focus == Some(id);
        self.hit(id, area);
        self.fill(area, 7.0, (0, 0, 0, if focused { 0.42 } else { 0.3 }));
        if focused {
            self.outline(area, 7.0, (10, 132, 255, 0.9), 1.4);
        }
        let inner = D2D_RECT_F { left: area.left + 8.0, right: area.right - 8.0, ..area };
        let size = ((area.bottom - area.top) * 0.46).clamp(10.0, 14.0);
        if value.is_empty() {
            self.text(placeholder, inner, size, 400, Al::Left, FAINT);
        } else {
            self.text(value, inner, size, 500, Al::Left, WHITE);
        }
        if focused && self.caret_on {
            let x = (inner.left + self.gfx.text_width(value, size, 500) + 1.0).min(inner.right);
            let h = area.bottom - area.top;
            self.fill(r(x, area.top + h * 0.22, 1.5, h * 0.56), 0.5, WHITE);
        }
    }
    /// Settings shown while editing: a dark strip at the bottom with labelled fields.
    /// Each (id, label, value, placeholder); ids must be ≥ SETTINGS_IDS.
    pub fn settings(&mut self, fields: &[(u32, &str, String, &str)]) {
        self.settings_with(fields, &[]);
    }

    /// `settings`, with a folder button after the fields in `browse`: it opens File
    /// Explorer to pick a picture (its click comes as `Ev::Click(id + BROWSE)`).
    pub fn settings_with(&mut self, fields: &[(u32, &str, String, &str)], browse: &[u32]) {
        if !self.edit || fields.is_empty() || self.preview {
            return;
        }
        let row = 24.0;
        let h = fields.len() as f32 * (row + 4.0) + 8.0;
        let top = (self.h - h).max(0.0);
        self.fill(r(-6.0, top, self.w + 12.0, self.h - top + 6.0), 10.0, (12, 12, 16, 0.88));
        for (i, (id, label, value, ph)) in fields.iter().enumerate() {
            let y = top + 4.0 + i as f32 * (row + 4.0);
            let lw = (self.w * 0.32).min(90.0);
            self.text(label, r(2.0, y, lw, row), 11.0, 600, Al::Left, DIM);
            let fw = self.w - lw - 8.0;
            if browse.contains(id) {
                self.field(*id, r(lw + 6.0, y, fw - row - 4.0, row), value, ph);
                let b = r(self.w - 2.0 - row, y, row, row);
                let hot = self.hover == Some(id + BROWSE);
                self.hit(id + BROWSE, b);
                self.fill(b, 7.0, if hot { (10, 132, 255, 0.9) } else { (255, 255, 255, 0.16) });
                self.icon("folder", b.left + row * 0.2, b.top + row * 0.2, row * 0.6, WHITE);
            } else {
                self.field(*id, r(lw + 6.0, y, fw, row), value, ph);
            }
        }
    }

    // —— images ——
    /// A picture from a data URI, a file path or an http(s) URL (loaded once; None until ready).
    pub fn image(&mut self, src: &str) -> Option<ID2D1Bitmap1> {
        if src.is_empty() {
            return None;
        }
        if let Some(found) = self.images.get(src) {
            return found.clone();
        }
        let bytes: Option<Vec<u8>> = if let Some(b64) = src.split(";base64,").nth(1).filter(|_| src.starts_with("data:")) {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.decode(b64).ok()
        } else if src.starts_with("http://") || src.starts_with("https://") {
            // waiting: the frame picks the picture up once it has downloaded
            self.images.insert(src.to_string(), None);
            super::fetch_bytes_later(src);
            return None;
        } else {
            std::fs::read(src).ok()
        };
        let bmp = bytes.and_then(|b| self.gfx.decode(&b));
        self.images.insert(src.to_string(), bmp.clone());
        bmp
    }
    /// Draws `bmp` filling `area` (cropped to keep its shape), with rounded corners.
    pub fn draw_image(&mut self, bmp: &ID2D1Bitmap1, area: D2D_RECT_F, radius: f32) {
        let size = unsafe { bmp.GetSize() };
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let k = (size.width / aw).min(size.height / ah);
        let (sw, sh) = (aw * k, ah * k);
        let src = rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh);
        if radius > 0.0 && self.gfx.push_rounded_clip(self.dc, rounded(area, radius)) {
            Gfx::draw_bitmap(self.dc, bmp, area, 1.0, Some(src));
            Gfx::pop_clip(self.dc);
        } else {
            Gfx::draw_bitmap(self.dc, bmp, area, 1.0, Some(src));
        }
    }
}

/// Hit ids from here up are settings fields: they stay live while editing.
pub const SETTINGS_IDS: u32 = 10_000;
/// A settings field's folder button: its id is the field's plus this.
pub const BROWSE: u32 = 500;

/// Pictures chosen in File Explorer, waiting for the desktop to save them:
/// (widget, setting, value).
static PICKS: std::sync::Mutex<Vec<(String, String, String)>> = std::sync::Mutex::new(Vec::new());

/// What was picked since the last frame (the desktop saves it into the widgets).
pub(crate) fn take_picks() -> Vec<(String, String, String)> {
    PICKS.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default()
}

/// Opens File Explorer to choose a picture (or several, `many`) for widget `tile`; the
/// choice is saved to its setting `key` (several joined with "; "). Runs on its own
/// thread, so the desktop keeps drawing.
pub fn pick_pictures(tile: String, key: &'static str, many: bool) {
    std::thread::spawn(move || {
        #[cfg(windows)]
        unsafe {
            use windows::core::{w, HSTRING};
            use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
            use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
            use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, SIGDN_FILESYSPATH};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(dlg) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) else { return };
            let types = [COMDLG_FILTERSPEC { pszName: w!("Pictures"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp") }];
            let _ = dlg.SetFileTypes(&types);
            let _ = dlg.SetTitle(&HSTRING::from(if many { "Choose pictures" } else { "Choose a picture" }));
            let mut flags = dlg.GetOptions().unwrap_or_default() | FOS_FILEMUSTEXIST;
            if many {
                flags |= FOS_ALLOWMULTISELECT;
            }
            let _ = dlg.SetOptions(flags);
            if dlg.Show(None).is_err() {
                return; // closed without choosing
            }
            let mut paths = Vec::new();
            if let Ok(items) = dlg.GetResults() {
                for i in 0..items.GetCount().unwrap_or(0) {
                    if let Ok(item) = items.GetItemAt(i) {
                        if let Ok(p) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                            if let Ok(s) = p.to_string() {
                                paths.push(s);
                            }
                            CoTaskMemFree(Some(p.0 as *const _));
                        }
                    }
                }
            }
            if paths.is_empty() {
                return;
            }
            if let Ok(mut q) = PICKS.lock() {
                q.push((tile, key.to_string(), paths.join("; ")));
            }
            crate::native_desk::wake();
        }
        #[cfg(not(windows))]
        let _ = (tile, key, many);
    });
}

/// What happened to a widget.
pub enum Ev {
    Click(u32),
    /// The wheel over a hit (delta in notches, + is up).
    Wheel(u32, f32),
    /// A character typed into the focused field.
    Char(u32, char),
    /// A key in the focused field: Backspace (8), Enter (13), Escape (27), arrows…
    Key(u32, u16),
    /// The pointer moved while pressed on a hit, at (x, y) in the widget's box (sliders).
    Drag(u32, f32, f32),
}

/// What a widget may do when it handles an event.
pub struct Act<'a> {
    pub app: &'a tauri::AppHandle,
    /// The widget's id on the desktop.
    pub tile: &'a str,
    /// The widget's settings: change them and they are saved with the layout.
    pub opts: &'a mut Value,
    pub(crate) opts_changed: bool,
    /// Keep (or drop) the keyboard for a text field.
    pub(crate) focus: Option<Option<u32>>,
    pub(crate) save: Option<Value>,
}

impl<'a> Act<'a> {
    pub fn set_opt(&mut self, key: &str, v: Value) {
        if let Some(map) = self.opts.as_object_mut() {
            map.insert(key.to_string(), v);
        } else {
            *self.opts = serde_json::json!({ key: v });
        }
        self.opts_changed = true;
    }
    /// Give the keyboard to text field `id` (or take it away with None).
    pub fn focus(&mut self, id: Option<u32>) {
        self.focus = Some(id);
    }
    /// Save the widget's own state (to-dos, scores…); handed back to `make` next time.
    pub fn save(&mut self, state: Value) {
        self.save = Some(state);
    }
    /// Open a URL, file or app.
    pub fn open(&self, target: &str) {
        use tauri_plugin_opener::OpenerExt;
        if target.starts_with("http://") || target.starts_with("https://") || target.contains("://") {
            let _ = self.app.opener().open_url(target, None::<&str>);
        } else {
            crate::desktop_icons::open_app(&self.app, target);
        }
    }
}

/// A native widget.
pub trait Widget {
    fn paint(&mut self, cx: &mut Cx);
    fn event(&mut self, _ev: Ev, _act: &mut Act) {}
    /// How often it needs redrawing while shown (ms). Keep it as slow as looks right.
    fn interval_ms(&self) -> u32 {
        1000
    }
    /// Whether hit `id` is a text field (clicking it takes the keyboard).
    fn wants_text(&self, _id: u32) -> bool {
        false
    }
}

/// A widget in the gallery. Each style is its own gallery entry.
pub struct Def {
    /// Stable id saved in layouts, e.g. "time.analog" (same ids as the old web widgets).
    pub id: &'static str,
    pub label: &'static str,
    pub blurb: &'static str,
    /// An emoji for the gallery list.
    pub icon: &'static str,
    /// "time" | "system" | "productivity" | "info" | "media" | "fun" | "apps" | "ai" | "social"
    pub category: &'static str,
    /// Sizes it comes in (first is the default).
    pub sizes: &'static [&'static str],
    /// (id, label) looks; empty = one look ("default").
    pub styles: &'static [(&'static str, &'static str)],
    /// Draw on frosted glass (false: floats on the wallpaper, like the clock).
    pub glass: bool,
    /// Make one, given its saved state (Value::Null the first time).
    pub make: fn(Value) -> Box<dyn Widget>,
}

// —— small helpers widgets share ——

pub fn pct(v: f32) -> String {
    format!("{}%", v.round() as i32)
}

pub fn gb(b: u64) -> String {
    let g = b as f64 / 1_073_741_824.0;
    if g >= 100.0 {
        format!("{g:.0} GB")
    } else {
        format!("{g:.1} GB")
    }
}

pub fn mmss(ms: f32) -> String {
    let s = (ms.max(0.0) / 1000.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// "1h 05m", "4m 09s", "12s"
pub fn dur(secs: i64) -> String {
    let s = secs.max(0);
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    }
}

/// Lighter/darker version of a colour (k > 1 lighter).
pub fn shade(col: Col, k: f32) -> Col {
    let f = |v: u8| ((v as f32) * k).clamp(0.0, 255.0) as u8;
    (f(col.0), f(col.1), f(col.2), col.3)
}
