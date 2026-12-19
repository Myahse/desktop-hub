//! Native (Direct2D) notch panel and detached mini player, on one thread of their own.
//!
//! * The notch panel hangs from the notch: tabs Home, Clipboard, Shelf, Note, Timer, Weather
//!   and Control. It takes the keyboard while open (note, search, city) and closes when it
//!   loses focus (unless pinned) or on Esc.
//! * The mini player floats anywhere (drag it), shows the track with controls and a lyric
//!   line, opens into a bigger card, and remembers where it was left.
//!
//! Data comes from a worker that only runs while one of the two windows is showing.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use tauri::AppHandle;

static RUNNING: AtomicBool = AtomicBool::new(false);

/// The one running timer, shared by the notch panel, the taskbar clock and the island:
/// when it ends and its length in seconds.
static TIMER: Mutex<Option<(std::time::Instant, u32)>> = Mutex::new(None);

/// The running timer: when it ends and its length in seconds.
pub fn timer() -> Option<(std::time::Instant, u32)> {
    TIMER.lock().ok().and_then(|t| *t)
}

/// Starts (or restarts) the timer for `secs` seconds.
pub fn timer_start(secs: u32) {
    if let Ok(mut t) = TIMER.lock() {
        *t = Some((std::time::Instant::now() + std::time::Duration::from_secs(secs as u64), secs));
    }
}

/// Adds `secs` seconds to the running timer.
pub fn timer_add(secs: u32) {
    if let Ok(mut t) = TIMER.lock() {
        if let Some((end, len)) = t.as_mut() {
            *end += std::time::Duration::from_secs(secs as u64);
            *len += secs;
        }
    }
}

pub fn timer_cancel() {
    if let Ok(mut t) = TIMER.lock() {
        *t = None;
    }
}

/// The timer has just run out: its length in seconds (once; whoever asks first rings it).
pub fn timer_take_done() -> Option<u32> {
    let mut t = TIMER.lock().ok()?;
    match *t {
        Some((end, len)) if std::time::Instant::now() >= end => {
            *t = None;
            Some(len)
        }
        _ => None,
    }
}
static PANEL: AtomicIsize = AtomicIsize::new(0);
static ASKS: Mutex<Vec<Ask>> = Mutex::new(Vec::new());

enum Ask {
    Toggle(String),
    Hide,
    Mini,
    /// Show the mini player centred on this screen point (pulled off the taskbar).
    MiniAt(i32, i32),
}

/// The detached player is out (the taskbar leaves out its music chip meanwhile).
static MINI_OPEN: AtomicBool = AtomicBool::new(false);

pub fn mini_is_open() -> bool {
    MINI_OPEN.load(Ordering::SeqCst)
}

/// The big panel is on screen (the island steps aside meanwhile, so there is only one).
pub fn panel_is_open() -> bool {
    #[cfg(windows)]
    {
        let h = PANEL.load(Ordering::SeqCst);
        h != 0 && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(windows::Win32::Foundation::HWND(h as *mut _)).as_bool() }
    }
    #[cfg(not(windows))]
    false
}

/// Shows the mini player centred where the music chip was let go.
pub fn mini_show_at(app: &AppHandle, x: i32, y: i32) {
    ask(app, Ask::MiniAt(x, y));
}

/// Opens the notch panel on `tab` (or closes it if it is open on any tab).
pub fn toggle(app: &AppHandle, tab: &str) {
    ask(app, Ask::Toggle(tab.to_string()));
}

/// Closes the notch panel (a screen tool needs the screen).
pub fn hide_panel() {
    if let Ok(mut a) = ASKS.lock() {
        a.push(Ask::Hide);
    }
    post(imp::WM_APP_ASK);
}

/// Shows the detached mini player (or puts it away if it is out).
pub fn mini_toggle(app: &AppHandle) {
    ask(app, Ask::Mini);
}

fn ask(app: &AppHandle, a: Ask) {
    if let Ok(mut q) = ASKS.lock() {
        q.push(a);
    }
    #[cfg(windows)]
    {
        if !RUNNING.swap(true, Ordering::SeqCst) {
            let app = app.clone();
            let ok = std::thread::Builder::new().name("notch-ui".into()).spawn(move || {
                if let Err(e) = imp::run(app) {
                    eprintln!("[notch-ui] {e}");
                }
                RUNNING.store(false, Ordering::SeqCst);
                PANEL.store(0, Ordering::SeqCst);
            });
            if ok.is_err() {
                RUNNING.store(false, Ordering::SeqCst);
            }
            return;
        }
    }
    #[cfg(not(windows))]
    let _ = app;
    post(imp::WM_APP_ASK);
}

