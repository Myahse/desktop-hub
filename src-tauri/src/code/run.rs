//! Runs the learner's Python: a hidden program of its own, in an empty folder of its own, that
//! may take only so much time and memory and is gone, with all it started, when it ends or you
//! press Stop.

use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::*;

const NO_WINDOW: u32 = 0x0800_0000;
/// What it may show, and how long it may work (waiting for you doesn't count).
const MOST: usize = 20_000;
const LONG: Duration = Duration::from_secs(10);
const MEMORY: usize = 512 << 20;
/// Between your program and the lines that try it.
const HERE: &str = "\u{1}";

/// What went wrong, as Python says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Oops {
    pub kind: String,
    pub msg: String,
    pub line: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Done,
    Error(Oops),
    /// it never came to an end
    Slow,
    /// it wrote and wrote
    Much,
    Stopped,
    /// Python itself went away, or couldn't start
    Gone,
}

#[derive(Clone, Default)]
pub struct Seen {
    pub out: String,
    /// It waits for something typed.
    pub asks: bool,
    pub end: Option<End>,
}

/// Just before a line runs: what is in the boxes.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// From 1; 0 is the end of the program.
    pub line: usize,
    /// The function it is in ("": in none).
    pub inside: String,
    pub boxes: Vec<(String, String)>,
}

