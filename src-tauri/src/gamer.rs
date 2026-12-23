//! For gamers: one library for Steam, Epic and GOG games, clips of the last moments (Windows'
//! own background recording), free games, play time per week, a game boost, Xbox controller
//! batteries, and Steam friends online.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug)]
pub struct Game {
    pub name: String,
    /// "Steam", "Epic", "GOG", "Rockstar", "Ubisoft", "EA", "Riot", "Battle.net",
    /// "HoYoPlay", "Xbox", or "PC" (installed on its own)
    pub store: &'static str,
    /// a steam:// / com.epicgames.launcher:// link, or the program's path
    pub launch: String,
    pub cover: Option<String>,
    /// play time Steam counted (minutes)
    pub minutes: Option<u64>,
}

// ——— registry ———

#[cfg(windows)]
fn reg_str(root: windows::Win32::System::Registry::HKEY, path: &str, name: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)).ok().ok()?;
    }
    Some(String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

#[cfg(windows)]
fn reg_dword(root: windows::Win32::System::Registry::HKEY, path: &str, name: &str) -> Option<u32> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_DWORD};
    let mut v = 0u32;
    let mut len = 4u32;
    unsafe {
        RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut len)).ok().ok()?;
    }
    Some(v)
}

#[cfg(windows)]
fn reg_subkeys(root: windows::Win32::System::Registry::HKEY, path: &str) -> Vec<String> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, KEY_READ};
    let mut out = Vec::new();
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), Some(0), KEY_READ, &mut k).is_err() {
            return out;
        }
        let mut i = 0;
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(k, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
            i += 1;
        }
        let _ = RegCloseKey(k);
    }
    out
}

// ——— the library ———

/// Steam's text files: every "quoted" string and brace, in order.
fn vdf_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            if let Some(n) = chars.next() {
                                s.push(n);
                            }
                        }
                        '"' => break,
                        _ => s.push(c),
                    }
                }
                out.push(s);
            }
            '{' => out.push("{".into()),
            '}' => out.push("}".into()),
            _ => {}
        }
    }
    out
}

