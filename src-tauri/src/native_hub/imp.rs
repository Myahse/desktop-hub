//! The Hub's window, message loop and shell (title bar, widget controls, channels).

use super::pages::{Ctx, Page, Pages, Slot, PAGES};
use super::ui::{fade, th, Btn, Images, Input, Ui, UiState};
use crate::db::{get_setting, set_setting, DbState};
use crate::native_bar::gfx::{rect, ChildLayer, Gfx};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use tauri::{AppHandle, Manager};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_HUB_WAKE: u32 = WM_APP + 71;
const WM_HUB_SHOW: u32 = WM_APP + 72;
const WM_HUB_HIDE: u32 = WM_APP + 73;
const WM_HUB_TOGGLE: u32 = WM_APP + 74;
/// wparam: the channel's index in PAGES.
const WM_HUB_PAGE: u32 = WM_APP + 75;

pub enum Start {
    Show,
    Toggle,
    Page(usize),
}
const TIMER_FRAME: usize = 1;
/// (Windows counts in steps of 15.6 ms: 16 would be every other one)
const FRAME_MS: u32 = 15;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Height of the title bar and width of the channels column, in DIPs.
const TITLE_H: f32 = 56.0;
const SIDE_W: f32 = 212.0;

static RUNNING: AtomicBool = AtomicBool::new(false);
static HUB_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn glass_changed() {
    let h = HUB_HWND.load(Ordering::SeqCst);
    if h != 0 {
        super::ui::clear_behind(HWND(h as *mut _), true);
        wake();
    }
}

thread_local! {
    static HUB: RefCell<Option<Hub>> = const { RefCell::new(None) };
}

pub fn wake() {
    post(WM_HUB_WAKE);
    super::own_window::wake_all();
}

fn post(msg: u32) {
    post_w(msg, 0);
}

fn post_w(msg: u32, w: usize) {
    let h = HUB_HWND.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(w), LPARAM(0));
        }
    }
}

pub fn hwnd() -> Option<isize> {
    let h = HUB_HWND.load(Ordering::SeqCst);
    (h != 0).then_some(h)
}

pub fn hide() {
    post(WM_HUB_HIDE);
}

/// What the Hub should do once its window exists (it may still be starting).
static PENDING: std::sync::Mutex<Option<(u32, usize)>> = std::sync::Mutex::new(None);

pub fn open(app: &AppHandle, start: Start) {
    let (msg, w) = match start {
        Start::Show => (WM_HUB_SHOW, 0),
        Start::Toggle => (WM_HUB_TOGGLE, 0),
        Start::Page(i) => (WM_HUB_PAGE, i),
    };
    if RUNNING.swap(true, Ordering::SeqCst) {
        if HUB_HWND.load(Ordering::SeqCst) != 0 {
            post_w(msg, w);
        } else if let Ok(mut p) = PENDING.lock() {
            *p = Some((msg, w));
        }
        return;
    }
    if msg == WM_HUB_PAGE {
        if let Ok(mut p) = PENDING.lock() {
            *p = Some((msg, w));
        }
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = run(app) {
            eprintln!("[native-hub] {e}");
        }
        RUNNING.store(false, Ordering::SeqCst);
        HUB_HWND.store(0, Ordering::SeqCst);
    });
}

/// The shell's own state: the widget controls in the title bar.
struct Shell {
    pin_open: bool,
    notify: bool,
    island: bool,
    on_top: bool,
    msg: Option<String>,
    busy: bool,
    loaded: Slot<(bool, bool, bool, bool, bool)>,
    done: Slot<Result<Option<bool>, String>>,
}

struct Hub {
    app: AppHandle,
    hwnd: HWND,
    gfx: Gfx,
    /// The page, and the bent rims of its glass under it.
    layer: ChildLayer,
    back: super::ui::Back,
    scale: f32,
    input: Input,
    ui: UiState,
    images: Images,
    page: Page,
    pages: Pages,
    shell: Shell,
    interactive: Vec<D2D_RECT_F>,
    hand: bool,
    tracking: bool,
    timer_ms: Option<u32>,
    nav_y: Option<f32>,
}

