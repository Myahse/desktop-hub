//! His natural voice: a small speech model (Supertonic 3, run by sherpa-onnx), all on this PC. It is
//! fetched once, when you ask for it, and checked before it is ever started. A second copy of this
//! program holds it (`--natural-voice`), only while he talks: when that one goes, so does all it
//! used. If anything goes wrong he talks with Windows' voice, as before.

use crate::mouth::{self, Say};
use std::collections::VecDeque;
use std::io::{BufRead, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MMTIME;

const FROM: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
/// (file, address, size, what it must be)
const PARTS: [(&str, &str, u64, &str); 2] = [
    // (the one that needs no C++ runtime on the PC)
    ("sherpa-onnx-v2.0.4-win-x64-shared-MT-MinSizeRel-lib.tar.bz2", "v2.0.4", 7_360_023, "dc8e8538f9687a0339898f9221c7d38c75d30295ca338bdc7ce3eec0225b55e5"),
    ("sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2", "tts-models", 128_774_318, "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427"),
];
/// What is kept of them.
const FILES: [&str; 11] = [
    "onnxruntime.dll", "sherpa-onnx-c-api.dll", "duration_predictor.int8.onnx", "text_encoder.int8.onnx", "vector_estimator.int8.onnx", "vocoder.int8.onnx", "tts.json", "unicode_indexer.bin", "voice.bin", "LICENSE", "README.md",
];
/// Written last: everything is there, and it spoke.
const DONE: &str = "ready";

/// Which of its voices, and how much higher he speaks than it does.
const VOICE: i32 = 3;
const HIGHER: f32 = 1.12;
const RATE: u32 = 48_000;
/// He forgets it after this long without a word.
const REST: Duration = Duration::from_secs(30);

const NO_WINDOW: u32 = 0x0800_0000;
const GENTLE: u32 = 0x0000_4000;

fn dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MOMO_VOICE") {
        return Some(d.into());
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("MomoPet").join("voice"))
}

/// He has it.
pub fn ready() -> bool {
    dir().is_some_and(|d| d.join(DONE).is_file() && d.join(FILES[1]).is_file())
}

/// He has it, and you want to hear it.
pub fn on() -> bool {
    ready() && crate::brain::store().natural
}

// ---------------------------------------------------------------- fetching it

static GETTING: AtomicBool = AtomicBool::new(false);
static CAME: Mutex<Option<Result<(), String>>> = Mutex::new(None);

pub fn getting() -> bool {
    GETTING.load(Ordering::SeqCst)
}

/// Fetches it, away from everything else; `came` says how it went.
pub fn get() {
    if GETTING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let r = fetch();
        if let Ok(mut c) = CAME.lock() {
            *c = Some(r);
        }
        GETTING.store(false, Ordering::SeqCst);
    });
}

pub fn came() -> Option<Result<(), String>> {
    CAME.lock().ok()?.take()
}

fn fetch() -> Result<(), String> {
    let d = dir().ok_or("no folder")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    if crate::deeds::room().is_some_and(|gb| gb < 1) {
        return Err("disk".into());
    }
    for (name, tag, size, want) in PARTS {
        let part = d.join(format!("{name}.part"));
        crate::writer::pull(&part, &format!("{FROM}/{tag}/{name}"), size, want, None, &mut |_| {})?;
        unpack(&part, &d)?;
        let _ = std::fs::remove_file(&part);
    }
    settle(&d)
}

/// All there? Then he says something to himself, without a sound: only then it counts.
fn settle(d: &Path) -> Result<(), String> {
    if FILES[..9].iter().any(|f| !d.join(f).is_file()) {
        return Err("broken".into());
    }
    let mut h = Helper::start().ok_or("broken")?;
    h.ask("en", "Hello!");
    match h.rx.recv_timeout(Duration::from_secs(30)) {
        Ok(Some(s)) if s.pcm.len() > RATE as usize / 5 => std::fs::write(d.join(DONE), "").map_err(|e| e.to_string()),
        _ => Err("broken".into()),
    }
}

/// Only what is needed.
fn unpack(from: &Path, d: &Path) -> Result<(), String> {
    let new = d.join("new");
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe");
    if !Command::new(tar).arg("-xf").arg(from).arg("-C").arg(&new).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success()) {
        return Err("broken".into());
    }
    let mut all = vec![new.clone()];
    while let Some(x) = all.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let (p, n) = (e.path(), e.file_name());
            if p.is_dir() {
                all.push(p);
            } else if FILES.iter().any(|f| n == *f) {
                std::fs::rename(&p, d.join(&n)).map_err(|e| e.to_string())?;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&new);
    Ok(())
}

