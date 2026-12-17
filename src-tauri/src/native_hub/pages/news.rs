//! News TV: image-first headlines from your RSS feeds, rotating like a channel.

use super::common::{empty, header, header_buttons, open_url, Stage};
use super::{Ctx, Slot};
use crate::models::{Article, Feed};
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use tauri::Manager;

type Loaded = Result<(Vec<Article>, Vec<Feed>, Option<String>), String>;

pub struct News {
    articles: Vec<Article>,
    feeds: Vec<Feed>,
    slot: Slot<Loaded>,
    loaded: bool,
    busy: bool,
    show_feeds: bool,
    label: String,
    url: String,
    status: Option<String>,
    error: Option<String>,
    stage: Stage,
}

fn read(app: &tauri::AppHandle) -> Result<(Vec<Article>, Vec<Feed>), String> {
    Ok((crate::commands::list_articles(app.state(), false, None)?, crate::commands::list_feeds(app.state())?))
}

impl News {
    pub fn new() -> Self {
        Self {
            articles: Vec::new(),
            feeds: Vec::new(),
            slot: Slot::new(),
            loaded: false,
            busy: false,
            show_feeds: false,
            label: String::new(),
            url: String::new(),
            status: None,
            error: None,
            stage: Stage::new(),
        }
    }

    /// Reads the stories; `refresh` pulls the feeds first (and does so by itself
    /// when there is nothing yet).
    fn load(&mut self, app: &tauri::AppHandle, refresh: bool) {
        self.busy = true;
        let app = app.clone();
        self.slot.load(move || {
            let (a, f) = read(&app)?;
            if !refresh && !a.is_empty() {
                return Ok((a, f, None));
            }
            let n = crate::commands::refresh_news(app.state())?;
            let (a, f) = read(&app)?;
            let msg = if n > 0 { format!("Updated {n} stories") } else { "No new stories".into() };
            Ok((a, f, Some(msg)))
        });
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(r) = self.slot.take() {
            self.busy = false;
            match r {
                Ok((a, f, msg)) => {
                    self.articles = a;
                    self.feeds = f;
                    self.status = msg;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if !self.loaded {
            self.loaded = true;
            self.status = Some("Tuning channel…".into());
            self.load(ctx.app, false);
        }
        let a = ctx.area;
        let mut y = header(ui, a, "News TV", "Image-first headlines — auto-rotating like a channel");
        match header_buttons(ui, a, &[(if self.busy { "…" } else { "Refresh" }, Btn::Primary), ("Feeds", if self.show_feeds { Btn::On } else { Btn::Ghost })]) {
            Some(0) if !self.busy => {
                self.status = None;
                self.load(ctx.app, true);
            }
            Some(1) => self.show_feeds = !self.show_feeds,
            _ => {}
        }
        if let Some(e) = self.error.clone() {
            ui.text(&e, rect(a.left, y - 14.0, a.right - a.left, 18.0), 12.0, 600, th::BAD);
        } else if let Some(s) = self.status.clone() {
            ui.text(&s, rect(a.left, y - 14.0, a.right - a.left, 18.0), 12.0, 500, th::MUTED);
        }
        y += 10.0;

        if self.show_feeds {
            let rows = self.feeds.len().min(5) as f32;
            let panel = rect(a.left, y, a.right - a.left, 72.0 + rows * 40.0);
            ui.card(panel, 18.0, false);
            let (px, pw) = (panel.left + 16.0, panel.right - panel.left - 32.0);
            let lw = (pw - 100.0) * 0.32;
            ui.field("feed-label", rect(px, panel.top + 16.0, lw, 36.0), &mut self.label, "Label");
            let (_, entered) = ui.field("feed-url", rect(px + lw + 10.0, panel.top + 16.0, pw - lw - 100.0, 36.0), &mut self.url, "RSS URL");
            if (ui.button(rect(panel.right - 16.0 - 80.0, panel.top + 16.0, 80.0, 36.0), "Add", Btn::Primary) || entered)
                && !self.label.trim().is_empty()
                && !self.url.trim().is_empty()
            {
                let (app, l, u) = (ctx.app.clone(), self.label.trim().to_string(), self.url.trim().to_string());
                self.label.clear();
                self.url.clear();
                self.slot.load(move || {
                    crate::commands::add_feed(app.state(), l, u)?;
                    let (a, f) = read(&app)?;
                    Ok((a, f, Some("Feed added — hit Refresh to pull it".into())))
                });
            }
            let mut fy = panel.top + 64.0;
            for f in self.feeds.clone().iter().take(5) {
                ui.text(&f.label, rect(px, fy, 220.0, 32.0), 13.0, 600, th::TEXT);
                ui.text(&f.url, rect(px + 230.0, fy, pw - 340.0, 32.0), 11.5, 500, th::MUTED);
                if ui.button(rect(panel.right - 16.0 - 90.0, fy, 90.0, 32.0), "Remove", Btn::Danger) {
                    let (app, id) = (ctx.app.clone(), f.id);
                    self.slot.load(move || {
                        crate::commands::delete_feed(app.state(), id)?;
                        let (a, f) = read(&app)?;
                        Ok((a, f, None))
                    });
                }
                fy += 40.0;
            }
            y = panel.bottom + 16.0;
        }

        let stage = rect(a.left, y, a.right - a.left, a.bottom - y);
        if self.articles.is_empty() {
            let hint = if self.feeds.is_empty() { "Add an RSS feed under Feeds, then hit Refresh." } else { "Hit Refresh to pull visual stories from your feeds." };
            empty(ui, rect(stage.left, stage.top, stage.right - stage.left, 220.0), "No articles yet", hint);
        } else if let Some(article) = self.stage.paint(ui, stage, &self.articles.clone(), 9_000) {
            open_url(ctx.app, &article.url);
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                let _ = crate::commands::mark_article_seen(app.state(), article.id, true);
            });
        }
    }
}
