//! Momo's voice and ears, both built into Windows and offline (SAPI, the Windows speech API):
//!
//! - he speaks his chat answers and reminders when "Momo talks out loud" is on (right-click),
//!   in a lighter, higher voice, in the language of what he says when such a voice is installed;
//! - "hold to talk": while you hold the mic button in his chat bubble he listens (Windows'
//!   offline dictation), and what he heard goes in as if you typed it. The microphone is only
//!   open while you hold the button.
//!
//! One background thread owns the speech objects; nothing is loaded until first used.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};

/// he is speaking right now (for his head-bob)
pub static SPEAKING: AtomicBool = AtomicBool::new(false);
/// the sound he is at (one of Windows' 22)
/// 0: Windows' voice speaks; else his own, and what his mouth does (one more than its number)
static OWN: AtomicU32 = AtomicU32::new(0);
static SOUND: AtomicU32 = AtomicU32::new(0);

/// What his mouth looks like for it.
pub fn mouth() -> crate::mouth::Say {
    match OWN.load(Ordering::Relaxed) {
        0 => crate::mouth::of_viseme(SOUND.load(Ordering::Relaxed) as i32),
        n => crate::mouth::ALL[(n as usize - 1) % crate::mouth::ALL.len()],
    }
}

/// the microphone is open (the button is held)
pub static LISTENING: AtomicBool = AtomicBool::new(false);

/// (his natural voice knows by itself: natural.rs)
pub fn set_mouth(s: crate::mouth::Say) {
    OWN.store(s as u8 as u32 + 1, Ordering::Relaxed);
}

/// You asked him something: his voice wakes up while he thinks.
pub fn soon() {
    if crate::natural::on() && crate::brain::store().talk {
        crate::natural::soon();
    }
}

/// His natural voice gave up in the middle: Windows' says the rest.
pub fn plain(text: String) {
    send(Cmd::Plain(text));
}

enum Cmd {
    Plain(String),
    Say(String),
    Hush,
    Listen(bool),
}

/// What his ears give back to the window thread.
pub enum Heard {
    /// what you said
    Text(String),
    /// nothing understood
    Nothing,
    /// he cannot listen on this PC: why, kindly
    Problem(String),
}

static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();

fn send(c: Cmd) {
    if let Some(tx) = TX.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(c);
        }
    }
}

/// Starts his voice thread; what he hears comes back on the receiver.
pub fn start() -> Receiver<Heard> {
    let (tx, rx) = channel();
    let (htx, hrx) = channel();
    let _ = TX.set(Mutex::new(tx));
    let _ = std::thread::Builder::new().name("momo-voice".into()).spawn(move || worker(rx, htx));
    hrx
}

/// Says this out loud (stops what he was saying).
pub fn say(text: &str) {
    let t = clean(text);
    if !t.is_empty() {
        send(Cmd::Say(t));
    }
}

pub fn hush() {
    send(Cmd::Hush);
}

/// The mic button went down (true) or up (false).
pub fn listen(on: bool) {
    send(Cmd::Listen(on));
}

/// how long saying this takes, roughly (for his head-bob)
pub fn secs_for(text: &str) -> f32 {
    (clean(text).chars().count() as f32 / 14.0).clamp(1.5, 12.0)
}

/// what is worth reading out: no "✓ Noted" lines, no emoji, no markdown, not too long
fn clean(text: &str) -> String {
    let t: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('\u{2713}'))
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || ".,;:!?'’\"()-–—%€$&/".contains(*c))
        .collect();
    let t = t.replace("**", "").split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 500 {
        t.chars().take(500).collect()
    } else {
        t
    }
}

/// French or English? (the voices this PC is likely to have); a rough guess from common words
fn language_of(text: &str) -> &'static str {
    let l = format!(" {} ", text.to_lowercase());
    let fr = [" je ", " tu ", " le ", " la ", " les ", " est ", " pas ", " vous ", " un ", " une ", " et ", " de ", " à ", " ça ", " demain", " oui", "bonjour", " c'est ", " j'ai "];
    let en = [" the ", " you ", " is ", " are ", " i ", " i'll ", " a ", " and ", " to ", " of ", " it ", " tomorrow", " yes", "hello", " have "];
    let score = |w: &[&str]| w.iter().filter(|x| l.contains(*x)).count() + if w == fr { l.matches(['é', 'è', 'ê', 'à', 'ç', 'ù']).count().min(3) } else { 0 };
    if score(&fr) > score(&en) {
        "fr"
    } else {
        "en"
    }
}

