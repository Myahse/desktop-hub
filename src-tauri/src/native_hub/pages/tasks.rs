//! Tasks: your to-do list, the apps open now (switch, minimize, close, and the RAM each one
//! uses), and the apps you used lately, to open them again.

use super::common::{empty, header, header_buttons, section};
use super::{Ctx, Slot};
use crate::native_bar::gfx::rect;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::recent::App;
use crate::taskbar_apps::DockApp;
use crate::todo::Item;
use std::collections::HashMap;
use std::time::{Duration, Instant};

struct State {
    open: Vec<DockApp>,
    ram_of: HashMap<String, u64>,
    ram: (u64, u64),
    lately: Vec<(App, bool)>,
    /// icons read this time: program → picture
    icons: Vec<(String, Option<String>)>,
    remembers: bool,
}

pub struct Tasks {
    todo: Vec<Item>,
    todo_at: Option<Instant>,
    entry: String,
    state: Option<State>,
    slot: Slot<State>,
    asked: Option<Instant>,
    icons: HashMap<String, Option<String>>,
    /// "Forget" was clicked once: a second click does it.
    forget_at: Option<Instant>,
}

impl Tasks {
    pub fn new() -> Self {
        Self { todo: Vec::new(), todo_at: None, entry: String::new(), state: None, slot: Slot::new(), asked: None, icons: HashMap::new(), forget_at: None }
    }

