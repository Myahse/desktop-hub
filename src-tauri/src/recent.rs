//! What you used lately, remembered by Desktop Hub itself: the apps you opened and used (when,
//! how often, how long), the songs you heard and the games you played.
//!
//! It stays on this PC, in the settings database: app names and times only, never what is in
//! a window or its title. The Tasks page shows it, can pause it, and can forget it all.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const KEY: &str = "app_memory";
const OFF: &str = "app_memory_off";
const MAX_APPS: usize = 60;
const MAX_SONGS: usize = 40;
const MAX_GAMES: usize = 40;
/// Written to disk at most this often.
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// Away from the keyboard and mouse this long: the app in front isn't being used.
const IDLE_MS: u64 = 3 * 60_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    pub name: String,
    /// The program, to show its icon and open it again.
    pub path: String,
    /// When it was last in front, and last opened (seconds since 1970).
    pub used: i64,
    pub opened: i64,
    pub times: u32,
    pub secs: u64,
    /// The last times you opened it (minutes of local time since 1970), one a day.
    pub days: Vec<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Played {
    pub name: String,
    pub at: i64,
    pub secs: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    apps: HashMap<String, App>,
    songs: Vec<Song>,
    games: Vec<Played>,
}

/// An app as seen now: (key, name, path, in front).
type Seen = (String, String, String, bool);

impl Memory {
    /// The open apps at `now`. `before`: those open last time (None: just started, so what is
    /// open now wasn't opened now). `secs`: time since then, 0 while you are away.
    fn see(&mut self, seen: &[Seen], before: Option<&HashSet<String>>, now: i64, secs: u64) {
        for (key, name, path, front) in seen {
            let new = !self.apps.contains_key(key);
            let a = self.apps.entry(key.clone()).or_default();
            a.name = name.clone();
            if !path.is_empty() {
                a.path = path.clone();
            }
            if before.is_some_and(|b| !b.contains(key)) {
                a.opened = now;
                a.times += 1;
                let local = local_minutes(now);
                if a.days.last().is_none_or(|d| d.div_euclid(1440) != local.div_euclid(1440)) {
                    a.days.push(local);
                    let extra = a.days.len().saturating_sub(14);
                    a.days.drain(..extra);
                }
            } else if new {
                a.opened = now;
            }
            if *front {
                a.used = now;
                a.secs += secs;
            }
        }
        while self.apps.len() > MAX_APPS {
            let Some(oldest) = self.apps.iter().min_by_key(|(_, a)| a.used.max(a.opened)).map(|(k, _)| k.clone()) else { break };
            self.apps.remove(&oldest);
        }
    }

    /// What you open at about this hour nearly every day, and didn't today: Momo offers it.
    fn usual(&self, open: &HashSet<String>, now: i64) -> Option<&App> {
        let (day, minute) = (now.div_euclid(1440), now.rem_euclid(1440));
        self.apps
            .iter()
            .filter(|(k, a)| !open.contains(*k) && a.days.iter().all(|d| d.div_euclid(1440) != day))
            .map(|(_, a)| (a.days.iter().filter(|d| day - d.div_euclid(1440) <= 8 && (d.rem_euclid(1440) - minute).abs() <= 45).count(), a))
            .filter(|x| x.0 >= 4)
            .max_by_key(|x| (x.0, x.1.times))
            .map(|x| x.1)
    }

    fn hear(&mut self, song: Song) {
        self.songs.retain(|s| !(s.title == song.title && s.artist == song.artist));
        self.songs.insert(0, song);
        self.songs.truncate(MAX_SONGS);
    }

    fn play(&mut self, name: &str, secs: u64, now: i64) {
        let before = self.games.iter().position(|g| g.name == name).map(|i| self.games.remove(i).secs).unwrap_or(0);
        self.games.insert(0, Played { name: name.to_string(), at: now, secs: before + secs });
        self.games.truncate(MAX_GAMES);
    }
}

struct Live {
    memory: Memory,
    open: Option<HashSet<String>>,
    seen_at: Instant,
    /// The song playing, and since when (a skipped one isn't kept).
    song: Option<(String, Instant, bool)>,
    dirty: bool,
    saved: Instant,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);

fn with<R>(app: &AppHandle, f: impl FnOnce(&mut Live) -> R) -> Option<R> {
    let mut g = LIVE.lock().ok()?;
    let live = g.get_or_insert_with(|| Live {
        memory: get(app, KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
        open: None,
        seen_at: Instant::now(),
        song: None,
        dirty: false,
        saved: Instant::now(),
    });
    Some(f(live))
}

fn get(app: &AppHandle, key: &str) -> Option<String> {
    let db = app.try_state::<crate::db::DbState>()?;
    let v = crate::db::get_setting(&db.lock(), key).ok();
    v
}

fn put(app: &AppHandle, key: &str, value: &str) {
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let _ = crate::db::set_setting(&db.lock(), key, value);
    }
}

