//! The optional chips on the native bar: search, calendar, CPU, volume, hidden
//! icons and keyboard layout. Layout, drawing, clicks and the work behind them.

use super::popover::{events_upcoming, relative_day_label, Action, Kind, SearchRow, Tile, QUICK_TILES, SEARCH_MAX};
use super::*;
use std::sync::atomic::{AtomicU32, AtomicU64};
use tauri_plugin_opener::OpenerExt;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, WM_CHAR, WM_KEYDOWN};

/// Which chips the data thread should gather for (bit per chip).
pub static CHIP_BITS: AtomicU32 = AtomicU32::new(0);
pub const BIT_SYSTEM: u32 = 1;
pub const BIT_VOLUME: u32 = 2;
pub const BIT_KEYBOARD: u32 = 4;
pub const BIT_CALENDAR: u32 = 8;
pub const BIT_STATUS: u32 = 16;
/// The brightness to apply (0–100); a worker applies the latest one.
static BRIGHT_TARGET: AtomicU32 = AtomicU32::new(u32::MAX);
static BRIGHT_BUSY: AtomicBool = AtomicBool::new(false);

/// App search results from a worker: (query number, hits).
/// The Start menu's apps with their icons (data URIs), loaded on a worker.
static START_IN: Mutex<Option<Vec<(crate::desktop_icons::InstalledApp, Option<String>)>>> = Mutex::new(None);
static SEARCH_IN: Mutex<Option<(u64, Vec<crate::app_search::AppHit>)>> = Mutex::new(None);
/// The newest query: a worker for an older one stops.
static SEARCH_LATEST: AtomicU64 = AtomicU64::new(0);
/// The app and game lists are being read, and were just read.
static WARMING: AtomicBool = AtomicBool::new(false);
static WARMED: AtomicBool = AtomicBool::new(false);

/// Where the mouse is on the screen.
pub(super) fn mouse_at() -> (i32, i32) {
    let mut p = windows::Win32::Foundation::POINT::default();
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// Reads the app and game lists in the background, so typing never waits for them.
fn warm_search() {
    if WARMING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        crate::app_search::warm();
        let _ = crate::gamer::library();
        WARMED.store(true, Ordering::SeqCst);
        WARMING.store(false, Ordering::SeqCst);
        post(WM_APP_WAKE);
    });
}
/// The volume to apply (f32 bits); a worker applies the latest one.
static VOLUME_TARGET: AtomicU32 = AtomicU32::new(u32::MAX);
static VOLUME_BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
pub enum SearchAction {
    OpenPath(String),
    Window(i64),
    Power(&'static str),
    Url(String),
    WindowsSearch(String),
    Copy(String),
    PlaytestNote(String),
}

#[derive(Clone)]
pub struct SearchItem {
    pub title: String,
    pub hint: &'static str,
    pub icon: Option<String>,
    pub svg: Option<&'static str>,
    pub action: SearchAction,
    pub confirm: Option<&'static str>,
}

const COMMANDS: [(&[&str], &str, &str, &str, Option<&str>); 19] = [
    (&["music", "musique", "lyrics", "paroles"], "Music", "music", "music", None),
    (&["tasks", "todo", "to-do", "tâches", "taches"], "Tasks", "tasks", "tasks", None),
    (&["goals", "goal", "objectifs", "objectif", "resolutions", "this year"], "Goals", "goals", "goal", None),
    (&["code", "python", "learn to code", "coding", "programming", "programmer", "coder"], "Code: learn Python", "code", "code", None),
    (&["games", "jeux", "library", "steam"], "Games", "games", "gamepad", None),
    (&["see-through", "see through", "transparent", "transparence", "transparent window"], "See-through window (the one behind)", "seethrough", "eye-off", None),
    (&["notifications", "notification center", "notifs", "notifications centre"], "Notification center", "notifications", "bell", None),
    (&["playtest", "play test"], "Start or end a playtest", "playtest", "note", None),
    (&["wallpaper", "next wallpaper", "fond d'écran"], "Next wallpaper", "wallpaper", "desktop", None),
    (&["clip", "save clip", "replay"], "Save a clip of the last moments", "clip", "camera", None),
    (&["ruler", "measure", "règle"], "Screen ruler", "ruler", "edit", None),
    (&["settings", "preferences", "paramètres", "réglages"], "Desktop Hub settings", "settings", "settings", None),
    (&["update", "check for updates", "mise à jour"], "Check for updates", "update", "refresh", None),
    (&["record", "screen record", "record screen", "enregistrer"], "Record the screen", "record", "camera", None),
    (&["lock", "verrouiller"], "Lock", "lock", "lock", None),
    (&["sleep", "veille"], "Sleep", "sleep", "moon", None),
    (&["restart", "reboot", "redémarrer"], "Restart", "restart", "restart", Some("Press again to restart")),
    (&["shut down", "shutdown", "power off", "éteindre"], "Shut down", "shutdown", "power", Some("Press again to shut down")),
    (&["sign out", "log out", "déconnexion"], "Sign out", "signout", "power", Some("Press again to sign out")),
];

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    } else {
        s.to_string()
    }
}

fn looks_like_url(q: &str) -> bool {
    if q.contains(' ') || !q.contains('.') {
        return false;
    }
    let host = q.trim_start_matches("https://").trim_start_matches("http://");
    let host = host.split('/').next().unwrap_or("");
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ':'))
        && parts.last().is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
}

