//! Music's, Games', Tasks', Goals' and Code's own windows, beside the Hub: no title bar, only the page
//! (`pages/music.rs`, `pages/games.rs`, `pages/tasks.rs`, `pages/goals.rs`, `pages/code.rs`), from edge to edge. Drag one by any empty spot,
//! resize it by its edges, pin it to the desktop, or let it fill the screen. Each has its own
//! thread and drawing engine, and closing it frees everything.

use super::pages::code::Code;
use super::pages::games::Games;
use super::pages::goals::Goals;
use super::pages::music::{shape, Music, Shape};
use super::pages::tasks::Tasks;
use super::pages::Ctx;
use super::ui::{inside, th, Images, Input, Ui, UiState};
use crate::db::{get_setting, set_setting, DbState};
use crate::native_bar::gfx::{rect, ChildLayer, Gfx};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use tauri::{AppHandle, Manager};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_F10, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_WAKE: u32 = WM_APP + 81;
const WM_FRONT: u32 = WM_APP + 82;
/// wparam: 1 to fill the screen, 0 to come back.
const WM_FULL: u32 = WM_APP + 83;
/// Pins it to the desktop, or lets it go.
const WM_PIN: u32 = WM_APP + 85;
/// To the small player, or back.
const WM_SMALL: u32 = WM_APP + 84;
const TIMER_FRAME: usize = 1;
/// (Windows counts in steps of 15.6 ms: 16 would be every other one)
const FRAME_MS: u32 = 15;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Puts it away: to the taskbar, or back onto the desktop when pinned.
const WM_AWAY: u32 = WM_APP + 86;

/// How a window comes: in front to be used, beside what you are doing (your keyboard stays
/// where it is), or low on the desktop (pinned).
#[derive(Clone, Copy, PartialEq)]
enum Come {
    Front,
    Beside,
    Low,
}

/// One of these windows.
pub struct Win {
    class: &'static str,
    title: &'static str,
    /// Whether it is pinned to the desktop ("1").
    pinned_key: &'static str,
    /// Where the window was: "x,y,w,h" in pixels.
    place_key: &'static str,
    /// Its first size, and its smallest (DIPs).
    size: (f32, f32),
    least: (f32, f32),
    running: AtomicBool,
    id: AtomicIsize,
    full: AtomicBool,
    /// On the desktop: over the widgets, under every app window.
    pinned: AtomicBool,
    /// Pinned, but just opened by name: in front until another window is used.
    raised: AtomicBool,
    /// It came by itself and hasn't been used since.
    alone: AtomicBool,
    /// Asked to draw again, and not there yet: asking once more changes nothing (a program can
    /// ask thousands of times, and your clicks would wait behind all of them).
    woken: AtomicBool,
}

pub static MUSIC: Win = Win::new("DesktopHubMusic", "Music", "music_pinned", "music_window", (1120.0, 700.0), (330.0, 96.0));
pub static GAMES: Win = Win::new("DesktopHubGames", "Games", "games_pinned", "games_window", (1120.0, 720.0), (460.0, 380.0));
pub static TASKS: Win = Win::new("DesktopHubTasks", "Tasks", "tasks_pinned", "tasks_window", (1120.0, 680.0), (300.0, 300.0));
pub static CODE: Win = Win::new("DesktopHubCode", "Code", "code_pinned", "code_window", (1180.0, 740.0), (400.0, 420.0));
pub static GOALS: Win = Win::new("DesktopHubGoals", "Goals", "goals_pinned", "goals_window", (1120.0, 700.0), (360.0, 320.0));
const ALL: [&Win; 5] = [&MUSIC, &GAMES, &TASKS, &CODE, &GOALS];

/// LUCENT_PROBE_PAGE (testing) names this window.
pub fn probed(page: &str) -> bool {
    std::env::var("LUCENT_PROBE_PAGE").is_ok_and(|p| p == page)
}

/// What a window shows.
enum View {
    Music(Box<Music>),
    Games(Box<Games>),
    Tasks(Box<Tasks>),
    Code(Box<Code>),
    Goals(Box<Goals>),
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// The window of this thread.
    static WHO: Cell<&'static Win> = const { Cell::new(&MUSIC) };
}

/// Every open window draws again.
pub fn wake_all() {
    ALL.iter().for_each(|w| w.wake());
}

