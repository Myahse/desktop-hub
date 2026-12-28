//! Words on the wing: the letters of a text swirl off the page into Momo, and the better ones
//! fly back to their places. A see-through window over the text that lets every click through,
//! there only for those two seconds; and the ring he draws around a line he found.

use crate::anim::Frame;
use crate::draw::{Canvas, Place};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn proc_(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

/// A see-through window of this size that nothing can touch.
struct Sheet {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    was: HGDIOBJ,
    bits: *mut u32,
    at: (i32, i32),
    c: Canvas,
}

impl Sheet {
    fn new(r: RECT) -> Option<Sheet> {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 1 || h < 1 || w as i64 * h as i64 > 40_000_000 {
            return None;
        }
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            let class = w!("MomoLetters");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst, lpszClassName: class, ..Default::default() });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let was = SelectObject(dc, dib.into());
            let s = Sheet { hwnd: CreateWindowExW(ex, class, w!("Momo"), WS_POPUP, r.left, r.top, w, h, None, None, Some(inst), None).unwrap_or_default(), dc, dib, was, bits: bits as *mut u32, at: (r.left, r.top), c: Canvas::new(w as usize, h as usize) };
            if s.hwnd.0.is_null() {
                return None;
            }
            s.put();
            let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
            Some(s)
        }
    }

    fn put(&self) {
        unsafe {
            std::ptr::copy_nonoverlapping(self.c.px.as_ptr(), self.bits, self.c.px.len());
            let pos = POINT { x: self.at.0, y: self.at.1 };
            let size = SIZE { cx: self.c.w as i32, cy: self.c.h as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&pos), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    /// Colour (not multiplied) laid over it.
    fn mix(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.c.w as i32 || y >= self.c.h as i32 || a <= 0.0 {
            return;
        }
        let d = &mut self.c.px[y as usize * self.c.w + x as usize];
        let k = 1.0 - a;
        let f = |sh: u32, v: f32| ((*d >> sh & 255) as f32 * k + v * a).clamp(0.0, 255.0) as u32;
        *d = f(24, 255.0) << 24 | f(16, c[0]) << 16 | f(8, c[1]) << 8 | f(0, c[2]);
    }

    fn glow(&mut self, x: f32, y: f32, r: f32, a: f32) {
        for yy in (y - r) as i32..=(y + r) as i32 {
            for xx in (x - r) as i32..=(x + r) as i32 {
                let d = ((xx as f32 - x).powi(2) + (yy as f32 - y).powi(2)).sqrt() / r;
                if d < 1.0 {
                    let k = (1.0 - d) * (1.0 - d);
                    self.mix(xx, yy, [255.0, 128.0 + 70.0 * k, 40.0 + 50.0 * k], a * k);
                }
            }
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.was);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct Word {
    f: Frame,
    /// its place on the sheet
    at: (f32, f32),
    delay: f32,
    turn: f32,
}

pub struct Flight {
    s: Sheet,
    area: RECT,
    /// the paper under each line
    paper: Vec<(RECT, u32)>,
    words: Vec<Word>,
    t0: Instant,
    back: bool,
    momo: (f32, f32),
    /// the paper around them
    wide: Option<(RECT, u32)>,
}

const FLY: f32 = 0.8;
const SPREAD: f32 = 0.9;

fn hull(v: &[RECT]) -> RECT {
    v.iter().fold(v[0], |a, r| RECT { left: a.left.min(r.left), top: a.top.min(r.top), right: a.right.max(r.right), bottom: a.bottom.max(r.bottom) })
}

/// The words in this picture of a line: its paper's colour, and each word cut out of it.
fn cut(px: &[u32], w: usize, l: (usize, usize, usize, usize)) -> (u32, Vec<(Frame, usize, usize)>) {
    let (x0, y0, x1, y1) = l;
    let mut count = std::collections::HashMap::new();
    for y in y0..y1 {
        for x in x0..x1 {
            count.entry(px[y * w + x] & 0xf8f8f8).or_insert((0u32, px[y * w + x])).0 += 1;
        }
    }
    let paper = count.values().max_by_key(|c| c.0).map(|c| c.1).unwrap_or(0xffff_ffff);
    let c = |p: u32| [(p >> 16 & 255) as i32, (p >> 8 & 255) as i32, (p & 255) as i32];
    let b = c(paper);
    let ink = |x: usize, y: usize| {
        let q = c(px[y * w + x]);
        (0..3).map(|i| (q[i] - b[i]).abs()).max().unwrap()
    };
    let full: Vec<bool> = (x0..x1).map(|x| (y0..y1).any(|y| ink(x, y) > 40)).collect();
    let gap = ((y1 - y0) as f32 * 0.2).max(3.0) as usize;
    let mut out = vec![];
    let (mut from, mut empty) = (None, 0);
    for i in 0..=full.len() {
        let on = full.get(i).copied().unwrap_or(false);
        if on {
            from.get_or_insert(i);
            empty = 0;
        } else if let Some(f) = from {
            empty += 1;
            if empty > gap || i == full.len() {
                let (a, z) = (x0 + f, x0 + i + 1 - empty);
                let (fw, fh) = (z - a, y1 - y0);
                let mut o = vec![0u32; fw * fh];
                for y in 0..fh {
                    for x in 0..fw {
                        let d = ink(a + x, y0 + y).min(255) as u32;
                        if d > 14 {
                            // (as strong as it stands out from the paper)
                            let al = (d * 2).min(255);
                            let q = c(px[(y0 + y) * w + a + x]);
                            let m = |v: i32| v as u32 * al / 255;
                            o[y * fw + x] = al << 24 | m(q[0]) << 16 | m(q[1]) << 8 | m(q[2]);
                        }
                    }
                }
                out.push((Frame { w: fw, h: fh, px: o }, a, y0));
                from = None;
            }
        }
    }
    (paper, out)
}

/// Some apps only say where the whole box is: its lines are found by looking.
fn split(r: &RECT) -> Vec<RECT> {
    // (what hangs over the edge of the screen can't be seen)
    let m = unsafe {
        let mon = MonitorFromRect(r, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        mi.rcMonitor
    };
    let r = &RECT { left: r.left.max(m.left), top: r.top.max(m.top), right: r.right.min(m.right), bottom: r.bottom.min(m.bottom) };
    let (w, h) = (r.right - r.left - 8, r.bottom - r.top - 8);
    if r.bottom - r.top < 64 || w < 20 {
        return vec![*r];
    }
    let Some(px) = crate::glass::screen(r.left + 4, r.top + 4, w, h, w, h) else { return vec![] };
    let mut count = std::collections::HashMap::new();
    for p in px.iter().step_by(7) {
        count.entry(p & 0xf0f0f0).or_insert((0u32, *p)).0 += 1;
    }
    let paper = count.values().max_by_key(|c| c.0).map(|c| c.1).unwrap_or(0);
    let ink = |p: u32| [16, 8, 0].iter().map(|s| ((p >> s & 255) as i32 - (paper >> s & 255) as i32).abs()).max().unwrap() > 60;
    // (nor is a frame or a scroll bar)
    let bar: Vec<bool> = (0..w).map(|x| (0..h).step_by(5).filter(|y| ink(px[(y * w + x) as usize])).count() as i32 > h / 5 / 2).collect();
    let rows: Vec<Option<(i32, i32)>> = (0..h)
        .map(|y| {
            let row = &px[(y * w) as usize..((y + 1) * w) as usize];
            let on = |x: &usize| !bar[*x] && ink(row[*x]);
            let n = (0..w as usize).filter(on).count() as i32;
            // (a drawn line is no writing)
            (n > 0 && n < w * 7 / 10).then(|| ((0..w as usize).find(on).unwrap() as i32, (0..w as usize).rev().find(on).unwrap() as i32))
        })
        .collect();
    let mut out: Vec<RECT> = vec![];
    let mut y = 0;
    while y < h {
        let Some(mut x) = rows[y as usize] else {
            y += 1;
            continue;
        };
        let top = y;
        while y < h {
            let Some(n) = rows[y as usize] else { break };
            x = (x.0.min(n.0), x.1.max(n.1));
            y += 1;
        }
        // (the dot of an i belongs to the line below it)
        let q = RECT { left: r.left + 3 + x.0, top: r.top + 3 + top, right: r.left + 6 + x.1, bottom: r.top + 5 + y };
        match out.last_mut() {
            Some(l) if q.top - l.bottom < 3 && (l.bottom - l.top < 9 || q.bottom - q.top < 9) => *l = hull(&[*l, q]),
            _ => out.push(q),
        }
    }
    out.retain(|l| l.bottom - l.top > 6 && l.bottom - l.top < 160);
    out
}

/// The empty paper around these lines, as far as it reaches: the longer new text and the blue of
/// a selection stay under the sheet too.
fn margin(lines: &[RECT]) -> Option<(RECT, u32)> {
    let a = hull(lines);
    let high = lines.iter().map(|l| l.bottom - l.top).max().unwrap_or(20);
    let (left, right, down) = (10, 260, high * 5);
    let (w, h) = (a.right - a.left + left + right, a.bottom - a.top + 8 + down);
    let px = crate::glass::screen(a.left - left, a.top - 8, w, h, w, h)?;
    let at = |x: i32, y: i32| px[(y * w + x) as usize] & 0xffffff;
    let paper = at(left + a.right - a.left + 1, 8 + (a.bottom - a.top) / 2);
    let same = |p: u32| [16, 8, 0].iter().all(|s| ((p >> s & 255) as i32 - (paper >> s & 255) as i32).abs() < 6);
    let (x0, y1) = (left, 8 + a.bottom - a.top);
    let mut x1 = left + a.right - a.left;
    while x1 < w && (8..y1).step_by(3).all(|y| same(at(x1, y))) {
        x1 += 1;
    }
    let mut y = y1;
    while y < h && (x0..x1).step_by(3).all(|x| same(at(x, y))) {
        y += 1;
    }
    let mut l = x0;
    while l > 0 && (8..y1).step_by(3).all(|y| same(at(l - 1, y))) {
        l -= 1;
    }
    let mut t = 8;
    while t > 0 && (x0..x1).step_by(3).all(|x| same(at(x, t - 1))) {
        t -= 1;
    }
    (x1 > left + a.right - a.left).then_some((RECT { left: a.left - left + l, top: a.top - 8 + t, right: a.left - left + x1, bottom: a.top - 8 + y }, paper))
}

impl Flight {
    /// The words on these lines leave for him.
    pub fn away(lines: &[RECT], momo: (f32, f32)) -> Option<Flight> {
        let debug = std::env::var_os("MOMO_DEBUG").is_some();
        if debug {
            eprintln!("[momo] lines {:?} -> {:?}", lines, lines.iter().flat_map(split).collect::<Vec<_>>());
        }
        let lines: Vec<RECT> = lines.iter().flat_map(split).collect();
        if lines.is_empty() {
            return None;
        }
        unsafe {
            let mon = MonitorFromPoint(POINT { x: lines[0].left, y: lines[0].top }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let m = mi.rcMonitor;
            let clip = |r: &RECT| RECT { left: r.left.max(m.left), top: r.top.max(m.top), right: r.right.min(m.right), bottom: r.bottom.min(m.bottom) };
            let lines: Vec<RECT> = lines.iter().map(clip).filter(|r| r.right - r.left > 6 && r.bottom - r.top > 6).collect();
            if lines.is_empty() {
                return None;
            }
            let area = hull(&lines);
            // room for the way to him and the swirl
            let all = hull(&[area, RECT { left: momo.0 as i32 - 90, top: momo.1 as i32 - 90, right: momo.0 as i32 + 90, bottom: momo.1 as i32 + 40 }]);
            let all = RECT { left: all.left - 120, top: all.top - 120, right: all.right + 120, bottom: all.bottom + 20 };
            let all = RECT { left: all.left.max(m.left), top: all.top.max(m.top), right: all.right.min(m.right), bottom: all.bottom.min(m.bottom) };
            let wide = margin(&lines);
            let all = wide.as_ref().map_or(all, |w| hull(&[all, w.0]));
            let all = RECT { left: all.left.max(m.left), top: all.top.max(m.top), right: all.right.min(m.right), bottom: all.bottom.min(m.bottom) };
            let sheet = Sheet::new(all);
            if debug {
                eprintln!("[momo] lines on {all:?}: {}", sheet.is_some());
            }
            let mut f = Flight { s: sheet?, area, paper: vec![], words: vec![], t0: Instant::now(), back: false, momo, wide };
            f.take(&lines);
            (!f.words.is_empty()).then_some(f)
        }
    }

    /// What stands on these lines now becomes the words that fly.
    fn take(&mut self, lines: &[RECT]) {
        let a = hull(lines);
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        let Some(px) = crate::glass::screen(a.left, a.top, w, h, w, h) else { return };
        self.words.clear();
        for r in lines {
            let l = ((r.left - a.left) as usize, (r.top - a.top) as usize, (r.right - a.left) as usize, (r.bottom - a.top) as usize);
            let (paper, words) = cut(&px, w as usize, l);
            self.paper.push((*r, paper));
            for (f, x, y) in words {
                let n = self.words.len() as f32;
                self.words.push(Word { f, at: ((a.left - self.s.at.0) as f32 + x as f32, (a.top - self.s.at.1) as f32 + y as f32), delay: 0.0, turn: if n % 2.0 == 0.0 { 1.0 } else { -1.0 } });
            }
        }
        let n = self.words.len().max(1) as f32;
        for (i, w) in self.words.iter_mut().enumerate() {
            w.delay = SPREAD * i as f32 / n;
        }
    }

    /// The new text is there, under the sheet: its words come flying to these lines.
    pub fn home(&mut self, lines: &[RECT]) -> bool {
        unsafe {
            // (looked at without the sheet in the picture)
            if SetWindowDisplayAffinity(self.s.hwnd, WDA_EXCLUDEFROMCAPTURE).is_err() {
                return false;
            }
            let _ = windows::Win32::Graphics::Dwm::DwmFlush();
            let _ = windows::Win32::Graphics::Dwm::DwmFlush();
            let lines: Vec<RECT> = lines.iter().flat_map(split).filter(|r| r.bottom > self.area.top - 400 && r.top < self.area.bottom + 400).collect();
            self.words.clear();
            if !lines.is_empty() {
                self.paper.clear();
                self.take(&lines);
            }
            let _ = SetWindowDisplayAffinity(self.s.hwnd, WDA_NONE);
        }
        self.back = true;
        self.t0 = Instant::now();
        !self.words.is_empty()
    }

    /// All of them have arrived.
    pub fn there(&self) -> bool {
        self.t0.elapsed().as_secs_f32() > FLY + SPREAD
    }

    pub fn draw(&mut self, momo: (f32, f32)) {
        self.momo = momo;
        let t = self.t0.elapsed().as_secs_f32();
        self.s.c.clear();
        // plain paper where the words were
        for (r, p) in self.wide.iter().chain(&self.paper).cloned().collect::<Vec<_>>() {
            let (x0, y0) = ((r.left - self.s.at.0).max(0) as usize, (r.top - self.s.at.1).max(0) as usize);
            let (x1, y1) = (((r.right - self.s.at.0).max(0) as usize).min(self.s.c.w), ((r.bottom - self.s.at.1).max(0) as usize).min(self.s.c.h));
            for y in y0..y1 {
                self.s.c.px[y * self.s.c.w + x0.min(x1)..y * self.s.c.w + x1].fill(p | 0xff00_0000);
            }
        }
        let him = (momo.0 - self.s.at.0 as f32, momo.1 - self.s.at.1 as f32);
        let words = std::mem::take(&mut self.words);
        for w in &words {
            let k = ((t - w.delay) / FLY).clamp(0.0, 1.0);
            let k = if self.back { 1.0 - k } else { k };
            // 0: on the page, 1: with him
            if k >= 1.0 {
                continue;
            }
            let home = (w.at.0 + w.f.w as f32 / 2.0, w.at.1 + w.f.h as f32 / 2.0);
            let way = |k: f32| {
                let e = k * k * (3.0 - 2.0 * k);
                let (dx, dy) = (him.0 - home.0, him.1 - home.1);
                let far = (dx * dx + dy * dy).sqrt().max(1.0);
                let side = (e * std::f32::consts::PI).sin() * (far * 0.22).min(150.0) * w.turn;
                let curl = (e * 9.0).sin() * 16.0 * (e * std::f32::consts::PI).sin();
                (home.0 + dx * e - dy / far * (side + curl), home.1 + dy * e + dx / far * (side + curl))
            };
            if k > 0.0 {
                for i in 1..12 {
                    let q = k - i as f32 * 0.013 * if self.back { -1.0 } else { 1.0 };
                    if (0.0..1.0).contains(&q) {
                        let p = way(q);
                        self.s.glow(p.0, p.1, 13.0 - i as f32 * 1.1, 0.95 * (1.0 - i as f32 / 12.0));
                    }
                }
            }
            let p = way(k);
            let s = 1.0 - 0.72 * k * k;
            self.s.c.draw(&w.f, &Place { pivot: (w.f.w as f32 / 2.0, w.f.h as f32 / 2.0), at: p, sx: s, sy: s, rot: if k > 0.0 { (k * 7.0).sin() * 0.5 * w.turn } else { 0.0 }, nearest: k <= 0.0 });
        }
        self.words = words;
        self.s.put();
    }
}

/// A ring drawn around the lines he found, for a few seconds.
pub struct Ring {
    s: Sheet,
    t0: Instant,
    secs: f32,
    done: bool,
}

impl Ring {
    pub fn new(lines: &[RECT], secs: f32) -> Option<Ring> {
        let r = hull(lines.get(..lines.len().min(4)).filter(|l| !l.is_empty())?);
        Some(Ring { s: Sheet::new(RECT { left: r.left - 26, top: r.top - 18, right: r.right + 26, bottom: r.bottom + 18 })?, t0: Instant::now(), secs, done: false })
    }

    pub fn over(&self) -> bool {
        self.t0.elapsed().as_secs_f32() > self.secs
    }

    pub fn draw(&mut self) {
        let t = self.t0.elapsed().as_secs_f32();
        let grow = (t / 0.55).min(1.0);
        if grow >= 1.0 && self.done && t < self.secs - 0.3 {
            return;
        }
        self.done = grow >= 1.0;
        let fade = ((self.secs - t) / 0.3).clamp(0.0, 1.0);
        self.s.c.clear();
        let (w, h) = (self.s.c.w as f32, self.s.c.h as f32);
        let n = ((w + h) * 1.6) as i32;
        let mut last: Option<(f32, f32)> = None;
        // drawn by hand: once round and a little more, never quite the same
        for i in 0..(n as f32 * grow * 1.06) as i32 {
            let a = i as f32 / n as f32 * std::f32::consts::TAU - 2.2;
            let wob = 1.0 + 0.012 * (a * 3.0).sin() - 0.03 * (i as f32 / n as f32 - 0.5);
            // (between a box and an oval)
            let f = |v: f32| v.signum() * v.abs().powf(0.62);
            let (x, y) = (w / 2.0 + f(a.cos()) * (w / 2.0 - 7.0) * wob, h / 2.0 + f(a.sin()) * (h / 2.0 - 7.0) * wob);
            // (no holes where the curve runs fast)
            let from = last.replace((x, y)).unwrap_or((x, y));
            let steps = (((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt() / 1.2).ceil().max(1.0);
            for j in 1..=steps as i32 {
            let (x, y) = (from.0 + (x - from.0) * j as f32 / steps, from.1 + (y - from.1) * j as f32 / steps);
            for yy in (y - 3.0) as i32..=(y + 3.0) as i32 {
                for xx in (x - 3.0) as i32..=(x + 3.0) as i32 {
                    let d = ((xx as f32 + 0.5 - x).powi(2) + (yy as f32 + 0.5 - y).powi(2)).sqrt();
                    let c = (2.4 - d).clamp(0.0, 1.0) * 0.5;
                    self.s.mix(xx, yy, [240.0, 116.0, 58.0], c * fade);
                }
            }
            }
        }
        self.s.put();
    }
}

/// What he can draw.
pub const SHAPES: [&str; 5] = ["heart", "star", "flower", "sun", "house"];

/// Its lines in a square of -1..1, y down.
fn strokes(shape: &str) -> Vec<Vec<(f32, f32)>> {
    use std::f32::consts::TAU;
    let circle = |cx: f32, cy: f32, r: f32| (0..=36).map(|i| { let a = i as f32 / 36.0 * TAU; (cx + r * a.cos(), cy + r * a.sin()) }).collect::<Vec<_>>();
    match shape {
        "star" => vec![(0..=5).map(|i| { let a = i as f32 * TAU * 0.4 - TAU / 4.0; (0.9 * a.cos(), 0.9 * a.sin()) }).collect()],
        "flower" => {
            let petals = (0..=120).map(|i| { let a = i as f32 / 120.0 * TAU; let r = 0.36 + 0.17 * (a * 6.0).cos(); (r * a.cos(), -0.38 + r * a.sin()) }).collect();
            vec![circle(0.0, -0.38, 0.13), petals, vec![(0.0, 0.16), (0.05, 0.5), (0.0, 0.95)], vec![(0.03, 0.65), (0.25, 0.42), (0.42, 0.45), (0.28, 0.62), (0.03, 0.68)]]
        }
        "sun" => {
            let mut v = vec![circle(0.0, 0.0, 0.42)];
            v.extend((0..8).map(|i| { let a = i as f32 / 8.0 * TAU; vec![(0.58 * a.cos(), 0.58 * a.sin()), (0.88 * a.cos(), 0.88 * a.sin())] }));
            v.extend([vec![(-0.15, -0.1), (-0.15, -0.02)], vec![(0.15, -0.1), (0.15, -0.02)], vec![(-0.17, 0.13), (0.0, 0.22), (0.17, 0.13)]]);
            v
        }
        "house" => vec![vec![(-0.6, -0.1), (-0.6, 0.8), (0.6, 0.8), (0.6, -0.1)], vec![(-0.8, 0.05), (0.0, -0.75), (0.8, 0.05)], vec![(-0.15, 0.8), (-0.15, 0.35), (0.15, 0.35), (0.15, 0.8)]],
        _ => vec![(0..=60).map(|i| { let t = i as f32 / 60.0 * TAU; (t.sin().powi(3) * 0.92, -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 17.0) }).collect()],
    }
}

/// A little drawing of his on the desktop, line by line. It fades away by itself.
pub struct Doodle {
    s: Sheet,
    /// every point of it, in the order he draws
    dots: Vec<(f32, f32)>,
    drawn: usize,
    pub shape: &'static str,
    t0: Instant,
}

impl Doodle {
    pub fn new(shape: &'static str, mid: (f32, f32), size: f32, wa: RECT) -> Option<Doodle> {
        let n = size as i32;
        let left = (mid.0 as i32 - n / 2).clamp(wa.left, (wa.right - n).max(wa.left));
        let top = (mid.1 as i32 - n / 2).clamp(wa.top, (wa.bottom - n).max(wa.top));
        let half = size / 2.0;
        let mut dots = vec![];
        for line in strokes(shape) {
            for p in line.windows(2) {
                let (a, b) = (p[0], p[1]);
                let long = ((b.0 - a.0).hypot(b.1 - a.1) * half).ceil().max(1.0);
                for i in 0..long as i32 {
                    let k = i as f32 / long;
                    let (x, y) = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                    // (a paw, not a ruler)
                    let w = 0.014 * ((x * 7.0 + y * 3.0).sin() + (y * 9.0).cos());
                    dots.push((half + (x * 0.9 + w) * half, half + (y * 0.9 + w) * half));
                }
            }
        }
        Some(Doodle { s: Sheet::new(RECT { left, top, right: left + n, bottom: top + n })?, dots, drawn: 0, shape, t0: Instant::now() })
    }

    pub fn over(&self) -> bool {
        self.t0.elapsed().as_secs_f32() > 9.0
    }

    pub fn draw(&mut self) {
        let t = self.t0.elapsed().as_secs_f32();
        let upto = ((((t - 0.8) / 2.4).clamp(0.0, 1.0)) * self.dots.len() as f32) as usize;
        let fade = (9.0 - t).clamp(0.0, 1.0);
        if upto == self.drawn && fade >= 1.0 {
            return;
        }
        // (only what is new; the whole of it when it fades)
        let from = if fade < 1.0 { self.s.c.clear(); 0 } else { self.drawn };
        let c = match self.shape { "star" | "sun" => [255.0, 196.0, 60.0], "flower" => [246.0, 130.0, 190.0], "house" => [110.0, 180.0, 250.0], _ => [244.0, 86.0, 92.0] };
        let r = (self.s.c.w as f32 / 46.0).max(2.5);
        for i in from..upto {
            let (x, y) = self.dots[i];
            for yy in (y - r - 1.0) as i32..=(y + r + 1.0) as i32 {
                for xx in (x - r - 1.0) as i32..=(x + r + 1.0) as i32 {
                    let d = (xx as f32 + 0.5 - x).hypot(yy as f32 + 0.5 - y);
                    self.s.mix(xx, yy, c, (r - d).clamp(0.0, 1.0) * 0.6 * fade);
                }
            }
        }
        self.drawn = upto;
        self.s.put();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_stay_on_their_sheet() {
        for s in SHAPES {
            let v = strokes(s);
            assert!(!v.is_empty() && v.iter().flatten().all(|p| p.0.abs() <= 1.02 && p.1.abs() <= 1.02), "{s}");
        }
    }
}
