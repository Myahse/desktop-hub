//! Native popovers for the bar: the Start menu, the music player and the clock.
//! Each is its own window above the bar, drawn like it (Direct2D on a composition
//! surface), opening with a short rise and closing with a quicker drop.

mod panels;
mod settings;
mod start;

use super::super::gfx::{rect, rgba, rounded, Gfx, Layer};
pub use panels::{SearchRow, Tile, QUICK_TILES};
pub use start::{StartGroup, StartTile};
pub use settings::{SettingsView, CORNERS as SETTINGS_CORNERS, ISLANDS as SETTINGS_ISLANDS, CHIPS as SETTINGS_CHIPS, STARTS as SETTINGS_STARTS, THEMES as SETTINGS_THEMES, SIZES as SETTINGS_SIZES, TOGGLES as SETTINGS_TOGGLES};

/// Upcoming events as (day, title), soonest first.
pub fn events_upcoming(events: &[crate::models::EventItem], from: chrono::NaiveDate, limit: usize) -> Vec<(chrono::NaiveDate, String)> {
    panels::upcoming(events, from, limit).into_iter().map(|(d, e)| (d, e.title.clone())).collect()
}

pub fn relative_day_label(day: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    panels::relative_day(day, today)
}
use super::super::style::{Rgba, Theme};
use crate::system_control::MediaSessionInfo;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, D2D1_ELLIPSE};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Start,
    Music,
    Clock,
    Shelf,
    /// Live thumbnails of an app's windows, shown while hovering its icon.
    Preview,
    Search,
    Calendar,
    System,
    Volume,
    Keyboard,
    Tray,
    /// Quick settings: connections, sound, brightness and battery.
    Quick,
    /// Taskbar settings (right-click the bar).
    Settings,
    /// The notification centre: everything waiting, grouped by app.
    Notifications,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Send the sound to output n (or connect it, if it's Bluetooth and not connected).
    Output(usize),
    /// Disconnect Bluetooth output n.
    Disconnect(usize),
    /// Done by the web shell (it owns the Hub, the panel, widget editing, settings…).
    Web(&'static str),
    Power(&'static str),
    Media(&'static str),
    Timer(u32),
    CancelTimer,
    ShelfOpen(usize),
    ShelfCopy(usize),
    ShelfReveal(usize),
    ShelfRemove(usize),
    ShelfPaste,
    ShelfCopyAll,
    ShelfClear,
    Window(usize),
    CloseWindow(usize),
    SearchRun(usize),
    /// Focus the popover's text field.
    Input,
    CalPrev,
    CalNext,
    CalToday,
    /// A day, as days since 0001-01-01.
    CalDay(i32),
    VolumeMute,
    VolumeSlider,
    Layout(i64),
    TrayIcon(usize),
    /// A Quick settings tile (index into QUICK_TILES).
    QuickToggle(usize),
    BrightnessSlider,
    QuickSettings,
    /// Quick settings: a Wi-Fi network in range (index among the ones listed).
    WifiNet(usize),
    /// Quick settings: Windows' Bluetooth page (pair a device, the others).
    BtSettings,
    /// Ask programs to give back memory they are not using.
    FreeRam,
    /// Start menu: open a folder, go back to Pinned, open an app (index into the bar's list).
    StartFolder(usize),
    StartBack,
    StartApp(usize),
    /// Taskbar settings.
    SetTheme(usize),
    SetStart(usize),
    SetIsland(usize),
    /// Change what a screen corner does (0 top-left … 3 bottom-right).
    CycleCorner(u8),
    SetSize(u8),
    SetAlways(bool),
    ToggleChip(u8),
    ToggleOpt(u8),
    LiveMove(usize, bool),
    LiveRemove(usize),
    LiveAdd(usize),
    LiveAdding,
    /// Puts an app taken out of the bar back (index into the removed list).
    RestoreApp(usize),
    /// Notification centre: open notification (app, which), clear an app's, clear all,
    /// ask Windows for access.
    NotifOpen(usize, usize),
    NotifClear(usize),
    NotifClearAll,
    NotifAccess,
}

/// The app whose windows a preview shows.
pub struct PreviewData {
    pub app: String,
    pub icon: Option<ID2D1Bitmap1>,
    pub titles: Vec<String>,
}

/// One file on the shelf, as the popover lists it.
pub struct ShelfRow {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub icon: Option<ID2D1Bitmap1>,
}

/// What a popover shows, gathered by the bar for each frame.
pub struct Ctx<'a> {
    pub media: Option<&'a MediaSessionInfo>,
    /// (position, duration) in ms.
    pub progress: Option<(f32, f32)>,
    pub cover: Option<ID2D1Bitmap1>,
    pub level: f32,
    pub timer: Option<(Instant, u32)>,
    pub time_long: String,
    pub date_long: String,
    pub local: (u32, u32, f32),
    pub theme: Theme,
    pub shelf: Vec<ShelfRow>,
    /// A short confirmation ("Copied") or error for the shelf header.
    pub note: Option<String>,
    pub preview: Option<PreviewData>,
    pub stats: Option<crate::sysmon::SystemStats>,
    pub cpu_history: Vec<f32>,
    pub volume: Option<(f32, bool)>,
    pub layouts: Option<crate::keyboard::KeyboardLayouts>,
    pub events: Vec<crate::models::EventItem>,
    pub tray: Vec<Tile>,
    pub search: Vec<SearchRow>,
    pub selected: usize,
    pub net: Option<crate::network::NetQuick>,
    /// (percent, seconds left, charging).
    pub battery: (Option<f32>, Option<u64>, Option<bool>),
    pub conn: Option<&'a crate::network::ConnectivitySnapshot>,
    pub brightness: Option<u8>,
    /// Where the sound can go (speakers, headphones, Bluetooth earbuds…).
    pub outputs: &'a [crate::audio_out::Output],
    /// Connected Bluetooth devices that aren't for sound (mouse, keyboard, phone…).
    pub bt_others: &'a [crate::bluetooth::BtDevice],
    /// Tiles whose change is still being applied.
    pub quick_busy: u32,
    /// "Free up RAM": running, and what the last run did.
    pub ram_busy: bool,
    pub ram_note: Option<String>,
    /// The Start menu's app folders.
    pub start: &'a [StartGroup],
    /// The wallpaper, small and blurred, for frosted glass cards (covers the monitor).
    pub wall: Option<&'a ID2D1Bitmap1>,
    /// Clear glass: how much a window lies behind it (0..1).
    pub thick: f32,
    /// What the taskbar settings card shows.
    pub settings: Option<SettingsView>,
}

fn fade(c: Rgba, a: f32) -> Rgba {
    (c.0, c.1, c.2, a)
}

/// Space around the card for its shadow.
pub(crate) const MARGIN: f32 = 22.0;
/// Height of a Quick settings tile.
pub const QUICK_TILE_H: f32 = 64.0;
const PAD: f32 = 14.0;
const OPEN_S: f32 = 0.34;
const CLOSE_S: f32 = 0.14;

pub struct Popover {
    pub kind: Kind,
    /// Spotlight: the search card big in the middle of the screen, growing downward.
    pub spot: bool,
    /// The box talks to Momo instead of searching (opened from the island).
    pub momo: bool,
    pub hwnd: HWND,
    pub layer: Layer,
    pub screen: RECT,
    w: f32,
    h: f32,
    scale: f32,
    opened: Instant,
    pub closing: Option<Instant>,
    controls: Vec<(D2D_RECT_F, Action)>,
    pub hover: Option<usize>,
    pub pressed: Option<usize>,
    pub armed: Option<Action>,
    pub tracking: bool,
    th: Theme,
    rows: usize,
    /// DWM thumbnails (id, window), for a preview.
    thumbs: Vec<(isize, i64)>,
    /// The hovered and pressed controls' actions, taken before a frame rebuilds the list.
    hot: Option<Action>,
    hot_pressed: Option<Action>,
    /// The text field (search, the calendar's quick add) and whether it has the keyboard.
    pub input: String,
    pub input_focus: bool,
    caret_since: Instant,
    /// The calendar's shown month (year, month) and selected day.
    pub cal_month: (i32, u32),
    pub cal_day: chrono::NaiveDate,
    /// Dragging the volume slider.
    pub dragging: bool,
    /// Start menu: the open folder, when it opened, how far it is scrolled.
    pub folder: Option<usize>,
    /// The monitor the card is on (screen pixels), to line the wallpaper up.
    mon: RECT,
    /// Height of scrolling content (taskbar settings).
    content_h: f32,
    folder_at: Instant,
    scroll: f32,
}

const SHELF_ROW: f32 = 38.0;
pub const SEARCH_MAX: usize = 9;
const THUMB_W: f32 = 220.0;
const THUMB_H: f32 = 124.0;
const THUMB_GAP: f32 = 8.0;
pub const PREVIEW_MAX: usize = 5;
/// One output / Bluetooth device row.
pub const OUT_ROW: f32 = 38.0;
const SHELF_MAX_ROWS: usize = 8;

/// The notification centre: its height, an app's header, one notification, and how many
/// of an app's are shown.
const NOTIF_H: f32 = 560.0;
const NOTIF_HEAD: f32 = 28.0;
const NOTIF_ROW: f32 = 60.0;
const NOTIF_PER_APP: usize = 3;

fn size_of(kind: Kind, rows: usize) -> (f32, f32) {
    match kind {
        Kind::Start => (start::START_W, start::START_H),
        Kind::Settings => (settings::SETTINGS_W, settings::SETTINGS_H),
        Kind::Music => (280.0, 458.0),
        Kind::Clock => (316.0, 236.0),
        Kind::Search => (420.0, PAD + 40.0 + 8.0 + rows.clamp(1, SEARCH_MAX) as f32 * 36.0 + PAD),
        Kind::Calendar => (580.0, 372.0),
        Kind::Notifications => (380.0, NOTIF_H),
        Kind::System => (340.0, PAD + 74.0 + rows as f32 * 50.0 + 50.0 + PAD),
        // `rows`: how many outputs are listed under the slider
        Kind::Volume => (320.0, PAD + 18.0 + 8.0 + 36.0 + 10.0 + if rows > 0 { 24.0 + rows as f32 * OUT_ROW } else { 16.0 } + PAD),
        Kind::Keyboard => (280.0, PAD + 24.0 + rows.max(1) as f32 * 38.0 + PAD),
        Kind::Tray => (172.0, 16.0 + rows.div_ceil(5).max(1) as f32 * 28.0),
        // `rows` carries what the card shows: bit 0 brightness, bit 1 battery.
        Kind::Quick => (
            360.0,
            PAD + 2.0 * QUICK_TILE_H + 8.0 + 16.0 + 36.0
                + if rows & 1 != 0 { 44.0 } else { 0.0 }
                + if rows & 2 != 0 { 34.0 } else { 0.0 }
                // bits 4…7: Wi-Fi networks listed
                + if (rows >> 4) & 0xF > 0 { 26.0 + ((rows >> 4) & 0xF) as f32 * OUT_ROW + 6.0 } else { 0.0 }
                // bits 8…: Bluetooth rows; bit 2: Bluetooth is on (its settings row)
                + if rows >> 8 > 0 || rows & 4 != 0 { 26.0 + (rows >> 8) as f32 * OUT_ROW + 30.0 + 6.0 } else { 0.0 }
                + 30.0 + PAD,
        ),
        Kind::Preview => {
            let n = rows.clamp(1, PREVIEW_MAX) as f32;
            (2.0 * 10.0 + n * THUMB_W + (n - 1.0) * THUMB_GAP, 10.0 + 22.0 + THUMB_H + 6.0 + 20.0 + 10.0)
        }
        Kind::Shelf => {
            let shown = rows.clamp(1, SHELF_MAX_ROWS) as f32;
            let more = if rows > SHELF_MAX_ROWS { 20.0 } else { 0.0 };
            (360.0, PAD + 30.0 + 6.0 + shown * SHELF_ROW + more + 10.0 + 18.0 + PAD)
        }
    }
}

fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64 / 1024.0;
    let mut unit = "KB";
    for next in ["MB", "GB"] {
        if v < 1024.0 {
            break;
        }
        v /= 1024.0;
        unit = next;
    }
    if v >= 10.0 {
        format!("{v:.0} {unit}")
    } else {
        format!("{v:.1} {unit}")
    }
}

fn ease(t: f32, curve: (f32, f32, f32, f32)) -> f32 {
    super::bezier(curve.0, curve.1, curve.2, curve.3, t)
}

fn fmt_ms(ms: f32) -> String {
    let total = (ms.max(0.0) / 1000.0) as u64;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl Popover {
    /// Opens `kind` above `anchor` (screen pixels), the bar's top at `bar_top`.
    pub fn open(gfx: &Gfx, hwnd: HWND, kind: Kind, anchor: RECT, bar_top: i32, mon: RECT, scale: f32, rows: usize) -> Option<Self> {
        let layer = Layer::over_glass(gfx, hwnd).ok()?;
        let (w, h) = size_of(kind, rows);
        let pw = ((w + 2.0 * MARGIN) * scale).ceil() as i32;
        let ph = ((h + 2.0 * MARGIN) * scale).ceil() as i32;
        let m = (MARGIN * scale).round() as i32;
        let cx = (anchor.left + anchor.right) / 2;
        let card_w = (w * scale).round() as i32;
        let min_left = mon.left + (8.0 * scale) as i32;
        let max_left = mon.right - (8.0 * scale) as i32 - card_w;
        let card_left = (cx - card_w / 2).clamp(min_left, max_left.max(min_left));
        let card_bottom = bar_top - (10.0 * scale) as i32;
        let left = card_left - m;
        let top = card_bottom - (h * scale).round() as i32 - m;
        let screen = RECT { left, top, right: left + pw, bottom: top + ph };
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), left, top, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Some(Self {
            kind,
            spot: false,
            momo: false,
            hwnd,
            layer,
            screen,
            w,
            h,
            scale,
            opened: Instant::now(),
            closing: None,
            controls: Vec::new(),
            hover: None,
            pressed: None,
            armed: None,
            tracking: false,
            th: super::super::style::theme("obsidian"),
            rows,
            thumbs: Vec::new(),
            hot: None,
            hot_pressed: None,
            input: String::new(),
            input_focus: false,
            caret_since: Instant::now(),
            cal_month: {
                use chrono::Datelike;
                let today = chrono::Local::now().date_naive();
                (today.year(), today.month())
            },
            cal_day: chrono::Local::now().date_naive(),
            dragging: false,
            folder: None,
            mon,
            content_h: 0.0,
            folder_at: Instant::now(),
            scroll: 0.0,
        })
    }

    /// The content grew or shrank while open: resize, keeping the bottom edge in place.
    pub fn set_rows(&mut self, rows: usize) {
        if !matches!(self.kind, Kind::Shelf | Kind::Search | Kind::System | Kind::Keyboard | Kind::Tray | Kind::Quick | Kind::Volume) || rows == self.rows {
            return;
        }
        self.rows = rows;
        let (_, h) = size_of(self.kind, rows);
        let dh = ((h - self.h) * self.scale).round() as i32;
        self.h = h;
        if self.spot {
            self.screen.bottom += dh;
        } else {
            self.screen.top -= dh;
        }
        let (l, t) = (self.screen.left, self.screen.top);
        let (w, ht) = (self.screen.right - l, self.screen.bottom - t);
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), l, t, w, ht, SWP_NOACTIVATE);
        }
    }

    /// Turns the search card into Spotlight: wider, in the upper middle of the screen.
    pub fn make_spot(&mut self) {
        self.spot = true;
        self.w = 600.0;
        let s = self.scale;
        let m = (MARGIN * s).round() as i32;
        let pw = ((self.w + 2.0 * MARGIN) * s).ceil() as i32;
        let ph = ((self.h + 2.0 * MARGIN) * s).ceil() as i32;
        let left = (self.mon.left + self.mon.right) / 2 - (self.w * s / 2.0) as i32 - m;
        let top = self.mon.top + (self.mon.bottom - self.mon.top) / 5 - m;
        self.screen = RECT { left, top, right: left + pw, bottom: top + ph };
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), left, top, pw, ph, SWP_NOACTIVATE);
        }
    }

    pub fn close(&mut self) {
        if self.closing.is_none() {
            self.closing = Some(Instant::now());
        }
    }

    /// True once the closing animation has run.
    pub fn finished(&self) -> bool {
        self.closing.is_some_and(|t| t.elapsed().as_secs_f32() >= CLOSE_S)
    }

    pub fn destroy(&self) {
        unsafe {
            for (id, _) in &self.thumbs {
                let _ = DwmUnregisterThumbnail(*id);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }

    /// Asks DWM for live thumbnails of `windows`, drawn into this popover.
    pub fn attach_windows(&mut self, windows: &[i64]) {
        for &w in windows.iter().take(PREVIEW_MAX) {
            let id = unsafe { DwmRegisterThumbnail(self.hwnd, HWND(w as *mut _)) }.unwrap_or(0);
            self.thumbs.push((id, w));
        }
    }

    /// The window a preview tile shows.
    pub fn window_at(&self, index: usize) -> Option<i64> {
        self.thumbs.get(index).map(|(_, w)| *w)
    }

    /// Places each live thumbnail inside its tile (window pixels), fading with the card.
    fn place_thumbs(&self, p: f32, dy: f32) {
        let s = self.scale;
        for (i, (id, _)) in self.thumbs.iter().enumerate() {
            if *id == 0 {
                continue;
            }
            let area = Self::thumb_area(i);
            let (mut w, mut h) = (area.right - area.left, area.bottom - area.top);
            if let Ok(size) = unsafe { DwmQueryThumbnailSourceSize(*id) } {
                if size.cx > 0 && size.cy > 0 {
                    // Fit inside the tile, keeping the window's shape.
                    let k = (w / size.cx as f32).min(h / size.cy as f32);
                    w = size.cx as f32 * k;
                    h = size.cy as f32 * k;
                }
            }
            let x = area.left + (area.right - area.left - w) / 2.0;
            let y = area.top + (area.bottom - area.top - h) / 2.0 + dy;
            let px = |v: f32| ((MARGIN + v) * s).round() as i32;
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: px(x), top: px(y), right: px(x + w), bottom: px(y + h) },
                rcSource: RECT::default(),
                opacity: (p.clamp(0.0, 1.0) * 255.0) as u8,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
            };
            unsafe {
                let _ = DwmUpdateThumbnailProperties(*id, &props);
            }
        }
    }

    fn thumb_area(i: usize) -> D2D_RECT_F {
        rect(10.0 + i as f32 * (THUMB_W + THUMB_GAP), 10.0 + 22.0, THUMB_W, THUMB_H)
    }

    pub fn animating(&self) -> bool {
        self.closing.is_some() || self.opened.elapsed().as_secs_f32() < OPEN_S || self.folder_moving()
    }

    /// (opacity, scale, rise in DIPs) for this frame. Opening springs up from the bar
    /// with a slight overshoot; closing shrinks and drops back quickly.
    fn motion(&self) -> (f32, f32, f32) {
        if let Some(t) = self.closing {
            let k = ease(t.elapsed().as_secs_f32() / CLOSE_S, (0.4, 0.0, 1.0, 1.0)).clamp(0.0, 1.0);
            return (1.0 - k, 1.0 - 0.06 * k, 8.0 * k);
        }
        let t = (self.opened.elapsed().as_secs_f32() / OPEN_S).clamp(0.0, 1.0);
        if t >= 1.0 {
            return (1.0, 1.0, 0.0);
        }
        // A damped spring: about 4 % past full size, then settles.
        let spring = 1.0 - (-6.5 * t).exp() * (9.0 * t).cos();
        let fade = ease((t / 0.45).min(1.0), (0.2, 0.0, 0.0, 1.0));
        (fade, 0.9 + 0.1 * spring, 14.0 * (1.0 - spring))
    }

    pub fn contains_screen(&self, x: i32, y: i32) -> bool {
        x >= self.screen.left && x < self.screen.right && y >= self.screen.top && y < self.screen.bottom
    }

    /// The control under a point in window pixels, if any.
    pub fn hit(&self, px: i32, py: i32) -> Option<usize> {
        let (x, y) = (px as f32 / self.scale - MARGIN, py as f32 / self.scale - MARGIN);
        self.controls
            .iter()
            .position(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    /// Whether a point in window pixels is on the card itself.
    pub fn on_card(&self, px: i32, py: i32) -> bool {
        let (x, y) = (px as f32 / self.scale - MARGIN, py as f32 / self.scale - MARGIN);
        x >= 0.0 && x < self.w && y >= 0.0 && y < self.h
    }

    /// A point in window pixels, in card DIPs.
    pub fn to_card(&self, px: i32, py: i32) -> (f32, f32) {
        (px as f32 / self.scale - MARGIN, py as f32 / self.scale - MARGIN)
    }

    pub fn action(&self, index: usize) -> Option<Action> {
        self.controls.get(index).map(|(_, a)| *a)
    }

    /// A light wash over the card: white on dark themes, black on light ones.
    fn veil(&self, a: f32) -> Rgba {
        if self.th.glass && self.th.light {
            // (enough ink for a button to show on white glass)
            fade(self.th.text, a * 0.65)
        } else if self.th.light {
            (0, 0, 0, a * 0.8)
        } else {
            (255, 255, 255, a)
        }
    }

    /// What a slider or a switch runs in: darker than the glass, so that it shows on it.
    fn groove(&self, a: f32) -> Rgba {
        if self.th.light { fade(self.th.text, a) } else { self.veil(a) }
    }

    fn is_pressed(&self, action: Action) -> bool {
        self.hot_pressed == Some(action)
    }

    fn is_hover(&self, action: Action) -> bool {
        self.hot == Some(action)
    }

    pub fn render(&mut self, gfx: &mut Gfx, ctx: &Ctx) {
        let pw = ((self.w + 2.0 * MARGIN) * self.scale).ceil() as u32;
        let ph = ((self.h + 2.0 * MARGIN) * self.scale).ceil() as u32;
        self.th = ctx.theme;
        let (alpha, s, rise) = self.motion();
        self.layer.set_opacity(alpha.clamp(0.0, 1.0));
        let Ok(dc) = self.layer.begin(gfx, pw, ph, self.scale) else { return };
        unsafe {
            let mut base = Matrix3x2::identity();
            dc.GetTransform(&mut base);
            // Grow around its bottom edge (the side facing the bar) and rise into place.
            let origin = Vector2 { X: MARGIN + self.w / 2.0, Y: MARGIN + self.h };
            // Card space → window: inset by the shadow margin, scale, then the rise.
            let motion = Matrix3x2::translation(MARGIN, MARGIN)
                * Matrix3x2::scale_around(s, s, origin)
                * Matrix3x2::translation(0.0, rise);
            dc.SetTransform(&(motion * base));
        }
        // Resolve hover and press against last frame's controls before rebuilding them.
        self.hot = self.hover.and_then(|i| self.action(i));
        self.hot_pressed = self.pressed.and_then(|i| self.action(i));
        self.controls.clear();
        self.paint_card(gfx, &dc, ctx.wall, ctx.thick);
        match self.kind {
            Kind::Start => self.paint_start(gfx, &dc, ctx),
            Kind::Music => self.paint_music(gfx, &dc, ctx),
            Kind::Clock => self.paint_clock(gfx, &dc, ctx),
            Kind::Shelf => self.paint_shelf(gfx, &dc, ctx),
            Kind::Preview => self.paint_preview(gfx, &dc, ctx),
            Kind::Search => self.paint_search(gfx, &dc, ctx),
            Kind::Calendar => self.paint_calendar(gfx, &dc, ctx),
            Kind::System => self.paint_system(gfx, &dc, ctx),
            Kind::Volume => self.paint_volume(gfx, &dc, ctx),
            Kind::Keyboard => self.paint_keyboard(gfx, &dc, ctx),
            Kind::Tray => self.paint_tray(gfx, &dc, ctx),
            Kind::Quick => self.paint_quick(gfx, &dc, ctx),
            Kind::Settings => self.paint_settings(gfx, &dc, ctx),
            Kind::Notifications => self.paint_notifications(gfx, &dc),
        }
        let _ = self.layer.end(gfx);
        if self.kind == Kind::Preview {
            self.place_thumbs(alpha, rise);
        }
    }

    /// The curved edge of the card, in pixels of the window, where it is in its movement.
    pub fn rim(&self) -> crate::native_hub::lens::Rim {
        let (_, k, rise) = self.motion();
        let s = self.scale;
        let (w, h) = (self.w * k, self.h * k);
        let (x, y) = (MARGIN + (self.w - w) / 2.0, MARGIN + self.h - h + rise);
        crate::native_hub::lens::Rim { r: [x * s, y * s, w * s, h * s], radius: 20.0 * k * s, deep: (self.h * 0.2).min(26.0) * s, clip: None }
    }

    fn paint_card(&self, gfx: &Gfx, dc: &ID2D1DeviceContext, wall: Option<&ID2D1Bitmap1>, thick: f32) {
        let card = rounded(rect(0.0, 0.0, self.w, self.h), 20.0);
        unsafe {
            let m = self.th.menu;
            // frosted glass: the blurred wallpaper right behind the card, under a tint
            let glass = wall.and_then(|bmp| self.wall_brush(dc, bmp));
            if let Some(brush) = &glass {
                dc.FillRoundedRectangle(&card, brush);
            }
            // clear Glass theme: barely tinted, what is behind shows through
            let tint = match (self.th.glass, self.th.light) {
                (true, true) => rgba(255, 255, 255, 0.22 + 0.4 * thick),
                (true, false) => rgba(8, 20, 52, 0.26 + 0.42 * thick),
                (_, light) => rgba(m.0, m.1, m.2, if glass.is_none() { m.3 } else if light { 0.55 } else { 0.5 }),
            };
            if let Some(b) = gfx.solid(tint) {
                dc.FillRoundedRectangle(&card, &b);
            }
            if let Some(b) = gfx.gradient((0.0, 0.0), (0.0, self.h), &[
                (0.0, rgba(255, 255, 255, 0.05)),
                (0.35, rgba(255, 255, 255, 0.0)),
                (1.0, rgba(0, 0, 0, if self.th.glass { 0.0 } else { 0.1 })),
            ]) {
                dc.FillRoundedRectangle(&card, &b);
            }
            let e = self.th.edge;
            let edge = if self.th.glass { rgba(255, 255, 255, 0.4) } else { rgba(e.0, e.1, e.2, e.3) };
            if let Some(b) = gfx.solid(edge) {
                dc.DrawRoundedRectangle(&card, &b, 1.0, None);
            }
            let rim = rounded(rect(1.0, 1.0, self.w - 2.0, self.h - 2.0), 19.0);
            if let Some(b) = gfx.gradient((0.0, 1.0), (0.0, 30.0), &[
                (0.0, rgba(255, 255, 255, if self.th.light { 0.7 } else { 0.16 })),
                (1.0, rgba(255, 255, 255, 0.0)),
            ]) {
                dc.DrawRoundedRectangle(&rim, &b, 1.0, None);
            }
        }
    }

    /// A brush painting the wallpaper so it lines up with the screen behind the card.
    fn wall_brush(&self, dc: &ID2D1DeviceContext, bmp: &ID2D1Bitmap1) -> Option<windows::Win32::Graphics::Direct2D::ID2D1BitmapBrush1> {
        use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_EXTEND_MODE_CLAMP, D2D1_INTERPOLATION_MODE_LINEAR};
        unsafe {
            let size = bmp.GetPixelSize();
            let (mw, mh) = ((self.mon.right - self.mon.left) as f32, (self.mon.bottom - self.mon.top) as f32);
            if size.width == 0 || mw <= 0.0 {
                return None;
            }
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            };
            let brush = dc.CreateBitmapBrush(bmp, Some(&props), None).ok()?;
            // bitmap pixels → screen pixels → card DIPs
            let kx = mw / size.width as f32 / self.scale;
            let ky = mh / size.height as f32 / self.scale;
            let card_x = self.screen.left as f32 + MARGIN * self.scale - self.mon.left as f32;
            let card_y = self.screen.top as f32 + MARGIN * self.scale - self.mon.top as f32;
            brush.SetTransform(&(Matrix3x2 { M11: kx, M12: 0.0, M21: 0.0, M22: ky, M31: 0.0, M32: 0.0 }
                * Matrix3x2::translation(-card_x / self.scale, -card_y / self.scale)));
            Some(brush)
        }
    }

    fn text(gfx: &mut Gfx, dc: &ID2D1DeviceContext, s: &str, area: D2D_RECT_F, size: f32, weight: u32, center: bool, color: (u8, u8, u8, f32)) {
        if let Some(b) = gfx.solid(rgba(color.0, color.1, color.2, color.3)) {
            let brush: ID2D1Brush = b.into();
            gfx.draw_text(dc, s, area, size, weight, center, &brush);
        }
    }

    fn fill(gfx: &Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, radius: f32, color: (u8, u8, u8, f32)) {
        if let Some(b) = gfx.solid(rgba(color.0, color.1, color.2, color.3)) {
            unsafe { dc.FillRoundedRectangle(&rounded(r, radius), &b) };
        }
    }

    // —— Notification centre ——

    fn paint_notifications(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext) {
        let inner = self.w - 2.0 * PAD;
        let muted = fade(self.th.text, 0.6);
        Self::text(gfx, dc, "Notifications", rect(PAD, PAD - 2.0, inner - 90.0, 24.0), 17.0, 700, false, self.th.text);
        let snap = crate::system_notifications::peek();
        let groups: Vec<_> = snap.as_ref().map(|s| s.badges.iter().filter(|b| b.count > 0).cloned().collect()).unwrap_or_default();
        if !groups.is_empty() {
            let r = rect(self.w - PAD - 74.0, PAD - 1.0, 74.0, 24.0);
            let hover = self.is_hover(Action::NotifClearAll);
            Self::fill(gfx, dc, r, 12.0, self.veil(if hover { 0.18 } else { 0.09 }));
            Self::text(gfx, dc, "Clear all", r, 12.0, 600, true, self.th.text);
            self.controls.push((r, Action::NotifClearAll));
        }
        let top = PAD + 36.0;
        let bottom = self.h - PAD;
        let mid = (top + bottom) / 2.0;
        // nothing to show: say why
        let access = snap.as_ref().map(|s| s.access.as_str()).unwrap_or("loading");
        if groups.is_empty() {
            gfx.icon(dc, "bell", self.w / 2.0 - 16.0, mid - 50.0, 32.0, fade(self.th.text, 0.35));
            let (line, sub) = match access {
                "loading" => ("Looking…", ""),
                "allowed" => ("You're all caught up", "New notifications from your apps show up here."),
                _ => ("Desktop Hub can't see notifications", "Windows asks you once to allow it."),
            };
            Self::text(gfx, dc, line, rect(PAD, mid - 6.0, inner, 22.0), 14.5, 600, true, self.th.text);
            Self::text(gfx, dc, sub, rect(PAD, mid + 18.0, inner, 18.0), 12.0, 400, true, muted);
            if access != "allowed" && access != "loading" {
                let r = rect(self.w / 2.0 - 60.0, mid + 48.0, 120.0, 30.0);
                let hover = self.is_hover(Action::NotifAccess);
                Self::fill(gfx, dc, r, 15.0, fade(self.th.accent, if hover { 1.0 } else { 0.85 }));
                Self::text(gfx, dc, "Allow", r, 12.5, 600, true, (255, 255, 255, 1.0));
                self.controls.push((r, Action::NotifAccess));
            }
            return;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let ago = |t: Option<i64>| -> String {
            let Some(t) = t else { return String::new() };
            let s = (now - t).max(0);
            match s {
                0..=59 => "now".into(),
                60..=3599 => format!("{} min", s / 60),
                3600..=86399 => format!("{} h", s / 3600),
                _ => format!("{} d", s / 86400),
            }
        };
        let mut y = top;
        let mut hidden = 0u32;
        'groups: for (g, b) in groups.iter().enumerate() {
            if y + NOTIF_HEAD + NOTIF_ROW > bottom {
                hidden += b.count;
                continue;
            }
            // the app: its name, how many, and × to clear them
            Self::text(gfx, dc, &b.app_name, rect(PAD + 2.0, y + 4.0, inner - 80.0, 18.0), 12.0, 700, false, muted);
            let more = b.count.saturating_sub(b.recent.len().min(NOTIF_PER_APP) as u32);
            if more > 0 {
                Self::text(gfx, dc, &format!("+{more}"), rect(self.w - PAD - 64.0, y + 4.0, 30.0, 18.0), 11.5, 600, true, muted);
            }
            let x = rect(self.w - PAD - 26.0, y + 1.0, 24.0, 24.0);
            let hover = self.is_hover(Action::NotifClear(g));
            Self::fill(gfx, dc, x, 12.0, self.veil(if hover { 0.18 } else { 0.0 }));
            Self::text(gfx, dc, "✕", x, 11.0, 600, true, if hover { self.th.text } else { muted });
            self.controls.push((x, Action::NotifClear(g)));
            y += NOTIF_HEAD;
            let rows: Vec<_> = if b.recent.is_empty() {
                vec![crate::system_notifications::RecentToast { title: b.latest_title.clone(), body: b.latest_body.clone(), ..Default::default() }]
            } else {
                b.recent.iter().take(NOTIF_PER_APP).cloned().collect()
            };
            for (i, t) in rows.iter().enumerate() {
                if y + NOTIF_ROW > bottom {
                    hidden += b.count.saturating_sub(i as u32);
                    continue 'groups;
                }
                let card = rect(PAD, y, inner, NOTIF_ROW - 6.0);
                let action = Action::NotifOpen(g, i);
                let hover = self.is_hover(action);
                Self::fill(gfx, dc, card, 12.0, self.veil(if hover { 0.14 } else { 0.07 }));
                let when = ago(t.time);
                let title = t.title.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| b.app_name.clone());
                Self::text(gfx, dc, &title, rect(card.left + 12.0, card.top + 8.0, inner - 24.0 - 44.0, 18.0), 13.0, 600, false, self.th.text);
                Self::text(gfx, dc, &when, rect(card.right - 52.0, card.top + 9.0, 42.0, 16.0), 11.0, 500, false, muted);
                let body = [t.body.clone(), t.attr.clone()].into_iter().flatten().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(" · ");
                Self::text(gfx, dc, &body.replace('\n', " "), rect(card.left + 12.0, card.top + 27.0, inner - 24.0, 17.0), 12.0, 400, false, muted);
                self.controls.push((card, action));
                y += NOTIF_ROW;
            }
            y += 6.0;
        }
        if hidden > 0 {
            Self::text(gfx, dc, &format!("{hidden} more"), rect(PAD, bottom - 14.0, inner, 16.0), 11.5, 600, true, muted);
        }
    }

    // —— Music ——

    fn paint_music(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let inner = self.w - 2.0 * PAD;
        let Some(media) = ctx.media else {
            let cx = self.w / 2.0;
            Self::fill(gfx, dc, rect(cx - 32.0, 120.0, 64.0, 64.0), 16.0, self.veil(0.08));
            gfx.icon(dc, "music", cx - 14.0, 138.0, 28.0, fade(self.th.text, 0.45));
            Self::text(gfx, dc, "Nothing playing", rect(PAD, 200.0, inner, 22.0), 15.0, 600, true, self.th.text);
            Self::text(gfx, dc, "Start music in any app and it shows up here.", rect(PAD, 222.0, inner, 18.0), 12.0, 400, true, fade(self.th.text, 0.62));
            self.open_music_chip(gfx, dc, rect(cx - 48.0, 256.0, 96.0, 28.0));
            return;
        };
        // The cover, square, cropped to fill.
        let art = rect(PAD, PAD, inner, inner);
        let art_r = rounded(art, 12.0);
        match &ctx.cover {
            Some(bmp) => unsafe {
                if gfx.push_rounded_clip(dc, art_r) {
                    let size = bmp.GetSize();
                    let side = size.width.min(size.height);
                    let src = rect((size.width - side) / 2.0, (size.height - side) / 2.0, side, side);
                    Gfx::draw_bitmap(dc, bmp, art, 1.0, Some(src));
                    Gfx::pop_clip(dc);
                }
            },
            None => {
                Self::fill(gfx, dc, art, 12.0, self.veil(0.06));
                gfx.icon(dc, "music", art.left + inner / 2.0 - 17.0, art.top + inner / 2.0 - 17.0, 34.0, fade(self.th.text, 0.35));
            }
        }
        let mut y = art.bottom + 10.0;
        Self::text(gfx, dc, &super::media_title(media), rect(PAD, y, inner, 21.0), 15.0, 600, false, self.th.text);
        y += 21.0;
        let sub: Vec<String> = [media.artist.clone(), media.app.clone()]
            .into_iter()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Self::text(gfx, dc, &sub.join(" · "), rect(PAD, y, inner, 17.0), 12.0, 400, false, fade(self.th.text, 0.62));
        y += 17.0 + 10.0;
        // Progress with times.
        if let Some((pos, dur)) = ctx.progress {
            let pct = (pos / dur).clamp(0.0, 1.0);
            Self::text(gfx, dc, &fmt_ms(pos), rect(PAD, y, 46.0, 14.0), 11.0, 400, false, fade(self.th.text, 0.62));
            Self::text(gfx, dc, &fmt_ms(dur), rect(self.w - PAD - 46.0, y, 46.0, 14.0), 11.0, 400, false, fade(self.th.text, 0.62));
            let track = rect(PAD + 44.0, y + 5.0, inner - 88.0, 4.0);
            Self::fill(gfx, dc, track, 2.0, self.groove(0.14));
            Self::fill(gfx, dc, D2D_RECT_F { right: track.left + (track.right - track.left) * pct, ..track }, 2.0, self.th.text);
        }
        y += 14.0 + 10.0;
        // Transport: 36 / 44 / 36, the play button a white disc.
        let cx = self.w / 2.0;
        let cy = y + 22.0;
        for (action, x, d) in [(Action::Media("previous"), cx - 54.0, 36.0), (Action::Media("toggle"), cx, 44.0), (Action::Media("next"), cx + 54.0, 36.0)] {
            let r = rect(x - d / 2.0, cy - d / 2.0, d, d);
            let hover = self.is_hover(action);
            let pressed = hover && self.hot_pressed == Some(action);
            let s = if pressed { 0.88 } else { 1.0 };
            unsafe {
                let e = D2D1_ELLIPSE { point: Vector2 { X: x, Y: cy }, radiusX: d / 2.0 * s, radiusY: d / 2.0 * s };
                if action == Action::Media("toggle") {
                    if let Some(b) = gfx.solid(rgba(self.th.text.0, self.th.text.1, self.th.text.2, if hover { 1.0 } else { 0.94 })) {
                        dc.FillEllipse(&e, &b);
                    }
                } else if hover {
                    let v = self.veil(0.1);
                    if let Some(b) = gfx.solid(rgba(v.0, v.1, v.2, v.3)) {
                        dc.FillEllipse(&e, &b);
                    }
                }
            }
            let ink = if action == Action::Media("toggle") { self.th.menu } else { self.th.text };
            let Some(b) = gfx.solid(rgba(ink.0, ink.1, ink.2, ink.3)) else { continue };
            let brush: ID2D1Brush = b.into();
            let u = 7.0 * s;
            match action {
                Action::Media("toggle") if media.playing => unsafe {
                    for dx in [-4.2 * s, 1.6 * s] {
                        dc.FillRoundedRectangle(&rounded(rect(x + dx, cy - u, 2.6 * s, u * 2.0), 1.3 * s), &brush);
                    }
                },
                Action::Media("toggle") => gfx.fill_polygon(dc, &[(x - u * 0.6, cy - u), (x + u * 0.95, cy), (x - u * 0.6, cy + u)], &brush),
                Action::Media("next") => {
                    gfx.fill_polygon(dc, &[(x - u * 0.8, cy - u * 0.8), (x + u * 0.5, cy), (x - u * 0.8, cy + u * 0.8)], &brush);
                    unsafe { dc.FillRoundedRectangle(&rounded(rect(x + u * 0.5, cy - u * 0.8, 2.2, u * 1.6), 1.1), &brush) };
                }
                _ => {
                    gfx.fill_polygon(dc, &[(x + u * 0.8, cy - u * 0.8), (x - u * 0.5, cy), (x + u * 0.8, cy + u * 0.8)], &brush);
                    unsafe { dc.FillRoundedRectangle(&rounded(rect(x - u * 0.5 - 2.2, cy - u * 0.8, 2.2, u * 1.6), 1.1), &brush) };
                }
            }
            self.controls.push((r, action));
        }
        y += 44.0 + 10.0;
        // Foot: live sound bars, and Detach.
        let level = if media.playing { ctx.level.clamp(0.0, 1.0) } else { 0.0 };
        let t = ctx.local.2;
        let bands = if media.playing { crate::spectrum::now() } else { None };
        for i in 0..5 {
            let wobble = ((t * (4.4 + i as f32 * 0.6) + i as f32 * 1.2).sin() * 0.5 + 0.5) * 0.6 + 0.4;
            // the real band (bass first) when it's heard, else the loudness
            let h = 3.0 + 15.0 * bands.map(|b| b[i]).unwrap_or(level * wobble);
            let color = if media.playing { (96, 205, 255, 1.0) } else { self.groove(0.28) };
            Self::fill(gfx, dc, rect(PAD + i as f32 * 5.0, y + 22.0 - h, 3.0, h), 1.0, color);
        }
        let detach = Action::Web("detach");
        let chip = rect(self.w - PAD - 86.0, y + 2.0, 86.0, 26.0);
        Self::fill(gfx, dc, chip, 13.0, self.veil(if self.is_hover(detach) { 0.16 } else { 0.09 }));
        gfx.icon(dc, "detach", chip.left + 10.0, chip.top + 6.5, 13.0, self.th.text);
        Self::text(gfx, dc, "Detach", rect(chip.left + 28.0, chip.top, 52.0, 26.0), 12.0, 600, false, self.th.text);
        self.controls.push((chip, detach));
        self.open_music_chip(gfx, dc, rect(chip.left - 78.0, y + 2.0, 72.0, 26.0));
    }

    /// Opens the Music window.
    fn open_music_chip(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F) {
        let open = Action::Web("music");
        Self::fill(gfx, dc, r, 13.0, self.veil(if self.is_hover(open) { 0.16 } else { 0.09 }));
        gfx.icon(dc, "external", r.left + 10.0, r.top + (r.bottom - r.top - 13.0) / 2.0, 13.0, self.th.text);
        Self::text(gfx, dc, "Open", rect(r.left + 28.0, r.top, r.right - r.left - 32.0, r.bottom - r.top), 12.0, 600, false, self.th.text);
        self.controls.push((r, open));
    }

    // —— Window previews ——

    fn paint_preview(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let Some(data) = &ctx.preview else { return };
        Self::text(gfx, dc, &data.app, rect(12.0, 8.0, self.w - 24.0, 20.0), 12.0, 600, false, fade(self.th.text, 0.8));
        for i in 0..self.thumbs.len() {
            let area = Self::thumb_area(i);
            let action = Action::Window(i);
            let close = Action::CloseWindow(i);
            let hot = self.is_hover(action) || self.is_hover(close);
            let frame = rect(area.left - 3.0, area.top - 3.0, THUMB_W + 6.0, THUMB_H + 6.0);
            Self::fill(gfx, dc, frame, 12.0, self.veil(if hot { 0.12 } else { 0.05 }));
            // Under the live picture (seen while a window is minimized): the app's icon.
            match &data.icon {
                Some(bmp) => Gfx::draw_bitmap(dc, bmp, rect(area.left + THUMB_W / 2.0 - 20.0, area.top + THUMB_H / 2.0 - 20.0, 40.0, 40.0), 0.5, None),
                None => gfx.icon(dc, "desktop", area.left + THUMB_W / 2.0 - 16.0, area.top + THUMB_H / 2.0 - 16.0, 32.0, fade(self.th.text, 0.3)),
            }
            if hot {
                if let Some(b) = gfx.solid(rgba(self.th.accent.0, self.th.accent.1, self.th.accent.2, 0.9)) {
                    unsafe { dc.DrawRoundedRectangle(&rounded(frame, 12.0), &b, 1.5, None) };
                }
            }
            let title = data.titles.get(i).map(String::as_str).unwrap_or("");
            let title_w = if hot { THUMB_W - 30.0 } else { THUMB_W - 4.0 };
            Self::text(gfx, dc, title, rect(area.left, area.bottom + 5.0, title_w, 20.0), 12.0, 500, false, self.th.text);
            // Close button beside the title (the live picture would cover it on the
            // tile), registered first so it wins over the tile.
            let x = rect(area.right - 22.0, area.bottom + 4.0, 22.0, 22.0);
            if hot {
                let over = self.is_hover(close);
                Self::fill(gfx, dc, x, 11.0, if over { (255, 69, 58, 0.95) } else { (0, 0, 0, 0.55) });
                gfx.icon(dc, "close", x.left + 4.0, x.top + 4.0, 14.0, (255, 255, 255, 1.0));
            }
            self.controls.push((x, close));
            // The whole tile, title included, switches to the window.
            self.controls.push((rect(frame.left, frame.top, frame.right - frame.left, THUMB_H + 6.0 + 24.0), action));
        }
    }

    // —— File Shelf ——

    fn paint_shelf(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let inner = self.w - 2.0 * PAD;
        Self::text(gfx, dc, "File Shelf", rect(PAD, PAD, 140.0, 26.0), 15.0, 600, false, self.th.text);
        if let Some(note) = &ctx.note {
            Self::text(gfx, dc, note, rect(self.w - PAD - 190.0, PAD, 190.0, 26.0), 12.0, 600, false, self.th.accent);
        } else {
            // Paste · Copy all · empty.
            let mut x = self.w - PAD - 24.0;
            let empty = rect(x, PAD + 1.0, 24.0, 24.0);
            if !ctx.shelf.is_empty() {
                if self.is_hover(Action::ShelfClear) {
                    Self::fill(gfx, dc, empty, 7.0, self.veil(0.1));
                }
                gfx.icon(dc, "trash", empty.left + 4.0, empty.top + 4.0, 16.0, fade(self.th.text, 0.7));
                self.controls.push((empty, Action::ShelfClear));
                x -= 70.0;
                let copy_all = rect(x, PAD, 62.0, 26.0);
                let hover = self.is_hover(Action::ShelfCopyAll);
                Self::text(gfx, dc, "Copy all", copy_all, 12.0, 600, true, fade(self.th.accent, if hover { 1.0 } else { 0.85 }));
                self.controls.push((copy_all, Action::ShelfCopyAll));
            }
            x -= 52.0;
            let paste = rect(x, PAD, 48.0, 26.0);
            let hover = self.is_hover(Action::ShelfPaste);
            Self::text(gfx, dc, "Paste", paste, 12.0, 600, true, fade(self.th.accent, if hover { 1.0 } else { 0.85 }));
            self.controls.push((paste, Action::ShelfPaste));
        }

        let mut y = PAD + 30.0 + 6.0;
        if ctx.shelf.is_empty() {
            Self::text(gfx, dc, "Drop files on the bar to keep them here.", rect(PAD, y, inner, SHELF_ROW), 12.0, 400, false, fade(self.th.text, 0.62));
            y += SHELF_ROW;
        }
        let hot_row = self.hot.and_then(|a| match a {
            Action::ShelfOpen(i) | Action::ShelfCopy(i) | Action::ShelfReveal(i) | Action::ShelfRemove(i) => Some(i),
            _ => None,
        });
        for (i, item) in ctx.shelf.iter().take(SHELF_MAX_ROWS).enumerate() {
            let row = rect(PAD - 4.0, y, inner + 8.0, SHELF_ROW - 2.0);
            let hot = hot_row == Some(i);
            if hot {
                Self::fill(gfx, dc, row, 10.0, self.veil(0.08));
            }
            // Buttons are registered before the row so they win the hit test.
            let buttons = [(Action::ShelfCopy(i), "copy"), (Action::ShelfReveal(i), "folder"), (Action::ShelfRemove(i), "close")];
            let mut bx = row.right - 6.0 - 26.0 * buttons.len() as f32;
            for (action, icon) in buttons {
                let r = rect(bx, y + 5.0, 26.0, 26.0);
                if hot {
                    if self.is_hover(action) {
                        let wash = if matches!(action, Action::ShelfRemove(_)) { (255, 69, 58, 0.85) } else { self.veil(0.12) };
                        Self::fill(gfx, dc, r, 8.0, wash);
                    }
                    let ink = if matches!(action, Action::ShelfRemove(_)) && self.is_hover(action) { (255, 255, 255, 1.0) } else { self.th.text };
                    gfx.icon(dc, icon, r.left + 5.0, r.top + 5.0, 16.0, ink);
                }
                self.controls.push((r, action));
                bx += 26.0;
            }
            match &item.icon {
                Some(bmp) => Gfx::draw_bitmap(dc, bmp, rect(row.left + 8.0, y + 8.0, 20.0, 20.0), 1.0, None),
                None => gfx.icon(dc, if item.is_dir { "folder" } else { "file" }, row.left + 8.0, y + 8.0, 20.0, fade(self.th.text, 0.7)),
            }
            let name_right = if hot { row.right - 6.0 - 26.0 * 3.0 - 6.0 } else { row.right - 70.0 };
            Self::text(gfx, dc, &item.name, D2D_RECT_F { left: row.left + 36.0, top: y, right: name_right, bottom: y + SHELF_ROW - 2.0 }, 13.0, 500, false, self.th.text);
            if !hot {
                Self::text(gfx, dc, &human_size(item.size), rect(row.right - 66.0, y, 60.0, SHELF_ROW - 2.0), 11.0, 400, false, fade(self.th.text, 0.45));
            }
            self.controls.push((row, Action::ShelfOpen(i)));
            y += SHELF_ROW;
        }
        if ctx.shelf.len() > SHELF_MAX_ROWS {
            let more = format!("+{} more — Copy all takes every file", ctx.shelf.len() - SHELF_MAX_ROWS);
            Self::text(gfx, dc, &more, rect(PAD, y, inner, 20.0), 11.0, 400, false, fade(self.th.text, 0.55));
            y += 20.0;
        }
        y += 10.0;
        Self::text(
            gfx,
            dc,
            "Copies of your files; the originals stay where they were.",
            rect(PAD, y, inner, 18.0),
            11.0,
            400,
            false,
            fade(self.th.text, 0.5),
        );
    }

    // —— Clock ——

    fn paint_clock(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let inner = self.w - 2.0 * PAD;
        Self::text(gfx, dc, &ctx.time_long, rect(PAD, PAD, inner - 96.0, 38.0), 28.0, 600, false, self.th.text);
        Self::text(gfx, dc, &ctx.date_long, rect(PAD, PAD + 40.0, inner - 96.0, 18.0), 12.0, 400, false, fade(self.th.text, 0.62));
        self.paint_dial(gfx, dc, self.w - PAD - 42.0, PAD + 42.0, 42.0, ctx.local);

        let y = PAD + 84.0 + 14.0;
        Self::text(gfx, dc, "TIMER", rect(PAD, y, 100.0, 16.0), 11.0, 600, false, fade(self.th.text, 0.62));
        match ctx.timer {
            Some((end, _)) => {
                let left = end.saturating_duration_since(Instant::now()).as_secs();
                let text = format!("{}:{:02}", left / 60, left % 60);
                Self::text(gfx, dc, &text, rect(PAD, y + 20.0, 140.0, 30.0), 22.0, 600, false, self.th.accent);
                let cancel = rect(self.w - PAD - 64.0, y - 2.0, 64.0, 20.0);
                let hover = self.is_hover(Action::CancelTimer);
                Self::text(gfx, dc, "Cancel", cancel, 12.0, 600, true, fade(self.th.accent, if hover { 1.0 } else { 0.85 }));
                self.controls.push((cancel, Action::CancelTimer));
            }
            None => {
                let mut x = PAD;
                for minutes in [5u32, 15, 25] {
                    let r = rect(x, y + 22.0, 72.0, 28.0);
                    let action = Action::Timer(minutes);
                    let hover = self.is_hover(action);
                    Self::fill(gfx, dc, r, 14.0, if hover { fade(self.th.accent, 0.35) } else { self.veil(0.1) });
                    Self::text(gfx, dc, &format!("{minutes} min"), r, 12.0, 600, true, self.th.text);
                    self.controls.push((r, action));
                    x += 78.0;
                }
            }
        }
        let row_y = y + 22.0 + 28.0 + 14.0;
        let row = rect(PAD - 4.0, row_y, inner + 8.0, 36.0);
        let today = Action::Web("today");
        if self.is_hover(today) {
            Self::fill(gfx, dc, row, 10.0, self.veil(0.08));
        }
        gfx.icon(dc, "sidebar", row.left + 10.0, row_y + 10.0, 16.0, self.th.text);
        Self::text(gfx, dc, "Today and notifications", rect(row.left + 36.0, row_y, inner - 40.0, 36.0), 13.0, 500, false, self.th.text);
        self.controls.push((row, today));
    }

    /// An analog dial whose second hand sweeps.
    fn paint_dial(&self, gfx: &Gfx, dc: &ID2D1DeviceContext, cx: f32, cy: f32, r: f32, local: (u32, u32, f32)) {
        let (h, m, s) = local;
        unsafe {
            let face = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r };
            let v = self.veil(0.06);
            if let Some(b) = gfx.solid(rgba(v.0, v.1, v.2, v.3)) {
                dc.FillEllipse(&face, &b);
            }
            let e = self.th.edge;
            if let Some(b) = gfx.solid(rgba(e.0, e.1, e.2, e.3)) {
                dc.DrawEllipse(&face, &b, 1.0, None);
            }
            if let Some(b) = gfx.solid(rgba(self.th.text.0, self.th.text.1, self.th.text.2, 0.4)) {
                for i in 0..12 {
                    let a = i as f32 / 12.0 * std::f32::consts::TAU;
                    let (sx, sy) = (a.sin(), -a.cos());
                    let p0 = Vector2 { X: cx + sx * (r - 4.0), Y: cy + sy * (r - 4.0) };
                    let p1 = Vector2 { X: cx + sx * (r - 9.0), Y: cy + sy * (r - 9.0) };
                    dc.DrawLine(p0, p1, &b, 2.0, None);
                }
            }
            let hand = |angle: f32, len: f32, width: f32, color: (u8, u8, u8)| {
                if let Some(b) = gfx.solid(rgba(color.0, color.1, color.2, 1.0)) {
                    let (sx, sy) = (angle.sin(), -angle.cos());
                    dc.DrawLine(Vector2 { X: cx, Y: cy }, Vector2 { X: cx + sx * len, Y: cy + sy * len }, &b, width, gfx.round_caps().as_ref());
                }
            };
            let tau = std::f32::consts::TAU;
            hand(((h % 12) as f32 + m as f32 / 60.0) / 12.0 * tau, r * 0.5, 3.0, (self.th.text.0, self.th.text.1, self.th.text.2));
            hand((m as f32 + s / 60.0) / 60.0 * tau, r * 0.74, 2.0, (self.th.text.0, self.th.text.1, self.th.text.2));
            hand(s / 60.0 * tau, r * 0.8, 1.0, (255, 69, 58));
            if let Some(b) = gfx.solid(rgba(255, 69, 58, 1.0)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 3.0, radiusY: 3.0 }, &b);
            }
        }
    }
}
