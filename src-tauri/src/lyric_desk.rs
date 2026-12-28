//! The song's words as the desktop's background, while music plays: a window of its own that
//! lies between the wallpaper and the icons and widgets. The wallpaper itself is never
//! touched: when the music stops, the window goes and it is there again.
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

/// Switched on in Settings.
static WANTED: AtomicBool = AtomicBool::new(true);
static OPEN: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// It is seen, and whether it is light.
static SHOWS: AtomicBool = AtomicBool::new(false);
static LIGHT: AtomicBool = AtomicBool::new(false);

pub fn want(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// Its window (0: none).
pub fn window() -> isize {
    WINDOW.load(Ordering::SeqCst)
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
        WINDOW.store(0, Ordering::SeqCst);
        OPEN.store(false, Ordering::SeqCst);
        crate::native_bar::gfx::trim();
    });
    if made.is_err() {
        OPEN.store(false, Ordering::SeqCst);
    }
}

fn run() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(None)?;
        let class = w!("DesktopHubLyricDesk");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst.into(), lpszClassName: class, ..Default::default() });
        // exactly under the icons and widgets
        let desk = HWND(crate::native_desk::window() as *mut _);
        let mut r = RECT::default();
        GetWindowRect(desk, &mut r)?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            class,
            w!("Desktop Hub lyrics"),
            WS_POPUP,
            r.left,
            r.top,
            w,
            h,
            None,
            None,
            Some(hinst.into()),
            None,
        )?;
        // layered + transparent: clicks go straight through
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);
        if let Ok((mut gfx, mut layer)) = Gfx::apart().and_then(|g| Layer::new(&g, hwnd).map(|l| (g, l))) {
            under(hwnd, desk);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            under(hwnd, desk);
            play(hwnd, desk, &mut gfx, &mut layer, r);
            crate::native_bar::gfx::forget_copies();
            drop(layer);
            gfx.settle();
        }
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

/// Keeps it right under the icons and widgets.
unsafe fn under(hwnd: HWND, desk: HWND) {
    if GetWindow(desk, GW_HWNDNEXT).ok() != Some(hwnd) {
        let _ = SetWindowPos(hwnd, Some(desk), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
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

unsafe fn play(hwnd: HWND, desk: HWND, gfx: &mut Gfx, layer: &mut Layer, r: RECT) {
    let opened = Instant::now();
    let (fw, fh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let less = (MOST / (fw * fh)).sqrt().min(1.0);
    let (w, h) = ((fw * less).round() as u32, (fh * less).round() as u32);
    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0 * less;
    let _ = layer.root.SetTransform2(&windows_numerics::Matrix3x2 { M11: fw / w as f32, M12: 0.0, M21: 0.0, M22: fh / h as f32, M31: 0.0, M32: 0.0 });
    let made_up = testing().map(|s| (s, crate::lyric_styles::demo()));
    let mut stage = Stage::new();
    stage.clocked = false;
    let mut steady = Steady::default();
    let mut silent: Option<Instant> = None;
    let mut closing: Option<Instant> = None;
    let mut checked: Option<Instant> = None;
    let mut away = false;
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
            under(hwnd, desk);
            away = hidden(desk, &r);
            let mut now = RECT::default();
            // (the screen changed: another one, of the right size, opens after this)
            over = !allowed() || crate::lyric_screen::is_open() || GetWindowRect(desk, &mut now).is_err() || now != r;
        }
        let (pos, playing) = match &made_up {
            Some((secs, words)) => {
                stage.song("Paper Houses", "The Demo Band", Some(words));
                over |= opened.elapsed().as_secs() >= *secs;
                (opened.elapsed().as_millis() as i64 % 42_000, true)
            }
            None => song_now(&mut stage, gfx, &mut steady),
        };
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
        SHOWS.store(!away && closing.is_none() && up > Duration::from_millis(500), Ordering::Relaxed);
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
        if let Ok(dc) = layer.begin(gfx, w, h, scale) {
            let all = rect(0.0, 0.0, w as f32 / scale, h as f32 / scale);
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            let faded = fade < 1.0 && Gfx::push_opacity(&dc, all, fade);
            busy |= stage.paint(gfx, &dc, all, pos, playing, crate::lyric_styles::choice());
            if faded {
                Gfx::pop_clip(&dc);
            }
            let _ = layer.end(gfx);
        }
        LIGHT.store(stage.bright, Ordering::Relaxed);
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
