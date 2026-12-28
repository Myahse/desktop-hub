//! Live chips: small taskbar chips (an icon and a live value) you pick and order in the
//! taskbar settings. The catalog lives here and is sent to the settings page, so there is
//! one list. Values are cheap to compute (the bar refreshes them once a second); the only
//! network use is the weather chips (Open-Meteo, the city you typed, every 15 minutes).
//! App chips ("app.*") reuse the desktop app widgets' readers; clicking one opens the app.

use chrono::{Datelike, Local, NaiveDate, Timelike, Utc};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Serialize, Clone)]
pub struct LiveChipInfo {
    pub id: String,
    pub label: String,
    pub group: &'static str,
}

/// World cities for the clock chips: (id, name, Windows time zone).
const CITIES: &[(&str, &str, &str)] = &[
    ("tokyo", "Tokyo", "Tokyo Standard Time"),
    ("seoul", "Seoul", "Korea Standard Time"),
    ("shanghai", "Shanghai", "China Standard Time"),
    ("hong-kong", "Hong Kong", "China Standard Time"),
    ("taipei", "Taipei", "Taipei Standard Time"),
    ("singapore", "Singapore", "Singapore Standard Time"),
    ("bangkok", "Bangkok", "SE Asia Standard Time"),
    ("jakarta", "Jakarta", "SE Asia Standard Time"),
    ("manila", "Manila", "Singapore Standard Time"),
    ("delhi", "Delhi", "India Standard Time"),
    ("karachi", "Karachi", "Pakistan Standard Time"),
    ("almaty", "Almaty", "Central Asia Standard Time"),
    ("tashkent", "Tashkent", "West Asia Standard Time"),
    ("dubai", "Dubai", "Arabian Standard Time"),
    ("tehran", "Tehran", "Iran Standard Time"),
    ("riyadh", "Riyadh", "Arab Standard Time"),
    ("doha", "Doha", "Arab Standard Time"),
    ("istanbul", "Istanbul", "Turkey Standard Time"),
    ("moscow", "Moscow", "Russian Standard Time"),
    ("kyiv", "Kyiv", "FLE Standard Time"),
    ("athens", "Athens", "GTB Standard Time"),
    ("cairo", "Cairo", "Egypt Standard Time"),
    ("johannesburg", "Johannesburg", "South Africa Standard Time"),
    ("nairobi", "Nairobi", "E. Africa Standard Time"),
    ("lagos", "Lagos", "W. Central Africa Standard Time"),
    ("casablanca", "Casablanca", "Morocco Standard Time"),
    ("algiers", "Algiers", "W. Central Africa Standard Time"),
    ("tunis", "Tunis", "W. Central Africa Standard Time"),
    ("dakar", "Dakar", "Greenwich Standard Time"),
    ("berlin", "Berlin", "W. Europe Standard Time"),
    ("paris", "Paris", "Romance Standard Time"),
    ("madrid", "Madrid", "Romance Standard Time"),
    ("rome", "Rome", "W. Europe Standard Time"),
    ("amsterdam", "Amsterdam", "W. Europe Standard Time"),
    ("stockholm", "Stockholm", "W. Europe Standard Time"),
    ("warsaw", "Warsaw", "Central European Standard Time"),
    ("london", "London", "GMT Standard Time"),
    ("lisbon", "Lisbon", "GMT Standard Time"),
    ("reykjavik", "Reykjavík", "Greenwich Standard Time"),
    ("sao-paulo", "São Paulo", "E. South America Standard Time"),
    ("buenos-aires", "Buenos Aires", "Argentina Standard Time"),
    ("santiago", "Santiago", "Pacific SA Standard Time"),
    ("bogota", "Bogotá", "SA Pacific Standard Time"),
    ("new-york", "New York", "Eastern Standard Time"),
    ("toronto", "Toronto", "Eastern Standard Time"),
    ("chicago", "Chicago", "Central Standard Time"),
    ("mexico-city", "Mexico City", "Central Standard Time (Mexico)"),
    ("denver", "Denver", "Mountain Standard Time"),
    ("los-angeles", "Los Angeles", "Pacific Standard Time"),
    ("vancouver", "Vancouver", "Pacific Standard Time"),
    ("anchorage", "Anchorage", "Alaskan Standard Time"),
    ("honolulu", "Honolulu", "Hawaiian Standard Time"),
    ("sydney", "Sydney", "AUS Eastern Standard Time"),
    ("melbourne", "Melbourne", "AUS Eastern Standard Time"),
    ("perth", "Perth", "W. Australia Standard Time"),
    ("auckland", "Auckland", "New Zealand Standard Time"),
];

