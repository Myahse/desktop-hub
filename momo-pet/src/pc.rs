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
    /// "wifi", "bluetooth", "airplane" or "hotspot"
    Radio(&'static str, bool),
    Earbuds(String, bool),
    /// a game, a song, an artist or a playlist (it is a game; it is a playlist)
    Play(String, bool, bool),
    /// these windows, each somewhere on its screen: what they are called
    Place(Vec<(isize, Spot)>, String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Left,
    Right,
    Big,
    Small,
    Front,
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
        w @ ("switch_on" | "switch_off") => {
            let on = w == "switch_on";
            let what = radio(&plain(&r.whole('I')))?;
            // (a wireless mouse or keyboard would go silent too)
            if (what, on) == ("bluetooth", false) || (what, on) == ("airplane", true) {
                let q = if what == "bluetooth" {
                    t(fr, "Turn Bluetooth off? A wireless mouse, keyboard or headset stops with it.".into(), "Je coupe le Bluetooth ? Une souris, un clavier ou un casque sans fil s'arrêterait aussi.".into())
                } else {
                    t(fr, "Airplane mode on? Wi-Fi and Bluetooth go off, with a wireless mouse or keyboard.".into(), "J'active le mode avion ? Le Wi-Fi et le Bluetooth se coupent, avec une souris ou un clavier sans fil.".into())
                };
                return Some(Said::Ask(Pc::Radio(what, on), q));
            }
            Pc::Radio(what, on)
        }
        w @ ("connect" | "disconnect") => {
            let name = r.whole('I');
            if name.trim().is_empty() {
                return Some(Said::Now(t(fr, "Which one? For example \"connect my earbuds\".".into(), "Lequel ? Par exemple « connecte mes écouteurs ».".into())));
            }
            Pc::Earbuds(name.trim().into(), w == "connect")
        }
        "play_it" => {
            let q = title(text).unwrap_or_else(|| r.whole('I'));
            let said = plain(&q);
            if said.is_empty() || ["with me", "with you", "avec moi"].iter().any(|w| low.ends_with(w)) {
                return None;
            }
            // ("play a game", "play with me": which one is yours to say)
            if matches!(&*said, "game" | "a game" | "un jeu" | "jeu" | "something" | "quelque chose") {
                return Some(Said::Now(t(fr, "Which one? Say its name, for example \"play Rocket League\".".into(), "Lequel ? Dis-moi son nom, par exemple « lance Rocket League ».".into())));
            }
            let has = |v: &[&str]| v.iter().any(|w| format!(" {low} ").contains(&format!(" {w} ")));
            let song = has(&["song", "track", "music", "chanson", "morceau", "musique", "titre", "listen", "hear", "ecouter", "entendre"]);
            let game = !song && has(&["game", "jeu", "joue a", "jouer a", "joue au", "jouer au", "jouons a", "jouons au", "let s play", "want to play", "wanna play"]);
            let list = said.contains("playlist");
            let name = if list { list_name(&q) } else { q.trim().to_string() };
            if name.is_empty() {
                return Some(Said::Now(t(fr, "Which playlist? For example \"play my chill playlist\".".into(), "Quelle playlist ? Par exemple « mets ma playlist chill ».".into())));
            }
            Pc::Play(name, game, list)
        }
        w @ ("left" | "right" | "big" | "small" | "front" | "tile") => {
            let v = r.all('I');
            return Some(place(w, &v, fr));
        }
        _ => return None,
    };
    Some(Said::Now(act(pc, fr)))
}

fn radio(said: &str) -> Option<&'static str> {
    let has = |v: &[&str]| v.iter().any(|w| said.contains(w));
    Some(if has(&["bluetooth"]) {
        "bluetooth"
    } else if has(&["wifi", "wi fi"]) {
        "wifi"
    } else if has(&["airplane", "aeroplane", "flight", "avion"]) {
        "airplane"
    } else if has(&["hotspot", "partage de connexion", "point d acces"]) {
        "hotspot"
    } else {
        return None;
    })
}

