use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn init(data_dir: &Path) {
    let path = data_dir.join("boot.log");
    let _ = std::fs::write(
        &path,
        format!("--- boot pid={} ---\n", std::process::id()),
    );
    if let Ok(mut guard) = LOG_PATH.lock() {
        *guard = Some(path);
    }
}

/// Writes down where a crash happens (crash.log: the place in the code, nothing of yours).
pub fn watch_crashes(data_dir: &Path) {
    let path = data_dir.join("crash.log");
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 64_000) {
            let _ = std::fs::remove_file(&path);
        }
        if let (Ok(mut f), Some(at)) = (OpenOptions::new().create(true).append(true).open(&path), info.location()) {
            let thread = std::thread::current();
            let _ = writeln!(f, "{} {} {}:{}:{} [{}]", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"), at.file(), at.line(), at.column(), thread.name().unwrap_or("-"));
        }
        before(info);
    }));
}

pub fn step(msg: &str) {
    if let Ok(guard) = LOG_PATH.lock() {
        if let Some(path) = guard.as_ref() {
            if let Ok(mut file) = OpenOptions::new().append(true).open(path) {
                let _ = writeln!(file, "{msg}");
            }
        }
    }
}