/// Everything that isn't a city clock: (id, label, group).
const CHIPS: &[(&str, &str, &str)] = &[
    // game dev
    ("dev.git", "Git — your project's branch and changes", "Game dev"),
    ("dev.build", "Build — running / last result", "Game dev"),
    ("dev.playtest", "Playtest — time and notes", "Game dev"),
    // apps (read from this PC: the media session, Claude Code / Codex logs, Windows notifications)
    ("app.spotify", "Spotify — now playing", "Apps"),
    ("app.claude", "Claude Code — 5-hour window", "Apps"),
    ("app.claude-today", "Claude Code — tokens today", "Apps"),
    ("app.codex", "ChatGPT Codex — limit used", "Apps"),
    ("app.messages", "Messages — all chat apps", "Apps"),
    ("app.whatsapp", "WhatsApp", "Apps"),
    ("app.snapchat", "Snapchat", "Apps"),
    ("app.messenger", "Messenger", "Apps"),
    ("app.instagram", "Instagram", "Apps"),
    ("app.telegram", "Telegram", "Apps"),
    ("app.discord", "Discord", "Apps"),
    ("app.signal", "Signal", "Apps"),
    ("app.slack", "Slack", "Apps"),
    ("app.teams", "Teams", "Apps"),
    ("app.phone", "Phone Link", "Apps"),
    // system
    ("sys.cpu", "CPU load", "System"),
    ("sys.ram", "Memory used %", "System"),
    ("sys.ram-gb", "Memory used (GB)", "System"),
    ("sys.ram-free", "Memory free", "System"),
    ("sys.gpu", "GPU load", "System"),
    ("sys.vram", "Video memory", "System"),
    ("sys.gpu-temp", "GPU temperature", "System"),
    ("sys.disk", "Disk used %", "System"),
    ("sys.disk-free", "Disk free", "System"),
    ("sys.battery", "Battery", "System"),
    ("sys.battery-time", "Battery time left", "System"),
    ("sys.uptime", "Uptime", "System"),
    ("sys.wifi", "Wi-Fi network", "System"),
    ("sys.online", "Internet status", "System"),
    ("sys.volume", "Volume", "System"),
    ("sys.cpu-ram", "CPU + memory", "System"),
    // date
    ("date.short", "Date (Wed 16)", "Date"),
    ("date.long", "Date (16 December)", "Date"),
    ("date.iso", "Date (2026-12-16)", "Date"),
    ("date.numeric", "Date (16/12/26)", "Date"),
    ("date.weekday", "Weekday", "Date"),
    ("date.week", "Week number", "Date"),
    ("date.day-of-year", "Day of the year", "Date"),
    ("date.quarter", "Quarter", "Date"),
    ("date.season", "Season", "Date"),
    ("date.month", "Month", "Date"),
    // clocks
    ("clock.seconds", "Time with seconds", "Clocks"),
    ("clock.12h", "Time (12-hour)", "Clocks"),
    ("clock.24h", "Time (24-hour)", "Clocks"),
    ("clock.utc", "UTC time", "Clocks"),
    ("clock.unix", "Unix time", "Clocks"),
    ("clock.beat", "Internet time (.beat)", "Clocks"),
    // progress & countdowns
    ("count.day", "Day progress", "Countdowns"),
    ("count.week", "Week progress", "Countdowns"),
    ("count.month", "Month progress", "Countdowns"),
    ("count.year", "Year progress", "Countdowns"),
    ("count.weekend", "Time to the weekend", "Countdowns"),
    ("count.midnight", "Time to midnight", "Countdowns"),
    ("count.workday", "Workday left (9–18)", "Countdowns"),
    ("count.hour", "Minutes to the hour", "Countdowns"),
    ("count.new-year", "Days to New Year", "Countdowns"),
    ("count.christmas", "Days to Christmas", "Countdowns"),
    ("count.halloween", "Days to Halloween", "Countdowns"),
    ("count.month-end", "Days left this month", "Countdowns"),
    ("moon.phase", "Moon phase", "Countdowns"),
    // media
    ("media.title", "Now playing", "Media"),
    ("media.artist", "Artist", "Media"),
    ("media.time", "Song time", "Media"),
    // weather (needs a city in settings)
    ("weather.temp", "Temperature", "Weather"),
    ("weather.feels", "Feels like", "Weather"),
    ("weather.summary", "Weather + temperature", "Weather"),
    ("weather.wind", "Wind", "Weather"),
    ("weather.humidity", "Humidity", "Weather"),
    ("weather.rain", "Rain chance today", "Weather"),
    ("weather.high-low", "High / low today", "Weather"),
    ("weather.sunrise", "Sunrise", "Weather"),
    ("weather.sunset", "Sunset", "Weather"),
    ("weather.uv", "UV index", "Weather"),
];