/// "play something just like this by coldplay": all of it after the verb, whatever a title is made of.
fn title(text: &str) -> Option<String> {
    let mut s = text.trim().trim_end_matches(['.', '!', '?']).trim();
    let cut = |s: &'_ str, w: &str| s.get(..w.len()).is_some_and(|a| a.eq_ignore_ascii_case(w));
    let verb = ["play ", "joue-moi ", "joue moi ", "joue "].into_iter().find(|v| cut(s, v))?;
    s = s[verb.len()..].trim();
    for w in ["me ", "the song ", "the track ", "the game ", "la chanson ", "le morceau ", "le titre ", "au jeu ", "à ", "au "] {
        if cut(s, w) {
            s = s[w.len()..].trim();
        }
    }
    for w in [" please", " pls", " plz", " stp", " svp", " for me", " pour moi", " now"] {
        if let Some(a) = s.len().checked_sub(w.len()).filter(|i| s.is_char_boundary(*i) && s[*i..].eq_ignore_ascii_case(w)) {
            s = s[..a].trim();
        }
    }
    (!s.is_empty()).then(|| s.to_string())
}

/// "my chill playlist": "chill".
fn list_name(said: &str) -> String {
    said.split_whitespace().filter(|w| !matches!(&*plain(w), "playlist" | "my" | "the" | "a" | "ma" | "la" | "une" | "called" | "named")).collect::<Vec<_>>().join(" ")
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
        Pc::Radio(what, on) => {
            let name = match what {
                "wifi" => "Wi-Fi".to_string(),
                "bluetooth" => "Bluetooth".into(),
                "airplane" => t(fr, "Airplane mode".into(), "Mode avion".into()),
                _ => t(fr, "The hotspot".into(), "Partage de connexion".into()),
            };
            match crate::ws::ask_hub(serde_json::json!({ "do": "radio", "what": what, "on": on }), 25) {
                Some(d) if d.on == Some(true) => t(fr, format!("\u{2713} {name} is {}.", if on { "on" } else { "off" }), format!("\u{2713} {name} : {}.", if on { "activé" } else { "désactivé" })),
                Some(_) => sorry(),
                None => no_hub(fr),
            }
        }
        Pc::Earbuds(name, on) => match crate::ws::ask_hub(serde_json::json!({ "do": "earbuds", "name": name, "on": on }), 15) {
            Some(d) => {
                let real = d.text.clone().unwrap_or_default();
                match (d.on == Some(true), d.how.as_deref()) {
                    (true, _) if on => t(fr, format!("Connecting {real}. It can take a few seconds."), format!("Je connecte {real}. Ça peut prendre quelques secondes.")),
                    (true, _) => t(fr, format!("\u{2713} {real} is disconnected."), format!("\u{2713} {real} est déconnecté.")),
                    (_, Some("which")) => t(fr, format!("Which one: {real}?"), format!("Lequel : {real} ?")),
                    (_, Some("none")) => t(fr, "I know no Bluetooth headphones or speaker here. Pair them once in Windows' settings.".into(), "Je ne connais pas de casque ou d'enceinte Bluetooth ici. Associe-les une fois dans les réglages de Windows.".into()),
                    _ => t(fr, format!("{real} doesn't answer. Is it on, and out of its case?"), format!("{real} ne répond pas. Est-ce allumé, et sorti de son boîtier ?")),
                }
            }
            None => no_hub(fr),
        },
        Pc::Play(name, game, list) => match crate::ws::ask_hub(serde_json::json!({ "do": "play", "name": name, "game": game, "list": list }), 45) {
            Some(d) => {
                let real = d.text.clone().unwrap_or_default();
                match (d.on == Some(true), d.how.as_deref()) {
                    (true, Some("game")) => t(fr, format!("Starting {real}. Have fun!"), format!("Je lance {real}. Amuse-toi bien !")),
                    (true, _) => t(fr, format!("Playing {real}!"), format!("Je joue {real} !")),
                    (_, Some("not_here")) => t(fr, format!("{real} is yours, but it isn't installed."), format!("{real} est à toi, mais n'est pas installé.")),
                    (_, Some("no_game")) => t(fr, format!("I don't see a game called {real} on this PC."), format!("Je ne vois pas de jeu {real} sur ce PC.")),
                    (_, Some("no_spotify")) => t(fr, format!("Spotify isn't on this PC. Say \"search {real} on YouTube\" instead?"), format!("Spotify n'est pas sur ce PC. Dis plutôt « cherche {real} sur YouTube » ?")),
                    _ => t(fr, format!("I couldn't get {real} to play."), format!("Je n'ai pas réussi à jouer {real}.")),
                }
            }
            None => no_hub(fr),
        },
        Pc::Place(all, name) => {
            for (h, s) in &all {
                put(HWND(*h as *mut _), *s);
            }
            match all.last().map(|x| x.1) {
                Some(Spot::Small) => t(fr, format!("{name} waits in the taskbar."), format!("{name} attend dans la barre des tâches.")),
                Some(Spot::Big) => t(fr, format!("{name}, nice and big!"), format!("{name}, en grand !")),
                Some(Spot::Front) => t(fr, format!("Here's {name}!"), format!("Voilà {name} !")),
                Some(Spot::Left) => t(fr, format!("{name}, on the left."), format!("{name}, à gauche.")),
                _ if all.len() == 2 => t(fr, format!("Side by side: {name}."), format!("Côte à côte : {name}.")),
                _ => t(fr, format!("{name}, on the right."), format!("{name}, à droite.")),
            }
        }
        Pc::EmptyBin => {
            let ok = unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND).is_ok() };
            if ok { t(fr, "\u{2713} The Recycle Bin is empty.".into(), "\u{2713} La corbeille est vide.".into()) } else { sorry() }
        }
    }
}

