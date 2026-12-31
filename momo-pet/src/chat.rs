//! The chat: click Momo and a little pill opens next to him. Type, press Enter, and what he
//! says comes in the same place; type again and it is your line again. Esc or a click on Momo
//! closes it, and it goes by itself once you work on something else. Up and Down go back
//! through the talk. Reminders come here too (without taking the keyboard from what you do).
//!
//! The pill is glass (glass.rs). What you type goes into an ordinary Windows text box that
//! can't be seen, so marking, pasting, undo and every keyboard work as everywhere.

use crate::glass::{pill_size, Glass, Pill};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const MIC: char = '\u{E720}';
const SEND: char = '\u{E74A}';

/// A question of his is open (buttons only then: not under a list, nor under old talk).
fn asking() -> bool {
    crate::care::waiting() || crate::tasks::waiting() || crate::helps::waiting() || crate::seek::waiting() || crate::chatter::waiting()
}

/// The answers his question takes: "(yes / no)" at its end, or a numbered list.
fn answers(text: &str) -> Vec<String> {
    let big = |s: &str| {
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    if let Some(i) = text.trim_end().strip_suffix(')').and_then(|t| t.rfind('(').map(|i| (t, i))).map(|(t, i)| &t[i + 1..]) {
        if i.starts_with("yes / ") || i.starts_with("oui / ") {
            return i.split(" / ").map(big).collect();
        }
    }
    let n = (1..=5).take_while(|n| text.contains(&format!("\n{n}. "))).count();
    if n >= 2 { (1..=n).map(|n| n.to_string()).collect() } else { vec![] }
}

/// His question without the answers that stand on the buttons.
fn bare(text: &str) -> &str {
    let t = text.trim_end();
    match t.rfind('(') {
        Some(i) if t[i..].starts_with("(yes / ") || t[i..].starts_with("(oui / ") => t[..i].trim_end(),
        _ => t,
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLOSE {
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// What is in the pill.
#[derive(Clone, PartialEq)]
enum Now {
    /// your line
    Yours,
    /// what he says
    His(String),
    /// he listens while you hold the button
    Ears,
    Thinks,
}

pub struct Chat {
    /// the text box's window: it has the keyboard, and can't be seen
    pub hwnd: HWND,
    input: HWND,
    pub open: bool,
    /// (role, text) for the model: "user" / "assistant"
    pub history: Vec<(String, String)>,
    pub waiting: bool,
    now: Now,
    /// what was said (yours?), for going back
    talk: Vec<(bool, String)>,
    back: usize,
    pill: Option<Glass>,
    old: Vec<Glass>,
    /// on his left
    left: bool,
    hint: String,
    held: bool,
    picked: Option<String>,
    choices: Vec<String>,
    /// how long nobody has looked at it
    since: Instant,
    typed_at: Instant,
    mark: (usize, usize),
    /// the text cursor is at the start of what is marked
    first: bool,
    /// the round button is kept down with the mouse
    mouse: bool,
    /// what stood in your line when he began to speak: it waits until you go on with it
    draft: String,
    /// his open question, as it was shown
    question: String,
    said_at: Instant,
    /// (every frame, for the time you are away)
    seen_at: Instant,
    place: (i32, i32, i32, i32),
}

impl Chat {
    pub fn new() -> Chat {
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
            let class = w!("MomoChat");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst, lpszClassName: class, ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, class, w!("Momo"), WS_POPUP, 0, 0, 200, 30, None, None, Some(hinst), None).unwrap();
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);
            let input = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), w!(""), WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 200, 30, Some(hwnd), None, Some(hinst), None).unwrap();
            SendMessageW(input, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(600)), None);
            let history = load_history();
            let talk = history.iter().rev().take(20).rev().map(|(r, t)| (r == "user", t.clone())).collect();
            let t = Instant::now();
            Chat { hwnd, input, open: false, history, waiting: false, now: Now::Yours, talk, back: 0, pill: None, old: vec![], left: true, hint: String::new(), held: false, picked: None, choices: vec![], since: t, typed_at: t, mark: (0, 0), first: false, mouse: false, draft: String::new(), question: String::new(), said_at: t, seen_at: t, place: (0, 0, 0, 0) }
        }
    }

    fn fr(&self) -> bool {
        crate::tasks::in_french(self.last_said())
    }

    /// How far a job is ("": it is over).
    pub fn progress(&mut self, h: &str) {
        if self.hint != h {
            self.hint = h.into();
        }
    }

    /// The answer you clicked.
    pub fn picked(&mut self) -> Option<String> {
        self.picked.take()
    }

    /// Talking with the shortcut held down, as with the round button.
    pub fn hold(&mut self, on: bool) {
        if std::mem::replace(&mut self.held, on) != on {
            crate::voice::listen(on);
            self.since = Instant::now();
            if on {
                self.now = Now::Ears;
            } else if self.now == Now::Ears {
                // (else he has already said why he can't hear you)
                self.now = Now::Thinks;
            }
        }
    }

    fn typed(&self) -> String {
        let mut b = [0u16; 700];
        let n = unsafe { GetWindowTextW(self.input, &mut b) };
        String::from_utf16_lossy(&b[..n.max(0) as usize])
    }

    fn has_keys(&self) -> bool {
        unsafe { GetForegroundWindow() == self.hwnd }
    }

    fn take_keys(&self) {
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(Some(self.input));
        }
    }

    fn add(&mut self, yours: bool, text: &str) {
        let text = text.replace("\r\n", "\n");
        self.choices = if !yours && asking() { answers(&text) } else { vec![] };
        self.talk.push((yours, text.clone()));
        if self.talk.len() > 60 {
            self.talk.drain(..20);
        }
        self.back = 0;
        self.since = Instant::now();
        self.said_at = self.since;
        if !yours {
            self.draft = self.typed();
            self.question = if self.choices.is_empty() { String::new() } else { text.clone() };
            self.now = Now::His(text);
        }
    }

    /// Something he says by himself: next to a question that is still open, or to what he said
    /// a moment ago, not instead of it.
    fn add_to(&mut self, text: &str) {
        let before = match &self.now {
            Now::His(t) if self.open && self.back <= 1 && self.said_at.elapsed() < Duration::from_secs(8) && !t.contains(text) => Some(t.clone()),
            _ => None,
        };
        let open = (asking() && !self.choices.is_empty()).then(|| (self.question.clone(), self.choices.clone()));
        self.add(false, text);
        match (open, before) {
            (Some((q, c)), _) if self.choices.is_empty() || self.question == q => {
                self.choices = c;
                self.question = if q.contains(text) { q } else { format!("{text}\n{q}") };
                self.now = Now::His(self.question.clone());
            }
            (None, Some(t)) if self.choices.is_empty() => self.now = Now::His(format!("{t}\n{text}")),
            _ => {}
        }
    }

    /// Opens the pill next to Momo (feet at `feet`, `height` tall). `focus`: take the keyboard.
    pub fn show(&mut self, feet: (f32, f32), height: f32, focus: bool) {
        if focus && !self.open && !self.waiting && !asking() {
            self.now = Now::Yours;
            if self.talk.is_empty() {
                let fr = self.fr();
                self.add(false, if fr { "Salut ! Écris ici, ou garde le bouton rond appuyé pour me parler." } else { "Hi! Type here, or hold the round button to talk." });
            }
        }
        self.open = true;
        self.since = Instant::now();
        crate::brain::CHAT_OPEN.store(true, Ordering::Relaxed);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        if focus {
            self.take_keys();
        }
        self.follow(feet, height);
    }

    pub fn hide(&mut self) {
        self.open = false;
        self.mouse = false;
        // (never a microphone that stays on with nothing to see)
        if std::mem::take(&mut self.held) {
            crate::voice::listen(false);
            self.now = Now::Yours;
        }
        crate::brain::CHAT_OPEN.store(false, Ordering::Relaxed);
        if let Some(mut g) = self.pill.take() {
            g.leave();
            self.old.push(g);
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Gone at once (a game fills the screen).
    pub fn vanish(&mut self) {
        self.hide();
        self.old.clear();
    }

    fn picture(&mut self, keys: bool) -> Pill {
        let typed = self.typed();
        if typed.is_empty() {
            self.draft.clear();
            if self.now == Now::Yours && !self.question.is_empty() && asking() {
                // you wiped your answer: his question is still there
                self.now = Now::His(self.question.clone());
            }
        } else if typed != self.draft && matches!(self.now, Now::His(_)) {
            // you started to type: it is your line again
            self.now = Now::Yours;
            self.back = 0;
        }
        // (what you write while he thinks can be seen, and waits)
        let ahead = self.now == Now::Thinks && self.waiting && !typed.is_empty() && typed != self.draft;
        let blink = keys && self.typed_at.elapsed().as_millis() % 1060 < 530;
        let mut p = Pill { sign: MIC, lit: self.held || crate::voice::LISTENING.load(Ordering::Relaxed), ..Default::default() };
        let fr = self.fr();
        match &self.now {
            Now::Ears => {
                p.words = if fr { "Je t'écoute…" } else { "I'm listening…" }.into();
                p.quiet = true;
            }
            Now::Thinks if !ahead => {
                p.dots = Some((self.since.elapsed().as_millis() / 260 % 3) as u8);
                p.words = self.hint.clone();
            }
            Now::His(t) => {
                let shown = self.back.checked_sub(1).and_then(|b| self.talk.iter().rev().nth(b));
                match shown {
                    Some((yours, t)) if self.back > 1 => p.words = if *yours { format!("{}: {t}", if fr { "Toi" } else { "You" }) } else { t.clone() },
                    _ => {
                        p.words = if self.choices.is_empty() { t.clone() } else { bare(t).to_string() };
                        p.choices = self.choices.clone();
                        if !self.hint.is_empty() {
                            p.words.push_str(&format!("  {}", self.hint));
                        }
                    }
                }
            }
            Now::Yours if typed.is_empty() => {
                p.words = if fr { "Parle à Momo…" } else { "Talk to Momo…" }.into();
                p.quiet = true;
                p.caret = blink;
            }
            Now::Yours | Now::Thinks => {
                // (Windows counts in halves of letters for some signs)
                let (mut a, mut b) = (0u32, 0u32);
                unsafe { SendMessageW(self.input, 0x00B0 /* EM_GETSEL */, Some(WPARAM(&mut a as *mut u32 as usize)), Some(LPARAM(&mut b as *mut u32 as isize))) };
                let units: Vec<u16> = typed.encode_utf16().collect();
                let n = |u: u32| String::from_utf16_lossy(&units[..(u as usize).min(units.len())]).chars().count();
                let (a, b) = (n(a), n(b));
                // (the end that moved is where the cursor is)
                if (a, b) != self.mark {
                    self.first = a != b && if b == self.mark.1 { true } else if a == self.mark.0 { false } else { self.first };
                    self.mark = (a, b);
                    self.typed_at = Instant::now();
                }
                let (from, to) = if self.first { (b, a) } else { (a, b) };
                p.words = typed;
                p.typing = Some((from, to));
                p.caret = blink;
                p.sign = SEND;
                p.lit = !ahead;
            }
        }
        p
    }

    /// Every frame: next to Momo, on the side with room, and what you do in it.
    /// True: it went away by itself.
    pub fn follow(&mut self, feet: (f32, f32), height: f32) -> bool {
        self.old.retain_mut(|g| {
            g.tick();
            !g.gone()
        });
        if !self.open {
            return false;
        }
        let keys = self.has_keys();
        if let Some(g) = &mut self.pill {
            let did = g.tick();
            let mic = g.pressed.as_deref() == Some("sign");
            let body = g.pressed.as_deref() == Some("body");
            // (from where the mouse went down to where it is: that part is marked)
            let at = (body || did.as_deref() == Some("body")).then(|| (g.letter(g.from), g.letter(g.point)));
            let long = g.long();
            let typed = self.typed();
            let yours = self.now == Now::Yours && !typed.is_empty();
            // kept down on the microphone: you talk
            if mic && !self.mouse && !yours && !self.waiting {
                self.mouse = true;
                self.hold(true);
            } else if self.mouse && !mic {
                self.mouse = false;
                self.hold(false);
            }
            if let Some((a, b)) = at.filter(|_| yours) {
                let u = |n: usize| typed.chars().take(n).map(char::len_utf16).sum::<usize>();
                let (a, b) = (u(a), u(b));
                if body && !keys {
                    self.take_keys();
                }
                self.first = b < a;
                unsafe { SendMessageW(self.input, 0x00B1 /* EM_SETSEL */, Some(WPARAM(a.min(b))), Some(LPARAM(a.max(b) as isize))) };
            }
            match did.as_deref() {
                Some("sign") if yours => unsafe {
                    let _ = PostMessageW(Some(self.input), WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
                },
                Some("body") => {
                    // (a long text stays, to scroll in: typing makes it your line)
                    if matches!(self.now, Now::His(_)) && self.choices.is_empty() && !long {
                        self.now = Now::Yours;
                        self.back = 0;
                    }
                    self.take_keys();
                }
                Some(c) => {
                    if let Some(t) = c.strip_prefix('c').and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.choices.get(i)) {
                        self.picked = Some(t.clone());
                    }
                }
                None => {}
            }
        }
        // you went back to your work, and had the time to read it
        let busy = keys || self.waiting || self.held || !self.hint.is_empty() || matches!(self.now, Now::Thinks | Now::Ears) || asking();
        // (away from the PC, you can't have read it: that time doesn't count)
        let gone = std::mem::replace(&mut self.seen_at, Instant::now()).elapsed();
        if crate::brain::IDLE_SECS.load(Ordering::Relaxed) > 4 {
            self.since = (self.since + gone).min(Instant::now());
        }
        if self.now == Now::Thinks && !self.waiting && self.since.elapsed() > Duration::from_secs(20) {
            self.now = Now::Yours; // (his ears never answered)
        }
        let long = match &self.now {
            Now::His(t) if t.starts_with('\u{23F0}') => 60_000,
            Now::His(t) => 9_000 + 70 * t.chars().count() as u64,
            _ => 6_000,
        };
        if busy {
            self.since = if matches!(self.now, Now::Thinks) { self.since } else { Instant::now() };
        } else if self.since.elapsed() > Duration::from_millis(long) {
            self.hide();
            return true;
        }
        let p = self.picture(keys);
        let (w, h) = match &self.pill {
            Some(g) if g.shows(&p) => (g.w, g.h),
            _ => pill_size(&p),
        };
        let (x, y) = unsafe {
            let mon = MonitorFromPoint(POINT { x: feet.0 as i32, y: feet.1.max(0.0) as i32 }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let wa = mi.rcWork;
            let gap = (height * 0.62) as i32;
            let (l, r) = (feet.0 as i32 - gap - w, feet.0 as i32 + gap);
            if self.left && l < wa.left + 6 || !self.left && r + w > wa.right - 6 {
                self.left = !self.left && l >= wa.left + 6;
            }
            // one line stands at his cheek; more lines grow upwards
            let one = (40.0 * windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0) as i32;
            let y = feet.1 as i32 - (height * 0.5) as i32 + one / 2 - h;
            (if self.left { l } else { r }.clamp(wa.left + 6, (wa.right - w - 6).max(wa.left + 6)), y.clamp(wa.top + 6, (wa.bottom - h).max(wa.top + 6)))
        };
        match &mut self.pill {
            Some(g) => {
                // (he breathes and sways: only a real step moves it)
                let (ox, oy, ow, oh) = g.rect();
                let near = (x + if self.left { w } else { 0 } - ox as i32 - if self.left { ow as i32 } else { 0 }).abs() <= 2 && (y + h - oy as i32 - oh as i32).abs() <= 2;
                let at = if near { (if self.left { ox as i32 + ow as i32 - w } else { ox as i32 }, oy as i32 + oh as i32 - h) } else { (x, y) };
                g.say(p, at);
            }
            None => {
                self.pill = Glass::pill(p, (x, y));
            }
        }
        let place = (x, y, w, h.min(60));
        if place != self.place {
            self.place = place;
            // (where Windows puts its own typing windows)
            let _ = unsafe { SetWindowPos(self.hwnd, None, x, y, w, place.3, SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        false
    }

    /// A key went down in the pill (from the main message loop). Some: it was handled.
    pub fn key(&mut self, msg: &MSG) -> Option<String> {
        if msg.message != WM_KEYDOWN || (msg.hwnd != self.input && msg.hwnd != self.hwnd) {
            return None;
        }
        self.typed_at = Instant::now();
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        match VIRTUAL_KEY(msg.wParam.0 as u16) {
            VK_ESCAPE => {
                self.hide();
                Some(String::new())
            }
            VK_RETURN if self.waiting => Some(String::new()),
            // a line you had begun before he spoke comes back first
            VK_RETURN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_BACK if matches!(self.now, Now::His(_)) && !self.typed().is_empty() => {
                self.now = Now::Yours;
                self.back = 0;
                Some(String::new())
            }
            k @ (VK_PRIOR | VK_NEXT) if matches!(self.now, Now::His(_)) => {
                if let Some(g) = &mut self.pill {
                    g.wheel(if k == VK_PRIOR { 4.0 } else { -4.0 });
                }
                Some(String::new())
            }
            VK_RETURN => {
                let text = self.typed().trim().to_string();
                unsafe {
                    let _ = SetWindowTextW(self.input, w!(""));
                }
                Some(text)
            }
            // what was said before
            k @ (VK_UP | VK_DOWN) if !self.waiting && self.typed().is_empty() && !self.talk.is_empty() => {
                if k == VK_UP {
                    self.back = (self.back + if matches!(self.now, Now::His(_)) && self.back == 0 { 2 } else { 1 }).min(self.talk.len());
                } else {
                    self.back = self.back.saturating_sub(1);
                }
                self.now = match self.talk.iter().rev().nth(self.back.max(1) - 1) {
                    Some((_, t)) if self.back > 0 => Now::His(t.clone()),
                    _ => Now::Yours,
                };
                Some(String::new())
            }
            // his words, copied
            VIRTUAL_KEY(0x43) if ctrl && self.typed().is_empty() => {
                if let Now::His(t) = &self.now {
                    crate::paste::put_text(t);
                }
                Some(String::new())
            }
            _ => None,
        }
    }

    /// what you typed: asks the brain (or answers right here)
    pub fn send(&mut self, text: &str) {
        if text.is_empty() || self.waiting {
            return;
        }
        self.add(true, text);
        let low = text.to_lowercase();
        let low = low.trim_matches(|c: char| !c.is_alphanumeric());
        if matches!(low, "notes" | "my notes" | "show notes" | "reminders" | "list" | "todo" | "todos") {
            let list = crate::brain::store().listing(40);
            let fr = self.fr();
            let t = |a: &str, b: &str| if fr { b } else { a }.to_string();
            self.add(false, &if list.is_empty() { t("I haven't written anything down yet.", "Je n'ai encore rien noté.") } else { t("Here's what I have:\n", "Voilà ce que j'ai :\n") + &list });
            return;
        }
        self.history.push(("user".into(), text.to_string()));
        save_history(&self.history);
        self.waiting = true;
        crate::voice::soon();
        self.now = Now::Thinks;
        crate::brain::ask(self.history.clone(), false);
    }

    /// his answer arrived
    pub fn reply(&mut self, text: &str) {
        self.waiting = false;
        self.reply_quiet(text);
    }

    /// a question from Desktop Hub's island: answered there, kept in the talk (the pill stays shut)
    pub fn ask_quiet(&mut self, text: &str) {
        self.add(true, text);
        self.history.push(("user".into(), text.to_string()));
        save_history(&self.history);
        crate::brain::ask(self.history.clone(), true);
    }

    /// the answer to an island question: into the talk
    pub fn reply_quiet(&mut self, text: &str) {
        self.add(false, text);
        self.keep(text);
    }

    fn keep(&mut self, text: &str) {
        self.history.push(("assistant".into(), text.to_string()));
        if self.history.len() > 40 {
            self.history.drain(..self.history.len() - 40);
        }
        save_history(&self.history);
    }

    /// forget the talk (from his memory page)
    pub fn clear_history(&mut self) {
        self.history.clear();
        crate::banter::forget_all();
        save_history(&self.history);
        self.talk.clear();
        self.choices.clear();
        self.question.clear();
        self.back = 0;
        self.now = Now::Yours;
    }

    /// his ears are done
    pub fn ready(&mut self) {
        self.now = if self.waiting { Now::Thinks } else { Now::Yours };
    }

    /// how an errand went: kept in the talk
    pub fn tell_kept(&mut self, text: &str) {
        self.add_to(text);
        self.keep(text);
    }

    /// your last words (for the language he speaks)
    pub fn last_said(&self) -> &str {
        self.history.iter().rev().filter(|h| h.0 == "user" && h.1.split_whitespace().count() > 1).map(|h| h.1.as_str()).next().unwrap_or("")
    }

    /// he has just said something in the pill: his mouth goes along, as long as it takes to say it
    pub fn says(&self) -> Option<crate::mouth::Say> {
        match &self.now {
            Now::His(t) if self.open => {
                let at = self.said_at.elapsed().as_secs_f32();
                (at < crate::mouth::secs(t)).then(|| crate::mouth::of_text(t, at))
            }
            _ => None,
        }
    }

    /// something he wants to tell you (a reminder, a note he took)
    pub fn tell(&mut self, text: &str) {
        self.add_to(text);
    }
}

/// Your talk with Momo, kept between runs: `%APPDATA%\\MomoPet\\chat.json` (this computer only).
fn history_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("chat.json"))
}

pub fn load_history() -> Vec<(String, String)> {
    history_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Vec<(String, String)>>(&t).ok())
        .unwrap_or_default()
}

fn save_history(h: &[(String, String)]) {
    let Some(p) = history_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let keep = &h[h.len().saturating_sub(40)..];
    if let Ok(t) = serde_json::to_string(keep) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_come_with_their_answers() {
        assert_eq!(answers("Shall I? (yes / no / always)"), ["Yes", "No", "Always"]);
        assert_eq!(answers("J'y vais ? (oui / non)"), ["Oui", "Non"]);
        assert_eq!(answers("Which one?\n1. a\n2. b\n3. c"), ["1", "2", "3"]);
        assert!(answers("All good (for now)").is_empty() && answers("ok").is_empty());
        assert_eq!(bare("Shall I? (yes / no)"), "Shall I?");
        assert_eq!(bare("All good (for now)"), "All good (for now)");
    }

    /// With real windows, so alone: APPDATA and MOMO_HOME in a throw-away folder (HOME/Desktop/Mess
    /// with a file in it), then `cargo test the_whole_pill -- --ignored`.
    #[test]
    #[ignore]
    fn the_whole_pill() {
        use std::path::PathBuf;
        let home = PathBuf::from(std::env::var_os("MOMO_HOME").expect("a throw-away MOMO_HOME"));
        assert!(std::env::var("APPDATA").unwrap().contains("scratchpad"));
        let mut c = Chat::new();
        let at = (900.0, 700.0);
        let step = |c: &mut Chat| unsafe {
            for _ in 0..3 {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                c.follow(at, 180.0);
            }
        };
        let write = |c: &Chat, t: &str| unsafe {
            let _ = SetWindowTextW(c.input, &windows::core::HSTRING::from(t));
        };
        let mouse = |c: &Chat, m: u32, right: i32, up: i32| {
            let g = c.pill.as_ref().unwrap();
            let k = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
            let (x, y) = (g.w - (right as f32 * k) as i32, g.h - (up as f32 * k) as i32);
            unsafe { SendMessageW(g.window(), m, None, Some(LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as isize))) };
        };
        let his = |c: &Chat| if let Now::His(t) = &c.now { t.clone() } else { "-".into() };
        // a line half written stays, and does not hide what he says
        c.show(at, 180.0, false);
        write(&c, "half a li");
        step(&mut c);
        c.tell("\u{23F0} One");
        c.tell("\u{23F0} Two");
        step(&mut c);
        assert_eq!(his(&c), "\u{23F0} One\n\u{23F0} Two");
        write(&c, "half a lin");
        step(&mut c);
        assert!(c.now == Now::Yours && c.typed() == "half a lin");
        write(&c, "");
        // a question: it survives other news and a wiped answer
        c.now = Now::Yours;
        c.said_at = Instant::now() - Duration::from_secs(30);
        let q = crate::tasks::tidy_this(&home.join("Desktop").join("Mess"), false);
        c.tell(&q);
        c.tell("News");
        step(&mut c);
        assert!(his(&c).starts_with("News\n") && c.choices == ["Yes", "No"], "{}", his(&c));
        write(&c, "n");
        step(&mut c);
        assert!(c.now == Now::Yours);
        write(&c, "");
        step(&mut c);
        assert!(his(&c).starts_with("News\n"));
        // the microphone, on the taller pill: let go outside, and closed while it is on
        mouse(&c, WM_LBUTTONDOWN, 20, 58);
        step(&mut c);
        assert!(c.held && c.now == Now::Ears, "listens");
        mouse(&c, WM_LBUTTONUP, 20, 400);
        step(&mut c);
        assert!(!c.held && c.now == Now::Thinks, "stops");
        c.ready();
        step(&mut c);
        mouse(&c, WM_LBUTTONDOWN, 20, 58);
        step(&mut c);
        c.tell("No microphone here");
        mouse(&c, WM_LBUTTONUP, 20, 400);
        step(&mut c);
        assert!(!c.held && his(&c).contains("No microphone"), "{}", his(&c));
        mouse(&c, WM_LBUTTONDOWN, 20, 58);
        step(&mut c);
        assert!(c.held);
        c.vanish();
        assert!(!c.held && c.pill.is_none() && c.old.is_empty());
        // down on one thing and up on another is no click
        crate::care::drop_questions();
        c.show(at, 180.0, false);
        let q = crate::tasks::tidy_this(&home.join("Desktop").join("Mess"), false);
        c.tell(&q);
        step(&mut c);
        mouse(&c, WM_LBUTTONDOWN, 60, 24);
        mouse(&c, WM_LBUTTONUP, 280, 24);
        step(&mut c);
        assert_eq!(c.picked(), None);
        mouse(&c, WM_LBUTTONDOWN, 280, 24);
        mouse(&c, WM_LBUTTONUP, 280, 24);
        step(&mut c);
        assert_eq!(c.picked().as_deref(), Some("Yes"));
    }
}
