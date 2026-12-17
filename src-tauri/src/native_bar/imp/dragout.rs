//! Pulling an app up off the taskbar puts it on the desktop. Once the press leaves the
//! glass the icon lifts off (growing from its bar size into a glass tile) and follows
//! the pointer with a little easing. Letting go on the desktop hands it to the desktop
//! layer ("desktop-app-drop"), which glides it into its grid cell from right there;
//! letting go on the bar flies it back into its slot.
//!
//! (Apps removed from the bar by an earlier version stay listed in the taskbar
//! settings, "dock_removed", where they can be added back.)

use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SET_WINDOW_POS_FLAGS, WS_EX_TRANSPARENT};

/// How far above the glass (DIPs) a press must travel to become a drag.
const LIFT: f32 = 14.0;
/// The ghost that follows the pointer, in DIPs.
const GHOST_W: f32 = 104.0;
const GHOST_H: f32 = 108.0;
const TILE: f32 = 64.0;

pub(super) struct DragOut {
    /// The music chip (pulled off into the floating player) rather than an app.
    music: bool,
    index: usize,
    start: (f32, f32),
    active: bool,
    over_bar: bool,
}

pub(super) struct Ghost {
    /// Showing the music chip (wider) rather than an app tile.
    music: bool,
    hwnd: HWND,
    layer: Layer,
    shown: bool,
    /// Which app it shows.
    index: usize,
    /// Tile centre on screen (physical px), its size (1 = full tile) and opacity.
    pos: (f32, f32),
    scale: f32,
    scale_v: f32,
    alpha: f32,
    phase: Phase,
    last: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Under the pointer.
    Follow,
    /// Let go on the desktop: it fades as the desktop icon takes over.
    Land(Instant),
    /// Let go on the bar: back into its slot.
    Back(Instant, (f32, f32, f32), (f32, f32, f32)),
}

/// The ghost window is a little larger than the tile, so it can grow and cast a shadow.
const WIN_W: f32 = 124.0;
const WIN_H: f32 = 128.0;
/// The music chip's ghost: the chip's own look, a little larger, in a roomier window.
const CHIP_W: f32 = 250.0;
const CHIP_H: f32 = 62.0;
const CHIP_WIN_W: f32 = 290.0;
const CHIP_WIN_H: f32 = 104.0;
const LAND: f32 = 0.16;
const BACK: f32 = 0.26;

/// The apps taken out of the bar (shortcut paths, lower case).
pub(super) fn load_removed(app: &AppHandle) -> std::collections::HashSet<String> {
    setting(app, "dock_removed")
        .and_then(|v| serde_json::from_str::<Vec<String>>(&v).ok())
        .unwrap_or_default()
        .into_iter()
        .collect()
}

/// A removed app's name, from its shortcut or program file.
pub(super) fn removed_name(path: &str) -> String {
    let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut c = stem.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => path.to_string(),
    }
}

pub(super) fn is_removed(set: &std::collections::HashSet<String>, launch: Option<&str>) -> bool {
    launch.is_some_and(|l| set.contains(&l.to_lowercase()))
}

