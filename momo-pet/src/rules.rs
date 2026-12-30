//! The rules he writes himself: "when the chain is close to the hole, go more for shots that take many balls".
//! He makes one up, tries it in practice games against how he plays now, and keeps it only when it wins again
//! in games he has never seen. Every version stays in his notebook, so that he, or you, can go back.
//!
//! A rule is a few numbers in a file, never a program: it only leans a choice between shots he may take
//! anyway. What he is allowed to do is not in there.

use crate::zuma::{practice, Knobs};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// What a rule can look at, all about 0..1: its name in the file is its number, so only add at the end.
/// (when it is high, when it is low, what more of it means), each in English and French
const SEES: [[[&str; 2]; 3]; 17] = [
    [["the shot takes many balls", "le tir enlève beaucoup de billes"], ["the shot takes few balls", "le tir enlève peu de billes"], ["shots that take many balls", "les tirs qui enlèvent beaucoup de billes"]],
    [["it starts a big domino", "il lance un grand domino"], ["it starts no big domino", "il ne lance pas de grand domino"], ["big dominoes", "les grands dominos"]],
    [["it lands among its own colour", "il tombe près de sa couleur"], ["it lands away from its colour", "il tombe loin de sa couleur"], ["landing next to the same colour", "les tirs près de la même couleur"]],
    [["the balls are close to the hole", "les billes sont près du trou"], ["the hole is still far", "le trou est encore loin"], ["anything when it gets close", "tout tir quand ça devient serré"]],
    [["there is plenty of time", "il reste beaucoup de temps"], ["time is short", "le temps presse"], ["shots while there is time", "les tirs tant qu'il y a du temps"]],
    [["I'm building", "je construis"], ["I'm in a hurry", "je me dépêche"], ["shots while building", "les tirs pendant que je construis"]],
    [["the shot flies far", "le tir va loin"], ["the shot is short", "le tir est court"], ["far shots", "les tirs lointains"]],
    [["I swap my two balls", "j'échange mes deux billes"], ["I don't swap", "je n'échange pas"], ["swapping my two balls", "l'échange de mes deux billes"]],
    [["it hits the back", "il touche l'arrière"], ["it hits the front", "il touche l'avant"], ["shots at the back", "les tirs à l'arrière"]],
    [["that piece of chain is long", "ce bout de chaîne est long"], ["that piece of chain is short", "ce bout de chaîne est court"], ["long pieces of chain", "les longs bouts de chaîne"]],
    [["the table is full", "la table est pleine"], ["few balls are left", "il reste peu de billes"], ["shots at a full table", "les tirs quand la table est pleine"]],
    [["my next ball gets a good shot", "ma bille suivante aura un bon tir"], ["my next ball gets nothing", "ma bille suivante n'aura rien"], ["helping my next ball", "l'aide à ma bille suivante"]],
    [["it goes between two of a kind", "il sépare deux billes pareilles"], ["it splits nothing", "il ne sépare rien"], ["splitting two of a kind", "les tirs qui séparent deux pareilles"]],
    [["I am sure where it lands", "je sais bien où il tombe"], ["I am unsure where it lands", "je ne sais pas bien où il tombe"], ["shots I am sure of", "les tirs sûrs"]],
    [["it helps a big plan", "il aide un grand plan"], ["it hurts a big plan", "il gêne un grand plan"], ["shots that help a big plan", "les tirs qui aident un grand plan"]],
    [["the other side would do too", "l'autre côté irait aussi"], ["the other side would be wasted", "l'autre côté serait perdu"], ["shots that work on both sides", "les tirs qui marchent des deux côtés"]],
    [["it catches a special ball", "il attrape une bille spéciale"], ["it catches no special ball", "il n'attrape pas de bille spéciale"], ["special balls", "les billes spéciales"]],
];
pub const SENSES: usize = SEES.len();
pub type Seen = [f32; SENSES];

