//! A small immediate-mode toolkit for the native Hub: each frame the pages describe
//! what they show, and the same calls answer whether something was clicked. Drawn
//! with the bar's engine (Direct2D + DirectWrite), so it looks and moves the same.

use crate::native_bar::gfx::{rect, rgba, rounded, Gfx};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED};
use windows_numerics::Matrix3x2;

pub type C = (u8, u8, u8, f32);

/// The Hub's black glass.
pub mod th {
    use super::C;
    pub const TINT: C = (10, 10, 14, 0.78);
    pub const SIDEBAR: C = (255, 255, 255, 0.035);
    pub const CARD: C = (255, 255, 255, 0.055);
    pub const CARD_HOVER: C = (255, 255, 255, 0.09);
    pub const EDGE: C = (255, 255, 255, 0.09);
    pub const RIM: C = (255, 255, 255, 0.16);
    pub const TEXT: C = (255, 255, 255, 0.95);
    pub const SOFT: C = (235, 235, 245, 0.72);
    pub const MUTED: C = (235, 235, 245, 0.48);
    pub const ACCENT: C = (96, 165, 255, 1.0);
    pub const GOOD: C = (48, 209, 88, 1.0);
    pub const BAD: C = (255, 105, 97, 1.0);
    pub const FIELD: C = (0, 0, 0, 0.28);
}

pub fn col(c: C) -> D2D1_COLOR_F {
    rgba(c.0, c.1, c.2, c.3)
}

pub fn fade(c: C, a: f32) -> C {
    (c.0, c.1, c.2, c.3 * a)
}

pub fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn id(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// What the pointer and keyboard did since the last frame.
#[derive(Default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub down: bool,
    pub down_at: Option<(f32, f32)>,
    /// A press and release in the same place, this frame.
    pub click: Option<(f32, f32)>,
    pub double: bool,
    pub right_click: Option<(f32, f32)>,
    pub wheel: f32,
    pub chars: Vec<char>,
    pub keys: Vec<u16>,
    pub ctrl: bool,
}

impl Input {
    pub fn end_frame(&mut self) {
        self.click = None;
        self.double = false;
        self.right_click = None;
        self.wheel = 0.0;
        self.chars.clear();
        self.keys.clear();
    }
}

/// What lasts between frames: focus, scroll positions, caret blink.
#[derive(Default)]
pub struct UiState {
    pub focus: Option<u64>,
    pub scroll: HashMap<u64, (f32, f32)>,
    pub caret_at: Option<Instant>,
    /// Smoothed values for small animations, by key.
    pub anim: HashMap<u64, f32>,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Btn {
    Primary,
    Ghost,
    Danger,
    /// Highlighted while on (a toggle written as a button).
    On,
}

// —— Images from the web or files, loaded on a worker ——

pub enum Img {
    Loading,
    Ready(ID2D1Bitmap1),
    Failed,
}

pub struct Images {
    map: HashMap<String, Img>,
    /// The frame each picture was last drawn in, and the frame now.
    used: HashMap<String, u64>,
    frame: u64,
    tx: mpsc::Sender<String>,
    /// Asks for another frame.
    again: Arc<dyn Fn() + Send + Sync>,
    inbox: Arc<Mutex<Vec<(String, Option<Vec<u8>>)>>>,
}

impl Images {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let again = wake.clone();
        let (tx, rx) = mpsc::channel::<String>();
        let inbox: Arc<Mutex<Vec<(String, Option<Vec<u8>>)>>> = Arc::new(Mutex::new(Vec::new()));
        let out = inbox.clone();
        std::thread::spawn(move || {
            let client = reqwest::blocking::Client::builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DesktopHub/1.0")
                .timeout(std::time::Duration::from_secs(12))
                .build()
                .ok();
            while let Ok(url) = rx.recv() {
                let bytes = fetch(&client, sized(&url).1);
                if let Ok(mut v) = out.lock() {
                    v.push((url, bytes));
                }
                wake();
            }
        });
        Self { map: HashMap::new(), used: HashMap::new(), frame: 0, tx, again, inbox }
    }