fn run(app: AppHandle) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = w!("DesktopHubNativeHub");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(hub_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            class,
            w!("Hub"),
            // (without its system menu: Windows would draw its own buttons under ours)
            WS_OVERLAPPEDWINDOW & !WS_SYSMENU,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            760,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| e.to_string())?;
        HUB_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

        // Glass behind the whole window, dark, with rounded corners.
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        super::ui::read_glass(&app);
        super::ui::clear_behind(hwnd, true);

        let gfx = Gfx::apart().map_err(|e| format!("graphics: {e}"))?;
        super::ui::read_wallpaper(&gfx);
        SetTimer(Some(hwnd), super::ui::TIMER_BEHIND, 350, None);
        let back = super::ui::Back::new(&gfx, hwnd).map_err(|e| format!("composition: {e}"))?;
        let layer = back.layer.child(&gfx).map_err(|e| format!("composition: {e}"))?;
        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;

        // Centre on the screen, sized for it.
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(mon, &mut info).as_bool() {
            let wa = info.rcWork;
            let w = ((1180.0 * scale) as i32).min(wa.right - wa.left - 40);
            let h = ((760.0 * scale) as i32).min(wa.bottom - wa.top - 40);
            let _ = SetWindowPos(hwnd, None, wa.left + (wa.right - wa.left - w) / 2, wa.top + (wa.bottom - wa.top - h) / 2, w, h, SWP_NOZORDER | SWP_FRAMECHANGED);
        }

        let shell = Shell {
            pin_open: false,
            notify: true,
            island: true,
            on_top: false,
            msg: None,
            busy: false,
            loaded: Slot::new(),
            done: Slot::new(),
        };
        {
            let app = app.clone();
            shell.loaded.load(move || {
                let db = app.state::<DbState>();
                let brief = crate::commands::should_show_brief_first(app.state()).unwrap_or(true);
                let on_top = get_setting(&db.lock(), "always_on_top").map(|v| v == "1").unwrap_or(false);
                let pin = crate::pin::get_pin_settings(app.state()).ok();
                let open = crate::pin::pin_is_open(app.clone()) || pin.as_ref().is_some_and(|p| p.pinned);
                (
                    brief,
                    on_top,
                    pin.as_ref().map(|p| p.notifications).unwrap_or(true),
                    pin.as_ref().map(|p| p.top_bar != "minimal_bar").unwrap_or(true),
                    open,
                )
            });
        }
        let hub = Hub {
            app,
            hwnd,
            gfx,
            layer,
            back,
            scale,
            input: Input::default(),
            ui: UiState::default(),
            images: Images::new(wake),
            page: Page::Brief,
            pages: Pages::new(),
            shell,
            interactive: Vec::new(),
            hand: false,
            tracking: false,
            timer_ms: None,
            nav_y: None,
        };
        HUB.with(|h| *h.borrow_mut() = Some(hub));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        with_hub(|h| h.render());
        if let Some((msg, w)) = PENDING.lock().ok().and_then(|mut p| p.take()) {
            post_w(msg, w);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // its pictures go first, then its graphics device with all the memory it took
        crate::native_bar::gfx::forget_copies();
        if let Some(Hub { gfx, layer, back, images, page, pages, .. }) = HUB.with(|h| h.borrow_mut().take()) {
            drop((images, page, pages, layer, back));
            gfx.settle();
        }
    }
    Ok(())
}

fn with_hub<R>(f: impl FnOnce(&mut Hub) -> R) -> Option<R> {
    HUB.with(|h| h.try_borrow_mut().ok().and_then(|mut h| h.as_mut().map(f)))
}

