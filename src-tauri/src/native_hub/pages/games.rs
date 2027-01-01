//! Games, a window of its own (`own_window`): your whole library in covers over the chosen
//! game's own picture. A game starts from here while its launcher stays out of the way
//! (`game_start`). Beside it: your play time, and your friends with the games free to keep.

use super::common::{chip, empty, open_url, section, segmented};
use super::games_looks::Look;
use super::{Ctx, Slot};
use crate::game_start::Phase;
use crate::gamer::{hm, Freebie, Friend, Game, Ready};
use crate::native_bar::gfx::{rect, rgba};
use crate::native_hub::own_window::GAMES;
use crate::db::{get_setting, set_setting, DbState};
use crate::native_hub::ui::{id, th, Btn, Ui};
use tauri::Manager;
use crate::recent::Played;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_F11, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};

/// Behind everything.
const BLACK: (u8, u8, u8) = (8, 8, 12);
/// Room left at the top right for the window's own buttons.
const BUTTONS: f32 = 92.0;
const TABS: [&str; 4] = ["Library", "Activity", "Friends", "Accounts"];
const LOOK_KEY: &str = "games_look";

struct State {
    session: Option<(String, Duration)>,
    week: Vec<(String, u64)>,
    played: Vec<Played>,
    /// name, battery, on a cable, charging
    pads: Vec<(String, Option<u8>, bool, bool)>,
    friends: Option<Vec<Friend>>,
    free: Vec<Freebie>,
    ram: (u64, u64),
    boost: bool,
}

/// The Steam account, as it is typed in.
#[derive(Default)]
struct Account {
    read: bool,
    id: String,
    key: String,
    connected: bool,
    asking: bool,
    note: Option<String>,
    answer: Option<Slot<Result<String, String>>>,
}

/// A controller: what was held a moment ago, and since when.
#[derive(Default)]
struct Pad {
    held: u16,
    since: Option<Instant>,
    looked: Option<Instant>,
    there: bool,
}

pub struct Games {
    library: Option<Vec<Game>>,
    library_slot: Slot<Vec<Game>>,
    library_asked: Option<Instant>,
    state: Option<State>,
    state_slot: Slot<State>,
    state_asked: Option<Instant>,
    search: String,
    tab: usize,
    /// The chosen game (what starts it), and the picture behind the page.
    pub(super) pick: Option<String>,
    /// How the library is laid out, and whether its list is open.
    pub(super) look: Option<Look>,
    looks_open: bool,
    /// Where the row of covers stands, on its way to the chosen one.
    pub(super) at: f32,
    pub cards: std::collections::HashMap<String, windows::Win32::Graphics::Direct2D::ID2D1Bitmap1>,
    pad: Pad,
    account: Account,
    behind: Option<(String, Instant)>,
    /// The same for a game without one: its icon, enlarged and softened.
    soft: Option<(String, windows::Win32::Graphics::Direct2D::ID2D1Bitmap1)>,
    /// LUCENT_PROBE_MUSIC (testing): "tab:1", "pick:name", "start:name".
    probe: String,
}

fn cover(ui: &mut Ui, url: Option<&str>, r: D2D_RECT_F, name: &str) {
    let (cr, cg, cb) = super::common::tone(name);
    ui.fill(r, 10.0, (cr, cg, cb, 1.0));
    let drawn = url.filter(|u| !u.is_empty()).is_some_and(|u| ui.image(u, r, 10.0));
    if !drawn {
        let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
        ui.text_center(&initials, r, 20.0, 700, (255, 255, 255, 0.7));
    }
}

/// The games you played last come first; the others stay in order (most played first).
fn lately_first(games: &mut [Game], played: &[Played]) {
    games.sort_by_key(|g| played.iter().position(|p| p.name.eq_ignore_ascii_case(&g.name)).unwrap_or(usize::MAX));
}

/// Where the arrows lead from tile `i` of `n`, `cols` in a row.
fn step(i: usize, n: usize, cols: usize, key: u16) -> usize {
    let to = match key {
        k if k == VK_LEFT.0 => i.saturating_sub(1),
        k if k == VK_RIGHT.0 => i + 1,
        k if k == VK_UP.0 => i.checked_sub(cols).unwrap_or(i),
        k if k == VK_DOWN.0 => if i + cols < n { i + cols } else { i },
        _ => i,
    };
    to.min(n.saturating_sub(1))
}

