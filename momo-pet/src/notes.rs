//! Momo's notebook: the notes and reminders he keeps for you, and his assistant settings.
//!
//! Kept in `%APPDATA%\MomoPet\notes.json` (this computer only). Times are local wall-clock
//! minutes ("2026-12-18 14:30"), so they read the same as you wrote them.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u64,
    pub text: String,
    /// "todo", "event", "remember" or "reminder"
    pub kind: String,
    /// local time "YYYY-MM-DD HH:MM", when it happens / when to remind
    #[serde(default)]
    pub due: Option<String>,
    pub created: String,
    /// where he found it: "chat", "screen", "WhatsApp"...
    pub source: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub reminded: bool,
    /// events: the "in 15 minutes" heads-up was given
    #[serde(default)]
    pub early: bool,
    /// he may ask once whether it was done (notes from before he did: not)
    #[serde(default)]
    pub check: bool,
    /// it comes back: "day:2" (every 2 days), "on:4,0" (those weekdays, 0 is Thursday),
    /// "month", "year", "min:90" (every 90 minutes)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub next_id: u64,
    /// may Momo look at the screen, chat and mail notifications?
    #[serde(default = "yes")]
    pub watch: bool,
    /// Momo says his answers and reminders out loud (off until you turn it on)
    #[serde(default)]
    pub talk: bool,
    /// with his own voice, when he has it (natural.rs)
    #[serde(default = "yes")]
    pub natural: bool,
    /// background apps he leaves alone, until when (you said no)
    #[serde(default)]
    pub leave: std::collections::HashMap<String, i64>,
    /// he says good morning, and asks about what was left undone or what you usually open
    #[serde(default = "yes")]
    pub helps: bool,
    /// the last day he said good morning
    #[serde(default)]
    pub greeted: i64,
    /// he may look at the app in front and its title, and ask about it (curious.rs)
    #[serde(default = "yes")]
    pub curious: bool,
    /// he practises while you are away (school.rs)
    #[serde(default = "yes")]
    pub practises: bool,
    /// he reads on by himself from what you asked him to read (library.rs)
    #[serde(default = "yes")]
    pub reads: bool,
    /// he has said what he sees for that
    #[serde(default)]
    pub curious_told: bool,
    /// what he calls you
    #[serde(default)]
    pub name: String,
    /// may he look through the camera while you play? (not asked yet: nothing)
    #[serde(default)]
    pub camera: Option<bool>,
    /// hide and seek: how often you won, and he
    #[serde(default)]
    pub seek_you: u32,
    #[serde(default)]
    pub seek_me: u32,
    /// how much he says of his own accord: 0 hardly, 1, 2 a lot
    #[serde(default = "one")]
    pub chatty: u8,
    /// he goes and plays his own games while you work (not asked yet: nothing)
    #[serde(default)]
    pub alone: Option<bool>,
}

fn one() -> u8 {
    1
}

impl Default for Store {
    fn default() -> Self {
        Store { notes: Vec::new(), next_id: 1, watch: false, talk: false, natural: true, leave: Default::default(), helps: true, greeted: 0, curious: true, practises: true, reads: true, curious_told: false, name: String::new(), camera: None, seek_you: 0, seek_me: 0, chatty: 1, alone: None }
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("MomoPet").join("notes.json"))
}

impl Store {
    pub fn load() -> Store {
        path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let (Some(p), Ok(t)) = (path(), serde_json::to_string_pretty(self)) {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    /// Adds a note unless he already has one like it. Returns the new note.
    pub fn add(&mut self, text: &str, kind: &str, due: Option<String>, source: &str) -> Option<Note> {
        let text = text.trim().trim_end_matches('.').trim();
        if text.len() < 3 {
            return None;
        }
        let due = due.and_then(|d| parse(&d)).map(fmt);
        let words = words(text);
        if self.notes.iter().any(|n| !n.done && (similar(&words, &words_of(&n.text)) || (n.due.is_some() && n.due == due && similar_loose(&words, &words_of(&n.text))))) {
            return None;
        }
        let kind = match kind {
            "event" | "todo" | "remember" | "reminder" => kind,
            _ if due.is_some() => "reminder",
            _ => "remember",
        };
        Some(self.put(text, kind, due, source))
    }

    /// Writes it down, whatever else is there.
    pub fn put(&mut self, text: &str, kind: &str, due: Option<String>, source: &str) -> Note {
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let n = Note {
            id: self.next_id,
            text: text.chars().take(200).collect(),
            kind: kind.into(),
            due,
            created: fmt(now()),
            source: source.into(),
            done: false,
            reminded: false,
            early: false,
            check: true,
            every: None,
        };
        self.next_id += 1;
        self.notes.push(n.clone());
        self.tidy();
        self.save();
        n
    }

    /// From now on it comes back.
    pub fn repeat(&mut self, id: u64, every: &str) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            n.every = Some(every.into());
            self.save();
        }
    }

