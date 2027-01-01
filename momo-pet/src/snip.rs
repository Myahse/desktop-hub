//! A piece of the screen into his paws: the screen stands still, you draw a box (or click a
//! window), and he holds what was in it while his ring opens (paws.rs).
//!
//! The picture is taken only when you ask for it. It waits in a folder of its own for as long as he
//! holds it and is gone afterwards, unless you save it. Nothing leaves the PC.

use crate::glass::{surface, Glass, Part};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "MomoSnip";
/// less than this is a click, not a box
const SMALL: i32 = 6;

// ------------------------------------------------------------------ where the pictures wait

pub fn dir() -> PathBuf {
    std::env::temp_dir().join("MomoSnips")
}

/// One of his snips (not a file of yours).
pub fn mine(p: &Path) -> bool {
    p.starts_with(dir())
}

/// He let go of it: nothing of it stays.
pub fn clean() {
    for e in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
        if e.path().is_file() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Where a saved one goes: with your other screenshots.
pub fn keep_as() -> Option<PathBuf> {
    let d = crate::hands::Hands::new().known("pictures")?.join("Screenshots");
    std::fs::create_dir_all(&d).ok()?;
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Some(crate::hands::free(&d.join(format!("Momo snip {}-{:02}-{:02} {:02}{:02}{:02}.png", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond))))
}

// ------------------------------------------------------------------ the still screen

/// The screen as it was, and the box on it (window pixels).
struct Still {
    dc: HDC,
    dib: HBITMAP,
    was: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
    sel: Option<RECT>,
    /// how big things are drawn here
    k: f32,
}

impl Drop for Still {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.was);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

#[derive(Clone, Copy)]
enum Did {
    Down(i32, i32),
    Move(i32, i32),
    Up(i32, i32),
    /// the mouse was taken away while you drew
    Lost,
    Never,
}

thread_local! {
    static STILL: RefCell<Option<Still>> = const { RefCell::new(None) };
    static DID: RefCell<Vec<Did>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp.0 & 0xffff) as i16 as i32, (lp.0 >> 16 & 0xffff) as i16 as i32);
    let did = |d| DID.with(|q| q.borrow_mut().push(d));
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let to = BeginPaint(h, &mut ps);
            STILL.with(|s| {
                if let Some(s) = s.borrow().as_ref() {
                    paint(to, ps.rcPaint, s);
                }
            });
            let _ = EndPaint(h, &ps);
        }
        WM_LBUTTONDOWN => {
            SetCapture(h);
            did(Did::Down(x, y));
        }
        WM_MOUSEMOVE => did(Did::Move(x, y)),
        WM_LBUTTONUP => {
            did(Did::Up(x, y));
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => did(Did::Lost),
        WM_RBUTTONUP => did(Did::Never),
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => did(Did::Never),
        // you went to another app
        WM_ACTIVATE if wp.0 & 0xffff == 0 => did(Did::Never),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

/// Where its size stands: under the box, else over it, else in it.
fn label(s: &RECT, w: i32, h: i32, k: f32) -> RECT {
    let (lw, lh, gap) = ((104.0 * k) as i32, (26.0 * k) as i32, (8.0 * k) as i32);
    let left = (s.right - lw).clamp(0, (w - lw).max(0));
    let top = if s.bottom + gap + lh <= h {
        s.bottom + gap
    } else if s.top - gap - lh >= 0 {
        s.top - gap - lh
    } else {
        s.bottom - gap - lh
    };
    RECT { left, top, right: left + lw, bottom: top + lh }
}

unsafe fn paint(to: HDC, r: RECT, s: &Still) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let dc = CreateCompatibleDC(Some(to));
    let bmp = CreateCompatibleBitmap(to, w, h);
    let was = SelectObject(dc, bmp.into());
    let _ = SetViewportOrgEx(dc, -r.left, -r.top, None);
    let _ = BitBlt(dc, r.left, r.top, w, h, Some(s.dc), r.left, r.top, SRCCOPY);
    // darker, all but the box
    if let Some((black, dib, old, bits)) = surface(1, 1) {
        *bits = 0;
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 105, AlphaFormat: 0 };
        let b = s.sel.unwrap_or(RECT { left: 0, top: s.h, right: s.w, bottom: s.h });
        for (x0, y0, x1, y1) in [(0, 0, s.w, b.top), (0, b.bottom, s.w, s.h), (0, b.top, b.left, b.bottom), (b.right, b.top, s.w, b.bottom)] {
            let (x0, y0, x1, y1) = (x0.max(r.left), y0.max(r.top), x1.min(r.right), y1.min(r.bottom));
            if x1 > x0 && y1 > y0 {
                let _ = GdiAlphaBlend(dc, x0, y0, x1 - x0, y1 - y0, black, 0, 0, 1, 1, blend);
            }
        }
        SelectObject(black, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(black);
    }
    if let Some(b) = s.sel {
        let line = CreateSolidBrush(COLORREF(0x4E_86F0));
        let t = (2.0 * s.k).round() as i32;
        for e in [
            RECT { left: b.left - t, top: b.top - t, right: b.right + t, bottom: b.top },
            RECT { left: b.left - t, top: b.bottom, right: b.right + t, bottom: b.bottom + t },
            RECT { left: b.left - t, top: b.top, right: b.left, bottom: b.bottom },
            RECT { left: b.right, top: b.top, right: b.right + t, bottom: b.bottom },
        ] {
            FillRect(dc, &e, line);
        }
        let _ = DeleteObject(line.into());
        // its size
        let mut l = label(&b, s.w, s.h, s.k);
        let dark = CreateSolidBrush(COLORREF(0x2A_2422));
        let (old, pen) = (SelectObject(dc, dark.into()), SelectObject(dc, GetStockObject(NULL_PEN)));
        let round = l.bottom - l.top;
        let _ = RoundRect(dc, l.left, l.top, l.right + 1, l.bottom + 1, round, round);
        SelectObject(dc, old);
        SelectObject(dc, pen);
        let _ = DeleteObject(dark.into());
        let font = CreateFontW(-((12.5 * s.k).round() as i32), 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe UI Semibold"));
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0xFF_FFFF));
        let mut text: Vec<u16> = format!("{} \u{d7} {}", b.right - b.left, b.bottom - b.top).encode_utf16().collect();
        DrawTextW(dc, &mut text, &mut l, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
    let _ = BitBlt(to, r.left, r.top, w, h, Some(dc), r.left, r.top, SRCCOPY);
    SelectObject(dc, was);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
}

fn class_is(h: HWND, v: &[&str]) -> bool {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
    let c = String::from_utf16_lossy(&b[..n]);
    v.contains(&c.as_str())
}

/// His own windows that are on the screen now (what you pinned stays in the picture).
unsafe fn own() -> Vec<HWND> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        if IsWindowVisible(h).as_bool() && !class_is(h, &[crate::pins::CLASS]) {
            (*(l.0 as *mut Vec<HWND>)).push(h);
        }
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    let _ = EnumThreadWindows(GetCurrentThreadId(), Some(one), LPARAM(&mut v as *mut _ as isize));
    v
}

