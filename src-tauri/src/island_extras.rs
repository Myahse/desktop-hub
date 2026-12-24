//! More for the island: the volume as you change it, which apps use the microphone, camera
//! or screen right now, the next meeting from Windows' calendar, and Focus (messages wait
//! while you work and are summed up after). Each reads cheaply and only while the island
//! is on; brightness comes as a Windows event to the taskbar window (no polling).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

// ——— Focus ———

static FOCUS: AtomicBool = AtomicBool::new(false);
/// Messages that waited during Focus: (app, how many).
static HELD: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());

pub fn focus_on() -> bool {
    FOCUS.load(Ordering::SeqCst)
}

pub fn focus_start() {
    if let Ok(mut h) = HELD.lock() {
        h.clear();
    }
    FOCUS.store(true, Ordering::SeqCst);
}

/// Ends Focus: what waited meanwhile, most first.
pub fn focus_end() -> Vec<(String, u32)> {
    FOCUS.store(false, Ordering::SeqCst);
    let mut held = HELD.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default();
    held.sort_by(|a, b| b.1.cmp(&a.1));
    held
}

/// A message came in during Focus: count it instead of showing it.
pub fn focus_hold(app: &str, n: u32) {
    if let Ok(mut h) = HELD.lock() {
        match h.iter_mut().find(|(a, _)| a == app) {
            Some((_, c)) => *c += n,
            None => h.push((app.to_string(), n)),
        }
    }
}

pub fn focus_held() -> u32 {
    HELD.lock().map(|h| h.iter().map(|(_, n)| n).sum()).unwrap_or(0)
}

// ——— Microphone, camera, screen in use ———

/// What is being used right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sense {
    Mic,
    Camera,
    Screen,
}

/// Apps using the microphone, camera or screen capture now (Windows' own privacy record,
/// the one behind the taskbar's mic icon): (what, app name).
#[cfg(windows)]
pub fn in_use() -> Vec<(Sense, String)> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ};

    unsafe fn open(parent: HKEY, path: &str) -> Option<HKEY> {
        let w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let mut k = HKEY::default();
        RegOpenKeyExW(parent, PCWSTR(w.as_ptr()), Some(0), KEY_READ, &mut k).is_ok().then_some(k)
    }
    unsafe fn qword(k: HKEY, name: &str) -> Option<u64> {
        let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let mut v = 0u64;
        let mut n = 8u32;
        RegQueryValueExW(k, PCWSTR(w.as_ptr()), None, None, Some(&mut v as *mut u64 as *mut u8), Some(&mut n)).is_ok().then_some(v)
    }
    unsafe fn subkeys(k: HKEY) -> Vec<String> {
        let mut out = Vec::new();
        let mut i = 0;
        loop {
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(k, i, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
            i += 1;
        }
        out
    }
    /// Apps under `k` whose last use started and hasn't stopped.
    unsafe fn using(k: HKEY, out: &mut Vec<String>) {
        for name in subkeys(k) {
            if name == "NonPackaged" {
                continue;
            }
            if let Some(app) = open(k, &name) {
                let start = qword(app, "LastUsedTimeStart").unwrap_or(0);
                let stop = qword(app, "LastUsedTimeStop").unwrap_or(1);
                if start != 0 && stop == 0 {
                    out.push(pretty(&name));
                }
                let _ = RegCloseKey(app);
            }
        }
    }
    /// "C:#Program Files#Discord#Discord.exe" → "Discord"; "Microsoft.WindowsCamera_8wekyb…" → "WindowsCamera".
    fn pretty(key: &str) -> String {
        let last = key.rsplit('#').next().unwrap_or(key);
        let stem = last.strip_suffix(".exe").or_else(|| last.strip_suffix(".EXE")).unwrap_or(last);
        let stem = stem.split('_').next().unwrap_or(stem);
        stem.rsplit('.').next().unwrap_or(stem).to_string()
    }

    let base = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
    let mut found = Vec::new();
    unsafe {
        for (sense, cap) in [(Sense::Mic, "microphone"), (Sense::Camera, "webcam"), (Sense::Screen, "graphicsCaptureProgrammatic")] {
            let Some(k) = open(HKEY_CURRENT_USER, &format!("{base}\\{cap}")) else { continue };
            let mut apps = Vec::new();
            using(k, &mut apps);
            if let Some(np) = open(k, "NonPackaged") {
                using(np, &mut apps);
                let _ = RegCloseKey(np);
            }
            let _ = RegCloseKey(k);
            for app in apps {
                // our own window thumbnails aren't a recording
                if !app.eq_ignore_ascii_case("desktop-hub") {
                    found.push((sense, app));
                }
            }
        }
    }
    found
}

#[cfg(not(windows))]
pub fn in_use() -> Vec<(Sense, String)> {
    Vec::new()
}

