//! The quick-reply card: when a chat app whose chip sits in the bar gets a new message,
//! the island grows into a card at the top of the screen with who wrote, the whole
//! message and a text box.
//!
//! Windows gives no way to send a message for another app, so Enter hands the reply on:
//! for WhatsApp's own notifications it opens that chat with the reply pasted in (see
//! `chat_open`), otherwise it copies the reply and opens the app. The card never takes
//! focus by itself; it hides after a while unless you're typing in it.
//!
//! The card is a per-pixel-alpha window drawn into a bitmap (GDI text, then the shapes'
//! edges anti-aliased by hand), so its rounded corners are as smooth as the island's.
//! The text box is a standard edit control in a small window of its own, laid exactly
//! over the field. Everything runs on one thread, created the first time it's needed.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetDC, GetMonitorInfoW, MonitorFromWindow, ReleaseDC, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    DT_CALCRECT, DT_EDITCONTROL, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, HDC,
    HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetClientRect, GetForegroundWindow, GetMessageW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, KillTimer, LoadCursorW, MoveWindow,
    PostMessageW, RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW, ShowWindow,
    TranslateMessage, UpdateLayeredWindow, HMENU, HWND_TOPMOST, IDC_ARROW, IDC_IBEAM, MSG, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNOACTIVATE, ULW_ALPHA, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CHAR, WM_COMMAND, WM_CTLCOLOREDIT,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETFONT, WM_TIMER, WNDCLASSW, WS_CHILD, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

/// One message to show.
#[derive(Clone)]
pub struct Note {
    pub key: &'static str,
    pub app: &'static str,
    pub color: (u8, u8, u8),
    pub who: String,
    pub text: String,
    /// The notification's app (its AUMID) and id, to find the chat it came from.
    pub app_id: String,
    pub id: u32,
}

static HWND_CARD: AtomicIsize = AtomicIsize::new(0);
static STARTING: Mutex<bool> = Mutex::new(false);
static NOTE: Mutex<Option<Note>> = Mutex::new(None);
static UI: Mutex<Option<Ui>> = Mutex::new(None);

struct Ui {
    shown: Instant,
    /// The small window holding the edit box, and the edit box.
    host: isize,
    edit: isize,
    f_app: isize,
    f_who: isize,
    f_body: isize,
    s: f32,
    /// Height of the wrapped message, in pixels.
    body_h: i32,
    /// The card's place on screen.
    rect: RECT,
}

const WM_SHOW: u32 = WM_APP + 41;
const TIMER: usize = 1;
const EDIT_ID: usize = 7;
/// How long the card stays up untouched.
const LINGER: Duration = Duration::from_secs(8);

/// Where a press on the card started (screen y), for swiping it away.
static PRESS_Y: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN);
const EM_SETCUEBANNER: u32 = 0x1501;
const EM_SETMARGINS: u32 = 0xD3;
const EN_SETFOCUS: u32 = 0x0100;

/// The island's black, grown into a card.
const W: f32 = 440.0;
const FIELD: (u8, u8, u8) = (34, 34, 40);
/// Bottom corner radius, like the island's cards.
const RADIUS: f32 = 28.0;
const FIELD_RADIUS: f32 = 12.0;
/// The message wraps to at most this many lines.
const BODY_LINES: i32 = 6;
const PAD: f32 = 20.0;
const FIELD_H: f32 = 36.0;

fn rgb(c: (u8, u8, u8)) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f)
}

fn note() -> Option<Note> {
    NOTE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn card() -> HWND {
    HWND(HWND_CARD.load(Ordering::SeqCst) as *mut _)
}

/// Shows (or refreshes) the card with this message. Safe from any thread.
pub fn show(note: Note) {
    crate::boot_log::step(&format!("reply: show card for {}", note.key));
    *NOTE.lock().unwrap_or_else(|e| e.into_inner()) = Some(note);
    let h = HWND_CARD.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_SHOW, WPARAM(0), LPARAM(0));
        }
        return;
    }
    let mut starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
    if *starting {
        return;
    }
    *starting = true;
    std::thread::spawn(run);
}

