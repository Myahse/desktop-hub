//! He says something of his own accord, when there is a reason: you come back, you have been sitting for
//! hours, it is late, he wants to play. Seldom, and less when you leave him talking to himself. Nothing
//! here looks at what you do: only at the clock, and how long ago you touched the mouse.

use crate::brain::store;
use crate::hands::plain;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Asked {
    Play,
    /// may he play his own games while you work?
    Alone,
}

struct State {
    /// you sit here since (a break of five minutes starts it anew)
    sat: Instant,
    gone: f32,
    /// you came back from so long a break, just now
    back: Option<(f32, Instant)>,
    last: Option<Instant>,
    /// what he said last; how often in a row you didn't answer
    said: Option<Why>,
    ignored: u32,
    open: bool,
    asked: Option<(Asked, bool, Instant)>,
    late: i64,
    n: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Why {
    Back,
    Sat,
    Late,
    Alone,
    Play,
    Thought,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(|| State { sat: Instant::now(), gone: 0.0, back: None, last: Some(Instant::now()), said: None, ignored: 0, open: false, asked: None, late: 0, n: 0 }))
}

/// Every few seconds: how long you haven't touched anything.
pub fn feel(idle: f32) {
    with(|s| {
        if idle < 30.0 && s.gone > 300.0 {
            s.back = Some((s.gone, Instant::now()));
            s.sat = Instant::now();
        }
        s.gone = idle;
    });
}

/// How long he keeps still between two remarks.
fn rest(chatty: u8, ignored: u32) -> Duration {
    let minutes = match chatty {
        0 => 6 * 60,
        1 => 45,
        _ => 15,
    };
    Duration::from_secs(minutes * 60 * (1 + ignored.min(4) as u64))
}

pub fn waiting() -> bool {
    with(|s| s.asked.as_ref().is_some_and(|a| a.2.elapsed() < Duration::from_secs(180)))
}

/// You said something to him: he isn't talking to himself.
fn heard() {
    with(|s| {
        s.ignored = 0;
        s.open = false;
    });
}

/// What there is a reason for now. `minute`: of the day.
fn why(s: &State, chatty: u8, minute: i64, day: i64, may_ask_alone: bool, r: f32) -> Option<Why> {
    if s.back.is_some_and(|b| b.0 > 1800.0 && b.1.elapsed() < Duration::from_secs(120)) {
        return Some(Why::Back);
    }
    if s.sat.elapsed() > Duration::from_secs(100 * 60) && s.said != Some(Why::Sat) {
        return Some(Why::Sat);
    }
    if (23 * 60 + 30..24 * 60).contains(&minute) && s.late != day {
        return Some(Why::Late);
    }
    if chatty == 0 {
        return None;
    }
    if may_ask_alone {
        return Some(Why::Alone);
    }
    // (you sit there without doing much: a moment to play)
    if s.gone > 15.0 && s.said != Some(Why::Play) && r < 0.35 {
        return Some(Why::Play);
    }
    (s.gone > 5.0 && s.said != Some(Why::Thought) && r < if chatty > 1 { 0.6 } else { 0.4 }).then_some(Why::Thought)
}

