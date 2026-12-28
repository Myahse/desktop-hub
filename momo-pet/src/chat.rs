//! The chat bubble: click Momo and a little dark bubble opens above him. Type, press Enter,
//! he answers (with the local model, brain.rs). Esc or a click on Momo closes it.
//! Reminders also show up here (without taking the keyboard from what you are doing).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const BG: (u8, u8, u8) = (30, 27, 34);
const FIELD: (u8, u8, u8) = (44, 40, 50);
const TEXT: (u8, u8, u8) = (236, 232, 240);
const DIM: (u8, u8, u8) = (160, 150, 170);
/// Momo's fur
const ACCENT: (u8, u8, u8) = (232, 120, 64);

static BG_BRUSH: AtomicIsize = AtomicIsize::new(0);
static FIELD_BRUSH: AtomicIsize = AtomicIsize::new(0);
static INPUT_HWND: AtomicIsize = AtomicIsize::new(0);
static TITLE_FONT: AtomicIsize = AtomicIsize::new(0);
static HINT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// the "hold to talk" button, in client pixels: left, top, right, bottom
static MIC: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
static MIC_FONT: AtomicIsize = AtomicIsize::new(0);
/// the mic button is held down
static MIC_HELD: AtomicBool = AtomicBool::new(false);
/// Answers to click, when he asks something: what stands on it, and where it is.
static CHOICES: std::sync::Mutex<Vec<(String, RECT)>> = std::sync::Mutex::new(Vec::new());
static PICKED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn choice_at(x: i32, y: i32) -> Option<String> {
    let c = CHOICES.lock().ok()?;
    c.iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|c| c.0.clone())
}

/// A question of his is open (buttons only then: not under a list, nor under old talk).
fn asking() -> bool {
    crate::care::waiting() || crate::tasks::waiting() || crate::helps::waiting()
}

