//! Tasks: your to-do list, the apps open now (switch, minimize, close, and the RAM each one
//! uses), those in the background this laptop can do without, and the apps you used lately, to open them again. It has its own window, in three
//! columns, two, or one at a time, as wide as you make it.

use super::common::{empty, section, segmented};
use super::{Ctx, Slot};
use crate::native_hub::own_window::TASKS;
use crate::native_bar::gfx::{rect, rgba};
use crate::native_hub::ui::{th, Btn, Ui};
use crate::recent::App;
use crate::taskbar_apps::DockApp;
use crate::todo::Item;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F11};

/// The window's own buttons, at the top right.
const BUTTONS: f32 = 92.0;
const TABS: [&str; 3] = ["To-do", "Open", "Lately"];

/// How many columns fit side by side.
fn columns(w: f32) -> usize {
    match w {
        w if w >= 980.0 => 3,
        w if w >= 640.0 => 2,
        _ => 1,
    }
}

struct State {
    open: Vec<DockApp>,
    ram_of: HashMap<String, u64>,
    ram: (u64, u64),
    lately: Vec<(App, bool)>,
    behind: Vec<crate::background::Row>,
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
    /// The same for closing a background app, or all of them (None).
    close_at: Option<(Option<&'static str>, Instant)>,
    /// Which list shows, in a narrow window (or beside the to-dos in a middling one).
    tab: usize,
}

impl Tasks {
    pub fn new() -> Self {
        Self { todo: Vec::new(), todo_at: None, entry: String::new(), state: None, slot: Slot::new(), asked: None, icons: HashMap::new(), forget_at: None, close_at: None, tab: std::env::var("LUCENT_PROBE_MUSIC").ok().and_then(|p| p.split_once("tab:")?.1.split(',').next()?.parse().ok()).filter(|_| crate::native_hub::own_window::probed("tasks")).unwrap_or(0) }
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
                let behind = crate::background::list(&app);
                let icons = lately.iter().take(20).map(|(a, _)| &a.path).chain(behind.iter().map(|b| &b.app.path)).filter(|p| !known.contains(p)).map(|p| (p.clone(), crate::desktop_icons::app_icon_uri(p))).collect();
                State { behind, open, ram_of: crate::memory::by_app(), ram: crate::memory::now(), lately, icons, remembers: crate::recent::on(&app) }
            });
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        // (an edit saves the whole list: it starts from the newest one, a widget may have just changed it)
        if ui.input.click.is_some() || !ui.input.keys.is_empty() {
            self.todo_at = None;
        }
        self.read(ctx.app);
        ui.wake_in(2000);
        let a = ctx.area;
        ui.ground(a, (18, 19, 25, 1.0));
        if let Some(b) = ui.gfx.gradient((0.0, a.top), (0.0, a.top + 260.0), &[(0.0, rgba(70, 104, 170, 0.32)), (1.0, rgba(70, 104, 170, 0.0))]) {
            unsafe { ui.dc.FillRectangle(&rect(a.left, a.top, a.right - a.left, 260.0), &b) };
        }

        // —— the top: the title, the window ——
        let full = TASKS.is_full();
        let mut bx = a.right - BUTTONS;
        for (icon, on) in [("max", full), ("pin", TASKS.is_pinned())] {
            bx -= 34.0;
            if ui.icon_button(rect(bx, a.top + 12.0, 28.0, 28.0), icon, if on { th::ACCENT } else { th::TEXT }) {
                if icon == "pin" { TASKS.toggle_pin() } else { TASKS.set_full(!full) }
            }
        }
        for &k in &ui.input.keys {
            if k == VK_F11.0 || (k == VK_ESCAPE.0 && full && ui.st.focus.is_none()) {
                TASKS.set_full(!full);
            }
        }
        let n = columns(a.right - a.left);
        let pad = if n == 1 { 16.0 } else { 28.0 };
        // (on a very wide screen it all stays readable, in the middle)
        let w = (a.right - a.left - 2.0 * pad).min(1500.0);
        let x = (a.left + a.right - w) / 2.0;
        ui.text("Tasks", rect(x, a.top + 12.0, 120.0, 32.0), 22.0, 700, th::TEXT);
        if n > 1 {
            let left = self.todo.iter().filter(|i| !i.done).count();
            let mut sub = match left {
                0 => "Nothing left to do".to_string(),
                n => format!("{n} to do"),
            };
            if let Some(s) = &self.state {
                sub += &format!("  ·  {} app{} open", s.open.len(), if s.open.len() == 1 { "" } else { "s" });
            }
            ui.text(&sub, rect(x + 78.0, a.top + 15.0, (bx - x - 90.0).max(0.0), 28.0), 12.5, 500, th::MUTED);
        }

