//! The song's words as the desktop's background, while music plays: a window of its own that
//! lies between the wallpaper and the icons and widgets. The wallpaper itself is never
//! touched: when the music stops, the window goes and it is there again.
//!
//! With another screen connected, that one shows the same song in another look: a second window,
//! drawn by the same thread with the same device.
//!
//! It costs nothing when nobody sees it: no window without music, nothing drawn while an app
//! covers the desktop, and none at all in a game or on battery saver.

use crate::lyric_screen::{song_now, Steady};
use crate::lyric_styles::Stage;
use crate::native_bar::gfx::{rect, rgba, Gfx, Layer};
use crate::system_control::MediaSessionInfo;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Paused this long: the wallpaper comes back.
const PAUSED: Duration = Duration::from_secs(8);
/// More pixels than this are drawn smaller and spread out (a 4K screen has four times too many).
const MOST: f32 = 2_000_000.0;
/// The other screens are drawn with fewer.
const MOST_MORE: f32 = 1_200_000.0;
/// Never on more screens than this besides the main one.
const MORE: usize = 2;

/// Switched on in Settings.
static WANTED: AtomicBool = AtomicBool::new(true);
/// On the other screens too.
static EVERYWHERE: AtomicBool = AtomicBool::new(true);
static OPEN: AtomicBool = AtomicBool::new(false);
static WINDOWS: [AtomicIsize; 1 + MORE] = [const { AtomicIsize::new(0) }; 1 + MORE];
/// It is seen, and whether it is light.
static SHOWS: AtomicBool = AtomicBool::new(false);
static LIGHT: AtomicBool = AtomicBool::new(false);

pub fn want(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}

pub fn want_everywhere(on: bool) {
    EVERYWHERE.store(on, Ordering::Relaxed);
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// Is that one of its windows?
pub fn is_ours(hwnd: isize) -> bool {
    hwnd != 0 && WINDOWS.iter().any(|w| w.load(Ordering::SeqCst) == hwnd)
}

/// Is it what lies behind the glass now, instead of the wallpaper?
pub fn shows() -> bool {
    SHOWS.load(Ordering::Relaxed)
}

/// If it shows: is it light?
pub fn bright() -> Option<bool> {
    shows().then(|| LIGHT.load(Ordering::Relaxed))
}

/// LUCENT_PROBE_WORDS=<seconds> (testing): made-up words on the desktop, without music.
fn testing() -> Option<u64> {
    std::env::var("LUCENT_PROBE_WORDS").ok().and_then(|v| v.parse().ok())
}

fn allowed() -> bool {
    let desk = HWND(crate::native_desk::window() as *mut _);
    WANTED.load(Ordering::Relaxed) && !desk.0.is_null() && unsafe { IsWindowVisible(desk) }.as_bool() && !crate::game_mode::active() && !crate::native_desk::snow::still()
}

/// From the taskbar's data thread, about once a second: opens it when music plays.
pub fn watch(media: Option<&MediaSessionInfo>, fullscreen: bool) {
    let music = media.is_some_and(|m| m.playing && m.app.as_deref().is_some_and(crate::media_native::is_music_app));
    if (music || testing().is_some()) && !fullscreen && !is_open() && !crate::lyric_screen::is_open() && allowed() {
        open();
    }
}

fn open() {
    // (a test runs once)
    static TESTED: AtomicBool = AtomicBool::new(false);
    if testing().is_some() && TESTED.swap(true, Ordering::SeqCst) || OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::lyric_screen::follow_songs();
    let made = std::thread::Builder::new().name("lyric-desk".into()).spawn(|| {
        let _ = run();
        SHOWS.store(false, Ordering::Relaxed);
        WINDOWS.iter().for_each(|w| w.store(0, Ordering::SeqCst));
        OPEN.store(false, Ordering::SeqCst);
        crate::native_bar::gfx::trim();
    });
    if made.is_err() {
        OPEN.store(false, Ordering::SeqCst);
    }
}

/// The screens to cover: under the icons and widgets first, then the others.
unsafe fn screens(desk: HWND) -> Vec<RECT> {
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, lp: LPARAM) -> windows::core::BOOL {
        (*(lp.0 as *mut Vec<RECT>)).push(*r);
        true.into()
    }
    let mut r = RECT::default();
    if GetWindowRect(desk, &mut r).is_err() {
        return Vec::new();
    }
    // LUCENT_PROBE_SPLIT=1 (testing): the right half of this screen plays the second one
    if testing().is_some() && std::env::var_os("LUCENT_PROBE_SPLIT").is_some() {
        let mid = (r.left + r.right) / 2;
        return vec![RECT { right: mid, ..r }, RECT { left: mid, ..r }];
    }
    let mut out = vec![r];
    if EVERYWHERE.load(Ordering::Relaxed) {
        let mut all: Vec<RECT> = Vec::new();
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize));
        let apart = |m: &RECT| m.right <= r.left || m.left >= r.right || m.bottom <= r.top || m.top >= r.bottom;
        out.extend(all.into_iter().filter(apart).take(MORE));
    }
    out
}

