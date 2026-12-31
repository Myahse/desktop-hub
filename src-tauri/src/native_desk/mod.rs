//! Native desktop widgets: one Direct2D window lying just above the wallpaper (your apps
//! always cover it), drawing every widget of the saved layout on clear glass whose edges bend the wallpaper,
//! with macOS-style editing (right-click or "Edit widgets": move, resize, remove, add from
//! a native gallery). Widgets themselves live in `widgets/` and use the toolkit in `kit`.

pub mod kit;
#[cfg(windows)]
pub mod snow;
#[cfg(windows)]
pub mod snowball;
pub mod weather;
pub mod widgets;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use tauri::AppHandle;

static RUNNING: AtomicBool = AtomicBool::new(false);
static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
/// The window with the icons and widgets, if it is there (0: not).
pub fn window() -> isize {
    HWND_RAW.load(Ordering::SeqCst)
}

/// Where its icons and widgets are (left, top, right, bottom on the screen).
static SHOWS: Mutex<Vec<[i32; 4]>> = Mutex::new(Vec::new());

/// Does one of its icons or widgets show in this part of the screen?
#[cfg(windows)]
pub fn shows_at(r: &windows::Win32::Foundation::RECT) -> bool {
    window() != 0 && SHOWS.lock().is_ok_and(|s| s.iter().any(|p| p[0] < r.right && p[2] > r.left && p[1] < r.bottom && p[3] > r.top))
}

static EDIT_ASK: AtomicBool = AtomicBool::new(false);
static GALLERY_ASK: AtomicBool = AtomicBool::new(false);
static RELOAD_ASK: AtomicBool = AtomicBool::new(false);
/// Pictures fetched from the web for widgets (URL → bytes, None while loading / failed).
static DOWNLOADS: Mutex<Option<HashMap<String, Option<Vec<u8>>>>> = Mutex::new(None);