fn run() {
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return };
        for (class, proc, cursor) in [
            (w!("DesktopHubReplyCard"), proc_ as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, IDC_ARROW),
            (w!("DesktopHubReplyField"), host_proc, IDC_IBEAM),
        ] {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst.into(),
                lpszClassName: class,
                hCursor: LoadCursorW(None, cursor).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
        }
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("DesktopHubReplyCard"),
            w!("Quick reply"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(inst.into()),
            None,
        ) else {
            crate::boot_log::step(&format!("reply: card window failed: {:?}", windows::core::Error::from_win32()));
            return;
        };
        // the field's window: owned by the card, so it always sits just above it
        let Ok(host) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("DesktopHubReplyField"),
            w!(""),
            WS_POPUP,
            0,
            0,
            10,
            10,
            Some(hwnd),
            None,
            Some(inst.into()),
            None,
        ) else {
            crate::boot_log::step("reply: field window failed");
            return;
        };
        let square: i32 = 1;
        let _ = DwmSetWindowAttribute(host, DWMWA_WINDOW_CORNER_PREFERENCE, &square as *const _ as _, 4);
        let Ok(edit) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(0x0080), // ES_AUTOHSCROLL
            0,
            0,
            10,
            10,
            Some(host),
            Some(HMENU(EDIT_ID as *mut _)),
            Some(inst.into()),
            None,
        ) else {
            crate::boot_log::step("reply: edit box failed");
            return;
        };
        let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
        *UI.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ui {
            shown: Instant::now(),
            host: host.0 as isize,
            edit: edit.0 as isize,
            f_app: 0,
            f_who: 0,
            f_body: 0,
            s: 0.0,
            body_h: 0,
            rect: RECT::default(),
        });
        HWND_CARD.store(hwnd.0 as isize, Ordering::SeqCst);
        let _ = PostMessageW(Some(hwnd), WM_SHOW, WPARAM(0), LPARAM(0));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn font(px: f32, weight: i32) -> isize {
    unsafe {
        let f = CreateFontW(-(px.round() as i32), 0, 0, 0, weight, 0, 0, 0, Default::default(), Default::default(), Default::default(), Default::default(), 0, w!("Segoe UI"));
        f.0 as isize
    }
}

/// Scale for the island's monitor, (re)making fonts when it changes.
unsafe fn scale_for(hwnd: HWND, near: Option<HWND>) -> f32 {
    let dpi = GetDpiForWindow(near.unwrap_or(hwnd));
    let s = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    ui(|ui| {
        if (ui.s - s).abs() > 0.01 {
            for f in [ui.f_app, ui.f_who, ui.f_body] {
                if f != 0 {
                    let _ = DeleteObject(HGDIOBJ(f as *mut _));
                }
            }
            ui.f_app = font(12.0 * s, 600);
            ui.f_who = font(15.0 * s, 700);
            ui.f_body = font(13.0 * s, 400);
            ui.s = s;
            let _ = SendMessageW(HWND(ui.edit as *mut _), WM_SETFONT, Some(WPARAM(ui.f_body as usize)), Some(LPARAM(1)));
        }
    });
    s
}

/// Layout, top to bottom (in DIPs × s): pad, app line 16, 6, sender 20, 4, message,
/// 14, field, pad.
fn top_of_body(s: f32) -> i32 {
    ((PAD + 16.0 + 6.0 + 20.0 + 4.0) * s) as i32
}

/// The field's rectangle, in card pixels.
fn field_rect(w: i32, h: i32, s: f32) -> RECT {
    let pad = (PAD * s) as i32;
    let fh = (FIELD_H * s) as i32;
    RECT { left: pad, top: h - pad - fh, right: w - pad, bottom: h - pad }
}

/// The × in the corner.
fn close_rect(w: i32, s: f32) -> RECT {
    let b = (28.0 * s) as i32;
    let m = (12.0 * s) as i32;
    RECT { left: w - m - b, top: m, right: w - m, bottom: m + b }
}

