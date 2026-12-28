//! Momo looks after the PC: which apps sit in the background unused and hold memory, and what
//! works hard with no window. Desktop Hub does the looking and the closing (its background.rs
//! knows what is safe: never Windows, protection, file sync, your work, the laptop's own
//! tools). Momo does the talking: he asks, and nothing is closed without your yes.

use crate::brain::store;
use crate::hands::plain;
use crate::ws::Event;
use serde::Deserialize;
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// An app in the background that can go.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Spare {
    pub name: String,
    pub mb: u64,
    /// what stops without it
    #[serde(default)]
    pub loses: String,
    /// it has been doing nothing for a good while
    #[serde(default)]
    pub long: bool,
}

/// Something that works, or holds a lot, with no window: he only tells you.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Heavy {
    pub name: String,
    pub mb: u64,
    /// of the whole processor, in %
    pub cpu: u32,
    /// the program that started it
    #[serde(default)]
    pub by: String,
}

struct State {
    seen: Option<(Instant, Vec<Spare>, Vec<Heavy>)>,
    /// what he asked to close, and when
    asked: Option<(Vec<Spare>, Instant)>,
    last: Option<Instant>,
    told: Vec<String>,
    fr: bool,
}
static S: Mutex<State> = Mutex::new(State { seen: None, asked: None, last: None, told: Vec::new(), fr: false });

fn state() -> std::sync::MutexGuard<'static, State> {
    S.lock().unwrap_or_else(|e| e.into_inner())
}

fn t(fr: bool, en: String, f: String) -> String {
    if fr { f } else { en }
}

pub fn size(mb: u64, fr: bool) -> String {
    let u = if fr { ("Go", "Mo") } else { ("GB", "MB") };
    if mb >= 1000 { format!("{:.1} {}", mb as f64 / 1024.0, u.0) } else { format!("{mb} {}", u.1) }
}

/// "A, B and C"
fn list(v: &[&str], fr: bool) -> String {
    match v {
        [] => String::new(),
        [one] => one.to_string(),
        [most @ .., last] => format!("{} {} {last}", most.join(", "), if fr { "et" } else { "and" }),
    }
}

/// What Desktop Hub sees now.
pub fn got(ev: &Event) {
    state().seen = Some((Instant::now(), ev.apps.clone().unwrap_or_default(), ev.heavy.clone().unwrap_or_default()));
}

/// The question about these apps; the answer goes to `quick`.
fn ask(s: &mut State, apps: Vec<Spare>, fr: bool) -> String {
    let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
    let mb: u64 = apps.iter().map(|a| a.mb).sum();
    let one = apps.len() == 1;
    let mut loses: Vec<String> = Vec::new();
    for a in &apps {
        let l = in_words(&a.loses, fr);
        if !l.is_empty() && !loses.contains(&l) {
            loses.push(l);
        }
    }
    let out = t(
        fr,
        format!(
            "{} {} open in the background, holding {}, and you aren't using {}. Shall I close {}? Until you open {} again: {}. (yes / no / always)",
            list(&names, false), if one { "is" } else { "are" }, size(mb, false), if one { "it" } else { "them" }, if one { "it" } else { "them" }, if one { "it" } else { "them" }, loses.join(", ").to_lowercase()
        ),
        format!(
            "{} {} en arrière-plan, {} {} de mémoire, et tu ne t'en sers pas. Je {} ? Jusqu'à la prochaine ouverture : {}. (oui / non / toujours)",
            list(&names, true), if one { "tourne" } else { "tournent" }, if one { "prend" } else { "prennent" }, size(mb, true), if one { "le ferme" } else { "les ferme" }, loses.join(", ").to_lowercase()
        ),
    );
    s.asked = Some((apps, Instant::now()));
    s.last = Some(Instant::now());
    s.fr = fr;
    out
}

fn in_words(loses: &str, fr: bool) -> String {
    if !fr {
        return loses.to_string();
    }
    match loses {
        "Games don't update" => "les jeux ne se mettent pas à jour",
        "It opens a little slower" => "il s'ouvre un peu moins vite",
        "Its shortcut stops" => "son raccourci ne marche plus",
        "Phone calls don't show" => "les appels du téléphone ne s'affichent plus",
        "Messages don't show" => "les messages ne s'affichent plus",
        "Meetings don't remind you" => "pas de rappel de réunion",
        "Downloads stop" => "les téléchargements s'arrêtent",
        "Local fonts missing in Figma" => "les polices du PC manquent dans Figma",
        "Adobe apps don't update" => "les applis Adobe ne se mettent pas à jour",
        "iTunes doesn't open by itself" => "iTunes ne s'ouvre plus tout seul",
        "Java doesn't update by itself" => "Java ne se met pas à jour tout seul",
        other => other,
    }
    .to_string()
}

fn heavy_line(h: &Heavy, fr: bool) -> String {
    let by = if h.by.is_empty() { String::new() } else { t(fr, format!(" (started by {})", h.by), format!(" (lancé par {})", h.by)) };
    let cpu = if h.cpu >= 2 { t(fr, format!(" and {} % of the processor", h.cpu), format!(" et {} % du processeur", h.cpu)) } else { String::new() };
    t(fr, format!("{}{by} uses {}{cpu}", h.name, size(h.mb, false)), format!("{}{by} utilise {}{cpu}", h.name, size(h.mb, true)))
}