/// Something to say now? Only asked when you are there and it's calm.
pub fn news(fr: bool, r: f32) -> Option<String> {
    let (chatty, alone, you, me) = {
        let s = store();
        (s.chatty, s.alone, s.seek_you, s.seek_me)
    };
    let now = crate::notes::now();
    let (day, minute) = (now.div_euclid(1440), now.rem_euclid(1440));
    let offers = alone.is_none() && crate::ninja::ready();
    let (what, n) = with(|s| {
        if s.last.is_some_and(|l| l.elapsed() < rest(chatty, s.ignored)) {
            return None;
        }
        let w = why(s, chatty, minute, day, offers, r)?;
        // (the last one got no word from you)
        s.ignored = if s.open { s.ignored + 1 } else { 0 };
        s.open = true;
        s.last = Some(Instant::now());
        s.said = Some(w);
        s.n += 1;
        match w {
            Why::Late => s.late = day,
            Why::Sat => s.sat = Instant::now(),
            Why::Back => s.back = None,
            Why::Alone => s.asked = Some((Asked::Alone, fr, Instant::now())),
            Why::Play => s.asked = Some((Asked::Play, fr, Instant::now())),
            Why::Thought => {}
        }
        Some((w, s.n))
    })?;
    let p = |v: &[[&str; 2]]| v[n % v.len()][fr as usize].to_string();
    Some(match what {
        Why::Back => p(&[["You're back! It was so quiet here.", "Te revoilà ! C'était si calme ici."], ["There you are! I kept your place warm.", "Ah, te voilà ! J'ai gardé ta place au chaud."], ["Welcome back! I may have rolled around on your taskbar.", "Bon retour ! J'ai peut-être fait des roulades sur ta barre des tâches."]]),
        Why::Sat => p(&[["You've been sitting there for ages. Stretch with me for a minute?", "Ça fait un bon moment que tu es là. On s'étire une minute ?"], ["Water break? Your shoulders will thank you.", "Une pause et un verre d'eau ? Tes épaules te diront merci."]]),
        Why::Late => p(&[["It's getting late\u{2026} my eyes are closing. Yours too?", "Il se fait tard\u{2026} mes yeux se ferment. Les tiens aussi ?"], ["Almost midnight! What's left can wait until tomorrow, don't you think?", "Bientôt minuit ! Le reste peut attendre demain, non ?"]]),
        Why::Alone => p(&[["Can I play Mini Ninjas by myself while you work? Out of sight, no sound, 25 minutes at a time, never while you play a game or on battery. (yes / no)", "Je peux jouer à Mini Ninjas tout seul pendant que tu travailles ? Hors de ta vue, sans son, 25 minutes à la fois, jamais pendant tes jeux ni sur batterie. (oui / non)"]]),
        Why::Play if you + me > 0 => {
            if fr { format!("Cache-cache : toi {you}, moi {me}. Une revanche ? (oui / non)") } else { format!("Hide and seek so far: you {you}, me {me}. Another round? (yes / no)") }
        }
        Why::Play => p(&[["Bored? Let's play hide and seek! I hide first. (yes / no)", "Tu t'ennuies ? On joue à cache-cache ! Je me cache en premier. (oui / non)"]]),
        Why::Thought => p(&[
            ["Do you think the pointer knows I'm chasing it?", "Tu crois que le pointeur sait que je le poursuis ?"],
            ["I've been practising my cartwheels. Say \"show me your moves\"!", "J'ai travaillé ma roue. Dis « montre tes mouvements » !"],
            ["If I had pockets, I'd keep a cookie for you.", "Si j'avais des poches, j'y garderais un biscuit pour toi."],
            ["I wonder what I'd look like in blue. Say \"change your look\" and we'll find out!", "Je me demande à quoi je ressemblerais en bleu. Dis « change de look » !"],
            ["Your windows make very good hills, by the way.", "Tes fenêtres font de très bonnes collines, au fait."],
            ["I tried to count my tail stripes. I got dizzy.", "J'ai voulu compter les rayures de ma queue. J'ai eu le tournis."],
        ]),
    })
}

/// What he does while he says it.
pub fn moves() -> &'static [&'static str] {
    match with(|s| s.said) {
        Some(Why::Back) => &["cheer", "wave"],
        Some(Why::Sat) => &["stretch", "jacks"],
        Some(Why::Late) => &["doze"],
        Some(Why::Play) => &["peekaboo", "wiggle"],
        Some(Why::Alone) => &["gamepad"],
        _ => &["shrug"],
    }
}