/// The whole catalog, for the settings page.
pub fn catalog() -> Vec<LiveChipInfo> {
    let mut out: Vec<LiveChipInfo> = CHIPS.iter().map(|(id, label, group)| LiveChipInfo { id: (*id).into(), label: (*label).into(), group }).collect();
    out.extend(CITIES.iter().map(|(id, name, _)| LiveChipInfo { id: format!("city.{id}"), label: format!("{name} time"), group: "World clocks" }));
    out
}

/// What a chip needs to show its value.
pub struct LiveCtx<'a> {
    pub stats: Option<&'a crate::sysmon::SystemStats>,
    pub battery: (Option<f32>, Option<u64>, Option<bool>),
    pub net: Option<&'a crate::network::NetQuick>,
    pub volume: Option<(f32, bool)>,
    pub media: Option<&'a crate::system_control::MediaSessionInfo>,
    /// Song position (ms) right now, if known.
    pub media_pos: Option<f32>,
}

/// The icon and text of a chip right now (None: nothing to show, e.g. no battery).
pub fn value(id: &str, c: &LiveCtx) -> Option<(&'static str, String)> {
    let now = Local::now();
    if let Some(key) = id.strip_prefix("app.") {
        return crate::native_desk::widgets::appwidgets::chip_value(key, c.media);
    }
    if let Some(city) = id.strip_prefix("city.") {
        let (_, name, zone) = CITIES.iter().find(|(cid, _, _)| *cid == city)?;
        let (h, m) = zone_time(zone)?;
        let short: String = name.chars().take(3).collect::<String>().to_uppercase();
        return Some(("clock-sm", format!("{short} {h:02}:{m:02}")));
    }
    let pct = |v: f32| format!("{}%", v.round() as i32);
    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1_073_741_824.0);
    let days_to = |m: u32, d: u32| {
        let today = now.date_naive();
        let mut target = NaiveDate::from_ymd_opt(today.year(), m, d)?;
        if target < today {
            target = NaiveDate::from_ymd_opt(today.year() + 1, m, d)?;
        }
        Some((target - today).num_days())
    };
    let hm = |secs: i64| {
        let (h, m) = (secs / 3600, (secs % 3600) / 60);
        if h > 0 { format!("{h}h {m:02}m") } else { format!("{m}m") }
    };
    let s = c.stats;
    let w = || WEATHER.lock().ok().and_then(|g| g.as_ref().map(|(_, w)| w.clone()));
    Some(match id {
        "dev.git" => ("hash", crate::devtools::git_chip().unwrap_or_else(|| "Set a project".into())),
        "dev.build" => ("chip", crate::devtools::build_chip()?),
        "dev.playtest" => {
            let (d, n) = crate::devtools::playtest()?;
            ("note", format!("Playtest {}:{:02} · {} notes", d.as_secs() / 60, d.as_secs() % 60, n.len()))
        }
        "sys.cpu" => ("chip", pct(s?.cpu_pct)),
        "sys.ram" => ("chip", format!("RAM {}", pct(s?.ram_used as f32 / s?.ram_total.max(1) as f32 * 100.0))),
        "sys.ram-gb" => ("chip", format!("{} / {}", gb(s?.ram_used), gb(s?.ram_total))),
        "sys.ram-free" => ("chip", format!("{} free", gb(s?.ram_total.saturating_sub(s?.ram_used)))),
        "sys.gpu" => ("chip", format!("GPU {}", pct(s?.gpu_pct?))),
        "sys.vram" => ("chip", format!("VRAM {}", gb(s?.vram_used?))),
        "sys.gpu-temp" => ("sun", format!("GPU {}°", s?.gpu_temp_c?.round() as i32)),
        "sys.disk" => ("drive", pct(s?.disk_used? as f32 / s?.disk_total?.max(1) as f32 * 100.0)),
        "sys.disk-free" => ("drive", format!("{} free", gb(s?.disk_total?.saturating_sub(s?.disk_used?)))),
        "sys.battery" => ("plug", format!("{}%{}", c.battery.0?.round() as i32, if c.battery.2 == Some(true) { " ⚡" } else { "" })),
        "sys.battery-time" => ("plug", hm(c.battery.1? as i64)),
        "sys.uptime" => ("refresh", hm(uptime_secs())),
        "sys.wifi" => {
            let n = c.net?;
            if !n.connected {
                ("wifi-off", "Offline".into())
            } else {
                ("wifi", n.ssid.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| if n.wifi { "Wi-Fi".into() } else { "Ethernet".into() }))
            }
        }
        "sys.online" => {
            let n = c.net?;
            if n.internet { ("check", "Online".into()) } else { ("wifi-off", "No internet".into()) }
        }
        "sys.volume" => {
            let (v, muted) = c.volume?;
            (if muted { "mute" } else { "volume" }, if muted { "Muted".into() } else { pct(v * 100.0) })
        }
        "sys.cpu-ram" => ("chip", format!("{} · {}", pct(s?.cpu_pct), pct(s?.ram_used as f32 / s?.ram_total.max(1) as f32 * 100.0))),
        "date.short" => ("calendar", now.format("%a %-d").to_string()),
        "date.long" => ("calendar", now.format("%-d %B").to_string()),
        "date.iso" => ("calendar", now.format("%Y-%m-%d").to_string()),
        "date.numeric" => ("calendar", now.format("%d/%m/%y").to_string()),
        "date.weekday" => ("calendar", now.format("%A").to_string()),
        "date.week" => ("calendar", format!("Week {}", now.iso_week().week())),
        "date.day-of-year" => ("calendar", format!("Day {}", now.ordinal())),
        "date.quarter" => ("calendar", format!("Q{}", (now.month() - 1) / 3 + 1)),
        "date.season" => ("sun", season(now.month(), now.day()).into()),
        "date.month" => ("calendar", now.format("%B").to_string()),
        "clock.seconds" => ("clock-sm", now.format("%H:%M:%S").to_string()),
        "clock.12h" => ("clock-sm", now.format("%-I:%M %p").to_string()),
        "clock.24h" => ("clock-sm", now.format("%H:%M").to_string()),
        "clock.utc" => ("clock-sm", format!("UTC {}", Utc::now().format("%H:%M"))),
        "clock.unix" => ("hash", Utc::now().timestamp().to_string()),
        "clock.beat" => {
            let t = Utc::now() + chrono::Duration::hours(1);
            let secs = t.num_seconds_from_midnight() as f32;
            ("sparkle", format!("@{:03}", (secs / 86.4) as i32))
        }
        "count.day" => ("sun", pct(now.num_seconds_from_midnight() as f32 / 864.0)),
        "count.week" => ("calendar", pct(((now.weekday().num_days_from_monday() * 86400 + now.num_seconds_from_midnight()) as f32) / (7.0 * 864.0))),
        "count.month" => {
            let dim = days_in_month(now.year(), now.month()) as f32;
            ("calendar", pct(((now.day() - 1) as f32 + now.num_seconds_from_midnight() as f32 / 86400.0) / dim * 100.0))
        }
        "count.year" => {
            let len = if NaiveDate::from_ymd_opt(now.year(), 2, 29).is_some() { 366.0 } else { 365.0 };
            ("calendar", format!("{} {}", now.year(), pct(((now.ordinal() - 1) as f32 + now.num_seconds_from_midnight() as f32 / 86400.0) / len * 100.0)))
        }
        "count.weekend" => {
            let wd = now.weekday().num_days_from_monday() as i64;
            if wd >= 5 {
                ("sparkle", "Weekend!".into())
            } else {
                let secs = (5 - wd) * 86400 - now.num_seconds_from_midnight() as i64;
                ("sparkle", if secs > 86400 { format!("{}d to weekend", secs / 86400) } else { format!("{} to weekend", hm(secs)) })
            }
        }
        "count.midnight" => ("moon", hm(86400 - now.num_seconds_from_midnight() as i64)),
        "count.workday" => {
            let s = now.num_seconds_from_midnight() as i64;
            let (start, end) = (9 * 3600, 18 * 3600);
            ("bulb", if s < start { "Not started".into() } else if s >= end { "Done for today".into() } else { format!("{} left", hm(end - s)) })
        }
        "count.hour" => ("clock-sm", format!("{}m", 60 - now.minute())),
        "count.new-year" => ("sparkle", format!("{}d to {}", days_to(1, 1)?, now.year() + 1)),
        "count.christmas" => ("sparkle", format!("{}d to Christmas", days_to(12, 25)?)),
        "count.halloween" => ("sparkle", format!("{}d to Halloween", days_to(10, 31)?)),
        "count.month-end" => ("calendar", format!("{}d left", days_in_month(now.year(), now.month()) - now.day())),
        "moon.phase" => moon_phase(),
        "media.title" => ("music", Some(c.media?.title.clone()).filter(|t| !t.is_empty())?),
        "media.artist" => ("music", c.media?.artist.clone().filter(|t| !t.is_empty())?),
        "media.time" => {
            let p = c.media_pos?;
            let d = c.media?.duration_ms? as f32;
            let f = |ms: f32| format!("{}:{:02}", (ms / 60000.0) as i32, ((ms / 1000.0) as i32) % 60);
            ("music", format!("{} / {}", f(p), f(d)))
        }
        "weather.temp" => ("sun", format!("{}°", w()?.temp)),
        "weather.feels" => ("sun", format!("Feels {}°", w()?.feels)),
        "weather.summary" => {
            let x = w()?;
            ("sun", format!("{} {}°", weather_emoji(x.code, x.is_day), x.temp))
        }
        "weather.wind" => ("sparkle", format!("{} km/h", w()?.wind)),
        "weather.humidity" => ("sparkle", format!("{}%", w()?.humidity)),
        "weather.rain" => ("sparkle", format!("Rain {}%", w()?.rain)),
        "weather.high-low" => {
            let x = w()?;
            ("sun", format!("{}° / {}°", x.max, x.min))
        }
        "weather.sunrise" => ("sun", format!("↑ {}", w()?.sunrise)),
        "weather.sunset" => ("moon", format!("↓ {}", w()?.sunset)),
        "weather.uv" => ("sun", format!("UV {}", w()?.uv)),
        _ => return None,
    })
}

