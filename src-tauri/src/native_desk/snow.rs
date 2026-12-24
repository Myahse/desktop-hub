//! Snow on the desktop for the holidays: it falls over the wallpaper and the widgets, behind
//! your windows, and lets every click through.
//!
//! A flake that comes down on one of the desktop's app icons or on the taskbar stays there,
//! so the snow builds up where it falls. The mouse sweeps it away.
//!
//! It costs next to nothing: four tiny pictures of flakes are drawn once, and each flake is
//! a small layer Windows' compositor moves around. Nothing is redrawn, and nothing runs at
//! all while the desktop can't be seen, in a game, or on battery saver.

use crate::native_bar::gfx::{rgba, Gfx, Sprites};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Manager};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

/// About 30 moves a second: plenty for slow flakes, and easy on the graphics chip.
const FRAME_MS: u32 = 30;
/// Each kind of flake: its size and how fast it falls (DIPs, DIPs a second). Small ones
/// look far away, so they are slower and fainter.
const KINDS: [(f32, f32, f32); 4] = [(5.0, 24.0, 0.55), (8.0, 34.0, 0.75), (15.0, 44.0, 0.85), (22.0, 56.0, 0.95)];

struct Flake {
    kind: usize,
    x: f32,
    /// Where in its fall it starts (0..1).
    start: f32,
    speed: f32,
    sway: f32,
    pace: f32,
    turn: f32,
    /// How low it was a moment ago.
    was: f32,
}

struct Snow {
    hwnd: HWND,
    sprites: Sprites,
    flakes: Vec<Flake>,
    place: (i32, i32, i32, i32),
    scale: f32,
    born: Instant,
    shown: bool,
    /// Snow knocked off, tumbling down.
    bits: Vec<Bit>,
    next_bit: usize,
    last: f32,
}

#[derive(Clone, Copy)]
struct Bit {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

/// The most bits tumbling at once.
const BITS: usize = 24;

thread_local! {
    static SNOW: RefCell<Option<Snow>> = const { RefCell::new(None) };
}

/// The holidays: 1 December to 6 January.
fn season(month: u32, day: u32) -> bool {
    month == 12 || (month == 1 && day <= 6)
}

/// Whether it snows when you haven't chosen (Settings → Desktop → Snow).
pub fn by_default() -> bool {
    use chrono::Datelike;
    let d = chrono::Local::now();
    season(d.month(), d.day())
}

/// The width of one column of lying snow (DIPs).
const COL: f32 = 3.0;
/// The snow one flake of each kind brings (square DIPs).
const BRINGS: [f32; 4] = [10.0, 17.0, 28.0, 42.0];
/// How far around the pointer the snow goes (DIPs).
const BROOM: f32 = 10.0;

/// What snow lies on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On {
    Bar,
    Apps,
}

impl On {
    /// The most snow that can lie on it (DIPs).
    pub const fn most(self) -> f32 {
        match self {
            On::Bar => 52.0,
            On::Apps => 24.0,
        }
    }

    /// The most that shows now: under a maximized window's end, the bar's snow lies low.
    fn shows(self) -> f32 {
        if self == On::Bar && LOW.load(Ordering::Relaxed) { 10.0 } else { self.most() }
    }

    /// The steepest it lies, from one column to the next.
    fn steep(self) -> f32 {
        match self {
            On::Bar => 1.3,
            On::Apps => 2.4,
        }
    }
}

/// A maximized window is in front.
static LOW: AtomicBool = AtomicBool::new(false);

/// The snow on one thing: a height for every few pixels of its top edge.
struct Drift {
    on: On,
    key: String,
    /// Where it is on the screen (pixels), and the pixels in a DIP.
    left: f32,
    right: f32,
    top: f32,
    scale: f32,
    h: Vec<f32>,
    /// Fallen since it was last drawn.
    fresh: f32,
}

static DRIFTS: Mutex<Vec<Drift>> = Mutex::new(Vec::new());
/// Goes up when the snow on the bar / the apps should be drawn again.
static CHANGED: [AtomicU64; 2] = [AtomicU64::new(1), AtomicU64::new(1)];
static SNOWING: AtomicBool = AtomicBool::new(false);
/// Snow knocked off, about to tumble down (pixels).
static LOOSE: Mutex<Vec<(f32, f32)>> = Mutex::new(Vec::new());
static BROOM_WAS: Mutex<Option<((f32, f32), Instant)>> = Mutex::new(None);