fn encode_query(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Bar {
    pub(super) fn chips(&self) -> super::super::style::Chips {
        self.prefs.chips
    }

    /// Lays out the optional chips from `x`; returns where the next item starts.
    pub(super) fn layout_chips(&mut self, mut x: f32, r: &mut Rects) -> f32 {
        let m = self.m;
        let c = self.chips();
        let wide = m.unit * 2.0 + m.gap;
        let put = |x: &mut f32, w: f32| {
            let rr = rect(*x, m.pad, w, m.tile);
            *x += w + m.gap;
            Some(rr)
        };
        r.search = if c.search { put(&mut x, wide) } else { None };
        r.calendar = if c.calendar { put(&mut x, wide) } else { None };
        let value_w = |gfx: &mut Gfx, text: &str| (16.0 + 6.0 + gfx.text_width(text, m.font, 600) + 20.0).max(m.tile + 10.0);
        r.system = if c.system {
            let w = value_w(&mut self.gfx, "100%");
            put(&mut x, w)
        } else {
            None
        };
        r.volume = if c.volume {
            let w = value_w(&mut self.gfx, "100%");
            put(&mut x, w)
        } else {
            None
        };
        r.tray = if c.tray && !self.tray.is_empty() { put(&mut x, 40.0) } else { None };
        r.keyboard = match (c.keyboard, self.layouts.as_ref().and_then(|l| l.current.as_ref())) {
            (true, Some(cur)) => {
                let w = value_w(&mut self.gfx, &cur.short.clone());
                put(&mut x, w)
            }
            _ => None,
        };
        // live chips: an icon and the value, sized to fit
        r.live = self
            .live_vals
            .clone()
            .iter()
            .map(|(_, text)| {
                let w = 10.0 + 16.0 + 6.0 + self.gfx.text_width(text, m.font_small + 0.5, 600) + 12.0;
                put(&mut x, w).unwrap()
            })
            .collect();
        r.status = if c.status {
            // Wi-Fi and sound icons, plus the battery with its percentage when there is one.
            let mut w = 12.0 + 17.0 + 10.0 + 17.0 + 12.0;
            if let Some(pct) = self.battery.0 {
                w += 10.0 + 22.0 + 5.0 + self.gfx.text_width(&format!("{}%", pct.round()), m.font_small, 600);
            }
            put(&mut x, w)
        } else {
            None
        };
        x
    }

    pub(super) fn hit_chips(&self, x: f32, y: f32) -> Option<Hit> {
        let r = &self.rects;
        for (hit, rr) in [
            (Hit::Search, r.search),
            (Hit::Calendar, r.calendar),
            (Hit::System, r.system),
            (Hit::Volume, r.volume),
            (Hit::Tray, r.tray),
            (Hit::Keyboard, r.keyboard),
            (Hit::Status, r.status),
        ] {
            if rr.is_some_and(|rr| inside(&rr, x, y)) {
                return Some(hit);
            }
        }
        if let Some(i) = r.live.iter().position(|rr| inside(rr, x, y)) {
            return Some(Hit::Live(i));
        }
        None
    }

    fn chip_back(&mut self, dc: &ID2D1DeviceContext, r: D2D_RECT_F, hit: Hit, open: bool) {
        let th = self.th;
        let hover = self.mix(hit).max(if open { 1.0 } else { 0.0 });
        let chip = rounded(r, self.m.tile_r);
        unsafe {
            if let Some(b) = self.gfx.solid(col(th.card)) {
                dc.FillRoundedRectangle(&chip, &b);
            }
            if hover > 0.01 {
                if let Some(b) = self.gfx.solid(with_alpha(th.card_hover, hover)) {
                    dc.FillRoundedRectangle(&chip, &b);
                }
            }
            if let Some(b) = self.gfx.solid(with_alpha(th.edge, th.edge.3 * 0.5)) {
                dc.DrawRoundedRectangle(&chip, &b, 1.0, None);
            }
        }
    }

    fn popover_is(&self, kind: Kind) -> bool {
        self.popover.as_ref().is_some_and(|p| p.kind == kind && p.closing.is_none())
    }

    /// An app chip's icon: the app's own icon when Windows has one, else its colour and initial.
    fn app_icon(&mut self, dc: &ID2D1DeviceContext, key: &str, x: f32, y: f32, size: f32) {
        use crate::native_desk::widgets::appwidgets as aw;
        let area = rect(x, y, size, size);
        if let Some(uri) = aw::chip_icon_uri(key) {
            let cache = format!("chip:{key}:{}", uri.len());
            let bmp = match self.start_icons.get(&cache) {
                Some(done) => done.clone(),
                None => {
                    let bmp = data_uri_bytes(&uri).and_then(|bytes| self.gfx.decode(&bytes));
                    self.start_icons.insert(cache, bmp.clone());
                    bmp
                }
            };
            if let Some(bmp) = bmp {
                Gfx::draw_bitmap(dc, &bmp, area, 1.0, None);
                return;
            }
        }
        let Some((color, glyph, ink, spotify)) = aw::chip_mark(key) else { return };
        if spotify {
            self.gfx.svg(dc, aw::SPOTIFY_SVG, x, y, size, size);
            return;
        }
        if let Some(b) = self.gfx.solid(col(color)) {
            unsafe { dc.FillRoundedRectangle(&rounded(area, size * 0.26), &b) };
        }
        self.text_in(dc, glyph, area, size * 0.6, 750, true, ink);
    }

    fn text_in(&mut self, dc: &ID2D1DeviceContext, s: &str, area: D2D_RECT_F, size: f32, weight: u32, center: bool, color: Rgba) {
        if let Some(b) = self.gfx.solid(col(color)) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text(dc, s, area, size, weight, center, &brush);
        }
    }

    pub(super) fn paint_chips(&mut self, dc: &ID2D1DeviceContext) {
        let th = self.th;
        let (m, t) = (self.m, self.m.tile);
        if let Some(r) = self.rects.search {
            let open = self.popover_is(Kind::Search);
            self.chip_back(dc, r, Hit::Search, open);
            self.gfx.icon(dc, "search", r.left + 10.0, r.top + (t - 16.0) / 2.0, 16.0, with_alpha_rgba(th.text, 0.6));
            let query = self.popover.as_ref().filter(|p| p.kind == Kind::Search).map(|p| p.input.clone()).unwrap_or_default();
            let (label, color) = if query.is_empty() { ("Search or open".to_string(), th.muted) } else { (query, th.text) };
            self.text_in(dc, &label, D2D_RECT_F { left: r.left + 34.0, right: r.right - 10.0, ..r }, m.font, 400, false, color);
        }
        if let Some(r) = self.rects.calendar {
            let open = self.popover_is(Kind::Calendar);
            self.chip_back(dc, r, Hit::Calendar, open);
            let today = chrono::Local::now().date_naive();
            let badge = rect(r.left + 6.0, r.top + (t - t * 0.8) / 2.0, t * 0.8, t * 0.8);
            if let Some(b) = self.gfx.solid(col(th.card_hover)) {
                unsafe { dc.FillRoundedRectangle(&rounded(badge, t * 0.24), &b) };
            }
            let bh = badge.bottom - badge.top;
            let wk = today.format("%a").to_string().to_uppercase();
            self.text_in(dc, &wk, D2D_RECT_F { top: badge.top + 1.0, bottom: badge.top + bh * 0.4, ..badge }, (bh * 0.28).max(7.0), 700, true, (255, 69, 58, 1.0));
            self.text_in(dc, &today.format("%-d").to_string(), D2D_RECT_F { top: badge.top + bh * 0.3, bottom: badge.bottom, ..badge }, bh * 0.5, 700, true, th.text);
            let next = events_upcoming(&self.events, today, 1).into_iter().next();
            let left = badge.right + 8.0;
            let (title, sub, soon) = match next {
                Some((day, title)) => {
                    let rel = relative_day_label(day, today);
                    (title, format!("{} · {rel}", day.format("%a %-d %b")), rel == "Today")
                }
                None => ("No events".to_string(), today.format("%a %-d %b").to_string(), false),
            };
            self.text_in(dc, &title, D2D_RECT_F { left, top: r.top + t * 0.07, right: r.right - 8.0, bottom: r.top + t * 0.55 }, m.font, 600, false, th.text);
            let sub_color = if soon { (255, 69, 58, 1.0) } else { th.muted };
            self.text_in(dc, &sub, D2D_RECT_F { left, top: r.top + t * 0.5, right: r.right - 8.0, bottom: r.top + t * 0.87 }, m.font_small, 400, false, sub_color);
        }
        if let Some(r) = self.rects.system {
            let open = self.popover_is(Kind::System);
            self.chip_back(dc, r, Hit::System, open);
            self.gfx.icon(dc, "chip", r.left + 10.0, r.top + (t - 16.0) / 2.0, 16.0, th.accent);
            let pct = self.stats.as_ref().map(|s| format!("{}%", s.cpu_pct.round())).unwrap_or_else(|| "–".into());
            self.text_in(dc, &pct, D2D_RECT_F { left: r.left + 32.0, right: r.right - 8.0, ..r }, m.font, 600, false, th.text);
        }
        if let Some(r) = self.rects.volume {
            let open = self.popover_is(Kind::Volume);
            self.chip_back(dc, r, Hit::Volume, open);
            let (level, muted) = self.volume.unwrap_or((0.0, false));
            let ink = if muted { (255, 69, 58, 1.0) } else { th.text };
            self.gfx.icon(dc, if muted { "mute" } else { "volume" }, r.left + 10.0, r.top + (t - 17.0) / 2.0, 17.0, ink);
            let text = if self.volume.is_some() { format!("{}%", (level * 100.0).round()) } else { "–".into() };
            self.text_in(dc, &text, D2D_RECT_F { left: r.left + 33.0, right: r.right - 8.0, ..r }, m.font_small, 600, false, th.text);
        }
        if let Some(r) = self.rects.tray {
            let open = self.popover_is(Kind::Tray);
            self.chip_back(dc, r, Hit::Tray, open);
            let lift = 1.0 * self.mix(Hit::Tray);
            self.gfx.icon(dc, "chevron-up", r.left + 11.0, r.top + (t - 17.0) / 2.0 - lift, 17.0, th.muted);
        }
        if let Some(r) = self.rects.status {
            let open = self.popover_is(Kind::Quick);
            self.chip_back(dc, r, Hit::Status, open);
            let lift = self.mix(Hit::Status);
            let y = r.top + (t - 17.0) / 2.0 - lift;
            let mut x = r.left + 12.0;
            // Network: Wi-Fi by strength, a cable for Ethernet, crossed out when offline.
            let net = self.net.clone().unwrap_or_default();
            if !net.connected {
                self.gfx.icon(dc, "wifi-off", x, y, 17.0, with_alpha_rgba(th.text, 0.55));
            } else if !net.wifi {
                self.gfx.icon(dc, "ethernet", x, y, 17.0, th.text);
            } else {
                let name = match net.bars {
                    0..=1 => "wifi-1",
                    2..=3 => "wifi-2",
                    _ => "wifi",
                };
                if name != "wifi" {
                    self.gfx.icon(dc, "wifi", x, y, 17.0, with_alpha_rgba(th.text, 0.25));
                }
                let ink = if net.internet { th.text } else { (255, 179, 64, 1.0) };
                self.gfx.icon(dc, name, x, y, 17.0, ink);
            }
            x += 17.0 + 10.0;
            let (_, muted) = self.volume.unwrap_or((0.0, false));
            let ink = if muted { (255, 69, 58, 1.0) } else { th.text };
            self.gfx.icon(dc, if muted { "mute" } else { "volume" }, x, y, 17.0, ink);
            x += 17.0 + 10.0;
            if let (Some(pct), _, charging) = self.battery {
                let body = rect(x, r.top + (t - 11.0) / 2.0 - lift, 20.0, 11.0);
                let edge = with_alpha_rgba(th.text, 0.8);
                if let Some(b) = self.gfx.solid(col(edge)) {
                    unsafe {
                        dc.DrawRoundedRectangle(&rounded(body, 3.0), &b, 1.2, None);
                        dc.FillRoundedRectangle(&rounded(rect(body.right + 0.8, body.top + 3.0, 1.8, 5.0), 0.9), &b);
                    }
                }
                let fill = if charging == Some(true) { (48, 209, 88, 1.0) } else if pct <= 20.0 { (255, 69, 58, 1.0) } else { th.text };
                let fw = (body.right - body.left - 3.0) * (pct / 100.0).clamp(0.06, 1.0);
                if let Some(b) = self.gfx.solid(col(fill)) {
                    unsafe { dc.FillRoundedRectangle(&rounded(rect(body.left + 1.5, body.top + 1.5, fw, 8.0), 1.6), &b) };
                }
                let text = format!("{}%", pct.round());
                self.text_in(dc, &text, D2D_RECT_F { left: body.right + 5.0, right: r.right - 6.0, ..r }, m.font_small, 600, false, th.text);
            }
        }
        for (i, r) in self.rects.live.clone().into_iter().enumerate() {
            let Some((icon, text)) = self.live_vals.get(i).cloned() else { continue };
            self.chip_back(dc, r, Hit::Live(i), false);
            let lift = self.mix(Hit::Live(i));
            if let Some(key) = icon.strip_prefix("app:") {
                self.app_icon(dc, key, r.left + 10.0, r.top + (t - 16.0) / 2.0 - lift, 16.0);
            } else {
                self.gfx.icon(dc, icon, r.left + 10.0, r.top + (t - 16.0) / 2.0 - lift, 16.0, with_alpha_rgba(th.text, 0.75));
            }
            self.text_in(dc, &text, D2D_RECT_F { left: r.left + 32.0, right: r.right - 6.0, ..r }, m.font_small + 0.5, 600, false, th.text);
        }
        if let Some(r) = self.rects.keyboard {
            let open = self.popover_is(Kind::Keyboard);
            self.chip_back(dc, r, Hit::Keyboard, open);
            self.gfx.icon(dc, "keyboard", r.left + 10.0, r.top + (t - 15.0) / 2.0, 15.0, th.muted);
            let short = self.layouts.as_ref().and_then(|l| l.current.as_ref()).map(|c| c.short.clone()).unwrap_or_default();
            self.text_in(dc, &short, D2D_RECT_F { left: r.left + 31.0, right: r.right - 8.0, ..r }, m.font, 600, false, th.text);
        }
    }

    /// A chip was clicked: open (or close) its popover.
    pub(super) fn click_chip(&mut self, hit: Hit) {
        let r = &self.rects;
        let (kind, anchor, rows) = match hit {
            Hit::Search => (Kind::Search, r.search, 0),
            Hit::Calendar => (Kind::Calendar, r.calendar, 0),
            Hit::System => (Kind::System, r.system, self.stats.as_ref().map(Popover::system_rows).unwrap_or(1)),
            Hit::Volume => (Kind::Volume, r.volume, self.outputs.len()),
            Hit::Tray => (Kind::Tray, r.tray, self.tray.len()),
            Hit::Keyboard => (Kind::Keyboard, r.keyboard, self.layouts.as_ref().map(|l| l.layouts.len()).unwrap_or(1)),
            Hit::Status => (Kind::Quick, r.status, self.quick_rows()),
            _ => return,
        };
        if kind == Kind::Quick && !self.popover_is(kind) {
            self.refresh_quick();
        }
        if matches!(kind, Kind::Quick | Kind::Volume) && !self.popover_is(kind) {
            refresh_outputs(0);
        }
        let Some(anchor) = anchor else { return };
        if self.popover_is(kind) {
            self.close_popover();
            return;
        }
        if self.open_popover(kind, anchor, rows) && kind == Kind::Search {
            self.search_changed();
            self.take_keyboard();
        }
    }

    /// Alt+Space or a hot corner: the search, big in the middle of the screen.
    pub(super) fn open_spotlight(&mut self) {
        if self.popover.as_ref().is_some_and(|p| p.kind == Kind::Search && p.spot) {
            self.close_popover();
            return;
        }
        // anchored anywhere: it moves to the middle right away
        let anchor = self.rects.search.unwrap_or(D2D_RECT_F { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 });
        if self.open_popover(Kind::Search, anchor, 0) {
            if let Some(p) = self.popover.as_mut() {
                p.make_spot();
            }
            self.search_changed();
            self.take_keyboard();
        }
    }

    /// The clipboard history's shortcut: Spotlight, already on "clip ".
    pub(super) fn open_clipboard_history(&mut self) {
        self.open_spotlight();
        if let Some(p) = self.popover.as_mut() {
            if p.kind == Kind::Search {
                p.input = "clip ".into();
            }
        }
        self.search_changed();
    }

    /// The island's Momo button: a box to ask Momo something or jot a note for him.
    pub(super) fn open_momo_box(&mut self) {
        self.open_spotlight();
        if let Some(p) = self.popover.as_mut() {
            p.momo = true;
        }
    }

    /// Enter in Momo's box: "note: …" goes to his notebook, anything else is a question.
    fn send_to_momo(&mut self) {
        let text = self.popover.as_ref().map(|p| p.input.trim().to_string()).unwrap_or_default();
        self.close_popover();
        if text.is_empty() {
            return;
        }
        let lower = text.to_lowercase();
        // "memory": his memory page (his notes and your chat, to edit)
        if matches!(lower.trim_end_matches(['?', '.', '!']), "memory" | "my notes" | "what do you remember" | "notes") {
            crate::momo_link::send("memory");
            return;
        }
        let note = ["note:", "note ", "n:", "remember:", "remind me"].iter().find(|w| lower.starts_with(*w));
        let (event, line, said) = match note {
            Some(w) if w.ends_with(':') => ("note", text[w.len()..].trim().to_string(), "Writing it down…"),
            Some(_) => ("note", text.clone(), "Writing it down…"),
            None => ("ask", text.clone(), "Thinking…"),
        };
        crate::momo_link::send_json(serde_json::json!({ "event": event, "text": line }));
        crate::native_bar::momo_toast("Momo", said);
    }

    /// Recomputes the live chips' values (once a second); re-lays the bar out when a
    /// value's width changes.
    pub(super) fn refresh_live(&mut self) {
        let ids = self.prefs.live.clone();
        if ids.is_empty() && self.live_vals.is_empty() {
            return;
        }
        let wants_weather = ids.iter().any(|id| id.starts_with("weather."));
        crate::native_bar::live::refresh_weather(&self.prefs.live_city, wants_weather);
        let media_pos = self.media.as_ref().and_then(|m| m.position_ms).map(|p| p as f32);
        let ctx = crate::native_bar::live::LiveCtx {
            stats: self.stats.as_ref(),
            battery: self.battery,
            net: self.net.as_ref(),
            volume: self.volume,
            media: self.media.as_ref(),
            media_pos,
        };
        let vals: Vec<(&'static str, String)> = ids.iter().filter_map(|id| crate::native_bar::live::value(id, &ctx)).collect();
        // keep the ids of what is shown, for clicks
        self.live_ids = ids.iter().filter(|id| crate::native_bar::live::value(id, &ctx).is_some()).cloned().collect();
        if vals != self.live_vals {
            let relayout = vals.len() != self.live_vals.len()
                || vals.iter().zip(&self.live_vals).any(|(a, b)| a.1.chars().count() != b.1.chars().count());
            self.live_vals = vals;
            if relayout {
                self.layout();
            }
            self.moving = true;
        }
    }

    /// A live chip was clicked: open the popover it belongs with.
    pub(super) fn click_live(&mut self, i: usize) {
        let Some(id) = self.live_ids.get(i).cloned() else { return };
        if let Some(key) = id.strip_prefix("app.") {
            crate::native_desk::widgets::appwidgets::chip_click(key);
            return;
        }
        let Some(anchor) = self.rects.live.get(i).copied() else { return };
        let kind = match crate::native_bar::live::opens(&id) {
            "system" => Kind::System,
            "clock" => Kind::Clock,
            "music" if self.media.is_some() => Kind::Music,
            "quick" => {
                if !self.popover_is(Kind::Quick) {
                    self.refresh_quick();
                }
                Kind::Quick
            }
            _ => return,
        };
        let rows = match kind {
            Kind::System => self.stats.as_ref().map(Popover::system_rows).unwrap_or(1),
            Kind::Quick => self.quick_rows(),
            _ => 0,
        };
        if self.popover_is(kind) {
            self.close_popover();
        } else {
            self.open_popover(kind, anchor, rows);
        }
    }

    /// Opens (or closes) the taskbar settings card (right-click the bar).
    pub(super) fn open_settings(&mut self) {
        if self.popover_is(Kind::Settings) {
            self.close_popover();
            return;
        }
        // anchored at the right end of the bar, by the clock
        let w = self.rects.width;
        let anchor = rect(w - 200.0, 0.0, 200.0, self.m.h);
        self.settings_adding = false;
        if self.open_popover(Kind::Settings, anchor, 0) {
            if let Some(p) = self.popover.as_mut() {
                p.input = self.prefs.live_city.clone();
            }
        }
    }

    pub(super) fn settings_view(&self) -> crate::native_bar::imp::popover::SettingsView {
        use crate::native_bar::imp::popover::{SettingsView, SETTINGS_CHIPS, SETTINGS_TOGGLES};
        let c = &self.prefs.chips;
        let chips = SETTINGS_CHIPS
            .iter()
            .map(|(k, _)| match *k {
                "clock" => self.prefs.clock,
                "music" => c.music,
                "tray" => c.tray,
                "search" => c.search,
                "calendar" => c.calendar,
                "system" => c.system,
                "volume" => c.volume,
                "keyboard" => c.keyboard,
                _ => c.status,
            })
            .collect();
        let raw = setting(&self.app, "dock_bar_prefs").and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok()).unwrap_or_default();
        // "startup" is whether the Startup shortcut is really there
        let toggles = SETTINGS_TOGGLES
            .iter()
            .map(|(k, _, _)| if *k == "startup" { crate::autostart::is_on() } else { raw.get(*k).and_then(|v| v.as_bool()).unwrap_or(true) })
            .collect();
        let catalog: Vec<(String, String, String)> = crate::native_bar::live::catalog().into_iter().map(|c| (c.id, c.label, c.group.to_string())).collect();
        let live = self
            .prefs
            .live
            .iter()
            .map(|id| (id.clone(), catalog.iter().find(|c| &c.0 == id).map(|c| c.1.clone()).unwrap_or_else(|| id.clone())))
            .collect();
        SettingsView {
            theme: self.prefs.theme.clone(),
            start: self.prefs.start_color.clone(),
            island: self.prefs.island.clone(),
            corners: self.prefs.corners.clone(),
            size: self.prefs.size.clone(),
            chips,
            always: !self.prefs.auto_hide,
            toggles,
            live,
            catalog,
            city: self.prefs.live_city.clone(),
            adding: self.settings_adding,
            removed: self.removed_list().into_iter().map(|p| super::dragout::removed_name(&p)).collect(),
        }
    }

    /// The removed apps' shortcut paths, in a steady order.
    pub(super) fn removed_list(&self) -> Vec<String> {
        let mut v: Vec<String> = self.removed.iter().cloned().collect();
        v.sort();
        v
    }

    /// Changes the saved taskbar settings and applies them.
    fn edit_prefs(&mut self, f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>)) {
        let mut v = setting(&self.app, "dock_bar_prefs")
            .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        f(&mut v);
        if let Some(db) = self.app.try_state::<crate::db::DbState>() {
            let _ = crate::db::set_setting(&db.lock(), "dock_bar_prefs", &serde_json::Value::Object(v).to_string());
        }
        self.reload_settings();
        self.moving = true;
    }

    pub(super) fn settings_action(&mut self, action: Action) {
        use crate::native_bar::imp::popover::{SETTINGS_CHIPS, SETTINGS_SIZES, SETTINGS_STARTS, SETTINGS_THEMES, SETTINGS_TOGGLES};
        use serde_json::Value;
        match action {
            Action::SetTheme(i) => {
                if let Some((id, _, _)) = SETTINGS_THEMES.get(i) {
                    self.edit_prefs(|m| {
                        m.insert("theme".into(), Value::String((*id).into()));
                    });
                }
            }
            Action::SetIsland(i) => {
                if let Some((id, _, _)) = crate::native_bar::imp::popover::SETTINGS_ISLANDS.get(i) {
                    self.edit_prefs(|m| {
                        m.insert("island".into(), Value::String((*id).into()));
                    });
                    if let Some(isl) = self.island.as_mut() {
                        isl.busy = true;
                    }
                }
            }
            Action::CycleCorner(i) => {
                use crate::native_bar::imp::popover::SETTINGS_CORNERS;
                let mut corners = self.prefs.corners.clone();
                if let Some(c) = corners.get_mut(i as usize) {
                    let at = SETTINGS_CORNERS.iter().position(|(k, _)| k == c).unwrap_or(0);
                    *c = SETTINGS_CORNERS[(at + 1) % SETTINGS_CORNERS.len()].0.to_string();
                }
                self.edit_prefs(|m| {
                    m.insert("corners".into(), Value::Array(corners.iter().map(|c| Value::String(c.clone())).collect()));
                });
            }
            Action::SetStart(i) => {
                if let Some((id, _, _)) = SETTINGS_STARTS.get(i) {
                    self.edit_prefs(|m| {
                        m.insert("startColor".into(), Value::String((*id).into()));
                    });
                }
            }
            Action::SetSize(i) => {
                if let Some((id, _)) = SETTINGS_SIZES.get(i as usize) {
                    self.edit_prefs(|m| {
                        m.insert("size".into(), Value::String((*id).into()));
                    });
                }
            }
            Action::SetAlways(on) => {
                if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                    let _ = crate::db::set_setting(&db.lock(), "dock_always", if on { "1" } else { "0" });
                }
                self.reload_settings();
            }
            Action::ToggleChip(i) => {
                let view = self.settings_view();
                if let Some((key, _)) = SETTINGS_CHIPS.get(i as usize) {
                    let now = view.chips.get(i as usize).copied().unwrap_or(false);
                    self.edit_prefs(|m| {
                        let chips = m.entry("chips").or_insert_with(|| serde_json::json!({}));
                        if let Some(c) = chips.as_object_mut() {
                            c.insert((*key).into(), Value::Bool(!now));
                        }
                    });
                }
            }
            Action::ToggleOpt(i) => {
                let view = self.settings_view();
                if let Some((key, _, _)) = SETTINGS_TOGGLES.get(i as usize) {
                    let now = view.toggles.get(i as usize).copied().unwrap_or(true);
                    if *key == "startup" {
                        let ok = crate::autostart::set(!now);
                        if !ok {
                            crate::native_bar::notch_toast("Couldn't change that", "Start with Windows", "settings");
                        }
                        self.moving = true;
                        return;
                    }
                    self.edit_prefs(|m| {
                        m.insert((*key).into(), Value::Bool(!now));
                    });
                }
            }
            Action::LiveMove(i, right) => {
                let mut live = self.prefs.live.clone();
                let j = if right { i + 1 } else { i.wrapping_sub(1) };
                if j < live.len() {
                    live.swap(i, j);
                    self.edit_prefs(|m| {
                        m.insert("live".into(), serde_json::json!(live));
                    });
                }
            }
            Action::LiveRemove(i) => {
                let mut live = self.prefs.live.clone();
                if i < live.len() {
                    live.remove(i);
                    self.edit_prefs(|m| {
                        m.insert("live".into(), serde_json::json!(live));
                    });
                }
            }
            Action::LiveAdd(i) => {
                let catalog = crate::native_bar::live::catalog();
                if let Some(c) = catalog.get(i) {
                    let mut live = self.prefs.live.clone();
                    if let Some(pos) = live.iter().position(|x| *x == c.id) {
                        live.remove(pos);
                    } else if live.len() < 24 {
                        live.push(c.id.clone());
                    }
                    self.edit_prefs(|m| {
                        m.insert("live".into(), serde_json::json!(live));
                    });
                }
            }
            Action::LiveAdding => {
                self.settings_adding = !self.settings_adding;
                self.moving = true;
            }
            Action::RestoreApp(i) => {
                if let Some(path) = self.removed_list().get(i).cloned() {
                    self.removed.remove(&path);
                    self.save_removed();
                    // the app list is read again on the next data tick (about a second)
                    self.moving = true;
                }
            }
            _ => {}
        }
    }

    /// Opens (or closes) the Start menu: typing goes straight to its search; the app list
    /// is (re)read in the background each time, so new installs show up.
    pub(super) fn open_start(&mut self) {
        if self.popover_is(Kind::Start) {
            self.close_popover();
            return;
        }
        if self.open_popover(Kind::Start, self.rects.start, 0) {
            self.search_changed();
            self.take_keyboard();
        }
        // read the app list again at most once a minute (new installs), never on every open
        let stale = self.start_read.map_or(true, |t| t.elapsed() > Duration::from_secs(60));
        if !self.start_loading && stale {
            self.start_loading = true;
            self.start_read = Some(Instant::now());
            std::thread::spawn(|| {
                let apps = crate::desktop_icons::list_installed_apps();
                let with_icons: Vec<_> = apps
                    .into_iter()
                    .map(|a| {
                        let icon = crate::desktop_icons::app_icon_uri(&a.path);
                        (a, icon)
                    })
                    .collect();
                // (icons are only decoded for apps not seen before: see take_start_apps)
                if let Ok(mut slot) = START_IN.lock() {
                    *slot = Some(with_icons);
                }
                post(WM_APP_WAKE);
            });
        }
    }

    /// The Start menu's apps arrived: decode their icons once and sort them into folders.
    pub(super) fn take_start_apps(&mut self) {
        let Some(list) = START_IN.lock().ok().and_then(|mut s| s.take()) else { return };
        self.start_loading = false;
        const ORDER: [(&str, &str); 9] = [
            ("games", "Games"),
            ("browsers", "Browsers"),
            ("dev", "Dev tools"),
            ("social", "Social"),
            ("media", "Media"),
            ("creative", "Creative"),
            ("office", "Office"),
            ("utilities", "Utilities"),
            ("other", "Other"),
        ];
        let mut apps = Vec::with_capacity(list.len());
        let mut tiles: Vec<(String, StartTile)> = Vec::with_capacity(list.len());
        for (i, (app, icon)) in list.into_iter().enumerate() {
            // decode only icons not seen before (the list is re-read now and then)
            let bmp = match self.start_icons.get(&app.path) {
                Some(done) => done.clone(),
                None => {
                    let bmp = icon.as_deref().and_then(|uri| data_uri_bytes(uri)).and_then(|bytes| self.gfx.decode(&bytes));
                    self.start_icons.insert(app.path.clone(), bmp.clone());
                    bmp
                }
            };
            tiles.push((app.category.clone(), StartTile { name: app.name.clone(), bmp, index: i }));
            apps.push(app);
        }
        tiles.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()));
        let mut groups: Vec<StartGroup> = ORDER.iter().map(|(_, name)| StartGroup { name, apps: Vec::new() }).collect();
        for (cat, tile) in tiles {
            let g = ORDER.iter().position(|(c, _)| *c == cat).unwrap_or(ORDER.len() - 1);
            groups[g].apps.push(tile);
        }
        groups.retain(|g| !g.apps.is_empty());
        self.start_apps = apps;
        self.start_groups = groups;
        self.moving = true;
    }

    /// Gives the open popover the keyboard (for its text field).
    pub(super) fn take_keyboard(&mut self) {
        let Some(p) = self.popover.as_mut() else { return };
        unsafe {
            let fg = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid != std::process::id() {
                self.focus_return = fg.0 as isize;
            }
            let _ = SetForegroundWindow(p.hwnd);
            let _ = SetFocus(Some(p.hwnd));
        }
        p.input_focus = true;
        p.touch_caret();
        self.moving = true;
    }

    /// Hands the keyboard back to the app that had it before a text field took it.
    pub(super) fn return_keyboard(&mut self) {
        let back = std::mem::replace(&mut self.focus_return, 0);
        if back == 0 {
            return;
        }
        unsafe {
            let fg = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == std::process::id() {
                let _ = SetForegroundWindow(HWND(back as *mut _));
            }
        }
    }

    // —— Search ——

    /// Makes the list for what is typed.
    fn search_items(&self) -> Vec<SearchItem> {
        let q = self.popover.as_ref().filter(|p| matches!(p.kind, Kind::Search | Kind::Start) && !p.momo).map(|p| p.input.trim().to_string()).unwrap_or_default();
        if q.is_empty() {
            return Vec::new();
        }
        let lower = q.to_lowercase();
        let mut out = Vec::new();
        // "pt …": a playtest note
        if let Some(note) = q.strip_prefix("pt ").or_else(|| q.strip_prefix("PT ")).filter(|n| !n.trim().is_empty()) {
            out.push(SearchItem { title: format!("Playtest note: {}", shorten(note.trim(), 50)), hint: "Playtest", icon: None, svg: Some("note"), action: SearchAction::PlaytestNote(note.trim().to_string()), confirm: None });
        }
        // "clip": what you copied lately; pick one to copy it again (`clip word` filters)
        if lower == "clip" || lower == "clipboard" || lower.starts_with("clip ") || lower.starts_with("clipboard ") {
            let filter = lower.split_once(' ').map(|(_, f)| f.trim().to_string()).unwrap_or_default();
            let all = crate::notch_panel::clipboard_history();
            if all.is_empty() {
                out.push(SearchItem { title: "Nothing copied yet".into(), hint: "Clipboard", icon: None, svg: Some("copy"), action: SearchAction::Copy(String::new()), confirm: None });
            }
            for text in all.into_iter().filter(|t| filter.is_empty() || t.to_lowercase().contains(&filter)).take(12) {
                let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                out.push(SearchItem { title: shorten(&one_line, 70), hint: "Copy again", icon: None, svg: Some("copy"), action: SearchAction::Copy(text), confirm: None });
            }
            return out;
        }
        if let Some(value) = crate::native_bar::calc::calculate(&q) {
            out.push(SearchItem { title: format!("= {value}"), hint: "Copy", icon: None, svg: Some("sparkle"), action: SearchAction::Copy(value), confirm: None });
        }
        // apps and installed games together, the best name first (an app before a game of that name)
        let mut named: Vec<(u32, SearchItem)> = self
            .search_hits
            .iter()
            .map(|h| (crate::app_search::score(&h.name.to_lowercase(), &lower).unwrap_or(9), SearchItem { title: h.name.clone(), hint: "App", icon: h.icon.clone(), svg: None, action: SearchAction::OpenPath(h.path.clone()), confirm: None }))
            .collect();
        if lower.chars().count() >= 2 {
            for (rank, name, store, launch) in crate::gamer::find(&lower) {
                if !named.iter().any(|(_, i)| i.title.eq_ignore_ascii_case(&name)) {
                    named.push((rank, SearchItem { title: name, hint: store, icon: None, svg: Some("chip"), action: SearchAction::Url(launch), confirm: None }));
                }
            }
        }
        named.sort_by_key(|(rank, _)| *rank);
        out.extend(named.into_iter().map(|(_, i)| i));
        'apps: for app in &self.apps {
            for (hwnd, title) in app.hwnds.iter().zip(&app.titles) {
                if out.len() > 14 {
                    break 'apps;
                }
                if title.to_lowercase().contains(&lower) {
                    out.push(SearchItem { title: shorten(title, 60), hint: "Window", icon: app.icon.clone(), svg: None, action: SearchAction::Window(*hwnd), confirm: None });
                }
            }
        }
        if lower.chars().count() >= 2 {
            for (words, title, action, svg, confirm) in COMMANDS {
                if words.iter().any(|w| w.starts_with(&lower)) {
                    out.push(SearchItem { title: title.into(), hint: "System", icon: None, svg: Some(svg), action: SearchAction::Power(action), confirm });
                }
            }
        }
        if looks_like_url(&q) {
            let url = if q.starts_with("http://") || q.starts_with("https://") { q.clone() } else { format!("https://{q}") };
            out.push(SearchItem { title: format!("Open {}", shorten(&q, 40)), hint: "Website", icon: None, svg: Some("search"), action: SearchAction::Url(url), confirm: None });
        }
        // (the last two rows always have their place)
        out.truncate(SEARCH_MAX - 2);
        out.push(SearchItem {
            title: format!("Search Windows for “{}”", shorten(&q, 32)),
            hint: "Windows",
            icon: None,
            svg: Some("search"),
            action: SearchAction::WindowsSearch(q.clone()),
            confirm: None,
        });
        out.push(SearchItem {
            title: format!("Search the web for “{}”", shorten(&q, 32)),
            hint: "Web",
            icon: None,
            svg: Some("search"),
            action: SearchAction::Url(format!("https://www.bing.com/search?q={}", encode_query(&q))),
            confirm: None,
        });
        out
    }

    /// The search text changed (or the field just opened): list what is known at once, then
    /// let a worker thread look again (new apps, icons).
    fn search_changed(&mut self) {
        self.search_selected = 0;
        self.search_armed = None;
        self.search_enter = false;
        self.search_mouse = mouse_at();
        self.search_seq += 1;
        let seq = self.search_seq;
        SEARCH_LATEST.store(seq, Ordering::SeqCst);
        let q = self.popover.as_ref().filter(|p| !p.momo).map(|p| p.input.trim().to_string()).unwrap_or_default();
        self.search_hits.clear();
        self.search_waiting = false;
        if q.is_empty() {
            warm_search();
        } else {
            match crate::app_search::quick(&q) {
                Some(hits) => self.search_hits = hits,
                None => self.search_waiting = true,
            }
            std::thread::spawn(move || {
                // Let a fast typist finish the word first.
                std::thread::sleep(Duration::from_millis(70));
                if SEARCH_LATEST.load(Ordering::SeqCst) != seq {
                    return;
                }
                let hits = crate::app_search::search_now(&q);
                if let Ok(mut slot) = SEARCH_IN.lock() {
                    // (never over the answer to a newer text)
                    if slot.as_ref().is_none_or(|(have, _)| *have <= seq) {
                        *slot = Some((seq, hits));
                    }
                }
                post(WM_APP_WAKE);
            });
        }
        self.list_search();
    }

    pub(super) fn take_search_results(&mut self) {
        let warmed = WARMED.swap(false, Ordering::SeqCst);
        let fresh = SEARCH_IN.lock().ok().and_then(|mut s| s.take()).filter(|(seq, _)| *seq == self.search_seq);
        if fresh.is_none() && !warmed {
            return;
        }
        let answered = fresh.is_some();
        if let Some((_, hits)) = fresh {
            self.search_hits = hits;
            self.search_waiting = false;
        }
        self.list_search();
        // Enter came before the apps did: now it opens the first one
        if answered && std::mem::take(&mut self.search_enter) && self.popover.as_ref().is_some_and(|p| p.closing.is_none()) {
            self.run_search(0);
        }
    }

    /// Makes the list again; what was chosen stays chosen, wherever it went.
    fn list_search(&mut self) {
        let chosen = self.search_list.get(self.search_selected).filter(|_| self.search_selected > 0 || self.search_armed.is_some()).map(|i| (i.title.clone(), i.hint));
        self.search_list = self.search_items();
        if let Some((title, hint)) = chosen {
            let at = self.search_list.iter().position(|i| i.title == title && i.hint == hint);
            self.search_armed = self.search_armed.and(at);
            self.search_selected = at.unwrap_or(0);
        }
        let rows = self.search_list.len();
        if let Some(p) = self.popover.as_mut() {
            if p.kind == Kind::Search {
                p.set_rows(rows);
            }
        }
        self.moving = true;
    }

    pub(super) fn search_rows(&mut self) -> Vec<SearchRow> {
        let items = std::mem::take(&mut self.search_list);
        let armed = self.search_armed;
        let rows = items
            .iter()
            .enumerate()
            .map(|(i, it)| SearchRow {
                bitmap: it.icon.as_deref().and_then(|uri| self.icon_bitmap(uri)),
                svg: it.svg,
                armed: (armed == Some(i)).then(|| it.confirm.unwrap_or("").to_string()).filter(|s| !s.is_empty()),
                title: it.title.clone(),
                hint: it.hint.to_string(),
            })
            .collect();
        self.search_list = items;
        rows
    }

    pub(super) fn run_search(&mut self, index: usize) {
        let Some(item) = self.search_list.get(index).cloned() else { return };
        if item.confirm.is_some() && self.search_armed != Some(index) {
            self.search_armed = Some(index);
            self.search_selected = index;
            self.moving = true;
            return;
        }
        self.search_armed = None;
        let app = self.app.clone();
        let owner = self.hwnd.0 as isize;
        match item.action {
            SearchAction::OpenPath(path) => {
                crate::desktop_icons::open_app(&app, &path);
            }
            SearchAction::Window(hwnd) => {
                std::thread::spawn(move || {
                    let _ = crate::taskbar_apps::activate_dock_app(app, Some(hwnd), None);
                });
            }
            SearchAction::Power("record") => crate::screen_rec::toggle(),
            SearchAction::Power("update") => crate::updater::check_now(),
            SearchAction::Power("ruler") => crate::design::ruler(),
            SearchAction::Power("seethrough") => {
                // Spotlight closes first, so the app behind it is in front again
                self.close_popover();
                let app = self.app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(250));
                    crate::seethrough::cycle_foreground(&app);
                });
                return;
            }
            SearchAction::Power("notifications") => {
                self.close_popover();
                self.open_notifications();
                return;
            }
            SearchAction::Power("music") => crate::native_hub::open_music(&app),
            SearchAction::Power("tasks") => crate::native_hub::open_tasks(&app),
            SearchAction::Power("goals") => crate::native_hub::open_goals(&app),
            SearchAction::Power("code") => crate::native_hub::open_code(&app),
            SearchAction::Power("games") => crate::native_hub::open_games(&app),
            SearchAction::Power("clip") => crate::gamer::clip(),
            SearchAction::Power("playtest") => crate::devtools::playtest_toggle(),
            SearchAction::PlaytestNote(text) => crate::devtools::playtest_note(&text),
            SearchAction::Power("wallpaper") => {
                let app = app.clone();
                std::thread::spawn(move || {
                    if !crate::wallpaper::next(&app) {
                        crate::native_hub::open_page(&app, "settings");
                    }
                });
            }
            SearchAction::Power("settings") => crate::native_hub::open_page(&app, "settings"),
            SearchAction::Power(action) => {
                std::thread::spawn(move || {
                    let _ = crate::system_control::power_action(action.to_string());
                });
            }
            SearchAction::Url(url) => {
                if let Some(g) = crate::gamer::known(&url) {
                    crate::gamer::launch(&app, &g);
                    return;
                }
                let _ = app.opener().open_url(url, None::<&str>);
            }
            SearchAction::WindowsSearch(q) => {
                let _ = crate::network::open_system_search(app, Some(q));
            }
            SearchAction::Copy(text) if text.is_empty() => {}
            SearchAction::Copy(text) => {
                std::thread::spawn(move || {
                    let _ = crate::shelf::copy_text_now(owner, &text);
                });
            }
        }
        self.focus_return = 0;
        self.close_popover();
    }

    /// Keys typed into a popover's text field.
    pub(super) fn popover_key(&mut self, msg: u32, wparam: WPARAM) {
        let Some(p) = self.popover.as_mut() else { return };
        if !p.input_focus {
            return;
        }
        let kind = p.kind;
        let mut changed = false;
        match msg {
            WM_CHAR => {
                let code = wparam.0 as u32;
                if code >= 0x20 && code != 0x7f {
                    if let Some(c) = char::from_u32(code) {
                        if p.input.chars().count() < 120 {
                            p.input.push(c);
                            changed = true;
                        }
                    }
                }
            }
            WM_KEYDOWN => {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                let vk = wparam.0 as u16;
                if vk == VK_BACK.0 {
                    if ctrl {
                        let trimmed = p.input.trim_end().to_string();
                        let cut = trimmed.rfind(' ').map(|i| i + 1).unwrap_or(0);
                        p.input.truncate(cut);
                    } else {
                        p.input.pop();
                    }
                    changed = true;
                } else if vk == VK_ESCAPE.0 {
                    // Start: Esc clears the search, then closes an open folder, then the menu
                    if kind == Kind::Start {
                        if let Some(p) = self.popover.as_mut() {
                            if !p.input.is_empty() {
                                p.input.clear();
                                self.search_changed();
                                return;
                            }
                            if p.folder.is_some() {
                                p.set_folder(None);
                                self.moving = true;
                                return;
                            }
                        }
                    }
                    self.close_popover();
                    return;
                } else if vk == VK_RETURN.0 {
                    match kind {
                        Kind::Search if self.popover.as_ref().is_some_and(|p| p.momo) => self.send_to_momo(),
                        Kind::Search | Kind::Start => {
                            let i = self.search_selected;
                            // the apps are still being looked for: wait for them, not a web search
                            if self.search_waiting && self.search_list.get(i).is_some_and(|it| matches!(it.action, SearchAction::WindowsSearch(_))) {
                                self.search_enter = true;
                            } else {
                                self.run_search(i);
                            }
                        }
                        Kind::Calendar => self.add_event(),
                        _ => {}
                    }
                    return;
                } else if vk == VK_DOWN.0 && matches!(kind, Kind::Search | Kind::Start) {
                    let n = self.search_list.len();
                    self.search_mouse = mouse_at();
                    self.search_enter = false;
                    self.search_selected = (self.search_selected + 1).min(n.saturating_sub(1));
                    self.search_armed = None;
                } else if vk == VK_UP.0 && matches!(kind, Kind::Search | Kind::Start) {
                    self.search_mouse = mouse_at();
                    self.search_selected = self.search_selected.saturating_sub(1);
                    self.search_armed = None;
                } else if ctrl && vk == u16::from(b'V') {
                    if let Some(text) = crate::shelf::clipboard_text() {
                        let line: String = text.lines().next().unwrap_or("").chars().take(120).collect();
                        if let Some(p) = self.popover.as_mut() {
                            let room = 120usize.saturating_sub(p.input.chars().count());
                            p.input.extend(line.chars().filter(|c| !c.is_control()).take(room));
                        }
                        changed = true;
                    }
                }
            }
            _ => {}
        }
        if let Some(p) = self.popover.as_mut() {
            p.touch_caret();
        }
        self.moving = true;
        if changed && matches!(kind, Kind::Search | Kind::Start) {
            self.search_changed();
        }
        if changed && kind == Kind::Settings {
            let city = self.popover.as_ref().map(|p| p.input.clone()).unwrap_or_default();
            self.edit_prefs(|m| {
                m.insert("liveCity".into(), serde_json::Value::String(city));
            });
        }
    }

    // —— Calendar ——

    fn add_event(&mut self) {
        let Some(p) = self.popover.as_mut() else { return };
        let title = p.input.trim().to_string();
        if title.is_empty() {
            return;
        }
        let day = p.cal_day.format("%Y-%m-%d").to_string();
        p.input.clear();
        let (app, slot) = (self.app.clone(), self.data.clone());
        std::thread::spawn(move || {
            let _ = crate::commands::upsert_event(app.state(), None, "event".into(), title, day, false, 0, false);
            refresh_events(app, slot);
        });
        self.moving = true;
    }

    pub(super) fn calendar_action(&mut self, action: Action) {
        let Some(p) = self.popover.as_mut() else { return };
        let (y, m) = p.cal_month;
        match action {
            Action::CalPrev => p.cal_month = if m == 1 { (y - 1, 12) } else { (y, m - 1) },
            Action::CalNext => p.cal_month = if m == 12 { (y + 1, 1) } else { (y, m + 1) },
            Action::CalToday => {
                use chrono::Datelike;
                let today = chrono::Local::now().date_naive();
                p.cal_month = (today.year(), today.month());
                p.cal_day = today;
            }
            Action::CalDay(n) => {
                if let Some(day) = chrono::NaiveDate::from_num_days_from_ce_opt(n) {
                    use chrono::Datelike;
                    p.cal_day = day;
                    p.cal_month = (day.year(), day.month());
                }
            }
            _ => {}
        }
        self.moving = true;
    }

    // —— Volume ——

    /// Sets the master volume now on screen, and on a worker (the latest value wins).
    pub(super) fn set_volume(&mut self, level: f32) {
        let level = level.clamp(0.0, 1.0);
        let muted = self.volume.map(|v| v.1).unwrap_or(false) && level <= 0.0;
        self.volume = Some((level, muted));
        self.moving = true;
        VOLUME_TARGET.store(level.to_bits(), Ordering::SeqCst);
        if VOLUME_BUSY.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            loop {
                let bits = VOLUME_TARGET.swap(u32::MAX, Ordering::SeqCst);
                if bits == u32::MAX {
                    break;
                }
                let _ = crate::system_control::set_master_volume(f32::from_bits(bits));
            }
            VOLUME_BUSY.store(false, Ordering::SeqCst);
        });
    }

    pub(super) fn toggle_mute(&mut self) {
        let (level, muted) = self.volume.unwrap_or((0.0, false));
        self.volume = Some((level, !muted));
        self.moving = true;
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let _ = crate::system_control::set_mute(!muted);
        });
    }

    pub(super) fn wheel_volume(&mut self, delta: i16) {
        let now = Instant::now();
        let step = if now.duration_since(self.last_wheel) < Duration::from_millis(60) { 0.04 } else { 0.02 };
        self.last_wheel = now;
        let level = self.volume.map(|v| v.0).unwrap_or(0.5);
        self.set_volume(level + if delta > 0 { step } else { -step });
    }

    /// Dragging a slider (sound, or brightness in Quick settings): `px` in popover window pixels.
    pub(super) fn drag_volume(&mut self, px: i32, py: i32) {
        let Some(p) = self.popover.as_ref() else { return };
        let (x, _) = p.to_card(px, py);
        if p.pressed.and_then(|i| p.action(i)) == Some(Action::BrightnessSlider) {
            let track = p.quick_track(1);
            let level = ((x - track.left) / (track.right - track.left)).clamp(0.0, 1.0);
            self.set_brightness((level * 100.0).round() as u8);
            return;
        }
        let track = p.volume_track();
        let level = (x - track.left) / (track.right - track.left);
        self.set_volume(level);
    }

    // —— Quick settings ——

    /// What the Quick settings card shows (bit 0 brightness, bit 1 battery): its height.
    pub(super) fn quick_rows(&self) -> usize {
        let bt = self.outputs.iter().filter(|o| o.bluetooth).count() + self.bt_others.len();
        let bt_on = self.conn.as_ref().is_some_and(|c| c.bluetooth.available && c.bluetooth.enabled);
        let wifi = self.wifi_listed().len().min(5);
        usize::from(self.brightness.is_some()) | (usize::from(self.battery.0.is_some()) << 1) | (usize::from(bt_on) << 2) | (wifi << 4) | (bt << 8)
    }

    /// (testing) What a click on those cards also reads.
    pub(super) fn probe_outputs(&mut self) {
        refresh_outputs(0);
    }

    /// New outputs and Bluetooth devices arrived: the open card grows or shrinks to fit.
    pub(super) fn take_outputs(&mut self) {
        let Some((outs, others)) = OUTPUTS_IN.lock().ok().and_then(|mut s| s.take()) else { return };
        self.outputs = outs;
        self.bt_others = others;
        let rows = match self.popover.as_ref().map(|p| p.kind) {
            Some(Kind::Volume) => Some(self.outputs.len()),
            Some(Kind::Quick) => Some(self.quick_rows()),
            _ => None,
        };
        if let (Some(rows), Some(p)) = (rows, self.popover.as_mut()) {
            p.set_rows(rows);
        }
        self.moving = true;
    }

    /// A click on an output: play there, or connect it; or disconnect it.
    pub(super) fn output_action(&mut self, i: usize, disconnect: bool) {
        let Some(o) = self.outputs.get(i).cloned() else { return };
        std::thread::spawn(move || {
            let ok = if disconnect {
                crate::audio_out::bt_connect(&o.id, false)
            } else if o.active {
                crate::audio_out::set_default(&o.id)
            } else {
                // connecting takes a few seconds; Windows usually plays there once it's on
                crate::audio_out::bt_connect(&o.id, true)
            };
            let (title, body) = match (disconnect, o.active, ok) {
                (true, _, true) => ("Disconnected", o.name.clone()),
                (false, true, true) => ("Sound output", o.name.clone()),
                (false, false, true) => ("Connecting…", o.name.clone()),
                _ => ("Couldn't do that", format!("{} didn't answer", o.name)),
            };
            crate::native_bar::notch_toast(title, &body, if o.bluetooth { "headphones" } else { "volume" });
        });
        // read again as it settles
        refresh_outputs(600);
        refresh_outputs(4000);
    }

    /// Reads the connections and brightness on a worker (both go through slower
    /// Windows tools, so only while the card is open, never on the bar's tick).
    pub(super) fn refresh_quick(&mut self) {
        let slot = self.data.clone();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let conn = crate::network::connectivity_snapshot();
            if let Ok(mut s) = slot.lock() {
                s.conn = Some(conn);
            }
            post(WM_APP_DATA);
            let bright = crate::system_control::brightness_now();
            if let Ok(mut s) = slot.lock() {
                s.brightness = Some(bright);
            }
            post(WM_APP_DATA);
        });
    }

    /// A tile was pressed: flip it now on screen, apply it on a worker, then read back.
    pub(super) fn quick_toggle(&mut self, index: usize) {
        let Some((id, _, _)) = QUICK_TILES.get(index).copied() else { return };
        let link = self.conn.as_ref().and_then(|c| c.links.iter().find(|l| l.id == id).cloned());
        let current = match id {
            "wifi" => self.conn.as_ref().map(|c| c.wifi_enabled || self.net.as_ref().is_some_and(|n| n.wifi)),
            "bluetooth" => self.conn.as_ref().filter(|c| c.bluetooth.available).map(|c| c.bluetooth.enabled),
            _ => link.as_ref().and_then(|l| l.enabled),
        };
        let toggleable = matches!(id, "wifi" | "bluetooth") || link.as_ref().is_some_and(|l| l.toggleable);
        if current.is_none() || !toggleable {
            // Not something Windows lets us switch from here: open its settings page.
            let app = self.app.clone();
            let id = id.to_string();
            self.close_popover();
            std::thread::spawn(move || {
                let _ = crate::network::open_connectivity_setting(app, id);
            });
            return;
        }
        let want = !current.unwrap_or(false);
        if let Some(c) = self.conn.as_mut() {
            match id {
                "wifi" => c.wifi_enabled = want,
                "bluetooth" => c.bluetooth.enabled = want,
                _ => {
                    if let Some(l) = c.links.iter_mut().find(|l| l.id == id) {
                        l.enabled = Some(want);
                    }
                }
            }
        }
        self.quick_busy |= 1 << index;
        self.moving = true;
        let slot = self.data.clone();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let result = crate::network::apply_connectivity_toggle(id, want);
            let conn = result.unwrap_or_else(|_| crate::network::connectivity_snapshot());
            if let Ok(mut s) = slot.lock() {
                s.conn = Some(conn);
                s.quick_done |= 1 << index;
            }
            post(WM_APP_DATA);
        });
    }

    /// Sets the brightness now on screen, and on a worker (the latest value wins).
    pub(super) fn set_brightness(&mut self, level: u8) {
        let level = level.clamp(1, 100);
        self.brightness = Some(level);
        self.moving = true;
        BRIGHT_TARGET.store(level as u32, Ordering::SeqCst);
        if BRIGHT_BUSY.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| {
            loop {
                let v = BRIGHT_TARGET.swap(u32::MAX, Ordering::SeqCst);
                if v == u32::MAX {
                    break;
                }
                let _ = crate::system_control::set_brightness_only(v as u8);
            }
            BRIGHT_BUSY.store(false, Ordering::SeqCst);
        });
    }

    /// "Free up RAM" on a worker; the result comes back with the bar's data.
    pub(super) fn free_ram(&mut self) {
        if self.ram_busy {
            return;
        }
        self.ram_busy = true;
        self.moving = true;
        let slot = self.data.clone();
        std::thread::spawn(move || {
            let result = crate::memory::free_ram();
            if let Ok(mut s) = slot.lock() {
                s.ram = Some(result);
            }
            post(WM_APP_DATA);
        });
    }

    /// The Wi-Fi networks the Quick settings card lists (same rule as the card).
    fn wifi_listed(&self) -> Vec<crate::network::WifiNetwork> {
        let Some(conn) = self.conn.as_ref() else { return Vec::new() };
        let on = conn.wifi_enabled || self.net.as_ref().is_some_and(|n| n.wifi);
        if !on {
            return Vec::new();
        }
        conn.wifi.networks.iter().filter(|n| n.in_range || n.connected).take(5).cloned().collect()
    }

    /// A Wi-Fi network was picked: join it, or open Windows' page when it needs a password.
    pub(super) fn wifi_pick(&mut self, i: usize) {
        let Some(n) = self.wifi_listed().get(i).cloned() else { return };
        let app = self.app.clone();
        if n.connected {
            return;
        }
        if n.secured && !n.saved {
            // a new network with a password: Windows asks for it on its own page
            self.close_popover();
            std::thread::spawn(move || {
                let _ = crate::network::open_connectivity_setting(app, "wifi".into());
            });
            crate::native_bar::notch_toast("Type the password in Settings", &n.ssid, "wifi");
            return;
        }
        crate::native_bar::notch_toast("Connecting…", &n.ssid, "wifi");
        let slot = self.data.clone();
        std::thread::spawn(move || {
            let result = crate::network::connect_wifi(app.clone(), n.ssid.clone(), None);
            match result {
                Ok(()) => crate::native_bar::notch_toast("Connected", &n.ssid, "wifi"),
                Err(_) => {
                    // it didn't take: Windows' page shows why and lets you try again
                    crate::native_bar::notch_toast("Couldn't connect", &format!("{} · opening Wi-Fi settings", n.ssid), "wifi");
                    let _ = crate::network::open_connectivity_setting(app, "wifi".into());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let conn = crate::network::connectivity_snapshot();
            if let Ok(mut s) = slot.lock() {
                s.conn = Some(conn);
            }
            post(WM_APP_DATA);
        });
    }

    pub(super) fn open_bluetooth_settings(&mut self) {
        let app = self.app.clone();
        self.close_popover();
        std::thread::spawn(move || {
            let _ = crate::network::open_connectivity_setting(app, "bluetooth".into());
        });
    }

    pub(super) fn open_network_settings(&mut self) {
        let app = self.app.clone();
        self.close_popover();
        std::thread::spawn(move || {
            let _ = crate::network::open_connectivity_setting(app, "network".into());
        });
    }

    pub(super) fn start_drag(&mut self) {
        if let Some(p) = self.popover.as_mut() {
            p.dragging = true;
            unsafe {
                SetCapture(p.hwnd);
            }
        }
    }

    pub(super) fn end_drag(&mut self) -> bool {
        if let Some(p) = self.popover.as_mut() {
            if p.dragging {
                p.dragging = false;
                unsafe {
                    let _ = ReleaseCapture();
                }
                return true;
            }
        }
        false
    }

    // —— Keyboard and hidden icons ——

    pub(super) fn switch_layout(&mut self, id: i64) {
        self.close_popover();
        let slot = self.data.clone();
        std::thread::spawn(move || {
            let layouts = crate::keyboard::switch_now(Some(id));
            if let Ok(mut s) = slot.lock() {
                s.layouts = Some(layouts);
            }
            post(WM_APP_DATA);
        });
    }

    pub(super) fn click_tray(&mut self, index: usize) {
        self.close_popover();
        if let Some(icon) = self.tray.get(index) {
            let (toolbar, button) = (icon.toolbar_hwnd, icon.button_index);
            std::thread::spawn(move || {
                let _ = crate::taskbar_apps::click_tray_icon(toolbar, button);
            });
        }
    }

    pub(super) fn tray_tiles(&mut self) -> Vec<Tile> {
        let icons: Vec<(String, Option<String>)> = self.tray.iter().map(|t| (t.label.clone(), t.icon.clone())).collect();
        icons
            .into_iter()
            .map(|(label, uri)| Tile { bitmap: uri.as_deref().and_then(|u| self.icon_bitmap(u)), label })
            .collect()
    }
}

fn with_alpha_rgba(c: Rgba, a: f32) -> Rgba {
    (c.0, c.1, c.2, a)
}

/// Reads the events again and hands them to the bar.
pub fn refresh_events(app: AppHandle, slot: Arc<Mutex<Snapshot>>) {
    let events = crate::commands::list_events(app.state()).unwrap_or_default();
    if let Ok(mut s) = slot.lock() {
        s.events = Some(events);
    }
    post(WM_APP_DATA);
}

/// Outputs and other Bluetooth devices read on a worker.
static OUTPUTS_IN: std::sync::Mutex<Option<(Vec<crate::audio_out::Output>, Vec<crate::bluetooth::BtDevice>)>> = std::sync::Mutex::new(None);

/// Reads the sound outputs (and the non-sound Bluetooth devices) after `delay_ms`.
fn refresh_outputs(delay_ms: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay_ms));
        let outs = crate::audio_out::outputs();
        crate::bluetooth::start();
        let others: Vec<crate::bluetooth::BtDevice> = crate::bluetooth::devices().into_iter().filter(|d| d.kind != "audio").collect();
        if let Ok(mut slot) = OUTPUTS_IN.lock() {
            *slot = Some((outs, others));
        }
        post(WM_APP_WAKE);
    });
}