/// The answers his question takes: "(yes / no)" at its end, or a numbered list.
fn answers(text: &str) -> Vec<String> {
    let big = |s: &str| {
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    if let Some(i) = text.trim_end().strip_suffix(')').and_then(|t| t.rfind('(').map(|i| (t, i))).map(|(t, i)| &t[i + 1..]) {
        if i.starts_with("yes / ") || i.starts_with("oui / ") {
            return i.split(" / ").map(big).collect();
        }
    }
    let n = (1..=5).take_while(|n| text.contains(&format!("\n{n}. "))).count();
    if n >= 2 { (1..=n).map(|n| n.to_string()).collect() } else { vec![] }
}

const READY: &str = "Enter to send \u{00B7} hold the mic to talk";

fn mic_rect() -> RECT {
    RECT { left: MIC[0].load(Ordering::Relaxed), top: MIC[1].load(Ordering::Relaxed), right: MIC[2].load(Ordering::Relaxed), bottom: MIC[3].load(Ordering::Relaxed) }
}

fn set_hint_now(hwnd: HWND, h: &str) {
    if let Ok(mut s) = HINT.lock() {
        *s = h.to_string();
    }
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

fn rgb(c: (u8, u8, u8)) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, rgb(TEXT));
            SetBkColor(dc, rgb(FIELD));
            LRESULT(FIELD_BRUSH.load(Ordering::Relaxed))
        }
        WM_CTLCOLORSTATIC => {
            // the read-only conversation
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, rgb(TEXT));
            SetBkColor(dc, rgb(BG));
            LRESULT(BG_BRUSH.load(Ordering::Relaxed))
        }
        WM_ERASEBKGND => {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            FillRect(HDC(wp.0 as _), &r, HBRUSH(BG_BRUSH.load(Ordering::Relaxed) as _));
            LRESULT(1)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let dpi = GetDpiForWindow(hwnd) as i32;
            let s = |v: i32| v * dpi / 96;
            SetBkMode(dc, TRANSPARENT);
            let old = SelectObject(dc, HGDIOBJ(TITLE_FONT.load(Ordering::Relaxed) as _));
            SetTextColor(dc, rgb(ACCENT));
            let mut t = wide("Momo");
            let mut tr = RECT { left: s(12), top: s(8), right: r.right - s(12), bottom: s(30) };
            DrawTextW(dc, &mut t[..4], &mut tr, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
            SetTextColor(dc, rgb(DIM));
            let hint = HINT.lock().map(|h| h.clone()).unwrap_or_default();
            let mut h: Vec<u16> = hint.encode_utf16().collect();
            DrawTextW(dc, &mut h, &mut tr, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            SelectObject(dc, old);
            // hold to talk: a round button, warm while listening
            let m = mic_rect();
            if m.right > m.left {
                let on = MIC_HELD.load(Ordering::Relaxed) || crate::voice::LISTENING.load(Ordering::Relaxed);
                let fill = if on { ACCENT } else { FIELD };
                let b = CreateSolidBrush(rgb(fill));
                let p = CreatePen(PS_SOLID, 1, rgb(fill));
                let ob = SelectObject(dc, b.into());
                let op = SelectObject(dc, p.into());
                let _ = Ellipse(dc, m.left, m.top, m.right, m.bottom);
                SelectObject(dc, ob);
                SelectObject(dc, op);
                let _ = DeleteObject(b.into());
                let _ = DeleteObject(p.into());
                let of = SelectObject(dc, HGDIOBJ(MIC_FONT.load(Ordering::Relaxed) as _));
                SetTextColor(dc, rgb(if on { (255, 255, 255) } else { TEXT }));
                let mut g: Vec<u16> = vec![0xE720]; // the microphone in Windows' icon font
                let mut mr = m;
                DrawTextW(dc, &mut g, &mut mr, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
                SelectObject(dc, of);
            }
            let round = 14 * GetDpiForSystem() as i32 / 96;
            for (label, r) in CHOICES.lock().map(|c| c.clone()).unwrap_or_default() {
                // yes stands out, the others are like the input
                let (fill, ink) = if matches!(label.as_str(), "Yes" | "Oui") { (ACCENT, BG) } else { (FIELD, TEXT) };
                let b = CreateSolidBrush(rgb(fill));
                let p = CreatePen(PS_SOLID, 1, rgb(fill));
                let (ob, op) = (SelectObject(dc, b.into()), SelectObject(dc, p.into()));
                let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, round, round);
                SelectObject(dc, ob);
                SelectObject(dc, op);
                let _ = DeleteObject(b.into());
                let _ = DeleteObject(p.into());
                let of = SelectObject(dc, HGDIOBJ(TITLE_FONT.load(Ordering::Relaxed) as _));
                SetTextColor(dc, rgb(ink));
                let mut t: Vec<u16> = label.encode_utf16().collect();
                let mut tr = r;
                DrawTextW(dc, &mut t, &mut tr, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
                SelectObject(dc, of);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        // (a click on an answer leaves the keyboard where you are working)
        WM_MOUSEACTIVATE => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(hwnd, &mut p);
            LRESULT(if choice_at(p.x, p.y).is_some() { MA_NOACTIVATE } else { MA_ACTIVATE } as isize)
        }
        WM_LBUTTONDOWN if choice_at((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32).is_some() => {
            if let Ok(mut p) = PICKED.lock() {
                *p = choice_at((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN if {
            let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
            let m = mic_rect();
            x >= m.left && x < m.right && y >= m.top && y < m.bottom
        } =>
        {
            // hold to talk: the microphone opens while the button is held
            let _ = SetCapture(hwnd);
            MIC_HELD.store(true, Ordering::Relaxed);
            crate::voice::listen(true);
            set_hint_now(hwnd, "listening\u{2026} let go when you're done");
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED if MIC_HELD.load(Ordering::Relaxed) => {
            MIC_HELD.store(false, Ordering::Relaxed);
            if msg == WM_LBUTTONUP {
                let _ = ReleaseCapture();
            }
            crate::voice::listen(false);
            set_hint_now(hwnd, "hmm, let me see\u{2026}");
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(hwnd, &mut p);
            let m = mic_rect();
            if (wp.0 as isize) == hwnd.0 as isize && choice_at(p.x, p.y).is_some() {
                let _ = SetCursor(LoadCursorW(None, IDC_HAND).ok());
                return LRESULT(1);
            }
            if (wp.0 as isize) == hwnd.0 as isize && p.x >= m.left && p.x < m.right && p.y >= m.top && p.y < m.bottom {
                let _ = SetCursor(LoadCursorW(None, IDC_HAND).ok());
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_LBUTTONDOWN => {
            // drag the bubble by its title strip: give the keyboard to the input
            let i = INPUT_HWND.load(Ordering::Relaxed);
            if i != 0 {
                let _ = SetFocus(Some(HWND(i as _)));
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub struct Chat {
    pub hwnd: HWND,
    log: HWND,
    input: HWND,
    pub open: bool,
    /// (role, text) for the model: "user" / "assistant"
    pub history: Vec<(String, String)>,
    shown: String,
    pub waiting: bool,
    size: (i32, i32),
    at: (i32, i32),
}

impl Chat {
    pub fn new() -> Chat {
        unsafe {
            BG_BRUSH.store(CreateSolidBrush(rgb(BG)).0 as isize, Ordering::Relaxed);
            FIELD_BRUSH.store(CreateSolidBrush(rgb(FIELD)).0 as isize, Ordering::Relaxed);
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
            let class = w!("MomoChat");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc_),
                hInstance: hinst,
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let dpi = GetDpiForSystem() as i32;
            let s = |v: i32| v * dpi / 96;
            let size = (s(340), s(300));
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("Momo"), WS_POPUP | WS_CLIPCHILDREN, 0, 0, size.0, size.1, None, None, Some(hinst), None).unwrap();
            // rounded corners and a soft border (Windows 11)
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
            let border = rgb(ACCENT);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);

            let font = |px: i32, weight: i32| {
                CreateFontW(-s(px), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe UI"))
            };
            let body = font(14, 400);
            TITLE_FONT.store(font(14, 700).0 as isize, Ordering::Relaxed);
            let log = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
                s(12),
                s(34),
                size.0 - s(18),
                size.1 - s(34) - s(52),
                Some(hwnd),
                None,
                Some(hinst),
                None,
            )
            .unwrap();
            let input = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                s(12),
                size.1 - s(42),
                size.0 - s(24) - s(36),
                s(28),
                Some(hwnd),
                None,
                Some(hinst),
                None,
            )
            .unwrap();
            // dark scroll bar
            let _ = windows::Win32::UI::Controls::SetWindowTheme(log, w!("DarkMode_Explorer"), PCWSTR::null());
            for h in [log, input] {
                SendMessageW(h, WM_SETFONT, Some(WPARAM(body.0 as usize)), Some(LPARAM(1)));
                // a little room inside the text boxes
                SendMessageW(h, 0x00D3 /* EM_SETMARGINS */, Some(WPARAM(3)), Some(LPARAM(((s(6) << 16) | s(6)) as isize)));
            }
            SendMessageW(input, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(600)), None);
            INPUT_HWND.store(input.0 as isize, Ordering::Relaxed);
            let (ml, mt) = (size.0 - s(12) - s(30), size.1 - s(43));
            for (i, v) in [ml, mt, ml + s(30), mt + s(30)].into_iter().enumerate() {
                MIC[i].store(v, Ordering::Relaxed);
            }
            MIC_FONT.store(
                CreateFontW(-s(15), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe MDL2 Assets")).0 as isize,
                Ordering::Relaxed,
            );
            let mut chat = Chat { hwnd, log, input, open: false, history: load_history(), shown: String::new(), waiting: false, size, at: (i32::MIN, 0) };
            // the last few lines of your talk, so the bubble picks up where you left it
            let recent: Vec<(String, String)> = chat.history.iter().rev().take(6).rev().cloned().collect();
            for (role, text) in recent {
                chat.add(if role == "user" { "You:" } else { "Momo:" }, &text);
            }
            chat
        }
    }

    /// The line under the bubble: the setup's progress, or back to the usual hint ("").
    pub fn progress(&self, h: &str) {
        if !h.is_empty() && HINT.lock().is_ok_and(|s| *s == h) {
            return;
        }
        if h.is_empty() {
            self.set_hint(if self.waiting { "thinking\u{2026}" } else { READY });
        } else {
            self.set_hint(h);
        }
    }

    fn set_hint(&self, h: &str) {
        if let Ok(mut s) = HINT.lock() {
            *s = h.to_string();
        }
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    /// Puts these answers under the talk (none: they go away).
    fn choices(&self, all: Vec<String>) {
        let dpi = unsafe { GetDpiForSystem() } as i32;
        let s = |v: i32| v * dpi / 96;
        let row = if all.is_empty() { 0 } else { s(38) };
        let (n, gap) = (all.len().max(1) as i32, s(8));
        let w = (self.size.0 - s(24) - gap * (n - 1)) / n;
        let top = self.size.1 - s(50) - s(32);
        if let Ok(mut c) = CHOICES.lock() {
            if c.is_empty() && all.is_empty() {
                return;
            }
            *c = all
                .into_iter()
                .enumerate()
                .map(|(i, l)| {
                    let x = s(12) + i as i32 * (w + gap);
                    (l, RECT { left: x, top, right: x + w, bottom: top + s(30) })
                })
                .collect();
        }
        unsafe {
            let _ = SetWindowPos(self.log, None, 0, 0, self.size.0 - s(18), self.size.1 - s(34) - s(52) - row, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    /// The answer you clicked.
    pub fn picked(&self) -> Option<String> {
        PICKED.lock().ok()?.take()
    }

    /// Talking with the shortcut held down, as with the mic button.
    pub fn hold(&self, on: bool) {
        if MIC_HELD.swap(on, Ordering::Relaxed) != on {
            crate::voice::listen(on);
            self.set_hint(if on { "listening\u{2026} let go when you're done" } else { "hmm, let me see\u{2026}" });
        }
    }

    fn refresh(&self) {
        let t = wide(&self.shown);
        unsafe {
            let _ = SetWindowTextW(self.log, PCWSTR(t.as_ptr()));
            // scroll to the end
            let n = self.shown.encode_utf16().count();
            SendMessageW(self.log, 0x00B1 /* EM_SETSEL */, Some(WPARAM(n)), Some(LPARAM(n as isize)));
            SendMessageW(self.log, 0x00B7 /* EM_SCROLLCARET */, None, None);
        }
    }

    fn add(&mut self, who: &str, text: &str) {
        if !self.shown.is_empty() {
            self.shown.push_str("\r\n\r\n");
        }
        self.choices(if who == "Momo:" && asking() { answers(text) } else { vec![] });
        let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
        self.shown.push_str(&format!("{who}  {text}"));
        // keep the bubble's text short
        if self.shown.len() > 12000 {
            let cut = self.shown.len() - 9000;
            let cut = (cut..self.shown.len()).find(|i| self.shown.is_char_boundary(*i)).unwrap_or(0);
            self.shown.drain(..cut);
        }
        self.refresh();
    }

    /// Opens the bubble above Momo (feet at `feet`, `height` tall). `focus`: take the keyboard.
    pub fn show(&mut self, feet: (f32, f32), height: f32, focus: bool) {
        if self.shown.is_empty() {
            let greet = if crate::brain::watching() {
                "Hi! I'm here. Tell me what to do, or what to remember (\"notes\" shows it all). I can carry your files too: \"move report.pdf to Documents\", \"zip the folder School\"."
            } else {
                "Hi! I'm here. Tell me what to do, or what to remember. I can carry your files too: \"move report.pdf to Documents\", \"zip the folder School\"."
            };
            self.add("Momo:", greet);
        }
        self.open = true;
        crate::brain::CHAT_OPEN.store(true, Ordering::Relaxed);
        self.set_hint(if self.waiting { "thinking\u{2026}" } else { READY });
        self.follow(feet, height);
        unsafe {
            if focus {
                let _ = ShowWindow(self.hwnd, SW_SHOW);
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.input));
            } else {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
        // (what was added while it was away: a hidden box doesn't scroll)
        self.refresh();
    }

    pub fn hide(&mut self) {
        self.open = false;
        crate::brain::CHAT_OPEN.store(false, Ordering::Relaxed);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// keeps the bubble just above Momo (or below him near the top of the screen)
    pub fn follow(&mut self, feet: (f32, f32), height: f32) {
        if !self.open {
            return;
        }
        unsafe {
            let mon = MonitorFromPoint(POINT { x: feet.0 as i32, y: feet.1.max(0.0) as i32 }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let wa = mi.rcWork;
            let gap = (height * 0.15) as i32;
            let mut y = feet.1 as i32 - height as i32 - gap - self.size.1;
            if y < wa.top {
                y = feet.1 as i32 + gap;
            }
            let y = y.clamp(wa.top, (wa.bottom - self.size.1).max(wa.top));
            let x = (feet.0 as i32 - self.size.0 / 2).clamp(wa.left, (wa.right - self.size.0).max(wa.left));
            if self.at.0 == i32::MIN || (x - self.at.0).abs() > 2 || (y - self.at.1).abs() > 2 {
                self.at = (x, y);
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// A key went down in the bubble (from the main message loop). True: it was handled.
    pub fn key(&mut self, msg: &MSG) -> Option<String> {
        if msg.message != WM_KEYDOWN || (msg.hwnd != self.input && msg.hwnd != self.log && msg.hwnd != self.hwnd) {
            return None;
        }
        match VIRTUAL_KEY(msg.wParam.0 as u16) {
            VK_ESCAPE => {
                self.hide();
                Some(String::new())
            }
            VK_RETURN if msg.hwnd == self.input => {
                let mut b = [0u16; 700];
                let n = unsafe { GetWindowTextW(self.input, &mut b) };
                let text = String::from_utf16_lossy(&b[..n.max(0) as usize]).trim().to_string();
                unsafe {
                    let _ = SetWindowTextW(self.input, w!(""));
                }
                Some(text)
            }
            _ => None,
        }
    }

    /// what you typed: shows it and asks the brain (or answers right here)
    pub fn send(&mut self, text: &str) {
        if text.is_empty() || self.waiting {
            return;
        }
        self.add("You:", text);
        let low = text.to_lowercase();
        let low = low.trim_matches(|c: char| !c.is_alphanumeric());
        if matches!(low, "notes" | "my notes" | "show notes" | "reminders" | "list" | "todo" | "todos") {
            let list = crate::brain::store().listing(40);
            let shown = if list.is_empty() { "I haven't written anything down yet.".to_string() } else { format!("Here's what I have:\r\n{list}") };
            self.add("Momo:", &shown);
            return;
        }
        self.history.push(("user".into(), text.to_string()));
        save_history(&self.history);
        self.waiting = true;
        self.add("Momo:", "\u{2026}");
        self.set_hint("thinking\u{2026}");
        crate::brain::ask(self.history.clone(), false);
    }

    /// his answer arrived
    pub fn reply(&mut self, text: &str) {
        self.waiting = false;
        // replace the "…"
        if self.shown.ends_with("Momo:  \u{2026}") {
            let n = self.shown.len() - "Momo:  \u{2026}".len();
            self.shown.truncate(n);
            self.shown = self.shown.trim_end().to_string();
        }
        self.add("Momo:", text);
        self.history.push(("assistant".into(), text.to_string()));
        if self.history.len() > 40 {
            self.history.drain(..self.history.len() - 40);
        }
        save_history(&self.history);
        self.set_hint(READY);
    }

    /// a question from Desktop Hub's island: answered there, kept in the talk (bubble stays shut)
    pub fn ask_quiet(&mut self, text: &str) {
        self.add("You:", text);
        self.history.push(("user".into(), text.to_string()));
        save_history(&self.history);
        crate::brain::ask(self.history.clone(), true);
    }

    /// the answer to an island question: into the talk, without touching the bubble's state
    pub fn reply_quiet(&mut self, text: &str) {
        self.add("Momo:", text);
        self.history.push(("assistant".into(), text.to_string()));
        if self.history.len() > 40 {
            self.history.drain(..self.history.len() - 40);
        }
        save_history(&self.history);
    }

    /// forget the talk (from his memory page)
    pub fn clear_history(&mut self) {
        self.history.clear();
        save_history(&self.history);
        self.shown.clear();
        self.choices(vec![]);
        self.refresh();
    }

    /// his ears are done: back to the usual hint
    pub fn ready(&self) {
        self.set_hint(if self.waiting { "thinking\u{2026}" } else { READY });
    }

    /// how an errand went: kept in the talk
    pub fn tell_kept(&mut self, text: &str) {
        self.reply_quiet(text);
    }

    /// your last words (for the language he speaks)
    pub fn last_said(&self) -> &str {
        self.history.iter().rev().filter(|h| h.0 == "user" && h.1.split_whitespace().count() > 1).map(|h| h.1.as_str()).next().unwrap_or("")
    }

    /// something he wants to tell you (a reminder, a note he took)
    pub fn tell(&mut self, text: &str) {
        self.add("Momo:", text);
    }
}

/// Your talk with Momo, kept between runs: `%APPDATA%\\MomoPet\\chat.json` (this computer only).
fn history_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("chat.json"))
}

pub fn load_history() -> Vec<(String, String)> {
    history_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Vec<(String, String)>>(&t).ok())
        .unwrap_or_default()
}

fn save_history(h: &[(String, String)]) {
    let Some(p) = history_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let keep = &h[h.len().saturating_sub(40)..];
    if let Ok(t) = serde_json::to_string(keep) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_come_with_their_answers() {
        assert_eq!(answers("Shall I? (yes / no / always)"), ["Yes", "No", "Always"]);
        assert_eq!(answers("J'y vais ? (oui / non)"), ["Oui", "Non"]);
        assert_eq!(answers("Which one?\n1. a\n2. b\n3. c"), ["1", "2", "3"]);
        assert!(answers("All good (for now)").is_empty() && answers("ok").is_empty());
    }
}