/// The one of these windows with that handle, unless it is part of the desktop.
pub fn is_app(hwnd: isize) -> bool {
    ALL.iter().any(|w| w.hwnd() == Some(hwnd))
}

/// One of them fills the screen and is in front.
pub fn covers_screen() -> bool {
    ALL.iter().any(|w| w.is_full() && w.in_front())
}

/// Brings the pinned ones back with the desktop.
pub fn restore_all(app: &AppHandle) {
    ALL.iter().for_each(|w| w.restore(app));
}

impl Win {
    const fn new(class: &'static str, title: &'static str, pinned_key: &'static str, place_key: &'static str, size: (f32, f32), least: (f32, f32)) -> Self {
        Self {
            class,
            title,
            pinned_key,
            place_key,
            size,
            least,
            running: AtomicBool::new(false),
            id: AtomicIsize::new(0),
            full: AtomicBool::new(false),
            pinned: AtomicBool::new(false),
            raised: AtomicBool::new(false),
            alone: AtomicBool::new(false),
            woken: AtomicBool::new(false),
        }
    }

    fn post(&self, msg: u32, w: usize) {
        let h = self.id.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(w), LPARAM(0));
            }
        }
    }

    pub fn wake(&self) {
        if self.id.load(Ordering::SeqCst) != 0 && !self.woken.swap(true, Ordering::SeqCst) {
            self.post(WM_WAKE, 0);
        }
    }

    /// The window, when it is one of your open apps (not part of the desktop).
    fn hwnd(&self) -> Option<isize> {
        Some(self.id.load(Ordering::SeqCst)).filter(|h| *h != 0 && !self.is_pinned())
    }

    /// The window being used.
    pub fn in_front(&self) -> bool {
        let h = self.id.load(Ordering::SeqCst);
        h != 0 && unsafe { GetForegroundWindow().0 as isize } == h
    }

    pub fn is_full(&self) -> bool {
        self.full.load(Ordering::SeqCst)
    }

    pub fn set_full(&self, on: bool) {
        self.post(WM_FULL, on as usize);
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned.load(Ordering::SeqCst)
    }

    pub fn toggle_pin(&self) {
        self.post(WM_PIN, 0);
    }

    /// Music's small player, or back to the page.
    pub fn toggle_small(&self) {
        self.post(WM_SMALL, 0);
    }

    /// Brings it back if it was pinned (off the caller's thread).
    fn restore(&'static self, app: &AppHandle) {
        if app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), self.pinned_key).ok()).as_deref() != Some("1") {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            // the widgets first: it stands on them
            std::thread::sleep(std::time::Duration::from_secs(3));
            if !self.running.load(Ordering::SeqCst) {
                self.start(&app, Come::Low);
            }
        });
    }

    /// Opens the window, or brings it to the front.
    pub fn open(&'static self, app: &AppHandle) {
        self.alone.store(false, Ordering::SeqCst);
        self.start(app, Come::Front);
    }

    /// Opens it without taking the keyboard; one that is already there is left as it is.
    pub fn open_beside(&'static self, app: &AppHandle) {
        if !self.running.load(Ordering::SeqCst) {
            self.alone.store(true, Ordering::SeqCst);
            self.start(app, Come::Beside);
        }
    }

    /// Closes it if it came by itself and nobody used it.
    pub fn leave(&self) {
        if self.alone.load(Ordering::SeqCst) && !self.is_pinned() && !self.in_front() {
            self.post(WM_CLOSE, 0);
        }
    }

    /// Opens it, or puts it away when it is the one in front.
    pub fn toggle(&'static self, app: &AppHandle) {
        // (a pinned one put back on the desktop can still have the keyboard)
        if self.in_front() && (!self.is_pinned() || self.raised.load(Ordering::SeqCst)) {
            self.post(WM_AWAY, 0);
        } else {
            self.open(app);
        }
    }

    fn start(&'static self, app: &AppHandle, come: Come) {
        if self.running.swap(true, Ordering::SeqCst) {
            if come == Come::Front {
                self.post(WM_FRONT, 0);
            }
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            WHO.set(self);
            if let Err(e) = run(self, app, come) {
                eprintln!("[{}] {e}", self.title);
            }
            self.id.store(0, Ordering::SeqCst);
            self.full.store(false, Ordering::SeqCst);
            self.running.store(false, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(500));
            crate::native_bar::gfx::trim();
        });
    }
}

