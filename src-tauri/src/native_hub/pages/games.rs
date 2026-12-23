//! Games: the one you play now, your whole library to search and start, this week's play
//! time, controllers, friends, and games that are free to keep.

use super::common::{chip, empty, header, header_buttons, open_url, section};
use super::{Ctx, Slot};
use crate::gamer::{hm, Freebie, Friend, Game};
use crate::native_bar::gfx::rect;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::recent::Played;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

struct State {
    session: Option<(String, Duration)>,
    week: Vec<(String, u64)>,
    played: Vec<Played>,
    pads: Vec<(String, Option<u8>, bool)>,
    friends: Option<Vec<Friend>>,
    free: Vec<Freebie>,
    ram: (u64, u64),
    boost: bool,
}

pub struct Games {
    library: Option<Vec<Game>>,
    library_slot: Slot<Vec<Game>>,
    library_asked: Option<Instant>,
    state: Option<State>,
    state_slot: Slot<State>,
    state_asked: Option<Instant>,
    search: String,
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

impl Games {
    pub fn new() -> Self {
        Self { library: None, library_slot: Slot::new(), library_asked: None, state: None, state_slot: Slot::new(), state_asked: None, search: String::new() }
    }

    fn read(&mut self, app: &tauri::AppHandle) {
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
                    pads: crate::gamer::controllers(),
                    friends: crate::gamer::friends_set_up(&app).then(|| crate::gamer::friends(&app)),
                    free: crate::gamer::free_games(),
                    ram: crate::memory::now(),
                    boost: crate::gamer::boost_on(&app),
                }
            });
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        self.read(ctx.app);
        ui.wake_in(5000);
        let a = ctx.area;
        let top = header(ui, a, "Games", "Your library, your play time and your friends");
        match header_buttons(ui, a, &[("Free up RAM", Btn::Primary), ("Save a clip", Btn::Ghost)]) {
            Some(0) => {
                std::thread::spawn(crate::memory::free_and_tell);
                self.state_asked = None;
            }
            Some(1) => crate::gamer::clip(),
            _ => {}
        }
        let body = rect(a.left, top, a.right - a.left, a.bottom - top);
        let off = ui.begin_scroll("games", body);
        let (x, w) = (body.left, body.right - body.left - 10.0);
        let mut y = self.status(ui, ctx, x, body.top, w) + 24.0;

        // —— the library ——
        section(ui, x, y + 6.0, w * 0.5, "Your games", None);
        let fw = 240.0f32.min(w * 0.45);
        ui.field("games-search", rect(x + w - fw, y, fw, 34.0), &mut self.search, "Search your games");
        y += 48.0;
        let q = self.search.trim().to_lowercase();
        let games: Vec<Game> = self.library.iter().flatten().filter(|g| q.is_empty() || g.name.to_lowercase().contains(&q)).cloned().collect();
        if games.is_empty() {
            let (title, hint) = match (&self.library, q.is_empty()) {
                (None, _) => ("Looking for your games…", "Steam, Epic, GOG, Xbox and the others"),
                (_, true) => ("No games found", "Games you install show up here by themselves."),
                _ => ("No game with that name", ""),
            };
            empty(ui, rect(x, y, w, 120.0), title, hint);
            y += 120.0;
        } else {
            let gap = 14.0;
            let cols = ((w + gap) / (190.0 + gap)).floor().max(2.0) as usize;
            let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let art_h = cw * 0.47;
            let rh = art_h + 42.0 + gap;
            for (i, g) in games.iter().enumerate() {
                let r = rect(x + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * rh, cw, art_h + 42.0);
                // only what shows: covers load when you scroll to them
                if r.bottom - off < body.top || r.top - off > body.bottom {
                    continue;
                }
                let (hover, _, clicked) = ui.hit(r);
                let art = rect(r.left, r.top, cw, art_h);
                cover(ui, g.cover.as_deref(), art, &g.name);
                if hover {
                    ui.fill(art, 10.0, (0, 0, 0, 0.45));
                    ui.stroke(art, 10.0, (255, 255, 255, 0.5), 1.5);
                    ui.text_center("Play", art, 15.0, 700, th::TEXT);
                }
                ui.text(&g.name, rect(r.left + 2.0, art.bottom + 5.0, cw - 4.0, 18.0), 12.5, 600, th::TEXT);
                let sub = match g.minutes.filter(|m| *m > 0) {
                    Some(m) => format!("{} · {}", g.store, hm(m * 60)),
                    None => g.store.to_string(),
                };
                ui.text(&sub, rect(r.left + 2.0, art.bottom + 22.0, cw - 4.0, 16.0), 11.0, 500, th::MUTED);
                if clicked {
                    crate::gamer::launch(ctx.app, g);
                }
            }
            y += games.len().div_ceil(cols) as f32 * rh;
        }
        y += 18.0;

        // —— two columns: your time | friends and free games ——
        let gap = 24.0;
        let cw = (w - gap) / 2.0;
        let left = self.time_column(ui, x, y, cw);
        let right = self.people_column(ui, ctx, x + cw + gap, y, cw);
        ui.end_scroll("games", left.max(right) - body.top + 10.0);
    }

    /// Four facts at a glance. Returns their bottom.
    fn status(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, y: f32, w: f32) -> f32 {
        let gap = 12.0;
        let cw = (w - gap * 3.0) / 4.0;
        let h = 84.0;
        let mut card = |ui: &mut Ui, i: usize, label: &str, big: &str, sub: &str, live: bool| {
            let cx = x + i as f32 * (cw + gap);
            ui.card(rect(cx, y, cw, h), 16.0, false);
            ui.text(label, rect(cx + 16.0, y + 10.0, cw - 32.0, 16.0), 11.0, 600, if live { th::GOOD } else { th::MUTED });
            ui.text(big, rect(cx + 16.0, y + 28.0, cw - 32.0, 24.0), 16.0, 700, th::TEXT);
            ui.text(sub, rect(cx + 16.0, y + 54.0, cw - 32.0, 18.0), 11.5, 500, th::MUTED);
        };
        let Some(s) = &self.state else {
            for i in 0..4 {
                card(ui, i, "", "", "", false);
            }
            return y + h;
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
        let bx = x + 3.0 * (cw + gap);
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
        y + h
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
            ui.text("No Xbox controller connected.", rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }
        for (name, battery, wired) in &s.pads {
            let r = rect(x, y, w, 44.0);
            ui.card(r, 12.0, false);
            ui.icon("gamepad", x + 14.0, y + 12.0, 20.0, th::ACCENT);
            ui.text(name, rect(x + 46.0, y, w - 150.0, 44.0), 13.0, 600, th::TEXT);
            let state = match (battery, wired) {
                (Some(b), _) => format!("Battery about {b}%"),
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
            let line = if s.friends.is_some() { "Nobody online right now." } else { "Add your Steam key in Settings to see who is online." };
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
