//! Taskbar settings (right-click the bar): theme, Start colour, size, chips, visibility,
//! music options and the live chips. Native; changes apply at once.

use super::{fade, Action, Ctx, Gfx, Popover, PAD};
use super::super::super::gfx::{rect, rgba, rounded};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ELLIPSE};
use windows_numerics::Vector2;

pub const SETTINGS_W: f32 = 380.0;
pub const SETTINGS_H: f32 = 560.0;

/// (id, label, surface colour)
pub const THEMES: [(&str, &str, (u8, u8, u8)); 13] = [
    ("glass", "Glass", (168, 182, 205)),
    ("obsidian", "Obsidian", (12, 12, 14)),
    ("black", "Black", (0, 0, 0)),
    ("smoke", "Smoke", (40, 40, 46)),
    ("frost", "Frost", (230, 230, 230)),
    ("white", "White", (247, 247, 248)),
    ("sand", "Sand", (232, 223, 208)),
    ("cobalt", "Cobalt", (35, 60, 150)),
    ("purple", "Purple", (69, 27, 113)),
    ("teal", "Teal", (44, 109, 108)),
    ("rose", "Rose", (211, 80, 119)),
    ("orange", "Orange", (228, 103, 49)),
    ("cerulean", "Cerulean", (19, 127, 168)),
];

pub const STARTS: [(&str, &str, (u8, u8, u8)); 9] = [
    ("graphite", "Graphite", (60, 60, 66)),
    ("cream", "Cream", (236, 230, 220)),
    ("orange", "Orange", (228, 98, 44)),
    ("pink", "Pink", (214, 69, 122)),
    ("purple", "Purple", (91, 42, 134)),
    ("blue", "Blue", (47, 82, 214)),
    ("cyan", "Cyan", (21, 146, 180)),
    ("teal", "Teal", (44, 109, 108)),
    ("white", "White", (244, 244, 245)),
];

/// The island's colour: (id, label, swatch). "cover" follows the album playing, "theme"
/// the bar's theme, "glass" is clear frosted glass.
pub const ISLANDS: [(&str, &str, (u8, u8, u8)); 11] = [
    ("black", "Black", (0, 0, 0)),
    ("cover", "Cover colours", (226, 110, 70)),
    ("theme", "Match the bar", (120, 130, 150)),
    ("glass", "Glass", (168, 182, 205)),
    ("graphite", "Graphite", (44, 44, 50)),
    ("cobalt", "Cobalt", (35, 60, 150)),
    ("purple", "Purple", (69, 27, 113)),
    ("teal", "Teal", (44, 109, 108)),
    ("rose", "Rose", (211, 80, 119)),
    ("orange", "Orange", (228, 103, 49)),
    ("cerulean", "Cerulean", (19, 127, 168)),
];

pub const SIZES: [(&str, &str); 3] = [("small", "Small"), ("medium", "Medium"), ("large", "Large")];

/// (json key, label)
pub const CHIPS: [(&str, &str); 9] = [
    ("clock", "Clock"),
    ("music", "Music"),
    ("tray", "Hidden icons"),
    ("search", "Search"),
    ("calendar", "Calendar"),
    ("system", "CPU"),
    ("volume", "Volume"),
    ("keyboard", "Keyboard"),
    ("status", "Wi-Fi, sound, battery"),
];

/// (json key, label, hint)
pub const TOGGLES: [(&str, &str, &str); 4] = [
    ("startup", "Start with Windows", "Opens in desktop mode when you sign in"),
    ("ambient", "Music colours", "The bar glows in the cover's colours"),
    ("lyrics", "Live lyrics", "Lyrics in the notch and the player"),
    ("reserve", "Keep windows above the bar", "Maximized windows stop above it"),
];

/// What a hot corner can do: (id, label), in the order a click cycles through.
pub const CORNERS: [(&str, &str); 6] = [("off", "Off"), ("overview", "All windows"), ("desktop", "Desktop"), ("start", "Start"), ("search", "Spotlight"), ("notifications", "Notifications")];

