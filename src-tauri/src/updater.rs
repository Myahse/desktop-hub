//! Keeps Desktop Hub up to date from its GitHub releases (github.com/Myahse/desktop-hub).
//!
//! About a minute after start, then every 6 hours, it reads the latest release. When it is
//! newer than this build and has the Windows installer (`…_x64-setup.exe`), the island shows
//! "Update ready"; clicking it downloads that installer, starts it, and closes Desktop Hub
//! (the Windows shell is put back first) so the installer can replace the files.
//! The tray menu's "Check for updates" checks right away and always answers.
//!
//! Only the public release list is read; nothing about you is sent.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::AppHandle;

const LATEST: &str = "https://api.github.com/repos/Myahse/desktop-hub/releases/latest";
const EVERY: Duration = Duration::from_secs(6 * 3600);

static APP: OnceLock<AppHandle> = OnceLock::new();
/// a newer release: (version, installer url)
static READY: Mutex<Option<(String, String)>> = Mutex::new(None);
static INSTALLING: AtomicBool = AtomicBool::new(false);

/// this build's version
pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// "v0.2.10" -> [0, 2, 10]
fn parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

fn newer(theirs: &str, ours: &str) -> bool {
    parts(theirs) > parts(ours)
}

fn client(timeout: Duration) -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("Desktop-Hub/", env!("CARGO_PKG_VERSION")))
        .timeout(timeout)
        .build()
        .ok()
}

/// The latest release, if it is newer than this build: (version, installer url).
fn check() -> Result<Option<(String, String)>, String> {
    let c = client(Duration::from_secs(20)).ok_or("no network client")?;
    let r = c.get(LATEST).header("Accept", "application/vnd.github+json").send().map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let v: serde_json::Value = serde_json::from_str(&r.text().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    if tag.is_empty() || v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) || !newer(&tag, current()) {
        return Ok(None);
    }
    let url = v["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a["name"].as_str()?, a["browser_download_url"].as_str()?)))
        .find(|(n, _)| n.to_ascii_lowercase().ends_with("x64-setup.exe"))
        .map(|(_, u)| u.to_string());
    Ok(url.map(|u| (tag.trim_start_matches(['v', 'V']).to_string(), u)))
}

fn announce(version: &str) {
    #[cfg(windows)]
    crate::native_bar::notch_toast_action("Update ready", &format!("Desktop Hub {version} \u{00B7} click to install"), "download", "update");
}

fn run_check(always_answer: bool) {
    match check() {
        Ok(Some((v, url))) => {
            *READY.lock().unwrap_or_else(|e| e.into_inner()) = Some((v.clone(), url));
            announce(&v);
        }
        Ok(None) if always_answer => {
            #[cfg(windows)]
            crate::native_bar::notch_toast("You're up to date", &format!("Desktop Hub {}", current()), "check");
        }
        Err(e) if always_answer => {
            #[cfg(windows)]
            crate::native_bar::notch_toast("Couldn't check for updates", &e.chars().take(80).collect::<String>(), "refresh");
        }
        _ => {}
    }
}

/// Starts the background checks (once).
pub fn start(app: AppHandle) {
    if APP.set(app).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("updater".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(70));
        loop {
            if !INSTALLING.load(Ordering::SeqCst) {
                run_check(false);
            }
            // an update waiting: say so again every 20 minutes until it's installed
            // (a notice is easy to miss); otherwise look again in 6 hours
            let waiting = READY.lock().map(|r| r.is_some()).unwrap_or(false);
            if waiting {
                let mut slept = Duration::ZERO;
                while slept < EVERY && !INSTALLING.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_secs(20 * 60));
                    slept += Duration::from_secs(20 * 60);
                    if let Some((v, _)) = READY.lock().ok().and_then(|r| r.clone()) {
                        if !INSTALLING.load(Ordering::SeqCst) {
                            announce(&v);
                        }
                    }
                }
            } else {
                std::thread::sleep(EVERY);
            }
        }
    });
}

/// Tray > Check for updates.
pub fn check_now() {
    std::thread::spawn(|| run_check(true));
}

/// The island's "Update ready" was clicked: download, start the installer, close Desktop Hub.
pub fn install() {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let ready = READY.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let result = (|| -> Result<(), String> {
            let (version, url) = match ready {
                Some(r) => r,
                None => check()?.ok_or("already up to date")?,
            };
            #[cfg(windows)]
            crate::native_bar::notch_toast("Downloading update", &format!("Desktop Hub {version}"), "download");
            let c = client(Duration::from_secs(15 * 60)).ok_or("no network client")?;
            let r = c.get(&url).send().map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("download failed ({})", r.status()));
            }
            let bytes = r.bytes().map_err(|e| e.to_string())?;
            // a real Windows program, not an error page
            if bytes.len() < 1_000_000 || !bytes.starts_with(b"MZ") {
                return Err("the download doesn't look like the installer".into());
            }
            let path = std::env::temp_dir().join(format!("Desktop-Hub_{version}_x64-setup.exe"));
            std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
            std::process::Command::new(&path).spawn().map_err(|e| e.to_string())?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                if let Some(app) = APP.get() {
                    crate::pin::shutdown_desktop_layer(app);
                    app.exit(0);
                }
            }
            Err(e) => {
                INSTALLING.store(false, Ordering::SeqCst);
                #[cfg(windows)]
                crate::native_bar::notch_toast("Update didn't install", &e.chars().take(80).collect::<String>(), "refresh");
            }
        }
    });
}
