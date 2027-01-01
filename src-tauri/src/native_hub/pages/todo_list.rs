//! Your to-do list as a column, in the Tasks window and beside your goals: one list, which the
//! To-do widgets write too.

use super::common::{empty, section};
use tauri::AppHandle;
use crate::native_bar::gfx::rect;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::todo::Item;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct TodoList {
    pub items: Vec<Item>,
    at: Option<Instant>,
    entry: String,
}

impl TodoList {
    /// Reads it again when it is a second old; at once after a click or a key (an edit saves the
    /// whole list: it starts from the newest one, a widget may have just changed it).
    /// (`app` is None only in the tests: nothing is read or kept then)
    pub fn read(&mut self, ui: &Ui, app: Option<&AppHandle>) {
        let Some(app) = app else { return };
        if ui.input.click.is_some() || !ui.input.keys.is_empty() {
            self.at = None;
        }
        if self.at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.at = Some(Instant::now());
            self.items = crate::todo::list(app).unwrap_or_default();
        }
    }

    /// How many are left to do.
    pub fn left(&self) -> usize {
        self.items.iter().filter(|i| !i.done).count()
    }

    /// Draws it. With `goals`, each open one can become a goal: it leaves the list, and comes back from here.
    pub fn paint(&mut self, ui: &mut Ui, app: Option<&AppHandle>, (x, y, w, bottom): (f32, f32, f32, f32), goals: bool) -> Option<String> {
        // (the room of the scroll bar, as in the other columns)
        let w = w - 10.0;
        let done = self.items.len() - self.left();
        let mut changed = false;
        let mut goal = None;
        if section(ui, x, y, w, "To-do", (done > 0).then_some("Clear done")) {
            self.items.retain(|i| !i.done);
            changed = true;
        }
        let fy = y + 32.0;
        let (_, enter) = ui.field("tasks-new", rect(x, fy, w - 84.0, 38.0), &mut self.entry, "Add a to-do");
        let add = ui.button(rect(x + w - 76.0, fy, 76.0, 38.0), "Add", Btn::Primary);
        if (enter || add) && !self.entry.trim().is_empty() {
            let id = format!("h{}", chrono::Local::now().timestamp_millis());
            self.items.push(Item { id, text: self.entry.trim().to_string(), done: false });
            self.entry.clear();
            changed = true;
        }
        let list = rect(x, fy + 50.0, w + 10.0, bottom - fy - 50.0);
        if self.items.is_empty() {
            empty(ui, rect(x, list.top, w, 120.0), "Nothing to do", "The To-do widget shows it too");
        } else {
            ui.begin_scroll("tasks-todo", list);
            let mut ly = list.top;
            // the ones left to do first
            let mut order: Vec<usize> = (0..self.items.len()).collect();
            order.sort_by_key(|i| self.items[*i].done);
            let mut remove = None;
            for i in order {
                let r = rect(x, ly, w, 42.0);
                let hover = ui.hovered(r);
                ui.card(r, 12.0, hover);
                let it = &mut self.items[i];
                let more = if goals && hover && !it.done { 76.0 } else { 0.0 };
                if ui.checkbox(rect(x + 14.0, ly, w - 64.0 - more, 42.0), &it.text, it.done) {
                    it.done = !it.done;
                    changed = true;
                }
                if it.done {
                    let tw = ui.width(&it.text, 12.5, 500).min(w - 90.0);
                    ui.fill(rect(x + 37.0, ly + 21.0, tw, 1.0), 0.0, th::MUTED);
                }
                if more > 0.0 && ui.button(rect(r.right - 40.0 - 74.0, ly + 7.0, 70.0, 28.0), "To goals", Btn::Ghost) {
                    goal = Some(it.text.clone());
                    remove = Some(i);
                }
                if hover && ui.icon_button(rect(r.right - 36.0, ly + 7.0, 28.0, 28.0), "trash", th::SOFT) {
                    remove = Some(i);
                }
                ly += 48.0;
            }
            if let Some(i) = remove {
                self.items.remove(i);
                changed = true;
            }
            ui.end_scroll("tasks-todo", ly - list.top);
        }
        if changed {
            if let Some(app) = app {
                crate::todo::save(app, &self.items);
            }
            self.at = Some(Instant::now());
        }
        goal
    }
}
