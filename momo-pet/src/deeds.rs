//! The things Momo does around the computer when you ask, files aside (tasks.rs): a timer, the
//! sound, the music, a picture of the screen, clearing the desktop, locking it, a check-up.
//! Read from plain words, without the model: at once, and always the same.

use crate::hands::{plain, Hands};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Timer(u32),
    NoTimer,
    Volume(u8),
    Louder,
    Softer,
    Mute(bool),
    Play,
    Pause,
    Next,
    Back,
    Shot,
    Clear,
    Lock,
    Report,
    Party,
    /// to the Code window: Python from zero
    Learn,
}

/// What came of it: what he says, and the scene he plays (fx.rs).
pub struct Done {
    pub text: String,
    pub scene: &'static str,
}

static TIMERS: Mutex<Vec<(Instant, u32, bool)>> = Mutex::new(Vec::new());

fn timers() -> std::sync::MutexGuard<'static, Vec<(Instant, u32, bool)>> {
    TIMERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Seconds: "10 minutes", "1 h 30", "half an hour", "90 s".
pub fn span(low: &str) -> Option<u32> {
    if ["half an hour", "half hour", "demi heure"].iter().any(|s| low.contains(s)) {
        return Some(1800);
    }
    // ("10min" is "10 min")
    let mut spaced = String::new();
    let mut was_digit = false;
    for c in low.chars() {
        if was_digit != c.is_ascii_digit() && c != ' ' {
            spaced.push(' ');
        }
        was_digit = c.is_ascii_digit();
        spaced.push(c);
    }
    let w: Vec<&str> = spaced.split_whitespace().collect();
    let (mut total, mut last) = (0u32, 0u32);
    let mut i = 0;
    while i < w.len() {
        let n = match w[i] {
            "a" | "an" | "one" | "un" | "une" => Some(1),
            "two" | "deux" => Some(2),
            "three" | "trois" => Some(3),
            "five" | "cinq" => Some(5),
            "ten" | "dix" => Some(10),
            x => x.parse::<u32>().ok(),
        };
        if let Some(n) = n.filter(|n| *n <= 100_000) {
            let unit = match w.get(i + 1).copied().unwrap_or("") {
                "s" | "sec" | "secs" | "second" | "seconds" | "seconde" | "secondes" => 1,
                "m" | "mn" | "min" | "mins" | "minute" | "minutes" => 60,
                "h" | "hr" | "hour" | "hours" | "heure" | "heures" => 3600,
                // ("1 h 30")
                _ if last == 3600 => 60,
                _ => 0,
            };
            total = total.saturating_add(n.saturating_mul(unit));
            last = unit;
        }
        i += 1;
    }
    (1..=86_400).contains(&total).then_some(total)
}

