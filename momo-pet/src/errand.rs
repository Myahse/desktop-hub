//! Momo on an errand: you see him do what you asked (tasks.rs).
//!
//! The folder it is in opens, and the one it goes to, side by side; he runs over to the file,
//! takes it (its own Windows icon, on his head), carries it across and puts it down. That is the
//! moment the file really moves. For a zip he jumps on it until it is one. When a window doesn't
//! open or he can't get somewhere, the job is done all the same.
//!
//! Only the folder windows he opened himself are ever placed or closed.

use crate::anim::{Anim, Frame};
use crate::draw::{Canvas, Place};
use crate::fx::{twin, Flow, Fx, Move, CONFETTI};
use crate::pet::{Ground, Look, Pet, Spot};
use crate::tasks::{perform, Act, Job, Outcome};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// where he stands in the folder he takes from, and in the one he brings to
const HERE: isize = -60;
const THERE: isize = -61;

/// A folder window he opened.
struct Shown {
    h: isize,
    title: String,
    place: RECT,
    since: Instant,
    raised: Instant,
    /// still held above everything
    held: bool,
    /// where to stand in it, from its top left corner: left, right, the line under his feet
    spot: Option<(i32, i32, i32)>,
    /// you moved it, or clicked in it: it's yours now
    yours: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    OpenHere,
    OpenThere,
    Settle,
    Go,
    Take,
    Work,
    Carry,
    Put,
    /// the windows stay a moment, to look at
    After,
}

pub struct Errand {
    job: Job,
    stage: Stage,
    at: Instant,
    began: bool,
    before: Vec<isize>,
    /// what the folder is called, as its window says it
    called: String,
    here: Option<Shown>,
    there: Option<Shown>,
    look_for: Option<Receiver<Option<RECT>>>,
    icons: Vec<Frame>,
    icon_rx: Receiver<Vec<Frame>>,
    work: Option<Receiver<(Outcome, Vec<Frame>)>>,
    progress: Arc<AtomicU32>,
    outcome: Option<Outcome>,
    size: u32,
    /// tried to get there this many times
    tries: u8,
    /// a game is on: just do it
    hurry: bool,
    off: bool,
    /// how many he has thrown (into the bin, out of the way of his broom)
    thrown: u32,
}

impl Errand {
    /// `size`: how big the file's icon is drawn.
    pub fn new(job: Job, size: u32) -> Errand {
        let (tx, icon_rx) = channel();
        let what: Vec<PathBuf> = job.what.iter().take(3).cloned().collect();
        std::thread::spawn(move || {
            let _ = tx.send(what.iter().filter_map(|p| icon(p, size)).collect());
        });
        Errand {
            job,
            stage: Stage::OpenHere,
            at: Instant::now(),
            began: false,
            before: vec![],
            called: String::new(),
            here: None,
            there: None,
            look_for: None,
            icons: vec![],
            icon_rx,
            work: None,
            progress: Arc::new(AtomicU32::new(0)),
            outcome: None,
            size,
            tries: 0,
            hurry: false,
            off: false,
            thrown: 0,
        }
    }

    pub fn hurry(&mut self) {
        self.hurry = true;
    }

    fn to(&mut self, s: Stage) {
        self.stage = s;
        self.at = Instant::now();
        self.began = false;
        self.tries = 0;
    }

    /// The first moment of a stage.
    fn begins(&mut self) -> bool {
        !std::mem::replace(&mut self.began, true)
    }

    fn secs(&self) -> f32 {
        self.at.elapsed().as_secs_f32()
    }

    /// The folder it is in, when he has to go there.
    fn from_dir(&self) -> Option<&Path> {
        self.job.what.first().and_then(|p| p.parent())
    }

    /// The other folder, when there is one.
    fn to_dir(&self) -> Option<&Path> {
        self.job.to.as_deref().filter(|t| Some(*t) != self.from_dir())
    }

