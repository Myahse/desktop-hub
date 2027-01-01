//! "All windows": every open window on this desktop laid out side by side over a dimmed
//! screen, like Mission Control. The windows glide from where they are into a grid (live,
//! through DWM thumbnails), grow a little under the pointer, and a click goes to one.
//! Esc or a click on the empty space closes it.
//!
//! Hot corners live here too: push the pointer into a screen corner and hold it a moment.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};

use windows::core::{w, BOOL};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY,
    DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, SelectObject,
    SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, SetFocus, KEYEVENTF_KEYUP, VK_D, VK_ESCAPE, VK_LWIN};
use windows::Win32::UI::WindowsAndMessaging::*;

type Hthumb = isize;

static OPEN: AtomicBool = AtomicBool::new(false);
static WIN: AtomicIsize = AtomicIsize::new(0);

/// Opens the overview, or closes it if it is open.
pub fn toggle() {
    if OPEN.swap(true, Ordering::SeqCst) {
        let h = WIN.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        return;
    }
    let ok = std::thread::Builder::new().name("overview".into()).spawn(|| {
        unsafe { run() };
        WIN.store(0, Ordering::SeqCst);
        OPEN.store(false, Ordering::SeqCst);
    });
    if ok.is_err() {
        OPEN.store(false, Ordering::SeqCst);
    }
}

struct Tile {
    hwnd: HWND,
    thumb: Hthumb,
    title: String,
    /// Where the window is on screen, and its place in the grid (both overlay coords).
    from: RECT,
    to: RECT,
}

struct State {
    hwnd: HWND,
    tiles: Vec<Tile>,
    opened: Instant,
    /// Closing: when, and the window to go to.
    closing: Option<(Instant, Option<HWND>)>,
    hot: Option<usize>,
    hot_mix: Vec<f32>,
    origin: (i32, i32),
}

thread_local! {
    static ST: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) };
}

const OPEN_S: f32 = 0.24;
const CLOSE_S: f32 = 0.2;
const TIMER: usize = 1;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn lerp_rect(a: RECT, b: RECT, t: f32) -> RECT {
    let l = |x: i32, y: i32| x + ((y - x) as f32 * t).round() as i32;
    RECT { left: l(a.left, b.left), top: l(a.top, b.top), right: l(a.right, b.right), bottom: l(a.bottom, b.bottom) }
}

fn grow(r: RECT, k: f32) -> RECT {
    let (dx, dy) = (((r.right - r.left) as f32 * k) as i32, ((r.bottom - r.top) as f32 * k) as i32);
    RECT { left: r.left - dx, top: r.top - dy, right: r.right + dx, bottom: r.bottom + dy }
}

/// The screen the pointer is on, so hot corners and the overview work on every screen
/// (the taskbar can follow the mouse there).
unsafe fn monitor() -> RECT {
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(mon, &mut mi);
    mi.rcMonitor
}

/// Windows that belong in the overview: shown, not minimized, on this virtual desktop,
/// ordinary app windows (not tool windows, not ours).
unsafe fn windows_now() -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> BOOL {
        let out = &mut *(lp.0 as *mut Vec<HWND>);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 || style & WS_CHILD.0 != 0 || GetWindowTextLengthW(hwnd) == 0 {
            return BOOL(1);
        }
        if GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
            return BOOL(1);
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return BOOL(1);
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") {
            return BOOL(1);
        }
        out.push(hwnd);
        BOOL(1)
    }
    let mut out: Vec<HWND> = Vec::new();
    let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    out
}