/// What the settings card shows, gathered by the bar.
#[derive(Clone, Default)]
pub struct SettingsView {
    pub theme: String,
    pub start: String,
    pub island: String,
    pub corners: [String; 4],
    pub size: String,
    pub chips: Vec<bool>,
    pub always: bool,
    pub toggles: Vec<bool>,
    pub live: Vec<(String, String)>,
    pub catalog: Vec<(String, String, String)>,
    pub city: String,
    pub adding: bool,
    /// Apps pulled out of the bar: their names, in the order RestoreApp counts them.
    pub removed: Vec<String>,
}

impl Popover {
    pub(super) fn paint_settings(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let Some(s) = ctx.settings.as_ref() else { return };
        let th = self.th;
        let inner = self.w - 2.0 * PAD;
        let view = rect(0.0, PAD - 4.0, self.w, self.h - PAD);
        unsafe { dc.PushAxisAlignedClip(&view, D2D1_ANTIALIAS_MODE_ALIASED) };
        let mut y = PAD - self.scroll;
        let label = |gfx: &mut Gfx, y: f32, t: &str| Self::text(gfx, dc, t, rect(PAD, y, inner, 18.0), 11.0, 650, false, fade(th.text, 0.55));

        // theme swatches
        label(gfx, y, "THEME");
        y += 22.0;
        for (i, (id, _, col)) in THEMES.iter().enumerate() {
            let (cx, cy) = (PAD + 14.0 + (i % 8) as f32 * 42.0, y + 14.0 + (i / 8) as f32 * 38.0);
            let action = Action::SetTheme(i);
            let on = s.theme == *id;
            unsafe {
                if let Some(b) = gfx.solid(rgba(col.0, col.1, col.2, 1.0)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 13.0, radiusY: 13.0 }, &b);
                }
                let ring = if on { rgba(th.accent.0, th.accent.1, th.accent.2, 1.0) } else if self.is_hover(action) { rgba(th.text.0, th.text.1, th.text.2, 0.5) } else { rgba(th.text.0, th.text.1, th.text.2, 0.18) };
                if let Some(b) = gfx.solid(ring) {
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: if on { 16.0 } else { 13.5 }, radiusY: if on { 16.0 } else { 13.5 } }, &b, if on { 2.0 } else { 1.0 }, None);
                }
            }
            self.push_visible(rect(cx - 16.0, cy - 16.0, 32.0, 32.0), action, view);
        }
        y += 2.0 * 38.0 + 6.0;

        // Start button colour
        label(gfx, y, "START BUTTON");
        y += 22.0;
        for (i, (id, _, col)) in STARTS.iter().enumerate() {
            let (cx, cy) = (PAD + 14.0 + i as f32 * 38.0, y + 14.0);
            let action = Action::SetStart(i);
            let on = s.start == *id;
            unsafe {
                if let Some(b) = gfx.solid(rgba(col.0, col.1, col.2, 1.0)) {
                    dc.FillRoundedRectangle(&rounded(rect(cx - 13.0, cy - 13.0, 26.0, 26.0), 8.0), &b);
                }
                if on || self.is_hover(action) {
                    if let Some(b) = gfx.solid(if on { rgba(th.accent.0, th.accent.1, th.accent.2, 1.0) } else { rgba(th.text.0, th.text.1, th.text.2, 0.5) }) {
                        dc.DrawRoundedRectangle(&rounded(rect(cx - 16.0, cy - 16.0, 32.0, 32.0), 10.0), &b, 2.0, None);
                    }
                }
            }
            self.push_visible(rect(cx - 16.0, cy - 16.0, 32.0, 32.0), action, view);
        }
        y += 42.0;

        // the island's colour (cover, bar, glass: a small mark on their swatch)
        label(gfx, y, "ISLAND");
        y += 22.0;
        for (i, (id, _, col)) in ISLANDS.iter().enumerate() {
            let (cx, cy) = (PAD + 14.0 + (i % 9) as f32 * 38.0, y + 14.0 + (i / 9) as f32 * 36.0);
            let action = Action::SetIsland(i);
            let on = s.island == *id;
            unsafe {
                let pill = rounded(rect(cx - 13.0, cy - 9.0, 26.0, 18.0), 9.0);
                if *id == "cover" {
                    // a little rainbow: it takes whatever the cover is
                    if let Some(b) = gfx.gradient((cx - 13.0, 0.0), (cx + 13.0, 0.0), &[
                        (0.0, rgba(236, 92, 80, 1.0)),
                        (0.5, rgba(240, 190, 70, 1.0)),
                        (1.0, rgba(90, 140, 255, 1.0)),
                    ]) {
                        dc.FillRoundedRectangle(&pill, &b);
                    }
                } else if let Some(b) = gfx.solid(rgba(col.0, col.1, col.2, if *id == "glass" { 0.45 } else { 1.0 })) {
                    dc.FillRoundedRectangle(&pill, &b);
                }
                if *id == "glass" || *id == "black" {
                    if let Some(b) = gfx.solid(rgba(255, 255, 255, 0.45)) {
                        dc.DrawRoundedRectangle(&pill, &b, 1.0, None);
                    }
                }
                if *id == "theme" {
                    // "same as the bar": the bar's own colour inside
                    if let Some(b) = gfx.solid(rgba(th.surface.0, th.surface.1, th.surface.2, 1.0)) {
                        dc.FillRoundedRectangle(&rounded(rect(cx - 7.0, cy - 4.0, 14.0, 8.0), 4.0), &b);
                    }
                }
                if on || self.is_hover(action) {
                    if let Some(b) = gfx.solid(if on { rgba(th.accent.0, th.accent.1, th.accent.2, 1.0) } else { rgba(th.text.0, th.text.1, th.text.2, 0.5) }) {
                        dc.DrawRoundedRectangle(&rounded(rect(cx - 16.0, cy - 12.0, 32.0, 24.0), 12.0), &b, 2.0, None);
                    }
                }
            }
            self.push_visible(rect(cx - 16.0, cy - 13.0, 32.0, 26.0), action, view);
        }
        y += 36.0 * ((ISLANDS.len() + 8) / 9) as f32 + 6.0;

        // hot corners: click one to change what it does
        label(gfx, y, "HOT CORNERS");
        y += 22.0;
        let cell = inner / 2.0;
        for (i, (glyph, id)) in ["↖", "↗", "↙", "↘"].iter().zip(s.corners.iter()).enumerate() {
            let r = rect(PAD + (i % 2) as f32 * cell, y + (i / 2) as f32 * 34.0, cell - 4.0, 30.0);
            let name = CORNERS.iter().find(|(k, _)| k == id).map(|(_, n)| *n).unwrap_or("Off");
            self.segment(gfx, dc, r, &format!("{glyph}  {name}"), id != "off", Action::CycleCorner(i as u8), view);
        }
        y += 34.0 * 2.0 + 6.0;

        // size and visibility: segmented rows
        label(gfx, y, "SIZE");
        y += 22.0;
        let seg_w = inner / 3.0;
        for (i, (id, name)) in SIZES.iter().enumerate() {
            let r = rect(PAD + i as f32 * seg_w, y, seg_w - 4.0, 30.0);
            self.segment(gfx, dc, r, name, s.size == *id, Action::SetSize(i as u8), view);
        }
        y += 40.0;
        label(gfx, y, "VISIBILITY");
        y += 22.0;
        let half = inner / 2.0;
        self.segment(gfx, dc, rect(PAD, y, half - 4.0, 30.0), "Auto-hide", !s.always, Action::SetAlways(false), view);
        self.segment(gfx, dc, rect(PAD + half, y, half - 4.0, 30.0), "Always shown", s.always, Action::SetAlways(true), view);
        y += 40.0;

        // chips on the bar: toggle pills
        label(gfx, y, "ON THE BAR");
        y += 22.0;
        let mut x = PAD;
        for (i, (_, name)) in CHIPS.iter().enumerate() {
            let w = gfx.text_width(name, 12.0, 600) + 22.0;
            if x + w > self.w - PAD {
                x = PAD;
                y += 34.0;
            }
            let on = s.chips.get(i).copied().unwrap_or(false);
            self.pill(gfx, dc, rect(x, y, w, 28.0), name, on, Action::ToggleChip(i as u8), view);
            x += w + 6.0;
        }
        y += 40.0;

        // switches
        for (i, (_, name, hint)) in TOGGLES.iter().enumerate() {
            let on = s.toggles.get(i).copied().unwrap_or(false);
            let row = rect(PAD, y, inner, 40.0);
            let action = Action::ToggleOpt(i as u8);
            if self.is_hover(action) {
                Self::fill(gfx, dc, row, 10.0, self.veil(0.05));
            }
            Self::text(gfx, dc, name, rect(PAD + 6.0, y + 2.0, inner - 70.0, 20.0), 13.0, 600, false, th.text);
            Self::text(gfx, dc, hint, rect(PAD + 6.0, y + 20.0, inner - 70.0, 16.0), 11.0, 400, false, fade(th.text, 0.5));
            let sw = rect(self.w - PAD - 44.0, y + 9.0, 40.0, 22.0);
            Self::fill(gfx, dc, sw, 11.0, if on { (48, 209, 88, 1.0) } else { self.groove(0.24) });
            let knob = if on { sw.right - 11.0 } else { sw.left + 11.0 };
            unsafe {
                if let Some(b) = gfx.solid(rgba(255, 255, 255, 1.0)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: knob, Y: sw.top + 11.0 }, radiusX: 9.0, radiusY: 9.0 }, &b);
                }
            }
            self.push_visible(row, action, view);
            y += 44.0;
        }
        y += 6.0;

        // live chips
        label(gfx, y, &format!("LIVE CHIPS · {} OF {}", s.live.len(), s.catalog.len()));
        y += 22.0;
        if s.live.is_empty() {
            Self::text(gfx, dc, "None yet: add CPU, world clocks, weather, countdowns…", rect(PAD, y, inner, 20.0), 12.0, 400, false, fade(th.text, 0.5));
            y += 26.0;
        }
        let mut x = PAD;
        for (i, (_, name)) in s.live.iter().enumerate() {
            let w = gfx.text_width(name, 12.0, 600) + 72.0;
            if x + w > self.w - PAD {
                x = PAD;
                y += 34.0;
            }
            let r = rect(x, y, w.min(inner), 28.0);
            Self::fill(gfx, dc, r, 14.0, (10, 132, 255, 0.3));
            // ‹ name › ×
            for (k, (glyph, act)) in [("‹", Action::LiveMove(i, false)), ("›", Action::LiveMove(i, true)), ("×", Action::LiveRemove(i))].into_iter().enumerate() {
                let bx = if k == 0 { r.left + 2.0 } else { r.right - 48.0 + (k as f32 - 1.0) * 24.0 };
                let br = rect(bx, r.top + 2.0, 22.0, 24.0);
                if self.is_hover(act) {
                    Self::fill(gfx, dc, br, 11.0, self.veil(0.16));
                }
                Self::text(gfx, dc, glyph, br, 14.0, 600, true, th.text);
                self.push_visible(br, act, view);
            }
            Self::text(gfx, dc, name, rect(r.left + 24.0, r.top, r.right - r.left - 74.0, 28.0), 12.0, 600, false, th.text);
            x += w.min(inner) + 6.0;
        }
        if !s.live.is_empty() {
            y += 36.0;
        }
        if s.live.iter().any(|(id, _)| id.starts_with("weather.")) {
            // the city for weather chips (the card's text field)
            let area = rect(PAD, y, inner, 30.0);
            self.paint_input(gfx, dc, area, "City for weather chips (e.g. Paris)", None);
            if let Some((r, _)) = self.controls.last().cloned() {
                if r.top < view.top || r.bottom > view.bottom {
                    self.controls.pop();
                }
            }
            y += 38.0;
        }
        let add = rect(PAD, y, 130.0, 28.0);
        self.pill(gfx, dc, add, if s.adding { "Done adding" } else { "＋ Add chips" }, s.adding, Action::LiveAdding, view);
        y += 38.0;
        if s.adding {
            let mut group = String::new();
            let mut x = PAD;
            for (i, (id, name, g)) in s.catalog.iter().enumerate() {
                if *g != group {
                    group = g.clone();
                    if x > PAD {
                        y += 32.0;
                    }
                    x = PAD;
                    Self::text(gfx, dc, &group.to_uppercase(), rect(PAD, y, inner, 18.0), 10.5, 650, false, fade(th.text, 0.5));
                    y += 22.0;
                }
                let w = gfx.text_width(name, 11.5, 600) + 18.0;
                if x + w > self.w - PAD {
                    x = PAD;
                    y += 30.0;
                }
                let on = s.live.iter().any(|(l, _)| l == id);
                self.pill_small(gfx, dc, rect(x, y, w, 26.0), name, on, Action::LiveAdd(i), view);
                x += w + 5.0;
            }
            y += 36.0;
        }
        // apps pulled out of the bar, ready to come back
        if !s.removed.is_empty() {
            y += 6.0;
            label(gfx, y, "REMOVED FROM THE TASKBAR");
            y += 22.0;
            let mut x = PAD;
            for (i, name) in s.removed.iter().enumerate() {
                let text = format!("＋ {name}");
                let w = (gfx.text_width(&text, 11.5, 600) + 18.0).min(inner);
                if x + w > self.w - PAD {
                    x = PAD;
                    y += 30.0;
                }
                self.pill_small(gfx, dc, rect(x, y, w, 26.0), &text, false, Action::RestoreApp(i), view);
                x += w + 5.0;
            }
            y += 36.0;
        }
        unsafe { dc.PopAxisAlignedClip() };
        self.content_h = y + self.scroll + PAD;
    }

    fn push_visible(&mut self, r: D2D_RECT_F, action: Action, view: D2D_RECT_F) {
        if r.bottom > view.top && r.top < view.bottom {
            let r = D2D_RECT_F { top: r.top.max(view.top), bottom: r.bottom.min(view.bottom), ..r };
            self.controls.push((r, action));
        }
    }

    fn segment(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, text: &str, on: bool, action: Action, view: D2D_RECT_F) {
        let th = self.th;
        let fill = if on { fade(th.accent, 0.9) } else if self.is_hover(action) { self.veil(0.12) } else { self.veil(0.07) };
        Self::fill(gfx, dc, r, 8.0, fill);
        let ink = if on && !th.light { (255, 255, 255, 1.0) } else { th.text };
        Self::text(gfx, dc, text, r, 12.5, 600, true, ink);
        self.push_visible(r, action, view);
    }

    fn pill(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, text: &str, on: bool, action: Action, view: D2D_RECT_F) {
        let th = self.th;
        let fill = if on { fade(th.accent, 0.85) } else if self.is_hover(action) { self.veil(0.14) } else { self.veil(0.08) };
        Self::fill(gfx, dc, r, 14.0, fill);
        Self::text(gfx, dc, text, r, 12.0, 600, true, if on && !th.light { (255, 255, 255, 1.0) } else { th.text });
        self.push_visible(r, action, view);
    }

    fn pill_small(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, r: D2D_RECT_F, text: &str, on: bool, action: Action, view: D2D_RECT_F) {
        let th = self.th;
        let fill = if on { fade(th.accent, 0.8) } else if self.is_hover(action) { self.veil(0.14) } else { self.veil(0.07) };
        Self::fill(gfx, dc, r, 13.0, fill);
        Self::text(gfx, dc, text, r, 11.5, 600, true, if on && !th.light { (255, 255, 255, 1.0) } else { th.text });
        self.push_visible(r, action, view);
    }
}