#[cfg(windows)]
fn steam() -> Vec<Game> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    let Some(root) = reg_str(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").map(PathBuf::from) else { return Vec::new() };
    // every library folder
    let mut libs = vec![root.clone()];
    if let Ok(t) = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
        let tok = vdf_tokens(&t);
        for w in tok.windows(2) {
            if w[0] == "path" {
                libs.push(PathBuf::from(&w[1]));
            }
        }
    }
    // play time (minutes) per app, from the signed-in user's settings
    let mut played: HashMap<String, u64> = HashMap::new();
    if let Ok(users) = std::fs::read_dir(root.join("userdata")) {
        for u in users.flatten() {
            let Ok(t) = std::fs::read_to_string(u.path().join(r"config\localconfig.vdf")) else { continue };
            let tok = vdf_tokens(&t);
            let mut app: Option<String> = None;
            for (i, s) in tok.iter().enumerate() {
                if s.chars().all(|c| c.is_ascii_digit()) && tok.get(i + 1).is_some_and(|n| n == "{") {
                    app = Some(s.clone());
                } else if (s == "Playtime" || s == "playtime") && app.is_some() {
                    if let Some(m) = tok.get(i + 1).and_then(|v| v.parse::<u64>().ok()) {
                        let e = played.entry(app.clone().unwrap()).or_default();
                        *e = (*e).max(m);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    libs.sort();
    libs.dedup();
    for lib in libs {
        let Ok(dir) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for f in dir.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if !name.starts_with("appmanifest_") {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
            let tok = vdf_tokens(&t);
            let get = |k: &str| tok.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
            let (Some(id), Some(title)) = (get("appid"), get("name")) else { continue };
            let lower = title.to_lowercase();
            if ["redistributable", "steamworks", "proton", "steam linux runtime", "soundtrack", "dedicated server", "sdk"].iter().any(|w| lower.contains(w)) {
                continue;
            }
            out.push(Game {
                cover: Some(format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg")),
                minutes: played.get(&id).copied(),
                launch: format!("steam://rungameid/{id}"),
                store: "Steam",
                name: title,
            });
        }
    }
    out
}

fn epic() -> Vec<Game> {
    let dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let Ok(files) = std::fs::read_dir(dir) else { return Vec::new() };
    files
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "item"))
        .filter_map(|f| {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(f.path()).ok()?).ok()?;
            let name = v["DisplayName"].as_str()?.to_string();
            let (ns, item, app) = (v["CatalogNamespace"].as_str()?, v["CatalogItemId"].as_str()?, v["AppName"].as_str()?);
            if name.to_lowercase().contains("unreal engine") {
                return None;
            }
            Some(Game { name, store: "Epic", launch: format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action=launch&silent=true"), cover: None, minutes: None })
        })
        .collect()
}

#[cfg(windows)]
fn gog() -> Vec<Game> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let base = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    reg_subkeys(HKEY_LOCAL_MACHINE, base)
        .into_iter()
        .filter_map(|id| {
            let p = format!(r"{base}\{id}");
            let name = reg_str(HKEY_LOCAL_MACHINE, &p, "gameName")?;
            let exe = reg_str(HKEY_LOCAL_MACHINE, &p, "exe")?;
            Some(Game { name, store: "GOG", launch: exe, cover: None, minutes: None })
        })
        .collect()
}

/// Games every launcher registers with Windows (Rockstar, Ubisoft, EA, Riot, Battle.net,
/// HoYoPlay, Xbox, and games in a Games folder): found by where they're installed.
#[cfg(windows)]
fn registered() -> Vec<Game> {
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    const MARKS: [(&str, &str); 14] = [
        ("rockstar games", "Rockstar"),
        ("ubisoft", "Ubisoft"),
        ("ea games", "EA"),
        ("origin games", "EA"),
        ("electronic arts", "EA"),
        ("riot games", "Riot"),
        ("battle.net", "Battle.net"),
        ("blizzard", "Battle.net"),
        ("hoyoplay", "HoYoPlay"),
        ("mihoyo", "HoYoPlay"),
        ("hoyoverse", "HoYoPlay"),
        ("xboxgames", "Xbox"),
        ("gog galaxy\\games", "GOG"),
        ("\\games\\", "PC"),
    ];
    const NOT: [&str; 12] = ["launcher", "sdk", "redistributable", "anti-cheat", "anticheat", "easyanticheat", "social club", "uninstall", "client", "battleye", "vcredist", "directx"];
    let roots: [(HKEY, &str); 3] = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    let mut out = Vec::new();
    for (root, base) in roots {
        for k in reg_subkeys(root, base) {
            let p = format!("{base}\\{k}");
            let Some(name) = reg_str(root, &p, "DisplayName") else { continue };
            let lname = name.to_lowercase();
            if NOT.iter().any(|w| lname.contains(w)) {
                continue;
            }
            let loc = reg_str(root, &p, "InstallLocation").unwrap_or_default();
            let icon = reg_str(root, &p, "DisplayIcon").unwrap_or_default();
            let hay = format!("{} {}", loc.to_lowercase(), icon.to_lowercase());
            let Some((_, store)) = MARKS.iter().find(|(m, _)| hay.contains(m)) else { continue };
            // what to run: the icon's program, or the first program in the folder
            let exe = icon.split(',').next().unwrap_or("").trim().trim_matches('"').to_string();
            let launch = if exe.to_lowercase().ends_with(".exe") && std::path::Path::new(&exe).exists() && !exe.to_lowercase().contains("unins") {
                exe
            } else {
                match std::fs::read_dir(&loc).ok().and_then(|d| {
                    d.flatten().map(|e| e.path()).find(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) && !f.to_string_lossy().to_lowercase().contains("unins"))
                }) {
                    Some(f) => f.to_string_lossy().to_string(),
                    None => continue,
                }
            };
            let cover = crate::desktop_icons::app_icon_uri(&launch);
            out.push(Game { name, store, launch, cover, minutes: None });
        }
    }
    out
}

static LIBRARY: Mutex<Option<(Instant, Vec<Game>)>> = Mutex::new(None);

/// Every installed game (Steam, Epic, GOG), most played first; read every 10 minutes.
pub fn library() -> Vec<Game> {
    if let Some((at, v)) = LIBRARY.lock().ok().and_then(|l| l.clone()) {
        if at.elapsed() < Duration::from_secs(600) {
            return v;
        }
    }
    #[cfg(windows)]
    let mut all: Vec<Game> = steam().into_iter().chain(epic()).chain(gog()).collect();
    // every other launcher's games (Windows keeps a list of them)
    #[cfg(windows)]
    for g in registered() {
        if !all.iter().any(|a| a.name.eq_ignore_ascii_case(&g.name)) {
            all.push(g);
        }
    }
    // games installed on their own (HoYoPlay, Roblox, Riot, Xbox…): the Start menu's games
    #[cfg(windows)]
    {
        let known: Vec<String> = all.iter().map(|g| g.name.to_lowercase()).collect();
        for a in crate::desktop_icons::list_installed_apps() {
            let l = a.name.to_lowercase();
            if a.category == "games" && !known.contains(&l) && !["steam", "epic games launcher", "playnite", "xbox", "uninstall"].iter().any(|w| l.starts_with(w)) {
                let cover = crate::desktop_icons::app_icon_uri(&a.path);
                all.push(Game { name: a.name, store: "PC", launch: a.path, cover, minutes: None });
            }
        }
    }
    #[cfg(not(windows))]
    let mut all: Vec<Game> = Vec::new();
    all.sort_by(|a, b| b.minutes.unwrap_or(0).cmp(&a.minutes.unwrap_or(0)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    // a Steam library on two drives (or listed twice) names its games again
    let mut seen = std::collections::HashSet::new();
    all.retain(|g| seen.insert((g.store, g.name.to_lowercase())));
    if let Ok(mut l) = LIBRARY.lock() {
        *l = Some((Instant::now(), all.clone()));
    }
    all
}

pub fn launch(app: &AppHandle, g: &Game) {
    use tauri_plugin_opener::OpenerExt;
    if g.launch.contains("://") {
        let _ = app.opener().open_url(&g.launch, None::<&str>);
    } else {
        let _ = app.opener().open_path(&g.launch, None::<&str>);
    }
}

// ——— clips ———

/// Saves the last moments of play with Windows' own background recording (Win+Alt+G), or
/// says how to switch it on.
pub fn clip() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Registry::HKEY_CURRENT_USER;
        let on = reg_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "HistoricalCaptureEnabled") == Some(1);
        if !on {
            crate::native_bar::notch_toast("Turn on \"Record what happened\"", "Windows settings → Gaming → Captures (opening it now)", "camera");
            let _ = std::process::Command::new("explorer.exe").arg("ms-settings:gaming-captures").spawn();
            return;
        }
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        unsafe {
            let k = |vk: VIRTUAL_KEY, up: bool| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } },
            };
            let g = VIRTUAL_KEY(b'G' as u16);
            let seq = [k(VK_LWIN, false), k(VK_MENU, false), k(g, false), k(g, true), k(VK_MENU, true), k(VK_LWIN, true)];
            SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
        }
        crate::native_bar::notch_toast("Clip saved", "The last moments are in Videos → Captures", "camera");
    }
}