struct Job(HANDLE);
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    fn new() -> Option<Self> {
        unsafe {
            let job = Job(CreateJobObjectW(None, None).ok()?);
            let mut l = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_JOB_MEMORY;
            l.BasicLimitInformation.ActiveProcessLimit = 6;
            l.JobMemoryLimit = MEMORY;
            SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, &l as *const _ as _, std::mem::size_of_val(&l) as u32).ok()?;
            Some(job)
        }
    }

    fn end(&self) {
        unsafe {
            let _ = TerminateJobObject(self.0, 1);
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// A folder for one run, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Option<Self> {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("desktop-hub-code-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir(&d).ok()?;
        Some(Folder(d))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A program that runs.
pub struct Live {
    seen: Arc<Mutex<Seen>>,
    stops: Arc<Mutex<Vec<Stop>>>,
    typed: Option<ChildStdin>,
    stop: Arc<AtomicBool>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The whole program: yours, and the lines that try it.
fn whole(code: &str, tries: &str) -> String {
    if tries.is_empty() { code.into() } else { format!("{}\nprint({HERE:?}, end=\"\"){tries}", code.trim_end()).replace("\\u{1}", "\\x01") }
}

/// The part of the output after your own lines (all of it when nothing was tried).
fn tried(out: &str) -> &str {
    out.split_once(HERE).map_or(out, |x| x.1)
}

impl Live {
    /// Starts it; `wake` is called each time there is something new to see.
    pub fn start(python: &Path, code: &str, tries: &str, check: bool, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let folder = Folder::new()?;
        let (helper, program) = (folder.0.join("helper.py"), folder.0.join("program.py"));
        std::fs::write(&helper, include_str!("helper.py")).ok()?;
        std::fs::write(&program, whole(code, tries)).ok()?;
        let job = Job::new()?;
        let mut child = Command::new(python)
            .args(["-I", "-u", "-B", "-X", "utf8"])
            .arg(&helper)
            .arg(&program)
            .arg(if check { "check" } else { "run" })
            .current_dir(&folder.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(NO_WINDOW)
            .spawn()
            .ok()?;
        if unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) }.is_err() {
            // never without its limits
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        let live = Live { seen: Arc::default(), stops: Arc::default(), typed: child.stdin.take(), stop: Arc::default() };
        let (seen, stops, stop) = (live.seen.clone(), live.stops.clone(), live.stop.clone());
        std::thread::spawn(move || {
            let end = watch(&mut child, &job, &seen, &stops, &stop, Arc::new(wake));
            // (its folder goes first: once it is over, nothing of it is left)
            let _ = child.wait();
            drop((job, folder));
            let (s, wake) = end;
            lock(&seen).asks = false;
            lock(&seen).end = Some(s);
            wake();
        });
        Some(live)
    }

    pub fn seen(&self) -> Seen {
        let mut s = lock(&self.seen).clone();
        s.out = s.out.replace(HERE, "");
        s
    }

    /// Where it went, line by line (once it is over).
    pub fn stops(&self) -> Vec<Stop> {
        std::mem::take(&mut *lock(&self.stops))
    }

    /// What you typed when it asked.
    pub fn answer(&mut self, line: &str) {
        let mut s = lock(&self.seen);
        s.asks = false;
        s.out += &format!("{line}\n");
        drop(s);
        if let Some(t) = &mut self.typed {
            let _ = t.write_all(format!("{line}\n").as_bytes());
            let _ = t.flush();
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Follows it to its end.
fn watch<W: Fn() + Send + Sync + 'static>(child: &mut Child, job: &Job, seen: &Arc<Mutex<Seen>>, stops: &Arc<Mutex<Vec<Stop>>>, stop: &AtomicBool, wake: Arc<W>) -> (End, Arc<W>) {
    let much = Arc::new(AtomicBool::new(false));
    let reader = child.stdout.take().map(|mut out| {
        let (seen, much, wake) = (seen.clone(), much.clone(), wake.clone());
        std::thread::spawn(move || {
            let (mut buf, mut left) = ([0u8; 4096], Vec::new());
            while let Ok(n) = out.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if much.load(Ordering::Relaxed) {
                    continue;
                }
                left.extend_from_slice(&buf[..n]);
                // (a letter cut in two waits for its other half)
                let ok = match std::str::from_utf8(&left) {
                    Ok(_) => left.len(),
                    Err(e) if e.error_len().is_none() => e.valid_up_to(),
                    Err(_) => left.len(),
                };
                let s = String::from_utf8_lossy(&left[..ok]).replace('\r', "");
                left.drain(..ok);
                let mut g = lock(&seen);
                g.out += &s;
                if g.out.len() > MOST {
                    let mut at = MOST;
                    while !g.out.is_char_boundary(at) {
                        at -= 1;
                    }
                    g.out.truncate(at);
                    much.store(true, Ordering::Relaxed);
                }
                drop(g);
                wake();
            }
        })
    });
    let told: Arc<Mutex<Option<End>>> = Arc::default();
    let teller = child.stderr.take().map(|err| {
        let (seen, stops, told, wake) = (seen.clone(), stops.clone(), told.clone(), wake.clone());
        std::thread::spawn(move || {
            use std::io::BufRead;
            let mut err = std::io::BufReader::new(err);
            let mut line = Vec::new();
            while (&mut err).take(8192).read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                let s = String::from_utf8_lossy(&line).into_owned();
                line.clear();
                let v: serde_json::Value = match s.strip_prefix('\u{2}').map(|j| serde_json::from_str(j.trim())) {
                    Some(Ok(v)) => v,
                    _ => continue,
                };
                if v["asks"] == true {
                    lock(&seen).asks = true;
                    wake();
                } else if let Some(s) = v["stop"].as_array() {
                    let word = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
                    let boxes = s.get(2).and_then(|b| b.as_array()).into_iter().flatten().map(|b| (word(&b[0]), word(&b[1]))).collect();
                    let mut all = lock(&stops);
                    // (your program could write such lines itself: no more than the helper sends)
                    if all.len() < 400 {
                        all.push(Stop { line: s.first().and_then(|n| n.as_u64()).unwrap_or(0) as usize, inside: s.get(1).map(word).unwrap_or_default(), boxes });
                    }
                } else if v["done"] == true {
                    *lock(&told) = Some(End::Done);
                } else if let Some(kind) = v["kind"].as_str() {
                    *lock(&told) = Some(End::Error(Oops { kind: kind.into(), msg: v["msg"].as_str().unwrap_or("").into(), line: v["line"].as_u64().map(|n| n as usize) }));
                }
            }
        })
    });
    let (mut worked, mut last) = (Duration::ZERO, Instant::now());
    let cut = loop {
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            break None;
        }
        if stop.load(Ordering::SeqCst) {
            break Some(End::Stopped);
        }
        if much.load(Ordering::Relaxed) {
            break Some(End::Much);
        }
        if !lock(seen).asks {
            worked += last.elapsed();
        }
        last = Instant::now();
        if worked > LONG {
            break Some(End::Slow);
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    // whatever it started goes with it, and with that the pipes close
    job.end();
    let _ = reader.map(|t| t.join());
    let _ = teller.map(|t| t.join());
    let much = much.load(Ordering::Relaxed).then_some(End::Much);
    let end = cut.or(much).or_else(|| lock(&told).take()).unwrap_or(End::Gone);
    (end, wake)
}

/// Runs it to its end with these lines typed, without anybody looking.
fn quiet(python: &Path, code: &str, tries: &str, typed: &str, stop: &AtomicBool) -> (String, End) {
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = Mutex::new(tx);
    let Some(mut live) = Live::start(python, code, tries, true, move || {
        let _ = lock(&tx).send(());
    }) else {
        return (String::new(), End::Gone);
    };
    if let Some(mut t) = live.typed.take() {
        // (then nothing more: asking again is an error, not a wait)
        let _ = t.write_all(format!("{typed}\n").as_bytes());
    }
    loop {
        let _ = rx.recv_timeout(Duration::from_millis(100));
        if stop.load(Ordering::SeqCst) {
            live.stop();
        }
        let s = lock(&live.seen);
        if let Some(end) = &s.end {
            return (tried(&s.out).to_string(), end.clone());
        }
    }
}

/// What came of looking at a step.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Right,
    /// It does what was asked, without what the step is about.
    Missing(&'static str),
    /// What was typed, what it said, what it should say.
    Other { typed: &'static str, got: String, want: String },
    Broke { typed: &'static str, end: End },
    /// It couldn't be looked at.
    Unknown,
}

/// Is the step done? Runs the program and the model answer the same way and compares them.
pub fn check(python: &Path, step: &'static super::lessons::Step, code: &str, stop: &AtomicBool) -> Verdict {
    let runs: &[&'static str] = if step.typed.is_empty() { &[""] } else { step.typed };
    for &typed in runs {
        let (got, end) = quiet(python, code, step.tries, typed, stop);
        if end != End::Done {
            return if matches!(end, End::Stopped | End::Gone) { Verdict::Unknown } else { Verdict::Broke { typed, end } };
        }
        if step.free {
            if got.lines().filter(|l| !l.trim().is_empty()).count() < 2 {
                return Verdict::Other { typed, got, want: String::new() };
            }
            continue;
        }
        let (want, fine) = quiet(python, step.answer, step.tries, typed, stop);
        if fine != End::Done {
            return Verdict::Unknown;
        }
        if !super::lessons::same(&got, &want) {
            return Verdict::Other { typed, got, want };
        }
    }
    super::lessons::missing(step, code).map_or(Verdict::Right, Verdict::Missing)
}

// —— Finding Python ——

/// Version 3.8 or newer, and it really runs (Windows has a "python" that only opens the Store).
fn works(p: &Path) -> bool {
    let Ok(mut c) = Command::new(p).args(["-I", "-c", "import sys; print(sys.version_info >= (3, 8))"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn() else { return false };
    let t0 = Instant::now();
    while matches!(c.try_wait(), Ok(None)) {
        if t0.elapsed() > Duration::from_secs(8) {
            let _ = c.kill();
            let _ = c.wait();
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut s = String::new();
    c.stdout.take().is_some_and(|mut o| o.read_to_string(&mut s).is_ok()) && s.trim() == "True"
}

/// The newest installed Python, or None.
pub fn find() -> Option<PathBuf> {
    let mut all: Vec<((u32, u32), PathBuf)> = Vec::new();
    for root in [windows_registry(true), windows_registry(false)].into_iter().flatten() {
        all.push(root);
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    let path = std::env::var_os("PATH").unwrap_or_default();
    // (only from full paths: never something called python.exe in the folder we are in)
    let on_path = std::env::split_paths(&path).filter(|d| d.is_absolute()).map(|d| d.join("python.exe"));
    all.into_iter().map(|x| x.1).chain(on_path).filter(|p| p.symlink_metadata().is_ok()).find(|p| works(p))
}

/// Where Python's own installer says it is (for you, or for everybody).
fn windows_registry(user: bool) -> Vec<((u32, u32), PathBuf)> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Registry::*;
    let root = if user { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
    let mut out = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from("Software\\Python\\PythonCore"), None, KEY_READ, &mut key).is_err() {
            return out;
        }
        for i in 0..64 {
            let mut name = [0u16; 64];
            let mut n = name.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let ver = String::from_utf16_lossy(&name[..n as usize]);
            // "3.12", "3.12-32"
            let mut v = ver.split('-').next().unwrap_or("").split('.').filter_map(|x| x.parse::<u32>().ok());
            let (Some(a), Some(b)) = (v.next(), v.next()) else { continue };
            let mut dir = [0u16; 520];
            let mut size = std::mem::size_of_val(&dir) as u32;
            if RegGetValueW(key, &HSTRING::from(format!("{ver}\\InstallPath")), None, RRF_RT_REG_SZ, None, Some(dir.as_mut_ptr() as _), Some(&mut size)).is_ok() {
                let len = dir.iter().position(|c| *c == 0).unwrap_or(0);
                let p = PathBuf::from(String::from_utf16_lossy(&dir[..len]));
                if p.is_absolute() {
                    out.push(((a, b), p.join("python.exe")));
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::lessons;

    fn wait(l: &Live, f: impl Fn(&Seen) -> bool) -> Seen {
        for _ in 0..1000 {
            if f(&l.seen()) {
                return l.seen();
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        panic!("it never came: {:?}", l.seen().out);
    }

    /// Every lesson: its answer is right, and what stands there at first isn't.
    #[test]
    fn lessons_can_be_done() {
        let Some(py) = find() else { return };
        let all: Vec<_> = lessons::all().map(|x| x.1).collect();
        assert_eq!(all.len(), lessons::count());
        let ids: std::collections::HashSet<_> = all.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), all.len());
        let no = AtomicBool::new(false);
        std::thread::scope(|s| {
            for part in all.chunks(10) {
                let (py, no) = (&py, &no);
                s.spawn(move || {
                    for step in part {
                        assert_eq!(check(py, step, step.answer, no), Verdict::Right, "{}", step.id);
                        assert_ne!(check(py, step, step.start, no), Verdict::Right, "{} is done from the start", step.id);
                    }
                });
            }
        });
    }

    #[test]
    fn talks_with_you() {
        let Some(py) = find() else { return };
        let mut l = Live::start(&py, "n = input('Who? ')\nprint('Hé', n)", "", false, || {}).unwrap();
        wait(&l, |s| s.asks);
        l.answer("Zoé");
        let s = wait(&l, |s| s.end.is_some());
        assert_eq!((s.out.as_str(), s.end), ("Who? Zoé\nHé Zoé\n", Some(End::Done)));
    }

    #[test]
    fn remembers_every_line() {
        let Some(py) = find() else { return };
        let go = |code: &str| {
            let l = Live::start(&py, code, "", false, || {}).unwrap();
            let end = wait(&l, |s| s.end.is_some()).end.unwrap();
            (l.stops(), end)
        };
        let (s, _) = go("a = 1\nfor n in [5, 6]:\n    a = a + n\n");
        assert_eq!(s.iter().map(|x| x.line).collect::<Vec<_>>(), [1, 2, 3, 2, 3, 2, 0]);
        assert_eq!(s.last().unwrap().boxes, [("a".to_string(), "12".to_string()), ("n".into(), "6".into())]);
        let (s, _) = go("class Pet:\n    def __init__(self):\n        self.name = 'Mo'\n    def __repr__(self):\n        print('no')\n        return 'x'\np = Pet()\ndef f(x):\n    return x\nf([p])\n");
        assert!(s.iter().any(|x| x.inside == "f" && x.boxes == [("x".to_string(), "[a Pet]".to_string())]), "{s:?}");
        assert!(s.last().unwrap().boxes.contains(&("p".into(), "Pet: name = 'Mo'".into())));
        // one that never ends still shows how it began; one that breaks, up to there
        let (s, end) = go("n = 0\nwhile True:\n    n = n + 1\n");
        assert_eq!((s.len(), end), (300, End::Slow));
        let (s, _) = go("a = 1\nprint(b)\n");
        assert_eq!(s.last().unwrap().line, 2);
    }

    #[test]
    fn stays_in_its_limits() {
        let Some(py) = find() else { return };
        let end = |code: &str| {
            let l = Live::start(&py, code, "", false, || {}).unwrap();
            wait(&l, |s| s.end.is_some()).end.unwrap()
        };
        std::thread::scope(|s| {
            s.spawn(|| assert_eq!(end("while True:\n    pass"), End::Slow));
            s.spawn(|| assert_eq!(end("while True:\n    print('again and again')"), End::Much));
            s.spawn(|| assert!(matches!(end("x = 'a' * (900 << 20)"), End::Error(o) if o.kind == "MemoryError")));
            s.spawn(|| assert!(matches!(end("a = 1\nprint(b)"), End::Error(o) if o.kind == "NameError" && o.line == Some(2))));
            s.spawn(|| assert!(matches!(end("a = 1\nif a\n  b"), End::Error(o) if o.kind == "SyntaxError" && o.line == Some(2))));
            s.spawn(|| {
                let l = Live::start(&py, "input()", "", false, || {}).unwrap();
                wait(&l, |s| s.asks);
                l.stop();
                assert_eq!(wait(&l, |s| s.end.is_some()).end, Some(End::Stopped));
            });
        });
        let me = format!("desktop-hub-code-{}-", std::process::id());
        // (other tests may be running: only those of this test's programs can be told by their end)
        assert!(std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&me)).count() < 12);
    }
}