    pub fn finish(&mut self, id: u64) -> Option<String> {
        let n = self.notes.iter_mut().find(|n| n.id == id && !n.done)?;
        n.done = true;
        let t = n.text.clone();
        self.save();
        Some(t)
    }

    /// changed on his memory page: new text and time (a new time is reminded again)
    pub fn edit(&mut self, id: u64, text: &str, due: Option<String>) -> bool {
        let Some(n) = self.notes.iter_mut().find(|n| n.id == id) else { return false };
        let text = text.trim();
        if !text.is_empty() {
            n.text = text.chars().take(200).collect();
        }
        let due = due.and_then(|d| parse(&d)).map(fmt);
        if due != n.due {
            n.reminded = false;
            n.early = false;
            if n.kind == "remember" && due.is_some() {
                n.kind = "reminder".into();
            }
            n.due = due;
        }
        if n.due.is_none() {
            n.every = None;
        }
        self.save();
        true
    }

    pub fn set_done(&mut self, id: u64, done: bool) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            n.done = done;
            n.check &= !done;
            if !done && n.due.as_deref().and_then(parse).is_some_and(|d| d > now()) {
                n.reminded = false;
                n.early = false;
            }
            self.save();
        }
    }

    /// Not done after all: he reminds you again then.
    pub fn again(&mut self, id: u64, when: i64) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            (n.done, n.reminded, n.early, n.check) = (false, false, false, true);
            n.due = Some(fmt(when));
            if n.kind != "event" {
                n.kind = "reminder".into();
            }
            self.save();
        }
    }

    pub fn delete(&mut self, id: u64) {
        self.notes.retain(|n| n.id != id);
        self.save();
    }

    /// forget finished notes after two weeks, keep at most 300
    fn tidy(&mut self) {
        let old = now() - 14 * 24 * 60;
        self.notes.retain(|n| !n.done || parse(&n.created).is_some_and(|c| c > old));
        let extra = self.notes.len().saturating_sub(300);
        if extra > 0 {
            self.notes.drain(..extra);
        }
    }

    pub fn open(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| !n.done)
    }

    /// The notes for a prompt or for the chat bubble, one per line.
    pub fn listing(&self, max: usize) -> String {
        let mut v: Vec<&Note> = self.open().collect();
        // dated ones first, soonest first, then the newest others
        v.sort_by(|a, b| match (&a.due, &b.due) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            _ => b.id.cmp(&a.id),
        });
        v.iter()
            .take(max)
            .map(|n| match &n.due {
                Some(d) => format!("#{} [{}] {} (at {})", n.id, n.kind, n.text, nice(d)),
                None => format!("#{} [{}] {}", n.id, n.kind, n.text),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// What is due now: (heads-up?, note). Marks them so each fires once.
    pub fn due(&mut self) -> Vec<(bool, Note)> {
        let t = now();
        let (mut out, mut moved) = (Vec::new(), false);
        for n in self.notes.iter_mut().filter(|n| !n.done) {
            let Some(d) = n.due.as_deref().and_then(parse) else { continue };
            if n.kind == "event" && !n.early && !n.reminded && t >= d - 15 && t < d - 2 {
                n.early = true;
                out.push((true, n.clone()));
            } else if !n.reminded && t >= d {
                n.reminded = true;
                // the PC was off when it was due: still tell, unless it is long past
                if t - d < 12 * 60 {
                    out.push((false, n.clone()));
                }
            }
            // one that comes back: on to the next time
            if let Some(next) = n.every.as_deref().filter(|_| n.reminded).and_then(|e| next(e, d, t)) {
                n.due = Some(fmt(next));
                (n.reminded, n.early) = (false, false);
                moved = true;
                continue;
            }
            // a plain reminder has done its job; an event that is over is done
            if n.reminded && ((n.kind == "reminder" && t >= d) || (n.kind == "event" && t > d + 6 * 60)) {
                n.done = true;
            }
        }
        if let Some((_, n)) = out.iter().rev().find(|(early, _)| !early) {
            *RANG.lock().unwrap_or_else(|e| e.into_inner()) = Some((n.text.clone(), t));
        }
        if !out.is_empty() || moved {
            self.save();
        }
        out
    }
}

/// The last reminder that rang, and when ("again in 10 minutes").
static RANG: std::sync::Mutex<Option<(String, i64)>> = std::sync::Mutex::new(None);

pub fn rang() -> Option<String> {
    RANG.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|r| now() - r.1 < 60).map(|r| r.0)
}