unsafe fn frame_of(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

/// Lays `sizes` out in rows over `area`, each scaled to fit its cell; returns the rects.
fn grid(area: RECT, sizes: &[(i32, i32)], gap: i32, label: i32) -> Vec<RECT> {
    let n = sizes.len().max(1);
    let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
    // the column count that makes the cells closest to the screen's shape
    let mut best = (1usize, 0.0f32);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let cw = (aw - gap as f32 * (cols as f32 - 1.0)) / cols as f32;
        let ch = (ah - gap as f32 * (rows as f32 - 1.0)) / rows as f32 - label as f32;
        let fit = sizes.iter().map(|&(w, h)| (cw / w.max(1) as f32).min(ch / h.max(1) as f32).min(1.0)).fold(f32::MAX, f32::min);
        if fit > best.1 {
            best = (cols, fit);
        }
    }
    let cols = best.0;
    let rows = n.div_ceil(cols);
    let cw = (aw - gap as f32 * (cols as f32 - 1.0)) / cols as f32;
    let ch = (ah - gap as f32 * (rows as f32 - 1.0)) / rows as f32;
    let mut out = Vec::new();
    for (i, &(w, h)) in sizes.iter().enumerate() {
        let (row, col) = (i / cols, i % cols);
        // the last row is centred
        let in_row = if row == rows - 1 { n - row * cols } else { cols };
        let row_w = in_row as f32 * cw + (in_row as f32 - 1.0) * gap as f32;
        let x0 = area.left as f32 + (aw - row_w) / 2.0 + col as f32 * (cw + gap as f32);
        let y0 = area.top as f32 + row as f32 * (ch + gap as f32);
        let k = (cw / w.max(1) as f32).min((ch - label as f32) / h.max(1) as f32).min(1.0);
        let (tw, th) = (w as f32 * k, h as f32 * k);
        let x = x0 + (cw - tw) / 2.0;
        let y = y0 + (ch - label as f32 - th) / 2.0;
        out.push(RECT { left: x as i32, top: y as i32, right: (x + tw) as i32, bottom: (y + th) as i32 });
    }
    out
}

unsafe fn run() {
    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc_),
        hInstance: hinst.into(),
        lpszClassName: w!("DesktopHubOverview"),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let mon = monitor();
    let (mw, mh) = (mon.right - mon.left, mon.bottom - mon.top);
    let Ok(hwnd) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
        w!("DesktopHubOverview"),
        w!("All windows"),
        WS_POPUP,
        mon.left,
        mon.top,
        mw,
        mh,
        None,
        None,
        Some(hinst.into()),
        None,
    ) else {
        return;
    };
    WIN.store(hwnd.0 as isize, Ordering::SeqCst);
    // a dim veil (its alpha also softens the titles drawn on it; the windows stay solid)
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);

    let wins = windows_now();
    let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let pad = (64.0 * dpi) as i32;
    let area = RECT { left: pad, top: pad, right: mw - pad, bottom: mh - pad - (40.0 * dpi) as i32 };
    let frames: Vec<RECT> = wins.iter().map(|&h| frame_of(h)).collect();
    let sizes: Vec<(i32, i32)> = frames.iter().map(|r| (r.right - r.left, r.bottom - r.top)).collect();
    let places = grid(area, &sizes, (28.0 * dpi) as i32, (28.0 * dpi) as i32);
    let mut tiles = Vec::new();
    for ((&h, f), to) in wins.iter().zip(&frames).zip(places) {
        let Ok(thumb) = DwmRegisterThumbnail(hwnd, h) else { continue };
        let mut buf = [0u16; 200];
        let n = GetWindowTextW(h, &mut buf) as usize;
        let from = RECT { left: f.left - mon.left, top: f.top - mon.top, right: f.right - mon.left, bottom: f.bottom - mon.top };
        tiles.push(Tile { hwnd: h, thumb, title: String::from_utf16_lossy(&buf[..n]), from, to });
    }
    let n = tiles.len();
    ST.with(|s| {
        *s.borrow_mut() = Some(State { hwnd, tiles, opened: Instant::now(), closing: None, hot: None, hot_mix: vec![0.0; n], origin: (mon.left, mon.top) })
    });
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(hwnd));
    frame();
    SetTimer(Some(hwnd), TIMER, 15, None);

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    ST.with(|s| {
        let was = s.borrow_mut().take();
        if let Some(st) = was {
            for t in &st.tiles {
                let _ = DwmUnregisterThumbnail(t.thumb);
            }
        }
    });
    let _ = DestroyWindow(hwnd);
}

