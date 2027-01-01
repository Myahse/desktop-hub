//! The optional chips' popovers: search, calendar, system monitor, sound, keyboard
//! layout and hidden icons. Same card, same motion as the other native popovers.

use super::{fade, Action, Ctx, Gfx, Kind, Popover, PAD, QUICK_TILE_H, SEARCH_MAX};
use super::super::super::gfx::{rect, rgba, rounded};
use chrono::{Datelike, Duration as Days, NaiveDate};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1DeviceContext, D2D1_ELLIPSE};
use windows_numerics::Vector2;

/// One search result as the popover lists it.
pub struct SearchRow {
    pub title: String,
    pub hint: String,
    pub bitmap: Option<ID2D1Bitmap1>,
    pub svg: Option<&'static str>,
    /// Shown instead of the title while the row waits for a second press.
    pub armed: Option<String>,
}

/// An icon in a grid (hidden tray icons).
pub struct Tile {
    pub label: String,
    pub bitmap: Option<ID2D1Bitmap1>,
}

/// The Quick settings tiles: (setting id, label, icon).
pub const QUICK_TILES: [(&str, &str, &str); 6] = [
    ("wifi", "Wi-Fi", "wifi"),
    ("bluetooth", "Bluetooth", "bluetooth"),
    ("airplane", "Airplane", "airplane"),
    ("hotspot", "Hotspot", "hotspot"),
    ("vpn", "VPN", "vpn"),
    ("nearby", "Nearby", "nearby"),
];

/// Whether a tile is on (None: not known yet or not available) and its one-line detail.
pub fn quick_state(id: &str, ctx: &Ctx) -> (Option<bool>, String) {
    let Some(conn) = ctx.conn else {
        if id == "wifi" {
            let n = ctx.net.as_ref();
            return (n.map(|n| n.wifi), n.and_then(|n| n.ssid.clone()).unwrap_or_else(|| "…".into()));
        }
        return (None, "…".into());
    };
    match id {
        "wifi" => {
            // A live Wi-Fi connection wins over the radio state the slower reader reports.
            let on = conn.wifi_enabled || ctx.net.as_ref().is_some_and(|n| n.wifi);
            let detail = if !on {
                "Off".into()
            } else {
                conn.wifi.current.ssid.clone().or_else(|| ctx.net.as_ref().and_then(|n| n.ssid.clone())).unwrap_or_else(|| "Not connected".into())
            };
            (Some(on), detail)
        }
        "bluetooth" => {
            let bt = &conn.bluetooth;
            if !bt.available {
                return (None, "Unavailable".into());
            }
            let connected: Vec<&str> = bt.devices.iter().filter(|d| d.connected).map(|d| d.name.as_str()).collect();
            let detail = if !bt.enabled {
                "Off".into()
            } else if let Some(first) = connected.first() {
                if connected.len() > 1 { format!("{first} +{}", connected.len() - 1) } else { first.to_string() }
            } else {
                "On".into()
            };
            (Some(bt.enabled), detail)
        }
        other => match conn.links.iter().find(|l| l.id == other) {
            Some(link) => (link.enabled, link.detail.clone().unwrap_or_else(|| if link.enabled == Some(true) { "On".into() } else { "Off".into() })),
            None => (None, "Unavailable".into()),
        },
    }
}

/// The Wi-Fi networks Quick settings lists: in range, the one in use first, at most five
/// (none while Wi-Fi is off).
pub fn quick_networks<'a>(ctx: &'a Ctx) -> Vec<&'a crate::network::WifiNetwork> {
    let Some(conn) = ctx.conn else { return Vec::new() };
    let on = conn.wifi_enabled || ctx.net.as_ref().is_some_and(|n| n.wifi);
    if !on {
        return Vec::new();
    }
    conn.wifi.networks.iter().filter(|n| n.in_range || n.connected).take(5).collect()
}

fn days(d: NaiveDate) -> i32 {
    d.num_days_from_ce()
}

/// Events of `day`, annual ones included.
pub fn events_on<'a>(events: &'a [crate::models::EventItem], day: NaiveDate) -> Vec<&'a crate::models::EventItem> {
    events
        .iter()
        .filter(|e| {
            let Ok(on) = NaiveDate::parse_from_str(e.occurs_on.get(..10).unwrap_or(""), "%Y-%m-%d") else {
                return false;
            };
            if e.annual {
                on.month() == day.month() && on.day() == day.day()
            } else {
                on == day
            }
        })
        .collect()
}

/// When an event next happens, from `from` on; annual events come back each year.
pub fn next_occurrence(e: &crate::models::EventItem, from: NaiveDate) -> Option<NaiveDate> {
    let on = NaiveDate::parse_from_str(e.occurs_on.get(..10)?, "%Y-%m-%d").ok()?;
    if !e.annual {
        return (on >= from).then_some(on);
    }
    let this_year = NaiveDate::from_ymd_opt(from.year(), on.month(), on.day())
        .or_else(|| NaiveDate::from_ymd_opt(from.year(), 3, 1))?;
    if this_year >= from {
        Some(this_year)
    } else {
        NaiveDate::from_ymd_opt(from.year() + 1, on.month(), on.day()).or_else(|| NaiveDate::from_ymd_opt(from.year() + 1, 3, 1))
    }
}

pub fn relative_day(day: NaiveDate, today: NaiveDate) -> String {
    match (day - today).num_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        n if (2..7).contains(&n) => format!("In {n} days"),
        _ => day.format("%-d %b").to_string(),
    }
}

