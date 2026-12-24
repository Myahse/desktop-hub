//! The snowball: move the mouse sideways through the snow on the taskbar or on an icon and
//! it rolls up into a ball, which grows as it goes. Take it with the left button, throw it,
//! and it bursts on whatever it meets; what falls back down lies there again.
//!
//! It has a window and a thread of its own, only while there is a ball.

use super::snow::{self, On};
use crate::native_bar::gfx::{rgba, Gfx, Sprites};
use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, D2D1_ELLIPSE};
use windows::Win32::Graphics::Gdi::{CreateEllipticRgn, GetStockObject, MonitorFromPoint, SetWindowRgn, BLACK_BRUSH, HBRUSH, MONITOR_DEFAULTTONULL};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

/// The biggest it gets, and the smallest that is a ball at all (radius, DIPs).
const MOST: f32 = 36.0;
const LEAST: f32 = 5.0;
/// Packed, snow takes half the room it did lying.
const PACKED: f32 = 0.5;
/// DIPs a second, each second.
const GRAVITY: f32 = 1700.0;
/// Left alone this long, it falls apart (seconds).
const ALONE: f32 = 30.0;
/// The pictures, how big they are (DIPs) and how many of each there can be.
const PICS: [(f32, usize); 5] = [(80.0, 1), (170.0, 1), (26.0, 26), (11.0, 110), (150.0, 16)];
const THE_BALL: usize = 0;
const PATCH: usize = 1;
const LUMP: usize = 2;
const DUST: usize = 3;
const CLOUD: usize = 4;
const BALL_PIC: f32 = PICS[THE_BALL].0;

/// Where the copies of picture `kind` start.
const fn first(kind: usize) -> usize {
    let (mut i, mut n) = (0, 0);
    while i < kind {
        n += PICS[i].1;
        i += 1;
    }
    n
}

#[derive(Clone, PartialEq, Debug)]
enum Doing {
    Lying(On, String),
    Held,
    Flying,
}

#[derive(Clone)]
struct Ball {
    /// Its middle, in pixels on the screen.
    x: f32,
    y: f32,
    /// How much snow is in it (square DIPs), and the size it shows, on its way there.
    area: f32,
    r: f32,
    turn: f32,
    vx: f32,
    vy: f32,
    doing: Doing,
    scale: f32,
    alone: f32,
}

impl Ball {
    fn size(&self) -> f32 {
        (self.area / PI).sqrt().clamp(LEAST, MOST)
    }

    fn take(&mut self, snow: f32) {
        self.area = (self.area + snow * PACKED).min(PI * MOST * MOST);
    }
}

static BALL: Mutex<Option<Ball>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Snow pushed together so far, not yet a ball: how much, which way, when.
static HEAP: Mutex<Option<(f32, bool, Instant)>> = Mutex::new(None);

/// A ball lies near `x`: it takes the snow that is swept there.
pub fn takes(x: f32) -> bool {
    BALL.lock().is_ok_and(|b| b.as_ref().is_some_and(|b| matches!(b.doing, Doing::Lying(..)) && near(b, x)))
}

fn near(b: &Ball, x: f32) -> bool {
    (b.x - x).abs() < (b.r + 60.0) * b.scale
}

/// The mouse pushed `took` of the snow on `key` sideways (`way`), and is at `x` now.
pub fn roll(on: On, key: String, x: f32, top: f32, way: f32, took: f32, scale: f32) {
    let Ok(mut ball) = BALL.lock() else { return };
    if let Some(b) = ball.as_mut() {
        if matches!(&b.doing, Doing::Lying(o, k) if *o == on && *k == key) && near(b, x) {
            b.take(took);
        }
        return;
    }
    let Ok(mut heap) = HEAP.lock() else { return };
    let so_far = heap.take().filter(|(_, right, at)| *right == (way > 0.0) && at.elapsed() < Duration::from_millis(500)).map_or(0.0, |h| h.0);
    if (so_far + took) * PACKED < PI * LEAST * LEAST * 0.6 {
        *heap = Some((so_far + took, way > 0.0, Instant::now()));
        return;
    }
    let r = LEAST;
    let mut b = Ball { x: x + way.signum() * r * scale, y: top - r * scale, area: 0.0, r, turn: 0.0, vx: 0.0, vy: 0.0, doing: Doing::Lying(on, key), scale, alone: 0.0 };
    b.take(so_far + took);
    *ball = Some(b);
    if !RUNNING.swap(true, Ordering::SeqCst) {
        std::thread::spawn(run);
    }
}

