//! What one of them does alone, each with moves of its own (live_feel.rs): he draws on the glass between you
//! and him, writes you a question you can click, comes round the edge of a window, looks at an app through
//! his magnifying glass, and rides off on a board while Momo really reads Wikipedia.
//!
//! All of it is show. The glass makes bigger what the screen shows there anyway: one small picture, in
//! memory, gone with the glass; nobody reads it. Nothing is clicked, typed or opened in your apps, and it
//! is gone as soon as you write or reach for the place.

use super::{app, Shows};
use crate::draw::Canvas;
use crate::hands::plain;
use crate::pen::{self, Sketch};
use crate::pet::{Pet, World};
use std::cell::Cell;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Draw(&'static str),
    Write(String),
    /// he writes a question, and a click on it says yes
    Ask(Q),
    Peek,
    Inspect,
    Surf,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Q {
    Play,
    Dance,
    Draw,
    Hug,
}

impl Q {
    const ALL: [Q; 4] = [Q::Play, Q::Dance, Q::Draw, Q::Hug];

    fn text(self, fr: bool) -> &'static str {
        match (self, fr) {
            (Q::Play, false) => "Play?",
            (Q::Dance, false) => "Dance?",
            (Q::Draw, false) => "Draw?",
            (Q::Hug, false) => "Hug?",
            (Q::Play, true) => "On joue ?",
            (Q::Dance, true) => "On danse ?",
            (Q::Draw, true) => "Un dessin ?",
            (Q::Hug, true) => "Un câlin ?",
        }
    }
}

// ---------------------------------------------------------------- when you ask for it

static ASKED: Mutex<Option<(usize, Act, Instant)>> = Mutex::new(None);

pub fn ask(who: usize, act: Act) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some((who, act, Instant::now()));
}

/// What you asked for, as soon as his words have been up for a moment.
pub fn wanted() -> Option<(usize, Act)> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take_if(|a| a.2.elapsed() > Duration::from_millis(1700)).map(|a| (a.0, a.1))
}

/// "Write hello on the screen", "peek", "look inside this app", "go surfing": who is to do it, and what.
fn read(text: &str, his: &str) -> Option<(usize, Act)> {
    let low = plain(text);
    let mut low = low.trim().trim_start_matches("hey ").trim_start_matches("momo ").trim_end_matches(" please").trim().to_string();
    let mut who = 0;
    for s in ["tell your friend to ", "let your friend ", "ask your friend to ", "dis a ton ami de "] {
        let s = s.to_string();
        for s in [s.clone(), s.replace("your friend", his).replace("ton ami", his)] {
            if let Some(l) = low.strip_prefix(&s) {
                (who, low) = (1, l.to_string());
            }
        }
    }
    let is = |v: &[&str]| v.contains(&low.as_str());
    if is(&["peek", "peek out", "peek at me", "peek from behind the window", "regarde de derriere la fenetre"]) {
        return Some((who, Act::Peek));
    }
    if is(&["look inside this app", "look inside the app", "check inside this app", "inspect this app", "inspect the app", "inspect this window", "take your magnifying glass", "get your magnifying glass", "regarde dans cette appli", "regarde dans l appli", "prends ta loupe"]) {
        return Some((who, Act::Inspect));
    }
    if is(&["surf", "go surfing", "ride your board", "surfe", "va surfer", "fais du surf"]) {
        return Some((who, Act::Surf));
    }
    if is(&["write me a question", "write a question on the screen", "ecris moi une question"]) {
        return Some((who, Act::Ask(Q::Play)));
    }
    let ends = ["on the screen", "on my screen", "on the glass", "on the desktop", "sur l ecran", "sur mon ecran", "sur la vitre", "sur le bureau"];
    let starts = ["write ", "ecris "];
    let (s, e) = (starts.iter().find(|s| low.starts_with(**s))?, ends.iter().find(|e| low.ends_with(**e))?);
    // (your own letters, not the plain ones)
    let t = text.trim().trim_end_matches(['.', '!', '?']);
    let words: Vec<&str> = t.split_whitespace().collect();
    let first = words.iter().position(|w| plain(w).trim() == s.trim())?;
    let last = words.len() - if e.contains("l ecran") { 2 } else { 3 };
    let t = words.get(first + 1..last)?.join(" ");
    let t = t.trim_matches(['"', '\u{ab}', '\u{bb}', '\u{201c}', '\u{201d}', ' ']);
    (!t.is_empty() && t.chars().count() <= 14 && pen::writes(t)).then(|| (who, Act::Write(t.into())))
}