// ——— free games ———

#[derive(Clone, Debug)]
pub struct Freebie {
    pub id: i64,
    pub title: String,
    pub platform: String,
    pub image: String,
    pub url: String,
    pub worth: String,
    pub ends: String,
}

static FREE: Mutex<Option<(Instant, Vec<Freebie>)>> = Mutex::new(None);

fn client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder().user_agent(concat!("Desktop-Hub/", env!("CARGO_PKG_VERSION"))).timeout(Duration::from_secs(20)).build().ok()
}

fn get_json(url: &str) -> Option<Value> {
    let r = client()?.get(url).send().ok()?;
    serde_json::from_str(&r.text().ok()?).ok()
}

/// Games free right now on Steam, Epic and GOG (gamerpower.com's public list), read every 3 hours.
pub fn free_games() -> Vec<Freebie> {
    let (have, stale) = match FREE.lock().ok().and_then(|f| f.clone()) {
        Some((at, v)) => (v, at.elapsed() > Duration::from_secs(3 * 3600)),
        None => (Vec::new(), true),
    };
    if stale {
        if let Ok(mut f) = FREE.lock() {
            *f = Some((Instant::now(), have.clone()));
        }
        std::thread::spawn(|| {
            let Some(v) = get_json("https://www.gamerpower.com/api/giveaways?type=game&sort-by=date") else { return };
            let list: Vec<Freebie> = v
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| {
                    let platform = g["platforms"].as_str()?.to_string();
                    if !["Steam", "Epic Games Store", "GOG"].iter().any(|p| platform.contains(p)) {
                        return None;
                    }
                    Some(Freebie {
                        id: g["id"].as_i64()?,
                        title: g["title"].as_str()?.replace(" Giveaway", ""),
                        platform: if platform.contains("Epic") { "Epic".into() } else if platform.contains("GOG") { "GOG".into() } else { "Steam".into() },
                        image: g["thumbnail"].as_str().unwrap_or("").to_string(),
                        url: g["open_giveaway_url"].as_str().or(g["gamerpower_url"].as_str()).unwrap_or("").to_string(),
                        worth: g["worth"].as_str().unwrap_or("").to_string(),
                        ends: g["end_date"].as_str().unwrap_or("").to_string(),
                    })
                })
                .take(20)
                .collect();
            if let Ok(mut f) = FREE.lock() {
                *f = Some((Instant::now(), list));
            }
            crate::native_desk::wake();
        });
    }
    have
}

