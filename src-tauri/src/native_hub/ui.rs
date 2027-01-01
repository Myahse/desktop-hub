//! A small immediate-mode toolkit for the native Hub: each frame the pages describe
//! what they show, and the same calls answer whether something was clicked. Drawn
//! with the bar's engine (Direct2D + DirectWrite), so it looks and moves the same.

use super::behind::{known, Wall, Watch};
use super::lens::{Place, Rim};
use crate::native_bar::gfx::{rect, rgba, rounded, Gfx, Layer, Sheet};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED};
use windows_numerics::Matrix3x2;

pub type C = (u8, u8, u8, f32);

/// The Hub's black glass.
pub mod th {
    use super::C;
    pub const TINT: C = (10, 10, 14, 0.78);
    pub const SIDEBAR: C = (255, 255, 255, 0.035);
    pub const CARD: C = (255, 255, 255, 0.055);
    pub const CARD_HOVER: C = (255, 255, 255, 0.09);
    pub const EDGE: C = (255, 255, 255, 0.09);
    pub const RIM: C = (255, 255, 255, 0.16);
    pub const TEXT: C = (255, 255, 255, 0.95);
    pub const SOFT: C = (235, 235, 245, 0.72);
    pub const MUTED: C = (235, 235, 245, 0.48);
    pub const ACCENT: C = (96, 165, 255, 1.0);
    pub const GOOD: C = (48, 209, 88, 1.0);
    pub const BAD: C = (255, 105, 97, 1.0);
    pub const FIELD: C = (0, 0, 0, 0.28);
}

static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// "Glass windows": the Hub, Music, Games, Tasks, Goals and Code let what is behind them show, frosted.
pub fn glass() -> bool {
    GLASS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Reads the choice again (a window opens, or it was just changed).
pub fn read_glass(app: &tauri::AppHandle) {
    use tauri::Manager;
    let on = app
        .try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "dock_bar_prefs").ok())
        .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
        .and_then(|v| v.get("hubGlass")?.as_bool())
        .unwrap_or(true);
    GLASS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Clear glass: nothing at all behind a window but what is really there, sharp, with no
/// blur, and no frame of Windows' own (so no dark shadow either; the window rounds itself, see
/// `shape`). Off: Windows' acrylic for the Hub (`milky`), nothing for the windows that paint
/// their own ground.
pub fn clear_behind(hwnd: windows::Win32::Foundation::HWND, milky: bool) {
    use windows::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_NCRENDERING_POLICY, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_WINDOW_CORNER_PREFERENCE};
    let on = glass();
    unsafe {
        let m = if on { 0 } else { -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &windows::Win32::UI::Controls::MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m });
        let backdrop: i32 = if !on && milky { 3 } else { 1 };
        let (frame, corners): (i32, i32) = if on { (1, 1) } else { (0, 2) };
        for (what, value) in [(DWMWA_SYSTEMBACKDROP_TYPE, backdrop), (DWMWA_NCRENDERING_POLICY, frame), (DWMWA_WINDOW_CORNER_PREFERENCE, corners)] {
            let _ = DwmSetWindowAttribute(hwnd, what, &value as *const _ as _, 4);
        }
    }
}

/// Rounds a glass window of `w`×`h` pixels (`whole`: it fills the screen, so it isn't), which
/// is about to be painted.
pub fn shape(layer: &mut Layer, (w, h): (u32, u32), scale: f32, whole: bool) {
    RIMS.with_borrow_mut(|r| r.clear());
    BENDS.set(glass());
    let r = if glass() && !whole { 20.0 } else { 0.0 };
    ROUND.set(r);
    layer.cut_round(w, h, (r * scale) as u32);
}

/// The wallpaper is a bright one: the glass is milky white, with dark writing.
static BRIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// What is being painted now stands on white glass (each window has its own thread).
    static WHITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Another window lies behind this thread's one: the glass goes by how bright that is,
    /// not by the wallpaper.
    static THICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How bright it is behind it then, how much that varies, and whether dark writing suits it.
    static SEEN: std::cell::Cell<Option<(f32, f32)>> = const { std::cell::Cell::new(None) };
    static PALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How round the window being painted is.
    static ROUND: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    /// The pieces of glass of the page being painted, and whether what comes next bends the
    /// wallpaper (not what stands on a picture).
    static RIMS: std::cell::RefCell<Vec<Rim>> = const { std::cell::RefCell::new(Vec::new()) };
    static BENDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The app windows behind it, the nearest first (left, top, right, bottom on the screen).
    static WORDS: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static BEHIND: std::cell::RefCell<Vec<(isize, [i32; 4])>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The bent rims, on a picture of their own under the page: a window being moved draws
/// only these again.
pub struct Back {
    pub layer: Layer,
    sheet: Sheet,
    shown: Option<(Vec<Rim>, Vec<Place>, (u32, u32))>,
    watch: Watch,
    /// Something looks different behind it since its brightness was last looked at.
    stale: bool,
}

impl Back {
    pub fn new(gfx: &Gfx, hwnd: windows::Win32::Foundation::HWND) -> windows::core::Result<Self> {
        let layer = Layer::new(gfx, hwnd)?;
        Ok(Self { sheet: Sheet { on: layer.root.clone(), surface: None }, layer, shown: None, watch: Watch::default(), stale: true })
    }

