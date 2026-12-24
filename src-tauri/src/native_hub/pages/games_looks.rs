//! The ways Games can lay out the library besides its grid: covers that turn as in Music, and
//! rows in the manner of the PS5, the Switch and the Xbox.

use super::games::Games;
use super::music::{ring_place, turned};
use super::Ctx;
use crate::gamer::{hm, Game, Ready};
use crate::native_bar::gfx::{rect, rgba, rounded, Gfx};
use crate::native_hub::ui::{th, Ui, C};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RIGHT, VK_UP};

const CYAN: C = (0, 224, 214, 1.0);
const GREEN: C = (16, 160, 40, 1.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Grid,
    Covers,
    Ps,
    Switch,
    Xbox,
}

impl Look {
    pub const ALL: [Look; 5] = [Look::Grid, Look::Covers, Look::Ps, Look::Switch, Look::Xbox];

    /// How it is kept in the settings.
    pub fn id(self) -> &'static str {
        ["grid", "covers", "ps", "switch", "xbox"][self as usize]
    }

    pub fn from_id(id: &str) -> Option<Look> {
        Self::ALL.into_iter().find(|l| l.id() == id)
    }

    pub fn name(self) -> &'static str {
        ["Grid", "Turning covers", "Like a PS5", "Like a Switch", "Like an Xbox"][self as usize]
    }

    /// How tall the game's own picture is behind it, in a window `h` tall (0: none).
    pub fn picture(self, h: f32, grid: f32) -> f32 {
        match self {
            Look::Grid => grid,
            Look::Switch => 0.0,
            _ => h,
        }
    }

    /// How much that picture is darkened.
    pub fn dim(self) -> f32 {
        match self {
            Look::Covers => 0.55,
            Look::Xbox => 0.45,
            _ => 0.0,
        }
    }

    /// A tiny picture of it.
    pub fn sketch(self, ui: &Ui, r: D2D_RECT_F, c: C) {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let bar = |x: f32, y: f32, bw: f32, bh: f32| ui.fill(rect(r.left + x * w, r.top + y * h, bw * w, bh * h), 1.5, c);
        match self {
            Look::Grid => (0..6).for_each(|i| bar((i % 3) as f32 * 0.36, (i / 3) as f32 * 0.54, 0.28, 0.46)),
            Look::Covers => {
                bar(0.0, 0.2, 0.14, 0.6);
                bar(0.18, 0.12, 0.14, 0.76);
                bar(0.36, 0.0, 0.28, 1.0);
                bar(0.68, 0.12, 0.14, 0.76);
                bar(0.86, 0.2, 0.14, 0.6);
            }
            Look::Ps => {
                bar(0.0, 0.0, 0.26, 0.4);
                (0..3).for_each(|i| bar(0.32 + i as f32 * 0.24, 0.0, 0.18, 0.28));
                bar(0.0, 0.66, 0.5, 0.12);
                bar(0.0, 0.86, 0.26, 0.14);
            }
            Look::Switch => {
                (0..3).for_each(|i| bar(i as f32 * 0.36, 0.1, 0.3, 0.5));
                (0..4).for_each(|i| bar(0.2 + i as f32 * 0.17, 0.8, 0.09, 0.14));
            }
            Look::Xbox => {
                bar(0.0, 0.0, 0.52, 0.62);
                (0..4).for_each(|i| bar(0.58 + (i % 2) as f32 * 0.22, (i / 2) as f32 * 0.34, 0.18, 0.28));
                (0..4).for_each(|i| bar(i as f32 * 0.26, 0.74, 0.21, 0.26));
            }
        }
    }
}

/// How far a row of tiles is pushed so that number `i` (each `each` wide) stays inside `view`.
fn row_off(i: usize, n: usize, each: f32, view: f32) -> f32 {
    let all = n as f32 * each;
    (i as f32 * each + each / 2.0 - view / 2.0).clamp(0.0, (all - view).max(0.0))
}

/// The game's store and your time in it.
fn facts(g: &Game) -> String {
    match g.minutes.filter(|m| *m > 0) {
        Some(m) => format!("{}  ·  {} played", g.store, hm(m * 60)),
        None => g.store.to_string(),
    }
}

