//! What Momo can notice about the computer around him. Everything here only *looks*: it never
//! touches other apps, never reads what you type (only that keys go down), never records
//! anything.
//!
//! - windows: every visible window top he could stand on (the parts not covered by windows in
//!   front), what kind of app it is (folder, browser, music, video, chat, editor, notification);
//! - sound: how loud the computer is playing, beats, and which app the sound comes from;
//! - typing: how fast keys are going down, where the text cursor (caret) is when the app shows
//!   one, and Enter after some typing (= "sent!");
//! - messages: an unread count going up in a window title ("(3) WhatsApp"), a notification;
//! - the window in front: when you switch app, when the page (title) changes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::pet::{Ground, Spot};

// ---- what Desktop Hub tells him (ws.rs): where its widgets and its search field are

static WIDGETS: Mutex<Vec<[f32; 4]>> = Mutex::new(Vec::new());
static PERCH: Mutex<Option<[f32; 4]>> = Mutex::new(None);

pub fn set_widgets(rects: Vec<[f32; 4]>) {
    if let Ok(mut w) = WIDGETS.lock() {
        *w = rects.into_iter().take(64).collect();
    }
}

pub fn set_perch(rect: Option<[f32; 4]>) {
    if let Ok(mut p) = PERCH.lock() {
        *p = rect;
    }
}

// ---- the text box you type in, for apps that show no text cursor (Claude, browsers...):
// Windows' accessibility tells where the focused box is. Only its place and whether it is a
// password box are read, never its text. On its own thread, at most twice a second, only
// while you type.

/// the window being typed in (0: nobody types)
static WANT_BOX: AtomicIsize = AtomicIsize::new(0);
/// that window, and its focused box: left, top, right, bottom
static TYPE_BOX: Mutex<Option<(isize, [f32; 4], Instant)>> = Mutex::new(None);

fn start_box_finder() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("momo-typebox".into()).spawn(|| unsafe {
        use windows::Win32::UI::Accessibility::*;
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(450));
            let fg = WANT_BOX.load(Ordering::SeqCst);
            if fg == 0 {
                continue;
            }
            let found = (|| -> Option<[f32; 4]> {
                let el = ui.GetFocusedElement().ok()?;
                if el.CurrentIsPassword().ok()?.as_bool() {
                    return None;
                }
                // it must belong to the window in front
                let mut pid = 0u32;
                GetWindowThreadProcessId(HWND(fg as *mut _), Some(&mut pid));
                if el.CurrentProcessId().ok()? as u32 != pid {
                    return None;
                }
                let kind = el.CurrentControlType().ok()?;
                if kind != UIA_EditControlTypeId && kind != UIA_DocumentControlTypeId && kind != UIA_ComboBoxControlTypeId {
                    return None;
                }
                let r = el.CurrentBoundingRectangle().ok()?;
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                // a text field, not a whole page (a document fills the window: the window top does)
                (w >= 60 && h >= 12 && h <= 420).then_some([r.left as f32, r.top as f32, r.right as f32, r.bottom as f32])
            })();
            if let Ok(mut b) = TYPE_BOX.lock() {
                *b = found.map(|r| (fg, r, Instant::now()));
            }
        }
    });
}

pub struct Sensed {
    pub ledges: Vec<Ground>,
    /// how surely music has been playing for a little while, 0..1
    pub music: f32,
    pub beat: bool,
    pub music_at: Option<isize>,
    pub video: bool,
    /// keys per second, smoothed
    pub typing: f32,
    pub typing_in: Option<isize>,
    /// text cursor: x, top, bottom (screen pixels)
    pub caret: Option<(f32, f32, f32)>,
    /// no text cursor, but the box being typed in (or Desktop Hub's search field): left, top, right
    pub type_box: Option<(f32, f32, f32)>,
    /// Desktop Hub's search field just opened / is open
    pub perch_new: bool,
    pub perching: bool,
    pub sent: bool,
    pub message: Option<isize>,
    pub fg: Option<isize>,
    pub fg_changed: bool,
    pub page_changed: bool,
    /// a music app (Spotify...) just opened or came back up from the taskbar
    pub music_app: Option<isize>,
}