/// "every day", "every Monday and Friday": how it comes back, in words.
pub fn often(every: &str, fr: bool) -> String {
    const FR: [&str; 7] = ["jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi"];
    let t = |en: String, f: String| if fr { f } else { en };
    let n = |p: &str| every.strip_prefix(p).and_then(|n| n.parse::<i64>().ok());
    if let Some(m) = n("min:") {
        return match (m % 60, m / 60) {
            (0, 1) => t("every hour".into(), "toutes les heures".into()),
            (0, h) => t(format!("every {h} hours"), format!("toutes les {h} heures")),
            _ => t(format!("every {m} minutes"), format!("toutes les {m} minutes")),
        };
    }
    if let Some(d) = n("day:") {
        return match d {
            1 => t("every day".into(), "tous les jours".into()),
            7 => t("every week".into(), "toutes les semaines".into()),
            d => t(format!("every {d} days"), format!("tous les {d} jours")),
        };
    }
    match every.strip_prefix("on:") {
        Some("4,5,6,0,1") => t("on weekdays".into(), "du lundi au vendredi".into()),
        Some("2,3") => t("every weekend".into(), "chaque week-end".into()),
        Some(v) => {
            let d: Vec<usize> = v.split(',').filter_map(|x| x.parse().ok()).filter(|x| *x < 7).collect();
            let v: Vec<&str> = d.iter().map(|d| if fr { FR[*d] } else { DAYS[*d] }).collect();
            t(format!("every {}", v.join(" and ")), format!("chaque {}", v.join(" et ")))
        }
        None if every == "month" => t("every month".into(), "tous les mois".into()),
        None => t("every year".into(), "tous les ans".into()),
    }
}

/// The next time after `now` of something that was at `d` and comes back.
pub fn next(every: &str, d: i64, now: i64) -> Option<i64> {
    let (day, time) = (d.div_euclid(1440), d.rem_euclid(1440));
    let step = |by: i64| (by > 0).then(|| d + by * ((now - d).max(0) / by + 1));
    if let Some(n) = every.strip_prefix("min:") {
        return step(n.parse().ok()?);
    }
    if let Some(n) = every.strip_prefix("day:") {
        return step(n.parse::<i64>().ok()? * 1440);
    }
    let from = day.max(now.div_euclid(1440) - 1) + 1;
    let (_, m0, d0) = civil_from_days(day);
    let on: Vec<i64> = every.strip_prefix("on:").unwrap_or("").split(',').filter_map(|x| x.parse().ok()).collect();
    // (the 31st is only in some months, 29 February only in some years)
    (from..from + 1500).find(|x| {
        let (_, m, d) = civil_from_days(*x);
        x * 1440 + time > now
            && match every {
                "month" => d == d0,
                "year" => (m, d) == (m0, d0),
                _ => on.contains(&x.rem_euclid(7)),
            }
    })
    .map(|x| x * 1440 + time)
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(String::from).collect()
}
fn words_of(s: &str) -> Vec<String> {
    words(s)
}
fn overlap(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a.iter().filter(|w| b.contains(w)).count() as f32;
    common / (a.len().max(b.len()) as f32)
}
fn similar(a: &[String], b: &[String]) -> bool {
    overlap(a, b) >= 0.7
}
fn similar_loose(a: &[String], b: &[String]) -> bool {
    overlap(a, b) >= 0.4
}

