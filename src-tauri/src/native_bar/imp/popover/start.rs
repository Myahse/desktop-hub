//! The Start menu: a search field, your apps sorted into glass folders by type (they open
//! in place to show the whole set), and the desktop's own actions and power along the bottom.

use super::{fade, Action, Ctx, Gfx, Popover, PAD};
use super::super::super::gfx::{rect, rgba, rounded};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED};

/// One app in the Start menu.
pub struct StartTile {
    pub name: String,
    pub bmp: Option<ID2D1Bitmap1>,
    /// Index into the bar's app list (what StartApp opens).
    pub index: usize,
}

/// A folder of apps of one type.
pub struct StartGroup {
    pub name: &'static str,
    pub apps: Vec<StartTile>,
}

pub const START_W: f32 = 640.0;
pub const START_H: f32 = 450.0;
const FOLDER_COLS: usize = 5;
const APP_COLS: usize = 7;
const APP_CELL_H: f32 = 84.0;
const FOOT_H: f32 = 44.0;

/// The desktop's own actions, along the bottom (icon, label, what the web shell does).
const ACTIONS: [(&str, &str, &str); 6] = [
    ("home", "Hub", "hub"),
    ("folder", "Desktop folder", "folder"),
    ("widgets", "Edit widgets", "edit"),
    ("plus", "Add widgets", "gallery"),
    ("palette", "Taskbar settings", "settings"),
    ("eye-off", "Leave desktop mode", "leave"),
];
const POWER: [(&str, &str, &str, &str); 4] = [
    ("lock", "Lock", "lock", "Lock"),
    ("moon", "Sleep", "sleep", "Sleep"),
    ("restart", "Restart", "restart", "Click again to restart"),
    ("power", "Shut down", "shutdown", "Click again to shut down"),
];

impl Popover {
    pub(super) fn paint_start(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx) {
        let inner = self.w - 2.0 * PAD;
        self.paint_input(gfx, dc, rect(PAD, PAD, inner, 40.0), "Search apps, files and settings", Some("search"));
        let top = PAD + 40.0 + 12.0;
        let bottom = self.h - PAD - FOOT_H - 8.0;
        let body = D2D_RECT_F { left: PAD, top, right: self.w - PAD, bottom };

        if !self.input.trim().is_empty() {
            self.paint_start_results(gfx, dc, ctx, body);
        } else if let Some(g) = self.folder.filter(|g| *g < ctx.start.len()) {
            self.paint_start_folder(gfx, dc, ctx, g, body);
        } else {
            self.paint_start_pinned(gfx, dc, ctx, body);
        }
        self.paint_start_foot(gfx, dc);
    }

    /// Search results while typing (the same results as the bar's search).
    fn paint_start_results(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx, body: D2D_RECT_F) {
        let inner = body.right - body.left;
        let mut y = body.top;
        if ctx.search.is_empty() {
            Self::text(gfx, dc, "Searching…", rect(body.left + 4.0, y, inner, 30.0), 12.0, 400, false, fade(self.th.text, 0.55));
            return;
        }
        for (i, row) in ctx.search.iter().enumerate() {
            if y + 38.0 > body.bottom {
                break;
            }
            let r = rect(body.left - 4.0, y, inner + 8.0, 36.0);
            let action = Action::SearchRun(i);
            let ink = if row.armed.is_some() { (255, 255, 255, 1.0) } else { self.th.text };
            if row.armed.is_some() {
                Self::fill(gfx, dc, r, 10.0, (255, 69, 58, 0.9));
            } else if ctx.selected == i || self.is_hover(action) {
                Self::fill(gfx, dc, r, 10.0, fade(self.th.accent, 0.26));
            }
            match (&row.bitmap, row.svg) {
                (Some(bmp), _) => Gfx::draw_bitmap(dc, bmp, rect(r.left + 9.0, y + 7.0, 22.0, 22.0), 1.0, None),
                (None, Some(svg)) => gfx.icon(dc, svg, r.left + 11.0, y + 9.0, 18.0, fade(ink, 0.75)),
                _ => {}
            }
            let title = row.armed.as_deref().unwrap_or(&row.title);
            Self::text(gfx, dc, title, D2D_RECT_F { left: r.left + 42.0, top: y, right: r.right - 90.0, bottom: y + 36.0 }, 13.0, 500, false, ink);
            Self::text(gfx, dc, &row.hint, rect(r.right - 84.0, y, 76.0, 36.0), 11.0, 400, false, fade(ink, 0.45));
            self.controls.push((r, action));
            y += 38.0;
        }
    }

