//! His training room: a glass card where you watch him practise. A practice game at a speed you
//! can follow, how he does in the same test games day after day, what he knows, and your switches.
//!
//! His real practice (school.rs) plays thousands of games far too fast to see, so the board shows
//! one more game, played the way he plays now. It only runs while the room is open.

use crate::glass::{Glass, Part, Tone};
use crate::school::{self, Doing};
use crate::zuma::{practice, Knobs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// "open your training room"
pub static OPEN: AtomicBool = AtomicBool::new(false);

/// how much faster than a real game the board plays
const FAST: f32 = 2.0;

#[derive(Default)]
struct Live {
    view: Option<Arc<practice::View>>,
    /// how the last game ended
    end: Option<bool>,
}

pub struct Room {
    card: Glass,
    fr: bool,
    on: Arc<AtomicBool>,
    live: Arc<Mutex<Live>>,
    seen: Option<Arc<practice::View>>,
    looked: Instant,
}

fn parts(l: &school::Look, (reads, practises, alone): (bool, bool, bool), end: Option<bool>, view: Option<Arc<practice::View>>, bro: (bool, crate::broforce::Trained), nin: (bool, crate::ninja::Trained), fr: bool) -> Vec<Part> {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    let now = match l.doing {
        Doing::Choosing => t("Now: choosing what to do next", "En ce moment : je choisis la suite"),
        Doing::Words => t("Now: going over your words", "En ce moment : je révise tes mots"),
        Doing::Reading => t("Now: reading Wikipedia", "En ce moment : je lis Wikipédia"),
        Doing::Zuma => t("Now: trying ways to play Zuma", "En ce moment : j'essaie de mieux jouer"),
        Doing::Nothing if l.told => t("Starting…", "Je commence…"),
        Doing::Nothing if practises => t("Resting. I train when you're away.", "Je me repose. Je m'entraîne en ton absence."),
        Doing::Nothing => t("Resting until you say \"Train now\".", "Je me repose jusqu'à « S'entraîner »."),
    };
    let game = match end {
        Some(true) => t("Practice game: won!", "Partie d'entraînement : gagnée !"),
        Some(false) => t("Practice game: lost. Next one!", "Partie d'entraînement : perdue. La suivante !"),
        None => t("A practice game, twice as fast", "Une partie d'entraînement, deux fois plus vite"),
    };
    let days: Vec<(String, f32)> = l.days.iter().filter_map(|d| d.test.map(|x| (date(d.day, fr), x.1 as f32))).collect();
    let days = days[days.len().saturating_sub(12)..].to_vec();
    // (in Broforce: that level, and how he does there)
    if bro.0 {
        let b = bro.1;
        let now = match b.at {
            Some((m, of, l, _)) => t(&format!("Now: Broforce, mission {m} of {of}, level {l}"), &format!("En ce moment : Broforce, mission {m} sur {of}, niveau {l}")),
            None => t("Now: on my way into Broforce", "En ce moment : j'entre dans Broforce"),
        };
        let row = |a: String, b: String| Part::Row(a, String::new(), b, Tone::Plain);
        let mut v = vec![Part::Title(t("Training room", "Salle d'entraînement")), Part::Note(now), Part::Board(view), Part::Note(t("Red: enemies · green: prisoners · blue: flags", "Rouge : ennemis · vert : prisonniers · bleu : drapeaux"))];
        if let Some((_, _, _, best)) = b.at {
            v.push(row(t("Farthest in this level", "Le plus loin dans ce niveau"), if best >= 100 { t("won", "gagné") } else { format!("{best} %") }));
        }
        v.push(row(t("Levels won", "Niveaux gagnés"), t(&format!("{} of {} tried", b.won, b.tried), &format!("{} sur {} essayés", b.won, b.tried))));
        v.push(row(t("Tries", "Essais"), b.runs.to_string()));
        v.push(row(t("Prisoners freed", "Prisonniers libérés"), b.freed.to_string()));
        v.push(Part::Buttons(vec![("close", t("Close", "Fermer"), false), ("nobro", t("Stop Broforce", "Arrêter Broforce"), true)]));
        return v;
    }
    // (in Mini Ninjas: what he sees there)
    if nin.0 {
        let n = nin.1;
        let row = |a: String, b: String| Part::Row(a, String::new(), b, Tone::Plain);
        return vec![
            Part::Title(t("Training room", "Salle d'entraînement")),
            Part::Note(t("Now: Mini Ninjas, through my eyes", "En ce moment : Mini Ninjas, par mes yeux")),
            Part::Board(view),
            Part::Note(n.goal.map_or_else(|| t("Looking for something to do…", "Je cherche quoi faire…"), |g| t(&format!("My goal: {g}"), &format!("Mon but : {g}")))),
            row(t("Goals reached", "Objectifs atteints"), n.goals.to_string()),
            row(t("Opponents beaten", "Adversaires battus"), n.won.to_string()),
            row(t("Steps on my map", "Pas sur ma carte"), n.steps.to_string()),
            row(t("Time played", "Temps de jeu"), format!("{} min", n.minutes)),
            Part::Buttons(vec![("close", t("Close", "Fermer"), false), ("nonin", t("Stop Mini Ninjas", "Arrêter Mini Ninjas"), true)]),
        ];
    }
    let mut v = vec![Part::Title(t("Training room", "Salle d'entraînement")), Part::Note(now), Part::Board(view)];
    // (his goal in the place of what the board shows: that one sees)
    v.push(Part::Note(match &l.goal {
        Some(g) => t(&format!("My goal: {g}"), &format!("Mon but : {g}")),
        None => game,
    }));
    if let Some((of, won, long)) = l.days.iter().rev().find_map(|d| d.test) {
        v.push(Part::Days(t(&format!("Test games won: {won} of {of} · domino {long:.1}"), &format!("Tests gagnés : {won} sur {of} · domino {long:.1}")), days));
    } else {
        v.push(Part::Note(t("My first test comes with my next training: the same games every day, to see if I get better.", "Mon premier test viendra au prochain entraînement : les mêmes parties chaque jour, pour voir si je progresse.")));
    }
    // (one row: on a small screen the room is as high as it may be)
    if let Some(r) = l.rules.first() {
        v.push(Part::Row(t("Rules I made up", "Règles que j'ai inventées"), String::new(), t(&format!("{} · {} ideas tried", l.rules.len(), l.tried), &format!("{} · {} idées", l.rules.len(), l.tried)), Tone::Plain));
        v.push(Part::Note(if fr { format!("« {r} »") } else { format!("\"{r}\"") }));
    } else {
        v.push(Part::Row(t("Better ways found", "Progrès trouvés"), String::new(), t(&format!("{} of {} tried", l.kept, l.tried), &format!("{} sur {} essayées", l.kept, l.tried)), Tone::Plain));
    }
    let (yours, his) = crate::library::count();
    v.push(Part::Row(t("Topics I've read", "Sujets lus"), String::new(), t(&format!("{} ({his} by myself)", yours + his), &format!("{} (dont {his} seul)", yours + his)), Tone::Plain));
    if l.words.1 > 0 {
        v.push(Part::Row(t("Your words I understand", "Tes mots que je comprends"), String::new(), t(&format!("{} of {}", l.words.0, l.words.1), &format!("{} sur {}", l.words.0, l.words.1)), Tone::Plain));
    }
    if bro.1.tried > 0 {
        v.push(Part::Row(t("Broforce levels won", "Niveaux Broforce gagnés"), String::new(), t(&format!("{} of {} tried", bro.1.won, bro.1.tried), &format!("{} sur {} essayés", bro.1.won, bro.1.tried)), Tone::Plain));
    }
    if nin.1.minutes > 0 {
        v.push(Part::Row(t("Mini Ninjas goals reached", "Objectifs Mini Ninjas"), String::new(), nin.1.goals.to_string(), Tone::Plain));
    }
    v.push(Part::Switch("practises", t("Train while I'm away", "S'entraîner en mon absence"), practises));
    v.push(Part::Switch("reads", t("Read on by myself (Wikipedia)", "Lire tout seul (Wikipédia)"), reads));
    if crate::ninja::ready() {
        v.push(Part::Switch("alone", t("Mini Ninjas while you work", "Mini Ninjas pendant ton travail"), alone));
    }
    let busy = l.told;
    let mut b = vec![("close", t("Close", "Fermer"), false)];
    if crate::broforce::HERE {
        b.push(("bro", "Broforce".into(), false));
    }
    b.push(if busy { ("stop", t("Stop", "Arrêter"), true) } else { ("train", t("Train now", "S'entraîner"), true) });
    v.push(Part::Buttons(b));
    v
}

/// "29 Dec"
fn date(day: i64, fr: bool) -> String {
    let s = crate::notes::fmt(day * 1440);
    let (m, d) = (s.get(5..7).and_then(|m| m.parse::<usize>().ok()).unwrap_or(1), s.get(8..10).unwrap_or("1").trim_start_matches('0').to_string());
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    const FR: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    format!("{d} {}", if fr { FR } else { EN }[(m - 1).min(11)])
}

fn now(fr: bool, l: &Live) -> Vec<Part> {
    let (reads, practises, alone) = {
        let s = crate::brain::store();
        (s.reads, s.practises, s.alone == Some(true))
    };
    parts(&school::look(fr), (reads, practises, alone), l.end, l.view.clone(), (crate::broforce::trains(), crate::broforce::trained()), (crate::ninja::plays(), crate::ninja::trained()), fr)
}

impl Room {
    /// `at`: where the bottom middle of the card goes.
    pub fn new(at: (f32, f32), fr: bool) -> Option<Room> {
        let card = Glass::card(now(fr, &Live::default()), at)?;
        let (on, live) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(Live::default())));
        let (a, b) = (on.clone(), live.clone());
        let _ = std::thread::Builder::new().name("momo-room".into()).spawn(move || plays(a, b));
        Some(Room { card, fr, on, live, seen: None, looked: Instant::now() })
    }

    pub fn tick(&mut self) {
        let clicked = self.card.tick();
        let mut fresh = self.looked.elapsed() > Duration::from_secs(1);
        match clicked.as_deref() {
            Some("close") => self.close(),
            Some("train") => {
                school::train(true);
                fresh = true;
            }
            Some("stop") => {
                school::train(false);
                fresh = true;
            }
            // (the same as saying it, with his answer in his bubble)
            Some("bro") => {
                if let Some(a) = crate::broforce::asked("train in Broforce", self.fr) {
                    crate::brain::say(crate::brain::Said::Reply(a, false));
                }
                fresh = true;
            }
            Some("nobro") => {
                crate::broforce::stop();
                fresh = true;
            }
            Some("nonin") => {
                crate::ninja::stop();
                fresh = true;
            }
            Some("alone") => {
                let _ = crate::chatter::alone(self.card.value("alone") == 1, self.fr);
            }
            Some("reads") => school::reads(self.card.value("reads") == 1),
            Some("practises") => {
                let _ = school::switch(self.card.value("practises") == 1, self.fr);
            }
            _ => {}
        }
        let l = self.live.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = l.view.clone().filter(|v| self.seen.as_ref().is_none_or(|s| !Arc::ptr_eq(s, v))) {
            self.card.live(v.clone());
            self.seen = Some(v);
        }
        if fresh {
            self.looked = Instant::now();
            let p = now(self.fr, &l);
            drop(l);
            self.card.renew(p);
        }
    }

    pub fn close(&mut self) {
        self.on.store(false, Ordering::SeqCst);
        self.card.leave();
    }

    pub fn over(&self) -> bool {
        self.card.gone()
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.on.store(false, Ordering::SeqCst);
    }
}