impl Ghost {
    pub(super) fn create(gfx: &Gfx) -> Option<Ghost> {
        unsafe {
            let hinstance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                w!("DesktopHubNativeBarGlow"),
                w!("Desktop Hub drag"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .ok()?;
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            let Ok(layer) = Layer::new(gfx, hwnd) else {
                let _ = DestroyWindow(hwnd);
                return None;
            };
            Some(Ghost {
                music: false,
                hwnd,
                layer,
                shown: false,
                index: 0,
                pos: (0.0, 0.0),
                scale: 1.0,
                scale_v: 0.0,
                alpha: 1.0,
                phase: Phase::Follow,
                last: Instant::now(),
            })
        }
    }

    pub(super) fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// The name shown under an app on the desktop: its shortcut's or program's name.
fn app_name(item: &AppItem) -> String {
    let stem = item
        .launch
        .as_deref()
        .and_then(|p| std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().to_string()))
        .filter(|s| !s.trim().is_empty());
    match stem {
        Some(s) if !s.contains('!') => s,
        _ => app_label(&item.exe),
    }
}

impl Bar {
    /// A press on an app may become a drag: follow the pointer from here.
    pub(super) fn drag_press(&mut self, x: f32, y: f32) {
        let (music, index) = match self.hit(x, y) {
            Hit::App(i) => (false, i),
            Hit::Music => (true, 0),
            _ => return,
        };
        self.drag_out = Some(DragOut { music, index, start: (x, y), active: false, over_bar: true });
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    /// The pointer moved with the button down; true while an app is being dragged.
    pub(super) fn drag_move(&mut self, x: f32, y: f32) -> bool {
        let Some(d) = self.drag_out.as_mut() else { return false };
        if !d.active {
            let far = (x - d.start.0).hypot(y - d.start.1) > 40.0 && y < 0.0;
            if y >= -LIFT && !far {
                return false;
            }
            d.active = true;
            let (index, music) = (d.index, d.music);
            self.pressed = Hit::None;
            self.hover_since = None;
            if self.preview_open() || (music && self.popover.is_some()) {
                self.close_popover();
            }
            self.ghost_lift(index, music);
        }
        let Some(d) = self.drag_out.as_mut() else { return false };
        d.over_bar = y > -6.0;
        self.moving = true;
        true
    }

    /// The button came up. `true` when this ended a drag (so it is not a click).
    pub(super) fn drag_release(&mut self) -> bool {
        let Some(d) = self.drag_out.take() else { return false };
        unsafe {
            let _ = ReleaseCapture();
        }
        if !d.active {
            return false;
        }
        if d.over_bar {
            self.ghost_fly_back(d.index);
        } else if d.music {
            // it floats: the mini player opens right where the chip was let go
            if let Some(g) = self.ghost.as_ref() {
                crate::notch_native::mini_show_at(&self.app, g.pos.0.round() as i32, g.pos.1.round() as i32);
            }
            if let Some(g) = self.ghost.as_mut() {
                g.phase = Phase::Land(Instant::now());
            }
            self.layout();
        } else {
            self.drop_on_desktop(d.index);
            if let Some(g) = self.ghost.as_mut() {
                g.phase = Phase::Land(Instant::now());
            }
        }
        self.moving = true;
        true
    }

    /// The capture went elsewhere: the icon goes back.
    pub(super) fn drag_cancel(&mut self) {
        if let Some(d) = self.drag_out.take() {
            if d.active {
                self.ghost_fly_back(d.index);
                self.moving = true;
            }
        }
    }

    /// The app being dragged (or flying back): the bar leaves its slot empty meanwhile.
    pub(super) fn dragged_app(&self) -> Option<usize> {
        if let Some(d) = self.drag_out.as_ref().filter(|d| d.active && !d.music) {
            return Some(d.index);
        }
        self.ghost.as_ref().filter(|g| g.shown && !g.music && matches!(g.phase, Phase::Back(..))).map(|g| g.index)
    }

    /// The music chip is up in the air (dragged, flying back or landing).
    pub(super) fn dragging_music(&self) -> bool {
        self.drag_out.as_ref().is_some_and(|d| d.active && d.music) || self.ghost.as_ref().is_some_and(|g| g.shown && g.music)
    }

    fn drop_on_desktop(&mut self, index: usize) {
        let Some(item) = self.apps.get(index) else { return };
        let Some(g) = self.ghost.as_ref() else { return };
        let s = self.scale;
        // Where the tile is now (not the pointer: it trails a little), so the desktop
        // icon starts exactly under the ghost.
        let payload = serde_json::json!({
            "id": item.id,
            "name": app_name(item),
            "launch": item.launch,
            "exe": item.exe,
            "icon": item.icon,
            "x": (g.pos.0 - self.mon.left as f32) / s,
            "y": (g.pos.1 - self.mon.top as f32) / s,
            "animate": true,
        });
        let _ = self.app.emit("desktop-app-drop", payload);
    }

    /// The icon's slot in the bar: its centre on screen and its size as a share of the tile.
    fn slot_on_screen(&self, index: usize) -> Option<(f32, f32, f32)> {
        if self.ghost.as_ref().is_some_and(|g| g.music) {
            // the music chip's place, at its own size
            let m = self.rects.music?;
            let (left, top) = self.placed.map(|(l, t, _, _)| (l as f32, t as f32))?;
            let s = self.scale;
            return Some((left + (m.left + m.right) / 2.0 * s, top + (m.top + m.bottom) / 2.0 * s, (m.right - m.left) / CHIP_W));
        }
        let slot = self.rects.apps.get(index)?;
        let (left, top) = match self.placed {
            Some((l, t, _, _)) => (l as f32, t as f32),
            None => return None,
        };
        let s = self.scale;
        let cx = left + (slot.left + slot.right) / 2.0 * s;
        let cy = top + (slot.top + slot.bottom) / 2.0 * s;
        Some((cx, cy, self.m.icon / (TILE * 0.66)))
    }

    /// The drag starts: the ghost appears over the icon and grows into a tile.
    fn ghost_lift(&mut self, index: usize, music: bool) {
        if let Some(g) = self.ghost.as_mut() {
            g.music = music;
        }
        let from = self.slot_on_screen(index);
        let Some(g) = self.ghost.as_mut() else { return };
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        let (x, y, k) = from.unwrap_or((pt.x as f32, pt.y as f32, 0.6));
        g.index = index;
        g.pos = (x, y);
        g.scale = k;
        g.scale_v = 0.0;
        g.alpha = 1.0;
        g.phase = Phase::Follow;
        g.last = Instant::now();
        self.ghost_draw(true);
    }

    fn ghost_fly_back(&mut self, index: usize) {
        let to = self.slot_on_screen(index);
        let Some(g) = self.ghost.as_mut() else { return };
        if !g.shown {
            return;
        }
        let to = to.unwrap_or((g.pos.0, g.pos.1 + 60.0, 0.6));
        g.phase = Phase::Back(Instant::now(), (g.pos.0, g.pos.1, g.scale), to);
    }

    /// Steps the ghost each frame; true while it moves.
    pub(super) fn poof_step(&mut self) -> bool {
        let over_bar = self.drag_out.as_ref().is_some_and(|d| d.over_bar);
        let Some(g) = self.ghost.as_mut() else { return false };
        if !g.shown {
            return false;
        }
        let now = Instant::now();
        let dt = now.duration_since(g.last).as_secs_f32().min(0.05);
        g.last = now;
        match g.phase {
            Phase::Follow => {
                let mut pt = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                }
                // The tile sits a little above the pointer, as if held by its bottom.
                let target = (pt.x as f32, pt.y as f32 - 8.0 * self.scale);
                let k = 1.0 - (-dt * 30.0).exp();
                g.pos.0 += (target.0 - g.pos.0) * k;
                g.pos.1 += (target.1 - g.pos.1) * k;
                // A soft spring to full size (smaller and see-through over the bar).
                let want = if over_bar { 0.82 } else { 1.0 };
                let (stiff, damp) = (260.0, 22.0);
                let acc = (want - g.scale) * stiff - g.scale_v * damp;
                g.scale_v += acc * dt;
                g.scale += g.scale_v * dt;
                let a_want = if over_bar { 0.55 } else { 1.0 };
                g.alpha += (a_want - g.alpha) * (1.0 - (-dt * 14.0).exp());
            }
            Phase::Land(at) => {
                // the floating player takes a moment to open: hold the chip until it has
                let wait = if g.music && !crate::notch_native::mini_is_open() && at.elapsed().as_secs_f32() < 1.0 { 0.0 } else { 1.0 };
                let t = (at.elapsed().as_secs_f32() / LAND).min(1.0) * wait;
                g.alpha = 1.0 - t;
                g.scale += (0.94 - g.scale) * (1.0 - (-dt * 20.0).exp());
                if t >= 1.0 {
                    let was_music = g.music;
                    self.ghost_hide();
                    if was_music {
                        // the bar closes the gap the chip left
                        self.layout();
                        self.place();
                        self.moving = true;
                    }
                    return false;
                }
            }
            Phase::Back(at, from, to) => {
                let t = (at.elapsed().as_secs_f32() / BACK).min(1.0);
                let e = 1.0 - (1.0 - t).powi(3);
                g.pos = (from.0 + (to.0 - from.0) * e, from.1 + (to.1 - from.1) * e);
                g.scale = from.2 + (to.2 - from.2) * e;
                g.alpha = 1.0 - 0.15 * e;
                if t >= 1.0 {
                    self.ghost_hide();
                    self.moving = true;
                    return false;
                }
            }
        }
        self.ghost_draw(false);
        true
    }