/// When this is so (more or less than that), lean toward that, so much.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// what must be so: what he looks at, high or low, from where on
    pub when: Option<(u8, bool, f32)>,
    pub toward: u8,
    pub by: f32,
}

/// never more than this many, never stronger than this: a rule leans, it doesn't take over
const MOST: usize = 12;
/// (the other places are for trying things out)
const KEPT: usize = 8;
const STRONG: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules([Option<Rule>; MOST]);

impl Rules {
    pub const NONE: Rules = Rules([None; MOST]);

    pub fn lean(&self, s: &Seen) -> f32 {
        self.0.iter().flatten().filter(|r| r.when.is_none_or(|(i, high, at)| (s[i as usize] > at) == high)).map(|r| r.by * s[r.toward as usize].clamp(-1.0, 1.5)).sum()
    }

    /// This rule too: added to the same one if he has it.
    fn lean_on(&mut self, r: Rule) {
        if let Some(x) = self.0.iter_mut().flatten().find(|x| x.when == r.when && x.toward == r.toward) {
            x.by += r.by;
        } else if let Some(x) = self.0.iter_mut().find(|x| x.is_none()) {
            *x = Some(r);
        }
        for x in &mut self.0 {
            *x = x.filter(|x| x.by.abs() > 0.3);
        }
    }

    pub fn none(&self) -> bool {
        self.0.iter().all(|r| r.is_none())
    }

    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }

    /// What is in the file may have been changed by hand: only what makes sense.
    pub fn sane(mut self) -> Rules {
        for r in &mut self.0 {
            let fine = |r: &Rule| r.by.is_finite() && (r.toward as usize) < SENSES && r.when.is_none_or(|w| (w.0 as usize) < SENSES && w.2.is_finite());
            *r = r.filter(fine).map(|mut r| {
                r.by = r.by.clamp(-STRONG, STRONG);
                r
            });
        }
        self
    }

    /// In words, one line each, the strongest first.
    pub fn said(&self, fr: bool) -> Vec<String> {
        let f = fr as usize;
        let mut v: Vec<&Rule> = self.0.iter().flatten().collect();
        v.sort_by(|a, b| b.by.abs().total_cmp(&a.by.abs()));
        v.into_iter().map(|r| {
            let much = match (r.by.abs() > 5.0, r.by > 0.0) {
                (true, true) => ["I go much more for", "je préfère nettement"],
                (false, true) => ["I go a bit more for", "je préfère un peu"],
                (true, false) => ["I keep well away from", "j'évite nettement"],
                (false, false) => ["I go a bit less for", "j'évite un peu"],
            }[f];
            let what = SEES[r.toward as usize][2][f];
            match r.when {
                Some((i, high, _)) => {
                    let when = SEES[i as usize][!high as usize][f];
                    if fr { format!("Quand {when}, {much} {what}.") } else { format!("When {when}, {much} {what}.") }
                }
                None if fr => format!("Toujours : {much} {what}."),
                None => format!("{much} {what}, always."),
            }
        }).collect()
    }
}

/// (testing) Some rules in words, for a picture of his room.
pub fn shown(fr: bool) -> Vec<String> {
    nudged(Knobs::made(), &[(11, true), (SENSES as u8 + 15, true), (SENSES as u8 + 8, false)]).rules.said(fr)
}

// ---------------------------------------------------------------- trying them

/// What a game was worth: its longest domino; losing one costs far more than a domino is worth.
fn worth((won, domino): (bool, u32)) -> f32 {
    if won { domino as f32 } else { -14.0 }
}

pub type Pair = ((bool, u32), (bool, u32));

/// How much better the second way was, in its own uncertainty.
pub fn sure(v: &[Pair]) -> f32 {
    let d: Vec<f32> = v.iter().map(|p| worth(p.1) - worth(p.0)).collect();
    let n = d.len().max(2) as f32;
    let mean = d.iter().sum::<f32>() / n;
    let var = d.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (n - 1.0);
    if mean == 0.0 { 0.0 } else { mean / (var / n).sqrt().max(1e-3) }
}