/// Which bar popover a chip opens: "system", "clock", "music", "quick" or "" (none).
pub fn opens(id: &str) -> &'static str {
    match id.split('.').next().unwrap_or("") {
        "sys" if id == "sys.volume" || id == "sys.wifi" || id == "sys.online" || id.starts_with("sys.battery") => "quick",
        "sys" => "system",
        "date" | "clock" | "count" | "city" | "moon" => "clock",
        "media" => "music",
        _ => "",
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

fn season(m: u32, d: u32) -> &'static str {
    match (m, d) {
        (3, 20..) | (4..=5, _) | (6, ..=20) => "Spring",
        (6, 21..) | (7..=8, _) | (9, ..=22) => "Summer",
        (9, 23..) | (10..=11, _) | (12, ..=20) => "Autumn",
        _ => "Winter",
    }
}

fn moon_phase() -> (&'static str, String) {
    // days since a known new moon (2000-01-06 18:14 UTC), modulo the synodic month
    let known = chrono::DateTime::parse_from_rfc3339("2000-01-06T18:14:00Z").map(|d| d.timestamp()).unwrap_or(947182440);
    let age = ((Utc::now().timestamp() - known) as f64 / 86400.0).rem_euclid(29.530588);
    let (icon, name) = match age {
        a if a < 1.85 => ("🌑", "New moon"),
        a if a < 5.54 => ("🌒", "Waxing crescent"),
        a if a < 9.23 => ("🌓", "First quarter"),
        a if a < 12.92 => ("🌔", "Waxing gibbous"),
        a if a < 16.61 => ("🌕", "Full moon"),
        a if a < 20.30 => ("🌖", "Waning gibbous"),
        a if a < 23.99 => ("🌗", "Last quarter"),
        a if a < 27.68 => ("🌘", "Waning crescent"),
        _ => ("🌑", "New moon"),
    };
    ("moon", format!("{icon} {name}"))
}