impl Games {
    /// The arrows (and the wheel, where nothing scrolls): the next one to choose.
    fn move_by(&mut self, ui: &Ui, ctx: &mut Ctx, games: &[Game], at: usize, keys: &[u16], down: usize, wheel: bool, ring: bool) {
        let typing = ui.st.focus.is_some();
        let mut to = at as i64;
        for &k in keys {
            if self.enter(ctx, games, at, k, typing) || typing {
                continue;
            }
            to += match k {
                k if k == VK_LEFT.0 => -1,
                k if k == VK_RIGHT.0 => 1,
                k if k == VK_UP.0 => -(down as i64),
                k if k == VK_DOWN.0 => down as i64,
                _ => 0,
            };
        }
        if wheel && ui.input.wheel != 0.0 && ui.cover.is_none() {
            to += if ui.input.wheel < 0.0 { 1 } else { -1 };
        }
        let n = games.len() as i64;
        let to = if ring { to.rem_euclid(n) } else { to.clamp(0, n - 1) } as usize;
        if to != at {
            self.pick = Some(games[to].launch.clone());
        }
    }

    /// A click: chooses it, and starts the one already chosen.
    fn tap(&mut self, ctx: &mut Ctx, games: &[Game], i: usize, at: usize) {
        if i == at {
            crate::gamer::launch(ctx.app, &games[i]);
        }
        self.pick = Some(games[i].launch.clone());
    }

    /// The row glides to where it is going.
    fn glide(&mut self, ui: &mut Ui, to: f32, close: f32) -> f32 {
        self.at += (to - self.at) * 0.2;
        if (self.at - to).abs() < close {
            self.at = to;
        } else {
            ui.busy = true;
        }
        self.at
    }

    // —— as in Music ——

    /// A cover drawn once, with a little space around so its edges stay smooth when it turns.
    fn card(&mut self, ui: &mut Ui, g: &Game) -> Option<ID2D1Bitmap1> {
        if let Some(b) = self.cards.get(&g.launch) {
            return Some(b.clone());
        }
        let url = g.tall.as_ref().map(|u| format!("420|{u}"));
        let art = match &url {
            // (its picture is on the way)
            Some(u) => Some(ui.images.get(u)?),
            None => g.cover.as_ref().and_then(|c| ui.images.get(c)),
        };
        let (name, own) = (g.name.clone(), url.is_some());
        let (r, gr, b) = super::common::tone(&name);
        let made = ui.gfx.picture(320, 480, move |gfx, dc| {
            let all = rect(2.0, 2.0, 316.0, 476.0);
            if !gfx.push_rounded_clip(dc, rounded(all, 20.0)) {
                return;
            }
            if let Some(b) = gfx.solid(rgba(r, gr, b, 1.0)) {
                unsafe { dc.FillRectangle(&all, &b) };
            }
            if let Some(a) = &art {
                Gfx::draw_bitmap(dc, a, if own { all } else { rect(100.0, 130.0, 120.0, 120.0) }, 1.0, None);
            }
            if !own {
                if let Some(b) = gfx.solid(rgba(255, 255, 255, 0.95)) {
                    gfx.draw_wrapped(dc, &name, rect(28.0, 300.0, 264.0, 150.0), 26.0, 700, &b.into());
                }
            }
            Gfx::pop_clip(dc);
        })?;
        if self.cards.len() > 24 {
            self.cards.clear();
        }
        self.cards.insert(g.launch.clone(), made.clone());
        Some(made)
    }

