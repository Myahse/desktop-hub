//! Code: learning Python from zero, with Momo. A lesson on one side; on the other an editor, a
//! Run button and what the program says. Everything runs and stays on this PC. It has its own
//! window, in two columns, or one at a time when it is narrow.

use super::common::{open_url, section, segmented};
use super::{Ctx, Slot};
use crate::code::editor::{colours, Editor, Go, Kind};
use crate::code::lessons::{self, Step, CHAPTERS};
use crate::code::run::{self, End, Live, Stop, Verdict};
use crate::code::explain;
use crate::db::{get_setting, set_setting, DbState};
use crate::native_bar::gfx::{rect, rgba, MONO};
use crate::native_hub::own_window::{probed, CODE};
use crate::native_hub::ui::{fade, id, inside, off_picture, on_picture, th, Btn, Ui, C};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};

/// The window's own buttons, at the top right.
const BUTTONS: f32 = 92.0;
const KEY: &str = "code_progress";
/// Letters of code, and their lines.
const SIZE: f32 = 14.0;
const LINE: f32 = 21.0;
/// Room for the line numbers.
const GUTTER: f32 = 46.0;
/// The well code stands in: dark in every theme, so its colours can be read.
const WELL: C = (13, 15, 22, 0.9);
const AMBER: C = (255, 200, 90, 1.0);
const FREE: &str = "# Write whatever you like. It stays here.\n\nname = input(\"Who are you? \")\nprint(f\"Hi {name}, nice to meet you!\")\n";

/// What is kept: the steps done, where you are, and what you wrote.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Kept {
    done: HashSet<String>,
    at: String,
    code: HashMap<String, String>,
    free: Option<String>,
    playing: bool,
}

enum Python {
    Looking,
    Here(PathBuf),
    Missing,
}

/// What stands over the result.
struct Note {
    good: bool,
    text: String,
}

pub struct Code {
    app: Option<AppHandle>,
    kept: Kept,
    all: Vec<(usize, &'static Step)>,
    at: usize,
    editor: Editor,
    dirty: Option<Instant>,
    python: Python,
    found: Slot<Option<PathBuf>>,
    live: Option<Live>,
    out: String,
    asks: bool,
    typed: String,
    checking: Option<(Slot<Verdict>, Arc<AtomicBool>)>,
    note: Option<Note>,
    /// The line it went wrong on (from 0).
    bad: Option<usize>,
    hints: usize,
    /// What the last look at the step said.
    verdict: Option<Verdict>,
    /// What Momo said, and how often he was asked about this.
    momo: Option<String>,
    asked: usize,
    /// Tries that went wrong on this step.
    fails: usize,
    /// Where the last run went, line by line, and which of them is looked at.
    stops: Vec<Stop>,
    /// There were more than those.
    cut: bool,
    walk: Option<usize>,
    /// The list of all steps, instead of the lesson.
    list: bool,
    /// In a narrow window: the lesson (0) or the code (1).
    tab: usize,
    wide: bool,
    /// Selecting with the mouse: where the press was.
    held: Option<(f32, f32)>,
    /// The caret moved: scroll to it.
    follow: bool,
    /// A line went wrong: scroll to that one, once.
    show_bad: bool,
    side: f32,
    over_at: Option<Instant>,
    perch: Option<[i32; 4]>,
}

impl Drop for Code {
    fn drop(&mut self) {
        self.halt();
        self.save();
        if self.perch.is_some() {
            crate::momo_link::search_field(None);
        }
    }
}

impl Code {
    pub fn new() -> Self {
        Self {
            app: None,
            kept: Kept::default(),
            all: lessons::all().collect(),
            at: 0,
            editor: Editor::new(""),
            dirty: None,
            python: Python::Looking,
            found: Slot::new(),
            live: None,
            out: String::new(),
            asks: false,
            typed: String::new(),
            checking: None,
            note: None,
            bad: None,
            hints: 0,
            verdict: None,
            momo: None,
            asked: 0,
            fails: 0,
            stops: vec![],
            cut: false,
            walk: None,
            list: false,
            tab: 0,
            wide: true,
            held: None,
            follow: false,
            show_bad: false,
            side: 0.0,
            over_at: None,
            perch: None,
        }
    }

    fn step(&self) -> &'static Step {
        self.all[self.at].1
    }

    // —— What is kept ——

    fn load(&mut self, app: &AppHandle) {
        self.app = Some(app.clone());
        let s = get_setting(&app.state::<DbState>().lock(), KEY).unwrap_or_default();
        self.kept = serde_json::from_str(&s).unwrap_or_default();
        self.at = self.all.iter().position(|(_, s)| s.id == self.kept.at).unwrap_or(0);
        self.look();
        self.open();
    }

    fn save(&mut self) {
        self.dirty = None;
        // (a test looks at it, and leaves your own work alone)
        let Some(app) = self.app.as_ref().filter(|_| !probed("code")) else { return };
        if self.kept.playing {
            self.kept.free = Some(self.editor.text.clone());
        } else {
            let step = self.all[self.at].1;
            if self.editor.text == self.begin(self.at) && !self.kept.done.contains(step.id) {
                self.kept.code.remove(step.id);
            } else {
                self.kept.code.insert(step.id.into(), self.editor.text.clone());
            }
            self.kept.at = step.id.into();
        }
        if let Ok(s) = serde_json::to_string(&self.kept) {
            let _ = set_setting(&app.state::<DbState>().lock(), KEY, &s);
        }
    }

    /// What stands in the editor at first: a project goes on with your own program.
    fn begin(&self, at: usize) -> String {
        let step = self.all[at].1;
        if step.carry && at > 0 {
            let before = self.all[at - 1].1.id;
            if let Some(mine) = self.kept.code.get(before).filter(|_| self.kept.done.contains(before)) {
                return mine.clone();
            }
        }
        step.start.into()
    }

    /// The steps that are lessons, or those of the projects.
    fn first(&self, project: bool) -> usize {
        let mine = |c: usize| CHAPTERS[c].project == project;
        let left = self.all.iter().position(|(c, s)| mine(*c) && !self.kept.done.contains(s.id));
        left.or_else(|| self.all.iter().position(|(c, _)| mine(*c))).unwrap_or(0)
    }