// ---- local time as minutes since 1970-01-01 00:00 (wall clock, no time zone) ----

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// now, local time, in minutes
pub fn now() -> i64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    days_from_civil(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 1440 + t.wHour as i64 * 60 + t.wMinute as i64
}

/// "YYYY-MM-DD HH:MM" (also "YYYY-MM-DDTHH:MM", "YYYY-MM-DD" = 09:00)
pub fn parse(s: &str) -> Option<i64> {
    let s = s.trim();
    let date = s.get(0..10)?;
    let mut p = date.split('-');
    let y: i64 = p.next()?.parse().ok()?;
    let m: i64 = p.next()?.parse().ok()?;
    let d: i64 = p.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(2000..2200).contains(&y) {
        return None;
    }
    let rest = s.get(10..).unwrap_or("").trim_start_matches(['T', ' ']);
    let (h, mi) = if rest.len() >= 4 {
        let mut q = rest.split(':');
        let h: i64 = q.next()?.trim().parse().ok()?;
        let mi: i64 = q.next()?.get(0..2)?.parse().ok()?;
        (h.clamp(0, 23), mi.clamp(0, 59))
    } else {
        (9, 0)
    };
    Some(days_from_civil(y, m, d) * 1440 + h * 60 + mi)
}

pub fn fmt(m: i64) -> String {
    let (y, mo, d) = civil_from_days(m.div_euclid(1440));
    let r = m.rem_euclid(1440);
    format!("{y:04}-{mo:02}-{d:02} {:02}:{:02}", r / 60, r % 60)
}

const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];

pub fn weekday(m: i64) -> &'static str {
    DAYS[m.div_euclid(1440).rem_euclid(7) as usize]
}

/// "today 14:30", "tomorrow 9:00", "Fri 19 Dec 18:00"
pub fn nice(s: &str) -> String {
    let Some(m) = parse(s) else { return s.to_string() };
    let day = m.div_euclid(1440) - now().div_euclid(1440);
    let r = m.rem_euclid(1440);
    let hm = format!("{}:{:02}", r / 60, r % 60);
    match day {
        0 => format!("today {hm}"),
        1 => format!("tomorrow {hm}"),
        -1 => format!("yesterday {hm}"),
        _ => {
            let (_, mo, d) = civil_from_days(m.div_euclid(1440));
            const MON: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{} {} {} {hm}", &weekday(m)[..3], d, MON[(mo - 1) as usize])
        }
    }
}

/// "Thursday 2026-12-18 14:30" for prompts
pub fn now_line() -> String {
    let n = now();
    format!("{} {}", weekday(n), fmt(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_back() {
        // a Monday
        let at = |s: &str| parse(s).unwrap();
        let next = |e: &str, d: &str, n: &str| next(e, at(d), at(n)).map(fmt).unwrap();
        assert_eq!(next("day:1", "2026-12-28 08:00", "2026-12-28 08:00"), "2026-12-29 08:00");
        assert_eq!(next("day:1", "2026-12-20 08:00", "2026-12-28 09:00"), "2026-12-29 08:00"); // the PC was off a week
        assert_eq!(next("on:4,5,6,0,1", "2027-01-01 07:00", "2027-01-01 07:00"), "2027-01-04 07:00");
        assert_eq!(next("month", "2027-01-31 09:00", "2027-01-31 09:00"), "2027-03-31 09:00");
        assert_eq!(next("year", "2027-05-05 09:00", "2027-05-05 09:01"), "2028-05-05 09:00");
        assert_eq!(next("min:90", "2026-12-28 10:00", "2026-12-28 12:00"), "2026-12-28 13:00");
        assert_eq!(super::next("day:0", 0, 5), None);
    }

    #[test]
    fn old_notebooks_still_open() {
        let s: Store = serde_json::from_str(r#"{"notes":[{"id":1,"text":"Call Sam","kind":"todo","created":"2026-12-28 10:00","source":"chat"}],"next_id":2,"watch":true}"#).unwrap();
        assert!(s.watch && s.notes[0].every.is_none() && s.name.is_empty());
    }
}