    /// On TIMER_BEHIND: is there another window behind it now, or a brighter or darker one?
    /// True if it has to paint again.
    pub fn look(&mut self, hwnd: windows::Win32::Foundation::HWND, gfx: &Gfx, images: &Images) -> bool {
        let changed = look_behind(hwnd);
        if !THICK.get() {
            self.stale = true;
            return changed;
        }
        let mut win = windows::Win32::Foundation::RECT::default();
        if !self.stale || unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut win) }.is_err() {
            return changed;
        }
        let live: Vec<_> = self.watch.pieces((win.left, win.top)).into_iter().map(|l| (l.1, l.2)).collect();
        let (Some(lens), Some((_, places, size))) = (images.wall.as_ref().and_then(|w| w.lens.as_ref()), &self.shown) else { return changed };
        if !BEHIND.with_borrow(|b| self.watch.pieces((win.left, win.top)).iter().any(|l| b.iter().any(|w| w.0 == l.0))) {
            // (its picture is still on its way)
            return changed;
        }
        let Ok(now) = lens.bright(gfx, [0.0, 0.0, size.0 as f32, size.1 as f32], places[0], &live) else { return changed };
        self.stale = false;
        if !differs(SEEN.get(), now) {
            return changed;
        }
        SEEN.set(Some(now));
        PALE.set(pale_over(now.0, PALE.get()));
        true
    }

    /// Bends the wallpaper behind the pieces of glass last painted. `to`: where the window is
    /// about to be moved, so that both are seen at once.
    pub fn draw(&mut self, hwnd: windows::Win32::Foundation::HWND, gfx: &Gfx, images: &mut Images, to: Option<(i32, i32)>) {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic};
        if !glass() {
            images.wall = None;
            self.watch.clear();
            if self.shown.take().is_some() {
                let _ = unsafe { self.layer.root.SetContent(None) };
                self.sheet.surface = None;
            }
            return;
        }
        let (mut win, mut info) = (RECT::default(), MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() });
        unsafe {
            if IsIconic(hwnd).as_bool() || GetWindowRect(hwnd, &mut win).is_err() {
                self.watch.clear();
                return;
            }
            let (w, h) = (win.right - win.left, win.bottom - win.top);
            if let Some((x, y)) = to {
                win = RECT { left: x, top: y, right: x + w, bottom: y + h };
            }
            if w < 1 || h < 1 || !GetMonitorInfoW(MonitorFromRect(&win, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
                return;
            }
        }
        let wall = images.wall.get_or_insert_with(|| {
            // (looked at again: what was drawn went with the old one)
            self.shown = None;
            Wall::load(gfx)
        });
        if to.is_some() {
            // (it may come over another window at any moment, and has to bend it at once)
            BEHIND.set(covered(hwnd).1);
        }
        let m = info.rcMonitor;
        let at = (win.left, win.top);
        if crate::lyric_desk::shows() {
            // (the lyrics are behind it: seen through it as they are)
            if self.shown.take().is_some() {
                let _ = unsafe { self.layer.root.SetContent(None) };
                self.sheet.surface = None;
                let _ = unsafe { gfx.raw().1.Commit() };
            }
            return;
        }
        let (Some(lens), Some(place)) = (&wall.lens, wall.place(&m, at)) else { return };
        let want = BEHIND.with_borrow(|b| wanted(b, win));
        let fresh = self.watch.follow(gfx, hwnd, &want);
        let live = self.watch.pieces(at);
        let rims: Vec<Rim> = RIMS.with_borrow(|all| BEHIND.with_borrow(|behind| known(all, behind, &live, at)));
        let places: Vec<Place> = std::iter::once(place).chain(live.iter().map(|l| l.2)).collect();
        let live: Vec<_> = live.into_iter().map(|l| (l.1, l.2)).collect();
        let size = ((win.right - win.left) as u32, (win.bottom - win.top) as u32);
        if !fresh && self.shown.as_ref().is_some_and(|s| s.0 == rims && s.1 == places && s.2 == size) {
            return;
        }
        if lens.draw(gfx, &mut self.sheet, size, &rims, None, place, &live, light_at(&win, &m)).is_ok() {
            self.shown = Some((rims, places, size));
            self.stale = true;
            let _ = unsafe { gfx.raw().1.Commit() };
        }
    }
}

/// The light turns along the edges as the glass goes from one side of the screen to the other.
pub fn light_at(win: &windows::Win32::Foundation::RECT, m: &windows::Win32::Foundation::RECT) -> (f32, f32) {
    let across = (win.left + win.right - m.left - m.right) as f32 / (m.right - m.left).max(1) as f32;
    let turned = std::f32::consts::FRAC_PI_4 + across.clamp(-1.0, 1.0) * 0.9;
    (turned.cos(), turned.sin())
}

/// What glass at `win` has to follow: the two nearest windows behind it, and the desktop
/// where one of its icons or widgets shows there.
pub fn wanted(behind: &[(isize, [i32; 4])], win: windows::Win32::Foundation::RECT) -> Vec<(isize, windows::Win32::Foundation::RECT)> {
    let mut want: Vec<_> = behind.iter().take(2).map(|w| (w.0, win)).collect();
    let hidden = behind.iter().any(|(_, w)| w[0] <= win.left && w[1] <= win.top && w[2] >= win.right && w[3] >= win.bottom);
    if !hidden && crate::native_desk::shows_at(&win) {
        want.push((crate::native_desk::window(), win));
    }
    want
}

/// How Windows lays the wallpaper out (Settings → Personalization): 10 fill, 6 fit, 2 stretch…
pub fn wallpaper_style() -> u32 {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buf = [0u16; 8];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), w!("WallpaperStyle"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) }.is_ok();
    let text = String::from_utf16_lossy(&buf);
    if ok { text.trim_end_matches('\0').parse().unwrap_or(10) } else { 10 }
}

/// Pixels of the screen per pixel of the picture, and where its corner is on the screen.
/// None: laid out some other way (tiled, spread over several screens): nothing is bent.
pub fn wall_fit(style: u32, pic: (f32, f32), screen: (f32, f32)) -> Option<((f32, f32), (f32, f32))> {
    if pic.0 < 1.0 || pic.1 < 1.0 {
        return None;
    }
    let (x, y) = (screen.0 / pic.0, screen.1 / pic.1);
    let k = match style {
        10 => (x.max(y), x.max(y)),
        6 => (x.min(y), x.min(y)),
        2 => (x, y),
        _ => return None,
    };
    Some((k, ((screen.0 - pic.0 * k.0) / 2.0, (screen.1 - pic.1 * k.1) / 2.0)))
}

/// The timer (a few times a second, while the window is open) on which it calls `look_behind`.
pub const TIMER_BEHIND: usize = 77;

/// Is there another window behind `hwnd` now? True if that changed (it has to paint again).
/// Only where windows are is looked at, never what they show.
fn look_behind(hwnd: windows::Win32::Foundation::HWND) -> bool {
    let (thick, now) = if glass() { covered(hwnd) } else { (false, Vec::new()) };
    // (the lyrics came or went, or turned light or dark)
    let words = crate::lyric_desk::bright();
    let same = BEHIND.with_borrow(|b| *b == now) && WORDS.replace(words) == words;
    if !thick {
        SEEN.set(None);
    } else if SEEN.get().is_none() {
        PALE.set(!now.first().is_some_and(|w| says_dark(w.0)));
    }
    BEHIND.set(now);
    THICK.replace(thick) != thick || !same
}

/// Does this window call itself a dark one, or are apps dark on this PC? A guess, until its
/// picture is there (or where there is none to be had).
pub fn says_dark(hwnd: isize) -> bool {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let mut dark = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(windows::Win32::Foundation::HWND(hwnd as *mut _), DWMWA_USE_IMMERSIVE_DARK_MODE, &mut dark as *mut _ as *mut _, 4) };
    let mut light = 1u32;
    let mut size = 4u32;
    unsafe {
        use windows::core::w;
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut _ as _), Some(&mut size));
    }
    dark != 0 || light == 0
}

/// Is `now` another brightness than `was`, enough for the glass to change? (A film flickers.)
pub fn differs(was: Option<(f32, f32)>, now: (f32, f32)) -> bool {
    was.is_none_or(|w| (w.0 - now.0).abs() > 0.05 || (w.1 - now.1).abs() > 0.05)
}

/// Dark writing over something this bright? In between, it stays as it `was`.
pub fn pale_over(mean: f32, was: bool) -> bool {
    if was { mean > 0.4 } else { mean > 0.5 }
}

/// How much tint (white under dark writing, `pale`; else dark blue) writing needs to read
/// over what is `seen` (how bright, how much that varies): none where it reads as it is.
pub fn tint_for(seen: Option<(f32, f32)>, pale: bool) -> f32 {
    let Some((mean, varies)) = seen else { return 0.5 };
    if pale {
        let dark = (mean - 0.6 * varies).clamp(0.0, 0.99);
        ((0.62 - dark) / (1.0 - dark)).clamp(0.0, 0.7)
    } else {
        let light = (mean + 0.6 * varies).clamp(0.01, 1.0);
        (1.0 - 0.3 / light).clamp(0.0, 0.7)
    }
}

