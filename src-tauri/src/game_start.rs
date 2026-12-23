//! Starts a game while its launcher (Steam, Epic) stays out of the way: Steam is asked to
//! start quietly, a launcher window that comes up by itself is put away once, and the game's
//! own folder tells when it really runs. When the launcher needs you (to sign in, to accept
//! something), its window comes back.

use crate::gamer::{Game, Ready};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::AppHandle;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Starting,
    Playing,
    /// It didn't start: the launcher waits for something.
    Stuck,
}

#[derive(Clone, Debug)]
pub struct Now {
    pub launch: String,
    pub phase: Phase,
}

static NOW: Mutex<Option<Now>> = Mutex::new(None);
/// Counts the starts: only the last one is followed.
static TURN: AtomicU32 = AtomicU32::new(0);

/// How long a launcher gets to start a game (Steam itself may have to start first).
const PATIENCE: Duration = Duration::from_secs(75);

/// The game being started, or running since it was started here.
pub fn now() -> Option<Now> {
    NOW.lock().ok().and_then(|n| n.clone())
}

fn set(turn: u32, launch: &str, phase: Option<Phase>) {
    if TURN.load(Ordering::SeqCst) != turn {
        return;
    }
    if let Ok(mut n) = NOW.lock() {
        *n = phase.map(|phase| Now { launch: launch.to_string(), phase });
    }
    crate::native_hub::imp_wake();
}