/// The windows you can click, from front to back, then the screens. Only where they are.
unsafe fn windows_there() -> Vec<RECT> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || pid == GetCurrentProcessId() || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0) != 0 || class_is(h, &["Progman", "WorkerW", "Shell_TrayWnd"]) {
            return true.into();
        }
        let (mut hid, mut r) = (0u32, RECT::default());
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hid as *mut _ as *mut _, 4);
        if hid == 0 && DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_ok() && r.right - r.left > 40 && r.bottom - r.top > 40 {
            (*(l.0 as *mut Vec<RECT>)).push(r);
        }
        true.into()
    }
    unsafe extern "system" fn screen(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<RECT>)).push(*r);
        true.into()
    }
    let mut v: Vec<RECT> = vec![];
    let _ = EnumWindows(Some(one), LPARAM(&mut v as *mut _ as isize));
    let _ = EnumDisplayMonitors(None, None, Some(screen), LPARAM(&mut v as *mut _ as isize));
    v
}

/// The box from there to here, not over the edge; none when it is only a click.
fn boxed(a: (i32, i32), b: (i32, i32), w: i32, h: i32) -> Option<RECT> {
    let r = RECT { left: a.0.min(b.0).clamp(0, w), top: a.1.min(b.1).clamp(0, h), right: a.0.max(b.0).clamp(0, w), bottom: a.1.max(b.1).clamp(0, h) };
    (r.right - r.left >= SMALL && r.bottom - r.top >= SMALL).then_some(r)
}