/// how many new games each hurdle has, and how sure he must be: many ideas are tried, so luck has to be ruled out
const HURDLES: [(u32, f32); 3] = [(40, 1.0), (120, 1.6), (400, 2.6)];
/// his test games start here: he never practises with them
pub const TESTS: u32 = 700_001;

/// What came of an idea: the games played, and when it got over every hurdle, the last one's games.
pub struct Tried {
    pub games: u32,
    pub better: Option<Vec<Pair>>,
}

/// An idea against how he plays now, the same games both ways. `play`: these games, or None when he had to stop.
pub fn examine(roll: &mut impl FnMut(u32) -> u32, mut play: impl FnMut(u32, u32) -> Option<Vec<Pair>>) -> Option<Tried> {
    let mut games = 0;
    let mut last = vec![];
    for (n, need) in HURDLES {
        last = play(roll(600_000), n)?;
        games += 2 * n;
        if sure(&last) < need {
            return Some(Tried { games, better: None });
        }
    }
    let wins = |f: fn(&Pair) -> bool| last.iter().filter(|p| f(p)).count();
    let fine = wins(|p| p.1 .0) >= wins(|p| p.0 .0);
    Some(Tried { games, better: fine.then_some(last) })
}

// ---------------------------------------------------------------- where ideas come from

/// Little changes he can make: each thing he sees, more or less of it, while building or in a hurry; and
/// his ten settings.
const NUDGES: usize = SENSES * 2 + 10;
/// how strong a nudge is, and how many go into one game
const NUDGE: f32 = 4.0;
const AT_ONCE: usize = 6;

/// Every game he tries things out in has several nudges at once, up or down as the dice say. Over many games
/// he sees which of them went with winning: each game teaches him about all of them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Survey {
    /// for every nudge: the games with it, and what they were worth when up less when down
    n: Vec<f32>,
    sum: Vec<f32>,
    games: f32,
    all: f32,
    squares: f32,
    /// ideas already put to the test
    asked: Vec<Vec<(u8, bool)>>,
}

impl Default for Survey {
    fn default() -> Survey {
        Survey { n: vec![0.0; NUDGES], sum: vec![0.0; NUDGES], games: 0.0, all: 0.0, squares: 0.0, asked: vec![] }
    }
}

fn nudged(mut k: Knobs, all: &[(u8, bool)]) -> Knobs {
    for &(i, up) in all {
        let i = i as usize;
        if i >= SENSES * 2 {
            k = k.turned(i - SENSES * 2, if up { 1.3 } else { 1.0 / 1.3 });
        } else {
            k.rules.lean_on(Rule { when: Some((5, i < SENSES, 0.5)), toward: (i % SENSES) as u8, by: if up { NUDGE } else { -NUDGE } });
        }
    }
    k.sane()
}

impl Survey {
    fn fine(&self) -> bool {
        self.n.len() == NUDGES && self.sum.len() == NUDGES && self.games.is_finite()
    }

    /// How sure he is of a nudge: more than 0, up is better.
    fn lean(&self, i: usize) -> f32 {
        if self.n[i] < 20.0 {
            return 0.0;
        }
        let mean = self.all / self.games;
        let sd = (self.squares / self.games - mean * mean).max(0.01).sqrt();
        self.sum[i] / self.n[i].sqrt() / sd
    }

    /// What goes into the next game: half of it what looks promising, half anything.
    pub fn next(&self, now: Knobs, dice: &mut impl FnMut(u32) -> u32) -> (Vec<(u8, bool)>, Knobs) {
        let mut best: Vec<usize> = (0..NUDGES).collect();
        best.sort_by(|&a, &b| self.lean(b).abs().total_cmp(&self.lean(a).abs()));
        let mut v: Vec<(u8, bool)> = vec![];
        while v.len() < AT_ONCE {
            let i = if v.len() % 2 == 0 { best[dice(12) as usize] } else { dice(NUDGES as u32) as usize } as u8;
            if !v.iter().any(|x| x.0 == i) {
                v.push((i, dice(2) == 0));
            }
        }
        let k = nudged(now, &v);
        (v, k)
    }