fn no_hub(fr: bool) -> String {
    t(fr, "Desktop Hub does that for me, and it isn't answering right now.".into(), "C'est Desktop Hub qui fait ça pour moi, et il ne répond pas en ce moment.".into())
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

/// A game (or something as heavy) is running: one that fills the screen, or any program that
/// holds more than 4 GB, wherever its window is. Looked up every two seconds at most.
pub fn game_on() -> bool {
    use std::time::{Duration, Instant};
    static LAST: std::sync::Mutex<Option<(Instant, bool)>> = std::sync::Mutex::new(None);
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = l.filter(|l| l.0.elapsed() < Duration::from_secs(2)) {
        return v;
    }
    // (with a taskbar that hides, any maximized window covers the screen: that is no game)
    let front = unsafe { GetForegroundWindow() };
    let v = crate::eyes::fullscreen(front) && !unsafe { IsZoomed(front) }.as_bool() || heaviest() > 4 << 30;
    *l = Some((Instant::now(), v));
    v
}

/// A big game runs, in front or not: whatever he does by himself behind your windows waits.
/// (a film over the whole screen is none)
pub fn big_game() -> bool {
    use std::time::{Duration, Instant};
    static LAST: std::sync::Mutex<Option<(Instant, bool)>> = std::sync::Mutex::new(None);
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = l.filter(|l| l.0.elapsed() < Duration::from_secs(3)) {
        return v;
    }
    let front = unsafe { GetForegroundWindow() };
    let from_a_shop = || program(front).is_some_and(|p| {
        let p = p.to_string_lossy().to_lowercase();
        ["\\steamapps\\", "\\epic games\\", "\\xboxgames\\", "\\gog games\\", "\\riot games\\"].iter().any(|d| p.contains(d))
    });
    let v = crate::eyes::fullscreen(front) && !unsafe { IsZoomed(front) }.as_bool() && from_a_shop() || heavy().into_iter().any(|(pid, name)| game_like(&name) && has_window(pid));
    *l = Some((Instant::now(), v));
    v
}

/// Is that program running?
pub fn runs(name: &str) -> bool {
    programs().iter().any(|p| p.1.eq_ignore_ascii_case(name))
}

/// Work is no game, however much memory it takes: building apps, emulators, browsers, editors.
fn game_like(name: &str) -> bool {
    let n = name.to_lowercase();
    !["qemu", "emulator", "vmmem", "vmware", "virtualbox", "studio64", "idea64", "pycharm", "devenv", "code.exe", "cursor", "claude", "node.exe", "python", "blender", "rustc", "cargo", "link.exe", "clang", "chrome", "msedge", "brave", "firefox", "opera", "explorer", "dwm", "photoshop", "premiere", "afterfx", "resolve", "ollama", "docker"]
        .iter()
        .any(|w| n.starts_with(w))
}

/// Does it have a window you can see? (what only works in the background is no game)
fn has_window(pid: u32) -> bool {
    use windows::core::BOOL;
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let find = &mut *(l.0 as *mut (u32, bool));
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        find.1 |= pid == find.0 && IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0;
        (!find.1).into()
    }
    let mut find = (pid, false);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut find as *mut _ as isize));
    }
    find.1
}