/// The window to stand right behind to be on the desktop; None when already there.
fn low_spot(hwnd: HWND) -> Option<HWND> {
    unsafe {
        let base = FindWindowW(w!("LucentNativeDesk"), None).ok().filter(|h| !h.0.is_null() && IsWindowVisible(*h).as_bool()).or_else(|| FindWindowW(w!("Progman"), None).ok())?;
        GetWindow(base, GW_HWNDPREV).ok().filter(|a| !a.0.is_null() && *a != hwnd)
    }
}

struct App {
    win: &'static Win,
    app: AppHandle,
    hwnd: HWND,
    gfx: Gfx,
    /// The page, and the bent rims of its glass under it.
    layer: ChildLayer,
    back: crate::native_hub::ui::Back,
    scale: f32,
    input: Input,
    ui: UiState,
    images: Images,
    page: View,
    interactive: Vec<D2D_RECT_F>,
    hand: bool,
    tracking: bool,
    timer_ms: Option<u32>,
    before_full: Option<WINDOWPLACEMENT>,
    /// The window before it became the small player.
    before_small: Option<RECT>,
}

/// "x,y,w,h" back to a rectangle.
fn parse_place(s: &str) -> Option<RECT> {
    let n: Vec<i32> = s.split(',').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    match n[..] {
        [x, y, w, h] if w > 200 && h > 60 => Some(RECT { left: x, top: y, right: x + w, bottom: y + h }),
        _ => None,
    }
}

fn run(win: &'static Win, app: AppHandle, come: Come) -> Result<(), String> {
    let front = come == Come::Front;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = HSTRING::from(win.class);
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(proc_),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: windows::core::PCWSTR(class.as_ptr()),
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            &class,
            &HSTRING::from(win.title),
            // (without its system menu: Windows would draw its own buttons under ours)
            WS_OVERLAPPEDWINDOW & !WS_SYSMENU,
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
        win.woken.store(false, Ordering::SeqCst);
        win.id.store(hwnd.0 as isize, Ordering::SeqCst);
        let dark = 1i32;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        crate::native_hub::ui::read_glass(&app);
        crate::native_hub::ui::clear_behind(hwnd, false);
        let made = Gfx::apart().and_then(|g| crate::native_hub::ui::Back::new(&g, hwnd).and_then(|b| b.layer.child(&g).map(|l| (g, b, l))));
        let (gfx, back, layer) = match made {
            Ok(m) => m,
            Err(e) => {
                let _ = DestroyWindow(hwnd);
                return Err(format!("graphics: {e}"));
            }
        };
        crate::native_hub::ui::read_wallpaper(&gfx);
        SetTimer(Some(hwnd), crate::native_hub::ui::TIMER_BEHIND, 350, None);
        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;

        // where it was last time, if that is still on a screen; else in the middle
        let saved = app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), win.place_key).ok()).and_then(|s| parse_place(&s)).filter(|r| !MonitorFromRect(r, MONITOR_DEFAULTTONULL).is_invalid());
        let place = saved.or_else(|| {
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool().then(|| {
                let a = info.rcWork;
                let w = ((win.size.0 * scale) as i32).min(a.right - a.left - 40);
                let h = ((win.size.1 * scale) as i32).min(a.bottom - a.top - 40);
                let (x, y) = (a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - h) / 2);
                RECT { left: x, top: y, right: x + w, bottom: y + h }
            })
        });
        // LUCENT_PROBE_MUSIC=size:400x110 (testing): opens at that size
        let probe = std::env::var("LUCENT_PROBE_MUSIC").unwrap_or_default();
        let asked = probe.split_once("size:").and_then(|(_, s)| s.split(',').next()?.split_once('x').map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>())));
        let place = match (place, asked) {
            (Some(r), Some((Ok(w), Ok(h)))) => Some(RECT { left: r.left, top: r.top, right: r.left + (w * scale) as i32, bottom: r.top + (h * scale) as i32 }),
            (p, _) => p,
        };
        if let Some(r) = place {
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE);
        }

        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let it = App {
            win,
            app,
            hwnd,
            gfx,
            layer,
            back,
            scale,
            input: Input::default(),
            ui: UiState::default(),
            images: Images::new(|| win.wake()),
            page: if std::ptr::eq(win, &GAMES) {
                View::Games(Box::new(Games::new()))
            } else if std::ptr::eq(win, &TASKS) {
                View::Tasks(Box::new(Tasks::new()))
            } else if std::ptr::eq(win, &GOALS) {
                View::Goals(Box::new(Goals::new()))
            } else if std::ptr::eq(win, &CODE) {
                View::Code(Box::new(Code::new()))
            } else {
                View::Music(Box::new(Music::new()))
            },
            interactive: Vec::new(),
            hand: false,
            tracking: false,
            timer_ms: None,
            before_full: None,
            before_small: None,
        };
        APP.with(|a| *a.borrow_mut() = Some(it));
        let pinned = with(|a| get_setting(&a.app.state::<DbState>().lock(), win.pinned_key).is_ok_and(|v| v == "1")).unwrap_or(false);
        win.pinned.store(pinned, Ordering::SeqCst);
        win.raised.store(pinned && front, Ordering::SeqCst);
        if pinned {
            dress(hwnd, true);
        }
        let _ = ShowWindow(hwnd, if front { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if front {
            let _ = SetForegroundWindow(hwnd);
        } else if pinned || come == Come::Low {
            sink(hwnd);
        } else {
            lift(hwnd);
        }
        with(|a| a.render());
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // its pictures go first, then its graphics device with all the memory it took
        crate::native_bar::gfx::forget_copies();
        if let Some(App { gfx, layer, back, images, page, .. }) = APP.with(|a| a.borrow_mut().take()) {
            drop((images, page, layer, back));
            gfx.settle();
        }
        crate::native_bar::gfx::trim();
        crate::native_bar::gfx::mem_note("open/closed: window gone");
    }
    Ok(())
}