/// The app windows behind `hwnd` (where they are), and whether they fill much of it.
pub fn covered(hwnd: windows::Win32::Foundation::HWND) -> (bool, Vec<(isize, [i32; 4])>) {
    let (mut thick, mut found) = (false, Vec::new());
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::IntersectRect;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let mut mine = RECT::default();
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || GetWindowRect(hwnd, &mut mine).is_err() {
            return (false, found);
        }
        let area = |r: &RECT| (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
        let mut at = GetWindow(hwnd, GW_HWNDNEXT);
        while let Ok(h) = at {
            at = GetWindow(h, GW_HWNDNEXT);
            // (what isn't an app's window: overlays, widgets, bars, the pet, the desktop)
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) != 0 || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                continue;
            }
            let (mut r, mut both) = (RECT::default(), RECT::default());
            if GetWindowRect(h, &mut r).is_err() || !IntersectRect(&mut both, &mine, &r).as_bool() {
                continue;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            let mut name = [0u16; 32];
            let n = GetClassNameW(h, &mut name) as usize;
            let name = String::from_utf16_lossy(&name[..n]);
            if cloaked == 0 && !matches!(name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                thick |= area(&both) * 8 >= area(&mine);
                found.push((h.0 as isize, [r.left, r.top, r.right, r.bottom]));
                // (all of it is covered: what is further back doesn't show)
                if area(&both) == area(&mine) {
                    break;
                }
            }
        }
    }
    (thick, found)
}

/// The wallpaper's own colour (0xRRGGBB): glass takes on what is around it.
static AROUND: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3C82E6);

/// Looks at the wallpaper: which glass suits it?
pub fn read_wallpaper(gfx: &Gfx) {
    use std::sync::atomic::Ordering::Relaxed;
    let bytes = crate::desktop_icons::wallpaper_path().and_then(|p| std::fs::read(p).ok());
    BRIGHT.store(bytes.as_ref().and_then(|b| gfx.light_of(b)).is_some_and(|l| l > 0.6), Relaxed);
    if let Some((r, g, b)) = bytes.as_ref().and_then(|b| gfx.accent_of(b)) {
        AROUND.store((r as u32) << 16 | (g as u32) << 8 | b as u32, Relaxed);
    }
}

/// Is the wallpaper a bright one (as `read_wallpaper` last saw it)?
pub fn bright() -> bool {
    // (the lyrics may lie over it)
    if let Some(b) = crate::lyric_desk::bright() {
        return b;
    }
    BRIGHT.load(std::sync::atomic::Ordering::Relaxed)
}

fn around(a: f32) -> D2D1_COLOR_F {
    let c = AROUND.load(std::sync::atomic::Ordering::Relaxed);
    rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}

fn white() -> bool {
    WHITE.get()
}

/// Until the next call, what is painted stands on a picture (`true`): white writing. Gives
/// back what to pass to `off_picture`.
pub fn on_picture() -> bool {
    WHITE.replace(false)
}

pub fn off_picture(was: bool) {
    WHITE.set(was);
}

/// The colour writing takes on the glass it stands on.
fn ink(c: C) -> C {
    if !glass() {
        return c;
    }
    // (by colour, not by strength: what fades in or out keeps doing so)
    let is = |t: C| (c.0, c.1, c.2) == (t.0, t.1, t.2);
    if white() {
        let light = 0.3 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
        return match c {
            // (pure white is only written on something coloured)
            (255, 255, 255, 1.0) => c,
            _ if c.0 >= 225 && c.1 >= 225 && c.2 >= 225 => (14, 26, 56, c.3.max(0.0).powf(0.35)),
            _ if is(th::ACCENT) => (0, 88, 208, c.3),
            _ if is(th::GOOD) => (0, 118, 50, c.3),
            _ if is(th::BAD) => (196, 32, 28, c.3),
            _ if light > 110.0 => {
                let k = 100.0 / light;
                ((c.0 as f32 * k) as u8, (c.1 as f32 * k) as u8, (c.2 as f32 * k) as u8, c.3)
            }
            _ => c,
        };
    }
    match c {
        _ if is(th::SOFT) => (249, 251, 255, c.3.max(0.0).powf(0.2)),
        _ if is(th::ACCENT) => (200, 228, 255, c.3),
        _ if is(th::GOOD) => (120, 240, 150, c.3),
        _ if is(th::BAD) => (255, 168, 160, c.3),
        _ => c,
    }
}

/// Faint whites (lines, tracks, highlights) would be lost on white glass: faint blues there.
fn faint(c: C) -> C {
    match c {
        (255, 255, 255, a) if white() && a < 0.45 => (20, 52, 120, a * 0.9),
        // (and the dark wells that things sit in are pale ones)
        (0, 0, 0, a) if white() && a < 0.45 => (255, 255, 255, 0.45),
        _ => c,
    }
}

pub fn col(c: C) -> D2D1_COLOR_F {
    rgba(c.0, c.1, c.2, c.3)
}

pub fn fade(c: C, a: f32) -> C {
    (c.0, c.1, c.2, c.3 * a)
}

pub fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn id(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// What the pointer and keyboard did since the last frame.
#[derive(Default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub down: bool,
    pub down_at: Option<(f32, f32)>,
    /// A press and release in the same place, this frame.
    pub click: Option<(f32, f32)>,
    pub double: bool,
    pub right_click: Option<(f32, f32)>,
    pub wheel: f32,
    pub chars: Vec<char>,
    pub keys: Vec<u16>,
    pub ctrl: bool,
    pub shift: bool,
}

impl Input {
    pub fn end_frame(&mut self) {
        self.click = None;
        self.double = false;
        self.right_click = None;
        self.wheel = 0.0;
        self.chars.clear();
        self.keys.clear();
    }
}

/// What lasts between frames: focus, scroll positions, caret blink.
#[derive(Default)]
pub struct UiState {
    pub focus: Option<u64>,
    pub scroll: HashMap<u64, (f32, f32)>,
    pub caret_at: Option<Instant>,
    /// Smoothed values for small animations, by key.
    pub anim: HashMap<u64, f32>,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Btn {
    Primary,
    Ghost,
    Danger,
    /// Highlighted while on (a toggle written as a button).
    On,
}

// —— Images from the web or files, loaded on a worker ——

pub enum Img {
    Loading,
    Ready(ID2D1Bitmap1),
    Failed,
}

pub struct Images {
    /// The wallpaper, for the glass to bend, and how it is laid out.
    wall: Option<Wall>,
    map: HashMap<String, Img>,
    /// The frame each picture was last drawn in, and the frame now.
    used: HashMap<String, u64>,
    frame: u64,
    tx: mpsc::Sender<String>,
    /// Asks for another frame.
    again: Arc<dyn Fn() + Send + Sync>,
    inbox: Arc<Mutex<Vec<(String, Option<Vec<u8>>)>>>,
}

impl Images {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let again = wake.clone();
        let (tx, rx) = mpsc::channel::<String>();
        let inbox: Arc<Mutex<Vec<(String, Option<Vec<u8>>)>>> = Arc::new(Mutex::new(Vec::new()));
        let out = inbox.clone();
        std::thread::spawn(move || {
            let client = reqwest::blocking::Client::builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DesktopHub/1.0")
                .timeout(std::time::Duration::from_secs(12))
                .build()
                .ok();
            while let Ok(url) = rx.recv() {
                let bytes = fetch(&client, sized(&url).1);
                if let Ok(mut v) = out.lock() {
                    v.push((url, bytes));
                }
                wake();
            }
        });
        Self { wall: None, map: HashMap::new(), used: HashMap::new(), frame: 0, tx, again, inbox }
    }

