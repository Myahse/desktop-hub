//! For game developers: builds watched (Unreal, Unity, MSBuild, cargo) with the island saying
//! when they finish or fail, a git chip for your project, and playtest sessions with
//! timestamped notes saved as a file.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

fn get(app: &AppHandle, k: &str) -> Option<String> {
    app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), k).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn mmss(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

// ——— builds ———

/// What's building now (tool, since) and how the last one ended (text, when).
static BUILD: Mutex<(Option<(&'static str, Instant)>, Option<(String, Instant)>)> = Mutex::new((None, None));

/// Processes that mean a build is running, and what to call it.
const BUILDERS: [(&str, &str); 5] = [
    ("unrealbuildtool.exe", "Unreal"),
    ("shadercompileworker.exe", "Unreal shaders"),
    ("msbuild.exe", "MSBuild"),
    ("cargo.exe", "cargo"),
    ("godot_console", "Godot export"),
];

#[cfg(windows)]
fn running_builder() -> Option<&'static str> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = None;
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]).to_lowercase();
                if let Some((_, name)) = BUILDERS.iter().find(|(p, _)| n.starts_with(p)) {
                    found = Some(*name);
                    break;
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
fn running_builder() -> Option<&'static str> {
    None
}

/// "Building Unreal 1:23" while it runs, then "✓ Unity 42s" / "✕ Unity" for a while.
pub fn build_chip() -> Option<String> {
    let b = BUILD.lock().ok()?;
    if let Some((tool, at)) = b.0 {
        return Some(format!("Building {tool} {}", mmss(at.elapsed())));
    }
    b.1.as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(30 * 60)).map(|(t, _)| t.clone())
}

/// Unity's editor log: new lines since the last look.
fn unity_log() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Unity\Editor\Editor.log"))
}

pub fn start_build_watch() {
    std::thread::Builder::new()
        .name("build-watch".into())
        .spawn(|| {
            let mut unity_pos: u64 = unity_log().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
            loop {
                std::thread::sleep(Duration::from_secs(3));
                // a build tool starts or stops
                let now = running_builder();
                let mut b = BUILD.lock().unwrap_or_else(|e| e.into_inner());
                match (b.0, now) {
                    (None, Some(tool)) => b.0 = Some((tool, Instant::now())),
                    (Some((tool, at)), None) => {
                        b.0 = None;
                        let took = at.elapsed();
                        // short ones (a quick check) aren't worth a word
                        if took > Duration::from_secs(20) {
                            b.1 = Some((format!("✓ {tool} {}", mmss(took)), Instant::now()));
                            crate::native_bar::notch_toast("Build finished", &format!("{tool} · {}", mmss(took)), "check");
                        }
                    }
                    _ => {}
                }
                drop(b);
                // Unity: its log says how a build ended, and the first error
                let Some(log) = unity_log() else { continue };
                let len = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
                if len < unity_pos {
                    unity_pos = 0;
                }
                if len > unity_pos {
                    use std::io::{Read, Seek, SeekFrom};
                    if let Ok(mut f) = std::fs::File::open(&log) {
                        let _ = f.seek(SeekFrom::Start(unity_pos));
                        let mut buf = String::new();
                        let _ = f.take(2_000_000).read_to_string(&mut buf);
                        let first_error = buf.lines().find(|l| l.contains("error CS") || l.contains("Error building")).map(|l| l.chars().take(90).collect::<String>());
                        for line in buf.lines() {
                            if let Some(rest) = line.split("Build completed with a result of '").nth(1) {
                                let ok = rest.starts_with("Succeeded");
                                let secs = rest.split(" in ").nth(1).and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                                let took = mmss(Duration::from_secs_f32(secs));
                                if let Ok(mut b) = BUILD.lock() {
                                    b.1 = Some((format!("{} Unity {took}", if ok { "✓" } else { "✕" }), Instant::now()));
                                }
                                if ok {
                                    crate::native_bar::notch_toast("Unity build succeeded", &took, "check");
                                } else {
                                    crate::native_bar::notch_toast("Unity build failed", first_error.as_deref().unwrap_or("Open the Console for details"), "close");
                                }
                            }
                        }
                    }
                    unity_pos = len;
                }
            }
        })
        .ok();
}

// ——— git ———

static GIT: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
/// The project folder for the git chip (Hub → Settings → Game dev).
static PROJECT: Mutex<Option<String>> = Mutex::new(None);

pub fn set_project(dir: &str) {
    if let Ok(mut p) = PROJECT.lock() {
        *p = Some(dir.trim().to_string()).filter(|d| !d.is_empty());
    }
    forget_git();
}

