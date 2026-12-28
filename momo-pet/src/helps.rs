//! What Momo does without being asked: a short good morning with your day in it, a word about
//! what was left undone, and the app you open every day at about this hour ("Open Spotify, like
//! usual?"). He never does more than ask, says each thing once, and a no is a no.
//!
//! What you usually open is counted by Desktop Hub on this PC (app names and times, switched off
//! with "Remember apps" in its Tasks); he only hears the one name.

use crate::brain::store;
use crate::hands::plain;
use crate::notes::{self, Note, Store};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
enum Asked {
    /// was this done?
    Undone(u64, String),
    /// shall he open it?
    Usual(String),
}

struct State {
    asked: Option<(Asked, bool, Instant)>,
    last: Option<Instant>,
    /// the app Desktop Hub says you usually open now
    usual: Option<(String, Instant)>,
}
static S: Mutex<State> = Mutex::new(State { asked: None, last: None, usual: None });

fn state() -> std::sync::MutexGuard<'static, State> {
    S.lock().unwrap_or_else(|e| e.into_inner())
}

fn t(fr: bool, en: String, f: String) -> String {
    if fr { f } else { en }
}

/// How long a "yes" still answers him.
const ANSWER: Duration = Duration::from_secs(180);
/// Between two things he brings up by himself.
const REST: Duration = Duration::from_secs(40 * 60);

pub fn heard_usual(name: Option<&str>) {
    state().usual = name.filter(|n| !n.is_empty()).map(|n| (n.to_string(), Instant::now()));
}

pub fn waiting() -> bool {
    state().asked.as_ref().is_some_and(|a| a.2.elapsed() < ANSWER)
}

pub fn forget() {
    state().asked = None;
}

/// Something to bring up now? (Asked every few seconds, only when you are there and it's calm.)
pub fn news(fr: bool) -> Option<String> {
    let mut st = store();
    if !st.helps {
        return None;
    }
    let now = notes::now();
    let hello = morning(&mut st, now, fr);
    if hello.is_some() {
        st.save();
        state().last = Some(Instant::now());
        return hello;
    }
    let mut s = state();
    if s.last.is_some_and(|l| l.elapsed() < REST) || s.asked.as_ref().is_some_and(|a| a.2.elapsed() < ANSWER) {
        return None;
    }
    let (what, text) = if let Some(n) = undone(&mut st, now) {
        st.save();
        (Asked::Undone(n.id, n.text.clone()), t(fr, format!("Did you get to this: {}? (yes / later / forget it)", n.text), format!("Tu as pu le faire : {} ? (oui / plus tard / oublie)", n.text)))
    } else {
        let name = s.usual.as_ref().filter(|u| u.1.elapsed() < Duration::from_secs(120)).map(|u| u.0.clone())?;
        let key = format!("open:{name}");
        if st.leave.get(&key).is_some_and(|u| *u > now) {
            return None;
        }
        // (asked once a day at most)
        st.leave.insert(key, now + 18 * 60);
        st.save();
        let q = t(fr, format!("You usually open {name} around now. Shall I? (yes / no / never)"), format!("D'habitude tu ouvres {name} vers cette heure-ci. Je l'ouvre ? (oui / non / jamais)"));
        (Asked::Usual(name), q)
    };
    s.asked = Some((what, fr, Instant::now()));
    s.last = Some(Instant::now());
    Some(text)
}

/// The first time you are there in the morning: what today holds.
fn morning(st: &mut Store, now: i64, fr: bool) -> Option<String> {
    let (day, minute) = (now.div_euclid(1440), now.rem_euclid(1440));
    if st.greeted >= day || !(5 * 60..12 * 60).contains(&minute) {
        return None;
    }
    st.greeted = day;
    let at = |n: &Note| n.due.as_deref().and_then(notes::parse);
    let mut today: Vec<(i64, String)> = st.open().filter_map(|n| at(n).filter(|d| d.div_euclid(1440) == day && *d >= now).map(|d| (d, n.text.clone()))).collect();
    today.sort();
    let list: Vec<&str> = st.open().filter(|n| n.kind == "todo" && n.due.is_none()).map(|n| n.text.as_str()).collect();
    let who = if st.name.is_empty() { String::new() } else { format!(" {}", st.name) };
    let mut out = t(fr, format!("Good morning{who}! \u{1F43E}"), format!("Bonjour{who} ! \u{1F43E}"));
    if today.is_empty() {
        out += &t(fr, " Nothing planned today that I know of.".into(), " Rien de prévu aujourd'hui, à ma connaissance.".into());
    } else {
        out += &t(fr, " Today:".into(), " Aujourd'hui :".into());
        for (d, text) in today.iter().take(4) {
            out += &format!("\n\u{2022} {} \u{2014} {text}", &notes::fmt(*d)[11..]);
        }
        if today.len() > 4 {
            out += &t(fr, format!("\n\u{2022} and {} more", today.len() - 4), format!("\n\u{2022} et {} de plus", today.len() - 4));
        }
    }
    if let Some(first) = list.first() {
        out += &match list.len() {
            1 => t(fr, format!("\nStill on your list: {first}."), format!("\nToujours sur ta liste : {first}.")),
            n => t(fr, format!("\nStill on your list: {first}, and {} more.", n - 1), format!("\nToujours sur ta liste : {first}, et {} de plus.", n - 1)),
        };
    }
    // the PC: only what wants something from you
    if let Some((p, false)) = crate::life::battery().filter(|b| b.0 <= 30) {
        out += &t(fr, format!("\nThe battery is at {p} %: plug me in soon."), format!("\nLa batterie est à {p} % : pense à me brancher."));
    }
    if let Some(gb) = crate::deeds::room().filter(|gb| *gb < 15) {
        out += &t(fr, format!("\nThe disk is nearly full: {gb} GB left."), format!("\nLe disque est presque plein : il reste {gb} Go."));
    }
    Some(out)
}