    /// Takes finished downloads; true when something new is ready.
    pub fn take(&mut self, gfx: &Gfx) -> bool {
        let done: Vec<_> = match self.inbox.lock() {
            // a few at a time: the graphics driver opens a big buffer for each one that is
            // sent up in the same frame, and keeps them
            Ok(mut v) => {
                let n = v.len().min(AT_ONCE);
                v.drain(..n).collect()
            }
            Err(_) => Vec::new(),
        };
        if self.inbox.lock().is_ok_and(|v| !v.is_empty()) {
            (self.again)();
        }
        let any = !done.is_empty();
        for (url, bytes) in done {
            let most = sized(&url).0;
            let img = bytes.and_then(|b| gfx.decode_max(&b, most)).map(Img::Ready).unwrap_or(Img::Failed);
            self.map.insert(url, img);
        }
        if self.map.len() > 300 {
            self.map.retain(|_, v| !matches!(v, Img::Failed));
        }
        for url in too_many(&self.used, self.frame, KEEP) {
            self.used.remove(&url);
            self.forget(&url);
        }
        self.frame += 1;
        any
    }

    /// Forgets the decoded pictures (the Hub is hidden); they load again when shown.
    pub fn clear(&mut self) {
        self.map.retain(|_, v| matches!(v, Img::Loading));
        self.used.clear();
    }

    /// Lets go of one picture.
    pub fn forget(&mut self, url: &str) {
        if matches!(self.map.get(url), Some(Img::Ready(_))) {
            self.map.remove(url);
        }
    }

    pub fn get(&mut self, url: &str) -> Option<ID2D1Bitmap1> {
        if url.is_empty() {
            return None;
        }
        match self.map.get(url) {
            Some(Img::Ready(b)) => {
                match self.used.get_mut(url) {
                    Some(f) => *f = self.frame,
                    None => {
                        self.used.insert(url.to_string(), self.frame);
                    }
                }
                Some(b.clone())
            }
            Some(_) => None,
            None => {
                self.map.insert(url.to_string(), Img::Loading);
                let _ = self.tx.send(url.to_string());
                None
            }
        }
    }
}

/// The most pictures taken in one frame.
const AT_ONCE: usize = 2;
/// The most pictures kept once they are out of sight.
const KEEP: usize = 70;

/// Which pictures to let go so that `keep` stay: the ones not seen for longest, never one that
/// was in the last frame.
fn too_many(used: &HashMap<String, u64>, now: u64, keep: usize) -> Vec<String> {
    if used.len() <= keep {
        return Vec::new();
    }
    let mut old: Vec<(&String, u64)> = used.iter().filter(|(_, f)| **f < now).map(|(u, f)| (u, *f)).collect();
    old.sort_by_key(|(_, f)| *f);
    old.into_iter().take(used.len() - keep).map(|(u, _)| u.clone()).collect()
}

/// "300|picture" is that picture, at most 300 pixels on its longer side.
fn sized(key: &str) -> (u32, &str) {
    key.split_once('|').and_then(|(n, url)| Some((n.parse().ok()?, url))).unwrap_or((1024, key))
}

fn fetch(client: &Option<reqwest::blocking::Client>, url: &str) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    if let Some(rest) = url.strip_prefix("data:") {
        let (_, b64) = rest.split_once(";base64,")?;
        return STANDARD.decode(b64).ok();
    }
    if !url.starts_with("http") {
        return std::fs::read(url).ok();
    }
    let resp = client.as_ref()?.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().ok()?;
    (bytes.len() < 8_000_000).then(|| bytes.to_vec())
}

// —— The frame ——

pub struct Ui<'a> {
    pub gfx: &'a mut Gfx,
    pub dc: &'a ID2D1DeviceContext,
    pub input: &'a Input,
    pub st: &'a mut UiState,
    pub images: &'a mut Images,
    /// Rectangles that take clicks (the title bar drags everywhere else).
    pub interactive: Vec<D2D_RECT_F>,
    /// The pointer is over something clickable.
    pub hand: bool,
    /// Something moves: draw another frame soon.
    pub busy: bool,
    /// Something changes slowly: draw again in this many ms.
    pub wake: Option<u32>,
    /// A panel lies here: what is drawn before it doesn't take the pointer under it.
    pub cover: Option<D2D_RECT_F>,
    /// Scroll offset and clip of the area being drawn (window coordinates).
    oy: f32,
    clip: Option<D2D_RECT_F>,
    base: Matrix3x2,
}

impl<'a> Ui<'a> {
    pub fn new(gfx: &'a mut Gfx, dc: &'a ID2D1DeviceContext, input: &'a Input, st: &'a mut UiState, images: &'a mut Images) -> Self {
        let mut base = Matrix3x2::identity();
        unsafe { dc.GetTransform(&mut base) };
        Self { gfx, dc, input, st, images, interactive: Vec::new(), hand: false, busy: false, wake: None, cover: None, oy: 0.0, clip: None, base }
    }

