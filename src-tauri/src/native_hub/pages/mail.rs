//! Mail: the Gmail and Outlook inboxes in one channel, with a reader.

use super::common::{chip, empty, header, header_buttons, open_url, segmented};
use super::{Ctx, Slot};
use crate::connections::MailMessage;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use tauri::Manager;

const FILTERS: [&str; 3] = ["all", "gmail", "outlook"];

pub struct Mail {
    messages: Vec<MailMessage>,
    slot: Slot<Result<Vec<MailMessage>, String>>,
    body_slot: Slot<Result<String, String>>,
    loaded: bool,
    loading: bool,
    filter: usize,
    error: Option<String>,
    open: Option<MailMessage>,
    body: Option<Result<String, String>>,
}

impl Mail {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            slot: Slot::new(),
            body_slot: Slot::new(),
            loaded: false,
            loading: false,
            filter: 0,
            error: None,
            open: None,
            body: None,
        }
    }

    fn load(&mut self, app: &tauri::AppHandle) {
        self.loading = true;
        self.open = None;
        let (app, f) = (app.clone(), FILTERS[self.filter].to_string());
        self.slot.load(move || tauri::async_runtime::block_on(crate::connections::get_mail_inbox(app.state(), f, Some(16))));
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(r) = self.slot.take() {
            self.loading = false;
            match r {
                Ok(m) => {
                    self.messages = m;
                    self.error = None;
                }
                Err(e) => {
                    self.messages.clear();
                    self.error = Some(e);
                }
            }
        }
        if let Some(b) = self.body_slot.take() {
            self.body = Some(b);
        }
        if !self.loaded {
            self.loaded = true;
            self.load(ctx.app);
        }
        let a = ctx.area;
        let sub = match &self.open {
            Some(m) => format!("{} — {}", m.from, m.received_at),
            None => "Gmail + Outlook inbox in one channel".into(),
        };
        let y = header(ui, a, "Mail", &sub);

        // —— Reading one message ——
        if let Some(m) = self.open.clone() {
            let mut buttons = vec![("Back", Btn::Ghost)];
            if m.web_link.is_some() {
                buttons.insert(0, ("Open in browser", Btn::Ghost));
            }
            if let Some(i) = header_buttons(ui, a, &buttons) {
                if buttons[i].0 == "Back" {
                    self.open = None;
                } else if let Some(link) = &m.web_link {
                    open_url(ctx.app, link);
                }
            }
            let card = rect(a.left, y, a.right - a.left, a.bottom - y);
            ui.card(card, 18.0, false);
            let subject = if m.subject.is_empty() { "(no subject)".to_string() } else { m.subject.clone() };
            let w = card.right - card.left - 48.0;
            let sh = ui.para(&subject, card.left + 24.0, card.top + 20.0, w, 19.0, 700, th::TEXT);
            let body_top = card.top + 34.0 + sh;
            let area = rect(card.left + 24.0, body_top, w + 10.0, card.bottom - body_top - 12.0);
            match &self.body {
                None => ui.text("Opening message…", rect(area.left, area.top, 300.0, 20.0), 13.0, 500, th::MUTED),
                Some(Err(e)) => {
                    let e = e.clone();
                    ui.para(&e, area.left, area.top, w, 13.0, 500, th::BAD);
                }
                Some(Ok(text)) => {
                    let text = text.clone();
                    ui.begin_scroll("mail-body", area);
                    let h = ui.para(&text, area.left, area.top, w, 13.5, 400, th::SOFT);
                    ui.end_scroll("mail-body", h + 20.0);
                }
            }
            return;
        }

        // —— The inbox ——
        let fw: f32 = FILTERS.iter().map(|f| ui.width(f, 12.0, 600) + 26.0).sum::<f32>() + 4.0;
        let rw = ui.width("Refresh", 13.0, 600) + 32.0;
        let (pick, _) = segmented(ui, a.right - rw - 12.0 - fw, a.top + 4.0, &["All", "Gmail", "Outlook"], self.filter);
        if let Some(i) = pick {
            if i != self.filter {
                self.filter = i;
                self.load(ctx.app);
            }
        }
        if header_buttons(ui, a, &[(if self.loading { "…" } else { "Refresh" }, Btn::Primary)]).is_some() && !self.loading {
            self.load(ctx.app);
        }
        let list = rect(a.left, y, a.right - a.left, a.bottom - y);
        if let Some(e) = self.error.clone() {
            let card = rect(list.left, list.top, list.right - list.left, 150.0);
            ui.card(card, 16.0, false);
            ui.text("Mail not connected", rect(card.left + 20.0, card.top + 18.0, 400.0, 24.0), 15.0, 700, th::TEXT);
            ui.para(
                &format!("{e} — for Gmail, use your address plus an App password from myaccount.google.com/apppasswords. Connect it in the Connect channel."),
                card.left + 20.0,
                card.top + 48.0,
                card.right - card.left - 40.0,
                12.5,
                500,
                th::MUTED,
            );
            return;
        }
        if self.loading && self.messages.is_empty() {
            ui.text("Checking inbox…", rect(list.left, list.top, 300.0, 20.0), 13.0, 500, th::MUTED);
            return;
        }
        if self.messages.is_empty() {
            empty(ui, rect(list.left, list.top, list.right - list.left, 180.0), "Inbox is quiet", "Connect Gmail or Outlook in the Connect channel, then refresh.");
            return;
        }
        ui.begin_scroll("mail-list", list);
        let mut ly = list.top;
        for m in self.messages.clone() {
            let r = rect(list.left, ly, list.right - list.left - 8.0, 92.0);
            let (hover, _, clicked) = ui.hit(r);
            ui.card(r, 14.0, hover);
            if m.is_unread {
                ui.fill(rect(r.left + 8.0, r.top + 18.0, 4.0, 4.0), 2.0, th::ACCENT);
            }
            let cw = chip(ui, r.left + 18.0, r.top + 10.0, &m.provider.to_uppercase(), if m.provider == "gmail" { (255, 120, 100, 1.0) } else { (90, 170, 255, 1.0) });
            ui.text(&m.received_at, rect(r.left + 26.0 + cw, r.top + 8.0, 260.0, 24.0), 11.5, 500, th::MUTED);
            let subject = if m.subject.is_empty() { "(no subject)" } else { &m.subject };
            ui.text(subject, rect(r.left + 18.0, r.top + 34.0, r.right - r.left - 36.0, 20.0), 14.0, if m.is_unread { 700 } else { 600 }, th::TEXT);
            let line = format!("{} — {}", m.from, m.preview.replace('\n', " "));
            ui.text(&line, rect(r.left + 18.0, r.top + 58.0, r.right - r.left - 36.0, 20.0), 12.0, 500, th::MUTED);
            if clicked {
                self.open = Some(m.clone());
                self.body = None;
                let (app, provider, id) = (ctx.app.clone(), m.provider.clone(), m.id.clone());
                self.body_slot.load(move || tauri::async_runtime::block_on(crate::connections::get_mail_body(app.state(), provider, id)).map(|b| b.body));
                ui.scroll_top("mail-body");
            }
            ly += 100.0;
        }
        ui.end_scroll("mail-list", ly - list.top);
    }
}