/// A reminder of the last day you didn't say was done, or something long on your list. Each once.
fn undone(st: &mut Store, now: i64) -> Option<Note> {
    let evening = now.rem_euclid(1440) >= 16 * 60;
    let yours = |n: &Note| matches!(&*n.source, "chat" | "island");
    let n = st.notes.iter_mut().find(|n| {
        if !n.check || !yours(n) {
            return false;
        }
        match n.due.as_deref().and_then(notes::parse) {
            Some(d) => n.kind == "reminder" && n.reminded && (d + 60..d + 24 * 60).contains(&now),
            None => n.kind == "todo" && !n.done && evening && notes::parse(&n.created).is_some_and(|c| c + 24 * 60 < now),
        }
    })?;
    n.check = false;
    Some(n.clone())
}

/// Your answer to what he brought up.
pub fn quick(text: &str) -> Option<String> {
    let (asked, fr, _) = state().asked.take().filter(|a| a.2.elapsed() < ANSWER)?;
    let low = plain(text);
    let yes = crate::tasks::is_yes(text);
    let no = crate::tasks::is_no(&low);
    match asked {
        Asked::Undone(id, what) => {
            let now = notes::now();
            let mut st = store();
            if yes || matches!(&*low, "done" | "fait" | "c est fait" | "already" | "deja") {
                st.set_done(id, true);
                Some(t(fr, format!("\u{2713} Done: {what}. Well done!"), format!("\u{2713} Fait : {what}. Bravo !")))
            } else if matches!(&*low, "forget it" | "forget" | "oublie" | "oublie ca" | "never" | "jamais") {
                st.set_done(id, true);
                Some(t(fr, "Okay, it's off your list.".into(), "D'accord, c'est retiré de ta liste.".into()))
            } else if no || matches!(&*low, "later" | "not yet" | "plus tard" | "pas encore" | "tomorrow" | "demain") {
                // in two hours, or tomorrow morning
                let soon = now + 120;
                let night = soon.rem_euclid(1440) >= 21 * 60 || soon.rem_euclid(1440) < 8 * 60 || matches!(&*low, "tomorrow" | "demain");
                let when = if night { (now.div_euclid(1440) + if now.rem_euclid(1440) < 5 * 60 { 0 } else { 1 }) * 1440 + 9 * 60 } else { soon };
                st.again(id, when);
                Some(t(fr, format!("No hurry. I'll remind you {}.", crate::talk::nice(&notes::fmt(when), false)), format!("Pas de souci. Je te le rappelle {}.", crate::talk::nice(&notes::fmt(when), true))))
            } else {
                None
            }
        }
        Asked::Usual(name) => {
            if yes {
                return Some(match crate::ws::ask_hub(serde_json::json!({ "do": "open", "name": name }), 8) {
                    Some(d) if d.on == Some(true) => {
                        crate::pc::opened(&name);
                        t(fr, format!("Opening {name}!"), format!("J'ouvre {name} !"))
                    }
                    _ => t(fr, format!("Hmm, I couldn't open {name}."), format!("Hmm, je n'ai pas pu ouvrir {name}.")),
                });
            }
            let never = matches!(&*low, "never" | "jamais" | "no never" | "never ask" | "stop asking");
            if !never && !no {
                return None;
            }
            if never {
                let mut st = store();
                st.leave.insert(format!("open:{name}"), notes::now() + 10 * 365 * 1440);
                st.save();
                return Some(t(fr, format!("Okay, I won't offer {name} again."), format!("D'accord, je ne te proposerai plus {name}.")));
            }
            Some(t(fr, "Okay, not today.".into(), "D'accord, pas aujourd'hui.".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u64, text: &str, kind: &str, due: Option<i64>, created: i64) -> Note {
        Note { id, text: text.into(), kind: kind.into(), due: due.map(notes::fmt), created: notes::fmt(created), source: "chat".into(), done: false, reminded: false, early: false, check: true, every: None }
    }

    #[test]
    fn a_good_morning_once_a_day() {
        let day = 20_000 * 1440;
        let mut st = Store::default();
        st.notes = vec![note(1, "Call Sam", "reminder", Some(day + 14 * 60), day - 1440), note(2, "Later", "event", Some(day + 3000), day), note(3, "Buy paint", "todo", None, day - 5000)];
        assert_eq!(morning(&mut st, day + 180, false), None); // the night isn't the morning
        let m = morning(&mut st, day + 8 * 60, false).unwrap();
        assert!(m.contains("14:00 \u{2014} Call Sam") && m.contains("Buy paint") && !m.contains("Later"), "{m}");
        assert_eq!(morning(&mut st, day + 9 * 60, false), None);
        assert!(morning(&mut st, day + 1440 + 9 * 60, true).unwrap().starts_with("Bonjour"));
    }

    #[test]
    fn asks_once_about_what_was_left() {
        let day = 20_000 * 1440;
        let mut st = Store::default();
        let mut rang = note(1, "Call Sam", "reminder", Some(day + 600), day);
        (rang.reminded, rang.done) = (true, true);
        st.notes = vec![rang, note(2, "Buy paint", "todo", None, day - 2000)];
        assert_eq!(undone(&mut st, day + 610), None); // it only just rang
        assert_eq!(undone(&mut st, day + 700).map(|n| n.id), Some(1));
        assert_eq!(undone(&mut st, day + 710), None);
        assert_eq!(undone(&mut st, day + 17 * 60).map(|n| n.id), Some(2));
        assert_eq!(undone(&mut st, day + 18 * 60), None);
    }
}