/// A pinned window is part of the desktop: not in the taskbar nor in Alt+Tab.
fn dress(hwnd: HWND, pinned: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let (on, off) = if pinned { (WS_EX_TOOLWINDOW, WS_EX_APPWINDOW) } else { (WS_EX_APPWINDOW, WS_EX_TOOLWINDOW) };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ((ex & !off.0) | on.0) as isize);
    }
}

/// Over the other windows without taking the keyboard. (Windows keeps a plain "on top" from a
/// program in the background under the window being used: it goes through "always on top".)
fn lift(hwnd: HWND) {
    unsafe {
        for place in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(hwnd, Some(place), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// Back onto the desktop (`proc_` chooses the exact place).
fn sink(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let win = WHO.get();
    if msg == WM_WAKE {
        win.woken.store(false, Ordering::SeqCst);
    }
    if win.is_pinned() {
        match msg {
            // whatever moves it in the stack (a click too), it stays on the desktop
            WM_WINDOWPOSCHANGING if !win.raised.load(Ordering::SeqCst) => {
                let p = &mut *(lparam.0 as *mut WINDOWPOS);
                if !p.flags.contains(SWP_NOZORDER) {
                    match low_spot(hwnd) {
                        Some(a) => p.hwndInsertAfter = a,
                        None => p.flags |= SWP_NOZORDER,
                    }
                }
            }
            WM_ACTIVATE if wparam.0 & 0xffff == 0 && win.raised.swap(false, Ordering::SeqCst) => sink(hwnd),
            _ => {}
        }
    }
    // brought to the front or scrolled: somebody uses it
    if msg == WM_MOUSEWHEEL || msg == WM_ACTIVATE && wparam.0 & 0xffff != 0 {
        win.alone.store(false, Ordering::SeqCst);
    }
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
        // (Windows turns the glass grey in a window that isn't the active one)
        WM_NCACTIVATE if crate::native_hub::ui::glass() => DefWindowProcW(hwnd, msg, WPARAM(1), LPARAM(-1)),
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// "Glass windows" was switched: the open ones follow.
pub fn glass_changed() {
    for win in ALL {
        let h = win.id.load(Ordering::SeqCst);
        if h != 0 {
            crate::native_hub::ui::clear_behind(HWND(h as *mut _), false);
            win.wake();
        }
    }
}

impl View {
    fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        match self {
            View::Music(p) => p.paint(ui, ctx),
            View::Games(p) => p.paint(ui, ctx),
            View::Tasks(p) => p.paint(ui, ctx),
            View::Code(p) => p.paint(ui, ctx),
            View::Goals(p) => p.paint(ui, ctx),
        }
    }

    /// A panel of the page is open: a click beside it closes it.
    fn wants_clicks(&self) -> bool {
        match self {
            View::Music(p) => p.wants_clicks(),
            View::Games(p) => p.wants_clicks(),
            View::Tasks(_) | View::Code(_) | View::Goals(_) => false,
        }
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
                    if self.win.is_full() || IsZoomed(self.hwnd).as_bool() {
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
                    info.ptMinTrackSize = POINT { x: (self.win.least.0 * self.scale) as i32, y: (self.win.least.1 * self.scale) as i32 };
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
                    self.win.alone.store(false, Ordering::SeqCst);
                    let empty = !self.interactive.iter().any(|r| inside(r, p.0, p.1));
                    if empty && !self.page.wants_clicks() && !self.win.is_full() {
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
                    self.input.shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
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
                // (Windows keeps F10 for menus: here it is a key like the others)
                WM_SYSKEYDOWN if wparam.0 as u16 == VK_F10.0 => {
                    self.input.shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    self.input.keys.push(VK_F10.0);
                }
                WM_KEYDOWN => {
                    // (AltGr says Ctrl + Alt: it writes { and [, it is no shortcut)
                    self.input.ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0 && GetKeyState(VK_MENU.0 as i32) >= 0;
                    self.input.shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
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
                WM_SMALL => self.resize_small(),
                WM_PIN => {
                    let on = !self.win.is_pinned();
                    let _ = set_setting(&self.app.state::<DbState>().lock(), self.win.pinned_key, if on { "1" } else { "0" });
                    self.keep_place();
                    self.win.raised.store(false, Ordering::SeqCst);
                    self.win.pinned.store(on, Ordering::SeqCst);
                    dress(self.hwnd, on);
                    if on {
                        self.fill_screen(false);
                        // straight to its place: messages sent from here don't pass by `proc_`'s App
                        sink(self.hwnd);
                    } else {
                        let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                    }
                }
                WM_EXITSIZEMOVE => self.keep_place(),
                WM_FRONT => {
                    self.win.raised.store(self.win.is_pinned(), Ordering::SeqCst);
                    let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                    if !self.win.is_pinned() {
                        lift(self.hwnd);
                    }
                    let _ = SetForegroundWindow(self.hwnd);
                }
                WM_AWAY => {
                    self.fill_screen(false);
                    if self.win.is_pinned() {
                        self.win.raised.store(false, Ordering::SeqCst);
                        sink(self.hwnd);
                    } else {
                        let _ = PostMessageW(Some(self.hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
                    }
                }
                WM_CLOSE => {
                    self.keep_place();
                    if self.win.pinned.swap(false, Ordering::SeqCst) {
                        let _ = set_setting(&self.app.state::<DbState>().lock(), self.win.pinned_key, "0");
                    }
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    let _ = DestroyWindow(self.hwnd);
                    return DONE;
                }
                WM_WAKE | WM_SIZE => {}
                // about to move: its edges bend what will be behind them there
                WM_WINDOWPOSCHANGING => {
                    let p = &*(lparam.0 as *const WINDOWPOS);
                    if !p.flags.contains(SWP_NOMOVE) {
                        self.back.draw(self.hwnd, &self.gfx, &mut self.images, Some((p.x, p.y)));
                    }
                    return None;
                }
                // (moved, or something else shows behind it)
                WM_MOVE | crate::native_hub::behind::WM_CHANGED => {
                    self.back.draw(self.hwnd, &self.gfx, &mut self.images, None);
                    return None;
                }
                WM_TIMER if wparam.0 == TIMER_FRAME => {}
                WM_TIMER if wparam.0 == crate::native_hub::ui::TIMER_BEHIND && self.back.look(self.hwnd, &self.gfx, &self.images) => {}
                _ => return None,
            }
        }
        self.render();
        DONE
    }

    /// Turns into the small player where it stands, or back into the page.
    fn resize_small(&mut self) {
        self.fill_screen(false);
        unsafe {
            if IsZoomed(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let (mut r, mut c) = (RECT::default(), RECT::default());
            let _ = GetWindowRect(self.hwnd, &mut r);
            let _ = GetClientRect(self.hwnd, &mut c);
            let px = |v: f32| (v * self.scale) as i32;
            let small = matches!(shape(c.right as f32 / self.scale, c.bottom as f32 / self.scale), Shape::Strip | Shape::Card);
            let (w, h) = match (small, self.before_small.take()) {
                (true, Some(b)) => (b.right - b.left, b.bottom - b.top),
                (true, None) => (px(1120.0), px(700.0)),
                _ => {
                    self.before_small = Some(r);
                    (px(420.0), px(110.0))
                }
            };
            // the top right corner stays, inside the screen
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
            let a = info.rcWork;
            let x = (r.right - w).min(a.right - w).max(a.left);
            let y = r.top.min(a.bottom - h).max(a.top);
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_FRAMECHANGED);
        }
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
        let _ = set_setting(&self.app.state::<DbState>().lock(), self.win.place_key, &place);
    }

    /// Covers the whole screen, or puts the window back.
    fn fill_screen(&mut self, on: bool) {
        if on == self.before_full.is_some() {
            return;
        }
        unsafe {
            let corners: i32 = if on || crate::native_hub::ui::glass() { 1 } else { 2 };
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as _, 4);
            self.win.full.store(on, Ordering::SeqCst);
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
                    // what drawing it took is given back, once its pictures are gone
                    std::thread::spawn(|| {
                        std::thread::sleep(std::time::Duration::from_millis(1200));
                        crate::native_bar::gfx::trim();
                    });
                }
                // (its pictures are read again when it comes back)
                self.back.draw(self.hwnd, &self.gfx, &mut self.images, None);
                self.images.clear();
                crate::native_bar::gfx::forget_copies();
                match &mut self.page {
                    View::Games(g) => g.cards.clear(),
                    View::Music(m) => m.put_away(),
                    _ => {}
                }
                return;
            }
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let (pw, ph) = (r.right.max(1) as u32, r.bottom.max(1) as u32);
        let (w, h) = (pw as f32 / self.scale, ph as f32 / self.scale);
        self.images.take(&self.gfx);
        let whole = self.win.full.load(Ordering::SeqCst) || unsafe { IsZoomed(self.hwnd).as_bool() };
        crate::native_hub::ui::shape(&mut self.back.layer, (pw, ph), self.scale, whole);
        let Ok(dc) = self.layer.begin(&self.gfx, pw, ph, self.scale) else { return };
        let mut ui = Ui::new(&mut self.gfx, &dc, &self.input, &mut self.ui, &mut self.images);
        let mut ctx = Ctx { app: &self.app, area: rect(0.0, 0.0, w, h), goto: None };
        self.page.paint(&mut ui, &mut ctx);
        // the window's buttons, only while the pointer is on it
        if self.input.mouse.0 >= 0.0 {
            // (only Music has small players)
            let form = if matches!(self.page, View::Music(_)) { shape(w, h) } else { shape(f32::MAX, f32::MAX) };
            let small = matches!(form, Shape::Strip | Shape::Card);
            for (i, icon) in ["close", "min", "max", "pin"].into_iter().take(if small { 4 } else { 2 }).enumerate() {
                if icon == "min" && self.win.is_pinned() {
                    continue;
                }
                // two by two on the strip
                let r = if form == Shape::Strip { rect(w - 34.0 - (i / 2) as f32 * 28.0, h / 2.0 - 27.0 + (i % 2) as f32 * 28.0, 26.0, 26.0) } else { rect(w - 42.0 - i as f32 * 34.0, 12.0, 28.0, 28.0) };
                if ui.icon_button(r, icon, if icon == "pin" && self.win.is_pinned() { th::ACCENT } else { th::SOFT }) {
                    unsafe {
                        // posted: they come back in here
                        let _ = match icon {
                            "close" => PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)),
                            "pin" => PostMessageW(Some(self.hwnd), WM_PIN, WPARAM(0), LPARAM(0)),
                            "max" => PostMessageW(Some(self.hwnd), WM_SMALL, WPARAM(0), LPARAM(0)),
                            _ => PostMessageW(Some(self.hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)),
                        };
                    }
                }
            }
        }
        let interval = if ui.busy { Some(FRAME_MS) } else { ui.wake };
        self.interactive = std::mem::take(&mut ui.interactive);
        self.hand = ui.hand;
        let _ = self.layer.end(&self.gfx);
        self.back.draw(self.hwnd, &self.gfx, &mut self.images, None);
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