unsafe extern "system" fn hub_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if let Some(Some(r)) = with_hub(|h| h.handle(msg, wparam, lparam)) {
        return r;
    }
    match msg {
        WM_NCCALCSIZE if wparam.0 != 0 => {
            // No system frame: the content fills the window (inset when maximized,
            // where Windows pushes the frame off screen).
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
        // (Windows turns the glass grey in a window that isn't the active one)
        WM_NCACTIVATE if super::ui::glass() => DefWindowProcW(hwnd, msg, WPARAM(1), LPARAM(-1)),
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl Hub {
    fn dips(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xffff) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
        (x / self.scale, y / self.scale)
    }

    fn size(&self) -> (f32, f32) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        ((r.right - r.left) as f32 / self.scale, (r.bottom - r.top) as f32 / self.scale)
    }

    fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        unsafe {
            match msg {
                WM_NCHITTEST => {
                    let mut pt = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
                    let _ = ScreenToClient(self.hwnd, &mut pt);
                    let (x, y) = (pt.x as f32 / self.scale, pt.y as f32 / self.scale);
                    let (w, h) = self.size();
                    if !IsZoomed(self.hwnd).as_bool() {
                        let e = 7.0;
                        let (l, r, t, b) = (x < e, x > w - e, y < e, y > h - e);
                        let hit = match (l, r, t, b) {
                            (true, _, true, _) => HTTOPLEFT,
                            (_, true, true, _) => HTTOPRIGHT,
                            (true, _, _, true) => HTBOTTOMLEFT,
                            (_, true, _, true) => HTBOTTOMRIGHT,
                            (true, _, _, _) => HTLEFT,
                            (_, true, _, _) => HTRIGHT,
                            (_, _, true, _) => HTTOP,
                            (_, _, _, true) => HTBOTTOM,
                            _ => HTNOWHERE,
                        };
                        if hit != HTNOWHERE {
                            return Some(LRESULT(hit as isize));
                        }
                    }
                    if y < TITLE_H && !self.interactive.iter().any(|r| super::ui::inside(r, x, y)) {
                        return Some(LRESULT(HTCAPTION as isize));
                    }
                    Some(LRESULT(HTCLIENT as isize))
                }
                WM_GETMINMAXINFO => {
                    let info = &mut *(lparam.0 as *mut MINMAXINFO);
                    info.ptMinTrackSize = POINT { x: (880.0 * self.scale) as i32, y: (650.0 * self.scale) as i32 };
                    Some(LRESULT(0))
                }
                WM_SIZE => {
                    self.render();
                    Some(LRESULT(0))
                }
                WM_DPICHANGED => {
                    self.scale = ((wparam.0 & 0xffff) as f32) / 96.0;
                    let r = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    self.render();
                    Some(LRESULT(0))
                }
                WM_MOUSEMOVE => {
                    self.input.mouse = self.dips(lparam);
                    if !self.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                        self.tracking = true;
                    }
                    self.render();
                    Some(LRESULT(0))
                }
                WM_MOUSELEAVE => {
                    self.tracking = false;
                    self.input.mouse = (-1.0, -1.0);
                    self.render();
                    Some(LRESULT(0))
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    let p = self.dips(lparam);
                    self.input.mouse = p;
                    self.input.down = true;
                    self.input.down_at = Some(p);
                    if msg == WM_LBUTTONDBLCLK {
                        self.input.double = true;
                    }
                    SetCapture(self.hwnd);
                    self.render();
                    Some(LRESULT(0))
                }
                WM_LBUTTONUP => {
                    let p = self.dips(lparam);
                    self.input.mouse = p;
                    self.input.down = false;
                    self.input.click = Some(p);
                    let _ = ReleaseCapture();
                    self.render();
                    self.input.down_at = None;
                    self.render();
                    Some(LRESULT(0))
                }
                WM_RBUTTONUP => {
                    self.input.right_click = Some(self.dips(lparam));
                    self.render();
                    Some(LRESULT(0))
                }
                WM_MOUSEWHEEL => {
                    let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                    self.input.wheel += delta / 120.0 * 60.0;
                    self.render();
                    Some(LRESULT(0))
                }
                WM_CHAR => {
                    if let Some(c) = char::from_u32(wparam.0 as u32) {
                        self.input.chars.push(c);
                        self.render();
                    }
                    Some(LRESULT(0))
                }
                WM_KEYDOWN => {
                    self.input.ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                    self.input.keys.push(wparam.0 as u16);
                    self.render();
                    Some(LRESULT(0))
                }
                WM_SETCURSOR => {
                    if (lparam.0 & 0xffff) as u32 == HTCLIENT && self.hand {
                        if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                            SetCursor(Some(c));
                            return Some(LRESULT(1));
                        }
                    }
                    None
                }
                // about to move: its edges bend what will be behind them there
                WM_WINDOWPOSCHANGING => {
                    let p = &*(lparam.0 as *const WINDOWPOS);
                    if !p.flags.contains(SWP_NOMOVE) {
                        self.back.draw(self.hwnd, &self.gfx, &mut self.images, Some((p.x, p.y)));
                    }
                    None
                }
                // (moved, or something else shows behind it)
                WM_MOVE | super::behind::WM_CHANGED => {
                    self.back.draw(self.hwnd, &self.gfx, &mut self.images, None);
                    None
                }
                WM_TIMER if wparam.0 == super::ui::TIMER_BEHIND => {
                    if self.back.look(self.hwnd, &self.gfx, &self.images) {
                        self.render();
                    }
                    Some(LRESULT(0))
                }
                WM_TIMER if wparam.0 == TIMER_FRAME => {
                    self.render();
                    Some(LRESULT(0))
                }
                WM_HUB_WAKE => {
                    self.render();
                    Some(LRESULT(0))
                }
                WM_HUB_SHOW => {
                    let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                    let _ = SetForegroundWindow(self.hwnd);
                    self.render();
                    Some(LRESULT(0))
                }
                WM_HUB_HIDE => {
                    self.close();
                    Some(LRESULT(0))
                }
                WM_HUB_TOGGLE => {
                    let front = GetForegroundWindow() == self.hwnd;
                    if IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() && front {
                        self.close();
                    } else {
                        let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                        let _ = SetForegroundWindow(self.hwnd);
                        self.render();
                    }
                    Some(LRESULT(0))
                }
                WM_HUB_PAGE => {
                    if let Some((p, _, _)) = PAGES.get(wparam.0) {
                        self.page = *p;
                    }
                    let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                    let _ = SetForegroundWindow(self.hwnd);
                    self.render();
                    Some(LRESULT(0))
                }
                // Closing really closes it: its window, drawing engine and pictures all go,
                // so a closed Hub costs nothing. Opening it again takes a moment.
                WM_CLOSE => {
                    self.close();
                    Some(LRESULT(0))
                }
                _ => None,
            }
        }
    }

    /// Closes the Hub for real (its thread ends and everything it held is freed).
    fn close(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = DestroyWindow(self.hwnd);
        }
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            crate::native_bar::gfx::trim();
        });
    }

    fn render(&mut self) {
        // minimized: nothing to draw (coming back draws again)
        if unsafe { IsIconic(self.hwnd).as_bool() } {
            if self.timer_ms.take().is_some() {
                let _ = unsafe { KillTimer(Some(self.hwnd), TIMER_FRAME) };
            }
            self.back.draw(self.hwnd, &self.gfx, &mut self.images, None);
            return;
        }
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let (pw, ph) = ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32);
        let (w, h) = (pw as f32 / self.scale, ph as f32 / self.scale);
        self.take_shell_data();
        self.images.take(&self.gfx);
        super::ui::shape(&mut self.back.layer, (pw, ph), self.scale, unsafe { IsZoomed(self.hwnd).as_bool() });
        let Ok(dc) = self.layer.begin(&self.gfx, pw, ph, self.scale) else { return };
        let page_before = self.page;
        let (interactive, hand, busy) = {
            let mut ui = Ui::new(&mut self.gfx, &dc, &self.input, &mut self.ui, &mut self.images);
            // The glass tint over the system's acrylic, a little lighter at the top.
            ui.ground(rect(0.0, 0.0, w, h), th::TINT);
            if super::ui::glass() {
                // the channels float on a piece of glass of their own
                ui.card(rect(8.0, TITLE_H + 2.0, SIDE_W - 12.0, h - TITLE_H - 12.0), 13.0, false);
            } else {
                ui.fill(rect(0.0, TITLE_H, SIDE_W, h - TITLE_H), 0.0, th::SIDEBAR);
            }
            if !super::ui::glass() {
                ui.fill(rect(0.0, TITLE_H - 1.0, w, 1.0), 0.0, th::EDGE);
                ui.fill(rect(SIDE_W - 1.0, TITLE_H, 1.0, h - TITLE_H), 0.0, th::EDGE);
            }

            let mut ctx = Ctx { app: &self.app, area: rect(SIDE_W + 28.0, TITLE_H + 22.0, w - SIDE_W - 56.0, h - TITLE_H - 40.0), goto: None };
            self.pages.paint(self.page, &mut ui, &mut ctx);
            let goto = ctx.goto;
            paint_shell(&mut ui, &mut self.shell, &self.app, self.hwnd, w, &mut self.page, &mut self.nav_y);
            if let Some(p) = goto {
                self.page = p;
            }
            (std::mem::take(&mut ui.interactive), ui.hand, (ui.busy, ui.wake))
        };
        let (busy, wake) = busy;
        let _ = self.layer.end(&self.gfx);
        self.back.draw(self.hwnd, &self.gfx, &mut self.images, None);
        self.interactive = interactive;
        self.hand = hand;
        self.input.end_frame();
        let animating = busy || self.shell.busy || self.page != page_before;
        // Animations get frames; slow changes (a progress line) a few a second;
        // otherwise nothing is drawn until something happens.
        let interval = if animating { Some(FRAME_MS) } else { wake };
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

    fn take_shell_data(&mut self) {
        if let Some((brief, on_top, notify, island, open)) = self.shell.loaded.take() {
            if !brief {
                self.page = Page::News;
            }
            self.shell.on_top = on_top;
            self.shell.notify = notify;
            self.shell.island = island;
            self.shell.pin_open = open;
            apply_on_top(self.hwnd, on_top);
        }
        if let Some(done) = self.shell.done.take() {
            self.shell.busy = false;
            match done {
                Ok(Some(open)) => self.shell.pin_open = open,
                Ok(None) => {}
                Err(e) => self.shell.msg = Some(e),
            }
        }
    }
}