/// The lyrics on one screen.
struct Screen {
    hwnd: HWND,
    layer: Layer,
    stage: Stage,
    steady: Steady,
    r: RECT,
    w: u32,
    h: u32,
    scale: f32,
    away: bool,
}

impl Screen {
    unsafe fn new(gfx: &Gfx, hinst: windows::Win32::Foundation::HINSTANCE, r: RECT, main: bool) -> windows::core::Result<Self> {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            CLASS,
            w!("Desktop Hub lyrics"),
            WS_POPUP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(hinst),
            None,
        )?;
        // layered + transparent: clicks go straight through
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let layer = match Layer::new(gfx, hwnd) {
            Ok(l) => l,
            Err(e) => {
                let _ = DestroyWindow(hwnd);
                return Err(e);
            }
        };
        let (fw, fh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let less = (if main { MOST } else { MOST_MORE } / (fw * fh)).sqrt().min(1.0);
        let (w, h) = ((fw * less).round() as u32, (fh * less).round() as u32);
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0 * less;
        let _ = layer.root.SetTransform2(&windows_numerics::Matrix3x2 { M11: fw / w as f32, M12: 0.0, M21: 0.0, M22: fh / h as f32, M31: 0.0, M32: 0.0 });
        let mut stage = Stage::new();
        stage.clocked = false;
        stage.pair(main);
        Ok(Self { hwnd, layer, stage, steady: Steady::default(), r, w, h, scale, away: false })
    }
}

const CLASS: windows::core::PCWSTR = w!("DesktopHubLyricDesk");

fn run() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst.into(), lpszClassName: CLASS, ..Default::default() });
        let desk = HWND(crate::native_desk::window() as *mut _);
        let places = screens(desk);
        let mut gfx = Gfx::apart()?;
        let mut all: Vec<Screen> = Vec::new();
        for (i, r) in places.iter().enumerate() {
            if let Ok(s) = Screen::new(&gfx, hinst.into(), *r, i == 0) {
                WINDOWS[i].store(s.hwnd.0 as isize, Ordering::SeqCst);
                all.push(s);
            } else if i == 0 {
                break;
            }
        }
        if !all.is_empty() {
            stack(&all, desk);
            for s in &all {
                let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
            }
            stack(&all, desk);
            play(&mut all, desk, &mut gfx, &places);
            crate::native_bar::gfx::forget_copies();
        }
        let hwnds: Vec<HWND> = all.iter().map(|s| s.hwnd).collect();
        drop(all);
        gfx.settle();
        for h in hwnds {
            let _ = DestroyWindow(h);
        }
    }
    Ok(())
}

/// Keeps them right under the icons and widgets, one below the other.
unsafe fn stack(all: &[Screen], desk: HWND) {
    let mut above = desk;
    for s in all {
        under(s.hwnd, above);
        above = s.hwnd;
    }
}

