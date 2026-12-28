//! Apps that stay in the background, with no window, and hold RAM: which ones this laptop can
//! do without, and closing them.
//!
//! Only programs of the person using the PC are looked at, never Windows itself, services,
//! drivers, protection, remote access, file sync, or what runs the laptop's own keys, fans
//! and lights (`KEPT`). An app is proposed when it is known, has no window (nor anything it
//! started), does nothing, and wasn't used lately on this laptop. Nothing is closed unasked:
//! by a click, or by itself for the apps set to "Always".

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const AUTO: &str = "background_auto";
/// Not used for this long: it can go.
const UNUSED: i64 = 30 * 60;
/// In the background this long before it is closed by itself; longer when nothing says when it
/// was last used ("Remember what I use" is off, or was just forgotten).
const AUTO_AFTER: Duration = Duration::from_secs(10 * 60);
const AUTO_UNKNOWN: Duration = Duration::from_secs(30 * 60);
/// More of one processor than this: it is doing something.
const WORKING: f64 = 0.03;
/// So is one that reads, writes or downloads more than this in a second.
const MOVING: f64 = 150_000.0;
/// What stops without a launcher: one is never closed while a game runs.
const GAMES: &str = "Games don't update";
/// Where launchers put their games.
const GAME_FOLDERS: &[&str] = &["\\steamapps\\common\\", "\\epic games\\", "\\ea games\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\ubisoft game launcher\\games\\", "\\riot games\\", "\\xboxgames\\"];

/// An app that can go: its name, its programs, and what stops without it.
type Known = (&'static str, &'static [&'static str], &'static str);
const KNOWN: &[Known] = &[
    ("Steam", &["steam.exe", "steamwebhelper.exe"], "Games don't update"),
    ("Epic Games", &["epicgameslauncher.exe", "epicwebhelper.exe"], "Games don't update"),
    ("EA app", &["eadesktop.exe", "ealauncher.exe", "eacefsubprocess.exe"], "Games don't update"),
    ("GOG Galaxy", &["galaxyclient.exe", "galaxyclient helper.exe"], "Games don't update"),
    ("Ubisoft Connect", &["upc.exe", "uplaywebcore.exe", "ubisoftconnect.exe"], "Games don't update"),
    ("Battle.net", &["battle.net.exe"], "Games don't update"),
    ("Roblox", &["robloxplayerbeta.exe"], "It opens a little slower"),
    ("ChatGPT", &["chatgpt.exe"], "Its shortcut stops"),
    ("Copilot", &["copilot.exe", "m365copilot.exe"], "Its shortcut stops"),
    ("Phone Link", &["phoneexperiencehost.exe", "yourphoneappproxyhost.exe"], "Phone calls don't show"),
    ("WhatsApp", &["whatsapp.exe", "whatsapp.root.exe"], "Messages don't show"),
    ("Telegram", &["telegram.exe"], "Messages don't show"),
    ("Discord", &["discord.exe"], "Messages don't show"),
    ("Teams", &["ms-teams.exe", "msteams.exe"], "Messages don't show"),
    ("Slack", &["slack.exe"], "Messages don't show"),
    ("Skype", &["skype.exe"], "Messages don't show"),
    ("Zoom", &["zoom.exe"], "Meetings don't remind you"),
    ("Spotify", &["spotify.exe"], "It opens a little slower"),
    ("Netflix", &["netflix.exe"], "It opens a little slower"),
    ("Free Download Manager", &["fdm.exe"], "Downloads stop"),
    ("Figma Agent", &["figma_agent.exe"], "Local fonts missing in Figma"),
    ("Adobe Creative Cloud", &["creative cloud.exe", "ccxprocess.exe", "adobe desktop service.exe", "cclibrary.exe"], "Adobe apps don't update"),
    ("iTunes Helper", &["ituneshelper.exe"], "iTunes doesn't open by itself"),
    ("Java updater", &["jusched.exe"], "Java doesn't update by itself"),
];

/// Never closed: the start of the program's name, by what it does.
const KEPT: &[(&str, &[&str])] = &[
    // keys, fans, lights, sound, touchpad and pens, by maker
    ("laptop", &["omen", "hp", "lightstudio", "overlayhelper", "asus", "armoury", "rog", "lenovo", "legion", "vantage", "dell", "alienware", "awcc", "msi", "dragoncenter", "acer", "predator", "nitro", "razer", "samsung", "lghub", "logi", "icue", "corsair", "steelseries", "nv", "intel", "igfx", "amd", "radeon", "rtk", "dts", "dolby", "nahimic", "waves", "syn", "elan", "pentablet", "wacom", "openrgb"]),
    ("remote", &["parsec", "tailscale", "sunshine", "teamviewer", "anydesk", "rustdesk", "zerotier", "wireguard", "openvpn", "protonvpn", "nordvpn", "mullvad"]),
    ("sync", &["onedrive", "dropbox", "googledrive", "protondrive", "icloud", "megasync", "nextcloud"]),
    ("safety", &["security", "msmpeng", "avast", "avg", "bitdefender", "mcafee", "norton", "kaspersky", "eset", "malwarebytes", "1password", "bitwarden", "keepass"]),
    ("work", &["docker", "com.docker", "node", "python", "pwsh", "powershell", "cmd", "bash", "ssh", "git", "cargo", "claude", "codex", "code", "cursor", "java", "postgres", "mysql", "redis", "ollama", "adb", "wsl", "vmware", "virtualbox", "obs"]),
    ("hub", &["desktop-hub", "momo"]),
];

fn kept(exe: &str) -> Option<&'static str> {
    KEPT.iter().find(|(_, names)| names.iter().any(|n| exe.starts_with(n))).map(|(why, _)| *why)
}