    /// Takes finished downloads; true when something new is ready.
    pub fn take(&mut self, gfx: &Gfx) -> bool {
        let done: Vec<_> = match self.inbox.lock() {
            // a few at a time: the graphics driver opens a big buffer for each one that is
            // sent up in the same frame, and keeps them
            Ok(mut v) => {
                let n = v.len().min(AT_ONCE);
                v.drain(..n).collect()
            }
            Err(_) => Vec::new(),
        };
        if self.inbox.lock().is_ok_and(|v| !v.is_empty()) {
            (self.again)();
        }
        let any = !done.is_empty();
        for (url, bytes) in done {
            let most = sized(&url).0;
            let img = bytes.and_then(|b| gfx.decode_max(&b, most)).map(Img::Ready).unwrap_or(Img::Failed);
            self.map.insert(url, img);
        }
        if self.map.len() > 300 {
            self.map.retain(|_, v| !matches!(v, Img::Failed));
        }
        for url in too_many(&self.used, self.frame, KEEP) {
            self.used.remove(&url);
            self.forget(&url);
        }
        self.frame += 1;
        any
    }

    /// Forgets the decoded pictures (the Hub is hidden); they load again when shown.
    pub fn clear(&mut self) {
        self.wall = None;
        self.map.retain(|_, v| matches!(v, Img::Loading));
        self.used.clear();
    }

    /// Lets go of one picture.
    pub fn forget(&mut self, url: &str) {
        if matches!(self.map.get(url), Some(Img::Ready(_))) {
            self.map.remove(url);
        }
    }

    pub fn get(&mut self, url: &str) -> Option<ID2D1Bitmap1> {
        if url.is_empty() {
            return None;
        }
        match self.map.get(url) {
            Some(Img::Ready(b)) => {
                match self.used.get_mut(url) {
                    Some(f) => *f = self.frame,
                    None => {
                        self.used.insert(url.to_string(), self.frame);
                    }
                }
                Some(b.clone())
            }
            Some(_) => None,
            None => {
                self.map.insert(url.to_string(), Img::Loading);
                let _ = self.tx.send(url.to_string());
                None
            }
        }
    }
}

/// The most pictures taken in one frame.
const AT_ONCE: usize = 2;
/// The most pictures kept once they are out of sight.
const KEEP: usize = 70;

/// Which pictures to let go so that `keep` stay: the ones not seen for longest, never one that
/// was in the last frame.
fn too_many(used: &HashMap<String, u64>, now: u64, keep: usize) -> Vec<String> {
    if used.len() <= keep {
        return Vec::new();
    }
    let mut old: Vec<(&String, u64)> = used.iter().filter(|(_, f)| **f < now).map(|(u, f)| (u, *f)).collect();
    old.sort_by_key(|(_, f)| *f);
    old.into_iter().take(used.len() - keep).map(|(u, _)| u.clone()).collect()
}

/// "300|picture" is that picture, at most 300 pixels on its longer side.
fn sized(key: &str) -> (u32, &str) {
    key.split_once('|').and_then(|(n, url)| Some((n.parse().ok()?, url))).unwrap_or((1024, key))
}

pub(crate) fn fetch(client: &Option<reqwest::blocking::Client>, url: &str) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    if let Some(rest) = url.strip_prefix("data:") {
        let (_, b64) = rest.split_once(";base64,")?;
        return STANDARD.decode(b64).ok();
    }
    if !url.starts_with("http") {
        return std::fs::read(url).ok();
    }
    let resp = client.as_ref()?.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().ok()?;
    (bytes.len() < 8_000_000).then(|| bytes.to_vec())
}

// —— The frame ——

pub struct Ui<'a> {
    pub gfx: &'a mut Gfx,
    pub dc: &'a ID2D1DeviceContext,
    pub input: &'a Input,
    pub st: &'a mut UiState,
    pub images: &'a mut Images,
    /// Rectangles that take clicks (the title bar drags everywhere else).
    pub interactive: Vec<D2D_RECT_F>,
    /// The pointer is over something clickable.
    pub hand: bool,
    /// Something moves: draw another frame soon.
    pub busy: bool,
    /// Something changes slowly: draw again in this many ms.
    pub wake: Option<u32>,
    /// A panel lies here: what is drawn before it doesn't take the pointer under it.
    pub cover: Option<D2D_RECT_F>,
    /// Scroll offset and clip of the area being drawn (window coordinates).
    oy: f32,
    clip: Option<D2D_RECT_F>,
    base: Matrix3x2,
}

impl<'a> Ui<'a> {
    pub fn new(gfx: &'a mut Gfx, dc: &'a ID2D1DeviceContext, input: &'a Input, st: &'a mut UiState, images: &'a mut Images) -> Self {
        let mut base = Matrix3x2::identity();
        unsafe { dc.GetTransform(&mut base) };
        WHITE.set(false);
        Self { gfx, dc, input, st, images, interactive: Vec::new(), hand: false, busy: false, wake: None, cover: None, oy: 0.0, clip: None, base }
    }

    pub fn wake_in(&mut self, ms: u32) {
        self.wake = Some(self.wake.map_or(ms, |w| w.min(ms)));
    }

    /// `r` in window coordinates (scrolled), clipped to the current area.
    fn screen(&self, r: D2D_RECT_F) -> Option<D2D_RECT_F> {
        let mut s = D2D_RECT_F { top: r.top - self.oy, bottom: r.bottom - self.oy, ..r };
        if let Some(c) = self.clip {
            s.left = s.left.max(c.left);
            s.right = s.right.min(c.right);
            s.top = s.top.max(c.top);
            s.bottom = s.bottom.min(c.bottom);
        }
        (s.right > s.left && s.bottom > s.top).then_some(s)
    }

    pub fn hovered(&self, r: D2D_RECT_F) -> bool {
        self.screen(r).is_some_and(|s| inside(&s, self.input.mouse.0, self.input.mouse.1))
    }

    /// (hover, pressed, clicked) for a clickable area.
    pub fn hit(&mut self, r: D2D_RECT_F) -> (bool, bool, bool) {
        let Some(s) = self.screen(r) else { return (false, false, false) };
        self.interactive.push(s);
        let (mx, my) = self.input.mouse;
        if self.cover.is_some_and(|c| inside(&c, mx, my)) {
            return (false, false, false);
        }
        let hover = inside(&s, mx, my);
        if hover {
            self.hand = true;
        }
        let started = self.input.down_at.is_some_and(|(x, y)| inside(&s, x, y));
        let pressed = hover && self.input.down && started;
        let clicked = self.input.click.is_some_and(|(x, y)| inside(&s, x, y)) && started;
        (hover, pressed, clicked)
    }

