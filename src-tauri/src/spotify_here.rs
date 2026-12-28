//! Spotify playing on another device (the phone): Spotify on this PC says "playing" but no
//! sound comes out here. The island offers to bring it here: Spotify comes to the front with
//! its device list open, and "This computer" is picked when it can be found.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The app that plays (the media session's id) and its song, set by the taskbar.
static NOW: Mutex<Option<(String, String)>> = Mutex::new(None);
/// The song we already offered it for (once per song).
static OFFERED: Mutex<Option<String>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

/// What plays now (from the taskbar's media read).
pub fn set_now(app: Option<&str>, title: &str, playing: bool) {
    if let Ok(mut n) = NOW.lock() {
        *n = app.filter(|_| playing).map(|a| (a.to_string(), title.to_string()));
    }
}

/// Called by the sound reader: Spotify plays and nothing has been heard here for `silent`.
pub fn silence(silent: Duration) {
    if silent < Duration::from_secs(6) {
        return;
    }
    let Some((app, title)) = NOW.lock().ok().and_then(|n| n.clone()) else { return };
    if !app.to_lowercase().contains("spotify") {
        return;
    }
    let Ok(mut offered) = OFFERED.lock() else { return };
    if offered.as_deref() == Some(title.as_str()) {
        return;
    }
    *offered = Some(title);
    crate::native_bar::notch_toast_action("Spotify plays on another device", "Click to play it on this PC", "music", "spotify_here");
}

/// Brings Spotify up with its device list and picks this PC.
pub fn play_here() {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = NOW.lock().ok().and_then(|n| n.clone()).map(|(a, _)| a).unwrap_or_else(|| "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into());
    std::thread::spawn(move || {
        #[cfg(windows)]
        uia::run(&app);
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// A song's name without its extras, to compare: "Demo (feat. X) - Live" is "demo".
fn plain(title: &str) -> String {
    let end = [" (", " [", " - "].iter().filter_map(|s| title.find(s)).filter(|&i| i > 0).min().unwrap_or(title.len());
    title[..end].trim().to_lowercase()
}

/// "Play" in the languages Spotify comes in.
const PLAY: [&str; 12] = ["play ", "lire ", "écouter ", "lecture ", "reproducir ", "reproduzir ", "tocar ", "riproduci ", " wiedergeben", " abspielen", "تشغيل ", " afspelen"];

/// Among the links of a search (name, address): the song's, and its artist's right after it.
fn pick(links: &[(String, String)], title: &str, artist: &str) -> Option<(usize, usize)> {
    let songs = || links.iter().enumerate().filter(|(_, l)| l.1.contains("/track/"));
    let by = |i: usize| (i + 1..links.len()).take_while(|&k| links[k].1.contains("/artist/")).find(|&k| links[k].0.to_lowercase().contains(artist));
    songs().filter(|(_, l)| plain(&l.0) == title).chain(songs().filter(|(_, l)| l.0.to_lowercase().contains(title))).find_map(|(i, _)| by(i).map(|a| (i, a)))
}

/// Whether a button is an artist page's "Play `title` by `artist`".
fn plays_by(button: &str, title: &str, artist: &str) -> bool {
    let b = button.to_lowercase();
    !title.is_empty() && b.rfind(artist).is_some_and(|at| at > b.find(title).unwrap_or(usize::MAX)) && PLAY.iter().any(|p| if p.starts_with(' ') { b.ends_with(p) } else { b.starts_with(p) })
}

/// Spotify is on this PC.
#[cfg(windows)]
pub fn installed() -> bool {
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_APPID, ASSOCSTR_COMMAND};
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| unsafe {
        [ASSOCSTR_APPID, ASSOCSTR_COMMAND].into_iter().any(|what| {
            let mut n = 0u32;
            let _ = AssocQueryStringW(ASSOCF_NONE, what, windows::core::w!("spotify"), None, None, &mut n);
            n > 1
        })
    })
}

/// Plays a whole song in the Spotify app without bringing it up: it looks for the song and
/// presses its play button, behind the other windows. Call it off the UI thread.
#[cfg(windows)]
pub fn play_song(title: &str, artist: &str) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Spotify is busy".into());
    }
    let (title, artist) = (title.to_string(), artist.to_string());
    let done = std::thread::spawn(move || uia::play(&title, &artist)).join().unwrap_or_else(|_| Err("Spotify didn't answer".into()));
    if done.is_ok() {
        // what comes next comes in Spotify's order
        let _ = crate::media_native::transport_for("spotify", "in order");
    }
    crate::native_bar::genie::LEAVE.store(0, Ordering::SeqCst);
    BUSY.store(false, Ordering::SeqCst);
    done
}