fn known(exe: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|(_, exes, _)| exes.contains(&exe))
}

/// One program running, as Windows lists it.
#[derive(Clone, Debug, Default)]
struct Proc {
    pid: u32,
    parent: u32,
    exe: String,
    path: String,
    ram: u64,
    /// Processor time used so far, in seconds, and when it started (100 ns since 1601).
    cpu: f64,
    born: u64,
    window: bool,
    /// Bytes read, written and sent so far.
    io: f64,
    /// It plays or records sound now.
    sound: bool,
    /// It refuses to be closed or even looked at (an administrator's, a game's protection).
    shut: bool,
}

/// An app in the background.
#[derive(Clone, Debug, PartialEq)]
pub struct Idle {
    pub name: &'static str,
    /// What stops without it.
    pub loses: &'static str,
    pub path: String,
    pub ram: u64,
    /// Its programs, with the moment each one started: a number Windows gives again to
    /// another program is then never closed by mistake.
    pub procs: Vec<(u32, u64)>,
    cpu: f64,
    io: f64,
    sound: bool,
}

/// The known apps among `all` that have no window at all, theirs or of something they started.
fn idle_among(all: &[Proc], game: bool) -> Vec<Idle> {
    // a game whose launcher's own program has gone is nobody's child any more: its folder tells
    let game = game || all.iter().any(|p| p.window && known(&p.exe).is_none() && {
        let path = p.path.to_lowercase();
        GAME_FOLDERS.iter().any(|f| path.contains(f))
    });
    let mut children: HashMap<u32, Vec<&Proc>> = HashMap::new();
    for p in all {
        children.entry(p.parent).or_default().push(p);
    }
    let mut out: Vec<Idle> = Vec::new();
    for (name, exes, loses) in KNOWN {
        if game && *loses == GAMES {
            continue;
        }
        let own: Vec<&Proc> = all.iter().filter(|p| exes.contains(&p.exe.as_str())).collect();
        if own.is_empty() {
            continue;
        }
        let (mut seen, mut stack, mut family) = (HashSet::new(), own.clone(), Vec::new());
        while let Some(p) = stack.pop() {
            if !seen.insert(p.pid) {
                continue;
            }
            family.push(p);
            // (started before its "parent": that number belonged to another program)
            stack.extend(children.get(&p.pid).into_iter().flatten().filter(|c| c.born >= p.born).copied());
        }
        // a window (a game started from it, too), or something of yours at work under it
        if family.iter().any(|p| p.window || p.shut || (kept(&p.exe).is_some() && known(&p.exe).is_none())) {
            continue;
        }
        out.push(Idle {
            name,
            loses,
            path: own.iter().max_by_key(|p| p.ram).map(|p| p.path.clone()).unwrap_or_default(),
            ram: family.iter().map(|p| p.ram).sum(),
            procs: family.iter().map(|p| (p.pid, p.born)).collect(),
            cpu: family.iter().map(|p| p.cpu).sum(),
            io: family.iter().map(|p| p.io).sum(),
            sound: family.iter().any(|p| p.sound),
        });
    }
    out.sort_by_key(|i| std::cmp::Reverse(i.ram));
    out
}

