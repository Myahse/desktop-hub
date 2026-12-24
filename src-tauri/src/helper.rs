//! Reads things in a short helper run of this program, when reading them leaves a mark.
//!
//! To give one icon, Windows loads its whole list of large icons (and other apps' shell
//! add-ons) into the program that asks, and never lets go. NVIDIA's library, which tells the
//! graphics card's load, stays loaded for good too (20 MB). The helper takes that on itself,
//! hands over the small answer, and leaves after a few seconds without a question. If it
//! can't run, the icons are read here, as before.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const ARG: &str = "--read-for-hub";
/// Without a question for this long, the helper leaves.
const REST: Duration = Duration::from_secs(6);
/// An answer that takes longer (an icon on an unplugged network drive…) is given up.
const PATIENCE: Duration = Duration::from_secs(6);

/// What to read: ("gpu", or which icon reader; path or kind of file; size).
type Question = (String, String, i32);

struct Helper {
    child: Child,
    ask: ChildStdin,
    answers: Receiver<String>,
    used: Instant,
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One for the icons, one for the graphics card (read all the time while it shows, so it would
/// keep the first one from leaving).
static HELPERS: [Mutex<Option<Helper>>; 2] = [const { Mutex::new(None) }; 2];
/// This is the helper itself.
static HERE: AtomicBool = AtomicBool::new(false);

/// `desktop-hub.exe --read-icons`: answers one question per line until its input closes.
pub fn try_cli() -> bool {
    if !std::env::args().any(|a| a == ARG) {
        return false;
    }
    HERE.store(true, Ordering::SeqCst);
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let icon = serde_json::from_str::<Question>(&line).ok().and_then(|(what, path, size)| match what.as_str() {
            "file" => crate::taskbar_apps::file_icon_data_uri_sized(&path, size),
            "gpu" => crate::sysmon::nvidia_here().and_then(|n| serde_json::to_string(&n).ok()),
            "type" => crate::taskbar_apps::file_type_icon_data_uri(&path, size),
            "store" => crate::desktop_icons::store_app_icon(&path, size),
            kind => crate::desktop_icons::read_icon(&path, kind.strip_prefix("desktop:").filter(|k| !k.is_empty())),
        });
        if writeln!(out, "{}", serde_json::to_string(&icon).unwrap_or_else(|_| "null".into())).and_then(|_| out.flush()).is_err() {
            break;
        }
    }
    true
}

fn start(which: usize) -> Option<Helper> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // (a test build is another program)
    if cfg!(test) {
        return None;
    }
    let mut child = Command::new(std::env::current_exe().ok()?).arg(ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().ok()?;
    let (ask, out) = (child.stdin.take()?, child.stdout.take()?);
    let (tx, answers) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    // sends it away when nobody asks any more
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(2));
        let Ok(mut h) = HELPERS[which].lock() else { return };
        if h.as_ref().is_none_or(|h| h.used.elapsed() > REST) {
            *h = None;
            return;
        }
    });
    Some(Helper { child, ask, answers, used: Instant::now() })
}

/// Questions that had no answer, and when: the taskbar asks for its icons at every refresh, and
/// an app without one would keep the helper here for good.
static NONE: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
const ASK_AGAIN: Duration = Duration::from_secs(300);

/// The answer as the helper reads it. None: no helper, read it here.
pub fn ask(what: &str, path: &str, size: i32) -> Option<Option<String>> {
    if HERE.load(Ordering::SeqCst) {
        return None;
    }
    let which = usize::from(what == "gpu");
    let question = serde_json::to_string(&(what, path, size)).ok()?;
    if which == 0 {
        let mut none = NONE.lock().ok()?;
        none.retain(|(_, at)| at.elapsed() < ASK_AGAIN);
        if none.iter().any(|(q, _)| *q == question) {
            return Some(None);
        }
    }
    let answer = put(which, &question);
    if which == 0 && answer == Some(None) {
        if let Ok(mut none) = NONE.lock() {
            none.push((question, Instant::now()));
        }
    }
    answer
}

fn put(which: usize, question: &str) -> Option<Option<String>> {
    let mut slot = HELPERS[which].lock().ok()?;
    if slot.is_none() {
        *slot = start(which);
    }
    let h = slot.as_mut()?;
    if writeln!(h.ask, "{question}").and_then(|_| h.ask.flush()).is_err() {
        *slot = None;
        return None;
    }
    match h.answers.recv_timeout(PATIENCE) {
        Ok(line) => {
            h.used = Instant::now();
            Some(serde_json::from_str(&line).ok().flatten())
        }
        // it could not run: read here
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            *slot = None;
            None
        }
        // stuck: a new one for the next question
        Err(_) => {
            *slot = None;
            Some(None)
        }
    }
}
