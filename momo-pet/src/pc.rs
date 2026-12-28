//! What Momo does to the computer itself, with words of yours in it or a question first: closing
//! an app, looking something up on the web, the screen's brightness, dark mode, sleep, restart,
//! the Recycle Bin. What can't be taken back is only done after a yes (tasks.rs, Pending::Pc).

use crate::hands::{fits, plain};
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
use windows::core::{w, BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Pc {
    /// these windows: what the app is called
    Close(Vec<isize>, String),
    /// what to look for, on YouTube
    Web(String, bool),
    Bright(u8),
    /// so much more, or less
    Light(i8),
    Dark(bool),
    Sleep,
    Off,
    Restart,
    EmptyBin,
}

pub enum Said {
    Now(String),
    /// only after a yes
    Ask(Pc, String),
}

/// The app he opened last ("close it").
static APP: Mutex<String> = Mutex::new(String::new());

pub fn opened(name: &str) {
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = name.into();
}

fn t(fr: bool, en: String, f: String) -> String {
    if fr { f } else { en }
}

/// (testing: he says what he would do, and leaves the PC alone)
fn testing() -> bool {
    std::env::var_os("MOMO_HOME").is_some()
}

/// What his model read, when it is one of these.
pub fn from(r: &crate::mind::Read, text: &str, fr: bool) -> Option<Said> {
    let low = plain(text);
    // (closing asks first, so he may be less sure of it)
    if r.sure < if r.want == "close" { 0.45 } else { 0.6 } || low.split(' ').any(|w| matches!(w, "never" | "jamais")) || crate::talk::refuses(&low) {
        return None;
    }
    let pc = match &*r.want {
        "close" => return Some(close(&r.whole('I'), fr)),
        "web" => {
            let q = r.whole('I');
            if q.trim().is_empty() {
                return Some(Said::Now(t(fr, "Look up what? For example \"search the web for pancake recipes\".".into(), "Chercher quoi ? Par exemple « cherche des recettes de crêpes sur internet ».".into())));
            }
            Pc::Web(q.trim().into(), low.contains("youtube") && !plain(&q).contains("youtube"))
        }
        "brightness" => Pc::Bright(low.split(' ').find_map(|w| w.parse::<u8>().ok()).filter(|n| *n <= 100)?),
        "brighter" => Pc::Light(20),
        "dimmer" => Pc::Light(-20),
        "dark" => Pc::Dark(true),
        "light" => Pc::Dark(false),
        "sleep" if r.sure > 0.8 => Pc::Sleep,
        "shutdown" => return Some(Said::Ask(Pc::Off, t(fr, "Turn the PC off? Apps with unsaved work get to ask you first.".into(), "J'éteins le PC ? Les applis avec du travail non enregistré te le demanderont d'abord.".into()))),
        "restart" => return Some(Said::Ask(Pc::Restart, t(fr, "Restart the PC? Apps with unsaved work get to ask you first.".into(), "Je redémarre le PC ? Les applis avec du travail non enregistré te le demanderont d'abord.".into()))),
        "empty_bin" => return Some(bin(fr)),
        _ => return None,
    };
    Some(Said::Now(act(pc, fr)))
}

/// Does it.
pub fn act(p: Pc, fr: bool) -> String {
    if testing() {
        return format!("(would do {p:?})");
    }
    let sorry = || t(fr, "Hmm, Windows didn't let me do that.".into(), "Hmm, Windows ne m'a pas laissé faire.".into());
    match p {
        Pc::Close(windows, name) => {
            // (as its X does: the app may still ask to save)
            for h in windows {
                unsafe {
                    let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            t(fr, format!("Closing {name}. If it has something to save, it will ask you."), format!("Je ferme {name}. S'il y a quelque chose à enregistrer, l'appli te le demandera."))
        }
        Pc::Web(q, tube) => {
            let url = address(&q, tube);
            let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
            let r = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL) };
            if r.0 as isize > 32 { t(fr, format!("Looking up \"{q}\" for you!"), format!("Je cherche « {q} » pour toi !")) } else { sorry() }
        }
        Pc::Bright(_) | Pc::Light(_) => match bright(&p) {
            Some(n) => t(fr, format!("The screen is at {n} %."), format!("L'écran est à {n} %.")),
            None => t(fr, "I can't change the brightness of this screen: use its own buttons.".into(), "Je ne peux pas régler la luminosité de cet écran : utilise ses boutons.".into()),
        },
        Pc::Dark(on) => match dark(on) {
            true if on => t(fr, "Dark mode is on. Cosy!".into(), "Mode sombre activé. Tout doux !".into()),
            true => t(fr, "Light mode is on. Bright!".into(), "Mode clair activé. Ça brille !".into()),
            false => sorry(),
        },
        Pc::Sleep => {
            // (after his answer was seen)
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(2));
                unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) }
            });
            t(fr, "Good night, PC. See you soon!".into(), "Bonne nuit, le PC. À tout de suite !".into())
        }
        Pc::Off | Pc::Restart => {
            // (/t 0: with a delay Windows would close everything by force)
            let ok = quiet("shutdown.exe").args([if p == Pc::Off { "/s" } else { "/r" }, "/t", "0"]).status().is_ok_and(|s| s.success());
            if ok { t(fr, "See you soon!".into(), "À bientôt !".into()) } else { sorry() }
        }
        Pc::EmptyBin => {
            let ok = unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND).is_ok() };
            if ok { t(fr, "\u{2713} The Recycle Bin is empty.".into(), "\u{2713} La corbeille est vide.".into()) } else { sorry() }
        }
    }
}