/// a token's attribute, e.g. "Language" = "40C" or "409;9", "Gender" = "Female"
unsafe fn attr(t: &ISpObjectToken, name: &str) -> String {
    let Ok(k) = t.OpenKey(windows::core::w!("Attributes")) else { return String::new() };
    let n: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    match k.GetStringValue(PCWSTR(n.as_ptr())) {
        Ok(p) => {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
        Err(_) => String::new(),
    }
}

unsafe fn tokens(category: PCWSTR) -> Vec<ISpObjectToken> {
    let mut out = Vec::new();
    let Ok(cat) = CoCreateInstance::<_, ISpObjectTokenCategory>(&SpObjectTokenCategory, None, CLSCTX_ALL) else { return out };
    if cat.SetId(category, false).is_err() {
        return out;
    }
    let Ok(en) = cat.EnumTokens(PCWSTR::null(), PCWSTR::null()) else { return out };
    loop {
        let mut t: Option<ISpObjectToken> = None;
        let mut got = 0u32;
        if en.Next(1, &mut t, Some(&mut got)).is_err() || got == 0 {
            break;
        }
        if let Some(t) = t {
            out.push(t);
        }
    }
    out
}

/// LCIDs (hex, as SAPI writes them) of a language
fn lcids(lang: &str) -> &'static [&'static str] {
    match lang {
        "fr" => &["40C", "C0C", "80C", "100C"],
        _ => &["409", "809", "C09", "1009", "4009"],
    }
}

/// the voice for a language: a female one if there is (lighter), else any of that language
unsafe fn voice_for(all: &[ISpObjectToken], lang: &str) -> Option<ISpObjectToken> {
    let speaks = |t: &ISpObjectToken| {
        let l = attr(t, "Language").to_uppercase();
        lcids(lang).iter().any(|c| l.split(';').any(|x| x.trim() == *c))
    };
    let mine: Vec<&ISpObjectToken> = all.iter().filter(|t| speaks(t)).collect();
    mine.iter().find(|t| attr(t, "Gender").eq_ignore_ascii_case("female")).or(mine.first()).map(|t| (*t).clone())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

struct Ears {
    ctx: ISpRecoContext,
    grammar: ISpRecoGrammar,
    rec: ISpRecognizer,
}

/// SPFEI(): the interest bit for an event, with SAPI's two check bits
fn spfei(e: SPEVENTENUM) -> u64 {
    (1u64 << e.0) | (1u64 << 30) | (1u64 << 33)
}

unsafe fn make_ears() -> Result<Ears, String> {
    make_ears_from(None)
}

/// ears on the microphone, or (for --selftest) on a recording
unsafe fn make_ears_from(input: Option<windows::core::IUnknown>) -> Result<Ears, String> {
    let recognizers = tokens(SPCAT_RECOGNIZERS);
    if recognizers.is_empty() {
        return Err("I can't hear you on this PC: Windows has no speech recognition installed. You can add it in Settings \u{203A} Time & language \u{203A} Speech.".into());
    }
    // an English one if there is, else the first (this PC: French)
    let pick = recognizers.iter().find(|t| lcids("en").iter().any(|c| attr(t, "Language").to_uppercase().split(';').any(|x| x.trim() == *c))).unwrap_or(&recognizers[0]).clone();
    let rec: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL).map_err(|_| "I can't start my ears on this PC.".to_string())?;
    rec.SetRecognizer(&pick).map_err(|_| "I can't start my ears on this PC.".to_string())?;
    let mic: windows::core::IUnknown = match input {
        Some(i) => i,
        None => CoCreateInstance(&SpMMAudioIn, None, CLSCTX_ALL).map_err(|_| "I can't find a microphone.".to_string())?,
    };
    rec.SetInput(&mic, true).map_err(|_| "I can't find a microphone.".to_string())?;
    let ctx = rec.CreateRecoContext().map_err(|_| "I can't start my ears on this PC.".to_string())?;
    let _ = ctx.SetNotifyWin32Event();
    let interest = spfei(SPEI_RECOGNITION) | spfei(SPEI_FALSE_RECOGNITION);
    ctx.SetInterest(interest, interest).map_err(|_| "I can't start my ears on this PC.".to_string())?;
    let grammar = ctx.CreateGrammar(0).map_err(|_| "I can't start my ears on this PC.".to_string())?;
    grammar.LoadDictation(PCWSTR::null(), SPLO_STATIC).map_err(|_| "Windows' dictation isn't available on this PC.".to_string())?;
    // the microphone stays shut until you hold the button
    let _ = rec.SetRecoState(SPRST_INACTIVE);
    Ok(Ears { ctx, grammar, rec })
}

