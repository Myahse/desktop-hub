//! Morning Brief: today's events, the next 7 days, pinned notes, and the overnight
//! topic stories playing on the stage.

use super::common::{chip, empty, header, header_buttons, header_chip, open_url, section, Stage};
use super::{Ctx, Page, Slot};
use crate::models::MorningBrief;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use tauri::Manager;

pub struct Brief {
    data: Option<Result<MorningBrief, String>>,
    slot: Slot<Result<MorningBrief, String>>,
    loading: bool,
    stage: Stage,
}

impl Brief {
    pub fn new() -> Self {
        Self { data: None, slot: Slot::new(), loading: false, stage: Stage::new() }
    }

    fn load(&mut self, app: &tauri::AppHandle) {
        self.loading = true;
        let app = app.clone();
        self.slot.load(move || crate::commands::get_morning_brief(app.state()));
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(d) = self.slot.take() {
            self.data = Some(d);
            self.loading = false;
        }
        if self.data.is_none() && !self.loading {
            self.load(ctx.app);
        }
        let a = ctx.area;
        let date = match &self.data {
            Some(Ok(b)) => b.date.clone(),
            _ => String::new(),
        };
        let y = header(ui, a, "Morning Brief", &format!("{date} — your daily TV digest"));
        let dismissed = matches!(&self.data, Some(Ok(b)) if b.dismissed);
        let buttons: Vec<(&str, Btn)> = if dismissed { vec![("Refresh", Btn::Ghost)] } else { vec![("Got it", Btn::Primary), ("Refresh", Btn::Ghost)] };
        if dismissed {
            let w = ui.width("Refresh", 13.0, 600) + 32.0;
            header_chip(ui, a, a.right - w - 10.0, "Seen today");
        }
        match header_buttons(ui, a, &buttons) {
            Some(i) if buttons[i].0 == "Refresh" => self.load(ctx.app),
            Some(_) => {
                let app = ctx.app.clone();
                self.loading = true;
                self.slot.load(move || {
                    crate::commands::dismiss_morning_brief(app.state())?;
                    crate::commands::get_morning_brief(app.state())
                });
            }
            None => {}
        }

        let b = match &self.data {
            None => {
                ui.text("Preparing your brief…", rect(a.left, y, 400.0, 20.0), 13.0, 500, th::MUTED);
                return;
            }
            Some(Err(e)) => {
                let e = e.clone();
                ui.text(&e, rect(a.left, y, a.right - a.left, 20.0), 13.0, 500, th::BAD);
                return;
            }
            Some(Ok(b)) => b.clone(),
        };
        if b.events_today.is_empty() && b.upcoming_events.is_empty() && b.overnight_articles.is_empty() && b.pinned_notes.is_empty() {
            empty(ui, rect(a.left, y, a.right - a.left, 220.0), "Quiet morning", "Pin notes, add birthdays, or set topics tonight for tomorrow's digest.");
            return;
        }

        // The rail: three cards.
        let rail_w = 300.0;
        let mut ry = y;
        let card_x = a.left;
        let cards: [(&str, Option<(&str, Page)>); 3] = [
            ("Today", Some(("Manage", Page::Events))),
            ("Next 7 days", None),
            ("Pinned notes", Some(("Notes", Page::Notes))),
        ];
        for (ci, (title, link)) in cards.iter().enumerate() {
            let rows: Vec<(String, String)> = match ci {
                0 => b.events_today.iter().map(|e| (e.event_type.to_uppercase(), e.title.clone())).collect(),
                1 => b.upcoming_events.iter().map(|e| (e.occurs_on.chars().take(10).collect(), e.title.clone())).collect(),
                _ => b.pinned_notes.iter().map(|n| (if n.title.is_empty() { "Untitled".into() } else { n.title.clone() }, n.body.clone())).collect(),
            };
            let shown = rows.len().min(4);
            let h = 48.0 + if shown == 0 { 22.0 } else { shown as f32 * 40.0 } + 10.0;
            let r = rect(card_x, ry, rail_w, h);
            ui.card(r, 16.0, false);
            if section(ui, r.left + 16.0, r.top + 14.0, rail_w - 32.0, title, link.map(|l| l.0)) {
                ctx.goto = link.map(|l| l.1);
            }
            let mut ly = r.top + 46.0;
            if rows.is_empty() {
                let none = ["No birthdays or events today.", "Nothing upcoming.", "Pin a note to see it here."][ci];
                ui.text(none, rect(r.left + 16.0, ly, rail_w - 32.0, 20.0), 12.5, 500, th::MUTED);
            }
            for (k, v) in rows.iter().take(4) {
                if ci == 2 {
                    ui.text(k, rect(r.left + 16.0, ly, rail_w - 32.0, 18.0), 13.0, 700, th::TEXT);
                    ui.text(&v.replace('\n', " "), rect(r.left + 16.0, ly + 17.0, rail_w - 32.0, 18.0), 11.5, 500, th::MUTED);
                } else {
                    let cw = if ci == 0 { chip(ui, r.left + 16.0, ly + 6.0, k, th::ACCENT) } else {
                        ui.text(k, rect(r.left + 16.0, ly, 90.0, 32.0), 11.5, 600, th::MUTED);
                        78.0
                    };
                    ui.text(v, rect(r.left + 24.0 + cw, ly, rail_w - 48.0 - cw, 32.0), 13.0, 600, th::TEXT);
                }
                ly += 40.0;
            }
            ry += h + 12.0;
        }

        // The stage: overnight topic stories.
        let sx = a.left + rail_w + 24.0;
        let sw = a.right - sx;
        if section(ui, sx, y, sw, "Overnight topics", Some("Topics")) {
            ctx.goto = Some(Page::Topics);
        }
        let stage = rect(sx, y + 32.0, sw, a.bottom - y - 32.0);
        if b.overnight_articles.is_empty() {
            empty(ui, stage, "No overnight hits", "Set topics before bed to fill this screen.");
        } else if let Some(article) = self.stage.paint(ui, stage, &b.overnight_articles, 10_000) {
            open_url(ctx.app, &article.url);
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                let _ = crate::commands::mark_article_seen(app.state(), article.id, true);
            });
        }
    }
}