    pub fn saw(&mut self, v: &[(u8, bool)], game: (bool, u32)) {
        let y = worth(game);
        let mean = if self.games > 0.0 { self.all / self.games } else { y };
        (self.games, self.all, self.squares) = (self.games + 1.0, self.all + y, self.squares + y * y);
        for &(i, up) in v {
            self.n[i as usize] += 1.0;
            self.sum[i as usize] += if up { y - mean } else { mean - y };
        }
    }

    /// Enough games to think about?
    pub fn ready(&self) -> bool {
        self.games >= 900.0
    }

    /// The most promising idea he hasn't put to the test: one nudge, or a few together.
    pub fn idea(&mut self, now: Knobs) -> Option<Knobs> {
        let mut all: Vec<(u8, bool, f32)> = (0..NUDGES).map(|i| (i as u8, self.lean(i) > 0.0, self.lean(i).abs())).filter(|x| x.2 > 1.3).collect();
        all.sort_by(|a, b| b.2.total_cmp(&a.2));
        for n in [4, 2, 6, 1, 3] {
            if all.len() < n {
                continue;
            }
            let mut v: Vec<(u8, bool)> = all[..n].iter().map(|x| (x.0, x.1)).collect();
            v.sort_unstable();
            if self.asked.contains(&v) {
                continue;
            }
            let k = nudged(now, &v);
            self.asked.push(v);
            if k.rules.count() <= KEPT && k != now {
                return Some(k);
            }
        }
        None
    }
}

pub fn both(tracks: &[practice::Track], seed: u32, i: u32, a: Knobs, b: Knobs) -> Pair {
    let s = seed + i;
    // (four games on each way, one of every pace)
    let t = &tracks[s as usize / 4 % tracks.len()];
    (practice::game(t, s, a), practice::game(t, s, b))
}

// ---------------------------------------------------------------- his notebook of versions

/// One way he played, from when, and how it did against the one before: of so many new games, wins before and after.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Version {
    pub day: i64,
    pub way: Knobs,
    #[serde(default)]
    pub score: Option<(u32, u32, u32)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notebook {
    /// the last one is how he plays now; empty: as he was made
    pub versions: Vec<Version>,
    /// how he was made when he wrote the last one: made better since, he starts from there
    made: u32,
    /// what he is finding out just now
    survey: Survey,
    /// versions taken back, by him or by you
    pub undone: u32,
}

/// counts up when he is made better
const MADE: u32 = 2;
/// so many he keeps
const KEEPS: usize = 40;

static BOOK: Mutex<Option<Notebook>> = Mutex::new(None);

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("rules.json"))
}

fn with<T>(f: impl FnOnce(&mut Notebook) -> T) -> T {
    let mut b = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    f(b.get_or_insert_with(|| path().filter(|_| !cfg!(test)).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()))
}

fn save(b: &Notebook) {
    let (Some(p), Ok(t)) = (path().filter(|_| !cfg!(test)), serde_json::to_string_pretty(b)) else { return };
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, t).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

/// He starts: plays the way his notebook says. `old`: what he had found before he kept a notebook.
pub fn start(old: Option<Knobs>) {
    with(|b| {
        if let Some(way) = old.filter(|_| b.versions.is_empty() && b.undone == 0) {
            b.versions.push(Version { day: 0, way, score: None });
            save(b);
        }
        // (his own way stays in the notebook: he checks himself which one is better, and you can go back to it)
        if b.made < MADE {
            b.made = MADE;
            if !b.versions.is_empty() {
                b.versions.push(Version { day: 0, way: Knobs::made(), score: None });
                b.survey = Survey::default();
            }
            save(b);
        }
        plays(b);
    });
}

fn plays(b: &Notebook) {
    match b.versions.last() {
        Some(v) => v.way.keep(),
        None => Knobs::plain(),
    }
}