/// The time now in a Windows time zone ("Tokyo Standard Time"), with its daylight saving.
#[cfg(windows)]
fn zone_time(key: &str) -> Option<(u16, u16)> {
    use std::collections::HashMap;
    use windows::Win32::System::SystemInformation::GetSystemTime;
    use windows::Win32::System::Time::{EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx, DYNAMIC_TIME_ZONE_INFORMATION};
    static ZONES: Mutex<Option<HashMap<String, DYNAMIC_TIME_ZONE_INFORMATION>>> = Mutex::new(None);
    let mut guard = ZONES.lock().ok()?;
    let zones = guard.get_or_insert_with(|| {
        let mut map = HashMap::new();
        for i in 0..512u32 {
            let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
                break;
            }
            let len = z.TimeZoneKeyName.iter().position(|&c| c == 0).unwrap_or(z.TimeZoneKeyName.len());
            map.insert(String::from_utf16_lossy(&z.TimeZoneKeyName[..len]), z);
        }
        map
    });
    let z = zones.get(key)?;
    unsafe {
        let utc = GetSystemTime();
        let mut local = Default::default();
        SystemTimeToTzSpecificLocalTimeEx(Some(z), &utc, &mut local).ok()?;
        let local: windows::Win32::Foundation::SYSTEMTIME = local;
        Some((local.wHour, local.wMinute))
    }
}