/// A background app as the Tasks window shows it.
#[derive(Clone, Debug)]
pub struct Row {
    pub app: Idle,
    /// Does nothing and wasn't used lately: proposed.
    pub unneeded: bool,
    pub auto: bool,
}

/// What was seen of an app the last time: processor time, when, and since when it is idle.
struct Before {
    cpu: f64,
    io: f64,
    at: Instant,
    since: Instant,
    working: bool,
}
static BEFORE: Mutex<Option<HashMap<&'static str, Before>>> = Mutex::new(None);

/// Notes what `apps` did since the last look: (working now, idle for how long).
fn follow(apps: &[Idle]) -> Vec<(bool, Duration)> {
    let now = Instant::now();
    let Ok(mut slot) = BEFORE.lock() else { return vec![(true, Duration::ZERO); apps.len()] };
    let map = slot.get_or_insert_with(HashMap::new);
    map.retain(|n, _| apps.iter().any(|a| a.name == *n));
    apps.iter()
        .map(|a| {
            // (first seen: nothing is known of it yet)
            let b = map.entry(a.name).or_insert(Before { cpu: a.cpu, io: a.io, at: now, since: now, working: true });
            let secs = now.duration_since(b.at).as_secs_f64();
            if secs >= 1.5 {
                b.working = a.sound || (a.cpu - b.cpu).max(0.0) / secs > WORKING || (a.io - b.io).max(0.0) / secs > MOVING;
                (b.cpu, b.io, b.at) = (a.cpu, a.io, now);
                if b.working {
                    b.since = now;
                }
            }
            (b.working, now.duration_since(b.since))
        })
        .collect()
}

pub fn autos(app: &AppHandle) -> Vec<String> {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), AUTO).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn set_auto(app: &AppHandle, name: &str, on: bool) {
    let mut all = autos(app);
    all.retain(|n| n != name);
    if on {
        all.push(name.to_string());
    }
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let _ = crate::db::set_setting(&db.lock(), AUTO, &serde_json::to_string(&all).unwrap_or_default());
    }
}

/// When each app was last in front on this laptop: program → seconds since 1970.
fn last_used(app: &AppHandle) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for (a, _) in crate::recent::apps(app) {
        let exe = a.path.to_lowercase().rsplit('\\').next().unwrap_or("").to_string();
        out.insert(exe, a.used.max(a.opened));
        out.insert(a.name.to_lowercase(), a.used.max(a.opened));
    }
    out
}

fn times<'a>(name: &str, used: &'a HashMap<String, i64>) -> impl Iterator<Item = &'a i64> {
    let exes = KNOWN.iter().find(|k| k.0 == name).map_or(&[][..], |k| k.1);
    exes.iter().map(|e| e.to_string()).chain([name.to_lowercase()]).filter_map(|k| used.get(&k)).collect::<Vec<_>>().into_iter()
}

fn used_lately(name: &str, used: &HashMap<String, i64>, now: i64) -> bool {
    times(name, used).any(|t| now - t < UNUSED)
}

fn noted(name: &str, used: &HashMap<String, i64>) -> bool {
    times(name, used).next().is_some()
}

fn idle_now() -> Vec<Idle> {
    idle_among(&programs(), crate::game::detect().is_some())
}