/// Grows out of the island: flush with the top of the screen, centred under it.
/// Works out the card's size and puts the field's window in place.
unsafe fn place(hwnd: HWND) {
    let island = FindWindowW(w!("DesktopHubNativeIsland"), PCWSTR::null()).ok().filter(|b| IsWindowVisible(*b).as_bool());
    let bar = FindWindowW(w!("DesktopHubNativeBar"), PCWSTR::null()).ok();
    let s = scale_for(hwnd, island.or(bar));
    let w = (W * s) as i32;
    let mon = MonitorFromWindow(island.or(bar).unwrap_or(hwnd), MONITOR_DEFAULTTOPRIMARY);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(mon, &mut info);
    let m = info.rcMonitor;
    let cx = match island {
        Some(i) => {
            let mut r = RECT::default();
            let _ = GetWindowRect(i, &mut r);
            (r.left + r.right) / 2
        }
        None => (m.left + m.right) / 2,
    };

    // measure the wrapped message
    let body = note().map(|n| n.text.trim().to_string()).unwrap_or_default();
    let f_body = ui(|u| u.f_body).unwrap_or(0);
    let line = (18.0 * s) as i32;
    let mut body_h = 0;
    if !body.is_empty() {
        let dc = GetDC(None);
        let old = SelectObject(dc, HGDIOBJ(f_body as *mut _));
        let mut r = RECT { left: 0, top: 0, right: w - 2 * (PAD * s) as i32, bottom: 0 };
        let mut t: Vec<u16> = body.encode_utf16().collect();
        DrawTextW(dc, &mut t, &mut r, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT | DT_EDITCONTROL);
        SelectObject(dc, old);
        ReleaseDC(None, dc);
        body_h = r.bottom.min(line * BODY_LINES);
    }
    let h = top_of_body(s) + body_h + ((14.0 + FIELD_H + PAD) * s) as i32;
    let rect = RECT { left: cx - w / 2, top: m.top, right: cx - w / 2 + w, bottom: m.top + h };

    let host = ui(|ui| {
        ui.body_h = body_h;
        ui.rect = rect;
        (HWND(ui.host as *mut _), HWND(ui.edit as *mut _))
    });
    if let Some((host, edit)) = host {
        let f = field_rect(w, h, s);
        let inset = (12.0 * s) as i32;
        let eh = (20.0 * s) as i32;
        let (fx, fy, fw) = (rect.left + f.left + inset, rect.top + f.top + (f.bottom - f.top - eh) / 2, f.right - f.left - 2 * inset);
        let _ = SetWindowPos(host, Some(HWND_TOPMOST), fx, fy, fw, eh, SWP_NOACTIVATE);
        let _ = MoveWindow(edit, 0, 0, fw, eh, true);
    }
}

/// How much of pixel (x, y) lies inside a rounded rectangle (`r` the corner radius);
/// `top` false leaves the top corners square.
fn cover(x: i32, y: i32, rc: &RECT, r: f32, top: bool) -> f32 {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let (l, t, rr, b) = (rc.left as f32, rc.top as f32, rc.right as f32, rc.bottom as f32);
    if px < l || px > rr || py < t || py > b {
        return 0.0;
    }
    let cx = if px < l + r { Some(l + r) } else if px > rr - r { Some(rr - r) } else { None };
    let cy = if top && py < t + r { Some(t + r) } else if py > b - r { Some(b - r) } else { None };
    // straight edges: soften the outermost half pixel
    let edge = (px - l).min(rr - px).min(py - t).min(b - py) + 0.5;
    let mut c = edge.clamp(0.0, 1.0);
    if !top && py - t < 1.0 {
        c = 1.0; // flush with the screen's edge
    }
    if let (Some(cx), Some(cy)) = (cx, cy) {
        let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
        c = c.min((r - d + 0.5).clamp(0.0, 1.0));
    }
    c
}

