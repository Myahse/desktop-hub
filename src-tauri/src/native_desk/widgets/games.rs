//! Gaming widgets: your games in one place, this week's play time, free games, Steam
//! friends online. Data from `crate::gamer`.

use crate::native_desk::kit::*;
use serde_json::Value;

const ITEM: u32 = 1;

fn thumb(cx: &mut Cx, url: Option<&str>, area: windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F, label: &str) {
    cx.fill(area, 6.0, (255, 255, 255, 0.08));
    let mut drawn = false;
    if let Some(u) = url.filter(|u| !u.is_empty() && !cx.preview) {
        if let Some(bmp) = cx.image(u) {
            if u.starts_with("data:") {
                // an app's icon: whole and centred, not stretched like a banner
                let side = (area.bottom - area.top - 12.0).min(48.0);
                let cxm = (area.left + area.right) / 2.0;
                let cym = (area.top + area.bottom) / 2.0;
                cx.draw_image(&bmp, r(cxm - side / 2.0, cym - side / 2.0, side, side), 8.0);
            } else {
                cx.draw_image(&bmp, area, 6.0);
            }
            drawn = true;
        }
    }
    if !drawn {
        // no art: the first letters
        let initials: String = label.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
        cx.text(&initials, area, 16.0, 700, Al::Center, alpha(WHITE, 0.6));
    }
}

/// Steam, Epic and GOG games, most played first; click to play.
#[derive(Default)]
struct Library {
    games: Vec<crate::gamer::Game>,
}