/// Whether snow can lie on things now.
pub fn snowing() -> bool {
    SNOWING.load(Ordering::Relaxed)
}

/// Another number whenever the snow lying there looks different.
pub fn changed(on: On) -> u64 {
    CHANGED[on as usize].load(Ordering::Relaxed)
}

/// Thin at both ends of what it lies on, over `wide` DIPs.
fn ends(i: usize, n: usize, on: On) -> f32 {
    let wide = if on == On::Bar { 56.0 } else { 30.0 };
    let k = (((i as f32 + 0.5).min(n as f32 - i as f32 - 0.5)) * COL / wide).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

impl Drift {
    fn at(&self, px: f32) -> f32 {
        let x = ((px - self.left) / self.scale / COL - 0.5).clamp(0.0, (self.h.len() - 1) as f32);
        let i = (x as usize).min(self.h.len().saturating_sub(2));
        let f = x - i as f32;
        self.h[i] * (1.0 - f) + self.h.get(i + 1).copied().unwrap_or(self.h[i]) * f
    }

    /// `area` more snow at `px`: a small heap that slides down when it gets steep.
    fn add(&mut self, px: f32, area: f32) {
        let n = self.h.len();
        let mid = ((px - self.left) / self.scale / COL) as i64;
        for (k, part) in [(-2, 0.1), (-1, 0.22), (0, 0.36), (1, 0.22), (2, 0.1)] {
            if let Some(h) = usize::try_from(mid + k).ok().and_then(|i| self.h.get_mut(i)) {
                *h += area * part / COL;
            }
        }
        let (a, b) = ((mid - 24).clamp(0, n as i64 - 1) as usize, (mid + 24).clamp(0, n as i64 - 1) as usize);
        let most = self.on.steep();
        for _ in 0..3 {
            for i in a..b {
                let steep = self.h[i] - self.h[i + 1];
                if steep.abs() > most {
                    let slide = (steep.abs() - most) * 0.5 * steep.signum();
                    self.h[i] -= slide;
                    self.h[i + 1] += slide;
                }
            }
        }
        for i in a..=b {
            self.h[i] = self.h[i].min(self.on.most() * ends(i, n, self.on));
        }
        self.fresh += area;
    }

    fn roll_over(&mut self, px: f32, r: f32) -> f32 {
        let x = (px - self.left) / self.scale;
        let mut took = 0.0;
        for (i, h) in self.h.iter_mut().enumerate() {
            if ((i as f32 + 0.5) * COL - x).abs() < (r * 0.7).max(4.0) && *h > 0.8 {
                took += (*h - 0.8) * COL;
                *h = 0.8;
            }
        }
        took
    }

    /// The pointer goes through at `px`, moving to the side of `way`: takes the snow there,
    /// pushes some of it ahead, and says how much came off.
    fn sweep(&mut self, px: f32, way: f32) -> f32 {
        let n = self.h.len();
        let x = (px - self.left) / self.scale;
        let mut took = 0.0;
        for i in 0..n {
            let d = ((i as f32 + 0.5) * COL - x).abs();
            if d < BROOM + 4.0 {
                let left = self.h[i] * ((d - BROOM) / 4.0).clamp(0.0, 1.0);
                took += (self.h[i] - left) * COL;
                self.h[i] = left;
            }
        }
        if took > 0.5 && way.abs() > 0.5 {
            let ahead = px + way.signum() * (BROOM + 8.0) * self.scale;
            if ahead > self.left && ahead < self.right {
                let swept = self.h.clone();
                self.add(ahead, took * 0.4);
                // what is pushed doesn't slide back behind the pointer
                for (i, h) in self.h.iter_mut().enumerate() {
                    if ((i as f32 + 0.5) * COL - x).abs() < BROOM + 4.0 {
                        *h = h.min(swept[i]);
                    }
                }
            }
        }
        took
    }
}

/// Says where something snow can lie on is now (pixels on the screen). Snow already on it
/// stays: on the bar where it fell, on an icon it goes along.
pub fn lies_on(on: On, key: &str, left: f32, right: f32, top: f32, scale: f32) {
    let n = ((right - left) / scale / COL).ceil() as i64;
    if !snowing() || n < 7 {
        return;
    }
    let n = n as usize;
    let Ok(mut all) = DRIFTS.lock() else { return };
    let Some(d) = all.iter_mut().find(|d| d.on == on && d.key == key) else {
        // LUCENT_PROBE_SNOW=1 (testing): starts with some
        let some = if std::env::var_os("LUCENT_PROBE_SNOW").is_some() { 0.7 } else { 0.0 };
        let h = (0..n).map(|i| some * on.most() * ends(i, n, on) * (0.75 + 0.25 * (i as f32 * 0.21).sin())).collect();
        all.push(Drift { on, key: key.into(), left, right, top, scale, h, fresh: 0.0 });
        return;
    };
    if d.h.len() != n || (on == On::Bar && (d.left - left).abs() > 0.5) {
        let h = (0..n)
            .map(|i| {
                let px = left + (i as f32 + 0.5) * COL * scale;
                let old = if on == On::Apps { d.h.get(i).copied().unwrap_or(0.0) } else if px > d.left && px < d.right { d.at(px) } else { 0.0 };
                old.min(on.most() * ends(i, n, on))
            })
            .collect();
        d.h = h;
    }
    (d.left, d.right, d.top, d.scale) = (left, right, top, scale);
}

/// The icons there are: snow on others is forgotten.
pub fn only_apps(keys: &[&str]) {
    if let Ok(mut all) = DRIFTS.lock() {
        all.retain(|d| d.on != On::Apps || keys.contains(&d.key.as_str()));
    }
}

/// How high the snow on `key` reaches at `x` (pixels on the screen), and a DIP's pixels.
/// None: nothing is there, or not any more.
pub(super) fn surface(on: On, key: &str, x: f32) -> Option<f32> {
    let all = DRIFTS.lock().ok()?;
    let d = all.iter().find(|d| d.on == on && d.key == key && x > d.left && x < d.right)?;
    Some(d.top - d.at(x).min(on.shows()) * d.scale)
}

/// What something at `x` coming down from `was` to `y` lands on, and how high that is.
pub(super) fn under(x: f32, was: f32, y: f32) -> Option<(On, String, f32)> {
    let all = DRIFTS.lock().ok()?;
    all.iter().filter(|d| x > d.left && x < d.right).find_map(|d| {
        let surface = d.top - d.at(x).min(d.on.shows()) * d.scale;
        (was < surface + 6.0 * d.scale && y >= surface).then(|| (d.on, d.key.clone(), surface))
    })
}

/// A ball `r` DIPs big rolls over `key` at `x`: takes the snow it touches, a thin layer
/// stays. Says how much it took.
pub(super) fn gather(on: On, key: &str, x: f32, r: f32) -> f32 {
    let mut took = 0.0;
    if let Ok(mut all) = DRIFTS.lock() {
        if let Some(d) = all.iter_mut().find(|d| d.on == on && d.key == key) {
            took = d.roll_over(x, r);
        }
    }
    if took > 0.5 {
        redraw(on);
    }
    took
}

/// `area` of snow falls in a heap around `x`, `wide` DIPs to each side.
pub(super) fn heap(on: On, key: &str, x: f32, area: f32, wide: f32) {
    if let Ok(mut all) = DRIFTS.lock() {
        if let Some(d) = all.iter_mut().find(|d| d.on == on && d.key == key) {
            for (k, part) in [(-0.8, 0.12), (-0.4, 0.22), (0.0, 0.32), (0.4, 0.22), (0.8, 0.12)] {
                let px = x + k * wide * d.scale;
                if px > d.left && px < d.right {
                    d.add(px, area * part);
                }
            }
        }
    }
    redraw(on);
}

/// (testing) What snow lies on: the bar, else an icon; a place a little along it, its top,
/// and a DIP's pixels.
pub(super) fn some_place() -> Option<(On, String, f32, f32, f32)> {
    let all = DRIFTS.lock().ok()?;
    all.iter().find(|d| d.on == On::Bar).or(all.first()).map(|d| (d.on, d.key.clone(), d.left + (d.right - d.left) * 0.12, d.top, d.scale))
}

fn redraw(on: On) {
    CHANGED[on as usize].fetch_add(1, Ordering::Relaxed);
    match on {
        On::Bar => crate::native_bar::snow_swept(),
        On::Apps => super::wake(),
    }
}

/// Something at `y` pixels, a moment ago at `was`, comes down at `x`: does it land?
pub(super) fn land(x: f32, was: f32, y: f32, kind: usize) -> bool {
    let Ok(mut all) = DRIFTS.lock() else { return false };
    for d in all.iter_mut().filter(|d| x > d.left && x < d.right) {
        let surface = d.top - d.at(x) * d.scale;
        if was < surface && y >= surface {
            d.add(x, BRINGS[kind]);
            // drawn again once it makes a difference
            if d.fresh > (d.h.len() as f32 * COL * 0.05).max(9.0) {
                d.fresh = 0.0;
                CHANGED[d.on as usize].fetch_add(1, Ordering::Relaxed);
            }
            return true;
        }
    }
    false
}

/// The pointer moved: sweeps the snow it went through.
pub fn sweep() {
    if !snowing() {
        return;
    }
    let mut p = windows::Win32::Foundation::POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return;
    }
    let to = (p.x as f32, p.y as f32);
    let Some((from, at)) = BROOM_WAS.lock().ok().and_then(|mut w| w.replace((to, Instant::now()))) else { return };
    // not watched for a while: where it went meanwhile isn't known
    if from == to || at.elapsed().as_millis() > 250 {
        return;
    }
    // sideways through the snow: it rolls up into a ball
    let aside = (to.0 - from.0).abs() > (to.1 - from.1).abs();
    let ball = super::snowball::takes(to.0);
    let mut rolled = None;
    let mut touched = [false; 2];
    let mut fell: Vec<(f32, f32)> = Vec::new();
    if let Ok(mut all) = DRIFTS.lock() {
        let long = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
        for d in all.iter_mut() {
            let steps = ((long / (6.0 * d.scale)).ceil() as usize).clamp(1, 400);
            let mut free = None;
            for k in 1..=steps {
                let f = k as f32 / steps as f32;
                let (x, y) = (from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
                let edge = BROOM * d.scale;
                if x < d.left - edge || x > d.right + edge || y > d.top + 14.0 * d.scale || y < d.top - (d.at(x).min(d.on.shows()) + 4.0) * d.scale {
                    continue;
                }
                // an icon under one of your windows isn't touched
                if !*free.get_or_insert_with(|| d.on == On::Bar || on_desktop(p)) {
                    break;
                }
                let took = d.sweep(x, if ball { 0.0 } else { to.0 - from.0 });
                if took > 0.5 {
                    touched[d.on as usize] = true;
                    if aside {
                        let r = rolled.get_or_insert_with(|| (d.on, d.key.clone(), x, d.top, d.scale, 0.0));
                        (r.2, r.5) = (x, r.5 + took);
                        if ball {
                            continue;
                        }
                    }
                    let y = if d.on == On::Bar { d.top - 16.0 * d.scale } else { d.top + 6.0 * d.scale };
                    fell.extend((0..((took / 14.0).ceil() as usize).min(3)).map(|i| (x + (i as f32 - 1.0) * 7.0 * d.scale, y - i as f32 * 5.0 * d.scale)));
                }
            }
        }
    }
    if let Some((on, key, x, top, scale, took)) = rolled {
        super::snowball::roll(on, key, x, top, to.0 - from.0, took, scale);
    }
    if let Ok(mut l) = LOOSE.lock() {
        l.extend(fell);
        l.truncate(24);
    }
    if touched[On::Bar as usize] {
        CHANGED[On::Bar as usize].fetch_add(1, Ordering::Relaxed);
        crate::native_bar::snow_swept();
    }
    if touched[On::Apps as usize] {
        CHANGED[On::Apps as usize].fetch_add(1, Ordering::Relaxed);
        super::wake();
    }
}

/// Nothing but the desktop is under the pointer.
fn on_desktop(p: windows::Win32::Foundation::POINT) -> bool {
    unsafe {
        let h = WindowFromPoint(p);
        let mut name = [0u16; 64];
        let n = GetClassNameW(h, &mut name).max(0) as usize;
        String::from_utf16_lossy(&name[..n]) == "LucentNativeDesk"
    }
}

/// How far below the top of a rounded shape its edge is at `x` (its corners curve down).
pub fn corner_drop(x: f32, left: f32, right: f32, radius: f32) -> f32 {
    let d = (left + radius - x).max(x - (right - radius)).clamp(0.0, radius);
    radius - (radius * radius - d * d).sqrt()
}

/// The outline of the snow `h` high (at each x) between `left` and `right`: its surface on
/// top, an uneven lip below.
fn outline(left: f32, right: f32, seed: f32, step: f32, h: &dyn Fn(f32) -> f32, top: &dyn Fn(f32) -> f32) -> Vec<(f32, f32)> {
    let n = ((right - left) / step).ceil().max(2.0) as usize;
    let at = |i: usize| left + (right - left) * i as f32 / n as f32;
    let lip = |x: f32| {
        let k = (h(x) / 3.0).min(1.0);
        top(x) + k * (1.8 + 1.2 * (x / 9.0 + seed * 1.7).sin())
    };
    (0..=n).map(|i| (at(i), top(at(i)) - h(at(i)))).chain((0..=n).rev().map(|i| (at(i), lip(at(i))))).collect()
}

/// Draws the snow lying on `key`, whose top edge is `top(x)` from `left` to `right`.
pub fn draw_on(gfx: &Gfx, dc: &ID2D1DeviceContext, on: On, key: &str, (left, right): (f32, f32), seed: f32, step: f32, top: &dyn Fn(f32) -> f32) {
    let h: Vec<f32> = {
        let Ok(all) = DRIFTS.lock() else { return };
        match all.iter().find(|d| d.on == on && d.key == key) {
            Some(d) if d.h.len() > 1 => d.h.iter().map(|h| h.min(on.shows())).collect(),
            _ => return,
        }
    };
    if h.iter().all(|h| *h < 0.15) {
        return;
    }
    let height = |x: f32| {
        let k = ((x - left) / COL - 0.5).clamp(0.0, (h.len() - 1) as f32);
        let i = (k as usize).min(h.len() - 2);
        h[i] + (h[i + 1] - h[i]) * (k - i as f32)
    };
    let points = outline(left, right, seed, step, &height, top);
    let shade: Vec<(f32, f32)> = points.iter().enumerate().map(|(i, p)| (p.0, p.1 + if i > points.len() / 2 { (height(p.0) * 0.5).min(1.0) } else { 0.0 })).collect();
    // a blue shadow under it, so it shows on light things too
    if let Some(b) = gfx.solid(rgba(96, 134, 182, 0.55)) {
        gfx.fill_polygon(dc, &shade, &b.into());
    }
    let tall = h.iter().copied().fold(0.0f32, f32::max);
    if tall > 14.0 {
        // deep snow is a little blue further down
        let base = top((left + right) / 2.0);
        if let Some(b) = gfx.gradient((0.0, base - tall), (0.0, base + 2.0), &[(0.0, rgba(252, 254, 255, 1.0)), (0.45, rgba(246, 250, 255, 1.0)), (1.0, rgba(206, 222, 243, 1.0))]) {
            gfx.fill_polygon(dc, &points, &b.into());
        }
    } else if let Some(b) = gfx.solid(rgba(250, 253, 255, 1.0)) {
        gfx.fill_polygon(dc, &points, &b.into());
    }
}

/// How high the snow stands on the bar, for every `CELL` DIPs of it.
pub fn bar_heights() -> Vec<f32> {
    let Ok(all) = DRIFTS.lock() else { return Vec::new() };
    let Some(d) = all.iter().find(|d| d.on == On::Bar) else { return Vec::new() };
    d.h.chunks((CELL / COL) as usize).map(|c| c.iter().copied().fold(0.0f32, f32::max).min(On::Bar.shows())).collect()
}

pub const CELL: f32 = 24.0;

fn clear() {
    SNOWING.store(false, Ordering::Relaxed);
    if let Ok(mut all) = DRIFTS.lock() {
        all.clear();
    }
    for c in &CHANGED {
        c.fetch_add(1, Ordering::Relaxed);
    }
}

fn switched_on(app: &AppHandle) -> bool {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "dock_bar_prefs").ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("snow").and_then(|s| s.as_bool()))
        .unwrap_or_else(by_default)
}