/// the phrases recognised so far
unsafe fn drain(ctx: &ISpRecoContext, heard: &mut Vec<String>) {
    loop {
        let mut ev = SPEVENT::default();
        let mut got = 0u32;
        if ctx.GetEvents(1, &mut ev, &mut got).is_err() || got == 0 {
            break;
        }
        let id = ev._bitfield & 0xffff;
        let kind = (ev._bitfield >> 16) & 0xffff;
        let lp: LPARAM = ev.lParam;
        if lp.0 == 0 {
            continue;
        }
        if kind == SPET_LPARAM_IS_OBJECT.0 {
            let obj = windows::core::IUnknown::from_raw(lp.0 as _); // takes the event's reference
            if id == SPEI_RECOGNITION.0 {
                if let Ok(r) = obj.cast::<ISpRecoResult>() {
                    let mut p = PWSTR::null();
                    if r.GetText(0, u32::MAX /* SP_GETWHOLEPHRASE */, true, &mut p, None).is_ok() && !p.is_null() {
                        let t = p.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(p.0 as _));
                        if !t.trim().is_empty() {
                            heard.push(t.trim().to_string());
                        }
                    }
                }
            }
        } else {
            // a pointer or a string: SAPI hands it over to free
            CoTaskMemFree(Some(lp.0 as _));
        }
    }
}

