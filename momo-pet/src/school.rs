//! He gets better by himself while you are away: he plays practice Zuma and keeps a new way of
//! playing only when it wins more, and he goes over what you taught him until he understands
//! sentences like it (mind.rs), if his exams still go well.
//!
//! He also reads on: a page or two of Wikipedia close to what you once asked him to read (library.rs).
//! Every day he practises ends with the same test games, so his room (room.rs) shows how he really does.
//!
//! Light by design: one thread at background priority, only when nobody has touched the PC for ten
//! minutes, on the plug, with no game open (a controller doesn't move the mouse) and nothing heavy running, a quarter of an hour a day at most.
//! What he knows of you stays in %APPDATA%\MomoPet.

use crate::brain::{self, store};
use crate::rules;
use crate::will::{self, Act};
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
    /// how he played Zuma before he had a notebook of rules (rules.rs has it now)
    knobs: Option<Knobs>,
    /// ways of playing tried and kept
    tried: u32,
    kept: u32,
    games: u32,
    /// the last better way, on the same new games: wins and mean longest domino, before and after
    better: Option<Better>,
    /// the day he last looked whether his last change was worth it, and whether he took one back just now
    checked: i64,
    back: bool,
    /// practice games won and played at each pace, the old ones fading
    paces: [(f32, f32); 4],
    /// what he had been taught when he last went over it
    lessons: u64,
    /// ways of saying things he understands, of how many
    words: (usize, usize),
    /// something new you haven't heard about
    news: bool,
    /// the page he found by himself last, and your topic it came from
    found: Option<(String, String, bool)>,
    /// the days he practised, the newest last
    pub days: Vec<Day>,
}

/// One day at school.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Day {
    pub day: i64,
    /// pages he found by himself
    pub read: u32,
    /// his test: the same games each time, on ways he never practises on; how many, how many won, mean longest domino
    #[serde(rename = "exam")]
    pub test: Option<(u32, u32, f32)>,
}

/// days he keeps
const DAYS: usize = 60;
/// games of his test
const TEST: u32 = 60;
/// games with little changes in them before he thinks about them again
const LOOKS: u32 = 150;
/// pages a day he reads by himself; more when you send him to learn
const PAGES: u32 = 3;

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
struct Better {
    of: u32,
    won: (u32, u32),
    domino: (f32, f32),
}

static NOW: AtomicBool = AtomicBool::new(false);
/// "I'm going, go and learn": as soon as you are gone, for up to half an hour, once
static SENT: AtomicBool = AtomicBool::new(false);
const SENT_SECS: f32 = 1800.0;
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
    // (told to learn now: only a big game stops him, not a film, nor the Zuma he may be playing)
    if NOW.load(Ordering::SeqCst) {
        return cfg!(test) || std::env::var_os("MOMO_HOME").is_some() || !crate::pc::big_game();
    }
    if !cfg!(test) && crate::pc::game_on() {
        return false;
    }
    (store().practises || SENT.load(Ordering::SeqCst)) && brain::IDLE_SECS.load(Ordering::Relaxed) > 60 && !brain::BUSY.load(Ordering::Relaxed)
}

