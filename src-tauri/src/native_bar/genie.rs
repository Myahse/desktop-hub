//! Windows that grow out of their taskbar icon and shrink back into it, like the
//! macOS Dock: minimizing a window, restoring it, and opening a new one.
//!
//! How: a click-through overlay just under the bar shows a live DWM thumbnail of the
//! window (the same picture Alt+Tab shows) and moves/scales it between the window's
//! place and its icon. Windows' own minimize/restore animation is switched off while
//! this runs (not saved: it comes back when the bar stops, or at the next sign-in).
//!
//! While a window grows out of its icon, the real window waits just off-screen and is
//! put back exactly where the picture ends, so the two never show at once.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmGetWindowAttribute, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

static RUNNING: AtomicBool = AtomicBool::new(false);
static OVERLAY: AtomicIsize = AtomicIsize::new(0);
const WM_GENIE_QUIT: u32 = WM_APP + 71;

/// One taskbar icon on screen (physical pixels), published by the bar.
#[derive(Clone, Debug)]
pub struct Icon {
    pub hwnds: Vec<isize>,
    pub exe: String,
    pub rect: RECT,
}

/// A window left alone for now (0: none): something else is showing and hiding it.
pub static LEAVE: AtomicIsize = AtomicIsize::new(0);

static ICONS: std::sync::Mutex<Vec<Icon>> = std::sync::Mutex::new(Vec::new());
/// The bar's window, so the overlay sits just under it.
static BAR: AtomicIsize = AtomicIsize::new(0);

pub fn publish(bar: isize, icons: Vec<Icon>) {
    BAR.store(bar, Ordering::SeqCst);
    if let Ok(mut slot) = ICONS.lock() {
        *slot = icons;
    }
}

pub fn start() {
    if std::env::var_os("LUCENT_NO_GENIE").is_some() || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new().name("genie".into()).spawn(|| {
        unsafe { run() };
        RUNNING.store(false, Ordering::SeqCst);
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

pub fn stop() {
    let h = OVERLAY.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_GENIE_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Window → icon.
    Minimize,
    /// Icon → window (restore or a new window).
    Grow,
}

struct Anim {
    src: HWND,
    thumb: isize,
    kind: Kind,
    /// The window's place on screen, and its icon.
    win: RECT,
    icon: RECT,
    start: Instant,
    dur: Duration,
    /// Grow: where the real window waits meanwhile (moved back at the end).
    parked: bool,
    /// Frames shown since the end (the picture stays a moment while the window lands).
    after: u8,
}

struct State {
    overlay: HWND,
    origin: (i32, i32),
    anims: Vec<Anim>,
    /// Last known place of each top-level window (a minimized one no longer has it).
    rects: HashMap<isize, RECT>,
    /// Windows that already showed once (only the first show counts as "opening").
    seen: HashSet<isize>,
    /// Windows we move ourselves (their move events are ours, not the user's).
    own_moves: HashSet<isize>,
}

thread_local! {
    static STATE: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) };
}

unsafe fn run() {
    let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let Ok(hinstance) = GetModuleHandleW(None) else { return };
    let class = w!("LucentGenieOverlay");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinstance.into(), lpszClassName: class, ..Default::default() };
    RegisterClassW(&wc);
    let (x, y, cw, ch) = virtual_screen();
    let Ok(overlay) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        class,
        w!(""),
        WS_POPUP,
        x,
        y,
        cw,
        ch,
        None,
        None,
        Some(hinstance.into()),
        None,
    ) else {
        return;
    };
    OVERLAY.store(overlay.0 as isize, Ordering::SeqCst);

    // Windows' own minimize/restore animation would play on top of ours.
    let mut before = ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: 1 };
    let had = SystemParametersInfoW(SPI_GETANIMATION, before.cbSize, Some(&mut before as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok();
    if had && before.iMinAnimate != 0 {
        let mut off = ANIMATIONINFO { cbSize: before.cbSize, iMinAnimate: 0 };
        let _ = SystemParametersInfoW(SPI_SETANIMATION, off.cbSize, Some(&mut off as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }

    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            overlay,
            origin: (x, y),
            anims: Vec::new(),
            rects: HashMap::new(),
            seen: HashSet::new(),
            own_moves: HashSet::new(),
        })
    });
    // Windows already open don't "open" again.
    let _ = EnumWindows(Some(note_existing), LPARAM(0));

    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let hooks: Vec<HWINEVENTHOOK> = vec![
        SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(on_event), 0, 0, flags),
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_event), 0, 0, flags),
        SetWinEventHook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_DESTROY, None, Some(on_event), 0, 0, flags),
        SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_event), 0, 0, flags),
    ];

    let mut msg = MSG::default();
    'outer: loop {
        let animating = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| !s.anims.is_empty()));
        if animating {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT || msg.message == WM_GENIE_QUIT {
                    break 'outer;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            frame();
            let _ = DwmFlush();
        } else {
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() || msg.message == WM_GENIE_QUIT {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Finish anything mid-way: no window may stay parked off-screen.
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            for a in st.anims.drain(..) {
                finish(&a);
            }
        }
    });
    for h in hooks {
        if !h.is_invalid() {
            let _ = UnhookWinEvent(h);
        }
    }
    if had && before.iMinAnimate != 0 {
        let _ = SystemParametersInfoW(SPI_SETANIMATION, before.cbSize, Some(&mut before as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    OVERLAY.store(0, Ordering::SeqCst);
    let _ = DestroyWindow(overlay);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn note_existing(hwnd: HWND, _: LPARAM) -> BOOL {
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.seen.insert(hwnd.0 as isize);
            if let Some(r) = frame_rect(hwnd) {
                if !IsIconic(hwnd).as_bool() {
                    st.rects.insert(hwnd.0 as isize, r);
                }
            }
        }
    });
    true.into()
}