/// What you ask for, when it is one of these.
pub fn read(text: &str) -> Option<Deed> {
    let low = plain(text);
    let words: Vec<&str> = low.split(' ').filter(|w| !matches!(*w, "please" | "momo" | "hey" | "can" | "could" | "you" | "stp" | "peux" | "tu")).collect();
    // (a longer sentence is about something else)
    if words.is_empty() || words.len() > 10 {
        return None;
    }
    let s = words.join(" ");
    let has = |v: &[&str]| v.iter().any(|w| words.contains(w));
    let is = |v: &[&str]| v.contains(&s.as_str());
    let pc = has(&["pc", "computer", "laptop", "ordinateur", "ordi"]);
    let memory = has(&["ram", "memory", "memoire"]);
    let back = has(&["background", "arriere"]);
    if (memory && has(&["using", "uses", "use", "eating", "eats", "taking", "free", "much", "check", "clean", "consuming", "full", "consomme", "utilise", "prend", "mange", "libere", "liberer", "vide", "nettoie", "combien", "pleine"]) && !has(&["my", "file", "folder", "remember"]) || memory && has(&["ram"]))
        || (pc && has(&["slow", "lent", "lente", "rame", "lags", "lagging"]))
        || (back && has(&["running", "apps", "applis", "applications", "what", "check", "close", "ferme", "tourne"]))
        || is(&["what is running", "what s running", "check everything", "close unused apps", "close what i don t use", "close what i don t need", "qu est ce qui tourne", "ferme ce qui ne sert pas", "ferme les applis inutiles"])
    {
        return Some(Deed::Report);
    }
    if has(&["remind", "rappelle", "note", "why", "pourquoi"]) {
        return None;
    }
    if has(&["timer", "minuteur", "countdown", "minuterie"]) {
        if has(&["stop", "cancel", "remove", "arrete", "annule", "enleve"]) {
            return Some(Deed::NoTimer);
        }
        return span(&s).map(Deed::Timer);
    }
    let sound = has(&["volume", "sound", "son"]);
    if sound && words.len() <= 8 {
        if let Some(n) = words.iter().find_map(|w| w.parse::<u8>().ok()).filter(|n| *n <= 100) {
            return Some(Deed::Volume(n));
        }
    }
    if is(&["unmute", "turn the sound on", "turn the sound back on", "sound on", "remets le son", "allume le son", "active le son"]) {
        return Some(Deed::Mute(false));
    }
    if is(&["mute", "mute it", "mute the sound", "mute the pc", "turn off the sound", "turn the sound off", "sound off", "coupe le son", "mets en sourdine", "muet"]) {
        return Some(Deed::Mute(true));
    }
    if is(&["louder", "turn it up", "volume up", "plus fort"]) || (sound && has(&["up", "raise", "increase", "louder", "monte", "augmente"])) {
        return Some(Deed::Louder);
    }
    if is(&["quieter", "softer", "turn it down", "volume down", "moins fort"]) || (sound && has(&["down", "lower", "decrease", "quieter", "baisse", "diminue"])) {
        return Some(Deed::Softer);
    }
    if is(&["pause", "pause it", "pause the music", "pause the song", "pause music", "stop the music", "stop music", "mets en pause", "pause la musique", "mets la musique en pause", "arrete la musique", "coupe la musique"]) {
        return Some(Deed::Pause);
    }
    if is(&["play", "resume", "play music", "play the music", "play some music", "resume the music", "start the music", "start the music again", "restart the music", "mets de la musique", "mets la musique", "joue la musique", "remets la musique", "relance la musique", "lance la musique"]) {
        return Some(Deed::Play);
    }
    if is(&["next", "skip", "next song", "next track", "skip this song", "skip the song", "skip song", "chanson suivante", "musique suivante", "suivante", "passe la chanson", "passe a la suivante"]) {
        return Some(Deed::Next);
    }
    if is(&["previous", "previous song", "last song", "chanson precedente", "musique precedente", "precedente"]) {
        return Some(Deed::Back);
    }
    if has(&["screenshot", "screenshots", "screenshoot"]) && !has(&["find", "open", "move", "delete", "where", "zip", "copy", "rename", "put", "show", "trouve", "ouvre", "deplace", "supprime", "mets", "how", "my", "the", "mes", "les"])
        || is(&["capture d ecran", "fais une capture d ecran", "fais une capture", "prends une capture d ecran", "prends une photo de l ecran", "take a picture of my screen", "take a picture of the screen", "photo", "cheese"])
    {
        return Some(Deed::Shot);
    }
    if is(&["show the desktop", "show my desktop", "show desktop", "minimize everything", "minimize all", "minimize all windows", "hide everything", "hide all windows", "clear the screen", "montre le bureau", "affiche le bureau", "reduis tout", "cache tout", "reduis toutes les fenetres"]) {
        return Some(Deed::Clear);
    }
    if is(&["lock the pc", "lock my pc", "lock the computer", "lock my computer", "lock the screen", "lock my screen", "verrouille le pc", "verrouille l ecran", "verrouille mon pc", "verrouille l ordinateur"]) {
        return Some(Deed::Lock);
    }
    if (pc && has(&["how", "status", "check", "health", "etat", "comment", "verifie"]) && !has(&["file", "folder", "fichier", "dossier", "to"]))
        || (has(&["battery", "batterie"]) && (has(&["how", "much", "level", "combien", "niveau", "reste"]) || words.len() <= 2))
        || (has(&["space", "storage", "place"]) && has(&["how", "combien"]) && has(&["left", "free", "reste", "disk", "disque"]))
    {
        return Some(Deed::Report);
    }
    if is(&["teach me to code", "teach me how to code", "teach me coding", "teach me python", "teach me programming", "teach me to program", "learn to code", "learn coding", "learn python", "i want to learn to code", "i want to learn how to code", "i want to learn coding", "i want to learn python", "i want to code", "let s code", "lets code", "help me learn to code", "help me learn python", "help me learn coding", "open code", "open the code window", "coding lesson", "python lesson", "apprends moi a coder", "apprends moi le python", "apprends moi python", "apprends moi a programmer", "je veux apprendre a coder", "je veux apprendre python", "je veux apprendre le python", "je veux apprendre a programmer", "je veux coder", "on code", "apprendre a coder"]) {
        return Some(Deed::Learn);
    }
    is(&["party", "lets party", "let s party", "celebrate", "dance", "dance for me", "danse", "fais la fete", "fete", "on fait la fete"]).then_some(Deed::Party)
}