pub fn keep(day: i64, way: Knobs, score: (u32, u32, u32)) {
    with(|b| {
        b.versions.push(Version { day, way: way.sane(), score: Some(score) });
        // (what went with winning before may not now)
        b.survey = Survey::default();
        let n = b.versions.len().saturating_sub(KEEPS);
        b.versions.drain(..n);
        save(b);
        plays(b);
    });
}

/// Back to the one before. False: there is none.
pub fn undo() -> bool {
    with(|b| {
        let had = b.versions.pop().is_some();
        if had {
            b.undone += 1;
            b.survey = Survey::default();
            save(b);
            plays(b);
        }
        had
    })
}

/// How he played before his last change, to see whether it was worth it. None: he never changed anything.
pub fn before() -> Option<Knobs> {
    with(|b| match b.versions.len() {
        0 => None,
        1 => b.versions[0].score.map(|_| Knobs::made()),
        n => Some(b.versions[n - 2].way.sane()),
    })
}

/// What he has found out so far.
pub fn survey() -> Survey {
    with(|b| if b.survey.fine() { b.survey.clone() } else { Survey::default() })
}

pub fn surveyed(s: Survey) {
    with(|b| {
        b.survey = s;
        save(b);
    });
}

/// His last idea wasn't put to the test after all.
pub fn again() {
    with(|b| {
        b.survey.asked.pop();
        save(b);
    });
}

#[cfg(test)]
pub fn versions() -> usize {
    with(|b| b.versions.len())
}