pub fn project() -> Option<String> {
    PROJECT.lock().ok().and_then(|p| p.clone())
}

/// Loads the project folder and starts watching builds.
pub fn start(app: &AppHandle) {
    if let Some(d) = get(app, "dev_project") {
        set_project(&d);
    }
    start_build_watch();
}

/// "main · 3 changed · 2↑" for the project folder (Hub → Settings → Game dev), read every 20 s.
pub fn git_chip() -> Option<String> {
    let dir = project()?;
    let (have, stale) = match GIT.lock().ok().and_then(|g| g.clone()) {
        Some((at, v)) => (v, at.elapsed() > Duration::from_secs(20)),
        None => (None, true),
    };
    if stale {
        if let Ok(mut g) = GIT.lock() {
            *g = Some((Instant::now(), have.clone()));
        }
        std::thread::spawn(move || {
            let out = hidden(std::process::Command::new("git").args(["-C", &dir, "status", "--porcelain=v2", "--branch"])).output().ok();
            let text = out.filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).to_string());
            let v = text.map(|t| {
                let mut branch = "?".to_string();
                let (mut ahead, mut behind, mut changed) = (0, 0, 0);
                for l in t.lines() {
                    if let Some(b) = l.strip_prefix("# branch.head ") {
                        branch = b.to_string();
                    } else if let Some(ab) = l.strip_prefix("# branch.ab ") {
                        let mut it = ab.split_whitespace();
                        ahead = it.next().and_then(|a| a.trim_start_matches('+').parse().ok()).unwrap_or(0);
                        behind = it.next().and_then(|b| b.trim_start_matches('-').parse().ok()).unwrap_or(0);
                    } else if !l.starts_with('#') && !l.is_empty() {
                        changed += 1;
                    }
                }
                let mut s = branch;
                if changed > 0 {
                    s.push_str(&format!(" · {changed} changed"));
                }
                if ahead > 0 {
                    s.push_str(&format!(" · {ahead}↑"));
                }
                if behind > 0 {
                    s.push_str(&format!(" · {behind}↓"));
                }
                if changed == 0 && ahead == 0 && behind == 0 {
                    s.push_str(" · clean");
                }
                s
            });
            if let Ok(mut g) = GIT.lock() {
                *g = Some((Instant::now(), v));
            }
        });
    }
    have
}

pub fn forget_git() {
    if let Ok(mut g) = GIT.lock() {
        *g = None;
    }
}

// ——— playtests ———

static PLAYTEST: Mutex<Option<(Instant, PathBuf, Vec<String>)>> = Mutex::new(None);

pub fn playtest() -> Option<(Duration, Vec<String>)> {
    PLAYTEST.lock().ok()?.as_ref().map(|(at, _, n)| (at.elapsed(), n.clone()))
}

/// Starts a playtest (a timer and a notes file), or ends the one running.
pub fn playtest_toggle() {
    let mut p = PLAYTEST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, file, notes)) = p.take() {
        let line = format!("\nEnded after {} · {} note{}\n", mmss(at.elapsed()), notes.len(), if notes.len() == 1 { "" } else { "s" });
        let _ = std::fs::OpenOptions::new().append(true).open(&file).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        crate::native_bar::notch_toast("Playtest saved", &format!("{} · {} notes", mmss(at.elapsed()), notes.len()), "note");
        let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", file.display())).spawn();
        return;
    }
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else { return };
    let dir = home.join(r"Documents\Desktop Hub\Playtests");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("Playtest {}.md", chrono::Local::now().format("%Y-%m-%d %H%M")));
    let _ = std::fs::write(&file, format!("# Playtest · {}\n\n", chrono::Local::now().format("%A %d %B %Y, %H:%M")));
    *p = Some((Instant::now(), file, Vec::new()));
    crate::native_bar::notch_toast("Playtest started", "Add notes: \"pt your note\" in Spotlight, or the Playtest widget", "note");
}

/// A timestamped note in the running playtest (one starts if none is running).
pub fn playtest_note(text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    if playtest().is_none() {
        playtest_toggle();
    }
    let mut p = PLAYTEST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, file, notes)) = p.as_mut() {
        let line = format!("- [{}] {text}", mmss(at.elapsed()));
        let _ = std::fs::OpenOptions::new().append(true).open(&*file).and_then(|mut f| std::io::Write::write_all(&mut f, format!("{line}\n").as_bytes()));
        notes.push(line);
        crate::native_bar::notch_toast("Playtest note", text, "note");
    }
}