/// Draws the card into a bitmap and hands it to Windows with per-pixel alpha.
unsafe fn render(hwnd: HWND) {
    let Some((rect, s, fa, fw, fb, body_h)) = ui(|u| (u.rect, u.s.max(1.0), u.f_app, u.f_who, u.f_body, u.body_h)) else { return };
    let Some(n) = note() else { return };
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let screen = GetDC(None);
    let mem = CreateCompatibleDC(Some(screen));
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let Ok(bmp) = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        return;
    };
    let old_bmp = SelectObject(mem, bmp.into());
    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
    px.fill(0);

    // text, in GDI, on black
    let pad = (PAD * s) as i32;
    SetBkMode(mem, TRANSPARENT);
    let text = |f: isize, col: (u8, u8, u8), s_: &str, mut r: RECT, flags| {
        let old = SelectObject(mem, HGDIOBJ(f as *mut _));
        SetTextColor(mem, rgb(col));
        let mut t: Vec<u16> = s_.encode_utf16().collect();
        DrawTextW(mem, &mut t, &mut r, flags | DT_NOPREFIX);
        SelectObject(mem, old);
    };
    let one = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
    let dot = 8.0 * s;
    let lh = (16.0 * s) as i32;
    let cr = close_rect(w, s);
    let hint = if n.app_id.starts_with(super::chat_open::WHATSAPP_PKG) { "Enter opens the chat with your reply" } else { "Enter copies your reply and opens the app" };
    text(fa, (150, 154, 166), &format!("{} · {hint}", n.app), RECT { left: pad + (dot + 8.0 * s) as i32, top: pad, right: cr.left - (4.0 * s) as i32, bottom: pad + lh }, one);
    text(fw, (150, 154, 166), "×", RECT { left: cr.left + (9.0 * s) as i32, ..cr }, one);
    let wy = pad + lh + (6.0 * s) as i32;
    text(fw, (245, 245, 248), &n.who, RECT { left: pad, top: wy, right: w - pad, bottom: wy + (20.0 * s) as i32 }, one);
    let by = top_of_body(s);
    text(fb, (214, 216, 224), n.text.trim(), RECT { left: pad, top: by, right: w - pad, bottom: by + body_h }, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_EDITCONTROL);

    // shapes, anti-aliased: the field, the app's dot, then the card's outline as alpha
    let card_rc = RECT { left: 0, top: 0, right: w, bottom: h };
    let field = field_rect(w, h, s);
    let (dx, dy) = (pad as f32 + dot / 2.0, pad as f32 + lh as f32 / 2.0);
    let r = RADIUS * s;
    let fr = FIELD_RADIUS * s;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let v = px[i];
            let (mut b, mut g, mut rr) = ((v & 0xff) as f32, ((v >> 8) & 0xff) as f32, ((v >> 16) & 0xff) as f32);
            let mut mix = |c: (u8, u8, u8), k: f32| {
                if k > 0.0 {
                    rr += (c.0 as f32 - rr) * k;
                    g += (c.1 as f32 - g) * k;
                    b += (c.2 as f32 - b) * k;
                }
            };
            if y >= field.top - 1 && y <= field.bottom {
                mix(FIELD, cover(x, y, &field, fr, true));
            }
            let d = ((x as f32 + 0.5 - dx).powi(2) + (y as f32 + 0.5 - dy).powi(2)).sqrt();
            mix(n.color, (dot / 2.0 - d + 0.5).clamp(0.0, 1.0));
            let a = cover(x, y, &card_rc, r, false);
            px[i] = ((a * 255.0).round() as u32) << 24
                | ((rr * a).round() as u32) << 16
                | ((g * a).round() as u32) << 8
                | (b * a).round() as u32;
        }
    }

    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let at = POINT { x: rect.left, y: rect.top };
    let size = SIZE { cx: w, cy: h };
    let src = POINT { x: 0, y: 0 };
    let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&at), Some(&size), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
    SelectObject(mem, old_bmp);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(mem);
    ReleaseDC(None, screen);
}

fn edit_text(edit: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(edit);
        if n <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(edit, &mut buf);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    }
}

unsafe fn hide(hwnd: HWND) {
    let _ = KillTimer(Some(hwnd), TIMER);
    if let Some((host, edit)) = ui(|u| (HWND(u.host as *mut _), HWND(u.edit as *mut _))) {
        let _ = ShowWindow(host, SW_HIDE);
        let _ = SetWindowTextW(edit, w!(""));
    }
    let _ = ShowWindow(hwnd, SW_HIDE);
}

fn copy_text(owner: HWND, text: &str) -> bool {
    let wide = wide(text);
    unsafe {
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) else { return false };
        let ptr = GlobalLock(mem) as *mut u16;
        if ptr.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(mem);
        if OpenClipboard(Some(owner)).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(13, Some(HANDLE(mem.0))).is_ok();
        let _ = CloseClipboard();
        let _: HGLOBAL = mem;
        ok
    }
}

/// Enter: hand the reply on (see the module notes).
unsafe fn send(hwnd: HWND) {
    let Some(note) = note() else { return };
    let text = ui(|ui| edit_text(HWND(ui.edit as *mut _))).unwrap_or_default();
    let has_text = !text.trim().is_empty() && copy_text(hwnd, text.trim_end());
    hide(hwnd);
    // WhatsApp's own notifications say which chat they're from: open that chat and paste
    if note.app_id.starts_with(super::chat_open::WHATSAPP_PKG) {
        // let the chat window come to the front (the card has the foreground now)
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY);
        let (app_id, id, key) = (note.app_id.clone(), note.id, note.key);
        std::thread::spawn(move || {
            if !super::chat_open::open_whatsapp_chat(&app_id, id, has_text) {
                super::appwidgets::chip_click(key);
            }
        });
        return;
    }
    super::appwidgets::chip_click(note.key);
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        WM_KEYDOWN if wp.0 == VK_RETURN.0 as usize => {
            send(card());
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
            hide(card());
            return LRESULT(0);
        }
        // no beep for Enter / Esc
        WM_CHAR if wp.0 == 13 || wp.0 == 27 => return LRESULT(0),
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