pub fn start() {
    rules::start(book().knobs);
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
            // (sent off: a minute after your hand has left the mouse)
            let sent = !asked && SENT.load(Ordering::SeqCst) && may();
            if !asked && !sent {
                if tick % 30 != 0 {
                    continue;
                }
                // (how busy the PC was this last minute)
                let was = std::mem::replace(&mut quiet, crate::life::cpu());
                let load = quiet.0.saturating_sub(was.0) as f32 / quiet.1.saturating_sub(was.1).max(1) as f32;
                let plugged = crate::life::battery().is_none_or(|b| b.1);
                let b = book();
                if load > 0.35 || !plugged || !may() || brain::IDLE_SECS.load(Ordering::Relaxed) < ALONE || b.day == today() && b.spent >= A_DAY || will::rests(today()) {
                    continue;
                }
            }
            BUSY.store(true, Ordering::SeqCst);
            hour(if asked || sent { SENT_SECS } else { 120.0 });
            if sent || asked {
                SENT.store(false, Ordering::SeqCst);
                // (you asked for it: you hear what came of it, whatever it is)
                let mut b = book();
                b.news = true;
                write(&b);
            }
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

/// How he stands, for his goals.
fn stand(b: &Book) -> will::Stand {
    will::Stand {
        test: b.days.iter().rev().find_map(|d| d.test).map(|(of, won, long)| (won, of, long)),
        pages: crate::library::count().1 as u32,
        topic: crate::library::onward().filter(|_| store().reads),
        words: (b.words.0 as u32, b.words.1 as u32),
        ninja: (store().alone == Some(true) && crate::ninja::ready()).then(|| crate::ninja::trained().goals),
    }
}

/// A little while at school: he does what he thinks brings him furthest.
fn hour(secs: f32) {
    let t0 = Instant::now();
    let mut b = book();
    if b.day != today() {
        (b.day, b.spent) = (today(), 0.0);
    }
    if b.days.last().is_none_or(|d| d.day != today()) {
        b.days.push(Day { day: today(), ..Default::default() });
        let n = b.days.len().saturating_sub(DAYS);
        b.days.drain(..n);
    }
    let told = secs >= SENT_SECS;
    // (the game's own ways when it is there, and always some he makes up: what helps on all of them is no fluke)
    let game = crate::zuma_hands::folder(None);
    let mut tracks = practice::tracks(game.as_deref());
    if game.is_some() {
        tracks.extend(practice::made_up(0..practice::MADE));
    }
    let exam = practice::made_up(practice::MADE..practice::MADE + TEST);
    doing(Doing::Zuma);
    // (the first time that day, and again when he found a better way)
    if b.days.last().is_some_and(|d| d.test.is_none()) {
        test(&mut b, &exam);
    }
    regrets(&mut b, &tracks);
    let (mut done, mut offline) = ([0u32; 4], false);
    while may() && t0.elapsed().as_secs_f32() < secs {
        doing(Doing::Choosing);
        will::think(&stand(&b), today());
        // what he may do now; what of it, he decides (will.rs)
        let mut can = vec![Act::Zuma];
        if new_words(&b).is_some() && done[Act::Words as usize] == 0 {
            can.push(Act::Words);
        }
        let read = b.days.last().map_or(0, |d| d.read);
        if store().reads && !offline && read < if told { PAGES * 2 } else { PAGES } && crate::library::onward().is_some() {
            can.push(Act::Read);
        }
        let Some(act) = will::pick(&can, &done, today(), told) else {
            will::rest(today());
            break;
        };
        done[act as usize] += 1;
        let gain = match act {
            Act::Words => {
                doing(Doing::Words);
                let was = b.words.0;
                words(&mut b);
                if b.words.0 > was { 1.0 } else { 0.3 }
            }
            Act::Read => {
                doing(Doing::Reading);
                match crate::library::wander(&may) {
                    Some(f) => {
                        // (what you ask about is worth most)
                        let gain = 0.35 + 0.15 * will::likes(&f.1).min(4) as f32;
                        b.found = Some(f);
                        b.news = true;
                        if let Some(d) = b.days.last_mut() {
                            d.read += 1;
                        }
                        write(&b);
                        gain
                    }
                    None => {
                        offline = true;
                        0.0
                    }
                }
            }
            _ => {
                doing(Doing::Zuma);
                let kept = b.kept;
                if !games(&mut b, &tracks) {
                    break;
                }
                if b.kept != kept {
                    test(&mut b, &exam);
                    1.0
                } else {
                    0.0
                }
            }
        };
        if may() || gain > 0.0 {
            will::did(act, gain, today());
        }
    }
    will::think(&stand(&b), today());
    doing(Doing::Nothing);
    b.spent += t0.elapsed().as_secs_f32();
    write(&b);
}

/// His test: always the same games, on ways he never practises on, so that one day compares with another.
fn test(b: &mut Book, tracks: &[practice::Track]) {
    let k = Knobs::now();
    let all = play_all(TEST, |i| practice::game(&tracks[i as usize % tracks.len()], rules::TESTS + i, k));
    let (Some(v), Some(d)) = (all, b.days.last_mut()) else { return };
    d.test = Some((TEST, v.iter().filter(|g| g.0).count() as u32, v.iter().map(|g| g.1).sum::<u32>() as f32 / TEST as f32));
    write(b);
}

/// What he is at, for his room.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Doing {
    Nothing,
    /// looking where he stands, and what to do next
    Choosing,
    Words,
    Reading,
    Zuma,
}

static DOING: std::sync::Mutex<Doing> = std::sync::Mutex::new(Doing::Nothing);

fn doing(d: Doing) {
    *DOING.lock().unwrap_or_else(|e| e.into_inner()) = d;
}