    pub fn right_clicked(&self, r: D2D_RECT_F) -> bool {
        self.screen(r).is_some_and(|s| self.input.right_click.is_some_and(|(x, y)| inside(&s, x, y)))
    }

    // —— Drawing ——

    /// Draws with everything moved by `m` (outside scrolling areas). Clicks aren't moved.
    pub fn moved(&mut self, m: &Matrix3x2, draw: impl FnOnce(&mut Self)) {
        unsafe { self.dc.SetTransform(&(*m * self.base)) };
        draw(self);
        unsafe { self.dc.SetTransform(&self.base) };
    }

    pub fn fill(&self, r: D2D_RECT_F, radius: f32, c: C) {
        self.sheet(r, radius, if white() && c == th::FIELD { (255, 255, 255, 0.5) } else { faint(c) });
    }

    /// `fill`, in just this colour.
    pub fn sheet(&self, r: D2D_RECT_F, radius: f32, c: C) {
        if let Some(b) = self.gfx.solid(col(c)) {
            unsafe {
                if radius > 0.0 {
                    self.dc.FillRoundedRectangle(&rounded(r, radius), &b);
                } else {
                    self.dc.FillRectangle(&r, &b);
                }
            }
        }
    }

    pub fn stroke(&self, r: D2D_RECT_F, radius: f32, c: C, w: f32) {
        if let Some(b) = self.gfx.solid(col(faint(c))) {
            unsafe { self.dc.DrawRoundedRectangle(&rounded(r, radius), &b, w, None) };
        }
    }

    /// What a window stands on: `solid`, or frosted glass: milky white over a bright
    /// wallpaper, a breath of blue over a dark one, with a hairline of light around it.
    pub fn ground(&self, r: D2D_RECT_F, solid: C) {
        if glass() && if THICK.get() { PALE.get() } else { bright() } {
            WHITE.set(true);
            self.bend(r, ROUND.get(), 32.0);
            // (what is there already does for a tenth)
            let more = if THICK.get() { tint_for(SEEN.get(), true).max(0.4) - 0.1 } else { 0.0 };
            if let Some(b) = self.gfx.gradient((r.left, r.top), (r.right, r.bottom), &[(0.0, rgba(255, 255, 255, 0.2 + more)), (0.5, rgba(255, 255, 255, 0.05 + more)), (1.0, rgba(255, 255, 255, 0.12 + more))]) {
                unsafe { self.dc.FillRectangle(&r, &b) };
            }
            return self.rim(r, ROUND.get(), 1.2);
        }
        self.ground_dark(r, solid);
    }

    /// `ground` for a window full of pictures: its writing stays white.
    pub fn ground_dark(&self, r: D2D_RECT_F, solid: C) {
        if !glass() {
            return self.fill(r, 0.0, solid);
        }
        self.bend(r, ROUND.get(), 32.0);
        // (what stands on it has pictures behind it, not the wallpaper)
        BENDS.set(false);
        self.fill(r, 0.0, if THICK.get() {
            (8, 20, 52, tint_for(SEEN.get(), false).max(0.4))
        } else if bright() {
            // (its writing is white: a bright wallpaper needs more under it)
            (8, 28, 76, 0.5)
        } else {
            (0, 40, 112, 0.22)
        });
        if let Some(b) = self.gfx.gradient((r.left, r.top), (r.left + (r.right - r.left) * 0.35, r.bottom), &[(0.0, rgba(255, 255, 255, 0.12)), (0.5, rgba(255, 255, 255, 0.02)), (1.0, rgba(255, 255, 255, 0.07))]) {
            unsafe { self.dc.FillRectangle(&r, &b) };
        }
        self.rim(r, ROUND.get(), 1.0);
    }

    /// The curved rim of a piece of glass: `Back` bends the wallpaper there, under the page.
    fn bend(&self, r: D2D_RECT_F, radius: f32, deep: f32) {
        if !BENDS.get() || self.clip.is_some_and(|c| r.bottom - self.oy < c.top || r.top - self.oy > c.bottom) {
            return;
        }
        let (mut t, mut dpi, mut same) = (Matrix3x2::identity(), 96.0, 96.0);
        unsafe {
            self.dc.GetTransform(&mut t);
            self.dc.GetDpi(&mut dpi, &mut same);
        }
        if t.M11 != 1.0 || t.M22 != 1.0 {
            // (something growing: for that moment, plain)
            return;
        }
        let k = dpi / 96.0;
        let (x, y) = (((t.M31 - self.base.M31 + r.left) * k).round(), ((t.M32 - self.base.M32 + r.top) * k).round());
        let (w, h) = (((r.right - r.left) * k).round(), ((r.bottom - r.top) * k).round());
        let half = w.min(h) / 2.0;
        if half >= 4.0 && deep * k >= 2.0 {
            let clip = self.clip.map(|c| [c.left, c.top, c.right, c.bottom].map(|v| (v * k).round()));
            RIMS.with_borrow_mut(|all| all.push(Rim { r: [x, y, w, h], radius: (radius * k).min(half), deep: deep * k, clip }));
        }
    }

    /// A drop of liquid glass: clear in its middle, coloured by what is around it, and the
    /// light caught in a fine line along its edge.
    fn liquid(&self, r: D2D_RECT_F, radius: f32, hover: bool) {
        let pale = white();
        let inside = |d: f32| D2D_RECT_F { left: r.left + d, top: r.top + d, right: r.right - d, bottom: r.bottom - d };
        self.bend(r, radius, ((r.bottom - r.top) * 0.34).min(22.0));
        // its body
        let k = if hover { 1.7 } else { 1.0 };
        let (top, low) = if pale { (0.13, 0.05) } else { (0.2, 0.1) };
        if !pale {
            self.sheet(r, radius, (0, 20, 66, 0.2));
        }
        if let Some(b) = self.gfx.gradient((r.left, r.top), (r.left + (r.right - r.left) * 0.3, r.bottom), &[(0.0, around(top * k)), (1.0, around(low * k))]) {
            unsafe { self.dc.FillRoundedRectangle(&rounded(r, radius), &b) };
        }
        self.sheet(r, radius, (255, 255, 255, if pale { 0.5 * (1.0 + (k - 1.0) * 0.4) } else { 0.05 * k }));
        // light caught by the edge: one sharp line, and its faint echo just inside
        if r.bottom - r.top > 44.0 {
            if let Some(b) = self.gfx.gradient((r.left, r.top), (r.right, r.bottom), &[(0.0, rgba(255, 255, 255, 0.22)), (0.3, rgba(255, 255, 255, 0.0)), (0.75, rgba(255, 255, 255, 0.0)), (1.0, rgba(255, 255, 255, 0.16))]) {
                unsafe { self.dc.DrawRoundedRectangle(&rounded(inside(1.5), (radius - 1.5).max(0.0)), &b, 1.0, None) };
            }
        }
        self.rim(r, radius, 1.0);
    }

    /// Something switched on or chosen: solid white, as on a Mac or an iPhone.
    pub fn chosen(&self, r: D2D_RECT_F, radius: f32) {
        self.sheet(r, radius, (255, 255, 255, if white() { 0.88 } else { 0.24 }));
    }