/// Battery saver, or Windows' animations switched off: nothing should move by itself.
pub fn still() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p).is_ok() && p.SystemStatusFlag == 1 {
            return true;
        }
        let mut animations = windows::core::BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut animations as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        !animations.as_bool()
    }
}

/// Nobody would see it, or it's better left out: a game, a window over the whole (only)
/// screen, battery saver, or Windows' animations switched off.
pub(super) fn pointless() -> bool {
    if crate::game_mode::active() || crate::lyric_screen::is_open() || still() {
        return true;
    }
    unsafe {
        if GetSystemMetrics(SM_CMONITORS) > 1 {
            return false;
        }
        // a maximized window hides the desktop, unless it was made see-through
        let front = GetForegroundWindow();
        IsZoomed(front).as_bool() && GetWindowLongW(front, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 == 0
    }
}

/// Every couple of seconds, from the widgets' window: starts, stops and places the snow.
pub fn tick(app: &AppHandle, gfx: &Gfx, desk: HWND, scale: f32) {
    let on = switched_on(app);
    if on != snowing() {
        if on {
            SNOWING.store(true, Ordering::Relaxed);
            super::snowball::probe();
            // so the bar and the icons say where they are
            for c in &CHANGED {
                c.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            clear();
        }
    }
    // over a window that fills the screen, only a little of it stays
    let low = unsafe { IsZoomed(GetForegroundWindow()).as_bool() };
    if LOW.swap(low, Ordering::Relaxed) != low {
        CHANGED[On::Bar as usize].fetch_add(1, Ordering::Relaxed);
        crate::native_bar::snow_swept();
    }
    SNOW.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return };
        if !on {
            if let Some(old) = s.take() {
                old.destroy();
            }
            return;
        }
        let place = unsafe {
            (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN))
        };
        // the screens changed: start again at the new size
        if s.as_ref().is_some_and(|n| n.place != place || n.scale != scale) {
            if let Some(old) = s.take() {
                old.destroy();
            }
        }
        let show = !pointless();
        if s.is_none() && show {
            *s = Snow::create(gfx, place, scale);
        }
        if let Some(n) = s.as_mut() {
            n.show(show, desk);
        }
    });
}