fn virtual_screen() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

/// The visible frame of a window (without the invisible resize borders).
unsafe fn frame_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
        GetWindowRect(hwnd, &mut r).ok()?;
    }
    (r.right - r.left > 0 && r.bottom - r.top > 0 && r.left > -20000).then_some(r)
}

/// A normal app window: top-level, titled, not a tool window, big enough, not hidden by DWM.
unsafe fn is_app_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() || GetAncestor(hwnd, GA_ROOT) != hwnd {
        return false;
    }
    if GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.0.is_null()) {
        return false;
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if style & WS_CAPTION.0 != WS_CAPTION.0 || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 || style & WS_CHILD.0 != 0 {
        return false;
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    if cloaked != 0 {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid != std::process::id()
}

unsafe fn exe_of(hwnd: HWND) -> String {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
    let _ = windows::Win32::Foundation::CloseHandle(h);
    if !ok {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase()
}

/// The window's icon in the bar: by window first, then by app; else the bar's middle.
unsafe fn icon_for(hwnd: HWND) -> Option<RECT> {
    let icons = ICONS.lock().ok()?.clone();
    if icons.is_empty() {
        return None;
    }
    let h = hwnd.0 as isize;
    if let Some(i) = icons.iter().find(|i| i.hwnds.contains(&h)) {
        return Some(i.rect);
    }
    let exe = exe_of(hwnd);
    if !exe.is_empty() {
        if let Some(i) = icons.iter().find(|i| i.exe.to_ascii_lowercase().rsplit(['\\', '/']).next() == Some(exe.as_str())) {
            return Some(i.rect);
        }
    }
    None
}

fn game_or_fullscreen(hwnd: HWND) -> bool {
    if crate::game_mode::active() {
        return true;
    }
    unsafe {
        let Some(r) = frame_rect(hwnd) else { return true };
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if id_object != OBJID_WINDOW.0 || id_child != 0 || hwnd.0.is_null() {
        return;
    }
    let h = hwnd.0 as isize;
    if h != 0 && h == LEAVE.load(Ordering::SeqCst) {
        return;
    }
    match event {
        EVENT_OBJECT_LOCATIONCHANGE => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    if st.own_moves.contains(&h) || IsIconic(hwnd).as_bool() || GetAncestor(hwnd, GA_ROOT) != hwnd {
                        return;
                    }
                    if let Some(r) = frame_rect(hwnd) {
                        st.rects.insert(h, r);
                    }
                }
            });
        }
        EVENT_OBJECT_DESTROY => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.rects.remove(&h);
                    st.seen.remove(&h);
                }
            });
        }
        EVENT_SYSTEM_MINIMIZESTART => {
            if !is_app_window(hwnd) {
                return;
            }
            let from = STATE.with(|s| s.borrow().as_ref().and_then(|st| st.rects.get(&h).copied()));
            let (Some(win), Some(icon)) = (from, icon_for(hwnd)) else { return };
            cancel(hwnd);
            begin(hwnd, Kind::Minimize, win, icon, false);
        }
        EVENT_SYSTEM_MINIMIZEEND => {
            grow(hwnd);
        }
        EVENT_OBJECT_SHOW => {
            let first = STATE.with(|s| s.borrow_mut().as_mut().is_some_and(|st| st.seen.insert(h)));
            if first && !IsIconic(hwnd).as_bool() {
                grow(hwnd);
            }
        }
        _ => {}
    }
}