/// Something he should bring up by himself now? `load`: how full the memory is, in %.
pub fn news(load: u32, fr: bool) -> Option<String> {
    let now = crate::notes::now();
    let left = store().leave.clone();
    let mut s = state();
    let (at, apps, heavy) = s.seen.clone()?;
    if at.elapsed() > Duration::from_secs(150) || s.asked.as_ref().is_some_and(|a| a.1.elapsed() < ANSWER) {
        return None;
    }
    let wait = if load >= 88 { 30 } else { 120 };
    if s.last.is_some_and(|l| l.elapsed() < Duration::from_secs(wait * 60)) {
        return None;
    }
    let apps: Vec<Spare> = apps.into_iter().filter(|a| a.long && a.mb >= 30 && left.get(&a.name).is_none_or(|u| *u < now)).collect();
    let mb: u64 = apps.iter().map(|a| a.mb).sum();
    if mb >= 250 || (load >= 80 && mb >= 80) {
        return Some(ask(&mut s, apps, fr));
    }
    // (each thing once: it may well be at work for you)
    let h = heavy.into_iter().find(|h| !s.told.contains(&h.name))?;
    s.told.push(h.name.clone());
    s.last = Some(Instant::now());
    let l = heavy_line(&h, fr);
    Some(t(fr, format!("Just so you know: {l}, for a while now, with no window open. It may be working for you, so I leave it alone."), format!("Pour info : {l}, depuis un moment, sans fenêtre ouverte. Ça travaille peut-être pour toi, alors je n'y touche pas.")))
}

/// You asked how the PC is: Desktop Hub looks again (up to 5 s), and he says what he found.
pub fn check(fr: bool) -> String {
    let t0 = Instant::now();
    if !crate::ws::to_hub(json!({ "check": true })) {
        return t(fr, " Desktop Hub isn't running, so I can't see what the background apps do.".into(), " Desktop Hub n'est pas lancé, je ne vois donc pas les applis en arrière-plan.".into());
    }
    while t0.elapsed() < Duration::from_secs(5) && state().seen.as_ref().is_none_or(|x| x.0 < t0) {
        std::thread::sleep(Duration::from_millis(80));
    }
    let mut s = state();
    let Some((_, apps, heavy)) = s.seen.clone().filter(|x| x.0 >= t0) else { return String::new() };
    let mut out = String::new();
    if !heavy.is_empty() {
        let v: Vec<String> = heavy.iter().take(3).map(|h| heavy_line(h, fr)).collect();
        out += &t(fr, format!("\nAt work with no window: {}. That may be yours, so I leave it alone.", v.join("; ")), format!("\nAu travail sans fenêtre : {}. C'est peut-être à toi, je n'y touche pas.", v.join(" ; ")));
    }
    if apps.is_empty() {
        out += &t(fr, "\nNo unused apps in the background.".into(), "\nAucune appli inutilisée en arrière-plan.".into());
    } else {
        out += "\n";
        out += &ask(&mut s, apps, fr);
    }
    out
}

/// How long a "yes" still answers his question.
const ANSWER: Duration = Duration::from_secs(180);

/// He is waiting for an answer about the background apps.
pub fn waiting() -> bool {
    state().asked.as_ref().is_some_and(|a| a.1.elapsed() < ANSWER)
}

/// His question went off the screen, or he asked something else: a later "yes" isn't for it.
pub fn forget() {
    state().asked = None;
    crate::helps::forget();
}

/// He says something else now (a reminder): no question of his is open any more.
pub fn drop_questions() {
    forget();
    crate::tasks::forget();
}

/// Your answer to his question, or "close WhatsApp" about an app he sees in the background.
/// Only a plain yes, or an order that says nothing else, closes something.
pub fn quick(text: &str) -> Option<String> {
    let low = plain(text);
    let words: Vec<&str> = low.split(' ').collect();
    let mut s = state();
    let asked = s.asked.take().filter(|a| a.1.elapsed() < ANSWER).map(|a| a.0);
    if let Some(apps) = asked {
        let fr = s.fr;
        if matches!(words[0], "no" | "non" | "nope" | "not" | "don" | "dont" | "ne" | "pas" | "leave" | "laisse" | "keep" | "garde" | "never" | "jamais") {
            // ("no" to one of them: only that one stays)
            let some: Vec<Spare> = apps.iter().filter(|a| low.contains(&plain(&a.name))).cloned().collect();
            let leave = if some.is_empty() { apps } else { some };
            drop(s);
            let mut st = store();
            let until = crate::notes::now() + 24 * 60;
            for a in &leave {
                st.leave.insert(a.name.clone(), until);
            }
            st.save();
            return Some(t(fr, "Okay, I'll leave that alone and won't ask again today.".into(), "D'accord, je n'y touche pas et je ne redemande pas aujourd'hui.".into()));
        }
        let always = matches!(low.as_str(), "always" | "yes always" | "toujours" | "oui toujours");
        if always || crate::tasks::is_yes(text) {
            return Some(close(&apps, always, fr));
        }
    }
    if matches!(words[0], "close" | "quit" | "kill" | "ferme" | "quitte") {
        let seen = s.seen.as_ref().filter(|x| x.0.elapsed() < Duration::from_secs(150)).map(|x| only_these(&words[1..].join(" "), &x.1)).unwrap_or_default();
        if !seen.is_empty() {
            let fr = matches!(words[0], "ferme" | "quitte");
            s.fr = fr;
            return Some(close(&seen, false, fr));
        }
    }
    None
}