/// All his room shows.
pub struct Look {
    pub doing: Doing,
    /// you told him to learn, and he is at it or about to be
    pub told: bool,
    pub days: Vec<Day>,
    pub tried: u32,
    pub kept: u32,
    pub words: (usize, usize),
    /// the rules he made up, in words
    pub rules: Vec<String>,
    /// what he wants to reach
    pub goal: Option<String>,
}

pub fn look(fr: bool) -> Look {
    let b = book();
    let doing = *DOING.lock().unwrap_or_else(|e| e.into_inner());
    Look { doing, told: NOW.load(Ordering::SeqCst), days: b.days, tried: b.tried, kept: b.kept, words: b.words, rules: Knobs::now().rules.said(fr), goal: will::goal(fr) }
}

/// Is he at it now?
pub fn at_it() -> bool {
    BUSY.load(Ordering::Relaxed)
}

/// These games, one after the other; with a friend at home and nobody at the PC they play them side by side,
/// and get through twice as many. None: he had to stop.
fn play_all<T: Send>(n: u32, game: impl Fn(u32) -> T + Sync) -> Option<Vec<T>> {
    let two = crate::friend::home() && brain::IDLE_SECS.load(Ordering::Relaxed) > 60;
    side_by_side(n, two, game)
}

fn side_by_side<T: Send>(n: u32, two: bool, game: impl Fn(u32) -> T + Sync) -> Option<Vec<T>> {
    let one = |from: u32, to: u32| (from..to).map(|i| may().then(|| game(i))).collect::<Option<Vec<T>>>();
    if n < 2 || !two {
        return one(0, n);
    }
    std::thread::scope(|s| {
        let other = s.spawn(|| {
            unsafe {
                use windows::Win32::System::Threading::*;
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
            }
            one(n / 2, n)
        });
        let mine = one(0, n / 2);
        let his = other.join().ok().flatten();
        mine.zip(his).map(|(mut a, b)| {
            a.extend(b);
            a
        })
    })
}

/// "Train now" and "Stop" in his room.
pub fn train(on: bool) {
    NOW.store(on, Ordering::SeqCst);
    if !on {
        SENT.store(false, Ordering::SeqCst);
    }
}

/// What you taught him since he last went over it: its mark.
fn new_words(b: &Book) -> Option<u64> {
    let v = crate::order::lessons();
    let mark = v.iter().flat_map(|(a, b)| a.bytes().chain([0]).chain(b.bytes()).chain([1])).fold(0xcbf2_9ce4_8422_2325u64, |h, c| (h ^ c as u64).wrapping_mul(0x100_0000_01b3));
    (!v.is_empty() && mark != b.lessons).then_some(mark)
}

fn words(b: &mut Book) {
    let (v, Some(mark)) = (crate::order::lessons(), new_words(b)) else { return };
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

/// He looks for a better way of playing: many games with little changes in them, and when something goes with
/// winning, he puts it to the test against how he plays now, in new games (rules.rs).
fn games(b: &mut Book, tracks: &[practice::Track]) -> bool {
    let mut dice = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u32) | 1;
    let mut roll = |n: u32| {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 4) % n.max(1)
    };
    let now = Knobs::now();
    let mut s = rules::survey();
    for _ in 0..LOOKS / 10 {
        // (half of them at the pace he loses most)
        let ten: Vec<_> = (0..10).map(|_| (s.next(now, &mut roll), if roll(2) == 0 { roll(600_000) } else { roll(150_000) * 4 + weakest(&b.paces) })).collect();
        let Some(got) = play_all(10, |i| {
            let ((_, k), seed) = &ten[i as usize];
            practice::game(&tracks[*seed as usize / 4 % tracks.len()], *seed, *k)
        }) else {
            rules::surveyed(s);
            return false;
        };
        // (what one of them sees, both know)
        for (((v, _), seed), game) in ten.iter().zip(got) {
            s.saw(v, game);
            let p = &mut b.paces[*seed as usize % 4];
            *p = (p.0 * 0.995 + game.0 as u8 as f32, p.1 * 0.995 + 1.0);
            b.games += 1;
        }
    }
    let idea = if s.ready() { s.idea(now) } else { None };
    rules::surveyed(s);
    let Some(idea) = idea else { return true };
    let tried = rules::examine(&mut roll, |seed, n| play_all(n, |i| rules::both(tracks, seed, i, now, idea)));
    let Some(tried) = tried else {
        // (you came back in the middle of it: the same idea another time)
        rules::again();
        return false;
    };
    b.tried += 1;
    b.games += tried.games;
    if let Some(v) = tried.better {
        better(b, idea, &v);
        b.back = false;
        b.kept += 1;
        write(b);
    }
    true
}