/// Hours and minutes now in a Windows time zone (for widgets).
pub fn zone_hm(key: &str) -> Option<(u16, u16)> {
    zone_time(key)
}

#[cfg(not(windows))]
fn zone_time(_key: &str) -> Option<(u16, u16)> {
    None
}

fn uptime_secs() -> i64 {
    #[cfg(windows)]
    unsafe {
        (windows::Win32::System::SystemInformation::GetTickCount64() / 1000) as i64
    }
    #[cfg(not(windows))]
    0
}

// —— Weather (Open-Meteo, the city from the taskbar settings) ——

#[derive(Clone)]
pub struct LiveWeather {
    temp: i32,
    feels: i32,
    code: i32,
    is_day: bool,
    wind: i32,
    humidity: i32,
    rain: i32,
    max: i32,
    min: i32,
    uv: i32,
    sunrise: String,
    sunset: String,
    /// Rain starting within the next two hours: in how many minutes (15-minute steps).
    rain_in: Option<i32>,
    /// It is raining now.
    raining: bool,
    /// Today and the two days after: warmest, coldest, chance of rain, sky.
    days: Vec<[i32; 4]>,
}

/// (city it is for, weather).
static WEATHER: Mutex<Option<(String, LiveWeather)>> = Mutex::new(None);
static WEATHER_AT: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Fetches the weather in the background when a weather chip is shown and it's stale.
pub fn refresh_weather(city: &str, wanted: bool) {
    let city = city.trim().to_string();
    if !wanted || city.is_empty() {
        return;
    }
    {
        let Ok(mut at) = WEATHER_AT.lock() else { return };
        if at.as_ref().is_some_and(|(c, t)| *c == city && t.elapsed() < Duration::from_secs(15 * 60)) {
            return;
        }
        *at = Some((city.clone(), Instant::now()));
    }
    std::thread::spawn(move || {
        if let Some(w) = fetch_weather(&city) {
            if let Ok(mut slot) = WEATHER.lock() {
                *slot = Some((city, w));
            }
        }
    });
}