    pub fn wake_in(&mut self, ms: u32) {
        self.wake = Some(self.wake.map_or(ms, |w| w.min(ms)));
    }

    /// `r` in window coordinates (scrolled), clipped to the current area.
    fn screen(&self, r: D2D_RECT_F) -> Option<D2D_RECT_F> {
        let mut s = D2D_RECT_F { top: r.top - self.oy, bottom: r.bottom - self.oy, ..r };
        if let Some(c) = self.clip {
            s.left = s.left.max(c.left);
            s.right = s.right.min(c.right);
            s.top = s.top.max(c.top);
            s.bottom = s.bottom.min(c.bottom);
        }
        (s.right > s.left && s.bottom > s.top).then_some(s)
    }

    pub fn hovered(&self, r: D2D_RECT_F) -> bool {
        self.screen(r).is_some_and(|s| inside(&s, self.input.mouse.0, self.input.mouse.1))
    }

    /// (hover, pressed, clicked) for a clickable area.
    pub fn hit(&mut self, r: D2D_RECT_F) -> (bool, bool, bool) {
        let Some(s) = self.screen(r) else { return (false, false, false) };
        self.interactive.push(s);
        let (mx, my) = self.input.mouse;
        if self.cover.is_some_and(|c| inside(&c, mx, my)) {
            return (false, false, false);
        }
        let hover = inside(&s, mx, my);
        if hover {
            self.hand = true;
        }
        let started = self.input.down_at.is_some_and(|(x, y)| inside(&s, x, y));
        let pressed = hover && self.input.down && started;
        let clicked = self.input.click.is_some_and(|(x, y)| inside(&s, x, y)) && started;
        (hover, pressed, clicked)
    }

    pub fn right_clicked(&self, r: D2D_RECT_F) -> bool {
        self.screen(r).is_some_and(|s| self.input.right_click.is_some_and(|(x, y)| inside(&s, x, y)))
    }

    // —— Drawing ——

    /// Draws with everything moved by `m` (outside scrolling areas). Clicks aren't moved.
    pub fn moved(&mut self, m: &Matrix3x2, draw: impl FnOnce(&mut Self)) {
        unsafe { self.dc.SetTransform(&(*m * self.base)) };
        draw(self);
        unsafe { self.dc.SetTransform(&self.base) };
    }

    pub fn fill(&self, r: D2D_RECT_F, radius: f32, c: C) {
        if let Some(b) = self.gfx.solid(col(c)) {
            unsafe {
                if radius > 0.0 {
                    self.dc.FillRoundedRectangle(&rounded(r, radius), &b);
                } else {
                    self.dc.FillRectangle(&r, &b);
                }
            }
        }
    }

    pub fn stroke(&self, r: D2D_RECT_F, radius: f32, c: C, w: f32) {
        if let Some(b) = self.gfx.solid(col(c)) {
            unsafe { self.dc.DrawRoundedRectangle(&rounded(r, radius), &b, w, None) };
        }
    }