/// What his model read, when it is one of these said another way.
pub fn from(r: &crate::mind::Read, text: &str) -> Option<Deed> {
    if r.sure < 0.6 {
        return None;
    }
    let low = plain(text);
    // ("don't lock it")
    if low.split(' ').any(|w| matches!(w, "never" | "jamais")) || crate::talk::refuses(&low) {
        return None;
    }
    // ("play with me" isn't about music)
    if r.want == "play" && ["with me", "with you", "avec moi", "with us"].iter().any(|w| low.contains(w)) {
        return None;
    }
    Some(match &*r.want {
        "timer" => Deed::Timer(span(&plain(&r.joined('W'))).or_else(|| span(&low))?),
        "no_timer" => Deed::NoTimer,
        "volume" if !["vol", "son", "sound", "audio", "loud", "fort"].iter().any(|w| low.contains(w)) => return None,
        "volume" => Deed::Volume(low.split(' ').find_map(|w| w.parse::<u8>().ok()).filter(|n| *n <= 100)?),
        "louder" => Deed::Louder,
        "softer" => Deed::Softer,
        "mute" => Deed::Mute(true),
        "unmute" => Deed::Mute(false),
        "play" => Deed::Play,
        "pause" => Deed::Pause,
        "next" => Deed::Next,
        "back" => Deed::Back,
        "shot" => Deed::Shot,
        "desktop" => Deed::Clear,
        // (it closes what you are looking at: only when it is plain)
        "lock" if r.sure > 0.8 => Deed::Lock,
        "report" => Deed::Report,
        "party" => Deed::Party,
        _ => return None,
    })
}

fn long(secs: u32, fr: bool) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let mut v = Vec::new();
    for (n, en, f) in [(h, "hour", "heure"), (m, "minute", "minute"), (s, "second", "seconde")] {
        if n > 0 {
            v.push(format!("{n} {}{}", if fr { f } else { en }, if n > 1 { "s" } else { "" }));
        }
    }
    v.join(" ")
}