    /// The one of a row of choices that is on (`a`: how white without glass).
    pub fn selected(&self, r: D2D_RECT_F, radius: f32, a: f32) {
        if glass() {
            self.chosen(r, radius);
        } else {
            self.fill(r, radius, (255, 255, 255, a));
        }
    }

    /// The hairline of light around a piece of glass: brightest at two opposite corners.
    fn rim(&self, r: D2D_RECT_F, radius: f32, k: f32) {
        let e = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
        if let Some(b) = self.gfx.gradient((r.left, r.top), (r.right, r.bottom), &[(0.0, rgba(255, 255, 255, (0.9 * k).min(1.0))), (0.3, rgba(255, 255, 255, 0.3 * k)), (0.7, rgba(255, 255, 255, 0.24 * k)), (1.0, rgba(255, 255, 255, 0.7 * k))]) {
            unsafe { self.dc.DrawRoundedRectangle(&rounded(e, radius), &b, 1.0, None) };
        }
        // the pointer is a small lamp: the edges near it light up
        const FAR: f32 = 120.0;
        let (mx, my) = (self.input.mouse.0, self.input.mouse.1 + self.oy);
        let off = (mx - mx.clamp(r.left, r.right)).hypot(my - my.clamp(r.top, r.bottom));
        if self.input.mouse.0 >= 0.0 && off < FAR {
            if let Some(b) = self.gfx.radial((mx, my), FAR, FAR, &[(0.0, rgba(255, 255, 255, 0.95)), (1.0, rgba(255, 255, 255, 0.0))]) {
                unsafe { self.dc.DrawRoundedRectangle(&rounded(e, radius), &b, 1.6, None) };
            }
        }
    }

    /// Soft light over something rounded, a little more of it at the top.
    fn shine(&self, r: D2D_RECT_F, radius: f32, k: f32) {
        if let Some(b) = self.gfx.gradient((0.0, r.top), (0.0, r.bottom), &[(0.0, rgba(255, 255, 255, 0.2 * k)), (1.0, rgba(255, 255, 255, 0.09 * k))]) {
            unsafe { self.dc.FillRoundedRectangle(&rounded(r, radius), &b) };
        }
    }