fn apply_on_top(hwnd: HWND, on: bool) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Runs a widget command on a worker; `Some(open)` updates whether desktop mode is on.
fn shell_job(shell: &mut Shell, app: &AppHandle, msg: Option<&str>, f: impl FnOnce(&AppHandle) -> Result<Option<bool>, String> + Send + 'static) {
    shell.busy = true;
    shell.msg = msg.map(str::to_string);
    let app = app.clone();
    shell.done.load(move || f(&app));
}

/// The title bar (brand, widget controls, On top, window buttons) and the channels.
fn paint_shell(ui: &mut Ui, shell: &mut Shell, app: &AppHandle, hwnd: HWND, w: f32, page: &mut Page, nav_y: &mut Option<f32>) {
    // Brand.
    ui.text("Hub", rect(22.0, 0.0, 60.0, TITLE_H), 18.0, 700, th::TEXT);
    ui.text("DESKTOP", rect(64.0, 2.0, 80.0, TITLE_H), 9.5, 700, th::MUTED);

    // Widget controls.
    let mut x = SIDE_W + 16.0;
    let cy = (TITLE_H - 30.0) / 2.0;
    ui.text("WIDGETS", rect(x, 0.0, 70.0, TITLE_H), 10.0, 700, th::MUTED);
    x += 70.0;
    if ui.checkbox(rect(x, cy, 70.0, 30.0), "Alerts", shell.notify) {
        shell.notify = !shell.notify;
    }
    x += 76.0;
    // Top bar: a two-way switch between the island and the minimal bar.
    ui.text("TOP BAR", rect(x, 0.0, 60.0, TITLE_H), 10.0, 700, th::MUTED);
    x += 60.0;
    let seg = rect(x, cy, 196.0, 30.0);
    ui.fill(seg, 15.0, (0, 0, 0, 0.3));
    ui.stroke(seg, 15.0, th::EDGE, 1.0);
    for (i, (label, island)) in [("Dynamic Island", true), ("Minimal bar", false)].into_iter().enumerate() {
        let r = rect(seg.left + 2.0 + i as f32 * 96.0, seg.top + 2.0, 96.0, 26.0);
        let on = shell.island == island;
        let (hover, _, clicked) = ui.hit(r);
        if on {
            ui.selected(r, 13.0, 0.16);
        } else if hover {
            ui.fill(r, 13.0, (255, 255, 255, 0.07));
        }
        ui.text_center(label, r, 11.5, 600, if on { th::TEXT } else { th::SOFT });
        if clicked && !on {
            shell.island = island;
            let mode = if island { "dynamic_island" } else { "minimal_bar" };
            shell_job(shell, app, None, move |app| crate::pin::set_shell_top_bar(app.clone(), app.state(), mode.into()).map(|_| None));
        }
    }
    x += 204.0;
    if shell.pin_open {
        for (label, which) in [("Edit widgets", 0), ("Gallery", 1), ("Sidebar", 2), ("Hide", 3)] {
            let bw = ui.width(label, 12.0, 600) + 26.0;
            if ui.button(rect(x, cy, bw, 30.0), label, Btn::Ghost) {
                let msg = match which {
                    0 => Some("Jiggle mode — drag widgets, tap + to add more"),
                    1 => Some("Pick widgets from the gallery"),
                    3 => Some("Desktop hidden"),
                    _ => None,
                };
                shell_job(shell, app, msg, move |app| {
                    match which {
                        0 => {
                            crate::pin::set_pin_layer(app.clone(), app.state(), "desktop".into())?;
                            tauri::async_runtime::block_on(crate::pin::enter_desktop_edit(app.clone(), app.state()))?;
                            Ok(Some(true))
                        }
                        1 => {
                            crate::pin::set_pin_layer(app.clone(), app.state(), "desktop".into())?;
                            tauri::async_runtime::block_on(crate::pin::open_widget_gallery(app.clone(), app.state()))?;
                            Ok(Some(true))
                        }
                        2 => {
                            crate::pin::set_pin_layer(app.clone(), app.state(), "desktop".into())?;
                            tauri::async_runtime::block_on(crate::pin::toggle_widget_panel(app.clone(), app.state()))?;
                            Ok(Some(true))
                        }
                        _ => {
                            tauri::async_runtime::block_on(crate::pin::close_pin_widget(app.clone(), app.state()))?;
                            Ok(Some(false))
                        }
                    }
                });
            }
            x += bw + 6.0;
        }
    } else {
        let label = if shell.busy { "Enabling…" } else { "Enable widgets" };
        if ui.button(rect(x, cy, 132.0, 30.0), label, Btn::Primary) && !shell.busy {
            let notify = shell.notify;
            shell_job(shell, app, None, move |app| {
                crate::pin::set_pin_settings(app.clone(), app.state(), "news".into(), notify)?;
                tauri::async_runtime::block_on(crate::pin::open_pin_widget(app.clone(), app.state(), None))?;
                post(WM_HUB_HIDE);
                Ok(Some(true))
            });
        }
        x += 144.0;
    }
    if let Some(m) = shell.msg.clone() {
        ui.text(&m, rect(x + 4.0, 0.0, (w - 210.0 - x).max(0.0), TITLE_H), 11.5, 500, th::MUTED);
    }

    // On top, then the window buttons.
    let right = w - 8.0;
    let caps = [("min", 0), (if unsafe { IsZoomed(hwnd).as_bool() } { "restore" } else { "max" }, 1), ("close", 2)];
    let mut bx = right - caps.len() as f32 * 46.0;
    let on_top = rect(bx - 84.0, cy, 74.0, 30.0);
    if ui.button(on_top, "On top", if shell.on_top { Btn::On } else { Btn::Ghost }) {
        shell.on_top = !shell.on_top;
        apply_on_top(hwnd, shell.on_top);
        let (app, v) = (app.clone(), shell.on_top);
        std::thread::spawn(move || {
            let _ = set_setting(&app.state::<DbState>().lock(), "always_on_top", if v { "1" } else { "0" });
        });
    }
    for (icon, which) in caps {
        let r = rect(bx, 0.0, 46.0, 40.0);
        let (hover, _, clicked) = ui.hit(r);
        if hover {
            ui.fill(r, 0.0, if which == 2 { (232, 17, 35, 0.9) } else { (255, 255, 255, 0.08) });
        }
        ui.icon(icon, bx + 15.0, 12.0, 16.0, th::SOFT);
        if clicked {
            unsafe {
                match which {
                    0 => {
                        let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    }
                    1 => {
                        let _ = ShowWindow(hwnd, if IsZoomed(hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                    }
                    _ => {
                        post(WM_HUB_HIDE);
                    }
                }
            }
        }
        bx += 46.0;
    }

    // Channels, with a highlight that glides to the chosen one.
    ui.text("CHANNELS", rect(22.0, TITLE_H + 14.0, 160.0, 20.0), 10.0, 700, th::MUTED);
    // 16 channels have to fit the smallest window
    let row_h = 31.0;
    let top = TITLE_H + 40.0;
    let active_i = PAGES.iter().position(|(p, _, _)| p == page).unwrap_or(0) as f32;
    let target = top + active_i * (row_h + 2.0);
    let y = nav_y.get_or_insert(target);
    *y += (target - *y) * 0.3;
    if (*y - target).abs() < 0.3 {
        *y = target;
    } else {
        ui.busy = true;
    }
    let hl = rect(12.0, *y, SIDE_W - 24.0, row_h);
    if super::ui::glass() {
        ui.chosen(rect(16.0, *y, SIDE_W - 28.0, row_h), row_h / 2.0);
    } else {
        ui.fill(hl, 12.0, (255, 255, 255, 0.1));
    }
    if !super::ui::glass() {
        ui.fill(rect(12.0, *y + 9.0, 3.0, row_h - 18.0), 1.5, th::ACCENT);
    }
    for (i, (p, label, icon)) in PAGES.iter().enumerate() {
        let r = rect(12.0, top + i as f32 * (row_h + 2.0), SIDE_W - 24.0, row_h);
        let (hover, _, clicked) = ui.hit(r);
        let on = p == page;
        if hover && !on {
            ui.fill(r, 12.0, (255, 255, 255, 0.05));
        }
        let c = if on { th::TEXT } else { fade(th::SOFT, if hover { 1.1 } else { 1.0 }) };
        ui.icon(icon, r.left + 14.0, r.top + (row_h - 18.0) / 2.0, 18.0, if on { th::ACCENT } else { c });
        ui.text(label, rect(r.left + 44.0, r.top, r.right - r.left - 50.0, row_h), 13.5, if on { 700 } else { 500 }, c);
        let own = p.window();
        if own.is_some() {
            ui.icon("external", r.right - 26.0, r.top + (row_h - 14.0) / 2.0, 14.0, fade(th::MUTED, if hover { 1.6 } else { 1.0 }));
        }
        if let Some(own) = own.filter(|_| clicked) {
            own.open(app);
        } else if clicked {
            *page = *p;
        }
    }
}
