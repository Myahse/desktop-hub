//! Snips pinned to the screen: each stays in front of everything where you cut it, until you close
//! it. Drag to move, the wheel for its size, right-click for more. One small window each, drawn only
//! when something about it changes.

use crate::anim::Frame;
use crate::crafts::{pack, save, Pic};
use crate::draw::{Canvas, Place};
use crate::glass::surface;
use crate::wheel::Wheel;
use std::cell::RefCell;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "MomoPin";

#[derive(Clone, Copy, PartialEq)]
enum Did {
    Down(i32, i32),
    Move,
    Up(i32, i32),
    Wheel(i32),
    /// the mouse was taken away while you dragged
    Lost,
    Left,
    Menu,
}

thread_local! {
    static DID: RefCell<Vec<(isize, Did)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp.0 & 0xffff) as i16 as i32, (lp.0 >> 16 & 0xffff) as i16 as i32);
    let did = |d| DID.with(|q| q.borrow_mut().push((h.0 as isize, d)));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            SetCapture(h);
            did(Did::Down(x, y));
        }
        WM_LBUTTONUP => {
            did(Did::Up(x, y));
            let _ = ReleaseCapture();
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            did(Did::Move);
        }
        WM_CAPTURECHANGED => did(Did::Lost),
        // WM_MOUSELEAVE
        0x02A3 => did(Did::Left),
        WM_MOUSEWHEEL => did(Did::Wheel((wp.0 >> 16) as i16 as i32)),
        WM_RBUTTONUP => did(Did::Menu),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

struct Pin {
    hwnd: HWND,
    pic: Frame,
    /// no see-through corner: it gets a thin edge
    whole: bool,
    /// its size (1: as it was taken), and the middle of it on the screen
    k: f32,
    mid: (f32, f32),
    over: bool,
    /// you drag it: the pointer, from its middle
    grab: Option<(f32, f32)>,
}

impl Drop for Pin {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn dpi() -> f32 {
    unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0 }
}

/// The little cross: its middle from the right and top edge, and its size.
const CROSS: (f32, f32) = (18.0, 11.0);

fn size(f: &Frame, k: f32) -> (i32, i32) {
    (((f.w as f32 * k).round() as i32).max(1), ((f.h as f32 * k).round() as i32).max(1))
}

/// How big it may get: from a small stamp to three times what it was.
fn zoomed(f: &Frame, k: f32, clicks: f32) -> f32 {
    let long = f.w.max(f.h) as f32;
    (k * 1.1f32.powf(clicks)).clamp((60.0 / long).min(1.0), (3.0f32).min(4000.0 / long).max(0.05))
}

fn drawn(f: &Frame, k: f32, whole: bool, over: bool, dpi: f32) -> Canvas {
    let (w, h) = size(f, k);
    let mut c = Canvas::new(w as usize, h as usize);
    if (w as usize, h as usize) == (f.w, f.h) {
        c.px.copy_from_slice(&f.px);
    } else {
        c.draw(f, &Place { pivot: (0.0, 0.0), at: (0.0, 0.0), sx: w as f32 / f.w as f32, sy: h as f32 / f.h as f32, rot: 0.0, nearest: false });
    }
    if whole {
        // a thin light edge, so that it stands off what is behind
        for y in 0..h {
            for x in 0..w {
                if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    let p = &mut c.px[(y * w + x) as usize];
                    *p = crate::draw::over(0x7878_7878, *p);
                }
            }
        }
    }
    if over {
        let (cx, cy, r) = (w as f32 - CROSS.0 * dpi, CROSS.0 * dpi, CROSS.1 * dpi);
        for y in 0..((cy + r + 2.0) as i32).min(h) {
            for x in ((cx - r - 2.0) as i32).max(0)..w {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let disc = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                if disc <= 0.0 {
                    continue;
                }
                let arm = if dx.abs().max(dy.abs()) < r * 0.4 { (0.95 * dpi + 0.5 - (dx - dy).abs().min((dx + dy).abs()) * 0.707).clamp(0.0, 1.0) } else { 0.0 };
                let a = (disc * (arm + (1.0 - arm) * 0.72) * 255.0) as u32;
                let v = (disc * (arm * 255.0 + (1.0 - arm) * 0.72 * 32.0)) as u32;
                let p = &mut c.px[(y * w + x) as usize];
                *p = crate::draw::over(a << 24 | v << 16 | v << 8 | v, *p);
            }
        }
    }
    c
}

/// As a picture that is not multiplied with how see-through it is.
fn straight(f: &Frame) -> Pic {
    let px = f
        .px
        .iter()
        .flat_map(|p| {
            let a = p >> 24;
            let v = |s: u32| if a == 0 { 0 } else { ((p >> s & 255) * 255 / a).min(255) as u8 };
            [v(0), v(8), v(16), a as u8]
        })
        .collect();
    Pic { w: f.w as u32, h: f.h as u32, px }
}