fn worker(rx: Receiver<Cmd>, out: Sender<Heard>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut voice: Option<ISpVoice> = None;
    // the number SAPI gave the last thing he started saying
    let mut stream = 0u32;
    let mut voices: Vec<ISpObjectToken> = Vec::new();
    let mut ears: Option<Result<Ears, String>> = None;
    let mut heard: Vec<String> = Vec::new();
    // after you let go: a moment for the last words to be understood
    let mut closing: Option<Instant> = None;
    loop {
        let cmd = rx.recv_timeout(Duration::from_millis(if SPEAKING.load(Ordering::Relaxed) { 25 } else if LISTENING.load(Ordering::Relaxed) { 80 } else { 1000 }));
        unsafe {
            match cmd {
                Ok(Cmd::Say(text)) if crate::natural::on() => {
                    if let Some(v) = voice.as_ref().filter(|_| SPEAKING.load(Ordering::Relaxed)) {
                        let _ = v.Speak(windows::core::w!(""), (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32, None);
                    }
                    OWN.store(1, Ordering::Relaxed);
                    let lang = language_of(&text);
                    crate::natural::say(text, lang);
                }
                Ok(Cmd::Say(text) | Cmd::Plain(text)) => {
                    OWN.store(0, Ordering::Relaxed);
                    if voice.is_none() {
                        voice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok();
                        voices = tokens(SPCAT_VOICES);
                    }
                    if let Some(v) = &voice {
                        if let Some(t) = voice_for(&voices, language_of(&text)) {
                            let _ = v.SetVoice(&t);
                        }
                        // a little higher and a touch quicker: a small, friendly pet
                        let xml = format!("<pitch absmiddle=\"6\"><rate absspeed=\"1\">{}</rate></pitch>", xml_escape(&text));
                        let w: Vec<u16> = xml.encode_utf16().chain(Some(0)).collect();
                        let flags = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_XML.0) as u32;
                        let mut n = 0u32;
                        if v.Speak(PCWSTR(w.as_ptr()), flags, Some(&mut n)).is_ok() {
                            stream = n;
                            SOUND.store(0, Ordering::Relaxed);
                            SPEAKING.store(true, Ordering::Relaxed);
                        }
                    }
                }
                Ok(Cmd::Hush) => {
                    crate::natural::hush();
                    if let Some(v) = &voice {
                        let _ = v.Speak(windows::core::w!(""), (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32, None);
                    }
                    SPEAKING.store(false, Ordering::Relaxed);
                }
                Ok(Cmd::Listen(true)) => {
                    crate::natural::hush();
                    // he stops talking so he can hear you
                    if let Some(v) = &voice {
                        let _ = v.Speak(windows::core::w!(""), (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32, None);
                    }
                    if ears.is_none() {
                        ears = Some(make_ears());
                    }
                    match ears.as_ref().unwrap() {
                        Ok(e) => {
                            heard.clear();
                            closing = None;
                            drain(&e.ctx, &mut Vec::new()); // old leftovers
                            let ok = e.grammar.SetDictationState(SPRS_ACTIVE).is_ok() && e.rec.SetRecoState(SPRST_ACTIVE).is_ok();
                            if ok {
                                LISTENING.store(true, Ordering::Relaxed);
                            } else {
                                let _ = out.send(Heard::Problem("I can't open the microphone. Is it allowed for desktop apps in Settings \u{203A} Privacy \u{203A} Microphone?".into()));
                            }
                        }
                        Err(why) => {
                            let _ = out.send(Heard::Problem(why.clone()));
                        }
                    }
                }
                Ok(Cmd::Listen(false)) => {
                    if LISTENING.load(Ordering::Relaxed) && closing.is_none() {
                        closing = Some(Instant::now() + Duration::from_millis(1400));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if let Some(v) = &voice {
                let mut st = SPVOICESTATUS::default();
                if v.GetStatus(&mut st, std::ptr::null_mut()).is_ok() && OWN.load(Ordering::Relaxed) == 0 && SPEAKING.load(Ordering::Relaxed) {
                    SOUND.store(st.VisemeId.0 as u32, Ordering::Relaxed);
                    // queued but not started yet counts as speaking; done (1) ends it
                    let finished = st.ulCurrentStream > stream || (st.ulCurrentStream == stream && st.dwRunningState == 1 /* SPRS_DONE */);
                    if finished || st.hrLastResult.is_err() {
                        SPEAKING.store(false, Ordering::Relaxed);
                        if st.hrLastResult.is_err() {
                            eprintln!("momo voice: {:?}", st.hrLastResult);
                        }
                    }
                }
            }
            if let Some(Ok(e)) = &ears {
                if LISTENING.load(Ordering::Relaxed) {
                    drain(&e.ctx, &mut heard);
                    if closing.is_some_and(|t| Instant::now() >= t) {
                        let _ = e.grammar.SetDictationState(SPRS_INACTIVE);
                        let _ = e.rec.SetRecoState(SPRST_INACTIVE); // microphone shut
                        drain(&e.ctx, &mut heard);
                        LISTENING.store(false, Ordering::Relaxed);
                        closing = None;
                        let text = std::mem::take(&mut heard).join(" ");
                        let _ = out.send(if text.trim().is_empty() { Heard::Nothing } else { Heard::Text(text) });
                    }
                }
            }
        }
    }
}

/// `--selftest`: the voices and recognisers on this PC
pub fn report() -> String {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let vs = tokens(SPCAT_VOICES);
        let rs = tokens(SPCAT_RECOGNIZERS);
        let names = |ts: &[ISpObjectToken]| ts.iter().map(|t| format!("{} [{} {}]", attr(t, "Name"), attr(t, "Language"), attr(t, "Gender"))).collect::<Vec<_>>().join(", ");
        let en = voice_for(&vs, "en").map(|t| attr(&t, "Name"));
        let fr = voice_for(&vs, "fr").map(|t| attr(&t, "Name"));
        format!("voices: {}\nrecognizers: {}\nchosen en={en:?} fr={fr:?}\nlang('See you tomorrow at 8')={} lang('Je te rappelle demain')={}", names(&vs), names(&rs), language_of("See you tomorrow at 8"), language_of("Je te rappelle demain"))
    }
}

/// `--selftest`: dictation on a WAV recording instead of the microphone (same code path after)
pub fn listen_file(path: &str) -> Result<String, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let st: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        // SPDFID_WaveFormatEx: the format is read from the file's header
        let wfx_id = windows::core::GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
        if st.BindToFile(PCWSTR(w.as_ptr()), SPFM_OPEN_READONLY, Some(&wfx_id), None, 0).is_err() {
            st.BindToFile(PCWSTR(w.as_ptr()), SPFM_OPEN_READONLY, None, None, 0).map_err(|e| e.to_string())?;
        }
        let e = make_ears_from(Some(st.cast().map_err(|e| e.to_string())?))?;
        e.grammar.SetDictationState(SPRS_ACTIVE).map_err(|e| e.to_string())?;
        e.rec.SetRecoState(SPRST_ACTIVE).map_err(|e| e.to_string())?;
        let mut heard = Vec::new();
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(12) {
            std::thread::sleep(Duration::from_millis(100));
            drain(&e.ctx, &mut heard);
        }
        Ok(heard.join(" "))
    }
}

/// (--ignored) Which sounds Windows says he is at, for a sentence nobody hears.
#[cfg(test)]
#[test]
#[ignore]
fn sounds() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let v: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).unwrap();
        let _ = v.SetVolume(0);
        for (lang, text) in [("en", "Hello! My name is Momo, and we are at home."), ("fr", "Bonjour ! Je suis Momo, on fait quoi ce soir ?")] {
            let Some(t) = voice_for(&tokens(SPCAT_VOICES), lang) else { continue };
            let _ = v.SetVoice(&t);
            let w: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            let t0 = Instant::now();
            v.Speak(PCWSTR(w.as_ptr()), SPF_ASYNC.0 as u32, None).unwrap();
            let (mut last, mut out) = (-1, vec![]);
            while t0.elapsed() < Duration::from_secs(8) {
                let mut st = SPVOICESTATUS::default();
                v.GetStatus(&mut st, std::ptr::null_mut()).unwrap();
                if st.VisemeId.0 != last {
                    last = st.VisemeId.0;
                    out.push(format!("{:.2} {:?}", t0.elapsed().as_secs_f32(), crate::mouth::of_viseme(last)));
                }
                if st.dwRunningState == 1 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            println!("{lang} {:.1} s: {}", t0.elapsed().as_secs_f32(), out.join(", "));
        }
    }
}