// ---------------------------------------------------------------- the copy that holds it

/// A sentence, ready to be heard: the sound, and his mouth to it (seconds).
struct Spoken {
    id: u32,
    pcm: Vec<i16>,
    mouth: Vec<(f32, Say)>,
}

struct Helper {
    child: Child,
    to: ChildStdin,
    /// None: this one it couldn't say
    rx: Receiver<Option<Spoken>>,
}

impl Helper {
    fn start() -> Option<Helper> {
        // (a test is another program: it is told which one holds the voice)
        let me = std::env::var_os("MOMO_VOICE_EXE").filter(|_| cfg!(test)).map(PathBuf::from).or_else(|| std::env::current_exe().ok())?;
        let mut child = Command::new(me)
            .arg("--natural-voice")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW | GENTLE)
            .spawn()
            .ok()?;
        let (to, mut from) = (child.stdin.take()?, child.stdout.take()?);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            while let Some(s) = read(&mut from) {
                if tx.send(s).is_err() {
                    break;
                }
            }
        });
        Some(Helper { child, to, rx })
    }

    fn ask(&mut self, lang: &str, text: &str) -> bool {
        self.ask_as(0, lang, text)
    }

    fn ask_as(&mut self, id: u32, lang: &str, text: &str) -> bool {
        writeln!(self.to, "{id}\t{lang}\t{}", text.replace(['\t', '\n', '\r'], " ")).and_then(|_| self.to.flush()).is_ok()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn number(r: &mut impl Read) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read(r: &mut impl Read) -> Option<Option<Spoken>> {
    let (id, n, m) = (number(r)?, number(r)?, number(r)?);
    if n > RATE * 120 || m > 10_000 {
        return None;
    }
    let mouth = (0..m).map(|_| Some((number(r)? as f32 / 1000.0, mouth::ALL[number(r)? as usize % mouth::ALL.len()]))).collect::<Option<Vec<_>>>()?;
    let mut b = vec![0u8; n as usize * 2];
    r.read_exact(&mut b).ok()?;
    let pcm: Vec<i16> = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    Some((!pcm.is_empty()).then_some(Spoken { id, pcm, mouth }))
}

/// `--natural-voice`: a line in (number, language, sentence), the sound out, until the line closes.
pub fn serve() {
    let Some(v) = dir().and_then(|d| engine::Voice::load(&d)) else { return };
    let out = std::io::stdout();
    for l in std::io::stdin().lock().lines() {
        let Ok(l) = l else { return };
        let mut p = l.splitn(3, '\t');
        let (Some(id), Some(lang), Some(text)) = (p.next().and_then(|x| x.parse::<u32>().ok()), p.next(), p.next()) else { continue };
        let (pcm, mouth) = v.say(text, lang).map(|(x, rate)| {
            let pcm = tune(&x, rate);
            let m = mouth::follow(text, lang == "fr", &pcm, RATE);
            (pcm, m)
        }).unwrap_or_default();
        let mut b: Vec<u8> = Vec::with_capacity(pcm.len() * 2 + mouth.len() * 8 + 12);
        for n in [id, pcm.len() as u32, mouth.len() as u32] {
            b.extend(n.to_le_bytes());
        }
        for (t, s) in &mouth {
            b.extend(((t * 1000.0) as u32).to_le_bytes());
            b.extend((*s as u8 as u32).to_le_bytes());
        }
        b.extend(pcm.iter().flat_map(|x| x.to_le_bytes()));
        let mut o = out.lock();
        if o.write_all(&b).and_then(|_| o.flush()).is_err() {
            return;
        }
    }
}

/// Smaller than it is: played a little faster (it spoke that much slower), and always as loud.
fn tune(x: &[f32], rate: u32) -> Vec<i16> {
    let step = rate as f32 * HIGHER / RATE as f32;
    let n = (x.len() as f32 / step) as usize;
    let at = |i: isize| x.get(i.max(0) as usize).copied().unwrap_or(0.0);
    let y: Vec<f32> = (0..n)
        .map(|i| {
            let p = i as f64 * step as f64;
            let (k, f) = (p as isize, p.fract() as f32);
            let (a, b, c, d) = (at(k - 1), at(k), at(k + 1), at(k + 2));
            b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
        })
        .collect();
    let mut loud: Vec<f32> = y.chunks(960).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).filter(|r| *r > 0.01).collect();
    loud.sort_by(f32::total_cmp);
    let k = (0.16 / loud.get(loud.len() * 3 / 4).copied().unwrap_or(0.16)).clamp(0.4, 4.0);
    // (the few loudest moments are rounded off, not cut)
    let soft = |v: f32| if v.abs() < 0.7 { v } else { v.signum() * (0.7 + 0.28 * ((v.abs() - 0.7) / 0.28).tanh()) };
    y.iter().map(|v| (soft(v * k) * 32767.0) as i16).collect()
}

