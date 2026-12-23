//! Snow on the desktop for the holidays: it falls over the wallpaper and the widgets, behind
//! your windows, and lets every click through.
//!
//! It also settles, slowly, on the desktop's app icons and on the taskbar.
//!
//! It costs next to nothing: four tiny pictures of flakes are drawn once, and each flake is
//! a small layer Windows' compositor moves around. Nothing is redrawn, and nothing runs at
//! all while the desktop can't be seen, in a game, or on battery saver.

use crate::native_bar::gfx::{rgba, Gfx, Sprites};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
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
}

struct Snow {
    hwnd: HWND,
    sprites: Sprites,
    flakes: Vec<Flake>,
    place: (i32, i32, i32, i32),
    scale: f32,
    born: Instant,
    shown: bool,
}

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

/// When snow began to settle (milliseconds since 1970; 0: none lies).
static SETTLING: AtomicU64 = AtomicU64::new(0);
/// How long it takes to pile up, and how much lies there from the start.
const PILE_MS: f32 = 15.0 * 60_000.0;
const PILE_FIRST: f32 = 0.4;
/// The most a pile rises above what it lies on (DIPs).
pub const PILE_H: f32 = 6.0;

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// How much snow lies on things: 0 none … 1 all of it. It changes in 20 small steps, so
/// what it lies on is redrawn a few times an hour, not all the time.
pub fn lying() -> f32 {
    match SETTLING.load(Ordering::Relaxed) {
        0 => 0.0,
        since => piled(now_ms().saturating_sub(since)),
    }
}

fn piled(ms: u64) -> f32 {
    let k = (ms as f32 / PILE_MS).min(1.0);
    ((PILE_FIRST + (1.0 - PILE_FIRST) * k) * 20.0).round() / 20.0
}

/// How far below the top of a rounded shape its edge is at `x` (its corners curve down).
pub fn corner_drop(x: f32, left: f32, right: f32, radius: f32) -> f32 {
    let d = (left + radius - x).max(x - (right - radius)).clamp(0.0, radius);
    radius - (radius * radius - d * d).sqrt()
}

/// The outline of a pile between `left` and `right`: soft mounds on top, an uneven lip below.
fn pile(left: f32, right: f32, amount: f32, seed: f32, step: f32, top: &dyn Fn(f32) -> f32) -> Vec<(f32, f32)> {
    let n = ((right - left) / step).ceil().max(2.0) as usize;
    let at = |i: usize| left + (right - left) * i as f32 / n as f32;
    // thin at both ends
    let ends = |x: f32| {
        let k = ((x - left).min(right - x) / 14.0).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let mound = |x: f32| top(x) - PILE_H * amount * ends(x) * (0.66 + 0.22 * (x / 17.0 + seed).sin() + 0.12 * (x / 7.0 + seed * 2.3).sin());
    let lip = |x: f32| top(x) + amount * (0.4 + ends(x) * (2.0 + 1.5 * (x / 9.0 + seed * 1.7).sin()));
    (0..=n).map(|i| (at(i), mound(at(i)))).chain((0..=n).rev().map(|i| (at(i), lip(at(i))))).collect()
}

/// Draws the snow lying on something whose top edge is `top(x)`, from `left` to `right`.
pub fn draw_pile(gfx: &Gfx, dc: &ID2D1DeviceContext, left: f32, right: f32, amount: f32, seed: f32, step: f32, top: &dyn Fn(f32) -> f32) {
    if amount <= 0.0 || right - left < 20.0 {
        return;
    }
    let points = pile(left, right, amount, seed, step, top);
    let shade: Vec<(f32, f32)> = points.iter().map(|p| (p.0, p.1 + 1.0)).collect();
    // a blue shadow under it, so it shows on light things too
    if let Some(b) = gfx.solid(rgba(96, 134, 182, 0.55)) {
        gfx.fill_polygon(dc, &shade, &b.into());
    }
    if let Some(b) = gfx.solid(rgba(250, 253, 255, 1.0)) {
        gfx.fill_polygon(dc, &points, &b.into());
    }
}

fn switched_on(app: &AppHandle) -> bool {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "dock_bar_prefs").ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("snow").and_then(|s| s.as_bool()))
        .unwrap_or_else(by_default)
}

/// Nobody would see it, or it's better left out: a game, a window over the whole (only)
/// screen, battery saver, or Windows' animations switched off.
fn pointless() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    if crate::game_mode::active() || crate::lyric_screen::is_open() {
        return true;
    }
    unsafe {
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p).is_ok() && p.SystemStatusFlag == 1 {
            return true;
        }
        let mut animations = windows::core::BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut animations as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        if !animations.as_bool() {
            return true;
        }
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
    if !on {
        SETTLING.store(0, Ordering::Relaxed);
    } else if SETTLING.load(Ordering::Relaxed) == 0 {
        SETTLING.store(now_ms(), Ordering::Relaxed);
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
    SETTLING.store(0, Ordering::Relaxed);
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
                windows::core::Result::Ok((sprites, flakes))
            })();
            match made {
                Ok((sprites, flakes)) => Some(Snow { hwnd, sprites, flakes, place, scale, born: Instant::now(), shown: false }),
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

    fn step(&self) {
        let t = self.born.elapsed().as_secs_f32();
        let s = self.scale;
        let (w, h) = (self.place.2 as f32 / s, self.place.3 as f32 / s);
        for (i, f) in self.flakes.iter().enumerate() {
            let (x, y, turn) = f.at(t, w, h);
            let half = KINDS[f.kind].0 * s / 2.0;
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
                if let Some(n) = s.try_borrow().ok().as_ref().and_then(|s| s.as_ref()) {
                    if n.shown && n.hwnd == hwnd {
                        n.step();
                    }
                }
            });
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

    #[test]
    fn piles_grow_and_stay_on_the_edge() {
        assert_eq!((piled(0), piled(PILE_MS as u64), piled(u64::MAX / 2)), (PILE_FIRST, 1.0, 1.0));
        assert_eq!((corner_drop(50.0, 0.0, 100.0, 16.0), corner_drop(0.0, 0.0, 100.0, 16.0)), (0.0, 16.0));
        for (x, y) in pile(0.0, 62.0, 1.0, 3.0, 2.0, &|_| 100.0) {
            assert!((0.0..=62.0).contains(&x) && (100.0 - PILE_H..=104.0).contains(&y), "{x} {y}");
        }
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