struct Audio {
    meter: IAudioMeterInformation,
    sessions: IAudioSessionManager2,
}

pub struct Senses {
    exe: HashMap<u32, String>,
    unread: HashMap<isize, u32>,
    audio: Option<Audio>,
    audio_retry: Instant,
    env_slow: f32,
    playing: f32,
    last_beat: Instant,
    loud_exe: Option<String>,
    last_scan: Instant,
    keys_down: [bool; 256],
    typing: f32,
    last_key: Instant,
    enter_down: bool,
    fg: isize,
    fg_title: String,
    first: bool,
    /// music app windows that were up (not minimized) last time
    music_up: Vec<isize>,
    perch_was: bool,
    /// the windows as last listed, where each frame was (as Windows itself says), and when
    wins: Vec<Win>,
    raw: Vec<RECT>,
    listed: Option<(Instant, isize)>,
}

/// the keys whose presses count as typing: letters, digits, space, backspace, punctuation
fn typing_key(vk: usize) -> bool {
    matches!(vk, 0x08 | 0x20 | 0x30..=0x39 | 0x41..=0x5A | 0xBA..=0xC0 | 0xDB..=0xDE)
}

fn wide(buf: &[u16], n: i32) -> String {
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn rect_of(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    r
}

fn cloaked(h: HWND) -> bool {
    let mut c = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4);
    }
    c != 0
}

fn work_top(r: &RECT) -> i32 {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: (r.left + r.right) / 2, y: r.top.max(0) }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        mi.rcWork.top
    }
}

/// "(3) WhatsApp", "Inbox (12) - Gmail": the first number in brackets
fn unread_in(title: &str) -> Option<u32> {
    let s = title.find('(')?;
    let rest = &title[s + 1..];
    let e = rest.find(')')?;
    let n = rest[..e].trim().trim_end_matches('+');
    if n.is_empty() || n.len() > 4 {
        return None;
    }
    n.parse().ok()
}

fn kind_of(exe: &str, class: &str, title: &str) -> Spot {
    let t = title.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if class == "CabinetWClass" {
        return Spot::Folder;
    }
    if exe == "shellexperiencehost" || exe == "shellhost" {
        return Spot::Toast;
    }
    let chat_words = ["whatsapp", "messenger", "discord", "telegram", "slack", "teams", "signal", "gmail", "outlook", "inbox"];
    match exe {
        "chrome" | "msedge" | "firefox" | "brave" | "opera" | "vivaldi" | "arc" | "librewolf" => {
            if has(&["youtube music", "spotify", "soundcloud", "deezer", "apple music", "tidal"]) {
                Spot::Music
            } else if has(&["youtube", "netflix", "twitch", "prime video", "disney+", "crunchyroll", "vimeo"]) {
                Spot::Video
            } else if has(&chat_words) {
                Spot::Chat
            } else {
                Spot::Browser
            }
        }
        "spotify" | "applemusic" | "itunes" | "deezer" | "tidal" | "musicbee" | "foobar2000" | "winamp" | "aimp" => Spot::Music,
        "vlc" | "mpc-hc64" | "mpc-hc" | "mpv" | "potplayermini64" | "microsoft.media.player" | "netflix" => Spot::Video,
        "discord" | "whatsapp" | "whatsapp.root" | "telegram" | "ms-teams" | "teams" | "slack" | "signal" | "messenger" => Spot::Chat,
        "code" | "notepad" | "notepad++" | "winword" | "sublime_text" | "obsidian" | "notion" | "devenv" | "idea64" | "cursor" => Spot::Editor,
        _ if has(&chat_words) => Spot::Chat,
        _ => Spot::Window,
    }
}

struct Win {
    h: HWND,
    r: RECT,
    kind: Spot,
    exe: String,
    title: String,
    /// a real app window he may stand on (not a tooltip, not the taskbar...)
    standable: bool,
    minimized: bool,
    /// hides what is behind it (see-through, click-through overlays don't)
    occludes: bool,
}

