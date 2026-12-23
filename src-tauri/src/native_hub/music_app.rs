//! Music's own window, beside the Hub: no title bar, only the page (`pages/music.rs`), from
//! edge to edge. Drag it by any empty spot, resize it by its edges, or let it fill the
//! screen. It has its own thread and drawing engine, and closing it frees everything (the
//! music goes on).

use super::pages::music::Music;
use super::pages::Ctx;
use super::ui::{inside, th, Images, Input, Ui, UiState};
use crate::db::{get_setting, set_setting, DbState};
use crate::native_bar::gfx::{rect, Gfx, Layer};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use tauri::{AppHandle, Manager};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_WAKE: u32 = WM_APP + 81;
const WM_FRONT: u32 = WM_APP + 82;
/// wparam: 1 to fill the screen, 0 to come back.
const WM_FULL: u32 = WM_APP + 83;
const TIMER_FRAME: usize = 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Where the window was: "x,y,w,h" in pixels.
const PLACE: &str = "music_window";

static RUNNING: AtomicBool = AtomicBool::new(false);
static WIN: AtomicIsize = AtomicIsize::new(0);
static FULL: AtomicBool = AtomicBool::new(false);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn post(msg: u32, w: usize) {
    let h = WIN.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(w), LPARAM(0));
        }
    }
}

pub fn wake() {
    post(WM_WAKE, 0);
}

pub fn hwnd() -> Option<isize> {
    Some(WIN.load(Ordering::SeqCst)).filter(|h| *h != 0)
}

pub fn is_full() -> bool {
    FULL.load(Ordering::SeqCst)
}

pub fn set_full(on: bool) {
    post(WM_FULL, on as usize);
}

/// It fills the screen and is in front.
pub fn covers_screen() -> bool {
    is_full() && unsafe { GetForegroundWindow().0 as isize } == WIN.load(Ordering::SeqCst)
}

/// Opens the window, or brings it to the front.
pub fn open(app: &AppHandle) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        post(WM_FRONT, 0);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = run(app) {
            eprintln!("[music] {e}");
        }
        WIN.store(0, Ordering::SeqCst);
        FULL.store(false, Ordering::SeqCst);
        RUNNING.store(false, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(500));
        crate::native_bar::gfx::trim();
    });
}

struct App {
    app: AppHandle,
    hwnd: HWND,
    gfx: Gfx,
    layer: Layer,
    scale: f32,
    input: Input,
    ui: UiState,
    images: Images,
    page: Music,
    interactive: Vec<D2D_RECT_F>,
    hand: bool,
    tracking: bool,
    timer_ms: Option<u32>,
    before_full: Option<WINDOWPLACEMENT>,
}

/// "x,y,w,h" back to a rectangle.
fn parse_place(s: &str) -> Option<RECT> {
    let n: Vec<i32> = s.split(',').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    match n[..] {
        [x, y, w, h] if w > 300 && h > 200 => Some(RECT { left: x, top: y, right: x + w, bottom: y + h }),
        _ => None,
    }
}