pub fn is_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Starts the widget layer (desktop mode on).
pub fn start(app: &AppHandle) {
    if std::env::var_os("LUCENT_PROBE_NO_DESK").is_some() {
        return;
    }
    #[cfg(windows)]
    {
        if RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        let ok = std::thread::Builder::new().name("native-desk".into()).spawn(move || {
            if let Err(e) = imp::run(app) {
                eprintln!("[native-desk] {e}");
            }
            RUNNING.store(false, Ordering::SeqCst);
            HWND_RAW.store(0, Ordering::SeqCst);
        });
        if ok.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    #[cfg(not(windows))]
    let _ = app;
}

pub fn stop() {
    RUNNING.store(false, Ordering::SeqCst);
    post(imp::WM_APP_QUIT);
}

/// Asks for a redraw (new data, a fetched picture…).
pub fn wake() {
    post(imp::WM_APP_WAKE);
}

/// Enter (or leave) edit mode.
pub fn edit(on: bool) {
    EDIT_ASK.store(on, Ordering::SeqCst);
    post(imp::WM_APP_EDIT);
}

/// Open the gallery (and edit mode).
pub fn open_gallery() {
    GALLERY_ASK.store(true, Ordering::SeqCst);
    post(imp::WM_APP_EDIT);
}

/// The icon Momo and his friend play with: not drawn meanwhile (a click where it belongs still opens it).
static LENT: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
/// (never longer than this, whatever becomes of them)
const LENT_FOR: std::time::Duration = std::time::Duration::from_secs(100);

pub fn lend(id: &str, on: bool) {
    if let Ok(mut l) = LENT.lock() {
        *l = (on && !id.is_empty()).then(|| (id.to_string(), std::time::Instant::now()));
    }
    wake();
}

/// What Momo has just pushed on the desktop: (a widget or an icon, which one, how hard: right, down).
static NUDGES: Mutex<Vec<(String, String, (f32, f32))>> = Mutex::new(Vec::new());

/// Momo pushes a widget (`id`: its number in the list he was sent) or an icon: it gives way and swings back.
pub fn nudge(kind: &str, id: &str, push: (f32, f32)) {
    if let Ok(mut n) = NUDGES.lock() {
        if n.len() < 16 {
            n.push((kind.to_string(), id.to_string(), push));
        }
    }
    wake();
}

fn lent() -> Option<String> {
    let mut l = LENT.lock().ok()?;
    if l.as_ref().is_some_and(|(_, at)| at.elapsed() > LENT_FOR) {
        *l = None;
    }
    l.as_ref().map(|(id, _)| id.clone())
}

/// The layout was changed elsewhere: read it again.
pub fn reload() {
    RELOAD_ASK.store(true, Ordering::SeqCst);
    wake();
}

fn post(msg: u32) {
    #[cfg(windows)]
    unsafe {
        let h = HWND_RAW.load(Ordering::SeqCst);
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

/// Fetches a picture in the background (widgets ask again on the next frame).
pub(crate) fn fetch_bytes_later(url: &str) {
    let Ok(mut g) = DOWNLOADS.lock() else { return };
    let map = g.get_or_insert_with(HashMap::new);
    if map.contains_key(url) {
        return;
    }
    map.insert(url.to_string(), None);
    let url = url.to_string();
    std::thread::spawn(move || {
        let bytes = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .ok()
            .and_then(|c| c.get(&url).send().ok())
            .and_then(|r| r.bytes().ok())
            .map(|b| b.to_vec());
        if let Ok(mut g) = DOWNLOADS.lock() {
            g.get_or_insert_with(HashMap::new).insert(url, bytes);
        }
        wake();
    });
}

/// A finished download, handed over once: the raw file isn't kept next to the picture made
/// from it (a failed one stays, so it isn't asked for again and again).
fn take_download(url: &str) -> Option<Vec<u8>> {
    let mut g = DOWNLOADS.lock().ok()?;
    let map = g.as_mut()?;
    if map.get(url)?.is_some() {
        // keep the key (with no bytes) so it isn't fetched a second time
        return map.insert(url.to_string(), Some(Vec::new())).flatten().filter(|b| !b.is_empty());
    }
    None
}

#[tauri::command]
pub fn native_desk_edit(on: bool) {
    edit(on);
}

#[tauri::command]
pub fn native_desk_gallery() {
    open_gallery();
}

#[cfg(windows)]
mod imp {
    use super::kit::{alpha, c, Act, Al, Cx, Data, Def, Ev, Widget, DIM, WHITE};
    use super::*;
    use crate::desktop_layout::{DesktopLayout, DesktopTile};
    use crate::native_bar::gfx::{rect, rgba, rounded, Gfx, PartsLayer as Layer};
    use crate::native_hub::behind::Wall;
    use crate::native_hub::lens::{Place, Rim};
    use serde_json::Value;
    use std::cell::RefCell;
    use std::time::{Duration, Instant};
    use tauri::{Emitter, Listener, Manager};
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
    use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1DeviceContext};
    use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, HGDIOBJ, RGN_OR};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows_numerics::Matrix3x2;

    pub const WM_APP_WAKE: u32 = WM_APP + 71;
    pub const WM_APP_QUIT: u32 = WM_APP + 72;
    pub const WM_APP_EDIT: u32 = WM_APP + 73;
    const TIMER_TICK: usize = 1;
    const TIMER_Z: usize = 2;
    /// About 60 frames a second, only while something animates (an icon gliding in).
    const TIMER_ANIM: usize = 3;
    const PAD_Y: f32 = 14.0;
    const PAD_X: f32 = 16.0;
    const RADIUS: f32 = 22.0;
    const SNAP: f32 = 8.0;

    /// A tile as drawn: its place (DIPs, screen) and what it shows.
    /// Widgets have no background unless one was chosen for that widget.
    fn has_bg(opts: &Value) -> bool {
        opts.get("bg").and_then(|v| v.as_str()) == Some("glass")
    }

    struct View {
        id: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        def: Option<&'static Def>,
        style: String,
        size: String,
        opts: Value,
        title: String,
    }

    /// An app dragged off the taskbar onto the desktop (saved in "desktop_apps").
    #[derive(Clone, serde::Serialize, serde::Deserialize)]
    struct DApp {
        id: String,
        name: String,
        launch: Option<String>,
        icon: Option<String>,
        col: i32,
        row: i32,
    }

    fn union(a: D2D_RECT_F, b: D2D_RECT_F) -> D2D_RECT_F {
        D2D_RECT_F { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
    }
    fn overlaps(a: D2D_RECT_F, b: D2D_RECT_F) -> bool {
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
    }
    fn clip_to(a: D2D_RECT_F, b: D2D_RECT_F) -> Option<D2D_RECT_F> {
        let r = D2D_RECT_F { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) };
        (r.right > r.left && r.bottom > r.top).then_some(r)
    }
    const APP_CELL_W: f32 = 96.0;
    const APP_CELL_H: f32 = 108.0;
    const APP_TILE: f32 = 62.0;

    #[derive(Clone, PartialEq, Debug)]
    enum Target {
        Widget(String, u32),
        /// A desktop app tile, and its menu (0 open, 1 remove).
        App(String),
        AppMenu(String, u8),
        Remove(String),
        Resize(String),
        /// This widget's background: none ↔ glass.
        Bg(String),
        Body(String),
        Done,
        Add,
        /// Switch to widget set n (see SETS).
        Set(usize),
        GalCat(usize),
        GalAdd(usize),
        GalClose,
        GalSheet,
    }

    struct Drag {
        id: String,
        dx: f32,
        dy: f32,
        moved: bool,
    }

    /// A gallery entry: a widget in one of its looks.
    struct Entry {
        def: &'static Def,
        style: &'static str,
        label: String,
    }

    struct Gallery {
        cat: usize,
        scroll: f32,
        previews: HashMap<String, Box<dyn Widget>>,
    }

    const CATS: [(&str, &str, &str); 13] = [
        ("time", "Time", "🕒"),
        ("system", "System", "🖥️"),
        ("productivity", "Productivity", "✅"),
        ("info", "Info", "🌤️"),
        ("media", "Media", "🎵"),
        ("fun", "Fun", "🎲"),
        ("apps", "Apps", "🧩"),
        ("ai", "AI", "🤖"),
        ("social", "Messaging", "💬"),
        ("games", "Gaming", "🎮"),
        ("anime", "Anime", "🌸"),
        ("design", "Design", "🎨"),
        ("dev", "Game dev", "🎮"),
    ];

    /// how far from its place something can be pushed
    const SWAY: f32 = 12.0;

    struct Desk {
        app: AppHandle,
        /// how much snow the app icons were last drawn with
        snow_drawn: u64,
        hwnd: HWND,
        gfx: Gfx,
        layer: Layer,
        scale: f32,
        mon: RECT,
        layout: DesktopLayout,
        views: Vec<View>,
        widgets: HashMap<String, Box<dyn Widget>>,
        states: serde_json::Map<String, Value>,
        data: Data,
        edit: bool,
        gallery: Option<Gallery>,
        hits: Vec<(D2D_RECT_F, Target)>,
        hover: Option<Target>,
        pressed: Option<Target>,
        focus: Option<(String, u32)>,
        drag: Option<Drag>,
        /// The wallpaper, for the glass to bend (while there is some), and what was drawn of
        /// each piece last.
        wall: Option<crate::native_hub::behind::Wall>,
        wall_checked: Option<Instant>,
        bent: Vec<(Rim, Place)>,
        /// The pieces of glass of the frame being painted: where, how round.
        glass: Vec<(D2D_RECT_F, f32)>,
        images: HashMap<String, Option<ID2D1Bitmap1>>,
        last_paint: HashMap<String, Instant>,
        caret_at: Instant,
        tracking: bool,
        region_key: String,
        dirty: bool,
        dapps: Vec<DApp>,
        app_sel: Option<String>,
        app_menu: Option<(String, f32, f32)>,
        app_drag: Option<(String, f32, f32, bool)>,
        last_click: Option<(String, Instant)>,
        /// The lyrics on the desktop: there, and light.
        words: Option<bool>,
        launching: Option<(String, Instant)>,
        /// the icon Momo has
        away: Option<String>,
        /// what he pushed (a widget's or an icon's id): how far it is from its place, and how fast it goes
        sway: HashMap<String, [f32; 4]>,
        swayed: Instant,
        /// Apps just dropped from the taskbar, gliding from the drop point into their
        /// cell: id → (start cell origin x, y, when).
        arriving: HashMap<String, (f32, f32, Instant)>,
    }

    static DROPS: Mutex<Vec<serde_json::Value>> = Mutex::new(Vec::new());

    thread_local! {
        static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
    }

    fn with<R>(f: impl FnOnce(&mut Desk) -> R) -> Option<R> {
        DESK.with(|d| d.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
    }

    pub fn run(app: AppHandle) -> Result<(), String> {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = w!("LucentNativeDesk");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc_),
                hInstance: hinstance.into(),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let mon = primary_monitor();
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                class,
                w!("Lucent widgets"),
                WS_POPUP,
                mon.left,
                mon.top,
                mon.right - mon.left,
                mon.bottom - mon.top,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            HWND_RAW.store(hwnd.0 as isize, Ordering::SeqCst);
            let gfx = Gfx::new().map_err(|e| e.to_string())?;
            crate::native_hub::ui::read_wallpaper(&gfx);
            let layer = Layer::new(&gfx, hwnd).map_err(|e| e.to_string())?;
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            let layout = load_layout(&app);
            let states = load_states(&app);
            let desk = Desk {
                snow_drawn: 0,
                app: app.clone(),
                hwnd,
                gfx,
                layer,
                scale,
                mon,
                layout,
                views: Vec::new(),
                widgets: HashMap::new(),
                states,
                data: Data::default(),
                edit: false,
                gallery: None,
                hits: Vec::new(),
                hover: None,
                pressed: None,
                focus: None,
                drag: None,
                wall: None,
                wall_checked: None,
                bent: Vec::new(),
                glass: Vec::new(),
                images: HashMap::new(),
                last_paint: HashMap::new(),
                caret_at: Instant::now(),
                tracking: false,
                region_key: String::new(),
                dirty: true,
                dapps: load_dapps(&app),
                app_sel: None,
                app_menu: None,
                app_drag: None,
                last_click: None,
                launching: None,
                away: None,
                sway: HashMap::new(),
                swayed: Instant::now(),
                words: None,
                arriving: HashMap::new(),
            };
            DESK.with(|d| *d.borrow_mut() = Some(desk));
            with(|d| {
                d.build_views();
                d.render();
            });
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            place_low(hwnd);
            SetTimer(Some(hwnd), TIMER_TICK, 250, None);
            SetTimer(Some(hwnd), TIMER_Z, 2000, None);
            // the layout changed elsewhere (the old web layer, the Hub)
            let listener = app.listen("desktop-layout-changed", |_| reload());
            // an app pulled off the taskbar onto the desktop
            let drop_listener = app.listen("desktop-app-drop", |e| {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(e.payload()) {
                    if let Ok(mut q) = DROPS.lock() {
                        q.push(v);
                    }
                    wake();
                }
            });
            spawn_data(app.clone());

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_APP_QUIT {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            app.unlisten(listener);
            app.unlisten(drop_listener);
            super::snow::stop();
            DESK.with(|d| *d.borrow_mut() = None);
            let _ = DestroyWindow(hwnd);
        }
        Ok(())
    }

    fn primary_monitor() -> RECT {
        unsafe {
            RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }
        }
    }

    /// Keep the window just above the wallpaper: under every app window.
    fn place_low(hwnd: HWND) {
        unsafe {
            let Ok(progman) = FindWindowW(w!("Progman"), None) else { return };
            if progman.0.is_null() {
                return;
            }
            // (the lyrics lie between this window and the wallpaper)
            let mut above = GetWindow(progman, GW_HWNDPREV).ok();
            while let Some(a) = above.filter(|a| crate::lyric_desk::is_ours(a.0 as isize)) {
                above = GetWindow(a, GW_HWNDPREV).ok();
            }
            match above {
                Some(a) if a == hwnd => {}
                Some(a) if !a.0.is_null() => {
                    let _ = SetWindowPos(hwnd, Some(a), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                _ => {
                    let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }

    /// The widget sets you can switch between in edit mode.
    const SETS: [&str; 3] = ["Work", "Home", "Gaming"];

    fn active_set(app: &AppHandle) -> String {
        app.try_state::<crate::db::DbState>()
            .and_then(|db| crate::db::get_setting(&db.lock(), "widget_set").ok())
            .filter(|s| SETS.contains(&s.as_str()))
            .unwrap_or_else(|| SETS[0].to_string())
    }

    fn load_layout(app: &AppHandle) -> DesktopLayout {
        app.try_state::<crate::db::DbState>()
            .and_then(|db| crate::desktop_layout::load(&db).ok())
            .unwrap_or(DesktopLayout { cols: 12, row_height: 56, tiles: Vec::new() })
    }

    fn load_dapps(app: &AppHandle) -> Vec<DApp> {
        app.try_state::<crate::db::DbState>()
            .and_then(|db| crate::db::get_setting(&db.lock(), "desktop_apps").ok())
            .and_then(|raw| serde_json::from_str::<Vec<DApp>>(&raw).ok())
            .unwrap_or_default()
    }

    fn load_states(app: &AppHandle) -> serde_json::Map<String, Value> {
        app.try_state::<crate::db::DbState>()
            .and_then(|db| crate::db::get_setting(&db.lock(), "nwidget_state").ok())
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    /// Live data for widgets, read on a worker about once a second.
    static DATA: Mutex<Option<Data>> = Mutex::new(None);

    /// What the widgets on the desktop show (set when the layout is built): the poller
    /// reads only that.
    static NEEDS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    const NEED_SYSTEM: u8 = 1;
    const NEED_MEDIA: u8 = 2;
    const NEED_EVENTS: u8 = 4;

    fn needs_of(id: &str) -> u8 {
        let mut n = 0;
        if id.starts_with("system.") {
            n |= NEED_SYSTEM;
        }
        if id.starts_with("media.") || id.starts_with("app.spotify") || id.contains("spotify") {
            n |= NEED_MEDIA;
        }
        if id.starts_with("productivity.") || id == "time.calendar" {
            n |= NEED_EVENTS;
        }
        n
    }

    fn spawn_data(app: AppHandle) {
        let _ = std::thread::Builder::new().name("desk-data".into()).spawn(move || {
            let mut tick: u64 = 0;
            let mut d = Data::default();
            while RUNNING.load(Ordering::SeqCst) {
                let needs = NEEDS.load(Ordering::SeqCst);
                if needs & NEED_SYSTEM != 0 {
                    if tick % 2 == 0 {
                        d.stats = Some(crate::sysmon::get_system_stats(app.state()));
                    }
                    if tick % 5 == 0 {
                        d.net = Some(crate::network::quick_net());
                    }
                    if tick % 10 == 0 {
                        d.battery = crate::sysmon::battery_now();
                    }
                }
                if needs & NEED_MEDIA != 0 {
                    // shares the taskbar's recent read
                    d.media = crate::system_control::media_cached(Duration::from_millis(2500));
                    d.media_at = Some(Instant::now());
                    if tick % 2 == 0 {
                        let q = crate::system_control::get_system_controls_quick();
                        d.volume = Some((q.volume, q.muted));
                    }
                }
                if needs & NEED_EVENTS != 0 && tick % 60 == 0 {
                    d.events = crate::commands::list_events(app.state()).unwrap_or_default();
                }
                if let Ok(mut slot) = DATA.lock() {
                    *slot = Some(d.clone());
                }
                tick += 1;
                std::thread::sleep(Duration::from_millis(1000));
            }
        });
    }

    /// Legacy web modules → native widget ids.
    fn legacy(module: &str) -> &'static str {
        match module {
            "clock" => "time.lockscreen",
            "calendar" => "time.calendar",
            "stats" => "system.overview",
            "music" => "media.now-playing",
            "mail" => "productivity.mail",
            "news" => "info.news",
            "event" => "productivity.agenda",
            "quote" => "info.quote",
            "photo" => "media.photo",
            "icons" => "apps.icons",
            "power" => "system.power",
            "shijima" => "fun.shijima",
            "apps" => "apps.group",
            "app" => "apps.single",
            _ => "",
        }
    }

    impl Desk {
        fn dip_w(&self) -> f32 {
            (self.mon.right - self.mon.left) as f32 / self.scale
        }

        fn build_views(&mut self) {
            let width = self.dip_w();
            let (pad, gap, row_h) = (20.0, 10.0, 56.0);
            let cell = ((width - pad * 2.0).max(320.0) - gap * 11.0) / 12.0;
            let span = |size: &str| match size {
                "small" => (2.0, 2.0),
                "large" => (3.0, 3.0),
                "xlarge" => (4.0, 3.0),
                _ => (3.0, 2.0),
            };
            let mut views = Vec::new();
            for t in &self.layout.tiles {
                if t.placement.as_deref().is_some_and(|p| p == "sidebar") {
                    continue;
                }
                let cfg = t.config.clone().unwrap_or(Value::Null);
                let module = cfg.get("module").and_then(|v| v.as_str()).unwrap_or("");
                let lib = cfg.get("libId").and_then(|v| v.as_str()).unwrap_or("");
                let id = if module == "lib" { lib } else { legacy(module) };
                let def = widgets::find(id);
                let size = t.size.clone().unwrap_or_else(|| {
                    if t.col_span >= 4 || t.row_span >= 4 {
                        "xlarge".into()
                    } else if t.col_span >= 3 && t.row_span >= 3 {
                        "large".into()
                    } else if t.col_span >= 3 || t.row_span >= 3 {
                        "medium".into()
                    } else {
                        "small".into()
                    }
                });
                let (cs, rs) = span(&size);
                let (w, h) = match (t.w_px, t.h_px) {
                    (Some(w), Some(h)) => (w as f32, h as f32),
                    _ => (cs * cell + (cs - 1.0) * gap, rs * row_h + (rs - 1.0) * gap),
                };
                let (x, y) = match (t.x, t.y) {
                    (Some(x), Some(y)) => (x as f32, y as f32),
                    _ => (pad + t.col as f32 * (cell + gap), 48.0 + pad + t.row as f32 * (row_h + gap)),
                };
                // legacy modules keep some of their old settings as options
                let mut opts = cfg.get("libOptions").cloned().unwrap_or_else(|| serde_json::json!({}));
                if module != "lib" {
                    if let Some(map) = opts.as_object_mut() {
                        for k in ["appGroup", "appPaths", "appPath", "appLayout", "iconPaths", "powerActions", "quote", "photoUrl", "statsStyle", "bg"] {
                            if let Some(v) = cfg.get(k) {
                                map.insert(k.into(), v.clone());
                            }
                        }
                    }
                }
                let style = cfg
                    .get("libStyle")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .or_else(|| def.and_then(|d| d.styles.first().map(|s| s.0.to_string())))
                    .unwrap_or_else(|| "default".into());
                let title = cfg.get("title").and_then(|v| v.as_str()).unwrap_or(module).to_string();
                views.push(View { id: t.id.clone(), x, y, w, h, def, style, size, opts, title });
            }
            // only an open gallery previews everything (with sample data)
            NEEDS.store(views.iter().map(|v| needs_of(v.def.map(|d| d.id).unwrap_or(""))).fold(0, |a, b| a | b), Ordering::SeqCst);
            self.views = views;
            self.dirty = true;
        }

        fn save_layout(&mut self) {
            // write the views' places, sizes and settings back into the saved layout
            for v in &self.views {
                if let Some(t) = self.layout.tiles.iter_mut().find(|t| t.id == v.id) {
                    t.x = Some(v.x as f64);
                    t.y = Some(v.y as f64);
                    t.size = Some(v.size.clone());
                    let mut cfg = t.config.clone().unwrap_or_else(|| serde_json::json!({}));
                    if let Some(map) = cfg.as_object_mut() {
                        if map.get("module").and_then(|m| m.as_str()) == Some("lib") {
                            map.insert("libOptions".into(), v.opts.clone());
                        } else if let Some(bg) = v.opts.get("bg") {
                            // other kinds keep only the background choice
                            map.insert("bg".into(), bg.clone());
                        }
                    }
                    t.config = Some(cfg);
                }
            }
            if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                let _ = crate::desktop_layout::save(&db, &self.layout);
            }
            let _ = self.app.emit("desktop-layout-changed-native", &self.layout);
        }

        fn save_states(&self) {
            if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                let _ = crate::db::set_setting(&db.lock(), "nwidget_state", &Value::Object(self.states.clone()).to_string());
            }
        }

        // —— drawing ——

        /// The curved edges of the pieces of glass, under everything: each is a small picture
        /// of its own, drawn again only when it moves.
        fn bend_edges(&mut self) {
            if self.glass.is_empty() {
                (self.wall, self.wall_checked) = (None, None);
                self.bent.clear();
                self.layer.sheets(&self.gfx, 0);
                return;
            }
            if self.wall.is_none() || self.wall_checked.is_none_or(|t| t.elapsed().as_secs() >= 5) {
                self.wall_checked = Some(Instant::now());
                let which = crate::native_hub::behind::which_wall();
                if self.wall.as_ref().is_none_or(|w| w.which != which) {
                    crate::native_hub::ui::read_wallpaper(&self.gfx);
                    self.wall = Some(Wall::load(&self.gfx));
                    self.bent.clear();
                }
            }
            let Some(wall) = &self.wall else { return };
            let k = self.scale;
            let sheets = self.layer.sheets(&self.gfx, self.glass.len());
            self.bent.truncate(sheets.len());
            for (i, ((r, radius), sheet)) in self.glass.iter().zip(sheets).enumerate() {
                let (x, y) = ((r.left * k).round(), (r.top * k).round());
                let (w, h) = (((r.right - r.left) * k).round(), ((r.bottom - r.top) * k).round());
                let at = (self.mon.left + x as i32, self.mon.top + y as i32);
                let Some((lens, place)) = wall.lens.as_ref().and_then(|l| Some((l, wall.place(&self.mon, at)?))) else {
                    // (a colour, tiles…: nothing to bend, and nothing of the last one stays)
                    self.bent.clear();
                    self.layer.sheets(&self.gfx, 0);
                    return;
                };
                let rim = Rim { r: [0.0, 0.0, w, h], radius: radius * k, deep: (w.min(h) * 0.24).min(28.0 * k), clip: None };
                if self.bent.get(i) == Some(&(rim, place)) {
                    continue;
                }
                unsafe {
                    let _ = sheet.on.SetOffsetX2(x);
                    let _ = sheet.on.SetOffsetY2(y);
                }
                let win = RECT { left: at.0, top: at.1, right: at.0 + w as i32, bottom: at.1 + h as i32 };
                if lens.draw(&self.gfx, sheet, (w.max(1.0) as u32, h.max(1.0) as u32), &[rim], None, place, &[], crate::native_hub::ui::light_at(&win, &self.mon)).is_ok() {
                    match self.bent.get_mut(i) {
                        Some(b) => *b = (rim, place),
                        None => self.bent.push((rim, place)),
                    }
                }
            }
        }

        fn render(&mut self) {
            self.render_frame();
            // keep frames coming while an icon glides or bounces
            let animating = !self.arriving.is_empty()
                || !self.sway.is_empty()
                || self.launching.as_ref().is_some_and(|(_, t)| t.elapsed().as_millis() < 700);
            unsafe {
                if animating {
                    SetTimer(Some(self.hwnd), TIMER_ANIM, 15, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), TIMER_ANIM);
                }
            }
        }

        fn render_frame(&mut self) {
            if let Some(d) = DATA.lock().ok().and_then(|g| g.clone()) {
                self.data = d;
            }
            // pictures chosen in File Explorer (a widget's folder button)
            let picks = super::kit::take_picks();
            if !picks.is_empty() {
                for (tile, key, value) in picks {
                    if let Some(i) = self.view_index(&tile) {
                        if !self.views[i].opts.is_object() {
                            self.views[i].opts = serde_json::json!({});
                        }
                        if let Some(m) = self.views[i].opts.as_object_mut() {
                            m.insert(key, Value::String(value));
                        }
                    }
                }
                self.save_layout();
            }
            // pictures downloaded since the last frame
            let waiting: Vec<String> = self.images.iter().filter(|(k, v)| v.is_none() && k.starts_with("http")).map(|(k, _)| k.clone()).collect();
            for url in waiting {
                if let Some(bytes) = take_download(&url) {
                    let bmp = self.gfx.decode(&bytes);
                    self.images.insert(url, bmp);
                }
            }
            if std::env::var_os("LUCENT_PROBE_MEM").is_some() {
                use std::sync::atomic::{AtomicU64, Ordering};
                static LAST: AtomicU64 = AtomicU64::new(0);
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 5);
                if LAST.swap(now, Ordering::SeqCst) != now {
                    crate::native_bar::gfx::mem_note(&format!("    desktop pictures {}", crate::native_bar::gfx::weigh(self.images.values().flatten())));
                }
            }
            let (pw, ph) = ((self.mon.right - self.mon.left) as u32, (self.mon.bottom - self.mon.top) as u32);
            let scale = self.scale;
            // Only the parts that show are drawn and kept: the widgets, the desktop icons,
            // the app menu (the window's click region, outside which nothing shows), or the
            // whole screen while editing, in the gallery or dragging an app.
            let full = self.edit || self.gallery.is_some() || self.app_drag.as_ref().is_some_and(|d| d.3);
            let screen = rect(0.0, 0.0, pw as f32 / scale, ph as f32 / scale);
            let apps_box = self.dapps.iter().map(|a| {
                let (x, y) = (20.0 + a.col as f32 * APP_CELL_W, 48.0 + a.row as f32 * APP_CELL_H);
                rect(x, y, APP_CELL_W, APP_CELL_H)
            }).reduce(union);
            let menu_box = self.app_menu.as_ref().map(|(_, x, y)| rect(*x, *y, 150.0, 76.0));
            let view_boxes: Vec<D2D_RECT_F> = self.views.iter().map(|v| {
                let extra = if v.def.map(|d| d.glass).unwrap_or(true) { 0.0 } else { v.h * 0.6 };
                rect(v.x, v.y, v.w, v.h + extra)
            }).collect();
            // Momo (the pet app) can climb onto the widgets: tell him where they are on screen
            let on_screen: Vec<[i32; 4]> = view_boxes
                .iter()
                .zip(self.views.iter())
                .map(|(r, v)| {
                    let px = |x: f32| (x * scale).round() as i32;
                    [self.mon.left + px(r.left), self.mon.top + px(r.top), self.mon.left + px(r.left + v.w), self.mon.top + px(r.top + v.h)]
                })
                .collect();
            crate::momo_link::widgets(&on_screen);
            let (tiles, what): (Vec<_>, Vec<_>) = self.dapps.iter().filter_map(|a| {
                let (cx, cy) = self.app_cell_pos(a.col, a.row);
                let (l, t) = (cx + (APP_CELL_W - APP_TILE) / 2.0, cy + 6.0);
                let px = |x: f32| (x * scale).round() as i32;
                let r = [self.mon.left + px(l), self.mon.top + px(t), self.mon.left + px(l + APP_TILE), self.mon.top + px(t + APP_TILE)];
                a.launch.clone().map(|w| (r, (a.id.clone(), w)))
            }).unzip();
            crate::momo_link::icons(&tiles, &what);
            // what he pushed is drawn a little beside its place
            self.sway_step();
            let view_boxes: Vec<D2D_RECT_F> = view_boxes.iter().zip(&self.views).map(|(r, v)| if self.sway.contains_key(&v.id) { rect(r.left - SWAY, r.top - SWAY, r.right - r.left + 2.0 * SWAY, r.bottom - r.top + 2.0 * SWAY) } else { *r }).collect();
            let mut parts: Vec<D2D_RECT_F> = if full {
                vec![screen]
            } else {
                apps_box.into_iter().chain(menu_box).chain(view_boxes.iter().copied()).filter_map(|r| clip_to(r, screen)).collect()
            };
            // overlapping parts become one
            loop {
                let mut merged = false;
                'outer: for a in 0..parts.len() {
                    for b in a + 1..parts.len() {
                        if overlaps(parts[a], parts[b]) {
                            parts[a] = union(parts[a], parts[b]);
                            parts.remove(b);
                            merged = true;
                            break 'outer;
                        }
                    }
                }
                if !merged {
                    break;
                }
            }
            let px: Vec<RECT> = parts.iter().map(|r| RECT {
                left: (r.left * scale).floor() as i32,
                top: (r.top * scale).floor() as i32,
                right: ((r.right * scale).ceil() as i32 + 1).min(pw as i32),
                bottom: ((r.bottom * scale).ceil() as i32 + 1).min(ph as i32),
            }).filter(|r| r.right > r.left && r.bottom > r.top).collect();
            if self.layer.set_parts(&self.gfx, pw, ph, &px).is_err() {
                return;
            }
            if let Ok(mut s) = SHOWS.lock() {
                let (l, t) = (self.mon.left, self.mon.top);
                *s = px.iter().map(|r| [l + r.left, t + r.top, l + r.right, t + r.bottom]).collect();
            }
            self.glass.clear();
            self.hits.clear();
            let now = chrono::Local::now();
            let caret_on = (self.caret_at.elapsed().as_millis() / 530) % 2 == 0;
            let n = self.views.len();
            // edit controls first: they win over the widget under them
            if self.edit {
                for i in 0..n {
                    let v = &self.views[i];
                    self.hits.push((rect(v.x - 12.0, v.y - 12.0, 26.0, 26.0), Target::Remove(v.id.clone())));
                    self.hits.push((rect(v.x + v.w - 30.0, v.y + v.h - 22.0, 34.0, 26.0), Target::Resize(v.id.clone())));
                    self.hits.push((rect(v.x - 2.0, v.y + v.h - 22.0, 40.0, 26.0), Target::Bg(v.id.clone())));
                }
            }
            self.take_drops();
            for (part, r) in parts.iter().zip(px.iter()) {
                let Ok(dc) = self.layer.begin_part(*r, scale) else { continue };
                let mut base = Matrix3x2::identity();
                unsafe { dc.GetTransform(&mut base) };
                // each thing is drawn in the one part that holds it
                if full || apps_box.is_some_and(|b| overlaps(b, *part)) {
                    self.paint_apps(&dc);
                }
                for i in 0..n {
                    if full || view_boxes.get(i).is_some_and(|b| overlaps(*b, *part)) {
                        self.paint_view(&dc, base, i, now, caret_on);
                    }
                }
                if full || menu_box.is_some_and(|b| overlaps(b, *part)) {
                    self.paint_app_menu(&dc);
                }
                if self.edit {
                    self.paint_edit_bar(&dc);
                }
                if self.gallery.is_some() {
                    self.paint_gallery(&dc, base, now);
                }
                self.layer.end_part(&dc);
            }
            self.bend_edges();
            self.layer.commit(&self.gfx);
            self.update_region();
            self.dirty = false;
        }

        fn sway_step(&mut self) {
            let dt = self.swayed.elapsed().as_secs_f32().min(0.04);
            self.swayed = Instant::now();
            for (kind, id, (x, y)) in super::NUDGES.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default() {
                let id = if kind == "widget" {
                    let Some(v) = id.parse::<usize>().ok().and_then(|i| self.views.get(i)) else { continue };
                    v.id.clone()
                } else {
                    id
                };
                let s = self.sway.entry(id).or_insert([0.0; 4]);
                s[2] += 210.0 * x;
                s[3] += 210.0 * y;
            }
            let held = self.drag.is_some() || self.edit;
            self.sway.retain(|_, s| {
                for i in 0..2 {
                    for _ in 0..4 {
                        s[i + 2] += (-330.0 * s[i] - 9.5 * s[i + 2]) * dt / 4.0;
                        s[i] += s[i + 2] * dt / 4.0;
                    }
                    s[i] = s[i].clamp(1.0 - SWAY, SWAY - 1.0);
                }
                !held && (s[0].hypot(s[1]) > 0.1 || s[2].hypot(s[3]) > 3.0)
            });
        }

        fn away_by(&self, id: &str) -> (f32, f32) {
            self.sway.get(id).map_or((0.0, 0.0), |s| (s[0], s[1]))
        }

        fn paint_view(&mut self, dc: &ID2D1DeviceContext, base: Matrix3x2, i: usize, now: chrono::DateTime<chrono::Local>, caret_on: bool) {
            // `padded`: the widget is laid out for a card (keeps its inner margins);
            // `glass`: the card actually shows (off unless chosen for this widget).
            let (id, x, y, w, h, padded, glass) = {
                let v = &self.views[i];
                let padded = v.def.map(|d| d.glass).unwrap_or(true);
                (v.id.clone(), v.x, v.y, v.w, v.h, padded, has_bg(&v.opts))
            };
            let by = self.away_by(&id);
            let (x, y) = (x + by.0, y + by.1);
            let card = rect(x, y, w, h);
            let dragging = self.drag.as_ref().is_some_and(|d| d.id == id && d.moved);
            unsafe {
                if glass {
                    // a clear pane and a bright rim
                    self.glass.push((card, RADIUS));
                    if crate::native_hub::ui::bright() {
                        // (its writing is white: a bright wallpaper needs more under it)
                        if let Some(b) = self.gfx.solid(rgba(8, 28, 76, 0.46)) {
                            dc.FillRoundedRectangle(&rounded(card, RADIUS), &b);
                        }
                    }
                    if let Some(b) = self.gfx.gradient((x, y), (x + w * 0.4, y + h), &[(0.0, rgba(255, 255, 255, 0.2)), (0.55, rgba(255, 255, 255, 0.05)), (1.0, rgba(255, 255, 255, 0.1))]) {
                        dc.FillRoundedRectangle(&rounded(card, RADIUS), &b);
                    }
                    if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.22)) {
                        dc.DrawRoundedRectangle(&rounded(rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0), RADIUS - 0.5), &b, 1.0, None);
                    }
                } else if self.edit {
                    if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.08)) {
                        dc.FillRoundedRectangle(&rounded(card, RADIUS), &b);
                    }
                }
            }
            // the widget, in its own box
            let (ix, iy) = if padded { (x + PAD_X, y + PAD_Y) } else { (x, y) };
            let (iw, ih) = if padded { (w - 2.0 * PAD_X, h - 2.0 * PAD_Y) } else { (w, h) };
            let clipped = glass && self.gfx.push_rounded_clip(dc, rounded(card, RADIUS));
            // white on the light paper of some lyrics: it gets a shadow all round
            let shade = if !glass && crate::lyric_desk::bright() == Some(true) { self.gfx.record() } else { None };
            let onto = dc;
            let dc = shade.as_ref().map_or(dc, |s| &s.1);
            unsafe { dc.SetTransform(&if shade.is_some() { Matrix3x2::identity() } else { Matrix3x2::translation(ix, iy) * base }) };
            let hover = match &self.hover {
                Some(Target::Widget(t, h)) if *t == id => Some(*h),
                _ => None,
            };
            let pressed = match &self.pressed {
                Some(Target::Widget(t, h)) if *t == id => Some(*h),
                _ => None,
            };
            let focus = self.focus.as_ref().filter(|(t, _)| *t == id).map(|(_, h)| *h);
            let local_hits;
            {
                let v = &self.views[i];
                let def = v.def;
                let state = self.states.get(&id).cloned().unwrap_or(Value::Null);
                let widget = match def {
                    Some(d) => Some(self.widgets.entry(id.clone()).or_insert_with(|| (d.make)(state))),
                    None => None,
                };
                let mut cx = Cx {
                    app: &self.app,
                    gfx: &mut self.gfx,
                    dc,
                    w: iw,
                    h: ih,
                    data: &self.data,
                    now,
                    size: &v.size,
                    style: &v.style,
                    opts: &v.opts,
                    edit: self.edit,
                    preview: false,
                    hover,
                    pressed,
                    focus,
                    caret_on,
                    hits: Vec::new(),
                    images: &mut self.images,
                };
                match widget {
                    Some(wd) => wd.paint(&mut cx),
                    None => {
                        let t = if v.title.is_empty() { "Widget".to_string() } else { v.title.clone() };
                        cx.text(&t, rect(0.0, ih / 2.0 - 22.0, iw, 20.0), 13.0, 650, Al::Center, WHITE);
                        cx.text("Coming to native soon", rect(0.0, ih / 2.0, iw, 18.0), 11.5, 500, Al::Center, DIM);
                    }
                }
                local_hits = std::mem::take(&mut cx.hits);
            }
            let dc = onto;
            if let Some((list, side)) = shade {
                if Gfx::recorded(&list, &side) {
                    unsafe { dc.SetTransform(&(Matrix3x2::translation(ix, iy) * base)) };
                    self.gfx.draw_shaded(dc, &list, 7.0);
                }
            }
            unsafe { dc.SetTransform(&base) };
            if clipped {
                Gfx::pop_clip(dc);
            }
            for (r, hid) in local_hits {
                let sr = D2D_RECT_F { left: r.left + ix, top: r.top + iy, right: r.right + ix, bottom: r.bottom + iy };
                self.hits.push((sr, Target::Widget(id.clone(), hid)));
            }
            if self.edit {
                self.hits.push((card, Target::Body(id.clone())));
                self.paint_edit_marks(dc, i);
            } else {
                // the whole card belongs to the widget (clicks between its controls do nothing)
                self.hits.push((card, Target::Widget(id.clone(), u32::MAX)));
            }
            self.last_paint.insert(id, Instant::now());
        }

        fn paint_edit_marks(&mut self, dc: &ID2D1DeviceContext, i: usize) {
            let (id, x, y, w, h, size, bg) = {
                let v = &self.views[i];
                (v.id.clone(), v.x, v.y, v.w, v.h, v.size.clone(), has_bg(&v.opts))
            };
            // background: a chip at the bottom-left ("BG", lit when this widget has glass)
            {
                let chip = rect(x + 4.0, y + h - 20.0, 30.0, 16.0);
                let hot = self.hover == Some(Target::Bg(id.clone()));
                let fill = match (bg, hot) {
                    (true, _) => rgba(10, 132, 255, 1.0),
                    (false, true) => rgba(52, 52, 60, 0.95),
                    (false, false) => rgba(30, 30, 34, 0.9),
                };
                if let Some(b) = self.gfx.solid(fill) {
                    unsafe { dc.FillRoundedRectangle(&rounded(chip, 8.0), &b) };
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if bg { 1.0 } else { 0.8 })) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, "BG", chip, 10.0, 700, true, &brush);
                }
            }
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.55)) {
                    dc.DrawRoundedRectangle(&rounded(rect(x, y, w, h), RADIUS), &b, 1.5, None);
                }
                // remove: a round "−" at the top-left corner
                let hot = self.hover == Some(Target::Remove(id.clone()));
                if let Some(b) = self.gfx.solid(rgba(30, 30, 34, if hot { 1.0 } else { 0.92 })) {
                    dc.FillEllipse(&windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x + 1.0, Y: y + 1.0 }, radiusX: 11.0, radiusY: 11.0 }, &b);
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                    dc.FillRectangle(&rect(x - 4.5, y, 11.0, 2.2), &b);
                }
            }
            // size: a small chip at the bottom-right ("S M L XL", click for the next one)
            let label = match size.as_str() {
                "small" => "S",
                "large" => "L",
                "xlarge" => "XL",
                _ => "M",
            };
            let chip = rect(x + w - 30.0, y + h - 20.0, 26.0, 16.0);
            let hot = self.hover == Some(Target::Resize(id));
            let fill = if hot { rgba(10, 132, 255, 1.0) } else { rgba(30, 30, 34, 0.9) };
            if let Some(b) = self.gfx.solid(fill) {
                unsafe { dc.FillRoundedRectangle(&rounded(chip, 8.0), &b) };
            }
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                self.gfx.draw_text(dc, label, chip, 10.5, 700, true, &brush);
            }
        }

        fn pill(&mut self, dc: &ID2D1DeviceContext, area: D2D_RECT_F, label: &str, target: Target, accent: bool) {
            let hot = self.hover.as_ref() == Some(&target);
            let col = match (accent, hot) {
                (true, false) => rgba(10, 132, 255, 1.0),
                (true, true) => rgba(43, 149, 255, 1.0),
                (false, false) => rgba(30, 30, 36, 0.86),
                (false, true) => rgba(52, 52, 60, 0.92),
            };
            if let Some(b) = self.gfx.solid(col) {
                unsafe { dc.FillRoundedRectangle(&rounded(area, (area.bottom - area.top) / 2.0), &b) };
            }
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                self.gfx.draw_text(dc, label, area, 13.0, 600, true, &brush);
            }
            self.hits.insert(0, (area, target));
        }

        fn paint_edit_bar(&mut self, dc: &ID2D1DeviceContext) {
            let cx = self.dip_w() / 2.0;
            let y = 64.0;
            self.pill(dc, rect(cx - 150.0, y, 150.0, 34.0), "＋  Add widgets", Target::Add, false);
            self.pill(dc, rect(cx + 8.0, y, 96.0, 34.0), "Done", Target::Done, true);
            // widget sets: the one in use is lit
            let active = active_set(&self.app);
            let n = SETS.len() as f32;
            let (pw, gap) = (100.0, 8.0);
            let x0 = cx - (n * pw + (n - 1.0) * gap) / 2.0;
            for (i, name) in SETS.iter().enumerate() {
                self.pill(dc, rect(x0 + i as f32 * (pw + gap), y + 44.0, pw, 30.0), name, Target::Set(i), *name == active);
            }
        }

        /// Keeps the widgets as they are in the set in use, then puts out set `i`'s (a new
        /// set starts as a copy of what's on the desktop now).
        fn switch_set(&mut self, i: usize) {
            let Some(&target) = SETS.get(i) else { return };
            let active = active_set(&self.app);
            if target == active {
                return;
            }
            self.save_layout();
            let Some(db) = self.app.try_state::<crate::db::DbState>() else { return };
            let mut sets = crate::db::get_setting(&db.lock(), "widget_sets")
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&raw).ok())
                .unwrap_or_default();
            if let Ok(now) = serde_json::to_value(&self.layout) {
                sets.insert(active.clone(), now);
            }
            if let Some(next) = sets.get(target).and_then(|v| serde_json::from_value::<DesktopLayout>(v.clone()).ok()) {
                self.layout = next;
            }
            let _ = crate::db::set_setting(&db.lock(), "widget_sets", &serde_json::Value::Object(sets).to_string());
            let _ = crate::db::set_setting(&db.lock(), "widget_set", target);
            self.build_views();
            self.save_layout();
            self.dirty = true;
        }

        // —— desktop apps ——

        fn app_rows(&self) -> (i32, i32) {
            let sh = (self.mon.bottom - self.mon.top) as f32 / self.scale;
            (((self.dip_w() - 40.0) / APP_CELL_W).floor().max(1.0) as i32, ((sh - 48.0 - 88.0) / APP_CELL_H).floor().max(1.0) as i32)
        }

        fn app_cell_pos(&self, col: i32, row: i32) -> (f32, f32) {
            (20.0 + col as f32 * APP_CELL_W, 48.0 + row as f32 * APP_CELL_H)
        }

        fn cell_at(&self, x: f32, y: f32) -> (i32, i32) {
            let (cols, rows) = self.app_rows();
            let col = ((x - 20.0 - APP_CELL_W / 2.0) / APP_CELL_W).round().clamp(0.0, (cols - 1) as f32) as i32;
            let row = ((y - 48.0 - 37.0) / APP_CELL_H).round().clamp(0.0, (rows - 1) as f32) as i32;
            (col, row)
        }

        fn free_cell(&self, want: (i32, i32), skip: &str) -> (i32, i32) {
            let taken: std::collections::HashSet<(i32, i32)> = self.dapps.iter().filter(|a| a.id != skip).map(|a| (a.col, a.row)).collect();
            if !taken.contains(&want) {
                return want;
            }
            let (cols, rows) = self.app_rows();
            let mut best = want;
            let mut bd = i32::MAX;
            for r in 0..rows {
                for c in 0..cols {
                    if taken.contains(&(c, r)) {
                        continue;
                    }
                    let d = (c - want.0).pow(2) + (r - want.1).pow(2);
                    if d < bd {
                        bd = d;
                        best = (c, r);
                    }
                }
            }
            best
        }

        fn save_dapps(&self) {
            if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                if let Ok(json) = serde_json::to_string(&self.dapps) {
                    let _ = crate::db::set_setting(&db.lock(), "desktop_apps", &json);
                }
            }
        }

        fn take_drops(&mut self) {
            let drops: Vec<Value> = DROPS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
            if drops.is_empty() {
                return;
            }
            for d in drops {
                let s = |k: &str| d.get(k).and_then(|v| v.as_str()).map(str::to_string);
                let (Some(id), Some(launch)) = (s("id"), s("launch")) else { continue };
                let x = d.get("x").and_then(|v| v.as_f64()).unwrap_or(100.0) as f32;
                let y = d.get("y").and_then(|v| v.as_f64()).unwrap_or(100.0) as f32;
                let cell = self.free_cell(self.cell_at(x, y), &id);
                self.dapps.retain(|a| a.id != id);
                self.dapps.push(DApp { id: id.clone(), name: s("name").unwrap_or_default(), launch: Some(launch), icon: s("icon"), col: cell.0, row: cell.1 });
                if d.get("animate").and_then(|v| v.as_bool()) == Some(true) {
                    // (x, y) is the dragged tile's centre: start the cell around it
                    self.arriving.insert(id.clone(), (x - APP_CELL_W / 2.0, y - 6.0 - APP_TILE / 2.0, Instant::now()));
                }
                self.app_sel = Some(id);
            }
            self.save_dapps();
            self.region_key.clear();
        }

        fn paint_apps(&mut self, dc: &ID2D1DeviceContext) {
            let list = self.dapps.clone();
            use super::snow::{self, On};
            self.snow_drawn = snow::changed(On::Apps);
            snow::only_apps(&list.iter().map(|a| a.id.as_str()).collect::<Vec<_>>());
            for a in &list {
                if self.away.as_deref() == Some(a.id.as_str()) {
                    let (hx, hy) = self.app_cell_pos(a.col, a.row);
                    self.hits.push((rect(hx + 4.0, hy, APP_CELL_W - 8.0, APP_CELL_H - 4.0), Target::App(a.id.clone())));
                    continue;
                }
                let (mut cx, mut cy) = self.app_cell_pos(a.col, a.row);
                if let Some((id, x, y, true)) = &self.app_drag {
                    if *id == a.id {
                        cx = x - APP_CELL_W / 2.0;
                        cy = y - 37.0;
                    }
                }
                // just dropped: glide from the drop point (a soft overshoot at the end)
                if let Some((fx, fy, at)) = self.arriving.get(&a.id).copied() {
                    let t = (at.elapsed().as_secs_f32() / 0.32).min(1.0);
                    if t >= 1.0 {
                        self.arriving.remove(&a.id);
                    } else {
                        let c1 = 1.4;
                        let e = 1.0 + (c1 + 1.0) * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
                        cx = fx + (cx - fx) * e;
                        cy = fy + (cy - fy) * e;
                        self.dirty = true;
                    }
                }
                let by = self.away_by(&a.id);
                let (cx, cy) = (cx + by.0, cy + by.1);
                let lift = match &self.launching {
                    Some((id, t)) if *id == a.id && t.elapsed().as_millis() < 700 => {
                        self.dirty = true;
                        let p = t.elapsed().as_secs_f32() / 0.7;
                        -(p * std::f32::consts::PI * 2.0).sin().abs() * 10.0 * (1.0 - p)
                    }
                    _ => 0.0,
                };
                let tile = rect(cx + (APP_CELL_W - APP_TILE) / 2.0, cy + 6.0 + lift, APP_TILE, APP_TILE);
                let sel = self.app_sel.as_deref() == Some(a.id.as_str());
                let hot = self.hover == Some(Target::App(a.id.clone()));
                unsafe {
                    if sel || hot {
                        if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if sel { 0.16 } else { 0.08 })) {
                            dc.FillRoundedRectangle(&rounded(rect(cx + 4.0, cy, APP_CELL_W - 8.0, APP_CELL_H - 4.0), 12.0), &b);
                        }
                    }
                    self.glass.push((tile, 16.0));
                    if let Some(b) = self.gfx.gradient((0.0, tile.top), (0.0, tile.bottom), &[(0.0, rgba(255, 255, 255, 0.28)), (1.0, rgba(255, 255, 255, 0.08))]) {
                        dc.FillRoundedRectangle(&rounded(tile, 16.0), &b);
                    }
                    if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.3)) {
                        dc.DrawRoundedRectangle(&rounded(tile, 16.0), &b, 1.0, None);
                    }
                }
                let icon = a.icon.clone().unwrap_or_default();
                let bmp = if icon.is_empty() {
                    None
                } else if let Some(found) = self.images.get(&icon) {
                    found.clone()
                } else {
                    let decoded = icon.split(";base64,").nth(1).and_then(|b64| {
                        use base64::Engine;
                        base64::engine::general_purpose::STANDARD.decode(b64).ok()
                    });
                    let bmp = decoded.and_then(|b| self.gfx.decode(&b));
                    self.images.insert(icon.clone(), bmp.clone());
                    bmp
                };
                let inner = rect(tile.left + 11.0, tile.top + 11.0, APP_TILE - 22.0, APP_TILE - 22.0);
                match bmp {
                    Some(b) => Gfx::draw_bitmap(dc, &b, inner, 1.0, None),
                    None => {
                        if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                            let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                            let initial: String = a.name.chars().take(1).collect();
                            self.gfx.draw_text(dc, &initial, tile, 26.0, 700, true, &brush);
                        }
                    }
                }
                // the snow lying on it
                let (s, mx, my) = (self.scale, self.mon.left as f32, self.mon.top as f32);
                let ends = (tile.left + 1.0, tile.right - 1.0);
                snow::lies_on(On::Apps, &a.id, mx + ends.0 * s, mx + ends.1 * s, my + tile.top * s, s);
                snow::draw_on(&self.gfx, dc, On::Apps, &a.id, ends, (a.col * 7 + a.row * 3) as f32, 2.0, &|x| {
                    tile.top + super::snow::corner_drop(x, tile.left, tile.right, 16.0)
                });
                // the name, two lines at most, with a soft shadow
                let name_area = rect(cx + 2.0, cy + 6.0 + APP_TILE + 6.0, APP_CELL_W - 4.0, 30.0);
                // (dark, on the light paper of some lyrics)
                let on_light = crate::lyric_desk::bright() == Some(true);
                if let Some(b) = self.gfx.solid(if on_light { rgba(255, 255, 255, 0.45) } else { rgba(0, 0, 0, 0.45) }) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, &a.name, D2D_RECT_F { top: name_area.top + 1.0, bottom: name_area.bottom + 1.0, left: name_area.left + 0.5, right: name_area.right + 0.5 }, 11.5, 600, true, &brush);
                }
                if let Some(b) = self.gfx.solid(if on_light { rgba(24, 18, 34, 1.0) } else { rgba(255, 255, 255, 1.0) }) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, &a.name, name_area, 11.5, 600, true, &brush);
                }
                let (hx, hy) = self.app_cell_pos(a.col, a.row);
                self.hits.push((rect(hx + 4.0, hy, APP_CELL_W - 8.0, APP_CELL_H - 4.0), Target::App(a.id.clone())));
            }
        }

        fn paint_app_menu(&mut self, dc: &ID2D1DeviceContext) {
            let Some((id, x, y)) = self.app_menu.clone() else { return };
            let menu = rect(x, y, 150.0, 76.0);
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(30, 30, 36, 0.96)) {
                    dc.FillRoundedRectangle(&rounded(menu, 10.0), &b);
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.14)) {
                    dc.DrawRoundedRectangle(&rounded(menu, 10.0), &b, 1.0, None);
                }
            }
            for (k, label) in ["Open", "Remove from desktop"].iter().enumerate() {
                let row = rect(x + 4.0, y + 4.0 + k as f32 * 34.0, 142.0, 32.0);
                let t = Target::AppMenu(id.clone(), k as u8);
                if self.hover.as_ref() == Some(&t) {
                    if let Some(b) = self.gfx.solid(rgba(10, 132, 255, 0.9)) {
                        unsafe { dc.FillRoundedRectangle(&rounded(row, 7.0), &b) };
                    }
                }
                if let Some(b) = self.gfx.solid(if k == 1 { rgba(255, 105, 97, 1.0) } else { rgba(255, 255, 255, 1.0) }) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, label, rect(row.left + 10.0, row.top, row.right - row.left - 14.0, 32.0), 12.5, 500, false, &brush);
                }
                self.hits.insert(0, (row, t));
            }
        }

        fn open_app(&mut self, id: &str) {
            let Some(a) = self.dapps.iter().find(|a| a.id == id).cloned() else { return };
            self.launching = Some((a.id.clone(), Instant::now()));
            let app = self.app.clone();
            std::thread::spawn(move || {
                let _ = crate::taskbar_apps::activate_dock_app(app, None, a.launch);
            });
        }

        // —— the gallery ——

        fn entries(cat: &str) -> Vec<Entry> {
            widgets::all()
                .iter()
                .filter(|d| d.category == cat)
                .flat_map(|d| {
                    if d.styles.is_empty() {
                        vec![Entry { def: d, style: "default", label: d.label.to_string() }]
                    } else {
                        d.styles.iter().map(|(sid, sl)| Entry { def: d, style: sid, label: if d.styles.len() > 1 { format!("{} · {}", d.label, sl) } else { d.label.to_string() } }).collect()
                    }
                })
                .collect()
        }

        fn gallery_rect(&self) -> D2D_RECT_F {
            let (w, h) = (1040.0f32.min(self.dip_w() - 60.0), 520.0);
            let sh = (self.mon.bottom - self.mon.top) as f32 / self.scale;
            rect((self.dip_w() - w) / 2.0, sh - h - 100.0, w, h)
        }

        fn paint_gallery(&mut self, dc: &ID2D1DeviceContext, base: Matrix3x2, now: chrono::DateTime<chrono::Local>) {
            let sheet = self.gallery_rect();
            self.hits.insert(0, (sheet, Target::GalSheet));
            unsafe {
                self.glass.push((sheet, 26.0));
                if let Some(b) = self.gfx.solid(rgba(8, 20, 52, 0.72)) {
                    dc.FillRoundedRectangle(&rounded(sheet, 26.0), &b);
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.16)) {
                    dc.DrawRoundedRectangle(&rounded(sheet, 26.0), &b, 1.0, None);
                }
            }
            let Some(mut g) = self.gallery.take() else { return };
            // left: the categories
            let lx = sheet.left + 14.0;
            let mut ly = sheet.top + 18.0;
            for (i, (cat, label, icon)) in CATS.iter().enumerate() {
                let count = Self::entries(cat).len();
                if count == 0 {
                    continue;
                }
                let row = rect(lx, ly, 190.0, 34.0);
                let on = g.cat == i;
                let hot = self.hover == Some(Target::GalCat(i));
                if on || hot {
                    if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if on { 0.14 } else { 0.07 })) {
                        unsafe { dc.FillRoundedRectangle(&rounded(row, 8.0), &b) };
                    }
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text_color(dc, icon, rect(row.left + 4.0, row.top, 26.0, 34.0), 15.0, &brush);
                    self.gfx.draw_text(dc, label, rect(row.left + 34.0, row.top, 120.0, 34.0), 13.5, 500, false, &brush);
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.45)) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, &count.to_string(), rect(row.right - 34.0, row.top, 28.0, 34.0), 11.5, 500, true, &brush);
                }
                self.hits.insert(0, (row, Target::GalCat(i)));
                ly += 36.0;
            }
            // close
            let close = rect(sheet.right - 104.0, sheet.bottom - 44.0, 90.0, 30.0);
            self.pill(dc, close, "Done", Target::GalClose, true);
            // right: the widgets of the category, live, in their first size
            let area = rect(sheet.left + 220.0, sheet.top + 14.0, sheet.right - sheet.left - 234.0, sheet.bottom - sheet.top - 66.0);
            let entries = Self::entries(CATS[g.cat].0);
            let k = 0.62; // previews a little smaller than life
            let (cell_w, cell_h) = (220.0, 168.0);
            let cols = ((area.right - area.left) / cell_w).floor().max(1.0) as usize;
            let rows = entries.len().div_ceil(cols);
            let max_scroll = (rows as f32 * cell_h - (area.bottom - area.top)).max(0.0);
            g.scroll = g.scroll.clamp(0.0, max_scroll);
            unsafe { dc.PushAxisAlignedClip(&area, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED) };
            let caret_on = false;
            for (n, e) in entries.iter().enumerate() {
                let (col, row) = ((n % cols) as f32, (n / cols) as f32);
                let cell = rect(area.left + col * cell_w, area.top + row * cell_h - g.scroll, cell_w, cell_h);
                if cell.bottom < area.top || cell.top > area.bottom {
                    continue;
                }
                let size = e.def.sizes.first().copied().unwrap_or("medium");
                let (fw, fh) = match size {
                    "small" => (160.0, 132.0),
                    "large" => (330.0, 198.0),
                    "xlarge" => (440.0, 198.0),
                    _ => (330.0, 132.0),
                };
                let (pw, ph) = (fw * k, fh * k);
                let px = cell.left + (cell_w - pw) / 2.0;
                let py = cell.top + 8.0 + (cell_h - 40.0 - ph) / 2.0;
                let hot = self.hover == Some(Target::GalAdd(n));
                // the preview card
                let card = rect(px, py, pw, ph);
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if hot { 0.16 } else { 0.09 })) {
                    unsafe { dc.FillRoundedRectangle(&rounded(card, 14.0), &b) };
                }
                let key = format!("{}:{}", e.def.id, e.style);
                let widget = g.previews.entry(key).or_insert_with(|| (e.def.make)(Value::Null));
                let (ix, iy, iw, ih) = if e.def.glass { (px + PAD_X * k, py + PAD_Y * k, fw - 2.0 * PAD_X, fh - 2.0 * PAD_Y) } else { (px, py, fw, fh) };
                let clipped = self.gfx.push_rounded_clip(dc, rounded(card, 14.0));
                unsafe { dc.SetTransform(&(Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: 0.0, M32: 0.0 } * Matrix3x2::translation(ix, iy) * base)) };
                let opts = serde_json::json!({});
                let mut cx = Cx {
                    app: &self.app,
                    gfx: &mut self.gfx,
                    dc,
                    w: iw,
                    h: ih,
                    data: &self.data,
                    now,
                    size,
                    style: e.style,
                    opts: &opts,
                    edit: false,
                    preview: true,
                    hover: None,
                    pressed: None,
                    focus: None,
                    caret_on,
                    hits: Vec::new(),
                    images: &mut self.images,
                };
                widget.paint(&mut cx);
                unsafe { dc.SetTransform(&base) };
                if clipped {
                    Gfx::pop_clip(dc);
                }
                // a "+" when hovered, the name under it
                if hot {
                    if let Some(b) = self.gfx.solid(rgba(245, 245, 247, 1.0)) {
                        unsafe { dc.FillEllipse(&windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: px + 2.0, Y: py + 2.0 }, radiusX: 11.0, radiusY: 11.0 }, &b) };
                    }
                    if let Some(b) = self.gfx.solid(rgba(28, 28, 30, 1.0)) {
                        let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                        self.gfx.draw_text(dc, "+", rect(px - 9.0, py - 9.0, 22.0, 22.0), 16.0, 700, true, &brush);
                    }
                }
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.82)) {
                    let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                    self.gfx.draw_text(dc, &e.label, rect(cell.left + 6.0, cell.bottom - 30.0, cell_w - 12.0, 18.0), 11.5, 600, true, &brush);
                }
                let vis = D2D_RECT_F { top: cell.top.max(area.top), bottom: cell.bottom.min(area.bottom), ..cell };
                self.hits.insert(0, (vis, Target::GalAdd(n)));
            }
            unsafe { dc.PopAxisAlignedClip() };
            self.gallery = Some(g);
        }

        fn add_from_gallery(&mut self, n: usize) {
            let Some(g) = &self.gallery else { return };
            let entries = Self::entries(CATS[g.cat].0);
            let Some(e) = entries.get(n) else { return };
            let size = e.def.sizes.first().copied().unwrap_or("medium").to_string();
            // a free spot: scan the grid from the top-left
            let (w, h) = match size.as_str() {
                "small" => (160.0, 132.0),
                "large" => (330.0, 198.0),
                "xlarge" => (440.0, 198.0),
                _ => (330.0, 132.0),
            };
            let (mut x, mut y) = (20.0f32, 68.0f32);
            let free = |x: f32, y: f32, views: &Vec<View>| views.iter().all(|v| x + w + 10.0 <= v.x || v.x + v.w + 10.0 <= x || y + h + 10.0 <= v.y || v.y + v.h + 10.0 <= y);
            'find: for yy in (0..14).map(|i| 68.0 + i as f32 * 66.0) {
                for xx in (0..30).map(|i| 20.0 + i as f32 * 60.0) {
                    if xx + w > self.dip_w() - 20.0 {
                        break;
                    }
                    if free(xx, yy, &self.views) {
                        x = xx;
                        y = yy;
                        break 'find;
                    }
                }
            }
            let id = format!("n{}", chrono::Utc::now().timestamp_millis());
            let config = serde_json::json!({ "module": "lib", "title": e.def.label, "libId": e.def.id, "libStyle": e.style, "libOptions": {} });
            self.layout.tiles.push(DesktopTile {
                id,
                kind: "container".into(),
                col: 0,
                row: 0,
                col_span: 3,
                row_span: 2,
                size: Some(size),
                placement: Some("desktop".into()),
                x: Some(x as f64),
                y: Some(y as f64),
                config: Some(config),
                w_px: None,
                h_px: None,
                group_id: None,
            });
            self.build_views();
            self.save_layout();
        }

        // —— hit testing and input ——

        fn update_region(&mut self) {
            // only the widgets (and edit controls) catch clicks; in edit/gallery, everything
            let full = self.edit || self.gallery.is_some() || self.app_drag.as_ref().is_some_and(|d| d.3);
            let key = if full {
                "full".to_string()
            } else {
                format!(
                    "{:?}{}#{}#{:?}",
                    self.views.iter().filter(|v| self.sway.contains_key(&v.id)).map(|v| &v.id).collect::<Vec<_>>(),
                    self.views.iter().map(|v| format!("{:.0},{:.0},{:.0},{:.0}", v.x, v.y, v.w, v.h)).collect::<Vec<_>>().join("|"),
                    self.dapps.iter().map(|a| format!("{},{}", a.col, a.row)).collect::<Vec<_>>().join("|"),
                    self.app_menu.as_ref().map(|m| (m.1 as i32, m.2 as i32))
                )
            };
            if key == self.region_key {
                return;
            }
            self.region_key = key;
            let s = self.scale;
            unsafe {
                let rgn = if full {
                    CreateRectRgn(0, 0, self.mon.right - self.mon.left, self.mon.bottom - self.mon.top)
                } else {
                    let total = CreateRectRgn(0, 0, 0, 0);
                    for a in &self.dapps {
                        let (x, y) = (20.0 + a.col as f32 * APP_CELL_W, 48.0 + a.row as f32 * APP_CELL_H);
                        let part = CreateRectRgn((x * s) as i32, (y * s) as i32, ((x + APP_CELL_W) * s) as i32, ((y + APP_CELL_H) * s) as i32);
                        let _ = CombineRgn(Some(total), Some(total), Some(part), RGN_OR);
                        let _ = DeleteObject(HGDIOBJ(part.0));
                    }
                    if let Some((_, x, y)) = &self.app_menu {
                        let part = CreateRectRgn((x * s) as i32, (y * s) as i32, ((x + 150.0) * s) as i32, ((y + 76.0) * s) as i32);
                        let _ = CombineRgn(Some(total), Some(total), Some(part), RGN_OR);
                        let _ = DeleteObject(HGDIOBJ(part.0));
                    }
                    for v in &self.views {
                        // widgets without glass (the tall clock) may draw past their box
                        let extra = if v.def.map(|d| d.glass).unwrap_or(true) { 0.0 } else { v.h * 0.6 };
                        let more = if self.sway.contains_key(&v.id) { SWAY } else { 0.0 };
                        let part = CreateRoundRectRgn(
                            ((v.x - more) * s) as i32,
                            ((v.y - more) * s) as i32,
                            ((v.x + v.w + more) * s) as i32 + 1,
                            ((v.y + v.h + extra + more) * s) as i32 + 1,
                            (RADIUS * 2.0 * s) as i32,
                            (RADIUS * 2.0 * s) as i32,
                        );
                        let _ = CombineRgn(Some(total), Some(total), Some(part), RGN_OR);
                        let _ = DeleteObject(HGDIOBJ(part.0));
                    }
                    total
                };
                SetWindowRgn(self.hwnd, Some(rgn), true);
            }
        }

        fn hit_at(&self, x: f32, y: f32) -> Option<Target> {
            self.hits.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(_, t)| t.clone())
        }

        fn view_index(&self, id: &str) -> Option<usize> {
            self.views.iter().position(|v| v.id == id)
        }

        fn take_keyboard(&mut self) {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            }
            self.caret_at = Instant::now();
        }

        /// Hands an event to a widget and applies what it asked for.
        fn dispatch(&mut self, id: &str, ev: Ev) {
            let Some(i) = self.view_index(id) else { return };
            let Some(widget) = self.widgets.get_mut(id) else { return };
            let mut opts = self.views[i].opts.clone();
            let mut act = Act { app: &self.app, tile: id, opts: &mut opts, opts_changed: false, focus: None, save: None };
            widget.event(ev, &mut act);
            let (changed, focus, save) = (act.opts_changed, act.focus, act.save);
            if changed {
                self.views[i].opts = opts;
                self.save_layout();
            }
            if let Some(f) = focus {
                self.focus = f.map(|h| (id.to_string(), h));
                if self.focus.is_some() {
                    self.take_keyboard();
                }
            }
            if let Some(state) = save {
                self.states.insert(id.to_string(), state);
                self.save_states();
            }
            self.dirty = true;
        }

        fn click(&mut self, t: Target) {
            match t {
                Target::Widget(id, hid) => {
                    if hid == u32::MAX {
                        // empty part of a widget: drop any text focus
                        self.focus = None;
                        return;
                    }
                    let wants = self.widgets.get(&id).is_some_and(|w| w.wants_text(hid));
                    if wants {
                        self.focus = Some((id.clone(), hid));
                        self.take_keyboard();
                    } else if self.focus.as_ref().is_some_and(|(f, _)| *f != id) {
                        self.focus = None;
                    }
                    self.dispatch(&id, Ev::Click(hid));
                }
                Target::Remove(id) => {
                    self.layout.tiles.retain(|t| t.id != id);
                    self.widgets.remove(&id);
                    self.states.remove(&id);
                    self.build_views();
                    self.save_layout();
                    self.save_states();
                }
                Target::Bg(id) => {
                    if let Some(i) = self.view_index(&id) {
                        let on = !has_bg(&self.views[i].opts);
                        if !self.views[i].opts.is_object() {
                            self.views[i].opts = serde_json::json!({});
                        }
                        if let Some(map) = self.views[i].opts.as_object_mut() {
                            map.insert("bg".into(), Value::String(if on { "glass" } else { "none" }.into()));
                        }
                        self.save_layout();
                        self.dirty = true;
                    }
                }
                Target::Resize(id) => {
                    if let Some(i) = self.view_index(&id) {
                        let sizes: Vec<&str> = self.views[i].def.map(|d| d.sizes.to_vec()).unwrap_or_else(|| vec!["small", "medium", "large"]);
                        let cur = sizes.iter().position(|s| *s == self.views[i].size).unwrap_or(0);
                        let next = sizes[(cur + 1) % sizes.len()].to_string();
                        if let Some(t) = self.layout.tiles.iter_mut().find(|t| t.id == id) {
                            t.size = Some(next);
                            t.w_px = None;
                            t.h_px = None;
                        }
                        // keep its place
                        let (x, y) = (self.views[i].x, self.views[i].y);
                        if let Some(t) = self.layout.tiles.iter_mut().find(|t| t.id == id) {
                            t.x = Some(x as f64);
                            t.y = Some(y as f64);
                        }
                        self.build_views();
                        self.save_layout();
                    }
                }
                Target::Done => self.set_edit(false),
                Target::Set(i) => self.switch_set(i),
                Target::Add => {
                    self.gallery = Some(Gallery { cat: 0, scroll: 0.0, previews: HashMap::new() });
                }
                Target::GalCat(i) => {
                    if let Some(g) = self.gallery.as_mut() {
                        g.cat = i;
                        g.scroll = 0.0;
                    }
                }
                Target::GalAdd(n) => self.add_from_gallery(n),
                Target::GalClose => self.gallery = None,
                Target::App(id) => {
                    self.app_menu = None;
                    // a second click soon after the first opens it
                    let double = self.last_click.as_ref().is_some_and(|(l, t)| *l == id && t.elapsed().as_millis() < 450);
                    if double {
                        self.last_click = None;
                        self.open_app(&id);
                    } else {
                        self.last_click = Some((id.clone(), Instant::now()));
                    }
                    self.app_sel = Some(id);
                }
                Target::AppMenu(id, k) => {
                    self.app_menu = None;
                    if k == 0 {
                        self.open_app(&id);
                    } else {
                        self.dapps.retain(|a| a.id != id);
                        self.save_dapps();
                    }
                    self.region_key.clear();
                }
                Target::Body(_) | Target::GalSheet => {}
            }
            self.dirty = true;
        }

        fn set_edit(&mut self, on: bool) {
            self.edit = on;
            if !on {
                self.gallery = None;
                self.drag = None;
            }
            self.focus = None;
            // the old flag the Hub reads
            if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                let _ = crate::db::set_setting(&db.lock(), "desktop_edit", if on { "1" } else { "0" });
            }
            self.dirty = true;
        }

        fn mouse_move(&mut self, x: f32, y: f32, button_down: bool) {
            if let Some((_, ax, ay, moved)) = self.app_drag.as_mut() {
                if button_down {
                    if !*moved && ((x - *ax).abs() > 5.0 || (y - *ay).abs() > 5.0) {
                        *moved = true;
                        self.app_menu = None;
                    }
                    if *moved {
                        *ax = x;
                        *ay = y;
                        self.dirty = true;
                        return;
                    }
                }
            }
            if let Some(d) = self.drag.as_mut() {
                let id = d.id.clone();
                let (dx, dy) = (d.dx, d.dy);
                d.moved = true;
                if let Some(i) = self.view_index(&id) {
                    let maxx = self.dip_w() - self.views[i].w - 8.0;
                    self.views[i].x = (x - dx).clamp(8.0, maxx.max(8.0));
                    self.views[i].y = (y - dy).max(52.0);
                }
                self.dirty = true;
                return;
            }
            // sliders: moving while pressed on a control
            if button_down {
                if let Some(Target::Widget(id, hid)) = self.pressed.clone() {
                    if hid != u32::MAX {
                        if let Some(i) = self.view_index(&id) {
                            let padded = self.views[i].def.map(|d| d.glass).unwrap_or(true);
                            let (ox, oy) = if padded { (self.views[i].x + PAD_X, self.views[i].y + PAD_Y) } else { (self.views[i].x, self.views[i].y) };
                            self.dispatch(&id, Ev::Drag(hid, x - ox, y - oy));
                        }
                    }
                }
            }
            let h = self.hit_at(x, y);
            if h != self.hover {
                self.hover = h;
                self.dirty = true;
            }
        }
    }

    fn redraw_if_due() {
        with(|d| {
            if RELOAD_ASK.swap(false, Ordering::SeqCst) {
                d.layout = load_layout(&d.app);
                d.build_views();
            }
            // the lyrics came, went, or turned light or dark
            let words = crate::lyric_desk::bright();
            if d.words != words {
                d.words = words;
                d.bent.clear();
                d.dirty = true;
            }
            if super::NUDGES.lock().is_ok_and(|n| !n.is_empty()) {
                d.dirty = true;
            }
            let away = super::lent();
            if d.away != away {
                // (back in its place, with a little hop)
                if let (Some(id), None) = (d.away.take(), &away) {
                    d.launching = Some((id, Instant::now()));
                }
                d.away = away;
                d.dirty = true;
            }
            let due = d.dirty
                || d.gallery.is_some()
                || d.focus.is_some()
                || d.views.iter().any(|v| {
                    let ms = d.widgets.get(&v.id).map(|w| w.interval_ms()).unwrap_or(1000) as u128;
                    d.last_paint.get(&v.id).map_or(true, |t| t.elapsed().as_millis() + 30 >= ms)
                });
            if due {
                d.render();
            }
        });
    }

    fn point(lparam: LPARAM, scale: f32) -> (f32, f32) {
        let x = (lparam.0 & 0xffff) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
        (x / scale, y / scale)
    }

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let handled = match msg {
            WM_TIMER => {
                if wparam.0 == TIMER_Z {
                    place_low(hwnd);
                    with(|d| {
                        super::snow::tick(&d.app, &d.gfx, hwnd, d.scale);
                        // the piles on the app icons grow a little at a time
                        let now = super::snow::changed(super::snow::On::Apps);
                        if !d.dapps.is_empty() && now != d.snow_drawn {
                            d.dirty = true;
                        }
                    });
                } else if wparam.0 == TIMER_ANIM {
                    with(|d| {
                        d.dirty = true;
                        d.render();
                    });
                } else {
                    redraw_if_due();
                }
                Some(0)
            }
            WM_APP_WAKE => {
                with(|d| d.dirty = true);
                redraw_if_due();
                Some(0)
            }
            WM_APP_EDIT => {
                with(|d| {
                    if GALLERY_ASK.swap(false, Ordering::SeqCst) {
                        d.set_edit(true);
                        d.gallery = Some(Gallery { cat: 0, scroll: 0.0, previews: HashMap::new() });
                    } else {
                        d.set_edit(EDIT_ASK.load(Ordering::SeqCst));
                    }
                    d.render();
                });
                Some(0)
            }
            WM_MOUSEMOVE => {
                with(|d| {
                    if !d.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                        d.tracking = true;
                    }
                    let (x, y) = point(lparam, d.scale);
                    d.mouse_move(x, y, wparam.0 & 1 != 0);
                    if d.dirty {
                        d.render();
                    }
                });
                Some(0)
            }
            WM_MOUSELEAVE => {
                with(|d| {
                    d.tracking = false;
                    if d.hover.is_some() {
                        d.hover = None;
                        d.render();
                    }
                });
                Some(0)
            }
            WM_LBUTTONDOWN => {
                let _ = SetCapture(hwnd);
                with(|d| {
                    let (x, y) = point(lparam, d.scale);
                    let t = d.hit_at(x, y);
                    match &t {
                        Some(Target::App(id)) => {
                            d.app_drag = Some((id.clone(), x, y, false));
                        }
                        Some(Target::Body(id)) => {
                            if let Some(i) = d.view_index(id) {
                                d.drag = Some(Drag { id: id.clone(), dx: x - d.views[i].x, dy: y - d.views[i].y, moved: false });
                            }
                        }
                        None => {
                            d.app_sel = None;
                            d.app_menu = None;
                            // empty desktop: leave the gallery, then edit mode
                            if d.gallery.is_some() {
                                d.gallery = None;
                            } else if d.edit {
                                d.set_edit(false);
                            }
                            d.focus = None;
                        }
                        _ => {}
                    }
                    d.pressed = t;
                    d.render();
                });
                Some(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                with(|d| {
                    let (x, y) = point(lparam, d.scale);
                    if let Some((id, _, _, moved)) = d.app_drag.take() {
                        if moved {
                            let cell = d.free_cell(d.cell_at(x, y), &id);
                            if let Some(a) = d.dapps.iter_mut().find(|a| a.id == id) {
                                a.col = cell.0;
                                a.row = cell.1;
                            }
                            d.save_dapps();
                            d.region_key.clear();
                            d.pressed = None;
                            d.render();
                            return;
                        }
                    }
                    if let Some(drag) = d.drag.take() {
                        if drag.moved {
                            if let Some(i) = d.view_index(&drag.id) {
                                d.views[i].x = (d.views[i].x / SNAP).round() * SNAP;
                                d.views[i].y = (d.views[i].y / SNAP).round() * SNAP;
                            }
                            d.save_layout();
                        }
                        d.pressed = None;
                        d.render();
                        return;
                    }
                    let t = d.hit_at(x, y);
                    let pressed = d.pressed.take();
                    if t.is_some() && t == pressed {
                        if let Some(t) = t {
                            d.click(t);
                        }
                    }
                    d.render();
                });
                Some(0)
            }
            WM_RBUTTONUP => {
                // right-click an app: its menu; a widget: edit widgets (like macOS)
                with(|d| {
                    let (x, y) = point(lparam, d.scale);
                    if let Some(Target::App(id)) = d.hit_at(x, y) {
                        d.app_sel = Some(id.clone());
                        d.app_menu = Some((id, x, y));
                        d.render();
                        return;
                    }
                    if !d.edit {
                        d.set_edit(true);
                        d.render();
                    }
                });
                Some(0)
            }
            WM_MOUSEWHEEL => {
                with(|d| {
                    let mut pt = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
                    let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
                    let (x, y) = (pt.x as f32 / d.scale, pt.y as f32 / d.scale);
                    let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32 / 120.0;
                    if d.gallery.is_some() && {
                        let r = d.gallery_rect();
                        x >= r.left && x < r.right && y >= r.top && y < r.bottom
                    } {
                        if let Some(g) = d.gallery.as_mut() {
                            g.scroll -= delta * 60.0;
                        }
                    } else if let Some(Target::Widget(id, hid)) = d.hit_at(x, y) {
                        d.dispatch(&id, Ev::Wheel(hid, delta));
                    }
                    d.render();
                });
                Some(0)
            }
            WM_CHAR => {
                with(|d| {
                    if let Some((id, hid)) = d.focus.clone() {
                        if let Some(ch) = char::from_u32(wparam.0 as u32).filter(|c| !c.is_control()) {
                            d.caret_at = Instant::now();
                            d.dispatch(&id, Ev::Char(hid, ch));
                            d.render();
                        }
                    }
                });
                Some(0)
            }
            WM_KEYDOWN => {
                with(|d| {
                    let vk = wparam.0 as u16;
                    if let Some((id, hid)) = d.focus.clone() {
                        let ctrl = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) } < 0;
                        if ctrl && vk == u16::from(b'V') {
                            // paste: typed in as characters (one line, a few hundred at most)
                            if let Some(text) = crate::shelf::clipboard_text() {
                                for ch in text.chars().filter(|c| !c.is_control() || *c == ' ').take(400) {
                                    d.dispatch(&id, Ev::Char(hid, ch));
                                }
                            }
                        } else if vk == 27 {
                            d.focus = None;
                        } else {
                            d.caret_at = Instant::now();
                            d.dispatch(&id, Ev::Key(hid, vk));
                        }
                    } else if vk == 27 {
                        if d.gallery.is_some() {
                            d.gallery = None;
                        } else if d.edit {
                            d.set_edit(false);
                        }
                    }
                    d.render();
                });
                Some(0)
            }
            WM_KILLFOCUS => {
                with(|d| {
                    if d.focus.take().is_some() {
                        d.render();
                    }
                });
                Some(0)
            }
            WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as isize),
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                with(|d| {
                    d.mon = primary_monitor();
                    let dpi = GetDpiForWindow(hwnd);
                    d.scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
                    let _ = SetWindowPos(hwnd, None, d.mon.left, d.mon.top, d.mon.right - d.mon.left, d.mon.bottom - d.mon.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    d.region_key.clear();
                    d.build_views();
                    d.render();
                });
                Some(0)
            }
            _ => None,
        };
        match handled {
            Some(v) => LRESULT(v),
            None => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    // silence unused-import noise in configurations that don't use everything
    #[allow(dead_code)]
    fn _unused(_: Option<Cx>, _: Option<Box<dyn Widget>>) {
        let _ = (c, alpha);
    }
}