    /// "Pinned": a glass folder per type, its first apps showing like an iPhone app library.
    fn paint_start_pinned(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx, body: D2D_RECT_F) {
        let th = self.th;
        Self::text(gfx, dc, "Pinned", rect(body.left + 2.0, body.top, 200.0, 18.0), 12.0, 600, false, fade(th.text, 0.7));
        if ctx.start.is_empty() {
            Self::text(gfx, dc, "Finding your apps…", rect(body.left, body.top + 60.0, body.right - body.left, 30.0), 13.0, 400, true, fade(th.text, 0.55));
            return;
        }
        let gap = 14.0;
        let inner = body.right - body.left;
        let tw = (inner - gap * (FOLDER_COLS as f32 - 1.0)) / FOLDER_COLS as f32;
        let row_h = tw + 22.0;
        let y0 = body.top + 26.0;
        for (gi, group) in ctx.start.iter().enumerate() {
            let col = (gi % FOLDER_COLS) as f32;
            let row = (gi / FOLDER_COLS) as f32;
            let tile = rect(body.left + col * (tw + gap), y0 + row * (row_h + gap), tw, tw);
            if tile.bottom > body.bottom {
                break;
            }
            let open = Action::StartFolder(gi);
            let hover = self.is_hover(open);
            // the glass folder
            Self::fill(gfx, dc, tile, 24.0, self.veil(if hover { 0.13 } else { 0.08 }));
            if let Some(b) = gfx.gradient((0.0, tile.top), (0.0, tile.top + 26.0), &[
                (0.0, rgba(255, 255, 255, if th.light { 0.6 } else { 0.2 })),
                (1.0, rgba(255, 255, 255, 0.0)),
            ]) {
                unsafe { dc.DrawRoundedRectangle(&rounded(tile, 24.0), &b, 1.0, None) };
            }
            // 2×2: three apps that open straight away, the fourth corner a mini grid that opens the folder
            let pad = tw * 0.13;
            let cell = (tw - 2.0 * pad - 8.0) / 2.0;
            for slot in 0..4usize {
                let cx = tile.left + pad + (slot % 2) as f32 * (cell + 8.0);
                let cy = tile.top + pad + (slot / 2) as f32 * (cell + 8.0);
                let r = rect(cx, cy, cell, cell);
                if slot == 3 && group.apps.len() > 4 {
                    let m = (cell - 4.0) / 2.0;
                    for (k, app) in group.apps.iter().skip(3).take(4).enumerate() {
                        let mr = rect(cx + (k % 2) as f32 * (m + 4.0), cy + (k / 2) as f32 * (m + 4.0), m, m);
                        self.paint_app_icon(gfx, dc, app, mr);
                    }
                    continue;
                }
                let Some(app) = group.apps.get(slot) else { continue };
                let action = Action::StartApp(app.index);
                let pressed = self.hot_pressed == Some(action) && self.is_hover(action);
                let lift = if pressed { 0.92 } else if self.is_hover(action) { 1.06 } else { 1.0 };
                let (mx, my) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
                let s = cell * lift;
                self.paint_app_icon(gfx, dc, app, rect(mx - s / 2.0, my - s / 2.0, s, s));
                self.controls.push((r, action));
            }
            Self::text(gfx, dc, group.name, rect(tile.left - 4.0, tile.bottom + 2.0, tw + 8.0, 18.0), 12.0, 500, true, fade(th.text, 0.85));
            self.controls.push((rect(tile.left, tile.top, tw, tw + 20.0), open));
        }
    }