/// What you said, when it is about this.
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let low = low.trim();
    heard();
    let t = |en: &str, f: &str| Some(if fr { f } else { en }.to_string());
    let open = with(|s| s.asked.take()).filter(|a| a.2.elapsed() < Duration::from_secs(180));
    if let Some((a, was_fr, _)) = open {
        let (yes, no) = (crate::tasks::is_yes(text), crate::tasks::is_no(low));
        let t = |en: &str, f: &str| Some(if was_fr { f } else { en }.to_string());
        match a {
            Asked::Play if yes => return crate::seek::asked("hide and seek", was_fr),
            Asked::Play if no => return t("Okay, later then!", "D'accord, plus tard alors !"),
            Asked::Alone if yes => return Some(alone(true, was_fr)),
            Asked::Alone if no => return Some(alone(false, was_fr)),
            _ => {}
        }
    }
    let level = |n: u8| {
        let mut s = store();
        s.chatty = n;
        s.save();
    };
    match low {
        "talk less" | "you talk too much" | "be less chatty" | "parle moins" | "tu parles trop" => {
            level(0);
            t("Okay, I'll hardly say anything by myself. \"Talk more\" brings me back.", "D'accord, je ne dirai presque plus rien de moi-même. « Parle plus » pour changer.")
        }
        "talk more" | "be more talkative" | "be chatty" | "be talkative" | "parle plus" | "sois bavard" => {
            level(2);
            t("Yay! I have so much to say! \"Talk normally\" calms me down.", "Youpi ! J'ai tant de choses à dire ! « Parle normalement » me calme.")
        }
        "talk normally" | "talk as before" | "parle normalement" | "parle comme avant" => {
            level(1);
            t("Okay, now and then, when there's a reason.", "D'accord, de temps en temps, quand il y a une raison.")
        }
        "play on your own" | "play on your own while i work" | "play by yourself" | "play by yourself while i work" | "joue tout seul" | "joue tout seul pendant que je travaille" => Some(alone(true, fr)),
        "don t play on your own" | "don t play by yourself" | "stop playing on your own" | "stop playing by yourself" | "ne joue pas tout seul" | "ne joue plus tout seul" => Some(alone(false, fr)),
        _ => None,
    }
}

pub fn alone(on: bool, fr: bool) -> String {
    {
        let mut s = store();
        s.alone = Some(on);
        s.save();
    }
    if !on {
        crate::ninja::come_back();
    }
    match (on, fr) {
        (true, false) => "Yay! I'll slip away to Mini Ninjas now and then while you work. My training room shows me at it, \"don't play on your own\" ends it.",
        (true, true) => "Youpi ! J'irai de temps en temps dans Mini Ninjas pendant que tu travailles. Ma salle d'entraînement me montre, « ne joue plus tout seul » arrête.",
        (false, false) => "Okay, I only play when you tell me to.",
        (false, true) => "D'accord, je ne joue que quand tu me le dis.",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State { sat: Instant::now(), gone: 0.0, back: None, last: None, said: None, ignored: 0, open: false, asked: None, late: 0, n: 0 }
    }

    #[test]
    fn he_only_speaks_when_there_is_a_reason() {
        // you are at work: nothing
        assert_eq!(why(&state(), 1, 600, 5, false, 0.0), None);
        let mut s = state();
        s.back = Some((3600.0, Instant::now()));
        assert_eq!(why(&s, 0, 600, 5, false, 0.9), Some(Why::Back));
        // late, once a day
        let mut s = state();
        assert_eq!(why(&s, 0, 1415, 5, false, 0.9), Some(Why::Late));
        s.late = 5;
        assert_eq!(why(&s, 0, 1415, 5, false, 0.9), None);
        // never an invitation when he is to be quiet, nor twice running
        s.gone = 20.0;
        assert_eq!(why(&s, 0, 600, 5, true, 0.0), None);
        assert_eq!(why(&s, 1, 600, 5, false, 0.0), Some(Why::Play));
        s.said = Some(Why::Play);
        assert_eq!(why(&s, 1, 600, 5, false, 0.0), Some(Why::Thought));
    }

    #[test]
    fn he_keeps_still_longer_when_nobody_answers() {
        assert!(rest(1, 2) > rest(1, 0) && rest(0, 0) > rest(1, 0) && rest(2, 0) < rest(1, 0));
        assert_eq!(rest(1, 4), rest(1, 99));
    }
}