    /// Puts the ghost where it is and draws it at its size.
    fn ghost_draw(&mut self, first: bool) {
        let Some(mut g) = self.ghost.take() else { return };
        let s = self.scale;
        let (pw, ph, left, top) = if g.music {
            // the chip's centre is the window's centre
            let (pw, ph) = ((CHIP_WIN_W * s).ceil() as i32, (CHIP_WIN_H * s).ceil() as i32);
            (pw, ph, g.pos.0 - CHIP_WIN_W / 2.0 * s, g.pos.1 - CHIP_WIN_H / 2.0 * s)
        } else {
            let (pw, ph) = ((WIN_W * s).ceil() as i32, (WIN_H * s).ceil() as i32);
            // The tile's centre sits (10 + TILE/2) below the content's top.
            let ox = (WIN_W - GHOST_W) / 2.0;
            let oy = (WIN_H - GHOST_H) / 2.0;
            (pw, ph, g.pos.0 - (ox + GHOST_W / 2.0) * s, g.pos.1 - (oy + 10.0 + TILE / 2.0) * s)
        };
        unsafe {
            let flags = SWP_NOACTIVATE | if g.shown { SET_WINDOW_POS_FLAGS(0) } else { SWP_SHOWWINDOW };
            let _ = SetWindowPos(g.hwnd, Some(HWND_TOPMOST), left.round() as i32, top.round() as i32, pw, ph, flags);
        }
        let _ = first;
        g.shown = true;
        let over_bar = self.drag_out.as_ref().is_some_and(|d| d.over_bar);
        let index = g.index;
        if g.music {
            self.ghost_paint_music(&mut g, pw, ph);
        } else {
            self.ghost_paint(&mut g, index, over_bar, pw, ph);
        }
        g.layer.set_opacity(g.alpha.clamp(0.0, 1.0));
        self.ghost = Some(g);
    }