/// Something that flies when it bursts.
#[derive(Clone, Copy)]
struct Bit {
    /// LUMP, DUST or CLOUD.
    kind: usize,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    turn: f32,
    spin: f32,
    age: f32,
    /// How long it lasts (seconds).
    life: f32,
    bounced: bool,
}

/// The snow that stays stuck where it burst.
struct Patch {
    x: f32,
    y: f32,
    size: f32,
    turn: f32,
    age: f32,
    /// Which side of it is open (-1, 1), on a wall: it slides down. 0: it lies on the floor.
    out: f32,
    /// Crumbs it still loses, on its way down.
    crumbs: u32,
}

struct Stage {
    show: HWND,
    /// An invisible round window over the ball: what the mouse takes hold of.
    grip: HWND,
    grip_r: i32,
    gfx: Gfx,
    sprites: Sprites,
    place: (i32, i32, i32, i32),
    scale: f32,
    bits: Vec<Bit>,
    patch: Option<Patch>,
    pointer: (f32, f32),
    pushed: Instant,
    /// When it was last asked whether the snow is put away, and the answer.
    looked: Instant,
    away: bool,
    last: Instant,
}

thread_local! {
    /// The button went down on the ball / came up again.
    static HAND: RefCell<Option<bool>> = const { RefCell::new(None) };
}

fn run() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let scale = BALL.lock().ok().and_then(|b| b.as_ref().map(|b| b.scale)).unwrap_or(1.0);
    let Some(mut stage) = Stage::new(scale) else {
        if let Ok(mut b) = BALL.lock() {
            *b = None;
        }
        RUNNING.store(false, Ordering::SeqCst);
        return;
    };
    loop {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        let resting = stage.step();
        if !stage.busy() {
            if let Ok(b) = BALL.lock() {
                // (still under the lock: no new ball can slip in between)
                if b.is_none() {
                    RUNNING.store(false, Ordering::SeqCst);
                    break;
                }
            }
        }
        unsafe {
            MsgWaitForMultipleObjects(None, false, if resting { 40 } else { 12 }, QS_ALLINPUT);
        }
    }
    stage.close();
}