/// Places every thumbnail for this moment, and the veil's darkness.
unsafe fn frame() {
    // What reaches other windows waits until the state is let go: bringing one to the front
    // makes Windows tell this one at once that it lost the focus, and that wants the state too.
    let now = ST.with(|s| {
        let mut s = s.try_borrow_mut().ok()?;
        let st = s.as_mut()?;
        let open_t = ease(st.opened.elapsed().as_secs_f32() / OPEN_S);
        let (t, finished, go) = match st.closing {
            Some((at, go)) => {
                let c = (at.elapsed().as_secs_f32() / CLOSE_S).min(1.0);
                (open_t * (1.0 - ease(c)), c >= 1.0, go)
            }
            None => (open_t, false, None),
        };
        for (i, tile) in st.tiles.iter().enumerate() {
            let to = if st.hot == Some(i) { 1.0 } else { 0.0 };
            let m = &mut st.hot_mix[i];
            *m += (to - *m) * 0.3;
            if (to - *m).abs() < 0.01 {
                *m = to;
            }
            let r = grow(lerp_rect(tile.from, tile.to, t), 0.035 * *m * t);
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: r,
                fVisible: true.into(),
                opacity: 255,
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            let _ = DwmUpdateThumbnailProperties(tile.thumb, &props);
        }
        Some((st.hwnd, t, finished, go))
    });
    let Some((hwnd, t, finished, go)) = now else { return };
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), (t * 190.0) as u8, LWA_ALPHA);
    let _ = InvalidateRect(Some(hwnd), None, false);
    if finished {
        // (once: the timer would come here again)
        let _ = KillTimer(Some(hwnd), TIMER);
        if let Some(h) = go {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
        let _ = PostMessageW(Some(hwnd), WM_QUIT_OVERVIEW, WPARAM(0), LPARAM(0));
    }
}

const WM_QUIT_OVERVIEW: u32 = WM_APP + 7;

fn close(go: Option<HWND>) {
    ST.with(|s| {
        if let Some(st) = s.try_borrow_mut().ok().as_mut().and_then(|s| s.as_mut()) {
            if st.closing.is_none() {
                st.closing = Some((Instant::now(), go));
                st.hot = None;
            }
        }
    });
}