/// The memory of the program that holds the most.
fn heaviest() -> usize {
    programs().into_iter().map(|p| p.2).max().unwrap_or(0)
}

/// The programs of more than 4 GB.
fn heavy() -> Vec<(u32, String)> {
    programs().into_iter().filter(|p| p.2 > 4 << 30).map(|p| (p.0, p.1)).collect()
}

/// Every program: its number, its name and its memory.
fn programs() -> Vec<(u32, String, usize)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut v = vec![];
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut e).is_ok();
        while more {
            // (his own bigger brain, while he answers, is no game)
            let name = String::from_utf16_lossy(&e.szExeFile).trim_end_matches('\0').to_string();
            if let Some(p) = (!name.starts_with("llama-completion")).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID).ok()).flatten() {
                let mut m = PROCESS_MEMORY_COUNTERS::default();
                if K32GetProcessMemoryInfo(p, &mut m, std::mem::size_of_val(&m) as u32).as_bool() {
                    v.push((e.th32ProcessID, name, m.WorkingSetSize));
                }
                let _ = CloseHandle(p);
            }
            more = Process32NextW(all, &mut e).is_ok();
        }
        let _ = CloseHandle(all);
    }
    v
}

#[test]
fn work_is_no_game() {
    assert!(["vodka.exe", "GTA6.exe", "javaw.exe", "Broforce_beta.exe"].iter().all(|n| game_like(n)));
    assert!(!["qemu-system-x86_64.exe", "studio64.exe", "brave.exe", "Code.exe"].iter().any(|n| game_like(n)));
    assert!(!has_window(std::process::id()));
}

pub fn exe(h: HWND) -> String {
    program(h).and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_default()
}

pub fn program(h: HWND) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Threading::*;
    let mut pid = 0;
    let mut buf = [0u16; 512];
    let mut n = buf.len() as u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return None };
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if !ok {
            return None;
        }
    }
    Some(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])))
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