fn post(msg: u32) {
    #[cfg(windows)]
    unsafe {
        let h = PANEL.load(Ordering::SeqCst);
        if h != 0 {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(windows::Win32::Foundation::HWND(h as *mut _)),
                msg,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }
    #[cfg(not(windows))]
    let _ = msg;
}

#[cfg(not(windows))]
mod imp {
    pub const WM_APP_ASK: u32 = 0;
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::native_bar::gfx::{rect, rgba, rounded, Gfx, Layer};
    use crate::system_control::MediaSessionInfo;
    use std::cell::RefCell;
    use std::time::{Duration, Instant};
    use tauri::Manager;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_RECT_F};
    use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ELLIPSE};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CONTROL, VK_ESCAPE, VK_RETURN,
    };
    use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows_numerics::Vector2;

    pub const WM_APP_ASK: u32 = WM_APP + 81;
    const WM_APP_WAKE: u32 = WM_APP + 82;
    const TIMER_TICK: usize = 1;
    const TIMER_ANIM: usize = 2;

    // panel geometry (DIPs)
    const PW: f32 = 640.0;
    const PH: f32 = 456.0;
    const STRIP: f32 = 34.0;
    const PAD: f32 = 14.0;
    const TAB_Y: f32 = STRIP;
    const BODY_Y: f32 = STRIP + 34.0 + 10.0;
    // mini player
    const MW: f32 = 330.0;
    const MH: f32 = 104.0;
    const MH_BIG: f32 = 316.0;

    type Col = (u8, u8, u8, f32);
    const WHITE: Col = (255, 255, 255, 0.94);
    const MUTED: Col = (255, 255, 255, 0.48);
    const CARD: Col = (22, 22, 24, 1.0);
    const CARD_HI: Col = (31, 31, 34, 1.0);
    const ACCENT: Col = (139, 124, 246, 1.0);
    const ORANGE: Col = (245, 165, 36, 1.0);

    const TABS: [(&str, &str); 7] = [
        ("home", "Home"),
        ("clipboard", "Clipboard"),
        ("shelf", "Shelf"),
        ("notes", "Note"),
        ("timer", "Timer"),
        ("weather", "Weather"),
        ("control", "Control"),
    ];

    /// Small SVG path icons (24×24, stroked) the bar's set doesn't have.
    fn icon_path(name: &str) -> Option<&'static str> {
        Some(match name {
            "t-home" => "M4 10.5 12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1z",
            "t-clipboard" => "M9 4.5h6M8 6H6.5A1.5 1.5 0 0 0 5 7.5v11A1.5 1.5 0 0 0 6.5 20h11a1.5 1.5 0 0 0 1.5-1.5v-11A1.5 1.5 0 0 0 17.5 6H16M9 3.5h6v3H9z",
            "t-shelf" => "M4 9.5 6.5 5h11L20 9.5M4 9.5V18a1.5 1.5 0 0 0 1.5 1.5h13A1.5 1.5 0 0 0 20 18V9.5M4 9.5h5l1 2h4l1-2h5",
            "t-notes" => "M14 4.5H6.5A1.5 1.5 0 0 0 5 6v12a1.5 1.5 0 0 0 1.5 1.5h11A1.5 1.5 0 0 0 19 18v-7.5M17.5 3.5l3 3L12 15l-3.5.5.5-3.5z",
            "t-timer" => "M12 8v4.5l3 2M9.5 2.5h5M12 21a8 8 0 1 0 0-16 8 8 0 0 0 0 16z",
            "t-weather" => "M7.5 18.5h10a3.5 3.5 0 0 0 .4-7A5.5 5.5 0 0 0 7.3 10 4.3 4.3 0 0 0 7.5 18.5zM12 2.5v1.5M5 5l1 1M19 5l-1 1",
            "t-control" => "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
            "snip" => "M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16",
            "full" => "M3.5 5.5h17v11h-17zM8 20h8M12 16.5V20",
            "text" => "M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16M9 9h6M12 9v7",
            "qr" => "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2v2h-2zM18 14h2v6h-4M14 18v2",
            "color" => "M15 4.5l4.5 4.5-9 9H6v-4.5zM13 6.5l4.5 4.5",
            "clean" => "M5 19h14M7 15 15 7l3 3-8 8H7zM12 10l3 3",
            "record" => "M3.5 6.5h12v11h-12zM15.5 10l5-3v10l-5-3",
            "command" => "M5 7l4 5-4 5M11 17h8",
            "prev" => "M18 6 9 12l9 6zM6 6v12",
            "next" => "M6 6l9 6-9 6zM18 6v12",
            "night" => "M12 3v2M12 19v2M5 5l1.4 1.4M17.6 17.6 19 19M3 12h2M19 12h2M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
            "dark" => "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z",
            "expand" => "M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7",
            "shrink" => "M10 4v6H4M14 20v-6h6M4 10l6-6M20 14l-6 6",
            "chev" => "m6 9 6 6 6-6",
            _ => return None,
        })
    }

    const TOOLS: [(&str, &str); 8] = [
        ("snip", "Snip area"),
        ("full", "Full screen"),
        ("text", "Text from screen"),
        ("qr", "QR code"),
        ("color", "Color picker"),
        ("clean", "Clean text"),
        ("record", "Record screen"),
        ("command", "Command"),
    ];

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Field {
        ClipSearch,
        Note,
        TimerCustom,
        City,
    }

    #[derive(Clone, PartialEq, Debug)]
    enum T {
        Tab(usize),
        Pin,
        Mute,
        Prev,
        Play,
        Next,
        Tool(usize),
        Vol,
        Output,
        OutputPick(usize),
        Overlay,
        Input(Field),
        ClipItem(usize),
        ClipClear,
        ShelfItem(usize),
        ShelfX(usize),
        ShelfCopyAll,
        ShelfPaste,
        ShelfClear,
        TimerGo,
        TimerPreset(u32),
        WeatherChange,
        Tile(usize),
        Power(usize),
        // mini player
        MiniClose,
        MiniExpand,
    }

    /// What the worker reads (only while a window shows).
    #[derive(Default, Clone)]
    struct Live {
        media: Option<MediaSessionInfo>,
        media_at: Option<Instant>,
        lyrics_key: String,
        lyrics: Option<crate::lyrics::Lyrics>,
        volume: Option<(f32, bool)>,
        outputs: Vec<crate::notch_panel::AudioOutput>,
        quick: Option<crate::notch_panel::QuickState>,
        clipboard: Vec<String>,
        shelf: Vec<crate::shelf::ShelfItem>,
        city: Option<String>,
    }

    static LIVE: Mutex<Option<Live>> = Mutex::new(None);
    static WORKER: AtomicBool = AtomicBool::new(false);
    static WANT_QUICK: AtomicBool = AtomicBool::new(false);
    static WANT_SHELF: AtomicBool = AtomicBool::new(false);
    static NOTE_OUT: Mutex<Option<(Option<i64>, String)>> = Mutex::new(None);
    static TOOL_OUT: Mutex<Option<Result<Option<String>, String>>> = Mutex::new(None);

    fn live() -> Live {
        LIVE.lock().ok().and_then(|l| l.clone()).unwrap_or_default()
    }
    fn live_mut(f: impl FnOnce(&mut Live)) {
        if let Ok(mut l) = LIVE.lock() {
            f(l.get_or_insert_with(Live::default));
        }
    }

    struct Ui {
        app: AppHandle,
        gfx: Gfx,
        // panel
        panel: HWND,
        player: Layer,
        scale: f32,
        open: bool,
        opened_at: Instant,
        tab: usize,
        pinned: bool,
        hits: Vec<(D2D_RECT_F, T)>,
        hover: Option<T>,
        pressed: Option<T>,
        tracking: bool,
        focus: Option<Field>,
        caret_at: Instant,
        clip_q: String,
        clip_scroll: f32,
        copied: Option<(usize, Instant)>,
        note_id: Option<i64>,
        note: String,
        note_loaded: bool,
        note_dirty: Option<Instant>,
        timer_len: u32,
        timer_custom: String,
        city_draft: String,
        overlay: Option<Overlay>,
        armed: Option<(usize, Instant)>,
        tool_note: Option<(usize, String, Instant)>,
        drag_vol: bool,
        cover: Option<(String, Option<ID2D1Bitmap1>)>,
        // mini player
        mini: HWND,
        mini_layer: Layer,
        mini_open: bool,
        mini_big: bool,
        mini_hits: Vec<(D2D_RECT_F, T)>,
        mini_hover: Option<T>,
        mini_tracking: bool,
    }

    enum Overlay {
        Outputs,
        Qr(String),
    }

    thread_local! {
        static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    }

    fn with<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        UI.with(|u| u.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
    }

    pub fn run(app: AppHandle) -> Result<(), String> {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
            for (class, proc) in [(w!("LucentNotchPanel"), Some(panel_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT)), (w!("LucentMiniPlayer"), Some(mini_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT))] {
                let wc = WNDCLASSW { lpfnWndProc: proc, hInstance: hinstance.into(), lpszClassName: class, hCursor: cursor, ..Default::default() };
                RegisterClassW(&wc);
            }
            let panel = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_ACCEPTFILES,
                w!("LucentNotchPanel"),
                w!("Lucent notch"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            let mini = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE,
                w!("LucentMiniPlayer"),
                w!("Lucent player"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            DragAcceptFiles(panel, true);
            PANEL.store(panel.0 as isize, Ordering::SeqCst);
            let gfx = Gfx::new().map_err(|e| e.to_string())?;
            let player = Layer::new(&gfx, panel).map_err(|e| e.to_string())?;
            let mini_layer = Layer::new(&gfx, mini).map_err(|e| e.to_string())?;
            let dpi = GetDpiForWindow(panel);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            let ui = Ui {
                app: app.clone(),
                gfx,
                panel,
                player,
                scale,
                open: false,
                opened_at: Instant::now(),
                tab: 0,
                pinned: false,
                hits: Vec::new(),
                hover: None,
                pressed: None,
                tracking: false,
                focus: None,
                caret_at: Instant::now(),
                clip_q: String::new(),
                clip_scroll: 0.0,
                copied: None,
                note_id: None,
                note: String::new(),
                note_loaded: false,
                note_dirty: None,
                timer_len: 5 * 60,
                timer_custom: String::new(),
                city_draft: String::new(),
                overlay: None,
                armed: None,
                tool_note: None,
                drag_vol: false,
                cover: None,
                mini,
                mini_layer,
                mini_open: false,
                mini_big: false,
                mini_hits: Vec::new(),
                mini_hover: None,
                mini_tracking: false,
            };
            UI.with(|u| *u.borrow_mut() = Some(ui));
            // the timer must ring even with the panel closed
            SetTimer(Some(panel), TIMER_TICK, 1000, None);
            with(|u| u.take_asks());
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            UI.with(|u| *u.borrow_mut() = None);
        }
        Ok(())
    }

    // —— the data worker ——

    fn start_worker(app: &AppHandle) {
        if WORKER.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
            let mut tick: u64 = 0;
            loop {
                let showing = with_flag();
                if !showing {
                    break;
                }
                let media = crate::system_control::media_cached(Duration::from_millis(900));
                let key = media.as_ref().map(|m| format!("{}|{}", m.title, m.artist.clone().unwrap_or_default())).unwrap_or_default();
                let need_lyrics = LIVE.lock().ok().and_then(|l| l.as_ref().map(|l| l.lyrics_key != key)).unwrap_or(true);
                live_mut(|l| {
                    l.media = media.clone();
                    l.media_at = Some(Instant::now());
                    if need_lyrics {
                        l.lyrics_key = key.clone();
                        l.lyrics = None;
                    }
                });
                if need_lyrics {
                    if let Some(m) = media.as_ref().filter(|m| m.artist.as_deref().is_some_and(|a| !a.trim().is_empty())) {
                        let (t, a, d) = (m.title.clone(), m.artist.clone().unwrap_or_default(), m.duration_ms.map(|d| d as u64));
                        let key = key.clone();
                        std::thread::spawn(move || {
                            let found = crate::lyrics::lookup(&t, &a, d).filter(|l| !l.instrumental && !l.lines.is_empty());
                            live_mut(|l| {
                                if l.lyrics_key == key {
                                    l.lyrics = found;
                                }
                            });
                            post(WM_APP_WAKE);
                        });
                    }
                }
                if tick % 2 == 0 {
                    let q = crate::system_control::get_system_controls_quick();
                    live_mut(|l| l.volume = Some((q.volume, q.muted)));
                }
                if tick % 10 == 0 {
                    let outs = crate::notch_panel::list_outputs().unwrap_or_default();
                    live_mut(|l| l.outputs = outs);
                }
                if tick == 0 {
                    let city = app
                        .try_state::<crate::db::DbState>()
                        .and_then(|db| crate::db::get_setting(&db.lock(), "notch_weather_city").ok())
                        .filter(|c| !c.trim().is_empty());
                    live_mut(|l| l.city = city);
                }
                if WANT_QUICK.swap(false, Ordering::SeqCst) {
                    let q = crate::notch_panel::quick_state_now();
                    live_mut(|l| l.quick = Some(q));
                }
                if WANT_SHELF.swap(false, Ordering::SeqCst) || tick % 5 == 0 {
                    let items = crate::shelf::list_now(&app);
                    live_mut(|l| l.shelf = items);
                }
                let clip = crate::notch_panel::clipboard_history();
                live_mut(|l| l.clipboard = clip);
                post(WM_APP_WAKE);
                tick += 1;
                // look again soon, or sooner when asked
                for _ in 0..10 {
                    std::thread::sleep(Duration::from_millis(100));
                    if WANT_QUICK.load(Ordering::SeqCst) || WANT_SHELF.load(Ordering::SeqCst) {
                        break;
                    }
                }
            }
            WORKER.store(false, Ordering::SeqCst);
        });
    }

    static SHOWING: AtomicBool = AtomicBool::new(false);
    fn with_flag() -> bool {
        SHOWING.load(Ordering::SeqCst)
    }

    // —— drawing helpers ——

    fn col(c: Col) -> D2D1_COLOR_F {
        rgba(c.0, c.1, c.2, c.3)
    }
    fn fade(c: Col, a: f32) -> Col {
        (c.0, c.1, c.2, c.3 * a)
    }
    fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    impl Ui {
        fn fill(&self, dc: &ID2D1DeviceContext, r: D2D_RECT_F, radius: f32, c: Col) {
            if let Some(b) = self.gfx.solid(col(c)) {
                unsafe { dc.FillRoundedRectangle(&rounded(r, radius), &b) };
            }
        }
        fn text(&mut self, dc: &ID2D1DeviceContext, s: &str, area: D2D_RECT_F, size: f32, weight: u32, center: bool, c: Col) {
            if let Some(b) = self.gfx.solid(col(c)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, s, area, size, weight, center, &brush);
            }
        }
        fn text_right(&mut self, dc: &ID2D1DeviceContext, s: &str, right: f32, top: f32, h: f32, size: f32, weight: u32, c: Col) {
            let w = self.gfx.text_width(s, size, weight);
            self.text(dc, s, rect(right - w - 1.0, top, w + 2.0, h), size, weight, false, c);
        }
        fn emoji(&mut self, dc: &ID2D1DeviceContext, s: &str, area: D2D_RECT_F, size: f32) {
            if let Some(b) = self.gfx.solid(col(WHITE)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text_color(dc, s, area, size, &brush);
            }
        }
        /// An icon: the bar's own set, or one of ours.
        fn ico(&mut self, dc: &ID2D1DeviceContext, name: &'static str, x: f32, y: f32, size: f32, c: Col) {
            if let Some(d) = icon_path(name) {
                let markup = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="100%" height="100%" fill="none" stroke="rgb({},{},{})" stroke-opacity="{}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"#,
                    c.0, c.1, c.2, c.3
                );
                self.gfx.svg(dc, &markup, x, y, size, size);
            } else {
                self.gfx.icon(dc, name, x, y, size, c);
            }
        }
        fn hit(&mut self, r: D2D_RECT_F, t: T) {
            self.hits.push((r, t));
        }
        fn is_hover(&self, t: &T) -> bool {
            self.hover.as_ref() == Some(t)
        }
        fn cover_bitmap(&mut self, media: &MediaSessionInfo) -> Option<ID2D1Bitmap1> {
            let uri = media.artwork.clone()?;
            let key = format!("{}|{}", uri.len(), &uri[uri.len().saturating_sub(64)..]);
            if let Some((k, b)) = &self.cover {
                if *k == key {
                    return b.clone();
                }
            }
            use base64::Engine;
            let bytes = uri.split_once(',').and_then(|(_, d)| base64::engine::general_purpose::STANDARD.decode(d).ok());
            let bmp = bytes.and_then(|b| self.gfx.decode(&b));
            self.cover = Some((key, bmp.clone()));
            bmp
        }
        fn draw_cover(&mut self, dc: &ID2D1DeviceContext, media: &MediaSessionInfo, r: D2D_RECT_F, radius: f32) {
            match self.cover_bitmap(media) {
                Some(bmp) => {
                    if self.gfx.push_rounded_clip(dc, rounded(r, radius)) {
                        let size = unsafe { bmp.GetSize() };
                        let (aw, ah) = (r.right - r.left, r.bottom - r.top);
                        let k = (size.width / aw).min(size.height / ah);
                        let src = rect((size.width - aw * k) / 2.0, (size.height - ah * k) / 2.0, aw * k, ah * k);
                        Gfx::draw_bitmap(dc, &bmp, r, 1.0, Some(src));
                        Gfx::pop_clip(dc);
                    }
                }
                None => {
                    self.fill(dc, r, radius, (42, 42, 46, 1.0));
                    let s = (r.right - r.left) * 0.4;
                    self.ico(dc, "music", (r.left + r.right - s) / 2.0, (r.top + r.bottom - s) / 2.0, s, MUTED);
                }
            }
        }
        fn input(&mut self, dc: &ID2D1DeviceContext, area: D2D_RECT_F, field: Field, value: &str, placeholder: &str, icon: Option<&'static str>) {
            let focus = self.focus == Some(field);
            self.fill(dc, area, 12.0, if focus { CARD_HI } else { CARD });
            let mut left = area.left + 12.0;
            let h = area.bottom - area.top;
            if let Some(i) = icon {
                self.ico(dc, i, left, area.top + (h - 16.0) / 2.0, 16.0, MUTED);
                left += 24.0;
            }
            let ta = D2D_RECT_F { left, right: area.right - 12.0, ..area };
            if value.is_empty() {
                self.text(dc, placeholder, ta, 13.0, 400, false, MUTED);
            } else {
                self.text(dc, value, ta, 13.0, 400, false, WHITE);
            }
            if focus && (self.caret_at.elapsed().as_millis() / 530) % 2 == 0 {
                let w = if value.is_empty() { 0.0 } else { self.gfx.text_width(value, 13.0, 400) };
                self.fill(dc, rect((left + w + 1.0).min(ta.right), area.top + h * 0.25, 1.5, h * 0.5), 0.5, WHITE);
            }
            self.hit(area, T::Input(field));
        }
    }

    fn fmt_ms(ms: f32) -> String {
        let s = (ms.max(0.0) / 1000.0) as u64;
        format!("{}:{:02}", s / 60, s % 60)
    }

    fn media_pos(l: &Live) -> Option<f32> {
        let m = l.media.as_ref()?;
        let mut p = m.position_ms? as f32;
        if m.playing {
            p += l.media_at.map(|a| a.elapsed().as_millis() as f32).unwrap_or(0.0);
        }
        Some(m.duration_ms.map(|d| p.min(d as f32)).unwrap_or(p))
    }

    fn app_name(app: Option<&str>) -> String {
        let a = app.unwrap_or("");
        let last = a.rsplit(['\\', '/', '!']).next().unwrap_or(a);
        let base = last.trim_end_matches(".exe").trim_end_matches(".EXE");
        let base = base.split('_').next().unwrap_or(base);
        base.rsplit('.').next().unwrap_or(base).to_uppercase()
    }

    // —— the panel ——

    impl Ui {
        fn take_asks(&mut self) {
            let asks: Vec<Ask> = ASKS.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default();
            for a in asks {
                match a {
                    Ask::Toggle(tab) => {
                        if self.open {
                            self.close();
                        } else {
                            self.tab = TABS.iter().position(|(id, _)| *id == tab).unwrap_or(0);
                            self.show();
                        }
                    }
                    Ask::Hide => self.close(),
                    Ask::Mini => {
                        if self.mini_open {
                            self.mini_close();
                        } else {
                            self.mini_show();
                        }
                    }
                    Ask::MiniAt(cx, cy) => {
                        // remember it as the compact player's top-left, then show it there
                        let pw = (MW * self.scale).ceil() as i32;
                        let ph = (MH * self.scale).ceil() as i32;
                        let value = format!("{},{}", cx - pw / 2, cy - ph / 2);
                        if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                            let _ = crate::db::set_setting(&db.lock(), "mini_player_pos", &value);
                        }
                        self.mini_show();
                    }
                }
            }
        }

        fn show(&mut self) {
            unsafe {
                let mon = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
                let (w, h) = ((PW * self.scale).ceil() as i32, (PH * self.scale).ceil() as i32);
                let x = mon.left + (mon.right - mon.left - w) / 2;
                let _ = SetWindowPos(self.panel, Some(HWND_TOPMOST), x, mon.top, w, h, SWP_SHOWWINDOW);
                let _ = SetForegroundWindow(self.panel);
                let _ = SetFocus(Some(self.panel));
            }
            crate::notch_panel::start_clipboard_watch();
            self.open = true;
            self.opened_at = Instant::now();
            self.overlay = None;
            self.focus = None;
            self.on_tab();
            self.wake_worker();
            unsafe {
                SetTimer(Some(self.panel), TIMER_ANIM, 16, None);
                // progress, caret and clock while open
                SetTimer(Some(self.panel), TIMER_TICK, 250, None);
            }
            self.render();
        }

        fn close(&mut self) {
            if !self.open {
                return;
            }
            self.flush_note();
            self.open = false;
            self.drag_vol = false;
            unsafe {
                let _ = ShowWindow(self.panel, SW_HIDE);
                let _ = KillTimer(Some(self.panel), TIMER_ANIM);
                SetTimer(Some(self.panel), TIMER_TICK, if self.mini_open { 500 } else { 1000 }, None);
            }
            SHOWING.store(self.mini_open, Ordering::SeqCst);
        }

        fn wake_worker(&self) {
            SHOWING.store(self.open || self.mini_open, Ordering::SeqCst);
            start_worker(&self.app);
        }

        fn on_tab(&mut self) {
            self.focus = match TABS[self.tab].0 {
                "clipboard" => Some(Field::ClipSearch),
                "notes" => Some(Field::Note),
                "weather" if live().city.is_none() => Some(Field::City),
                _ => None,
            };
            self.caret_at = Instant::now();
            match TABS[self.tab].0 {
                "control" => WANT_QUICK.store(true, Ordering::SeqCst),
                "shelf" => WANT_SHELF.store(true, Ordering::SeqCst),
                "notes" if !self.note_loaded => self.load_note(),
                _ => {}
            }
        }

        fn load_note(&mut self) {
            self.note_loaded = true;
            if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                if let Ok(all) = crate::commands::list_notes(db) {
                    if let Some(n) = all.into_iter().find(|n| n.title == "Quick note") {
                        self.note_id = Some(n.id);
                        self.note = n.body;
                    }
                }
            }
        }

        fn flush_note(&mut self) {
            if self.note_dirty.take().is_none() {
                return;
            }
            let (app, id, body) = (self.app.clone(), self.note_id, self.note.clone());
            std::thread::spawn(move || {
                if let Some(db) = app.try_state::<crate::db::DbState>() {
                    if let Ok(n) = crate::commands::upsert_note(db, id, "Quick note".into(), body, false, "[]".into()) {
                        if let Ok(mut o) = NOTE_OUT.lock() {
                            *o = Some((Some(n.id), String::new()));
                        }
                    }
                }
            });
        }

        fn tick(&mut self) {
            // the timer rings wherever you are
            if let Some(len) = super::timer_take_done() {
                crate::native_bar::notch_toast("Time's up", &format!("Your {}-minute timer is done", (len + 30) / 60), "bell");
            }
            if let Some(Some(id)) = NOTE_OUT.lock().ok().and_then(|mut o| o.take()).map(|(id, _)| id) {
                self.note_id = Some(id);
            }
            if self.note_dirty.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) {
                self.flush_note();
            }
            if let Some(out) = TOOL_OUT.lock().ok().and_then(|mut o| o.take()) {
                match out {
                    Ok(Some(svg)) if svg.contains("<svg") => {
                        let i = svg.find("<svg").unwrap_or(0);
                        self.overlay = Some(Overlay::Qr(svg[i..].to_string()));
                    }
                    Ok(Some(note)) => {
                        if let Some((i, _, _)) = self.tool_note.take() {
                            self.tool_note = Some((i, note, Instant::now()));
                        }
                    }
                    Err(e) => {
                        if let Some((i, _, _)) = self.tool_note.take() {
                            self.tool_note = Some((i, e, Instant::now()));
                        }
                    }
                    _ => {}
                }
            }
            if self.open {
                self.render();
            }
            if self.mini_open {
                self.mini_render();
            }
        }

        fn render(&mut self) {
            if !self.open {
                return;
            }
            let (w, h) = ((PW * self.scale).ceil() as u32, (PH * self.scale).ceil() as u32);
            let Ok(dc) = self.player.begin(&self.gfx, w, h, self.scale) else { return };
            // drop out of the notch
            let t = (self.opened_at.elapsed().as_secs_f32() / 0.28).min(1.0);
            let e = 1.0 - (1.0 - t).powi(3);
            self.player.set_opacity(0.3 + 0.7 * e);
            unsafe {
                let mut base = windows_numerics::Matrix3x2::identity();
                dc.GetTransform(&mut base);
                let s = 0.4 + 0.6 * e;
                let m = windows_numerics::Matrix3x2::translation(-PW / 2.0, 0.0)
                    * windows_numerics::Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: 0.1 + 0.9 * e, M31: 0.0, M32: 0.0 }
                    * windows_numerics::Matrix3x2::translation(PW / 2.0, 0.0);
                dc.SetTransform(&(m * base));
            }
            self.hits.clear();
            self.fill(&dc, rect(0.0, -40.0, PW, PH + 40.0), 30.0, (0, 0, 0, 1.0));
            self.paint_tabs(&dc);
            let l = live();
            let body = rect(PAD, BODY_Y, PW - 2.0 * PAD, PH - BODY_Y - PAD);
            match TABS[self.tab].0 {
                "home" => self.paint_home(&dc, &l, body),
                "clipboard" => self.paint_clipboard(&dc, &l, body),
                "shelf" => self.paint_shelf(&dc, &l, body),
                "notes" => self.paint_notes(&dc, body),
                "timer" => self.paint_timer(&dc, body),
                "weather" => self.paint_weather(&dc, &l, body),
                _ => self.paint_control(&dc, &l, body),
            }
            self.paint_overlay(&dc, &l);
            let _ = self.player.end(&self.gfx);
            if t >= 1.0 {
                unsafe {
                    let _ = KillTimer(Some(self.panel), TIMER_ANIM);
                }
            }
        }

        fn paint_tabs(&mut self, dc: &ID2D1DeviceContext) {
            let mut x = PAD;
            let y = TAB_Y;
            for (i, (id, label)) in TABS.iter().enumerate() {
                let on = i == self.tab;
                let icon: &'static str = match *id {
                    "home" => "t-home",
                    "clipboard" => "t-clipboard",
                    "shelf" => "t-shelf",
                    "notes" => "t-notes",
                    "timer" => "t-timer",
                    "weather" => "t-weather",
                    _ => "t-control",
                };
                let w = if on { 30.0 + self.gfx.text_width(label, 13.0, 600) + 6.0 } else { 30.0 };
                let r = rect(x, y, w, 30.0);
                if on {
                    self.fill(dc, r, 15.0, (35, 35, 38, 1.0));
                } else if self.is_hover(&T::Tab(i)) {
                    self.fill(dc, r, 15.0, (255, 255, 255, 0.06));
                }
                let c = if on { WHITE } else { MUTED };
                self.ico(dc, icon, x + 7.0, y + 7.0, 16.0, c);
                if on {
                    self.text(dc, label, rect(x + 28.0, y, w - 28.0, 30.0), 13.0, 600, false, WHITE);
                }
                self.hit(r, T::Tab(i));
                x += w + 2.0;
            }
            // right chips: language, pin, mute
            let lang = std::env::var("LANG").ok().unwrap_or_default();
            let lang = if lang.len() >= 2 { lang[..2].to_uppercase() } else { "EN".into() };
            let mut rx = PW - PAD;
            let muted = live().volume.map(|v| v.1).unwrap_or(false);
            for (t, icon, on) in [(T::Mute, if muted { "mute" } else { "volume" }, muted), (T::Pin, "pin", self.pinned)] {
                rx -= 30.0;
                let r = rect(rx, y, 30.0, 30.0);
                if on {
                    self.fill(dc, r, 15.0, fade(ACCENT, 0.35));
                } else if self.is_hover(&t) {
                    self.fill(dc, r, 15.0, (255, 255, 255, 0.06));
                }
                self.ico(dc, icon, rx + 7.0, y + 7.0, 16.0, if on { WHITE } else { MUTED });
                self.hit(r, t);
                rx -= 2.0;
            }
            rx -= 36.0;
            let r = rect(rx, y, 34.0, 30.0);
            self.fill(dc, r, 15.0, (24, 24, 27, 1.0));
            self.text(dc, &lang, r, 11.0, 600, true, MUTED);
        }

        // —— Home ——
        fn paint_home(&mut self, dc: &ID2D1DeviceContext, l: &Live, b: D2D_RECT_F) {
            let tools_w = 236.0;
            let gap = 10.0;
            let left = rect(b.left, b.top, b.right - b.left - tools_w - gap, b.bottom - b.top - 44.0 - gap);
            self.fill(dc, left, 18.0, CARD);
            if let Some(m) = l.media.clone() {
                let cover = rect(left.left + 16.0, left.top + 14.0, 64.0, 64.0);
                self.draw_cover(dc, &m, cover, 12.0);
                let tx = cover.right + 12.0;
                let tw = left.right - tx - 14.0;
                self.text(dc, &app_name(m.app.as_deref()), rect(tx, cover.top + 6.0, tw, 14.0), 9.5, 600, false, MUTED);
                self.text(dc, &m.title, rect(tx, cover.top + 20.0, tw, 22.0), 15.0, 700, false, WHITE);
                self.text(dc, m.artist.as_deref().unwrap_or(""), rect(tx, cover.top + 42.0, tw, 18.0), 12.0, 500, false, MUTED);
                // lyrics: the line before, the line now, the next one
                let pos = media_pos(l);
                if let (Some(ly), Some(p)) = (l.lyrics.as_ref(), pos) {
                    let i = ly.lines.iter().rposition(|x| x.at_ms as f32 <= p);
                    let ly_top = cover.bottom + 12.0;
                    for (k, off) in [-1i32, 0, 1].into_iter().enumerate() {
                        let idx = i.map(|i| i as i32 + off).unwrap_or(off);
                        let s = if idx >= 0 { ly.lines.get(idx as usize).map(|x| x.text.trim().to_string()).unwrap_or_default() } else { String::new() };
                        let now = off == 0;
                        let y = ly_top + k as f32 * 22.0;
                        self.text(dc, &s, rect(left.left + 16.0, y, left.right - left.left - 32.0, 22.0), if now { 14.5 } else { 12.0 }, if now { 650 } else { 400 }, false, if now { WHITE } else { (255, 255, 255, 0.32) });
                    }
                }
                // progress
                let py = left.bottom - 58.0;
                let dur = m.duration_ms.filter(|d| *d > 0).map(|d| d as f32);
                let track = rect(left.left + 52.0, py + 6.0, left.right - left.left - 104.0, 4.0);
                self.fill(dc, track, 2.0, (255, 255, 255, 0.14));
                if let (Some(p), Some(d)) = (pos, dur) {
                    self.fill(dc, D2D_RECT_F { right: track.left + (track.right - track.left) * (p / d).clamp(0.0, 1.0), ..track }, 2.0, WHITE);
                    self.text(dc, &fmt_ms(p), rect(left.left + 14.0, py, 36.0, 16.0), 10.5, 500, false, MUTED);
                    self.text_right(dc, &format!("-{}", fmt_ms(d - p)), left.right - 14.0, py, 16.0, 10.5, 500, MUTED);
                }
                // controls
                let cy = left.bottom - 24.0;
                let cx = (left.left + left.right) / 2.0;
                for (t, dx, icon) in [(T::Prev, -52.0, "prev"), (T::Next, 52.0, "next")] {
                    let r = rect(cx + dx - 17.0, cy - 17.0, 34.0, 34.0);
                    if self.is_hover(&t) {
                        self.fill(dc, r, 17.0, (255, 255, 255, 0.08));
                    }
                    self.ico(dc, icon, r.left + 8.0, r.top + 8.0, 18.0, WHITE);
                    self.hit(r, t);
                }
                let r = rect(cx - 17.0, cy - 17.0, 34.0, 34.0);
                self.fill(dc, r, 17.0, if self.is_hover(&T::Play) { (230, 230, 230, 1.0) } else { (255, 255, 255, 1.0) });
                play_glyph(&self.gfx, dc, cx, cy, 9.0, m.playing, (0, 0, 0, 1.0));
                self.hit(r, T::Play);
            } else {
                self.text(dc, "Nothing playing", left, 13.0, 500, true, MUTED);
            }
            // volume and output
            let vr = rect(b.left, left.bottom + gap, left.right - left.left, 44.0);
            self.fill(dc, vr, 18.0, CARD);
            let (vol, muted) = l.volume.unwrap_or((0.0, false));
            self.ico(dc, if muted { "mute" } else { "volume" }, vr.left + 14.0, vr.top + 14.0, 16.0, MUTED);
            let out_w = 150.0;
            let track = rect(vr.left + 40.0, vr.top + 19.0, vr.right - vr.left - 40.0 - out_w - 44.0, 6.0);
            self.fill(dc, track, 3.0, (255, 255, 255, 0.16));
            self.fill(dc, D2D_RECT_F { right: track.left + (track.right - track.left) * vol.clamp(0.0, 1.0), ..track }, 3.0, WHITE);
            let kx = track.left + (track.right - track.left) * vol.clamp(0.0, 1.0);
            unsafe {
                if let Some(br) = self.gfx.solid(col(WHITE)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: kx, Y: track.top + 3.0 }, radiusX: 7.0, radiusY: 7.0 }, &br);
                }
            }
            self.hit(rect(track.left - 6.0, vr.top, track.right - track.left + 12.0, 44.0), T::Vol);
            self.text(dc, &format!("{}", (vol * 100.0).round() as i32), rect(track.right + 8.0, vr.top, 30.0, 44.0), 11.0, 500, false, MUTED);
            let or = rect(vr.right - out_w - 8.0, vr.top + 8.0, out_w, 28.0);
            self.fill(dc, or, 9.0, if self.is_hover(&T::Output) { (44, 44, 48, 1.0) } else { (35, 35, 38, 1.0) });
            let name = l.outputs.iter().find(|o| o.default).map(|o| o.name.clone()).unwrap_or_else(|| "Output".into());
            self.text(dc, &name, rect(or.left + 10.0, or.top, out_w - 30.0, 28.0), 11.5, 500, false, WHITE);
            self.ico(dc, "chev", or.right - 20.0, or.top + 7.0, 14.0, MUTED);
            self.hit(or, T::Output);
            // tools
            let tx = b.right - tools_w;
            let tw = (tools_w - 6.0) / 2.0;
            let th = ((b.bottom - b.top) - 3.0 * 6.0) / 4.0;
            for (i, (id, label)) in TOOLS.iter().enumerate() {
                let r = rect(tx + (i % 2) as f32 * (tw + 6.0), b.top + (i / 2) as f32 * (th + 6.0), tw, th);
                self.fill(dc, r, 12.0, if self.is_hover(&T::Tool(i)) { CARD_HI } else { CARD });
                self.ico(dc, *id, r.left + 10.0, r.top + th / 2.0 - 8.0, 16.0, fade(WHITE, 0.85));
                let shown = match &self.tool_note {
                    Some((ti, note, at)) if *ti == i && at.elapsed() < Duration::from_millis(1800) => note.clone(),
                    _ => label.to_string(),
                };
                self.text(dc, &shown, rect(r.left + 32.0, r.top, tw - 38.0, th), 11.5, 550, false, WHITE);
                self.hit(r, T::Tool(i));
            }
        }

        // —— Clipboard ——
        fn paint_clipboard(&mut self, dc: &ID2D1DeviceContext, l: &Live, b: D2D_RECT_F) {
            let search = rect(b.left, b.top, b.right - b.left - 42.0, 36.0);
            let q = self.clip_q.clone();
            self.input(dc, search, Field::ClipSearch, &q, "Search clipboard history", Some("search"));
            let clear = rect(b.right - 36.0, b.top, 36.0, 36.0);
            self.fill(dc, clear, 12.0, if self.is_hover(&T::ClipClear) { CARD_HI } else { CARD });
            self.ico(dc, "trash", clear.left + 10.0, clear.top + 10.0, 16.0, MUTED);
            self.hit(clear, T::ClipClear);
            let ql = q.trim().to_lowercase();
            let items: Vec<(usize, String)> = l.clipboard.iter().enumerate().filter(|(_, t)| ql.is_empty() || t.to_lowercase().contains(&ql)).map(|(i, t)| (i, t.clone())).collect();
            let list = rect(b.left, b.top + 44.0, b.right - b.left, b.bottom - b.top - 44.0);
            if items.is_empty() {
                let msg = if l.clipboard.is_empty() { "Copy some text and it shows up here" } else { "Nothing matches" };
                self.text(dc, msg, list, 13.0, 400, true, MUTED);
                return;
            }
            let row = 44.0;
            let max = (items.len() as f32 * row - (list.bottom - list.top)).max(0.0);
            self.clip_scroll = self.clip_scroll.clamp(0.0, max);
            unsafe { dc.PushAxisAlignedClip(&list, D2D1_ANTIALIAS_MODE_ALIASED) };
            for (k, (i, t)) in items.iter().enumerate() {
                let r = rect(list.left, list.top + k as f32 * row - self.clip_scroll, list.right - list.left, row - 4.0);
                if r.bottom < list.top || r.top > list.bottom {
                    continue;
                }
                let done = self.copied.is_some_and(|(c, at)| c == *i && at.elapsed() < Duration::from_millis(1000));
                self.fill(dc, r, 12.0, if done { fade(ACCENT, 0.3) } else if self.is_hover(&T::ClipItem(*i)) { CARD_HI } else { CARD });
                let ic = rect(r.left + 10.0, r.top + 8.0, 24.0, 24.0);
                self.fill(dc, ic, 7.0, (38, 38, 42, 1.0));
                self.text(dc, "T", ic, 11.0, 700, true, MUTED);
                let one: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
                self.text(dc, &one, rect(r.left + 44.0, r.top, r.right - r.left - 130.0, row - 4.0), 12.5, 450, false, WHITE);
                let hint = if done { "Copied".to_string() } else { format!("{} chars", t.chars().count()) };
                self.text_right(dc, &hint, r.right - 12.0, r.top, row - 4.0, 10.5, 500, MUTED);
                let hit = D2D_RECT_F { top: r.top.max(list.top), bottom: r.bottom.min(list.bottom), ..r };
                self.hit(hit, T::ClipItem(*i));
            }
            unsafe { dc.PopAxisAlignedClip() };
        }

        // —— Shelf ——
        fn paint_shelf(&mut self, dc: &ID2D1DeviceContext, l: &Live, b: D2D_RECT_F) {
            self.fill(dc, b, 18.0, (13, 13, 15, 1.0));
            if l.shelf.is_empty() {
                let cx = (b.left + b.right) / 2.0;
                let cy = (b.top + b.bottom) / 2.0;
                self.ico(dc, "t-shelf", cx - 13.0, cy - 44.0, 26.0, MUTED);
                self.text(dc, "The shelf is empty", rect(b.left, cy - 12.0, b.right - b.left, 22.0), 13.5, 650, true, WHITE);
                self.text(dc, "Drop files here: they wait until you drag them where they belong.", rect(b.left, cy + 10.0, b.right - b.left, 20.0), 12.0, 400, true, MUTED);
                return;
            }
            let cols = 6;
            let gap = 8.0;
            let cw = ((b.right - b.left) - 24.0 - gap * (cols as f32 - 1.0)) / cols as f32;
            let chh = 78.0;
            for (i, it) in l.shelf.iter().enumerate().take(18) {
                let r = rect(b.left + 12.0 + (i % cols) as f32 * (cw + gap), b.top + 12.0 + (i / cols) as f32 * (chh + gap), cw, chh);
                self.fill(dc, r, 12.0, if self.is_hover(&T::ShelfItem(i)) || self.is_hover(&T::ShelfX(i)) { CARD_HI } else { CARD });
                self.emoji(dc, if it.is_dir { "📁" } else { "📄" }, rect(r.left, r.top + 8.0, cw, 34.0), 24.0);
                self.text(dc, &it.name, rect(r.left + 6.0, r.top + 48.0, cw - 12.0, 20.0), 11.0, 500, true, WHITE);
                self.hit(r, T::ShelfItem(i));
                if self.is_hover(&T::ShelfItem(i)) || self.is_hover(&T::ShelfX(i)) {
                    let x = rect(r.right - 22.0, r.top + 4.0, 18.0, 18.0);
                    self.fill(dc, x, 9.0, (60, 60, 64, 1.0));
                    self.ico(dc, "close", x.left + 3.0, x.top + 3.0, 12.0, WHITE);
                    self.hits.insert(0, (x, T::ShelfX(i)));
                }
            }
            let mut x = b.left + 12.0;
            for (t, label) in [(T::ShelfCopyAll, "Copy all"), (T::ShelfPaste, "Paste here"), (T::ShelfClear, "Clear")] {
                let w = self.gfx.text_width(label, 12.0, 500) + 24.0;
                let r = rect(x, b.bottom - 40.0, w, 28.0);
                self.fill(dc, r, 9.0, if self.is_hover(&t) { (44, 44, 48, 1.0) } else { (35, 35, 38, 1.0) });
                self.text(dc, label, r, 12.0, 500, true, WHITE);
                self.hit(r, t);
                x += w + 6.0;
            }
        }

        // —— Note ——
        fn paint_notes(&mut self, dc: &ID2D1DeviceContext, b: D2D_RECT_F) {
            let head = rect(b.left, b.top, b.right - b.left, 22.0);
            let pill = rect(head.left, head.top, 48.0, 20.0);
            self.fill(dc, pill, 10.0, (35, 35, 38, 1.0));
            self.text(dc, "Note", pill, 11.5, 600, true, WHITE);
            self.text_right(dc, if self.note_dirty.is_some() { "Saving…" } else { "Saved" }, head.right, head.top, 20.0, 11.5, 500, MUTED);
            let area = rect(b.left, b.top + 30.0, b.right - b.left, b.bottom - b.top - 30.0);
            self.fill(dc, area, 16.0, CARD);
            let inner = rect(area.left + 16.0, area.top + 14.0, area.right - area.left - 32.0, area.bottom - area.top - 28.0);
            if self.note.is_empty() {
                self.text(dc, "Write anything: an order number, a list, a bit of code. It saves by itself.", D2D_RECT_F { bottom: inner.top + 22.0, ..inner }, 13.5, 400, false, MUTED);
            } else if let Some(br) = self.gfx.solid(col(WHITE)) {
                let brush: ID2D1Brush = br.into();
                let note = self.note.clone();
                self.gfx.draw_wrapped(dc, &note, inner, 13.5, 400, &brush);
            }
            if self.focus == Some(Field::Note) && (self.caret_at.elapsed().as_millis() / 530) % 2 == 0 {
                // the caret after the last character (typing goes to the end)
                let lines: Vec<&str> = self.note.split('\n').collect();
                let last = lines.last().copied().unwrap_or("");
                let before = if lines.len() > 1 { self.note[..self.note.len() - last.len()].to_string() } else { String::new() };
                let h = if before.is_empty() { 0.0 } else { self.gfx.wrapped_height(before.trim_end_matches('\n'), 13.5, 400, inner.right - inner.left) + 2.0 };
                let lw = self.gfx.text_width(last, 13.5, 400);
                let line_h = 18.0;
                let wrapped = (lw / (inner.right - inner.left)).floor();
                let x = inner.left + lw % (inner.right - inner.left);
                let y = inner.top + h + wrapped * line_h;
                if y < inner.bottom {
                    self.fill(dc, rect(x + 1.0, y + 2.0, 1.5, 15.0), 0.5, WHITE);
                }
            }
            self.hit(area, T::Input(Field::Note));
        }

        // —— Timer ——
        fn paint_timer(&mut self, dc: &ID2D1DeviceContext, b: D2D_RECT_F) {
            let running = TIMER.lock().ok().and_then(|t| *t);
            let (left_ms, total) = match running {
                Some((end, len)) => (end.saturating_duration_since(Instant::now()).as_millis() as f32, len as f32 * 1000.0),
                None => (self.timer_len as f32 * 1000.0, self.timer_len as f32 * 1000.0),
            };
            let cx = b.left + 160.0;
            let cy = (b.top + b.bottom) / 2.0;
            let r = 92.0;
            unsafe {
                if let Some(br) = self.gfx.solid(col((29, 29, 32, 1.0))) {
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &br, 8.0, None);
                }
            }
            let frac = if total > 0.0 { (left_ms / total).clamp(0.0, 1.0) } else { 1.0 };
            if frac > 0.0 {
                let n = (96.0 * frac).ceil().max(2.0) as usize;
                let pts: Vec<(f32, f32)> = (0..=n)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * i as f32 / n as f32;
                        (cx + r * a.cos(), cy + r * a.sin())
                    })
                    .collect();
                self.gfx.stroke_path(dc, &pts, col(ORANGE), 8.0, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
            }
            let secs = (left_ms / 1000.0).ceil() as u32;
            self.text(dc, &format!("{}:{:02}", secs / 60, secs % 60), rect(cx - 90.0, cy - 30.0, 180.0, 60.0), 44.0, 300, true, WHITE);
            // the side: start/stop, presets, your own time
            let sx = b.left + 320.0;
            let sw = 250.0;
            let go = rect(sx, cy - 70.0, sw, 42.0);
            self.fill(dc, go, 14.0, if self.is_hover(&T::TimerGo) { (255, 182, 61, 1.0) } else { ORANGE });
            self.text(dc, if running.is_some() { "■  Stop" } else { "▶  Start" }, go, 14.0, 700, true, (26, 17, 0, 1.0));
            self.hit(go, T::TimerGo);
            let mut x = sx;
            for m in [5u32, 10, 15, 25, 45] {
                let r = rect(x, cy - 16.0, 38.0, 30.0);
                let on = self.timer_len == m * 60 && running.is_none();
                self.fill(dc, r, 10.0, if on || self.is_hover(&T::TimerPreset(m)) { (42, 42, 46, 1.0) } else { CARD });
                self.text(dc, &m.to_string(), r, 12.0, 600, true, WHITE);
                self.hit(r, T::TimerPreset(m));
                x += 44.0;
            }
            self.text(dc, "min", rect(x, cy - 16.0, 30.0, 30.0), 11.0, 500, false, MUTED);
            let custom = self.timer_custom.clone();
            self.input(dc, rect(sx, cy + 26.0, sw, 34.0), Field::TimerCustom, &custom, "Your own time (minutes) ⏎", None);
        }

        // —— Weather ——
        fn paint_weather(&mut self, dc: &ID2D1DeviceContext, l: &Live, b: D2D_RECT_F) {
            let Some(city) = l.city.clone() else {
                let cx = (b.left + b.right) / 2.0;
                let cy = (b.top + b.bottom) / 2.0;
                self.text(dc, "Which city?", rect(b.left, cy - 52.0, b.right - b.left, 24.0), 15.0, 650, true, WHITE);
                self.text(dc, "The forecast comes from Open-Meteo for the city you type.", rect(b.left, cy - 28.0, b.right - b.left, 18.0), 12.0, 400, true, MUTED);
                let draft = self.city_draft.clone();
                self.input(dc, rect(cx - 130.0, cy, 260.0, 36.0), Field::City, &draft, "Your city, then Enter", None);
                return;
            };
            let Some(w) = crate::native_desk::weather::get(&city) else {
                self.text(dc, "Loading the weather…", b, 13.0, 400, true, MUTED);
                return;
            };
            let (em, words) = crate::native_desk::weather::look(w.code, w.is_day);
            let now = rect(b.left, b.top, 180.0, b.bottom - b.top);
            if let Some(g) = self.gfx.gradient((0.0, now.top), (0.0, now.bottom), &[(0.0, rgba(74, 143, 224, 1.0)), (1.0, rgba(47, 102, 184, 1.0))]) {
                unsafe { dc.FillRoundedRectangle(&rounded(now, 18.0), &g) };
            }
            self.text(dc, &format!("📍 {}", w.place), rect(now.left + 14.0, now.top + 12.0, 152.0, 18.0), 11.5, 600, false, WHITE);
            self.hit(rect(now.left, now.top, 180.0, 34.0), T::WeatherChange);
            self.emoji(dc, em, rect(now.left + 10.0, now.top + 40.0, 50.0, 50.0), 34.0);
            self.text(dc, &format!("{}°", w.temp), rect(now.left + 62.0, now.top + 36.0, 110.0, 56.0), 44.0, 300, false, WHITE);
            self.text(dc, words, rect(now.left + 14.0, now.top + 98.0, 152.0, 18.0), 12.5, 600, false, WHITE);
            self.text(dc, &format!("Feels like {}°", w.feels), rect(now.left + 14.0, now.top + 116.0, 152.0, 18.0), 12.0, 400, false, (255, 255, 255, 0.75));
            self.text(dc, &format!("💨 {} km/h   💧 {}%", w.wind, w.humidity), rect(now.left + 14.0, now.bottom - 30.0, 160.0, 18.0), 11.5, 500, false, WHITE);
            // hours
            let rx = now.right + 10.0;
            let rw = b.right - rx;
            let hours = rect(rx, b.top, rw, 74.0);
            self.fill(dc, hours, 16.0, CARD);
            let n = 8.min(w.hourly.len());
            for (i, h) in w.hourly.iter().take(n).enumerate() {
                let cw = (rw - 20.0) / n as f32;
                let x = rx + 10.0 + i as f32 * cw;
                self.text(dc, if i == 0 { "Now" } else { h.time.as_str() }, rect(x, b.top + 8.0, cw, 14.0), 10.5, 500, true, MUTED);
                let hour: u32 = h.time.get(..2).and_then(|s| s.parse().ok()).unwrap_or(12);
                let day = if i == 0 { w.is_day } else { (6..19).contains(&hour) };
                self.emoji(dc, crate::native_desk::weather::look(h.code, day).0, rect(x, b.top + 24.0, cw, 22.0), 15.0);
                self.text(dc, &format!("{}°", h.temp), rect(x, b.top + 48.0, cw, 18.0), 12.5, 650, true, WHITE);
            }
            // days
            let days = rect(rx, hours.bottom + 8.0, rw, b.bottom - hours.bottom - 8.0);
            self.fill(dc, days, 16.0, CARD);
            let lo = w.daily.iter().map(|d| d.min).min().unwrap_or(0) as f32;
            let hi = w.daily.iter().map(|d| d.max).max().unwrap_or(1) as f32;
            let nd = w.daily.len().min(7);
            let dh = (days.bottom - days.top - 12.0) / nd.max(1) as f32;
            for (i, d) in w.daily.iter().take(nd).enumerate() {
                let y = days.top + 6.0 + i as f32 * dh;
                self.text(dc, if i == 0 { "Today" } else { d.day.as_str() }, rect(days.left + 12.0, y, 46.0, dh), 11.5, 500, false, WHITE);
                self.emoji(dc, crate::native_desk::weather::look(d.code, true).0, rect(days.left + 56.0, y, 24.0, dh), 13.0);
                self.text(dc, &format!("{}°", d.min), rect(days.left + 84.0, y, 30.0, dh), 11.5, 500, false, MUTED);
                let bar = rect(days.left + 116.0, y + dh / 2.0 - 2.0, rw - 116.0 - 96.0, 4.0);
                self.fill(dc, bar, 2.0, (255, 255, 255, 0.1));
                let span = (hi - lo).max(1.0);
                let a = bar.left + (bar.right - bar.left) * ((d.min as f32 - lo) / span);
                let z = bar.left + (bar.right - bar.left) * ((d.max as f32 - lo) / span);
                if let Some(g) = self.gfx.gradient((a, 0.0), (z.max(a + 1.0), 0.0), &[(0.0, rgba(108, 197, 255, 1.0)), (0.5, rgba(255, 209, 102, 1.0)), (1.0, rgba(255, 138, 76, 1.0))]) {
                    unsafe { dc.FillRoundedRectangle(&rounded(rect(a, bar.top, (z - a).max(4.0), 4.0), 2.0), &g) };
                }
                self.text(dc, &format!("{}°", d.max), rect(bar.right + 6.0, y, 30.0, dh), 11.5, 600, false, WHITE);
                if d.rain > 20 {
                    self.text_right(dc, &format!("{}%", d.rain), days.right - 12.0, y, dh, 10.0, 500, MUTED);
                }
            }
        }

        // —— Control ——
        fn paint_control(&mut self, dc: &ID2D1DeviceContext, l: &Live, b: D2D_RECT_F) {
            let q = l.quick.clone();
            let tiles: [(&'static str, &str, Option<bool>, String); 4] = [
                (
                    "wifi",
                    "Wi-Fi",
                    q.as_ref().and_then(|q| q.wifi),
                    match &q {
                        None => "…".into(),
                        Some(q) => match q.wifi {
                            None => "No Wi-Fi".into(),
                            Some(true) => q.ssid.clone().unwrap_or_else(|| "On".into()),
                            Some(false) if q.ethernet => "Off · Ethernet connected".into(),
                            Some(false) => "Off".into(),
                        },
                    },
                ),
                ("bluetooth", "Bluetooth", q.as_ref().and_then(|q| q.bluetooth), match &q { None => "…".into(), Some(q) => match q.bluetooth { None => "No adapter".into(), Some(true) => "On".into(), Some(false) => "Off".into() } }),
                ("dark", "Dark theme", q.as_ref().map(|q| q.dark), match &q { None => "…".into(), Some(q) => if q.dark { "On".into() } else { "Off".into() } }),
                ("night", "Night light", q.as_ref().and_then(|q| q.night_light), match &q { None => "…".into(), Some(q) => if q.night_light == Some(true) { "On".into() } else { "Off".into() } }),
            ];
            let gap = 10.0;
            let tw = ((b.right - b.left) - 3.0 * gap) / 4.0;
            let th = (b.bottom - b.top) - 46.0 - gap;
            for (i, (icon, name, on, detail)) in tiles.iter().enumerate() {
                let r = rect(b.left + i as f32 * (tw + gap), b.top, tw, th);
                self.fill(dc, r, 18.0, if self.is_hover(&T::Tile(i)) { CARD_HI } else { CARD });
                let ic = rect(r.left + 14.0, r.top + 14.0, 36.0, 36.0);
                let lit = *on == Some(true);
                self.fill(dc, ic, 18.0, if lit { ACCENT } else { (42, 42, 46, 1.0) });
                self.ico(dc, *icon, ic.left + 9.0, ic.top + 9.0, 18.0, if lit { WHITE } else { MUTED });
                self.text(dc, name, rect(r.left + 14.0, r.bottom - 46.0, tw - 28.0, 20.0), 13.5, 650, false, WHITE);
                self.text(dc, detail, rect(r.left + 14.0, r.bottom - 26.0, tw - 28.0, 16.0), 11.5, 400, false, MUTED);
                self.hit(r, T::Tile(i));
            }
            let power = [("lock", "Lock"), ("moon", "Sleep"), ("restart", "Restart"), ("power", "Shut down")];
            for (i, (icon, label)) in power.iter().enumerate() {
                let r = rect(b.left + i as f32 * (tw + gap), b.bottom - 46.0, tw, 46.0);
                let armed = self.armed.is_some_and(|(a, at)| a == i && at.elapsed() < Duration::from_secs(3));
                self.fill(dc, r, 14.0, if armed { (255, 69, 58, 1.0) } else if self.is_hover(&T::Power(i)) { CARD_HI } else { CARD });
                let label = if armed { "Click again" } else { label };
                let w = self.gfx.text_width(label, 12.5, 600) + 24.0;
                let x = (r.left + r.right - w) / 2.0;
                self.ico(dc, icon, x, r.top + 15.0, 16.0, WHITE);
                self.text(dc, label, rect(x + 24.0, r.top, w, 46.0), 12.5, 600, false, WHITE);
                self.hit(r, T::Power(i));
            }
        }

        fn paint_overlay(&mut self, dc: &ID2D1DeviceContext, l: &Live) {
            match &self.overlay {
                Some(Overlay::Outputs) => {
                    let n = l.outputs.len().max(1);
                    let w = 280.0;
                    let h = n as f32 * 34.0 + 12.0;
                    // just above the output button (right end of the volume row)
                    let vr_right = PAD + (PW - 2.0 * PAD - 236.0 - 10.0);
                    let r = rect(vr_right - 8.0 - w, PH - PAD - 44.0 - h - 6.0, w, h);
                    self.hits.insert(0, (rect(0.0, 0.0, PW, PH), T::Overlay));
                    self.fill(dc, r, 14.0, (40, 40, 44, 1.0));
                    for (i, o) in l.outputs.iter().enumerate() {
                        let row = rect(r.left + 6.0, r.top + 6.0 + i as f32 * 34.0, w - 12.0, 32.0);
                        if self.is_hover(&T::OutputPick(i)) {
                            self.fill(dc, row, 9.0, (255, 255, 255, 0.08));
                        }
                        if o.default {
                            self.ico(dc, "check", row.left + 8.0, row.top + 8.0, 16.0, ACCENT);
                        }
                        let name = o.name.clone();
                        self.text(dc, &name, rect(row.left + 30.0, row.top, w - 50.0, 32.0), 12.5, 500, false, WHITE);
                        self.hits.insert(0, (row, T::OutputPick(i)));
                    }
                }
                Some(Overlay::Qr(svg)) => {
                    let svg = svg.clone();
                    self.fill(dc, rect(0.0, 0.0, PW, PH), 30.0, (0, 0, 0, 0.88));
                    let s = 220.0;
                    let card = rect((PW - s) / 2.0 - 12.0, BODY_Y, s + 24.0, s + 24.0);
                    self.fill(dc, card, 16.0, (255, 255, 255, 1.0));
                    self.gfx.svg(dc, &svg, card.left + 12.0, card.top + 12.0, s, s);
                    self.text(dc, "Scan with your phone · click to close", rect(0.0, card.bottom + 10.0, PW, 18.0), 12.0, 500, true, MUTED);
                    self.hits.insert(0, (rect(0.0, 0.0, PW, PH), T::Overlay));
                }
                None => {}
            }
        }

        // —— input ——

        fn at(&self, lparam: LPARAM) -> (f32, f32) {
            let x = (lparam.0 & 0xffff) as i16 as f32 / self.scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / self.scale;
            (x, y)
        }

        fn hit_at(&self, x: f32, y: f32) -> Option<T> {
            self.hits.iter().find(|(r, _)| inside(r, x, y)).map(|(_, t)| t.clone())
        }

        fn click(&mut self, t: T, x: f32) {
            let app = self.app.clone();
            let transport = match &t {
                T::Prev => "previous",
                T::Next => "next",
                _ => "toggle",
            };
            match t {
                T::Tab(i) => {
                    self.flush_note();
                    self.tab = i;
                    self.overlay = None;
                    self.on_tab();
                }
                T::Pin => self.pinned = !self.pinned,
                T::Mute => {
                    let muted = live().volume.map(|v| v.1).unwrap_or(false);
                    live_mut(|l| l.volume = l.volume.map(|(v, _)| (v, !muted)));
                    std::thread::spawn(move || {
                        let _ = crate::system_control::set_mute(!muted);
                    });
                }
                T::Prev | T::Play | T::Next => {
                    let a = transport;
                    if a == "toggle" {
                        live_mut(|l| {
                            if let Some(m) = l.media.as_mut() {
                                m.playing = !m.playing;
                            }
                        });
                    }
                    std::thread::spawn(move || {
                        let _ = crate::system_control::media_transport(a.to_string());
                    });
                }
                T::Tool(i) => {
                    let tool = TOOLS[i].0;
                    self.tool_note = Some((i, String::new(), Instant::now() - Duration::from_secs(10)));
                    std::thread::spawn(move || {
                        let out = crate::notch_panel::run_tool(&app, tool);
                        if let Ok(mut o) = TOOL_OUT.lock() {
                            *o = Some(out);
                        }
                        post(WM_APP_WAKE);
                    });
                }
                T::Vol => {
                    self.drag_vol = true;
                    unsafe {
                        SetCapture(self.panel);
                    }
                    self.set_vol_at(x);
                }
                T::Output => self.overlay = if self.overlay.is_some() { None } else { Some(Overlay::Outputs) },
                T::OutputPick(i) => {
                    self.overlay = None;
                    if let Some(o) = live().outputs.get(i).cloned() {
                        std::thread::spawn(move || {
                            if let Ok(outs) = crate::notch_panel::set_output(&o.id).and_then(|_| crate::notch_panel::list_outputs()) {
                                live_mut(|l| l.outputs = outs);
                            }
                            post(WM_APP_WAKE);
                        });
                    }
                }
                T::Overlay => self.overlay = None,
                T::Input(f) => {
                    self.focus = Some(f);
                    self.caret_at = Instant::now();
                }
                T::ClipItem(i) => {
                    if let Some(text) = live().clipboard.get(i).cloned() {
                        let _ = crate::notch_panel::copy_text(&text);
                        self.copied = Some((i, Instant::now()));
                    }
                }
                T::ClipClear => {
                    crate::notch_panel::clipboard_clear();
                    live_mut(|l| l.clipboard.clear());
                }
                T::ShelfItem(i) => {
                    if let Some(it) = live().shelf.get(i).cloned() {
                        let _ = crate::shelf::shelf_reveal(it.path);
                    }
                }
                T::ShelfX(i) => {
                    if let Some(it) = live().shelf.get(i).cloned() {
                        std::thread::spawn(move || {
                            let _ = crate::shelf::remove_now(&app, &it.name);
                            WANT_SHELF.store(true, Ordering::SeqCst);
                        });
                    }
                }
                T::ShelfCopyAll => {
                    let paths: Vec<String> = live().shelf.iter().map(|i| i.path.clone()).collect();
                    let owner = self.panel.0 as isize;
                    std::thread::spawn(move || {
                        let _ = crate::shelf::copy_now(owner, &paths);
                    });
                }
                T::ShelfPaste => {
                    std::thread::spawn(move || {
                        let _ = crate::shelf::paste_now(&app);
                        WANT_SHELF.store(true, Ordering::SeqCst);
                    });
                }
                T::ShelfClear => {
                    std::thread::spawn(move || {
                        let _ = crate::shelf::clear_now(&app);
                        WANT_SHELF.store(true, Ordering::SeqCst);
                    });
                }
                T::TimerGo => {
                    let mut t = TIMER.lock().unwrap_or_else(|e| e.into_inner());
                    if t.is_some() {
                        *t = None;
                    } else {
                        *t = Some((Instant::now() + Duration::from_secs(self.timer_len as u64), self.timer_len));
                    }
                }
                T::TimerPreset(m) => {
                    self.timer_len = m * 60;
                    let mut t = TIMER.lock().unwrap_or_else(|e| e.into_inner());
                    if t.is_some() {
                        *t = Some((Instant::now() + Duration::from_secs(m as u64 * 60), m * 60));
                    }
                }
                T::WeatherChange => {
                    live_mut(|l| l.city = None);
                    self.city_draft.clear();
                    self.focus = Some(Field::City);
                }
                T::Tile(i) => {
                    let id = ["wifi", "bluetooth", "dark", "night"][i];
                    std::thread::spawn(move || {
                        if let Ok(q) = crate::notch_panel::quick_toggle(&app, id) {
                            live_mut(|l| l.quick = Some(q));
                        }
                        post(WM_APP_WAKE);
                    });
                }
                T::Power(i) => {
                    let action = ["lock", "sleep", "restart", "shutdown"][i];
                    let confirm = i >= 2;
                    if confirm && !self.armed.is_some_and(|(a, at)| a == i && at.elapsed() < Duration::from_secs(3)) {
                        self.armed = Some((i, Instant::now()));
                    } else {
                        self.armed = None;
                        self.close();
                        std::thread::spawn(move || {
                            let _ = crate::system_control::power_action(action.to_string());
                        });
                    }
                }
                T::MiniClose | T::MiniExpand => {}
            }
        }

        fn set_vol_at(&mut self, x: f32) {
            // the slider's span, as laid out in paint_home
            let left = PAD + 40.0;
            let width = (PW - 2.0 * PAD - 236.0 - 10.0) - 40.0 - 150.0 - 44.0;
            let v = ((x - left) / width).clamp(0.0, 1.0);
            live_mut(|l| l.volume = Some((v, false)));
            std::thread::spawn(move || {
                let _ = crate::system_control::set_master_volume(v);
            });
        }

        fn key(&mut self, msg: u32, wparam: WPARAM) {
            let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if msg == WM_KEYDOWN {
                let vk = wparam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    if self.overlay.is_some() {
                        self.overlay = None;
                    } else {
                        self.close();
                    }
                    return;
                }
                let Some(f) = self.focus else { return };
                if vk == VK_BACK.0 {
                    let s = self.field_mut(f);
                    if ctrl {
                        let trimmed = s.trim_end().to_string();
                        let cut = trimmed.rfind([' ', '\n']).map(|i| i + 1).unwrap_or(0);
                        s.truncate(cut);
                    } else {
                        s.pop();
                    }
                    self.edited(f);
                } else if vk == VK_RETURN.0 {
                    match f {
                        Field::Note => {
                            self.note.push('\n');
                            self.edited(f);
                        }
                        Field::TimerCustom => {
                            if let Ok(m) = self.timer_custom.replace(',', ".").trim().parse::<f32>() {
                                if m > 0.0 && m < 600.0 {
                                    let secs = (m * 60.0).round() as u32;
                                    self.timer_len = secs;
                                    if let Ok(mut t) = TIMER.lock() {
                                        *t = Some((Instant::now() + Duration::from_secs(secs as u64), secs));
                                    }
                                }
                            }
                            self.timer_custom.clear();
                        }
                        Field::City => {
                            let c = self.city_draft.trim().to_string();
                            if !c.is_empty() {
                                let app = self.app.clone();
                                let save = c.clone();
                                std::thread::spawn(move || {
                                    if let Some(db) = app.try_state::<crate::db::DbState>() {
                                        let _ = crate::db::set_setting(&db.lock(), "notch_weather_city", &save);
                                    }
                                });
                                live_mut(|l| l.city = Some(c));
                                self.focus = None;
                            }
                        }
                        Field::ClipSearch => {
                            // Enter copies the first match
                            let q = self.clip_q.trim().to_lowercase();
                            if let Some((i, t)) = live().clipboard.iter().enumerate().find(|(_, t)| q.is_empty() || t.to_lowercase().contains(&q)) {
                                let _ = crate::notch_panel::copy_text(t);
                                self.copied = Some((i, Instant::now()));
                            }
                        }
                    }
                } else if ctrl && vk == b'V' as u16 {
                    if let Some(text) = crate::shelf::clipboard_text() {
                        let text = if f == Field::Note { text } else { text.lines().next().unwrap_or("").to_string() };
                        self.field_mut(f).push_str(&text);
                        self.edited(f);
                    }
                }
            } else if msg == WM_CHAR {
                let Some(f) = self.focus else { return };
                let code = wparam.0 as u32;
                if code >= 0x20 && code != 0x7f {
                    if let Some(c) = char::from_u32(code) {
                        if !(f == Field::TimerCustom && !(c.is_ascii_digit() || c == '.' || c == ',')) {
                            self.field_mut(f).push(c);
                            self.edited(f);
                        }
                    }
                }
            }
            self.caret_at = Instant::now();
        }

        fn field_mut(&mut self, f: Field) -> &mut String {
            match f {
                Field::ClipSearch => &mut self.clip_q,
                Field::Note => &mut self.note,
                Field::TimerCustom => &mut self.timer_custom,
                Field::City => &mut self.city_draft,
            }
        }

        fn edited(&mut self, f: Field) {
            if f == Field::Note {
                self.note_dirty = Some(Instant::now());
            }
            if f == Field::ClipSearch {
                self.clip_scroll = 0.0;
            }
        }
    }

    fn play_glyph(gfx: &Gfx, dc: &ID2D1DeviceContext, cx: f32, cy: f32, u: f32, playing: bool, c: Col) {
        let Some(b) = gfx.solid(col(c)) else { return };
        let brush: ID2D1Brush = b.into();
        if playing {
            unsafe {
                dc.FillRoundedRectangle(&rounded(rect(cx - u * 0.7, cy - u * 0.8, u * 0.5, u * 1.6), 1.5), &brush);
                dc.FillRoundedRectangle(&rounded(rect(cx + u * 0.2, cy - u * 0.8, u * 0.5, u * 1.6), 1.5), &brush);
            }
        } else {
            gfx.fill_polygon(dc, &[(cx - u * 0.55, cy - u * 0.85), (cx + u * 0.85, cy), (cx - u * 0.55, cy + u * 0.85)], &brush);
        }
    }

    unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let handled = with(|u| -> Option<LRESULT> {
            match msg {
                WM_APP_ASK => {
                    u.take_asks();
                    Some(LRESULT(0))
                }
                WM_APP_WAKE => {
                    if u.open {
                        u.render();
                    }
                    if u.mini_open {
                        u.mini_render();
                    }
                    Some(LRESULT(0))
                }
                WM_TIMER => {
                    if wparam.0 == TIMER_ANIM {
                        u.render();
                    } else {
                        u.tick();
                    }
                    Some(LRESULT(0))
                }
                WM_ACTIVATE => {
                    if (wparam.0 & 0xffff) == 0 && u.open && !u.pinned && !u.drag_vol {
                        u.close();
                    }
                    Some(LRESULT(0))
                }
                WM_MOUSEACTIVATE => Some(LRESULT(MA_ACTIVATE as isize)),
                WM_MOUSEMOVE => {
                    let (x, y) = u.at(lparam);
                    if u.drag_vol {
                        u.set_vol_at(x);
                        u.render();
                        return Some(LRESULT(0));
                    }
                    if !u.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: u.panel, dwHoverTime: 0 };
                        let _ = unsafe { TrackMouseEvent(&mut tme) };
                        u.tracking = true;
                    }
                    let h = u.hit_at(x, y);
                    if h != u.hover {
                        u.hover = h;
                        u.render();
                    }
                    Some(LRESULT(0))
                }
                WM_MOUSELEAVE => {
                    u.tracking = false;
                    u.hover = None;
                    u.render();
                    Some(LRESULT(0))
                }
                WM_LBUTTONDOWN => {
                    let (x, y) = u.at(lparam);
                    u.pressed = u.hit_at(x, y);
                    if u.pressed == Some(T::Vol) {
                        u.click(T::Vol, x);
                        u.render();
                    }
                    Some(LRESULT(0))
                }
                WM_LBUTTONUP => {
                    let (x, y) = u.at(lparam);
                    if u.drag_vol {
                        u.drag_vol = false;
                        let _ = unsafe { ReleaseCapture() };
                        return Some(LRESULT(0));
                    }
                    let h = u.hit_at(x, y);
                    if let (Some(a), Some(b)) = (u.pressed.take(), h) {
                        if a == b {
                            u.click(a, x);
                        }
                    }
                    u.render();
                    Some(LRESULT(0))
                }
                WM_MOUSEWHEEL => {
                    let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                    if TABS[u.tab].0 == "clipboard" {
                        u.clip_scroll = (u.clip_scroll - delta / 120.0 * 60.0).max(0.0);
                        u.render();
                    }
                    Some(LRESULT(0))
                }
                WM_KEYDOWN | WM_CHAR => {
                    u.key(msg, wparam);
                    if u.open {
                        u.render();
                    }
                    Some(LRESULT(0))
                }
                WM_DROPFILES => {
                    let drop = HDROP(wparam.0 as *mut _);
                    let n = unsafe { DragQueryFileW(drop, u32::MAX, None) };
                    let mut paths = Vec::new();
                    for i in 0..n {
                        let len = unsafe { DragQueryFileW(drop, i, None) } as usize;
                        let mut buf = vec![0u16; len + 1];
                        unsafe { DragQueryFileW(drop, i, Some(&mut buf)) };
                        paths.push(String::from_utf16_lossy(&buf[..len]));
                    }
                    unsafe { DragFinish(drop) };
                    let app = u.app.clone();
                    u.tab = TABS.iter().position(|(id, _)| *id == "shelf").unwrap_or(2);
                    std::thread::spawn(move || {
                        let _ = crate::shelf::add_now(&app, &paths);
                        WANT_SHELF.store(true, Ordering::SeqCst);
                    });
                    u.render();
                    Some(LRESULT(0))
                }
                _ => None,
            }
        })
        .flatten();
        match handled {
            Some(r) => r,
            None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    // —— the mini player ——

    impl Ui {
        fn mini_size(&self) -> (f32, f32) {
            (MW, if self.mini_big { MH_BIG } else { MH })
        }

        fn mini_show(&mut self) {
            let (w, h) = self.mini_size();
            let (pw, ph) = ((w * self.scale).ceil() as i32, (h * self.scale).ceil() as i32);
            let saved = self
                .app
                .try_state::<crate::db::DbState>()
                .and_then(|db| crate::db::get_setting(&db.lock(), "mini_player_pos").ok())
                .and_then(|s| {
                    let (x, y) = s.split_once(',')?;
                    Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))
                });
            // remembered as the compact player's top-left; the card sits on the same bottom edge
            let compact_h = (MH * self.scale).ceil() as i32;
            let (x, top) = saved.unwrap_or_else(|| match crate::native_bar::geometry() {
                Some(g) => (g.left + g.width - pw - 16, g.top - compact_h - 14),
                None => unsafe { (GetSystemMetrics(SM_CXSCREEN) - pw - 24, GetSystemMetrics(SM_CYSCREEN) - compact_h - 110) },
            });
            let y = top + compact_h - ph;
            unsafe {
                let _ = SetWindowPos(self.mini, Some(HWND_TOPMOST), x, y, pw, ph, SWP_SHOWWINDOW | SWP_NOACTIVATE);
            }
            self.mini_open = true;
            MINI_OPEN.store(true, Ordering::SeqCst);
            unsafe {
                SetTimer(Some(self.panel), TIMER_TICK, if self.open { 250 } else { 500 }, None);
            }
            self.wake_worker();
            self.mini_render();
        }

        fn mini_close(&mut self) {
            self.mini_open = false;
            MINI_OPEN.store(false, Ordering::SeqCst);
            unsafe {
                let _ = ShowWindow(self.mini, SW_HIDE);
            }
            SHOWING.store(self.open, Ordering::SeqCst);
        }

        fn mini_resize(&mut self) {
            let (w, h) = self.mini_size();
            let (pw, ph) = ((w * self.scale).ceil() as i32, (h * self.scale).ceil() as i32);
            unsafe {
                let mut r = RECT::default();
                let _ = GetWindowRect(self.mini, &mut r);
                // grow upward, keeping the bottom edge where it was
                let _ = SetWindowPos(self.mini, Some(HWND_TOPMOST), r.left, r.bottom - ph, pw, ph, SWP_NOACTIVATE);
            }
            self.mini_render();
        }

        fn mini_save_pos(&self) {
            let mut r = RECT::default();
            unsafe {
                let _ = GetWindowRect(self.mini, &mut r);
            }
            let (_, h) = self.mini_size();
            // remember the compact player's top-left
            let y = r.bottom - (MH * self.scale).ceil() as i32;
            let _ = h;
            let value = format!("{},{}", r.left, y);
            let app = self.app.clone();
            std::thread::spawn(move || {
                if let Some(db) = app.try_state::<crate::db::DbState>() {
                    let _ = crate::db::set_setting(&db.lock(), "mini_player_pos", &value);
                }
            });
        }

        fn mini_render(&mut self) {
            if !self.mini_open {
                return;
            }
            let (w, h) = self.mini_size();
            let Ok(dc) = self.mini_layer.begin(&self.gfx, (w * self.scale).ceil() as u32, (h * self.scale).ceil() as u32, self.scale) else { return };
            self.mini_hits.clear();
            let l = live();
            let card = rect(0.0, 0.0, w, h);
            self.fill(&dc, card, 22.0, (8, 8, 10, 0.96));
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.1)) {
                unsafe { dc.DrawRoundedRectangle(&rounded(rect(0.5, 0.5, w - 1.0, h - 1.0), 22.0), &b, 1.0, None) };
            }
            let Some(m) = l.media.clone() else {
                self.text(&dc, "Nothing playing", card, 13.0, 500, true, MUTED);
                self.mini_chrome(&dc, w);
                let _ = self.mini_layer.end(&self.gfx);
                return;
            };
            let pos = media_pos(&l);
            let dur = m.duration_ms.filter(|d| *d > 0).map(|d| d as f32);
            let line = l.lyrics.as_ref().zip(pos).and_then(|(ly, p)| ly.lines.iter().rev().find(|x| x.at_ms as f32 <= p).map(|x| x.text.trim().to_string())).unwrap_or_default();
            if !self.mini_big {
                let cover = rect(12.0, 12.0, 58.0, 58.0);
                self.draw_cover(&dc, &m, cover, 12.0);
                let tx = cover.right + 12.0;
                let tw = w - tx - 118.0;
                self.text(&dc, &m.title, rect(tx, 16.0, tw, 20.0), 14.0, 700, false, WHITE);
                self.text(&dc, m.artist.as_deref().unwrap_or(""), rect(tx, 36.0, tw, 18.0), 12.0, 500, false, MUTED);
                // controls
                let cy = 40.0;
                for (t, cx, icon) in [(T::Prev, w - 98.0, "prev"), (T::Next, w - 30.0, "next")] {
                    let r = rect(cx - 15.0, cy - 15.0, 30.0, 30.0);
                    if self.mini_hover.as_ref() == Some(&t) {
                        self.fill(&dc, r, 15.0, (255, 255, 255, 0.08));
                    }
                    self.ico(&dc, icon, r.left + 7.0, r.top + 7.0, 16.0, WHITE);
                    self.mini_hits.push((r, t));
                }
                let r = rect(w - 64.0 - 16.0, cy - 16.0, 32.0, 32.0);
                self.fill(&dc, r, 16.0, (255, 255, 255, 1.0));
                play_glyph(&self.gfx, &dc, w - 64.0, cy, 8.0, m.playing, (0, 0, 0, 1.0));
                self.mini_hits.push((r, T::Play));
                // progress, then the lyric line
                let track = rect(tx, 60.0, w - tx - 14.0, 3.0);
                self.fill(&dc, track, 1.5, (255, 255, 255, 0.14));
                if let (Some(p), Some(d)) = (pos, dur) {
                    self.fill(&dc, D2D_RECT_F { right: track.left + (track.right - track.left) * (p / d).clamp(0.0, 1.0), ..track }, 1.5, WHITE);
                }
                if !line.is_empty() {
                    self.fill(&dc, rect(0.0, 80.0, w, h - 80.0), 0.0, (0, 0, 0, 0.35));
                    self.text(&dc, &line, rect(14.0, 80.0, w - 28.0, h - 80.0), 12.5, 650, false, WHITE);
                } else {
                    self.text(&dc, &app_name(m.app.as_deref()), rect(14.0, 80.0, w - 28.0, h - 80.0), 10.5, 600, false, MUTED);
                }
            } else {
                let cover = rect((w - 132.0) / 2.0, 22.0, 132.0, 132.0);
                self.draw_cover(&dc, &m, cover, 18.0);
                self.text(&dc, &m.title, rect(16.0, 164.0, w - 32.0, 22.0), 16.0, 700, true, WHITE);
                self.text(&dc, m.artist.as_deref().unwrap_or(""), rect(16.0, 186.0, w - 32.0, 18.0), 12.5, 500, true, MUTED);
                let track = rect(20.0, 214.0, w - 40.0, 6.0);
                self.fill(&dc, track, 3.0, (255, 255, 255, 0.18));
                if let (Some(p), Some(d)) = (pos, dur) {
                    self.fill(&dc, D2D_RECT_F { right: track.left + (track.right - track.left) * (p / d).clamp(0.0, 1.0), ..track }, 3.0, WHITE);
                    self.text(&dc, &fmt_ms(p), rect(20.0, 224.0, 60.0, 16.0), 11.0, 500, false, MUTED);
                    self.text_right(&dc, &fmt_ms(d), w - 20.0, 224.0, 16.0, 11.0, 500, MUTED);
                }
                let cy = 260.0;
                let cx = w / 2.0;
                for (t, dx, icon) in [(T::Prev, -64.0, "prev"), (T::Next, 64.0, "next")] {
                    let r = rect(cx + dx - 20.0, cy - 20.0, 40.0, 40.0);
                    if self.mini_hover.as_ref() == Some(&t) {
                        self.fill(&dc, r, 20.0, (255, 255, 255, 0.08));
                    }
                    self.ico(&dc, icon, r.left + 9.0, r.top + 9.0, 22.0, WHITE);
                    self.mini_hits.push((r, t));
                }
                let r = rect(cx - 24.0, cy - 24.0, 48.0, 48.0);
                self.fill(&dc, r, 24.0, (255, 255, 255, 1.0));
                play_glyph(&self.gfx, &dc, cx, cy, 11.0, m.playing, (0, 0, 0, 1.0));
                self.mini_hits.push((r, T::Play));
                if !line.is_empty() {
                    self.text(&dc, &line, rect(16.0, 288.0, w - 32.0, 22.0), 13.0, 650, true, WHITE);
                }
            }
            self.mini_chrome(&dc, w);
            let _ = self.mini_layer.end(&self.gfx);
        }

        /// The small expand and close marks in the top-right corner.
        fn mini_chrome(&mut self, dc: &ID2D1DeviceContext, w: f32) {
            let show = self.mini_hover.is_some();
            let a = if show { 0.9 } else { 0.35 };
            let ex = rect(w - 50.0, 4.0, 20.0, 20.0);
            let cl = rect(w - 26.0, 4.0, 20.0, 20.0);
            self.ico(dc, if self.mini_big { "shrink" } else { "expand" }, ex.left + 3.0, ex.top + 3.0, 14.0, (255, 255, 255, a));
            self.ico(dc, "close", cl.left + 3.0, cl.top + 3.0, 14.0, (255, 255, 255, a));
            self.mini_hits.insert(0, (ex, T::MiniExpand));
            self.mini_hits.insert(0, (cl, T::MiniClose));
        }

        fn mini_hit(&self, x: f32, y: f32) -> Option<T> {
            self.mini_hits.iter().find(|(r, _)| inside(r, x, y)).map(|(_, t)| t.clone())
        }
    }

    unsafe extern "system" fn mini_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let handled = with(|u| -> Option<LRESULT> {
            match msg {
                WM_NCHITTEST => {
                    // drag it anywhere but its buttons
                    let mut pt = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
                    let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt) };
                    let (x, y) = (pt.x as f32 / u.scale, pt.y as f32 / u.scale);
                    Some(LRESULT(if u.mini_hit(x, y).is_some() { HTCLIENT as isize } else { HTCAPTION as isize }))
                }
                WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
                WM_EXITSIZEMOVE => {
                    u.mini_save_pos();
                    Some(LRESULT(0))
                }
                WM_MOUSEMOVE | WM_NCMOUSEMOVE => {
                    if !u.mini_tracking {
                        let flags = if msg == WM_NCMOUSEMOVE { TME_LEAVE | windows::Win32::UI::Input::KeyboardAndMouse::TME_NONCLIENT } else { TME_LEAVE };
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: flags, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = unsafe { TrackMouseEvent(&mut tme) };
                        u.mini_tracking = true;
                    }
                    let h = if msg == WM_MOUSEMOVE {
                        let (x, y) = u.at(lparam);
                        u.mini_hit(x, y)
                    } else {
                        Some(T::Overlay) // over the body: show the corner marks
                    };
                    if h != u.mini_hover {
                        u.mini_hover = h;
                        u.mini_render();
                    }
                    None
                }
                WM_MOUSELEAVE | 0x02A2 /* WM_NCMOUSELEAVE */ => {
                    u.mini_tracking = false;
                    u.mini_hover = None;
                    u.mini_render();
                    Some(LRESULT(0))
                }
                WM_LBUTTONUP => {
                    let (x, y) = u.at(lparam);
                    match u.mini_hit(x, y) {
                        Some(T::MiniClose) => u.mini_close(),
                        Some(T::MiniExpand) => {
                            u.mini_big = !u.mini_big;
                            u.mini_resize();
                        }
                        Some(t @ (T::Prev | T::Play | T::Next)) => u.click(t, x),
                        _ => {}
                    }
                    u.mini_render();
                    Some(LRESULT(0))
                }
                _ => None,
            }
        })
        .flatten();
        match handled {
            Some(r) => r,
            None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }
}