/// The games on the board, one after the other, while the room is open.
fn plays(on: Arc<AtomicBool>, live: Arc<Mutex<Live>>) {
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
    let tracks = practice::tracks(crate::zuma_hands::folder(None).as_deref());
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs() as u32) % 100_000;
    while on.load(Ordering::SeqCst) {
        // in Broforce he is in the real game: that is what the board shows
        if crate::broforce::trains() {
            if let Some(level) = crate::broforce::seen() {
                shows(&live, level);
            }
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        if crate::ninja::plays() {
            live.lock().unwrap_or_else(|e| e.into_inner()).view = Some(Arc::new(practice::View { photo: crate::ninja::seen(), ..Default::default() }));
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let t0 = Instant::now();
        let mut n = 0u32;
        let (go, shows) = (on.clone(), live.clone());
        let won = practice::watched(&tracks[seed as usize % tracks.len()], seed, Knobs::now(), move |look| {
            n += 1;
            // (sixty steps a second in the game, thirty pictures a second here)
            if n % (2.0 * FAST) as u32 == 0 {
                shows.lock().unwrap_or_else(|e| e.into_inner()).view = Some(Arc::new(look()));
                let due = Duration::from_secs_f32(n as f32 / 60.0 / FAST);
                std::thread::sleep(due.saturating_sub(t0.elapsed()).max(Duration::from_millis(1)));
            }
            go.load(Ordering::SeqCst) && !crate::broforce::trains() && !crate::ninja::plays()
        });
        if !on.load(Ordering::SeqCst) {
            return;
        }
        if crate::broforce::trains() || crate::ninja::plays() {
            continue;
        }
        live.lock().unwrap_or_else(|e| e.into_inner()).end = Some(won);
        std::thread::sleep(Duration::from_millis(2500));
        live.lock().unwrap_or_else(|e| e.into_inner()).end = None;
        seed += 1;
    }
}

/// Broforce on the board.
fn shows(live: &Mutex<Live>, level: crate::broforce::Seen) {
    live.lock().unwrap_or_else(|e| e.into_inner()).view = Some(Arc::new(practice::View { level: Some(level), ..Default::default() }));
}

/// (testing) The room, open for so many seconds: pictures shown, processor time used.
pub fn try_out(secs: f32) -> String {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let Some(mut r) = Room::new((700.0, 1000.0), false) else { return "no room".into() };
    let (t0, mut shown) = (Instant::now(), 0);
    let mut was = None;
    while t0.elapsed().as_secs_f32() < secs {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        r.tick();
        let now = r.seen.as_ref().map(|v| Arc::as_ptr(v) as usize);
        shown += (now != was) as u32;
        was = now;
        std::thread::sleep(Duration::from_millis(16));
    }
    let mut t = [windows::Win32::Foundation::FILETIME::default(); 4];
    let [a, b, k, u] = &mut t;
    let _ = unsafe { windows::Win32::System::Threading::GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(), a, b, k, u) };
    let used = (t[2].dwLowDateTime as f32 + t[3].dwLowDateTime as f32) / 1e7;
    let (w, h, _) = r.card.picture();
    let on = r.on.clone();
    r.close();
    format!("{:.0} pictures a second, {:.0} % of one core, card {w} x {h}, stops: {}", shown as f32 / secs, used / secs * 100.0, !on.load(Ordering::SeqCst))
}