/// "Show me your rules", "undo your last rule", "forget your rules".
pub fn asked(low: &str, fr: bool) -> Option<String> {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    match low {
        "show me your rules" | "show your rules" | "what are your rules" | "what rules did you write" | "your rules" | "which rules did you make" | "your own rules" | "tell me your rules" | "montre moi tes regles" | "montre tes regles" | "quelles sont tes regles" | "tes regles" => {
            let mut v = Knobs::now().rules.said(fr);
            let more = v.len().saturating_sub(5);
            v.truncate(5);
            if more > 0 {
                v.push(t(&format!("and {more} more"), &format!("et {more} de plus")));
            }
            Some(if v.is_empty() {
                t("I haven't found a rule of my own yet that really makes me better. I try new ones whenever I practise: say \"go practise\".", "Je n'ai pas encore trouvé de règle à moi qui me rende vraiment meilleur. J'en essaie à chaque entraînement : dis « entraîne-toi ».")
            } else {
                format!("{}\n\u{2022} {}\n{}", t("Rules I made up for Zuma and kept, because they won more games:", "Les règles que j'ai inventées pour Zuma et gardées, parce qu'elles gagnent plus :"), v.join("\n\u{2022} "), t("\"Undo your last rule\" takes me back.", "« Annule ta dernière règle » me ramène en arrière."))
            })
        }
        "undo your last rule" | "forget your last rule" | "take back your last rule" | "undo your last change" | "annule ta derniere regle" | "oublie ta derniere regle" => Some(if undo() { t("Okay, I play the way I did before that change.", "D'accord, je joue comme avant ce changement.") } else { t("There's nothing to undo, I still play the way I was made.", "Il n'y a rien à annuler, je joue encore comme au début.") }),
        "forget your rules" | "forget all your rules" | "play like at the beginning" | "oublie tes regles" | "oublie toutes tes regles" | "joue comme au debut" => {
            // (they stay in the file next to it, should you want them back)
            if let Some(p) = path().filter(|p| !cfg!(test) && p.is_file()) {
                let _ = std::fs::copy(&p, p.with_file_name("rules-before.json"));
            }
            with(|b| {
                *b = Notebook { undone: b.undone + 1, made: MADE, ..Default::default() };
                save(b);
                plays(b);
            });
            Some(t("Done, I play the way I was made, and start finding out anew.", "C'est fait, je joue comme au début et je recommence à chercher."))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dice(mut d: u32) -> impl FnMut(u32) -> u32 {
        move |n| {
            d ^= d << 13;
            d ^= d >> 17;
            d ^= d << 5;
            (d >> 4) % n.max(1)
        }
    }

    fn any(d: &mut impl FnMut(u32) -> u32) -> Rule {
        Rule { when: Some((d(SENSES as u32) as u8, d(2) == 0, 0.5)), toward: d(SENSES as u32) as u8, by: d(80) as f32 / 5.0 - 7.9 }
    }

    fn one(r: Rule) -> Rules {
        let mut v = Rules::NONE;
        v.lean_on(r);
        v.sane()
    }

    /// Which of the nudges help is hidden in the games: he finds them.
    #[test]
    fn he_sees_what_goes_with_winning() {
        let (mut d, mut e, mut s) = (dice(3), dice(77), Survey::default());
        for _ in 0..3000 {
            let (v, _) = s.next(Knobs::made(), &mut d);
            let good = v.iter().map(|&x| match x { (4, true) | (20, false) => 1, (4, false) | (20, true) => -1, _ => 0 }).sum::<i32>();
            s.saw(&v, ((e(100) as i32) < 83 + 6 * good, 2 + e(4)));
        }
        assert!(s.lean(4) > 2.0 && s.lean(20) < -2.0, "{} {}", s.lean(4), s.lean(20));
        assert!(s.idea(Knobs::made()).is_some());
    }

    #[test]
    fn a_rule_leans_only_when_it_applies() {
        let mut r = Rules::default();
        r.0[0] = Some(Rule { when: Some((3, true, 0.5)), toward: 0, by: 4.0 });
        let mut s = [0.0; SENSES];
        s[0] = 1.0;
        assert_eq!(r.lean(&s), 0.0);
        s[3] = 0.9;
        assert_eq!(r.lean(&s), 4.0);
        assert_eq!(r.said(false), ["When the balls are close to the hole, I go a bit more for shots that take many balls."]);
    }

    #[test]
    fn whatever_he_makes_up_is_sane() {
        let (mut d, mut r) = (dice(99), Rules::default());
        for _ in 0..5000 {
            r.lean_on(any(&mut d));
            assert!(r.count() <= MOST && r.said(true).len() == r.count());
            assert!(r.lean(&[1.0; SENSES]).abs() <= STRONG * MOST as f32);
        }
        // a file somebody has played with
        let bad: Rules = serde_json::from_str(r#"[{"when":[200,true,0.5],"toward":0,"by":1.0},{"when":null,"toward":99,"by":1.0},{"when":null,"toward":1,"by":9e9},null,null,null,null,null,null,null,null,null]"#).unwrap();
        assert_eq!((bad.sane().count(), bad.sane().lean(&[1.0; SENSES])), (1, STRONG));
    }

    #[test]
    fn luck_is_not_enough() {
        // ideas that change nothing but luck: a coin decides every game
        let (mut d, mut e) = (dice(7), dice(12345));
        let kept = (0..2000).filter(|_| {
            examine(&mut d, |_, n| Some((0..n).map(|_| ((e(100) < 83, 2 + e(4)), (e(100) < 83, 2 + e(4)))).collect())).unwrap().better.is_some()
        }).count();
        assert!(kept <= 2, "{kept} lucky ones kept");
        // one that really is better gets through, most times
        let kept = (0..40).filter(|_| {
            examine(&mut d, |_, n| Some((0..n).map(|_| ((e(100) < 80, 3), (e(100) < 92, 3))).collect())).unwrap().better.is_some()
        }).count();
        assert!(kept >= 20, "{kept}");
    }

    #[test]
    fn he_can_go_back() {
        let was = Knobs::made();
        let mut d = dice(5);
        let a = was.with_rules(one(any(&mut d)));
        keep(1, a, (400, 300, 330));
        assert_eq!(before(), Some(was));
        let b = a.with_rules(one(any(&mut d)));
        keep(2, b, (400, 330, 350));
        assert!((versions(), before()) == (2, Some(a.sane())));
        assert!(undo() && undo() && !undo());
        assert!(Knobs::now().rules.none());
    }

    /// He learns for LEARN seconds on THREADS threads, exactly as at school; then the test games: as made, and now.
    #[test]
    #[ignore]
    fn learns() {
        let get = |n: &str, d: u32| std::env::var(n).map_or(d, |v| v.parse().unwrap());
        let (secs, threads) = (get("LEARN", 50), get("THREADS", 6));
        let game = crate::zuma_hands::folder(None);
        println!("the real ways: {}", game.is_some());
        let tracks = practice::tracks(game.as_deref());
        let never = practice::made_up(practice::MADE..practice::MADE * 5);
        let on = |tracks: &[practice::Track], a: Knobs, b: Knobs, seed: u32, n: u32| -> Vec<Pair> {
            std::thread::scope(|s| {
                let runs: Vec<_> = (0..threads).map(|w| { s.spawn(move || (0..n).filter(|i| i % threads == w).map(|i| both(tracks, seed, i, a, b)).collect::<Vec<_>>()) }).collect();
                runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
            })
        };
        let many = |a: Knobs, b: Knobs, seed: u32, n: u32| on(&tracks, a, b, seed, n);
        let start = if std::env::var_os("KNOBS").is_some() { Knobs::now() } else { std::env::var("FROM").ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Knobs::made()) };
        let (mut now, mut d, t0) = (start, dice(get("DICE", 4242)), std::time::Instant::now());
        let (mut tried, mut kept, mut games, mut survey) = (0, 0, 0, Survey::default());
        while t0.elapsed().as_secs() < secs as u64 {
            // he looks around first
            let plans: Vec<_> = (0..300).map(|_| (survey.next(now, &mut d), d(600_000))).collect();
            let saw: Vec<_> = std::thread::scope(|s| {
                let runs: Vec<_> = (0..threads as usize).map(|w| { let (tracks, plans) = (&tracks, &plans); s.spawn(move || plans.iter().enumerate().filter(|x| x.0 % threads as usize == w).map(|(_, ((v, k), seed))| (v.clone(), practice::game(&tracks[*seed as usize % tracks.len()], *seed, *k))).collect::<Vec<_>>()) }).collect();
                runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
            });
            games += 300;
            saw.iter().for_each(|(v, g)| survey.saw(v, *g));
            if !survey.ready() {
                continue;
            }
            let Some(idea) = survey.idea(now) else { continue };
            let mut how = vec![];
            let r = examine(&mut d, |seed, n| { let v = many(now, idea, seed, n); how.push(format!("{:.1}", sure(&v))); Some(v) }).unwrap();
            println!("  {:.0} s, {games} games: {}", t0.elapsed().as_secs_f32(), how.join(" "));
            (tried, games) = (tried + 1, games + r.games);
            if let Some(v) = r.better {
                kept += 1;
                println!("kept after {tried}: {:?}, won {} -> {} of {}, {}", idea.rules.said(false), v.iter().filter(|p| p.0 .0).count(), v.iter().filter(|p| p.1 .0).count(), v.len(), serde_json::to_string(&idea).unwrap());
                now = idea;
                survey = Survey::default();
            }
        }
        println!("LEARNED {:.0} s, {games} games, {tried} ideas, {kept} kept\n{}", t0.elapsed().as_secs_f32(), serde_json::to_string(&now).unwrap());
        if let Ok(p) = std::env::var("TO") {
            std::fs::write(p, serde_json::to_string(&now).unwrap()).unwrap();
        }
        let n = get("EXAM", 600);
        if n > 0 {
            let v = on(&never, Knobs::made(), now, TESTS, n);
            let mean = |f: fn(&Pair) -> (bool, u32)| (v.iter().filter(|p| f(p).0).count(), v.iter().map(|p| f(p).1).sum::<u32>() as f32 / n as f32);
            println!("TEST of {n} on ways he never practised: as made {:?}, now {:?}, sure {:.1}", mean(|p| p.0), mean(|p| p.1), sure(&v));
        }
    }
}