/// The apps in the background now, the heaviest first.
pub fn list(app: &AppHandle) -> Vec<Row> {
    let apps = idle_now();
    let did = follow(&apps);
    let (used, auto, now) = (last_used(app), autos(app), chrono::Local::now().timestamp());
    apps.into_iter()
        .zip(did)
        .map(|(a, (working, _))| Row { unneeded: !working && !used_lately(a.name, &used, now), auto: auto.iter().any(|n| n == a.name), app: a })
        .collect()
}

/// Closes background apps. Each is looked at again first: one that has a window by now stays.
/// Gives back the names closed and the RAM they held.
pub fn close(names: &[&str]) -> (Vec<&'static str>, u64) {
    let (mut done, mut ram) = (Vec::new(), 0);
    for a in idle_now().iter().filter(|a| names.contains(&a.name)) {
        if end(a) {
            done.push(a.name);
            ram += a.ram;
        }
    }
    (done, ram)
}

/// The same, told in the island.
pub fn close_and_tell(names: Vec<&'static str>) {
    std::thread::spawn(move || {
        let (done, ram) = close(&names);
        match done.as_slice() {
            [] => crate::native_bar::notch_toast("Nothing was closed", "They are in use, or already gone", "chip"),
            [one] => crate::native_bar::notch_toast(&format!("Closed {one}"), &format!("{} given back", crate::memory::size(ram)), "chip"),
            all => crate::native_bar::notch_toast(&format!("Closed {} apps", all.len()), &format!("{} given back · {}", crate::memory::size(ram), all.join(", ")), "chip"),
        }
    });
}

/// Every minute: the apps set to "Always", once they have been idle for a while.
pub fn tidy(app: &AppHandle) {
    let auto = autos(app);
    if auto.is_empty() {
        return;
    }
    let apps = idle_now();
    let did = follow(&apps);
    let (used, now) = (last_used(app), chrono::Local::now().timestamp());
    let due: Vec<&'static str> = apps
        .iter()
        .zip(did)
        .filter(|(a, (working, idle))| auto.iter().any(|n| n == a.name) && !working && !used_lately(a.name, &used, now) && *idle >= if noted(a.name, &used) { AUTO_AFTER } else { AUTO_UNKNOWN })
        .map(|(a, _)| a.name)
        .collect();
    if !due.is_empty() {
        close_and_tell(due);
    }
}

// ------------------------------------------------------------------ for Momo

/// What works, or holds a lot, with no window: seen at how many looks in a row, processor time
/// so far, and when.
static BUSY: Mutex<Option<HashMap<String, (u32, f64, Instant)>>> = Mutex::new(None);
const MUCH: u64 = 1500 << 20;

/// (name, bytes, % of the whole processor, started by, looks in a row), the heaviest first.
fn heavy_among(all: &[Proc], cores: f64) -> Vec<(String, u64, u32, String, u32)> {
    let mut by: HashMap<&str, (u64, f64, bool, u32)> = HashMap::new();
    for p in all {
        let e = by.entry(p.exe.as_str()).or_default();
        // Windows' own, protection, and what has a window aren't his business
        let own = p.shut || p.path.is_empty() || p.path.to_lowercase().starts_with("c:\\windows\\") || matches!(kept(&p.exe), Some("safety" | "hub"));
        *e = (e.0 + p.ram, e.1 + p.cpu, e.2 || p.window || own, if e.3 == 0 { p.parent } else { e.3 });
    }
    let now = Instant::now();
    let Ok(mut slot) = BUSY.lock() else { return vec![] };
    let map = slot.get_or_insert_with(HashMap::new);
    let mut out = Vec::new();
    let mut next = HashMap::new();
    for (exe, (ram, cpu, skip, parent)) in by {
        if skip || known(exe).is_some() {
            continue;
        }
        let was = map.get(exe).copied();
        let pct = was.map_or(0.0, |w| (cpu - w.1).max(0.0) / now.duration_since(w.2).as_secs_f64().max(1.0) / cores * 100.0);
        let much = ram >= MUCH || pct * cores >= 70.0; // (most of one core)
        let looks = if much { was.map_or(0, |w| w.0) + 1 } else { 0 };
        next.insert(exe.to_string(), (looks, cpu, now));
        if much {
            let from = all.iter().find(|p| p.pid == parent && p.exe != exe && !p.path.to_lowercase().starts_with("c:\\windows\\")).map(|p| plain_name(&p.exe)).unwrap_or_default();
            out.push((plain_name(exe), ram, pct.round() as u32, from, looks));
        }
    }
    *map = next;
    out.sort_by_key(|h| std::cmp::Reverse(h.1));
    out
}