impl Stage {
    fn new(scale: f32) -> Option<Stage> {
        unsafe {
            let hinstance = GetModuleHandleW(None).ok()?;
            let (show_class, grip_class) = (w!("DesktopHubSnowball"), w!("DesktopHubSnowballGrip"));
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(show_proc), hInstance: hinstance.into(), lpszClassName: show_class, ..Default::default() });
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(grip_proc),
                hInstance: hinstance.into(),
                lpszClassName: grip_class,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                ..Default::default()
            });
            let place = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let always = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOPMOST;
            let show = CreateWindowExW(always | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT, show_class, w!(""), WS_POPUP, place.0, place.1, place.2, place.3, None, None, Some(hinstance.into()), None).ok()?;
            let _ = SetLayeredWindowAttributes(show, COLORREF(0), 255, LWA_ALPHA);
            let Ok(grip) = CreateWindowExW(always, grip_class, w!(""), WS_POPUP, place.0, place.1, 10, 10, None, None, Some(hinstance.into()), None) else {
                let _ = DestroyWindow(show);
                return None;
            };
            // (nearly nothing to see, but the mouse finds it)
            let _ = SetLayeredWindowAttributes(grip, COLORREF(0), 1, LWA_ALPHA);
            let made = Gfx::apart().and_then(|gfx| {
                let mut sprites = Sprites::new(&gfx, show)?;
                for (kind, (size, _)) in PICS.iter().enumerate() {
                    sprites.picture(&gfx, *size, scale, |dc| match kind {
                        THE_BALL => draw_ball(&gfx, dc),
                        PATCH => draw_patch(&gfx, dc),
                        LUMP => draw_lump(&gfx, dc),
                        DUST => draw_dust(&gfx, dc),
                        _ => draw_cloud(&gfx, dc),
                    })?;
                }
                for (kind, (_, n)) in PICS.iter().enumerate() {
                    for _ in 0..*n {
                        sprites.add(&gfx, kind)?;
                    }
                }
                Ok((gfx, sprites))
            });
            let Ok((gfx, sprites)) = made else {
                let _ = DestroyWindow(grip);
                let _ = DestroyWindow(show);
                return None;
            };
            for i in 0..first(PICS.len()) {
                sprites.place(i, &AWAY);
            }
            sprites.commit();
            let _ = ShowWindow(show, SW_SHOWNOACTIVATE);
            let now = Instant::now();
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            Some(Stage { show, grip, grip_r: 0, gfx, sprites, place, scale, bits: Vec::new(), patch: None, pointer: (p.x as f32, p.y as f32), pushed: now, looked: now, away: false, last: now })
        }
    }

    fn close(self) {
        let Stage { show, grip, gfx, sprites, .. } = self;
        unsafe {
            let _ = ShowWindow(show, SW_HIDE);
            drop(sprites);
            gfx.settle();
            let _ = DestroyWindow(grip);
            let _ = DestroyWindow(show);
        }
        drop(gfx);
    }

    /// Something still flies.
    fn busy(&self) -> bool {
        self.patch.is_some() || !self.bits.is_empty()
    }

    /// One moment; true when nothing moves.
    fn step(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let mut p = POINT::default();
        // (the desktop is locked: the pointer stays where it was)
        let here = if unsafe { GetCursorPos(&mut p) }.is_ok() { (p.x as f32, p.y as f32) } else { self.pointer };
        let speed = if dt > 0.0005 { ((here.0 - self.pointer.0) / dt, (here.1 - self.pointer.1) / dt) } else { (0.0, 0.0) };
        if dt > 0.0005 {
            self.pointer = here;
        }
        // (where the snow itself is put away, so is the ball: it must not stay over a window)
        if self.looked.elapsed().as_millis() > 500 {
            (self.looked, self.away) = (Instant::now(), snow::pointless() && std::env::var_os("LUCENT_PROBE_BALL").is_none());
        }
        let gone = !snow::snowing() || self.away;
        let mut ball = BALL.lock().ok().and_then(|b| b.clone());
        let had = ball.is_some();
        let mut resting = !self.busy();
        if gone {
            ball = None;
            self.bits.clear();
            self.patch = None;
        }
        if let Some(mut b) = ball.take() {
            if let Some(down) = HAND.take() {
                if down {
                    (b.doing, b.vx, b.vy) = (Doing::Held, 0.0, 0.0);
                } else if b.doing == Doing::Held {
                    b.doing = Doing::Flying;
                }
            }
            b.r += (b.size() - b.r) * (dt * 9.0).min(1.0);
            let still = self.move_ball(&mut b, here, speed, dt);
            resting &= still;
            ball = (b.area > 0.0).then_some(b);
        }
        // (the mouse may have pushed more into it meanwhile)
        if let Ok(mut now) = BALL.lock() {
            if let (Some(b), Some(n)) = (ball.as_mut(), now.as_ref()) {
                b.area = b.area.max(n.area);
            }
            // (a new one may have been rolled up just now)
            if had || gone {
                *now = ball.clone();
            }
        }
        self.fly(dt);
        self.paint(ball.as_ref());
        resting
    }

    /// Moves it; no snow left in it: it burst. True when it lies still.
    fn move_ball(&mut self, b: &mut Ball, here: (f32, f32), speed: (f32, f32), dt: f32) -> bool {
        let s = b.scale;
        let r = b.r * s;
        match b.doing.clone() {
            Doing::Held => {
                // what it had a moment ago counts a little too: a throw is a swing
                let k = (dt * 22.0).min(1.0);
                (b.vx, b.vy) = (b.vx + (speed.0 - b.vx) * k, b.vy + (speed.1 - b.vy) * k);
                b.turn += (here.0 - b.x) / r * 0.3;
                (b.x, b.y, b.alone) = (here.0, here.1, 0.0);
                false
            }
            Doing::Lying(on, key) => {
                let from = b.x;
                let near = (here.0 - b.x).abs() < r + 10.0 * s && here.1 > b.y - r - 10.0 * s && here.1 < b.y + r + 34.0 * s;
                let going = speed.0.abs() > if self.pushed.elapsed().as_millis() < 140 { 40.0 * s } else { 220.0 * s };
                if near && going {
                    // the hand stays on its near half, so that a click takes it at once
                    let way = speed.0.signum();
                    let to = here.0 + way * r * 0.5;
                    if (to - b.x) * way > 0.0 {
                        b.x = to;
                        b.vx = speed.0.clamp(-2600.0 * s, 2600.0 * s);
                    }
                    self.pushed = Instant::now();
                } else {
                    b.vx *= (-2.4 * dt).exp();
                    b.x += b.vx * dt;
                }
                let moved = b.x - from;
                b.turn += moved / r.max(1.0);
                if moved.abs() > 0.2 {
                    // (a fast push goes a long way at once: all of the snow between)
                    let steps = ((moved.abs() / (r * 0.7).max(4.0)).ceil() as i32).clamp(1, 60);
                    for i in 1..=steps {
                        b.take(snow::gather(on, &key, from + moved * i as f32 / steps as f32, b.r));
                    }
                    b.alone = 0.0;
                }
                match snow::surface(on, &key, b.x) {
                    Some(top) => {
                        let y = top - r * 0.94;
                        b.y += (y - b.y) * (dt * 20.0).min(1.0);
                    }
                    // over the end: down it goes
                    None => b.doing = Doing::Flying,
                }
                b.alone += dt;
                if b.alone > ALONE {
                    self.burst(b, (0.0, -1.0), Some((on, key)));
                }
                b.vx.abs() < 4.0 * s
            }
            Doing::Flying => {
                let was = b.y + r;
                b.vy += GRAVITY * s * dt;
                b.x += b.vx * dt;
                b.y += b.vy * dt;
                b.turn += b.vx / r.max(1.0) * dt * 0.6;
                if b.vy > 0.0 {
                    if let Some((on, key, top)) = snow::under(b.x, was, b.y + r) {
                        b.y = top - r * 0.94;
                        if b.vy < 520.0 * s && b.vx.abs() < 600.0 * s {
                            // put down, not thrown
                            (b.doing, b.vy, b.alone) = (Doing::Lying(on, key), 0.0, 0.0);
                        } else {
                            self.burst(b, (0.0, -1.0), Some((on, key)));
                        }
                        return false;
                    }
                }
                // the ends of the screens (above them, it is still in the air)
                let end = (self.place.1 + self.place.3) as f32;
                if b.vx != 0.0 && !over_screen(b.x + b.vx.signum() * r * 0.5, b.y, end) {
                    self.burst(b, (-b.vx.signum(), 0.0), None);
                } else if !over_screen(b.x, b.y + r * 0.5, end) {
                    self.burst(b, (0.0, -1.0), None);
                }
                false
            }
        }
    }

    /// It bursts against something whose outside is towards `out`: a cloud of powder, dust
    /// and lumps thrown back and along it, and a patch that stays.
    fn burst(&mut self, b: &mut Ball, out: (f32, f32), onto: Option<(On, String)>) {
        let s = b.scale;
        // (a fast one is already a little past the edge)
        for _ in 0..60 {
            if out.0 == 0.0 || on_screen(b.x - out.0 * b.r * s * 0.5, b.y.max(self.place.1 as f32 + 1.0)) {
                break;
            }
            b.x += out.0 * 3.0;
        }
        let hard = ((b.vx * b.vx + b.vy * b.vy).sqrt() / (1500.0 * s)).clamp(0.12, 1.5);
        let big = b.r / MOST;
        // where it touched, and what was left of its way along the surface
        let (x, y) = (b.x - out.0 * b.r * s * 0.6, b.y - out.1 * b.r * s * 0.6);
        let along = (-out.1, out.0);
        let slip = (b.vx * along.0 + b.vy * along.1) * 0.35;
        let rnd = || rand::random::<f32>();
        let mut bits = Vec::new();
        // mostly along the surface, some straight back
        let mut fling = |kind: usize, n: f32, fast: (f32, f32), size: (f32, f32), life: (f32, f32)| {
            for _ in 0..((n * (0.35 + 0.65 * big)) as usize).clamp(1, PICS[kind].1) {
                let side = (rnd() - 0.5) * 2.0;
                let side = side.signum() * side.abs().powf(0.7);
                let away = (1.0 - side * side * 0.8).max(0.05).sqrt() * (0.25 + 0.75 * rnd());
                let v = (fast.0 + (fast.1 - fast.0) * rnd().powf(1.7)) * s * (0.4 + 0.6 * hard);
                let k = rnd();
                let start = (rnd() - 0.5) * b.r * s;
                bits.push(Bit {
                    kind,
                    x: x + along.0 * start + out.0 * b.r * s * 0.3 * rnd(),
                    y: y + along.1 * start + out.1 * b.r * s * 0.3 * rnd(),
                    vx: (along.0 * side + out.0 * away) * v + along.0 * slip,
                    vy: (along.1 * side + out.1 * away) * v + along.1 * slip,
                    size: (size.0 + (size.1 - size.0) * k * k) * (0.5 + 0.5 * big),
                    turn: rnd() * TAU,
                    spin: (rnd() - 0.5) * 16.0,
                    age: 0.0,
                    life: life.0 + (life.1 - life.0) * rnd(),
                    bounced: false,
                });
            }
        };
        fling(CLOUD, 8.0 + 8.0 * hard, (40.0, 460.0), (0.5, 1.4), (0.8, 1.7));
        fling(LUMP, 10.0 + 14.0 * hard, (130.0, 680.0), (0.35, 1.35), (1.2, 2.2));
        fling(DUST, 60.0 + 50.0 * hard, (90.0, 1250.0), (0.35, 1.1), (0.7, 1.9));
        self.bits = bits;
        // on snow there is no patch: it becomes part of it
        self.patch = (onto.is_none() && hard > 0.2).then(|| Patch {
            x: b.x - out.0 * b.r * s * 0.4,
            y: b.y - out.1 * b.r * s * 0.55,
            size: b.r * (2.5 + 0.9 * hard),
            turn: rnd() * TAU,
            age: 0.0,
            out: out.0,
            crumbs: 14,
        });
        if let Some((on, key)) = onto {
            snow::heap(on, &key, b.x, b.area / PACKED * 0.55, b.r * 1.8);
        }
        b.area = 0.0;
    }

    /// What flies goes on, and the patch slides.
    fn fly(&mut self, dt: f32) {
        let s = self.scale;
        for b in &mut self.bits {
            let was = b.y;
            b.age += dt;
            // powder is stopped by the air at once and hangs in it; lumps just fall
            let (weight, air) = match b.kind {
                LUMP => (1500.0, 0.5),
                DUST => (210.0 + 700.0 * b.size, 5.0 - 2.5 * b.size),
                _ => (55.0, 4.2),
            };
            b.vy += weight * s * dt;
            let slow = (-air * dt).exp();
            (b.vx, b.vy) = (b.vx * slow, b.vy * slow);
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.turn += b.spin * dt;
            if b.kind == CLOUD || b.vy <= 0.0 {
                continue;
            }
            if snow::land(b.x, was, b.y, usize::from(b.kind == LUMP)) {
                b.life = 0.0;
            } else if !on_screen(b.x, b.y.max(self.place.1 as f32 + 1.0)) && on_screen(b.x, was.max(self.place.1 as f32 + 1.0)) {
                if b.kind == LUMP && !b.bounced {
                    // a lump hops once, and lies there a moment
                    (b.bounced, b.y) = (true, was);
                    (b.vx, b.vy, b.spin) = (b.vx * 0.45, -b.vy * 0.24, b.spin * 0.4);
                    b.life = b.life.min(b.age + 0.55);
                } else {
                    b.life = b.life.min(b.age + 0.12);
                    (b.y, b.vy, b.vx) = (was, 0.0, b.vx * 0.5);
                }
            }
        }
        self.bits.retain(|b| b.age < b.life);
        let mut shed = None;
        if let Some(p) = &mut self.patch {
            p.age += dt;
            if p.out != 0.0 {
                // it holds for a moment, then gives way
                let v = 95.0 * (p.age - 0.45).clamp(0.0, 1.6).powi(2) * s;
                p.y += v * dt;
                if p.crumbs > 0 && p.age > 0.5 + (14 - p.crumbs) as f32 * 0.1 {
                    p.crumbs -= 1;
                    shed = Some((p.x + p.out * p.size * s * 0.12 * rand::random::<f32>(), p.y + p.size * s * (rand::random::<f32>() * 0.5 - 0.05), v, p.out));
                }
            }
            if p.age > PATCH_STAYS {
                self.patch = None;
            }
        }
        if let Some((x, y, v, out)) = shed {
            let k: f32 = rand::random();
            let kind = if k > 0.65 { LUMP } else { DUST };
            self.bits.push(Bit { kind, x, y, vx: out * 30.0 * s * k, vy: v, size: 0.3 + 0.35 * k, turn: k * TAU, spin: 5.0 * (k - 0.5), age: 0.0, life: 1.3, bounced: false });
        }
    }

    fn paint(&mut self, ball: Option<&Ball>) {
        let (ox, oy, s) = (self.place.0 as f32, self.place.1 as f32, self.scale);
        // a copy of picture `kind`, `k` times as big, turned by `a`, its middle at (x, y)
        let at = |kind: usize, x: f32, y: f32, k: (f32, f32), a: f32| {
            let half = PICS[kind].0 * s / 2.0;
            let (sin, cos) = a.sin_cos();
            Matrix3x2::translation(-half, -half)
                * Matrix3x2 { M11: cos, M12: sin, M21: -sin, M22: cos, M31: 0.0, M32: 0.0 }
                * Matrix3x2 { M11: k.0, M12: 0.0, M21: 0.0, M22: k.1, M31: 0.0, M32: 0.0 }
                * Matrix3x2::translation(x - ox, y - oy)
        };
        self.sprites.place(first(THE_BALL), &ball.map_or(AWAY, |b| {
            let k = b.r / (BALL_PIC / 2.0 - 3.0) * b.scale / s;
            at(THE_BALL, b.x, b.y, (k, k), b.turn)
        }));
        match &self.patch {
            Some(p) => {
                // it spreads out within a few frames, a little too far and back
                let t = (p.age / 0.13).min(1.0);
                let grown = 1.0 + 1.9 * (t - 1.0).powi(3) + 0.9 * (t - 1.0).powi(2);
                let k = p.size / (PICS[PATCH].0 * 0.62) * grown;
                let tired = ((p.age - 0.5) / (PATCH_STAYS - 0.5)).clamp(0.0, 1.0);
                let k = if p.out == 0.0 { (k * 1.15, k * 0.42) } else { (k * (1.05 - 0.25 * tired), k * (1.0 + 0.3 * tired)) };
                self.sprites.place(first(PATCH), &at(PATCH, p.x, p.y, k, p.turn));
                self.sprites.fade(first(PATCH), 1.0 - ((p.age - PATCH_STAYS + 0.7) / 0.7).clamp(0.0, 1.0));
            }
            None => self.sprites.place(first(PATCH), &AWAY),
        }
        for kind in [LUMP, DUST, CLOUD] {
            let mut mine = self.bits.iter().filter(|b| b.kind == kind);
            for i in first(kind)..first(kind + 1) {
                let Some(b) = mine.next() else {
                    self.sprites.place(i, &AWAY);
                    continue;
                };
                let t = b.age / b.life;
                let (k, a) = if kind == CLOUD {
                    // opens fast, then only thins out
                    (b.size * (0.3 + 0.95 * (1.0 - (1.0 - t).powi(3))), 0.8 * (1.0 - t).powf(1.4) * (b.age / 0.04).min(1.0))
                } else {
                    (b.size * (1.0 - 0.25 * t), ((1.0 - t) / 0.3).min(1.0))
                };
                self.sprites.place(i, &at(kind, b.x, b.y, (k, k), b.turn));
                self.sprites.fade(i, a);
            }
        }
        self.sprites.commit();
        self.hold(ball);
    }

    /// Keeps the invisible round window over the ball.
    fn hold(&mut self, ball: Option<&Ball>) {
        unsafe {
            let Some(b) = ball.filter(|b| b.doing != Doing::Flying) else {
                if self.grip_r != 0 {
                    self.grip_r = 0;
                    let _ = ShowWindow(self.grip, SW_HIDE);
                }
                return;
            };
            let r = (b.r.max(9.0) * b.scale).round() as i32;
            if (r - self.grip_r).abs() > 1 {
                if self.grip_r == 0 {
                    // over the taskbar, which stays on top as well
                    let _ = SetWindowPos(self.show, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                self.grip_r = r;
                SetWindowRgn(self.grip, Some(CreateEllipticRgn(0, 0, r * 2, r * 2)), false);
            }
            let r = self.grip_r;
            let _ = SetWindowPos(self.grip, Some(HWND_TOPMOST), b.x as i32 - r, b.y as i32 - r, r * 2, r * 2, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

/// How long the patch is there (seconds).
const PATCH_STAYS: f32 = 3.2;

const AWAY: Matrix3x2 = Matrix3x2 { M11: 0.0, M12: 0.0, M21: 0.0, M22: 0.0, M31: -400.0, M32: -400.0 };

/// On a screen, or in the air above one (`end`: the bottom of them all).
fn over_screen(x: f32, y: f32, end: f32) -> bool {
    let mut y = y;
    while y < end {
        if on_screen(x, y) {
            return true;
        }
        y += 60.0;
    }
    false
}

fn on_screen(x: f32, y: f32) -> bool {
    unsafe { !MonitorFromPoint(POINT { x: x as i32, y: y as i32 }, MONITOR_DEFAULTTONULL).is_invalid() }
}

fn dot(x: f32, y: f32, r: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r }
}

/// A round shape `r` big with an uneven edge.
fn lumpy(c: f32, r: f32, uneven: f32) -> Vec<(f32, f32)> {
    (0..72)
        .map(|i| {
            let a = i as f32 / 72.0 * TAU;
            let k = r * (1.0 + uneven * ((a * 5.0).sin() * 0.5 + (a * 9.0 + 1.3).sin() * 0.3 + (a * 14.0 + 0.4).sin() * 0.2));
            (c + a.cos() * k, c + a.sin() * k)
        })
        .collect()
}

/// White in the middle, blue towards its edge, with dents that show it rolling.
fn draw_ball(gfx: &Gfx, dc: &ID2D1DeviceContext) {
    let c = BALL_PIC / 2.0;
    let r = c - 3.0;
    if let Some(b) = gfx.solid(rgba(92, 132, 184, 0.75)) {
        gfx.fill_polygon(dc, &lumpy(c, r + 0.9, 0.025), &b.into());
    }
    if let Some(b) = gfx.radial((c, c), r, r, &[(0.0, rgba(255, 255, 255, 1.0)), (0.55, rgba(249, 252, 255, 1.0)), (0.85, rgba(222, 234, 249, 1.0)), (1.0, rgba(188, 208, 235, 1.0))]) {
        gfx.fill_polygon(dc, &lumpy(c, r - 0.4, 0.025), &b.into());
    }
    let marks = [(0.5, 0.3, 0.17), (2.0, 0.62, 0.13), (3.3, 0.42, 0.2), (4.4, 0.7, 0.11), (5.5, 0.55, 0.15), (1.2, 0.74, 0.08), (2.8, 0.12, 0.1)];
    unsafe {
        for (a, far, size) in marks {
            let (x, y): (f32, f32) = (c + f32::cos(a) * r * far, c + f32::sin(a) * r * far);
            if let Some(b) = gfx.solid(rgba(168, 194, 228, 0.42)) {
                dc.FillEllipse(&dot(x, y, r * size), &b);
            }
            if let Some(b) = gfx.solid(rgba(255, 255, 255, 0.85)) {
                dc.FillEllipse(&dot(x + r * 0.03, y + r * 0.035, r * size * 0.82), &b);
            }
        }
    }
}

/// The same "chance" every time: 0 to 1 for each `i`.
fn chance(i: usize) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0)
}

/// A broken-off piece: corners, a lit side and a blue one.
fn draw_lump(gfx: &Gfx, dc: &ID2D1DeviceContext) {
    let c = PICS[LUMP].0 / 2.0;
    let shape = |grow: f32, dx: f32, dy: f32, k: f32| -> Vec<(f32, f32)> {
        (0..11)
            .map(|i| {
                let a = (i as f32 + 0.5 * chance(i + 40)) / 11.0 * TAU;
                let r = ((c - 2.0) * (0.66 + 0.34 * chance(i + 7)) + grow) * k;
                (c + dx + a.cos() * r, c + dy + a.sin() * r)
            })
            .collect()
    };
    for (grow, dx, dy, k, color) in [(0.9, 0.0, 0.0, 1.0, rgba(98, 138, 190, 0.7)), (0.0, 0.0, 0.0, 1.0, rgba(206, 222, 243, 1.0)), (0.0, -1.0, -1.3, 0.83, rgba(238, 245, 254, 1.0)), (0.0, -1.8, -2.2, 0.55, rgba(255, 255, 255, 1.0))] {
        if let Some(b) = gfx.solid(color) {
            gfx.fill_polygon(dc, &shape(grow, dx, dy, k), &b.into());
        }
    }
}

fn draw_dust(gfx: &Gfx, dc: &ID2D1DeviceContext) {
    let c = PICS[DUST].0 / 2.0;
    if let Some(b) = gfx.radial((c, c), c, c, &[(0.0, rgba(255, 255, 255, 1.0)), (0.5, rgba(250, 253, 255, 0.95)), (0.7, rgba(120, 158, 208, 0.75)), (1.0, rgba(110, 148, 200, 0.0))]) {
        unsafe { dc.FillEllipse(&dot(c, c, c), &b) };
    }
}

/// Powder hanging in the air: soft puffs over each other.
fn draw_cloud(gfx: &Gfx, dc: &ID2D1DeviceContext) {
    let c = PICS[CLOUD].0 / 2.0;
    for i in 0..9 {
        let (a, far) = (i as f32 * 2.399, c * 0.42 * (i as f32 / 8.0).sqrt());
        let (x, y, r) = (c + a.cos() * far, c + a.sin() * far, c * (0.36 + 0.2 * chance(i + 3)));
        if let Some(b) = gfx.radial((x, y), r, r, &[(0.0, rgba(252, 254, 255, 0.5)), (0.45, rgba(222, 234, 250, 0.34)), (0.78, rgba(160, 188, 226, 0.16)), (1.0, rgba(140, 172, 216, 0.0))]) {
            unsafe { dc.FillEllipse(&dot(x, y, r), &b) };
        }
    }
}

/// Snow stuck to something: thick and rough in the middle, torn at its edge, with grains
/// flung out around it, fewer and smaller further away.
fn draw_patch(gfx: &Gfx, dc: &ID2D1DeviceContext) {
    let c = PICS[PATCH].0 / 2.0;
    let edge = |k: f32, grow: f32| -> Vec<(f32, f32)> {
        (0..150)
            .map(|i| {
                let a = i as f32 / 150.0 * TAU;
                let torn = 0.10 * (a * 3.0 + 0.6).sin() + 0.07 * (a * 7.0 + 2.1).sin() + 0.05 * (a * 13.0).sin() + 0.09 * (chance(i / 2 + 60) - 0.5);
                let r = c * k * (0.5 + torn * 0.8) + grow;
                (c + a.cos() * r, c + a.sin() * r)
            })
            .collect()
    };
    let grains = |grow: f32, color| {
        let Some(b) = gfx.solid(color) else { return };
        for i in 0..120 {
            let a = chance(i + 200) * TAU;
            let far = 0.44 + 0.5 * chance(i + 400).powf(1.6);
            let r = (0.6 + 3.6 * chance(i + 600).powi(2)) * (1.25 - far) * 1.5;
            unsafe { dc.FillEllipse(&dot(c + a.cos() * c * far, c + a.sin() * c * far, r + grow), &b) };
        }
    };
    grains(0.8, rgba(98, 138, 190, 0.45));
    if let Some(b) = gfx.solid(rgba(98, 138, 190, 0.5)) {
        gfx.fill_polygon(dc, &edge(1.0, 1.3), &b.into());
    }
    grains(0.0, rgba(250, 253, 255, 1.0));
    for (k, color) in [(1.0, rgba(226, 236, 250, 1.0)), (0.86, rgba(242, 247, 254, 1.0)), (0.62, rgba(253, 254, 255, 1.0))] {
        if let Some(b) = gfx.solid(color) {
            gfx.fill_polygon(dc, &edge(k, 0.0), &b.into());
        }
    }
    // hollows and bumps
    unsafe {
        for i in 0..26 {
            let (a, far) = (chance(i + 800) * TAU, c * 0.4 * chance(i + 900).sqrt());
            let (x, y, r) = (c + a.cos() * far, c + a.sin() * far, 1.5 + 4.0 * chance(i + 1000));
            if let Some(b) = gfx.solid(rgba(172, 196, 229, 0.4)) {
                dc.FillEllipse(&dot(x, y, r), &b);
            }
            if let Some(b) = gfx.solid(rgba(255, 255, 255, 0.9)) {
                dc.FillEllipse(&dot(x + 0.7, y + 0.9, r * 0.85), &b);
            }
        }
    }
}

unsafe extern "system" fn show_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn grip_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            HAND.set(Some(true));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        // (let go, or something else took the mouse)
        WM_CAPTURECHANGED => {
            HAND.set(Some(false));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// LUCENT_PROBE_BALL (testing): rolls a ball along the bar by itself, then throws it.
pub fn probe() {
    if std::env::var_os("LUCENT_PROBE_BALL").is_none() {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(14));
        let Some((on, key, x, top, scale)) = snow::some_place() else { return };
        // it rolls off the end; then a big one is thrown at the left-hand wall
        roll(on, key.clone(), x, top, 1.0, 400.0, scale);
        for (after, area, vx, vy) in [(500, 0.0, 420.0, None), (4500, 9000.0, -1300.0, Some(-500.0))] {
            std::thread::sleep(Duration::from_millis(after));
            if vy.is_some() {
                roll(on, key.clone(), x, top, 1.0, 400.0, scale);
                std::thread::sleep(Duration::from_millis(900));
            }
            if let Some(b) = BALL.lock().ok().as_mut().and_then(|b| b.as_mut()) {
                b.take(area);
                b.vx = vx * scale;
                if let Some(vy) = vy {
                    (b.doing, b.vy) = (Doing::Flying, vy * scale);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_grows_and_stops_growing() {
        let mut b = Ball { x: 0.0, y: 0.0, area: 0.0, r: LEAST, turn: 0.0, vx: 0.0, vy: 0.0, doing: Doing::Flying, scale: 1.0, alone: 0.0 };
        assert_eq!(b.size(), LEAST);
        b.take(1000.0);
        let small = b.size();
        assert!(small > LEAST && small < MOST);
        for _ in 0..100 {
            b.take(1000.0);
        }
        assert!((b.size() - MOST).abs() < 0.01);
    }
}