impl Pin {
    fn new(pic: Frame, at: RECT) -> Option<Pin> {
        let whole = [0, pic.w - 1, pic.px.len() - pic.w, pic.px.len() - 1].iter().all(|i| pic.px[*i] >> 24 == 255);
        let mid = ((at.left + at.right) as f32 / 2.0, (at.top + at.bottom) as f32 / 2.0);
        unsafe {
            // as big as it was on the screen, but never most of it
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: mid.0 as i32, y: mid.1 as i32 }, MONITOR_DEFAULTTONEAREST), &mut mi);
            let m = mi.rcMonitor;
            let most = ((m.right - m.left) as f32 * 0.6 / pic.w as f32).min((m.bottom - m.top) as f32 * 0.6 / pic.h as f32);
            let k = ((at.right - at.left) as f32 / pic.w as f32).min(most);
            let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst, lpszClassName: w!("MomoPin"), hCursor: LoadCursorW(None, IDC_SIZEALL).unwrap_or_default(), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("MomoPin"), w!("Momo"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None).ok()?;
            let p = Pin { hwnd, pic, whole, k, mid, over: false, grab: None };
            p.put();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(p)
        }
    }

    fn corner(&self) -> (i32, i32) {
        let (w, h) = size(&self.pic, self.k);
        ((self.mid.0 - w as f32 / 2.0).round() as i32, (self.mid.1 - h as f32 / 2.0).round() as i32)
    }

    fn put(&self) {
        let c = drawn(&self.pic, self.k, self.whole, self.over, dpi());
        let (w, h) = (c.w as i32, c.h as i32);
        let at = self.corner();
        unsafe {
            let Some((dc, dib, was, bits)) = surface(w, h) else { return };
            std::ptr::copy_nonoverlapping(c.px.as_ptr(), bits, c.px.len());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&POINT { x: at.0, y: at.1 }), Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            // (Windows keeps its own copy)
            SelectObject(dc, was);
            let _ = DeleteObject(dib.into());
            let _ = DeleteDC(dc);
        }
    }

    fn on_cross(&self, x: i32, y: i32) -> bool {
        let (w, _) = size(&self.pic, self.k);
        let d = dpi();
        ((x as f32 - w as f32 + CROSS.0 * d).powi(2) + (y as f32 - CROSS.0 * d).powi(2)).sqrt() <= CROSS.1 * d + 2.0
    }
}

pub struct Pins {
    all: Vec<Pin>,
    coming: Vec<(Receiver<Option<Frame>>, RECT)>,
    hidden: bool,
    told: (Sender<String>, Receiver<String>),
    /// what a right-click on one opened, and on which
    wheel: Option<(isize, Wheel)>,
}

impl Pins {
    pub fn new() -> Pins {
        Pins { all: vec![], coming: vec![], hidden: false, told: channel(), wheel: None }
    }