    pub(super) fn turning(&mut self, ui: &mut Ui, ctx: &mut Ctx, games: &[Game], r: D2D_RECT_F, at: usize, keys: &[u16]) {
        // enough covers go round, as in Music
        let n = games.len();
        let ring = n >= 9;
        self.move_by(ui, ctx, games, at, keys, 0, true, ring);
        // the shortest way there
        let now = self.glide(ui, self.at + ring_place(at, self.at, n, ring), 0.002);
        let from = move |i: usize| ring_place(i, now, n, ring);
        let g = &games[at];
        let cx = (r.left + r.right) / 2.0;
        let ch = (r.bottom - r.top - 170.0).clamp(150.0, 520.0);
        let cw = ch / 1.5;
        let cy = r.top + 14.0 + ch / 2.0;
        let mut order: Vec<usize> = (0..n).filter(|i| from(*i).abs() < 4.5).collect();
        order.sort_by(|a, b| from(*b).abs().total_cmp(&from(*a).abs()));
        let spot = |i: usize| {
            let d = from(i);
            let side = d.clamp(-1.0, 1.0);
            (side, cx + side * cw * 0.78 + (d - side) * cw * 0.46, 1.0 - 0.14 * d.abs().min(1.0) - 0.04 * (d.abs() - 1.0).max(0.0), (4.5 - d.abs()).clamp(0.0, 1.0))
        };
        // which one is pointed at: the nearest wins
        let mut hit = None;
        for &i in order.iter().rev() {
            let (side, x, size, _) = spot(i);
            let (hw, hh) = (cw * size * (1.0 - 0.35 * side.abs()) / 2.0, ch * size / 2.0);
            let (hover, _, clicked) = ui.hit(rect(x - hw, cy - hh, hw * 2.0, hh * 2.0));
            if hover {
                hit = Some((i, clicked));
                break;
            }
        }
        for i in order {
            let (side, x, size, light) = spot(i);
            let Some(card) = self.card(ui, &games[i]) else { continue };
            let k = size * if hit.is_some_and(|(h, _)| h == i) { 1.02 } else { 1.0 };
            Gfx::draw_bitmap_3d(ui.dc, &card, rect(-cw * k / 2.0, -ch * k / 2.0, cw * k, ch * k), light, &turned(x, cy, -side * 0.85, cw * 3.2));
        }
        let y = cy + ch / 2.0 + 18.0;
        ui.text_center(&g.name, rect(r.left + 20.0, y, r.right - r.left - 40.0, 32.0), 23.0, 700, th::TEXT);
        ui.text_center(&facts(g), rect(r.left + 20.0, y + 34.0, r.right - r.left - 40.0, 20.0), 12.5, 500, th::SOFT);
        self.play(ui, ctx, g, cx - 74.0, y + 66.0, r.right - 20.0);
        if let Some((i, true)) = hit {
            self.tap(ctx, games, i, at);
        }
    }

    // —— like a PS5 ——

    pub(super) fn ps(&mut self, ui: &mut Ui, ctx: &mut Ctx, games: &[Game], r: D2D_RECT_F, at: usize, keys: &[u16]) {
        self.move_by(ui, ctx, games, at, keys, 0, true, false);
        let now = self.glide(ui, at as f32, 0.003);
        let (small, big, gap) = (76.0, 122.0, 12.0);
        let (left, top) = (r.left + 48.0, r.top + 18.0);
        let mut hit = None;
        // the chosen one stands at the left, bigger; those before it slide out
        for (i, g) in games.iter().enumerate() {
            let d = i as f32 - now;
            let near = (1.0 - d.abs()).max(0.0);
            let s = small + (big - small) * near;
            let x = if d <= 0.0 { left + d * (small + gap) } else { left + d.min(1.0) * (big + gap) + (d - 1.0).max(0.0) * (small + gap) };
            if x > r.right || x + s < r.left {
                continue;
            }
            let t = rect(x, top, s, s);
            let (hover, _, clicked) = ui.hit(t);
            self.square(ui, g, t, 14.0);
            if i == at {
                ui.stroke(rect(x - 4.0, top - 4.0, s + 8.0, s + 8.0), 18.0, (255, 255, 255, 0.95 * near), 2.5);
            } else if hover {
                ui.stroke(t, 14.0, (255, 255, 255, 0.5), 1.5);
            }
            if clicked {
                hit = Some(i);
            }
        }
        let g = &games[at];
        // its name, beside it under the small ones
        ui.text(&g.name, rect(left + big + 20.0, top + small + 18.0, r.right - left - big - 60.0, 26.0), 16.0, 600, th::TEXT);
        // and large at the bottom, where the picture is dark
        let y = r.bottom - 92.0;
        ui.text(&g.name, rect(left, y - 104.0, r.right - left - 48.0, 60.0), 42.0, 700, th::TEXT);
        ui.text(&facts(g), rect(left, y - 40.0, r.right - left - 48.0, 22.0), 14.0, 500, th::SOFT);
        self.play(ui, ctx, g, left, y, r.right - 48.0);
        if let Some(i) = hit {
            self.tap(ctx, games, i, at);
        }
    }

