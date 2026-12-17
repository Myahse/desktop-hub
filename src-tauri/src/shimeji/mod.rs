//! Our own Shijima: desktop mascots in the Shimeji format (actions.xml + behaviors.xml +
//! images), running inside the app while desktop mode is on. Momo comes built in;
//! any Shimeji-ee / Shijima-Qt mascot folder can be added.
//!
//! - `conf`: reads a mascot's config and images
//! - `expr`: the little JavaScript expressions the configs use
//! - `sim`:  behaviours and actions, tick by tick
//! - `win`:  one see-through window per mascot, input, the 25-ticks-a-second loop

mod conf;
mod expr;
mod rig;
mod sim;
#[cfg(windows)]
mod win;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tauri::{AppHandle, Manager};

static RUNNING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);

/// Momo's mascot, built into the app (copied out to the mascots folder on first run).
const MOMO: &[(&str, &[u8])] = include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/shimeji/momo_pack.rs.in"));

/// Where mascots live: <app data>/shimeji/<name>/ (images + conf/).
pub fn mascots_dir(app: &AppHandle) -> Option<PathBuf> {
    let d = app.path().app_data_dir().ok()?.join("shimeji");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn install_momo(app: &AppHandle) {
    let Some(root) = mascots_dir(app) else { return };
    let dir = root.join("Momo");
    // keep the copy in step with the built-in Momo (his personality and pictures)
    for (name, bytes) in MOMO {
        let p = dir.join(name);
        if std::fs::read(&p).is_ok_and(|have| have.as_slice() == *bytes) {
            continue;
        }
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, bytes);
    }
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    let db = app.try_state::<crate::db::DbState>()?;
    let conn = db.lock();
    crate::db::get_setting(&conn, key).ok()
}

/// Mascots switched on: the ones chosen in "shimeji_mascots", or else every mascot folder
/// in the mascots folder (so dropping a Shimeji-ee mascot in there is enough).
pub fn chosen(app: &AppHandle) -> Vec<String> {
    if let Some(list) = setting(app, "shimeji_mascots") {
        let picked: Vec<String> = list.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        if !picked.is_empty() {
            return picked;
        }
    }
    let mut all: Vec<String> = mascots_dir(app)
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                // a mascot folder has its config
                .filter(|e| e.path().join("conf").join("actions.xml").is_file() || e.path().join("actions.xml").is_file())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    all.sort();
    if all.is_empty() {
        all.push("Momo".into());
    }
    all
}

/// Off until you switch the mascots on (from the Shijima widget).
fn enabled(app: &AppHandle) -> bool {
    setting(app, "shimeji_enabled").map(|v| v == "1").unwrap_or(false)
}

#[derive(serde::Serialize)]
pub struct ShijimaStatus {
    pub enabled: bool,
    pub running: bool,
    pub mascots: Vec<String>,
}

#[tauri::command]
pub fn shijima_status(app: AppHandle) -> ShijimaStatus {
    ShijimaStatus { enabled: enabled(&app), running: is_running(), mascots: chosen(&app) }
}

/// The Shijima widget's switch: saves the choice and starts or puts away the mascots.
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
    // starting runs on its own thread: report what was asked for
    Ok(ShijimaStatus { enabled, running: enabled && crate::native::desktop_active(), mascots: chosen(&app) })
}

/// Starts the mascots (with desktop mode).
pub fn start(app: &AppHandle) {
    #[cfg(windows)]
    {
        if !enabled(app) || RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        install_momo(app);
        let app = app.clone();
        let spawned = std::thread::Builder::new().name("shimeji".into()).spawn(move || {
            THREAD.store(unsafe { windows::Win32::System::Threading::GetCurrentThreadId() }, Ordering::SeqCst);
            if let Err(e) = win::run(app) {
                eprintln!("[shimeji] {e}");
            }
            THREAD.store(0, Ordering::SeqCst);
            RUNNING.store(false, Ordering::SeqCst);
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// Puts every mascot away.
pub fn stop() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        let t = THREAD.load(Ordering::SeqCst);
        if t != 0 {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn is_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}