/// Upcoming events (not done), soonest first.
pub fn upcoming(events: &[crate::models::EventItem], from: NaiveDate, limit: usize) -> Vec<(NaiveDate, &crate::models::EventItem)> {
    let mut list: Vec<_> = events
        .iter()
        .filter(|e| !e.done)
        .filter_map(|e| next_occurrence(e, from).map(|d| (d, e)))
        .collect();
    list.sort_by_key(|(d, _)| *d);
    list.truncate(limit);
    list
}

impl Popover {
    /// The text field: a rounded box with the text and a blinking caret.
    pub(super) fn paint_input(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, area: D2D_RECT_F, placeholder: &str, icon: Option<&'static str>) {
        let th = self.th;
        let focus = self.input_focus;
        Self::fill(gfx, dc, area, 12.0, self.veil(if focus { 0.09 } else { 0.06 }));
        if focus {
            if let Some(b) = gfx.solid(rgba(th.accent.0, th.accent.1, th.accent.2, 0.8)) {
                unsafe { dc.DrawRoundedRectangle(&rounded(area, 12.0), &b, 1.5, None) };
            }
        }
        let mut left = area.left + 12.0;
        if let Some(icon) = icon {
            let h = area.bottom - area.top;
            gfx.icon(dc, icon, left, area.top + (h - 18.0) / 2.0, 18.0, fade(th.text, 0.6));
            left += 26.0;
        }
        let text_area = D2D_RECT_F { left, right: area.right - 12.0, ..area };
        // longer than the field: show its end, where you type
        let room = text_area.right - left - 4.0;
        let mut shown = self.input.clone();
        if gfx.text_width(&shown, 13.0, 400) > room {
            let starts: Vec<usize> = self.input.char_indices().map(|(i, _)| i).collect();
            let cut = starts.partition_point(|&i| gfx.text_width(&self.input[i..], 13.0, 400) > room);
            shown = self.input[starts.get(cut).copied().unwrap_or(self.input.len())..].to_string();
        }
        if self.input.is_empty() {
            Self::text(gfx, dc, placeholder, text_area, 13.0, 400, false, fade(th.text, 0.5));
        } else {
            Self::text(gfx, dc, &shown, text_area, 13.0, 400, false, th.text);
        }
        if focus && (self.caret_since.elapsed().as_millis() / 530) % 2 == 0 {
            let w = if shown.is_empty() { 0.0 } else { gfx.text_width(&shown, 13.0, 400) };
            let x = (left + w + 1.0).min(text_area.right);
            let h = area.bottom - area.top;
            Self::fill(gfx, dc, rect(x, area.top + h * 0.25, 1.5, h * 0.5), 0.5, th.text);
        }
        self.controls.push((area, Action::Input));
    }

    /// Restarts the caret blink (after typing).
    pub fn touch_caret(&mut self) {
        self.caret_since = Instant::now();
    }

    // —— Search ——

    pub(super) fn paint_search(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let inner = self.w - 2.0 * PAD;
        let hint = if self.momo { "Ask Momo… “note: …” to jot down · “memory” to see his notes" } else { "Search apps, windows, sums, the web" };
        self.paint_input(gfx, dc, rect(PAD, PAD, inner, 40.0), hint, Some("search"));
        let mut y = PAD + 40.0 + 8.0;
        if ctx.search.is_empty() {
            Self::text(gfx, dc, "Type to find apps, open windows, a sum like 12*4, or a website.", rect(PAD + 4.0, y, inner - 8.0, 36.0), 12.0, 400, false, fade(self.th.text, 0.55));
            return;
        }
        for (i, row) in ctx.search.iter().take(SEARCH_MAX).enumerate() {
            let r = rect(PAD - 4.0, y, inner + 8.0, 34.0);
            let action = Action::SearchRun(i);
            let selected = ctx.selected == i;
            if row.armed.is_some() {
                Self::fill(gfx, dc, r, 10.0, (255, 69, 58, 0.9));
            } else if selected {
                Self::fill(gfx, dc, r, 10.0, fade(self.th.accent, 0.26));
            }
            let ink = if row.armed.is_some() { (255, 255, 255, 1.0) } else { self.th.text };
            match (&row.bitmap, row.svg) {
                (Some(bmp), _) => Gfx::draw_bitmap(dc, bmp, rect(r.left + 8.0, y + 8.0, 18.0, 18.0), 1.0, None),
                (None, Some(svg)) => gfx.icon(dc, svg, r.left + 8.0, y + 8.0, 18.0, fade(ink, 0.75)),
                _ => {}
            }
            let title = row.armed.as_deref().unwrap_or(&row.title);
            Self::text(gfx, dc, title, D2D_RECT_F { left: r.left + 36.0, top: y, right: r.right - 76.0, bottom: y + 34.0 }, 13.0, 500, false, ink);
            Self::text(gfx, dc, &row.hint, rect(r.right - 72.0, y, 64.0, 34.0), 11.0, 400, false, fade(ink, 0.45));
            self.controls.push((r, action));
            y += 36.0;
        }
    }

    // —— Calendar ——