    /// A game as a square: its tall cover cut in the middle, or its icon.
    fn square(&self, ui: &mut Ui, g: &Game, r: D2D_RECT_F, radius: f32) {
        let (cr, cg, cb) = super::common::tone(&g.name);
        ui.fill(r, radius, (cr, cg, cb, 1.0));
        match (&g.tall, &g.cover) {
            (Some(u), _) => {
                ui.image(&format!("420|{u}"), r, radius);
            }
            (_, Some(c)) => {
                let s = (r.right - r.left) * 0.5;
                ui.image(c, rect((r.left + r.right - s) / 2.0, (r.top + r.bottom - s) / 2.0, s, s), 10.0);
            }
            _ => ui.icon("gamepad", (r.left + r.right) / 2.0 - 16.0, (r.top + r.bottom) / 2.0 - 16.0, 32.0, th::SOFT),
        }
        if g.ready != Ready::Yes {
            ui.fill(r, radius, (0, 0, 0, if g.ready == Ready::Update { 0.12 } else { 0.45 }));
        }
    }

    // —— like a Switch ——

    pub(super) fn switch(&mut self, ui: &mut Ui, ctx: &mut Ctx, games: &[Game], r: D2D_RECT_F, at: usize, keys: &[u16]) {
        self.move_by(ui, ctx, games, at, keys, 0, true, false);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let s = (h * 0.44).clamp(150.0, 340.0);
        let each = s + 14.0;
        let view = w - 96.0;
        let off = self.glide(ui, row_off(at, games.len(), each, view), 0.4);
        // a few games stand in the middle
        let left = r.left + 48.0 + ((view - games.len() as f32 * each + 14.0) / 2.0).max(0.0);
        let top = r.top + (h - s) * 0.36;
        let mut hit = None;
        for (i, g) in games.iter().enumerate() {
            let x = left + i as f32 * each - off;
            if x > r.right || x + s < r.left {
                continue;
            }
            let t = rect(x, top, s, s);
            let (hover, _, clicked) = ui.hit(t);
            self.square(ui, g, t, 3.0);
            if i == at {
                ui.stroke(rect(x - 6.0, top - 6.0, s + 12.0, s + 12.0), 8.0, CYAN, 4.0);
                let tw = ui.width(&g.name, 17.0, 600);
                let nx = (x + s / 2.0 - tw / 2.0).clamp(r.left + 24.0, (r.right - tw - 24.0).max(r.left + 24.0));
                ui.text(&g.name, rect(nx, top - 42.0, tw + 4.0, 26.0), 17.0, 600, if crate::native_hub::ui::glass() { (170, 255, 248, 1.0) } else { CYAN });
            } else if hover {
                ui.stroke(t, 3.0, (255, 255, 255, 0.6), 2.0);
            }
            if clicked {
                hit = Some(i);
            }
        }
        let g = &games[at];
        let y = top + s + 40.0;
        ui.text_center(&facts(g), rect(r.left, y - 24.0, w, 20.0), 12.5, 500, th::SOFT);
        self.play(ui, ctx, g, (r.left + r.right) / 2.0 - 74.0, y + 6.0, r.right - 24.0);
        // the line along the bottom
        ui.fill(rect(r.left + 28.0, r.bottom - 48.0, w - 56.0, 1.0), 0.0, (255, 255, 255, 0.5));
        ui.icon("gamepad", r.left + 40.0, r.bottom - 36.0, 22.0, th::SOFT);
        ui.text_right("Arrows  Choose      Enter  Start", r.right - 40.0, r.bottom - 40.0, 30.0, 13.0, 600, th::TEXT);
        if let Some(i) = hit {
            self.tap(ctx, games, i, at);
        }
    }

    // —— like an Xbox ——

    /// A wide tile with the game's name along the bottom.
    fn wide(&self, ui: &mut Ui, g: &Game, r: D2D_RECT_F, size: f32) {
        let (cr, cg, cb) = super::common::tone(&g.name);
        ui.fill(r, 6.0, (cr, cg, cb, 1.0));
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if g.tall.is_some() {
            if let Some(c) = &g.cover {
                ui.image(&format!("640|{c}"), r, 6.0);
            }
            if g.ready != Ready::Yes {
                ui.fill(r, 6.0, (0, 0, 0, if g.ready == Ready::Update { 0.12 } else { 0.45 }));
            }
        } else {
            let s = (h * 0.42).min(64.0);
            if let Some(c) = &g.cover {
                ui.image(c, rect(r.left + (w - s) / 2.0, r.top + h * 0.38 - s / 2.0, s, s), 8.0);
            }
        }
        // the names of wide covers are in the picture
        if size > 0.0 && g.tall.is_none() {
            ui.text_center(&g.name, rect(r.left + 8.0, r.bottom - 32.0, w - 16.0, 24.0), size, 600, th::TEXT);
        }
    }