fn plain_name(exe: &str) -> String {
    exe.trim_end_matches(".exe").to_string()
}

/// Tells Momo how the PC is. `long`: only what has been going on for ten minutes.
fn report(app: &AppHandle, long: bool) {
    let all = programs();
    let apps = idle_among(&all, crate::game::detect().is_some());
    let did = follow(&apps);
    let (used, now) = (last_used(app), chrono::Local::now().timestamp());
    let auto = autos(app);
    let apps: Vec<_> = apps
        .iter()
        .zip(did)
        .filter(|(a, (working, _))| !working && !used_lately(a.name, &used, now) && !auto.iter().any(|n| n == a.name))
        .map(|(a, (_, idle))| serde_json::json!({ "name": a.name, "mb": a.ram >> 20, "loses": a.loses, "long": idle >= if noted(a.name, &used) { AUTO_AFTER } else { AUTO_UNKNOWN } }))
        .collect();
    let cores = std::thread::available_parallelism().map_or(8.0, |n| n.get() as f64);
    let heavy: Vec<_> = heavy_among(&all, cores)
        .into_iter()
        .filter(|h| !long || h.4 >= 10)
        .take(4)
        .map(|(name, ram, cpu, by, _)| serde_json::json!({ "name": name, "mb": ram >> 20, "cpu": cpu, "by": by }))
        .collect();
    crate::momo_link::send_json(serde_json::json!({ "event": "pc", "apps": apps, "heavy": heavy, "text": crate::recent::usual(app) }));
}

/// Every minute, while he is there.
pub fn tell_momo(app: &AppHandle) {
    if crate::pet::is_running() {
        report(app, true);
    }
}

/// He passes on what you asked: {"check":true}, or {"close":[names],"always":bool} after your yes.
pub fn for_momo(app: &AppHandle, v: &serde_json::Value) {
    let Some(names) = v["close"].as_array() else {
        // (two looks: what works shows by what it did in between)
        follow(&idle_now());
        std::thread::sleep(Duration::from_millis(1600));
        return report(app, false);
    };
    let names: Vec<&'static str> = KNOWN.iter().map(|k| k.0).filter(|k| names.iter().any(|n| n == k)).collect();
    if v["always"] == true {
        names.iter().for_each(|n| set_auto(app, n, true));
    }
    // one that began to download, play or work since the question stays
    follow(&idle_now());
    std::thread::sleep(Duration::from_millis(1600));
    let before = idle_now();
    let quiet: Vec<&str> = before.iter().zip(follow(&before)).filter(|(_, (working, _))| !working).map(|(a, _)| a.name).collect();
    let names: Vec<&str> = names.into_iter().filter(|n| quiet.contains(n)).collect();
    let (done, _) = close(&names);
    let apps: Vec<_> = before.iter().filter(|a| done.contains(&a.name)).map(|a| serde_json::json!({ "name": a.name, "mb": a.ram >> 20 })).collect();
    crate::momo_link::send_json(serde_json::json!({ "event": "closed", "apps": apps }));
}

/// The laptop's (or PC's) own name, as its maker wrote it.
pub fn this_pc() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        use windows::core::w;
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
        let mut buf = [0u16; 128];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!("HARDWARE\\DESCRIPTION\\System\\BIOS"), w!("SystemProductName"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
        let s = if ok.is_ok() { String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]) } else { String::new() };
        short_name(&s)
    })
    .clone()
}

/// "OMEN MAX Gaming Laptop 16-ah0xxx" → "OMEN MAX".
fn short_name(s: &str) -> String {
    let s = s.split(" Gaming").next().unwrap_or(s).split(" Laptop").next().unwrap_or(s).trim();
    if s.is_empty() || s.eq_ignore_ascii_case("System Product Name") || s.starts_with("To Be Filled") { "this PC".into() } else { s.chars().take(28).collect() }
}