/// Which of the four paces he loses most at (practice::KINDS).
fn weakest(p: &[(f32, f32); 4]) -> u32 {
    let won = |x: &(f32, f32)| (x.0 + 1.0) / (x.1 + 1.0);
    (0..4).min_by(|&a, &b| won(&p[a]).total_cmp(&won(&p[b]))).unwrap_or(0) as u32
}

fn better(b: &mut Book, idea: Knobs, v: &[rules::Pair]) {
    let count = |f: fn(&rules::Pair) -> (bool, u32)| (v.iter().filter(|p| f(p).0).count() as u32, v.iter().map(|p| f(p).1).sum::<u32>() as f32 / v.len() as f32);
    let (was, is) = (count(|p| p.0), count(|p| p.1));
    rules::keep(today(), idea, (v.len() as u32, was.0, is.0));
    b.better = Some(Better { of: v.len() as u32, won: (was.0, is.0), domino: (was.1, is.1) });
    b.news = true;
}

/// Was his last change worth it? Once a day he looks again, in new games; when it wasn't, he takes it back.
fn regrets(b: &mut Book, tracks: &[practice::Track]) {
    let Some(old) = rules::before().filter(|_| b.checked != today()) else { return };
    let (now, seed) = (Knobs::now(), (crate::notes::now() as u32).wrapping_mul(7919) % 600_000);
    let all = play_all(160, |i| rules::both(tracks, seed, i, old, now));
    let Some(v) = all else { return };
    b.checked = today();
    b.games += 320;
    if rules::sure(&v) < -1.8 && rules::undo() {
        (b.back, b.news, b.better) = (true, true, None);
    }
    write(b);
}

