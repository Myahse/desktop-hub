//! Topic Channel: subjects you watch, shown as a visual feed.

use super::common::{empty, header, header_buttons, open_url, Stage};
use super::{Ctx, Slot};
use crate::models::{Article, Topic};
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use tauri::Manager;

type Loaded = Result<(Vec<Topic>, Vec<Article>), String>;

pub struct Topics {
    topics: Vec<Topic>,
    articles: Vec<Article>,
    slot: Slot<Loaded>,
    loaded: bool,
    busy: bool,
    name: String,
    query: String,
    error: Option<String>,
    stage: Stage,
}

fn read(app: &tauri::AppHandle) -> Loaded {
    Ok((crate::commands::list_topics(app.state())?, crate::commands::list_articles(app.state(), true, Some(100))?))
}

impl Topics {
    pub fn new() -> Self {
        Self {
            topics: Vec::new(),
            articles: Vec::new(),
            slot: Slot::new(),
            loaded: false,
            busy: false,
            name: String::new(),
            query: String::new(),
            error: None,
            stage: Stage::new(),
        }
    }

    fn run(&mut self, app: &tauri::AppHandle, f: impl FnOnce(&tauri::AppHandle) -> Result<(), String> + Send + 'static) {
        self.busy = true;
        let app = app.clone();
        self.slot.load(move || {
            f(&app)?;
            read(&app)
        });
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(r) = self.slot.take() {
            self.busy = false;
            match r {
                Ok((t, a)) => {
                    self.topics = t;
                    self.articles = a;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if !self.loaded {
            self.loaded = true;
            self.run(ctx.app, |_| Ok(()));
        }
        let a = ctx.area;
        let y = header(ui, a, "Topic Channel", "Subjects you set — shown as a visual feed");
        if header_buttons(ui, a, &[(if self.busy { "…" } else { "Scan now" }, Btn::Primary)]).is_some() && !self.busy {
            self.run(ctx.app, |app| crate::commands::refresh_topics(app.state()).map(|_| ()));
        }
        if let Some(e) = self.error.clone() {
            ui.text(&e, rect(a.left, y - 14.0, a.right - a.left, 18.0), 12.0, 600, th::BAD);
        }

        // The side: add a topic, then the list.
        let sw = 320.0;
        let form = rect(a.left, y, sw, 136.0);
        ui.card(form, 18.0, false);
        let (fx, fw) = (form.left + 16.0, sw - 32.0);
        ui.field("topic-name", rect(fx, form.top + 16.0, fw, 34.0), &mut self.name, "Topic name");
        let (_, entered) = ui.field("topic-query", rect(fx, form.top + 58.0, fw, 34.0), &mut self.query, "Search query (optional)");
        if (ui.button(rect(form.right - 16.0 - 90.0, form.top + 98.0, 90.0, 30.0), "Watch", Btn::Primary) || entered) && !self.name.trim().is_empty() {
            let (n, q) = (self.name.trim().to_string(), self.query.trim().to_string());
            let q = if q.is_empty() { n.clone() } else { q };
            self.name.clear();
            self.query.clear();
            self.run(ctx.app, move |app| crate::commands::add_topic(app.state(), n, q).map(|_| ()));
        }
        let list = rect(a.left, form.bottom + 14.0, sw, a.bottom - form.bottom - 14.0);
        if self.topics.is_empty() {
            empty(ui, rect(list.left, list.top, sw, 160.0), "No topics yet", "Add what you care about.");
        } else {
            ui.begin_scroll("topics-list", list);
            let mut ly = list.top;
            for t in self.topics.clone() {
                let r = rect(list.left, ly, sw - 8.0, 84.0);
                ui.card(r, 14.0, false);
                ui.text(&t.name, rect(r.left + 14.0, r.top + 10.0, sw - 40.0, 20.0), 13.5, 700, if t.active { th::TEXT } else { th::MUTED });
                ui.text(&t.query, rect(r.left + 14.0, r.top + 30.0, sw - 40.0, 18.0), 11.5, 500, th::MUTED);
                let label = if t.active { "Pause" } else { "Resume" };
                if ui.button(rect(r.left + 14.0, r.top + 50.0, 84.0, 28.0), label, Btn::Ghost) {
                    let (id, on) = (t.id, !t.active);
                    self.run(ctx.app, move |app| crate::commands::set_topic_active(app.state(), id, on));
                }
                if ui.button(rect(r.left + 106.0, r.top + 50.0, 84.0, 28.0), "Delete", Btn::Danger) {
                    let id = t.id;
                    self.run(ctx.app, move |app| crate::commands::delete_topic(app.state(), id));
                }
                ly += 92.0;
            }
            ui.end_scroll("topics-list", ly - list.top);
        }

        // The stage.
        let sx = a.left + sw + 22.0;
        let stage = rect(sx, y, a.right - sx, a.bottom - y);
        if self.articles.is_empty() {
            empty(ui, rect(stage.left, stage.top, stage.right - stage.left, 220.0), "Nothing on air", "Scan after adding topics to fill the channel.");
        } else if let Some(article) = self.stage.paint(ui, stage, &self.articles.clone(), 9_000) {
            open_url(ctx.app, &article.url);
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                let _ = crate::commands::mark_article_seen(app.state(), article.id, true);
            });
        }
    }
}