    /// This picture, where it was cut. (The file is read at once: it may go afterwards.)
    pub fn add(&mut self, p: &Path, at: RECT) {
        let Ok(b) = std::fs::read(p) else { return };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let f = image::load_from_memory(&b).ok().map(|i| {
                let i = i.to_rgba8();
                let px = i.pixels().map(|c| { let (a, m) = (c[3] as u32, |v: u8| v as u32 * c[3] as u32 / 255); a << 24 | m(c[0]) << 16 | m(c[1]) << 8 | m(c[2]) }).collect();
                Frame { w: i.width() as usize, h: i.height() as usize, px }
            });
            let _ = tx.send(f);
        });
        self.coming.push((rx, at));
    }

    /// The wheel of one closes.
    pub fn fold(&mut self) {
        if let Some((_, w)) = &mut self.wheel {
            w.leave();
        }
    }

    /// Every frame. `hide`: a game fills the screen. Some text: he has something to say.
    pub fn tick(&mut self, hide: bool, fr: bool) -> Option<String> {
        let all = &mut self.all;
        self.coming.retain(|(rx, at)| match rx.try_recv() {
            Ok(f) => {
                all.extend(f.and_then(|f| Pin::new(f, *at)));
                self.hidden = false;
                false
            }
            Err(e) => e == std::sync::mpsc::TryRecvError::Empty,
        });
        if hide != self.hidden {
            self.hidden = hide;
            for p in &mut self.all {
                p.grab = None;
                unsafe {
                    let _ = ShowWindow(p.hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
            }
        }
        let mut shut: Vec<isize> = vec![];
        for (h, d) in DID.with(|q| std::mem::take(&mut *q.borrow_mut())) {
            let Some(p) = self.all.iter_mut().find(|p| p.hwnd.0 as isize == h) else { continue };
            let mut at = POINT::default();
            let _ = unsafe { GetCursorPos(&mut at) };
            let at = (at.x as f32, at.y as f32);
            match d {
                Did::Lost => p.grab = None,
                Did::Down(x, y) if !p.on_cross(x, y) => p.grab = Some((p.mid.0 - at.0, p.mid.1 - at.1)),
                Did::Up(x, y) => {
                    if p.grab.take().is_none() && p.on_cross(x, y) {
                        shut.push(h);
                    }
                }
                Did::Move => {
                    if !p.over {
                        p.over = true;
                        p.put();
                    }
                    if let Some(g) = p.grab {
                        p.mid = (at.0 + g.0, at.1 + g.1);
                        let c = p.corner();
                        unsafe {
                            let _ = SetWindowPos(p.hwnd, None, c.0, c.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                        }
                    }
                }
                Did::Wheel(n) => {
                    let k = zoomed(&p.pic, p.k, n as f32 / 120.0);
                    if k != p.k {
                        p.k = k;
                        p.put();
                    }
                }
                Did::Left if p.grab.is_none() && p.over => {
                    p.over = false;
                    p.put();
                }
                Did::Menu => match &mut self.wheel {
                    Some((_, w)) => w.leave(),
                    None => self.wheel = Wheel::new(crate::wheel::pin(), at).map(|w| (h, w)),
                },
                _ => {}
            }
        }
        if let Some((h, w)) = &mut self.wheel {
            let h = *h;
            let p = self.all.iter().find(|p| p.hwnd.0 as isize == h);
            if hide || p.is_none() {
                w.leave();
            }
            let chosen = w.tick();
            if w.gone() {
                self.wheel = None;
            }
            if let Some((c, p)) = chosen.zip(p) {
                match c {
                    1 => {
                        let pic = straight(&p.pic);
                        std::thread::spawn(move || {
                            com();
                            if let Ok(png) = pack(&pic, None) {
                                crate::paste::put_picture(&pic, &png);
                            }
                        });
                    }
                    2 => {
                        let (pic, tx) = (straight(&p.pic), self.told.0.clone());
                        std::thread::spawn(move || {
                            com();
                            let ok = pack(&pic, None).is_ok_and(|b| crate::snip::keep_as().is_some_and(|to| save(&to, &b).is_ok()));
                            let _ = tx.send(match (ok, fr) {
                                (true, false) => "Saved with your screenshots!",
                                (true, true) => "Enregistré avec tes captures d'écran !",
                                (false, false) => "I couldn't save it. Is your disk full?",
                                (false, true) => "Je n'ai pas pu l'enregistrer. Ton disque est plein ?",
                            }.into());
                        });
                    }
                    3 => shut.push(h),
                    _ => {}
                }
            }
        }
        self.all.retain(|p| !shut.contains(&(p.hwnd.0 as isize)));
        self.told.1.try_recv().ok()
    }
}

fn com() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(w: usize, h: usize) -> Frame {
        Frame { w, h, px: vec![0xff20_4060; w * h] }
    }

    #[test]
    fn grows_and_shrinks_within_reason() {
        let f = plain(400, 200);
        let mut k = 1.0;
        (0..60).for_each(|_| k = zoomed(&f, k, 1.0));
        assert!((k - 3.0).abs() < 1e-3);
        (0..90).for_each(|_| k = zoomed(&f, k, -1.0));
        assert_eq!(size(&f, k).0, 60);
        // (one that is small already, and a whole big screen)
        assert!(zoomed(&plain(20, 20), 1.0, -5.0) == 1.0);
        assert!(size(&plain(5120, 1440), zoomed(&plain(5120, 1440), 0.7, 30.0)).0 <= 4000);
    }

    #[test]
    fn looks_as_it_was() {
        let f = plain(120, 90);
        let c = drawn(&f, 1.0, true, false, 1.0);
        assert_eq!(c.px[45 * 120 + 60], 0xff20_4060);
        assert_ne!(c.px[0], 0xff20_4060);
        // the cross only while the pointer is there
        let at = 18 * 120 + 102;
        assert_eq!(c.px[at], 0xff20_4060);
        assert!(drawn(&f, 1.0, true, true, 1.0).px[at] & 255 > 200);
        // half the size: no see-through rows at its edges
        let c = drawn(&f, 0.5, false, false, 1.0);
        assert_eq!((c.w, c.h), (60, 45));
        assert!(c.px.iter().all(|p| p >> 24 > 250));
        let p = straight(&Frame { w: 1, h: 1, px: vec![0x8040_2010] });
        assert_eq!(p.px, [31, 63, 127, 128]);
    }
}