    pub(super) fn paint_calendar(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let th = self.th;
        let today = chrono::Local::now().date_naive();
        let (year, month) = self.cal_month;
        let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else { return };
        // Month grid, weeks starting on Monday.
        let gx = PAD;
        let gw = 292.0;
        Self::text(gfx, dc, &first.format("%B %Y").to_string(), rect(gx, PAD, 150.0, 26.0), 14.0, 700, false, th.text);
        let mut nx = gx + gw - 26.0;
        for (action, label) in [(Action::CalNext, None), (Action::CalToday, Some("Today")), (Action::CalPrev, None)] {
            let w = if label.is_some() { 52.0 } else { 26.0 };
            if label.is_some() {
                nx -= 26.0;
            }
            let r = rect(nx, PAD, w, 26.0);
            Self::fill(gfx, dc, r, 8.0, self.veil(if self.is_hover(action) { 0.14 } else { 0.06 }));
            match label {
                Some(l) => Self::text(gfx, dc, l, r, 12.0, 600, true, th.text),
                None => gfx.icon(dc, if action == Action::CalNext { "chevron-right" } else { "chevron-left" }, r.left + 5.0, r.top + 5.0, 16.0, th.text),
            }
            self.controls.push((r, action));
            nx -= 30.0;
        }
        let cw = (gw - 6.0 * 3.0) / 7.0;
        let wy = PAD + 34.0;
        for (i, wd) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            Self::text(gfx, dc, wd, rect(gx + i as f32 * (cw + 3.0), wy, cw, 16.0), 10.0, 700, true, fade(th.text, 0.4));
        }
        let lead = first.weekday().num_days_from_monday() as i64;
        let start = first - Days::days(lead);
        for k in 0..42i64 {
            let day = start + Days::days(k);
            let (col, row) = ((k % 7) as f32, (k / 7) as f32);
            let r = rect(gx + col * (cw + 3.0), wy + 20.0 + row * 37.0, cw, 34.0);
            let action = Action::CalDay(days(day));
            let in_month = day.month() == month;
            let hover = self.is_hover(action);
            Self::fill(gfx, dc, r, 8.0, self.veil(if hover { 0.12 } else { 0.05 }));
            if day == self.cal_day {
                if let Some(b) = gfx.solid(rgba(59, 130, 246, 1.0)) {
                    unsafe { dc.DrawRoundedRectangle(&rounded(r, 8.0), &b, 1.5, None) };
                }
            }
            let ink = if day == today { (59, 130, 246, 1.0) } else if in_month { th.text } else { fade(th.text, 0.38) };
            Self::text(gfx, dc, &day.day().to_string(), r, 12.0, 600, true, ink);
            if !events_on(&ctx.events, day).is_empty() {
                let e = D2D1_ELLIPSE { point: Vector2 { X: r.right - 6.0, Y: r.top + 6.0 }, radiusX: 2.5, radiusY: 2.5 };
                if let Some(b) = gfx.solid(rgba(139, 92, 246, 1.0)) {
                    unsafe { dc.FillEllipse(&e, &b) };
                }
            }
            self.controls.push((r, action));
        }