    /// The editor and the rest, for the step (or the free page) you are on.
    fn open(&mut self) {
        self.halt();
        let text = if self.kept.playing { self.kept.free.clone().unwrap_or_else(|| FREE.into()) } else { self.kept.code.get(self.step().id).cloned().unwrap_or_else(|| self.begin(self.at)) };
        self.editor = Editor::new(&text);
        self.follow = true;
        self.side = 0.0;
        self.out.clear();
        self.note = None;
        self.bad = None;
        self.hints = 0;
        self.fails = 0;
        self.stops.clear();
        self.walk = None;
        self.forget();
        self.over_at = None;
    }

    fn go_to(&mut self, ui: &mut Ui, at: usize) {
        self.save();
        self.kept.playing = false;
        self.at = at.min(self.all.len() - 1);
        self.list = false;
        self.tab = 0;
        self.open();
        self.save();
        ui.scroll_top("code-lesson");
        ui.scroll_top("code-out");
        ui.st.focus = self.wide.then_some(id("code-editor"));
    }

    // —— Running ——

    fn look(&mut self) {
        self.python = Python::Looking;
        self.found.load(run::find);
    }

    fn halt(&mut self) {
        self.live = None;
        self.asks = false;
        if let Some((_, stop)) = self.checking.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }

    fn run(&mut self, ui: &mut Ui) {
        let Python::Here(py) = &self.python else { return };
        let py = py.clone();
        self.save();
        self.halt();
        self.out.clear();
        self.note = None;
        self.bad = None;
        self.forget();
        self.stops.clear();
        self.walk = None;
        self.over_at = None;
        self.typed.clear();
        let tries = if self.kept.playing { "" } else { self.step().tries };
        self.live = Live::start(&py, &self.editor.text, tries, false, || CODE.wake());
        if self.live.is_none() {
            self.note = Some(Note { good: false, text: explain::end(&End::Gone, "").unwrap_or_default() });
        }
        ui.scroll_top("code-out");
    }

    /// What came from the running program, and from looking whether it is right.
    fn follow_run(&mut self, ui: &mut Ui) {
        if let Some(p) = self.found.take() {
            self.python = p.map_or(Python::Missing, Python::Here);
        }
        if let Some(live) = &self.live {
            let s = live.seen();
            if s.out != self.out {
                // the newest line stays in sight
                if let Some(x) = ui.st.scroll.get_mut(&id("code-out")) {
                    x.0 = f32::MAX;
                }
                self.out = s.out;
            }
            if s.asks && !self.asks {
                ui.st.focus = Some(id("code-typed"));
            } else if s.end.is_some() && ui.st.focus.is_none_or(|f| f == id("code-typed")) {
                ui.st.focus = (self.wide || self.tab == 1).then_some(id("code-editor"));
            }
            self.asks = s.asks;
            if let Some(end) = s.end {
                self.stops = live.stops();
                self.cut = self.stops.len() >= 300;
                // (the lines of mine that try your function aren't in your editor, nor are their
                // boxes yours: the end is where they begin)
                let lines = self.own_lines();
                let then = self.stops.iter().find(|s| s.line > lines).map(|s| s.boxes.clone());
                if let (Some(boxes), Some(last)) = (then, self.stops.last_mut().filter(|s| s.line == 0)) {
                    last.boxes = boxes;
                }
                self.stops.retain(|s| s.line <= lines);
                self.live = None;
                self.ended(ui, end);
            }
        }
        let Some((slot, _)) = &self.checking else { return };
        if let Some(v) = slot.take() {
            self.checking = None;
            self.judged(ui, v);
        }
    }

    /// How many lines you wrote (empty ones at the end don't count: mine come after them).
    fn own_lines(&self) -> usize {
        self.editor.text.trim_end().lines().count()
    }

    /// It went wrong again: after the third time Momo has a look by himself.
    fn failed(&mut self, ui: &mut Ui) {
        self.fails += 1;
        if self.fails >= 3 && !self.kept.playing {
            self.asked = self.fails - 3;
            self.ask();
            self.show_end(ui);
        }
    }

    fn ended(&mut self, ui: &mut Ui, end: End) {
        if let End::Error(o) = &end {
            // (a line of mine that tries your function isn't yours to look at)
            self.bad = o.line.map(|l| l.saturating_sub(1)).filter(|l| *l < self.own_lines());
            self.show_bad = self.bad.is_some();
        }
        // (a long game you stopped: its functions can be tried all the same)
        let enough = end == End::Stopped && !self.kept.playing && !self.step().tries.is_empty() && !self.step().typed.is_empty();
        if let Some(text) = explain::end(&end, &self.editor.text).filter(|_| !enough) {
            self.note = Some(Note { good: false, text });
            if !matches!(end, End::Stopped | End::Gone) {
                self.failed(ui);
            }
            return;
        }
        let Python::Here(py) = &self.python else { return };
        if self.kept.playing {
            return;
        }
        let (py, step, code) = (py.clone(), self.step(), self.editor.text.clone());
        let (slot, stop) = (Slot::new(), Arc::new(AtomicBool::new(false)));
        let s = stop.clone();
        slot.load(move || run::check(&py, step, &code, &s));
        self.checking = Some((slot, stop));
    }

    fn judged(&mut self, ui: &mut Ui, v: Verdict) {
        if let Verdict::Broke { end: End::Error(o), .. } = &v {
            self.bad = o.line.map(|l| l.saturating_sub(1)).filter(|l| *l < self.editor.lines());
            self.show_bad = self.bad.is_some();
        }
        if let Some(text) = explain::verdict(&v, &self.editor.text) {
            self.note = Some(Note { good: false, text });
            let tried = v != Verdict::Unknown;
            self.verdict = Some(v);
            if tried {
                self.failed(ui);
            }
            return;
        }
        let (chapter, step) = self.all[self.at];
        self.verdict = None;
        self.fails = 0;
        let new = self.kept.done.insert(step.id.into());
        let whole = CHAPTERS[chapter].steps.iter().all(|s| self.kept.done.contains(s.id));
        let everything = self.kept.done.len() >= self.all.len();
        let text = if everything && new {
            "That was the last one. You can write programs now! Free play is yours.".to_string()
        } else if whole && new && CHAPTERS[chapter].project {
            format!("Right! \"{}\" is finished, and it's yours. You find it in Free play, to change it as you like.", CHAPTERS[chapter].title)
        } else if whole && new {
            format!("Right! And with that, \"{}\" is done.", CHAPTERS[chapter].title)
        } else {
            ["Right!", "Exactly.", "That's it!", "Well done."][self.at % 4].into()
        };
        self.note = Some(Note { good: true, text });
        if new {
            // Momo is glad with you
            crate::momo_link::send_json(if whole { serde_json::json!({ "event": "scene", "text": "party" }) } else { serde_json::json!({ "event": "happy" }) });
        }
        self.save();
    }