// ——— play time ———

fn week_key() -> String {
    use chrono::Datelike;
    let w = chrono::Local::now().iso_week();
    format!("{}-W{:02}", w.year(), w.week())
}

static SESSION: Mutex<Option<(Instant, String)>> = Mutex::new(None);

pub fn session_start(name: &str) {
    if let Ok(mut s) = SESSION.lock() {
        if s.is_none() {
            *s = Some((Instant::now(), name.to_string()));
        }
    }
}

/// The game going now and how long it has run.
pub fn session() -> Option<(String, Duration)> {
    SESSION.lock().ok().and_then(|s| s.as_ref().map(|(t, n)| (n.clone(), t.elapsed())))
}

/// How long the game going now has run.
pub fn session_len() -> Option<Duration> {
    SESSION.lock().ok().and_then(|s| s.as_ref().map(|(t, _)| t.elapsed()))
}

/// The game ended: adds the time to this week's, and says how long it was.
pub fn session_end(app: &AppHandle) {
    let Some((at, name)) = SESSION.lock().ok().and_then(|mut s| s.take()) else { return };
    let secs = at.elapsed().as_secs();
    if secs < 60 {
        return;
    }
    crate::recent::note_game(app, &name, secs);
    let mut t = week_times(app);
    *t.entry(name.clone()).or_default() += secs;
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let _ = crate::db::set_setting(&db.lock(), "game_time", &json!({ "week": week_key(), "games": t }).to_string());
    }
}

/// This week's play time per game (seconds).
pub fn week_times(app: &AppHandle) -> HashMap<String, u64> {
    let v: Value = app
        .try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "game_time").ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if v["week"].as_str() != Some(week_key().as_str()) {
        return HashMap::new();
    }
    serde_json::from_value(v["games"].clone()).unwrap_or_default()
}

pub fn hm(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, secs % 3600 / 60)
    } else {
        format!("{} min", (secs / 60).max(1))
    }
}

// ——— game boost ———

static PLAN_BEFORE: Mutex<Option<String>> = Mutex::new(None);
static FOCUS_BY_US: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn boost_on(app: &AppHandle) -> bool {
    app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), "game_boost").ok()).as_deref() != Some("0")
}

fn powercfg(args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let o = std::process::Command::new("powercfg").args(args).creation_flags(0x0800_0000).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
}