impl Senses {
    pub fn new() -> Senses {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let now = Instant::now();
        let mut s = Senses {
            exe: HashMap::new(),
            unread: HashMap::new(),
            audio: None,
            audio_retry: now,
            env_slow: 0.0,
            playing: 0.0,
            last_beat: now,
            loud_exe: None,
            last_scan: now,
            keys_down: [false; 256],
            typing: 0.0,
            last_key: now - std::time::Duration::from_secs(60),
            enter_down: false,
            fg: 0,
            fg_title: String::new(),
            first: true,
            music_up: Vec::new(),
            perch_was: false,
            wins: vec![],
            raw: vec![],
            listed: None,
        };
        s.audio = Self::open_audio();
        s
    }

    fn open_audio() -> Option<Audio> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let meter: IAudioMeterInformation = dev.Activate(CLSCTX_ALL, None).ok()?;
            let sessions: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None).ok()?;
            Some(Audio { meter, sessions })
        }
    }

    fn exe_name(&mut self, pid: u32) -> String {
        if let Some(e) = self.exe.get(&pid) {
            return e.clone();
        }
        let mut name = String::new();
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                    let full = String::from_utf16_lossy(&buf[..len as usize]);
                    let file = full.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
                    name = file.trim_end_matches(".exe").to_string();
                }
                let _ = CloseHandle(h);
            }
        }
        if self.exe.len() > 500 {
            self.exe.clear();
        }
        self.exe.insert(pid, name.clone());
        name
    }

    /// every visible top-level window, front to back (minimized ones too: their titles still
    /// tell about new messages, but they are nowhere to stand)
    /// The same, but all of it (names, titles, who covers whom) only eight times a second or when
    /// another window comes to the front. In between only those he could stand on are followed.
    fn around(&mut self, own: HWND) -> Vec<Win> {
        let raw = |h: HWND| {
            let mut r = RECT::default();
            unsafe { GetWindowRect(h, &mut r).is_ok().then_some(r) }
        };
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let fresh = self.listed.is_some_and(|(t, f)| f == front && t.elapsed().as_millis() < 125);
        let mut wins = std::mem::take(&mut self.wins);
        let mut same = fresh;
        if fresh {
            for (w, was) in wins.iter_mut().zip(&mut self.raw).filter(|(w, _)| w.standable) {
                match raw(w.h) {
                    // (gone, or a new size: look properly)
                    Some(r) if r.right - r.left == was.right - was.left && r.bottom - r.top == was.bottom - was.top => {
                        let (dx, dy) = (r.left - was.left, r.top - was.top);
                        w.r = RECT { left: w.r.left + dx, top: w.r.top + dy, right: w.r.right + dx, bottom: w.r.bottom + dy };
                        *was = r;
                    }
                    _ => same = false,
                }
            }
        }
        if !same {
            wins = self.windows(own);
            self.raw = wins.iter().map(|w| if w.standable { raw(w.h).unwrap_or_default() } else { RECT::default() }).collect();
            self.listed = Some((Instant::now(), front));
        }
        wins
    }

    fn windows(&mut self, own: HWND) -> Vec<Win> {
        let mut out = Vec::new();
        unsafe {
            let mut h = GetTopWindow(None).unwrap_or_default();
            let mut guard = 0;
            while !h.0.is_null() && guard < 2000 {
                guard += 1;
                let next = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
                let minimized = IsIconic(h).as_bool();
                if h != own && IsWindowVisible(h).as_bool() && (minimized || !cloaked(h)) {
                    let r = rect_of(h);
                    if minimized || (r.right - r.left >= 40 && r.bottom - r.top >= 30) {
                        let mut cb = [0u16; 80];
                        let n = GetClassNameW(h, &mut cb);
                        let class = wide(&cb, n);
                        let mut tb = [0u16; 256];
                        let n = GetWindowTextW(h, &mut tb);
                        let title = wide(&tb, n);
                        let mut pid = 0u32;
                        GetWindowThreadProcessId(h, Some(&mut pid));
                        let exe = self.exe_name(pid);
                        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                        let mut kind = kind_of(&exe, &class, &title);
                        if kind == Spot::Toast && (minimized || r.bottom - r.top > 400) {
                            kind = Spot::Window; // the notification centre, not a single notification
                        }
                        let shell = matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
                        let see_through = ex & WS_EX_TRANSPARENT.0 != 0 || (ex & WS_EX_LAYERED.0 != 0 && title.is_empty());
                        let standable = !shell
                            && !minimized
                            && !see_through
                            && (kind == Spot::Toast || (ex & WS_EX_TOOLWINDOW.0 == 0 && !title.is_empty()))
                            && !IsZoomed(h).as_bool()
                            && r.right - r.left >= 160
                            && r.bottom - r.top >= 60;
                        if !shell {
                            out.push(Win { h, r, kind, exe, title, standable, minimized, occludes: !minimized && !see_through });
                        }
                    }
                }
                h = next;
            }
        }
        out
    }

    /// the parts of each window's top edge that nothing in front of it covers
    fn ledges(wins: &[Win]) -> Vec<Ground> {
        let mut out = Vec::new();
        for (i, w) in wins.iter().enumerate() {
            if !w.standable || w.r.top < work_top(&w.r) + 90 {
                continue;
            }
            let y = w.r.top;
            let mut free = vec![(w.r.left, w.r.right)];
            for c in wins[..i].iter().filter(|c| c.occludes) {
                if c.r.top <= y + 3 && c.r.bottom >= y - 3 {
                    let mut next = Vec::new();
                    for (a, b) in free {
                        if c.r.right <= a || c.r.left >= b {
                            next.push((a, b));
                            continue;
                        }
                        if c.r.left > a {
                            next.push((a, c.r.left));
                        }
                        if c.r.right < b {
                            next.push((c.r.right, b));
                        }
                    }
                    free = next;
                }
            }
            for (a, b) in free {
                if b - a < 90 {
                    continue;
                }
                out.push(Ground {
                    y: y as f32,
                    x0: a as f32 + 8.0,
                    x1: b as f32 - 8.0,
                    id: w.h.0 as isize,
                    kind: w.kind,
                    bottom: w.r.bottom as f32,
                    wall_l: (a == w.r.left).then_some(w.r.left as f32),
                    wall_r: (b == w.r.right).then_some(w.r.right as f32),
                });
            }
        }
        out
    }

    /// the tops of Desktop Hub's widgets (on the desktop, so behind every window): the parts
    /// no window covers
    fn widget_ledges(wins: &[Win]) -> Vec<Ground> {
        let rects = WIDGETS.lock().map(|w| w.clone()).unwrap_or_default();
        let mut out = Vec::new();
        for (i, r) in rects.iter().enumerate() {
            let [l, t, rt, b] = r.map(|v| v as i32);
            if rt - l < 90 || b - t < 30 {
                continue;
            }
            let mut free = vec![(l, rt)];
            for c in wins.iter().filter(|c| c.occludes) {
                if c.r.top <= t + 3 && c.r.bottom >= t - 3 {
                    let mut next = Vec::new();
                    for (a, z) in free {
                        if c.r.right <= a || c.r.left >= z {
                            next.push((a, z));
                            continue;
                        }
                        if c.r.left > a {
                            next.push((a, c.r.left));
                        }
                        if c.r.right < z {
                            next.push((c.r.right, z));
                        }
                    }
                    free = next;
                }
            }
            for (a, z) in free {
                if z - a < 90 {
                    continue;
                }
                out.push(Ground {
                    y: t as f32,
                    x0: a as f32 + 8.0,
                    x1: z as f32 - 8.0,
                    id: -100 - i as isize,
                    kind: Spot::Widget,
                    bottom: b as f32,
                    wall_l: (a == l).then_some(l as f32),
                    wall_r: (z == rt).then_some(rt as f32),
                });
            }
        }
        out
    }

    fn loudest_app(&mut self) -> Option<String> {
        let audio = self.audio.as_ref()?;
        let mut best: Option<(f32, u32)> = None;
        unsafe {
            let list = audio.sessions.GetSessionEnumerator().ok()?;
            for i in 0..list.GetCount().ok()? {
                let Ok(c) = list.GetSession(i) else { continue };
                let Ok(c2) = c.cast::<IAudioSessionControl2>() else { continue };
                let pid = c2.GetProcessId().unwrap_or(0);
                if pid == 0 {
                    continue;
                }
                let Ok(m) = c.cast::<IAudioMeterInformation>() else { continue };
                let p = m.GetPeakValue().unwrap_or(0.0);
                if p > 0.01 && best.is_none_or(|b| p > b.0) {
                    best = Some((p, pid));
                }
            }
        }
        let pid = best?.1;
        Some(self.exe_name(pid))
    }

    pub fn tick(&mut self, own: HWND, dt: f32) -> Sensed {
        let wins = self.around(own);
        let mut ledges = Self::ledges(&wins);
        ledges.extend(Self::widget_ledges(&wins));

        // ---- sound
        let mut peak = 0.0;
        if let Some(a) = &self.audio {
            match unsafe { a.meter.GetPeakValue() } {
                Ok(p) => peak = p,
                Err(_) => self.audio = None,
            }
        }
        if self.audio.is_none() && self.audio_retry.elapsed().as_secs() > 5 {
            self.audio_retry = Instant::now();
            self.audio = Self::open_audio(); // headphones plugged in, device changed...
        }
        let sounding = peak > 0.02;
        self.playing += ((sounding as i32 as f32) - self.playing) * (dt / if sounding { 2.5 } else { 1.2 }).min(1.0);
        let beat = sounding && peak > self.env_slow * 1.35 + 0.03 && self.last_beat.elapsed().as_secs_f32() > 0.28;
        if beat {
            self.last_beat = Instant::now();
        }
        self.env_slow += (peak - self.env_slow) * (dt / 0.6).min(1.0);
        if self.last_scan.elapsed().as_secs_f32() > 1.0 {
            self.last_scan = Instant::now();
            self.loud_exe = if self.playing > 0.2 { self.loudest_app() } else { None };
        }
        let mut music_at = None;
        let mut video = false;
        if let Some(exe) = &self.loud_exe {
            // the browser plays from a helper process with the same exe: prefer its video/music tab
            let mine: Vec<&Win> = wins.iter().filter(|w| &w.exe == exe && w.standable).collect();
            let pick = mine.iter().find(|w| matches!(w.kind, Spot::Video | Spot::Music)).or(mine.first());
            if let Some(w) = pick {
                music_at = Some(w.h.0 as isize);
                video = w.kind == Spot::Video;
            }
        }

        // ---- typing (only counts presses; which key it was is never kept)
        let mut presses = 0;
        let mut enter = false;
        // (nothing touched for a moment: no key can have gone down)
        if crate::away::secs() > 0.6 {
            self.keys_down = [false; 256];
        } else {
            unsafe {
            for vk in 0..256usize {
                if !typing_key(vk) && vk != 0x0D {
                    continue;
                }
                let down = GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0;
                if down && !self.keys_down[vk] {
                    if vk == 0x0D {
                        enter = true;
                    } else {
                        presses += 1;
                    }
                }
                self.keys_down[vk] = down;
            }
            }
        }
        let typed_recently = self.last_key.elapsed().as_secs_f32() < 8.0;
        if presses > 0 {
            self.last_key = Instant::now();
        }
        self.typing += (presses as f32 / dt.max(1e-3) - self.typing) * (dt / 1.5).min(1.0);
        let sent = enter && typed_recently && !self.enter_down;
        self.enter_down = enter;

        // ---- the window in front
        let fgw = unsafe { GetForegroundWindow() };
        let fg = fgw.0 as isize;
        // any real app in front counts, maximized too (only shell windows don't)
        let fg_ok = fg != 0 && fgw != own && wins.iter().any(|w| w.h == fgw && unsafe { !IsIconic(fgw).as_bool() });
        let fg_title = wins.iter().find(|w| w.h == fgw).map(|w| w.title.clone()).unwrap_or_default();
        let fg_changed = fg_ok && fg != self.fg && !self.first;
        let page_changed = fg_ok && fg == self.fg && fg_title != self.fg_title && !self.first;
        if fg != own.0 as isize {
            self.fg = fg;
            self.fg_title = fg_title;
        }

        // caret of the app in front (classic apps show one; many modern ones don't)
        let mut caret = None;
        if fg_ok && self.typing > 0.3 {
            unsafe {
                let tid = GetWindowThreadProcessId(fgw, None);
                let mut gi = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                if GetGUIThreadInfo(tid, &mut gi).is_ok() && !gi.hwndCaret.0.is_null() {
                    let rc = gi.rcCaret;
                    let mut a = POINT { x: rc.left, y: rc.top };
                    let mut b = POINT { x: rc.right, y: rc.bottom };
                    let _ = ClientToScreen(gi.hwndCaret, &mut a);
                    let _ = ClientToScreen(gi.hwndCaret, &mut b);
                    if b.y > a.y && (a.x != 0 || a.y != 0) {
                        caret = Some((a.x as f32, a.y as f32, b.y as f32));
                    }
                }
            }
        }

        // no text cursor: the box being typed in (Desktop Hub's search field first)
        let perch = PERCH.lock().ok().and_then(|p| *p);
        let perch_new = perch.is_some() && !self.perch_was;
        self.perch_was = perch.is_some();
        let mut type_box = perch.map(|r| (r[0], r[2], r[1]));
        if type_box.is_none() && caret.is_none() && fg_ok && self.typing > 0.3 {
            start_box_finder();
            WANT_BOX.store(fg, Ordering::SeqCst);
            type_box = TYPE_BOX
                .lock()
                .ok()
                .and_then(|b| *b)
                .filter(|(h, _, at)| *h == fg && at.elapsed().as_secs_f32() < 2.0)
                .map(|(_, r, _)| (r[0], r[2], r[1]));
        } else if self.typing <= 0.3 {
            WANT_BOX.store(0, Ordering::SeqCst);
        }

        // ---- messages: an unread count going up, or a notification popping up
        let mut message = None;
        let mut seen = HashMap::new();
        for w in &wins {
            let id = w.h.0 as isize;
            if let Some(n) = unread_in(&w.title).filter(|_| matches!(w.kind, Spot::Chat | Spot::Browser)) {
                if let Some(&before) = self.unread.get(&id) {
                    if n > before && !self.first {
                        message = Some(id);
                    }
                }
                seen.insert(id, n);
            } else if w.kind == Spot::Toast && !self.unread.contains_key(&id) && !self.first {
                message = Some(id);
                seen.insert(id, 0);
            } else if w.kind == Spot::Toast {
                seen.insert(id, 0);
            } else if matches!(w.kind, Spot::Chat | Spot::Browser) {
                seen.insert(id, 0); // no count = 0 unread
            }
        }
        self.unread = seen;

        // a music app opening: its window is up now and was not a moment ago
        let up: Vec<isize> = wins
            .iter()
            .filter(|w| !w.minimized && !w.title.is_empty() && (w.exe == "spotify" || (w.kind == Spot::Music && w.exe != "chrome" && w.exe != "msedge" && w.exe != "brave" && w.exe != "firefox")))
            .map(|w| w.h.0 as isize)
            .collect();
        let music_app = if self.first { None } else { up.iter().find(|h| !self.music_up.contains(h)).copied() };
        self.music_up = up;
        self.first = false;
        self.wins = wins;

        Sensed {
            ledges,
            music: self.playing,
            beat,
            music_at,
            video,
            typing: self.typing,
            typing_in: fg_ok.then_some(fg).filter(|_| self.typing > 0.3),
            caret,
            type_box,
            perch_new,
            perching: perch.is_some(),
            sent,
            message,
            fg: fg_ok.then_some(fg),
            fg_changed,
            page_changed,
            music_app,
        }
    }
}

/// A window people write letters in (by its program and its title alone).
pub fn writes(h: HWND) -> bool {
    let mut pid = 0u32;
    let mut b = [0u16; 520];
    let mut n = b.len() as u32;
    let mut t = [0u16; 256];
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if !ok {
            return false;
        }
        let k = GetWindowTextW(h, &mut t);
        let (path, title) = (String::from_utf16_lossy(&b[..n as usize]).to_lowercase(), wide(&t, k).to_lowercase());
        let exe = path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string();
        match exe.as_str() {
            "winword" | "notepad" | "wordpad" | "outlook" | "olk" | "thunderbird" | "onenote" | "soffice.bin" | "soffice" | "hxoutlook" => true,
            "chrome" | "msedge" | "firefox" | "brave" | "opera" | "vivaldi" => ["gmail", "outlook", "word", "proton mail", "yahoo mail", "linkedin"].iter().any(|w| title.contains(w)),
            _ => false,
        }
    }
}
