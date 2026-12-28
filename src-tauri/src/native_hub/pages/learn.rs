//! Learn: the Momo language app (Projects - Unfinished/momo-app) inside the Hub. Your streak,
//! your words coming back for review and today's lesson, read from Momo's server and drawn
//! here natively; calls, chat and the lesson itself open the Momo app.
//!
//! Who you are: the Momo app keeps a random learner id and your profile (language, level,
//! time zone) in its window's storage. They are read from there, nothing is written.

use super::common::{chip, empty, header, header_buttons, section};
use super::{Ctx, Slot};
use crate::native_bar::gfx::rect;
use crate::native_hub::ui::{th, Btn, Ui};
use serde::Deserialize;

/// Momo's server (the address the Momo app is built with).
const API: &str = "https://momo-app-d8dj.onrender.com";
/// The Momo app, as Windows' app list knows it.
const APP: &str = "shell:AppsFolder\\app.momo.desktop";

#[derive(Clone)]
struct Learner {
    user: String,
    lang: String,
    level: String,
    tz: String,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Stats {
    streak_days: u32,
    talked_today: bool,
    words: u32,
    words_due: u32,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct WordRow {
    word: String,
    #[serde(default)]
    reading: String,
    #[serde(default)]
    meaning: String,
    #[serde(default)]
    due_at: String,
}

#[derive(Deserialize)]
struct Words {
    #[serde(default)]
    words: Vec<WordRow>,
}

#[derive(Deserialize, Clone)]
struct LessonPhrase {
    text: String,
    #[serde(default)]
    romanized: String,
    #[serde(default)]
    meaning: String,
    #[serde(default)]
    tip: String,
}

#[derive(Deserialize, Clone)]
struct Lesson {
    #[serde(default)]
    topic: String,
    #[serde(default)]
    intro: String,
    #[serde(default)]
    phrases: Vec<LessonPhrase>,
}

#[derive(Clone)]
struct Data {
    learner: Learner,
    stats: Option<Stats>,
    due: Vec<WordRow>,
    lesson: Option<Lesson>,
}

pub struct Learn {
    data: Option<Result<Data, String>>,
    slot: Slot<Result<Data, String>>,
    loading: bool,
}

impl Learn {
    pub fn new() -> Self {
        Self { data: None, slot: Slot::new(), loading: false }
    }

    fn load(&mut self) {
        self.loading = true;
        self.slot.load(fetch);
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(d) = self.slot.take() {
            self.data = Some(d);
            self.loading = false;
        }
        if self.data.is_none() && !self.loading {
            self.load();
        }
        let a = ctx.area;
        let sub = match &self.data {
            Some(Ok(d)) => {
                let mut s = format!("{} · {}", lang_name(&d.learner.lang), d.learner.level);
                if let Some(st) = &d.stats {
                    s += &format!(" · {} day{} in a row", st.streak_days, if st.streak_days == 1 { "" } else { "s" });
                }
                s
            }
            _ => "Japanese, Chinese, Spanish or Portuguese, by talking with Momo".into(),
        };
        let y = header(ui, a, "Learn with Momo", &sub);
        let buttons = [("Call Momo", Btn::Primary), ("Refresh", Btn::Ghost), ("Learn to code", Btn::Ghost)];
        match header_buttons(ui, a, &buttons) {
            Some(0) => open_momo(ctx.app),
            Some(2) => crate::native_hub::open_code(ctx.app),
            Some(_) => self.load(),
            None => {}
        }

        let d = match &self.data {
            None => {
                // the server sleeps when nobody uses it: the first visit can take a while
                ui.text("Waking Momo up… (the first time in a while can take up to a minute)", rect(a.left, y, a.right - a.left, 20.0), 13.0, 500, th::MUTED);
                return;
            }
            Some(Err(e)) => {
                let e = e.clone();
                empty(ui, rect(a.left, y, a.right - a.left, 220.0), "Momo isn't set up here yet", &e);
                return;
            }
            Some(Ok(d)) => d.clone(),
        };

        // The rail: streak and words.
        let rail_w = 300.0;
        let mut ry = y;
        let streak_h = 118.0;
        let r = rect(a.left, ry, rail_w, streak_h);
        ui.card(r, 16.0, false);
        section(ui, r.left + 16.0, r.top + 14.0, rail_w - 32.0, "Streak", None);
        match &d.stats {
            Some(st) => {
                ui.text(&st.streak_days.to_string(), rect(r.left + 16.0, r.top + 40.0, 90.0, 44.0), 36.0, 800, th::TEXT);
                let nw = ui.width(&st.streak_days.to_string(), 36.0, 800);
                let label = if st.streak_days == 1 { "day in a row" } else { "days in a row" };
                ui.text(label, rect(r.left + 24.0 + nw, r.top + 56.0, rail_w - 48.0 - nw, 20.0), 13.0, 600, th::MUTED);
                let (msg, c) = if st.talked_today { ("Talked today", th::ACCENT) } else { ("Not yet today: say hi to Momo", (255, 159, 10, 1.0)) };
                chip(ui, r.left + 16.0, r.top + 88.0, msg, c);
            }
            None => ui.text("Couldn't read it right now.", rect(r.left + 16.0, r.top + 46.0, rail_w - 32.0, 20.0), 12.5, 500, th::MUTED),
        }
        ry += streak_h + 12.0;

        let shown = d.due.len().min(6);
        let words_h = 70.0 + if shown == 0 { 24.0 } else { shown as f32 * 44.0 } + 46.0;
        let r = rect(a.left, ry, rail_w, words_h);
        ui.card(r, 16.0, false);
        let title = match &d.stats {
            Some(st) => format!("My words · {}", st.words),
            None => "My words".into(),
        };
        section(ui, r.left + 16.0, r.top + 14.0, rail_w - 32.0, &title, None);
        let due_n = d.stats.as_ref().map(|s| s.words_due as usize).unwrap_or(d.due.len());
        let due_line = if due_n == 0 { "Nothing to review: well done".to_string() } else { format!("{due_n} coming back for review") };
        ui.text(&due_line, rect(r.left + 16.0, r.top + 38.0, rail_w - 32.0, 18.0), 12.0, 600, if due_n == 0 { th::MUTED } else { (255, 159, 10, 1.0) });
        let mut ly = r.top + 66.0;
        for w in d.due.iter().take(6) {
            let head = if w.reading.is_empty() || w.reading == w.word { w.word.clone() } else { format!("{}  ·  {}", w.word, w.reading) };
            ui.text(&head, rect(r.left + 16.0, ly, rail_w - 32.0, 20.0), 14.0, 700, th::TEXT);
            ui.text(&w.meaning, rect(r.left + 16.0, ly + 20.0, rail_w - 32.0, 18.0), 11.5, 500, th::MUTED);
            ly += 44.0;
        }
        if ui.button(rect(r.left + 16.0, r.bottom - 42.0, rail_w - 32.0, 30.0), if due_n == 0 { "Open my words" } else { "Review them" }, Btn::Ghost) {
            open_momo(ctx.app);
        }

        // The stage: today's lesson.
        let sx = a.left + rail_w + 24.0;
        let sw = a.right - sx;
        section(ui, sx, y, sw, "Today's lesson", None);
        let Some(lesson) = d.lesson.clone().filter(|l| !l.phrases.is_empty()) else {
            empty(ui, rect(sx, y + 32.0, sw, 220.0), "No lesson yet", "Open Momo: today's lesson is made the first time you look at it.");
            return;
        };
        let mut sy = y + 32.0;
        let card = rect(sx, sy, sw, a.bottom - sy);
        ui.card(card, 16.0, false);
        sy += 18.0;
        ui.text(&lesson.topic, rect(sx + 20.0, sy, sw - 40.0, 28.0), 20.0, 800, th::TEXT);
        sy += 32.0;
        if !lesson.intro.is_empty() {
            ui.text(&lesson.intro, rect(sx + 20.0, sy, sw - 40.0, 40.0), 13.0, 500, th::MUTED);
            sy += 46.0;
        }
        for p in &lesson.phrases {
            if sy + 86.0 > card.bottom - 56.0 {
                break;
            }
            let row = rect(sx + 16.0, sy, sw - 32.0, 80.0);
            ui.fill(row, 12.0, (255, 255, 255, 0.04));
            ui.text(&p.text, rect(row.left + 14.0, row.top + 10.0, row.right - row.left - 28.0, 26.0), 18.0, 700, th::TEXT);
            let mut line = p.meaning.clone();
            if !p.romanized.is_empty() {
                line = format!("{}  —  {}", p.romanized, p.meaning);
            }
            ui.text(&line, rect(row.left + 14.0, row.top + 36.0, row.right - row.left - 28.0, 18.0), 12.5, 600, th::ACCENT);
            ui.text(&p.tip, rect(row.left + 14.0, row.top + 56.0, row.right - row.left - 28.0, 18.0), 11.5, 500, th::MUTED);
            sy += 88.0;
        }
        if ui.button(rect(sx + 16.0, card.bottom - 46.0, 180.0, 32.0), "Start the lesson", Btn::Primary) {
            open_momo(ctx.app);
        }
    }
}

fn open_momo(app: &tauri::AppHandle) {
    crate::desktop_icons::open_app(app, APP);
}

fn lang_name(code: &str) -> &'static str {
    match code {
        "ja" => "Japanese",
        "zh" => "Chinese",
        "es" => "Spanish",
        "pt" => "Portuguese",
        _ => "Language",
    }
}

fn fetch() -> Result<Data, String> {
    let learner = read_learner().ok_or_else(|| "Open the Momo app once and pick your language: this page then shows your streak, your words and today's lesson.".to_string())?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(75)) // a sleeping server takes up to a minute to wake
        .build()
        .map_err(|e| e.to_string())?;
    let get = |path: String| -> Option<String> {
        let res = client.get(format!("{API}{path}")).header("X-Momo-User", &learner.user).send().ok()?;
        res.status().is_success().then(|| res.text().ok()).flatten()
    };
    let lang = &learner.lang;
    let tz = if learner.tz.is_empty() { "UTC".to_string() } else { learner.tz.clone() };
    let stats = get(format!("/v1/stats?lang={lang}&tz={}", enc(&tz))).and_then(|t| serde_json::from_str::<Stats>(&t).ok());
    let now = chrono::Utc::now().to_rfc3339();
    let mut due: Vec<WordRow> = get(format!("/v1/words?lang={lang}"))
        .and_then(|t| serde_json::from_str::<Words>(&t).ok())
        .map(|w| w.words)
        .unwrap_or_default()
        .into_iter()
        .filter(|w| w.due_at.is_empty() || w.due_at <= now)
        .collect();
    due.sort_by(|a, b| a.due_at.cmp(&b.due_at));
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
    let lesson = get(format!("/v1/lesson?lang={lang}&day={day}")).and_then(|t| serde_json::from_str::<Lesson>(&t).ok());
    if stats.is_none() && lesson.is_none() {
        return Err("Momo's server didn't answer. Try Refresh in a minute.".into());
    }
    Ok(Data { learner, stats, due, lesson })
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// The learner id and profile the Momo app keeps in its window storage (the newest copy of
/// each). Read only.
fn read_learner() -> Option<Learner> {
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join(r"app.momo.desktop\EBWebView\Default\Local Storage\leveldb");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log" || x == "ldb"))
        .collect();
    files.sort(); // older first: newer copies win
    let (mut user, mut profile) = (None, None);
    for f in files {
        let Ok(bytes) = std::fs::read(&f) else { continue };
        if let Some(v) = last_value(&bytes, b"momo-user") {
            user = Some(v);
        }
        if let Some(v) = last_value(&bytes, b"momo-profile") {
            profile = Some(v);
        }
    }
    let user = user.filter(|u| u.len() >= 8 && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))?;
    let p: serde_json::Value = serde_json::from_str(&profile?).ok()?;
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let lang = s("lang");
    if !matches!(lang.as_str(), "ja" | "zh" | "es" | "pt") {
        return None;
    }
    Some(Learner { user, lang, level: s("level"), tz: s("timeZone") })
}