/// A game started: the best-performance power plan and Focus (put back afterwards).
pub fn boost(app: &AppHandle) {
    if !boost_on(app) {
        return;
    }
    if !crate::island_extras::focus_on() {
        crate::island_extras::focus_start();
        FOCUS_BY_US.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    std::thread::spawn(|| {
        let now = powercfg(&["/getactivescheme"]).and_then(|s| s.split_whitespace().find(|w| w.len() == 36 && w.matches('-').count() == 4).map(str::to_string));
        // High performance, or Ultimate performance where it exists
        for plan in ["8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "e9a42b02-d5df-448d-aa00-03f14749eb61"] {
            if now.as_deref() == Some(plan) {
                return;
            }
            if powercfg(&["/setactive", plan]).is_some() {
                if let Ok(mut p) = PLAN_BEFORE.lock() {
                    *p = now;
                }
                return;
            }
        }
    });
}

/// The game ended: everything back as it was.
pub fn unboost() {
    if FOCUS_BY_US.swap(false, std::sync::atomic::Ordering::SeqCst) {
        let _ = crate::island_extras::focus_end();
    }
    if let Some(plan) = PLAN_BEFORE.lock().ok().and_then(|mut p| p.take()) {
        std::thread::spawn(move || {
            let _ = powercfg(&["/setactive", &plan]);
        });
    }
}

// ——— Xbox controllers ———

/// Xbox (XInput) controllers connected: (name, battery % roughly, wired).
#[cfg(windows)]
pub fn controllers() -> Vec<(String, Option<u8>, bool)> {
    use windows::Win32::UI::Input::XboxController::*;
    let mut out = Vec::new();
    for i in 0..4u32 {
        let mut st = XINPUT_STATE::default();
        if unsafe { XInputGetState(i, &mut st) } != 0 {
            continue;
        }
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        let _ = unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) };
        let wired = b.BatteryType == BATTERY_TYPE_WIRED;
        let pct = if wired || b.BatteryType == BATTERY_TYPE_DISCONNECTED || b.BatteryType == BATTERY_TYPE_UNKNOWN {
            None
        } else {
            Some(match b.BatteryLevel {
                BATTERY_LEVEL_EMPTY => 5,
                BATTERY_LEVEL_LOW => 25,
                BATTERY_LEVEL_MEDIUM => 60,
                _ => 100,
            })
        };
        out.push((format!("Xbox controller {}", i + 1), pct, wired));
    }
    out
}

#[cfg(not(windows))]
pub fn controllers() -> Vec<(String, Option<u8>, bool)> {
    Vec::new()
}

// ——— Steam friends ———

#[derive(Clone, Debug)]
pub struct Friend {
    pub name: String,
    pub avatar: String,
    /// what they play now
    pub game: Option<String>,
    pub online: bool,
}

static FRIENDS: Mutex<Option<(Instant, Vec<Friend>)>> = Mutex::new(None);

fn steam_keys(app: &AppHandle) -> Option<(String, String)> {
    let get = |k: &str| app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), k).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Some((get("steam_id")?, get("steam_key")?))
}

pub fn friends_set_up(app: &AppHandle) -> bool {
    steam_keys(app).is_some()
}

/// Your Steam friends who are online, those playing first (read every 2 minutes).
pub fn friends(app: &AppHandle) -> Vec<Friend> {
    let Some((id, key)) = steam_keys(app) else { return Vec::new() };
    let (have, stale) = match FRIENDS.lock().ok().and_then(|f| f.clone()) {
        Some((at, v)) => (v, at.elapsed() > Duration::from_secs(120)),
        None => (Vec::new(), true),
    };
    if stale {
        if let Ok(mut f) = FRIENDS.lock() {
            *f = Some((Instant::now(), have.clone()));
        }
        std::thread::spawn(move || {
            let Some(list) = get_json(&format!("https://api.steampowered.com/ISteamUser/GetFriendList/v1/?key={key}&steamid={id}&relationship=friend")) else { return };
            let ids: Vec<String> = list["friendslist"]["friends"].as_array().into_iter().flatten().filter_map(|f| f["steamid"].as_str().map(String::from)).take(100).collect();
            if ids.is_empty() {
                return;
            }
            let Some(sum) = get_json(&format!("https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?key={key}&steamids={}", ids.join(","))) else { return };
            let mut out: Vec<Friend> = sum["response"]["players"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Friend {
                    name: p["personaname"].as_str().unwrap_or("?").to_string(),
                    avatar: p["avatarmedium"].as_str().unwrap_or("").to_string(),
                    game: p["gameextrainfo"].as_str().map(String::from),
                    online: p["personastate"].as_i64().unwrap_or(0) > 0,
                })
                .filter(|f| f.online || f.game.is_some())
                .collect();
            out.sort_by_key(|f| f.game.is_none());
            if let Ok(mut f) = FRIENDS.lock() {
                *f = Some((Instant::now(), out));
            }
            crate::native_desk::wake();
        });
    }
    have
}