// ——— The volume ———

/// The speakers' volume (0–1) and whether they're muted, from a reader kept between calls.
#[cfg(windows)]
pub fn volume() -> Option<(f32, bool)> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    thread_local! {
        static EP: std::cell::RefCell<Option<(IAudioEndpointVolume, std::time::Instant)>> = const { std::cell::RefCell::new(None) };
    }
    EP.with(|ep| unsafe {
        let mut ep = ep.borrow_mut();
        // the default speakers can change (headphones in): look again every few seconds
        if ep.as_ref().is_none_or(|(_, at)| at.elapsed() > Duration::from_secs(4)) {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let dev = e.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            *ep = Some((dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?, std::time::Instant::now()));
        }
        let (v, _) = ep.as_ref()?;
        Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool()))
    })
}

#[cfg(not(windows))]
pub fn volume() -> Option<(f32, bool)> {
    None
}

// ——— The next meeting ———

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    /// When it starts and ends (unix seconds).
    pub start: i64,
    pub end: i64,
    /// A Teams / Zoom / Meet / Webex link to join it.
    pub link: Option<String>,
}

/// The next appointment in Windows' calendar starting within `ahead` (or under way), not
/// all-day. None when there is none, or the calendar can't be read.
#[cfg(windows)]
pub fn next_meeting(ahead: Duration) -> Option<Meeting> {
    std::thread::spawn(move || -> Option<Meeting> {
        use windows::ApplicationModel::Appointments::{AppointmentManager, AppointmentStoreAccessType};
        use windows::Foundation::{DateTime, TimeSpan};
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
        let to_ticks = |unix: i64| unix * 10_000_000 + 116_444_736_000_000_000;
        let store = AppointmentManager::RequestStoreAsync(AppointmentStoreAccessType::AllCalendarsReadOnly).ok()?.get().ok()?;
        // look from a little back, to catch one that has just begun
        let from = DateTime { UniversalTime: to_ticks(now - 15 * 60) };
        let span = TimeSpan { Duration: (ahead.as_secs() as i64 + 15 * 60) * 10_000_000 };
        let list = store.FindAppointmentsAsync(from, span).ok()?.get().ok()?;
        let mut best: Option<Meeting> = None;
        for a in list {
            if a.AllDay().unwrap_or(false) {
                continue;
            }
            let start = (a.StartTime().ok()?.UniversalTime - 116_444_736_000_000_000) / 10_000_000;
            let end = start + a.Duration().map(|d| d.Duration / 10_000_000).unwrap_or(1800);
            // over, or under way for more than 10 minutes: not "next"
            if end <= now || now - start > 600 {
                continue;
            }
            let title = a.Subject().map(|s| s.to_string()).unwrap_or_default();
            let text = format!(
                "{} {} {}",
                a.OnlineMeetingLink().map(|s| s.to_string()).unwrap_or_default(),
                a.Location().map(|s| s.to_string()).unwrap_or_default(),
                a.Details().map(|s| s.to_string()).unwrap_or_default()
            );
            let m = Meeting {
                id: a.LocalId().map(|s| s.to_string()).unwrap_or_else(|_| format!("{start}{title}")),
                title: if title.trim().is_empty() { "Meeting".into() } else { title },
                start,
                end,
                link: join_link(&text),
            };
            if best.as_ref().is_none_or(|b| m.start < b.start) {
                best = Some(m);
            }
        }
        best
    })
    .join()
    .ok()
    .flatten()
}

#[cfg(not(windows))]
pub fn next_meeting(_ahead: Duration) -> Option<Meeting> {
    None
}

/// The first video-call link in the text.
fn join_link(text: &str) -> Option<String> {
    const HOSTS: [&str; 6] = ["teams.microsoft.com", "teams.live.com", "zoom.us", "meet.google.com", "webex.com", "whereby.com"];
    text.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '"' || c == '(' || c == ')')
        .find(|w| w.starts_with("https://") && HOSTS.iter().any(|h| w.contains(h)))
        .map(|w| w.trim_end_matches(['.', ',', ';']).to_string())
}

/// Opens a link in the default browser (or the meeting app that claims it).
pub fn open_link(url: &str) {
    if url.starts_with("https://") {
        let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", url]).spawn();
    }
}

// ——— Earbuds' battery ———

