//! What he wants: he sets himself a goal, does what brings him nearest to it, and leaves what brings nothing.
//!
//! There are only a few things he may do by himself, each with its own limits elsewhere (how long a day, how many
//! pages, only when you allowed it). Here he chooses among them: what paid off lately comes first, what he
//! hasn't done for days gets another try, and when nothing helps any more he rests instead of wasting power.
//! Kept in %APPDATA%\MomoPet\will.json.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Act {
    Zuma,
    Read,
    Words,
    Ninja,
}
const ACTS: usize = 4;

/// How he stands, to set goals by.
#[derive(Clone, Default, Debug)]
pub struct Stand {
    /// test games won, of how many, and the mean longest domino
    pub test: Option<(u32, u32, f32)>,
    /// pages he found by himself; a topic of yours he can read on from
    pub pages: u32,
    pub topic: Option<String>,
    /// your ways of saying things he understands, of how many
    pub words: (u32, u32),
    /// goals reached in Mini Ninjas, when he may go there
    pub ninja: Option<u32>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Aim {
    /// so many of his test games, of how many
    Wins(u32, u32),
    /// tenths of a group
    Domino(u32),
    /// so many pages in all, reading on from this topic
    Pages(u32, String),
    Words(u32),
    Ninja(u32),
}

impl Aim {
    fn act(&self) -> Act {
        match self {
            Aim::Wins(..) | Aim::Domino(_) => Act::Zuma,
            Aim::Pages(..) => Act::Read,
            Aim::Words(_) => Act::Words,
            Aim::Ninja(_) => Act::Ninja,
        }
    }

    fn reached(&self, s: &Stand) -> bool {
        match self {
            Aim::Wins(n, _) => s.test.is_some_and(|t| t.0 >= *n),
            Aim::Domino(n) => s.test.is_some_and(|t| t.2 * 10.0 >= *n as f32),
            Aim::Pages(n, _) => s.pages >= *n,
            Aim::Words(n) => s.words.0 >= *n,
            Aim::Ninja(n) => s.ninja.is_some_and(|g| g >= *n),
        }
    }

