//! "Give Momo a brain": the one-click setup for people who just downloaded him.
//!
//! 1. Ollama (the free app his brain runs in) answering? Good. Installed but stopped? Start
//!    it. Not there? Open its download page, then wait: once it's installed he carries on.
//! 2. Pick a model the PC can run (by its memory) and download it through Ollama, showing
//!    the progress in his bubble.
//!
//! Nothing starts without being asked: he offers in the chat ("yes") or from his menu.

use crate::brain;
use crate::ollama;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static RUNNING: AtomicBool = AtomicBool::new(false);
/// He offered the setup in the chat: a "yes" starts it.
pub static OFFERED: AtomicBool = AtomicBool::new(false);

/// The model for this PC: (name, about how big) by its memory.
pub fn model_for_pc() -> (&'static str, &'static str) {
    if let Ok(m) = std::env::var("MOMO_SETUP_MODEL") {
        // testing: a fixed model
        return (Box::leak(m.into_boxed_str()), "?");
    }
    let gb = ram_gb();
    if gb >= 15.0 {
        ("qwen3:8b", "5 GB")
    } else if gb >= 7.5 {
        ("qwen3:4b", "2.5 GB")
    } else {
        ("qwen3:1.7b", "1.4 GB")
    }
}

#[cfg(windows)]
fn ram_gb() -> f64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() {
            return m.ullTotalPhys as f64 / 1_073_741_824.0;
        }
    }
    8.0
}

#[cfg(not(windows))]
fn ram_gb() -> f64 {
    8.0
}

/// What he says when someone chats and he has no brain yet: the offer.
pub fn offer() -> String {
    OFFERED.store(true, Ordering::SeqCst);
    let (_, size) = model_for_pc();
    format!(
        "I don't have a brain yet! I can set one up myself: it's free, runs only on this PC, and is a one-time download of about {size}. Shall I? Type yes."
    )
}

/// The user said yes (or picked it from the menu): set the brain up on a worker.
pub fn start() {
    OFFERED.store(false, Ordering::SeqCst);
    if RUNNING.swap(true, Ordering::SeqCst) {
        brain::say_setup("I'm already on it! \u{1F43E}");
        return;
    }
    std::thread::spawn(|| {
        run();
        brain::setup_hint("");
        RUNNING.store(false, Ordering::SeqCst);
    });
}

fn run() {
    // 1. the engine his brain runs in (Ollama, kept out of sight)
    if ollama::models().is_err() {
        if installed_ollama().is_none() {
            brain::say_setup("Getting my brain ready: a free, one-time install that stays on this PC. You can keep working; I'll tell you when I can think.");
            if let Err(e) = install_engine() {
                brain::say_setup(&format!("I couldn't get my brain ready ({e}). Check the internet, then right-click me \u{2192} Give Momo a brain\u{2026}"));
                return;
            }
        }
        brain::setup_hint("waking up my brain\u{2026}");
        if !wake() {
            brain::say_setup("My brain didn't wake up. Right-click me \u{2192} Give Momo a brain\u{2026} to try again.");
            return;
        }
    }

    // 2. the model
    let (model, size) = model_for_pc();
    let have = ollama::models().unwrap_or_default();
    if std::env::var("MOMO_SETUP_MODEL").is_err() {
        if let Some(m) = have.iter().find(|m| m.starts_with("qwen3") || m.starts_with("gemma3") || m.starts_with("llama3")) {
            brain::say_setup(&format!("I already have a brain ({m})! Say hi \u{1F43E}"));
            return;
        }
    }
    brain::say_setup(&format!("Downloading my brain ({model}, about {size}). You can keep working; I'll say when I'm ready."));
    let mut last_hint = Instant::now() - Duration::from_secs(5);
    // a dropped connection is common on long downloads: try again (Ollama keeps what it has)
    let mut r = Err(String::new());
    for attempt in 0..4 {
        if attempt > 0 {
            brain::setup_hint(&format!("the connection dropped, trying again ({attempt}/3)\u{2026}"));
            std::thread::sleep(Duration::from_secs(6));
        }
        r = ollama::pull(model, |done, total, status| {
            if last_hint.elapsed() < Duration::from_millis(700) {
                return;
            }
            last_hint = Instant::now();
            let hint = if total > 0 {
                let gb = |b: u64| b as f64 / 1_073_741_824.0;
                format!("downloading my brain\u{2026} {}% ({:.1} of {:.1} GB)", done * 100 / total, gb(done), gb(total))
            } else {
                format!("{status}\u{2026}")
            };
            brain::setup_hint(&hint);
        });
        if r.is_ok() || !network_error(r.as_ref().err().map(String::as_str).unwrap_or("")) {
            break;
        }
    }
    match r {
        Ok(()) => {
            brain::store().model = Some(model.to_string());
            brain::store().save();
            brain::say_setup("I have a brain now! Talk to me, ask me to remember things or remind you. \u{1F43E}");
            brain::island("Momo", "I have a brain now! Click me to chat.", "momo");
        }
        Err(e) if network_error(&e) => brain::say_setup(
            "I couldn't reach the internet to download my brain. Check the connection, then right-click me \u{2192} Give Momo a brain\u{2026}; it picks up where it left off.",
        ),
        Err(e) if e.contains("space") => brain::say_setup("There isn't enough free disk space for my brain. Free a few GB, then right-click me \u{2192} Give Momo a brain\u{2026}"),
        Err(_) => brain::say_setup("Something went wrong downloading my brain. Right-click me \u{2192} Give Momo a brain\u{2026} to try again; it picks up where it left off."),
    }
}

