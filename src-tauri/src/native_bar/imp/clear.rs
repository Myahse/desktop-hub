//! Clear glass for the taskbar, its panels and the island: nothing painted behind them but a
//! breath of tint, and curved edges that bend what is really there, live, as the Hub's windows
//! do (native_hub/behind.rs, lens.rs). All three share one wallpaper and the same live
//! pictures; none are held while a game or a full-screen app is on.

use super::*;
use crate::native_hub::behind::{known, Wall, Watch};
use crate::native_hub::lens::{Place, Rim, Waves};
use crate::native_hub::ui;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, WINEVENT_OUTOFCONTEXT};

/// A window came to the front, or is being moved (wParam: 1 begins, 2 ends).
pub(super) const WM_APP_WINDOWS: u32 = WM_APP + 59;

pub(super) const BAR: usize = 0;
pub(super) const ISLAND: usize = 1;
pub(super) const PANEL: usize = 2;

type Shown = (isize, Vec<Rim>, Vec<Place>, (u32, u32), Option<Waves>);

#[derive(Default)]
struct Piece {
    /// The app windows behind it, the nearest first.
    behind: Vec<(isize, [i32; 4])>,
    /// Its tint: now, and what it glides to. Over a window, only as much as the writing needs
    /// to read on what is there.
    thick: f32,
    thick_to: f32,
    shown: Option<Shown>,
    /// Where it is: its window on the screen, and the piece in it.
    area: Option<(RECT, [f32; 4])>,
    /// Over a window: how bright that is and how much that varies, and whether dark writing
    /// suits it.
    seen: Option<(f32, f32)>,
    pale: bool,
    covered: bool,
    /// Something looks different behind it since then.
    stale: bool,
}

#[derive(Default)]
pub(super) struct Clear {
    wall: Option<Wall>,
    watch: Watch,
    pieces: [Piece; 3],
    hook: Option<HWINEVENTHOOK>,
    /// Windows are looked at every frame until then.
    until: Option<Instant>,
    dragged: bool,
    /// The lyrics on the desktop: there, and light.
    words: Option<bool>,
    /// When the brightness behind was last looked at.
    gauged: Option<Instant>,
}

impl Clear {
    pub(super) fn thick(&self, which: usize) -> f32 {
        self.pieces[which].thick
    }

    /// Dark writing on this piece, or white?
    pub(super) fn pale(&self, which: usize) -> bool {
        let p = &self.pieces[which];
        if p.covered { p.pale } else { ui::bright() }
    }

    /// Looks how bright it is behind the pieces that have a window there: a few times a
    /// second at most, and only when something changed. `first`: only those not yet looked at.
    fn gauge(&mut self, gfx: &Gfx, mon: &RECT, first: bool) -> bool {
        let soon = self.gauged.is_some_and(|t| t.elapsed() < Duration::from_millis(250));
        let mut changed = false;
        for i in 0..self.pieces.len() {
            let p = &self.pieces[i];
            if !p.covered || (p.seen.is_some() && (first || soon || !p.stale)) {
                continue;
            }
            let Some((win, area)) = p.area else { continue };
            let at = (win.left, win.top);
            let Some((lens, place)) = self.wall.as_ref().and_then(|w| Some((w.lens.as_ref()?, w.place(mon, at)?))) else { continue };
            let live: Vec<_> = self.watch.pieces(at).into_iter().filter(|l| l.0 == crate::native_desk::window() || p.behind.iter().any(|b| b.0 == l.0)).collect();
            if !live.iter().any(|l| p.behind.iter().any(|b| b.0 == l.0)) {
                // (its picture is still on its way)
                continue;
            }
            let live: Vec<_> = live.into_iter().map(|l| (l.1, l.2)).collect();
            // (the island reaches up over the screen's edge)
            let area = [area[0], area[1].max(0.0), area[2], (area[3] + area[1].min(0.0)).max(1.0)];
            let Ok(now) = lens.bright(gfx, area, place, &live) else { continue };
            self.gauged = Some(Instant::now());
            let p = &mut self.pieces[i];
            p.stale = false;
            if ui::differs(p.seen, now) {
                p.seen = Some(now);
                p.pale = ui::pale_over(now.0, p.pale);
                changed = true;
            }
        }
        changed
    }