    fn said(&self, fr: bool) -> String {
        match (self, fr) {
            (Aim::Wins(n, of), false) => format!("win {n} of my {of} Zuma test games"),
            (Aim::Wins(n, of), true) => format!("gagner {n} de mes {of} parties test à Zuma"),
            (Aim::Domino(n), false) => format!("make dominoes of {}.{} on average in Zuma", n / 10, n % 10),
            (Aim::Domino(n), true) => format!("faire des dominos de {},{} en moyenne à Zuma", n / 10, n % 10),
            (Aim::Pages(_, t), false) => format!("read more around {t}"),
            (Aim::Pages(_, t), true) => format!("lire davantage autour de « {t} »"),
            (Aim::Words(n), false) => format!("understand all {n} of your own ways of saying things"),
            (Aim::Words(n), true) => format!("comprendre tes {n} façons à toi de dire les choses"),
            (Aim::Ninja(_), false) => "reach the next goal in Mini Ninjas".into(),
            (Aim::Ninja(_), true) => "atteindre le prochain objectif dans Mini Ninjas".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Goal {
    aim: Aim,
    since: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Will {
    /// how much each thing has paid off lately, 0..1
    pays: [f32; ACTS],
    /// the day he last did it
    last: [i64; ACTS],
    /// the day `pays` was last freshened up
    day: i64,
    goal: Option<Goal>,
    /// goals reached, and given up as too hard for now
    reached: u32,
    left: u32,
    /// what you want him to look after most
    focus: Option<Act>,
    /// topics you ask him about
    likes: Vec<(String, u32)>,
    /// a goal he just reached, to tell
    tell: Option<Aim>,
    /// nothing helped any more, so he rests that day
    rests: i64,
}

impl Default for Will {
    fn default() -> Will {
        Will { pays: [0.8; ACTS], last: [0; ACTS], day: 0, goal: None, reached: 0, left: 0, focus: None, likes: vec![], tell: None, rests: 0 }
    }
}

/// below this it isn't worth the power
const WORTH: f32 = 0.12;
/// days until he sees that a goal is too hard for now
const PATIENCE: i64 = 6;

impl Will {
    /// A new day: what didn't help before may help today.
    fn wake(&mut self, day: i64) {
        if self.day != day {
            self.day = day;
            for p in &mut self.pays {
                *p = if p.is_finite() { (*p + 0.4).clamp(0.0, 1.0).max(0.5) } else { 0.8 };
            }
        }
    }

    fn value(&self, a: Act, day: i64) -> f32 {
        let i = a as usize;
        let idle = (day - self.last[i]).clamp(0, 6) as f32 * 0.04;
        let aims = self.goal.as_ref().is_some_and(|g| g.aim.act() == a);
        self.pays[i] * if aims { 1.4 } else { 1.0 } + idle + if self.focus == Some(a) { 1.0 } else { 0.0 }
    }

    /// What to do next. `done`: how often he did each of them in this sitting. None: nothing is worth it.
    fn pick(&self, may: &[Act], done: &[u32; ACTS], day: i64, must: bool) -> Option<Act> {
        // (what you taught him comes first)
        if may.contains(&Act::Words) {
            return Some(Act::Words);
        }
        let v = |a: &Act| self.value(*a, day) / (1.0 + 0.05 * done[*a as usize].min(8) as f32);
        may.iter().copied().max_by(|a, b| v(a).total_cmp(&v(b))).filter(|a| must || self.pays[*a as usize] > WORTH || self.focus == Some(*a))
    }

    /// `gain`: 0 (nothing came of it) to 1.
    fn did(&mut self, a: Act, gain: f32, day: i64) {
        let p = &mut self.pays[a as usize];
        let g = gain.clamp(0.0, 1.0);
        // (joy comes fast, boredom slowly)
        *p += (g - *p) * if g > *p { 0.6 } else { 0.05 };
        self.last[a as usize] = day;
    }

    fn aim(&self, a: Act, s: &Stand) -> Option<Aim> {
        match a {
            Act::Zuma => {
                let (won, of, long) = s.test?;
                // (a third of what is missing; once he hardly loses, longer dominoes)
                Some(if won * 20 < of * 19 { Aim::Wins(won + (of - won).div_ceil(3), of) } else { Aim::Domino((long * 10.0) as u32 + 3) })
            }
            Act::Read => Some(Aim::Pages(s.pages + 3, s.topic.clone()?)),
            Act::Words => (s.words.0 < s.words.1).then_some(Aim::Words(s.words.1)),
            Act::Ninja => Some(Aim::Ninja(s.ninja? + 1)),
        }
    }

    /// Is his goal reached, or too hard? Then the next one: where he expects most.
    fn think(&mut self, s: &Stand, day: i64) {
        self.wake(day);
        let mut hard = None;
        if let Some(g) = &self.goal {
            if g.aim.reached(s) {
                self.reached += 1;
                self.tell = Some(g.aim.clone());
                self.goal = None;
            } else if day - g.since > PATIENCE || self.focus.is_some_and(|f| f != g.aim.act() && self.aim(f, s).is_some()) || self.aim(g.aim.act(), s).is_none() {
                if day - g.since > PATIENCE {
                    self.left += 1;
                    hard = Some(g.aim.act());
                }
                self.goal = None;
            }
        }
        if self.goal.is_none() {
            let all = [Act::Zuma, Act::Read, Act::Words, Act::Ninja];
            let best = all.into_iter().filter(|a| Some(*a) != hard).filter_map(|a| Some((self.value(a, day), self.aim(a, s)?))).max_by(|a, b| a.0.total_cmp(&b.0));
            self.goal = best.map(|(_, aim)| Goal { aim, since: day });
        }
    }
}

// ---------------------------------------------------------------- his own, on disk

static MINE: Mutex<Option<Will>> = Mutex::new(None);

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").filter(|_| !cfg!(test)).map(|a| std::path::PathBuf::from(a).join("MomoPet").join("will.json"))
}

fn with<T>(f: impl FnOnce(&mut Will) -> T) -> T {
    let mut w = MINE.lock().unwrap_or_else(|e| e.into_inner());
    f(w.get_or_insert_with(|| path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()))
}

fn changes<T>(f: impl FnOnce(&mut Will) -> T) -> T {
    with(|w| {
        let r = f(w);
        if let (Some(p), Ok(t)) = (path(), serde_json::to_string_pretty(w)) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
        r
    })
}

pub fn pick(may: &[Act], done: &[u32; ACTS], day: i64, must: bool) -> Option<Act> {
    with(|w| w.pick(may, done, day, must))
}

pub fn did(a: Act, gain: f32, day: i64) {
    changes(|w| w.did(a, gain, day));
}

/// He looks where he stands. True: he just reached his goal.
pub fn think(s: &Stand, day: i64) -> bool {
    changes(|w| {
        let had = w.reached;
        w.think(s, day);
        w.reached > had
    })
}

/// Nothing helps any more today.
pub fn rest(day: i64) {
    changes(|w| w.rests = day);
}

pub fn rests(day: i64) -> bool {
    with(|w| w.rests == day && w.focus.is_none())
}

/// How long until he goes to Mini Ninjas again: sooner when it went well.
pub fn away() -> std::time::Duration {
    let p = with(|w| w.pays[Act::Ninja as usize]);
    std::time::Duration::from_secs(if p > 0.7 { 2 } else if p > 0.35 { 3 } else { 6 } * 3600)
}

/// You asked him about this topic: he'll read on there first.
pub fn liked(topic: &str) {
    changes(|w| {
        match w.likes.iter_mut().find(|l| l.0 == topic) {
            Some(l) => l.1 += 1,
            None => w.likes.push((topic.into(), 1)),
        }
        if w.likes.len() > 40 {
            w.likes.remove(0);
        }
    });
}

pub fn likes(topic: &str) -> u32 {
    with(|w| w.likes.iter().find(|l| l.0 == topic).map_or(0, |l| l.1))
}

pub fn forget_likes() {
    changes(|w| {
        w.likes.clear();
        w.goal = w.goal.take().filter(|g| !matches!(g.aim, Aim::Pages(..)));
        w.tell = w.tell.take().filter(|a| !matches!(a, Aim::Pages(..)));
    });
}

pub fn goal(fr: bool) -> Option<String> {
    with(|w| w.goal.as_ref().map(|g| g.aim.said(fr)))
}

/// "I reached my goal", once.
pub fn news(fr: bool) -> Option<String> {
    if with(|w| w.tell.is_none()) {
        return None;
    }
    let (had, next) = changes(|w| (w.tell.take(), w.goal.clone()));
    let had = had?.said(fr);
    let next = next.map(|g| g.aim.said(fr));
    Some(match (fr, next) {
        (false, Some(n)) => format!("I did it! My goal was to {had}. Next I want to {n}."),
        (false, None) => format!("I did it! My goal was to {had}."),
        (true, Some(n)) => format!("J'ai réussi ! Mon but était de {had}. Maintenant je veux {n}."),
        (true, None) => format!("J'ai réussi ! Mon but était de {had}."),
    })
}

/// "What's your goal?", "concentrate on Zuma", "do what you like".
pub fn asked(low: &str, fr: bool) -> Option<String> {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    let name = |a: Act| match a {
        Act::Zuma => "Zuma",
        Act::Read => if fr { "la lecture" } else { "reading" },
        Act::Words => if fr { "tes mots" } else { "your words" },
        Act::Ninja => "Mini Ninjas",
    };
    if matches!(low, "what s your goal" | "what is your goal" | "your goal" | "what are your goals" | "what do you want" | "what do you want to do" | "what are you working on" | "what s your plan" | "what is your plan" | "what are your plans" | "quel est ton but" | "c est quoi ton but" | "ton but" | "quels sont tes buts" | "tu travailles sur quoi" | "quel est ton plan" | "que veux tu faire") {
        let (reached, left, focus, day_off) = with(|w| (w.reached, w.left, w.focus, w.rests == w.day && w.day > 0));
        let mut s = match goal(fr) {
            Some(g) => t(&format!("I set myself a goal: {g}."), &format!("Je me suis fixé un but : {g}.")),
            None => t("I haven't set myself a goal yet: I'll look where I stand at my next training.", "Je ne me suis pas encore fixé de but : je regarderai où j'en suis au prochain entraînement."),
        };
        if reached > 0 {
            s += &t(&format!(" So far I've reached {reached}."), &format!(" J'en ai déjà atteint {reached}."));
        }
        if left > 0 {
            s += &t(&format!(" {left} I put off, too hard for now."), &format!(" J'en ai remis {left} à plus tard, trop dur pour l'instant."));
        }
        if let Some(f) = focus {
            s += &t(&format!(" You asked me to concentrate on {}.", name(f)), &format!(" Tu m'as demandé de me concentrer sur {}.", name(f)));
        } else if day_off {
            s += &t(" Today nothing I tried helped any more, so I'm resting.", " Aujourd'hui plus rien ne m'aidait, alors je me repose.");
        }
        return Some(s);
    }
    if matches!(low, "do what you want" | "do what you like" | "choose your own goal" | "choose your own goals" | "decide by yourself" | "decide for yourself" | "fais ce que tu veux" | "choisis ton but" | "choisis tes buts" | "decide tout seul") {
        changes(|w| w.focus = None);
        return Some(t("Then I'll choose myself what's most worth it. Ask \"what's your goal?\" any time.", "Alors je choisis moi-même ce qui vaut le plus la peine. Demande « quel est ton but ? » quand tu veux."));
    }
    let on = ["concentrate on ", "focus on ", "your goal is ", "concentre toi sur ", "ton but est "].iter().find_map(|s| low.strip_prefix(s))?;
    let a = match on {
        "zuma" => Act::Zuma,
        "reading" | "wikipedia" | "la lecture" => Act::Read,
        "mini ninjas" | "mini ninja" => Act::Ninja,
        _ => return None,
    };
    if a == Act::Ninja && crate::brain::store().alone != Some(true) {
        return Some(t("I'd love to! First let me play there while you work: say \"play on your own\".", "Avec plaisir ! Laisse-moi d'abord y jouer pendant que tu travailles : dis « joue tout seul »."));
    }
    if a == Act::Read && !crate::brain::store().reads {
        return Some(t("First let me read on my own again: say \"read by yourself\".", "Laisse-moi d'abord relire tout seul : dis « lis tout seul »."));
    }
    changes(|w| w.focus = Some(a));
    Some(t(&format!("Okay, {} comes first from now on. \"Do what you like\" lets me choose again.", name(a)), &format!("D'accord, {} d'abord à partir de maintenant. « Fais ce que tu veux » me laisse choisir.", name(a))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stand() -> Stand {
        Stand { test: Some((43, 60, 3.2)), pages: 4, topic: Some("volcanoes".into()), words: (9, 11), ninja: Some(2) }
    }

    #[test]
    fn he_does_what_pays_off() {
        // reading goes on well, Zuma brings nothing any more: over some days he turns to reading
        let (mut w, mut n) = (Will::default(), [0u32; ACTS]);
        for day in 1..=5 {
            w.think(&stand(), day);
            let mut done = [0; ACTS];
            for _ in 0..60 {
                let Some(a) = w.pick(&[Act::Zuma, Act::Read], &done, day, false) else { break };
                done[a as usize] += 1;
                n[a as usize] += 1;
                w.did(a, if a == Act::Read { 0.7 } else { 0.0 }, day);
            }
        }
        assert!(n[Act::Read as usize] > n[Act::Zuma as usize] * 3, "{n:?}");
        assert!(n[Act::Zuma as usize] >= 5, "he still tries it now and then: {n:?}");
    }

    #[test]
    fn he_rests_when_nothing_helps() {
        let mut w = Will::default();
        w.think(&stand(), 1);
        let mut done = [0; ACTS];
        let n = (0..500).take_while(|_| {
            let a = w.pick(&[Act::Zuma], &done, 1, false);
            if a.is_some() {
                done[0] += 1;
                w.did(Act::Zuma, 0.0, 1);
            }
            a.is_some()
        }).count();
        assert!((25..60).contains(&n), "{n}");
        // told to train he goes on, and the next day he tries again
        assert_eq!(w.pick(&[Act::Zuma], &done, 1, true), Some(Act::Zuma));
        w.wake(2);
        assert!(w.pick(&[Act::Zuma], &[0; ACTS], 2, false).is_some());
        // (nothing he may do: nothing he does)
        assert_eq!(w.pick(&[], &done, 2, true), None);
    }

    #[test]
    fn goals_are_reached_or_put_off() {
        let (mut w, mut s) = (Will { focus: Some(Act::Zuma), ..Default::default() }, stand());
        w.think(&s, 1);
        assert_eq!(w.goal.as_ref().unwrap().aim, Aim::Wins(49, 60));
        s.test = Some((50, 60, 3.3));
        w.think(&s, 2);
        assert_eq!((w.reached, w.tell.clone(), w.goal.as_ref().unwrap().aim.clone()), (1, Some(Aim::Wins(49, 60)), Aim::Wins(54, 60)));
        // he hardly loses: longer dominoes
        s.test = Some((58, 60, 4.6));
        w.think(&s, 3);
        assert_eq!(w.goal.as_ref().unwrap().aim, Aim::Domino(49));
        // a week without getting there: something else
        w.focus = None;
        w.think(&s, 12);
        assert!(w.left == 1 && w.goal.as_ref().unwrap().aim.act() != Act::Zuma);
        // what he may no longer do is no goal
        let less = Stand { test: s.test, ..Default::default() };
        w.think(&less, 13);
        assert_eq!(w.goal.as_ref().unwrap().aim.act(), Act::Zuma);
    }

    #[test]
    fn says_what_he_wants() {
        think(&stand(), 1);
        assert!(asked("what s your goal", false).is_some_and(|a| a.contains("I set myself a goal")));
        assert!(asked("concentrate on zuma", true).is_some_and(|a| a.contains("Zuma d'abord")));
        assert!(asked("focus on my homework", false).is_none() && asked("what do you want for lunch", false).is_none());
        assert!(asked("do what you like", false).is_some());
    }
}