/// The number at the end of steam://rungameid/<id>.
pub fn steam_id(launch: &str) -> Option<&str> {
    launch.strip_prefix("steam://rungameid/").filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a program lies in the game's folder and is the game (not a helper of it).
fn belongs(program: &str, folder: &str) -> bool {
    let (p, f) = (program.to_lowercase().replace('/', "\\"), folder.to_lowercase().replace('/', "\\"));
    let f = f.trim_end_matches('\\');
    let Some(rest) = p.strip_prefix(f).filter(|r| r.starts_with('\\') && !f.is_empty()) else { return false };
    let file = rest.rsplit('\\').next().unwrap_or("");
    !["crash", "unins", "setup", "redist", "prereq", "vc_", "dxweb"].iter().any(|w| file.contains(w))
}

/// What Steam's log says of starting that game: it waits for your answer (a licence, a save
/// conflict…). Its own quick steps are answered at once, on the next line.
fn steam_asks(log: &str, id: &str) -> bool {
    let me = format!("[AppID {id},");
    let last = log.lines().filter(|l| l.contains("GameAction") && l.contains(&me)).next_back().unwrap_or("");
    last.contains("waiting for user response to") && !last.contains("CreatingProcess")
}

/// Steam's log, from where it stood when the game was asked for.
#[cfg(windows)]
struct SteamLog(PathBuf, u64);

#[cfg(windows)]
impl SteamLog {
    fn new() -> Option<Self> {
        let p = crate::gamer::steam_exe()?.parent()?.join(r"logs\console_log.txt");
        let len = std::fs::metadata(&p).ok()?.len();
        Some(Self(p, len))
    }

    fn since(&self) -> String {
        use std::io::{Read, Seek, SeekFrom};
        let mut out = Vec::new();
        if let Ok(mut f) = std::fs::File::open(&self.0) {
            // (a log started again is shorter: all of it is new)
            let from = f.metadata().map(|m| if m.len() < self.1 { 0 } else { self.1 }).unwrap_or(0);
            let _ = f.seek(SeekFrom::Start(from));
            let _ = f.take(400_000).read_to_end(&mut out);
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

fn open(app: &AppHandle, what: &str) {
    use tauri_plugin_opener::OpenerExt;
    let _ = if what.contains("://") { app.opener().open_url(what, None::<&str>) } else { app.opener().open_path(what, None::<&str>) };
}

/// Brings the game's launcher up.
pub fn open_launcher(app: &AppHandle, store: &str) {
    match store {
        "Steam" => open(app, "steam://open/main"),
        "Epic" => open(app, "com.epicgames.launcher://store"),
        _ => {}
    }
}

/// Starts it (off the caller's thread).
pub fn start(app: &AppHandle, g: &Game) {
    if now().is_some_and(|n| n.launch == g.launch && n.phase != Phase::Stuck) {
        return;
    }
    let (app, g) = (app.clone(), g.clone());
    std::thread::spawn(move || {
        // a download or an update is the launcher's to show
        if g.ready != Ready::Yes {
            match (steam_id(&g.launch), g.ready) {
                (Some(id), Ready::Missing) => open(&app, &format!("steam://install/{id}")),
                _ => open(&app, &g.launch),
            }
            return;
        }
        let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
        set(turn, &g.launch, Some(Phase::Starting));
        #[cfg(windows)]
        follow(&app, &g, turn);
        #[cfg(not(windows))]
        open(&app, &g.launch);
        set(turn, &g.launch, None);
    });
}

#[cfg(windows)]
fn follow(app: &AppHandle, g: &Game, turn: u32) {
    let mine = || TURN.load(Ordering::SeqCst) == turn;
    let already = win::launcher_windows();
    let log = steam_id(&g.launch).and_then(|id| Some((SteamLog::new()?, id)));
    let mut asks = 0;
    let quiet = steam_id(&g.launch).zip(crate::gamer::steam_exe()).is_some_and(|(id, exe)| {
        // -silent: Steam doesn't open its window when it has to start first
        std::process::Command::new(exe).args(["-silent", "-applaunch", id]).spawn().is_ok()
    });
    if !quiet {
        open(app, &g.launch);
    }
    let Some(folder) = g.folder.as_deref().and_then(Path::to_str) else {
        // nothing to recognise it by
        std::thread::sleep(Duration::from_secs(6));
        return;
    };
    let launcher = matches!(g.store, "Steam" | "Epic");
    let started = Instant::now();
    let mut away: Vec<isize> = Vec::new();
    let mut stuck = false;
    let mut look = Instant::now();
    let mut pid = loop {
        std::thread::sleep(Duration::from_millis(if stuck { 1500 } else { 150 }));
        if !mine() {
            return;
        }
        if launcher && !stuck {
            // once each: one you bring back stays
            for h in win::launcher_windows() {
                if !already.contains(&h) && !away.contains(&h) {
                    win::put_away(h);
                    away.push(h);
                }
            }
        }
        if look.elapsed() > Duration::from_millis(900) {
            look = Instant::now();
            if let Some(p) = win::running_in(folder) {
                break p;
            }
            // the same question twice in a row: it is really for you
            asks = if !stuck && log.as_ref().is_some_and(|(l, id)| steam_asks(&l.since(), id)) { asks + 1 } else { 0 };
        }
        if !stuck && (asks >= 2 || started.elapsed() > PATIENCE) {
            stuck = true;
            set(turn, &g.launch, Some(Phase::Stuck));
            away.iter().for_each(|h| win::bring_back(*h));
            if launcher && away.is_empty() {
                open_launcher(app, g.store);
            }
            if launcher {
                crate::native_bar::notch_toast(&format!("{} needs you", g.store), &format!("{} hasn't started yet", g.name), "chip");
            }
        }
        if started.elapsed() > Duration::from_secs(600) {
            return;
        }
    };
    set(turn, &g.launch, Some(Phase::Playing));
    // until it ends (a small starter program often hands over to the game)
    let mut gone = 0;
    while gone < 3 && mine() {
        std::thread::sleep(Duration::from_secs(3));
        if crate::game::process_alive(pid) {
            gone = 0;
        } else if let Some(p) = win::running_in(folder) {
            pid = p;
            gone = 0;
        } else {
            gone += 1;
        }
    }
    crate::gamer::forget_library();
}

#[cfg(windows)]
mod win {
    use super::belongs;
    use std::sync::atomic::Ordering;
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, ShowWindowAsync, SW_RESTORE, SW_SHOWMINNOACTIVE,
    };

    fn path_of(pid: u32) -> Option<String> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// A program running from that folder.
    pub fn running_in(folder: &str) -> Option<u32> {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut found = None;
            let mut more = Process32FirstW(snap, &mut e).is_ok();
            while more && found.is_none() {
                found = path_of(e.th32ProcessID).filter(|p| belongs(p, folder)).map(|_| e.th32ProcessID);
                more = Process32NextW(snap, &mut e).is_ok();
            }
            let _ = CloseHandle(snap);
            found
        }
    }

    /// The launchers' main windows on screen. Their questions (sign in, a licence, a save
    /// conflict) have other titles and are left alone.
    pub fn launcher_windows() -> Vec<isize> {
        unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                return BOOL(1);
            }
            let mut buf = [0u16; 64];
            let n = GetWindowTextW(h, &mut buf) as usize;
            let owner = match String::from_utf16_lossy(&buf[..n]).as_str() {
                "Steam" => "steamwebhelper.exe",
                "Epic Games Launcher" => "epicgameslauncher.exe",
                _ => return BOOL(1),
            };
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if path_of(pid).is_some_and(|p| p.to_lowercase().ends_with(owner)) {
                (*(out.0 as *mut Vec<isize>)).push(h.0 as isize);
            }
            BOOL(1)
        }
        let mut out: Vec<isize> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
        }
        out
    }

    /// Minimized, without the taskbar's animation.
    pub fn put_away(h: isize) {
        use crate::native_bar::genie::LEAVE;
        LEAVE.store(h, Ordering::SeqCst);
        unsafe {
            let _ = ShowWindowAsync(HWND(h as *mut _), SW_SHOWMINNOACTIVE);
        }
        std::thread::sleep(std::time::Duration::from_millis(350));
        let _ = LEAVE.compare_exchange(h, 0, Ordering::SeqCst, Ordering::SeqCst);
    }

    pub fn bring_back(h: isize) {
        unsafe {
            let h = HWND(h as *mut _);
            if IsWindow(Some(h)).as_bool() && IsIconic(h).as_bool() {
                let _ = ShowWindowAsync(h, SW_RESTORE);
            }
        }
    }
}