    /// One folder, opened in place: all its apps with their names; scrolls with the wheel.
    fn paint_start_folder(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, ctx: &Ctx, g: usize, body: D2D_RECT_F) {
        let th = self.th;
        let group = &ctx.start[g];
        // header: back, name, count
        let back = rect(body.left - 2.0, body.top - 4.0, 30.0, 26.0);
        Self::fill(gfx, dc, back, 8.0, self.veil(if self.is_hover(Action::StartBack) { 0.12 } else { 0.06 }));
        gfx.icon(dc, "chevron-left", back.left + 7.0, back.top + 5.0, 16.0, th.text);
        self.controls.push((back, Action::StartBack));
        Self::text(gfx, dc, group.name, rect(body.left + 38.0, body.top - 4.0, 300.0, 26.0), 15.0, 650, false, th.text);
        Self::text(gfx, dc, &format!("{} apps", group.apps.len()), rect(body.right - 100.0, body.top - 4.0, 100.0, 26.0), 11.5, 400, false, fade(th.text, 0.5));

        // zoom in from the folder as it opens
        let t = (self.folder_at.elapsed().as_secs_f32() / 0.22).min(1.0);
        let e = 1.0 - (1.0 - t).powi(3);
        let alpha = e;
        let grid = D2D_RECT_F { top: body.top + 32.0, ..body };
        let cw = (grid.right - grid.left) / APP_COLS as f32;
        let rows = group.apps.len().div_ceil(APP_COLS);
        let content_h = rows as f32 * APP_CELL_H;
        let max_scroll = (content_h - (grid.bottom - grid.top)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max_scroll);
        unsafe { dc.PushAxisAlignedClip(&grid, D2D1_ANTIALIAS_MODE_ALIASED) };
        for (i, app) in group.apps.iter().enumerate() {
            let col = (i % APP_COLS) as f32;
            let row = (i / APP_COLS) as f32;
            let cell = rect(grid.left + col * cw, grid.top + row * APP_CELL_H - self.scroll + (1.0 - e) * 14.0, cw, APP_CELL_H);
            if cell.bottom < grid.top || cell.top > grid.bottom {
                continue;
            }
            let action = Action::StartApp(app.index);
            let hover = self.is_hover(action);
            if hover {
                Self::fill(gfx, dc, rect(cell.left + 3.0, cell.top + 2.0, cw - 6.0, APP_CELL_H - 4.0), 12.0, self.veil(0.08 * alpha));
            }
            let pressed = self.hot_pressed == Some(action) && hover;
            let s = 44.0 * if pressed { 0.92 } else { 1.0 };
            let mx = (cell.left + cell.right) / 2.0;
            self.paint_app_icon(gfx, dc, app, rect(mx - s / 2.0, cell.top + 8.0 + (44.0 - s) / 2.0, s, s));
            Self::text(gfx, dc, &app.name, rect(cell.left + 4.0, cell.top + 56.0, cw - 8.0, 18.0), 11.0, 500, true, fade(th.text, 0.9 * alpha));
            // only the visible part of a cell takes clicks
            let hit = D2D_RECT_F { top: cell.top.max(grid.top), bottom: cell.bottom.min(grid.bottom), ..cell };
            self.controls.push((hit, action));
        }
        unsafe { dc.PopAxisAlignedClip() };
        if max_scroll > 0.0 {
            // a slim scroll indicator
            let track = grid.bottom - grid.top;
            let thumb = (track * track / content_h).max(24.0);
            let y = grid.top + (track - thumb) * (self.scroll / max_scroll);
            Self::fill(gfx, dc, rect(grid.right - 3.0, y, 3.0, thumb), 1.5, self.veil(0.25));
        }
    }