fn hit(x: i32, y: i32) -> Option<usize> {
    ST.with(|s| {
        let s = s.try_borrow().ok()?;
        let st = s.as_ref()?;
        st.tiles.iter().position(|t| x >= t.to.left && x < t.to.right && y >= t.to.top && y < t.to.bottom)
    })
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            frame();
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
            let h = hit(x, y);
            ST.with(|s| {
                if let Some(st) = s.try_borrow_mut().ok().as_mut().and_then(|s| s.as_mut()) {
                    if st.closing.is_none() {
                        st.hot = h;
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
            let go = hit(x, y).and_then(|i| ST.with(|s| s.try_borrow().ok()?.as_ref().and_then(|st| st.tiles.get(i)).map(|t| t.hwnd)));
            close(go);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            close(None);
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
            close(None);
            LRESULT(0)
        }
        WM_ACTIVATE if (wp.0 & 0xffff) == 0 => {
            // another window took over (Alt+Tab, a notification): go away
            close(None);
            LRESULT(0)
        }
        WM_CLOSE => {
            close(None);
            LRESULT(0)
        }
        WM_QUIT_OVERVIEW => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let black = CreateSolidBrush(COLORREF(0x00100c0a));
            FillRect(dc, &rc, black);
            let _ = DeleteObject(HGDIOBJ(black.0));
            let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as i32;
            let font = CreateFontW(-(14 * dpi / 96), 0, 0, 0, 600, 0, 0, 0, Default::default(), Default::default(), Default::default(), Default::default(), 0, w!("Segoe UI Variable Text"));
            let old = SelectObject(dc, HGDIOBJ(font.0));
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00ffffff));
            ST.with(|s| {
                if let Some(st) = s.try_borrow().ok().as_ref().and_then(|s| s.as_ref()) {
                    let t = ease(st.opened.elapsed().as_secs_f32() / OPEN_S);
                    if t > 0.6 && st.closing.is_none() {
                        for tile in &st.tiles {
                            let mut r = RECT { left: tile.to.left - 20, top: tile.to.bottom + 6 * dpi / 96, right: tile.to.right + 20, bottom: tile.to.bottom + 30 * dpi / 96 };
                            let mut text: Vec<u16> = tile.title.encode_utf16().collect();
                            DrawTextW(dc, &mut text, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                        }
                        if st.tiles.is_empty() {
                            let mut text: Vec<u16> = "No open windows".encode_utf16().collect();
                            let mut r = rc;
                            DrawTextW(dc, &mut text, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                        }
                    }
                    let _ = st.origin;
                }
            });
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ——— Hot corners ———

/// What a corner does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    Nothing,
    Overview,
    Desktop,
    Start,
    Search,
    Notifications,
}

static CORNERS_ON: AtomicBool = AtomicBool::new(false);
/// What each corner does (top-left, top-right, bottom-left, bottom-right), from the settings.
static CORNER_MAP: std::sync::Mutex<[Corner; 4]> = std::sync::Mutex::new([Corner::Overview, Corner::Desktop, Corner::Start, Corner::Search]);

pub fn set_corners(ids: &[String; 4]) {
    let pick = |id: &str| match id {
        "overview" => Corner::Overview,
        "desktop" => Corner::Desktop,
        "start" => Corner::Start,
        "search" => Corner::Search,
        "notifications" => Corner::Notifications,
        _ => Corner::Nothing,
    };
    if let Ok(mut m) = CORNER_MAP.lock() {
        *m = [pick(&ids[0]), pick(&ids[1]), pick(&ids[2]), pick(&ids[3])];
    }
}

/// Watches the pointer (a cheap position read, 10 times a second) and acts when it rests
/// in a corner. `act` runs Start and Search on the taskbar's thread.
pub fn start_corners(act: fn(Corner)) {
    if CORNERS_ON.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("hot-corners".into()).spawn(move || {
        // top-left, top-right, bottom-left, bottom-right
        let mut at: Option<(usize, Instant)> = None;
        let mut fired = false;
        while CORNERS_ON.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(100));
            if !crate::native::desktop_active() {
                continue;
            }
            let mut p = POINT::default();
            unsafe {
                if GetCursorPos(&mut p).is_err() {
                    continue;
                }
            }
            let mon = unsafe { monitor() };
            let near = |a: i32, b: i32| (a - b).abs() <= 1;
            let corner = match (near(p.x, mon.left), near(p.x, mon.right - 1), near(p.y, mon.top), near(p.y, mon.bottom - 1)) {
                (true, _, true, _) => Some(0),
                (_, true, true, _) => Some(1),
                (true, _, _, true) => Some(2),
                (_, true, _, true) => Some(3),
                _ => None,
            };
            match (corner, at) {
                (None, _) => {
                    at = None;
                    fired = false;
                }
                (Some(c), Some((was, since))) if c == was => {
                    // rest there a moment; not while a button is held (dragging) or a game is full screen
                    let held = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x01) } < 0;
                    if !fired && !held && since.elapsed() >= Duration::from_millis(220) && !fullscreen_app() {
                        fired = true;
                        let what = CORNER_MAP.lock().map(|m| m[c]).unwrap_or(Corner::Nothing);
                        match what {
                            Corner::Overview => toggle(),
                            Corner::Desktop => show_desktop(),
                            Corner::Nothing => {}
                            other => act(other),
                        }
                    }
                }
                (Some(c), _) => at = Some((c, Instant::now())),
            }
        }
    });
}

#[allow(dead_code)]
pub fn stop_corners() {
    CORNERS_ON.store(false, Ordering::SeqCst);
}

/// Win+D: every window down (again: back up).
fn show_desktop() {
    unsafe {
        keybd_event(VK_LWIN.0 as u8, 0, Default::default(), 0);
        keybd_event(VK_D.0 as u8, 0, Default::default(), 0);
        keybd_event(VK_D.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// The window in front covers the whole screen (a game, a video): corners stay quiet.
fn fullscreen_app() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "LucentNativeDesk" | "DesktopHubOverview" | "MomoSnip") {
            return false;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(fg, &mut r);
        let mon = monitor();
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        r.left <= mon.left && r.top <= mon.top && r.right >= mon.right && r.bottom >= mon.bottom && style & WS_CAPTION.0 != WS_CAPTION.0
    }
}