    /// A glass card: tinted fill, a hairline edge and a bright top rim.
    pub fn card(&self, r: D2D_RECT_F, radius: f32, hover: bool) {
        self.fill(r, radius, if hover { th::CARD_HOVER } else { th::CARD });
        self.stroke(D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 }, radius, th::EDGE, 1.0);
        if let Some(b) = self.gfx.gradient((0.0, r.top), (0.0, r.top + 18.0), &[(0.0, col(th::RIM)), (1.0, rgba(255, 255, 255, 0.0))]) {
            let brush: ID2D1Brush = b.into();
            unsafe { self.dc.DrawRoundedRectangle(&rounded(D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 }, radius), &brush, 1.0, None) };
        }
    }

    pub fn text(&mut self, s: &str, r: D2D_RECT_F, size: f32, weight: u32, c: C) {
        if let Some(b) = self.gfx.solid(col(c)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text(self.dc, s, r, size, weight, false, &brush);
        }
    }

    pub fn text_center(&mut self, s: &str, r: D2D_RECT_F, size: f32, weight: u32, c: C) {
        if let Some(b) = self.gfx.solid(col(c)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text(self.dc, s, r, size, weight, true, &brush);
        }
    }

    pub fn text_right(&mut self, s: &str, right: f32, top: f32, h: f32, size: f32, weight: u32, c: C) {
        let w = self.gfx.text_width(s, size, weight) + 2.0;
        self.text(s, rect(right - w, top, w, h), size, weight, c);
    }

    pub fn width(&mut self, s: &str, size: f32, weight: u32) -> f32 {
        self.gfx.text_width(s, size, weight)
    }

    /// Wrapped text from `(x, y)`, `w` wide; returns its height.
    pub fn para(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: u32, c: C) -> f32 {
        let h = self.gfx.wrapped_height(s, size, weight, w);
        if let Some(b) = self.gfx.solid(col(c)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_wrapped(self.dc, s, rect(x, y, w, h + 4.0), size, weight, &brush);
        }
        h
    }

    /// Wrapped text cut to at most `lines` lines; returns the height used.
    pub fn para_lines(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: u32, c: C, lines: usize) -> f32 {
        let line_h = size * 1.34;
        let full = self.gfx.wrapped_height(s, size, weight, w);
        let h = full.min(line_h * lines as f32 + 1.0);
        if let Some(b) = self.gfx.solid(col(c)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_wrapped(self.dc, s, rect(x, y, w, h), size, weight, &brush);
        }
        h
    }

    pub fn icon(&mut self, name: &'static str, x: f32, y: f32, size: f32, c: C) {
        self.gfx.icon(self.dc, name, x, y, size, c);
    }

    /// An image from a URL, data URI or file, filling `r` (cropped), with a soft
    /// placeholder while it loads.
    pub fn image(&mut self, url: &str, r: D2D_RECT_F, radius: f32) -> bool {
        let bmp = self.images.get(url);
        if let Some(b) = &bmp {
            let size = unsafe { b.GetSize() };
            let (aw, ah) = (r.right - r.left, r.bottom - r.top);
            if size.width > 0.0 && size.height > 0.0 && aw > 0.0 && ah > 0.0 {
                let k = (size.width / aw).min(size.height / ah);
                let (sw, sh) = (aw * k, ah * k);
                if Gfx::fill_bitmap(self.dc, b, &rounded(r, radius), rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh)) {
                    return true;
                }
            }
        }
        if !self.gfx.push_rounded_clip(self.dc, rounded(r, radius)) {
            return false;
        }
        let ok = bmp.is_some();
        match bmp {
            Some(b) => {
                let size = unsafe { b.GetSize() };
                let (aw, ah) = (r.right - r.left, r.bottom - r.top);
                if size.width > 0.0 && size.height > 0.0 {
                    let k = (size.width / aw).min(size.height / ah);
                    let (sw, sh) = (aw * k, ah * k);
                    Gfx::draw_bitmap(self.dc, &b, r, 1.0, Some(rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh)));
                }
            }
            None => self.fill(r, 0.0, (255, 255, 255, 0.06)),
        }
        Gfx::pop_clip(self.dc);
        ok
    }

    // —— Controls ——

    pub fn button(&mut self, r: D2D_RECT_F, label: &str, kind: Btn) -> bool {
        let (hover, pressed, clicked) = self.hit(r);
        let h = r.bottom - r.top;
        let rad = h / 2.0;
        let (bg, fg) = match kind {
            Btn::Primary => (if hover { (120, 180, 255, 1.0) } else { th::ACCENT }, (255, 255, 255, 1.0)),
            Btn::Danger => (if hover { (255, 105, 97, 0.32) } else { (255, 105, 97, 0.2) }, th::BAD),
            Btn::On => (if hover { (96, 165, 255, 0.42) } else { (96, 165, 255, 0.3) }, th::TEXT),
            Btn::Ghost => (if hover { (255, 255, 255, 0.14) } else { (255, 255, 255, 0.07) }, th::TEXT),
        };
        let r2 = if pressed { D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, right: r.right - 1.0, bottom: r.bottom - 1.0 } } else { r };
        self.fill(r2, rad, bg);
        if kind != Btn::Primary {
            self.stroke(r2, rad, th::EDGE, 1.0);
        }
        self.text_center(label, r2, (h * 0.42).clamp(11.0, 14.0), 600, fg);
        clicked
    }

    pub fn icon_button(&mut self, r: D2D_RECT_F, icon: &'static str, c: C) -> bool {
        let (hover, pressed, clicked) = self.hit(r);
        let s = (r.bottom - r.top).min(r.right - r.left);
        if hover {
            self.fill(r, s / 2.0, (255, 255, 255, if pressed { 0.16 } else { 0.1 }));
        }
        let is = s * 0.55;
        self.icon(icon, r.left + (r.right - r.left - is) / 2.0, r.top + (r.bottom - r.top - is) / 2.0, is, c);
        clicked
    }

    /// A switch; returns true when flipped.
    pub fn toggle(&mut self, r: D2D_RECT_F, on: bool, key: &str) -> bool {
        let (hover, _, clicked) = self.hit(r);
        let k = id(key);
        let target = if on { 1.0 } else { 0.0 };
        let cur = *self.st.anim.get(&k).unwrap_or(&target);
        let next = cur + (target - cur) * 0.35;
        let next = if (next - target).abs() < 0.01 { target } else { next };
        if next != target {
            self.busy = true;
        }
        self.st.anim.insert(k, next);
        let track = (
            (60.0 + (36.0 - 60.0) * next) as u8,
            (60.0 + (165.0 - 60.0) * next) as u8,
            (66.0 + (255.0 - 66.0) * next) as u8,
            if hover { 1.0 } else { 0.9 },
        );
        let h = r.bottom - r.top;
        self.fill(r, h / 2.0, track);
        let d = h - 4.0;
        let x = r.left + 2.0 + (r.right - r.left - d - 4.0) * next;
        self.fill(rect(x, r.top + 2.0, d, d), d / 2.0, (255, 255, 255, 1.0));
        clicked
    }

    pub fn checkbox(&mut self, r: D2D_RECT_F, label: &str, on: bool) -> bool {
        let (hover, _, clicked) = self.hit(r);
        let h = r.bottom - r.top;
        let b = rect(r.left, r.top + (h - 16.0) / 2.0, 16.0, 16.0);
        self.fill(b, 4.0, if on { th::ACCENT } else { (255, 255, 255, if hover { 0.16 } else { 0.08 }) });
        if !on {
            self.stroke(b, 4.0, th::EDGE, 1.0);
        } else {
            self.icon("check", b.left + 1.0, b.top + 1.0, 14.0, (255, 255, 255, 1.0));
        }
        self.text(label, rect(b.right + 7.0, r.top, r.right - b.right - 7.0, h), 12.5, 500, th::SOFT);
        clicked
    }

    /// A one-line text field. Returns (changed, submitted with Enter).
    pub fn field(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str) -> (bool, bool) {
        self.text_input(key, r, value, placeholder, false, false)
    }

    /// A one-line field that shows dots instead of what is typed (passwords).
    pub fn secret(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str) -> (bool, bool) {
        self.text_input(key, r, value, placeholder, false, true)
    }

    /// A multi-line text box (Enter adds a line; Ctrl+Enter submits).
    pub fn area(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str) -> (bool, bool) {
        self.text_input(key, r, value, placeholder, true, false)
    }

    fn text_input(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str, multi: bool, mask: bool) -> (bool, bool) {
        let k = id(key);
        let (hover, _, clicked) = self.hit(r);
        if clicked {
            self.st.focus = Some(k);
            self.st.caret_at = Some(Instant::now());
        } else if self.input.click.is_some() && !hover && self.st.focus == Some(k) {
            self.st.focus = None;
        }
        let focused = self.st.focus == Some(k);
        let (mut changed, mut submitted) = (false, false);
        if focused {
            for &c in &self.input.chars {
                if !c.is_control() {
                    value.push(c);
                    changed = true;
                }
            }
            for &vk in &self.input.keys {
                match vk {
                    0x08 => {
                        if self.input.ctrl {
                            let t = value.trim_end().to_string();
                            let cut = t.rfind(|c: char| c == ' ' || c == '\n').map(|i| i + 1).unwrap_or(0);
                            value.truncate(cut);
                        } else {
                            value.pop();
                        }
                        changed = true;
                    }
                    0x0D => {
                        if multi && !self.input.ctrl {
                            value.push('\n');
                            changed = true;
                        } else {
                            submitted = true;
                        }
                    }
                    0x1B => self.st.focus = None,
                    0x56 if self.input.ctrl => {
                        if let Some(t) = crate::shelf::clipboard_text() {
                            let t = if multi { t } else { t.lines().next().unwrap_or("").to_string() };
                            value.push_str(&t);
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            if changed {
                self.st.caret_at = Some(Instant::now());
            }
        }
        let rad = if multi { 10.0 } else { (r.bottom - r.top) / 2.0 };
        self.fill(r, rad, th::FIELD);
        self.stroke(r, rad, if focused { fade(th::ACCENT, 0.8) } else if hover { th::RIM } else { th::EDGE }, if focused { 1.5 } else { 1.0 });
        let pad = 12.0;
        let inner = D2D_RECT_F { left: r.left + pad, right: r.right - pad, ..r };
        let empty = value.is_empty();
        let shown = if empty { placeholder.to_string() } else if mask { "•".repeat(value.chars().count()) } else { value.clone() };
        let color = if empty { th::MUTED } else { th::TEXT };
        let blink = focused && self.st.caret_at.is_none_or(|t| (t.elapsed().as_millis() / 530) % 2 == 0);
        if focused {
            self.busy = true;
        }
        if multi {
            self.para(&shown, inner.left, r.top + 9.0, inner.right - inner.left, 13.0, 400, color);
            if blink {
                // Caret after the last character.
                let last = value.rsplit('\n').next().unwrap_or("");
                let lines = self.gfx.wrapped_height(if empty { " " } else { value }, 13.0, 400, inner.right - inner.left);
                let cx = inner.left + if empty { 0.0 } else { self.gfx.text_width(last, 13.0, 400).min(inner.right - inner.left - 2.0) };
                let cy = r.top + 9.0 + (lines - 17.0).max(0.0);
                self.fill(rect(cx, cy + 1.0, 1.5, 16.0), 0.0, th::ACCENT);
            }
        } else {
            self.text(&shown, inner, 13.0, 400, color);
            if blink {
                let tw = if empty { 0.0 } else { self.gfx.text_width(&shown, 13.0, 400) };
                let cx = (inner.left + tw + 1.0).min(inner.right);
                let h = r.bottom - r.top;
                self.fill(rect(cx, r.top + h * 0.25, 1.5, h * 0.5), 0.0, th::ACCENT);
            }
        }
        (changed, submitted)
    }

    // —— Scrolling areas ——

    /// Starts a scrolling area over `r`: what follows is drawn at natural
    /// coordinates, moved by the scroll and clipped to `r`. Call `end_scroll` with
    /// the content's height.
    pub fn begin_scroll(&mut self, key: &str, r: D2D_RECT_F) -> f32 {
        let k = id(key);
        let (mut off, content) = *self.st.scroll.get(&k).unwrap_or(&(0.0, 0.0));
        if inside(&r, self.input.mouse.0, self.input.mouse.1) && self.input.wheel != 0.0 {
            off -= self.input.wheel * 0.9;
        }
        let max = (content - (r.bottom - r.top)).max(0.0);
        off = off.clamp(0.0, max);
        self.st.scroll.insert(k, (off, content));
        unsafe {
            self.dc.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
            self.dc.SetTransform(&(Matrix3x2::translation(0.0, -off) * self.base));
        }
        self.oy = off;
        self.clip = Some(r);
        off
    }

    pub fn end_scroll(&mut self, key: &str, content_h: f32) {
        let k = id(key);
        let r = self.clip.take();
        let off = self.oy;
        self.oy = 0.0;
        unsafe {
            self.dc.SetTransform(&self.base);
            self.dc.PopAxisAlignedClip();
        }
        self.st.scroll.insert(k, (off, content_h));
        // A thin scroll thumb while there is more to see.
        if let Some(r) = r {
            let view = r.bottom - r.top;
            if content_h > view + 1.0 {
                let th_h = (view * view / content_h).max(28.0);
                let y = r.top + (view - th_h) * (off / (content_h - view));
                self.fill(rect(r.right - 5.0, y, 3.0, th_h), 1.5, (255, 255, 255, 0.18));
            }
        }
    }

    /// Scrolls an area back to the top.
    pub fn scroll_top(&mut self, key: &str) {
        self.st.scroll.remove(&id(key));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    #[test]
    fn old_pictures_go_first() {
        let used: HashMap<String, u64> = [("a", 1), ("b", 9), ("c", 3), ("d", 9)].into_iter().map(|(u, f)| (u.to_string(), f)).collect();
        assert_eq!(super::too_many(&used, 9, 3), ["a"]);
        assert!(super::too_many(&used, 9, 4).is_empty());
        // what is on the screen stays, however many there are
        assert_eq!(super::too_many(&used, 9, 0).len(), 2);
    }
}