/// The island: a friend starts playing, a game turns free.
pub fn start_alerts(app: AppHandle) {
    std::thread::Builder::new()
        .name("gamer-alerts".into())
        .spawn(move || {
            // read the library once now, so Spotlight and the widgets never wait for it
            std::thread::sleep(Duration::from_secs(20));
            let lib = library();
            let mut by: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
            for g in &lib {
                *by.entry(g.store).or_default() += 1;
            }
            crate::boot_log::step(&format!("games: {} {:?}", lib.len(), by));
            std::thread::sleep(Duration::from_secs(100));
            let mut playing: HashMap<String, String> = HashMap::new();
            let mut first = true;
            loop {
                if crate::native::desktop_active() {
                    // friends starting a game (not the first look: that's everyone already playing)
                    for f in friends(&app) {
                        if let Some(g) = &f.game {
                            if playing.get(&f.name) != Some(g) && !first {
                                crate::native_bar::notch_toast(&format!("{} is playing", f.name), g, "chip");
                            }
                            playing.insert(f.name.clone(), g.clone());
                        } else {
                            playing.remove(&f.name);
                        }
                    }
                    // free games not told yet
                    let seen: Vec<i64> = app
                        .try_state::<crate::db::DbState>()
                        .and_then(|db| crate::db::get_setting(&db.lock(), "free_games_seen").ok())
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default();
                    let free = free_games();
                    if !free.is_empty() {
                        let fresh: Vec<&Freebie> = free.iter().filter(|g| !seen.contains(&g.id)).collect();
                        // the very first time, don't announce the whole list
                        if !seen.is_empty() {
                            for g in fresh.iter().take(2) {
                                crate::native_bar::notch_toast("Free game", &format!("{} on {}", g.title, g.platform), "download");
                            }
                        }
                        let all: Vec<i64> = free.iter().map(|g| g.id).collect();
                        if let Some(db) = app.try_state::<crate::db::DbState>() {
                            let _ = crate::db::set_setting(&db.lock(), "free_games_seen", &serde_json::to_string(&all).unwrap_or_default());
                        }
                    }
                    first = false;
                }
                std::thread::sleep(Duration::from_secs(150));
            }
        })
        .ok();
}

// ——— the in-game overlay ———

/// The overlay is wanted (Hub → Settings → Gaming; on unless switched off).
pub fn overlay_on(app: &AppHandle) -> bool {
    app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), "game_overlay").ok()).as_deref() != Some("0")
}

static OVERLAY_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Its shortcut (Ctrl+Shift+O by default) hides or shows it.
pub fn toggle_overlay() {
    let was = OVERLAY_HIDDEN.load(std::sync::atomic::Ordering::SeqCst);
    OVERLAY_HIDDEN.store(!was, std::sync::atomic::Ordering::SeqCst);
}

/// Ctrl+Shift+O hid it for this game.
static OVERLAY_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A small panel in the top-left corner while a game runs: usage, temperature, memory,
/// time and how long you've played. Clicks go through it; Ctrl+Shift+O hides or shows it.
#[cfg(windows)]
pub fn start_overlay(app: AppHandle) {
    std::thread::Builder::new().name("game-overlay".into()).spawn(move || unsafe { overlay_run(app) }).ok();
}

#[cfg(not(windows))]
pub fn start_overlay(_app: AppHandle) {}

