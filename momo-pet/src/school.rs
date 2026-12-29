//! He gets better by himself while you are away: he plays practice Zuma and keeps a new way of
//! playing only when it wins more, and he goes over what you taught him until he understands
//! sentences like it (mind.rs), if his exams still go well.
//!
//! Light by design: one thread at background priority, only when nobody has touched the PC for ten
//! minutes, on the plug, with no game open (a controller doesn't move the mouse) and nothing heavy running, a quarter of an hour a day at most. No internet:
//! what he knows of you stays in %APPDATA%\MomoPet.

use crate::brain::{self, store};
use crate::zuma::{practice, Knobs};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// seconds of practice a day
const A_DAY: f32 = 900.0;
/// nobody there for so many seconds
const ALONE: u32 = 600;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Book {
    day: i64,
    /// seconds practised that day
    spent: f32,
    /// how he plays Zuma now, when he found something better
    knobs: Option<Knobs>,
    /// ways of playing tried and kept
    tried: u32,
    kept: u32,
    games: u32,
    /// the last better way, on the same new games: wins and mean longest domino, before and after
    better: Option<Better>,
    /// what he had been taught when he last went over it
    lessons: u64,
    /// ways of saying things he understands, of how many
    words: (usize, usize),
    /// something new you haven't heard about
    news: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
struct Better {
    of: u32,
    won: (u32, u32),
    domino: (f32, f32),
}

static NOW: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("school.json"))
}

fn book() -> Book {
    path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write(b: &Book) {
    // (tests never touch his real notebook)
    let (Some(p), Ok(t)) = (path().filter(|_| !cfg!(test)), serde_json::to_string_pretty(b)) else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, t).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

fn today() -> i64 {
    crate::notes::now().div_euclid(1440)
}

/// May he go on? Asked again and again while he practises.
fn may() -> bool {
    if !cfg!(test) && crate::pc::game_on() {
        return false;
    }
    NOW.load(Ordering::SeqCst) || store().practises && brain::IDLE_SECS.load(Ordering::Relaxed) > 60 && !brain::BUSY.load(Ordering::Relaxed)
}

pub fn start() {
    if let Some(k) = book().knobs {
        k.keep();
    }
    let _ = std::thread::Builder::new().name("momo-school".into()).spawn(|| {
        unsafe {
            use windows::Win32::System::Threading::*;
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
        }
        let mut quiet = crate::life::cpu();
        let mut tick = 0;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            tick += 1;
            let asked = NOW.load(Ordering::SeqCst);
            if !asked {
                if tick % 30 != 0 {
                    continue;
                }
                // (how busy the PC was this last minute)
                let was = std::mem::replace(&mut quiet, crate::life::cpu());
                let load = quiet.0.saturating_sub(was.0) as f32 / quiet.1.saturating_sub(was.1).max(1) as f32;
                let plugged = crate::life::battery().is_none_or(|b| b.1);
                let b = book();
                if load > 0.35 || !plugged || !may() || brain::IDLE_SECS.load(Ordering::Relaxed) < ALONE || b.day == today() && b.spent >= A_DAY {
                    continue;
                }
            }
            BUSY.store(true, Ordering::SeqCst);
            hour(if asked { 60.0 } else { 120.0 });
            BUSY.store(false, Ordering::SeqCst);
            NOW.store(false, Ordering::SeqCst);
            quiet = crate::life::cpu();
        }
    });
}

/// (testing) So long at school, now, and what came of it.
pub fn try_out(secs: f32) -> String {
    NOW.store(true, Ordering::SeqCst);
    hour(secs);
    NOW.store(false, Ordering::SeqCst);
    report(&book(), false)
}

/// A little while at school: what you taught him first, then games.
fn hour(secs: f32) {
    let t0 = Instant::now();
    let mut b = book();
    if b.day != today() {
        (b.day, b.spent) = (today(), 0.0);
    }
    words(&mut b);
    if let Some(dir) = crate::zuma_hands::folder(None) {
        let tracks = practice::tracks(Some(&dir));
        while may() && t0.elapsed().as_secs_f32() < secs {
            if !games(&mut b, &tracks) {
                break;
            }
        }
    }
    b.spent += t0.elapsed().as_secs_f32();
    write(&b);
}

fn words(b: &mut Book) {
    let v = crate::order::lessons();
    let mark = v.iter().flat_map(|(a, b)| a.bytes().chain([0]).chain(b.bytes()).chain([1])).fold(0xcbf2_9ce4_8422_2325u64, |h, c| (h ^ c as u64).wrapping_mul(0x100_0000_01b3));
    if v.is_empty() || mark == b.lessons {
        return;
    }
    let m = crate::mind::practise(&v, may);
    if m.is_none() && !may() {
        return; // (you came back: another time)
    }
    b.lessons = mark;
    if let Some(m) = m {
        b.news |= m.kept && m.knows > b.words.0;
        b.words = (m.knows, m.of);
    }
}