/// The last value written for `key` in a Local Storage file: the key, a length, then the value
/// (1 = Latin-1, 0 = UTF-16).
fn last_value(b: &[u8], key: &[u8]) -> Option<String> {
    let mut out = None;
    let mut from = 0;
    while let Some(pos) = b[from..].windows(key.len()).position(|w| w == key) {
        let mut i = from + pos + key.len();
        from = i;
        if b.get(i) == Some(&b'-') {
            continue; // a longer key ("momo-profile-dirty")
        }
        let (mut n, mut shift) = (0usize, 0);
        while let Some(&c) = b.get(i) {
            i += 1;
            n |= ((c & 0x7f) as usize) << shift;
            shift += 7;
            if c < 0x80 || shift > 21 {
                break;
            }
        }
        if !(2..8000).contains(&n) || i + n > b.len() {
            continue;
        }
        let v = &b[i + 1..i + n];
        match b[i] {
            1 => out = Some(v.iter().map(|&c| c as char).collect()),
            0 => {
                let w: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                out = Some(String::from_utf16_lossy(&w));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_value() {
        let mut b = b"xx_app://localhost\x00\x01momo-user".to_vec();
        b.push(5);
        b.push(1);
        b.extend_from_slice(b"abcd");
        assert_eq!(super::last_value(&b, b"momo-user").as_deref(), Some("abcd"));
        let mut c = b"momo-user-x\x05\x01abcd".to_vec();
        c.extend_from_slice(b"");
        assert_eq!(super::last_value(&c, b"momo-user"), None);
    }

    #[test]
    #[ignore]
    fn live() {
        match super::fetch() {
            Ok(d) => println!(
                "lang={} stats={} due={} lesson={}",
                d.learner.lang,
                d.stats.is_some(),
                d.due.len(),
                d.lesson.map(|l| l.phrases.len()).unwrap_or(0)
            ),
            Err(e) => println!("err {e}"),
        }
    }
}