/// A window appears (opened or restored): it grows out of its icon.
unsafe fn grow(hwnd: HWND) {
    if !is_app_window(hwnd) {
        return;
    }
    // Still parked from an animation: put it back before anything else.
    cancel(hwnd);
    if game_or_fullscreen(hwnd) {
        return;
    }
    let Some(win) = frame_rect(hwnd) else { return };
    if win.right - win.left < 240 || win.bottom - win.top < 160 {
        return;
    }
    let Some(icon) = icon_for(hwnd) else { return };
    // The window waits off-screen while its picture grows (DWM still draws it there).
    let mut wr = RECT::default();
    if GetWindowRect(hwnd, &mut wr).is_err() {
        return;
    }
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.own_moves.insert(hwnd.0 as isize);
            st.rects.insert(hwnd.0 as isize, win);
        }
    });
    // Just past the left edge of all screens (far-off coordinates can be clamped or
    // scaled by Windows and never come back).
    let (vx, _, _, _) = virtual_screen();
    let parked = SetWindowPos(
        hwnd,
        None,
        vx - (wr.right - wr.left) - 200,
        wr.top,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
    )
    .is_ok();
    if parked {
        PARK.with(|p| p.borrow_mut().insert(hwnd.0 as isize, wr));
    }
    begin(hwnd, Kind::Grow, win, icon, parked);
}

thread_local! {
    /// Window rects (as GetWindowRect gives them) to put parked windows back to.
    static PARK: std::cell::RefCell<HashMap<isize, RECT>> = std::cell::RefCell::new(HashMap::new());
}

/// Ends a running animation of this window at once (its window put back first).
unsafe fn cancel(hwnd: HWND) {
    let old = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        let i = st.anims.iter().position(|a| a.src == hwnd)?;
        st.own_moves.remove(&(hwnd.0 as isize));
        Some(st.anims.remove(i))
    });
    if let Some(a) = old {
        finish(&a);
    }
}

unsafe fn begin(hwnd: HWND, kind: Kind, win: RECT, icon: RECT, parked: bool) {
    STATE.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return };
        let Ok(thumb) = DwmRegisterThumbnail(st.overlay, hwnd) else {
            return;
        };
        if st.anims.is_empty() {
            // Just under the bar, above everything else.
            let bar = BAR.load(Ordering::SeqCst);
            let after = if bar != 0 { HWND(bar as *mut _) } else { HWND_TOPMOST };
            let (x, y, w, h) = virtual_screen();
            st.origin = (x, y);
            let _ = SetWindowPos(st.overlay, Some(after), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        let slow = std::env::var("LUCENT_GENIE_SLOW").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
        let dur = match kind {
            Kind::Minimize => Duration::from_millis(330),
            Kind::Grow => Duration::from_millis(300),
        } * slow;
        st.anims.push(Anim { src: hwnd, thumb, kind, win, icon, start: Instant::now(), dur, parked, after: 0 });
    });
    frame();
}

fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Draws every running animation once; ends the finished ones.
unsafe fn frame() {
    STATE.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return };
        let (ox, oy) = st.origin;
        let mut done = Vec::new();
        for (i, a) in st.anims.iter_mut().enumerate() {
            let t = (a.start.elapsed().as_secs_f32() / a.dur.as_secs_f32()).clamp(0.0, 1.0);
            // p: 0 = the window's place, 1 = the icon.
            let p = match a.kind {
                Kind::Minimize => t,
                Kind::Grow => 1.0 - t,
            };
            // A funnel: the width narrows ahead of the height, the bottom leads the way.
            let pw = ease_in_out((p * 1.25).min(1.0));
            let ph = ease_in_out(p);
            let py = ease_in_out((p * 1.1).min(1.0));
            let (wl, wt, wr, wb) = (a.win.left as f32, a.win.top as f32, a.win.right as f32, a.win.bottom as f32);
            let (il, it, ir, ib) = (a.icon.left as f32, a.icon.top as f32, a.icon.right as f32, a.icon.bottom as f32);
            let cx = lerp((wl + wr) / 2.0, (il + ir) / 2.0, pw);
            let w = lerp(wr - wl, (ir - il) * 0.9, pw);
            let h = lerp(wb - wt, (ib - it) * 0.9, ph);
            let bottom = lerp(wb, ib, py);
            let top = bottom - h;
            let dst = RECT {
                left: (cx - w / 2.0).round() as i32 - ox,
                top: top.round() as i32 - oy,
                right: (cx + w / 2.0).round() as i32 - ox,
                bottom: bottom.round() as i32 - oy,
            };
            let alpha = if p > 0.72 { 1.0 - (p - 0.72) / 0.28 * 0.85 } else { 1.0 };
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: dst,
                opacity: (alpha * 255.0).clamp(0.0, 255.0) as u8,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            let _ = DwmUpdateThumbnailProperties(a.thumb, &props);
            if t >= 1.0 {
                if a.after == 0 {
                    release(a);
                }
                a.after += 1;
                // A grown window: keep the picture until the window is surely back.
                if !a.parked || matches!(a.kind, Kind::Minimize) {
                    done.push(i);
                } else if is_back(a) || a.after > 30 {
                    done.push(i);
                } else if a.after % 6 == 0 {
                    release(a);
                }
            }
        }
        for i in done.into_iter().rev() {
            let a = st.anims.remove(i);
            finish(&a);
            st.own_moves.remove(&(a.src.0 as isize));
        }
        if st.anims.is_empty() {
            let _ = ShowWindow(st.overlay, SW_HIDE);
        }
    });
}

/// The parked window is where it belongs again.
unsafe fn is_back(a: &Anim) -> bool {
    let Some(r) = PARK.with(|p| p.borrow().get(&(a.src.0 as isize)).copied()) else { return true };
    let mut now = RECT::default();
    if GetWindowRect(a.src, &mut now).is_err() {
        return true; // gone
    }
    (now.left - r.left).abs() <= 2 && (now.top - r.top).abs() <= 2
}

/// Puts a parked window back (without waiting on its app); asked again until it lands.
unsafe fn release(a: &Anim) {
    if a.parked {
        if let Some(r) = PARK.with(|p| p.borrow().get(&(a.src.0 as isize)).copied()) {
            // minimized meanwhile: it would open off-screen next time
            if IsIconic(a.src).as_bool() {
                let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let (vx, _, _, _) = virtual_screen();
                if GetWindowPlacement(a.src, &mut p).is_ok() && p.rcNormalPosition.right <= vx {
                    let by = r.left - (vx - (r.right - r.left) - 200);
                    p.rcNormalPosition.left += by;
                    p.rcNormalPosition.right += by;
                    p.flags = WPF_ASYNCWINDOWPLACEMENT;
                    let _ = SetWindowPlacement(a.src, &p);
                }
                return;
            }
            let _ = SetWindowPos(
                a.src,
                None,
                r.left,
                r.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

/// Ends an animation: the window is back, the picture goes.
unsafe fn finish(a: &Anim) {
    if a.parked && !is_back(a) {
        // Last resort: wait for the app to take the move.
        if let Some(r) = PARK.with(|p| p.borrow().get(&(a.src.0 as isize)).copied()) {
            let _ = SetWindowPos(a.src, None, r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
    }
    PARK.with(|p| p.borrow_mut().remove(&(a.src.0 as isize)));
    let _ = DwmUnregisterThumbnail(a.thumb);
}