impl Pad {
    /// What a controller asks for, as keys. Only looked at while the window is used.
    fn keys(&mut self, ui: &mut Ui) -> Vec<u16> {
        use windows::Win32::UI::Input::XboxController::*;
        if !GAMES.in_front() || (!self.there && self.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(4))) {
            return Vec::new();
        }
        self.looked = Some(Instant::now());
        self.there = false;
        let mut now = 0u16;
        for i in 0..4u32 {
            let mut st = XINPUT_STATE::default();
            if unsafe { XInputGetState(i, &mut st) } == 0 {
                self.there = true;
                let g = st.Gamepad;
                now |= g.wButtons.0;
                // the left stick, pushed well to a side
                for (on, b) in [(g.sThumbLX < -18000, XINPUT_GAMEPAD_DPAD_LEFT), (g.sThumbLX > 18000, XINPUT_GAMEPAD_DPAD_RIGHT), (g.sThumbLY > 18000, XINPUT_GAMEPAD_DPAD_UP), (g.sThumbLY < -18000, XINPUT_GAMEPAD_DPAD_DOWN)] {
                    now |= if on { b.0 } else { 0 };
                }
            }
        }
        if !self.there {
            self.held = 0;
            return Vec::new();
        }
        ui.wake_in(40);
        let fresh = now & !self.held;
        // held down, a direction goes on
        let again = now == self.held && self.since.is_some_and(|t| t.elapsed() > Duration::from_millis(420));
        if fresh != 0 || now == 0 {
            self.since = Some(Instant::now());
        } else if again {
            self.since = Some(Instant::now() - Duration::from_millis(300));
        }
        self.held = now;
        let arrows = [(XINPUT_GAMEPAD_DPAD_LEFT, VK_LEFT), (XINPUT_GAMEPAD_DPAD_RIGHT, VK_RIGHT), (XINPUT_GAMEPAD_DPAD_UP, VK_UP), (XINPUT_GAMEPAD_DPAD_DOWN, VK_DOWN)];
        let mut out: Vec<u16> = arrows.iter().filter(|(b, _)| (if again { now } else { fresh }) & b.0 != 0).map(|(_, k)| k.0).collect();
        if fresh & XINPUT_GAMEPAD_A.0 != 0 {
            out.push(VK_RETURN.0);
        }
        if fresh & XINPUT_GAMEPAD_Y.0 != 0 {
            out.push(VK_F11.0);
        }
        out
    }
}

impl Games {
    pub fn new() -> Self {
        Self {
            library: None,
            library_slot: Slot::new(),
            library_asked: None,
            state: None,
            state_slot: Slot::new(),
            state_asked: None,
            search: String::new(),
            tab: 0,
            pick: None,
            look: None,
            looks_open: false,
            at: 0.0,
            cards: Default::default(),
            pad: Pad::default(),
            account: Account::default(),
            behind: None,
            soft: None,
            probe: std::env::var("LUCENT_PROBE_MUSIC").unwrap_or_default(),
        }
    }

    /// A panel is open over the page.
    pub fn wants_clicks(&self) -> bool {
        self.looks_open
    }