/// What a game was worth: its longest domino; losing one costs far more than a domino is worth.
fn worth((won, domino): (bool, u32)) -> f32 {
    if won { domino as f32 } else { -14.0 }
}

type Pair = ((bool, u32), (bool, u32));

/// The same `n` games, played both ways. None: he had to stop.
fn both(tracks: &[practice::Track], seed: u32, n: u32, a: Knobs, b: Knobs) -> Option<Vec<Pair>> {
    (0..n).map(|i| {
        let t = &tracks[(i as usize + seed as usize) % tracks.len()];
        let s = seed.wrapping_add(i);
        may().then(|| (practice::game(t, s, a), practice::game(t, s, b)))
    }).collect()
}

/// How much better the second way was, in its own uncertainty.
fn sure(v: &[Pair]) -> f32 {
    let d: Vec<f32> = v.iter().map(|p| worth(p.1) - worth(p.0)).collect();
    let n = d.len().max(2) as f32;
    let mean = d.iter().sum::<f32>() / n;
    let var = d.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (n - 1.0);
    if mean == 0.0 { 0.0 } else { mean / (var / n).sqrt().max(1e-3) }
}

/// He tries another way of playing. A lucky one is not enough: it has to win again in new games.
fn games(b: &mut Book, tracks: &[practice::Track]) -> bool {
    let mut dice = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u32) | 1;
    let mut roll = |n: u32| {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 4) % n
    };
    let now = Knobs::now();
    let other = now.another(&mut roll);
    let Some(first) = both(tracks, roll(1 << 20), 40, now, other) else { return false };
    b.tried += 1;
    b.games += 80;
    if sure(&first) < 1.0 {
        return true;
    }
    let Some(again) = both(tracks, roll(1 << 20), 120, now, other) else { return false };
    b.games += 240;
    let count = |f: &dyn Fn(&Pair) -> (bool, u32)| (again.iter().filter(|p| f(p).0).count() as u32, again.iter().map(|p| f(p).1).sum::<u32>() as f32 / again.len() as f32);
    let (was, is) = (count(&|p| p.0), count(&|p| p.1));
    if sure(&again) > 2.0 && is.0 >= was.0 {
        other.keep();
        b.knobs = Some(other);
        b.kept += 1;
        b.better = Some(Better { of: again.len() as u32, won: (was.0, is.0), domino: (was.1, is.1) });
        b.news = true;
        write(b);
    }
    true
}

/// "What did you learn?", "go and practise", "stop practising": his answer.
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let low = crate::hands::plain(text);
    let low = low.trim_start_matches("momo ").trim_end_matches(" momo");
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    match low {
        "what did you learn" | "what have you learned" | "what have you learnt" | "what did you learn today" | "what did you learn by yourself" | "what did you practise" | "what did you practice" | "did you learn something" | "did you learn anything"
        | "qu as tu appris" | "qu est ce que tu as appris" | "tu as appris quoi" | "t as appris quoi" | "tu as appris quelque chose" | "qu est ce que tu as appris aujourd hui" => Some(report(&book(), fr)),
        "go practise" | "go practice" | "go and practise" | "go and practice" | "practise" | "practice" | "practise zuma" | "practice zuma" | "go practise zuma" | "go practice zuma" | "entraine toi" | "va t entrainer" | "entraine toi a zuma" => {
            NOW.store(true, Ordering::SeqCst);
            Some(t("Okay! I'll practise for about a minute. Then ask me what I learned.", "D'accord ! Je m'entraîne une petite minute. Ensuite, demande-moi ce que j'ai appris."))
        }
        "stop practising" | "stop practicing" | "don t practise" | "don t practice" | "arrete de t entrainer" | "ne t entraine plus" => {
            NOW.store(false, Ordering::SeqCst);
            Some(switch(false, fr))
        }
        "practise by yourself" | "practice by yourself" | "practise while i m away" | "practice while i m away" | "entraine toi tout seul" | "entraine toi quand je ne suis pas la" => Some(switch(true, fr)),
        _ => None,
    }
}

pub fn switch(on: bool, fr: bool) -> String {
    {
        let mut s = store();
        s.practises = on;
        s.save();
    }
    match (on, fr) {
        (true, false) => "Okay! When you're away for ten minutes I'll practise: Zuma, and the words you taught me. A quarter of an hour a day at most, and only on this PC.",
        (true, true) => "D'accord ! Quand tu es parti dix minutes, je m'entraîne : Zuma, et les mots que tu m'as appris. Un quart d'heure par jour au plus, et seulement sur ce PC.",
        (false, false) => "Okay, no more practice while you're away.",
        (false, true) => "D'accord, je ne m'entraîne plus quand tu n'es pas là.",
    }
    .into()
}