    // —— Momo ——

    /// The program changed: what he said was about another one.
    fn forget(&mut self) {
        self.verdict = None;
        self.momo = None;
        self.asked = 0;
    }

    /// He looks at the program: what he says comes from reading it, never from guessing.
    fn ask(&mut self) {
        let step = (!self.kept.playing).then(|| self.step());
        let note = self.note.as_ref().map(|n| (n.good, n.text.as_str()));
        self.momo = Some(explain::momo(&self.editor.text, step, note, self.verdict.as_ref(), self.asked));
        self.asked += 1;
        crate::momo_link::send("code");
    }

    /// While this window is the one you use, he may come and sit on top of it.
    fn seat(&mut self) {
        let r = unsafe {
            let h = GetForegroundWindow();
            let mut r = RECT::default();
            // (only when there is room for him over it)
            (CODE.in_front() && !CODE.is_full() && GetWindowRect(h, &mut r).is_ok() && r.top > 170).then_some([r.left, r.top, r.right, r.bottom])
        };
        if r != self.perch && !probed("code") {
            self.perch = r;
            crate::momo_link::search_field(r);
        }
    }

    // —— The window ——

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if self.app.is_none() {
            self.load(ctx.app);
            self.probe();
            ui.st.focus = Some(id("code-editor"));
        }
        let had = self.note.is_some();
        self.follow_run(ui);
        if self.note.is_some() && !had {
            ui.scroll_top("code-out");
        }
        self.seat();
        if self.dirty.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
            self.save();
        }
        ui.wake_in(2000);
        let a = ctx.area;
        ui.ground(a, (18, 19, 25, 1.0));
        if let Some(b) = ui.gfx.gradient((0.0, a.top), (0.0, a.top + 260.0), &[(0.0, rgba(70, 104, 170, 0.32)), (1.0, rgba(70, 104, 170, 0.0))]) {
            unsafe { ui.dc.FillRectangle(&rect(a.left, a.top, a.right - a.left, 260.0), &b) };
        }

        // —— the top: the title, the window ——
        let full = CODE.is_full();
        let mut bx = a.right - BUTTONS;
        for (icon, on) in [("max", full), ("pin", CODE.is_pinned())] {
            bx -= 34.0;
            if ui.icon_button(rect(bx, a.top + 12.0, 28.0, 28.0), icon, if on { th::ACCENT } else { th::TEXT }) {
                if icon == "pin" { CODE.toggle_pin() } else { CODE.set_full(!full) }
            }
        }
        for &k in &ui.input.keys {
            if k == VK_F11.0 || (k == VK_ESCAPE.0 && full && ui.st.focus.is_none()) {
                CODE.set_full(!full);
            }
            if k == VK_F5.0 && self.live.is_none() {
                self.tab = 1;
                self.run(ui);
            }
        }
        let wide = a.right - a.left >= 860.0;
        let pad = if wide { 28.0 } else { 16.0 };
        let w = (a.right - a.left - 2.0 * pad).min(1700.0);
        let x = (a.left + a.right - w) / 2.0;
        ui.text("Code", rect(x, a.top + 12.0, 120.0, 32.0), 22.0, 700, th::TEXT);
        if wide {
            let n = self.all.iter().filter(|(_, s)| self.kept.done.contains(s.id)).count();
            let sub = format!("Python, with Momo  ·  {n} of {} steps done", self.all.len());
            ui.text(&sub, rect(x + 70.0, a.top + 15.0, (bx - x - 80.0).max(0.0), 28.0), 12.5, 500, th::MUTED);
        }
        let mut top = a.top + 54.0;
        let bottom = a.bottom - 14.0;
        self.wide = wide;
        let playing = self.kept.playing;
        let project = CHAPTERS[self.all[self.at].0].project;
        let tabs: &[&str] = match (wide, playing) {
            (true, _) => &["Lessons", "Projects", "Free play"],
            (_, false) => &["Lesson", "Code", "Free play"],
            _ => &["Ideas", "Code", "Lessons"],
        };
        let on = if wide { if playing { 2 } else { project as usize } } else { self.tab.min(1) };
        if let (Some(t), _) = segmented(ui, x, top, tabs, on) {
            let other = if wide { (t == 2) != playing } else { t == 2 };
            if wide && t < 2 && (t == 1) != project {
                self.go_to(ui, self.first(t == 1));
            } else if other {
                self.save();
                self.kept.playing = !playing;
                self.open();
                self.save();
            }
            self.tab = if wide { self.tab } else { t % 2 };
            ui.st.focus = (wide || self.tab == 1).then_some(id("code-editor"));
        }
        top += 48.0;
        if wide {
            let lw = (w * 0.36).clamp(300.0, 460.0);
            let left = rect(x, top, lw, bottom - top);
            if self.kept.playing { self.ideas(ui, left) } else if self.list { self.steps(ui, left) } else { self.lesson(ui, left) }
            self.work(ui, ctx, rect(x + lw + 20.0, top, w - lw - 20.0, bottom - top));
        } else if self.tab == 0 {
            let r = rect(x, top, w, bottom - top);
            if self.kept.playing { self.ideas(ui, r) } else if self.list { self.steps(ui, r) } else { self.lesson(ui, r) }
        } else {
            self.work(ui, ctx, rect(x, top, w, bottom - top));
        }
    }

    /// LUCENT_PROBE_MUSIC (testing): "step:for", "code:…" (with ; for a new line), "list", "run".
    fn probe(&mut self) {
        if !probed("code") {
            return;
        }
        let p = std::env::var("LUCENT_PROBE_MUSIC").unwrap_or_default();
        self.kept = Kept::default();
        self.kept.done.extend(self.all.iter().take(7).map(|(_, s)| s.id.to_string()));
        for part in p.split(',') {
            match part.split_once(':') {
                Some(("step", s)) => self.at = self.all.iter().position(|(_, x)| x.id == s).unwrap_or(0),
                Some(("tab", n)) => self.tab = n.parse().unwrap_or(0),
                Some(("hints", n)) => self.hints = n.parse().unwrap_or(0),
                None if part == "free" => self.kept.playing = true,
                None if part == "list" => self.list = true,
                Some(("fails", n)) => self.fails = n.parse().unwrap_or(0),
                None if part == "answer" => {}
                _ => {}
            }
        }
        let (hints, fails) = (self.hints, self.fails);
        self.open();
        (self.hints, self.fails) = (hints, fails);
        if p.contains("answer") {
            self.editor = Editor::new(self.step().answer);
        }
    }

    // —— The lesson ——

    fn lesson(&mut self, ui: &mut Ui, r: D2D_RECT_F) {
        ui.card(r, 16.0, false);
        let (chapter, step) = self.all[self.at];
        let (x, w) = (r.left + 20.0, r.right - r.left - 40.0);
        let nth = CHAPTERS[chapter].steps.iter().position(|s| s.id == step.id).unwrap_or(0) + 1;
        let head = format!("{}  ·  {nth} of {}", CHAPTERS[chapter].title, CHAPTERS[chapter].steps.len());
        ui.text(&head, rect(x, r.top + 14.0, w - 100.0, 28.0), 12.0, 600, th::MUTED);
        let mut bx = r.right - 14.0;
        for (icon, to) in [("chevron-right", self.at + 1), ("chevron-left", self.at.wrapping_sub(1)), ("tasks", usize::MAX - 1)] {
            bx -= 30.0;
            let fine = icon == "tasks" || to < self.all.len();
            let c = if fine { th::SOFT } else { (235, 235, 245, 0.2) };
            if ui.icon_button(rect(bx, r.top + 14.0, 28.0, 28.0), icon, c) && fine {
                if icon == "tasks" {
                    self.list = true;
                    // (it opens where you are)
                    let y = self.at as f32 * 34.0 + chapter as f32 * 40.0 - 80.0;
                    ui.st.scroll.insert(id("code-steps"), (y.max(0.0), 1.0e5));
                    return;
                }
                return self.go_to(ui, to);
            }
        }
        let foot = 58.0;
        let body = rect(r.left + 1.0, r.top + 50.0, r.right - r.left - 8.0, r.bottom - r.top - 50.0 - foot);
        ui.begin_scroll("code-lesson", body);
        let mut y = body.top;
        y += ui.para(step.title, x, y, w, 20.0, 700, th::TEXT) + 10.0;
        y += ui.para(step.text, x, y, w, 13.5, 450, th::SOFT) + 14.0;
        y += self.sample(ui, x, y, w, step.shows) + 18.0;
        ui.text("Your turn", rect(x, y, w, 20.0), 12.0, 700, th::ACCENT);
        y += 22.0;
        y += ui.para(step.task, x, y, w, 14.5, 600, th::TEXT) + 16.0;
        for (i, h) in step.hints.iter().enumerate().take(self.hints) {
            ui.text(&format!("Hint {}", i + 1), rect(x, y, w, 18.0), 12.0, 700, th::MUTED);
            y += 20.0;
            y += ui.para(h, x, y, w, 13.5, 450, th::SOFT) + 12.0;
        }
        if self.hints > step.hints.len() {
            ui.text("One way to do it", rect(x, y, w, 18.0), 12.0, 700, th::MUTED);
            y += 22.0;
            y += self.sample(ui, x, y, w, step.answer.trim_end()) + 8.0;
            y += ui.para("There are others. Close it and write it yourself: that is how it stays in your head.", x, y, w, 13.0, 450, th::MUTED) + 14.0;
        }
        y += self.momo_says(ui, x, y, w);
        ui.end_scroll("code-lesson", y - body.top + 6.0);
        let by = r.bottom - foot + 10.0;
        // (the answer: only once you have really tried, or when it is done)
        let all = step.hints.len() + (self.fails >= 3 || self.hints > step.hints.len() || self.kept.done.contains(step.id)) as usize;
        let left = all.saturating_sub(self.hints);
        let label = match self.hints {
            0 => "Hint",
            1 => "One more hint",
            _ if left > 0 => "Show me one way",
            _ => "Hide the hints",
        };
        let half = (w - 8.0) / 2.0;
        if ui.button(rect(x, by, half, 34.0), label, Btn::Ghost) {
            self.hints = if left == 0 { 0 } else { self.hints + 1 };
            self.show_end(ui);
        }
        self.momo_button(ui, rect(x + half + 8.0, by, half, 34.0));
    }

    /// What was just added at the end of the lesson comes into sight.
    fn show_end(&self, ui: &mut Ui) {
        if let Some(s) = ui.st.scroll.get_mut(&id(if self.kept.playing { "code-ideas" } else { "code-lesson" })) {
            s.0 = f32::MAX;
            s.1 += 400.0;
        }
        ui.wake_in(30);
    }

    fn momo_button(&mut self, ui: &mut Ui, r: D2D_RECT_F) {
        if ui.button(r, if self.momo.is_some() { "Ask again" } else { "Ask Momo" }, Btn::Ghost) {
            self.ask();
            self.show_end(ui);
        }
    }

    fn momo_says(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let Some(t) = &self.momo else { return 0.0 };
        ui.text("Momo", rect(x, y, w, 18.0), 12.0, 700, th::ACCENT);
        ui.para(t, x, y + 20.0, w, 13.5, 450, th::SOFT) + 32.0
    }

    /// A few lines of code to look at. Gives back their height.
    fn sample(&self, ui: &mut Ui, x: f32, y: f32, w: f32, code: &str) -> f32 {
        let h = code.lines().count() as f32 * 19.0 + 20.0;
        ui.sheet(rect(x, y, w, h), 10.0, WELL);
        let was = on_picture();
        // (a little smaller when a line wouldn't fit)
        let long = code.lines().map(|l| ui.width(l, 13.0, MONO)).fold(1.0, f32::max);
        let size = (13.0 * (w - 26.0) / long).clamp(9.0, 13.0);
        for (i, l) in code.lines().enumerate() {
            line_of_code(ui, l, x + 14.0, y + 10.0 + i as f32 * 19.0, 19.0, size, w - 20.0);
        }
        off_picture(was);
        h
    }

    /// All the steps, by chapter.
    fn steps(&mut self, ui: &mut Ui, r: D2D_RECT_F) {
        ui.card(r, 16.0, false);
        let (x, w) = (r.left + 20.0, r.right - r.left - 40.0);
        ui.text("All steps", rect(x, r.top + 14.0, w - 40.0, 28.0), 14.5, 700, th::TEXT);
        if ui.icon_button(rect(r.right - 44.0, r.top + 14.0, 28.0, 28.0), "close", th::SOFT) {
            self.list = false;
        }
        let body = rect(r.left + 1.0, r.top + 50.0, r.right - r.left - 8.0, r.bottom - r.top - 62.0);
        ui.begin_scroll("code-steps", body);
        let (mut y, mut i, mut go) = (body.top, 0, None);
        for c in CHAPTERS {
            let title = if c.project { format!("Project: {}", c.title) } else { c.title.to_string() };
            ui.text(&title, rect(x, y, w, 24.0), 12.0, 700, if c.project { th::ACCENT } else { th::MUTED });
            y += 28.0;
            for s in c.steps {
                let row = rect(x - 8.0, y, w + 10.0, 32.0);
                let (hover, _, clicked) = ui.hit(row);
                if i == self.at {
                    ui.selected(row, 10.0, 0.12);
                } else if hover {
                    ui.fill(row, 10.0, (255, 255, 255, 0.07));
                }
                if self.kept.done.contains(s.id) {
                    ui.icon("check", x, y + 8.0, 16.0, th::GOOD);
                } else {
                    ui.stroke(rect(x + 3.0, y + 11.0, 10.0, 10.0), 5.0, (255, 255, 255, 0.35), 1.3);
                }
                ui.text(s.title, rect(x + 26.0, y, w - 30.0, 32.0), 13.5, 550, th::TEXT);
                if clicked {
                    go = Some(i);
                }
                i += 1;
                y += 34.0;
            }
            y += 12.0;
        }
        ui.end_scroll("code-steps", y - body.top);
        if let Some(i) = go {
            self.go_to(ui, i);
        }
    }

    /// Into the free page; what you wrote there stays, it comes under it.
    fn put(&mut self, ui: &mut Ui, code: &str) {
        let (yours, code) = (self.editor.text.trim_end().to_string(), code.trim_end());
        let new = if yours.is_empty() || yours == FREE.trim_end() { format!("{code}\n") } else { format!("{yours}\n\n{code}\n") };
        self.halt();
        self.editor.replace_all(&new);
        self.follow = true;
        self.tab = 1;
        self.dirty = Some(Instant::now());
        self.note = None;
        self.bad = None;
        self.stops.clear();
        self.walk = None;
        self.forget();
        ui.st.focus = Some(id("code-editor"));
    }

    /// Beside the free page: what you could make.
    fn ideas(&mut self, ui: &mut Ui, r: D2D_RECT_F) {
        ui.card(r, 16.0, false);
        let (x, w) = (r.left + 20.0, r.right - r.left - 40.0);
        let foot = 58.0;
        let body = rect(r.left + 1.0, r.top + 16.0, r.right - r.left - 8.0, r.bottom - r.top - 16.0 - foot);
        ui.begin_scroll("code-ideas", body);
        let mut y = body.top;
        y += ui.para("Free play", x, y, w, 20.0, 700, th::TEXT) + 10.0;
        y += ui.para("No task, nothing to get right. Write, press Run, change something, run again. What you write is kept.", x, y, w, 13.5, 450, th::SOFT) + 18.0;
        // what you made yourself comes first
        let (mut mine, mut first): (Option<String>, bool) = (None, true);
        let mut from = 0;
        for c in CHAPTERS {
            from += c.steps.len();
            let last = self.all[from - 1].1;
            if c.project && self.kept.done.contains(last.id) {
                if std::mem::take(&mut first) {
                    ui.text("Your projects", rect(x, y - 4.0, w, 20.0), 12.0, 700, th::ACCENT);
                    y += 20.0;
                }
                if section(ui, x, y, w, c.title, Some("Open it")) {
                    mine = self.kept.code.get(last.id).cloned();
                }
                y += 34.0;
            }
        }
        if let Some(code) = mine {
            self.put(ui, &code);
        }
        ui.text("Some ideas", rect(x, y, w, 20.0), 12.0, 700, th::ACCENT);
        y += 24.0;
        for (t, s) in [
            ("Dice", "import random\nprint(random.randint(1, 6))"),
            ("A Christmas tree", "for n in range(1, 6):\n    print(\" \" * (5 - n) + \"*\" * (2 * n - 1))"),
            ("How long until New Year?", "import datetime\ntoday = datetime.date.today()\nnew = datetime.date(today.year + 1, 1, 1)\nprint((new - today).days, \"days\")"),
        ] {
            if section(ui, x, y, w, t, Some("Use it")) {
                self.put(ui, s);
            }
            y += 28.0;
            y += self.sample(ui, x, y, w, s) + 14.0;
        }
        y += self.momo_says(ui, x, y, w);
        ui.end_scroll("code-ideas", y - body.top + 6.0);
        self.momo_button(ui, rect(x, r.bottom - foot + 10.0, w, 34.0));
    }

    // —— The editor, its buttons, and what the program says ——

    fn work(&mut self, ui: &mut Ui, ctx: &mut Ctx, r: D2D_RECT_F) {
        let h = r.bottom - r.top;
        let out_h = (h * 0.36).clamp(140.0, 320.0);
        let row = 46.0;
        let (x, w) = (r.left, r.right - r.left);
        let ed = rect(x, r.top, w, h - out_h - row);
        if self.editor(ui, ed) {
            self.dirty = Some(Instant::now());
            self.bad = None;
            self.stops.clear();
            self.walk = None;
            if self.live.is_none() {
                self.note = None;
                self.verdict = None;
                self.asked = 0;
                if let Some((_, stop)) = self.checking.take() {
                    stop.store(true, Ordering::SeqCst);
                }
            }
        }

        let y = ed.bottom + 6.0;
        let running = self.live.is_some();
        let here = matches!(self.python, Python::Here(_));
        if running {
            if ui.button(rect(x, y, 96.0, 34.0), "Stop", Btn::Danger) {
                if let Some(l) = &self.live {
                    l.stop();
                }
            }
        } else if here && ui.button(rect(x, y, 96.0, 34.0), "Run", Btn::Primary) {
            self.run(ui);
        } else if !here {
            ui.text(if matches!(self.python, Python::Missing) { "Python is missing" } else { "Looking for Python…" }, rect(x, y, 170.0, 34.0), 13.0, 600, th::MUTED);
        }
        let start = if self.kept.playing { FREE.to_string() } else { self.begin(self.at) };
        let mut told = x + 110.0;
        if !running && self.stops.len() > 1 {
            let on = self.walk.is_some();
            if ui.button(rect(told, y, 118.0, 34.0), if on { "Back to result" } else { "Step by step" }, Btn::Ghost) {
                self.walk = (!on).then_some(0);
                self.follow = false;
                self.show_bad = !on;
                ui.scroll_top("code-out");
            }
            told += 128.0;
        }
        let sure = self.over_at.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        let label = if sure { "Yes, start over" } else { "Start over" };
        let bw = if sure { 130.0 } else { 100.0 };
        if self.editor.text != start && ui.button(rect(r.right - bw, y, bw, 34.0), label, if sure { Btn::Danger } else { Btn::Ghost }) {
            if sure {
                self.halt();
                self.forget();
                self.editor.replace_all(&start);
                self.stops.clear();
                self.walk = None;
                self.dirty = Some(Instant::now());
                self.note = None;
                self.bad = None;
                self.over_at = None;
            } else {
                self.over_at = Some(Instant::now());
            }
        }
        if here && !running && r.right - bw - told > 90.0 {
            ui.text(if self.checking.is_some() { "Looking at it…" } else { "F5 runs it too" }, rect(told, y, r.right - bw - told - 8.0, 34.0), 12.0, 500, th::MUTED);
        }
        let below = rect(x, ed.bottom + row, w, out_h);
        if self.walk.is_some() { self.boxes(ui, below) } else { self.result(ui, ctx, below) }
    }

    /// One line of the run: what is in every box just before it.
    fn boxes(&mut self, ui: &mut Ui, r: D2D_RECT_F) {
        let last = self.stops.len() - 1;
        let at = self.walk.unwrap_or(0).min(last);
        ui.sheet(r, 14.0, WELL);
        let was = on_picture();
        let (x, w) = (r.left + 16.0, r.right - r.left - 32.0);
        let stop = &self.stops[at];
        let head = match (stop.line, stop.inside.as_str()) {
            (0, _) => "The end".to_string(),
            (n, "") => format!("Next: line {n}"),
            (n, f) => format!("Next: line {n}, in {f}"),
        };
        ui.text(&head, rect(x, r.top + 10.0, w - 190.0, 30.0), 14.0, 650, th::TEXT);
        ui.text(&format!("{} / {}", at + 1, last + 1), rect(r.right - 180.0, r.top + 10.0, 90.0, 30.0), 12.0, 600, th::MUTED);
        let mut to = at;
        for (icon, bx, other) in [("chevron-left", r.right - 84.0, at.saturating_sub(1)), ("chevron-right", r.right - 48.0, (at + 1).min(last))] {
            let c = if other != at { th::TEXT } else { (235, 235, 245, 0.25) };
            if ui.icon_button(rect(bx, r.top + 10.0, 32.0, 30.0), icon, c) {
                to = other;
            }
        }
        for &k in &ui.input.keys {
            if k == VK_F10.0 {
                to = if ui.input.shift { at.saturating_sub(1) } else { (at + 1).min(last) };
            }
        }
        let body = rect(r.left + 8.0, r.top + 46.0, r.right - r.left - 16.0, (r.bottom - r.top - 54.0).max(1.0));
        ui.begin_scroll("code-boxes", body);
        let mut y = body.top;
        // (the boxes as they were in the same function, to see what the last line did)
        let before = self.stops[..at].iter().rev().find(|s| s.inside == stop.inside);
        if stop.boxes.is_empty() {
            let t = if stop.line == 0 { "No boxes were used." } else { "No boxes yet. Press the arrow, or F10, to do this line." };
            ui.text(t, rect(x, y, w, 24.0), 13.0, 500, th::MUTED);
            y += 24.0;
        }
        let name_w = stop.boxes.iter().map(|b| ui.width(&b.0, 13.5, MONO)).fold(40.0, f32::max).min(w * 0.4) + 18.0;
        for (name, value) in &stop.boxes {
            let new = at > 0 && before.is_none_or(|b| !b.boxes.iter().any(|(n, v)| n == name && v == value));
            let h = ui.gfx.wrapped_height(value, 13.5, MONO, w - name_w - 16.0).max(18.0) + 8.0;
            if new {
                ui.sheet(rect(x - 6.0, y, w + 6.0, h), 7.0, fade(th::ACCENT, 0.2));
            }
            ui.text(name, rect(x + 2.0, y, name_w - 8.0, 26.0), 13.5, MONO, (124, 226, 180, 1.0));
            ui.para(value, x + name_w, y + 4.0, w - name_w - 16.0, 13.5, MONO, (226, 230, 240, 1.0));
            y += h + 2.0;
        }
        if at == last && stop.line != 0 {
            y += ui.para(if self.bad.is_some() { "Here it stopped." } else { if self.cut { "I follow the first 300 lines only." } else { "Here it ended." } }, x, y + 6.0, w, 12.5, 500, th::MUTED) + 8.0;
        }
        ui.end_scroll("code-boxes", y - body.top + 4.0);
        off_picture(was);
        if to != at {
            self.walk = Some(to);
            self.show_bad = true;
            ui.wake_in(16);
        }
    }

    fn result(&mut self, ui: &mut Ui, ctx: &mut Ctx, r: D2D_RECT_F) {
        let (x, w) = (r.left + 16.0, r.right - r.left - 32.0);
        if matches!(self.python, Python::Missing) {
            ui.card(r, 16.0, false);
            ui.text("Python isn't on this PC yet", rect(x, r.top + 16.0, w, 24.0), 15.0, 700, th::TEXT);
            ui.para("It is free, from python.org. Download it, run the installer, then come back here.", x, r.top + 44.0, w, 13.0, 500, th::SOFT);
            if ui.button(rect(x, r.top + 88.0, 130.0, 34.0), "Get Python", Btn::Primary) {
                open_url(ctx.app, "https://www.python.org/downloads/");
            }
            if ui.button(rect(x + 138.0, r.top + 88.0, 130.0, 34.0), "I have it now", Btn::Ghost) {
                self.look();
            }
            return;
        }
        ui.sheet(r, 14.0, WELL);
        let was = on_picture();
        let mut next = false;
        let foot = if self.asks { 52.0 } else { 10.0 };
        let body = rect(r.left + 8.0, r.top + 10.0, r.right - r.left - 16.0, (r.bottom - foot - r.top - 10.0).max(1.0));
        let off = ui.begin_scroll("code-out", body);
        let mut top = body.top + 4.0;
        if let Some(n) = &self.note {
            let line = self.bad.filter(|_| !n.good).map(|l| format!("Line {}", l + 1));
            ui.icon(if n.good { "check" } else { "bulb" }, x, top + 1.0, 18.0, if n.good { th::GOOD } else { AMBER });
            let more = n.good && self.at + 1 < self.all.len();
            let tw = w - 34.0 - if more { 120.0 } else { 0.0 };
            if let Some(l) = line {
                ui.text(&l, rect(x + 28.0, top, tw, 20.0), 12.5, 700, AMBER);
                top += 21.0;
            }
            let h = ui.para(&n.text, x + 28.0, top + 1.0, tw, 13.5, 550, th::TEXT);
            next = more && ui.button(rect(r.right - 130.0, top - 4.0, 108.0, 32.0), "Next step", Btn::Primary);
            top += h.max(if more { 28.0 } else { 0.0 }) + 12.0;
            ui.fill(rect(x, top - 4.0, w - 6.0, 1.0), 0.0, (255, 255, 255, 0.1));
            top += 6.0;
        }
        if self.out.is_empty() && self.note.is_none() {
            let t = if self.live.is_some() { "It runs…" } else { "What your program says appears here" };
            ui.text(t, rect(x, top, w, 20.0), 13.0, 500, th::MUTED);
            top += 20.0;
        } else {
            // (only the lines in sight are drawn: a program can write thousands)
            let letter = ui.width("0000000000", 13.5, MONO) / 10.0;
            for l in self.out.lines() {
                let fits = l.is_ascii() && l.len() as f32 * letter <= w - 8.0;
                let h = if fits { 18.0 } else { ui.gfx.wrapped_height(l, 13.5, MONO, w - 8.0).max(18.0) };
                if top + h > body.top + off && top < body.bottom + off {
                    ui.para(l, x, top, w - 8.0, 13.5, MONO, (226, 230, 240, 1.0));
                }
                top += h;
            }
        }
        ui.end_scroll("code-out", top - body.top + 4.0);
        if self.asks {
            let f = rect(x, r.bottom - 48.0, w - 84.0, 38.0);
            let (_, enter) = ui.field("code-typed", f, &mut self.typed, "Your program asks. Type here, then Enter");
            if ui.button(rect(r.right - 92.0, f.top, 76.0, 38.0), "Enter", Btn::Primary) || enter {
                if let Some(l) = &mut self.live {
                    l.answer(&self.typed);
                }
                self.typed.clear();
                self.asks = false;
                // (it may ask again: what you type now isn't for the editor)
                ui.st.focus = None;
            }
        }
        off_picture(was);
        if next {
            self.go_to(ui, self.at + 1);
        }
    }

    /// The editor itself; true when the text changed.
    fn editor(&mut self, ui: &mut Ui, r: D2D_RECT_F) -> bool {
        let k = id("code-editor");
        let mono = ui.width("0000000000", SIZE, MONO) / 10.0;
        let focused = ui.st.focus == Some(k);
        let (hover, _, _) = ui.hit(r);
        if hover {
            ui.hand = false;
        }
        let inner = rect(r.left + 4.0, r.top + 8.0, r.right - r.left - 8.0, r.bottom - r.top - 16.0);
        let code = rect(inner.left + GUTTER, inner.top, inner.right - inner.left - GUTTER - 10.0, inner.bottom - inner.top);
        let page = ((inner.bottom - inner.top) / LINE) as usize;
        let mut changed = false;
        if focused {
            changed = self.keys(ui, page.max(2) - 1);
            // (a new caret is seen at once)
            if changed || !ui.input.keys.is_empty() {
                ui.st.caret_at = Some(Instant::now());
            }
        }

        // the mouse: a press puts the caret, dragging selects, two clicks take the word
        let off = ui.st.scroll.get(&id("code-text")).map_or(0.0, |s| s.0);
        let there = |e: &Editor, ui: &mut Ui, side: f32| {
            let (mx, my) = ui.input.mouse;
            let line = ((my - inner.top + off) / LINE).max(0.0) as usize;
            if line >= e.lines() {
                return e.text.len();
            }
            let (s, t) = (e.start_of(line), e.end_of(line));
            s + column_at(ui, &e.text[s..t], mx - code.left + side, mono)
        };
        match ui.input.down_at.filter(|p| ui.input.down && inside(&r, p.0, p.1)) {
            Some(p) => {
                let at = there(&self.editor, ui, self.side);
                if self.held != Some(p) {
                    self.held = Some(p);
                    ui.st.focus = Some(k);
                    if ui.input.double { self.editor.word_at(at) } else { self.editor.put_caret(at, ui.input.shift) }
                } else if at != self.editor.caret && !ui.input.double && self.editor.selected().is_empty() | (ui.input.mouse != p) {
                    self.editor.put_caret(at, true);
                }
                self.follow = true;
                ui.st.caret_at = Some(Instant::now());
            }
            None => self.held = None,
        }

        // the caret (or the line that is wrong) stays in sight
        let (line, _) = self.editor.place(self.editor.caret);
        let start = self.editor.start_of(line);
        let cx = width_of(ui, &self.editor.text[start..self.editor.caret], mono);
        let next = self.walk.and_then(|i| self.stops.get(i)).filter(|s| s.line > 0).map(|s| s.line - 1);
        let wrong = next.or(self.bad).filter(|_| std::mem::take(&mut self.show_bad));
        if std::mem::take(&mut self.follow) || wrong.is_some() {
            let see = wrong.unwrap_or(line) as f32 * LINE;
            let tall = inner.bottom - inner.top;
            let s = ui.st.scroll.entry(id("code-text")).or_insert((0.0, 0.0));
            s.1 = self.editor.lines() as f32 * LINE + 8.0;
            s.0 = s.0.min(see).max(see + LINE * 1.5 - tall);
            let room = code.right - code.left - 12.0;
            self.side = self.side.min((cx - 20.0).max(0.0)).max(cx - room);
        }

        ui.sheet(r, 14.0, WELL);
        let was = on_picture();
        ui.stroke(r, 14.0, if focused { fade(th::ACCENT, 0.55) } else { (255, 255, 255, 0.1) }, 1.0);
        let off = ui.begin_scroll("code-text", inner);
        let (a, b) = self.editor.selection();
        let first = (off / LINE) as usize;
        let mut s = self.editor.start_of(first);
        for (i, l) in self.editor.text[s..].split('\n').enumerate().take(page + 2) {
            let (n, y) = (first + i, inner.top + (first + i) as f32 * LINE);
            let bad = self.bad == Some(n) && next.is_none();
            if next == Some(n) {
                ui.sheet(rect(inner.left, y, inner.right - inner.left - 10.0, LINE), 5.0, fade(th::ACCENT, 0.28));
            }
            if bad {
                ui.sheet(rect(inner.left, y, inner.right - inner.left - 10.0, LINE), 5.0, (255, 90, 80, 0.2));
            }
            let c = if bad { th::BAD } else if n == line && focused { (235, 235, 245, 0.8) } else { (235, 235, 245, 0.32) };
            ui.text_right(&(n + 1).to_string(), inner.left + GUTTER - 14.0, y, LINE, 12.0, MONO, c);
            unsafe { ui.dc.PushAxisAlignedClip(&rect(code.left - 2.0, y, code.right - code.left + 2.0, LINE), D2D1_ANTIALIAS_MODE_ALIASED) };
            let x = code.left - self.side;
            if a < b && a <= s + l.len() && b > s {
                let from = width_of(ui, &l[..a.saturating_sub(s).min(l.len())], mono);
                // (the end of the line is part of it: a little more)
                let to = width_of(ui, &l[..(b - s).min(l.len())], mono) + if b > s + l.len() { mono * 0.6 } else { 0.0 };
                ui.sheet(rect(x + from, y, to - from, LINE), 3.0, fade(th::ACCENT, if focused { 0.36 } else { 0.2 }));
            }
            line_of_code(ui, l, x, y, LINE, SIZE, 1.0e4);
            if n == line && focused {
                let t = ui.st.caret_at.map_or(0, |t| t.elapsed().as_millis());
                if (t / 530) % 2 == 0 {
                    ui.sheet(rect(x + cx, y + 2.0, 2.0, LINE - 4.0), 1.0, (130, 185, 255, 1.0));
                }
            }
            unsafe { ui.dc.PopAxisAlignedClip() };
            s += l.len() + 1;
        }
        let lines = self.editor.lines();
        ui.end_scroll("code-text", lines as f32 * LINE + 8.0);
        off_picture(was);
        if focused {
            // (only as often as the caret blinks)
            ui.wake_in(530);
        }
        changed
    }

    /// What the keyboard said; true when the text changed.
    fn keys(&mut self, ui: &mut Ui, page: usize) -> bool {
        let (ctrl, shift) = (ui.input.ctrl, ui.input.shift);
        let mut changed = false;
        for &c in &ui.input.chars {
            if !c.is_control() {
                self.editor.letter(c);
                changed = true;
            }
        }
        let e = &mut self.editor;
        let owner = || unsafe { GetForegroundWindow().0 as isize };
        let mut run = false;
        for &k in &ui.input.keys {
            let to = match VIRTUAL_KEY(k) {
                VK_LEFT => Some(if ctrl { Go::WordLeft } else { Go::Left }),
                VK_RIGHT => Some(if ctrl { Go::WordRight } else { Go::Right }),
                VK_UP => Some(Go::Up),
                VK_DOWN => Some(Go::Down),
                VK_HOME => Some(if ctrl { Go::Top } else { Go::Home }),
                VK_END => Some(if ctrl { Go::Bottom } else { Go::End }),
                VK_PRIOR => Some(Go::PageUp),
                VK_NEXT => Some(Go::PageDown),
                _ => None,
            };
            if let Some(to) = to {
                e.go(to, shift, page);
                self.follow = true;
                continue;
            }
            let did = match VIRTUAL_KEY(k) {
                VK_BACK => e.back(ctrl),
                VK_DELETE => e.delete(ctrl),
                VK_RETURN if ctrl => {
                    run = true;
                    false
                }
                VK_RETURN => {
                    e.enter();
                    true
                }
                VK_TAB => {
                    e.tab(shift);
                    true
                }
                VK_ESCAPE => {
                    ui.st.focus = None;
                    false
                }
                VK_A if ctrl => {
                    e.all();
                    false
                }
                VK_C if ctrl => {
                    if !e.selected().is_empty() {
                        let _ = crate::shelf::copy_text_now(owner(), e.selected());
                    }
                    false
                }
                VK_X if ctrl => {
                    // (gone from here only once it is there)
                    let whole = e.cut();
                    let there = crate::shelf::copy_text_now(owner(), &whole).is_ok();
                    if !there {
                        e.undo();
                    }
                    there
                }
                VK_V if ctrl => match crate::shelf::clipboard_text() {
                    Some(t) => {
                        e.paste(&t);
                        true
                    }
                    None => false,
                },
                VK_Z if ctrl => if shift { e.redo() } else { e.undo() },
                VK_Y if ctrl => e.redo(),
                _ => false,
            };
            changed |= did;
        }
        self.follow |= changed;
        if run && self.live.is_none() {
            self.run(ui);
        }
        changed
    }
}