/// The desktop is going away.
pub fn stop() {
    clear();
    SNOW.with(|s| {
        if let Some(old) = s.try_borrow_mut().ok().and_then(|mut s| s.take()) {
            old.destroy();
        }
    });
}

fn flakes(width: f32, height: f32) -> Vec<Flake> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let n = ((width * height / 24_000.0) as usize).clamp(30, 180);
    (0..n)
        .map(|_| {
            let kind = match rng.gen_range(0..100) {
                0..=44 => 0,
                45..=76 => 1,
                77..=92 => 2,
                _ => 3,
            };
            Flake {
                kind,
                x: rng.gen_range(0.0..width),
                start: rng.gen_range(0.0..1.0),
                speed: KINDS[kind].1 * rng.gen_range(0.8..1.25),
                sway: rng.gen_range(8.0..30.0),
                pace: rng.gen_range(0.3..0.9),
                turn: rng.gen_range(-0.6..0.6),
                was: f32::MAX,
            }
        })
        .collect()
}

impl Flake {
    /// Where it is `t` seconds in, on a `width`×`height` desktop, and how far it has turned.
    fn at(&self, t: f32, width: f32, height: f32) -> (f32, f32, f32) {
        let m = KINDS[3].0 * 2.0;
        let fall = (self.start * (height + 2.0 * m) + self.speed * t).rem_euclid(height + 2.0 * m) - m;
        // a light wind to the right, and each one sways on its own
        let x = (self.x + 6.0 * t + self.sway * (self.pace * t + self.start * 6.3).sin()).rem_euclid(width + 2.0 * m) - m;
        (x, fall, self.turn * t)
    }

