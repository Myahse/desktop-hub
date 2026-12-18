//! Incoming calls for the island: WhatsApp, Phone Link, Teams, Messenger… ring through a
//! Windows notification. A light watcher reads the notification centre every couple of
//! seconds (only while the island is on) and spots the ringing ones; Answer and Decline
//! press the matching button on Windows' own call pop-up, or fall back to opening the app
//! (Answer) or clearing the notification (Decline).

use std::time::Duration;

/// A call ringing now.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The notification's id (it goes away when the call stops ringing).
    pub id: u32,
    pub app_id: String,
    pub app: String,
    /// Who is calling (or the app's name when the notification doesn't say).
    pub who: String,
    pub video: bool,
    /// The app's icon (a data URI), from the notification badges.
    pub icon: Option<String>,
}

/// Words that mean "ringing now", in the languages Windows notifications come in.
const RINGING: [&str; 22] = [
    "incoming call",
    "incoming voice call",
    "incoming video call",
    "incoming audio call",
    "is calling",
    "calling you",
    "voice call from",
    "video call from",
    "appel entrant",
    "appel vocal entrant",
    "appel vidéo entrant",
    "appel audio entrant",
    "vous appelle",
    "llamada entrante",
    "te está llamando",
    "videollamada entrante",
    "eingehender anruf",
    "ruft an",
    "chiamata in arrivo",
    "chamada recebida",
    "مكالمة واردة",
    "يتصل بك",
];

/// Words that mean the call is over or was missed: never ringing.
const OVER: [&str; 9] = ["missed", "manqué", "perdida", "verpasst", "persa", "perdida", "ended", "terminé", "فائتة"];

/// The words of a notification say a call is ringing.
pub fn is_call_text(text: &str) -> bool {
    let l = text.to_lowercase();
    RINGING.iter().any(|w| l.contains(w)) && !OVER.iter().any(|w| l.contains(w))
}

/// Ringing calls in the notification centre, newest first. Empty when the app may not
/// read notifications.
#[cfg(windows)]
pub fn ringing() -> Vec<Call> {
    std::thread::spawn(|| -> Vec<Call> {
        use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
        use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let Ok(listener) = UserNotificationListener::Current() else { return Vec::new() };
        if listener.GetAccessStatus().ok() != Some(UserNotificationListenerAccessStatus::Allowed) {
            return Vec::new();
        }
        let Ok(list) = listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.get()) else { return Vec::new() };
        let Ok(generic) = KnownNotificationBindings::ToastGeneric() else { return Vec::new() };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let mut out = Vec::new();
        for n in list {
            // a call rings for under a minute: older ones are history
            let at = n.CreationTime().ok().map(|t| (t.UniversalTime - 116_444_736_000_000_000) / 10_000_000).unwrap_or(0);
            if now - at > 60 {
                continue;
            }
            let texts: Vec<String> = n
                .Notification()
                .and_then(|x| x.Visual())
                .and_then(|v| v.GetBinding(&generic).or_else(|_| v.Bindings().and_then(|b| b.GetAt(0))))
                .and_then(|b| b.GetTextElements())
                .map(|els| els.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().trim().to_string()).filter(|t| !t.is_empty()).collect())
                .unwrap_or_default();
            let all = texts.join(" ").to_lowercase();
            if !RINGING.iter().any(|w| all.contains(w)) || OVER.iter().any(|w| all.contains(w)) {
                continue;
            }
            let Ok(info) = n.AppInfo() else { continue };
            let app_id = info.AppUserModelId().map(|s| s.to_string()).unwrap_or_default();
            let app = info.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
            // the caller: the first line that isn't the "incoming call" wording itself
            let who = texts
                .iter()
                .find(|t| {
                    let l = t.to_lowercase();
                    !RINGING.iter().any(|w| l.contains(w)) && !l.contains('.') && l != app.to_lowercase()
                })
                .cloned()
                .or_else(|| {
                    // "Sara is calling you" / "Sara vous appelle": the name before the words
                    texts.iter().find_map(|t| {
                        let l = t.to_lowercase();
                        RINGING.iter().find_map(|w| l.find(w).filter(|&i| i > 1).map(|i| t[..i].trim().trim_end_matches([',', ':', '-']).trim().to_string()))
                    })
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| if app.is_empty() { "Someone".into() } else { app.clone() });
            out.push(Call { id: n.Id().unwrap_or(0), app_id, app, who, video: all.contains("video") || all.contains("vidéo"), icon: None });
        }
        out.reverse();
        out
    })
    .join()
    .unwrap_or_default()
}