/// How wide the letters are (all alike, except in other scripts and emoji).
fn width_of(ui: &mut Ui, s: &str, mono: f32) -> f32 {
    if s.is_ascii() { s.len() as f32 * mono } else { ui.width(s, SIZE, MONO) }
}

/// The letter of a line nearest to `x` (in bytes).
fn column_at(ui: &mut Ui, line: &str, x: f32, mono: f32) -> usize {
    if line.is_ascii() {
        return ((x / mono).round().max(0.0) as usize).min(line.len());
    }
    let mut was = (0, 0.0);
    for (i, c) in line.char_indices() {
        let end = i + c.len_utf8();
        let w = ui.width(&line[..end], SIZE, MONO);
        if x < (was.1 + w) / 2.0 {
            return was.0;
        }
        was = (end, w);
    }
    was.0
}

fn line_of_code(ui: &mut Ui, line: &str, x: f32, y: f32, h: f32, size: f32, room: f32) {
    let mono = ui.width("0000000000", size, MONO) / 10.0;
    let mut at = 0;
    for (kind, w) in colours(line) {
        let c: C = match kind {
            Kind::Plain => (232, 236, 245, 1.0),
            Kind::Order => (255, 128, 178, 1.0),
            Kind::Known => (122, 190, 255, 1.0),
            Kind::Words => (255, 188, 120, 1.0),
            Kind::Number => (196, 166, 255, 1.0),
            Kind::Note => (150, 158, 176, 1.0),
            Kind::Made => (124, 226, 180, 1.0),
        };
        let left = if line.is_ascii() { at as f32 * mono } else { ui.width(&line[..at], size, MONO) };
        if !w.trim().is_empty() && left < room {
            ui.text(w, rect(x + left, y, room - left, h), size, MONO, c);
        }
        at += w.len();
    }
}