fn quiet(exe: &str) -> std::process::Command {
    let mut c = std::process::Command::new(exe);
    c.creation_flags(0x0800_0000); // no black window
    c
}

fn address(q: &str, tube: bool) -> String {
    let mut s = String::from(if tube { "https://www.youtube.com/results?search_query=" } else { "https://www.google.com/search?q=" });
    for b in q.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => s.push(b as char),
            b' ' => s.push('+'),
            _ => s += &format!("%{b:02X}"),
        }
    }
    s
}

/// The laptop's own screen (others don't listen): how bright it is now.
fn bright(p: &Pc) -> Option<u8> {
    let want = match p {
        Pc::Bright(n) => n.to_string(),
        Pc::Light(d) => format!("$b.CurrentBrightness + ({d})"),
        _ => return None,
    };
    let script = format!(
        "$ErrorActionPreference='Stop'; $b = Get-CimInstance -Namespace root/WMI WmiMonitorBrightness | Select-Object -First 1; $n = [Math]::Max(5, [Math]::Min(100, {want})); \
         Get-CimInstance -Namespace root/WMI WmiMonitorBrightnessMethods | Select-Object -First 1 | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=[uint32]1; Brightness=[byte]$n}} | Out-Null; $n"
    );
    let out = quiet("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]).output().ok()?;
    if out.status.success() { String::from_utf8_lossy(&out.stdout).trim().parse().ok() } else { None }
}

fn dark(on: bool) -> bool {
    use windows::Win32::System::Registry::*;
    let v: u32 = !on as u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    unsafe {
        let mut ok = true;
        for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
            ok &= RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&v as *const u32 as *const _), 4).is_ok();
        }
        let what = w!("ImmersiveColorSet");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.0 as isize), SMTO_ABORTIFHUNG, 200, None);
        ok
    }
}

fn bin(fr: bool) -> Said {
    let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    if unsafe { SHQueryRecycleBinW(None, &mut i) }.is_ok() && i.i64NumItems == 0 {
        return Said::Now(t(fr, "The Recycle Bin is empty already.".into(), "La corbeille est déjà vide.".into()));
    }
    let (n, size) = (i.i64NumItems, crate::care::size((i.i64Size.max(0) as u64) >> 20, fr));
    Said::Ask(Pc::EmptyBin, t(fr, format!("Empty the Recycle Bin? {n} things ({size}) would be gone for good."), format!("Je vide la corbeille ? {n} éléments ({size}) seraient perdus pour de bon.")))
}

// ------------------------------------------------------------------ closing

struct Win {
    h: isize,
    title: String,
    exe: String,
}

/// The windows you can see, the front one first; not Momo's, the Hub's nor the desktop.
fn windows() -> Vec<Win> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<Win>);
        let mut buf = [0u16; 300];
        let n = GetWindowTextW(h, &mut buf) as usize;
        let mut hidden = 0u32;
        let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut hidden as *mut _ as *mut _, 4);
        if n == 0 || hidden != 0 || !IsWindowVisible(h).as_bool() || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return true.into();
        }
        let mut class = [0u16; 64];
        let c = GetClassNameW(h, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..c]);
        let exe = exe(h);
        if !matches!(&*class, "Progman" | "WorkerW" | "Shell_TrayWnd") && !matches!(&*exe.to_lowercase(), "momo-pet" | "desktop-hub") {
            v.push(Win { h: h.0 as isize, title: String::from_utf16_lossy(&buf[..n]), exe });
        }
        true.into()
    }
    let mut v: Vec<Win> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

