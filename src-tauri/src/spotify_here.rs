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

#[cfg(windows)]
mod uia {
    use super::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationLegacyIAccessiblePattern, TreeScope_Children,
        TreeScope_Descendants, UIA_InvokePatternId, UIA_LegacyIAccessiblePatternId,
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