impl Widget for Library {
    fn paint(&mut self, cx: &mut Cx) {
        self.games = if cx.preview { Vec::new() } else { crate::gamer::library() };
        cx.text("Games", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        if self.games.is_empty() {
            cx.text(if cx.preview { "Your Steam, Epic and GOG games" } else { "No Steam, Epic or GOG games found" }, r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        let (cw, ch) = (140.0, 84.0);
        let cols = ((cx.w + 8.0) / (cw + 8.0)).floor().max(1.0) as usize;
        let cw = (cx.w - (cols as f32 - 1.0) * 8.0) / cols as f32;
        let rows = ((cx.h - 22.0 + 8.0) / (ch + 8.0)).floor().max(1.0) as usize;
        let games = self.games.clone();
        for (i, g) in games.iter().take(cols * rows).enumerate() {
            let (x, y) = ((i % cols) as f32 * (cw + 8.0), 22.0 + (i / cols) as f32 * (ch + 8.0));
            let art = r(x, y, cw, ch - 20.0);
            let hover = cx.hit(ITEM + i as u32, r(x, y, cw, ch));
            thumb(cx, g.cover.as_deref(), art, &g.name);
            if hover {
                cx.outline(art, 6.0, (255, 255, 255, 0.7), 1.5);
                cx.fill(r(art.left + cw / 2.0 - 22.0, art.top + (ch - 20.0) / 2.0 - 12.0, 44.0, 24.0), 12.0, (0, 0, 0, 0.55));
                cx.text("▶", r(art.left, art.top, cw, ch - 20.0), 13.0, 700, Al::Center, WHITE);
            }
            let sub = g.minutes.filter(|m| *m > 0).map(|m| format!("{} · {}", g.store, crate::gamer::hm(m * 60))).unwrap_or_else(|| g.store.to_string());
            cx.text(&g.name, r(x, y + ch - 19.0, cw * 0.62, 16.0), 10.5, 600, Al::Left, WHITE);
            cx.text(&sub, r(x + cw * 0.62, y + ch - 19.0, cw * 0.38, 16.0), 9.5, 500, Al::Right, alpha(WHITE, 0.6));
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(g) = id.checked_sub(ITEM).and_then(|i| self.games.get(i as usize)) {
                crate::gamer::launch(act.app, g);
            }
        }
    }

    fn interval_ms(&self) -> u32 {
        30_000
    }
}

/// This week's play time per game.
#[derive(Default)]
struct PlayTime;

impl Widget for PlayTime {
    fn paint(&mut self, cx: &mut Cx) {
        let mut times: Vec<(String, u64)> = if cx.preview { vec![("Your game".into(), 3 * 3600), ("Another".into(), 5400)] } else { crate::gamer::week_times(cx.app).into_iter().collect() };
        if let Some(d) = crate::gamer::session_len() {
            cx.text(&format!("Playing now · {}", crate::gamer::hm(d.as_secs())), r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, (48, 209, 88, 1.0));
        } else {
            cx.text("Played this week", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        }
        if times.is_empty() {
            cx.text("Nothing yet this week", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        times.sort_by(|a, b| b.1.cmp(&a.1));
        let total: u64 = times.iter().map(|t| t.1).sum();
        let max = times[0].1.max(1) as f32;
        let row = 30.0;
        for (i, (name, secs)) in times.iter().take(((cx.h - 46.0) / row).floor().max(1.0) as usize).enumerate() {
            let y = 24.0 + i as f32 * row;
            cx.text(name, r(0.0, y, cx.w - 70.0, 14.0), 11.5, 600, Al::Left, WHITE);
            cx.text(&crate::gamer::hm(*secs), r(cx.w - 70.0, y, 70.0, 14.0), 11.0, 600, Al::Right, alpha(WHITE, 0.75));
            cx.bar(r(0.0, y + 17.0, cx.w, 5.0), *secs as f32 / max, (120, 220, 140, 1.0), (255, 255, 255, 0.12));
        }
        cx.text(&format!("Total {}", crate::gamer::hm(total)), r(0.0, cx.h - 18.0, cx.w, 16.0), 11.0, 600, Al::Left, alpha(WHITE, 0.6));
    }

    fn interval_ms(&self) -> u32 {
        30_000
    }
}

/// Games free right now on Steam, Epic and GOG.
#[derive(Default)]
struct Free {
    urls: Vec<String>,
}

impl Widget for Free {
    fn paint(&mut self, cx: &mut Cx) {
        cx.text("Free to keep", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        self.urls.clear();
        let list = if cx.preview { Vec::new() } else { crate::gamer::free_games() };
        if list.is_empty() {
            cx.text(if cx.preview { "Free games on Steam, Epic and GOG" } else { "Looking for free games…" }, r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        let row = 46.0;
        for (i, g) in list.iter().take(((cx.h - 22.0) / row).floor().max(1.0) as usize).enumerate() {
            let y = 22.0 + i as f32 * row;
            let hover = cx.hit(ITEM + i as u32, r(0.0, y, cx.w, row - 4.0));
            if hover {
                cx.fill(r(-4.0, y - 2.0, cx.w + 8.0, row), 8.0, (255, 255, 255, 0.08));
            }
            thumb(cx, Some(&g.image), r(0.0, y, 70.0, 40.0), &g.title);
            cx.text(&g.title, r(78.0, y + 2.0, cx.w - 78.0, 16.0), 12.0, 600, Al::Left, WHITE);
            let sub = format!("{}{}", g.platform, if g.worth.is_empty() || g.worth == "N/A" { String::new() } else { format!(" · was {}", g.worth) });
            cx.text(&sub, r(78.0, y + 20.0, cx.w - 78.0, 14.0), 10.5, 500, Al::Left, (48, 209, 88, 0.9));
            self.urls.push(g.url.clone());
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(u) = id.checked_sub(ITEM).and_then(|i| self.urls.get(i as usize)).filter(|u| !u.is_empty()) {
                act.open(u);
            }
        }
    }

    fn interval_ms(&self) -> u32 {
        60_000
    }
}

/// Steam friends online, those playing first.
#[derive(Default)]
struct Friends;

impl Widget for Friends {
    fn paint(&mut self, cx: &mut Cx) {
        cx.text("Friends online", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        if cx.preview {
            cx.text("Your Steam friends, and what they play", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        if !crate::gamer::friends_set_up(cx.app) {
            cx.para("Add your Steam ID and a free Steam Web API key in Hub → Settings → Gaming.", r(0.0, 24.0, cx.w, cx.h - 24.0), 12.0, 500, alpha(WHITE, 0.75));
            return;
        }
        let list = crate::gamer::friends(cx.app);
        if list.is_empty() {
            cx.text("No one online right now", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        let row = 36.0;
        for (i, f) in list.iter().take(((cx.h - 22.0) / row).floor().max(1.0) as usize).enumerate() {
            let y = 22.0 + i as f32 * row;
            thumb(cx, Some(&f.avatar), r(0.0, y, 30.0, 30.0), &f.name);
            cx.text(&f.name, r(38.0, y, cx.w - 38.0, 15.0), 12.0, 600, Al::Left, WHITE);
            let (line, col) = match &f.game {
                Some(g) => (format!("Playing {g}"), (48, 209, 88, 1.0)),
                None => ("Online".to_string(), (96, 165, 255, 1.0)),
            };
            cx.text(&line, r(38.0, y + 16.0, cx.w - 38.0, 14.0), 10.5, 500, Al::Left, col);
        }
    }

    fn interval_ms(&self) -> u32 {
        30_000
    }
}

/// A playtest: start / stop, the time, the latest notes, and a box to add one.
#[derive(Default)]
struct Playtest {
    note: String,
}

const PT_TOGGLE: u32 = 200;
const PT_FIELD: u32 = 201;

impl Widget for Playtest {
    fn paint(&mut self, cx: &mut Cx) {
        let now = crate::devtools::playtest();
        let title = match &now {
            Some((d, _)) => format!("Playtest · {}:{:02}", d.as_secs() / 60, d.as_secs() % 60),
            None => "Playtest".into(),
        };
        cx.text(&title, r(0.0, 0.0, cx.w - 80.0, 18.0), 12.0, 650, Al::Left, if now.is_some() { (255, 105, 97, 1.0) } else { alpha(WHITE, 0.75) });
        let b = r(cx.w - 72.0, -2.0, 72.0, 22.0);
        let hover = cx.hit(PT_TOGGLE, b);
        cx.fill(b, 8.0, if now.is_some() { (255, 69, 58, if hover { 1.0 } else { 0.8 }) } else { (255, 255, 255, if hover { 0.22 } else { 0.12 }) });
        cx.text(if now.is_some() { "Stop" } else { "Start" }, b, 11.0, 600, Al::Center, WHITE);
        cx.field(PT_FIELD, r(0.0, 26.0, cx.w, 26.0), &self.note, "A note… (Enter)");
        let notes = now.map(|(_, n)| n).unwrap_or_default();
        if notes.is_empty() {
            cx.text("Notes get the time they were written", r(0.0, 58.0, cx.w, cx.h - 58.0), 11.0, 500, Al::Center, alpha(WHITE, 0.55));
        }
        for (i, n) in notes.iter().rev().take(((cx.h - 58.0) / 18.0).floor().max(0.0) as usize).enumerate() {
            cx.text(n.trim_start_matches("- "), r(0.0, 58.0 + i as f32 * 18.0, cx.w, 16.0), 11.0, 500, Al::Left, alpha(WHITE, 0.85));
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(PT_TOGGLE) => crate::devtools::playtest_toggle(),
            Ev::Click(PT_FIELD) => act.focus(Some(PT_FIELD)),
            Ev::Char(PT_FIELD, c) => {
                if self.note.chars().count() < 200 {
                    self.note.push(c);
                }
            }
            Ev::Key(PT_FIELD, 8) => {
                self.note.pop();
            }
            Ev::Key(PT_FIELD, 13) => {
                crate::devtools::playtest_note(&self.note);
                self.note.clear();
            }
            Ev::Key(PT_FIELD, 27) => act.focus(None),
            _ => {}
        }
    }

    fn wants_text(&self, id: u32) -> bool {
        id == PT_FIELD
    }

    fn interval_ms(&self) -> u32 {
        1000
    }
}

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "dev.playtest",
            label: "Playtest",
            blurb: "A playtest timer with timestamped notes, saved to Documents",
            icon: "📝",
            category: "dev",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Playtest>::default(),
        },
        Def {
            id: "games.library",
            label: "Game library",
            blurb: "Your Steam, Epic and GOG games, most played first; click to play",
            icon: "🎮",
            category: "games",
            sizes: &["xlarge", "large", "medium"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Library>::default(),
        },
        Def {
            id: "games.time",
            label: "Play time",
            blurb: "How long you played each game this week",
            icon: "⏱️",
            category: "games",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<PlayTime>::default(),
        },
        Def {
            id: "games.free",
            label: "Free games",
            blurb: "Games free to keep on Steam, Epic and GOG right now",
            icon: "🎁",
            category: "games",
            sizes: &["large", "medium"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Free>::default(),
        },
        Def {
            id: "games.friends",
            label: "Friends online",
            blurb: "Your Steam friends online and what they play",
            icon: "👥",
            category: "games",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Friends>::default(),
        },
    ]
}
