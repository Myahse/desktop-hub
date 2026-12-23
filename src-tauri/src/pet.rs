//! Momo, the desktop pet: a separate small app (`momo-pet/` in this repository) that ships
//! next to Desktop Hub (`momo-pet.exe` + its `anims` folder). The Shijima widget lets him out
//! or puts him away; he comes and goes with desktop mode. We talk to him over his local
//! WebSocket (see `momo_link.rs`): new songs, notifications, downloads, games...

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const EXE: &str = "momo-pet.exe";

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    let db = app.try_state::<crate::db::DbState>()?;
    let conn = db.lock();
    crate::db::get_setting(&conn, key).ok()
}

/// Let out (from the Shijima widget); off until you switch him on.
fn enabled(app: &AppHandle) -> bool {
    setting(app, "shimeji_enabled").map(|v| v == "1").unwrap_or(false)
}

/// Where Momo's app is: installed next to Desktop Hub, else the repository's build.
fn exe_path(app: &AppHandle) -> Option<PathBuf> {
    let mut places = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        places.push(dir.join(EXE));
    }
    if let Ok(me) = std::env::current_exe() {
        places.push(me.with_file_name(EXE));
    }
    places.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("momo-pet").join("target").join("release").join(EXE));
    places.into_iter().find(|p| p.is_file())
}

static SEEN: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// Whether Momo's app is running (looked up at most every 3 s).
pub fn is_running() -> bool {
    if let Ok(g) = SEEN.lock() {
        if let Some((at, v)) = *g {
            if at.elapsed() < Duration::from_secs(3) {
                return v;
            }
        }
    }
    let running = running_now();
    if let Ok(mut g) = SEEN.lock() {
        *g = Some((Instant::now(), running));
    }
    running
}

/// The next `is_running` looks again.
fn forget_running() {
    if let Ok(mut g) = SEEN.lock() {
        *g = None;
    }
}

#[cfg(windows)]
fn running_now() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(EXE) {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
fn running_now() -> bool {
    false
}

#[derive(serde::Serialize)]
pub struct ShijimaStatus {
    pub enabled: bool,
    pub running: bool,
    pub mascots: Vec<String>,
}

#[tauri::command]
pub fn shijima_status(app: AppHandle) -> ShijimaStatus {
    ShijimaStatus { enabled: enabled(&app), running: is_running(), mascots: vec!["Momo".into()] }
}

/// The Shijima widget's switch: saves the choice and lets Momo out or puts him away.
#[tauri::command]
pub fn shijima_set_enabled(app: AppHandle, enabled: bool) -> Result<ShijimaStatus, String> {
    {
        let db = app.state::<crate::db::DbState>();
        crate::db::set_setting(&db.lock(), "shimeji_enabled", if enabled { "1" } else { "0" })?;
    }
    if enabled {
        if crate::native::desktop_active() {
            start(&app);
        }
    } else {
        stop();
    }
    Ok(ShijimaStatus { enabled, running: enabled && crate::native::desktop_active(), mascots: vec!["Momo".into()] })
}

/// What Momo keeps between runs, his choice of clothes with it.
fn soul_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("MomoPet").join("soul.json"))
}

fn soul() -> Option<serde_json::Map<String, serde_json::Value>> {
    serde_json::from_str(&std::fs::read_to_string(soul_path()?).ok()?).ok()
}

/// Whether he wears his Christmas clothes: as chosen (here or in his own menu), else for the holidays.
pub fn dressed() -> bool {
    soul().and_then(|s| s.get("clothes")?.as_bool()).unwrap_or_else(crate::native_desk::snow::by_default)
}

pub fn dress(on: bool) {
    if running_now() {
        crate::momo_link::send_json(serde_json::json!({ "event": "clothes", "on": on }));
        return;
    }
    // he isn't there: he finds it when he comes out
    if let (Some(p), Some(mut s)) = (soul_path(), soul()) {
        s.insert("clothes".into(), on.into());
        if let Ok(t) = serde_json::to_string_pretty(&s) {
            let _ = std::fs::write(p, t);
        }
    }
}

/// Lets Momo out (with desktop mode, when he's switched on).
pub fn start(app: &AppHandle) {
    if !enabled(app) || running_now() {
        return;
    }
    let Some(exe) = exe_path(app) else {
        eprintln!("[pet] {EXE} not found");
        return;
    };
    let mut cmd = std::process::Command::new(&exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // his own process, not tied to ours
        cmd.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    }
    let _ = cmd.spawn();
    forget_running();
}

/// Puts Momo away: asks him to leave, and closes his app if he doesn't.
pub fn stop() {
    crate::momo_link::send("quit");
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(1500));
        if running_now() {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("taskkill").args(["/IM", EXE, "/F"]).creation_flags(0x0800_0000).output();
            }
        }
    });
}