/// The programs that play or record sound now.
fn sounding() -> HashSet<u32> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{eAll, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    let mut out = HashSet::new();
    let mut look = || -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let devices = all.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let Ok(m) = devices.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let Ok(list) = m.GetSessionEnumerator() else { continue };
                for n in 0..list.GetCount().unwrap_or(0) {
                    let Ok(s) = list.GetSession(n) else { continue };
                    if s.GetState().is_ok_and(|x| x == AudioSessionStateActive) {
                        if let Ok(pid) = s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()) {
                            out.insert(pid);
                        }
                    }
                }
            }
        }
        Ok(())
    };
    let _ = look();
    out
}

/// The programs running. Those that refuse to be looked at or closed (Windows', an
/// administrator's, a protected game) are listed as `shut`.
fn programs() -> Vec<Proc> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::{GetProcessIoCounters, GetProcessTimes, OpenProcess, IO_COUNTERS, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};
    use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible};
    unsafe extern "system" fn inside(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        (*(l.0 as *mut HashSet<u32>)).insert(pid);
        true.into()
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let set = &mut *(l.0 as *mut HashSet<u32>);
        // (minimized windows count as windows)
        if IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            set.insert(pid);
            // a Store app's window belongs to Windows; the app itself is inside
            let mut class = [0u16; 32];
            let n = GetClassNameW(h, &mut class).max(0) as usize;
            if String::from_utf16_lossy(&class[..n]) == "ApplicationFrameWindow" {
                let _ = EnumChildWindows(Some(h), Some(inside), l);
            }
        }
        true.into()
    }
    let mut out = Vec::new();
    let sound = sounding();
    unsafe {
        let mut with_window: HashSet<u32> = HashSet::new();
        let _ = EnumWindows(Some(each), LPARAM(&mut with_window as *mut _ as isize));
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let end = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let mut p = Proc { pid: e.th32ProcessID, parent: e.th32ParentProcessID, exe: String::from_utf16_lossy(&e.szExeFile[..end]).to_lowercase(), window: with_window.contains(&e.th32ProcessID), sound: sound.contains(&e.th32ProcessID), shut: true, born: u64::MAX, ..Default::default() };
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, p.pid) {
                p.shut = false;
                let _ = CloseHandle(h);
            }
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p.pid) {
                let mut io = IO_COUNTERS::default();
                if GetProcessIoCounters(h, &mut io).is_ok() {
                    p.io = (io.ReadTransferCount + io.WriteTransferCount + io.OtherTransferCount) as f64;
                }
                let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                if K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32).as_bool() {
                    p.ram = c.PrivateUsage.min(c.WorkingSetSize) as u64;
                }
                let mut t = [FILETIME::default(); 4];
                let [born, gone, kernel, user] = &mut t;
                if GetProcessTimes(h, born, gone, kernel, user).is_ok() {
                    let n = |f: &FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
                    p.born = n(born);
                    p.cpu = (n(kernel) + n(user)) as f64 / 1e7;
                }
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                    p.path = String::from_utf16_lossy(&buf[..len as usize]);
                }
                let _ = CloseHandle(h);
            }
            out.push(p);
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Ends an app: Steam by its own way out, the others at once (they have no window, so nothing
/// that waits to be saved).
fn end(a: &Idle) -> bool {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};
    if a.name == "Steam" {
        let exe = std::path::Path::new(&a.path);
        // (its helper lies deeper in the same folder)
        if let Some(steam) = exe.ancestors().map(|d| d.join("steam.exe")).find(|p| p.is_file()) {
            return std::process::Command::new(steam).arg("-shutdown").spawn().is_ok();
        }
    }
    let mut any = false;
    for &(pid, born) in &a.procs {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            let mut t = [FILETIME::default(); 4];
            let [b, g, k, u] = &mut t;
            let same = GetProcessTimes(h, b, g, k, u).is_ok() && (b.dwHighDateTime as u64) << 32 | b.dwLowDateTime as u64 == born;
            any |= same && TerminateProcess(h, 0).is_ok();
            let _ = CloseHandle(h);
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, parent: u32, exe: &str, window: bool) -> Proc {
        Proc { pid, parent, exe: exe.into(), window, ram: 100, born: pid as u64, ..Default::default() }
    }

    #[test]
    fn only_known_apps_without_a_window() {
        let all = [p(1, 0, "steam.exe", false), p(2, 1, "steamwebhelper.exe", false), p(3, 0, "omencommandcenterbackground.exe", false), p(4, 0, "something.exe", false), p(5, 0, "spotify.exe", true)];
        let got = idle_among(&all, false);
        assert_eq!(got.iter().map(|i| (i.name, i.ram)).collect::<Vec<_>>(), [("Steam", 200)]);
    }

    #[test]
    fn never_under_a_game_or_your_work() {
        // a game started from Steam has a window
        assert!(idle_among(&[p(1, 0, "steam.exe", false), p(2, 1, "game.exe", true)], false).is_empty());
        // one that refuses to be looked at, without a window of its own
        let locked = Proc { shut: true, ..p(2, 1, "game.exe", false) };
        assert!(idle_among(&[p(1, 0, "steam.exe", false), locked], false).is_empty());
        // one that is nobody's child any more
        let lone = Proc { path: r"D:\Epic Games\Thing\thing.exe".into(), ..p(7, 5, "thing.exe", true) };
        assert!(idle_among(&[p(1, 0, "epicgameslauncher.exe", false), lone], false).is_empty());
        // a game seen another way: launchers stay, the others can go
        let two = [p(1, 0, "steam.exe", false), p(2, 0, "whatsapp.exe", false)];
        assert_eq!(idle_among(&two, true).iter().map(|i| i.name).collect::<Vec<_>>(), ["WhatsApp"]);
        // codex works for ChatGPT
        assert!(idle_among(&[p(1, 0, "chatgpt.exe", false), p(2, 1, "codex.exe", false)], false).is_empty());
        // a number given again: the older program isn't its child
        let mut old = p(9, 1, "word.exe", true);
        old.born = 0;
        assert_eq!(idle_among(&[p(1, 0, "steam.exe", false), old], false).len(), 1);
    }

    #[test]
    fn nothing_known_is_kept() {
        for (name, exes, _) in KNOWN {
            for e in *exes {
                assert!(kept(e).is_none(), "{name}: {e}");
            }
        }
        assert_eq!(["omen.exe", "parsecd.exe", "onedrive.exe", "desktop-hub.exe"].map(kept), [Some("laptop"), Some("remote"), Some("sync"), Some("hub")]);
    }

    #[test]
    fn momo_hears_of_what_works_hard_unseen() {
        let big = |pid, parent, exe: &str, window, path: &str| Proc { ram: 2 << 30, path: path.into(), ..p(pid, parent, exe, window) };
        let all = [
            big(1, 0, "editor.exe", true, r"C:\Apps\editor.exe"),
            big(2, 1, "node.exe", false, r"C:\Apps\node.exe"),
            big(3, 0, "svchost.exe", false, r"C:\Windows\System32\svchost.exe"),
            big(4, 0, "steam.exe", false, r"C:\Steam\steam.exe"),
            p(5, 0, "small.exe", false),
        ];
        heavy_among(&all, 8.0);
        let got = heavy_among(&all, 8.0);
        assert_eq!(got.iter().map(|h| (h.0.as_str(), h.3.as_str(), h.4)).collect::<Vec<_>>(), [("node", "editor", 2)]);
    }

    #[test]
    fn names_the_laptop() {
        assert_eq!(short_name("OMEN MAX Gaming Laptop 16-ah0xxx"), "OMEN MAX");
        assert_eq!(short_name("System Product Name"), "this PC");
    }

    /// What it finds here (nothing is closed): cargo test real_background -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_background() {
        for i in idle_now() {
            println!("{} {} MB, {} programs, sound {}", i.name, i.ram >> 20, i.procs.len(), i.sound);
        }
        for h in heavy_among(&programs(), 8.0) {
            println!("heavy: {} {} MB, by {}", h.0, h.1 >> 20, h.3);
        }
        println!("on {}", this_pc());
    }
}