#[cfg(windows)]
unsafe fn overlay_run(app: AppHandle) {
    use std::sync::atomic::Ordering;
    use windows::core::w;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let bg = CreateSolidBrush(COLORREF(0x00140f0c));
                FillRect(dc, &rc, bg);
                let _ = DeleteObject(bg.into());
                SetBkMode(dc, TRANSPARENT);
                let font = CreateFontW(-15, 0, 0, 0, 600, 0, 0, 0, Default::default(), Default::default(), Default::default(), Default::default(), 0, w!("Segoe UI"));
                let old = SelectObject(dc, font.into());
                let lines = OVERLAY_LINES.lock().map(|l| l.clone()).unwrap_or_default();
                for (i, line) in lines.iter().enumerate() {
                    SetTextColor(dc, if i == 0 { COLORREF(0x0040B3FF) } else { COLORREF(0x00F0F0F0) });
                    let mut t: Vec<u16> = line.encode_utf16().collect();
                    let mut r = RECT { left: 12, top: 8 + i as i32 * 21, right: rc.right - 10, bottom: 30 + i as i32 * 21 };
                    DrawTextW(dc, &mut t, &mut r, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
                }
                SelectObject(dc, old);
                let _ = DeleteObject(font.into());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_HOTKEY => {
                let was = OVERLAY_HIDDEN.load(std::sync::atomic::Ordering::SeqCst);
                OVERLAY_HIDDEN.store(!was, std::sync::atomic::Ordering::SeqCst);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst.into(), lpszClassName: w!("DesktopHubGameOverlay"), ..Default::default() };
    RegisterClassW(&wc);
    let dpi = windows::Win32::UI::HiDpi::GetDpiForSystem().max(96) as i32;
    let s = |v: i32| v * dpi / 96;
    let Ok(hwnd) = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
        w!("DesktopHubGameOverlay"),
        w!("Game overlay"),
        WS_POPUP,
        s(16),
        s(16),
        s(300),
        s(100),
        None,
        None,
        Some(hinst.into()),
        None,
    ) else {
        return;
    };
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 205, LWA_ALPHA);
    SetTimer(Some(hwnd), 1, 1000, None);
    let mut shown = false;
    let mut was_game = false;
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        if msg.message == WM_TIMER {
            let game = crate::game_mode::active();
            if game && !was_game {
                // a new game: shown again even if hidden in the last one
                OVERLAY_HIDDEN.store(false, Ordering::SeqCst);
            }
            was_game = game;
            let want = game && overlay_on(&app) && !OVERLAY_HIDDEN.load(Ordering::SeqCst);
            if want {
                let st = crate::sysmon::get_system_stats(app.state());
                let gb = |b: u64| b as f64 / 1_073_741_824.0;
                let mut lines = vec![format!(
                    "{} · played {}",
                    chrono::Local::now().format("%H:%M"),
                    session_len().map(|d| hm(d.as_secs())).unwrap_or_else(|| "–".into())
                )];
                let gpu = match (st.gpu_pct, st.gpu_temp_c) {
                    (Some(p), Some(t)) => format!("GPU {p:.0}% · {t:.0}°C"),
                    (Some(p), None) => format!("GPU {p:.0}%"),
                    _ => "GPU –".into(),
                };
                lines.push(format!("CPU {:.0}%   {gpu}", st.cpu_pct));
                let vram = match (st.vram_used, st.vram_total) {
                    (Some(u), Some(t)) if t > 0 => format!("VRAM {:.1}/{:.0} GB   ", gb(u), gb(t)),
                    _ => String::new(),
                };
                lines.push(format!("{vram}RAM {:.1}/{:.0} GB", gb(st.ram_used), gb(st.ram_total)));
                if let (Some(b), Some(ch)) = (st.battery_pct, st.battery_charging) {
                    lines.push(format!("Battery {b:.0}%{}", if ch { " ⚡" } else { "" }));
                }
                // two hours in: a gentle nudge
                if session_len().is_some_and(|d| d.as_secs() > 2 * 3600) {
                    lines.push("2h+ played · stretch a little?".into());
                }
                let n = lines.len() as i32;
                if let Ok(mut l) = OVERLAY_LINES.lock() {
                    *l = lines;
                }
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), s(16), s(16), s(300), s(16 + n * 21), SWP_NOACTIVATE | SWP_SHOWWINDOW);
                let _ = InvalidateRect(Some(hwnd), None, false);
                shown = true;
            } else if shown {
                let _ = ShowWindow(hwnd, SW_HIDE);
                shown = false;
            }
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}