/// (testing) The room as pictures: new, and after some made-up days.
pub fn pictures() -> Vec<Glass> {
    let track = &practice::tracks(crate::zuma_hands::folder(None).as_deref())[0];
    let mut n = 0;
    let last = Arc::new(Mutex::new(None));
    let l = last.clone();
    practice::watched(track, 11, Knobs::now(), move |look| {
        n += 1;
        *l.lock().unwrap() = Some(look());
        n < 900
    });
    let view = last.lock().unwrap().take().map(Arc::new);
    let days = [3.1f32, 3.2, 3.2, 3.4, 3.2, 3.5, 3.6].iter().enumerate().map(|(i, d)| school::Day { day: 20810 + i as i64, read: 1, test: Some((60, [43, 42, 44, 52, 53, 55, 56][i], *d)) }).collect();
    let full = school::Look { doing: Doing::Zuma, told: true, days, tried: 112, kept: 3, words: (9, 11), rules: crate::rules::shown(false), goal: Some("make dominoes of 4.9 on average in Zuma".into()) };
    let french = school::Look { rules: crate::rules::shown(true), goal: Some("faire des dominos de 4,9 en moyenne à Zuma".into()), days: full.days.clone(), ..full };
    let new = school::Look { doing: Doing::Nothing, told: false, days: vec![], tried: 0, kept: 0, words: (0, 0), rules: vec![], goal: None };
    let none = || (false, crate::broforce::Trained::default());
    let some = |on| (on, crate::broforce::Trained { tried: 5, won: 3, runs: 41, freed: 17, at: Some((1, 16, 3, 62)) });
    let nin = |on| (on, crate::ninja::Trained { minutes: 48, goals: 2, won: 3, steps: 372, goal: Some("Find your friend Futo.".into()) });
    let photo = crate::anim::Frame { w: 640, h: 400, px: (0..256_000).map(|i| 0xff00_0000 | (i % 640 / 3) << 16 | (i / 640 / 2) << 8 | 0x60).collect() };
    let sees = Some(Arc::new(practice::View { photo: Some(Arc::new(photo)), ..Default::default() }));
    let mut all = vec![parts(&new, (true, true, false), None, view.clone(), none(), (false, Default::default()), false), parts(&full, (true, true, false), None, view.clone(), some(false), nin(false), false), parts(&french, (false, true, false), Some(true), view, none(), (false, Default::default()), true), parts(&full, (true, true, false), None, sees.clone(), none(), nin(true), false), parts(&full, (true, true, false), None, sees, none(), nin(true), true)];
    // (a level he was in, written down by his player)
    if let Some(level) = std::env::var_os("MOMO_LOOK").and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| crate::broforce::read_seen(&s)) {
        all.push(parts(&full, (true, true, false), None, Some(Arc::new(practice::View { level: Some(level), ..Default::default() })), some(true), (false, Default::default()), false));
    }
    all.into_iter().filter_map(|p| Glass::card(p, (900.0, 1000.0))).collect()
}
