//! Momo's glass: the small cards he holds up next to him and the ring of choices around him.
//!
//! One see-through window per card, drawn by hand (no web page, no graphics card): what is
//! behind it is looked at once, softened, and shines through. It never takes the keyboard, and
//! it costs nothing while nobody touches it: it is only drawn again when something changes.

use crate::anim::Frame;
use crate::zuma::practice::View;
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How a small label at the end of a line is coloured.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Plain,
    Good,
    Bad,
}

/// What stands on a card, from top to bottom.
#[derive(Clone)]
pub enum Part {
    Title(String),
    /// small and quieter
    Note(String),
    /// a longer text; it scrolls when it is too long
    Text(String),
    /// name, what about it, a coloured label
    Row(String, String, String, Tone),
    /// a small line and what it says below it; clicked, it gives this name
    Fact(String, String, String),
    /// one of these is chosen: its name, the choices, which one
    Pick(&'static str, Vec<String>, usize),
    /// steps through what there is: its name, what it is, the chosen one, its colour
    Step(&'static str, String, String, Option<u32>),
    /// on or off
    Switch(&'static str, String, bool),
    /// what you can click: its name, what stands on it, whether it stands out
    Buttons(Vec<(&'static str, String, bool)>),
    /// two pictures side by side, with a line under each
    Pictures(Vec<(std::rc::Rc<Frame>, String)>),
    /// something is going on: what, a detail, how far (0..1; less than 0: no idea)
    Busy(String, String, f32),
    /// his practice table, live (`live`)
    Board(Option<Arc<View>>),
    /// what is counted, and one column a day: its name, its value
    Days(String, Vec<(String, f32)>),
}

/// One choice on the ring: its name, its sign (Segoe's icon letters), what it says.
#[derive(Clone)]
pub struct Choice {
    pub id: &'static str,
    pub icon: char,
    pub label: String,
    /// a switch: how it stands
    pub on: Option<bool>,
}

enum Face {
    Card(Vec<Part>),
    Ring(Vec<Choice>),
    /// a red clock, its digits
    Clock(String),
    /// his chat
    Pill(Pill),
}

/// The little pill you talk to him in: what you type, or what he says, in the same place.
#[derive(Clone, PartialEq, Default)]
pub struct Pill {
    pub words: String,
    /// your own line: where the marked part starts, where the text cursor is (letters)
    pub typing: Option<(usize, usize)>,
    /// the text cursor shows (it blinks)
    pub caret: bool,
    /// only a hint of what to do here
    pub quiet: bool,
    /// he is thinking: which of the three dots is up
    pub dots: Option<u8>,
    /// answers to click
    pub choices: Vec<String>,
    /// the round button at its end, and whether it is lit
    pub sign: char,
    pub lit: bool,
}

struct Spot {
    id: String,
    r: [f32; 4],
}

thread_local! {
    /// what the mouse did, for the window it did it to
    static MOUSE: RefCell<Vec<(isize, Did)>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy)]
enum Did {
    Move(i32, i32),
    Down(i32, i32),
    Click(i32, i32),
    Wheel(i32),
    Left,
    /// the mouse belongs to another window now
    Lost,
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || ((lp.0 & 0xffff) as i16 as i32, (lp.0 >> 16 & 0xffff) as i16 as i32);
    let did = |d| MOUSE.with(|q| q.borrow_mut().push((h.0 as isize, d)));
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            use windows::Win32::UI::Input::KeyboardAndMouse::*;
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            did(Did::Move(at().0, at().1));
            LRESULT(0)
        }
        // WM_MOUSELEAVE
        0x02A3 => {
            did(Did::Left);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(h);
            did(Did::Down(at().0, at().1));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            did(Did::Click(at().0, at().1));
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            did(Did::Lost);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            did(Did::Wheel((wp.0 >> 16) as i16 as i32));
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// A picture of what is behind, small and soft.
struct Behind {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

pub struct Glass {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    was: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
    at: (i32, i32),
    face: Face,
    spots: Vec<Spot>,
    hover: Option<String>,
    scroll: f32,
    /// how much of the text is out of sight
    hidden: f32,
    behind: Behind,
    dpi: f32,
    since: Instant,
    shown: f32,
    leaving: Option<Instant>,
    dirty: bool,
    px: Vec<u32>,
    /// the button is kept down on this
    pub pressed: Option<String>,
    /// where the mouse went down, and where it is, from the left
    pub from: f32,
    pub point: f32,
    /// where the practice table is on it
    board: Option<[f32; 4]>,
}

const CARD_W: f32 = 300.0;
const INK: [f32; 3] = [246.0, 244.0, 250.0];
const QUIET: [f32; 3] = [206.0, 202.0, 216.0];
/// Momo's fur
const FUR: [f32; 3] = [240.0, 134.0, 78.0];
const TEXT_MAX: f32 = 190.0;

impl Glass {
    /// A card with these on it; `at`: where its bottom middle goes (screen pixels).
    pub fn card(parts: Vec<Part>, at: (f32, f32)) -> Option<Glass> {
        Glass::new(Face::Card(parts), at)
    }

    /// Only to be read: the mouse goes through it to what is behind.
    pub fn let_through(&self) {
        unsafe { SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize) };
    }

    /// The ring of choices; `at`: its middle.
    pub fn ring(all: Vec<Choice>, at: (f32, f32)) -> Option<Glass> {
        Glass::new(Face::Ring(all), at)
    }

    /// A clock with red digits, standing on its bottom middle.
    pub fn clock(digits: &str, at: (f32, f32)) -> Option<Glass> {
        Glass::new(Face::Clock(digits.into()), at)
    }

    /// His chat; `at`: its top left corner.
    pub fn pill(p: Pill, at: (i32, i32)) -> Option<Glass> {
        Glass::new(Face::Pill(p), (at.0 as f32, at.1 as f32))
    }

    /// Other words in his chat, or another place (what is behind it is not looked at again:
    /// it is too light to tell).
    pub fn say(&mut self, p: Pill, at: (i32, i32)) {
        let same = matches!(&self.face, Face::Pill(q) if *q == p);
        let (w, h) = if same { (self.w, self.h) } else { size(&Face::Pill(p.clone()), self.dpi) };
        if (w, h) != (self.w, self.h) {
            if let Some((dc, dib, was, bits)) = unsafe { surface(w, h) } {
                self.free();
                (self.dc, self.dib, self.was, self.bits) = (dc, dib, was, bits);
                (self.w, self.h) = (w, h);
                self.dirty = true;
            }
        }
        if !same {
            if !matches!(&self.face, Face::Pill(q) if q.words == p.words) {
                self.scroll = 0.0;
            }
            self.face = Face::Pill(p);
            self.dirty = true;
        }
        if at != self.at {
            self.at = at;
            if !self.dirty {
                self.put((self.shown * 255.0) as u8);
            }
        }
    }

    pub fn window(&self) -> HWND {
        self.hwnd
    }

    pub fn shows(&self, p: &Pill) -> bool {
        matches!(&self.face, Face::Pill(q) if q == p)
    }

    /// More text than fits.
    pub fn long(&self) -> bool {
        self.hidden > 0.0
    }

    /// Up (more than 0) or down in a long text.
    pub fn wheel(&mut self, n: f32) {
        let s = (self.scroll - n * 42.0 * self.dpi).clamp(0.0, self.hidden);
        if s != self.scroll {
            self.scroll = s;
            self.dirty = true;
        }
    }

    /// The letter of your line at this place.
    pub fn letter(&self, at: f32) -> usize {
        let Face::Pill(q) = &self.face else { return 0 };
        let n = q.words.chars().count();
        let x = at - PILL_L * self.dpi + self.slid(q);
        (0..n).find(|i| (upto(&q.words, *i, self.dpi) + upto(&q.words, i + 1, self.dpi)) / 2.0 > x).unwrap_or(n)
    }

    /// How far a long line of yours has moved to the left.
    fn slid(&self, q: &Pill) -> f32 {
        let room = self.w as f32 - (PILL_L + PILL_R) * self.dpi;
        q.typing.map_or(0.0, |t| (upto(&q.words, t.1, self.dpi) - room).max(0.0))
    }

    pub fn digits(&mut self, d: &str) {
        self.face = Face::Clock(d.into());
        self.dirty = true;
    }

    /// Left, top, width, height on the screen.
    pub fn rect(&self) -> (f32, f32, f32, f32) {
        (self.at.0 as f32, self.at.1 as f32, self.w as f32, self.h as f32)
    }

    fn new(face: Face, at: (f32, f32)) -> Option<Glass> {
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
        let (w, h) = size(&face, dpi);
        let (x, y) = match face {
            Face::Card(_) | Face::Clock(_) => (at.0 as i32 - w / 2, at.1 as i32 - h),
            Face::Ring(_) => (at.0 as i32 - w / 2, at.1 as i32 - h / 2),
            Face::Pill(_) => (at.0 as i32, at.1 as i32),
        };
        let (x, y) = inside(x, y, w, h);
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            let class = w!("MomoGlass");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
            let behind = look(x, y, w, h);
            let ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(ex, class, w!("Momo"), WS_POPUP, x, y, w, h, None, None, Some(inst), None).ok()?;
            let (dc, dib, was, bits) = surface(w, h)?;
            let mut g = Glass { hwnd, dc, dib, was, bits, w, h, at: (x, y), face, spots: vec![], hover: None, scroll: 0.0, hidden: 0.0, behind, dpi, since: Instant::now(), shown: 0.0, leaving: None, dirty: true, px: vec![], pressed: None, from: 0.0, point: 0.0, board: None };
            g.paint();
            g.put(0);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(g)
        }
    }

    /// Other things on the same card (it grows upwards).
    pub fn set(&mut self, parts: Vec<Part>) {
        self.face = Face::Card(parts);
        let (w, h) = size(&self.face, self.dpi);
        if (w, h) != (self.w, self.h) {
            let (x, y) = inside(self.at.0 + (self.w - w) / 2, self.at.1 + self.h - h, w, h);
            unsafe {
                if let Some((dc, dib, was, bits)) = surface(w, h) {
                    self.free();
                    (self.dc, self.dib, self.was, self.bits) = (dc, dib, was, bits);
                    // (it would see itself: away for that moment)
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    let _ = windows::Win32::Graphics::Dwm::DwmFlush();
                    self.behind = look(x, y, w, h);
                    (self.w, self.h, self.at) = (w, h, (x, y));
                    self.paint();
                    self.put(255);
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }
        self.scroll = 0.0;
        self.dirty = true;
    }

    /// The practice table moves on: only that part is drawn again.
    pub fn live(&mut self, v: Arc<View>) {
        if let Face::Card(all) = &mut self.face {
            for x in all {
                if let Part::Board(b) = x {
                    *b = Some(v.clone());
                }
            }
        }
        let Some(r) = self.board.filter(|_| !self.dirty) else { return };
        let (x0, y0) = (r[0].floor(), r[1].floor());
        let mut p = Paint { w: (r[2] - x0).ceil() as usize, h: (r[3] - y0).ceil() as usize, px: vec![], k: self.dpi };
        p.px = vec![[0.0; 4]; p.w * p.h];
        p.board([r[0] - x0, r[1] - y0, r[2] - x0, r[3] - y0], Some(&v));
        for y in 0..p.h {
            for x in 0..p.w {
                let c = p.px[y * p.w + x];
                let i = (y + y0 as usize) * self.w as usize + x + x0 as usize;
                // (its round corners stay as they are)
                if c[3] > 0.99 && i < self.px.len() {
                    let f = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u32;
                    self.px[i] = 0xff00_0000 | f(c[0]) << 16 | f(c[1]) << 8 | f(c[2]);
                }
            }
        }
        unsafe { std::ptr::copy_nonoverlapping(self.px.as_ptr(), self.bits, self.px.len()) };
        self.put((self.shown * 255.0) as u8);
    }

    /// The same card with newer words on it.
    pub fn renew(&mut self, parts: Vec<Part>) {
        if size(&Face::Card(parts.clone()), self.dpi) == (self.w, self.h) {
            self.face = Face::Card(parts);
            self.dirty = true;
        } else {
            self.set(parts);
        }
    }

    /// How far a "busy" line is, without touching the rest.
    pub fn progress(&mut self, p: f32) {
        if let Face::Card(v) = &mut self.face {
            for x in v {
                if let Part::Busy(_, _, q) = x {
                    if (*q - p).abs() > 0.004 {
                        *q = p;
                        self.dirty = true;
                    }
                }
            }
        }
    }

    /// Which one of a "pick" is chosen, or whether a switch is on (1).
    pub fn value(&self, name: &str) -> usize {
        let Face::Card(v) = &self.face else { return 0 };
        v.iter()
            .find_map(|p| match p {
                Part::Pick(n, _, i) if *n == name => Some(*i),
                Part::Switch(n, _, on) if *n == name => Some(*on as usize),
                _ => None,
            })
            .unwrap_or(0)
    }

    /// It fades away; drop it when `gone()`.
    pub fn leave(&mut self) {
        self.leaving.get_or_insert_with(Instant::now);
    }

    /// This place on the screen is on it.
    pub fn on(&self, x: i32, y: i32) -> bool {
        self.spot(x - self.at.0, y - self.at.1).is_some()
    }

    pub fn gone(&self) -> bool {
        self.leaving.is_some_and(|t| t.elapsed().as_secs_f32() > 0.14)
    }

    /// Every frame. What you clicked, once.
    pub fn tick(&mut self) -> Option<String> {
        let mine: Vec<Did> = MOUSE.with(|q| {
            let mut q = q.borrow_mut();
            let me = self.hwnd.0 as isize;
            let v = q.iter().filter(|x| x.0 == me).map(|x| x.1).collect();
            q.retain(|x| x.0 != me);
            v
        });
        let mut out = None;
        for d in mine {
            match d {
                Did::Move(x, y) => {
                    if self.pressed.is_some() {
                        self.point = x as f32;
                    }
                    self.over(self.spot(x, y))
                }
                Did::Left => self.over(None),
                Did::Wheel(n) => self.wheel(n as f32 / 120.0),
                Did::Lost => self.pressed = None,
                Did::Down(x, y) => {
                    self.pressed = self.spot(x, y);
                    (self.from, self.point) = (x as f32, x as f32);
                }
                Did::Click(x, y) if self.leaving.is_none() => {
                    let down = self.pressed.take();
                    self.point = x as f32;
                    // (a click starts and ends on the same thing)
                    if let Some(id) = self.spot(x, y).filter(|i| down.as_ref() == Some(i)) {
                        out = self.clicked(id).or(out);
                    }
                }
                _ => {}
            }
        }
        let show = match self.leaving {
            Some(t) => 1.0 - t.elapsed().as_secs_f32() / 0.14,
            None => self.since.elapsed().as_secs_f32() / 0.16,
        }
        .clamp(0.0, 1.0);
        // (a spinning ring keeps turning)
        let spins = matches!(&self.face, Face::Card(v) if v.iter().any(|p| matches!(p, Part::Busy(_, _, q) if *q < 0.0)));
        if self.dirty || spins || show != self.shown {
            if self.dirty || spins {
                self.dirty = false;
                self.paint();
            }
            self.shown = show;
            let e = show * show * (3.0 - 2.0 * show);
            self.put((e * 255.0) as u8);
        }
        out
    }

    fn over(&mut self, id: Option<String>) {
        if self.hover != id {
            self.hover = id;
            self.dirty = true;
        }
        if let Some(h) = &self.hover {
            unsafe {
                let _ = SetCursor(LoadCursorW(None, if h == "body" { IDC_IBEAM } else { IDC_HAND }).ok());
            }
        }
    }

    fn clicked(&mut self, id: String) -> Option<String> {
        self.dirty = true;
        if let Face::Card(v) = &mut self.face {
            for p in v {
                match p {
                    Part::Switch(n, _, on) if *n == id => {
                        *on = !*on;
                        return Some(id);
                    }
                    Part::Pick(n, all, i) => {
                        if let Some(k) = id.strip_prefix(*n).and_then(|x| x.strip_prefix('#')).and_then(|x| x.parse::<usize>().ok()).filter(|k| *k < all.len()) {
                            *i = k;
                            return Some(n.to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(id)
    }

    fn spot(&self, x: i32, y: i32) -> Option<String> {
        let (x, y) = (x as f32, y as f32);
        if let Face::Ring(all) = &self.face {
            let (cx, cy) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
            let i = sector((x - cx) / self.dpi, (y - cy) / self.dpi, all.len())?;
            return Some(all[i].id.into());
        }
        if let Face::Clock(_) = &self.face {
            return Some("clock".into());
        }
        let on = self.spots.iter().find(|s| x >= s.r[0] && x < s.r[2] && y >= s.r[1] && y < s.r[3]).map(|s| s.id.clone());
        let mine = matches!(self.face, Face::Pill(_)) && x >= 0.0 && y >= 0.0 && x < self.w as f32 && y < self.h as f32;
        on.or_else(|| mine.then(|| "body".into()))
    }

    fn put(&self, alpha: u8) {
        unsafe {
            let pos = POINT { x: self.at.0, y: self.at.1 };
            let size = SIZE { cx: self.w, cy: self.h };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&pos), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    /// The card as a picture (for looking at it without a screen).
    pub fn picture(&self) -> (usize, usize, Vec<u32>) {
        (self.w as usize, self.h as usize, self.px.clone())
    }

    fn free(&mut self) {
        unsafe {
            SelectObject(self.dc, self.was);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.dc);
        }
    }

    // ------------------------------------------------------------ drawing

    fn paint(&mut self) {
        let mut p = Paint { w: self.w as usize, h: self.h as usize, px: vec![[0.0; 4]; (self.w * self.h) as usize], k: self.dpi };
        self.spots.clear();
        match &self.face {
            Face::Card(_) => self.paint_card(&mut p),
            Face::Ring(_) => self.paint_ring(&mut p),
            Face::Clock(_) => self.paint_clock(&mut p),
            Face::Pill(_) => self.paint_pill(&mut p),
        }
        self.px = p
            .px
            .iter()
            .map(|c| {
                let a = c[3].clamp(0.0, 1.0);
                let f = |v: f32| (v * a + 0.5).clamp(0.0, 255.0) as u32;
                ((a * 255.0 + 0.5) as u32) << 24 | f(c[0]) << 16 | f(c[1]) << 8 | f(c[2])
            })
            .collect();
        unsafe { std::ptr::copy_nonoverlapping(self.px.as_ptr(), self.bits, self.px.len()) };
    }

    /// The glass itself: softened light from behind, darkened, with a bright upper edge.
    fn pane(&self, p: &mut Paint, inside: &dyn Fn(f32, f32) -> f32, lit: &dyn Fn(f32, f32) -> f32) {
        for y in 0..p.h {
            for x in 0..p.w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = inside(fx, fy);
                if d > 0.5 {
                    continue;
                }
                let cover = (0.5 - d).clamp(0.0, 1.0);
                let b = self.behind.at(fx / p.w as f32, fy / p.h as f32);
                let grey = b[0] * 0.3 + b[1] * 0.59 + b[2] * 0.11;
                let hot = lit(fx, fy);
                let mut c = [0.0; 3];
                for i in 0..3 {
                    // (a little more colour, as glass does; dark enough to read on)
                    let v = grey + (b[i] - grey) * 1.35;
                    c[i] = (v * 0.4 + [17.0, 14.0, 26.0][i]).clamp(0.0, 86.0) + hot * 24.0;
                }
                // the rim: light caught by the edge, strongest at the top
                let edge = (1.0 - (d + 1.3 * p.k).abs() / (1.1 * p.k)).clamp(0.0, 1.0);
                let up = 1.0 - fy / p.h as f32;
                let rim = edge * (0.16 + 0.42 * up * up);
                for v in &mut c {
                    *v += (255.0 - *v) * rim;
                }
                p.px[y * p.w + x] = [c[0], c[1], c[2], cover];
            }
        }
    }

    fn paint_ring(&mut self, p: &mut Paint) {
        let Face::Ring(all) = &self.face else { return };
        let all = all.clone();
        let (k, n) = (self.dpi, all.len());
        let g = grown(n);
        let (cx, cy) = (p.w as f32 / 2.0, p.h as f32 / 2.0);
        let hot = self.hover.as_ref().and_then(|h| all.iter().position(|c| c.id == *h));
        self.pane(p, &|x, y| band((x - cx) / k, (y - cy) / k, n) * k, &|x, y| if hot.is_some() && sector((x - cx) / k, (y - cy) / k, n) == hot { 1.0 } else { 0.0 });
        for (i, c) in all.iter().enumerate() {
            let a = middle(i, n);
            let (x, y) = (cx + a.sin() * MID * g * k, cy - a.cos() * MID * g * k);
            // a thin line between two of them
            if i > 0 {
                let b = (middle(i - 1, n) + a) / 2.0;
                for t in 0..((((OUT - IN) * g - 16.0) * k) as i32) {
                    let r = (IN * g + 8.0) * k + t as f32;
                    p.dot(cx + b.sin() * r, cy - b.cos() * r, [255.0; 3], 0.16);
                }
            }
            let ink = if hot == Some(i) { [255.0; 3] } else { INK };
            // (a switch that is off is dim; one that is on has a small light)
            let a = if c.on == Some(false) { 0.5 } else { 1.0 };
            p.words(&c.icon.to_string(), Font::Icon, 19.0, [x - 30.0 * k, y - 22.0 * k, x + 30.0 * k, y + 2.0 * k], ink, a, 1);
            p.words(&c.label, Font::Small, 11.0, [x - 38.0 * k, y + 2.0 * k, x + 38.0 * k, y + 32.0 * k], ink, a, 1);
            if c.on == Some(true) {
                let (x, y) = (x + 15.0 * k, y - 20.0 * k);
                p.fill([x - 3.5 * k, y - 3.5 * k, x + 3.5 * k, y + 3.5 * k], 3.5 * k, FUR, 1.0);
            }
        }
    }

    /// Light glass, with dark letters: one line, or as many as he needs.
    fn paint_pill(&mut self, p: &mut Paint) {
        let Face::Pill(q) = &self.face else { return };
        let q = q.clone();
        self.hidden = 0.0;
        let k = self.dpi;
        let (w, h) = (p.w as f32, p.h as f32);
        for y in 0..p.h {
            for x in 0..p.w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = rounded(fx, fy, [0.0, 0.0, w, h], PILL_H / 2.0 * k);
                if d > 0.5 {
                    continue;
                }
                let b = self.behind.at(fx / w, fy / h);
                let up = 1.0 - fy / h;
                let rim = (1.0 - (d + 1.2 * k).abs() / (1.1 * k)).clamp(0.0, 1.0) * (0.35 + 0.65 * up);
                let c: [f32; 3] = std::array::from_fn(|i| {
                    let v = b[i] * 0.22 + [193.0, 191.0, 199.0][i] + up * 6.0;
                    (v + (255.0 - v) * rim).min(255.0)
                });
                p.px[y * p.w + x] = [c[0], c[1], c[2], (0.5 - d).clamp(0.0, 1.0)];
            }
        }
        let (l, r) = (PILL_L * k, w - PILL_R * k);
        let row = if q.choices.is_empty() { 0.0 } else { 38.0 * k };
        let foot = h - row;
        if let Some(up) = q.dots {
            for i in 0..3u8 {
                let (cx, cy) = (l + (5.0 + 13.0 * i as f32) * k, foot / 2.0 - if i == up { 3.0 * k } else { 0.0 });
                p.fill([cx - 3.2 * k, cy - 3.2 * k, cx + 3.2 * k, cy + 3.2 * k], 3.2 * k, if i == up { FUR } else { DARK }, if i == up { 1.0 } else { 0.4 });
            }
            p.words(&q.words, Font::Small, 12.0, [l + 46.0 * k, 0.0, r, foot], DARK, 0.7, 3);
        } else if let Some((from, to)) = q.typing {
            let off = self.slid(&q);
            let x = |n: usize| l + upto(&q.words, n, k) - off;
            let mid = foot / 2.0;
            if from != to {
                p.fill([x(from.min(to)).max(l), mid - 10.0 * k, x(from.max(to)).min(r), mid + 10.0 * k], 3.0 * k, FUR, 0.35);
            }
            if !q.words.is_empty() {
                let long = upto(&q.words, usize::MAX, k) + 8.0 * k;
                let (lw, _, px) = letters(&q.words, Font::Plain, PILL_T * k, long as i32, foot as i32, 3);
                for (i, v) in px.iter().enumerate().filter(|v| *v.1 > 0) {
                    let xx = l - off + (i as i32 % lw) as f32;
                    if xx >= l - 1.0 && xx < r {
                        p.mix(xx as i32, i as i32 / lw, DARK, *v as f32 / 255.0);
                    }
                }
            }
            if q.caret {
                let c = x(to).round();
                p.fill([c, mid - 9.0 * k, c + (1.4 * k).max(1.0), mid + 9.0 * k], 0.0, FUR, 1.0);
            }
        } else {
            let full = measure(&q.words, Font::Plain, PILL_T, r - l, k);
            let pad = 9.0 * k;
            self.hidden = (full - (foot - pad * 2.0)).max(0.0);
            let top = if self.hidden > 0.0 { pad - self.scroll.min(self.hidden) } else { (foot - full) / 2.0 };
            // (hints stay behind the text cursor)
            p.words_in(&q.words, Font::Plain, PILL_T, [l + if q.caret { 4.0 * k } else { 0.0 }, top, r + 2.0, top + full + 3.0 * k], [pad - 2.0 * k, foot - pad + 4.0 * k], DARK, if q.quiet { 0.6 } else { 1.0 }, 0);
            if q.caret {
                p.fill([l, foot / 2.0 - 9.0 * k, l + (1.4 * k).max(1.0), foot / 2.0 + 9.0 * k], 0.0, FUR, 1.0);
            }
            if self.hidden > 0.0 {
                let high = foot - 28.0 * k;
                let long = high * high / (high + self.hidden);
                let y = 14.0 * k + (high - long) * self.scroll / self.hidden;
                p.fill([w - 6.0 * k, y, w - 3.0 * k, y + long], 1.5 * k, DARK, 0.35);
            }
        }
        // the round button
        let (cx, cy, rad) = (w - 20.0 * k, foot - 20.0 * k, 14.0 * k);
        let a = [cx - rad, cy - rad, cx + rad, cy + rad];
        let on = self.hover.as_deref() == Some("sign");
        if q.lit {
            p.fill(a, rad, if on { [250.0, 152.0, 98.0] } else { FUR }, 1.0);
        } else {
            p.fill(a, rad, DARK, if on { 0.2 } else { 0.1 });
        }
        p.words(&q.sign.to_string(), Font::Icon, 13.0, a, DARK, 1.0, 1);
        self.spots.push(Spot { id: "sign".into(), r: a });
        let n = q.choices.len().max(1) as f32;
        let (l, r) = (12.0 * k, w - 12.0 * k);
        let one = (r - l - 8.0 * k * (n - 1.0)) / n;
        for (i, t) in q.choices.iter().enumerate() {
            let x = l + (one + 8.0 * k) * i as f32;
            let a = [x, foot, x + one, foot + 28.0 * k];
            let id = format!("c{i}");
            let on = self.hover.as_deref() == Some(&id);
            if i == 0 && matches!(t.as_str(), "Yes" | "Oui") {
                p.fill(a, 14.0 * k, if on { [250.0, 152.0, 98.0] } else { FUR }, 1.0);
            } else {
                p.fill(a, 14.0 * k, DARK, if on { 0.2 } else { 0.1 });
            }
            p.words(t, Font::Bold, 13.0, a, DARK, 1.0, 1);
            self.spots.push(Spot { id, r: a });
        }
    }

    /// Red digits behind dark glass, as on an old alarm clock.
    fn paint_clock(&mut self, p: &mut Paint) {
        let Face::Clock(d) = &self.face else { return };
        let (w, h, k) = (p.w as f32, p.h as f32, self.dpi);
        p.fill([0.0, 0.0, w, h], 13.0 * k, [46.0, 42.0, 50.0], 1.0);
        p.fill([1.5 * k, 1.5 * k, w - 1.5 * k, h * 0.5], 11.0 * k, [255.0; 3], 0.07);
        p.fill([5.0 * k, 5.0 * k, w - 5.0 * k, h - 5.0 * k], 9.0 * k, [14.0, 8.0, 10.0], 1.0);
        let long = d.len() > 5;
        let (dw, dh, t) = if long { (15.0 * k, 28.0 * k, 3.2 * k) } else { (21.0 * k, 34.0 * k, 4.2 * k) };
        let (gap, dots) = (6.0 * k, 8.0 * k);
        let full: f32 = d.chars().map(|c| if c == ':' { dots } else { dw }).sum::<f32>() + gap * (d.chars().count().max(1) - 1) as f32;
        let (mut x, y) = ((w - full) / 2.0, (h - dh) / 2.0);
        let red = if self.hover.is_some() { [255.0, 104.0, 90.0] } else { [255.0, 62.0, 52.0] };
        let bar = |p: &mut Paint, r: [f32; 4], on: bool| {
            if on {
                let g = 3.0 * k;
                p.fill([r[0] - g, r[1] - g, r[2] + g, r[3] + g], g + t / 2.0, red, 0.13);
                p.fill(r, t / 2.0, red, 1.0);
            } else {
                p.fill(r, t / 2.0, red, 0.06);
            }
        };
        for c in d.chars() {
            if c == ':' {
                for f in [0.3, 0.7] {
                    let cy = y + dh * f;
                    bar(p, [x + dots / 2.0 - t / 2.0, cy - t / 2.0, x + dots / 2.0 + t / 2.0, cy + t / 2.0], true);
                }
                x += dots + gap;
                continue;
            }
            // top, upper left, upper right, middle, lower left, lower right, bottom
            let on = match c {
                '0' => 0b1110111,
                '1' => 0b0010010,
                '2' => 0b1011101,
                '3' => 0b1011011,
                '4' => 0b0111010,
                '5' => 0b1101011,
                '6' => 0b1101111,
                '7' => 0b1010010,
                '8' => 0b1111111,
                '9' => 0b1111011,
                _ => 0,
            };
            let (m, e) = (y + dh / 2.0, t * 0.25);
            let bars = [
                [x + t * 0.7, y, x + dw - t * 0.7, y + t],
                [x, y + t * 0.7, x + t, m - e],
                [x + dw - t, y + t * 0.7, x + dw, m - e],
                [x + t * 0.7, m - t / 2.0, x + dw - t * 0.7, m + t / 2.0],
                [x, m + e, x + t, y + dh - t * 0.7],
                [x + dw - t, m + e, x + dw, y + dh - t * 0.7],
                [x + t * 0.7, y + dh - t, x + dw - t * 0.7, y + dh],
            ];
            for (i, r) in bars.into_iter().enumerate() {
                bar(p, r, on >> (6 - i) & 1 == 1);
            }
            x += dw + gap;
        }
    }

    fn paint_card(&mut self, p: &mut Paint) {
        let Face::Card(parts) = &self.face else { return };
        let parts = parts.clone();
        let k = self.dpi;
        let (w, h) = (p.w as f32, p.h as f32);
        self.pane(p, &|x, y| rounded(x, y, [0.0, 0.0, w, h], 18.0 * k), &|_, _| 0.0);
        let (l, r) = (PAD * k, w - PAD * k);
        let mut y = PAD * k;
        for part in &parts {
            let high = height(part, k);
            let area = [l, y, r, y + high];
            let hover = |id: &str| self.hover.as_deref() == Some(id);
            match part {
                Part::Title(t) => p.words(t, Font::Bold, 15.0, area, INK, 1.0, 0),
                Part::Note(t) => p.words(t, Font::Small, 12.0, area, QUIET, 1.0, 0),
                Part::Text(t) => {
                    p.fill(area, 10.0 * k, [255.0; 3], 0.07);
                    let full = measure(t, Font::Plain, 13.0, r - l - 20.0 * k, k);
                    self.hidden = (full + 16.0 * k - high).max(0.0);
                    let top = y + 8.0 * k - self.scroll.min(self.hidden);
                    p.words_in(t, Font::Plain, 13.0, [l + 10.0 * k, top, r - 10.0 * k, top + full + 4.0 * k], [y + 4.0 * k, y + high - 4.0 * k], INK, 1.0, 0);
                    if self.hidden > 0.0 {
                        // how far down you are
                        let long = high * high / (high + self.hidden);
                        let from = y + (high - long) * self.scroll / self.hidden;
                        p.fill([r - 5.0 * k, from + 3.0 * k, r - 2.0 * k, from + long - 3.0 * k], 1.5 * k, [255.0; 3], 0.4);
                    }
                }
                Part::Row(a, b, chip, tone) => {
                    let cw = if chip.is_empty() { 0.0 } else { wide(chip, Font::Bold, 12.0, k) + 16.0 * k };
                    let bw = if b.is_empty() { 0.0 } else { (wide(b, Font::Small, 12.0, k) + 10.0 * k).min((r - l - cw - wide(a, Font::Bold, 13.0, k) - 14.0 * k).max((r - l) * 0.35)) };
                    p.words(a, Font::Bold, 13.0, [l, y, r - cw - bw - 8.0 * k, y + high], INK, 1.0, 3);
                    p.words(b, Font::Small, 12.0, [r - cw - bw, y, r - cw - 6.0 * k, y + high], QUIET, 1.0, 3);
                    if cw > 0.0 {
                        let (c, ink) = match tone {
                            Tone::Good => ([72.0, 190.0, 128.0], [196.0, 255.0, 220.0]),
                            Tone::Bad => ([226.0, 84.0, 96.0], [255.0, 208.0, 212.0]),
                            Tone::Plain => ([255.0; 3], INK),
                        };
                        let a = if *tone == Tone::Plain { 0.13 } else { 0.28 };
                        p.fill([r - cw, y + 3.0 * k, r, y + high - 3.0 * k], 7.0 * k, c, a);
                        p.words(chip, Font::Bold, 12.0, [r - cw, y, r, y + high], ink, 1.0, 1);
                    }
                }
                Part::Fact(id, a, b) => {
                    if hover(id) {
                        p.fill([l - 6.0 * k, y - 3.0 * k, r + 6.0 * k, y + high + 3.0 * k], 8.0 * k, [255.0; 3], 0.04);
                    }
                    let mid = y + measure(a, Font::Small, 12.0, r - l, k);
                    p.words(a, Font::Small, 12.0, [l, y, r, mid], QUIET, 1.0, 0);
                    p.words(b, Font::Bold, 13.0, [l, mid, r, y + high + 2.0 * k], INK, 1.0, 0);
                    self.spots.push(Spot { id: id.clone(), r: area });
                }
                Part::Pick(name, all, chosen) => {
                    p.fill(area, 9.0 * k, [255.0; 3], 0.08);
                    let one = (r - l) / all.len().max(1) as f32;
                    for (i, t) in all.iter().enumerate() {
                        let a = [l + one * i as f32, y, l + one * (i + 1) as f32, y + high];
                        let id = format!("{name}#{i}");
                        if i == *chosen {
                            p.fill([a[0] + 2.0 * k, a[1] + 2.0 * k, a[2] - 2.0 * k, a[3] - 2.0 * k], 7.0 * k, [255.0; 3], 0.12);
                        } else if hover(&id) {
                            p.fill([a[0] + 2.0 * k, a[1] + 2.0 * k, a[2] - 2.0 * k, a[3] - 2.0 * k], 7.0 * k, [255.0; 3], 0.09);
                        }
                        p.words(t, if i == *chosen { Font::Bold } else { Font::Small }, 12.0, a, INK, 1.0, 1);
                        self.spots.push(Spot { id, r: a });
                    }
                }
                Part::Step(name, t, v, dot) => {
                    p.words(t, Font::Plain, 13.0, [l, y, l + 112.0 * k, y + high], INK, 1.0, 3);
                    let x = l + 116.0 * k;
                    p.fill([x, y, r, y + high], 8.0 * k, [255.0; 3], 0.08);
                    let b = 28.0 * k;
                    for (id, sign, a) in [(format!("{name}#-"), "\u{E76B}", [x, y, x + b, y + high]), (format!("{name}#+"), "\u{E76C}", [r - b, y, r, y + high])] {
                        if hover(&id) {
                            p.fill([a[0] + 2.0 * k, a[1] + 2.0 * k, a[2] - 2.0 * k, a[3] - 2.0 * k], 6.0 * k, [255.0; 3], 0.14);
                        }
                        p.words(sign, Font::Icon, 10.0, a, INK, 1.0, 1);
                        self.spots.push(Spot { id, r: a });
                    }
                    let mut from = x + b;
                    if let Some(c) = dot {
                        let (d, m) = (12.0 * k, y + high / 2.0);
                        // (a pale rim, so that black shows on the dark glass)
                        p.fill([from + 3.0 * k, m - d / 2.0 - k, from + 5.0 * k + d, m + d / 2.0 + k], d, [255.0; 3], 0.55);
                        p.fill([from + 4.0 * k, m - d / 2.0, from + 4.0 * k + d, m + d / 2.0], d / 2.0, [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32], 1.0);
                        from += d + 6.0 * k;
                    }
                    p.words(v, Font::Bold, 12.0, [from, y, r - b, y + high], INK, 1.0, 1);
                }
                Part::Switch(name, t, on) => {
                    p.words(t, Font::Plain, 13.0, [l, y, r - 46.0 * k, y + high], INK, 1.0, 3);
                    let (tw, th) = (36.0 * k, 20.0 * k);
                    let ty = y + (high - th) / 2.0;
                    let a = [r - tw, ty, r, ty + th];
                    if *on {
                        p.fill(a, th / 2.0, FUR, 1.0);
                    } else {
                        p.fill(a, th / 2.0, [255.0; 3], if hover(name) { 0.26 } else { 0.18 });
                    }
                    let kx = if *on { r - th + 2.0 * k } else { r - tw + 2.0 * k };
                    p.fill([kx, ty + 2.0 * k, kx + th - 4.0 * k, ty + th - 2.0 * k], th / 2.0, [255.0; 3], 1.0);
                    self.spots.push(Spot { id: name.to_string(), r: area });
                }
                Part::Buttons(all) => {
                    let gap = 8.0 * k;
                    let one = (r - l - gap * (all.len().max(1) - 1) as f32) / all.len().max(1) as f32;
                    for (i, (id, t, main)) in all.iter().enumerate() {
                        let x = l + (one + gap) * i as f32;
                        let a = [x, y, x + one, y + high];
                        let on = hover(id);
                        if *main {
                            p.fill(a, 10.0 * k, if on { [250.0, 152.0, 98.0] } else { FUR }, 1.0);
                        } else {
                            p.fill(a, 10.0 * k, [255.0; 3], if on { 0.17 } else { 0.1 });
                        }
                        p.words(t, Font::Bold, 13.0, a, if *main { [36.0, 20.0, 14.0] } else { INK }, 1.0, 1);
                        self.spots.push(Spot { id: id.to_string(), r: a });
                    }
                }
                Part::Pictures(all) => {
                    let gap = 10.0 * k;
                    let one = (r - l - gap * (all.len().max(1) - 1) as f32) / all.len().max(1) as f32;
                    for (i, (f, t)) in all.iter().enumerate() {
                        let x = l + (one + gap) * i as f32;
                        let line = 22.0 * k;
                        p.picture(f, [x, y, x + one, y + high - line], 9.0 * k);
                        p.words(t, Font::Bold, 13.0, [x, y + high - line, x + one, y + high], if i > 0 { [255.0, 190.0, 150.0] } else { QUIET }, 1.0, 1);
                    }
                }
                Part::Board(v) => {
                    p.board(area, v.as_deref());
                    self.board = Some(area);
                }
                Part::Days(t, all) => {
                    let line = 18.0 * k;
                    p.words(t, Font::Small, 12.0, [l, y, r, y + line], QUIET, 1.0, 3);
                    let (top, foot) = (y + line * 2.0 + 4.0 * k, y + high - line);
                    p.fill([l, foot, r, foot + k.max(1.0)], 0.0, [255.0; 3], 0.18);
                    let most = all.iter().map(|d| d.1).fold(0.1, f32::max);
                    let slot = (r - l) / all.len().max(7) as f32;
                    // (the one under the mouse, else the last one, says its number)
                    let said = (0..all.len()).find(|i| hover(&format!("day#{i}"))).or(all.len().checked_sub(1));
                    for (i, (name, v)) in all.iter().enumerate() {
                        let x = l + slot * i as f32;
                        let wide_ = (slot - 4.0 * k).min(24.0 * k);
                        let (a, b) = (x + (slot - wide_) / 2.0, x + (slot + wide_) / 2.0);
                        let up = foot - (foot - top) * (v / most);
                        let ink = if said == Some(i) { FUR } else { FUR.map(|c| c * 0.62 + 11.0) };
                        // round at the top, square on the line
                        p.fill([a, up, b, foot], 4.0 * k, ink, 1.0);
                        p.fill([a, (foot - 4.0 * k).max(up + 4.0 * k), b, foot], 0.0, ink, 1.0);
                        if said == Some(i) {
                            p.words(&if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") }, Font::Bold, 12.0, [x - slot, up - line, x + slot * 2.0, up], INK, 1.0, 1);
                            let half = 30.0 * k;
                            let mid = (x + slot / 2.0).clamp(l + half, r - half);
                            p.words(name, Font::Small, 12.0, [mid - half, foot + 2.0 * k, mid + half, y + high], QUIET, 1.0, 1);
                        }
                        self.spots.push(Spot { id: format!("day#{i}"), r: [x, top - line, x + slot, y + high] });
                    }
                }
                Part::Busy(t, d, q) => {
                    let c = (l + 13.0 * k, y + high / 2.0);
                    let rad = 10.0 * k;
                    let turn = self.since.elapsed().as_secs_f32() * 4.2;
                    let done = *q >= 1.0;
                    for yy in (c.1 - 14.0 * k) as i32..(c.1 + 14.0 * k) as i32 {
                        for xx in (c.0 - 14.0 * k) as i32..(c.0 + 14.0 * k) as i32 {
                            let (dx, dy) = (xx as f32 + 0.5 - c.0, yy as f32 + 0.5 - c.1);
                            let line = (1.5 * k + 0.5 - ((dx * dx + dy * dy).sqrt() - rad).abs()).clamp(0.0, 1.0);
                            if line <= 0.0 {
                                continue;
                            }
                            let a = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
                            let on = if *q < 0.0 { (a - turn).rem_euclid(std::f32::consts::TAU) < 1.7 } else { a <= q * std::f32::consts::TAU };
                            p.mix(xx, yy, if on { FUR } else { [255.0; 3] }, line * if on { 1.0 } else { 0.2 });
                        }
                    }
                    if done {
                        p.words("\u{E73E}", Font::Icon, 11.0, [c.0 - rad, c.1 - rad, c.0 + rad, c.1 + rad], INK, 1.0, 1);
                    }
                    let x = l + 34.0 * k;
                    if d.is_empty() {
                        p.words(t, Font::Bold, 14.0, [x, y, r, y + high], INK, 1.0, 3);
                    } else {
                        p.words(t, Font::Bold, 14.0, [x, y, r, y + high * 0.55], INK, 1.0, 3);
                        p.words(d, Font::Small, 12.0, [x, y + high * 0.5, r, y + high], QUIET, 1.0, 3);
                    }
                }
            }
            y += high + GAP * k;
        }
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        self.free();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

const PAD: f32 = 16.0;
const GAP: f32 = 9.0;

const PILL_W: f32 = 300.0;
const PILL_H: f32 = 40.0;
/// room before and after the words
const PILL_L: f32 = 18.0;
const PILL_R: f32 = 42.0;
/// how big the letters are
const PILL_T: f32 = 14.0;
const DARK: [f32; 3] = [38.0, 32.0, 48.0];

/// How long the first `n` letters of this line are.
fn upto(t: &str, n: usize, k: f32) -> f32 {
    let mut s: String = t.chars().take(n).collect();
    if s.is_empty() {
        return 0.0;
    }
    // (spaces at the end count too)
    s.push('|');
    let line = |s: &str| letters(s, Font::Plain, PILL_T * k, 30000, 0, 3).0 as f32;
    line(&s) - line("|")
}

/// How big his chat is with this in it.
pub fn pill_size(p: &Pill) -> (i32, i32) {
    size(&Face::Pill(p.clone()), unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0)
}

/// How high this is on a card, in screen pixels.
fn height(p: &Part, k: f32) -> f32 {
    let inner = (CARD_W - PAD * 2.0) * k;
    match p {
        Part::Title(t) => measure(t, Font::Bold, 15.0, inner, k),
        Part::Note(t) => measure(t, Font::Small, 12.0, inner, k),
        Part::Text(t) => (measure(t, Font::Plain, 13.0, inner - 20.0 * k, k) + 16.0 * k).min(TEXT_MAX * k),
        Part::Row(..) => 26.0 * k,
        Part::Fact(_, a, b) => measure(a, Font::Small, 12.0, inner, k) + measure(b, Font::Bold, 13.0, inner, k) + 2.0 * k,
        Part::Pick(..) => 32.0 * k,
        Part::Switch(..) => 26.0 * k,
        Part::Step(..) => 26.0 * k,
        Part::Buttons(_) => 34.0 * k,
        Part::Pictures(v) => {
            // as high as the pictures are, side by side
            let one = (inner - 10.0 * k * (v.len().max(1) - 1) as f32) / v.len().max(1) as f32;
            v.iter().map(|(f, _)| one * f.h as f32 / f.w.max(1) as f32).fold(40.0 * k, f32::max).min(190.0 * k) + 24.0 * k
        }
        Part::Busy(..) => 38.0 * k,
        Part::Board(_) => inner * 0.75,
        Part::Days(..) => 100.0 * k,
    }
}

fn size(f: &Face, k: f32) -> (i32, i32) {
    match f {
        Face::Ring(all) => (((OUT * 2.0 * grown(all.len()) + 10.0) * k) as i32, ((OUT * 2.0 * grown(all.len()) + 10.0) * k) as i32),
        Face::Clock(_) => ((150.0 * k) as i32, (56.0 * k) as i32),
        Face::Pill(q) if q.typing.is_some() || q.quiet => ((PILL_W * k) as i32, (PILL_H * k) as i32),
        Face::Pill(q) if q.dots.is_some() => (((104.0 + if q.words.is_empty() { 0.0 } else { 60.0 }) * k) as i32, (PILL_H * k) as i32),
        Face::Pill(q) => {
            // as wide as his words, as high as they need
            let room = (PILL_L + PILL_R) * k;
            let least: f32 = if q.choices.is_empty() { 96.0 } else { 210.0 };
            let w = (wide(&q.words, Font::Plain, PILL_T, k).ceil() + 3.0 + room).clamp(least * k, 340.0 * k);
            let h = (measure(&q.words, Font::Plain, PILL_T, (w - room).floor(), k) + 20.0 * k).clamp(PILL_H * k, 280.0 * k);
            (w as i32, (h + if q.choices.is_empty() { 0.0 } else { 38.0 * k }) as i32)
        }
        Face::Card(v) => {
            let h: f32 = v.iter().map(|p| height(p, k) + GAP * k).sum::<f32>() - GAP * k + PAD * 2.0 * k;
            ((CARD_W * k) as i32, h.ceil() as i32)
        }
    }
}

/// Not over the edge of its screen.
fn inside(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: x + w / 2, y: y + h / 2 }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let r = mi.rcMonitor;
        (x.clamp(r.left + 6, (r.right - w - 6).max(r.left + 6)), y.clamp(r.top + 6, (r.bottom - h).max(r.top + 6)))
    }
}

// the ring: from `IN` to `OUT`, open at the bottom where he stands
const IN: f32 = 84.0;
const OUT: f32 = 160.0;
const MID: f32 = 122.0;

/// many choices need a larger ring (the letters stay as they are)
fn grown(n: usize) -> f32 {
    if n > 5 { 1.22 } else { 1.0 }
}

/// how far it goes round on each side, from the top
fn reach(n: usize) -> f32 {
    (n as f32 * 0.34).min(1.95)
}

fn middle(i: usize, n: usize) -> f32 {
    -reach(n) + reach(n) * 2.0 * (i as f32 + 0.5) / n.max(1) as f32
}

fn sector(x: f32, y: f32, n: usize) -> Option<usize> {
    if n == 0 || band(x, y, n) > 0.0 {
        return None;
    }
    let a = x.atan2(-y);
    Some((((a + reach(n)) / (reach(n) * 2.0) * n as f32).floor().max(0.0) as usize).min(n - 1))
}

/// Distance to the ring's edge (less than 0: on it), with round ends.
fn band(x: f32, y: f32, n: usize) -> f32 {
    let g = grown(n);
    small_band(x / g, y / g, n) * g
}

fn small_band(x: f32, y: f32, n: usize) -> f32 {
    let half = (OUT - IN) / 2.0;
    // (the ends are round: they stand back by as much)
    let stop = reach(n) - (half - 14.0) / MID;
    let a = x.atan2(-y);
    if a.abs() <= stop {
        return ((x * x + y * y).sqrt() - MID).abs() - half;
    }
    // the end: a rounded block
    let e = stop * a.signum();
    let (dx, dy) = (x - e.sin() * MID, y + e.cos() * MID);
    let along = (dx * e.cos() + dy * e.sin()) * a.signum();
    let out = dx * e.sin() - dy * e.cos();
    let round = 20.0;
    let q = ((along - (half - 14.0) + round).max(0.0), (out.abs() - half + round).max(0.0));
    (q.0 * q.0 + q.1 * q.1).sqrt() - round
}

fn rounded(x: f32, y: f32, r: [f32; 4], round: f32) -> f32 {
    let round = round.min((r[2] - r[0]) / 2.0).min((r[3] - r[1]) / 2.0);
    let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let qx = (x - cx).abs() - (r[2] - r[0]) / 2.0 + round;
    let qy = (y - cy).abs() - (r[3] - r[1]) / 2.0 + round;
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - round
}

pub(crate) unsafe fn surface(w: i32, h: i32) -> Option<(HDC, HBITMAP, HGDIOBJ, *mut u32)> {
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let dc = CreateCompatibleDC(None);
    let mut bits = std::ptr::null_mut();
    match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(dib) => {
            let was = SelectObject(dc, dib.into());
            Some((dc, dib, was, bits as *mut u32))
        }
        Err(_) => {
            let _ = DeleteDC(dc);
            None
        }
    }
}

/// What the screen shows there now (0xffRRGGBB), `dw` by `dh` pixels.
pub fn screen(x: i32, y: i32, w: i32, h: i32, dw: i32, dh: i32) -> Option<Vec<u32>> {
    unsafe {
        let (dc, dib, was, bits) = surface(dw, dh)?;
        let from = GetDC(None);
        SetStretchBltMode(dc, HALFTONE);
        let ok = StretchBlt(dc, 0, 0, dw, dh, Some(from), x, y, w, h, SRCCOPY).as_bool();
        let _ = GdiFlush();
        let px = std::slice::from_raw_parts(bits, (dw * dh) as usize).iter().map(|p| p | 0xff00_0000).collect();
        ReleaseDC(None, from);
        SelectObject(dc, was);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(dc);
        ok.then_some(px)
    }
}

fn look(x: i32, y: i32, w: i32, h: i32) -> Behind {
    let (bw, bh) = ((w / 12).max(4), (h / 12).max(4));
    let px = screen(x, y, w, h, bw, bh).unwrap_or_else(|| vec![0xff30_2c3a; (bw * bh) as usize]);
    let mut px: Vec<[f32; 3]> = px.iter().map(|p| [(p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32]).collect();
    let (bw, bh) = (bw as usize, bh as usize);
    // softened, twice
    for _ in 0..2 {
        let src = px.clone();
        for y in 0..bh {
            for x in 0..bw {
                let (mut s, mut n) = ([0.0; 3], 0.0);
                for yy in y.saturating_sub(1)..(y + 2).min(bh) {
                    for xx in x.saturating_sub(1)..(x + 2).min(bw) {
                        (0..3).for_each(|i| s[i] += src[yy * bw + xx][i]);
                        n += 1.0;
                    }
                }
                px[y * bw + x] = s.map(|v| v / n);
            }
        }
    }
    Behind { w: bw, h: bh, px }
}

impl Behind {
    fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let x = (u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.001);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.001);
        let (i, j, tx, ty) = (x as usize, y as usize, x.fract(), y.fract());
        let g = |a: usize, b: usize| self.px[b.min(self.h - 1) * self.w + a.min(self.w - 1)];
        let (a, b, c, d) = (g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1));
        std::array::from_fn(|n| (a[n] * (1.0 - tx) + b[n] * tx) * (1.0 - ty) + (c[n] * (1.0 - tx) + d[n] * tx) * ty)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Plain,
    Small,
    Bold,
    Icon,
}

/// The letters' cover for this text in a box `w` by `h`; `how`: 0 left and wrapped, 1 in the
/// middle, 3 one line on the left.
fn letters(t: &str, f: Font, px: f32, w: i32, h: i32, how: u8) -> (i32, i32, Vec<u8>) {
    let mut s: Vec<u16> = t.encode_utf16().collect();
    if s.is_empty() || w < 1 {
        return (0, 0, vec![]);
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let (face, weight) = match f {
            Font::Icon => (w!("Segoe MDL2 Assets"), 400),
            Font::Bold => (w!("Segoe UI Semibold"), 600),
            _ => (w!("Segoe UI"), 400),
        };
        let font = CreateFontW(-(px.round() as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, DEFAULT_PITCH.0 as u32, face);
        let old = SelectObject(dc, font.into());
        let base = match how {
            1 => DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
            3 => DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            _ => DT_LEFT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL,
        };
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        let mut out = (0, 0, vec![]);
        if h <= 0 {
            DrawTextW(dc, &mut s, &mut r, base | DT_CALCRECT);
            out = (r.right, r.bottom, vec![]);
        } else if let Some((mem, dib, was, bits)) = surface(w, h) {
            let old2 = SelectObject(mem, font.into());
            SetTextColor(mem, COLORREF(0xffffff));
            SetBkMode(mem, TRANSPARENT);
            if how == 1 {
                let mut m = r;
                DrawTextW(mem, &mut s, &mut m, base | DT_CALCRECT);
                r.top = ((h - m.bottom) / 2).max(0);
            }
            DrawTextW(mem, &mut s, &mut r, base);
            let _ = GdiFlush();
            out = (w, h, std::slice::from_raw_parts(bits, (w * h) as usize).iter().map(|p| (p & 255) as u8).collect());
            SelectObject(mem, old2);
            SelectObject(mem, was);
            let _ = DeleteObject(dib.into());
            let _ = DeleteDC(mem);
        }
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        out
    }
}

/// How high a wrapped text gets.
fn measure(t: &str, f: Font, size: f32, w: f32, k: f32) -> f32 {
    letters(t, f, size * k, w as i32, 0, 0).1 as f32
}

fn wide(t: &str, f: Font, size: f32, k: f32) -> f32 {
    letters(t, f, size * k, 4000, 0, 0).0 as f32
}

/// Colours (0..255, not multiplied) with their cover.
struct Paint {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
    k: f32,
}

impl Paint {
    fn mix(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || a <= 0.0 {
            return;
        }
        let d = &mut self.px[y as usize * self.w + x as usize];
        let out = a + d[3] * (1.0 - a);
        for i in 0..3 {
            d[i] = (c[i] * a + d[i] * d[3] * (1.0 - a)) / out.max(1e-4);
        }
        d[3] = out;
    }

    fn dot(&mut self, x: f32, y: f32, c: [f32; 3], a: f32) {
        self.mix(x as i32, y as i32, c, a);
    }

    fn fill(&mut self, r: [f32; 4], round: f32, c: [f32; 3], a: f32) {
        for y in r[1].floor() as i32..r[3].ceil() as i32 {
            for x in r[0].floor() as i32..r[2].ceil() as i32 {
                let d = rounded(x as f32 + 0.5, y as f32 + 0.5, r, round);
                self.mix(x, y, c, a * (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }

    fn words(&mut self, t: &str, f: Font, size: f32, r: [f32; 4], c: [f32; 3], a: f32, how: u8) {
        self.words_in(t, f, size, r, [r[1] - 2.0, r[3] + 2.0], c, a, how);
    }

    /// `seen`: only between these two lines.
    #[allow(clippy::too_many_arguments)]
    fn words_in(&mut self, t: &str, f: Font, size: f32, r: [f32; 4], seen: [f32; 2], c: [f32; 3], a: f32, how: u8) {
        let (w, h, px) = letters(t, f, size * self.k, (r[2] - r[0]) as i32, (r[3] - r[1]).ceil() as i32, how);
        for (i, v) in px.iter().enumerate().filter(|x| *x.1 > 0) {
            let (x, y) = (i as i32 % w, i as i32 / w);
            debug_assert!(y < h);
            let yy = r[1] as i32 + y;
            if (yy as f32) >= seen[0] && (yy as f32) < seen[1] {
                self.mix(r[0] as i32 + x, yy, c, a * *v as f32 / 255.0);
            }
        }
    }

    /// The practice table: the way the balls come, the hole at its end, him in the middle of it.
    fn board(&mut self, r: [f32; 4], v: Option<&View>) {
        let k = self.k;
        self.fill(r, 10.0 * k, [24.0, 21.0, 32.0], 1.0);
        let Some(v) = v else { return };
        if let Some(l) = &v.level {
            return self.level(r, l);
        }
        if let Some(p) = &v.photo {
            return self.picture(p, r, 10.0 * k);
        }
        let s = (r[2] - r[0]) / 640.0;
        let at = |p: (f32, f32)| (r[0] + p.0 * s, r[1] + p.1 * s);
        let (w, h) = (self.w as f32, self.h as f32);
        // (nothing over its edge)
        let round = |me: &mut Paint, c: (f32, f32), rad: f32, ink: [f32; 3], a: f32| {
            let (x0, y0, x1, y1) = ((c.0 - rad).max(r[0]).max(0.0), (c.1 - rad).max(r[1]).max(0.0), (c.0 + rad).min(r[2] - 1.0).min(w), (c.1 + rad).min(r[3] - 1.0).min(h));
            for y in y0.floor() as i32..=y1.ceil() as i32 {
                for x in x0.floor() as i32..=x1.ceil() as i32 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    if rounded(px, py, r, 10.0 * k) < -0.5 {
                        let d = ((px - c.0).powi(2) + (py - c.1).powi(2)).sqrt() - rad;
                        me.mix(x, y, ink, a * (0.5 - d).clamp(0.0, 1.0));
                    }
                }
            }
        };
        for p in v.path.iter().step_by(5) {
            round(self, at(*p), 18.0 * s, [40.0, 36.0, 52.0], 1.0);
        }
        if let Some(p) = v.path.last() {
            round(self, at(*p), 24.0 * s, [92.0, 84.0, 112.0], 1.0);
            round(self, at(*p), 18.0 * s, [8.0, 6.0, 12.0], 1.0);
        }
        // blue, yellow, red, green, violet, white
        const INKS: [[f32; 3]; 6] = [[72.0, 142.0, 246.0], [246.0, 204.0, 74.0], [236.0, 82.0, 84.0], [86.0, 196.0, 112.0], [176.0, 112.0, 236.0], [232.0, 230.0, 238.0]];
        let ball = |me: &mut Paint, c: (f32, f32), rad: f32, n: u8| {
            let ink = INKS[n as usize % INKS.len()];
            round(me, c, rad, ink.map(|v| v * 0.62), 1.0);
            round(me, (c.0 - rad * 0.08, c.1 - rad * 0.1), rad * 0.86, ink, 1.0);
            round(me, (c.0 - rad * 0.32, c.1 - rad * 0.36), rad * 0.26, [255.0; 3], 0.6);
        };
        for (p, c, special) in &v.balls {
            ball(self, at(*p), 15.5 * s, *c);
            if *special {
                round(self, at(*p), 6.0 * s, [255.0; 3], 0.9);
            }
        }
        // him: his orange hood, his ears, the ball he is about to throw
        let c = at(v.frog);
        let (ax, ay) = v.aim;
        for side in [-1.0, 1.0] {
            let e = (c.0 + (-ax * 17.0 - ay * side * 24.0) * s, c.1 + (-ay * 17.0 + ax * side * 24.0) * s);
            round(self, e, 13.0 * s, [168.0, 84.0, 44.0], 1.0);
        }
        round(self, c, 32.0 * s, FUR, 1.0);
        round(self, c, 23.0 * s, [250.0, 226.0, 204.0], 1.0);
        ball(self, (c.0 + ax * 24.0 * s, c.1 + ay * 24.0 * s), 15.5 * s, v.now);
        ball(self, (c.0 - ax * 12.0 * s, c.1 - ay * 12.0 * s), 9.0 * s, v.next);
    }

    /// A piece of a Broforce level: earth, ladders, flags, the ones he fights, the ones he frees, him.
    fn level(&mut self, r: [f32; 4], l: &crate::broforce::Seen) {
        let k = self.k;
        let (cols, rows) = (l.rows.first().map_or(1, |x| x.len()) as f32, l.rows.len() as f32);
        let (sx, sy) = ((r[2] - r[0]) / cols, (r[3] - r[1]) / rows);
        let (w, h) = (self.w as f32, self.h as f32);
        // (nothing over the round edge of the board)
        let mut spot = |b: [f32; 4], ink: [f32; 3], a: f32, ball: bool| {
            let (x0, y0, x1, y1) = (b[0].max(r[0]).max(0.0), b[1].max(r[1]).max(0.0), b[2].min(r[2]).min(w), b[3].min(r[3]).min(h));
            let (cx, cy, rad) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, (b[2] - b[0]) / 2.0);
            for y in y0.floor() as i32..y1.ceil() as i32 {
                for x in x0.floor() as i32..x1.ceil() as i32 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    if rounded(px, py, r, 10.0 * k) >= -0.5 {
                        continue;
                    }
                    let cover = if ball {
                        (0.5 - (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - rad)).clamp(0.0, 1.0)
                    } else {
                        ((px + 0.5).min(b[2]) - (px - 0.5).max(b[0])).clamp(0.0, 1.0) * ((py + 0.5).min(b[3]) - (py - 0.5).max(b[1])).clamp(0.0, 1.0)
                    };
                    self.mix(x, y, ink, a * cover);
                }
            }
        };
        for (j, row) in l.rows.iter().enumerate() {
            let y = r[1] + j as f32 * sy;
            // (blocks side by side in one go, so that no seams show)
            let mut i = 0;
            while i < row.len() {
                let n = row[i..].iter().take_while(|c| **c == row[i]).count();
                let (x0, x1) = (r[0] + i as f32 * sx, r[0] + (i + n) as f32 * sx);
                if row[i] == b'#' {
                    spot([x0, y, x1, y + sy], [92.0, 84.0, 112.0], 1.0, false);
                } else if row[i] == b'H' {
                    spot([x0 + sx * 0.3, y, x1 - sx * 0.3, y + sy], [150.0, 124.0, 92.0], 0.75, false);
                }
                i += n;
            }
        }
        let at = |p: (f32, f32)| (r[0] + p.0 * sx, r[3] - p.1 * sy);
        for p in &l.flags {
            let (x, y) = at(*p);
            spot([x - sx * 0.1, y - sy * 2.0, x + sx * 0.1, y], [232.0, 230.0, 238.0], 0.9, false);
            spot([x, y - sy * 2.0, x + sx * 0.9, y - sy * 1.2], [72.0, 142.0, 246.0], 1.0, false);
        }
        for (all, ink) in [(&l.friends, [86.0, 196.0, 112.0]), (&l.foes, [236.0, 82.0, 84.0])] {
            for p in all {
                let (x, y) = at(*p);
                spot([x - sx * 0.55, y - sy * 1.1, x + sx * 0.55, y], ink, 1.0, true);
            }
        }
        // him: his orange hood with ears, larger than life so that you find him
        let (x, y) = (at(l.him).0, at(l.him).1 - sy * 0.8);
        let s = sx * 1.15;
        for side in [-1.0f32, 1.0] {
            spot([x + side * s * 0.65 - s * 0.38, y - s * 1.1, x + side * s * 0.65 + s * 0.38, y - s * 0.34], [168.0, 84.0, 44.0], 1.0, true);
        }
        spot([x - s, y - s, x + s, y + s], FUR, 1.0, true);
        spot([x - s * 0.68, y - s * 0.68, x + s * 0.68, y + s * 0.68], [250.0, 226.0, 204.0], 1.0, true);
    }

    /// The whole picture in this box, with round corners.
    fn picture(&mut self, f: &Frame, r: [f32; 4], round: f32) {
        if f.w == 0 || f.h == 0 {
            return;
        }
        let s = ((r[2] - r[0]) / f.w as f32).min((r[3] - r[1]) / f.h as f32);
        let (w, h) = (f.w as f32 * s, f.h as f32 * s);
        let (x0, y0) = ((r[0] + r[2] - w) / 2.0, (r[1] + r[3] - h) / 2.0);
        let a = [x0, y0, x0 + w, y0 + h];
        let step = (1.0 / s).max(1.0);
        let n = step.ceil().min(6.0) as i32;
        for y in y0 as i32..(y0 + h).ceil() as i32 {
            for x in x0 as i32..(x0 + w).ceil() as i32 {
                let cover = (0.5 - rounded(x as f32 + 0.5, y as f32 + 0.5, a, round)).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                // the middle of all the pixels that fall here
                let mut c = [0.0f32; 4];
                for j in 0..n {
                    for i in 0..n {
                        let u = (x as f32 - x0 + (i as f32 + 0.5) / n as f32) / s;
                        let v = (y as f32 - y0 + (j as f32 + 0.5) / n as f32) / s;
                        let q = f.px[(v.max(0.0) as usize).min(f.h - 1) * f.w + (u.max(0.0) as usize).min(f.w - 1)];
                        (0..4).for_each(|z| c[z] += (q >> [16, 8, 0, 24][z] & 255) as f32);
                    }
                }
                let c = c.map(|v| v / (n * n) as f32);
                // see-through parts show squares, as in a picture app
                let sq = if ((x as f32 / (7.0 * self.k)) as i32 + (y as f32 / (7.0 * self.k)) as i32) % 2 == 0 { 205.0 } else { 165.0 };
                let rest = 1.0 - c[3] / 255.0;
                self.mix(x, y, [c[0] + sq * rest, c[1] + sq * rest, c[2] + sq * rest], cover);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_fits_what_is_said() {
        let say = |t: &str| Pill { words: t.into(), sign: 'x', ..Default::default() };
        let k = 1.5;
        let one = size(&Face::Pill(say("Nope.")), k);
        let more = size(&Face::Pill(say(&"Many words in a row. ".repeat(12))), k);
        let lots = size(&Face::Pill(say(&"Many words in a row. ".repeat(200))), k);
        let ask = size(&Face::Pill(Pill { choices: vec!["Yes".into(), "No".into()], ..say("Shall I?") }), k);
        assert_eq!(one.1, 60);
        assert!(more.0 <= 510 && more.1 > one.1 && lots.1 == 420 && ask.1 > one.1, "{one:?} {more:?} {lots:?} {ask:?}");
        // your line keeps its size, whatever you type
        let line = |t: &str| size(&Face::Pill(Pill { typing: Some((0, 0)), ..say(t) }), k);
        assert_eq!(line("a"), line(&"long ".repeat(80)));
        assert!(upto("ab  ", 4, k) > upto("ab  ", 2, k) && upto("ab", 0, k) == 0.0);
    }

    /// Pictures of the pill, to look at (MOMO_PICS: a folder).
    #[test]
    #[ignore]
    fn draw_the_pill() {
        let dir = std::path::PathBuf::from(std::env::var_os("MOMO_PICS").unwrap());
        let say = |t: &str| Pill { words: t.into(), sign: '\u{E720}', ..Default::default() };
        let long = "a line that is a good deal longer than the pill, so it slides to the left";
        for (i, p) in [
            Pill { choices: vec!["Yes".into(), "No".into()], ..say("Shall I put the 3 pictures in a folder called Trip?") },
            Pill { choices: vec!["1".into(), "2".into(), "3".into()], ..say("Which one?\n1. report.pdf\n2. report (2).pdf\n3. old report.pdf") },
            say(&(1..30).map(|i| format!("{i}. a thing to remember\n")).collect::<String>()),
            Pill { typing: Some((60, long.len())), caret: true, sign: '\u{E74A}', lit: true, ..say(long) },
            Pill { quiet: true, caret: true, ..say("Parle à Momo…") },
        ]
        .into_iter()
        .enumerate()
        {
            let mut g = Glass::pill(p, (200, 200)).unwrap();
            g.paint();
            let (w, h, px) = g.picture();
            let mut b: Vec<u8> = [w as u32, h as u32].iter().flat_map(|v| v.to_le_bytes()).collect();
            b.extend(px.iter().flat_map(|p| p.to_le_bytes()));
            std::fs::write(dir.join(format!("pill{i}.raw")), b).unwrap();
        }
    }

    #[test]
    fn the_ring_knows_its_parts() {
        for n in [3, 5, 6, 7] {
            for i in 0..n {
                let a = middle(i, n);
                assert_eq!(sector(a.sin() * MID, -a.cos() * MID, n), Some(i), "{i} of {n}");
            }
        }
        // his own place in the middle, and the opening below him, are free
        assert_eq!(sector(0.0, 0.0, 5), None);
        assert_eq!(sector(0.0, MID, 5), None);
        assert_eq!(sector(0.0, -200.0, 5), None);
    }
}