        // —— the lists, as many beside each other as fit ——
        let (gap, bottom) = (28.0, a.bottom - 14.0);
        let mut top = a.top + 60.0;
        match n {
            3 => {
                let cw = (w - 2.0 * gap) / 3.0;
                self.todo_column(ui, ctx, x, top, cw, bottom);
                self.open_column(ui, ctx, x + cw + gap, top, cw, bottom);
                self.lately_column(ui, ctx, x + 2.0 * (cw + gap), top, cw, bottom);
            }
            2 => {
                let cw = (w - gap) / 2.0;
                let x2 = x + cw + gap;
                self.todo_column(ui, ctx, x, top, cw, bottom);
                if let (Some(t), _) = segmented(ui, x2, top - 6.0, &TABS[1..], self.tab.max(1) - 1) {
                    self.tab = t + 1;
                }
                let r = rect(x2, top + 40.0, cw, bottom - top - 40.0);
                self.list(ui, ctx, self.tab.max(1), r);
            }
            _ => {
                if let (Some(t), _) = segmented(ui, x, top - 6.0, &TABS, self.tab) {
                    self.tab = t;
                    ui.st.focus = None;
                }
                top += 40.0;
                self.list(ui, ctx, self.tab, rect(x, top, w, bottom - top));
            }
        }
    }

    fn list(&mut self, ui: &mut Ui, ctx: &mut Ctx, which: usize, r: D2D_RECT_F) {
        let w = r.right - r.left;
        match which {
            0 => self.todo_column(ui, ctx, r.left, r.top, w, r.bottom),
            1 => self.open_column(ui, ctx, r.left, r.top, w, r.bottom),
            _ => self.lately_column(ui, ctx, r.left, r.top, w, r.bottom),
        }
    }

    fn todo_column(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, y: f32, w: f32, bottom: f32) {
        // (the room of the scroll bar, as in the other columns)
        let w = w - 10.0;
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
        let list = rect(x, fy + 50.0, w + 10.0, bottom - fy - 50.0);
        if self.todo.is_empty() {
            empty(ui, rect(x, list.top, w, 120.0), "Nothing to do", "The To-do widget shows it too");
        } else {
            ui.begin_scroll("tasks-todo", list);
            let mut ly = list.top;
            // the ones left to do first
            let mut order: Vec<usize> = (0..self.todo.len()).collect();
            order.sort_by_key(|i| self.todo[*i].done);
            let mut remove = None;
            for i in order {
                let r = rect(x, ly, w, 42.0);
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

    fn open_column(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, top: f32, w: f32, bottom: f32) {
        let Some(s) = &mut self.state else {
            ui.text("Looking at your apps…", rect(x, top, w, 20.0), 12.5, 500, th::MUTED);
            return;
        };
        let body = rect(x, top, w, bottom - top);
        ui.begin_scroll("tasks-open", body);
        let w = w - 10.0;
        let mut y = top;
        let mut again = false;
        section(ui, x, y, w, "Memory", None);
        y += 32.0;
        // the RAM, all of it
        let (free, all) = s.ram;
        let used = all.saturating_sub(free);
        ui.card(rect(x, y, w, 62.0), 12.0, false);
        ui.text(&format!("{} of {} used", crate::memory::gb(used), crate::memory::gb(all)), rect(x + 14.0, y + 9.0, w - 110.0, 20.0), 12.5, 600, th::TEXT);
        let k = used as f32 / all.max(1) as f32;
        let bar = rect(x + 14.0, y + 40.0, w - 116.0, 6.0);
        ui.fill(bar, 3.0, (255, 255, 255, 0.12));
        ui.fill(rect(bar.left, bar.top, (bar.right - bar.left) * k, 6.0), 3.0, if k > 0.88 { th::BAD } else { th::ACCENT });
        if ui.button(rect(x + w - 90.0, y + 14.0, 78.0, 34.0), "Free up", Btn::Ghost) {
            crate::memory::free_and_tell();
        }
        y += 78.0;
        // —— no window, but holding RAM ——
        if !s.behind.is_empty() {
            let free: Vec<&crate::background::Row> = s.behind.iter().filter(|b| b.unneeded).collect();
            let names: Vec<&'static str> = free.iter().map(|b| b.app.name).collect();
            let sum: u64 = free.iter().map(|b| b.app.ram).sum();
            let asked = self.close_at.filter(|(_, t)| t.elapsed() < Duration::from_secs(5)).map(|(n, _)| n);
            let sure = asked == Some(None);
            let label = if sure { format!("Close {}?", names.len()) } else { format!("Close {}", crate::memory::size(sum)) };
            if section(ui, x, y, w, "In the background", (!names.is_empty()).then_some(label.as_str())) {
                if sure {
                    crate::background::close_and_tell(names);
                    self.close_at = None;
                    again = true;
                } else {
                    self.close_at = Some((None, Instant::now()));
                }
            }
            y += 28.0;
            ui.text(&format!("Not needed to run {}", crate::background::this_pc()), rect(x, y, w, 18.0), 11.0, 500, th::MUTED);
            y += 26.0;
            for b in &mut s.behind {
                let r = rect(x, y, w, 46.0);
                ui.card(r, 12.0, false);
                if let Some(Some(i)) = self.icons.get(&b.app.path) {
                    ui.image(i, rect(x + 11.0, y + 11.0, 24.0, 24.0), 4.0);
                }
                let tw = w - 46.0 - 116.0;
                ui.text(b.app.name, rect(x + 46.0, y + 4.0, tw, 20.0), 13.0, 600, th::TEXT);
                let mine = asked == Some(Some(b.app.name));
                let line = match (mine, b.auto, b.unneeded) {
                    (true, ..) => "Click × again to close it",
                    (_, true, _) => "closes by itself when idle",
                    (_, _, true) => b.app.loses,
                    _ => "in use",
                };
                let line = if mine { line.to_string() } else { format!("{} · {line}", crate::memory::size(b.app.ram)) };
                ui.text(&line, rect(x + 46.0, y + 23.0, tw, 17.0), 11.0, 500, th::MUTED);
                if ui.button(rect(x + w - 110.0, y + 9.0, 66.0, 28.0), "Always", if b.auto { Btn::On } else { Btn::Ghost }) {
                    b.auto = !b.auto;
                    crate::background::set_auto(ctx.app, b.app.name, b.auto);
                }
                if ui.icon_button(rect(x + w - 38.0, y + 9.0, 28.0, 28.0), "close", if mine { th::BAD } else { th::SOFT }) {
                    if mine {
                        crate::background::close_and_tell(vec![b.app.name]);
                        self.close_at = None;
                        again = true;
                    } else {
                        self.close_at = Some((Some(b.app.name), Instant::now()));
                    }
                }
                y += 52.0;
            }
            y += 12.0;
        }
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
                    line += &format!(" · {}", crate::memory::size(ram));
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
        if again {
            // the list is read again once the window is gone
            self.asked = Some(Instant::now() - Duration::from_millis(1500));
            ui.wake_in(600);
        }
        ui.end_scroll("tasks-open", y - top);
    }

    fn lately_column(&mut self, ui: &mut Ui, ctx: &mut Ctx, x: f32, top: f32, w: f32, bottom: f32) {
        let Some(s) = &mut self.state else {
            ui.text("Looking at your apps…", rect(x, top, w, 20.0), 12.5, 500, th::MUTED);
            return;
        };
        ui.begin_scroll("tasks-lately", rect(x, top, w, bottom - top));
        let w = w - 10.0;
        let mut y = top;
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
        ui.text(if w < 330.0 { "Remember what I use" } else { "Remember the apps, songs and games I use" }, rect(x, y, w - 50.0, 22.0), 12.0, 500, th::SOFT);
        if ui.toggle(rect(x + w - 40.0, y, 40.0, 22.0), s.remembers, "tasks-remember") {
            s.remembers = !s.remembers;
            crate::recent::set_on(ctx.app, s.remembers);
        }
        y += 24.0;
        ui.text("Names and times only, kept on this PC", rect(x, y, w, 18.0), 11.0, 500, th::MUTED);
        y += 28.0;
        if s.lately.is_empty() {
            empty(ui, rect(x, y, w, 110.0), "Nothing yet", if s.remembers { "Apps show up as you use them" } else { "Switch it on to see your apps" });
            y += 110.0;
        }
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
        ui.end_scroll("tasks-lately", y - top);
    }
}

/// The program's file name in small letters, as `memory::by_app` lists it.
fn exe_file(a: &DockApp) -> String {
    let p = a.launch_path.as_deref().unwrap_or(&a.exe_name).to_lowercase();
    let f = p.rsplit('\\').next().unwrap_or(&p);
    if f.ends_with(".exe") { f.to_string() } else { format!("{f}.exe") }
}

#[cfg(test)]
mod tests {
    #[test]
    fn columns_follow_the_width() {
        assert_eq!([300.0, 639.0, 640.0, 979.0, 980.0, 2500.0].map(super::columns), [1, 1, 2, 2, 3, 3]);
    }
}