    fn read(&mut self, app: &tauri::AppHandle) {
        if self.look.is_none() {
            let saved = app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), LOOK_KEY).ok());
            self.look = Some(saved.and_then(|s| Look::from_id(&s)).unwrap_or(Look::Grid));
            crate::gamer::read_account(app);
        }
        if let Some(l) = self.library_slot.take() {
            self.library = Some(l);
        }
        if let Some(s) = self.state_slot.take() {
            self.state = Some(s);
        }
        if self.library_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) {
            self.library_asked = Some(Instant::now());
            self.library_slot.load(crate::gamer::library);
        }
        if self.state_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.state_asked = Some(Instant::now());
            let app = app.clone();
            self.state_slot.load(move || {
                let mut week: Vec<(String, u64)> = crate::gamer::week_times(&app).into_iter().collect();
                week.sort_by(|a, b| b.1.cmp(&a.1));
                State {
                    session: crate::gamer::session(),
                    week,
                    played: crate::recent::games(&app),
                    pads: crate::gamer::controllers()
                        .into_iter()
                        .map(|(n, b, w)| (n, b, w, false))
                        .chain(crate::pads::sony().into_iter().map(|p| (p.name.to_string(), p.battery, p.wired, p.charging)))
                        .collect(),
                    friends: crate::gamer::friends_set_up(&app).then(|| crate::gamer::friends(&app)),
                    free: crate::gamer::free_games(),
                    ram: crate::memory::now(),
                    boost: crate::gamer::boost_on(&app),
                }
            });
        }
    }

    /// LUCENT_PROBE_MUSIC (testing), once the library is there.
    fn probe(&mut self, app: &tauri::AppHandle) {
        if self.probe.is_empty() || self.library.is_none() {
            return;
        }
        for part in std::mem::take(&mut self.probe).split(',') {
            let Some((what, arg)) = part.split_once(':') else { continue };
            let game = self.library.iter().flatten().find(|g| g.name.eq_ignore_ascii_case(arg)).cloned();
            match (what, game) {
                ("tab", _) => self.tab = arg.parse().unwrap_or(0).min(TABS.len() - 1),
                ("look", _) => self.look = Look::from_id(arg).or(self.look),
                ("looks", _) => self.looks_open = true,
                ("pick", Some(g)) => self.pick = Some(g.launch),
                ("start", Some(g)) => {
                    self.pick = Some(g.launch.clone());
                    crate::gamer::launch(app, &g);
                }
                _ => {}
            }
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        self.read(ctx.app);
        self.probe(ctx.app);
        ui.wake_in(5000);
        let a = ctx.area;
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        let mut games: Vec<Game> = self.library.clone().unwrap_or_default();
        if let Some(s) = &self.state {
            lately_first(&mut games, &s.played);
        }
        // the running game first, else the one you played last
        let running = crate::game_start::now().map(|n| n.launch);
        if self.pick.as_ref().is_none_or(|p| !games.iter().any(|g| g.launch == *p)) && self.state.is_some() {
            self.pick = running.or_else(|| games.first().map(|g| g.launch.clone()));
        }
        let chosen = games.iter().find(|g| Some(&g.launch) == self.pick.as_ref()).cloned();
        let look = self.look.unwrap_or(Look::Grid);
        let mut keys = ui.input.keys.clone();
        keys.extend(self.pad.keys(ui));
        let hero = if h < 560.0 { 210.0 } else { (h * 0.47).clamp(270.0, 460.0) };
        // (narrow or low windows have no room for the consoles' rows)
        let look = if h < 520.0 || w < 640.0 { Look::Grid } else { look };
        let behind = if self.tab == 0 { look.picture(h, hero + 60.0) } else { hero + 60.0 };
        self.backdrop(ui, a, chosen.as_ref().filter(|_| behind > 0.0), behind.max(1.0), if self.tab > 0 { 0.6 } else { look.dim() });
        if self.tab == 0 && look == Look::Switch && !crate::native_hub::ui::glass() {
            ui.fill(a, 0.0, (45, 45, 45, 1.0));
        }
        if self.looks_open {
            ui.cover = Some(self.looks_place(a));
        }

        // —— the top: the pages, the search, the window ——
        let (tab, tw) = segmented(ui, a.left + 24.0, a.top + 18.0, &TABS, self.tab);
        if let Some(t) = tab {
            self.tab = t;
        }
        let full = GAMES.is_full();
        let mut x = a.right - BUTTONS;
        for (icon, on) in [("max", full), ("pin", GAMES.is_pinned())] {
            x -= 34.0;
            if ui.icon_button(rect(x, a.top + 12.0, 28.0, 28.0), icon, if on { th::ACCENT } else { th::TEXT }) {
                if icon == "pin" { GAMES.toggle_pin() } else { GAMES.set_full(!full) }
            }
        }
        for &k in &keys {
            if k == VK_F11.0 || (k == VK_ESCAPE.0 && full && ui.st.focus.is_none()) {
                GAMES.set_full(!full);
            }
        }
        if self.tab == 0 {
            // how it looks: a small picture of the layout
            x -= 40.0;
            let lr = rect(x, a.top + 14.0, 34.0, 26.0);
            let (hover, _, clicked) = ui.hit(lr);
            if hover || self.looks_open {
                ui.fill(lr, 7.0, (255, 255, 255, 0.12));
            }
            look.sketch(ui, rect(x + 5.0, a.top + 19.0, 24.0, 16.0), th::TEXT);
            let toggled = clicked;
            let fw = (x - 12.0 - (a.left + 24.0 + tw + 12.0)).min(260.0);
            if fw > 90.0 {
                ui.field("games-search", rect(x - 12.0 - fw, a.top + 18.0, fw, 34.0), &mut self.search, "Search your games");
            }
            let q = self.search.trim().to_lowercase();
            let mut games: Vec<Game> = games.into_iter().filter(|g| q.is_empty() || g.name.to_lowercase().contains(&q)).collect();
            if look != Look::Grid && q.is_empty() && games.iter().any(|g| g.ready != Ready::Missing) {
                // the rows hold what can be played; the search finds the rest
                games.retain(|g| g.ready != Ready::Missing);
            }
            if games.is_empty() {
                self.none(ui, rect(a.left + 28.0, a.top + (h - 120.0) / 2.0, w - 56.0, 120.0), q.is_empty());
            } else {
                let at = games.iter().position(|g| Some(&g.launch) == self.pick.as_ref()).unwrap_or(0);
                let place = rect(a.left, a.top + 64.0, w, h - 64.0);
                match look {
                    Look::Grid => {
                        self.about(ui, ctx, chosen.as_ref(), a, hero);
                        self.covers(ui, ctx, &games, rect(a.left, a.top + hero, w, h - hero), at, &keys);
                    }
                    Look::Covers => self.turning(ui, ctx, &games, place, at, &keys),
                    Look::Ps => self.ps(ui, ctx, &games, place, at, &keys),
                    Look::Switch => self.switch(ui, ctx, &games, place, at, &keys),
                    Look::Xbox => self.xbox(ui, ctx, &games, place, at, &keys),
                }
            }
            ui.cover = None;
            if self.looks_open {
                self.looks(ui, ctx.app, a, look);
            }
            if toggled {
                self.looks_open = !self.looks_open;
            }
            return;
        }
        let body = rect(a.left + 24.0, a.top + 72.0, w - 36.0, h - 72.0);
        let key = TABS[self.tab];
        ui.begin_scroll(key, body);
        // (on a big screen, lines this long are hard to follow)
        let (x, w) = (body.left, (body.right - body.left - 12.0).min(960.0));
        let bottom = if self.tab == 3 {
            self.accounts(ui, ctx, x, body.top, w)
        } else if self.tab == 1 {
            let y = self.status(ui, ctx, x, body.top, w) + 16.0;
            if ui.button(rect(x, y, 124.0, 34.0), "Free up RAM", Btn::Primary) {
                std::thread::spawn(crate::memory::free_and_tell);
                self.state_asked = None;
            }
            if ui.button(rect(x + 132.0, y, 112.0, 34.0), "Save a clip", Btn::Ghost) {
                crate::gamer::clip();
            }
            self.time_column(ui, x, y + 60.0, w)
        } else {
            self.people_column(ui, ctx, x, body.top, w)
        };
        ui.end_scroll(key, bottom - body.top + 24.0);
    }

    /// The chosen game's own picture, melting into black.
    fn backdrop(&mut self, ui: &mut Ui, a: D2D_RECT_F, g: Option<&Game>, tall: f32, strong: f32) {
        let (r, gr, b) = BLACK;
        let clear = crate::native_hub::ui::glass();
        ui.ground_dark(a, (r, gr, b, 1.0));
        let want = g.and_then(|g| g.wide.clone()).map(|u| format!("1600|{u}"));
        if self.behind.as_ref().map(|b| &b.0) != want.as_ref() {
            // only one is kept: they are big
            if let Some((old, _)) = self.behind.take() {
                ui.images.forget(&old);
            }
            self.behind = want.map(|u| (u, Instant::now()));
        }
        let top = rect(a.left, a.top, a.right - a.left, tall);
        let shown = match &mut self.behind {
            Some((url, since)) if ui.images.get(url).is_some() => {
                let k = (since.elapsed().as_secs_f32() / 0.35).min(1.0);
                if clear {
                    ui.image_melting(url, top, k * (1.0 - strong * 0.6));
                } else {
                    ui.image(url, top, 0.0);
                }
                k
            }
            Some((_, since)) => {
                // it appears once it is there
                *since = Instant::now();
                0.0
            }
            None => {
                // no picture of its own: its icon, enlarged and soft, over its colour
                let (cr, cg, cb) = g.map(|g| super::common::tone(&g.name)).unwrap_or(BLACK);
                let icon = g.and_then(|g| g.cover.clone());
                if self.soft.as_ref().map(|s| &s.0) != icon.as_ref() {
                    self.soft = None;
                    if let Some((u, b)) = icon.and_then(|u| ui.images.get(&u).map(|b| (u, b))) {
                        self.soft = ui.gfx.blurred(&b, 320.0, 180.0, 26.0).map(|b| (u, b));
                    }
                }
                let ends = if clear { 0.0 } else { 0.7 };
                if let Some(b) = ui.gfx.gradient((0.0, top.top), (0.0, top.bottom), &[(0.0, rgba(cr, cg, cb, 1.0)), (0.8, rgba(cr, cg, cb, 1.0)), (1.0, rgba(cr, cg, cb, ends))]) {
                    unsafe { ui.dc.FillRectangle(&top, &b) };
                }
                if let Some((_, soft)) = &self.soft {
                    let fade = [(0.0, rgba(255, 255, 255, 0.75)), (0.7, rgba(255, 255, 255, 0.6)), (1.0, rgba(255, 255, 255, 0.0))];
                    if let Some(mask) = ui.gfx.gradient((0.0, top.top), (0.0, top.bottom), &fade) {
                        ui.gfx.fill_masked(ui.dc, soft, top, &mask.into());
                    }
                }
                1.0
            }
        };
        if shown < 1.0 {
            ui.busy |= self.behind.as_ref().is_some_and(|(u, _)| ui.images.get(u).is_some());
            if !clear {
                ui.fill(top, 0.0, (r, gr, b, 1.0 - shown));
            }
        }
        if clear {
            // the picture melts into the glass; the writing on it needs some shade
            if let Some(b) = ui.gfx.gradient((0.0, top.top), (0.0, top.bottom), &[(0.0, rgba(0, 0, 0, 0.4)), (0.3, rgba(0, 0, 0, 0.12)), (0.65, rgba(0, 0, 0, 0.34)), (1.0, rgba(0, 0, 0, 0.0))]) {
                unsafe { ui.dc.FillRectangle(&top, &b) };
            }
            return;
        }
        if strong > 0.0 {
            ui.fill(top, 0.0, (r, gr, b, strong));
        }
        if g.is_none() {
            return;
        }
        let shades = [
            ((0.0, top.top), (0.0, top.bottom), vec![(0.0, rgba(r, gr, b, 0.75)), (0.3, rgba(r, gr, b, 0.1)), (0.6, rgba(r, gr, b, 0.5)), (0.97, rgba(r, gr, b, 1.0)), (1.0, rgba(r, gr, b, 1.0))]),
            ((top.left, 0.0), (top.left + (top.right - top.left) * 0.7, 0.0), vec![(0.0, rgba(r, gr, b, 0.75)), (1.0, rgba(r, gr, b, 0.0))]),
        ];
        for (from, to, stops) in shades {
            if let Some(brush) = ui.gfx.gradient(from, to, &stops) {
                // (a little further down: no seam under the picture)
                unsafe { ui.dc.FillRectangle(&rect(top.left, top.top, top.right - top.left, tall + 2.0), &brush) };
            }
        }
    }

    /// The chosen game: its name, your time in it, and the button that starts it.
    fn about(&mut self, ui: &mut Ui, ctx: &mut Ctx, g: Option<&Game>, a: D2D_RECT_F, hero: f32) {
        let Some(g) = g else { return };
        let (x, w) = (a.left + 28.0, a.right - a.left - 56.0);
        let y = a.top + hero - 66.0;
        let mut facts = vec![g.store.to_string()];
        if let Some(m) = g.minutes.filter(|m| *m > 0) {
            facts.push(format!("{} played", hm(m * 60)));
        }
        if let Some(s) = &self.state {
            if let Some((_, secs)) = s.week.iter().find(|t| t.0.eq_ignore_ascii_case(&g.name)) {
                facts.push(format!("{} this week", hm(*secs)));
            }
            if let Some(p) = s.played.iter().find(|p| p.name.eq_ignore_ascii_case(&g.name)) {
                facts.push(format!("Last played {}", crate::recent::ago(p.at)));
            }
        }
        let size = if hero < 260.0 { 24.0 } else { 34.0 };
        ui.text(&g.name, rect(x, y - 36.0 - size * 1.3, w.min(760.0), size * 1.4), size, 700, th::TEXT);
        ui.text(&facts.join("  ·  "), rect(x, y - 30.0, w, 20.0), 13.0, 500, th::SOFT);

        self.play(ui, ctx, g, x, y, a.right - 20.0);
    }

    /// The button that starts it, with what stands in the way beside it.
    pub(super) fn play(&mut self, ui: &mut Ui, ctx: &mut Ctx, g: &Game, x: f32, y: f32, right: f32) {
        let phase = crate::game_start::now().filter(|n| n.launch == g.launch).map(|n| n.phase);
        let (label, kind, note) = match (phase, g.ready) {
            (Some(Phase::Starting), _) => ("Starting…", Btn::On, String::new()),
            (Some(Phase::Playing), _) => ("Playing", Btn::On, String::new()),
            (Some(Phase::Stuck), _) => ("Try again", Btn::Primary, format!("{} is waiting for something from you.", g.store)),
            (_, Ready::Update) => ("Update", Btn::Primary, format!("{} has to update it first.", g.store)),
            (_, Ready::Missing) => ("Download", Btn::Primary, "Not installed on this PC.".into()),
            _ => ("Play", Btn::Primary, String::new()),
        };
        if ui.button(rect(x, y, 148.0, 42.0), label, kind) {
            crate::gamer::launch(ctx.app, g);
        }
        let mut x2 = x + 160.0;
        if phase == Some(Phase::Stuck) && matches!(g.store, "Steam" | "Epic") {
            if ui.button(rect(x2, y, 128.0, 42.0), if g.store == "Steam" { "Open Steam" } else { "Open Epic" }, Btn::Ghost) {
                crate::game_start::open_launcher(ctx.app, g.store);
            }
            x2 += 140.0;
        }
        ui.text(&note, rect(x2, y, (right - x2).max(0.0), 42.0), 12.5, 500, th::SOFT);
    }

    /// The library: a click chooses a game, a double click (or Enter) starts it.
    fn covers(&mut self, ui: &mut Ui, ctx: &mut Ctx, games: &[Game], body: D2D_RECT_F, at: usize, keys: &[u16]) {
        let (x, w) = (body.left + 28.0, body.right - body.left - 56.0);
        let gap = 14.0;
        let cols = ((w + gap) / (128.0 + gap)).floor().max(2.0) as usize;
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let (ch, rh) = (cw * 1.5, cw * 1.5 + gap);
        // the keyboard, while nothing is being typed
        let typing = ui.st.focus.is_some();
        for &k in keys {
            if self.enter(ctx, games, at, k, typing) {
                continue;
            }
            if !typing && step(at, games.len(), cols, k) != at {
                let to = step(at, games.len(), cols, k);
                self.pick = Some(games[to].launch.clone());
                // it stays in sight
                let (y, view) = ((to / cols) as f32 * rh, body.bottom - body.top);
                let e = ui.st.scroll.entry(id("games")).or_insert((0.0, 0.0));
                e.0 = e.0.min(y).max(y + ch + 20.0 - view).max(0.0);
            }
        }

        let off = ui.begin_scroll("games", body);
        for (i, g) in games.iter().enumerate() {
            let r = rect(x + (i % cols) as f32 * (cw + gap), body.top + 6.0 + (i / cols) as f32 * rh, cw, ch);
            // only what shows: covers load when you scroll to them
            if r.bottom - off < body.top || r.top - off > body.bottom {
                continue;
            }
            let (hover, _, clicked) = ui.hit(r);
            let on = Some(&g.launch) == self.pick.as_ref();
            self.tile(ui, g, r);
            if g.ready != Ready::Yes {
                ui.fill(r, 12.0, (0, 0, 0, if g.ready == Ready::Update { 0.25 } else { 0.5 }));
                let label = if g.ready == Ready::Update { "Update" } else { "Not installed" };
                chip(ui, r.left + 8.0, r.top + 8.0, label, th::TEXT);
            }
            if on || hover {
                ui.stroke(r, 12.0, (255, 255, 255, if on { 0.95 } else { 0.4 }), if on { 2.5 } else { 1.5 });
            }
            if clicked {
                self.pick = Some(g.launch.clone());
                ui.st.focus = None;
            }
            if hover && ui.input.double {
                crate::gamer::launch(ctx.app, g);
            }
        }
        ui.end_scroll("games", games.len().div_ceil(cols) as f32 * rh + 20.0);
    }

    /// Enter: starts the chosen game, or the first one the search found.
    pub(super) fn enter(&mut self, ctx: &mut Ctx, games: &[Game], at: usize, key: u16, typing: bool) -> bool {
        if key != VK_RETURN.0 || (typing && self.search.trim().is_empty()) {
            return false;
        }
        let g = if typing { &games[0] } else { &games[at] };
        self.pick = Some(g.launch.clone());
        crate::gamer::launch(ctx.app, g);
        true
    }

    fn none(&self, ui: &mut Ui, r: D2D_RECT_F, all: bool) {
        let (title, hint) = match (&self.library, all) {
            (None, _) => ("Looking for your games…", "Steam, Epic, GOG, Xbox and the others"),
            (_, true) => ("No games found", "Games you install show up here by themselves."),
            _ => ("No game with that name", ""),
        };
        empty(ui, r, title, hint);
    }

    fn looks_place(&self, a: D2D_RECT_F) -> D2D_RECT_F {
        let w = 260.0;
        rect((a.right - BUTTONS - 70.0 - w).max(a.left + 12.0), a.top + 54.0, w, 16.0 + 46.0 * Look::ALL.len() as f32)
    }

    /// The list of layouts.
    fn looks(&mut self, ui: &mut Ui, app: &tauri::AppHandle, a: D2D_RECT_F, now: Look) {
        let p = self.looks_place(a);
        ui.hit(p);
        ui.fill(p, 14.0, (26, 26, 30, 0.98));
        ui.stroke(p, 14.0, th::RIM, 1.0);
        for (i, l) in Look::ALL.into_iter().enumerate() {
            let r = rect(p.left + 8.0, p.top + 8.0 + i as f32 * 46.0, p.right - p.left - 16.0, 44.0);
            let (hover, _, clicked) = ui.hit(r);
            if l == now || hover {
                ui.fill(r, 10.0, (255, 255, 255, if l == now { 0.14 } else { 0.07 }));
            }
            l.sketch(ui, rect(r.left + 10.0, r.top + 11.0, 33.0, 22.0), if l == now { th::ACCENT } else { th::SOFT });
            ui.text(l.name(), rect(r.left + 56.0, r.top, 180.0, 44.0), 13.5, 600, th::TEXT);
            if clicked {
                self.look = Some(l);
                self.looks_open = false;
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = set_setting(&app.state::<DbState>().lock(), LOOK_KEY, l.id());
                });
            }
        }
        let out = ui.input.click.is_some_and(|(x, y)| !crate::native_hub::ui::inside(&p, x, y));
        if out || ui.input.keys.contains(&VK_ESCAPE.0) {
            self.looks_open = false;
        }
    }

    /// The stores: Steam with your account, the others as they are on this PC.
    fn accounts(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, mut y: f32, w: f32) -> f32 {
        let get = |k: &str| ctx.app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), k).ok()).unwrap_or_default();
        let put = |k: &str, v: &str| {
            if let Some(db) = ctx.app.try_state::<DbState>() {
                let _ = set_setting(&db.lock(), k, v);
            }
        };
        let c = &mut self.account;
        if !c.read {
            c.read = true;
            (c.id, c.key) = (get("steam_id"), get("steam_key"));
            c.connected = !c.id.is_empty() && !c.key.is_empty();
            if c.id.is_empty() {
                c.id = crate::gamer::steam_id_here().unwrap_or_default();
            }
        }
        if let Some(r) = c.answer.as_ref().and_then(|s| s.take()) {
            (c.asking, c.answer) = (false, None);
            c.note = Some(match r {
                Ok(name) => {
                    put("steam_id", c.id.trim());
                    put("steam_key", c.key.trim());
                    c.connected = true;
                    self.library_asked = None;
                    self.state_asked = None;
                    format!("Connected as {name}")
                }
                Err(e) => e,
            });
        }
        let installed = |s: &str| self.library.iter().flatten().filter(|g| g.store == s && g.ready != Ready::Missing).count();
        let line = |s: &str| match installed(s) {
            1 => "1 game installed".to_string(),
            n => format!("{n} games installed"),
        };

        // —— Steam ——
        let card = rect(x, y, w, if c.connected { 92.0 } else { 196.0 });
        ui.card(card, 16.0, false);
        ui.text("Steam", rect(x + 20.0, y + 14.0, 200.0, 24.0), 17.0, 700, th::TEXT);
        if c.connected {
            let what = c.note.clone().unwrap_or_else(|| format!("Connected  ·  {}", line("Steam")));
            ui.text(&what, rect(x + 20.0, y + 42.0, w - 180.0, 20.0), 12.5, 500, th::GOOD);
            ui.text("Your whole library, your play time and your friends are here.", rect(x + 20.0, y + 62.0, w - 180.0, 18.0), 11.5, 500, th::MUTED);
            if ui.button(rect(x + w - 138.0, y + 28.0, 118.0, 34.0), "Disconnect", Btn::Ghost) {
                put("steam_key", "");
                crate::gamer::steam_forget();
                (c.key, c.connected, c.note) = (String::new(), false, None);
                self.library_asked = None;
                self.state_asked = None;
            }
        } else {
            ui.text("Connect it to see your whole library, installed or not, and which friends are online.", rect(x + 20.0, y + 40.0, w - 40.0, 18.0), 12.5, 500, th::SOFT);
            let fw = (w - 52.0) / 2.0;
            ui.text("Steam ID (found on this PC when it can be)", rect(x + 20.0, y + 68.0, fw, 16.0), 11.5, 600, th::MUTED);
            ui.text("Web API key", rect(x + 32.0 + fw, y + 68.0, fw, 16.0), 11.5, 600, th::MUTED);
            let (_, e1) = ui.field("games-steamid", rect(x + 20.0, y + 88.0, fw, 36.0), &mut c.id, "17 digits");
            let (_, e2) = ui.secret("games-steamkey", rect(x + 32.0 + fw, y + 88.0, fw, 36.0), &mut c.key, "Paste it here");
            let go = ui.button(rect(x + 20.0, y + 138.0, 120.0, 36.0), if c.asking { "Asking…" } else { "Connect" }, if c.asking { Btn::On } else { Btn::Primary });
            if (go || e1 || e2) && !c.asking {
                let (id, key, slot) = (c.id.trim().to_string(), c.key.trim().to_string(), Slot::new());
                slot.load(move || crate::gamer::steam_connect(&id, &key));
                (c.asking, c.note, c.answer) = (true, None, Some(slot));
            }
            if ui.button(rect(x + 150.0, y + 138.0, 160.0, 36.0), "Get a key from Steam", Btn::Ghost) {
                open_url(ctx.app, "https://steamcommunity.com/dev/apikey");
            }
            let note = c.note.clone().unwrap_or_else(|| "Kept on this PC only.".into());
            ui.text(&note, rect(x + 322.0, y + 138.0, w - 342.0, 36.0), 12.0, 500, if c.note.is_some() { th::BAD } else { th::MUTED });
        }
        y = card.bottom + 14.0;

        // —— the others ——
        let hint = |s: &str| match s {
            "Epic" => "Sign in inside Epic: your games then show up here by themselves, installed or not.",
            _ => "Sign in inside its own app: the games you install show up here by themselves.",
        };
        for s in ["Epic", "GOG", "EA", "Ubisoft", "Xbox", "Battle.net", "Rockstar"] {
            let link = crate::gamer::store_link(s);
            let r = rect(x, y, w, 66.0);
            ui.card(r, 14.0, false);
            ui.text(if s == "Epic" { "Epic Games" } else { s }, rect(x + 20.0, y + 11.0, 200.0, 22.0), 14.5, 700, th::TEXT);
            let state = if link.is_some() { line(s) } else { format!("{}  ·  its app isn't on this PC", line(s)) };
            ui.text_right(&state, x + w - 122.0, y + 11.0, 22.0, 12.0, 600, if installed(s) > 0 { th::GOOD } else { th::MUTED });
            ui.text(hint(s), rect(x + 20.0, y + 34.0, w - 150.0, 18.0), 11.5, 500, th::MUTED);
            if let Some(link) = link {
                if ui.button(rect(x + w - 106.0, y + 16.0, 86.0, 34.0), "Open", Btn::Ghost) {
                    open_url(ctx.app, link);
                }
            }
            y += 74.0;
        }
        y
    }

    /// A tall cover; a game without one gets its icon and its name on its colour.
    pub(super) fn tile(&self, ui: &mut Ui, g: &Game, r: D2D_RECT_F) {
        let (cr, cg, cb) = super::common::tone(&g.name);
        ui.fill(r, 12.0, (cr, cg, cb, 1.0));
        if let Some(u) = &g.tall {
            let url = format!("420|{u}");
            if ui.images.get(&url).is_some() {
                ui.image(&url, r, 12.0);
                return;
            }
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let s = (w * 0.42).min(64.0);
        let icon = rect(r.left + (w - s) / 2.0, r.top + h * 0.38 - s / 2.0, s, s);
        // (a wide picture would be cut to nothing here)
        match g.cover.as_ref().filter(|_| g.tall.is_none()) {
            Some(c) => {
                ui.image(c, icon, 12.0);
            }
            None => ui.icon("gamepad", icon.left, icon.top, s, (255, 255, 255, 0.6)),
        }
        let tw = w - 20.0;
        let lines = (ui.gfx.wrapped_height(&g.name, 13.0, 600, tw) / 17.0).round().min(3.0);
        if lines <= 1.0 {
            ui.text_center(&g.name, rect(r.left + 10.0, r.top + h * 0.64, tw, 20.0), 13.0, 600, th::TEXT);
        } else {
            ui.para_lines(&g.name, r.left + 10.0, r.top + h * 0.64, tw, 13.0, 600, th::TEXT, 3);
        }
    }

    /// Four facts at a glance. Returns their bottom.
    fn status(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, y: f32, w: f32) -> f32 {
        let gap = 12.0;
        // two by two in a narrow window
        let cols = if w < 640.0 { 2 } else { 4 };
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let h = 84.0;
        let at = |i: usize| (x + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (h + gap));
        let bottom = at(3).1 + h;
        let mut card = |ui: &mut Ui, i: usize, label: &str, big: &str, sub: &str, live: bool| {
            let (cx, y) = at(i);
            ui.card(rect(cx, y, cw, h), 16.0, false);
            ui.text(label, rect(cx + 16.0, y + 10.0, cw - 32.0, 16.0), 11.0, 600, if live { th::GOOD } else { th::MUTED });
            ui.text(big, rect(cx + 16.0, y + 28.0, cw - 32.0, 24.0), 16.0, 700, th::TEXT);
            ui.text(sub, rect(cx + 16.0, y + 54.0, cw - 32.0, 18.0), 11.5, 500, th::MUTED);
        };
        let Some(s) = &self.state else {
            for i in 0..4 {
                card(ui, i, "", "", "", false);
            }
            return bottom;
        };
        match &s.session {
            Some((name, d)) => card(ui, 0, "Playing now", name, &hm(d.as_secs()), true),
            None => card(ui, 0, "Playing now", "No game running", &s.played.first().map(|p| format!("Last: {}", p.name)).unwrap_or_default(), false),
        }
        let total: u64 = s.week.iter().map(|t| t.1).sum();
        card(ui, 1, "This week", &if total == 0 { "0 min".into() } else { hm(total) }, &format!("{} game{}", s.week.len(), if s.week.len() == 1 { "" } else { "s" }), false);
        let (free, all) = s.ram;
        card(ui, 2, "Free RAM", &crate::memory::gb(free), &format!("of {}", crate::memory::gb(all)), false);
        card(ui, 3, "Game boost", if s.boost { "On" } else { "Off" }, "Full power, quiet alerts", false);
        let (bx, y) = at(3);
        let on = s.boost;
        if ui.toggle(rect(bx + cw - 56.0, y + 14.0, 40.0, 22.0), on, "games-boost") {
            if let Some(s) = &mut self.state {
                s.boost = !on;
            }
            use tauri::Manager;
            if let Some(db) = ctx.app.try_state::<crate::db::DbState>() {
                let _ = crate::db::set_setting(&db.lock(), "game_boost", if on { "0" } else { "1" });
            }
        }
        bottom
    }

    fn time_column(&self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let Some(s) = &self.state else { return y };
        section(ui, x, y, w, "Played this week", None);
        y += 30.0;
        if s.week.is_empty() {
            ui.text("Nothing yet this week.", rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }
        let max = s.week.first().map(|t| t.1.max(1)).unwrap_or(1) as f32;
        for (name, secs) in s.week.iter().take(8) {
            ui.text(name, rect(x, y, w - 80.0, 18.0), 12.5, 600, th::TEXT);
            ui.text_right(&hm(*secs), x + w, y, 18.0, 12.0, 600, th::SOFT);
            ui.fill(rect(x, y + 22.0, w, 6.0), 3.0, (255, 255, 255, 0.1));
            ui.fill(rect(x, y + 22.0, (w * *secs as f32 / max).max(6.0), 6.0), 3.0, th::ACCENT);
            y += 40.0;
        }
        if !s.played.is_empty() {
            y += 14.0;
            section(ui, x, y, w, "Played lately", None);
            y += 30.0;
            for p in s.played.iter().take(8) {
                ui.text(&p.name, rect(x, y, w - 190.0, 24.0), 12.5, 600, th::TEXT);
                ui.text_right(&format!("{} · {}", crate::recent::ago(p.at), hm(p.secs)), x + w, y, 24.0, 11.5, 500, th::MUTED);
                y += 28.0;
            }
        }
        y += 14.0;
        section(ui, x, y, w, "Controllers", None);
        y += 30.0;
        if s.pads.is_empty() {
            ui.text("No controller connected.", rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }
        for (name, battery, wired, charging) in &s.pads {
            let r = rect(x, y, w, 44.0);
            ui.card(r, 12.0, false);
            ui.icon("gamepad", x + 14.0, y + 12.0, 20.0, th::ACCENT);
            ui.text(name, rect(x + 46.0, y, w - 150.0, 44.0), 13.0, 600, th::TEXT);
            let state = match (battery, wired) {
                (Some(b), _) => format!("Battery about {b}%{}", if *charging { " ⚡" } else { "" }),
                (_, true) => "Wired".into(),
                _ => "Connected".into(),
            };
            ui.text_right(&state, x + w - 14.0, y, 44.0, 11.5, 600, if battery.is_some_and(|b| b <= 25) { th::BAD } else { th::MUTED });
            y += 50.0;
        }
        y
    }

    fn people_column(&self, ui: &mut Ui, ctx: &mut Ctx, x: f32, mut y: f32, w: f32) -> f32 {
        let Some(s) = &self.state else { return y };
        section(ui, x, y, w, "Steam friends", None);
        y += 30.0;
        let online: Vec<&Friend> = s.friends.iter().flatten().filter(|f| f.online).collect();
        if online.is_empty() {
            let line = if s.friends.is_some() { "Nobody online right now." } else { "Connect Steam under Accounts to see who is online." };
            ui.text(line, rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }
        for f in online.iter().take(8) {
            let r = rect(x, y, w, 44.0);
            ui.card(r, 12.0, false);
            ui.image(&f.avatar, rect(x + 8.0, y + 7.0, 30.0, 30.0), 15.0);
            ui.text(&f.name, rect(x + 48.0, y, w * 0.45, 44.0), 13.0, 600, th::TEXT);
            let (what, c) = f.game.as_deref().map(|g| (g, th::GOOD)).unwrap_or(("Online", th::MUTED));
            ui.text_right(what, x + w - 14.0, y, 44.0, 11.5, 600, c);
            y += 50.0;
        }
        y += 14.0;
        section(ui, x, y, w, "Free to keep", None);
        y += 30.0;
        if s.free.is_empty() {
            ui.text("Looking for free games…", rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }
        for g in s.free.iter().take(6) {
            let r = rect(x, y, w, 64.0);
            let (hover, _, clicked) = ui.hit(r);
            ui.card(r, 12.0, hover);
            cover(ui, Some(&g.image), rect(x + 8.0, y + 8.0, 84.0, 48.0), &g.title);
            ui.text(&g.title, rect(x + 104.0, y + 10.0, w - 116.0, 20.0), 13.0, 600, th::TEXT);
            let cw = chip(ui, x + 104.0, y + 34.0, &g.platform, th::GOOD);
            if !g.worth.is_empty() && g.worth != "N/A" {
                ui.text(&format!("was {}", g.worth), rect(x + 112.0 + cw, y + 34.0, 120.0, 20.0), 11.5, 500, th::MUTED);
            }
            if clicked && !g.url.is_empty() {
                open_url(ctx.app, &g.url);
            }
            y += 70.0;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_stay_on_the_covers() {
        let go = |i, k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| step(i, 7, 3, k.0);
        assert_eq!((go(0, VK_LEFT), go(0, VK_UP), go(6, VK_RIGHT), go(6, VK_DOWN)), (0, 0, 6, 6));
        assert_eq!((go(1, VK_DOWN), go(4, VK_UP), go(2, VK_RIGHT)), (4, 1, 3));
    }
}