/// The library, as it asks to be spoken to (sherpa-onnx c-api.h, 2.0.4).
mod engine {
    use std::ffi::{c_char, c_void, CString};
    use std::path::Path;
    use windows::core::{s, HSTRING, PCSTR};
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32};

    type S = *const c_char;
    #[repr(C)]
    struct Vits(S, S, S, S, f32, f32, f32, S);
    #[repr(C)]
    struct Matcha(S, S, S, S, S, f32, f32, S);
    #[repr(C)]
    struct Kokoro(S, S, S, S, f32, S, S, S);
    #[repr(C)]
    struct Kitten(S, S, S, S, f32, S);
    #[repr(C)]
    struct Zip(S, S, S, S, S, S, f32, f32, f32, f32);
    #[repr(C)]
    struct Pocket(S, S, S, S, S, S, S, i32);
    #[repr(C)]
    struct Model {
        vits: Vits,
        threads: i32,
        debug: i32,
        provider: S,
        matcha: Matcha,
        kokoro: Kokoro,
        kitten: Kitten,
        zip: Zip,
        pocket: Pocket,
        supertonic: [S; 7],
    }
    #[repr(C)]
    struct Config {
        model: Model,
        rule_fsts: S,
        most: i32,
        rule_fars: S,
        silence: f32,
    }
    #[repr(C)]
    struct Ask {
        silence: f32,
        speed: f32,
        voice: i32,
        like: *const f32,
        like_n: i32,
        like_rate: i32,
        like_text: S,
        steps: i32,
        extra: S,
        sounds: *const i32,
        sounds_n: *const i32,
        sounds_many: i32,
        tokens: *const S,
        tokens_n: *const i32,
        tokens_many: i32,
    }
    #[repr(C)]
    struct Audio {
        x: *const f32,
        n: i32,
        rate: i32,
    }
    type Create = unsafe extern "C" fn(*const Config) -> *const c_void;
    type Generate = unsafe extern "C" fn(*const c_void, S, *const Ask, *const c_void, *mut c_void) -> *const Audio;
    type Free = unsafe extern "C" fn(*const Audio);

    pub struct Voice {
        it: *const c_void,
        generate: Generate,
        free: Free,
    }

    impl Voice {
        pub fn load(d: &Path) -> Option<Voice> {
            unsafe {
                let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
                // (its own first: Windows has an older one of that name)
                let _run: HMODULE = LoadLibraryExW(&HSTRING::from(d.join("onnxruntime.dll").as_os_str()), None, flags).ok()?;
                let lib = LoadLibraryExW(&HSTRING::from(d.join("sherpa-onnx-c-api.dll").as_os_str()), None, flags).ok()?;
                let f = |n: PCSTR| GetProcAddress(lib, n);
                let create: Create = std::mem::transmute(f(s!("SherpaOnnxCreateOfflineTts"))?);
                let generate: Generate = std::mem::transmute(f(s!("SherpaOnnxOfflineTtsGenerateWithConfig"))?);
                let free: Free = std::mem::transmute(f(s!("SherpaOnnxDestroyOfflineTtsGeneratedAudio"))?);
                let files: Vec<CString> = ["duration_predictor.int8.onnx", "text_encoder.int8.onnx", "vector_estimator.int8.onnx", "vocoder.int8.onnx", "tts.json", "unicode_indexer.bin", "voice.bin"].iter().map(|n| CString::new(d.join(n).to_str()?).ok()).collect::<Option<_>>()?;
                let mut c: Config = std::mem::zeroed();
                for (to, p) in c.model.supertonic.iter_mut().zip(&files) {
                    *to = p.as_ptr();
                }
                (c.model.threads, c.model.provider, c.most, c.silence) = (2, c"cpu".as_ptr(), 1, 0.2);
                let it = create(&c);
                (!it.is_null()).then_some(Voice { it, generate, free })
            }
        }

        pub fn say(&self, text: &str, lang: &str) -> Option<(Vec<f32>, u32)> {
            let (text, extra) = (CString::new(text).ok()?, CString::new(format!("{{\"lang\":\"{lang}\"}}")).ok()?);
            unsafe {
                let mut a: Ask = std::mem::zeroed();
                (a.silence, a.speed, a.voice, a.steps, a.extra) = (0.2, 1.0 / super::HIGHER, super::VOICE, 8, extra.as_ptr());
                let r = (self.generate)(self.it, text.as_ptr(), &a, std::ptr::null(), std::ptr::null_mut());
                if r.is_null() {
                    return None;
                }
                let x = (!(*r).x.is_null() && (*r).n > 0).then(|| (std::slice::from_raw_parts((*r).x, (*r).n as usize).to_vec(), (*r).rate as u32));
                (self.free)(r);
                x
            }
        }
    }
}