#[cfg(not(windows))]
pub fn ringing() -> Vec<Call> {
    Vec::new()
}

/// Answers (true) or declines (false) the call: presses the button on Windows' call pop-up
/// (or the app's own call window); if there is none, opens the app to answer, or clears
/// the notification to decline.
pub fn press(call: Call, answer: bool) {
    let _ = std::thread::Builder::new().name("call-press".into()).spawn(move || {
        #[cfg(windows)]
        {
            if uia::press(answer, &call.app) {
                return;
            }
            if answer {
                if !call.app_id.is_empty() {
                    let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{}", call.app_id)).spawn();
                }
            } else {
                use windows::UI::Notifications::Management::UserNotificationListener;
                if let Ok(l) = UserNotificationListener::Current() {
                    let _ = l.RemoveNotification(call.id);
                }
            }
        }
        #[cfg(not(windows))]
        let _ = (call, answer);
    });
}

/// Opens the calling app (clicking the call in the island, without answering).
pub fn open_app(app_id: &str) {
    if !app_id.is_empty() {
        let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{app_id}")).spawn();
    }
}

/// How often the watcher looks while the island is on.
pub const EVERY: Duration = Duration::from_millis(1800);

#[cfg(windows)]
mod uia {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Children, TreeScope_Descendants,
        UIA_ButtonControlTypeId, UIA_InvokePatternId,
    };

    const ANSWER: [&str; 12] = ["accept", "answer", "pick up", "accepter", "répondre", "décrocher", "aceptar", "contestar", "annehmen", "rispondi", "قبول", "رد"];
    const DECLINE: [&str; 13] = ["decline", "reject", "ignore", "hang up", "refuser", "rejeter", "ignorer", "raccrocher", "rechazar", "ablehnen", "rifiuta", "رفض", "تجاهل"];

    /// Presses Answer or Decline on a call pop-up: Windows' notification pop-ups, or a
    /// window whose title says it's a call or names the app.
    pub fn press(answer: bool, app: &str) -> bool {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return false };
            let Ok(root) = ui.GetRootElement() else { return false };
            let Ok(all) = ui.CreateTrueCondition() else { return false };
            let Ok(tops) = root.FindAll(TreeScope_Children, &all) else { return false };
            let words: &[&str] = if answer { &ANSWER } else { &DECLINE };
            let app = app.to_lowercase();
            for i in 0..tops.Length().unwrap_or(0) {
                let Ok(win) = tops.GetElement(i) else { continue };
                let class = win.CurrentClassName().map(|s| s.to_string()).unwrap_or_default();
                let name = win.CurrentName().map(|s| s.to_string().to_lowercase()).unwrap_or_default();
                let toast = class == "Windows.UI.Core.CoreWindow" && (name.contains("notification") || name.contains("notif"));
                let call_window = name.contains("call") || name.contains("appel") || name.contains("llamada") || (!app.is_empty() && name.contains(&app));
                if !toast && !call_window {
                    continue;
                }
                if let Some(button) = find_button(&win, &all, words) {
                    if let Ok(invoke) = button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                        if invoke.Invoke().is_ok() {
                            return true;
                        }
                    }
                }
            }
            false
        }
    }

    unsafe fn find_button(win: &IUIAutomationElement, all: &windows::Win32::UI::Accessibility::IUIAutomationCondition, words: &[&str]) -> Option<IUIAutomationElement> {
        let found = win.FindAll(TreeScope_Descendants, all).ok()?;
        for i in 0..found.Length().unwrap_or(0) {
            let Ok(el) = found.GetElement(i) else { continue };
            if el.CurrentControlType().ok() != Some(UIA_ButtonControlTypeId) {
                continue;
            }
            let name = el.CurrentName().map(|s| s.to_string().to_lowercase()).unwrap_or_default();
            if words.iter().any(|w| name == *w || name.starts_with(&format!("{w} ")) || name.ends_with(&format!(" {w}"))) {
                return Some(el);
            }
        }
        None
    }
}