/// The front window at this place, as far as it is on the screen.
fn under(p: (i32, i32), v: &[RECT], w: i32, h: i32) -> Option<RECT> {
    let r = v.iter().find(|r| p.0 >= r.left && p.0 < r.right && p.1 >= r.top && p.1 < r.bottom)?;
    boxed((r.left, r.top), (r.right, r.bottom), w, h)
}

/// What was in the box: red, green, blue.
fn cut(px: &[u32], w: i32, r: &RECT) -> Vec<u8> {
    let mut v = Vec::with_capacity(((r.right - r.left) * (r.bottom - r.top) * 3) as usize);
    for y in r.top..r.bottom {
        for p in &px[(y * w + r.left) as usize..(y * w + r.right) as usize] {
            v.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
    }
    v
}

pub enum End {
    /// you thought better of it
    Never,
    /// the picture, and where on the screen it was
    Took(PathBuf, RECT),
}

pub struct Snip {
    hwnd: HWND,
    hint: Option<Glass>,
    /// where the whole of it starts on the screen, and how big it is
    at: (i32, i32),
    size: (i32, i32),
    windows: Vec<RECT>,
    from: Option<(i32, i32)>,
    /// the window you were in
    before: HWND,
    since: Instant,
    top: Instant,
    saving: Option<(Receiver<Option<PathBuf>>, RECT)>,
}

impl Snip {
    pub fn new(fr: bool) -> Option<Snip> {
        unsafe {
            let at = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let before = GetForegroundWindow();
            let windows = windows_there().into_iter().map(|r| RECT { left: r.left - at.0, top: r.top - at.1, right: r.right - at.0, bottom: r.bottom - at.1 }).collect();
            let (dc, dib, was, bits) = surface(w, h)?;
            let k = windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0;
            let still = Still { dc, dib, was, bits, w, h, sel: None, k };
            // (he himself is not in the picture)
            let own = own();
            own.iter().for_each(|h| { let _ = ShowWindow(*h, SW_HIDE); });
            let _ = DwmFlush();
            let _ = DwmFlush();
            let screen = GetDC(None);
            let ok = BitBlt(dc, 0, 0, w, h, Some(screen), at.0, at.1, SRCCOPY).is_ok();
            ReleaseDC(None, screen);
            let _ = GdiFlush();
            let back = || own.iter().for_each(|h| { let _ = ShowWindow(*h, SW_SHOWNA); });
            if !ok {
                back();
                return None;
            }
            STILL.with(|s| *s.borrow_mut() = Some(still));
            DID.with(|q| q.borrow_mut().clear());
            let hwnd = GetModuleHandleW(None).ok().and_then(|inst| {
                let inst: HINSTANCE = inst.into();
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst, lpszClassName: w!("MomoSnip"), hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() });
                CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("MomoSnip"), w!("Momo"), WS_POPUP, at.0, at.1, w, h, None, None, Some(inst), None).ok()
            });
            let Some(hwnd) = hwnd else {
                STILL.with(|s| *s.borrow_mut() = None);
                back();
                return None;
            };
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = UpdateWindow(hwnd);
            back();
            let _ = DwmFlush();
            // what to do, at the top of the screen the pointer is on
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
            let m = mi.rcMonitor;
            let parts = if fr {
                vec![Part::Title("Qu'est-ce que je prends ?".into()), Part::Note("Trace un cadre autour, ou clique sur une fenêtre. Échap pour laisser tomber.".into())]
            } else {
                vec![Part::Title("What shall I take?".into()), Part::Note("Draw a box around it, or click a window. Esc to leave it.".into())]
            };
            let hint = Glass::card(parts, ((m.left + m.right) as f32 / 2.0, m.top as f32 + 190.0 * k));
            if let Some(g) = &hint {
                g.let_through();
            }
            let now = Instant::now();
            Some(Snip { hwnd, hint, at, size: (w, h), windows, from: None, before, since: now, top: now - Duration::from_secs(1), saving: None })
        }
    }

    /// The button went down on Momo, who stands in front: it counts all the same.
    pub fn press(&mut self) {
        if self.saving.is_none() {
            unsafe { SetCapture(self.hwnd) };
            let p = self.pointer();
            DID.with(|q| q.borrow_mut().push(Did::Down(p.0, p.1)));
        }
    }

    pub fn lift(&mut self) {
        // (a quick tap: down and up come in the same frame)
        if self.saving.is_none() {
            let p = self.pointer();
            DID.with(|q| q.borrow_mut().push(Did::Up(p.0, p.1)));
            let _ = unsafe { ReleaseCapture() };
        }
    }

    fn pointer(&self) -> (i32, i32) {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        (p.x - self.at.0, p.y - self.at.1)
    }

    fn show(&self, sel: Option<RECT>) {
        let Some((old, k)) = STILL.with(|s| s.borrow_mut().as_mut().map(|s| (std::mem::replace(&mut s.sel, sel), s.k))) else { return };
        if old == sel {
            return;
        }
        // (only what changed is drawn again)
        for r in [old, sel].into_iter().flatten() {
            let t = (3.0 * k) as i32;
            let all = RECT { left: r.left - t, top: r.top - t, right: r.right + t, bottom: r.bottom + t };
            let l = label(&r, self.size.0, self.size.1, k);
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), Some(&all), false);
                let _ = InvalidateRect(Some(self.hwnd), Some(&l), false);
            }
        }
        unsafe {
            let _ = UpdateWindow(self.hwnd);
        }
    }

    /// Every frame; `him`: his window, and where he stands on the screen.
    pub fn tick(&mut self, him: HWND, body: RECT) -> Option<End> {
        if let Some((rx, r)) = &self.saving {
            return match rx.try_recv() {
                Ok(Some(p)) => Some(End::Took(p, *r)),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                _ => Some(End::Never),
            };
        }
        if let Some(g) = &mut self.hint {
            g.tick();
            if g.gone() {
                self.hint = None;
            }
        }
        let (w, h) = self.size;
        for d in DID.with(|q| std::mem::take(&mut *q.borrow_mut())) {
            match d {
                Did::Never => return Some(End::Never),
                Did::Lost => {
                    if self.from.take().is_some() {
                        self.show(None);
                    }
                }
                Did::Down(x, y) => {
                    self.from = Some((x, y));
                    self.since = Instant::now();
                    if let Some(g) = &mut self.hint {
                        g.leave();
                    }
                }
                Did::Move(x, y) => {
                    self.since = Instant::now();
                    self.show(self.from.and_then(|f| boxed(f, (x, y), w, h)).or_else(|| under(self.from.unwrap_or((x, y)), &self.windows, w, h)));
                }
                Did::Up(x, y) => {
                    if let Some(r) = self.from.take().and_then(|f| boxed(f, (x, y), w, h).or_else(|| under(f, &self.windows, w, h))) {
                        self.take(r);
                        return None;
                    }
                }
            }
        }
        // (the screen never stays still because you forgot about it)
        if unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0 || self.since.elapsed() > Duration::from_secs(60) {
            return Some(End::Never);
        }
        if self.top.elapsed() > Duration::from_millis(150) {
            self.top = Instant::now();
            self.stack(him, body);
        }
        None
    }

    /// He looks on from in front of it, but never stands on what you want to see.
    fn stack(&self, him: HWND, body: RECT) {
        let p = self.pointer();
        let b = RECT { left: body.left - self.at.0, top: body.top - self.at.1, right: body.right - self.at.0, bottom: body.bottom - self.at.1 };
        let s = match self.from {
            Some(f) => RECT { left: f.0.min(p.0), top: f.1.min(p.1), right: f.0.max(p.0), bottom: f.1.max(p.1) },
            None => RECT { left: p.0, top: p.1, right: p.0, bottom: p.1 },
        };
        let away = s.right < b.left || s.left > b.right || s.bottom < b.top || s.top > b.bottom;
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let mut front = HWND_TOPMOST;
            if let Some(g) = &self.hint {
                let _ = SetWindowPos(g.window(), Some(front), 0, 0, 0, 0, flags);
                front = g.window();
            }
            if away {
                let _ = SetWindowPos(him, Some(front), 0, 0, 0, 0, flags);
                front = him;
            }
            let _ = SetWindowPos(self.hwnd, Some(front), 0, 0, 0, 0, flags);
        }
    }

    fn take(&mut self, r: RECT) {
        let px = STILL.with(|s| {
            let s = s.borrow_mut().take()?;
            let all = unsafe { std::slice::from_raw_parts(s.bits, (s.w * s.h) as usize) };
            Some(cut(all, s.w, &r))
        });
        self.close();
        let (tx, rx) = channel();
        let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
        std::thread::spawn(move || {
            let to = crate::hands::free(&dir().join("Snip.png"));
            let ok = px.is_some_and(|px| std::fs::create_dir_all(dir()).is_ok() && image::save_buffer(&to, &px, w, h, image::ColorType::Rgb8).is_ok());
            let _ = tx.send(ok.then_some(to));
        });
        self.saving = Some((rx, RECT { left: r.left + self.at.0, top: r.top + self.at.1, right: r.right + self.at.0, bottom: r.bottom + self.at.1 }));
    }

    /// The screen goes on, and the keyboard is where it was.
    fn close(&mut self) {
        self.hint = None;
        STILL.with(|s| *s.borrow_mut() = None);
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            let front = GetForegroundWindow() == self.hwnd;
            if front && IsWindow(Some(self.before)).as_bool() && IsWindowVisible(self.before).as_bool() {
                let _ = SetForegroundWindow(self.before);
            }
            let _ = DestroyWindow(self.hwnd);
        }
        self.hwnd = HWND::default();
        DID.with(|q| q.borrow_mut().clear());
    }
}