pub fn asked(text: &str, fr: bool) -> Option<String> {
    let name = super::name();
    let (who, act) = read(text, &plain(&name))?;
    let who = if super::home() { who } else { 0 };
    let words = match act {
        Act::Inspect => ("Let me get my glass!", "Je prends ma loupe !"),
        Act::Peek => ("Hee hee!", "Hi hi !"),
        Act::Surf => ("Yippee!", "Youpi !"),
        _ => ("Watch!", "Regarde !"),
    };
    ask(who, act);
    Some(if fr { words.1 } else { words.0 }.into())
}

// ---------------------------------------------------------------- the glass before him

thread_local! {
    static CLICKED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn proc_(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_LBUTTONUP => {
            CLICKED.with(|c| c.set(true));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// The glass he draws on, while there is one before him.
static FRONT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// What the two are put right behind when they come to the front again: the ink stays before them.
pub fn front() -> HWND {
    match FRONT.load(std::sync::atomic::Ordering::Relaxed) {
        0 => HWND_TOPMOST,
        h => HWND(h as *mut _),
    }
}

/// A see-through window; clicks go through it, until it is a question.
struct Pane {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    was: HGDIOBJ,
    bits: *mut u32,
    c: Canvas,
    at: (f32, f32),
}

impl Pane {
    fn new(w: f32, h: f32, at: (f32, f32)) -> Option<Pane> {
        let (w, h) = (w.ceil().max(8.0) as i32, h.ceil().max(8.0) as i32);
        let c = Canvas::new(w as usize, h as usize);
        let at = (at.0.round(), at.1.round());
        // (tests look at the picture only)
        if cfg!(test) {
            return Some(Pane { hwnd: HWND::default(), dc: HDC::default(), dib: HBITMAP::default(), was: HGDIOBJ::default(), bits: std::ptr::null_mut(), c, at });
        }
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            let class = w!("MomoGlassPane");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(), ..Default::default() });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(ex, class, w!(""), WS_POPUP, at.0 as i32, at.1 as i32, w, h, None, None, Some(inst), None).ok()?;
            let Some((dc, dib, was, bits)) = crate::glass::surface(w, h) else {
                let _ = DestroyWindow(hwnd);
                return None;
            };
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(Pane { hwnd, dc, dib, was, bits, c, at })
        }
    }

    /// `under`: behind that window (his own), else before everything.
    fn show(&mut self, under: Option<HWND>) {
        if self.bits.is_null() {
            return;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(self.c.px.as_ptr(), self.bits, self.c.px.len());
            let (pos, size) = (POINT { x: self.at.0 as i32, y: self.at.1 as i32 }, SIZE { cx: self.c.w as i32, cy: self.c.h as i32 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&pos), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            let _ = SetWindowPos(self.hwnd, Some(under.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            if under.is_none() {
                FRONT.store(self.hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }

    fn clicks(&self, on: bool) {
        if !self.bits.is_null() {
            unsafe {
                let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
                let ex = if on { ex & !WS_EX_TRANSPARENT.0 } else { ex | WS_EX_TRANSPARENT.0 };
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, ex as i32);
            }
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        if !self.bits.is_null() {
            let _ = FRONT.compare_exchange(self.hwnd.0 as isize, 0, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed);
            unsafe {
                SelectObject(self.dc, self.was);
                let _ = DeleteObject(self.dib.into());
                let _ = DeleteDC(self.dc);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

// ---------------------------------------------------------------- what he does

/// Where his paws are (in his own units, as acting.rs has them), and his window.
#[derive(Clone, Copy)]
pub struct Hand {
    pub paws: [[f32; 2]; 2],
    pub hwnd: HWND,
}

/// The window he is behind: what of him lies over it isn't seen, but for the paw that holds its edge.
#[derive(Clone, Copy, Debug)]
pub struct Hide {
    at: [f32; 4],
    side: f32,
    paws: bool,
}

impl Hide {
    /// `origin`: where his canvas lies on the screen; `paws`: on the screen; `unit`: one of his units.
    pub fn cut(&self, c: &mut Canvas, origin: (f32, f32), paws: [(f32, f32); 2], unit: f32) {
        let [l, t, r, b] = self.at;
        let edge = if self.side > 0.0 { r } else { l };
        // (only the one he holds on with: the other one is behind his face now and then)
        let hold: Vec<(f32, f32)> = [paws[usize::from(self.side < 0.0)]].into_iter().filter(|p| self.paws && (p.0 - edge) * self.side > -0.21 * unit).map(|p| (p.0 - origin.0, p.1 - origin.1)).collect();
        let far = (0.27 * unit).powi(2);
        let on = |v: f32, n: usize| v.clamp(0.0, n as f32) as usize;
        for y in on(t - origin.1, c.h)..on(b - origin.1, c.h) {
            for x in on(l - origin.0, c.w)..on(r - origin.0, c.w) {
                if !hold.iter().any(|p| (x as f32 + 0.5 - p.0).powi(2) + (y as f32 + 0.5 - p.1).powi(2) < far) {
                    c.px[y * c.w + x] = 0;
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Go,
    /// in behind the window
    In,
    Do,
    Out,
}

struct Job {
    who: usize,
    act: Act,
    told: bool,
    step: Step,
    /// in this step, and whether he has been told yet
    t: f32,
    set: bool,
    to: f32,
    /// the side of the window he is at
    side: f32,
    win: Option<(isize, [f32; 4])>,
    base: (f32, f32),
    sketch: Sketch,
    /// how long what he draws is ready
    ready: Option<f32>,
    after: bool,
    yes: bool,
    pane: Option<Pane>,
    /// the piece of the screen under his magnifying glass: left, top, width, height
    under: Option<(f32, f32, usize, usize, Vec<u32>)>,
    high: f32,
    odd: bool,
    looked: f32,
    /// a window that nearly stands on the floor hides his toes too: down to here
    low: f32,
    /// how thick his line is, 1 for a picture
    thin: f32,
}

pub struct Solo {
    job: Option<Job>,
    since: f32,
    next: f32,
    ask: Option<(usize, Act, f32)>,
    last: u8,
    rng: u32,
}

const ORANGE: [f32; 3] = [240.0, 134.0, 78.0];
/// how long a ride takes
const RIDE: f32 = 9.0;
/// where he looks through his glass: to the side, and how high
const SPOTS: [[f32; 2]; 5] = [[1.75, 3.14], [2.20, 2.30], [1.65, 1.74], [2.28, 3.35], [2.07, 2.58]];

fn kind(a: &Act) -> u8 {
    match a {
        Act::Draw(_) => 0,
        Act::Write(_) | Act::Ask(_) => 1,
        Act::Peek => 2,
        Act::Inspect => 3,
        Act::Surf => 4,
    }
}

/// Where he has to stand for it, at which side of the window, and is there room? `u`: his size.
fn place(act: &Act, x: f32, u: f32, w: &World, win: Option<[f32; 4]>) -> Option<(f32, f32)> {
    let f = w.floor;
    let within = |a: f32, b: f32| (a < b).then(|| x.clamp(a, b));
    match act {
        Act::Draw(_) | Act::Write(_) | Act::Ask(_) => within(f.x0 + 3.7 * u, f.x1 - 1.4 * u).map(|x| (x, 0.0)),
        Act::Surf => within(f.x0 + 1.6 * u, f.x1 - 20.0 * u).map(|x| (x, 1.0)),
        Act::Peek | Act::Inspect => {
            let [l, t, r, b] = win?;
            let low = b > f.y - 0.8 * u && f.y - t > if *act == Act::Peek { 4.6 } else { 4.0 } * u && r - l > 6.0 * u;
            if !low {
                return None;
            }
            let free = [(r, 1.0), (l, -1.0)].into_iter().filter(|(e, s)| if *s > 0.0 { f.x1 - e > 3.2 * u } else { e - f.x0 > 3.2 * u });
            let near = free.min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()));
            match (near, *act == Act::Peek) {
                (Some((e, s)), true) => Some((e + s * 1.7 * u, s)),
                (Some((e, s)), false) => Some((e + s * 1.05 * u, s)),
                // (it is as wide as the screen: he stands before it)
                (None, false) => {
                    let s = if x > (l + r) * 0.5 { 1.0 } else { -1.0 };
                    let (a, b) = (l.max(f.x0) + 3.4 * u, r.min(f.x1) - 3.4 * u);
                    (a < b).then(|| (x.clamp(a, b), s))
                }
                _ => None,
            }
        }
    }
}

impl Solo {
    pub fn new(seed: u32) -> Solo {
        Solo { job: None, since: 0.0, next: 40.0, ask: None, last: 9, rng: seed | 1 }
    }

    fn luck(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn on(&self) -> bool {
        self.job.is_some()
    }

    pub fn ask(&mut self, who: usize, act: Act) {
        self.ask = Some((who, act, 0.0));
    }

    pub fn asked(&self) -> bool {
        self.ask.is_some()
    }

    /// What hides him, if it is he.
    pub fn hides(&self, who: usize) -> Option<Hide> {
        let j = self.job.as_ref().filter(|j| j.who == who && j.act == Act::Peek)?;
        let hid = match j.step {
            Step::Go => false,
            Step::In | Step::Do | Step::Out => true,
        };
        let mut at = j.win?.1;
        at[3] = at[3].max(j.low);
        hid.then_some(Hide { at, side: j.side, paws: j.step == Step::Do && j.t > 0.15 })
    }

    /// `free`: nothing else has taken him over already.
    pub fn stop(&mut self, pets: &mut [Option<&mut Pet>; 2], free: bool) {
        let Some(j) = self.job.take() else { return };
        if let Some(p) = &mut pets[j.who] {
            if p.rides() {
                p.ride_end(1.0);
            }
            if free {
                p.game_end();
            }
            p.game_off();
        }
        self.since = 0.0;
        self.next = 45.0 + 60.0 * self.luck();
    }

    /// Something he does of his own accord.
    fn idea(&mut self, fr: bool) -> Act {
        for _ in 0..4 {
            let r = self.luck();
            let pick = (self.luck() * 7.99) as usize;
            let a = if r < 0.34 {
                Act::Draw(pen::DRAWS[pick])
            } else if r < 0.58 {
                if r < 0.37 { Act::Write(if fr { "Coucou !" } else { "Hi!" }.into()) } else { Act::Ask(Q::ALL[pick / 2]) }
            } else if r < 0.80 {
                Act::Inspect
            } else {
                Act::Peek
            };
            if kind(&a) != self.last {
                return a;
            }
        }
        Act::Draw("star")
    }

    /// `may`: both are free for it; `calm`: you neither write nor watch a film; `apps`: they may play in your apps.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, pets: &mut [Option<&mut Pet>; 2], hands: [Hand; 2], w: &World, may: bool, calm: bool, apps: bool, fr: bool, dt: f32) -> Vec<Shows> {
        self.tick_at(pets, hands, w, may, calm, apps, fr, dt, &mut || app::in_front(&w.floor))
    }

    #[allow(clippy::too_many_arguments)]
    fn tick_at(&mut self, pets: &mut [Option<&mut Pet>; 2], hands: [Hand; 2], w: &World, may: bool, calm: bool, apps: bool, fr: bool, dt: f32, front: &mut dyn FnMut() -> Option<(isize, [f32; 4], bool)>) -> Vec<Shows> {
        self.since += dt;
        let mut out = vec![];
        if let Some(a) = &mut self.ask {
            a.2 += dt;
            if a.2 > 40.0 {
                self.ask = None;
            }
        }
        if self.job.is_none() {
            self.choose(pets, w, may, calm, apps, fr, front, &mut out);
            return out;
        }
        let j = self.job.as_mut().unwrap();
        let who = j.who;
        let gone = match &pets[who] {
            None => true,
            Some(p) => {
                // you write, or reach for the place where he is at it: off it goes
                let u = p.unit();
                let (cx, cy) = w.cursor;
                let there = (cx - p.x).abs() < 3.6 * u && cy < p.y + 0.3 * u && cy > p.y - 4.4 * u;
                let asks = matches!(j.act, Act::Ask(_)) && j.ready.is_some();
                p.is_held() || !calm || !j.told && !asks && there && w.user_idle < 0.25
            }
        };
        j.looked += dt;
        let mut moved = false;
        if j.win.is_some() && j.looked > 0.4 {
            j.looked = 0.0;
            moved = !front().is_some_and(|f| j.win.is_some_and(|o| f.0 == o.0 && f.1.iter().zip(o.1).all(|(a, b)| (a - b).abs() < 3.0)));
        }
        if !may || gone || moved {
            let held = pets[who].as_ref().is_some_and(|p| p.is_held());
            self.stop(pets, may && !held);
            return out;
        }
        let p = pets[who].as_mut().unwrap();
        j.t += dt;
        let over = j.go_on(p, hands[who], w, dt, fr, &mut out);
        if over {
            // (a yes to "Draw?")
            let again = (j.yes && j.act == Act::Ask(Q::Draw)).then_some(who);
            self.stop(pets, true);
            if let Some(who) = again {
                let d = pen::DRAWS[(self.luck() * 7.99) as usize];
                self.ask(who, Act::Draw(d));
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn choose(&mut self, pets: &mut [Option<&mut Pet>; 2], w: &World, may: bool, calm: bool, apps: bool, fr: bool, front: &mut dyn FnMut() -> Option<(isize, [f32; 4], bool)>, out: &mut Vec<Shows>) {
        let told = self.ask.is_some();
        if !may || !calm || !told && (self.since < self.next || !(3.0..80.0).contains(&w.user_idle) || w.music > 0.3) {
            return;
        }
        let (who, act) = match &self.ask {
            Some((who, act, _)) => (if pets[*who].is_some() { *who } else { 0 }, act.clone()),
            None => (usize::from(pets[1].is_some() && self.luck() < 0.42), self.idea(fr)),
        };
        let Some(p) = &mut pets[who] else { return };
        if !p.can_play() || p.is_held() || !told && !p.idle() {
            return;
        }
        let win = front();
        // (never over a film or whatever else fills the screen; and out of your apps when you said so)
        let full = win.is_some_and(|f| f.2);
        let fits = !told && (full || win.is_some() && !apps);
        let win = win.map(|f| (f.0, f.1));
        let at = place(&act, p.x, p.unit(), w, win.map(|f| f.1)).filter(|_| !fits);
        let Some((to, side)) = at else {
            if told {
                self.ask = None;
                p.play(&[("shrug", 0.0)]);
                out.push(Shows::Sign(who, if fr { "Pas de place !" } else { "No room here!" }.into(), 2.2));
            } else {
                // (something else, in a moment)
                self.since = self.next - 4.0;
            }
            return;
        };
        self.ask = None;
        self.last = kind(&act);
        p.game_start();
        let win = win.filter(|_| matches!(act, Act::Peek | Act::Inspect));
        let low = win.filter(|f| w.floor.y - f.1[3] < 0.35 * p.unit()).map_or(f32::MIN, |_| w.floor.y + 0.5 * p.unit());
        self.job = Some(Job { low, who, act, told, step: Step::Go, t: 0.0, set: false, to, side, win, base: (0.0, 0.0), sketch: Sketch::default(), ready: None, after: false, yes: false, pane: None, under: None, high: 0.0, odd: false, looked: 0.0, thin: 1.0 });
    }

    /// (for the tests and the film: his glass as it is now, and where)
    #[cfg(test)]
    pub fn glass(&self) -> Option<(&Canvas, (f32, f32))> {
        self.job.as_ref().and_then(|j| j.pane.as_ref()).map(|p| (&p.c, p.at))
    }
}

impl Job {
    fn to(&mut self, s: Step) {
        (self.step, self.t, self.set) = (s, 0.0, false);
    }

    /// He walks there; true once he has arrived.
    fn walks(&mut self, p: &mut Pet, w: &World, wait: f32) -> bool {
        if !self.set {
            if self.t > wait && p.can_play() {
                self.set = true;
                if (p.x - self.to).abs() > 0.25 * p.unit() || p.on_what() != Some(w.floor.id) {
                    p.errand_go(w.floor.id, self.to);
                }
            }
            return false;
        }
        p.can_play() && !p.on_his_way()
    }

    /// True when it is over.
    fn go_on(&mut self, p: &mut Pet, hand: Hand, w: &World, dt: f32, fr: bool, out: &mut Vec<Shows>) -> bool {
        let u = p.unit();
        match self.step {
            Step::Go => {
                if self.walks(p, w, 0.7) {
                    // (not where he should be: another time)
                    if (p.x - self.to).abs() > 0.9 * u {
                        return true;
                    }
                    if self.act == Act::Peek {
                        let edge = if self.side > 0.0 { self.win.unwrap().1[2] } else { self.win.unwrap().1[0] };
                        self.to = edge - self.side * 1.30 * u;
                        self.to(Step::In);
                    } else {
                        self.to(Step::Do);
                    }
                }
                self.t > 25.0
            }
            Step::In => {
                if self.walks(p, w, 0.0) {
                    self.to(Step::Do);
                }
                self.t > 12.0
            }
            Step::Do => match self.act.clone() {
                Act::Draw(_) | Act::Write(_) | Act::Ask(_) => self.draws(p, hand, w, dt, fr, out),
                Act::Peek => {
                    let [l, _, r, _] = self.win.unwrap().1;
                    p.hand_to(if self.side > 0.0 { r } else { l }, p.y - 2.09 * u);
                    if !self.set {
                        self.set = true;
                        p.game_steps(&[("peek", 0.0)]);
                    } else if self.t > 1.0 && p.errand_did() || self.t > 12.0 {
                        self.to = if self.side > 0.0 { r + 1.7 * u } else { l - 1.7 * u };
                        self.to(Step::Out);
                    }
                    false
                }
                Act::Inspect => self.inspects(p, hand),
                Act::Surf => self.surfs(p, hand, w, dt),
            },
            Step::Out => self.walks(p, w, 0.0) || self.t > 12.0,
        }
    }

    fn draws(&mut self, p: &mut Pet, hand: Hand, w: &World, dt: f32, fr: bool, out: &mut Vec<Shows>) -> bool {
        let u = p.unit();
        if !self.set {
            self.set = true;
            self.base = (p.x, p.y);
            self.sketch = Sketch::new(match &self.act {
                Act::Draw(n) => pen::thing(n, [-3.3, 0.40], 2.05),
                a => {
                    let t = match a {
                        Act::Ask(q) => q.text(fr),
                        Act::Write(t) => t,
                        _ => "",
                    };
                    let wide = pen::wide(t, 1.0).max(0.1);
                    let tall = (2.55 / wide).min(0.90);
                    // (a small "e" must not fill up)
                    self.thin = (tall / 0.90).clamp(0.45, 1.0);
                    pen::line(t, [-0.80 - wide * tall, 1.72], tall)
                }
            });
            self.pane = Pane::new(5.4 * u, 4.6 * u, (p.x - 3.8 * u, p.y - 4.4 * u));
            CLICKED.with(|c| c.set(false));
            p.game_steps(&[("draw", 60.0)]);
        }
        let base = self.base;
        let asks = matches!(self.act, Act::Ask(_));
        if self.ready.is_none() {
            match self.sketch.wants() {
                Some(a) => p.hand_to(base.0 + a[0] * u, base.1 - a[1] * u),
                None => self.ready = Some(0.0),
            }
        }
        let (tool, held) = p.live().map_or(([0.0; 2], 0.0), |l| l.tool());
        let paw = (p.x + hand.paws[0][0] * u, p.y - hand.paws[0][1] * u);
        let pen_at = (paw.0 + tool[0] * u, paw.1 - tool[1] * u);
        self.sketch.go([(pen_at.0 - base.0) / u, (base.1 - pen_at.1) / u], 2.1, dt);
        // how long it stays
        let stays = if asks { 12.0 } else { 5.0 };
        if let Some(r) = &mut self.ready {
            *r += dt;
            if *r > 3.0 && !self.after {
                self.after = true;
                p.game_steps(if asks { &[("attend", 2.0), ("knock", 1.3), ("attend", 9.0)] } else { &[("cheer", 0.0)] });
                if let Some(g) = self.pane.as_ref().filter(|_| asks) {
                    g.clicks(true);
                }
            }
            if asks && !self.yes && CLICKED.with(|c| c.take()) {
                self.yes = true;
                if let Some(g) = &self.pane {
                    g.clicks(false);
                }
                *r = stays;
                out.push(Shows::Stars(self.who));
                match self.act {
                    Act::Ask(Q::Dance) => p.game_steps(&[("cheer", 0.0), ("dance", 7.0), ("bow", 0.0)]),
                    Act::Ask(Q::Hug) => p.game_steps(&[("love", 5.0)]),
                    Act::Ask(Q::Play) => {
                        out.push(Shows::Plays);
                        p.game_steps(&[("cheer", 0.0)]);
                    }
                    _ => p.game_steps(&[("cheer", 0.0)]),
                }
            }
        }
        let gone = self.ready.map_or(0.0, |r| ((r - stays) / 0.8).clamp(0.0, 1.0));
        self.odd = !self.odd;
        let k = u / 57.0;
        // (once it is there and his pencil is away, the picture stays as it is)
        let still = self.ready.is_some_and(|r| r > 4.0 && gone == 0.0 && (r % 0.5) > dt * 2.0);
        if let Some(g) = self.pane.as_mut().filter(|_| self.odd && !still) {
            g.c.clear();
            let on = |x: f32, y: f32| (x - g.at.0, y - g.at.1);
            if held > 0.05 {
                // a pencil as long as his arm: from its tip through his paw, and out behind
                let d = (paw.0 - pen_at.0, paw.1 - pen_at.1);
                let b = |q: f32| on(paw.0 + d.0 * (q - 1.0) * held, paw.1 + d.1 * (q - 1.0) * held);
                for (a, e, r, c) in [(0.0, 0.24, 2.2, [60.0, 64.0, 84.0]), (0.14, 0.26, 3.6, [250.0, 222.0, 184.0]), (0.28, 1.42, 5.4, ORANGE), (0.30, 1.40, 1.5, [255.0, 176.0, 120.0]), (1.47, 1.56, 5.4, [240.0, 170.0, 190.0])] {
                    let a = if a == 0.0 { on(pen_at.0, pen_at.1) } else { b(a) };
                    pen::ink(&mut g.c, &[a, b(e)], r * k, c, 1.0);
                }
            }
            let lines: Vec<Vec<(f32, f32)>> = self.sketch.ink.iter().map(|l| l.iter().map(|q| on(base.0 + q[0] * u, base.1 - q[1] * u)).collect()).collect();
            if asks && self.after && !self.yes {
                // (almost nothing: but there for a click)
                let all = lines.iter().flatten();
                let (l, r) = all.clone().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0)));
                let (t, b) = all.fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
                let on = |v: f32, n: usize| v.clamp(0.0, n as f32) as usize;
                for y in on(t - 6.0, g.c.h)..on(b + 6.0, g.c.h) {
                    let n = y * g.c.w;
                    g.c.px[n + on(l - 8.0, g.c.w)..n + on(r + 8.0, g.c.w)].fill(0x0200_0000);
                }
            }
            let thick = k.max(0.62);
            let fine = (2.9 * thick * self.thin).max(1.0);
            for (r, c, a) in [(fine + 2.3 * thick * self.thin.powi(2), [255.0; 3], 0.95), (fine, ORANGE, 1.0)] {
                for l in &lines {
                    pen::ink(&mut g.c, l, r, c, a * (1.0 - gone));
                }
            }
            g.show(None);
        }
        let _ = w;
        self.t > 90.0 || gone >= 1.0 && (!self.yes || p.errand_did())
    }

    fn inspects(&mut self, p: &mut Pet, hand: Hand) -> bool {
        let u = p.unit();
        // (he stands at its right side: what he looks at is on his left)
        let s = -self.side;
        if !self.set {
            self.set = true;
            p.game_steps(&[("inspect", 8.5)]);
            let (x0, y0) = (p.x + if s > 0.0 { 0.5 * u } else { -3.5 * u }, p.y - 4.5 * u);
            let (w, h) = ((3.0 * u) as i32, (4.0 * u) as i32);
            if !cfg!(test) {
                self.under = crate::glass::screen(x0 as i32, y0 as i32, w, h, w, h).map(|px| (x0.trunc(), y0.trunc(), w as usize, h as usize, px));
            }
            self.pane = Pane::new(7.4 * u, 4.9 * u, (p.x - 3.7 * u, p.y - 4.7 * u));
        }
        // (from place to place, as eyes go: there at once, and a look)
        let n = ((self.t - 0.4).max(0.0) / 0.88) as usize;
        let q = SPOTS[n.min(if self.t < 6.3 { 3 } else { 4 })];
        p.hand_to(p.x + s * q[0] * u, p.y - q[1] * u);
        self.odd = !self.odd;
        let (tool, held) = p.live().map_or(([0.0; 2], 0.0), |l| l.tool());
        if let Some(g) = self.pane.as_mut().filter(|_| self.odd) {
            g.c.clear();
            if held > 0.05 {
                let k = u / 57.0;
                let i = usize::from(s > 0.0);
                let paw = (p.x + hand.paws[i][0] * u - g.at.0, p.y - hand.paws[i][1] * u - g.at.1);
                let l = (paw.0 + tool[0] * u, paw.1 - tool[1] * u);
                let r = 30.0 * k * held;
                let rim = 3.4 * k.max(0.7);
                let on = |v: f32, n: usize| v.clamp(0.0, n as f32) as usize;
                for y in on(l.1 - r - 5.0, g.c.h)..on(l.1 + r + 5.0, g.c.h) {
                    for x in on(l.0 - r - 5.0, g.c.w)..on(l.0 + r + 5.0, g.c.w) {
                        let (fx, fy) = (x as f32 + 0.5 - l.0, y as f32 + 0.5 - l.1);
                        let d = fx.hypot(fy);
                        // what is there, almost twice as big; outside of what he looked at, only glass
                        let seen = self.under.as_ref().and_then(|(x0, y0, w, h, px)| {
                            let (sx, sy) = (l.0 + fx / 1.9 + g.at.0 - x0, l.1 + fy / 1.9 + g.at.1 - y0);
                            (sx >= 0.0 && sy >= 0.0 && (sx as usize) < *w && (sy as usize) < *h).then(|| px[sy as usize * w + sx as usize])
                        });
                        let inside = (r - d + 0.5).clamp(0.0, 1.0);
                        let (rgb, a) = match seen {
                            Some(q) => ([16, 8, 0].map(|b| ((q >> b) & 255) as f32 * 0.93 + 16.0), inside),
                            None => ([255.0; 3], inside * 0.22),
                        };
                        let e = (rim - (d - r).abs()).clamp(0.0, 1.0);
                        let a2 = a * (1.0 - e) + e;
                        let c = [0, 1, 2].map(|i| (rgb[i] * a * (1.0 - e) + ORANGE[i] * e).min(255.0 * a2) as u32);
                        g.c.px[y * g.c.w + x] = ((a2 * 255.0) as u32) << 24 | c[0] << 16 | c[1] << 8 | c[2];
                    }
                }
                let (ex, ey) = (paw.0 - l.0, paw.1 - l.1);
                let far = ex.hypot(ey).max(1.0);
                pen::ink(&mut g.c, &[(l.0 + ex / far * (r + 3.0 * k), l.1 + ey / far * (r + 3.0 * k)), (l.0 + ex * 1.12, l.1 + ey * 1.12)], 4.0 * k, [60.0, 64.0, 84.0], 1.0);
            }
            g.show(None);
        }
        self.t > 1.0 && p.errand_did() || self.t > 15.0
    }

    /// On a board that looks like a little window of a browser: off over the desktop, and down again.
    fn surfs(&mut self, p: &mut Pet, hand: Hand, w: &World, dt: f32) -> bool {
        let u = p.unit();
        let k = u / 57.0;
        if !self.set {
            self.set = true;
            self.base = (p.x, p.y);
            self.pane = Pane::new(460.0 * k, 260.0 * k, (p.x, p.y));
        }
        let q = (self.t / RIDE).min(1.0);
        let far = (w.floor.x1 - 2.2 * u - self.base.0).min(34.0 * u);
        let on = |a: f32, b: f32| { let t = ((q - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        // (nose up, and it climbs)
        let tip = p.live().map_or(0.0, |l| l.tip());
        self.high += (tip * 5.8 * u - self.high * 0.45) * dt;
        let up = on(0.05, 0.28) * (1.0 - on(0.72, 1.0));
        let along = { let a = 0.16f32; let v = 1.0 / (1.0 - a); if q < a { v * q * q / (2.0 * a) } else if q > 1.0 - a { 1.0 - v * (1.0 - q).powi(2) / (2.0 * a) } else { v * (q - a * 0.5) } };
        let at = (self.base.0 + far * along, self.base.1 - (0.24 * u * on(0.0, 0.03) + up * (2.1 * u + self.high)).max(0.0));
        p.surf(at.0, at.1, "surf");
        self.odd = !self.odd;
        if let Some(g) = self.pane.as_mut().filter(|_| self.odd) {
            g.at = ((at.0 - 290.0 * k).round(), (at.1 - 130.0 * k).round());
            g.c.clear();
            let (cs, sn) = (tip.cos(), -tip.sin());
            let o = (at.0 - g.at.0, at.1 - g.at.1);
            let b = |x: f32, y: f32| (o.0 + (x * cs - y * sn) * k, o.1 + (x * sn + y * cs) * k);
            let fade = on(0.0, 0.02) * (1.0 - on(0.97, 1.0));
            pen::ink(&mut g.c, &[b(-92.0, 13.0), b(92.0, 13.0)], 13.0 * k, [246.0, 247.0, 250.0], fade);
            pen::ink(&mut g.c, &[b(-95.0, 5.0), b(95.0, 5.0)], 4.5 * k, ORANGE, fade);
            pen::ink(&mut g.c, &[b(-60.0, 16.0), b(58.0, 16.0)], 4.0 * k, [206.0, 211.0, 222.0], fade);
            for (i, c) in [(0, [235.0, 95.0, 85.0]), (1, [245.0, 190.0, 80.0]), (2, [95.0, 190.0, 115.0])] {
                pen::ink(&mut g.c, &[b(-92.0 + 9.0 * i as f32, 16.0)], 2.8 * k, c, fade);
            }
            for i in 0..3 {
                let z = (self.t * 1.7 + i as f32 * 0.37).fract();
                let y = 2.0 + 11.0 * i as f32;
                pen::ink(&mut g.c, &[b(-112.0 - 70.0 * z, y), b(-128.0 - 100.0 * z, y)], 1.8 * k.max(0.7), [255.0; 3], 0.8 * (1.0 - z) * up);
            }
            g.show(Some(hand.hwnd));
        }
        q >= 1.0
    }
}

#[cfg(test)]
#[path = "solo_tests.rs"]
mod tests;