/// The apps `said` names, when it names nothing else ("steam and whatsapp", not "the steam folder").
fn only_these(said: &str, apps: &[Spare]) -> Vec<Spare> {
    let mut rest = format!(" {said} ");
    let mut out = Vec::new();
    for a in apps {
        let name = format!(" {} ", plain(&a.name));
        if rest.contains(&name) {
            rest = rest.replace(&name, "  ");
            out.push(a.clone());
        }
    }
    if rest.split_whitespace().all(|w| matches!(w, "and" | "et" | "please" | "the" | "app" | "l" | "appli" | "stp" | "now")) { out } else { vec![] }
}

fn close(apps: &[Spare], always: bool, fr: bool) -> String {
    let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
    if !crate::ws::to_hub(json!({ "close": names, "always": always })) {
        return t(fr, "I can't reach Desktop Hub, so I closed nothing.".into(), "Je n'arrive pas à joindre Desktop Hub, je n'ai rien fermé.".into());
    }
    let more = if always { t(fr, " From now on it's closed by itself when you don't use it (Tasks in the Hub undoes that).".into(), " Désormais ça se ferme tout seul quand tu ne t'en sers pas (ça se change dans Tasks, dans le Hub).".into()) } else { String::new() };
    t(fr, format!("Sweeping out {}!", list(&names, false)), format!("Un coup de balai sur {} !", list(&names, true))) + &more
}

/// Desktop Hub did it: what was really closed.
pub fn closed(ev: &Event) -> String {
    let apps = ev.apps.clone().unwrap_or_default();
    let fr = state().fr;
    let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
    let mb: u64 = apps.iter().map(|a| a.mb).sum();
    if apps.is_empty() {
        t(fr, "Nothing was closed: they are in use again, or already gone.".into(), "Rien n'a été fermé : c'est de nouveau utilisé, ou déjà parti.".into())
    } else {
        t(fr, format!("\u{2713} Closed {}: {} given back.", list(&names, false), size(mb, false)), format!("\u{2713} Fermé : {}. {} récupérés.", list(&names, true), size(mb, true)))
    }
}

/// How full the memory is, in %.
pub fn load() -> u32 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    m.dwMemoryLoad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_asks_first_and_only_closes_what_you_say() {
        let app = |n: &str, mb, long| Spare { name: n.into(), mb, loses: "Messages don't show".into(), long };
        let see = |apps: Vec<Spare>| state().seen = Some((Instant::now(), apps, vec![]));
        // not idle for long, or too small: nothing
        see(vec![app("WhatsApp", 900, false), app("Steam", 100, true)]);
        assert_eq!(news(50, false), None);
        see(vec![app("WhatsApp", 900, true), app("Steam", 100, true)]);
        let q = news(50, false).unwrap();
        assert!(q.contains("WhatsApp and Steam are") && q.contains("1000 MB") == false && q.contains("GB") && q.ends_with("(yes / no / always)"), "{q}");
        // asked once, not again and again
        assert_eq!(news(95, false), None);
        // something else you say isn't a yes
        assert_eq!(quick("what's the weather"), None);
        assert_eq!(quick("yes"), None);
        // (nobody listens in a test: he says so instead of pretending)
        state().asked = Some((vec![app("WhatsApp", 900, true)], Instant::now()));
        assert!(quick("yes").unwrap().contains("closed nothing"));
        assert!(quick("close whatsapp").unwrap().contains("closed nothing"));
        assert_eq!(quick("close the door"), None);
        // naming an app, or "always" in a sentence, closes nothing
        for no in ["what is WhatsApp", "always ask", "close the WhatsApp folder", "do you like WhatsApp"] {
            state().asked = Some((vec![app("WhatsApp", 900, true)], Instant::now()));
            assert_eq!(quick(no), None, "{no}");
        }
        // too late: the question is gone
        state().asked = Instant::now().checked_sub(Duration::from_secs(200)).map(|t| (vec![app("WhatsApp", 900, true)], t));
        assert_eq!(quick("yes"), None);
        state().asked = Some((vec![app("WhatsApp", 900, true)], Instant::now()));
        drop_questions();
        assert_eq!(quick("yes"), None);
        assert_eq!(only_these("whatsapp and steam please", &[app("WhatsApp", 1, true), app("Steam", 1, true)]).len(), 2);
        assert_eq!(list(&["a", "b", "c"], true), "a, b et c");
    }
}