fn save(app: &AppHandle, live: &mut Live) {
    if let Ok(s) = serde_json::to_string(&live.memory) {
        put(app, KEY, &s);
    }
    live.dirty = false;
    live.saved = Instant::now();
}

/// Whether it remembers (on unless you paused it).
pub fn on(app: &AppHandle) -> bool {
    get(app, OFF).as_deref() != Some("1")
}

pub fn set_on(app: &AppHandle, on: bool) {
    put(app, OFF, if on { "0" } else { "1" });
    // what is open when it starts again wasn't opened then
    let _ = with(app, |l| l.open = None);
}

pub fn forget_all(app: &AppHandle) {
    let _ = with(app, |l| {
        l.memory = Memory::default();
        l.open = None;
        l.song = None;
        save(app, l);
    });
}

fn key_of(exe: &str) -> String {
    let l = exe.to_lowercase();
    l.strip_suffix(".exe").unwrap_or(&l).to_string()
}

/// From the taskbar's data thread, about every second: the apps open now.
pub fn note_apps(app: &AppHandle, apps: &[crate::taskbar_apps::DockApp]) {
    let seen: Vec<Seen> = apps
        .iter()
        .filter(|a| !a.windows.is_empty() && key_of(&a.exe_name) != "desktop-hub")
        .map(|a| (key_of(&a.exe_name), crate::seethrough::pretty(&a.exe_name), a.launch_path.clone().unwrap_or_default(), a.focused))
        .collect();
    let away = crate::island_extras::idle_ms() > IDLE_MS;
    if !on(app) {
        return;
    }
    let _ = with(app, |l| {
        let secs = if away { 0 } else { l.seen_at.elapsed().as_millis().min(5000) as u64 };
        // whole seconds only: keep the rest for next time
        let whole = secs / 1000;
        if whole > 0 || away || l.open.is_none() {
            l.seen_at = Instant::now() - Duration::from_millis(secs % 1000);
        }
        l.memory.see(&seen, l.open.as_ref(), chrono::Local::now().timestamp(), whole);
        l.open = Some(seen.iter().map(|s| s.0.clone()).collect());
        l.dirty |= !seen.is_empty();
        if l.dirty && l.saved.elapsed() > SAVE_EVERY {
            save(app, l);
        }
    });
}

/// What plays now; kept once it has played for 20 seconds. A song has an artist: a web
/// page with a sound on it doesn't, and isn't kept.
pub fn note_song(app: &AppHandle, media: Option<&crate::system_control::MediaSessionInfo>) {
    let Some(m) = media.filter(|m| m.playing && !m.title.trim().is_empty() && m.artist.as_deref().is_some_and(|a| !a.trim().is_empty())) else { return };
    if !on(app) {
        return;
    }
    let artist = m.artist.clone().unwrap_or_default();
    let key = format!("{}\u{1}{artist}", m.title);
    let _ = with(app, |l| match &mut l.song {
        Some((k, since, kept)) if *k == key => {
            if !*kept && since.elapsed().as_secs() >= 20 {
                *kept = true;
                l.memory.hear(Song { title: m.title.clone(), artist, app: m.app.clone().unwrap_or_default(), at: chrono::Local::now().timestamp() });
                l.dirty = true;
            }
        }
        _ => l.song = Some((key, Instant::now(), false)),
    });
}

/// A game ended after `secs`.
pub fn note_game(app: &AppHandle, name: &str, secs: u64) {
    if !on(app) {
        return;
    }
    let _ = with(app, |l| {
        l.memory.play(name, secs, chrono::Local::now().timestamp());
        save(app, l);
    });
}

/// The apps, last used first: (app, open now).
pub fn apps(app: &AppHandle) -> Vec<(App, bool)> {
    with(app, |l| {
        let mut v: Vec<(App, bool)> = l.memory.apps.iter().map(|(k, a)| (a.clone(), l.open.as_ref().is_some_and(|o| o.contains(k)))).collect();
        v.sort_by_key(|(a, _)| std::cmp::Reverse(a.used.max(a.opened)));
        v
    })
    .unwrap_or_default()
}

/// Minutes since 1970 on the clock on the wall.
fn local_minutes(secs: i64) -> i64 {
    use chrono::TimeZone;
    let off = chrono::Local.timestamp_opt(secs, 0).single().map_or(0, |d| d.offset().local_minus_utc() as i64);
    (secs + off).div_euclid(60)
}

/// The app you usually open about now (none while it is paused).
pub fn usual(app: &AppHandle) -> Option<String> {
    if !on(app) {
        return None;
    }
    with(app, |l| l.open.as_ref().and_then(|o| l.memory.usual(o, local_minutes(chrono::Local::now().timestamp()))).map(|a| a.name.clone())).flatten()
}