    /// Dark writing on clear glass has a fine light outline: nothing to see on something
    /// bright, but it reads where something dark is behind it.
    fn outline(&mut self, s: &str, r: D2D_RECT_F, size: f32, weight: u32, center: bool, c: C) {
        if !glass() || !white() || c == (255, 255, 255, 1.0) {
            return;
        }
        let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.5 * c.3.clamp(0.0, 1.0).sqrt())) else { return };
        let brush: ID2D1Brush = b.into();
        for (x, y) in [(-0.8, -0.8), (0.8, 0.8)] {
            self.gfx.draw_text(self.dc, s, D2D_RECT_F { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }, size, weight, center, &brush);
        }
    }

    /// A glass card: tinted fill, a hairline edge and a bright top rim.
    pub fn card(&self, r: D2D_RECT_F, radius: f32, hover: bool) {
        if glass() {
            self.liquid(r, (radius * 1.6).min((r.bottom - r.top) / 2.0), hover);
            return;
        }
        self.fill(r, radius, if hover { th::CARD_HOVER } else { th::CARD });
        self.stroke(D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 }, radius, th::EDGE, 1.0);
        if let Some(b) = self.gfx.gradient((0.0, r.top), (0.0, r.top + 18.0), &[(0.0, col(th::RIM)), (1.0, rgba(255, 255, 255, 0.0))]) {
            let brush: ID2D1Brush = b.into();
            unsafe { self.dc.DrawRoundedRectangle(&rounded(D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 }, radius), &brush, 1.0, None) };
        }
    }

    pub fn text(&mut self, s: &str, r: D2D_RECT_F, size: f32, weight: u32, c: C) {
        self.outline(s, r, size, weight, false, c);
        if let Some(b) = self.gfx.solid(col(ink(c))) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text(self.dc, s, r, size, weight, false, &brush);
        }
    }

    pub fn text_center(&mut self, s: &str, r: D2D_RECT_F, size: f32, weight: u32, c: C) {
        self.outline(s, r, size, weight, true, c);
        if let Some(b) = self.gfx.solid(col(ink(c))) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_text(self.dc, s, r, size, weight, true, &brush);
        }
    }

    pub fn text_right(&mut self, s: &str, right: f32, top: f32, h: f32, size: f32, weight: u32, c: C) {
        let w = self.gfx.text_width(s, size, weight) + 2.0;
        self.text(s, rect(right - w, top, w, h), size, weight, c);
    }

    pub fn width(&mut self, s: &str, size: f32, weight: u32) -> f32 {
        self.gfx.text_width(s, size, weight)
    }

    /// Wrapped text from `(x, y)`, `w` wide; returns its height.
    pub fn para(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: u32, c: C) -> f32 {
        let h = self.gfx.wrapped_height(s, size, weight, w);
        if glass() && !white() {
            if let Some(b) = self.gfx.solid(rgba(4, 10, 26, 0.4 * c.3)) {
                self.gfx.draw_wrapped(self.dc, s, rect(x, y + 1.0, w, h + 4.0), size, weight, &b.into());
            }
        }
        if let Some(b) = self.gfx.solid(col(ink(c))) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_wrapped(self.dc, s, rect(x, y, w, h + 4.0), size, weight, &brush);
        }
        h
    }

    /// Wrapped text cut to at most `lines` lines; returns the height used.
    pub fn para_lines(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: u32, c: C, lines: usize) -> f32 {
        let line_h = size * 1.34;
        let full = self.gfx.wrapped_height(s, size, weight, w);
        let h = full.min(line_h * lines as f32 + 1.0);
        if glass() && !white() {
            if let Some(b) = self.gfx.solid(rgba(4, 10, 26, 0.4 * c.3)) {
                self.gfx.draw_wrapped(self.dc, s, rect(x, y + 1.0, w, h), size, weight, &b.into());
            }
        }
        if let Some(b) = self.gfx.solid(col(ink(c))) {
            let brush: ID2D1Brush = b.into();
            self.gfx.draw_wrapped(self.dc, s, rect(x, y, w, h), size, weight, &brush);
        }
        h
    }

    pub fn icon(&mut self, name: &'static str, x: f32, y: f32, size: f32, c: C) {
        self.gfx.icon(self.dc, name, x, y, size, ink(c));
    }

    /// An image from a URL, data URI or file, filling `r` (cropped), with a soft
    /// placeholder while it loads.
    pub fn image(&mut self, url: &str, r: D2D_RECT_F, radius: f32) -> bool {
        let Some(b) = self.images.get(url) else {
            // still loading: a plain shape, no clip to set up
            self.fill(r, radius, (255, 255, 255, 0.06));
            return false;
        };
        {
            let size = unsafe { b.GetSize() };
            let (aw, ah) = (r.right - r.left, r.bottom - r.top);
            if size.width > 0.0 && size.height > 0.0 && aw > 0.0 && ah > 0.0 {
                let k = (size.width / aw).min(size.height / ah);
                let (sw, sh) = (aw * k, ah * k);
                if Gfx::fill_bitmap(self.dc, &b, &rounded(r, radius), rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh)) {
                    return true;
                }
            }
        }
        if !self.gfx.push_rounded_clip(self.dc, rounded(r, radius)) {
            return false;
        }
        let size = unsafe { b.GetSize() };
        let (aw, ah) = (r.right - r.left, r.bottom - r.top);
        if size.width > 0.0 && size.height > 0.0 {
            let k = (size.width / aw).min(size.height / ah);
            let (sw, sh) = (aw * k, ah * k);
            Gfx::draw_bitmap(self.dc, &b, r, 1.0, Some(rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh)));
        }
        Gfx::pop_clip(self.dc);
        true
    }

    /// A picture filling `r` that fades into what is behind it towards the bottom.
    pub fn image_melting(&mut self, url: &str, r: D2D_RECT_F, k: f32) {
        let Some(b) = self.images.get(url) else { return };
        let fade: Vec<(f32, D2D1_COLOR_F)> = [(0.0, 1.0), (0.62, 1.0), (0.85, 0.7), (1.0, 0.0)].iter().map(|(at, a)| (*at, rgba(255, 255, 255, a * k))).collect();
        if let Some(mask) = self.gfx.gradient((0.0, r.top), (0.0, r.bottom), &fade) {
            self.gfx.fill_masked(self.dc, &b, r, &mask.into());
        }
    }

    // —— Controls ——

    pub fn button(&mut self, r: D2D_RECT_F, label: &str, kind: Btn) -> bool {
        let (hover, pressed, clicked) = self.hit(r);
        let h = r.bottom - r.top;
        let rad = h / 2.0;
        let (bg, fg) = match kind {
            Btn::Primary => (if hover { (120, 180, 255, 1.0) } else { th::ACCENT }, (255, 255, 255, 1.0)),
            Btn::Danger => (if hover { (255, 105, 97, 0.32) } else { (255, 105, 97, 0.2) }, th::BAD),
            Btn::On => (if hover { (96, 165, 255, 0.42) } else { (96, 165, 255, 0.3) }, th::TEXT),
            Btn::Ghost => (if hover { (255, 255, 255, 0.14) } else { (255, 255, 255, 0.07) }, th::TEXT),
        };
        let r2 = if pressed { D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, right: r.right - 1.0, bottom: r.bottom - 1.0 } } else { r };
        if glass() {
            let bg = match kind {
                Btn::Primary => (10, 122, 255, if hover { 1.0 } else { 0.82 }),
                Btn::Ghost if white() => (255, 255, 255, if hover { 0.8 } else { 0.55 }),
                Btn::Ghost => (255, 255, 255, if hover { 0.2 } else { 0.08 }),
                _ => bg,
            };
            if kind == Btn::Ghost {
                self.liquid(r2, rad, hover);
                if white() {
                    self.sheet(r2, rad, (255, 255, 255, 0.35));
                }
            } else {
                self.sheet(r2, rad, bg);
                self.shine(r2, rad, 0.5);
                self.rim(r2, rad, 0.8);
            }
        } else {
            self.fill(r2, rad, bg);
        }
        if kind != Btn::Primary && !glass() {
            self.stroke(r2, rad, th::EDGE, 1.0);
        }
        self.text_center(label, r2, (h * 0.42).clamp(11.0, 14.0), 600, fg);
        clicked
    }

    pub fn icon_button(&mut self, r: D2D_RECT_F, icon: &'static str, c: C) -> bool {
        let (hover, pressed, clicked) = self.hit(r);
        let s = (r.bottom - r.top).min(r.right - r.left);
        if hover {
            self.fill(r, s / 2.0, (255, 255, 255, if pressed { 0.16 } else { 0.1 }));
        }
        let is = s * 0.55;
        self.icon(icon, r.left + (r.right - r.left - is) / 2.0, r.top + (r.bottom - r.top - is) / 2.0, is, c);
        clicked
    }

    /// A switch; returns true when flipped.
    pub fn toggle(&mut self, r: D2D_RECT_F, on: bool, key: &str) -> bool {
        let (hover, _, clicked) = self.hit(r);
        let k = id(key);
        let target = if on { 1.0 } else { 0.0 };
        let cur = *self.st.anim.get(&k).unwrap_or(&target);
        let next = cur + (target - cur) * 0.35;
        let next = if (next - target).abs() < 0.01 { target } else { next };
        if next != target {
            self.busy = true;
        }
        self.st.anim.insert(k, next);
        let off = if white() { (158.0, 172.0, 198.0) } else { (60.0, 60.0, 66.0) };
        let track = (
            (off.0 + (36.0 - off.0) * next) as u8,
            (off.1 + (165.0 - off.1) * next) as u8,
            (off.2 + (255.0 - off.2) * next) as u8,
            if hover { 1.0 } else { 0.9 },
        );
        let h = r.bottom - r.top;
        self.fill(r, h / 2.0, track);
        let d = h - 4.0;
        // (a wide knob on glass)
        let kw = if glass() { d * 1.35 } else { d };
        let x = r.left + 2.0 + (r.right - r.left - kw - 4.0) * next;
        self.fill(rect(x, r.top + 2.0, kw, d), d / 2.0, (255, 255, 255, 1.0));
        clicked
    }

    pub fn checkbox(&mut self, r: D2D_RECT_F, label: &str, on: bool) -> bool {
        let (hover, _, clicked) = self.hit(r);
        let h = r.bottom - r.top;
        let b = rect(r.left, r.top + (h - 16.0) / 2.0, 16.0, 16.0);
        self.fill(b, 4.0, if on { th::ACCENT } else { (255, 255, 255, if hover { 0.16 } else { 0.08 }) });
        if !on {
            self.stroke(b, 4.0, th::EDGE, 1.0);
        } else {
            self.icon("check", b.left + 1.0, b.top + 1.0, 14.0, (255, 255, 255, 1.0));
        }
        self.text(label, rect(b.right + 7.0, r.top, r.right - b.right - 7.0, h), 12.5, 500, th::SOFT);
        clicked
    }

    /// A one-line text field. Returns (changed, submitted with Enter).
    pub fn field(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str) -> (bool, bool) {
        self.text_input(key, r, value, placeholder, false, false)
    }

    /// A one-line field that shows dots instead of what is typed (passwords).
    pub fn secret(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str) -> (bool, bool) {
        self.text_input(key, r, value, placeholder, false, true)
    }

    /// A multi-line text box (Enter adds a line; Ctrl+Enter submits).
    pub fn area(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str) -> (bool, bool) {
        self.text_input(key, r, value, placeholder, true, false)
    }

    fn text_input(&mut self, key: &str, r: D2D_RECT_F, value: &mut String, placeholder: &str, multi: bool, mask: bool) -> (bool, bool) {
        let k = id(key);
        let (hover, _, clicked) = self.hit(r);
        if clicked {
            self.st.focus = Some(k);
            self.st.caret_at = Some(Instant::now());
        } else if self.input.click.is_some() && !hover && self.st.focus == Some(k) {
            self.st.focus = None;
        }
        let focused = self.st.focus == Some(k);
        let (mut changed, mut submitted) = (false, false);
        if focused {
            for &c in &self.input.chars {
                if !c.is_control() {
                    value.push(c);
                    changed = true;
                }
            }
            for &vk in &self.input.keys {
                match vk {
                    0x08 => {
                        if self.input.ctrl {
                            let t = value.trim_end().to_string();
                            let cut = t.rfind(|c: char| c == ' ' || c == '\n').map(|i| i + 1).unwrap_or(0);
                            value.truncate(cut);
                        } else {
                            value.pop();
                        }
                        changed = true;
                    }
                    0x0D => {
                        if multi && !self.input.ctrl {
                            value.push('\n');
                            changed = true;
                        } else {
                            submitted = true;
                        }
                    }
                    0x1B => self.st.focus = None,
                    0x56 if self.input.ctrl => {
                        if let Some(t) = crate::shelf::clipboard_text() {
                            let t = if multi { t } else { t.lines().next().unwrap_or("").to_string() };
                            value.push_str(&t);
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            if changed {
                self.st.caret_at = Some(Instant::now());
            }
        }
        let rad = if multi { 10.0 } else { (r.bottom - r.top) / 2.0 };
        self.fill(r, rad, th::FIELD);
        self.stroke(r, rad, if focused { fade(th::ACCENT, 0.8) } else if hover { th::RIM } else { th::EDGE }, if focused { 1.5 } else { 1.0 });
        let pad = 12.0;
        let inner = D2D_RECT_F { left: r.left + pad, right: r.right - pad, ..r };
        let empty = value.is_empty();
        let shown = if empty { placeholder.to_string() } else if mask { "•".repeat(value.chars().count()) } else { value.clone() };
        let color = if empty { th::MUTED } else { th::TEXT };
        let blink = focused && self.st.caret_at.is_none_or(|t| (t.elapsed().as_millis() / 530) % 2 == 0);
        if focused {
            self.busy = true;
        }
        if multi {
            self.para(&shown, inner.left, r.top + 9.0, inner.right - inner.left, 13.0, 400, color);
            if blink {
                // Caret after the last character.
                let last = value.rsplit('\n').next().unwrap_or("");
                let lines = self.gfx.wrapped_height(if empty { " " } else { value }, 13.0, 400, inner.right - inner.left);
                let cx = inner.left + if empty { 0.0 } else { self.gfx.text_width(last, 13.0, 400).min(inner.right - inner.left - 2.0) };
                let cy = r.top + 9.0 + (lines - 17.0).max(0.0);
                self.fill(rect(cx, cy + 1.0, 1.5, 16.0), 0.0, th::ACCENT);
            }
        } else {
            self.text(&shown, inner, 13.0, 400, color);
            if blink {
                let tw = if empty { 0.0 } else { self.gfx.text_width(&shown, 13.0, 400) };
                let cx = (inner.left + tw + 1.0).min(inner.right);
                let h = r.bottom - r.top;
                self.fill(rect(cx, r.top + h * 0.25, 1.5, h * 0.5), 0.0, th::ACCENT);
            }
        }
        (changed, submitted)
    }

    // —— Scrolling areas ——

    /// Starts a scrolling area over `r`: what follows is drawn at natural
    /// coordinates, moved by the scroll and clipped to `r`. Call `end_scroll` with
    /// the content's height.
    pub fn begin_scroll(&mut self, key: &str, r: D2D_RECT_F) -> f32 {
        let k = id(key);
        let (mut off, content) = *self.st.scroll.get(&k).unwrap_or(&(0.0, 0.0));
        if inside(&r, self.input.mouse.0, self.input.mouse.1) && self.input.wheel != 0.0 {
            off -= self.input.wheel * 0.9;
        }
        let max = (content - (r.bottom - r.top)).max(0.0);
        off = off.clamp(0.0, max);
        self.st.scroll.insert(k, (off, content));
        unsafe {
            self.dc.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
            self.dc.SetTransform(&(Matrix3x2::translation(0.0, -off) * self.base));
        }
        self.oy = off;
        self.clip = Some(r);
        off
    }

    pub fn end_scroll(&mut self, key: &str, content_h: f32) {
        let k = id(key);
        let r = self.clip.take();
        let off = self.oy;
        self.oy = 0.0;
        unsafe {
            self.dc.SetTransform(&self.base);
            self.dc.PopAxisAlignedClip();
        }
        self.st.scroll.insert(k, (off, content_h));
        // A thin scroll thumb while there is more to see.
        if let Some(r) = r {
            let view = r.bottom - r.top;
            if content_h > view + 1.0 {
                let th_h = (view * view / content_h).max(28.0);
                let y = r.top + (view - th_h) * (off / (content_h - view));
                self.fill(rect(r.right - 5.0, y, 3.0, th_h), 1.5, (255, 255, 255, 0.18));
            }
        }
    }

    /// Scrolls an area back to the top.
    pub fn scroll_top(&mut self, key: &str) {
        self.st.scroll.remove(&id(key));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    #[test]
    fn glass_is_only_as_thick_as_its_writing_needs() {
        use super::{differs, pale_over, tint_for};
        // a dark app: white writing, nothing over it; a white page: dark writing, nothing either
        assert!(!pale_over(0.12, true) && tint_for(Some((0.12, 0.1)), false) == 0.0);
        assert!(pale_over(0.93, false) && tint_for(Some((0.93, 0.15)), true) == 0.0);
        // half and half: some, and it doesn't jump to and fro
        assert!(pale_over(0.45, true) && !pale_over(0.45, false));
        assert!(tint_for(Some((0.45, 0.3)), true) > 0.3 && tint_for(Some((0.45, 0.3)), false) > 0.3);
        assert!(!differs(Some((0.5, 0.1)), (0.52, 0.12)) && differs(Some((0.5, 0.1)), (0.6, 0.1)) && differs(None, (0.5, 0.1)));
    }

    #[test]
    fn old_pictures_go_first() {
        let used: HashMap<String, u64> = [("a", 1), ("b", 9), ("c", 3), ("d", 9)].into_iter().map(|(u, f)| (u.to_string(), f)).collect();
        assert_eq!(super::too_many(&used, 9, 3), ["a"]);
        assert!(super::too_many(&used, 9, 4).is_empty());
        // what is on the screen stays, however many there are
        assert_eq!(super::too_many(&used, 9, 0).len(), 2);
    }
}

#[cfg(test)]
mod glass_tests {
    use super::*;

    #[test]
    fn the_wallpaper_is_found_where_windows_puts_it() {
        // 16:9 filling 16:10: as high as the screen, cut left and right
        let (k, at) = wall_fit(10, (1920.0, 1080.0), (2560.0, 1600.0)).unwrap();
        assert!((k.0 - 1600.0 / 1080.0).abs() < 1e-4 && k.0 == k.1);
        assert!(at.1.abs() < 0.01 && at.0 < -100.0);
        // fitted inside: bars above and below
        let (_, at) = wall_fit(6, (1920.0, 1080.0), (2560.0, 1600.0)).unwrap();
        assert!(at.0.abs() < 0.01 && at.1 > 0.0);
        assert!(wall_fit(22, (10.0, 10.0), (10.0, 10.0)).is_none() && wall_fit(10, (0.0, 0.0), (10.0, 10.0)).is_none());
    }
}