    fn read(&mut self, app: &tauri::AppHandle) {
        // the widgets write the same list
        if self.todo_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.todo_at = Some(Instant::now());
            self.todo = crate::todo::list(app).unwrap_or_default();
        }
        if let Some(mut s) = self.slot.take() {
            self.icons.extend(s.icons.drain(..));
            self.state = Some(s);
        }
        if self.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.asked = Some(Instant::now());
            let app = app.clone();
            let known: Vec<String> = self.icons.keys().cloned().collect();
            self.slot.load(move || {
                let mut open = crate::taskbar_apps::list_taskbar_apps().unwrap_or_default();
                open.retain(|a| !a.windows.is_empty() && !a.exe_name.to_lowercase().starts_with("desktop-hub"));
                let lately = crate::recent::apps(&app);
                let icons = lately.iter().take(20).filter(|(a, _)| !known.contains(&a.path)).map(|(a, _)| (a.path.clone(), crate::desktop_icons::app_icon_uri(&a.path))).collect();
                State { open, ram_of: crate::memory::by_app(), ram: crate::memory::now(), lately, icons, remembers: crate::recent::on(&app) }
            });
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        self.read(ctx.app);
        ui.wake_in(2000);
        let a = ctx.area;
        let sub = match &self.state {
            Some(s) => format!("{} app{} open · {} of RAM free", s.open.len(), if s.open.len() == 1 { "" } else { "s" }, crate::memory::gb(s.ram.0)),
            None => "Your to-dos and your apps".into(),
        };
        let top = header(ui, a, "Tasks", &sub);
        if header_buttons(ui, a, &[("Free up RAM", Btn::Primary)]).is_some() {
            std::thread::spawn(crate::memory::free_and_tell);
        }
        let gap = 24.0;
        let w = a.right - a.left;
        let cw = (w - gap) / 2.0;
        self.todo_column(ui, ctx, a.left, top, cw, a.bottom);
        self.apps_column(ui, ctx, a.left + cw + gap, top, cw, a.bottom);
    }

    fn todo_column(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, y: f32, w: f32, bottom: f32) {
        let done = self.todo.iter().filter(|i| i.done).count();
        let mut changed = false;
        if section(ui, x, y, w, "To-do", (done > 0).then_some("Clear done")) {
            self.todo.retain(|i| !i.done);
            changed = true;
        }
        let fy = y + 32.0;
        let (_, enter) = ui.field("tasks-new", rect(x, fy, w - 84.0, 38.0), &mut self.entry, "Add a to-do");
        let add = ui.button(rect(x + w - 76.0, fy, 76.0, 38.0), "Add", Btn::Primary);
        if (enter || add) && !self.entry.trim().is_empty() {
            let id = format!("h{}", chrono::Local::now().timestamp_millis());
            self.todo.push(Item { id, text: self.entry.trim().to_string(), done: false });
            self.entry.clear();
            changed = true;
        }
        let list = rect(x, fy + 50.0, w, bottom - fy - 50.0);
        if self.todo.is_empty() {
            empty(ui, rect(x, list.top, w, 120.0), "Nothing to do", "The To-do widget on the desktop shows this same list.");
        } else {
            ui.begin_scroll("tasks-todo", list);
            let mut ly = list.top;
            // the ones left to do first
            let mut order: Vec<usize> = (0..self.todo.len()).collect();
            order.sort_by_key(|i| self.todo[*i].done);
            let mut remove = None;
            for i in order {
                let r = rect(x, ly, w - 10.0, 42.0);
                let hover = ui.hovered(r);
                ui.card(r, 12.0, hover);
                let it = &mut self.todo[i];
                if ui.checkbox(rect(x + 14.0, ly, w - 64.0, 42.0), &it.text, it.done) {
                    it.done = !it.done;
                    changed = true;
                }
                if it.done {
                    let tw = ui.width(&it.text, 12.5, 500).min(w - 90.0);
                    ui.fill(rect(x + 37.0, ly + 21.0, tw, 1.0), 0.0, th::MUTED);
                }
                if hover && ui.icon_button(rect(r.right - 36.0, ly + 7.0, 28.0, 28.0), "trash", th::SOFT) {
                    remove = Some(i);
                }
                ly += 48.0;
            }
            if let Some(i) = remove {
                self.todo.remove(i);
                changed = true;
            }
            ui.end_scroll("tasks-todo", ly - list.top);
        }
        if changed {
            crate::todo::save(ctx.app, &self.todo);
            self.todo_at = Some(Instant::now());
        }
    }

    fn apps_column(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, top: f32, w: f32, bottom: f32) {
        let Some(s) = &mut self.state else {
            ui.text("Looking at your apps…", rect(x, top, w, 20.0), 12.5, 500, th::MUTED);
            return;
        };
        let body = rect(x, top, w, bottom - top);
        ui.begin_scroll("tasks-apps", body);
        let w = w - 10.0;
        let mut y = top;
        let mut again = false;
        section(ui, x, y, w, "Open now", None);
        y += 32.0;
        for app in &s.open {
            let ram = s.ram_of.get(&exe_file(app)).copied().unwrap_or(0);
            for (n, win) in app.windows.iter().enumerate() {
                let r = rect(x, y, w, 46.0);
                let (hover, _, clicked) = ui.hit(rect(x, y, w - 76.0, 46.0));
                let hover = hover || ui.hovered(r);
                ui.card(r, 12.0, hover);
                if n == 0 {
                    if let Some(i) = app.icon.as_deref() {
                        ui.image(i, rect(x + 11.0, y + 11.0, 24.0, 24.0), 4.0);
                    }
                }
                let name = crate::seethrough::pretty(&app.exe_name);
                let title = if win.title.is_empty() { &name } else { &win.title };
                let tw = w - 46.0 - 84.0;
                ui.text(title, rect(x + 46.0, y + 4.0, tw, 20.0), 13.0, 600, if win.minimized { th::SOFT } else { th::TEXT });
                let mut line = name.clone();
                if n == 0 && ram > 0 {
                    line += &format!(" · {}", size(ram));
                }
                if win.minimized {
                    line += " · minimized";
                }
                ui.text(&line, rect(x + 46.0, y + 23.0, tw, 17.0), 11.0, 500, th::MUTED);
                let hwnd = win.hwnd;
                if clicked {
                    std::thread::spawn(move || crate::taskbar_apps::focus_taskbar_app(hwnd));
                }
                for (i, (icon, action)) in [("min", "minimize"), ("close", "close")].into_iter().enumerate() {
                    if ui.icon_button(rect(x + w - 72.0 + i as f32 * 34.0, y + 9.0, 28.0, 28.0), icon, th::SOFT) {
                        // the app is asked to close, so it can still offer to save
                        let _ = crate::taskbar_apps::set_dock_window_state(hwnd, action.into());
                        again = true;
                    }
                }
                y += 52.0;
            }
        }
        if s.open.is_empty() {
            ui.text("No app open.", rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }

        y += 16.0;
        let sure = self.forget_at.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        if section(ui, x, y, w, "Used lately", (!s.lately.is_empty()).then_some(if sure { "Forget all?" } else { "Forget" })) {
            if sure {
                crate::recent::forget_all(ctx.app);
                s.lately.clear();
                self.forget_at = None;
            } else {
                self.forget_at = Some(Instant::now());
            }
        }
        y += 28.0;
        ui.text("Remember the apps, songs and games I use", rect(x, y, w - 50.0, 22.0), 12.0, 500, th::SOFT);
        if ui.toggle(rect(x + w - 40.0, y, 40.0, 22.0), s.remembers, "tasks-remember") {
            s.remembers = !s.remembers;
            crate::recent::set_on(ctx.app, s.remembers);
        }
        y += 24.0;
        ui.text("Kept on this PC only: names and times, never what is in your windows.", rect(x, y, w, 18.0), 11.0, 500, th::MUTED);
        y += 28.0;
        for (app, open) in s.lately.iter().take(20) {
            let r = rect(x, y, w, 46.0);
            let (hover, _, clicked) = ui.hit(r);
            ui.card(r, 12.0, hover);
            if let Some(Some(i)) = self.icons.get(&app.path) {
                ui.image(i, rect(x + 11.0, y + 11.0, 24.0, 24.0), 4.0);
            }
            ui.text(&app.name, rect(x + 46.0, y + 4.0, w - 130.0, 20.0), 13.0, 600, th::TEXT);
            let mut line = crate::recent::ago(app.used.max(app.opened));
            if app.secs >= 60 {
                line += &format!(" · used {}", crate::gamer::hm(app.secs));
            }
            if app.times > 0 {
                line += &format!(" · opened {} time{}", app.times, if app.times == 1 { "" } else { "s" });
            }
            ui.text(&line, rect(x + 46.0, y + 23.0, w - 130.0, 17.0), 11.0, 500, th::MUTED);
            let (label, c) = match (open, hover) {
                (true, false) => ("Open", th::GOOD),
                (true, true) => ("Switch to it", th::ACCENT),
                (false, true) => ("Open it", th::ACCENT),
                _ => ("", th::MUTED),
            };
            ui.text_right(label, x + w - 14.0, y, 46.0, 11.5, 600, c);
            if clicked {
                let here = s.open.iter().find(|o| crate::seethrough::pretty(&o.exe_name) == app.name).and_then(|o| o.windows.first()).map(|win| win.hwnd);
                match here {
                    Some(hwnd) => {
                        std::thread::spawn(move || crate::taskbar_apps::focus_taskbar_app(hwnd));
                    }
                    None => crate::recent::open(ctx.app, app),
                }
            }
            y += 52.0;
        }
        if again {
            // the list is read again once the window is gone
            self.asked = Some(Instant::now() - Duration::from_millis(1500));
            ui.wake_in(600);
        }
        ui.end_scroll("tasks-apps", y - top);
    }
}

/// The program's file name in small letters, as `memory::by_app` lists it.
fn exe_file(a: &DockApp) -> String {
    let p = a.launch_path.as_deref().unwrap_or(&a.exe_name).to_lowercase();
    let f = p.rsplit('\\').next().unwrap_or(&p);
    if f.ends_with(".exe") { f.to_string() } else { format!("{f}.exe") }
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 { crate::memory::gb(bytes) } else { format!("{} MB", bytes >> 20) }
}