pub fn songs(app: &AppHandle) -> Vec<Song> {
    // (web pages kept as songs by an earlier version have no artist)
    with(app, |l| l.memory.songs.iter().filter(|s| !s.artist.trim().is_empty()).cloned().collect()).unwrap_or_default()
}

pub fn games(app: &AppHandle) -> Vec<Played> {
    with(app, |l| l.memory.games.clone()).unwrap_or_default()
}

/// Opens an app again. A Store app's program can't be started from its folder: its entry in
/// Windows' app list is opened instead.
pub fn open(app: &AppHandle, a: &App) {
    let (app, a) = (app.clone(), a.clone());
    std::thread::spawn(move || {
        let store = a.path.to_lowercase().contains(r"\windowsapps\");
        let path = if store || a.path.is_empty() { crate::app_search::search_now(&a.name).into_iter().next().map(|h| h.path) } else { Some(a.path.clone()) };
        match path {
            Some(p) => crate::desktop_icons::open_app(&app, &p),
            None => crate::native_bar::notch_toast("Couldn't open it", &a.name, "close"),
        }
    });
}

/// "just now", "5 min ago", "yesterday"…
pub fn ago(at: i64) -> String {
    ago_from(at, chrono::Local::now().timestamp())
}

fn ago_from(at: i64, now: i64) -> String {
    if at <= 0 {
        return "a while ago".into();
    }
    match (now - at).max(0) {
        0..=59 => "just now".into(),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s @ 3600..=86_399 => format!("{} h ago", s / 3600),
        s @ 86_400..=172_799 => {
            let _ = s;
            "yesterday".into()
        }
        s => format!("{} days ago", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(key: &str, front: bool) -> Seen {
        (key.into(), key.into(), format!("C:\\{key}.exe"), front)
    }

    #[test]
    fn knows_your_habits() {
        let mut m = Memory::default();
        let nine = 20_000 * 1440 + 540;
        let at = |days: &[i64], off: i64| days.iter().map(|d| nine + d * 1440 + off).collect::<Vec<_>>();
        m.apps.insert("mail".into(), App { name: "Mail".into(), days: at(&[-6, -4, -2, -1], 20), ..Default::default() });
        m.apps.insert("chat".into(), App { name: "Chat".into(), days: at(&[-3, -2, -1], 0), ..Default::default() });
        let none = HashSet::new();
        assert_eq!(m.usual(&none, nine).map(|a| a.name.as_str()), Some("Mail"));
        assert!(m.usual(&none, nine + 300).is_none()); // another hour
        assert!(m.usual(&HashSet::from(["mail".to_string()]), nine).is_none()); // open already
        m.apps.get_mut("mail").unwrap().days.push(nine - 10);
        assert!(m.usual(&none, nine).is_none()); // had it today
    }

    #[test]
    fn remembers_what_opened_and_what_was_used() {
        let mut m = Memory::default();
        // already open when it starts: not counted as opened by you
        m.see(&[seen("mail", true)], None, 100, 1);
        assert_eq!((m.apps["mail"].times, m.apps["mail"].used, m.apps["mail"].secs), (0, 100, 1));
        let open: HashSet<String> = ["mail".to_string()].into();
        m.see(&[seen("mail", false), seen("paint", true)], Some(&open), 110, 2);
        assert_eq!((m.apps["paint"].times, m.apps["paint"].opened, m.apps["paint"].secs), (1, 110, 2));
        assert_eq!((m.apps["mail"].times, m.apps["mail"].used), (0, 100));
        // closed, then opened again
        m.see(&[seen("paint", true)], Some(&HashSet::new()), 200, 0);
        assert_eq!((m.apps["paint"].times, m.apps["paint"].opened), (2, 200));
    }

    #[test]
    fn forgets_the_oldest_first() {
        let mut m = Memory::default();
        for i in 0..(MAX_APPS as i64 + 5) {
            m.see(&[seen(&format!("a{i}"), true)], None, 100 + i, 1);
        }
        assert_eq!(m.apps.len(), MAX_APPS);
        assert!(!m.apps.contains_key("a0") && m.apps.contains_key(&format!("a{}", MAX_APPS + 4)));
    }

    #[test]
    fn songs_and_games_are_listed_once() {
        let mut m = Memory::default();
        let s = |t: &str, at| Song { title: t.into(), artist: "x".into(), app: String::new(), at };
        m.hear(s("one", 1));
        m.hear(s("two", 2));
        m.hear(s("one", 3));
        assert_eq!(m.songs.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        m.play("g", 60, 1);
        m.play("h", 10, 2);
        m.play("g", 30, 3);
        assert_eq!((m.games.len(), m.games[0].name.as_str(), m.games[0].secs), (2, "g", 90));
        assert_eq!((ago_from(1000, 1030), ago_from(1000, 1300), ago_from(1000, 1000 + 90_000)), ("just now".into(), "5 min ago".into(), "yesterday".into()));
    }
}