// ---------------------------------------------------------------- talking

enum Cmd {
    Say(String, &'static str),
    Soon,
    Hush,
}

static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();

fn send(c: Cmd) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new().name("momo-natural".into()).spawn(move || worker(rx));
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(c);
    }
}

pub fn say(text: String, lang: &'static str) {
    send(Cmd::Say(text, lang));
}

/// He will answer in a moment: it wakes up while he thinks.
pub fn soon() {
    send(Cmd::Soon);
}

pub fn hush() {
    if TX.get().is_some() {
        send(Cmd::Hush);
    }
}

/// One sentence at a time, so that he starts after the first one; very short ones go together.
fn sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut now = String::new();
    let c: Vec<char> = text.chars().collect();
    for (i, x) in c.iter().enumerate() {
        now.push(*x);
        let gap = c.get(i + 1).is_none_or(|n| n.is_whitespace());
        let long = now.chars().count();
        // ("Oh !" in French: the mark stands apart)
        let more = c.get(i + 1..).is_some_and(|r| r.iter().find(|n| !n.is_whitespace()).is_some_and(|n| "!?:;".contains(*n)));
        if gap && !more && (long >= 10 && ".!?\u{2026}".contains(*x) || long > 110 && ",;:".contains(*x) || long > 180) {
            out.push(std::mem::take(&mut now).trim().to_string());
        }
    }
    if now.chars().any(char::is_alphanumeric) {
        out.push(now.trim().to_string());
    }
    out.retain(|s| s.chars().any(char::is_alphanumeric));
    out
}

/// The loudspeaker.
struct Out {
    h: HWAVEOUT,
    bufs: Vec<Box<(WAVEHDR, Vec<i16>)>>,
}

impl Out {
    fn open() -> Option<Out> {
        let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut h = HWAVEOUT::default();
        (unsafe { waveOutOpen(Some(&mut h), WAVE_MAPPER, &f, None, None, CALLBACK_NULL) } == 0).then(|| Out { h, bufs: vec![] })
    }

    fn play(&mut self, mut pcm: Vec<i16>) -> bool {
        // (tests make no noise)
        if cfg!(test) {
            pcm.fill(0);
        }
        let mut b = Box::new((WAVEHDR::default(), pcm));
        b.0.lpData = windows::core::PSTR(b.1.as_mut_ptr() as _);
        b.0.dwBufferLength = (b.1.len() * 2) as u32;
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        let ok = unsafe { waveOutPrepareHeader(self.h, &mut b.0, size) == 0 && waveOutWrite(self.h, &mut b.0, size) == 0 };
        // (Windows holds on to it until it has been heard)
        self.bufs.push(b);
        ok
    }

    fn stop(&self) {
        let _ = unsafe { waveOutReset(self.h) };
    }