/// What came of it, as it was: nothing better found is said too.
fn report(b: &Book, fr: bool) -> String {
    let mut v = vec![];
    if b.words.1 > 0 {
        let (k, n) = b.words;
        v.push(if fr { format!("J'ai révisé tes mots : je comprends {k} de tes {n} façons de parler, et les phrases qui y ressemblent.") } else { format!("I went over your words: I understand {k} of your {n} ways of saying things, and sentences like them.") });
    }
    if b.tried > 0 {
        let (g, tr) = (b.games, b.tried);
        v.push(if fr { format!("À Zuma, j'ai joué {g} parties d'entraînement et essayé {tr} façons de jouer.") } else { format!("At Zuma I played {g} practice games and tried {tr} ways of playing.") });
        v.push(match b.better {
            Some(r) if fr => format!("J'en ai gardé {}. La dernière : {} parties gagnées sur {} au lieu de {}, dominos de {:.1} au lieu de {:.1}.", b.kept, r.won.1, r.of, r.won.0, r.domino.1, r.domino.0),
            Some(r) => format!("I kept {}. The last one: {} of {} games won instead of {}, dominoes of {:.1} instead of {:.1}.", b.kept, r.won.1, r.of, r.won.0, r.domino.1, r.domino.0),
            None if fr => "Rien de mieux pour l'instant : je joue comme avant.".into(),
            None => "Nothing better yet, so I still play the way I did.".into(),
        });
    }
    if v.is_empty() {
        return if fr { "Rien encore. Je m'entraîne quand tu es parti dix minutes, ou dis « entraîne-toi ».".into() } else { "Nothing yet. I practise when you're away for ten minutes, or say \"go practise\".".into() };
    }
    v.join(" ")
}

/// Something new to tell, once.
pub fn news(fr: bool) -> Option<String> {
    if BUSY.load(Ordering::SeqCst) || !store().practises {
        return None;
    }
    let mut b = book();
    if !std::mem::take(&mut b.news) {
        return None;
    }
    write(&b);
    Some(format!("{} {}", if fr { "Je me suis entraîné !" } else { "I've been practising!" }, report(&b, fr)))
}

/// "Forget what I taught you."
pub fn forget_words() {
    crate::mind::forget();
    let mut b = book();
    (b.words, b.lessons) = ((0, 0), 0);
    write(&b);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_knows_better_from_lucky() {
        let same = vec![((true, 5), (true, 5)); 40];
        assert_eq!(sure(&same), 0.0);
        let better: Vec<Pair> = (0..40).map(|i| ((true, 5 + i % 3), (true, 7 + i % 4))).collect();
        assert!(sure(&better) > 2.0);
        // bigger dominoes, but a game in five lost: no
        let risky: Vec<Pair> = (0..40).map(|i| ((true, 5), (i % 5 != 0, 8))).collect();
        assert!(sure(&risky) < 1.0);
    }

    #[test]
    fn his_settings_stay_sane() {
        let mut n = 5u32;
        let mut k = Knobs::now().sane();
        for _ in 0..500 {
            k = k.another(|m| { n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345); (n >> 8) % m });
            assert_eq!(k, k.sane());
        }
    }

    #[test]
    fn says_it_as_it_was() {
        assert!(report(&Book::default(), false).starts_with("Nothing yet"));
        let mut b = Book { tried: 3, games: 240, ..Default::default() };
        assert!(report(&b, false).contains("Nothing better yet"));
        b.better = Some(Better { of: 120, won: (110, 115), domino: (5.0, 6.5) });
        b.kept = 1;
        assert!(report(&b, true).contains("115 parties gagnées sur 120 au lieu de 110"));
        assert!(asked("Momo, what did you learn?", false).is_some() && asked("what did you learn at school in physics", false).is_none());
    }

    /// Ten rounds of trying other ways (how long, and does it find any).
    #[test]
    #[ignore]
    fn a_day_at_school() {
        NOW.store(true, Ordering::SeqCst);
        let dir = std::env::var("ZUMA").unwrap();
        let tracks = practice::tracks(Some(std::path::Path::new(&dir)));
        // (from a worse way of playing: does he climb out of it by himself?)
        if let Ok(v) = std::env::var("FROM") {
            Knobs::of(&v).keep();
        }
        let start = Knobs::now();
        let (mut b, t0) = (Book::default(), Instant::now());
        while t0.elapsed().as_secs() < std::env::var("SECS").map_or(50, |s| s.parse().unwrap()) {
            games(&mut b, &tracks);
        }
        println!("{} tracks, {} tried, {} games, kept {} {:?} in {:?}", tracks.len(), b.tried, b.games, b.kept, b.better, t0.elapsed());
        // from where he began to where he is, in games neither has seen
        let v = both(&tracks, 987_654, 160, start, Knobs::now()).unwrap();
        let mean = |f: &dyn Fn(&Pair) -> f32| v.iter().map(f).sum::<f32>() / v.len() as f32;
        println!("won {:.0}% -> {:.0}%, domino {:.1} -> {:.1}", mean(&|p| p.0 .0 as u8 as f32 * 100.0), mean(&|p| p.1 .0 as u8 as f32 * 100.0), mean(&|p| p.0 .1 as f32), mean(&|p| p.1 .1 as f32));
    }
}