/// The folder a program is in.
pub fn folder_of(program: &str) -> Option<PathBuf> {
    let p = Path::new(program);
    (p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).then(|| p.parent().map(Path::to_path_buf)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_games_own_programs() {
        let f = r"D:\SteamLibrary\steamapps\common\Demo";
        assert!(belongs(r"d:\steamlibrary\steamapps\common\demo\bin\Demo.exe", f));
        assert!(!belongs(r"D:\SteamLibrary\steamapps\common\Demo 2\Demo.exe", f));
        assert!(!belongs(r"D:\SteamLibrary\steamapps\common\Demo\UnityCrashHandler64.exe", f));
        assert!(!belongs(r"C:\x.exe", ""));
    }

    #[test]
    fn hears_steams_questions() {
        let l = |id: &str, what: &str| format!("[2026-01-01 10:00:00] GameAction [AppID {id}, ActionID 1] : LaunchApp {what}\n");
        let asked = l("12", "waiting for user response to ShowEula \"\"");
        assert!(steam_asks(&asked, "12") && !steam_asks(&asked, "1") && !steam_asks("", "12"));
        assert!(!steam_asks(&(asked.clone() + &l("12", "continues with user response \"ShowEula\"")), "12"));
        assert!(steam_asks(&(asked + &l("13", "changed task to Completed with \"\"")), "12"));
        assert!(!steam_asks(&l("12", "waiting for user response to CreatingProcess \"\""), "12"));
    }

    #[test]
    fn reads_steam_ids_and_folders() {
        assert_eq!(steam_id("steam://rungameid/3330"), Some("3330"));
        assert!(steam_id("steam://rungameid/").is_none() && steam_id(r"C:\a.exe").is_none());
        assert_eq!(folder_of(r"C:\Games\A\a.exe"), Some(PathBuf::from(r"C:\Games\A")));
        assert!(folder_of(r"C:\a.lnk").is_none() && folder_of("shell:x.exe").is_none());
    }

    /// Finds a program by its folder, and the launchers' windows on screen: run by hand.
    #[test]
    #[ignore]
    fn sees_a_program_and_the_launchers() {
        let dir = std::env::temp_dir().join("desktop-hub-game-test");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("demo.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        assert!(win::running_in(dir.to_str().unwrap()).is_none());
        let mut p = std::process::Command::new(&exe).args(["-n", "4", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let at = Instant::now();
        let found = win::running_in(dir.to_str().unwrap());
        println!("look took {:?}; launcher windows: {:?}", at.elapsed(), win::launcher_windows());
        assert_eq!(found, Some(p.id()));
        p.kill().unwrap();
        p.wait().unwrap();
        assert!(win::running_in(dir.to_str().unwrap()).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