/// (SPOKEN=dir, --ignored) His voice into a file, and when each sound comes: for a film of him talking.
#[cfg(test)]
#[test]
#[ignore]
fn spoken() {
    let Ok(dir) = std::env::var("SPOKEN") else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        for (n, text) in crate::live_film::LINES.iter().enumerate() {
            let v: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).unwrap();
            v.SetVoice(&voice_for(&tokens(SPCAT_VOICES), language_of(text)).unwrap()).unwrap();
            let st: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL).unwrap();
            let id = windows::core::GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
            let form = windows::Win32::Media::Audio::WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 22050, nAvgBytesPerSec: 44100, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            let w: Vec<u16> = format!("{dir}/line{n}.wav").replace('/', "\\").encode_utf16().chain(Some(0)).collect();
            st.BindToFile(PCWSTR(w.as_ptr()), SPFM_CREATE_ALWAYS, Some(&id), Some(&form), 0).unwrap();
            v.SetOutput(&st, true).unwrap();
            let x: Vec<u16> = format!("<pitch absmiddle=\"6\"><rate absspeed=\"1\">{}</rate></pitch>", xml_escape(text)).encode_utf16().chain(Some(0)).collect();
            v.Speak(PCWSTR(x.as_ptr()), SPF_IS_XML.0 as u32, None).unwrap();
            v.SetOutput(None, true).unwrap();
            let _ = st.Close();
            // the first moment one hears something in it
            let wav = std::fs::read(format!("{dir}/line{n}.wav")).unwrap();
            let loud = wav[46..].chunks_exact(2).position(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs() > 500).unwrap_or(0) as f32 / 22050.0;
            // once more to the loudspeaker, without a sound: only there it says where it is
            v.SetOutput(None, true).unwrap();
            v.SetVolume(0).unwrap();
            v.Speak(PCWSTR(x.as_ptr()), (SPF_IS_XML.0 | SPF_ASYNC.0) as u32, None).unwrap();
            let (t0, mut first, mut last, mut out) = (Instant::now(), None, 0, String::from("0.0 0\n"));
            while t0.elapsed() < Duration::from_secs(12) {
                let mut s = SPVOICESTATUS::default();
                v.GetStatus(&mut s, std::ptr::null_mut()).unwrap();
                let at = t0.elapsed().as_secs_f32();
                if s.VisemeId.0 != last {
                    last = s.VisemeId.0;
                    let from = *first.get_or_insert(at);
                    out += &format!("{:.3} {last}\n", at - from + loud);
                }
                if s.dwRunningState == 1 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            println!("{n}: {} sounds", out.lines().count());
            std::fs::write(format!("{dir}/line{n}.txt"), out).unwrap();
        }
    }
}
