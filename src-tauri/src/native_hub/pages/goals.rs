//! Goals: what you want to reach this year, how far each one is, and your to-do list beside it.
//! A window of its own, in three columns (two of goals), two, or one at a time.

use super::common::{empty, section, segmented};
use super::tasks::columns;
use super::todo_list::TodoList;
use super::Ctx;
use tauri::AppHandle;
use crate::goals::{order, Goal};
use crate::native_bar::gfx::{rect, rgba};
use crate::native_hub::own_window::GOALS;
use crate::native_hub::ui::{fade, th, Btn, Ui};
use crate::todo::Item;
use chrono::Datelike;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F11};

/// The window's own buttons, at the top right.
const BUTTONS: f32 = 92.0;
const TABS: [&str; 2] = ["Goals", "To-do"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// What an empty year offers to start with.
const IDEAS: [&str; 6] = ["Learn Python", "Read 12 books", "Exercise every week", "Save some money", "Learn a language", "Finish a project"];

/// (a card closed, and one line of an open one)
const CARD: f32 = 74.0;
const LINE: f32 = 34.0;

pub struct Goals {
    goals: Vec<Goal>,
    at: Option<Instant>,
    /// They could be read: only then is anything saved.
    fine: bool,
    todo: TodoList,
    year: i32,
    /// The year it is, as last seen.
    today: i32,
    entry: String,
    /// The one that is open, and the step being written for it.
    open: Option<String>,
    step: String,
    /// The one just written.
    fresh: Option<String>,
    /// The order they were last drawn in.
    places: Vec<String>,
    /// "Remove" was clicked once: a second click does it.
    remove_at: Option<Instant>,
    tab: usize,
}

/// A line that fills up.
fn track(ui: &Ui, x: f32, y: f32, w: f32, part: f32) {
    ui.fill(rect(x, y, w, 6.0), 3.0, (255, 255, 255, 0.12));
    if part > 0.0 {
        ui.fill(rect(x, y, (w * part).max(6.0), 6.0), 3.0, if part >= 1.0 { th::GOOD } else { th::ACCENT });
    }
}

/// How tall a card is.
fn tall(g: &Goal, open: bool, w: f32) -> f32 {
    if open { CARD + 14.0 + LINE * (g.steps.len() as f32) + 50.0 + 12.0 + LINE * count_rows(g, w) as f32 + month_rows(w) as f32 * LINE + 8.0 + 46.0 } else { CARD }
}

/// "Count to" and "Now" beside each other, or under each other.
fn count_rows(g: &Goal, w: f32) -> usize {
    if g.target > 0 && w < 340.0 { 2 } else { 1 }
}

/// The months, six or four beside each other.
fn month_rows(w: f32) -> usize {
    if w >= 400.0 { 2 } else { 3 }
}

impl Goals {
    pub fn new() -> Self {
        let tab = std::env::var("LUCENT_PROBE_MUSIC").ok().and_then(|p| p.split_once("tab:")?.1.split(',').next()?.parse().ok()).filter(|t| *t < TABS.len() && crate::native_hub::own_window::probed("goals")).unwrap_or(0);
        Self { goals: Vec::new(), at: None, fine: false, todo: TodoList::default(), year: chrono::Local::now().year(), today: chrono::Local::now().year(), fresh: None, places: Vec::new(), entry: String::new(), open: None, step: String::new(), remove_at: None, tab }
    }

    fn save(&mut self, app: Option<&AppHandle>) {
        if let (true, Some(app)) = (self.fine, app) {
            crate::goals::save(app, &self.goals);
            self.at = Some(Instant::now());
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        self.draw(ui, Some(ctx.app), ctx.area);
    }

    /// (`app` is None only in the tests: nothing is read or kept then)
    fn draw(&mut self, ui: &mut Ui, app: Option<&AppHandle>, a: D2D_RECT_F) {
        self.todo.read(ui, app);
        if let Some(app) = app.filter(|_| self.at.is_none_or(|t| t.elapsed() > Duration::from_secs(5))) {
            self.at = Some(Instant::now());
            let l = crate::goals::list(app);
            self.fine = l.is_some();
            self.goals = l.unwrap_or_default();
        }
        ui.wake_in(2000);
        ui.ground(a, (18, 19, 25, 1.0));
        if let Some(b) = ui.gfx.gradient((0.0, a.top), (0.0, a.top + 260.0), &[(0.0, rgba(58, 140, 118, 0.32)), (1.0, rgba(58, 140, 118, 0.0))]) {
            unsafe { ui.dc.FillRectangle(&rect(a.left, a.top, a.right - a.left, 260.0), &b) };
        }

        // —— the top: the title, the year, the window ——
        let full = GOALS.is_full();
        let mut bx = a.right - BUTTONS;
        for (icon, on) in [("max", full), ("pin", GOALS.is_pinned())] {
            bx -= 34.0;
            if ui.icon_button(rect(bx, a.top + 12.0, 28.0, 28.0), icon, if on { th::ACCENT } else { th::TEXT }) {
                if icon == "pin" { GOALS.toggle_pin() } else { GOALS.set_full(!full) }
            }
        }
        for &k in &ui.input.keys {
            if k == VK_F11.0 || (k == VK_ESCAPE.0 && full && ui.st.focus.is_none()) {
                GOALS.set_full(!full);
            }
        }
        let n = columns(a.right - a.left);
        let pad = if n == 1 { 16.0 } else { 28.0 };
        // (on a very wide screen it all stays readable, in the middle)
        let w = (a.right - a.left - 2.0 * pad).min(1500.0);
        let x = (a.left + a.right - w) / 2.0;
        ui.text("Goals", rect(x, a.top + 12.0, 70.0, 32.0), 22.0, 700, th::TEXT);
        let now = chrono::Local::now();
        // (left open over New Year, it goes along)
        if now.year() != self.today {
            if self.year == self.today {
                self.year = now.year();
            }
            self.today = now.year();
        }
        for (icon, by, at) in [("chevron-left", -1, 72.0), ("chevron-right", 1, 146.0)] {
            if ui.icon_button(rect(x + at, a.top + 15.0, 28.0, 28.0), icon, th::SOFT) {
                self.year = (self.year + by).clamp(now.year() - 5, now.year() + 5);
                (self.open, self.remove_at) = (None, None);
                ui.st.focus = None;
            }
        }
        ui.text_center(&self.year.to_string(), rect(x + 100.0, a.top + 15.0, 46.0, 28.0), 14.5, 700, th::TEXT);
        if n > 1 {
            let (all, done) = self.sums();
            let sub = match all {
                0 => String::new(),
                n if n == done => "All of them reached".to_string(),
                n => format!("{done} of {n} reached"),
            };
            ui.text(&sub, rect(x + 186.0, a.top + 15.0, (bx - x - 198.0).max(0.0), 28.0), 12.5, 500, th::MUTED);
        }

        // —— the goals, and the to-dos beside them ——
        let (gap, bottom) = (28.0, a.bottom - 14.0);
        let mut top = a.top + 60.0;
        if n == 1 {
            if let (Some(t), _) = segmented(ui, x, top - 6.0, &TABS, self.tab) {
                self.tab = t;
                ui.st.focus = None;
            }
            top += 40.0;
            if self.tab == 0 {
                self.column(ui, app, rect(x, top, w, bottom - top), 1);
            } else {
                self.todos(ui, app, (x, top, w, bottom));
            }
            return;
        }
        let cw = (w - (n as f32 - 1.0) * gap) / n as f32;
        let gw = w - cw - gap;
        self.column(ui, app, rect(x, top, gw, bottom - top), n - 1);
        self.todos(ui, app, (x + gw + gap, top, cw, bottom));
    }

    fn todos(&mut self, ui: &mut Ui, app: Option<&AppHandle>, at: (f32, f32, f32, f32)) {
        // (no goal can be kept while they can't be read: the to-do stays one)
        if let Some(text) = self.todo.paint(ui, app, at, self.fine) {
            self.goals.push(Goal::new(&text, self.year));
            self.save(app);
        }
    }

    /// This year's: all of them, and those reached.
    fn sums(&self) -> (usize, usize) {
        let mine = self.goals.iter().filter(|g| g.year == self.year);
        (mine.clone().count(), mine.filter(|g| g.done).count())
    }

    fn column(&mut self, ui: &mut Ui, app: Option<&AppHandle>, r: D2D_RECT_F, cols: usize) {
        let (x, w) = (r.left, r.right - r.left - 10.0);
        let mut y = r.top;
        let mut changed = false;
        if !self.fine {
            empty(ui, rect(x, y, w, 120.0), "Your goals can't be read right now", "Nothing is lost: this window keeps trying");
            return;
        }

        // those the year before left open can come along
        let before = self.goals.iter().filter(|g| g.year == self.year - 1 && !g.done).count();
        // (not from a year that still runs)
        let before = if self.year > self.today { 0 } else { before };
        let link = format!("Bring {before} from {}", self.year - 1);
        if section(ui, x, y, w, "Your goals", (before > 0).then_some(link.as_str())) {
            for g in self.goals.iter_mut().filter(|g| g.year == self.year - 1 && !g.done) {
                g.year = self.year;
            }
            changed = true;
        }
        y += 32.0;
        let (_, enter) = ui.field("goals-new", rect(x, y, w - 84.0, 38.0), &mut self.entry, "Add a goal: Read 12 books");
        let add = ui.button(rect(x + w - 76.0, y, 76.0, 38.0), "Add", Btn::Primary);
        if (enter || add) && !self.entry.trim().is_empty() {
            let g = Goal::new(&self.entry, self.year);
            // (first in the list, and in sight, as long as it is open)
            self.fresh = Some(g.id.clone());
            self.open = self.fresh.clone();
            ui.scroll_top("goals");
            self.remove_at = None;
            self.step.clear();
            self.goals.push(g);
            self.entry.clear();
            changed = true;
        }
        y += 50.0;

        let now = chrono::Local::now();
        let mut list = order(&self.goals, self.year);
        if self.fresh != self.open {
            self.fresh = None;
        }
        list.sort_by_key(|i| self.fresh.as_ref() != Some(&self.goals[*i].id));
        // while one is open they all stay where they are: its buttons don't run from the pointer
        let place = |i: &usize| self.places.iter().position(|id| *id == self.goals[*i].id);
        if self.open.is_some() && list.len() == self.places.len() && list.iter().all(|i| place(i).is_some()) {
            list.sort_by_key(place);
        } else {
            self.places = list.iter().map(|i| self.goals[*i].id.clone()).collect();
        }
        ui.begin_scroll("goals", rect(r.left, y, r.right - r.left, r.bottom - y));
        let top = y;
        if list.is_empty() {
            empty(ui, rect(x, y, w, 120.0), &format!("No goals for {} yet", self.year), "Write one, or pick one of these");
            y += 132.0;
            let mut ix = x;
            for idea in IDEAS {
                let bw = ui.width(idea, 13.0, 600) + 32.0;
                if ix > x && ix + bw > x + w {
                    (ix, y) = (x, y + 42.0);
                }
                if ui.button(rect(ix, y, bw, 34.0), idea, Btn::Ghost) {
                    self.goals.push(Goal::new(idea, self.year));
                    changed = true;
                }
                ix += bw + 8.0;
            }
            y += 42.0;
        } else {
            // the whole year on one line: the goals, and the days gone by
            let days = if chrono::NaiveDate::from_ymd_opt(self.year, 12, 31).is_some_and(|d| d.ordinal() == 366) { 366 } else { 365 };
            let gone = match self.year - now.year() {
                0 => now.ordinal0(),
                n if n < 0 => days,
                _ => 0,
            };
            let part = list.iter().map(|i| self.goals[*i].part()).sum::<f32>() / list.len() as f32;
            let half = (w - 28.0 - 24.0) / 2.0;
            ui.card(rect(x, y, w, 62.0), 12.0, false);
            let left = days - gone;
            let time = match self.year - now.year() {
                0 => format!("{left} day{} left", if left == 1 { "" } else { "s" }),
                n if n < 0 => "The year is over".to_string(),
                _ => "Not begun yet".to_string(),
            };
            for (i, (label, k)) in [(format!("{} % there", (part * 100.0).round()), part), (time, gone as f32 / days as f32)].into_iter().enumerate() {
                let lx = x + 14.0 + i as f32 * (half + 24.0);
                ui.text(&label, rect(lx, y + 9.0, half, 20.0), 12.5, 600, th::TEXT);
                if i == 0 {
                    track(ui, lx, y + 40.0, half, k);
                } else {
                    ui.fill(rect(lx, y + 40.0, half, 6.0), 3.0, (255, 255, 255, 0.12));
                    ui.fill(rect(lx, y + 40.0, half * k, 6.0), 3.0, th::MUTED);
                }
            }
            y += 78.0;
            // each goes where there is the most room
            let cw = (w - (cols as f32 - 1.0) * 12.0) / cols as f32;
            let mut ends = vec![y; cols];
            for i in list {
                let open = self.open.as_ref() == Some(&self.goals[i].id);
                let c = (0..cols).min_by(|a, b| ends[*a].total_cmp(&ends[*b])).unwrap_or(0);
                let h = tall(&self.goals[i], open, cw);
                let at = rect(x + c as f32 * (cw + 12.0), ends[c], cw, h);
                ends[c] += h + 6.0;
                if self.card(ui, i, at, open, (now.year(), now.month())) {
                    changed = true;
                    break;
                }
            }
            y = ends.into_iter().fold(y, f32::max);
        }
        ui.end_scroll("goals", y - top);
        if changed {
            self.save(app);
            ui.wake_in(30);
        }
    }

    /// One goal; true when something of it changed.
    fn card(&mut self, ui: &mut Ui, i: usize, r: D2D_RECT_F, open: bool, now: (i32, u32)) -> bool {
        let (x, y, w) = (r.left, r.top, r.right - r.left);
        let g = &mut self.goals[i];
        let mut changed = false;
        ui.card(r, 12.0, !open && ui.hovered(r));
        if ui.checkbox(rect(x + 14.0, y + 6.0, 26.0, 34.0), "", g.done) {
            g.done = !g.done;
            changed = true;
        }
        let (_, _, clicked) = ui.hit(rect(x + 42.0, y, w - 42.0, CARD));
        let part = g.part();
        let late = g.late(now.0, now.1);
        // (its month when it has one, else how far it is)
        let when = match g.month {
            _ if g.done => "Reached".to_string(),
            0 => String::new(),
            m => format!("by {}", MONTHS[(m as usize - 1).min(11)]),
        };
        let ww = if when.is_empty() { 0.0 } else { ui.width(&when, 11.5, 600) + 12.0 };
        ui.text(&g.text, rect(x + 44.0, y + 7.0, w - 58.0 - ww, 20.0), 13.0, 600, if g.done { th::SOFT } else { th::TEXT });
        ui.text_right(&when, x + w - 14.0, y + 7.0, 20.0, 11.5, 600, if g.done { th::GOOD } else if late { th::BAD } else { th::MUTED });
        let steps = (g.steps.iter().filter(|s| s.done).count(), g.steps.len());
        let next = g.steps.iter().find(|s| !s.done);
        let line = match next {
            _ if g.target > 0 && steps.1 > 0 => format!("{} of {} · {} of {} steps", g.count, g.target, steps.0, steps.1),
            _ if g.target > 0 => format!("{} of {}", g.count, g.target),
            Some(s) if !g.done => format!("{} of {} steps · next: {}", steps.0, steps.1, s.text),
            _ if steps.1 > 0 => format!("{} of {} steps", steps.0, steps.1),
            _ if g.done || open => String::new(),
            _ if g.month > 0 => "Click to add its steps".to_string(),
            _ => "Click to add its steps, or a month".to_string(),
        };
        ui.text(&line, rect(x + 44.0, y + 27.0, w - 58.0, 17.0), 11.0, 500, th::MUTED);
        track(ui, x + 14.0, y + 54.0, w - 28.0, part);
        if clicked {
            self.open = (!open).then(|| g.id.clone());
            self.step.clear();
            self.remove_at = None;
            ui.st.focus = None;
            return changed;
        }
        if !open {
            return changed;
        }

        // —— open: its steps, something to count, its month ——
        // (ticked by hand, it stays as you ticked it; only what is in it decides anew)
        let ticked = std::mem::take(&mut changed);
        let (ix, iw) = (x + 14.0, w - 28.0);
        let mut ly = y + CARD;
        ui.fill(rect(ix, ly, iw, 1.0), 0.0, fade(th::EDGE, 0.5));
        ly += 7.0;
        let mut gone = None;
        for (k, s) in g.steps.iter_mut().enumerate() {
            let row = rect(ix, ly, iw, LINE);
            if ui.checkbox(rect(ix, ly, iw - 36.0, LINE), &s.text, s.done) {
                s.done = !s.done;
                changed = true;
            }
            if ui.hovered(row) && ui.icon_button(rect(ix + iw - 28.0, ly + 3.0, 28.0, 28.0), "trash", th::SOFT) {
                gone = Some(k);
            }
            ly += LINE;
        }
        if let Some(k) = gone {
            g.steps.remove(k);
            changed = true;
        }
        ly += 7.0;
        let (_, enter) = ui.field("goals-step", rect(ix, ly, iw - 84.0, 38.0), &mut self.step, "Add a step");
        let add = ui.button(rect(ix + iw - 76.0, ly, 76.0, 38.0), "Add", Btn::Ghost);
        if (enter || add) && !self.step.trim().is_empty() {
            g.steps.push(Item { id: format!("s{}", chrono::Local::now().timestamp_micros()), text: self.step.trim().to_string(), done: false });
            self.step.clear();
            changed = true;
        }
        ly += 50.0;

        // what there is to count: how many there are, and how many it should be
        let rows = count_rows(g, w);
        let mut counts = |ui: &mut Ui, cx: f32, ly: f32, label: &str, n: &mut u32, most: u32| {
            let lw = ui.width(label, 12.0, 500) + 8.0;
            ui.text(label, rect(cx, ly, lw, LINE), 12.0, 500, th::SOFT);
            for (k, (sign, at)) in [("−", lw), ("+", lw + 28.0 + 40.0)].into_iter().enumerate() {
                if ui.button(rect(cx + at, ly + 3.0, 28.0, 28.0), sign, Btn::Ghost) {
                    *n = if k == 0 { n.saturating_sub(1) } else { (*n + 1).min(most.max(*n)) };
                    changed = true;
                }
            }
            let text = if *n == 0 && most > 1000 { "off".to_string() } else { n.to_string() };
            ui.text_center(&text, rect(cx + lw + 28.0, ly, 40.0, LINE), 12.5, 600, th::TEXT);
            cx + lw + 28.0 + 40.0 + 28.0 + 20.0
        };
        let to = counts(ui, ix, ly, "Count to", &mut g.target, 9999);
        if g.target > 0 {
            let most = g.target;
            let (cx, cy) = if rows == 2 { (ix, ly + LINE) } else { (to, ly) };
            counts(ui, cx, cy, "Now", &mut g.count, most.min(1000));
        }
        if changed {
            g.settle();
        }
        changed |= ticked;
        ly += rows as f32 * LINE + 12.0;

        // by when
        let per = 12 / month_rows(w);
        let mw = (iw - (per as f32 - 1.0) * 6.0) / per as f32;
        for m in 1..=12u32 {
            let (row, col) = ((m as usize - 1) / per, (m as usize - 1) % per);
            let b = rect(ix + col as f32 * (mw + 6.0), ly + row as f32 * LINE, mw, 28.0);
            if ui.button(b, &MONTHS[m as usize - 1][..3], if g.month == m { Btn::On } else { Btn::Ghost }) {
                g.month = if g.month == m { 0 } else { m };
                changed = true;
            }
        }
        ly += month_rows(w) as f32 * LINE + 8.0;
        let sure = self.remove_at.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        let label = if sure { "Remove it?" } else { "Remove" };
        if ui.button(rect(ix + iw - 96.0, ly, 96.0, 34.0), label, if sure { Btn::Danger } else { Btn::Ghost }) {
            if sure {
                self.goals.remove(i);
                (self.open, self.remove_at) = (None, None);
                return true;
            }
            self.remove_at = Some(Instant::now());
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_bar::gfx::Gfx;
    use crate::native_hub::ui::{Images, Input, UiState};

    /// The page, off the screen: clicked and typed into like the real one.
    struct Desk {
        gfx: Gfx,
        st: UiState,
        images: Images,
        size: (u32, u32),
        mouse: (f32, f32),
    }

    impl Desk {
        fn new(w: u32, h: u32) -> Self {
            let gfx = Gfx::new().unwrap();
            Self { gfx, st: UiState::default(), images: Images::new(|| {}), size: (w, h), mouse: (-1.0, -1.0) }
        }

        fn frame(&mut self, g: &mut Goals, input: Input, name: Option<&str>) {
            let (w, h) = self.size;
            let (st, images) = (&mut self.st, &mut self.images);
            let input = Input { mouse: self.mouse, ..input };
            let k = if name.is_some() { 2 } else { 1 };
            let pic = self.gfx.picture(w * k, h * k, |gfx, dc| unsafe {
                dc.Clear(Some(&rgba(46, 62, 84, 1.0)));
                dc.SetTransform(&windows_numerics::Matrix3x2::scale(k as f32, k as f32));
                let mut ui = Ui::new(gfx, dc, &input, st, images);
                g.draw(&mut ui, None, rect(0.0, 0.0, w as f32, h as f32));
            });
            if let (Some(n), Ok(dir)) = (name, std::env::var("GOALS_SHOTS")) {
                let px: Vec<u8> = self.gfx.read_back(&pic.unwrap()).unwrap().chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
                let f = std::fs::File::create(format!("{dir}/{n}.png")).unwrap();
                let mut e = png::Encoder::new(f, w * k, h * k);
                e.set_color(png::ColorType::Rgb);
                e.write_header().unwrap().write_image_data(&px).unwrap();
            }
        }

        fn click(&mut self, g: &mut Goals, x: f32, y: f32) {
            self.mouse = (x, y);
            self.frame(g, Input { click: Some((x, y)), down_at: Some((x, y)), ..Default::default() }, None);
        }

        fn types(&mut self, g: &mut Goals, text: &str) {
            self.frame(g, Input { chars: text.chars().collect(), ..Default::default() }, None);
            self.frame(g, Input { keys: vec![0x0D], ..Default::default() }, None);
        }
    }

    fn page() -> Goals {
        let mut g = Goals::new();
        g.fine = true;
        g
    }

    #[test]
    fn a_goal_from_start_to_end() {
        let (mut d, mut g) = (Desk::new(500, 800), page());
        // written, and it opens with its number to count
        d.click(&mut g, 100.0, 150.0);
        d.types(&mut g, "Read 2 books");
        assert_eq!((g.goals.len(), g.goals[0].target, g.goals[0].year), (1, 2, g.year));
        assert!(g.open.is_some());
        let top = 182.0 + 78.0;
        // a step
        d.click(&mut g, 100.0, top + CARD + 7.0 + 7.0 + 19.0);
        d.types(&mut g, "Choose the first one");
        assert_eq!(g.goals[0].steps.len(), 1);
        // ticked at the top: reached, and back
        d.click(&mut g, 16.0 + 22.0, top + 22.0);
        assert!(g.goals[0].done);
        d.click(&mut g, 16.0 + 22.0, top + 22.0);
        assert!(!g.goals[0].done);
        // removed only at the second click
        let h = tall(&g.goals[0], true, 458.0);
        let (x, y) = (16.0 + 458.0 - 14.0 - 40.0, top + h - 29.0);
        d.click(&mut g, x, y);
        assert_eq!(g.goals.len(), 1);
        d.click(&mut g, x, y);
        assert!(g.goals.is_empty());
        // and an idea starts a new one
        d.click(&mut g, 60.0, 182.0 + 132.0 + 15.0);
        assert_eq!(g.goals.len(), 1);
    }

    #[test]
    fn an_open_one_stays_in_its_place() {
        let (mut d, mut g) = (Desk::new(500, 800), page());
        g.goals = ["a", "b", "c"].map(|t| Goal { id: t.into(), ..Goal::new(t, g.year) }).into();
        g.open = Some("a".into());
        d.frame(&mut g, Input::default(), None);
        g.goals[0].done = true;
        d.frame(&mut g, Input::default(), None);
        assert_eq!(g.places, ["a", "b", "c"]);
        g.open = None;
        d.frame(&mut g, Input::default(), None);
        assert_eq!(g.places, ["b", "c", "a"]);
    }

    /// (GOALS_SHOTS=dir) The page as pictures.
    #[test]
    #[ignore]
    fn shots() {
        let step = |t: &str, done| Item { id: t.into(), text: t.into(), done };
        let full = || {
            let mut g = page();
            let y = g.year;
            g.goals = vec![
                Goal { month: 6, steps: vec![step("Finish the first 20 lessons", true), step("Write a small game", false), step("Show it to a friend", false)], ..Goal::new("Learn Python", y) },
                Goal { count: 3, month: 12, ..Goal::new("Read 12 books", y) },
                Goal { month: 9, ..Goal::new("Save enough for a trip with the whole family, by plane, to a far place", y) },
                Goal { done: true, month: 1, ..Goal::new("Tidy the desk", y) },
                Goal::new("Exercise every week", y),
                Goal { year: y - 1, ..Goal::new("Learn to swim", y) },
            ];
            for (i, x) in g.goals.iter_mut().enumerate() {
                x.id = i.to_string();
            }
            g.open = Some("0".into());
            g.todo.items = vec![step("Buy a notebook", false), step("Call the library about the opening hours", false), step("Back up the photos", true)];
            g
        };
        for (w, h) in [(1120, 700), (760, 700), (400, 760), (360, 600)] {
            let mut d = Desk::new(w, h);
            d.mouse = (w as f32 - 90.0, 170.0);
            d.frame(&mut full(), Input::default(), Some(&format!("full{w}")));
            let mut d = Desk::new(w, h);
            d.frame(&mut page(), Input::default(), Some(&format!("empty{w}")));
        }
        for (w, h) in [(980, 700), (640, 760), (360, 800)] {
            let mut g = full();
            g.open = Some("1".into());
            Desk::new(w, h).frame(&mut g, Input::default(), Some(&format!("count{w}")));
        }
        let mut g = full();
        g.tab = 1;
        let mut d = Desk::new(400, 760);
        d.mouse = (200.0, 205.0);
        d.frame(&mut g, Input::default(), Some("todo400"));
    }
}