/// The next timer to ring, as it stands on his sign: "4:32".
pub fn countdown() -> Option<String> {
    let left = timers().iter().map(|t| t.0).min()?.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u32;
    Some(if left >= 3600 { format!("{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60) } else { format!("{}:{:02}", left / 60, left % 60) })
}

/// A timer that has just run out: what he says.
pub fn rings() -> Option<String> {
    let mut t = timers();
    let i = t.iter().position(|t| Instant::now() >= t.0)?;
    let (_, secs, fr) = t.remove(i);
    Some(if fr { format!("Dring ! Les {} sont passées !", long(secs, true)) } else { format!("Ring ring! Your {} are up!", long(secs, false)) })
}

/// The alarm clock rings: Windows' own alarm sound, over and over, for two minutes at most.
static ALARM: Mutex<Option<Instant>> = Mutex::new(None);

pub fn alarm() -> bool {
    use windows::Win32::Media::Audio::*;
    let dir = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into());
    let file: Vec<u16> = format!("{dir}\\Media\\Alarm01.wav").encode_utf16().chain([0]).collect();
    // (without that file: Windows' own beep, once in the while)
    let ok = unsafe { PlaySoundW(windows::core::PCWSTR(file.as_ptr()), None, SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT) }.as_bool();
    *ALARM.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    ok
}

/// Asked every moment: it stops when you touch the mouse or the keyboard. `idle`: seconds since you did.
pub fn alarm_ends(idle: f32) {
    let mut a = ALARM.lock().unwrap_or_else(|e| e.into_inner());
    let Some(t) = *a else { return };
    let on = t.elapsed().as_secs_f32();
    // (what you were doing when it began doesn't count)
    if on > 120.0 || (on > 4.0 && idle < on - 3.0) {
        *a = None;
        unsafe {
            let _ = windows::Win32::Media::Audio::PlaySoundW(windows::core::PCWSTR::null(), None, windows::Win32::Media::Audio::SND_FLAGS(0));
        }
    }
}

/// Does it. `before` runs right before a picture of the screen (he puts his bubble away).
pub fn act(d: Deed, fr: bool, before: &dyn Fn()) -> Done {
    let t = |en: String, f: String| if fr { f } else { en };
    let say = |text: String, scene| Done { text, scene };
    // (testing: he says what he would do, and leaves your sound and screen alone)
    if std::env::var_os("MOMO_HOME").is_some() && !matches!(d, Deed::Timer(_) | Deed::NoTimer) {
        return say(format!("(would do {d:?})"), "");
    }
    let sorry = |what: &str| say(t(format!("Hmm, that didn't work ({what})."), format!("Hmm, ça n'a pas marché ({what}).")), "offline");
    match d {
        Deed::Timer(secs) => {
            timers().push((Instant::now() + Duration::from_secs(secs as u64), secs, fr));
            say(t(format!("Timer set: {}. I'm watching the clock!", long(secs, false)), format!("Minuteur lancé : {}. Je surveille l'heure !", long(secs, true))), "hour")
        }
        Deed::NoTimer => {
            let n = std::mem::take(&mut *timers()).len();
            say(if n > 0 { t("Okay, no more timer.".into(), "D'accord, plus de minuteur.".into()) } else { t("There's no timer running.".into(), "Il n'y a pas de minuteur en cours.".into()) }, "quiet")
        }
        Deed::Volume(_) | Deed::Louder | Deed::Softer | Deed::Mute(_) => match sound(d) {
            Ok((_, true)) => say(t("Shhh. The sound is off.".into(), "Chut. Le son est coupé.".into()), "quiet"),
            Ok((v, _)) => say(t(format!("The sound is at {v} %."), format!("Le son est à {v} %.")), if matches!(d, Deed::Softer) { "quiet" } else { "loud" }),
            Err(_) => sorry(&t("no speakers?".into(), "pas de haut-parleurs ?".into())),
        },
        Deed::Play | Deed::Pause | Deed::Next | Deed::Back => match music(d) {
            Some(true) => match d {
                Deed::Pause => say(t("Paused.".into(), "En pause.".into()), "quiet"),
                Deed::Next => say(t("Next one!".into(), "La suivante !".into()), "loud"),
                Deed::Back => say(t("Back to the one before!".into(), "On revient à celle d'avant !".into()), "loud"),
                _ => say(t("Music!".into(), "Musique !".into()), "loud"),
            },
            Some(false) => sorry(&t("the music app didn't listen".into(), "l'appli de musique n'a pas écouté".into())),
            None => say(t("There's no music app open. Say \"open Spotify\" first.".into(), "Aucune appli de musique n'est ouverte. Dis d'abord « ouvre Spotify ».".into()), "explore"),
        },
        Deed::Shot => {
            before();
            std::thread::sleep(Duration::from_millis(1300));
            match shot() {
                Some(p) => {
                    let at = Hands::new().say(&p);
                    crate::tasks::made(p);
                    say(t(format!("Got it! It's {at}."), format!("C'est dans la boîte ! C'est {at}.")), "photo")
                }
                None => sorry(&t("no picture".into(), "pas d'image".into())),
            }
        }
        Deed::Clear => {
            use windows::Win32::UI::WindowsAndMessaging::*;
            // (what the taskbar's own "show the desktop" does)
            let ok = unsafe { FindWindowW(windows::core::w!("Shell_TrayWnd"), None).is_ok_and(|h| PostMessageW(Some(h), WM_COMMAND, WPARAM(419), LPARAM(0)).is_ok()) };
            if ok { say(t("All swept aside! Your windows wait in the taskbar.".into(), "Tout est balayé ! Tes fenêtres attendent dans la barre des tâches.".into()), "sweep") } else { sorry("desktop") }
        }
        Deed::Lock => match unsafe { windows::Win32::System::Shutdown::LockWorkStation() } {
            Ok(()) => say(t("Locked. I'll keep watch!".into(), "Verrouillé. Je monte la garde !".into()), "quiet"),
            Err(_) => sorry("lock"),
        },
        Deed::Report => say(report(fr) + &crate::care::check(fr), "report"),
        Deed::Learn => {
            if crate::ws::to_hub(serde_json::json!({ "do": "code" })) {
                say(t("Let's go! I'll sit beside you. Press \"Ask Momo\" when you're stuck.".into(), "C'est parti ! Je m'assois à côté de toi. Appuie sur « Ask Momo » si tu bloques.".into()), "code")
            } else {
                say(t("The lessons are in Desktop Hub's Code window, and I can't reach Desktop Hub just now.".into(), "Les leçons sont dans la fenêtre Code de Desktop Hub, et je n'arrive pas à le joindre pour l'instant.".into()), "")
            }
        }
        Deed::Party => say(t("Party time!".into(), "C'est la fête !".into()), "party"),
    }
}

/// Free on the disk, in GB.
pub fn room() -> Option<u64> {
    let mut free = 0u64;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(windows::core::w!("C:\\"), Some(&mut free), None, None) }.ok()?;
    Some(free >> 30)
}

/// (how loud now, muted)
fn sound(d: Deed) -> windows::core::Result<(u8, bool)> {
    use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let v: IAudioEndpointVolume = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let now = v.GetMasterVolumeLevelScalar()?;
        let want = match d {
            Deed::Volume(n) => n as f32 / 100.0,
            Deed::Louder => (now + 0.15).min(1.0),
            Deed::Softer => (now - 0.15).max(0.0),
            _ => now,
        };
        let none = std::ptr::null();
        v.SetMute(d == Deed::Mute(true), none)?;
        if want != now {
            v.SetMasterVolumeLevelScalar(want, none)?;
        }
        Ok(((v.GetMasterVolumeLevelScalar()? * 100.0).round() as u8, v.GetMute()?.as_bool()))
    }
}