/// "What did you learn?", "go and practise", "stop practising": his answer.
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let low = crate::hands::plain(text);
    let low = low.trim_start_matches("momo ").trim_end_matches(" momo");
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    let words = format!(" {low} ");
    let has = |v: &[&str]| v.iter().any(|w| words.contains(&format!(" {w} ")));
    // "I'm going, go and learn"
    let leaves = has(&["i m going", "i m leaving", "i m off", "i am going", "i am leaving", "i m away", "i have to go", "i gotta go", "i go", "bye", "see you", "je m en vais", "je pars", "je sors", "j y vais", "je dois y aller", "je m absente", "a plus tard", "au revoir", "while i m away", "while i m gone", "until i m back", "until i come back", "pendant que je suis parti", "pendant mon absence"]);
    let learns = has(&["learn", "practise", "practice", "train", "study by yourself", "apprends", "apprendre", "entraine toi", "t entrainer"]);
    // (what I am going to learn is my business: "I'm going to learn piano")
    let mine = has(&["i m going to", "i am going to", "i go to", "i want", "to learn", "to practise", "to practice", "to train", "i learn", "i practise", "i practice", "i train", "je vais", "je veux", "pour apprendre", "how to"]);
    if leaves && learns && !mine && low.split(' ').count() <= 14 {
        SENT.store(true, Ordering::SeqCst);
        return Some(t("Okay, have a good time! A minute after you're gone I'll start, for half an hour at most: what you taught me first, then whatever brings me furthest. I'll tell you when you're back what came of it.", "D'accord, à tout à l'heure ! Une minute après ton départ je commence, une demi-heure au plus : d'abord ce que tu m'as appris, puis ce qui me fait le plus progresser. À ton retour je te dis ce que ça a donné."));
    }
    // "learn that my sister is called Anna": noted as ever, and he has it in mind when you talk
    if let Some(n) = ["learn that ", "remember that ", "apprends que ", "retiens que "].iter().find(|s| low.starts_with(**s)) {
        let fact: Vec<&str> = text.split_whitespace().collect();
        let skip = n.trim().split(' ').count() + fact.first().is_some_and(|w| crate::hands::plain(w) == "momo") as usize;
        brain_keeps(&fact[skip.min(fact.len())..].join(" "));
        return None;
    }
    // what he can't learn by himself (yet) he says
    if ["learn to play ", "learn how to play ", "apprends a jouer "].iter().any(|s| low.starts_with(s)) && !low.contains("zuma") && !low.contains("broforce") && !low.contains("mini ninja") {
        return Some(t("I can't learn that by myself: I only know Zuma, Broforce and Mini Ninjas. I can read about it (\"learn about chess online\"), or you can teach me: \"learn that…\" for a fact, \"when I say cinema, open Netflix\" for your words, or \"learn Zuma\".", "Ça, je ne peux pas l'apprendre tout seul : je ne connais que Zuma, Broforce et Mini Ninjas. Je peux lire dessus (« apprends des choses sur les échecs en ligne »), ou tu peux m'apprendre : « apprends que… » pour un fait, « quand je dis cinéma, ouvre Netflix » pour tes mots, ou « apprends Zuma »."));
    }
    if matches!(low, "training room" | "your training room" | "open your training room" | "open the training room" | "show me your training room" | "show your training room" | "show me the training room" | "go to your training room" | "how is your training" | "how is your training going" | "how do you improve" | "are you getting better"
        | "salle d entrainement" | "ta salle d entrainement" | "ouvre ta salle d entrainement" | "ouvre la salle d entrainement" | "montre moi ta salle d entrainement" | "montre ta salle d entrainement" | "comment va ton entrainement") {
        crate::room::OPEN.store(true, Ordering::SeqCst);
        return Some(t("Come in, here's my training room!", "Entre, voici ma salle d'entraînement !"));
    }
    if matches!(low, "stop reading by yourself" | "don t read by yourself" | "read by yourself" | "ne lis plus tout seul" | "arrete de lire tout seul" | "lis tout seul") {
        let on = matches!(low, "read by yourself" | "lis tout seul");
        reads(on);
        return Some(if on { t("Okay! While I practise I'll read a few Wikipedia pages around what you asked me to read. Only those titles go out, nothing about you.", "D'accord ! Pendant mes entraînements, je lirai quelques pages de Wikipédia autour de ce que tu m'as demandé de lire. Seuls ces titres sortent, rien sur toi.") } else { t("Okay, I'll only read what you ask for.", "D'accord, je ne lis que ce que tu demandes.") });
    }
    if let Some(a) = will::asked(low, fr).or_else(|| rules::asked(low, fr)) {
        return Some(a);
    }
    match low {
        "what did you learn" | "what have you learned" | "what have you learnt" | "what did you learn today" | "what did you learn by yourself" | "what did you practise" | "what did you practice" | "did you learn something" | "did you learn anything"
        | "qu as tu appris" | "qu est ce que tu as appris" | "tu as appris quoi" | "t as appris quoi" | "tu as appris quelque chose" | "qu est ce que tu as appris aujourd hui" => {
            let (b, online) = (book(), crate::library::lately(fr));
            let home = (online.is_none() || b.tried > 0 || b.words.1 > 0).then(|| report(&b, fr));
            Some([home, online].into_iter().flatten().collect::<Vec<_>>().join(" "))
        }
        "stop learning" | "stop practising" | "stop practicing" | "arrete d apprendre" | "arrete de t entrainer" if NOW.swap(false, Ordering::SeqCst) | SENT.swap(false, Ordering::SeqCst) => {
            Some(t("Okay, I stop here.", "D'accord, j'arrête là."))
        }
        "learn zuma" | "learn to play zuma" | "learn how to play zuma" | "learn my words" | "go learn" | "go and learn" | "learn" | "learn by yourself" | "learn something" | "train yourself" | "apprends" | "va apprendre" | "apprends zuma" | "apprends a jouer a zuma" | "apprends mes mots" | "apprends tout seul" | "apprends quelque chose" | "go practise" | "go practice" | "go and practise" | "go and practice" | "practise" | "practice" | "practise zuma" | "practice zuma" | "go practise zuma" | "go practice zuma" | "entraine toi" | "va t entrainer" | "entraine toi a zuma" => {
            NOW.store(true, Ordering::SeqCst);
            Some(t("Okay! I'll practise for half an hour, quietly, while you do your things. I'll tell you when I'm done, or say \"stop learning\".", "D'accord ! Je m'entraîne une demi-heure, sans te gêner, pendant que tu fais autre chose. Je te dis quand j'ai fini, ou dis « arrête d'apprendre »."))
        }
        "stop practising" | "stop practicing" | "don t practise" | "don t practice" | "arrete de t entrainer" | "ne t entraine plus" => {
            NOW.store(false, Ordering::SeqCst);
            SENT.store(false, Ordering::SeqCst);
            Some(switch(false, fr))
        }
        "practise by yourself" | "practice by yourself" | "practise while i m away" | "practice while i m away" | "entraine toi tout seul" | "entraine toi quand je ne suis pas la" => Some(switch(true, fr)),
        _ => None,
    }
}

pub fn reads(on: bool) {
    if !cfg!(test) {
        let mut s = store();
        s.reads = on;
        s.save();
    }
}