    /// The bottom row: who you are (or what a button does), the desktop's actions, power.
    fn paint_start_foot(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext) {
        let th = self.th;
        let y = self.h - PAD - FOOT_H;
        Self::fill(gfx, dc, rect(PAD, y - 6.0, self.w - 2.0 * PAD, 1.0), 0.0, self.veil(0.1));
        let mid = y + FOOT_H / 2.0;
        // buttons from the right: power, then the desktop's actions
        let size = 34.0;
        let mut x = self.w - PAD - size;
        let mut label: Option<String> = None;
        for (icon, name, power, confirm) in POWER.iter().rev() {
            let r = rect(x, mid - size / 2.0, size, size);
            let action = Action::Power(power);
            let armed = self.armed == Some(action);
            let hover = self.is_hover(action);
            if armed {
                Self::fill(gfx, dc, r, 10.0, (255, 69, 58, 0.9));
                label = Some((*confirm).to_string());
            } else if hover {
                Self::fill(gfx, dc, r, 10.0, self.veil(0.1));
                label = Some((*name).to_string());
            }
            let ink = if armed { (255, 255, 255, 1.0) } else if hover { th.text } else { fade(th.text, 0.7) };
            gfx.icon(dc, icon, r.left + 9.0, r.top + 9.0, 16.0, ink);
            self.controls.push((r, action));
            x -= size + 2.0;
        }
        x -= 10.0;
        Self::fill(gfx, dc, rect(x + size + 5.0, mid - 10.0, 1.0, 20.0), 0.0, self.veil(0.14));
        for (icon, name, web) in ACTIONS.iter().rev() {
            let r = rect(x, mid - size / 2.0, size, size);
            let action = Action::Web(web);
            let hover = self.is_hover(action);
            if hover {
                Self::fill(gfx, dc, r, 10.0, self.veil(0.1));
                label = Some((*name).to_string());
            }
            gfx.icon(dc, icon, r.left + 9.0, r.top + 9.0, 16.0, if hover { th.text } else { fade(th.text, 0.7) });
            self.controls.push((r, action));
            x -= size + 2.0;
        }
        // left: the user, or the hovered button's name
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "You".into());
        let ax = PAD + 2.0;
        Self::fill(gfx, dc, rect(ax, mid - 15.0, 30.0, 30.0), 15.0, fade(th.accent, 0.35));
        let initial: String = user.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        Self::text(gfx, dc, &initial, rect(ax, mid - 15.0, 30.0, 30.0), 13.0, 650, true, th.text);
        let text = label.unwrap_or(user);
        Self::text(gfx, dc, &text, rect(ax + 40.0, mid - 12.0, x + size - ax - 50.0, 24.0), 12.5, 500, false, fade(th.text, 0.85));
    }

    fn paint_app_icon(&self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, app: &StartTile, r: D2D_RECT_F) {
        match &app.bmp {
            Some(bmp) => Gfx::draw_bitmap(dc, bmp, r, 1.0, None),
            None => {
                // no picture (a game on an unplugged drive…): a coloured tile with its initial
                const TINTS: [(u8, u8, u8); 6] = [(91, 141, 239), (139, 92, 246), (20, 184, 166), (249, 115, 22), (239, 68, 68), (34, 197, 94)];
                let c = TINTS[app.name.bytes().next().unwrap_or(0) as usize % TINTS.len()];
                let w = r.right - r.left;
                Self::fill(gfx, dc, r, w * 0.24, (c.0, c.1, c.2, 1.0));
                let initial: String = app.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                Self::text(gfx, dc, &initial, r, w * 0.44, 700, true, (255, 255, 255, 1.0));
            }
        }
    }

    /// Opens a folder (or closes it, back to Pinned).
    pub fn set_folder(&mut self, folder: Option<usize>) {
        self.folder = folder;
        self.folder_at = Instant::now();
        self.scroll = 0.0;
    }

    /// The wheel over an open folder.
    pub fn scroll_by(&mut self, dy: f32) {
        if self.kind == super::Kind::Settings {
            let max = (self.content_h - self.h).max(0.0);
            self.scroll = (self.scroll + dy).clamp(0.0, max);
        } else if self.folder.is_some() {
            self.scroll = (self.scroll + dy).max(0.0);
        }
    }

    /// Whether the folder is still zooming open.
    pub fn folder_moving(&self) -> bool {
        self.folder.is_some() && self.folder_at.elapsed().as_secs_f32() < 0.25
    }
}
