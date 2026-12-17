//! Events & Reminders: birthdays, deadlines and nudges, shown in the Morning Brief.

use super::common::{chip, empty, header, header_buttons, segmented};
use super::{Ctx, Slot};
use crate::models::EventItem;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use tauri::Manager;

const TYPES: [(&str, &str); 3] = [("birthday", "Birthday"), ("event", "Event"), ("reminder", "Reminder")];
const NOTIFY: [(i64, &str); 4] = [(0, "Morning of"), (1440, "1 day before"), (4320, "3 days before"), (10080, "1 week before")];

pub struct Events {
    list: Vec<EventItem>,
    slot: Slot<Result<Vec<EventItem>, String>>,
    loaded: bool,
    editing: Option<i64>,
    kind: usize,
    title: String,
    date: String,
    annual: bool,
    notify: usize,
    error: Option<String>,
}

impl Events {
    pub fn new() -> Self {
        Self {
            list: Vec::new(),
            slot: Slot::new(),
            loaded: false,
            editing: None,
            kind: 0,
            title: String::new(),
            date: String::new(),
            annual: true,
            notify: 0,
            error: None,
        }
    }

    fn reset(&mut self) {
        self.editing = None;
        self.kind = 0;
        self.title.clear();
        self.date.clear();
        self.annual = true;
        self.notify = 0;
        self.error = None;
    }