        // Agenda: the selected day, quick add, then what's coming.
        let ax = gx + gw + 16.0;
        let aw = self.w - ax - PAD;
        let mut y = PAD;
        Self::text(gfx, dc, &self.cal_day.format("%A, %-d %B").to_string(), rect(ax, y, aw, 22.0), 13.0, 600, false, th.text);
        y += 26.0;
        let on_day = events_on(&ctx.events, self.cal_day);
        if on_day.is_empty() {
            Self::text(gfx, dc, "Nothing on this day.", rect(ax, y, aw, 20.0), 12.0, 400, false, fade(th.text, 0.55));
            y += 24.0;
        } else {
            for e in on_day.iter().take(3) {
                self.paint_event_row(gfx, dc, rect(ax, y, aw, 30.0), &e.title, &e.event_type, None);
                y += 34.0;
            }
        }
        self.paint_input(gfx, dc, rect(ax, y, aw, 32.0), "Add an event, then Enter", None);
        y += 32.0 + 16.0;
        Self::text(gfx, dc, "COMING UP", rect(ax, y, aw, 16.0), 11.0, 600, false, fade(th.text, 0.62));
        y += 22.0;
        let list = upcoming(&ctx.events, today, 4);
        if list.is_empty() {
            Self::text(gfx, dc, "No upcoming events.", rect(ax, y, aw, 20.0), 12.0, 400, false, fade(th.text, 0.55));
        }
        for (day, e) in list {
            if y + 30.0 > self.h - PAD {
                break;
            }
            self.paint_event_row(gfx, dc, rect(ax, y, aw, 30.0), &e.title, &e.event_type, Some(relative_day(day, today)));
            y += 34.0;
        }
    }

    fn paint_event_row(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, title: &str, kind: &str, when: Option<String>) {
        Self::fill(gfx, dc, r, 10.0, self.veil(0.05));
        let dot = match kind {
            "birthday" => (255, 159, 10, 1.0),
            "reminder" => (139, 92, 246, 1.0),
            _ => (59, 130, 246, 1.0),
        };
        let h = r.bottom - r.top;
        Self::fill(gfx, dc, rect(r.left + 9.0, r.top + h / 2.0 - 4.0, 8.0, 8.0), 3.0, dot);
        let right = if when.is_some() { r.right - 70.0 } else { r.right - 8.0 };
        Self::text(gfx, dc, title, D2D_RECT_F { left: r.left + 24.0, right, ..r }, 12.5, 600, false, self.th.text);
        if let Some(w) = when {
            Self::text(gfx, dc, &w, rect(r.right - 68.0, r.top, 62.0, h), 11.0, 500, false, fade(self.th.text, 0.6));
        }
    }

    // —— System monitor ——

    pub(super) fn paint_system(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let th = self.th;
        let inner = self.w - 2.0 * PAD;
        let Some(stats) = &ctx.stats else {
            Self::text(gfx, dc, "Reading the system…", rect(PAD, PAD, inner, 24.0), 12.0, 400, false, fade(th.text, 0.6));
            return;
        };
        Self::text(gfx, dc, "CPU", rect(PAD, PAD, 80.0, 16.0), 11.0, 600, false, fade(th.text, 0.62));
        Self::text(gfx, dc, &format!("{}%", stats.cpu_pct.round()), rect(PAD, PAD + 18.0, 120.0, 40.0), 28.0, 700, false, th.text);
        // Sparkline of recent CPU use.
        let (sx, sy, sw, sh) = (self.w - PAD - 200.0, PAD + 14.0, 200.0, 44.0);
        let hist = &ctx.cpu_history;
        if hist.len() >= 2 {
            let step = sw / 47.0;
            let offset = (48 - hist.len().min(48)) as f32 * step;
            let pts: Vec<(f32, f32)> = hist
                .iter()
                .rev()
                .take(48)
                .rev()
                .enumerate()
                .map(|(i, v)| (sx + offset + i as f32 * step, sy + sh - (v.min(100.0) / 100.0) * (sh - 2.0) - 1.0))
                .collect();
            let mut area = pts.clone();
            area.push((sx + sw, sy + sh));
            area.insert(0, (sx + offset, sy + sh));
            if let Some(b) = gfx.solid(rgba(th.accent.0, th.accent.1, th.accent.2, 0.18)) {
                let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
                gfx.fill_polygon(dc, &area, &brush);
            }
            gfx.stroke_path(dc, &pts, rgba(th.accent.0, th.accent.1, th.accent.2, 1.0), 1.6, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        }
        let gb = |b: u64| {
            let v = b as f64 / 1024f64.powi(3);
            if v >= 100.0 { format!("{v:.0} GB") } else { format!("{v:.1} GB") }
        };
        let mut y = PAD + 74.0;
        let mut meter = |p: &mut Popover, gfx: &mut Gfx, label: String, pct: Option<f32>, detail: Option<String>, charge: Option<bool>| {
            p.paint_meter(gfx, dc, rect(PAD, y, inner, 46.0), &label, pct, detail.as_deref(), charge);
            y += 50.0;
        };
        let ram = (stats.ram_total > 0).then(|| stats.ram_used as f32 / stats.ram_total as f32 * 100.0);
        meter(self, gfx, "Memory".into(), ram, Some(format!("{} of {}", gb(stats.ram_used), gb(stats.ram_total))), None);
        if stats.gpu_pct.is_some() || stats.gpu_name.is_some() {
            let detail = [stats.gpu_name.clone(), stats.gpu_temp_c.map(|t| format!("{}°C", t.round()))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            meter(self, gfx, "GPU".into(), stats.gpu_pct, Some(detail), None);
        }
        if let (Some(u), Some(t)) = (stats.vram_used, stats.vram_total.filter(|t| *t > 0)) {
            meter(self, gfx, "Video memory".into(), Some(u as f32 / t as f32 * 100.0), Some(format!("{} of {}", gb(u), gb(t))), None);
        }
        if let (Some(u), Some(t)) = (stats.disk_used, stats.disk_total.filter(|t| *t > 0)) {
            let label = stats.disk_label.as_ref().map(|l| format!("Disk {l}")).unwrap_or_else(|| "Disk".into());
            meter(self, gfx, label, Some(u as f32 / t as f32 * 100.0), Some(format!("{} of {}", gb(u), gb(t))), None);
        }
        if let Some(b) = stats.battery_pct {
            let label = if stats.battery_charging == Some(true) { "Battery · charging" } else { "Battery" };
            meter(self, gfx, label.into(), Some(b), None, Some(stats.battery_charging == Some(true)));
        }
        // Free up RAM, with what it did last time.
        let btn = rect(PAD, y + 4.0, 132.0, 34.0);
        let hover = self.is_hover(Action::FreeRam);
        let pressed = self.is_pressed(Action::FreeRam);
        let busy = ctx.ram_busy;
        Self::fill(gfx, dc, if pressed { rect(btn.left + 1.0, btn.top + 1.0, 130.0, 32.0) } else { btn }, 17.0, if busy { self.veil(0.1) } else { fade(th.accent, if hover { 1.0 } else { 0.88 }) });
        gfx.icon(dc, "sparkle", btn.left + 12.0, btn.top + 9.0, 16.0, (255, 255, 255, 1.0));
        Self::text(gfx, dc, if busy { "Freeing…" } else { "Free up RAM" }, rect(btn.left + 34.0, btn.top, 96.0, 34.0), 12.5, 600, false, (255, 255, 255, 1.0));
        self.controls.push((btn, Action::FreeRam));
        let note = ctx.ram_note.clone().unwrap_or_else(|| "Programs give back memory they aren't using.".into());
        Self::text(gfx, dc, &note, rect(btn.right + 10.0, btn.top, inner - 142.0, 34.0), 11.0, 500, false, fade(th.text, 0.65));
    }

    /// How many meters the system popover shows (its height depends on it).
    pub fn system_rows(stats: &crate::sysmon::SystemStats) -> usize {
        1 + usize::from(stats.gpu_pct.is_some() || stats.gpu_name.is_some())
            + usize::from(stats.vram_total.is_some_and(|t| t > 0))
            + usize::from(stats.disk_total.is_some_and(|t| t > 0))
            + usize::from(stats.battery_pct.is_some())
    }

    /// One labelled bar. `charge` is set for the battery (Some(charging)): there a
    /// full bar is good news, while for load a full bar is the warning.
    #[allow(clippy::too_many_arguments)]
    fn paint_meter(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, label: &str, pct: Option<f32>, detail: Option<&str>, charge: Option<bool>) {
        let th = self.th;
        let w = r.right - r.left;
        Self::text(gfx, dc, label, rect(r.left, r.top, w - 60.0, 18.0), 12.5, 600, false, th.text);
        let value = pct.map(|p| format!("{}%", p.round())).unwrap_or_else(|| "–".into());
        Self::text(gfx, dc, &value, rect(r.right - 56.0, r.top, 56.0, 18.0), 12.5, 600, false, th.text);
        let track = rect(r.left, r.top + 22.0, w, 6.0);
        Self::fill(gfx, dc, track, 3.0, th.track);
        if let Some(p) = pct {
            let p = (p / 100.0).clamp(0.0, 1.0);
            let color = match charge {
                Some(true) => (48, 209, 88, 1.0),
                Some(false) if p <= 0.2 => (255, 69, 58, 1.0),
                Some(false) => th.accent,
                None if p >= 0.9 => (255, 69, 58, 1.0),
                None if p >= 0.7 => (255, 179, 64, 1.0),
                None => th.accent,
            };
            Self::fill(gfx, dc, D2D_RECT_F { right: track.left + w * p, ..track }, 3.0, color);
        }
        if let Some(d) = detail {
            Self::text(gfx, dc, d, rect(r.left, r.top + 30.0, w, 16.0), 11.0, 400, false, fade(th.text, 0.6));
        }
    }

    // —— Sound ——

    /// The slider's track in card DIPs (for dragging).
    pub fn volume_track(&self) -> D2D_RECT_F {
        if self.kind == Kind::Quick {
            return self.quick_track(0);
        }
        rect(PAD + 44.0, PAD + 26.0 + 15.0, self.w - 2.0 * PAD - 44.0 - 50.0, 6.0)
    }

    /// A Quick settings slider's track: 0 sound, 1 brightness.
    pub fn quick_track(&self, which: usize) -> D2D_RECT_F {
        let y = PAD + 2.0 * QUICK_TILE_H + 8.0 + 16.0 + which as f32 * 44.0;
        rect(PAD + 46.0, y + 15.0, self.w - 2.0 * PAD - 46.0 - 58.0, 6.0)
    }

    fn paint_slider(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, track: D2D_RECT_F, level: f32, action: Action) {
        let th = self.th;
        let w = track.right - track.left;
        let level = level.clamp(0.0, 1.0);
        Self::fill(gfx, dc, track, 3.0, th.track);
        Self::fill(gfx, dc, D2D_RECT_F { right: track.left + w * level, ..track }, 3.0, th.accent);
        let knob = D2D1_ELLIPSE { point: Vector2 { X: track.left + w * level, Y: track.top + 3.0 }, radiusX: 8.0, radiusY: 8.0 };
        unsafe {
            if let Some(b) = gfx.solid(rgba(255, 255, 255, 1.0)) {
                dc.FillEllipse(&knob, &b);
            }
            if let Some(b) = gfx.solid(rgba(0, 0, 0, 0.25)) {
                dc.DrawEllipse(&knob, &b, 1.0, None);
            }
        }
        self.controls.push((rect(track.left - 8.0, track.top - 15.0, w + 16.0, 36.0), action));
        Self::text(gfx, dc, &format!("{}%", (level * 100.0).round()), rect(self.w - PAD - 44.0, track.top - 15.0, 44.0, 36.0), 13.0, 600, false, th.text);
    }

    // —— Quick settings ——

    pub(super) fn paint_quick(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let th = self.th;
        let inner = self.w - 2.0 * PAD;
        let gap = 8.0;
        let tw = (inner - 2.0 * gap) / 3.0;
        for (i, (id, label, icon)) in QUICK_TILES.iter().enumerate() {
            let (c, r) = ((i % 3) as f32, (i / 3) as f32);
            let area = rect(PAD + c * (tw + gap), PAD + r * (QUICK_TILE_H + gap), tw, QUICK_TILE_H);
            let (on, detail) = quick_state(id, ctx);
            let busy = ctx.quick_busy & (1 << i) != 0;
            let action = Action::QuickToggle(i);
            let hover = self.is_hover(action);
            let pressed = self.is_pressed(action);
            let fill = match on {
                Some(true) => fade(th.accent, if hover { 1.0 } else { 0.92 }),
                _ => self.veil(if hover { 0.16 } else { 0.1 }),
            };
            let area_draw = if pressed {
                rect(area.left + 2.0, area.top + 2.0, tw - 4.0, QUICK_TILE_H - 4.0)
            } else {
                area
            };
            Self::fill(gfx, dc, area_draw, 14.0, fill);
            let ink = if on == Some(true) { (255, 255, 255, 1.0) } else { fade(th.text, if on.is_none() { 0.5 } else { 0.9 }) };
            gfx.icon(dc, icon, area.left + 10.0, area.top + 9.0, 20.0, ink);
            Self::text(gfx, dc, label, rect(area.left + 10.0, area.top + 32.0, tw - 16.0, 16.0), 12.0, 600, false, ink);
            let sub = if busy { "…".to_string() } else { detail };
            Self::text(gfx, dc, &sub, rect(area.left + 10.0, area.top + 46.0, tw - 16.0, 14.0), 10.5, 400, false, fade(ink, 0.75));
            self.controls.push((area, action));
        }

        // Sound.
        let (level, muted) = ctx.volume.unwrap_or((0.0, false));
        let track = self.quick_track(0);
        let mute = rect(PAD, track.top - 15.0, 36.0, 36.0);
        let hover = self.is_hover(Action::VolumeMute);
        Self::fill(gfx, dc, mute, 18.0, if muted { (255, 69, 58, 0.9) } else { self.veil(if hover { 0.16 } else { 0.1 }) });
        gfx.icon(dc, if muted { "mute" } else { "volume" }, mute.left + 9.0, mute.top + 9.0, 18.0, if muted { (255, 255, 255, 1.0) } else { th.text });
        self.controls.push((mute, Action::VolumeMute));
        self.paint_slider(gfx, dc, track, level, Action::VolumeSlider);

        let mut y = track.top - 15.0 + 44.0;
        // Brightness, where the screen allows it.
        if let Some(b) = ctx.brightness {
            let track = self.quick_track(1);
            let badge = rect(PAD, track.top - 15.0, 36.0, 36.0);
            Self::fill(gfx, dc, badge, 18.0, self.veil(0.1));
            gfx.icon(dc, "sun", badge.left + 9.0, badge.top + 9.0, 18.0, th.text);
            self.paint_slider(gfx, dc, track, b as f32 / 100.0, Action::BrightnessSlider);
            y += 44.0;
        }

        // Battery.
        if let (Some(pct), _, charging) = ctx.battery {
            let r = rect(PAD, y, inner, 26.0);
            let body = rect(r.left + 2.0, r.top + 7.0, 26.0, 13.0);
            Self::stroke_round(gfx, dc, body, 3.5, fade(th.text, 0.8));
            Self::fill(gfx, dc, rect(body.right + 1.0, body.top + 4.0, 2.0, 5.0), 1.0, fade(th.text, 0.8));
            let color = if charging == Some(true) { (48, 209, 88, 1.0) } else if pct <= 20.0 { (255, 69, 58, 1.0) } else { th.text };
            Self::fill(gfx, dc, rect(body.left + 2.0, body.top + 2.0, (body.right - body.left - 4.0) * (pct / 100.0).clamp(0.05, 1.0), 9.0), 2.0, color);
            let left = ctx.battery.1.filter(|s| *s > 0 && charging != Some(true)).map(|s| {
                let (h, m) = (s / 3600, (s / 60) % 60);
                if h > 0 { format!(" · {h} h {m} min left") } else { format!(" · {m} min left") }
            });
            let text = format!("{}%{}{}", pct.round(), if charging == Some(true) { " · charging" } else { "" }, left.unwrap_or_default());
            Self::text(gfx, dc, &text, rect(r.left + 40.0, r.top, inner - 40.0, 26.0), 12.5, 500, false, th.text);
            y += 34.0;
        }

        // Wi-Fi: the networks in range, to join with a click (a new one with a password opens
        // Windows' Wi-Fi page to type it)
        let nets = quick_networks(ctx);
        if !nets.is_empty() {
            Self::text(gfx, dc, "WI-FI", rect(PAD, y + 2.0, 120.0, 16.0), 11.0, 600, false, fade(th.text, 0.62));
            y += 24.0;
            for (i, n) in nets.iter().enumerate() {
                let r = rect(PAD - 4.0, y, inner + 8.0, super::OUT_ROW - 4.0);
                let action = Action::WifiNet(i);
                if n.connected {
                    Self::fill(gfx, dc, r, 10.0, fade(th.accent, 0.22));
                } else if self.is_hover(action) {
                    Self::fill(gfx, dc, r, 10.0, self.veil(0.1));
                }
                let bars = match n.signal.unwrap_or(0) {
                    0..=35 => "wifi-1",
                    36..=65 => "wifi-2",
                    _ => "wifi",
                };
                if bars != "wifi" {
                    gfx.icon(dc, "wifi", r.left + 8.0, r.top + 8.0, 18.0, fade(th.text, 0.25));
                }
                gfx.icon(dc, bars, r.left + 8.0, r.top + 8.0, 18.0, th.text);
                let (tag, tag_c) = if n.connected {
                    ("Connected", th.accent)
                } else if n.saved {
                    ("Saved", fade(th.text, 0.6))
                } else if n.secured {
                    ("", fade(th.text, 0.6))
                } else {
                    ("Open", fade(th.text, 0.6))
                };
                let mut right = r.right - 8.0;
                if n.secured && !n.saved && !n.connected {
                    gfx.icon(dc, "lock", right - 16.0, r.top + 9.0, 15.0, fade(th.text, 0.6));
                    right -= 22.0;
                } else {
                    let tw = gfx.text_width(tag, 11.0, 600);
                    Self::text(gfx, dc, tag, rect(right - tw, r.top, tw + 2.0, super::OUT_ROW - 4.0), 11.0, 600, false, tag_c);
                    right -= tw + 8.0;
                }
                Self::text(gfx, dc, &n.ssid, rect(r.left + 34.0, r.top, right - r.left - 38.0, super::OUT_ROW - 4.0), 12.5, if n.connected { 700 } else { 500 }, false, th.text);
                self.controls.push((r, action));
                y += super::OUT_ROW;
            }
            y += 6.0;
        }

        // Bluetooth: earbuds and speakers to connect or switch to, and the other devices
        let bt_out: Vec<usize> = ctx.outputs.iter().enumerate().filter(|(_, o)| o.bluetooth).map(|(i, _)| i).collect();
        let bt_on = ctx.conn.is_some_and(|c| c.bluetooth.available && c.bluetooth.enabled);
        if !bt_out.is_empty() || !ctx.bt_others.is_empty() || bt_on {
            Self::text(gfx, dc, "BLUETOOTH", rect(PAD, y + 2.0, 120.0, 16.0), 11.0, 600, false, fade(th.text, 0.62));
            y += 24.0;
            for i in bt_out {
                self.paint_output_row(gfx, dc, ctx, i, y);
                y += super::OUT_ROW;
            }
            for d in ctx.bt_others {
                let r = rect(PAD - 4.0, y, inner + 8.0, super::OUT_ROW - 4.0);
                gfx.device(dc, d.look(), &d.name, false, r.left, r.top + (super::OUT_ROW - 4.0 - 28.0) / 2.0, 28.0, 1.0);
                let mut right = r.right - 8.0;
                if let Some(b) = d.battery {
                    let (words, w) = if d.charging { (format!("{b}% ⚡"), 54.0) } else { (format!("{b}%"), 40.0) };
                    Self::text(gfx, dc, &words, rect(right - w, r.top, w, super::OUT_ROW - 4.0), 11.5, 600, false, if b <= 20 { (255, 105, 97, 1.0) } else { fade(th.text, 0.8) });
                    right -= w + 4.0;
                }
                Self::text(gfx, dc, &d.name, rect(r.left + 34.0, r.top, right - r.left - 38.0, super::OUT_ROW - 4.0), 12.5, 500, false, th.text);
                // mice, keyboards…: Windows connects them; its page is a click away
                if self.is_hover(Action::BtSettings) {
                    Self::fill(gfx, dc, r, 10.0, self.veil(0.06));
                }
                self.controls.push((r, Action::BtSettings));
                y += super::OUT_ROW;
            }
            let link = rect(PAD - 4.0, y, inner + 8.0, 26.0);
            if self.is_hover(Action::BtSettings) {
                Self::fill(gfx, dc, link, 8.0, self.veil(0.1));
            }
            gfx.icon(dc, "plus", link.left + 6.0, link.top + 5.0, 16.0, fade(th.text, 0.7));
            Self::text(gfx, dc, "Bluetooth settings · Add a device", rect(link.left + 30.0, link.top, inner - 30.0, 26.0), 12.0, 500, false, fade(th.text, 0.75));
            self.controls.push((link, Action::BtSettings));
            y += 30.0 + 6.0;
        }

        // Settings link.
        let link = rect(PAD - 4.0, y, inner + 8.0, 26.0);
        if self.is_hover(Action::QuickSettings) {
            Self::fill(gfx, dc, link, 8.0, self.veil(0.1));
        }
        gfx.icon(dc, "settings", link.left + 6.0, link.top + 5.0, 16.0, fade(th.text, 0.7));
        let name = ctx.net.as_ref().and_then(|n| n.ssid.clone()).map(|s| format!("Network and internet settings · {s}")).unwrap_or_else(|| "Network and internet settings".into());
        Self::text(gfx, dc, &name, rect(link.left + 30.0, link.top, inner - 30.0, 26.0), 12.0, 500, false, fade(th.text, 0.75));
        self.controls.push((link, Action::QuickSettings));
    }

    fn stroke_round(gfx: &Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, radius: f32, color: (u8, u8, u8, f32)) {
        if let Some(b) = gfx.solid(rgba(color.0, color.1, color.2, color.3)) {
            unsafe { dc.DrawRoundedRectangle(&rounded(r, radius), &b, 1.2, None) };
        }
    }

    pub(super) fn paint_volume(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let th = self.th;
        let (level, muted) = ctx.volume.unwrap_or((0.0, false));
        Self::text(gfx, dc, "SOUND", rect(PAD, PAD, 100.0, 16.0), 11.0, 600, false, fade(th.text, 0.62));
        let row_y = PAD + 26.0;
        let mute = rect(PAD, row_y, 36.0, 36.0);
        let hover = self.is_hover(Action::VolumeMute);
        Self::fill(gfx, dc, mute, 18.0, if muted { (255, 69, 58, 0.9) } else { self.veil(if hover { 0.16 } else { 0.1 }) });
        gfx.icon(dc, if muted { "mute" } else { "volume" }, mute.left + 9.0, mute.top + 9.0, 18.0, if muted { (255, 255, 255, 1.0) } else { th.text });
        self.controls.push((mute, Action::VolumeMute));
        let track = self.volume_track();
        let w = track.right - track.left;
        Self::fill(gfx, dc, track, 3.0, th.track);
        Self::fill(gfx, dc, D2D_RECT_F { right: track.left + w * level, ..track }, 3.0, th.accent);
        let knob = D2D1_ELLIPSE { point: Vector2 { X: track.left + w * level, Y: track.top + 3.0 }, radiusX: 8.0, radiusY: 8.0 };
        unsafe {
            if let Some(b) = gfx.solid(rgba(255, 255, 255, 1.0)) {
                dc.FillEllipse(&knob, &b);
            }
            if let Some(b) = gfx.solid(rgba(0, 0, 0, 0.25)) {
                dc.DrawEllipse(&knob, &b, 1.0, None);
            }
        }
        // A tall hit area so the slider is easy to grab.
        self.controls.push((rect(track.left - 8.0, row_y, w + 16.0, 36.0), Action::VolumeSlider));
        Self::text(gfx, dc, &format!("{}%", (level * 100.0).round()), rect(self.w - PAD - 44.0, row_y, 44.0, 36.0), 13.0, 600, false, th.text);
        if ctx.outputs.is_empty() {
            Self::text(gfx, dc, "Scroll over the volume chip to change it without opening this.", rect(PAD, row_y + 46.0, self.w - 2.0 * PAD, 16.0), 11.0, 400, false, fade(th.text, 0.5));
            return;
        }
        Self::text(gfx, dc, "OUTPUT", rect(PAD, row_y + 46.0, 100.0, 16.0), 11.0, 600, false, fade(th.text, 0.62));
        let mut y = row_y + 46.0 + 22.0;
        for i in 0..ctx.outputs.len() {
            self.paint_output_row(gfx, dc, ctx, i, y);
            y += super::OUT_ROW;
        }
    }

    /// One place the sound can go: its icon, name, battery; lit when it's playing; "Connect"
    /// for Bluetooth earbuds that are paired but away; a small × to disconnect them.
    pub(super) fn paint_output_row(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx, i: usize, y: f32) {
        let th = self.th;
        let Some(o) = ctx.outputs.get(i) else { return };
        let inner = self.w - 2.0 * PAD;
        let r = rect(PAD - 4.0, y, inner + 8.0, super::OUT_ROW - 4.0);
        let action = Action::Output(i);
        let hover = self.is_hover(action);
        if o.default {
            Self::fill(gfx, dc, r, 10.0, fade(th.accent, 0.3));
        } else if hover {
            Self::fill(gfx, dc, r, 10.0, self.veil(0.12));
        }
        let ink = if o.active { th.text } else { fade(th.text, 0.55) };
        use crate::device_art::Look;
        // (headphones on a cable or a receiver have their picture too; the PC's own speakers don't)
        let known = crate::device_art::look(&o.name, "");
        if o.bluetooth || matches!(known, Look::SpaceBuds | Look::Headphones | Look::BoomPop | Look::BoomPopPro | Look::PodsMax | Look::Buds) {
            // as it looks (what Windows calls it when it is away)
            let look = crate::bluetooth::find(&o.name).map_or_else(|| crate::device_art::look(&o.name, "headphones"), |d| d.look());
            gfx.device(dc, look, &o.name, false, r.left, r.top + (super::OUT_ROW - 4.0 - 28.0) / 2.0, 28.0, if o.active { 1.0 } else { 0.8 });
        } else {
            gfx.icon(dc, "volume", r.left + 8.0, r.top + 8.0, 18.0, ink);
        }
        let mut right = r.right - 8.0;
        // connect / disconnect
        if o.bluetooth && !o.active {
            let b = rect(right - 64.0, r.top + 6.0, 64.0, 22.0);
            Self::fill(gfx, dc, b, 11.0, if hover { fade(th.accent, 0.9) } else { self.veil(0.14) });
            Self::text(gfx, dc, "Connect", b, 11.0, 600, true, if hover { (255, 255, 255, 1.0) } else { th.text });
            right = b.left - 6.0;
        } else if o.bluetooth {
            let b = rect(right - 22.0, r.top + 6.0, 22.0, 22.0);
            let dh = self.is_hover(Action::Disconnect(i));
            Self::fill(gfx, dc, b, 11.0, if dh { (255, 69, 58, 0.85) } else { self.veil(0.1) });
            gfx.icon(dc, "close", b.left + 4.0, b.top + 4.0, 14.0, if dh { (255, 255, 255, 1.0) } else { fade(th.text, 0.7) });
            self.controls.push((b, Action::Disconnect(i)));
            right = b.left - 6.0;
        }
        if o.default {
            gfx.icon(dc, "check", right - 18.0, r.top + 8.0, 16.0, th.accent);
            right -= 24.0;
        }
        if let Some(b) = o.battery {
            let t = format!("{b}%");
            Self::text(gfx, dc, &t, rect(right - 40.0, r.top, 40.0, super::OUT_ROW - 4.0), 11.5, 600, false, if b <= 20 { (255, 105, 97, 1.0) } else { fade(th.text, 0.8) });
            right -= 44.0;
        }
        Self::text(gfx, dc, &o.name, rect(r.left + 34.0, r.top, right - r.left - 38.0, super::OUT_ROW - 4.0), 12.5, if o.default { 650 } else { 500 }, false, ink);
        self.controls.push((r, action));
    }

    // —— Keyboard ——

    pub(super) fn paint_keyboard(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let th = self.th;
        let inner = self.w - 2.0 * PAD;
        Self::text(gfx, dc, "KEYBOARD", rect(PAD, PAD, 120.0, 16.0), 11.0, 600, false, fade(th.text, 0.62));
        let Some(layouts) = &ctx.layouts else { return };
        let current = layouts.current.as_ref().map(|c| c.id);
        let mut y = PAD + 24.0;
        for layout in &layouts.layouts {
            let r = rect(PAD - 4.0, y, inner + 8.0, 34.0);
            let action = Action::Layout(layout.id);
            if self.is_hover(action) {
                Self::fill(gfx, dc, r, 10.0, fade(th.accent, 0.26));
            }
            let badge = rect(r.left + 8.0, y + 7.0, 40.0, 20.0);
            Self::fill(gfx, dc, badge, 6.0, self.veil(0.12));
            Self::text(gfx, dc, &layout.short, badge, 11.0, 700, true, th.text);
            Self::text(gfx, dc, &layout.name, D2D_RECT_F { left: r.left + 58.0, top: y, right: r.right - 30.0, bottom: y + 34.0 }, 13.0, 500, false, th.text);
            if current == Some(layout.id) {
                gfx.icon(dc, "check", r.right - 26.0, y + 9.0, 16.0, th.accent);
            }
            self.controls.push((r, action));
            y += 38.0;
        }
    }

    // —— Hidden icons ——

    pub(super) fn paint_tray(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        if ctx.tray.is_empty() {
            Self::text(gfx, dc, "No background apps.", rect(8.0, 8.0, self.w - 16.0, 24.0), 12.0, 400, false, fade(self.th.text, 0.6));
            return;
        }
        let cols = 5;
        let cell = 28.0;
        let ox = (self.w - cols as f32 * cell) / 2.0;
        for (i, tile) in ctx.tray.iter().enumerate() {
            let (c, r) = ((i % cols) as f32, (i / cols) as f32);
            let area = rect(ox + c * cell, 8.0 + r * cell, cell, cell);
            let action = Action::TrayIcon(i);
            let hover = self.is_hover(action);
            if hover {
                Self::fill(gfx, dc, area, 7.0, self.veil(0.12));
            }
            let s = if hover { 18.0 } else { 16.0 };
            let icon = rect(area.left + (cell - s) / 2.0, area.top + (cell - s) / 2.0, s, s);
            match &tile.bitmap {
                Some(bmp) => Gfx::draw_bitmap(dc, bmp, icon, 1.0, None),
                None => Self::text(gfx, dc, &tile.label.chars().next().unwrap_or('•').to_string(), area, 11.0, 700, true, self.th.text),
            }
            self.controls.push((area, action));
        }
    }

}