unsafe fn under(hwnd: HWND, above: HWND) {
    if GetWindow(above, GW_HWNDNEXT).ok() != Some(hwnd) {
        let _ = SetWindowPos(hwnd, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Does an app's window hide (nearly) all of it? Only where windows are is looked at.
unsafe fn hidden(desk: HWND, r: &RECT) -> bool {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    let all = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
    let mut at = GetWindow(desk, GW_HWNDPREV);
    while let Ok(h) = at {
        if h.0.is_null() {
            break;
        }
        at = GetWindow(h, GW_HWNDPREV);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0 | WS_EX_LAYERED.0 | WS_EX_NOREDIRECTIONBITMAP.0) != 0 || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            continue;
        }
        let mut b = RECT::default();
        if GetWindowRect(h, &mut b).is_err() {
            continue;
        }
        let (w, t) = ((r.right.min(b.right) - r.left.max(b.left)).max(0) as i64, (r.bottom.min(b.bottom) - r.top.max(b.top)).max(0) as i64);
        if w * t * 100 >= all * 92 {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            if cloaked == 0 {
                return true;
            }
        }
    }
    false
}

unsafe fn play(all: &mut [Screen], desk: HWND, gfx: &mut Gfx, places: &[RECT]) {
    let opened = Instant::now();
    let made_up = testing().map(|s| (s, crate::lyric_styles::demo()));
    let mut silent: Option<Instant> = None;
    let mut closing: Option<Instant> = None;
    let mut checked: Option<Instant> = None;
    let mut next = Instant::now();
    loop {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let mut over = false;
        if checked.is_none_or(|t| t.elapsed() > Duration::from_millis(700)) {
            checked = Some(Instant::now());
            stack(all, desk);
            for s in all.iter_mut() {
                s.away = hidden(desk, &s.r);
            }
            // (a screen came, went or changed: new ones, of the right size, open after this)
            over = !allowed() || crate::lyric_screen::is_open() || screens(desk) != places;
        }
        let mut playing = false;
        let mut pos = [0i64; 1 + MORE];
        for (i, s) in all.iter_mut().enumerate() {
            (pos[i], playing) = match &made_up {
                Some((secs, words)) => {
                    s.stage.song("Paper Houses", "The Demo Band", Some(words));
                    over |= opened.elapsed().as_secs() >= *secs;
                    (opened.elapsed().as_millis() as i64 % 42_000, true)
                }
                None => song_now(&mut s.stage, gfx, &mut s.steady),
            };
        }
        silent = if playing { None } else { silent.or(Some(Instant::now())) };
        if closing.is_none() && (over || silent.is_some_and(|t| t.elapsed() > PAUSED)) {
            closing = Some(Instant::now());
        }
        let up = opened.elapsed();
        let fade = match closing {
            Some(t) => 1.0 - t.elapsed().as_secs_f32() / 0.7,
            None => (up.as_secs_f32() / 0.9).min(1.0),
        };
        if fade <= 0.0 {
            break;
        }
        let away = all.iter().all(|s| s.away);
        SHOWS.store(!all[0].away && closing.is_none() && up > Duration::from_millis(500), Ordering::Relaxed);
        if away {
            if closing.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
            next = Instant::now();
            continue;
        }
        if playing {
            crate::native_bar::hear();
        }
        let mut busy = closing.is_some() || up < Duration::from_secs(1);
        for (i, s) in all.iter_mut().enumerate().filter(|(_, s)| !s.away) {
            let Ok(dc) = s.layer.begin(gfx, s.w, s.h, s.scale) else { continue };
            let area = rect(0.0, 0.0, s.w as f32 / s.scale, s.h as f32 / s.scale);
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            let faded = fade < 1.0 && Gfx::push_opacity(&dc, area, fade);
            // (a look you locked is for the main screen: the other one still shows another)
            let lock = if i == 0 { crate::lyric_styles::choice() } else { 0 };
            busy |= s.stage.paint(gfx, &dc, area, pos[i], playing, lock);
            if faded {
                Gfx::pop_clip(&dc);
            }
            let _ = s.layer.end(gfx);
        }
        LIGHT.store(all[0].stage.bright, Ordering::Relaxed);
        // even steps, 30 a second like a film: it is there for as long as the music
        next += Duration::from_micros(if busy || playing { 33_300 } else { 250_000 });
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
