//! Notes: quick thoughts and checklists, searchable, pinnable to the Morning Brief.

use super::common::{empty, header, header_buttons};
use super::{Ctx, Slot};
use crate::models::Note;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Clone, Serialize, Deserialize)]
struct Check {
    id: String,
    text: String,
    done: bool,
}

pub struct Notes {
    list: Vec<Note>,
    slot: Slot<Result<Vec<Note>, String>>,
    saved: Slot<Result<Note, String>>,
    loaded: bool,
    query: String,
    selected: Option<i64>,
    title: String,
    body: String,
    pinned: bool,
    checks: Vec<Check>,
    check_text: String,
    note: Option<String>,
}

impl Notes {
    pub fn new() -> Self {
        Self {
            list: Vec::new(),
            slot: Slot::new(),
            saved: Slot::new(),
            loaded: false,
            query: String::new(),
            selected: None,
            title: String::new(),
            body: String::new(),
            pinned: false,
            checks: Vec::new(),
            check_text: String::new(),
            note: None,
        }
    }

    fn load(&mut self, app: &tauri::AppHandle) {
        self.loaded = true;
        let app = app.clone();
        self.slot.load(move || crate::commands::list_notes(app.state()));
    }

    fn select(&mut self, n: &Note) {
        self.selected = Some(n.id);
        self.title = n.title.clone();
        self.body = n.body.clone();
        self.pinned = n.pinned;
        self.checks = serde_json::from_str(&n.checklist_json).unwrap_or_default();
        self.note = None;
    }

    fn reset(&mut self) {
        self.selected = None;
        self.title.clear();
        self.body.clear();
        self.pinned = false;
        self.checks.clear();
        self.note = None;
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(Ok(list)) = self.slot.take() {
            self.list = list;
        }
        if let Some(r) = self.saved.take() {
            match r {
                Ok(n) => {
                    self.select(&n);
                    self.note = Some("Saved".into());
                }
                Err(e) => self.note = Some(e),
            }
            self.load(ctx.app);
        }
        if !self.loaded {
            self.load(ctx.app);
        }
        let a = ctx.area;
        let y = header(ui, a, "Notes", "Quick thoughts and checklists");
        if header_buttons(ui, a, &[("New", Btn::Primary)]).is_some() {
            self.reset();
            ui.st.focus = Some(crate::native_hub::ui::id("note-title"));
        }
        ui.field("note-search", rect(a.left, y, a.right - a.left, 38.0), &mut self.query, "Search notes…");

        // The list.
        let top = y + 52.0;
        let lw = 300.0;
        let list_r = rect(a.left, top, lw, a.bottom - top);
        let q = self.query.trim().to_lowercase();
        let shown: Vec<Note> = self
            .list
            .iter()
            .filter(|n| q.is_empty() || n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q))
            .cloned()
            .collect();
        if shown.is_empty() {
            empty(ui, rect(list_r.left, list_r.top, lw, 180.0), "No notes", "Capture something for tomorrow's brief.");
        } else {
            ui.begin_scroll("notes-list", list_r);
            let mut ly = list_r.top;
            for n in &shown {
                let r = rect(list_r.left, ly, lw - 8.0, 66.0);
                let (hover, _, clicked) = ui.hit(r);
                let on = self.selected == Some(n.id);
                ui.card(r, 14.0, hover || on);
                if on {
                    ui.stroke(r, 14.0, (96, 165, 255, 0.7), 1.5);
                }
                let title = format!("{}{}", if n.pinned { "Pinned · " } else { "" }, if n.title.is_empty() { "Untitled" } else { &n.title });
                ui.text(&title, rect(r.left + 14.0, r.top + 10.0, lw - 36.0, 20.0), 13.5, 700, th::TEXT);
                ui.text(&n.body.replace('\n', " "), rect(r.left + 14.0, r.top + 32.0, lw - 36.0, 20.0), 12.0, 500, th::MUTED);
                if clicked {
                    self.select(n);
                }
                ly += 74.0;
            }
            ui.end_scroll("notes-list", ly - list_r.top);
        }

        // The editor.
        let ex = a.left + lw + 20.0;
        let ew = a.right - ex;
        let ed = rect(ex, top, ew, a.bottom - top);
        ui.card(ed, 18.0, false);
        let ix = ex + 18.0;
        let iw = ew - 36.0;
        let mut ey = top + 18.0;
        ui.field("note-title", rect(ix, ey, iw, 38.0), &mut self.title, "Title");
        ey += 48.0;
        let body_h = ((a.bottom - top) * 0.34).clamp(120.0, 260.0);
        ui.area("note-body", rect(ix, ey, iw, body_h), &mut self.body, "Write a note…");
        ey += body_h + 12.0;
        if ui.checkbox(rect(ix, ey, 220.0, 26.0), "Pin to Morning Brief", self.pinned) {
            self.pinned = !self.pinned;
        }
        ey += 36.0;
        // Checklist.
        let (_, entered) = ui.field("note-check", rect(ix, ey, iw - 84.0, 36.0), &mut self.check_text, "Checklist item");
        let add = ui.button(rect(ix + iw - 76.0, ey, 76.0, 36.0), "Add", Btn::Ghost);
        if (entered || add) && !self.check_text.trim().is_empty() {
            let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
            self.checks.push(Check { id, text: self.check_text.trim().to_string(), done: false });
            self.check_text.clear();
        }
        ey += 44.0;
        let actions_y = ed.bottom - 54.0;
        let mut remove = None;
        for (i, c) in self.checks.iter_mut().enumerate() {
            if ey + 30.0 > actions_y - 4.0 {
                break;
            }
            if ui.checkbox(rect(ix, ey, iw - 44.0, 28.0), &c.text, c.done) {
                c.done = !c.done;
            }
            if c.done {
                let w = ui.width(&c.text, 12.5, 500);
                ui.fill(rect(ix + 23.0, ey + 14.0, w, 1.2), 0.0, th::MUTED);
            }
            if ui.icon_button(rect(ix + iw - 30.0, ey, 28.0, 28.0), "close", th::BAD) {
                remove = Some(i);
            }
            ey += 32.0;
        }
        if let Some(i) = remove {
            self.checks.remove(i);
        }
        // Save / Delete.
        if let Some(n) = self.note.clone() {
            ui.text(&n, rect(ix, actions_y, iw - 220.0, 36.0), 12.0, 600, if n == "Saved" { th::GOOD } else { th::BAD });
        }
        if ui.button(rect(ix + iw - 96.0, actions_y, 96.0, 36.0), "Save", Btn::Primary) {
            let (app, id, title, body, pinned) = (ctx.app.clone(), self.selected, self.title.trim().to_string(), self.body.clone(), self.pinned);
            let checks = serde_json::to_string(&self.checks).unwrap_or_else(|_| "[]".into());
            let title = if title.is_empty() { "Untitled".to_string() } else { title };
            self.saved.load(move || crate::commands::upsert_note(app.state(), id, title, body, pinned, checks));
        }
        if let Some(id) = self.selected {
            if ui.button(rect(ix + iw - 200.0, actions_y, 96.0, 36.0), "Delete", Btn::Danger) {
                let app = ctx.app.clone();
                self.reset();
                self.loaded = true;
                self.slot.load(move || {
                    crate::commands::delete_note(app.state(), id)?;
                    crate::commands::list_notes(app.state())
                });
            }
        }
    }
}