    /// The tint each piece needs now.
    fn aim(&mut self) {
        for (i, p) in self.pieces.iter_mut().enumerate() {
            let need = |pale| ui::tint_for(p.seen, pale);
            p.thick_to = match (i, p.covered) {
                (ISLAND, true) => need(false).max(0.2),
                (ISLAND, false) => if ui::bright() { 0.52 } else { 0.24 },
                // (a page's own writing would run through the panel's)
                (PANEL, true) => need(p.pale).max(0.5),
                (PANEL, false) => if ui::bright() { 0.22 } else { 0.26 },
                // (the bar's own sheen does for some of it)
                (_, true) => if p.pale { (need(true) - 0.2).max(0.0) } else { need(false) },
                (_, false) => 0.0,
            };
        }
    }

    /// Draws the bent edges of one piece (seen at the next commit). `win`: where its window is
    /// on the screen; `fresh`: something behind looks different now.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(&mut self, gfx: &Gfx, which: usize, layer: &mut Layer, hwnd: HWND, mon: &RECT, win: RECT, rim: Rim, waves: Option<Waves>, fresh: bool) -> bool {
        let at = (win.left, win.top);
        self.pieces[which].area = Some((win, rim.r));
        if self.wall.as_ref().and_then(|w| w.lens.as_ref().and(w.place(mon, at))).is_none() {
            // (a colour, tiles…: nothing to bend, and nothing of the last one stays)
            self.none(which, layer);
            return false;
        }
        let Some(sheet) = layer.back.as_mut() else { return false };
        let Some((lens, place)) = self.wall.as_ref().and_then(|w| Some((w.lens.as_ref()?, w.place(mon, at)?))) else { return false };
        let piece = &mut self.pieces[which];
        let live = self.watch.pieces(at);
        // (only those behind this one)
        let live: Vec<_> = live.into_iter().filter(|l| l.0 == crate::native_desk::window() || piece.behind.iter().any(|b| b.0 == l.0)).collect();
        let rims = known(&[rim], &piece.behind, &live, at);
        let size = ((win.right - win.left).max(1) as u32, (win.bottom - win.top).max(1) as u32);
        let places = std::iter::once(place).chain(live.iter().map(|l| l.2)).collect();
        let now: Shown = (hwnd.0 as isize, rims, places, size, waves);
        if !fresh && sheet.surface.is_some() && piece.shown.as_ref() == Some(&now) {
            return false;
        }
        let live: Vec<_> = live.into_iter().map(|l| (l.1, l.2)).collect();
        if lens.draw(gfx, sheet, size, &now.1, now.4.as_ref(), place, &live, ui::light_at(&win, mon)).is_err() {
            return false;
        }
        piece.shown = Some(now);
        piece.stale = true;
        true
    }

    /// Takes the bent edges off a piece that isn't glass (any more).
    pub(super) fn none(&mut self, which: usize, layer: &mut Layer) {
        self.pieces[which].shown = None;
        if let Some(s) = layer.back.as_mut().filter(|s| s.surface.is_some()) {
            s.surface = None;
            let _ = unsafe { s.on.SetContent(None) };
        }
    }

    pub(super) fn step(&mut self, dt: f32) -> bool {
        let mut moving = false;
        for p in &mut self.pieces {
            let next = p.thick + (p.thick_to - p.thick) * (1.0 - (-dt * 12.0).exp());
            if (next - p.thick_to).abs() > 0.004 {
                p.thick = next;
                moving = true;
            } else if p.thick != p.thick_to {
                // (the last of it has to be drawn too)
                p.thick = p.thick_to;
                moving = true;
            }
        }
        moving
    }
}

impl Drop for Clear {
    fn drop(&mut self) {
        if let Some(h) = self.hook.take() {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
}

unsafe extern "system" fn on_window(_: HWINEVENTHOOK, event: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == 0 {
        let what = match event {
            EVENT_SYSTEM_MOVESIZESTART => 1,
            EVENT_SYSTEM_MOVESIZEEND => 2,
            EVENT_SYSTEM_FOREGROUND | EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => 0,
            // (menus, every click…)
            _ => return,
        };
        let h = BAR_HWND.load(Ordering::SeqCst);
        let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP_WINDOWS, WPARAM(what), LPARAM(0));
    }
}

impl Bar {
    /// Is the island of clear glass?
    pub(super) fn island_clear(&self) -> bool {
        self.prefs.island == "glass" || (self.prefs.island == "theme" && self.th.glass)
    }