impl Drop for Snip {
    fn drop(&mut self) {
        self.close();
    }
}

// ------------------------------------------------------------------ when you ask for it in words

/// "snip", "take a part of my screen", "translate this part of the screen": what he should do
/// with it, when you said so.
pub fn asked(text: &str) -> Option<Option<crate::crafts::Craft>> {
    use crate::crafts::Craft;
    let low = crate::hands::plain(text);
    let w: Vec<&str> = low.split_whitespace().collect();
    if w.is_empty() || w.len() > 14 {
        return None;
    }
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let says = |v: &[&str]| v.iter().any(|x| format!(" {low} ").contains(&format!(" {x} ")));
    if has(&["why", "who", "when", "pourquoi", "qui", "quand", "don", "dont", "not", "pas", "never", "jamais", "file", "folder", "fichier", "dossier", "record", "enregistre", "remind", "rappelle"]) {
        return None;
    }
    let screen = has(&["screen", "ecran", "desktop"]);
    let piece = screen && (has(&["part", "piece", "area", "region", "corner", "bit", "section", "partie", "bout", "morceau", "zone", "coin"]));
    let verb = has(&["take", "grab", "capture", "snap", "cut", "crop", "select", "copy", "get", "save", "pin", "read", "translate", "prends", "prendre", "attrape", "decoupe", "selectionne", "copie", "garde", "epingle", "lis", "lire", "traduis", "traduire", "detoure"]);
    let snip = has(&["snip", "snips", "snipping"]) && (w.len() <= 3 || screen || has(&["take", "make", "start", "do", "let", "want", "tool", "fais", "prends", "can", "please"]));
    if !(snip || piece && verb) || says(&["what is", "what s", "how does", "c est quoi"]) {
        return None;
    }
    Some(if has(&["translate", "traduis", "traduire"]) {
        Some(Craft::Translate)
    } else if has(&["read", "lis", "lire", "text", "texte", "words"]) {
        Some(Craft::Read)
    } else if says(&["cut out", "without background", "remove the background", "sans fond", "sans le fond"]) || has(&["detoure"]) {
        Some(Craft::CutOut)
    } else if has(&["pin", "epingle"]) {
        Some(Craft::Pin)
    } else if has(&["copy", "copie"]) {
        Some(Craft::Copy)
    } else if has(&["save", "garde"]) {
        Some(Craft::Save)
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crafts::Craft;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn a_box_or_a_click() {
        // drawn in any direction
        assert_eq!(boxed((300, 200), (100, 50), 1920, 1080), Some(r(100, 50, 300, 200)));
        // over the edge: up to it
        assert_eq!(boxed((1800, 1000), (2400, 1300), 1920, 1080), Some(r(1800, 1000, 1920, 1080)));
        assert_eq!(boxed((300, 200), (303, 202), 1920, 1080), None);
        // a click: the front one of two, then the screen
        let v = [r(100, 100, 500, 400), r(50, 50, 900, 900), r(0, 0, 1920, 1080)];
        assert_eq!(under((200, 200), &v, 1920, 1080), Some(v[0]));
        assert_eq!(under((600, 600), &v, 1920, 1080), Some(v[1]));
        assert_eq!(under((1500, 20), &v, 1920, 1080), Some(v[2]));
        // (a window half off the screen)
        assert_eq!(under((5, 5), &[r(-200, -10, 300, 300)], 1920, 1080), Some(r(0, 0, 300, 300)));
    }

    #[test]
    fn its_size_is_always_on_the_screen() {
        for s in [r(0, 0, 1920, 1080), r(0, 0, 20, 20), r(1900, 1060, 1920, 1080), r(500, 400, 900, 1075)] {
            let l = label(&s, 1920, 1080, 1.5);
            assert!(l.left >= 0 && l.top >= 0 && l.right <= 1920 && l.bottom <= 1080, "{s:?} {l:?}");
        }
    }

    #[test]
    fn cuts_the_right_piece() {
        let px: Vec<u32> = (0..20).collect();
        assert_eq!(cut(&px, 5, &r(1, 2, 3, 4)), [0, 0, 11, 0, 0, 12, 0, 0, 16, 0, 0, 17]);
        assert_eq!(cut(&[0x0011_2233], 1, &r(0, 0, 1, 1)), [0x11, 0x22, 0x33]);
    }

    #[test]
    fn only_when_you_mean_it() {
        for s in ["snip", "take a snip", "Snip my screen please", "can you take a snip", "grab a part of my screen", "capture une partie de mon écran", "prends un bout de l'écran"] {
            assert_eq!(asked(s), Some(None), "{s}");
        }
        for (s, c) in [
            ("translate this part of the screen", Craft::Translate),
            ("traduis cette partie de l'écran", Craft::Translate),
            ("read the text in this part of my screen", Craft::Read),
            ("cut out a piece of the screen", Craft::CutOut),
            ("pin a part of my screen", Craft::Pin),
        ] {
            assert_eq!(asked(s), Some(Some(c)), "{s}");
        }
        for s in ["take a screenshot", "record a part of my screen", "what is a snip", "my screen is broken", "cut out cat.jpg", "the desktop is part of my life", "translate this to french", "read this page", "don't snip my screen", "fix my writing"] {
            assert_eq!(asked(s), None, "{s}");
        }
    }
}