/// `None`: nothing there that plays.
fn music(d: Deed) -> Option<bool> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as M;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let s = M::RequestAsync().ok()?.get().ok()?.GetCurrentSession().ok()?;
    let r = match d {
        Deed::Play => s.TryPlayAsync(),
        Deed::Pause => s.TryPauseAsync(),
        Deed::Next => s.TrySkipNextAsync(),
        _ => s.TrySkipPreviousAsync(),
    };
    Some(r.and_then(|r| r.get()).unwrap_or(false))
}

/// The screen your pointer is on, as a picture in Pictures\Screenshots.
fn shot() -> Option<std::path::PathBuf> {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let dir = Hands::new().known("pictures")?.join("Screenshots");
    std::fs::create_dir_all(&dir).ok()?;
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let to = dir.join(format!("Momo {}-{:02}-{:02} {:02}{:02}{:02}.png", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond));
    let (w, h, mut px);
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi).ok().ok()?;
        let r = mi.rcMonitor;
        (w, h) = (r.right - r.left, r.bottom - r.top);
        px = vec![0u8; (w * h * 4) as usize];
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let was = SelectObject(dc, bmp.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY).is_ok();
        SelectObject(dc, was);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let n = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        if !ok || n == 0 {
            return None;
        }
    }
    let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0]]).collect();
    image::save_buffer(&to, &rgb, w as u32, h as u32, image::ColorType::Rgb8).ok()?;
    Some(to)
}