/// The battery (0–100) of the Bluetooth device whose name matches `name`, as Windows
/// reports it for headsets and earbuds. None if it doesn't report one.
#[cfg(windows)]
pub fn bt_battery(name: &str) -> Option<u8> {
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDevicePropertyW, SetupDiGetDeviceRegistryPropertyW, DIGCF_ALLCLASSES,
        DIGCF_PRESENT, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
    };
    use windows::Win32::Devices::Properties::DEVPROPTYPE;
    use windows::Win32::Foundation::DEVPROPKEY;
    let key = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
    let want = device_key(name);
    if want.len() < 3 {
        return None;
    }
    unsafe {
        let set = SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT).ok()?;
        let mut found = None;
        let mut i = 0;
        loop {
            let mut d = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut d).is_err() {
                break;
            }
            i += 1;
            let mut t = DEVPROPTYPE(0);
            let mut b = [0u8; 4];
            if SetupDiGetDevicePropertyW(set, &d, &key, &mut t, Some(&mut b), None, 0).is_err() {
                continue;
            }
            let mut nb = [0u8; 512];
            if SetupDiGetDeviceRegistryPropertyW(set, &d, SPDRP_FRIENDLYNAME, None, Some(&mut nb), None).is_err() {
                continue;
            }
            let w: Vec<u16> = nb.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            let have = device_key(&String::from_utf16_lossy(&w));
            if have.len() >= 3 && (have.contains(&want) || want.contains(&have)) {
                found = Some(b[0].min(100));
                break;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        found
    }
}

#[cfg(not(windows))]
pub fn bt_battery(_name: &str) -> Option<u8> {
    None
}

/// "Headphones (Galaxy Buds2 Hands-Free AG)" → "galaxybuds2": what two names of one
/// device have in common.
fn device_key(name: &str) -> String {
    let inner = match (name.find('('), name.rfind(')')) {
        (Some(a), Some(b)) if b > a + 1 => &name[a + 1..b],
        _ => name,
    };
    let mut l = inner.to_lowercase();
    for tail in ["hands-free ag audio", "hands-free ag", "hands-free", "stereo", "avrcp transport", " le"] {
        if let Some(i) = l.find(tail) {
            l.truncate(i);
        }
    }
    l.chars().filter(|c| c.is_alphanumeric()).collect()
}

// ——— How long you've been at it ———

/// When somebody was last really there: where the pointer was then, when that was, and when it
/// was last looked at.
#[derive(Clone, Copy)]
struct Seen {
    at: (i32, i32),
    touched: std::time::Instant,
    looked: std::time::Instant,
}

impl Seen {
    /// The pointer is `now`; `key`: something was pressed. How long nobody has been there.
    fn look(was: Option<Self>, now: (i32, i32), key: bool, time: std::time::Instant) -> Self {
        // (a hand resting on the mouse isn't somebody coming back)
        const FAR: i32 = 24;
        match was {
            Some(s) if !key
                && (s.at.0 - now.0).abs() <= FAR
                && (s.at.1 - now.1).abs() <= FAR
                && time.duration_since(s.looked).as_secs() < 5 => Self { looked: time, ..s },
            _ => Self { at: now, touched: time, looked: time },
        }
    }
}

/// Milliseconds since somebody touched the PC. Some devices (a pen tablet, a game controller,
/// a tired touchpad) tell Windows all the time that they were touched: then the pointer has to
/// have moved, or something to have been pressed (whether, never which). Call it often.
#[cfg(windows)]
pub fn idle_ms() -> u64 {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let told = told_idle_ms();
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return told;
    }
    // (0xC3–0xDA: a controller's sticks and buttons, which may drift)
    let key = told < 5000 && (1..=254).filter(|v| !(0xC3..=0xDA).contains(v)).fold(false, |k, v| k | (unsafe { GetAsyncKeyState(v) } != 0));
    let Ok(mut seen) = SEEN.lock() else { return told };
    let now = std::time::Instant::now();
    let s = Seen::look(*seen, (p.x, p.y), key, now);
    *seen = Some(s);
    told.max(now.duration_since(s.touched).as_millis() as u64)
}

/// What Windows says about it.
#[cfg(windows)]
fn told_idle_ms() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !GetLastInputInfo(&mut li).as_bool() {
            return 0;
        }
        GetTickCount().wrapping_sub(li.dwTime) as u64
    }
}

#[cfg(not(windows))]
pub fn idle_ms() -> u64 {
    0
}

#[cfg(test)]
mod away {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_noisy_device_is_not_somebody() {
        let t = Instant::now();
        let after = |s: Seen, at, key, secs| Seen::look(Some(s), at, key, t + Duration::from_secs(secs));
        let mut s = Seen::look(None, (500, 500), false, t);
        // nobody there: the pointer trembles at most
        for i in 1..=300 {
            s = after(s, (500 + (i % 3) as i32, 500), false, i);
        }
        assert_eq!(s.touched, t);
        // a key, or the pointer going somewhere
        assert_eq!(after(s, (500, 500), true, 301).touched, t + Duration::from_secs(301));
        assert_eq!(after(s, (560, 500), false, 301).touched, t + Duration::from_secs(301));
        // not looked at for a while: who knows
        assert_eq!(after(s, (500, 500), false, 320).touched, t + Duration::from_secs(320));
    }
}