/// What the island shows of the weather.
pub struct IslandWeather {
    pub temp: i32,
    pub max: i32,
    pub min: i32,
    /// Chance of rain today (%).
    pub rain: i32,
    pub icon: &'static str,
    pub rain_in: Option<i32>,
    pub raining: bool,
}

pub fn island_weather() -> Option<IslandWeather> {
    let g = WEATHER.lock().ok()?;
    let (_, w) = g.as_ref()?;
    Some(IslandWeather { temp: w.temp, max: w.max, min: w.min, rain: w.rain, icon: weather_emoji(w.code, w.is_day), rain_in: w.rain_in, raining: w.raining })
}

/// For Momo: "now feels sky rain_in|max min rain sky|..." (today and the two days after), here or
/// in that town. rain_in: 0 it rains, -1 no rain soon.
pub fn weather_line(app: &tauri::AppHandle, town: &str) -> Option<String> {
    let city = if town.is_empty() { {
        use tauri::Manager;
        let json = app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), "dock_bar_prefs").ok());
        super::style::parse_prefs(None, json).live_city.trim().to_string()
    } } else { town.to_string() };
    let fresh = WEATHER_AT.lock().ok().and_then(|a| a.clone()).is_some_and(|a| a.1.elapsed() < Duration::from_secs(20 * 60));
    let known = WEATHER.lock().ok().and_then(|g| g.clone()).filter(|(c, _)| fresh && (*c == city || town.is_empty() && c == "here")).map(|x| x.1);
    let w = known.or_else(|| match city.is_empty() {
        true => here().and_then(|(lat, lon)| fetch_weather_at(lat, lon)),
        false => fetch_weather(&city),
    })?;
    let days: Vec<String> = w.days.iter().map(|d| format!("{} {} {} {}", d[0], d[1], d[2], d[3])).collect();
    Some(format!("{} {} {} {}|{}", w.temp, w.feels, w.code, if w.raining { 0 } else { w.rain_in.unwrap_or(-1) }, days.join("|")))
}

/// Keeps the island's weather fresh (every 15 minutes): the taskbar's weather city, or
/// where Windows says this PC is (rounded to about 10 km) when no city is set.
pub fn refresh_for_island(city: &str) {
    if !city.trim().is_empty() {
        return refresh_weather(city, true);
    }
    {
        let Ok(mut at) = WEATHER_AT.lock() else { return };
        if at.as_ref().is_some_and(|(c, t)| c == "here" && t.elapsed() < Duration::from_secs(15 * 60)) {
            return;
        }
        *at = Some(("here".into(), Instant::now()));
    }
    std::thread::spawn(|| {
        let Some((lat, lon)) = here() else { return };
        if let Some(w) = fetch_weather_at(lat, lon) {
            if let Ok(mut slot) = WEATHER.lock() {
                *slot = Some(("here".into(), w));
            }
        }
    });
}

