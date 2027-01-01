//! "Do a flip", "show me your moves": what he does when you ask for it.

use crate::hands::plain;

const ALL: &[(&str, &[&str])] = &[
    ("flip", &["flip", "backflip", "salto", "somersault"]),
    ("cartwheel", &["cartwheel", "roue"]),
    ("roll", &["roll", "roulade", "roll over"]),
    ("spin", &["spin", "twirl", "tourne sur toi meme", "pirouette"]),
    ("karate", &["karate", "kung fu", "ninja moves"]),
    ("robot", &["robot", "robot dance", "danse du robot"]),
    ("twist", &["twist"]),
    ("headbang", &["headbang", "headbanging"]),
    ("jacks", &["jumping jacks", "exercise", "some exercise", "du sport", "gym"]),
    ("clap", &["clap", "clap your hands", "applaudis", "tape des mains"]),
    ("bow", &["bow", "reverence", "salue le public"]),
    ("salute", &["salute", "garde a vous"]),
    ("hug", &["hug", "hug me", "calin", "gros calin"]),
    ("kiss", &["kiss", "bisou", "bisous"]),
    ("wink", &["wink", "clin d oeil"]),
    ("laugh", &["laugh", "rigole", "ris"]),
    ("cry", &["cry", "pleure"]),
    ("cheer", &["cheer", "cheer for me", "cheer me up", "encourage moi"]),
    ("float", &["float", "levitate", "fly", "vole", "levite"]),
    ("stretch", &["stretch", "etire toi"]),
    ("hero", &["hero pose", "superhero", "super heros"]),
    ("tail_chase", &["chase your tail", "attrape ta queue"]),
    ("drum", &["drum", "play the drums", "drums", "batterie"]),
    ("tada", &["tada", "ta da"]),
    ("wiggle", &["wiggle", "remue"]),
    ("balloon", &["balloon", "ballon"]),
    ("shrug", &["shrug", "hausse les epaules"]),
    ("angry", &["angry", "mad", "get angry", "get mad", "be angry", "be mad", "act angry", "look angry", "angry face", "stamp your feet", "fache toi", "sois fache", "enerve toi", "mets toi en colere", "tape du pied"]),
];

pub const SHOW: [&str; 7] = ["flip", "karate", "cartwheel", "robot", "spin", "hero", "bow"];

/// The moves you asked for, one after the other.
pub fn asked(text: &str) -> Option<Vec<&'static str>> {
    let low = plain(text);
    let low = low.trim();
    if matches!(low, "show me your moves" | "show your moves" | "show me what you can do" | "do a trick" | "do some tricks" | "do tricks" | "do something funny" | "do something cool" | "show off" | "montre tes mouvements" | "montre moi ce que tu sais faire" | "fais un tour" | "fais des tours" | "fais quelque chose de drole") {
        return Some(SHOW.to_vec());
    }
    let mut rest = low;
    for s in ["please ", "momo ", "can you ", "could you ", "tu peux ", "s il te plait "] {
        rest = rest.strip_prefix(s).unwrap_or(rest);
    }
    // (a bare word only when it can mean nothing else)
    let told = ["do a ", "do the ", "do some ", "do ", "give me a ", "give me some ", "make a ", "show me a ", "fais une ", "fais un ", "fais la ", "fais le ", "fais moi un ", "fais moi une ", "fais ", "danse le ", "un ", "une "].iter().find_map(|s| rest.strip_prefix(s));
    let what = told.unwrap_or(rest);
    let what = [" please", " for me", " momo", " s il te plait", " pour moi"].iter().fold(what, |w, s| w.strip_suffix(s).unwrap_or(w));
    // (the battery is the laptop's; an exercise may be a lesson)
    if told.is_none() && matches!(what, "batterie" | "ballon" | "exercise" | "gym" | "robot" | "fly" | "twist" | "hero pose" | "balloon" | "ris" | "roue" | "angry" | "mad") {
        return None;
    }
    ALL.iter().find(|a| a.1.contains(&what)).map(|a| vec![a.0])
}

/// What he says to it.
pub fn says(v: &[&str], fr: bool) -> String {
    let (en, f) = match v {
        [_, _, ..] => ("Clear the stage!", "Place au spectacle !"),
        ["hug"] => ("Come here! \u{2764}", "Viens là ! \u{2764}"),
        ["kiss"] => ("Mwah!", "Smack !"),
        ["cry"] => ("Bouhou\u{2026} was that good?", "Bouhou\u{2026} c'était bien ?"),
        ["cheer"] => ("Go go go! You can do it!", "Allez, allez, tu vas y arriver !"),
        ["angry"] => ("Grrr! \u{1F43E}", "Grrr ! \u{1F43E}"),
        _ => ("Watch this!", "Regarde ça !"),
    };
    if fr { f } else { en }.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_does_what_you_ask() {
        assert_eq!(asked("Do a flip!"), Some(vec!["flip"]));
        assert_eq!(asked("can you do a cartwheel please"), Some(vec!["cartwheel"]));
        assert_eq!(asked("fais une roulade"), Some(vec!["roll"]));
        assert_eq!(asked("hug me"), Some(vec!["hug"]));
        assert_eq!(asked("show me your moves"), Some(SHOW.to_vec()));
        for t in ["Get angry!", "momo be mad", "can you get angry please", "Fâche-toi !", "mets-toi en colère"] {
            assert_eq!(asked(t), Some(vec!["angry"]), "{t}");
        }
        // an insult gets the same (talk.rs names the scene)
        for fr in [false, true] {
            let s = crate::talk::chat("insult", "you are stupid", fr).unwrap().1.unwrap();
            assert_eq!(crate::fx::scene(s).unwrap().steps[0].0, "angry");
        }
        for t in ["batterie", "how is the battery", "flip the picture", "do my homework", "open spin rewriter", "fly to paris tomorrow", "robot", "do the update", "angry", "mad", "don't be angry", "i am angry", "are you mad?"] {
            assert_eq!(asked(t), None, "{t}");
        }
        let names: Vec<String> = crate::anim::all(100.0).iter().map(|a| a.name.to_string()).collect();
        for a in ALL.iter().map(|a| a.0).chain(SHOW) {
            assert!(names.iter().any(|n| n == a), "{a}");
        }
    }
}