    /// Puts it at (x, y) at `t`: it falls on from there.
    fn put(&mut self, x: f32, y: f32, t: f32, width: f32, height: f32) {
        let m = KINDS[3].0 * 2.0;
        let span = height + 2.0 * m;
        self.start = ((y + m - self.speed * t) / span).rem_euclid(1.0);
        self.x = (x + m - 6.0 * t - self.sway * (self.pace * t + self.start * 6.3).sin()).rem_euclid(width + 2.0 * m);
        self.was = y;
    }
}

impl Snow {
    fn create(gfx: &Gfx, place: (i32, i32, i32, i32), scale: f32) -> Option<Snow> {
        unsafe {
            let hinstance = GetModuleHandleW(None).ok()?;
            let class = w!("DesktopHubSnow");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinstance.into(), lpszClassName: class, ..Default::default() });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                class,
                w!(""),
                WS_POPUP,
                place.0,
                place.1,
                place.2,
                place.3,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .ok()?;
            // layered + transparent: clicks go straight through
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            let made = (|| {
                let mut sprites = Sprites::new(gfx, hwnd)?;
                for (i, (size, _, a)) in KINDS.iter().enumerate() {
                    sprites.picture(gfx, *size, scale, |dc| draw(gfx, dc, i, *size, *a))?;
                }
                let flakes = flakes(place.2 as f32 / scale, place.3 as f32 / scale);
                for f in &flakes {
                    sprites.add(gfx, f.kind)?;
                }
                for k in 0..BITS {
                    sprites.add(gfx, k % 2)?;
                    sprites.place(flakes.len() + k, &Matrix3x2::translation(-200.0, -200.0));
                }
                windows::core::Result::Ok((sprites, flakes))
            })();
            match made {
                Ok((sprites, flakes)) => Some(Snow { hwnd, sprites, flakes, place, scale, born: Instant::now(), shown: false, bits: vec![Bit { x: 0.0, y: f32::MAX, vx: 0.0, vy: 0.0 }; BITS], next_bit: 0, last: 0.0 }),
                Err(_) => {
                    let _ = DestroyWindow(hwnd);
                    None
                }
            }
        }
    }

    fn destroy(self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), 1);
            let _ = DestroyWindow(self.hwnd);
        }
    }

    fn show(&mut self, on: bool, desk: HWND) {
        unsafe {
            if on {
                // just above the widgets, under every app window
                let above = GetWindow(desk, GW_HWNDPREV).unwrap_or_default();
                if above != self.hwnd && !above.0.is_null() {
                    let _ = SetWindowPos(self.hwnd, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            if on != self.shown {
                self.shown = on;
                if on {
                    if let Ok(mut l) = LOOSE.lock() {
                        l.clear();
                    }
                    self.step();
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    SetTimer(Some(self.hwnd), 1, FRAME_MS, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), 1);
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
        }
    }

    fn step(&mut self) {
        let t = self.born.elapsed().as_secs_f32();
        let s = self.scale;
        let (w, h) = (self.place.2 as f32 / s, self.place.3 as f32 / s);
        let (ox, oy) = (self.place.0 as f32, self.place.1 as f32);
        // what the mouse knocked off tumbles down
        let dt = (t - self.last).clamp(0.0, 0.1);
        self.last = t;
        for (x, y) in LOOSE.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default() {
            let bit = &mut self.bits[self.next_bit];
            let (a, b): (f32, f32) = (rand::random(), rand::random());
            *bit = Bit { x: (x - ox) / s, y: (y - oy) / s, vx: (a - 0.5) * 70.0, vy: -20.0 - 50.0 * b };
            self.next_bit = (self.next_bit + 1) % BITS;
        }
        for (k, bit) in self.bits.iter_mut().enumerate() {
            if bit.y > h + 20.0 {
                continue;
            }
            bit.vy = (bit.vy + 420.0 * dt).min(260.0);
            bit.x += bit.vx * dt;
            bit.y += bit.vy * dt;
            self.sprites.place(self.flakes.len() + k, &Matrix3x2::translation(bit.x * s, bit.y * s));
        }
        for i in 0..self.flakes.len() {
            let (mut x, mut y, turn) = self.flakes[i].at(t, w, h);
            let (kind, was) = (self.flakes[i].kind, std::mem::replace(&mut self.flakes[i].was, y));
            // came down on something: it stays there, and another one starts from the sky
            if y > was && y - was < 60.0 && land(ox + x * s, oy + was * s, oy + y * s, kind) {
                y = -KINDS[3].0;
                x = rand::random::<f32>() * w;
                self.flakes[i].put(x, y, t, w, h);
            }
            let half = KINDS[kind].0 * s / 2.0;
            let (sin, cos) = turn.sin_cos();
            let m = Matrix3x2::translation(-half, -half) * Matrix3x2 { M11: cos, M12: sin, M21: -sin, M22: cos, M31: 0.0, M32: 0.0 } * Matrix3x2::translation(x * s, y * s);
            self.sprites.place(i, &m);
        }
        self.sprites.commit();
    }
}

/// One flake, `size` DIPs across: the small ones are soft dots, the big ones have six arms.
fn draw(gfx: &Gfx, dc: &ID2D1DeviceContext, kind: usize, size: f32, a: f32) {
    let c = size / 2.0;
    unsafe {
        if kind < 2 {
            if let Some(b) = gfx.radial((c, c), c, c, &[(0.0, rgba(255, 255, 255, a)), (0.45, rgba(255, 255, 255, a * 0.85)), (0.7, rgba(120, 160, 205, a * 0.35)), (1.0, rgba(120, 160, 205, 0.0))]) {
                let e = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { point: Vector2 { X: c, Y: c }, radiusX: c, radiusY: c };
                dc.FillEllipse(&e, &b);
            }
            return;
        }
        let Some(b) = gfx.solid(rgba(245, 250, 255, a)) else { return };
        let caps = gfx.round_caps();
        let r = c - 1.0;
        // a soft blue edge first, so it shows on a light wallpaper too
        let Some(edge) = gfx.solid(rgba(90, 135, 190, a * 0.4)) else { return };
        for (brush, wider) in [(&edge, 1.6), (&b, 0.0)] {
            let line = |x0: f32, y0: f32, x1: f32, y1: f32, w: f32| dc.DrawLine(Vector2 { X: x0, Y: y0 }, Vector2 { X: x1, Y: y1 }, brush, w + wider, caps.as_ref());
            for i in 0..6 {
                let dir = i as f32 * std::f32::consts::FRAC_PI_3;
                line(c, c, c + r * dir.cos(), c + r * dir.sin(), 1.1);
                // the little branches near the tip
                let (bx, by) = (c + r * 0.55 * dir.cos(), c + r * 0.55 * dir.sin());
                for side in [-1.0f32, 1.0] {
                    let d = dir + side * std::f32::consts::FRAC_PI_4;
                    line(bx, by, bx + r * 0.34 * d.cos(), by + r * 0.34 * d.sin(), 0.9);
                }
            }
        }
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            SNOW.with(|s| {
                if let Some(n) = s.try_borrow_mut().ok().as_mut().and_then(|s| s.as_mut()) {
                    if n.shown && n.hwnd == hwnd {
                        n.step();
                    }
                }
            });
            sweep();
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snows_only_for_the_holidays() {
        assert!(season(12, 1) && season(12, 25) && season(1, 6));
        assert!(!season(1, 7) && !season(11, 30) && !season(7, 14));
    }

    fn drift(n: usize) -> Drift {
        Drift { on: On::Bar, key: String::new(), left: 100.0, right: 100.0 + n as f32 * COL * 1.5, top: 500.0, scale: 1.5, h: vec![0.0; n], fresh: 0.0 }
    }

    #[test]
    fn snow_builds_up_where_it_falls() {
        let mut d = drift(60);
        d.add(235.0, 20.0);
        assert!(d.at(235.0) > 1.0 && d.at(110.0) == 0.0);
        for _ in 0..500 {
            d.add(235.0, 20.0);
        }
        // never more than there is room for, and nothing steep
        assert!(d.h.iter().all(|h| (0.0..=On::Bar.most()).contains(h)));
        assert!(d.at(235.0) > 25.0, "{}", d.at(235.0));
        // on an icon too, a real heap
        let mut a = Drift { on: On::Apps, ..drift(22) };
        for i in 0..900 {
            a.add(102.0 + (i * 37 % 95) as f32, 17.0);
        }
        assert!(a.at(149.0) > 14.0, "{}", a.at(149.0));
        assert_eq!((corner_drop(50.0, 0.0, 100.0, 16.0), corner_drop(0.0, 0.0, 100.0, 16.0)), (0.0, 16.0));
        for (x, y) in outline(0.0, 180.0, 3.0, 2.0, &|x| d.h[((x / COL) as usize).min(59)], &|_| 100.0) {
            assert!((0.0..=180.0).contains(&x) && (100.0 - On::Bar.most()..=104.0).contains(&y), "{x} {y}");
        }
    }

    #[test]
    fn the_mouse_sweeps_it() {
        let mut d = drift(60);
        d.h = (0..60).map(|i| 6.0 * ends(i, 60, On::Apps)).collect();
        let before: f32 = d.h.iter().sum();
        let first = d.sweep(235.0, 8.0);
        assert!(first > 20.0);
        assert!(d.at(235.0) < 0.3 && d.at(180.0) > 5.0);
        // some went ahead, the rest fell off
        let after: f32 = d.h.iter().sum();
        assert!(after < before && d.at(235.0 + 18.0 * 1.5) > 6.0);
        // and it stays clean behind it
        assert!(d.sweep(235.0, 0.0) < first * 0.1);
    }

    #[test]
    fn a_flake_goes_on_from_where_it_is_put() {
        let mut f = flakes(1700.0, 1060.0).remove(0);
        f.put(400.0, 300.0, 77.0, 1700.0, 1060.0);
        let (x, y, _) = f.at(77.0, 1700.0, 1060.0);
        assert!((x - 400.0).abs() < 0.1 && (y - 300.0).abs() < 0.1);
        assert!(f.at(78.0, 1700.0, 1060.0).1 > y);
    }

    #[test]
    fn flakes_stay_around_the_screen() {
        for f in flakes(1700.0, 1060.0) {
            for t in [0.0, 1.0, 60.0, 5000.0] {
                let (x, y, _) = f.at(t, 1700.0, 1060.0);
                assert!((-44.0..=1744.0).contains(&x) && (-44.0..=1104.0).contains(&y));
            }
        }
    }
}