/// Where this PC is, from Windows' location (if it's allowed), rounded to 0.1°.
#[cfg(windows)]
fn here() -> Option<(f64, f64)> {
    use windows::Devices::Geolocation::Geolocator;
    let g = Geolocator::new().ok()?;
    let pos = g.GetGeopositionAsync().ok()?.get().ok()?;
    let p = pos.Coordinate().ok()?.Point().ok()?.Position().ok()?;
    Some(((p.Latitude * 10.0).round() / 10.0, (p.Longitude * 10.0).round() / 10.0))
}

#[cfg(not(windows))]
fn here() -> Option<(f64, f64)> {
    None
}

fn fetch_weather(city: &str) -> Option<LiveWeather> {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().ok()?;
    let geo: serde_json::Value = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("count", "1"), ("name", city)])
        .send()
        .ok()?
        .text()
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())?;
    let g = geo.get("results")?.get(0)?;
    let (lat, lon) = (g.get("latitude")?.as_f64()?, g.get("longitude")?.as_f64()?);
    fetch_weather_at(lat, lon)
}

fn fetch_weather_at(lat: f64, lon: f64) -> Option<LiveWeather> {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().ok()?;
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&timezone=auto&forecast_days=3\
&current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m,relative_humidity_2m,is_day\
&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset,uv_index_max\
&minutely_15=precipitation&forecast_minutely_15=9"
    );
    let f: serde_json::Value = serde_json::from_str(&client.get(url).send().ok()?.text().ok()?).ok()?;
    let cur = f.get("current")?;
    let daily = f.get("daily")?;
    let n = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_f64()).map(|x| x.round() as i32).unwrap_or(0);
    let first = |k: &str| daily.get(k).and_then(|a| a.get(0));
    // the next two hours, in 15-minute steps: the first wet one
    let wet: Vec<bool> = f
        .get("minutely_15")
        .and_then(|m| m.get("precipitation"))
        .and_then(|a| a.as_array())
        .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) >= 0.1).collect())
        .unwrap_or_default();
    let raining = wet.first().copied().unwrap_or(false);
    let rain_in = if raining { None } else { wet.iter().position(|&w| w).map(|i| (i as i32 * 15).max(5)) };
    let hhmm = |k: &str| first(k).and_then(|x| x.as_str()).map(|s| s.get(11..16).unwrap_or(s).to_string()).unwrap_or_default();
    let at = |k: &str, i: usize| n(daily.get(k).and_then(|a| a.get(i)));
    let days = (0..3).map(|i| [at("temperature_2m_max", i), at("temperature_2m_min", i), at("precipitation_probability_max", i), at("weather_code", i)]).collect();
    Some(LiveWeather {
        temp: n(cur.get("temperature_2m")),
        feels: n(cur.get("apparent_temperature")),
        code: n(cur.get("weather_code")),
        is_day: n(cur.get("is_day")) == 1,
        wind: n(cur.get("wind_speed_10m")),
        humidity: n(cur.get("relative_humidity_2m")),
        rain: n(first("precipitation_probability_max")),
        max: n(first("temperature_2m_max")),
        min: n(first("temperature_2m_min")),
        uv: n(first("uv_index_max")),
        sunrise: hhmm("sunrise"),
        sunset: hhmm("sunset"),
        rain_in,
        raining,
        days,
    })
}

fn weather_emoji(code: i32, day: bool) -> &'static str {
    match code {
        0 => if day { "☀" } else { "☾" },
        1..=2 => "⛅",
        3 => "☁",
        45..=48 => "🌫",
        51..=67 | 80..=82 => "🌧",
        71..=77 | 85..=86 => "❄",
        _ => "⛈",
    }
}

#[tauri::command]
pub fn live_chip_catalog() -> Vec<LiveChipInfo> {
    catalog()
}