static FIELD_BRUSH: AtomicIsize = AtomicIsize::new(0);

fn field_brush() -> isize {
    let mut b = FIELD_BRUSH.load(Ordering::SeqCst);
    if b == 0 {
        b = unsafe { CreateSolidBrush(rgb(FIELD)).0 as isize };
        FIELD_BRUSH.store(b, Ordering::SeqCst);
    }
    b
}

/// The field's window: the field's colour behind the edit box.
unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            FillRect(HDC(wp.0 as *mut _), &rc, windows::Win32::Graphics::Gdi::HBRUSH(field_brush() as *mut _));
            LRESULT(1)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as *mut _);
            SetTextColor(dc, rgb((242, 243, 247)));
            SetBkColor(dc, rgb(FIELD));
            LRESULT(field_brush())
        }
        WM_COMMAND => {
            // clicking into the field makes the card stay
            if (wp.0 >> 16) as u32 == EN_SETFOCUS {
                ui(|ui| ui.shown = Instant::now());
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_SHOW => {
            let Some((host, edit)) = ui(|u| (HWND(u.host as *mut _), HWND(u.edit as *mut _))) else { return LRESULT(0) };
            let typing = !edit_text(edit).is_empty();
            place(hwnd);
            let who = note().map(|n| n.who).unwrap_or_default();
            let cue = wide(&format!("Reply to {who}…"));
            let _ = SendMessageW(edit, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));
            let _ = SendMessageW(edit, EM_SETMARGINS, Some(WPARAM(3)), Some(LPARAM(0)));
            if !typing {
                let _ = SetWindowTextW(edit, w!(""));
            }
            ui(|ui| ui.shown = Instant::now());
            render(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(host, SW_SHOWNOACTIVATE);
            SetTimer(Some(hwnd), TIMER, 1000, None);
            LRESULT(0)
        }
        WM_TIMER => {
            let Some((host, edit, shown)) = ui(|u| (HWND(u.host as *mut _), HWND(u.edit as *mut _), u.shown)) else { return LRESULT(0) };
            let fg = GetForegroundWindow();
            let busy = fg == hwnd || fg == host || !edit_text(edit).is_empty();
            if !busy && shown.elapsed() > LINGER {
                hide(hwnd);
            }
            LRESULT(0)
        }
        // Swipe it up (press, drag up) or scroll up over it: it goes away.
        WM_LBUTTONDOWN => {
            PRESS_Y.store(((lp.0 >> 16) & 0xffff) as i16 as i32, std::sync::atomic::Ordering::SeqCst);
            let _ = SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let start = PRESS_Y.load(std::sync::atomic::Ordering::SeqCst);
            if start != i32::MIN && wp.0 & 0x0001 != 0 {
                let y = ((lp.0 >> 16) & 0xffff) as i16 as i32;
                let s = ui(|u| u.s.max(1.0)).unwrap_or(1.0);
                if start - y > (14.0 * s) as i32 {
                    PRESS_Y.store(i32::MIN, std::sync::atomic::Ordering::SeqCst);
                    let _ = ReleaseCapture();
                    hide(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if ((wp.0 >> 16) & 0xffff) as i16 > 0 {
                hide(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            if PRESS_Y.swap(i32::MIN, std::sync::atomic::Ordering::SeqCst) == i32::MIN {
                // the press already swiped the card away
                return LRESULT(0);
            }
            let p = POINT { x: (lp.0 & 0xffff) as i16 as i32, y: ((lp.0 >> 16) & 0xffff) as i16 as i32 };
            let Some((rect, s, host, edit)) = ui(|u| (u.rect, u.s.max(1.0), HWND(u.host as *mut _), HWND(u.edit as *mut _))) else { return LRESULT(0) };
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            let inside = |r: RECT| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
            if inside(close_rect(w, s)) {
                hide(hwnd);
            } else if inside(field_rect(w, h, s)) {
                let _ = SetForegroundWindow(host);
                let _ = SetFocus(Some(edit));
            } else if let Some(n) = note() {
                // the message itself: open the app
                hide(hwnd);
                super::appwidgets::chip_click(n.key);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