    pub(super) fn xbox(&mut self, ui: &mut Ui, ctx: &mut Ctx, games: &[Game], r: D2D_RECT_F, at: usize, keys: &[u16]) {
        let (x, w) = (r.left + 40.0, r.right - r.left - 80.0);
        let gap = 10.0;
        let cols = ((w + gap) / (200.0 + gap)).floor().max(3.0) as usize;
        self.move_by(ui, ctx, games, at, keys, cols, false, false);
        let off = ui.begin_scroll("games-xbox", r);
        let g = &games[at];
        let mut hit = None;

        // —— the chosen one, with four you played lately ——
        let bh = ((r.bottom - r.top) * 0.44).clamp(190.0, 380.0);
        let bw = (w * 0.56).min(bh * 2.14);
        let big = rect(x, r.top + 10.0, bw, bh);
        self.wide(ui, g, big, 16.0);
        if let Some(b) = ui.gfx.gradient((0.0, big.top + bh * 0.4), (0.0, big.bottom), &[(0.0, rgba(0, 0, 0, 0.0)), (1.0, rgba(0, 0, 0, 0.85))]) {
            unsafe { ui.dc.FillRectangle(&big, &b) };
        }
        ui.stroke(big, 6.0, (255, 255, 255, 0.85), 2.5);
        ui.text(&g.name, rect(big.left + 20.0, big.bottom - 104.0, bw - 40.0, 28.0), 20.0, 700, th::TEXT);
        self.play(ui, ctx, g, big.left + 20.0, big.bottom - 60.0, big.right - 12.0);
        let (sx, sw) = (big.right + gap, x + w - big.right - gap);
        let (tw, thh) = ((sw - gap) / 2.0, (bh - gap) / 2.0);
        for (k, i) in (0..games.len()).filter(|i| *i != at).take(4).enumerate() {
            let t = rect(sx + (k % 2) as f32 * (tw + gap), big.top + (k / 2) as f32 * (thh + gap), tw, thh);
            hit = self.xbox_tile(ui, &games[i], t, false).then_some(i).or(hit);
        }

        // —— everything ——
        let mut y = big.bottom + 26.0;
        ui.fill(rect(x, y + 4.0, 4.0, 18.0), 2.0, GREEN);
        ui.text("My games", rect(x + 14.0, y, 300.0, 26.0), 16.0, 700, th::TEXT);
        y += 38.0;
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = cw * 0.467;
        for (i, g) in games.iter().enumerate() {
            let t = rect(x + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (ch + gap), cw, ch);
            if t.bottom - off < r.top || t.top - off > r.bottom {
                continue;
            }
            hit = self.xbox_tile(ui, g, t, i == at).then_some(i).or(hit);
        }
        y += games.len().div_ceil(cols) as f32 * (ch + gap);
        ui.end_scroll("games-xbox", y - r.top + 20.0);
        if let Some(i) = hit {
            self.tap(ctx, games, i, at);
        }
    }

    fn xbox_tile(&self, ui: &mut Ui, g: &Game, t: D2D_RECT_F, on: bool) -> bool {
        let (hover, _, clicked) = ui.hit(t);
        self.wide(ui, g, t, 12.0);
        if on || hover {
            ui.stroke(t, 6.0, if on { GREEN } else { (255, 255, 255, 0.6) }, if on { 3.0 } else { 2.0 });
        }
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_are_kept_by_name() {
        for l in Look::ALL {
            assert_eq!(Look::from_id(l.id()), Some(l));
        }
        assert!(Look::from_id("other").is_none());
    }

    #[test]
    fn the_chosen_one_stays_in_the_row() {
        // ten tiles of 100 in 400: the first and the last stand at the ends
        assert_eq!((row_off(0, 10, 100.0, 400.0), row_off(9, 10, 100.0, 400.0), row_off(5, 10, 100.0, 400.0)), (0.0, 600.0, 350.0));
        assert_eq!(row_off(2, 3, 100.0, 400.0), 0.0);
    }
}