    /// Seconds heard so far.
    fn at(&self) -> f32 {
        let mut t = MMTIME { wType: 2 /* TIME_SAMPLES */, ..Default::default() };
        if unsafe { waveOutGetPosition(self.h, &mut t, std::mem::size_of::<MMTIME>() as u32) } != 0 {
            return f32::MAX;
        }
        unsafe {
            match t.wType {
                2 => t.u.sample as f32 / RATE as f32,
                4 => t.u.cb as f32 / (RATE * 2) as f32,
                _ => t.u.ms as f32 / 1000.0,
            }
        }
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        unsafe {
            let _ = waveOutReset(self.h);
            for b in &mut self.bufs {
                let _ = waveOutUnprepareHeader(self.h, &mut b.0, std::mem::size_of::<WAVEHDR>() as u32);
            }
            let _ = waveOutClose(self.h);
        }
    }
}

/// What he is saying.
struct Speech {
    lang: &'static str,
    left: VecDeque<String>,
    /// the one being made, and since when
    making: Option<(String, Instant)>,
    out: Option<Out>,
    /// how many seconds are with the loudspeaker
    given: f32,
    mouth: Vec<(f32, Say)>,
}

fn worker(rx: Receiver<Cmd>) {
    use crate::voice::{set_mouth, SPEAKING};
    let mut helper: Option<Helper> = None;
    let mut used = Instant::now();
    let mut now: Option<Speech> = None;
    let mut id = 0u32;
    loop {
        let wait = if now.is_some() { Duration::from_millis(12) } else if helper.is_some() { Duration::from_secs(1) } else { Duration::from_secs(3600) };
        match rx.recv_timeout(wait) {
            Ok(Cmd::Say(text, lang)) => {
                id += 1;
                now = Some(Speech { lang, left: sentences(&text).into(), making: None, out: None, given: 0.0, mouth: vec![] });
                SPEAKING.store(false, Ordering::Relaxed);
                used = Instant::now();
            }
            Ok(Cmd::Soon) => {
                if helper.is_none() {
                    helper = Helper::start();
                }
                used = Instant::now();
            }
            Ok(Cmd::Hush) => {
                // (quiet at once; letting go of the loudspeaker takes Windows a moment)
                if now.is_some() {
                    SPEAKING.store(false, Ordering::Relaxed);
                }
                if let Some(Speech { out: Some(o), .. }) = &now {
                    o.stop();
                }
                now = None;
                id += 1;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let Some(s) = &mut now else {
            if used.elapsed() > REST {
                helper = None;
            }
            continue;
        };
        used = Instant::now();
        // it can't go on: Windows' voice says what is left
        let mut lost = false;
        if s.making.is_none() {
            if let Some(t) = s.left.pop_front() {
                if helper.is_none() {
                    helper = Helper::start();
                }
                lost = !helper.as_mut().is_some_and(|h| h.ask_as(id, s.lang, &t));
                s.making = Some((t, Instant::now()));
            }
        }
        if let (Some(h), false) = (&helper, lost) {
            match h.rx.try_recv() {
                Ok(Some(x)) if x.id == id => {
                    if s.out.is_none() {
                        s.out = Out::open();
                    }
                    let secs = x.pcm.len() as f32 / RATE as f32;
                    s.mouth.extend(x.mouth.iter().map(|(t, m)| (t + s.given, *m)));
                    s.given += secs;
                    lost = !s.out.as_mut().is_some_and(|o| o.play(x.pcm));
                    if !lost {
                        s.making = None;
                        SPEAKING.store(true, Ordering::Relaxed);
                    }
                }
                // (one from before you stopped him)
                Ok(Some(_)) => {}
                Ok(None) => lost = true,
                Err(TryRecvError::Disconnected) => lost = true,
                Err(TryRecvError::Empty) => lost = s.making.as_ref().is_some_and(|m| m.1.elapsed() > Duration::from_secs(12)),
            }
        }
        let at = s.out.as_ref().map_or(0.0, Out::at);
        if lost {
            helper = None;
            // (first what was already made)
            if at >= s.given {
                let rest = s.making.take().map(|m| m.0).into_iter().chain(s.left.drain(..)).collect::<Vec<_>>().join(" ");
                now = None;
                SPEAKING.store(false, Ordering::Relaxed);
                crate::voice::plain(rest);
            }
            continue;
        }
        if s.out.is_some() {
            set_mouth(s.mouth.iter().rev().find(|m| m.0 <= at).map_or(Say::Smile, |m| m.1));
            if at >= s.given && s.making.is_none() && s.left.is_empty() {
                now = None;
                SPEAKING.store(false, Ordering::Relaxed);
            }
        } else if s.making.is_none() && s.left.is_empty() {
            now = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sentence_at_a_time() {
        assert_eq!(sentences("Oh no. Was it at least a good crash? Tell me."), ["Oh no. Was it at least a good crash?", "Tell me."]);
        assert_eq!(sentences("Il est cass\u{e9} ? Oh non !"), ["Il est cass\u{e9} ?", "Oh non !"]);
        assert_eq!(sentences("It costs 3.50 euros today"), ["It costs 3.50 euros today"]);
        assert!(sentences("... !").is_empty());
        let long = "and then, ".repeat(40);
        assert!(sentences(&long).iter().all(|s| s.chars().count() <= 200));
    }

    #[test]
    fn as_loud_and_a_little_higher() {
        let x: Vec<f32> = (0..44100).map(|i| (i as f32 * 0.05).sin() * 0.05).collect();
        let y = tune(&x, 44100);
        assert!((y.len() as f32 - 44100.0 / (44100.0 * HIGHER / 48000.0)).abs() < 3.0);
        let top = y.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!((5000..12000).contains(&top), "{top}");
    }

    /// (MOMO_VOICE and MOMO_VOICE_EXE, --ignored) The whole way, without a sound: how soon he starts,
    /// what it takes, stopping him in the middle; and with SPOKEN=dir the lines of the film.
    #[test]
    #[ignore]
    fn natural_talk() {
        use crate::voice::{mouth, SPEAKING};
        let up = || SPEAKING.load(Ordering::Relaxed);
        for (soon, lang, text) in [(false, "en", "Hello! I'm Momo. I have a new voice, and it stays on this PC."), (true, "fr", "Oh non ! Il l'a fait expr\u{e8}s, je le connais. C'\u{e9}tait \u{e0} 15 h 30, non ?")] {
            if soon {
                std::thread::sleep(Duration::from_millis(500));
            }
            let t0 = Instant::now();
            say(text.into(), lang);
            while !up() && t0.elapsed() < Duration::from_secs(15) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let first = t0.elapsed().as_secs_f32();
            let (mut n, mut was) = (0, Say::Smile);
            while up() && t0.elapsed() < Duration::from_secs(30) {
                if mouth() != was {
                    (n, was) = (n + 1, mouth());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            println!("{lang}: first word after {first:.2} s, done after {:.1} s, {n} shapes", t0.elapsed().as_secs_f32());
            assert!(n > 10);
        }
        say("This one is stopped in the middle of what he wanted to say.".into(), "en");
        while !up() {
            std::thread::sleep(Duration::from_millis(5));
        }
        hush();
        let t0 = Instant::now();
        while up() && t0.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(1));
        }
        println!("quiet after {} ms", t0.elapsed().as_millis());
        assert!(t0.elapsed() < Duration::from_millis(200));
        let Ok(d) = std::env::var("SPOKEN") else { return };
        let mut h = Helper::start().unwrap();
        for (n, t) in crate::live_film::LINES.iter().enumerate() {
            let t0 = Instant::now();
            assert!(h.ask(if n == 2 { "fr" } else { "en" }, t));
            let s = h.rx.recv_timeout(Duration::from_secs(20)).unwrap().unwrap();
            println!("line {n}: {:.1} s of voice in {:.2} s", s.pcm.len() as f32 / RATE as f32, t0.elapsed().as_secs_f32());
            let mut w = std::fs::File::create(format!("{d}/line{n}.raw")).unwrap();
            w.write_all(&s.pcm.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).unwrap();
            std::fs::write(format!("{d}/line{n}.own"), s.mouth.iter().map(|(t, m)| format!("{t:.3} {}\n", *m as u8)).collect::<String>()).unwrap();
        }
    }
}

/// (MOMO_VOICE=an empty folder, MOMO_VOICE_EXE, --ignored) Fetched, checked, unpacked, and it speaks.
#[cfg(test)]
#[test]
#[ignore]
fn fetched_for_real() {
    assert!(std::env::var_os("MOMO_VOICE").is_some() && !ready());
    let t0 = Instant::now();
    fetch().unwrap();
    assert!(ready());
    let all: u64 = std::fs::read_dir(dir().unwrap()).unwrap().flatten().map(|e| { println!("{:?}", e.file_name()); e.metadata().unwrap().len() }).sum();
    println!("in {:.0} s, {} MB kept", t0.elapsed().as_secs_f32(), all >> 20);
}