fn run(app: AppHandle) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = w!("DesktopHubMusic");
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(proc_),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            class,
            w!("Music"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1120,
            700,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| e.to_string())?;
        WIN.store(hwnd.0 as isize, Ordering::SeqCst);
        let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let (dark, corners) = (1i32, 2i32);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as _, 4);
        let made = Gfx::new().and_then(|g| Layer::new(&g, hwnd).map(|l| (g, l)));
        let (gfx, layer) = match made {
            Ok(m) => m,
            Err(e) => {
                let _ = DestroyWindow(hwnd);
                return Err(format!("graphics: {e}"));
            }
        };
        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;

        // where it was last time, if that is still on a screen; else in the middle
        let saved = app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), PLACE).ok()).and_then(|s| parse_place(&s)).filter(|r| !MonitorFromRect(r, MONITOR_DEFAULTTONULL).is_invalid());
        let place = saved.or_else(|| {
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool().then(|| {
                let a = info.rcWork;
                let w = ((1120.0 * scale) as i32).min(a.right - a.left - 40);
                let h = ((700.0 * scale) as i32).min(a.bottom - a.top - 40);
                let (x, y) = (a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - h) / 2);
                RECT { left: x, top: y, right: x + w, bottom: y + h }
            })
        });
        if let Some(r) = place {
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_FRAMECHANGED);
        }

        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let it = App {
            app,
            hwnd,
            gfx,
            layer,
            scale,
            input: Input::default(),
            ui: UiState::default(),
            images: Images::new(wake),
            page: Music::new(),
            interactive: Vec::new(),
            hand: false,
            tracking: false,
            timer_ms: None,
            before_full: None,
        };
        APP.with(|a| *a.borrow_mut() = Some(it));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        with(|a| a.render());
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|a| *a.borrow_mut() = None);
    }
    Ok(())
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if let Some(Some(r)) = with(|a| a.handle(msg, wparam, lparam)) {
        return r;
    }
    match msg {
        WM_NCCALCSIZE if wparam.0 != 0 => {
            // no system frame (maximized, Windows pushes the frame off screen: keep inside)
            if IsZoomed(hwnd).as_bool() {
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                let dpi = GetDpiForWindow(hwnd);
                let frame = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                let r = &mut params.rgrc[0];
                r.left += frame;
                r.top += frame;
                r.right -= frame;
                r.bottom -= frame;
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl App {
    fn dips(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xffff) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
        (x / self.scale, y / self.scale)
    }

    fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        unsafe {
            match msg {
                WM_NCHITTEST => {
                    if is_full() || IsZoomed(self.hwnd).as_bool() {
                        return Some(LRESULT(HTCLIENT as isize));
                    }
                    let mut pt = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
                    let _ = ScreenToClient(self.hwnd, &mut pt);
                    let (x, y) = (pt.x as f32 / self.scale, pt.y as f32 / self.scale);
                    let mut c = RECT::default();
                    let _ = GetClientRect(self.hwnd, &mut c);
                    let (w, h) = (c.right as f32 / self.scale, c.bottom as f32 / self.scale);
                    let e = 7.0;
                    let hit = match (x < e, x > w - e, y < e, y > h - e) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, _, _, _) => HTLEFT,
                        (_, true, _, _) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => HTCLIENT,
                    };
                    return Some(LRESULT(hit as isize));
                }
                WM_GETMINMAXINFO => {
                    let info = &mut *(lparam.0 as *mut MINMAXINFO);
                    info.ptMinTrackSize = POINT { x: (780.0 * self.scale) as i32, y: (520.0 * self.scale) as i32 };
                    return DONE;
                }
                WM_DPICHANGED => {
                    self.scale = ((wparam.0 & 0xffff) as f32) / 96.0;
                    let r = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                WM_MOUSEMOVE => {
                    self.input.mouse = self.dips(lparam);
                    if !self.tracking {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                        self.tracking = true;
                    }
                }
                WM_MOUSELEAVE => {
                    self.tracking = false;
                    self.input.mouse = (-1.0, -1.0);
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    let p = self.dips(lparam);
                    self.input.mouse = p;
                    let empty = !self.interactive.iter().any(|r| inside(r, p.0, p.1));
                    if empty && !self.page.wants_clicks() && !is_full() {
                        // an empty spot moves the window (posted: Windows' own move loop then
                        // runs outside of here, so the page goes on drawing)
                        self.ui.focus = None;
                        let mut at = POINT::default();
                        let _ = GetCursorPos(&mut at);
                        let to = ((at.y as u32 as usize & 0xffff) << 16) | (at.x as u32 as usize & 0xffff);
                        let kind = if msg == WM_LBUTTONDBLCLK { WM_NCLBUTTONDBLCLK } else { WM_NCLBUTTONDOWN };
                        let _ = PostMessageW(Some(self.hwnd), kind, WPARAM(HTCAPTION as usize), LPARAM(to as isize));
                        return DONE;
                    }
                    self.input.down = true;
                    self.input.down_at = Some(p);
                    self.input.double |= msg == WM_LBUTTONDBLCLK;
                    SetCapture(self.hwnd);
                }
                WM_LBUTTONUP => {
                    let p = self.dips(lparam);
                    self.input.mouse = p;
                    self.input.down = false;
                    self.input.click = Some(p);
                    let _ = ReleaseCapture();
                    self.render();
                    self.input.down_at = None;
                }
                WM_MOUSEWHEEL => self.input.wheel += ((wparam.0 >> 16) & 0xffff) as i16 as f32 / 120.0 * 60.0,
                WM_CHAR => match char::from_u32(wparam.0 as u32) {
                    Some(c) => self.input.chars.push(c),
                    None => return DONE,
                },
                WM_KEYDOWN => {
                    self.input.ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                    self.input.keys.push(wparam.0 as u16);
                }
                WM_SETCURSOR => {
                    if (lparam.0 & 0xffff) as u32 == HTCLIENT && self.hand {
                        if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                            SetCursor(Some(c));
                            return Some(LRESULT(1));
                        }
                    }
                    return None;
                }
                WM_FULL => self.fill_screen(wparam.0 == 1),
                WM_FRONT => {
                    let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                    let _ = SetForegroundWindow(self.hwnd);
                }
                WM_CLOSE => {
                    self.keep_place();
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    let _ = DestroyWindow(self.hwnd);
                    return DONE;
                }
                WM_WAKE | WM_SIZE => {}
                WM_TIMER if wparam.0 == TIMER_FRAME => {}
                _ => return None,
            }
        }
        self.render();
        DONE
    }

    fn keep_place(&self) {
        let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut r = RECT::default();
        unsafe {
            if let Some(before) = &self.before_full {
                p = *before;
            } else {
                let _ = GetWindowPlacement(self.hwnd, &mut p);
            }
            let normal = self.before_full.is_none() && !IsZoomed(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool();
            if normal {
                let _ = GetWindowRect(self.hwnd, &mut r);
            } else {
                r = p.rcNormalPosition;
            }
        }
        let place = format!("{},{},{},{}", r.left, r.top, r.right - r.left, r.bottom - r.top);
        let _ = set_setting(&self.app.state::<DbState>().lock(), PLACE, &place);
    }

    /// Covers the whole screen, or puts the window back.
    fn fill_screen(&mut self, on: bool) {
        if on == self.before_full.is_some() {
            return;
        }
        unsafe {
            let corners: i32 = if on { 1 } else { 2 };
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as _, 4);
            FULL.store(on, Ordering::SeqCst);
            if on {
                let mut place = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut place);
                self.before_full = Some(place);
                if IsZoomed(self.hwnd).as_bool() {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
                    let m = info.rcMonitor;
                    let _ = SetWindowPos(self.hwnd, None, m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_NOZORDER | SWP_FRAMECHANGED);
                }
            } else if let Some(place) = self.before_full.take() {
                let _ = SetWindowPlacement(self.hwnd, &place);
            }
        }
    }

    fn render(&mut self) {
        let mut r = RECT::default();
        unsafe {
            // minimized: nothing to draw (coming back draws again)
            if IsIconic(self.hwnd).as_bool() {
                if self.timer_ms.take().is_some() {
                    let _ = KillTimer(Some(self.hwnd), TIMER_FRAME);
                }
                return;
            }
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let (pw, ph) = (r.right.max(1) as u32, r.bottom.max(1) as u32);
        let (w, h) = (pw as f32 / self.scale, ph as f32 / self.scale);
        self.images.take(&self.gfx);
        let Ok(dc) = self.layer.begin(&self.gfx, pw, ph, self.scale) else { return };
        let mut ui = Ui::new(&mut self.gfx, &dc, &self.input, &mut self.ui, &mut self.images);
        let mut ctx = Ctx { app: &self.app, area: rect(0.0, 0.0, w, h), goto: None };
        self.page.paint(&mut ui, &mut ctx);
        // the window's buttons, only while the pointer is on it
        if self.input.mouse.0 >= 0.0 {
            for (i, icon) in ["close", "min"].into_iter().enumerate() {
                if ui.icon_button(rect(w - 42.0 - i as f32 * 34.0, 12.0, 28.0, 28.0), icon, th::SOFT) {
                    unsafe {
                        // posted: they come back in here
                        let _ = match icon {
                            "close" => PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)),
                            _ => PostMessageW(Some(self.hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)),
                        };
                    }
                }
            }
        }
        let interval = if ui.busy { Some(16) } else { ui.wake };
        self.interactive = std::mem::take(&mut ui.interactive);
        self.hand = ui.hand;
        let _ = self.layer.end(&self.gfx);
        self.input.end_frame();
        unsafe {
            match interval {
                Some(ms) if self.timer_ms != Some(ms) => {
                    SetTimer(Some(self.hwnd), TIMER_FRAME, ms, None);
                }
                None if self.timer_ms.is_some() => {
                    let _ = KillTimer(Some(self.hwnd), TIMER_FRAME);
                }
                _ => {}
            }
        }
        self.timer_ms = interval;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn remembers_its_place() {
        let r = super::parse_place("-1200,40,1120,700").unwrap();
        assert_eq!((r.left, r.right, r.bottom), (-1200, -80, 740));
        assert!(super::parse_place("1,2,3,4").is_none() && super::parse_place("x").is_none());
    }
}