/// The download failed for a network reason (worth trying again).
fn network_error(e: &str) -> bool {
    let l = e.to_lowercase();
    ["tcp", "connection", "dial", "timeout", "timed out", "eof", "reset", "network", "closed early", "lookup"].iter().any(|w| l.contains(w))
}

/// Downloads the engine's installer (hidden, with progress in his bubble) and installs it
/// silently, without its own window, tray icon or start-up entry.
fn install_engine() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    const URL: &str = "https://ollama.com/download/OllamaSetup.exe";
    let dir = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).ok_or("no app folder")?.join("MomoPet");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("brain-setup.exe");
    // its size, for the progress
    let head = std::process::Command::new("curl.exe").args(["-sIL", URL]).creation_flags(NO_WINDOW).output().map_err(|_| "no curl")?;
    let total: u64 = String::from_utf8_lossy(&head.stdout)
        .lines()
        .filter_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
        .last()
        .unwrap_or(0);
    let mut dl = std::process::Command::new("curl.exe")
        .args(["-sL", "--retry", "3", "-C", "-", "-o"])
        .arg(&file)
        .arg(URL)
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|_| "no curl")?;
    loop {
        if let Some(st) = dl.try_wait().map_err(|e| e.to_string())? {
            if !st.success() {
                return Err("the download stopped".into());
            }
            break;
        }
        let got = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        let gb = |b: u64| b as f64 / 1_073_741_824.0;
        brain::setup_hint(&if total > 0 {
            format!("getting my brain ready\u{2026} {}% ({:.1} of {:.1} GB)", got * 100 / total, gb(got), gb(total))
        } else {
            format!("getting my brain ready\u{2026} {:.1} GB", gb(got))
        });
        std::thread::sleep(Duration::from_millis(700));
    }
    brain::setup_hint("installing my brain\u{2026}");
    let ok = std::process::Command::new(&file)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"])
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&file);
    if !ok {
        return Err("the install didn't finish".into());
    }
    // it opens its own tray app and starts with Windows: Momo runs it himself, hidden
    let _ = std::process::Command::new("taskkill").args(["/F", "/IM", "ollama app.exe"]).creation_flags(NO_WINDOW).status();
    if let Some(startup) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) {
        let _ = std::fs::remove_file(startup.join(r"Microsoft\Windows\Start Menu\Programs\Startup\Ollama.lnk"));
    }
    Ok(())
}

/// The engine is installed but asleep: start it hidden and wait for it (up to 30 s).
pub fn wake() -> bool {
    if ollama::models().is_ok() {
        return true;
    }
    let Some(exe) = installed_ollama() else { return false };
    start_ollama(&exe);
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(500));
        if ollama::models().is_ok() {
            return true;
        }
    }
    false
}

/// Whether the engine is on this PC.
pub fn installed() -> bool {
    installed_ollama().is_some()
}

/// Where Ollama is installed, if it is.
fn installed_ollama() -> Option<std::path::PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)?;
    let dir = local.join("Programs").join("Ollama");
    // the engine itself (started hidden), not its tray app
    Some(dir.join("ollama.exe")).filter(|p| p.exists())
}

fn start_ollama(exe: &std::path::Path) {
    let mut cmd = std::process::Command::new(exe);
    if exe.file_name().is_some_and(|n| n == "ollama.exe") {
        cmd.arg("serve");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_0008); // CREATE_NO_WINDOW | DETACHED_PROCESS
    }
    let _ = cmd.spawn();
}

/// "yes" after the offer.
pub fn is_yes(text: &str) -> bool {
    let l = text.trim().to_lowercase();
    let l = l.trim_matches(|c: char| !c.is_alphanumeric());
    matches!(l, "yes" | "y" | "ok" | "okay" | "sure" | "go" | "yes please" | "do it" | "oui" | "ouais" | "d'accord" | "vas-y" | "si" | "sí" | "ja" | "نعم")
}