    fn ghost_hide(&mut self) {
        if let Some(g) = self.ghost.as_mut() {
            if g.shown {
                unsafe {
                    let _ = ShowWindow(g.hwnd, SW_HIDE);
                }
                g.shown = false;
                g.phase = Phase::Follow;
                g.music = false;
            }
        }
    }

    pub(super) fn save_removed(&self) {
        let list: Vec<&String> = self.removed.iter().collect();
        if let Some(db) = self.app.try_state::<crate::db::DbState>() {
            let _ = crate::db::set_setting(&db.lock(), "dock_removed", &serde_json::to_string(&list).unwrap_or_default());
        }
    }

    /// The music chip in the air: black glass, the cover, title and artist, the controls.
    fn ghost_paint_music(&mut self, g: &mut Ghost, pw: i32, ph: i32) {
        let cover = self.cover_bitmap();
        let (title, artist) = self.media.as_ref().map(|m| (m.title.clone(), m.artist.clone().unwrap_or_default())).unwrap_or_default();
        let accent = self.glow.as_ref().map(|g| g.rgb).unwrap_or((0.6, 0.5, 1.0));
        let s = self.scale;
        let Ok(dc) = g.layer.begin(&self.gfx, pw as u32, ph as u32, s) else { return };
        unsafe {
            let mut base = windows_numerics::Matrix3x2::identity();
            dc.GetTransform(&mut base);
            let centre = windows_numerics::Vector2 { X: CHIP_WIN_W / 2.0, Y: CHIP_WIN_H / 2.0 };
            dc.SetTransform(&(windows_numerics::Matrix3x2::scale_around(g.scale, g.scale, centre) * base));
        }
        let x = (CHIP_WIN_W - CHIP_W) / 2.0;
        let y = (CHIP_WIN_H - CHIP_H) / 2.0;
        let body = rect(x, y, CHIP_W, CHIP_H);
        let rad = 18.0;
        let gfx = &self.gfx;
        unsafe {
            // a soft shadow and a glow in the cover's colour under it
            for (grow, dy, a) in [(14.0, 10.0, 0.07), (7.0, 6.0, 0.12), (2.0, 2.0, 0.2)] {
                if let Some(b) = gfx.solid(rgba(0, 0, 0, a)) {
                    dc.FillRoundedRectangle(&rounded(rect(x - grow, y - grow + dy, CHIP_W + 2.0 * grow, CHIP_H + 2.0 * grow), rad + grow), &b);
                }
            }
            if let Some(b) = gfx.gradient((x, 0.0), (x + CHIP_W, 0.0), &[
                (0.0, rgba((accent.0 * 255.0) as u8, (accent.1 * 255.0) as u8, (accent.2 * 255.0) as u8, 0.35)),
                (1.0, rgba(14, 14, 18, 0.96)),
            ]) {
                dc.FillRoundedRectangle(&rounded(body, rad), &b);
            }
            if let Some(b) = gfx.solid(rgba(14, 14, 18, 0.82)) {
                dc.FillRoundedRectangle(&rounded(body, rad), &b);
            }
            if let Some(b) = gfx.gradient((0.0, y), (0.0, y + CHIP_H), &[(0.0, rgba(255, 255, 255, 0.45)), (0.2, rgba(255, 255, 255, 0.1)), (1.0, rgba(255, 255, 255, 0.04))]) {
                dc.DrawRoundedRectangle(&rounded(rect(x + 0.5, y + 0.5, CHIP_W - 1.0, CHIP_H - 1.0), rad - 0.5), &b, 1.2, None);
            }
        }
        // the cover
        let art = rect(x + 10.0, y + 9.0, CHIP_H - 18.0, CHIP_H - 18.0);
        if let Some(bmp) = cover {
            if self.gfx.push_rounded_clip(&dc, rounded(art, 9.0)) {
                Gfx::draw_bitmap(&dc, &bmp, art, 1.0, None);
                Gfx::pop_clip(&dc);
            }
        }
        // title over artist
        let tx = art.right + 10.0;
        let tw = x + CHIP_W - 70.0 - tx;
        for (text, top, size, weight, a) in [(title.as_str(), y + 12.0, 14.0, 700, 1.0), (artist.as_str(), y + 31.0, 12.0, 500, 0.6)] {
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, a)) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(&dc, text, rect(tx, top, tw, 18.0), size, weight, false, &brush);
            }
        }
        // the controls, plain white shapes: previous, play or pause, next
        let playing = self.media.as_ref().is_some_and(|m| m.playing);
        if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.92)) {
            let brush: ID2D1Brush = b.into();
            let cy = y + CHIP_H / 2.0;
            let bx = x + CHIP_W - 66.0;
            let tri = |x0: f32, right: bool| -> Vec<(f32, f32)> {
                if right { vec![(x0, cy - 5.5), (x0 + 8.0, cy), (x0, cy + 5.5)] } else { vec![(x0 + 8.0, cy - 5.5), (x0, cy), (x0 + 8.0, cy + 5.5)] }
            };
            unsafe {
                // previous: bar + left triangle
                dc.FillRectangle(&rect(bx, cy - 5.5, 2.0, 11.0), &brush);
                self.gfx.fill_polygon(&dc, &tri(bx + 2.5, false), &brush);
                // play / pause
                let px = bx + 22.0;
                if playing {
                    dc.FillRectangle(&rect(px, cy - 6.0, 3.0, 12.0), &brush);
                    dc.FillRectangle(&rect(px + 6.0, cy - 6.0, 3.0, 12.0), &brush);
                } else {
                    self.gfx.fill_polygon(&dc, &[(px, cy - 6.5), (px + 10.0, cy), (px, cy + 6.5)], &brush);
                }
                // next: right triangle + bar
                let nx = bx + 42.0;
                self.gfx.fill_polygon(&dc, &tri(nx, true), &brush);
                dc.FillRectangle(&rect(nx + 8.5, cy - 5.5, 2.0, 11.0), &brush);
            }
        }
        let _ = g.layer.end(&self.gfx);
    }

    fn ghost_paint(&mut self, g: &mut Ghost, index: usize, over_bar: bool, pw: i32, ph: i32) {
        let Some(item) = self.apps.get(index) else { return };
        let name = app_name(item);
        let icon_uri = item.icon.clone();
        let _ = over_bar;
        let icon = icon_uri.as_deref().and_then(|u| self.icon_bitmap(u));
        let s = self.scale;
        let Ok(dc) = g.layer.begin(&self.gfx, pw as u32, ph as u32, s) else { return };
        // Content is laid out in GHOST_W × GHOST_H, centred in the window and scaled
        // around the tile's centre.
        unsafe {
            let mut base = windows_numerics::Matrix3x2::identity();
            dc.GetTransform(&mut base);
            let ox = (WIN_W - GHOST_W) / 2.0;
            let oy = (WIN_H - GHOST_H) / 2.0;
            let centre = windows_numerics::Vector2 { X: GHOST_W / 2.0, Y: 10.0 + TILE / 2.0 };
            let m = windows_numerics::Matrix3x2::scale_around(g.scale, g.scale, centre) * windows_numerics::Matrix3x2::translation(ox, oy) * base;
            dc.SetTransform(&m);
        }
        let x = (GHOST_W - TILE) / 2.0;
        let tile = rect(x, 10.0, TILE, TILE);
        let gfx = &self.gfx;
        unsafe {
            for (grow, dy, a) in [(10.0, 8.0, 0.08), (5.0, 5.0, 0.14), (2.0, 2.0, 0.2)] {
                let r = rounded(rect(x - grow, 10.0 - grow + dy, TILE + 2.0 * grow, TILE + 2.0 * grow), 18.0 + grow);
                if let Some(b) = gfx.solid(rgba(0, 0, 0, a)) {
                    dc.FillRoundedRectangle(&r, &b);
                }
            }
            // The desktop icon's obsidian glass: lit from above, deep at the bottom,
            // a gloss over the top half and a bright top rim.
            let rad = TILE * 0.31;
            let glass = rounded(tile, rad);
            if let Some(b) = gfx.gradient((0.0, 10.0), (0.0, 10.0 + TILE), &[
                (0.0, rgba(52, 52, 59, 0.97)),
                (0.48, rgba(26, 26, 31, 0.97)),
                (1.0, rgba(11, 11, 14, 0.97)),
            ]) {
                dc.FillRoundedRectangle(&glass, &b);
            }
            let gloss = rounded(rect(x + 3.0, 12.0, TILE - 6.0, TILE * 0.46), rad - 2.0);
            if let Some(b) = gfx.gradient((0.0, 12.0), (0.0, 12.0 + TILE * 0.46), &[
                (0.0, rgba(255, 255, 255, 0.18)),
                (1.0, rgba(255, 255, 255, 0.0)),
            ]) {
                dc.FillRoundedRectangle(&gloss, &b);
            }
            if let Some(b) = gfx.gradient((0.0, 10.0), (0.0, 10.0 + TILE), &[
                (0.0, rgba(255, 255, 255, 0.55)),
                (0.12, rgba(255, 255, 255, 0.14)),
                (0.85, rgba(255, 255, 255, 0.06)),
                (1.0, rgba(0, 0, 0, 0.4)),
            ]) {
                let edge = rounded(rect(x + 0.5, 10.5, TILE - 1.0, TILE - 1.0), rad - 0.5);
                dc.DrawRoundedRectangle(&edge, &b, 1.2, None);
            }
        }
        let inner = TILE * 0.66;
        let art = rect(x + (TILE - inner) / 2.0, 10.0 + (TILE - inner) / 2.0, inner, inner);
        match icon {
            Some(bmp) => Gfx::draw_bitmap(&dc, &bmp, art, 1.0, None),
            None => self.gfx.icon(&dc, "widgets", art.left + 6.0, art.top + 6.0, inner - 12.0, (255, 255, 255, 0.8)),
        }
        // The name, with a soft shadow so it reads on any wallpaper.
        let label = rect(2.0, 10.0 + TILE + 6.0, GHOST_W - 4.0, 18.0);
        for (dx, dy, color) in [(0.0, 1.0, rgba(0, 0, 0, 0.7)), (0.0, 0.0, rgba(255, 255, 255, 1.0))] {
            if let Some(b) = self.gfx.solid(color) {
                let brush: ID2D1Brush = b.into();
                let area = D2D_RECT_F { left: label.left + dx, top: label.top + dy, right: label.right + dx, bottom: label.bottom + dy };
                self.gfx.draw_text(&dc, &name, area, 12.0, 500, true, &brush);
            }
        }
        let _ = g.layer.end(&self.gfx);
    }
}