    /// Saves (or flips done on) an event, then reloads the list.
    #[allow(clippy::too_many_arguments)]
    fn save(&mut self, app: &tauri::AppHandle, id: Option<i64>, kind: String, title: String, date: String, annual: bool, notify: i64, done: bool) {
        let app = app.clone();
        self.slot.load(move || {
            crate::commands::upsert_event(app.state(), id, kind, title, date, annual, notify, done)?;
            crate::commands::list_events(app.state())
        });
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(r) = self.slot.take() {
            match r {
                Ok(list) => self.list = list,
                Err(e) => self.error = Some(e),
            }
        }
        if !self.loaded {
            self.loaded = true;
            let app = ctx.app.clone();
            self.slot.load(move || crate::commands::list_events(app.state()));
        }
        let a = ctx.area;
        let y = header(ui, a, "Events & Reminders", "Birthdays, deadlines, and nudges");
        if header_buttons(ui, a, &[("Clear", Btn::Ghost)]).is_some() {
            self.reset();
        }

        // The form.
        let form = rect(a.left, y, a.right - a.left, 124.0);
        ui.card(form, 18.0, false);
        let (fx, mut fy) = (form.left + 18.0, form.top + 16.0);
        let labels: Vec<&str> = TYPES.iter().map(|t| t.1).collect();
        let (pick, tw) = segmented(ui, fx, fy, &labels, self.kind);
        if let Some(i) = pick {
            self.kind = i;
        }
        let date_w = 150.0;
        let title_x = fx + tw + 12.0;
        let title_w = (form.right - 18.0 - date_w - 12.0 - 172.0 - title_x).max(140.0);
        ui.field("event-title", rect(title_x, fy, title_w, 34.0), &mut self.title, "Title");
        let dx = title_x + title_w + 12.0;
        ui.field("event-date", rect(dx, fy, date_w, 34.0), &mut self.date, "YYYY-MM-DD");
        // Quick dates.
        let today = chrono::Local::now().date_naive();
        for (i, (label, days)) in [("Today", 0), ("Tomorrow", 1)].into_iter().enumerate() {
            if ui.button(rect(dx + date_w + 8.0 + i as f32 * 84.0, fy + 2.0, 78.0, 30.0), label, Btn::Ghost) {
                self.date = (today + chrono::Duration::days(days)).format("%Y-%m-%d").to_string();
            }
        }
        fy += 50.0;
        let birthday = TYPES[self.kind].0 == "birthday";
        let mut x = fx;
        if birthday {
            x += chip(ui, fx, fy + 7.0, "YEARLY", th::ACCENT) + 14.0;
        } else {
            if ui.checkbox(rect(fx, fy + 4.0, 150.0, 26.0), "Repeats yearly", self.annual) {
                self.annual = !self.annual;
            }
            x += 160.0;
        }
        ui.text("Notify", rect(x, fy, 50.0, 34.0), 12.5, 600, th::SOFT);
        let nl: Vec<&str> = NOTIFY.iter().map(|n| n.1).collect();
        let (pick, _) = segmented(ui, x + 52.0, fy, &nl, self.notify);
        if let Some(i) = pick {
            self.notify = i;
        }
        let label = if self.editing.is_some() { "Update" } else { "Add" };
        if ui.button(rect(form.right - 18.0 - 110.0, fy, 110.0, 34.0), label, Btn::Primary) {
            let date_ok = chrono::NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d").is_ok();
            if self.title.trim().is_empty() {
                self.error = Some("Give it a title.".into());
            } else if !date_ok {
                self.error = Some("Enter the date as YYYY-MM-DD.".into());
            } else {
                let (id, kind, title, date) = (self.editing, TYPES[self.kind].0.to_string(), self.title.trim().to_string(), self.date.trim().to_string());
                let annual = birthday || self.annual;
                let notify = NOTIFY[self.notify].0;
                self.save(ctx.app, id, kind, title, date, annual, notify, false);
                self.reset();
            }
        }
        if let Some(e) = self.error.clone() {
            ui.text(&e, rect(form.left + 18.0, form.bottom + 4.0, 400.0, 20.0), 12.0, 600, th::BAD);
        }

        // The list.
        let top = form.bottom + 28.0;
        let list = rect(a.left, top, a.right - a.left, a.bottom - top);
        if self.list.is_empty() {
            empty(ui, rect(list.left, list.top, list.right - list.left, 180.0), "No events yet", "Add a birthday or reminder — it'll show in the Morning Brief.");
            return;
        }
        ui.begin_scroll("events-list", list);
        let mut ly = list.top;
        let items = self.list.clone();
        for ev in &items {
            let r = rect(list.left, ly, list.right - list.left - 8.0, 60.0);
            ui.card(r, 14.0, ui.hovered(r));
            let cw = chip(ui, r.left + 16.0, r.top + 20.0, &ev.event_type.to_uppercase(), if ev.event_type == "birthday" { (255, 160, 200, 1.0) } else { th::ACCENT });
            let tx = r.left + 28.0 + cw;
            ui.text(&ev.title, rect(tx, r.top + 9.0, r.right - tx - 280.0, 22.0), 14.0, 700, if ev.done { th::MUTED } else { th::TEXT });
            let meta = format!("{}{}{}", ev.occurs_on.chars().take(10).collect::<String>(), if ev.annual { " · annual" } else { "" }, if ev.done { " · done" } else { "" });
            ui.text(&meta, rect(tx, r.top + 31.0, 300.0, 18.0), 11.5, 500, th::MUTED);
            let mut bx = r.right - 14.0;
            let actions = [("Delete", Btn::Danger), (if ev.done { "Undo" } else { "Done" }, Btn::Ghost), ("Edit", Btn::Ghost)];
            for (label, kind) in actions {
                let w = ui.width(label, 12.0, 600) + 26.0;
                bx -= w;
                if ui.button(rect(bx, r.top + 13.0, w, 34.0), label, kind) {
                    match label {
                        "Delete" => {
                            let (app, id) = (ctx.app.clone(), ev.id);
                            self.slot.load(move || {
                                crate::commands::delete_event(app.state(), id)?;
                                crate::commands::list_events(app.state())
                            });
                        }
                        "Edit" => {
                            self.editing = Some(ev.id);
                            self.kind = TYPES.iter().position(|t| t.0 == ev.event_type).unwrap_or(1);
                            self.title = ev.title.clone();
                            self.date = ev.occurs_on.chars().take(10).collect();
                            self.annual = ev.annual;
                            self.notify = NOTIFY.iter().position(|n| n.0 == ev.notify_minutes_before).unwrap_or(0);
                            self.error = None;
                        }
                        _ => {
                            let e = ev.clone();
                            self.save(ctx.app, Some(e.id), e.event_type, e.title, e.occurs_on.chars().take(10).collect(), e.annual, e.notify_minutes_before, !e.done);
                        }
                    }
                }
                bx -= 8.0;
            }
            ly += 68.0;
        }
        ui.end_scroll("events-list", ly - list.top);
    }
}