pub fn switch(on: bool, fr: bool) -> String {
    {
        let mut s = store();
        s.practises = on;
        s.save();
    }
    match (on, fr) {
        (true, false) => "Okay! When you're away for ten minutes I'll practise: Zuma, and the words you taught me. A quarter of an hour a day at most. And I read a few Wikipedia pages around what you asked me to read.",
        (true, true) => "D'accord ! Quand tu es parti dix minutes, je m'entraîne : Zuma, et les mots que tu m'as appris. Un quart d'heure par jour au plus. Et je lis quelques pages de Wikipédia autour de ce que tu m'as demandé de lire.",
        (false, false) => "Okay, no more practice while you're away.",
        (false, true) => "D'accord, je ne m'entraîne plus quand tu n'es pas là.",
    }
    .into()
}

fn brain_keeps(fact: &str) {
    if !cfg!(test) {
        crate::banter::keep(fact);
    }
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
            _ if b.back => String::new(),
            None if fr => "Rien de mieux pour l'instant : je joue comme avant.".into(),
            None => "Nothing better yet, so I still play the way I did.".into(),
        });
    }
    if b.back {
        v.push(if fr { "J'ai revérifié mon dernier changement dans de nouvelles parties : il n'aidait pas, je l'ai annulé.".into() } else { "I checked my last change again in new games: it didn't help, so I took it back.".into() });
    } else if let Some(r) = Knobs::now().rules.said(fr).into_iter().next().filter(|_| b.kept > 0) {
        v.push(if fr { format!("Une règle que j'ai trouvée tout seul : « {r} » Dis « montre-moi tes règles » pour les voir.") } else { format!("A rule I found by myself: \"{r}\" Say \"show me your rules\" to see them.") });
    }
    v.retain(|s| !s.is_empty());
    if v.is_empty() {
        return if fr { "Rien encore. Je m'entraîne quand tu es parti dix minutes, ou dis « entraîne-toi ».".into() } else { "Nothing yet. I practise when you're away for ten minutes, or say \"go practise\".".into() };
    }
    v.join(" ")
}

/// Something new to tell, once.
pub fn news(fr: bool) -> Option<String> {
    if BUSY.load(Ordering::SeqCst) {
        return None;
    }
    let mut b = book();
    if !std::mem::take(&mut b.news) {
        return None;
    }
    // (he found something to read: that is worth telling, not his counts)
    if let Some((title, from, _)) = b.found.take() {
        write(&b);
        let what = crate::library::first(&title);
        return Some(if fr { format!("J'ai lu sur « {title} » tout seul, parce que tu m'avais parlé de « {from} ». {what}") } else { format!("I read about {title} by myself, because you once asked me about {from}. {what}") });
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
    fn his_settings_stay_sane() {
        let mut n = 5u32;
        let mut k = Knobs::now().sane();
        for _ in 0..500 {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            k = k.turned((n >> 8) as usize % 10, if n >> 20 & 1 == 0 { 1.3 } else { 0.7 });
            assert_eq!(k, k.sane());
        }
    }

    /// The two of them play the same games as he does alone, and it comes to the same.
    #[test]
    fn two_learn_as_one() {
        NOW.store(true, Ordering::SeqCst);
        let tracks = practice::made_up(0..4);
        let play = |two| side_by_side(12, two, |i| practice::game(&tracks[i as usize % 4], 900 + i, Knobs::made()));
        let (t0, one) = (Instant::now(), play(false));
        let (t1, two) = (Instant::now(), play(true));
        println!("alone {:.2} s, together {:.2} s", (t1 - t0).as_secs_f32(), t1.elapsed().as_secs_f32());
        assert!(one.is_some() && one == two);
    }

    #[test]
    fn he_is_sent_to_learn() {
        for s in ["I'm going, go learn", "bye momo, practise while I'm away", "je m'en vais, apprends", "I'm leaving, go and learn"] {
            assert!(asked(s, false).is_some_and(|t| t.contains("half an hour")), "{s}");
        }
        for s in ["I'm going to learn piano", "I want to learn python", "learn to talk", "bye", "I'm leaving", "learn python", "I have to go to practise football", "learn that my dog is called Rex"] {
            SENT.store(false, Ordering::SeqCst);
            assert!(asked(s, false).is_none() && !SENT.load(Ordering::SeqCst), "{s}");
        }
        assert!(asked("learn to play chess", false).is_some_and(|t| t.contains("teach me")));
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
}