fn exe(h: HWND) -> String {
    use windows::Win32::System::Threading::*;
    let mut pid = 0;
    let mut buf = [0u16; 512];
    let mut n = buf.len() as u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if !ok {
            return String::new();
        }
    }
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What an app calls itself: the end of its title ("notes.txt - Notepad"), else its program.
fn called(w: &Win) -> String {
    let last = w.title.rsplit([" - ", " \u{2013} ", " \u{2014} "].into_iter().find(|s| w.title.contains(s)).unwrap_or(" - ")).next().unwrap_or("").trim();
    if last.is_empty() || last.chars().count() > 32 { w.exe.clone() } else { last.into() }
}

fn score(said: &str, w: &Win) -> u32 {
    let said = plain(said);
    // (names people use, which are nowhere on the window)
    let also = match &*said {
        "explorer" | "file explorer" | "explorateur" | "explorateur de fichiers" | "mes dossiers" => "explorer",
        "word" => "winword",
        "powerpoint" => "powerpnt",
        "edge" => "msedge",
        "vscode" | "vs code" | "visual studio code" => "code",
        _ => "",
    };
    if !also.is_empty() && w.exe.eq_ignore_ascii_case(also) {
        return 100;
    }
    [called(w), w.exe.clone()].iter().filter_map(|n| fits(&said, n)).max().unwrap_or(0)
}

fn close(said: &str, fr: bool) -> Said {
    let all = windows();
    let low = plain(said);
    let front = low.split(' ').any(|w| matches!(w, "window" | "fenetre" | "devant" | "front")) || matches!(&*low, "this" | "ca" | "this app" | "that app" | "this program" | "cette appli" | "cette application" | "ce programme");
    let last = APP.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // "close it": what he opened last, else what is in front
    let name = match &*low {
        "it" | "that" | "le" | "la" | "l" if !last.is_empty() => last,
        "" => return Said::Now(t(fr, "Close what? Tell me the app's name.".into(), "Fermer quoi ? Dis-moi le nom de l'appli.".into())),
        "it" | "that" | "le" | "la" | "l" => String::new(),
        _ => crate::tasks::bare(said),
    };
    let (hits, name): (Vec<&Win>, String) = if (front && !all.iter().any(|w| score(&name, w) >= 80)) || name.is_empty() {
        let v: Vec<&Win> = all.iter().filter(|w| unsafe { !IsIconic(HWND(w.h as *mut _)).as_bool() }).take(1).collect();
        let n = v.first().map(|w| called(w)).unwrap_or_default();
        (v, n)
    } else {
        let best = all.iter().map(|w| score(&name, w)).max().unwrap_or(0);
        let v: Vec<&Win> = all.iter().filter(|w| best >= 60 && score(&name, w) == best).collect();
        // (one app, all its windows)
        let one = v.first().map(|w| w.exe.clone()).unwrap_or_default();
        let v: Vec<&Win> = v.into_iter().filter(|w| w.exe == one).collect();
        let n = v.first().map(|w| called(w)).unwrap_or(name);
        (v, n)
    };
    if hits.is_empty() {
        return Said::Now(if name.is_empty() { t(fr, "There's no window open.".into(), "Aucune fenêtre n'est ouverte.".into()) } else { t(fr, format!("I see no window called {name}."), format!("Je ne vois pas de fenêtre {name}.")) });
    }
    let q = match hits.len() {
        1 => t(fr, format!("Close {name}?"), format!("Je ferme {name} ?")),
        n => t(fr, format!("Close {name} ({n} windows)?"), format!("Je ferme {name} ({n} fenêtres) ?")),
    };
    Said::Ask(Pc::Close(hits.iter().map(|w| w.h).collect(), name.clone()), q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_names() {
        assert_eq!(address("crêpes & co", false), "https://www.google.com/search?q=cr%C3%AApes+%26+co");
        assert!(address("cats", true).starts_with("https://www.youtube.com/"));
        let w = |title: &str, exe: &str| Win { h: 1, title: title.into(), exe: exe.into() };
        assert_eq!(called(&w("notes.txt - Notepad", "notepad")), "Notepad");
        assert!(score("word", &w("Letter - Word", "WINWORD")) >= 95);
        assert!(score("spotify", &w("Some Band - Some Song", "Spotify")) >= 95);
        assert_eq!(score("the door", &w("notes.txt - Notepad", "notepad")), 0);
        assert!(matches!(close("no such app at all", false), Said::Now(_)));
    }
}