    /// Where he can stand in the two windows, for his world.
    pub fn grounds(&self) -> Vec<Ground> {
        let at = |s: &Option<Shown>, id| {
            let s = s.as_ref()?;
            let (l, r, y) = s.spot?;
            let h = HWND(s.h as *mut _);
            let mut w = RECT::default();
            unsafe {
                if !IsWindow(Some(h)).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut w).is_err() {
                    return None;
                }
            }
            let y = (w.top + y) as f32;
            Some(Ground { y, x0: (w.left + l) as f32, x1: (w.left + r) as f32, id, kind: Spot::Window, bottom: y, wall_l: None, wall_r: None })
        };
        [at(&self.here, HERE), at(&self.there, THERE)].into_iter().flatten().collect()
    }

    /// Every frame. The outcome comes back once; `None` and `over()` when all is done.
    pub fn tick(&mut self, momo: &mut Pet, fx: &mut Fx, wa: RECT, body: f32) -> Option<Outcome> {
        (fx.hold, fx.spray) = self.tool();
        self.throw(fx, (momo.x, momo.y), body);
        if let Ok(v) = self.icon_rx.try_recv() {
            self.icons = v;
        }
        for s in [&mut self.here, &mut self.there].into_iter().flatten() {
            s.keep();
        }
        // "stop": nothing more is done, and he says so
        if crate::hands::STOP.load(Ordering::Relaxed) && self.stage != Stage::After {
            self.hurry = true;
        }
        let only_show = self.job.act == Act::Find;
        match self.stage {
            Stage::OpenHere => {
                let dir = self.from_dir().is_some();
                if self.open(true, dir, wa, body) {
                    self.to(Stage::OpenThere);
                }
            }
            Stage::OpenThere => {
                let dir = self.to_dir().is_some();
                if self.open(false, dir, wa, body) {
                    self.to(Stage::Settle);
                }
            }
            Stage::Settle => {
                if self.begins() {
                    momo.errand_start();
                    if let Some(s) = &self.there {
                        // somewhere in the middle of it, low enough to jump to
                        let (w, h) = (s.place.right - s.place.left, s.place.bottom - s.place.top);
                        let spot = (w * 45 / 100, w * 85 / 100, h * 72 / 100);
                        self.there.as_mut().unwrap().spot = Some(spot);
                    }
                }
                // where the file is in its window (Explorer needs a moment to lay it out)
                if self.look_for.is_none() && self.secs() > 0.6 {
                    if let Some(s) = &self.here {
                        let (tx, rx) = channel();
                        let h = s.h;
                        std::thread::spawn(move || {
                            let _ = tx.send(selected_item(h));
                        });
                        self.look_for = Some(rx);
                    }
                }
                let found = self.look_for.as_ref().and_then(|r| r.try_recv().ok());
                if let (Some(r), Some(s)) = (found, self.here.as_mut()) {
                    s.spot = Some(s.spot_at(r));
                }
                let ready = self.here.as_ref().is_none_or(|s| s.spot.is_some());
                if ready || self.secs() > 4.0 || self.hurry {
                    self.look_for = None;
                    // nothing to take: straight to where it goes
                    self.to(if self.job.act == Act::NewFolder { Stage::Carry } else { Stage::Go });
                }
            }
            Stage::Go => {
                if self.walk(momo, HERE) {
                    self.to(Stage::Take);
                }
            }
            Stage::Take => {
                if self.begins() {
                    momo.errand_do(if only_show { &["sniff", "happy", "wave"] } else { &["sniff"] });
                }
                if momo.errand_did() || self.secs() > 5.0 || self.hurry {
                    let next = match self.job.act {
                        Act::Move | Act::Copy => Stage::Carry,
                        _ => Stage::Work,
                    };
                    self.to(next);
                }
            }
            // on the spot: he jumps on it (or thinks up its new name) while it is being done
            Stage::Work => {
                if self.begins() {
                    self.start_work();
                }
                if !momo.errand_moving() && !only_show {
                    momo.errand_do(match self.job.act {
                        Act::Rename => &["think"],
                        Act::Delete => &["play", "play", "happy"],
                        Act::Tidy => &["play", "sniff", "play", "bop"],
                        _ => &["play", "bop"],
                    });
                }
                let least = match self.job.act {
                    _ if only_show || self.hurry => 0.0,
                    Act::Tidy => 4.5,
                    Act::Delete => 2.4,
                    _ => 2.2,
                };
                if self.finished() && self.secs() > least {
                    let ok = self.outcome.as_ref().is_some_and(|o| o.ok);
                    let away = ok && matches!(self.job.act, Act::Zip | Act::Unzip) && self.to_dir().is_some();
                    self.to(if away { Stage::Carry } else { Stage::Put });
                }
            }
            Stage::Carry => {
                if self.walk(momo, THERE) {
                    if self.outcome.is_none() {
                        self.start_work();
                    }
                    self.to(Stage::Put);
                }
            }
            Stage::Put => {
                // (a new folder is hammered together)
                let build = self.job.act == Act::NewFolder;
                if self.begins() {
                    momo.errand_do(if build { &["play", "play", "play"] } else { &["land"] });
                }
                if self.finished() && (self.secs() > if build { 1.6 } else { 0.5 } || self.hurry) {
                    let ok = self.outcome.as_ref().is_some_and(|o| o.ok);
                    if !self.hurry {
                        fx.burst(if ok { CONFETTI } else { &["puff", "ask"] }, (momo.x, momo.y - body * 0.6), if ok { 20 } else { 6 });
                    }
                    (fx.hold, fx.spray) = (None, None);
                    momo.errand_end(ok);
                    // free for the next one, while these windows stay a moment
                    crate::tasks::BUSY.store(false, Ordering::SeqCst);
                    self.to(Stage::After);
                    return self.outcome.take();
                }
            }
            Stage::After => {}
        }
        None
    }

    /// What he has in his paws for it, and what comes flying off it.
    fn tool(&self) -> (Option<(&'static str, Move)>, Option<(&'static [&'static str], f32, Flow)>) {
        match (self.stage, self.job.act) {
            (Stage::Take, Act::Copy) => (Some(("wand", Move::Sweep)), Some((&["spark", "star"], 0.07, Flow::Around))),
            (Stage::Take | Stage::Work, Act::Find) => (Some(("glass", Move::Sweep)), Some((&["ask"], 0.5, Flow::Rise))),
            (Stage::Work, Act::Zip) => (Some(("hammer", Move::Bang)), Some((&["spark", "star"], 0.12, Flow::Spray))),
            (Stage::Work, Act::Unzip) => (Some(("wand", Move::Sweep)), Some((CONFETTI, 0.05, Flow::Around))),
            (Stage::Work, Act::Rename) => (Some(("pencil", Move::Sweep)), Some((&["spark"], 0.3, Flow::Rise))),
            (Stage::Work, Act::Tidy) => (Some(("broom", Move::Sweep)), Some((&["dust", "puff"], 0.08, Flow::Spray))),
            (Stage::Carry, Act::NewFolder) => (Some(("box", Move::Above)), None),
            (Stage::Put, Act::NewFolder) => (Some(("hammer", Move::Bang)), Some((&["spark", "dust"], 0.1, Flow::Spray))),
            _ => (None, None),
        }
    }

    /// Into the bin with it; or, with the broom, everything flies to its place.
    fn throw(&mut self, fx: &mut Fx, at: (f32, f32), body: f32) {
        if self.stage != Stage::Work || self.hurry {
            return;
        }
        let hand = (at.0 + body * 0.55, at.1 - body * 0.25);
        let secs = self.secs();
        match self.job.act {
            Act::Delete => {
                let bin = (at.0 - body * 1.7, at.1 - body * 0.12);
                if self.thrown == 0 {
                    self.thrown = 1;
                    fx.throw("bin", bin, bin, 2.3, 0.0, false, &["puff"]);
                } else if self.thrown == 1 && secs > 0.7 {
                    self.thrown = 2;
                    if let Some(f) = self.icons.first().map(twin) {
                        fx.fly(f, hand, bin, 0.85, body * 1.1, true, &["puff", "dust", "leaf"]);
                    }
                }
            }
            Act::Tidy if !self.icons.is_empty() && secs > 0.4 + self.thrown as f32 * 0.32 => {
                let f = twin(&self.icons[self.thrown as usize % self.icons.len()]);
                self.thrown += 1;
                let to = (at.0 + body * (fx.rand() * 5.0 - 2.5), at.1 - body * (1.0 + 1.4 * fx.rand()));
                fx.fly(f, hand, to, 0.8, body * 0.8, true, &["star", "spark"]);
            }
            _ => {}
        }
    }

    /// All done, and the windows he opened are closed (or yours now).
    pub fn over(&mut self) -> bool {
        if self.stage != Stage::After {
            return false;
        }
        // (what you asked to see stays open)
        if self.job.act == Act::Find {
            return true;
        }
        if self.secs() < 7.0 {
            return false;
        }
        self.close();
        true
    }

    /// He is told to go in the middle of it: the work stops cleanly first (nothing half done).
    pub fn leave(&mut self) {
        if let Some(w) = self.work.take() {
            crate::hands::STOP.store(true, Ordering::SeqCst);
            let _ = w.recv_timeout(Duration::from_secs(8));
        }
        self.close();
    }

    /// Closes the folders he opened (another errand begins, or he goes).
    pub fn close(&mut self) {
        for s in [self.here.take(), self.there.take()].into_iter().flatten() {
            if self.job.act != Act::Find {
                s.close();
            }
        }
    }

    /// The folders are open and he sets off (said once): time to put the chat bubble away.
    pub fn sets_off(&mut self) -> bool {
        !matches!(self.stage, Stage::OpenHere | Stage::OpenThere) && !std::mem::replace(&mut self.off, true)
    }

    /// How far a long job is: 0..1.
    pub fn progress(&self) -> Option<f32> {
        (self.work.is_some() && self.secs() > 1.5).then(|| f32::from_bits(self.progress.load(Ordering::Relaxed)))
    }

    /// Opens one of the two folders, small and low on the screen; true when that's settled.
    fn open(&mut self, here: bool, wanted: bool, wa: RECT, body: f32) -> bool {
        if !wanted || self.hurry {
            return true;
        }
        if self.begins() {
            use std::os::windows::process::CommandExt;
            self.before = folder_windows();
            let dir = if here { self.from_dir() } else { self.to_dir() };
            self.called = dir.map(shown_name).unwrap_or_default();
            let mut c = std::process::Command::new("explorer.exe");
            if here {
                // (its name can't hold a quote: Windows doesn't allow one)
                c.raw_arg(format!("/select,\"{}\"", self.job.what[0].display()));
            } else {
                c.arg(self.job.to.as_ref().unwrap());
            }
            if c.spawn().is_err() {
                return true;
            }
        }
        // (a new one that shows that folder: another you open just now is yours)
        if let Some(h) = folder_windows().into_iter().find(|h| !self.before.contains(h) && title(*h).contains(&self.called)) {
            let two = self.from_dir().is_some() && self.to_dir().is_some();
            let (ww, wh) = (wa.right - wa.left, wa.bottom - wa.top);
            let (w, hh) = ((ww * 38 / 100).max(500).min(ww), (body * 3.4) as i32);
            let left = match (two, here) {
                (true, true) => ww * 8 / 100,
                (true, false) => ww * 54 / 100,
                _ => (ww - w) / 2,
            };
            let l = wa.left + left.min(ww - w).max(0);
            let b = wa.bottom - (body * 0.3) as i32;
            let place = RECT { left: l, top: (b - hh.min(wh * 8 / 10)).max(wa.top), right: l + w, bottom: b };
            let s = Shown { h, title: title(h), place, since: Instant::now(), raised: Instant::now(), held: true, spot: None, yours: false };
            s.set(HWND_TOPMOST);
            *(if here { &mut self.here } else { &mut self.there }) = Some(s);
            return true;
        }
        self.secs() > 5.0
    }

    /// On his way to that window's spot; true when he is there (or can't be, or it isn't open).
    fn walk(&mut self, momo: &mut Pet, id: isize) -> bool {
        let open = if id == HERE { &self.here } else { &self.there };
        // (by the file's name; in the other folder, a little further in)
        let at = open.as_ref().and_then(|_| self.grounds().into_iter().find(|g| g.id == id)).map(|g| g.x0 + (g.x1 - g.x0) * 0.45);
        if self.hurry || self.secs() > 25.0 {
            return true;
        }
        if self.begins() {
            if let Some(x) = at {
                momo.errand_go(id, x);
            } else if id == THERE {
                momo.errand_go(0, momo.x + if momo.x > 900.0 { -500.0 } else { 500.0 });
            } else {
                return true;
            }
            return false;
        }
        if momo.errand_there() {
            return true;
        }
        // you picked him up, or he fell: on he goes
        if !momo.errand_moving() {
            self.tries += 1;
            let Some(x) = at.filter(|_| self.tries < 5) else { return true };
            momo.errand_go(id, x);
        }
        false
    }

    fn start_work(&mut self) {
        let (tx, rx) = channel();
        let (job, bar, size) = (self.job.clone(), self.progress.clone(), self.size);
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            }
            let o = perform(&job, &mut |p| bar.store(p.to_bits(), Ordering::Relaxed));
            let icons = o.made.iter().take(3).filter_map(|p| icon(p, size)).collect();
            let _ = tx.send((o, icons));
        });
        self.work = Some(rx);
    }

    fn finished(&mut self) -> bool {
        use std::sync::mpsc::TryRecvError::*;
        match self.work.as_ref().map(|w| w.try_recv()) {
            Some(Ok((o, icons))) => {
                if !icons.is_empty() {
                    self.icons = icons;
                }
                self.outcome = Some(o);
                self.work = None;
            }
            // (it broke: never leave him waiting)
            Some(Err(Disconnected)) => {
                let text = if self.job.fr { "Quelque chose a mal tourné. Regarde où en sont tes fichiers." } else { "Something went wrong. Have a look at where your files are." };
                self.outcome = Some(Outcome { text: text.into(), ok: false, made: vec![] });
                self.work = None;
            }
            _ => {}
        }
        self.outcome.is_some()
    }

    /// Draws what he carries: on his head, or in front of him while he works on it.
    pub fn draw(&self, canvas: &mut Canvas, look: &Look, a: &Anim, origin: (f32, f32), body: f32) {
        if self.icons.is_empty() || self.job.act == Act::Find {
            return;
        }
        // the top of his head on the canvas, turned as he is
        let (u, v) = ((a.grab.0 - look.pivot.0) * look.sx, (a.grab.1 - look.pivot.1) * look.sy);
        let (s, c) = look.rot.sin_cos();
        let at = (look.at.0 - origin.0, look.at.1 - origin.1);
        let head = (at.0 + u * c - v * s, at.1 + u * s + v * c + body * 0.04);
        // (his tail is on the left while he works)
        let ground = (at.0 + body * 0.62, at.1);
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let secs = self.secs();
        // how far up (0: on the ground, 1: on his head), how big, how flat
        let (up, grow, flat) = match self.stage {
            Stage::Take if matches!(self.job.act, Act::Move | Act::Copy) => (ease((secs - 0.35) / 0.4), ease(secs / 0.25), 0.0),
            Stage::Take => (0.0, ease(secs / 0.25), 0.0),
            // squeezed again and again
            Stage::Work if self.job.act == Act::Tidy || self.thrown > 1 => return,
            Stage::Work if matches!(self.job.act, Act::Rename | Act::Delete) => (0.0, 1.0, 0.0),
            Stage::Work => (0.0, 1.0, 0.45 * (secs * 9.0).sin().max(0.0)),
            Stage::Carry if self.job.act == Act::NewFolder => return,
            Stage::Carry => (if matches!(self.job.act, Act::Zip | Act::Unzip) { ease(secs / 0.4) } else { 1.0 }, 1.0, 0.0),
            Stage::Put if matches!(self.job.act, Act::Tidy | Act::Delete) => return,
            Stage::Put => {
                let away = self.outcome.is_some() || self.work.is_some();
                let from = if self.to_dir().is_some() && self.job.act != Act::NewFolder { 1.0 } else { 0.0 };
                (from * (1.0 - ease(secs / 0.4)), if away { 1.0 - ease((secs - 0.35) / 0.3) * 0.999 } else { 1.0 }, 0.0)
            }
            _ => return,
        };
        // in an arc between the two
        let hop = (up * std::f32::consts::PI).sin() * body * 0.12;
        let p = (ground.0 + (head.0 - ground.0) * up, ground.1 + (head.1 - ground.1) * up - hop);
        for (i, f) in self.icons.iter().enumerate().rev() {
            let o = i as f32 * f.w as f32 * 0.14;
            canvas.draw(
                f,
                &Place {
                    pivot: (f.w as f32 * 0.5, f.h as f32),
                    at: ((p.0 + o).round(), (p.1 - o).round()),
                    sx: grow * (1.0 + flat * 0.5),
                    sy: grow * (1.0 - flat),
                    rot: 0.0,
                    nearest: false,
                },
            );
        }
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl Drop for Errand {
    fn drop(&mut self) {
        // (after the end, it may already be busy with the next one)
        if self.stage != Stage::After {
            crate::tasks::BUSY.store(false, Ordering::SeqCst);
        }
    }
}

impl Shown {
    fn hwnd(&self) -> HWND {
        HWND(self.h as *mut _)
    }

    /// Puts it where it should be, in this order of windows, without taking the keyboard.
    fn set(&self, order: HWND) {
        let (r, h) = (self.place, self.hwnd());
        unsafe {
            if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
                let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
            }
            let _ = SetWindowPos(h, Some(order), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }

    /// No longer above everything: an ordinary window, in front of the others for now.
    fn let_go(&mut self) {
        if std::mem::take(&mut self.held) {
            unsafe {
                let _ = SetWindowPos(self.hwnd(), Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }

    /// Explorer puts a new window back where it last was, and Windows opens it behind a
    /// full-size app: held in place and in front for a moment. After
    /// that, a window you moved or clicked in is left alone.
    fn keep(&mut self) {
        let mut r = RECT::default();
        if self.yours || unsafe { GetWindowRect(self.hwnd(), &mut r) }.is_err() {
            return;
        }
        let off = [(r.left, self.place.left), (r.top, self.place.top), (r.right, self.place.right), (r.bottom, self.place.bottom)].iter().any(|(a, b)| (a - b).abs() > 20);
        if self.since.elapsed() < Duration::from_millis(1500) {
            if off || self.raised.elapsed() > Duration::from_millis(300) {
                self.raised = Instant::now();
                self.set(HWND_TOPMOST);
            }
            self.title = title(self.h);
            return;
        }
        self.let_go();
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let inside = p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
            let pressed = windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) < 0;
            self.yours = off || (inside && pressed && GetForegroundWindow() == self.hwnd());
        }
    }

    /// Where to stand for the file at `r` on the screen (not found: the middle of the window).
    fn spot_at(&self, r: Option<RECT>) -> (i32, i32, i32) {
        let p = self.place;
        let (w, h) = (p.right - p.left, p.bottom - p.top);
        let r = r.filter(|r| r.left >= p.left && r.right <= p.right + 4 && r.top > p.top + 30 && r.bottom < p.bottom && r.right - r.left > 20);
        match r {
            // on a row: by its name, not at the far end of it
            Some(r) => {
                let l = r.left - p.left;
                (l, (l + (r.right - r.left).max(120).min(w * 40 / 100)).min(w - 10), r.bottom - p.top)
            }
            None => (w * 40 / 100, w * 80 / 100, h * 62 / 100),
        }
    }

    /// Closes it, unless it's yours now or shows something else.
    fn close(self) {
        unsafe {
            if !self.yours && IsWindow(Some(self.hwnd())).as_bool() && title(self.h) == self.title {
                let _ = PostMessageW(Some(self.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn title(h: isize) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(HWND(h as *mut _), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// The File Explorer windows you can see now.
fn folder_windows() -> Vec<isize> {
    let mut out = Vec::new();
    unsafe {
        let mut h = FindWindowExW(None, None, windows::core::w!("CabinetWClass"), None).unwrap_or_default();
        while !h.0.is_null() && out.len() < 200 {
            if IsWindowVisible(h).as_bool() {
                out.push(h.0 as isize);
            }
            h = FindWindowExW(None, Some(h), windows::core::w!("CabinetWClass"), None).unwrap_or_default();
        }
    }
    out
}

/// A folder's name as Windows shows it.
fn shown_name(p: &Path) -> String {
    use windows::Win32::UI::Shell::*;
    let plain = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
    unsafe {
        let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&windows::core::HSTRING::from(p.as_os_str()), None) else { return plain };
        let Ok(n) = i.GetDisplayName(SIGDN_NORMALDISPLAY) else { return plain };
        let s = n.to_string().unwrap_or(plain);
        windows::Win32::System::Com::CoTaskMemFree(Some(n.0 as _));
        s
    }
}

/// Where the file picked out in that window is on the screen (its place, nothing else).
fn selected_item(h: isize) -> Option<RECT> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Accessibility::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        for _ in 0..6 {
            let found = (|| {
                let win = ui.ElementFromHandle(HWND(h as *mut _)).ok()?;
                let row = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_ListItemControlTypeId.0.into()).ok()?;
                let on = ui.CreatePropertyCondition(UIA_SelectionItemIsSelectedPropertyId, &true.into()).ok()?;
                let el = win.FindFirst(TreeScope_Descendants, &ui.CreateAndCondition(&row, &on).ok()?).ok()?;
                el.CurrentBoundingRectangle().ok().filter(|r| r.right > r.left && r.bottom > r.top)
            })();
            if found.is_some() {
                return found;
            }
            std::thread::sleep(Duration::from_millis(350));
        }
        None
    }
}

/// The icon Windows shows for this file or folder.
pub fn icon(p: &Path, size: u32) -> Option<Frame> {
    use windows::core::HSTRING;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: size as i32, cy: size as i32 }, SIIGBF_ICONONLY).ok()?;
        let mut b = BITMAP::default();
        GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _));
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        let mut px = vec![0u32; (w.max(0) * h.max(0)) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let dc = GetDC(None);
        let n = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        if n == 0 || px.is_empty() {
            return None;
        }
        // (an old icon without see-through parts)
        if px.iter().all(|p| p >> 24 == 0) {
            px.iter_mut().filter(|p| **p != 0).for_each(|p| *p |= 0xff00_0000);
        }
        Some(Frame { w: w as usize, h: h as usize, px })
    }
}