/// A window to its place, on the screen it is on.
fn put(h: HWND, s: Spot) {
    use windows::Win32::Graphics::{Dwm::*, Gdi::*};
    unsafe {
        if s == Spot::Small {
            let _ = ShowWindowAsync(h, SW_MINIMIZE);
            return;
        }
        if s == Spot::Big {
            let _ = ShowWindowAsync(h, SW_MAXIMIZE);
        } else if IsIconic(h).as_bool() || (s != Spot::Front && IsZoomed(h).as_bool()) {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        if matches!(s, Spot::Left | Spot::Right) {
            let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
            let w = m.rcWork;
            let mid = (w.left + w.right) / 2;
            // (windows have an unseen border around them)
            let (mut all, mut seen) = (RECT::default(), RECT::default());
            let _ = GetWindowRect(h, &mut all);
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as *mut _, 16).is_err() {
                seen = all;
            }
            let (l, r) = if s == Spot::Left { (w.left, mid) } else { (mid, w.right) };
            let (l, top, r, b) = (l - (seen.left - all.left), w.top - (seen.top - all.top), r + (all.right - seen.right), w.bottom + (all.bottom - seen.bottom));
            let _ = SetWindowPos(h, Some(HWND_TOP), l, top, r - l, b - top, SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
        // (above the others, without a fight when Windows says no)
        let _ = SetForegroundWindow(h);
    }
}

/// "put Chrome on the left", "Word and Excel side by side".
fn place(how: &str, said: &[String], fr: bool) -> Said {
    let all = windows();
    let mut got: Vec<(isize, String)> = Vec::new();
    for s in said {
        let low = plain(s);
        // "this window": the one in front
        let this = low.split(' ').any(|w| matches!(w, "window" | "fenetre")) || matches!(&*low, "" | "this" | "it" | "that" | "ca" | "la" | "le" | "l");
        let name = crate::tasks::bare(s);
        let w = if this {
            all.iter().find(|w| unsafe { !IsIconic(HWND(w.h as *mut _)).as_bool() })
        } else {
            let best = all.iter().map(|w| score(&name, w)).max().unwrap_or(0);
            all.iter().find(|w| best >= 60 && score(&name, w) == best && !got.iter().any(|g| g.0 == w.h))
        };
        match w {
            Some(w) => got.push((w.h, called(w))),
            None => return Said::Now(t(fr, format!("I see no window called {name}. Say \"open {name}\" first."), format!("Je ne vois pas de fenêtre {name}. Dis d'abord « ouvre {name} »."))),
        }
    }
    let spots: &[Spot] = match how {
        "left" => &[Spot::Left],
        "right" => &[Spot::Right],
        "big" => &[Spot::Big],
        "small" => &[Spot::Small],
        "front" => &[Spot::Front],
        _ => &[Spot::Left, Spot::Right],
    };
    if got.len() < spots.len() {
        return Said::Now(t(fr, "Which windows? For example \"put Word and Chrome side by side\".".into(), "Quelles fenêtres ? Par exemple « mets Word et Chrome côte à côte ».".into()));
    }
    let names: Vec<&str> = got.iter().take(spots.len()).map(|g| g.1.as_str()).collect();
    let name = names.join(if fr { " et " } else { " and " });
    Said::Now(act(Pc::Place(got.iter().map(|g| g.0).zip(spots.iter().copied()).collect(), name), fr))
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
        assert_eq!((radio("le wi fi"), radio("mode avion"), radio("the lights")), (Some("wifi"), Some("airplane"), None));
        assert_eq!(title("Play something just like this by Coldplay please!").as_deref(), Some("something just like this by Coldplay"));
        assert_eq!((title("joue à Minecraft").as_deref(), title("put on jazz")), (Some("Minecraft"), None));
        assert_eq!((list_name("my chill playlist"), list_name("la playlist du matin")), ("chill".into(), "du matin".into()));
        assert!(matches!(place("tile", &["no such app at all".into()], false), Said::Now(_)));
        assert!(matches!(close("no such app at all", false), Said::Now(_)));
    }

    /// (qemu, a browser: not a game; what holds the most is found, and quickly)
    #[test]
    fn sees_what_is_heavy() {
        let t0 = std::time::Instant::now();
        let m = super::heaviest();
        println!("heaviest {} MB in {:?}", m >> 20, t0.elapsed());
        assert!(m > 20 << 20 && t0.elapsed().as_millis() < 500);
    }
}