    /// Looks again at what lies behind each piece: twice a second, and every frame while a
    /// window moves. True if anything is different now.
    pub(super) fn glass_look(&mut self) -> bool {
        let (bar, isl) = (self.th.glass, self.island_clear());
        // (LUCENT_PROBE_FLAT: without the bent edges, to measure what they cost)
        if !bar && !isl || std::env::var_os("LUCENT_PROBE_FLAT").is_some() {
            if self.clear.wall.is_some() || self.clear.hook.is_some() {
                self.clear = Clear::default();
            }
            return false;
        }
        if self.clear.hook.is_none() {
            let h = unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, None, Some(on_window), 0, 0, WINEVENT_OUTOFCONTEXT) };
            self.clear.hook = (!h.is_invalid()).then_some(h);
        }
        let words = crate::lyric_desk::bright();
        let mut changed = std::mem::replace(&mut self.clear.words, words) != words;
        let path = if self.clear.wall.is_none() || self.wall_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.wall_checked = Some(Instant::now());
            Some(crate::native_hub::behind::which_wall())
        } else {
            None
        };
        if path.is_some_and(|p| self.clear.wall.as_ref().is_none_or(|w| w.which != p)) {
            ui::read_wallpaper(&self.gfx);
            self.clear.wall = Some(Wall::load(&self.gfx));
            for p in &mut self.clear.pieces {
                p.shown = None;
            }
            changed = true;
        }
        let quiet = self.fullscreen || crate::game_mode::active() || SUSPEND.load(Ordering::SeqCst);
        let windows = [
            (bar && self.visible).then_some(self.hwnd),
            self.island.as_ref().filter(|i| isl && i.is_shown()).map(|i| i.hwnd),
            self.popover.as_ref().filter(|p| bar && p.closing.is_none()).map(|p| p.hwnd),
        ];
        let mut want: Vec<(isize, RECT)> = Vec::new();
        let leaving = self.popover.as_ref().is_some_and(|p| p.closing.is_some());
        for (i, (piece, hwnd)) in self.clear.pieces.iter_mut().zip(windows).enumerate() {
            if i == PANEL && leaving {
                // (it goes as it was)
                continue;
            }
            let (thick, behind) = hwnd.map(ui::covered).unwrap_or_default();
            let mut r = RECT::default();
            if let Some(h) = hwnd.filter(|h| !quiet && unsafe { GetWindowRect(*h, &mut r) }.is_ok()) {
                let _ = h;
                for w in ui::wanted(&behind, r) {
                    // (one picture for all that need it: as far as the furthest of them)
                    match want.iter_mut().find(|x| x.0 == w.0) {
                        Some(x) => (x.1.right, x.1.bottom) = (x.1.right.max(w.1.right), x.1.bottom.max(w.1.bottom)),
                        None => want.push(w),
                    }
                }
            }
            changed |= piece.behind != behind || piece.covered != thick;
            if !thick {
                piece.seen = None;
            } else if piece.seen.is_none() {
                piece.pale = !behind.first().is_some_and(|w| ui::says_dark(w.0));
            }
            (piece.behind, piece.covered) = (behind, thick);
        }
        changed |= self.clear.watch.follow(&self.gfx, self.hwnd, &want);
        changed | self.glass_suits(false)
    }

    /// The writing and the tint that suit what is behind each piece. True if that changed.
    fn glass_suits(&mut self, first: bool) -> bool {
        let mut changed = self.clear.gauge(&self.gfx, &self.mon, first);
        self.clear.aim();
        if self.th.glass && self.th.light != self.clear.pale(BAR) {
            self.th = clear_glass(self.clear.pale(BAR));
            // (its writing at once, too)
            self.content_drawn = None;
            changed = true;
        }
        // (it glides there)
        self.moving |= changed || self.clear.pieces.iter().any(|p| p.thick != p.thick_to);
        changed
    }

    /// Draws the bent edges again, and nothing else.
    pub(super) fn glass_again(&mut self, fresh: bool) {
        let mut any = self.bar_edges(fresh);
        if let Some(mut isl) = self.island.take() {
            any |= isl.is_shown() && self.island_edges(&mut isl, fresh);
            self.island = Some(isl);
        }
        any |= self.panel_edges(fresh);
        if any {
            let _ = unsafe { self.gfx.raw().1.Commit() };
        }
    }

    pub(super) fn bar_edges(&mut self, fresh: bool) -> bool {
        if !self.th.glass {
            self.clear.none(BAR, &mut self.layer);
            return false;
        }
        let Some((left, top, w, h)) = self.placed.filter(|_| self.visible) else { return false };
        let head = self.head_px();
        let s = self.scale;
        // the outline rides the music and rises under the pointer: so do its bent edges
        let still = self.wave_a <= 0.0 && self.wave_beats.is_empty() && self.bulge_a.abs() < 0.002;
        let waves = (!still).then(|| {
            let at = |i: usize| self.rects.width * i as f32 / 63.0;
            Waves { up: std::array::from_fn(|i| self.lift_at(at(i)) * s), low: std::array::from_fn(|i| self.low_lift(at(i)) * s) }
        });
        let rim = Rim { r: [0.0, head as f32, w as f32, h as f32], radius: h as f32 / 2.0, deep: h as f32 * 0.34, clip: None };
        let win = RECT { left, top: top - head, right: left + w, bottom: top + h };
        self.clear.draw(&self.gfx, BAR, &mut self.layer, self.hwnd, &self.mon, win, rim, waves, fresh)
    }

    pub(super) fn panel_edges(&mut self, fresh: bool) -> bool {
        let Some(p) = self.popover.as_mut() else { return false };
        if !self.th.glass {
            self.clear.none(PANEL, &mut p.layer);
            return false;
        }
        let (win, rim) = (p.screen, p.rim());
        self.clear.draw(&self.gfx, PANEL, &mut p.layer, p.hwnd, &self.mon, win, rim, None, fresh)
    }

    /// WM_APP_WINDOWS, and new live pictures.
    pub(super) fn glass_message(&mut self, msg: u32, what: usize) {
        if msg == WM_APP_WINDOWS {
            match what {
                1 => self.clear.dragged = true,
                2 => self.clear.dragged = false,
                _ => {}
            }
            // (Windows' own animations, too)
            self.clear.until = Some(Instant::now() + Duration::from_millis(450));
            let fresh = self.glass_look();
            self.glass_again(fresh);
        } else if self.clear.watch.waiting() && self.clear.watch.look(&self.gfx) {
            self.glass_suits(true);
            self.glass_again(true);
        }
    }

    /// Is a window being moved, so that the glass has to keep up with it?
    pub(super) fn glass_follows(&self) -> bool {
        self.clear.hook.is_some() && (self.clear.dragged || self.clear.until.is_some_and(|t| Instant::now() < t))
    }

    /// Called at every picture the screen shows, while anything moves.
    pub(super) fn glass_follow(&mut self) {
        if !self.glass_follows() {
            return self.glass_message(0, 0);
        }
        // (a window that went while it was being moved never says it ended)
        let held = |k| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(k) } < 0;
        if self.clear.dragged && !held(1) && !held(2) && self.clear.until.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            self.clear.dragged = false;
        }
        let t0 = Instant::now();
        let fresh = self.glass_look();
        self.glass_again(fresh);
        probe_glass(t0.elapsed());
    }
}

/// LUCENT_PROBE_GLASS=1 (testing): how often the glass follows, and how long that takes.
fn probe_glass(took: Duration) {
    static ACC: Mutex<(Option<Instant>, u32, Duration, Duration)> = Mutex::new((None, 0, Duration::ZERO, Duration::ZERO));
    if std::env::var_os("LUCENT_PROBE_GLASS").is_none() {
        return;
    }
    let Ok(mut a) = ACC.lock() else { return };
    let since = *a.0.get_or_insert_with(Instant::now);
    (a.1, a.2, a.3) = (a.1 + 1, a.2 + took, a.3.max(took));
    let s = since.elapsed().as_secs_f32();
    if s >= 1.0 {
        crate::boot_log::step(&format!("glass follows {:.0}/s, {:.2} ms each, worst {:.2}", a.1 as f32 / s, a.2.as_secs_f32() * 1000.0 / a.1 as f32, a.3.as_secs_f32() * 1000.0));
        *a = (None, 0, Duration::ZERO, Duration::ZERO);
    }
}