fn report(fr: bool) -> String {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut v = Vec::new();
    if let Some((pct, ac)) = crate::life::battery() {
        v.push(match (fr, ac) {
            (false, true) => format!("battery {pct} %, plugged in"),
            (false, false) => format!("battery {pct} %"),
            (true, true) => format!("batterie {pct} %, branchée"),
            (true, false) => format!("batterie {pct} %"),
        });
    }
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() {
        v.push(if fr { format!("mémoire utilisée à {} %", m.dwMemoryLoad) } else { format!("memory {} % used", m.dwMemoryLoad) });
    }
    let (mut free, mut all) = (0u64, 0u64);
    if unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(windows::core::w!("C:\\"), Some(&mut free), Some(&mut all), None) }.is_ok() {
        let g = 1u64 << 30;
        v.push(if fr { format!("{} Go libres sur {}", free / g, all / g) } else { format!("{} GB free of {}", free / g, all / g) });
    }
    let tight = m.dwMemoryLoad > 88 || free < 15 << 30;
    let end = match (fr, tight) {
        (false, false) => " All good! \u{1F43E}",
        (false, true) => " It's getting a bit tight in here.",
        (true, false) => " Tout va bien ! \u{1F43E}",
        (true, true) => " Ça commence à être serré ici.",
    };
    format!("{}: {}.{end}", if fr { "J'ai fait le tour" } else { "I had a look around" }, v.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_are_enough() {
        for (s, d) in [
            ("Set a timer for 10 minutes", Deed::Timer(600)),
            ("timer 90s", Deed::Timer(90)),
            ("mets un minuteur de 1h30", Deed::Timer(5400)),
            ("minuteur 5 min stp", Deed::Timer(300)),
            ("stop the timer", Deed::NoTimer),
            ("volume 40%", Deed::Volume(40)),
            ("mets le son à 30", Deed::Volume(30)),
            ("Louder!", Deed::Louder),
            ("baisse le son", Deed::Softer),
            ("coupe le son", Deed::Mute(true)),
            ("pause the music", Deed::Pause),
            ("chanson suivante", Deed::Next),
            ("take a screenshot", Deed::Shot),
            ("fais une capture d'écran", Deed::Shot),
            ("show the desktop", Deed::Clear),
            ("how is my pc?", Deed::Report),
            ("il reste combien de batterie ?", Deed::Report),
            ("let's party", Deed::Party),
            ("teach me to code", Deed::Learn),
            ("can you teach me python?", Deed::Learn),
            ("apprends-moi à coder", Deed::Learn),
            ("what's using my RAM?", Deed::Report),
            ("free some memory", Deed::Report),
            ("why is my pc so slow", Deed::Report),
            ("qu'est-ce qui tourne en arrière-plan ?", Deed::Report),
        ] {
            assert_eq!(read(s), Some(d), "{s}");
        }
        for s in ["remind me in 10 minutes to call Sam", "move my screenshots to documents", "how are you?", "play with me", "open my pc folder", "what's the next thing on my list", "find the timer file", "yes", "stop", "open my memory folder"] {
            assert_eq!(read(s), None, "{s}");
        }
    }

    /// It starts, and stops at once: `cargo test alarm_rings -- --ignored`
    #[test]
    #[ignore]
    fn alarm_rings() {
        assert!(alarm());
        *ALARM.lock().unwrap() = Some(Instant::now() - Duration::from_secs(121));
        alarm_ends(0.0);
        assert!(ALARM.lock().unwrap().is_none());
    }
}