/// Plays one of your playlists (or one Spotify finds by that name), as quietly. Its real name.
#[cfg(windows)]
pub fn play_list(name: &str) -> Result<String, String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Spotify is busy".into());
    }
    let name = name.to_string();
    let done = std::thread::spawn(move || uia::play_list(&name)).join().unwrap_or_else(|_| Err("Spotify didn't answer".into()));
    crate::native_bar::genie::LEAVE.store(0, Ordering::SeqCst);
    BUSY.store(false, Ordering::SeqCst);
    done
}

/// Among the links of a search (name, address): the playlist called that, best first.
fn pick_list(links: &[(String, String)], name: &str) -> Option<usize> {
    let lists = || links.iter().enumerate().filter(|(_, l)| l.1.contains("/playlist/") && !l.0.trim().is_empty());
    let low = |s: &str| s.trim().to_lowercase();
    lists().find(|(_, l)| low(&l.0) == name).or_else(|| lists().find(|(_, l)| low(&l.0).starts_with(name))).or_else(|| lists().find(|(_, l)| name.split(' ').all(|w| low(&l.0).contains(w)))).map(|x| x.0)
}

#[cfg(windows)]
mod uia {
    use super::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationElement, IUIAutomationValuePattern, IUIAutomationInvokePattern, IUIAutomationLegacyIAccessiblePattern, TreeScope_Children,
        TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_HyperlinkControlTypeId, UIA_ValuePatternId, UIA_InvokePatternId, UIA_LegacyIAccessiblePatternId,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindowAsync, HWND_BOTTOM, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SW_MINIMIZE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE,
    };

    /// The device list's button, in the languages Spotify comes in.
    const DEVICES: [&str; 8] = ["connect to a device", "devices available", "se connecter à un appareil", "appareils disponibles", "conectar a un dispositivo", "mit einem gerät verbinden", "connetti a un dispositivo", "الاتصال بجهاز"];
    /// "This computer".
    const HERE: [&str; 7] = ["this computer", "cet ordinateur", "ce pc", "este ordenador", "este computador", "dieser computer", "questo computer"];

    pub fn run(app: &str) {
        // Spotify to the front (its window, by its app id)
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{app}")).creation_flags(CREATE_NO_WINDOW).spawn();
        std::thread::sleep(Duration::from_millis(1500));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
            let Some(win) = spotify_window(&ui) else { return };
            let Some(button) = find(&ui, &win, &DEVICES) else { return };
            press(&button);
            // the list opens; pick this PC (else it stays open for you)
            let mut computer = std::env::var("COMPUTERNAME").unwrap_or_default().to_lowercase();
            if computer.len() < 3 {
                computer.clear();
            }
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(400));
                let mut words: Vec<&str> = HERE.to_vec();
                if !computer.is_empty() {
                    words.push(computer.as_str());
                }
                if let Some(here) = find(&ui, &win, &words) {
                    press(&here);
                    return;
                }
            }
        }
    }

    /// Spotify's window, put out of the way while it works and back as it was afterwards.
    struct Aside {
        front: HWND,
        win: Option<HWND>,
        /// It could be seen before: it goes behind the window you use, not away.
        was_open: bool,
    }

    impl Aside {
        unsafe fn down(&mut self, h: HWND) {
            use crate::native_bar::genie::LEAVE;
            LEAVE.store(h.0 as isize, Ordering::SeqCst);
            self.win = Some(h);
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            if GetForegroundWindow() == h && self.front != h {
                let _ = SetForegroundWindow(self.front);
            }
        }

        /// Spotify comes forward again by itself while it loads.
        unsafe fn keep_back(&mut self, h: HWND) {
            if GetForegroundWindow() == h && self.front != h {
                self.down(h);
            }
        }
    }

    impl Drop for Aside {
        fn drop(&mut self) {
            let Some(h) = self.win else { return };
            unsafe {
                if !self.was_open {
                    // (minimizing the window in use hands the keyboard to the next one)
                    let _ = ShowWindowAsync(h, if GetForegroundWindow() == h { SW_MINIMIZE } else { SW_SHOWMINNOACTIVE });
                } else if self.front != h {
                    let _ = SetWindowPos(h, Some(self.front), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                }
                if GetForegroundWindow() == h && self.front != h {
                    let _ = SetForegroundWindow(self.front);
                }
            }
            // its last window messages pass before the taskbar's animation looks at it again
            std::thread::sleep(Duration::from_millis(350));
            unsafe {
                if GetForegroundWindow() == h && self.front != h {
                    let _ = SetForegroundWindow(self.front);
                }
            }
        }
    }

    pub fn play(title: &str, artist: &str) -> Result<(), String> {
        let want = plain(title);
        let by = crate::song_search::first_artist(artist).to_lowercase();
        // it's the one already there: just go on
        if let Some(m) = crate::media_native::fetch_for("spotify") {
            let same = plain(&m.title) == want && m.artist.as_deref().unwrap_or("").to_lowercase().contains(&by);
            if same {
                return if m.playing { Ok(()) } else { crate::media_native::transport_for("spotify", "play") };
            }
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
            let handle = |w: &IUIAutomationElement| w.CurrentNativeWindowHandle().ok();
            let before = spotify_window(&ui).as_ref().and_then(handle);
            let mut aside = Aside { front: GetForegroundWindow(), win: None, was_open: before.is_some_and(|h| !IsIconic(h).as_bool() && IsWindowVisible(h).as_bool()) };
            if let Some(h) = before {
                crate::native_bar::genie::LEAVE.store(h.0 as isize, Ordering::SeqCst);
            }
            let words = format!("{} {}", want, by);
            let address = windows::core::HSTRING::from(format!("spotify:search:{}", crate::song_search::enc(&words)));
            let _ = ShellExecuteW(None, windows::core::w!("open"), &address, None, None, SW_SHOWNOACTIVATE);
            let started = Instant::now();
            let patience = Duration::from_secs(if before.is_some() { 9 } else { 25 });
            // out of the way as soon as it shows
            let h = loop {
                if started.elapsed() > patience {
                    return Err("Spotify didn't open".into());
                }
                let h = match before {
                    Some(h) => Some(h),
                    None => spotify_window(&ui).as_ref().and_then(handle),
                };
                match h {
                    Some(h) if !IsIconic(h).as_bool() && IsWindowVisible(h).as_bool() && (!aside.was_open || GetForegroundWindow() == h || started.elapsed() > Duration::from_millis(700)) => break h,
                    _ => std::thread::sleep(Duration::from_millis(8)),
                }
            };
            aside.down(h);
            let win = ui.ElementFromHandle(h).map_err(|e| e.to_string())?;
            let kind = |id: i32| ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(id)).map_err(|e| e.to_string());
            let (is_button, is_link) = (kind(UIA_ButtonControlTypeId.0)?, kind(UIA_HyperlinkControlTypeId.0)?);
            let every = |c: &IUIAutomationCondition| -> Vec<IUIAutomationElement> {
                let Ok(all) = win.FindAll(TreeScope_Descendants, c) else { return Vec::new() };
                (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()).collect()
            };
            // the song in the results: its page, and its artist's
            let (track, by_link) = loop {
                if started.elapsed() > patience {
                    return Err("Spotify doesn't have it".into());
                }
                std::thread::sleep(Duration::from_millis(120));
                aside.keep_back(h);
                let links = every(&is_link);
                let named: Vec<(String, String)> = links.iter().map(|l| (l.CurrentName().map(|n| n.to_string()).unwrap_or_default(), goes_to(l))).collect();
                if let Some((track, artist)) = pick(&named, &want, &by) {
                    break (named[track].1.clone(), links[artist].clone());
                }
            };
            let id = |url: &str, what: &str| url.split_once(what).map(|(_, r)| r.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>()).unwrap_or_default();
            // from the artist's page, so the artist's other songs come next
            press(&by_link);
            let asked = Instant::now();
            let mut pressed: Option<Instant> = None;
            while asked.elapsed() < Duration::from_millis(4500) {
                std::thread::sleep(Duration::from_millis(150));
                aside.keep_back(h);
                if started_song(&want) {
                    return Ok(());
                }
                // (a page still loading misses a press)
                if pressed.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) {
                    let row = every(&is_button).into_iter().find(|b| b.CurrentName().is_ok_and(|n| plays_by(&n.to_string(), &want, &by)));
                    if let Some(b) = row {
                        press(&b);
                        pressed = Some(Instant::now());
                    } else if pressed.is_none() && asked.elapsed() > Duration::from_millis(2600) {
                        break;
                    }
                }
            }
            // not one of the best known: its own page plays it, and its album goes on
            let track = windows::core::HSTRING::from(format!("spotify:track:{}", id(&track, "/track/")));
            let _ = ShellExecuteW(None, windows::core::w!("open"), &track, None, None, SW_SHOWNOACTIVATE);
            let asked = Instant::now();
            while asked.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(100));
                aside.keep_back(h);
                if started_song(&want) {
                    return Ok(());
                }
            }
            Err("Spotify didn't start it".into())
        }
    }

    pub fn play_list(name: &str) -> Result<String, String> {
        let want = name.trim().to_lowercase();
        let was = crate::media_native::fetch_for("spotify").map(|m| (m.title, m.playing));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
            let handle = |w: &IUIAutomationElement| w.CurrentNativeWindowHandle().ok();
            let before = spotify_window(&ui).as_ref().and_then(handle);
            let mut aside = Aside { front: GetForegroundWindow(), win: None, was_open: before.is_some_and(|h| !IsIconic(h).as_bool() && IsWindowVisible(h).as_bool()) };
            if let Some(h) = before {
                crate::native_bar::genie::LEAVE.store(h.0 as isize, Ordering::SeqCst);
            }
            let go = |to: String| {
                let _ = ShellExecuteW(None, windows::core::w!("open"), &windows::core::HSTRING::from(to), None, None, SW_SHOWNOACTIVATE);
            };
            go(format!("spotify:search:{}", crate::song_search::enc(&want)));
            let started = Instant::now();
            let patience = Duration::from_secs(if before.is_some() { 10 } else { 25 });
            let h = loop {
                if started.elapsed() > patience {
                    return Err("Spotify didn't open".into());
                }
                match before.or_else(|| spotify_window(&ui).as_ref().and_then(handle)) {
                    Some(h) if !IsIconic(h).as_bool() && IsWindowVisible(h).as_bool() && (!aside.was_open || GetForegroundWindow() == h || started.elapsed() > Duration::from_millis(700)) => break h,
                    _ => std::thread::sleep(Duration::from_millis(8)),
                }
            };
            aside.down(h);
            let win = ui.ElementFromHandle(h).map_err(|e| e.to_string())?;
            let kind = |id: i32| ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(id)).map_err(|e| e.to_string());
            let (is_button, is_link) = (kind(UIA_ButtonControlTypeId.0)?, kind(UIA_HyperlinkControlTypeId.0)?);
            let every = |c: &IUIAutomationCondition| -> Vec<IUIAutomationElement> {
                let Ok(all) = win.FindAll(TreeScope_Descendants, c) else { return Vec::new() };
                (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()).collect()
            };
            let (real, url) = loop {
                if started.elapsed() > patience {
                    return Err("Spotify doesn't have it".into());
                }
                std::thread::sleep(Duration::from_millis(150));
                aside.keep_back(h);
                let named: Vec<(String, String)> = every(&is_link).iter().map(|l| (l.CurrentName().map(|n| n.to_string()).unwrap_or_default(), goes_to(l))).collect();
                if let Some(i) = pick_list(&named, &want) {
                    break named[i].clone();
                }
            };
            let id: String = url.split_once("/playlist/").map(|(_, r)| r.chars().take_while(|c| c.is_ascii_alphanumeric()).collect()).unwrap_or_default();
            go(format!("spotify:playlist:{id}"));
            // its page's own play button names it
            let (asked, low) = (Instant::now(), real.trim().to_lowercase());
            let mut pressed: Option<Instant> = None;
            while asked.elapsed() < Duration::from_secs(9) {
                std::thread::sleep(Duration::from_millis(200));
                aside.keep_back(h);
                if let Some(at) = pressed {
                    let now = crate::media_native::fetch_for("spotify").filter(|m| m.playing).map(|m| (m.title, true));
                    if now.is_some() && (now != was || at.elapsed() > Duration::from_millis(2500)) {
                        return Ok(real.trim().into());
                    }
                }
                if pressed.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
                    let named = |b: &IUIAutomationElement| {
                        b.CurrentName().is_ok_and(|n| {
                            let n = n.to_string().to_lowercase();
                            PLAY.iter().any(|p| if p.starts_with(' ') { n.strip_suffix(p) == Some(&*low) } else { n.strip_prefix(p) == Some(&*low) })
                        })
                    };
                    if let Some(b) = every(&is_button).into_iter().find(named) {
                        press(&b);
                        pressed = Some(Instant::now());
                    }
                }
            }
            Err("Spotify didn't start it".into())
        }
    }

    /// Spotify plays that song now.
    fn started_song(want: &str) -> bool {
        crate::media_native::fetch_for("spotify").is_some_and(|m| m.playing && plain(&m.title) == want)
    }

    /// Where a link leads.
    unsafe fn goes_to(el: &IUIAutomationElement) -> String {
        el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentValue()).map(|v| v.to_string()).unwrap_or_default()
    }

    unsafe fn spotify_window(ui: &IUIAutomation) -> Option<IUIAutomationElement> {
        let root = ui.GetRootElement().ok()?;
        let all = ui.CreateTrueCondition().ok()?;
        let tops = root.FindAll(TreeScope_Children, &all).ok()?;
        for i in 0..tops.Length().unwrap_or(0) {
            let Ok(w) = tops.GetElement(i) else { continue };
            let name = w.CurrentName().map(|s| s.to_string().to_lowercase()).unwrap_or_default();
            let class = w.CurrentClassName().map(|s| s.to_string()).unwrap_or_default();
            if class.starts_with("Chrome_WidgetWin") && (name.contains("spotify") || name.contains(" - ") || name.contains(" • ")) {
                // Spotify's window shows "Song • Artist" while it plays: check it is Spotify's
                let pid = w.CurrentProcessId().unwrap_or(0);
                if exe_is_spotify(pid as u32) {
                    return Some(w);
                }
            }
        }
        None
    }

    fn exe_is_spotify(pid: u32) -> bool {
        use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = windows::Win32::Foundation::CloseHandle(h);
            ok && String::from_utf16_lossy(&buf[..len as usize]).to_lowercase().ends_with("spotify.exe")
        }
    }

    unsafe fn find(ui: &IUIAutomation, win: &IUIAutomationElement, words: &[&str]) -> Option<IUIAutomationElement> {
        let all = ui.CreateTrueCondition().ok()?;
        let found = win.FindAll(TreeScope_Descendants, &all).ok()?;
        for i in 0..found.Length().unwrap_or(0) {
            let Ok(el) = found.GetElement(i) else { continue };
            let name = el.CurrentName().map(|s| s.to_string().to_lowercase()).unwrap_or_default();
            if !name.is_empty() && words.iter().any(|w| name.contains(w)) {
                return Some(el);
            }
        }
        None
    }

    unsafe fn press(el: &IUIAutomationElement) {
        if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            if p.Invoke().is_ok() {
                return;
            }
        }
        if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId) {
            let _ = p.DoDefaultAction();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_play_button() {
        assert_eq!((plain("Demo (feat. X) - Live"), plain("(Intro)")), ("demo".into(), "(intro)".into()));
        let is = |b: &str| plays_by(b, "baby demo", "the band");
        assert!(is("Play Baby Demo by The Band") && is("Lire Baby Demo par The Band") && is("Baby Demo von The Band wiedergeben"));
        assert!(!is("More options for Baby Demo by The Band") && !is("Play") && !is("Play Baby Demo") && !is("Play The Band Radio"));
    }

    #[test]
    fn finds_the_song_and_its_artist() {
        let l = |n: &str, u: &str| (n.to_string(), format!("https://x/{u}"));
        let links = [l("Baby Demo", "album/0"), l("Other", "artist/0"), l("Baby Demo 2", "track/1"), l("The Band", "artist/1"), l("Baby Demo", "track/2"), l("Someone", "artist/2"), l("Baby Demo (Live)", "track/3"), l("Guest", "artist/3"), l("The Band", "artist/1")];
        assert_eq!(pick(&links, "baby demo", "the band"), Some((6, 8)));
        assert_eq!(pick(&links, "baby demo 2", "the band"), Some((2, 3)));
        assert_eq!(pick(&links, "baby demo", "nobody"), None);
    }

    #[test]
    fn finds_the_playlist() {
        let l = |n: &str, u: &str| (n.to_string(), format!("https://x/{u}"));
        let links = [l("chill", "track/1"), l("Very Chill Mix", "playlist/1"), l("Chill", "playlist/2")];
        assert_eq!((pick_list(&links, "chill"), pick_list(&links, "chill mix"), pick_list(&links, "rap")), (Some(2), Some(1), None));
    }

    /// Plays a real playlist, then stops it: `LIST=name cargo test plays_a_list -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn plays_a_list() {
        let r = play_list(&std::env::var("LIST").expect("LIST"));
        println!("{}", if r.is_ok() { "it plays" } else { "it doesn't" });
        std::thread::sleep(Duration::from_millis(600));
        let _ = crate::media_native::transport_for("spotify", "pause");
        r.unwrap();
    }

    /// Plays a real song in Spotify, then stops it: `SONG="title|artist" cargo test plays_whole -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn plays_whole_songs() {
        let song = std::env::var("SONG").expect("SONG");
        let (t, a) = song.split_once('|').expect("title|artist");
        let at = Instant::now();
        let r = play_song(t, a);
        println!("{r:?} after {} ms", at.elapsed().as_millis());
        std::thread::sleep(Duration::from_millis(1500));
        let m = crate::media_native::fetch_for("spotify");
        println!("now: {:?}", m.map(|m| (m.title, m.artist, m.playing, m.duration_ms)));
        let _ = crate::media_native::transport_for("spotify", "pause");
        r.unwrap();
    }

    /// Skips to what Spotify plays next, twice, and says what came: run by hand.
    #[test]
    #[ignore]
    fn says_what_comes_next() {
        for _ in 0..2 {
            let _ = crate::media_native::transport_for("spotify", "next");
            std::thread::sleep(Duration::from_millis(1800));
            println!("next: {:?}", crate::media_native::fetch_for("spotify").map(|m| (m.title, m.artist, m.playing)));
        }
    }
}
