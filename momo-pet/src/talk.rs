//! What Momo says back when it isn't a job: hello, the time, a joke, your notes, small sums.
//! His own words, written here; what he doesn't know he says he doesn't know.

use crate::hands::plain;
use crate::mind::Read;
use crate::notes;
use std::sync::atomic::{AtomicUsize, Ordering};

/// French or English? By the words and accents of the sentence.
pub fn french(text: &str) -> bool {
    const F: &[&str] = &[
        "le", "la", "les", "un", "une", "des", "du", "de", "mon", "ma", "mes", "ton", "ta", "tes", "ce", "cette", "ca", "je", "tu", "il", "elle", "on", "nous", "vous", "moi", "toi", "est", "es", "suis", "ai", "as", "et", "ou", "dans", "sur", "pour", "avec", "pas", "ne", "que", "qui", "quoi", "quel", "quelle",
        "comment", "pourquoi", "combien", "oui", "non", "merci", "salut", "coucou", "bonjour", "bonsoir", "bonne", "nuit", "demain", "soir", "jour", "heure", "mets", "ouvre", "lance", "cree", "supprime", "deplace", "copie", "renomme", "trouve", "cherche", "montre", "fais", "rappelle", "note", "retiens", "blague",
        "musique", "chanson", "son", "fort", "range", "dossier", "fichier", "ordi", "aide", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "stp", "svp", "plait", "aime", "triste", "zippe", "suivante", "danse", "ferme", "quitte", "vide", "eteins", "redemarre", "baisse", "monte", "luminosite", "corbeille", "veille", "sombre", "clair", "encore", "pareil", "internet", "puis", "coupe", "verrouille", "ecran", "bureau", "capture", "minuteur", "arrete", "annule", "aimes", "t", "rdv", "font", "fois", "plus", "c", "d", "l", "j", "qu", "n",
    ];
    const E: &[&str] = &[
        "the", "a", "an", "my", "your", "this", "that", "is", "are", "am", "i", "im", "dont", "whats", "don", "you", "it", "he", "she", "we", "they", "me", "to", "in", "into", "on", "of", "for", "with", "and", "or", "not", "what", "who", "where", "when", "why", "how", "do", "does", "can", "could", "please", "thanks", "thank", "hello", "hi",
        "hey", "good", "morning", "night", "tomorrow", "tonight", "today", "put", "move", "open", "copy", "rename", "delete", "find", "show", "make", "create", "remind", "remember", "call", "tell", "joke", "time", "music", "song", "play", "next", "stop", "folder", "file", "help", "up", "down", "from", "at", "love", "be", "have", "set", "lock",
    ];
    let low = plain(text);
    // ("who wrote Les Misérables": the name of a thing is no language)
    if matches!(low.split(' ').next().unwrap_or(""), "who" | "what" | "whats" | "which" | "when" | "where" | "how" | "why" | "should" | "does" | "translate" | "explain") {
        return false;
    }
    let score = |v: &[&str]| low.split(' ').filter(|w| v.contains(w)).count();
    let accents = text.to_lowercase().chars().filter(|c| "éèêàâçùûîôœ".contains(*c)).count().min(2);
    score(F) + accents > score(E)
}

/// One of these, another one each time.
fn one(v: &[&str]) -> String {
    static N: AtomicUsize = AtomicUsize::new(0);
    let seed = N.fetch_add(1, Ordering::Relaxed) + notes::now() as usize;
    v[seed % v.len()].to_string()
}

fn t(fr: bool, en: &[&str], f: &[&str]) -> String {
    one(if fr { f } else { en })
}

pub const CAN: [&str; 2] = [
    "I can move, copy, rename, zip, unzip, find, open, tidy and bin your files; set timers, set, move, repeat or cancel reminders, and wake you up; remember things (\"my wifi code is...\") and tell you later; count the days to a date, tell the weather and the time in other cities, convert units; change the sound and the music; take a screenshot, or a piece of the screen you draw a box around (\"snip\"); close apps, put two windows side by side, switch Wi-Fi and Bluetooth, connect your earbuds, start a game, play a song or a playlist, search the web, send a WhatsApp message or an email once you say yes (\"tell Sam I'm late\", \"email Sam that I'm late\"), change the brightness or dark mode, empty the bin, and put the PC to sleep, restart it or turn it off; and check what slows it. Several things at once is fine: \"close Word and open Spotify\". Teach me your own words: \"when I say cinema, open Netflix\". Just say it your way: \"put my report on the desktop\", \"remind me to call Sam tomorrow at 6\".",
    "Je peux déplacer, copier, renommer, zipper, dézipper, trouver, ouvrir, ranger et jeter tes fichiers ; mettre des minuteurs, mettre, décaler, répéter ou annuler des rappels, et te réveiller ; retenir des choses (« mon code wifi est... ») et te les redire ; compter les jours jusqu'à une date, dire la météo et l'heure d'autres villes, convertir des unités ; régler le son et la musique ; faire une capture d'écran ; fermer des applis, mettre deux fenêtres côte à côte, couper le Wi-Fi ou le Bluetooth, connecter tes écouteurs, lancer un jeu, jouer une chanson ou une playlist, chercher sur internet, envoyer un message WhatsApp ou un mail quand tu dis oui (« dis à Sam que je suis en retard », « envoie un mail à Sam pour dire que je suis en retard »), régler la luminosité ou le mode sombre, vider la corbeille, mettre le PC en veille, le redémarrer ou l'éteindre ; et voir ce qui le ralentit. Plusieurs choses à la fois, ça va : « ferme Word et ouvre Spotify ». Apprends-moi tes mots : « quand je dis cinéma, ouvre Netflix ». Dis-le à ta façon : « mets mon rapport sur le bureau », « rappelle-moi d'appeler Sam demain à 18h ».",
];

/// Hard words, but for him? ("you're useless": yes; "I'm so stupid", "my boss is an idiot": no)
pub fn at_him(text: &str) -> bool {
    let low = format!(" {} ", crate::hands::plain(text));
    let has = |v: &[&str]| v.iter().any(|w| low.contains(&format!(" {w} ")));
    if has(&["i am", "i m", "im", "i feel", "i was", "je suis", "j suis", "chuis", "je me sens", "j etais"]) {
        return false;
    }
    has(&["you", "your", "youre", "u", "ur", "momo", "tu", "t", "te", "toi", "ton", "ta", "tes", "vous"])
        || !has(&["i", "my", "me", "he", "she", "they", "his", "her", "this", "it", "je", "j", "mon", "ma", "mes", "il", "elle", "ils", "elles", "ce", "cette", "c"])
}

/// The answer to small talk; the second is a little scene of his, if one fits.
pub fn chat(want: &str, text: &str, fr: bool) -> Option<(String, Option<&'static str>)> {
    let now = notes::now();
    let hour = now.rem_euclid(1440) / 60;
    let hm = notes::fmt(now)[11..].to_string();
    let (s, scene) = match want {
        "hello" if (5..11).contains(&hour) => (t(fr, &["Good morning! \u{1F43E} What are we doing today?", "Morning! I've already stretched twice."], &["Bonjour ! \u{1F43E} On fait quoi aujourd'hui ?", "Salut ! Je me suis déjà étiré deux fois."]), None),
        "hello" => (t(fr, &["Hi! \u{1F43E}", "Hey you! What can I do?", "Hello hello! I was just thinking about bamboo."], &["Salut ! \u{1F43E}", "Coucou ! Je peux faire quoi pour toi ?", "Hello ! Je pensais justement au bambou."]), None),
        "howareyou" => (t(fr, &["Very well! It's warm in here, near the processor. And you?", "Fluffy and rested. How about you?", "Great! I've been walking on your windows. You?"], &["Très bien ! Il fait chaud ici, près du processeur. Et toi ?", "En pleine forme et tout doux. Et toi ?", "Super ! Je me promène sur tes fenêtres. Et toi ?"]), None),
        "thanks" => (t(fr, &["You're welcome! \u{1F43E}", "Anytime!", "My pleasure. I take payment in bamboo."], &["De rien ! \u{1F43E}", "Quand tu veux !", "Avec plaisir. J'accepte le bambou comme paiement."]), None),
        "bye" => (t(fr, &["See you! I'll keep an eye on things.", "Bye! \u{1F43E}"], &["À plus ! Je garde un œil sur tout.", "Salut ! \u{1F43E}"]), None),
        "night" => (t(fr, &["Good night! Sleep well. \u{1F43E}", "Sweet dreams! I'll watch the stars a little."], &["Bonne nuit ! Dors bien. \u{1F43E}", "Fais de beaux rêves ! Je regarde un peu les étoiles."]), Some("stars")),
        "who" => (t(fr, &["I'm Momo, a little cat in a white hoodie, and I live in your computer. I think with a tiny brain made just for me: it's inside me, it needs no internet, and what you tell me stays on this PC. Only when you send me to read Wikipedia does the topic go out, and a WhatsApp message or a mail only after your yes."], &["Je suis Momo, un petit chat en sweat à capuche blanc, et j'habite dans ton ordinateur. Je réfléchis avec un tout petit cerveau fait rien que pour moi : il est en moi, sans internet, et ce que tu me dis reste sur ce PC. Seulement quand tu m'envoies lire Wikipédia, le sujet sort d'ici, et un message WhatsApp ou un mail seulement après ton oui."]), None),
        "can" => (CAN[fr as usize].to_string(), None),
        "joke" => (
            t(
                fr,
                &[
                    "Why did the computer go to the doctor? It had a virus!",
                    "I tried to catch some fog on your desktop. I mist.",
                    "Why was the file sad? Nobody ever opened up to it.",
                    "What's a cat's favourite key? The space bar: more room to nap.",
                    "There are 10 kinds of people: those who read binary, and those who don't.",
                    "Why did the folder go to school? To get organised.",
                ],
                &[
                    "Pourquoi l'ordinateur va chez le médecin ? Il a attrapé un virus !",
                    "Quelle est la touche préférée d'un chat ? La barre d'espace : plus de place pour la sieste.",
                    "Que fait un fichier quand il a froid ? Il se met dans un dossier et il s'archive.",
                    "Il y a 10 sortes de gens : ceux qui lisent le binaire, et les autres.",
                    "Pourquoi la souris a peur ? Parce que je m'approche du curseur !",
                    "Que dit une corbeille quand elle est pleine ? « Je n'en peux plus, videz-moi ! »",
                ],
            ),
            None,
        ),
        "time" => (if fr { format!("Il est {hm}.") } else { format!("It's {hm}.") }, Some("hour")),
        "date" => (day_line(now, fr), None),
        "love" => (t(fr, &["Aww! \u{1F9E1} You're my favourite human.", "Stop it, my eyes are turning into hearts!", "That goes straight to my ears. Thank you!"], &["Oh ! \u{1F9E1} Tu es mon humain préféré.", "Arrête, mes yeux se changent en cœurs !", "Ça me va droit aux oreilles. Merci !"]), None),
        "insult" => (t(fr, &["Rude. \u{1F43E} Tell me what went wrong, and I'll do it better.", "Hmph! \u{1F43E} Fine. How would you like it done?"], &["Pas gentil. \u{1F43E} Dis-moi ce qui n'allait pas, je ferai mieux.", "Hmpf ! \u{1F43E} Bon. Tu voudrais que je fasse comment ?"]), Some("sulk")),
        "sad" => (
            t(
                fr,
                &["I'm sorry it's a hard one. I'm right here. Maybe some music, or a call to someone you like?", "Come here, warm hoodie hug. \u{1F9E1} If it stays heavy, talk to someone you trust: they'd want to know."],
                &["Désolé que ce soit dur. Je suis là, juste à côté. Un peu de musique, ou un appel à quelqu'un que tu aimes ?", "Viens, câlin de capuche bien chaude. \u{1F9E1} Si ça reste lourd, parles-en à quelqu'un de confiance : il voudrait le savoir."],
            ),
            None,
        ),
        "bored" => (t(fr, &["Watch this! \u{1F43E} Or say \"tidy my downloads\": I love that one.", "Let me entertain you! Then maybe a game?"], &["Regarde ça ! \u{1F43E} Ou dis « range mes téléchargements » : j'adore.", "Je vais te distraire ! Et après, un jeu ?"]), Some("magic")),
        "weather" => (crate::knows::weather(text, fr), None),
        _ => {
            let n = sum(text)?;
            (if fr { format!("Ça fait {n}.") } else { format!("That's {n}.") }, None)
        }
    };
    Some((if want == "hello" { named(s) } else { s }, scene))
}

/// "Good morning!", with your name when he knows it.
pub fn named(s: String) -> String {
    let name = crate::brain::store().name.clone();
    match s.find('!').filter(|i| !name.is_empty() && *i < 16 && !s.starts_with("Hey you") && !s.starts_with("Hello hello")) {
        Some(i) => format!("{} {name}{}{}", s[..i].trim_end(), if s[..i].ends_with(' ') { " " } else { "" }, &s[i..]),
        None => s,
    }
}

/// What an alarm is called in his notebook.
pub const UP: [&str; 2] = ["Wake up!", "Debout !"];

/// "Remind me every day at 8 to...", "wake me up at 7", "again in 10 minutes".
pub fn rings(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let t = |en: String, f: String| if fr { f } else { en };
    let has = |v: &[&str]| v.iter().any(|x| format!(" {low} ").contains(&format!(" {x} ")));
    let now = notes::now();
    let starts = |v: &[&str]| v.iter().any(|x| low.starts_with(x));
    // once more, the one that just rang
    let again = starts(&["snooze", "remind me again", "remind me later", "ask me again in", "rappelle le moi", "rappelle moi encore", "rappelle moi plus tard", "rappelle moi a nouveau", "repete dans"]);
    // ("remind me later to buy milk" is a new one)
    if again && !has(&["to", "de", "d", "that", "que", "about"]) {
        if let Some(what) = notes::rang() {
            let at = crate::when::read(&low).or_else(|| snooze_minutes(&low).map(|m| now + m)).filter(|a| *a > now).unwrap_or(now + 10);
            crate::brain::store().put(&what, "reminder", Some(notes::fmt(at)), "chat");
            let d = nice(&notes::fmt(at), fr);
            return Some(t(format!("\u{2713} Okay, once more {d}: {what}."), format!("\u{2713} D'accord, encore une fois {d} : {what}.")));
        }
        if starts(&["snooze"]) {
            return Some(t("Nothing rang lately. Say \"remind me in 10 minutes to...\".".into(), "Rien n'a sonné récemment. Dis « rappelle-moi dans 10 minutes de... ».".into()));
        }
    }
    // "cancel everything tomorrow", "delete all my reminders"
    let all = has(&["everything", "all my reminders", "all reminders", "all the reminders", "all my notes", "all my plans", "tous mes rappels", "tous les rappels", "toutes mes notes"]) || low.starts_with("annule tout ") || low.starts_with("supprime tout ce que j ai");
    if all && starts(&["cancel ", "delete all", "remove all", "clear all", "clear everything", "annule t", "supprime t", "efface t"]) {
        let day = crate::when::read(text).map(|t| t.div_euclid(1440));
        let reminders = has(&["reminders", "rappels", "plans"]);
        let v: Vec<(u64, String)> = crate::brain::store().open().filter(|n| match day {
            Some(d) => n.due.as_deref().and_then(notes::parse).map(|t| t.div_euclid(1440)) == Some(d),
            None => !reminders || n.due.is_some(),
        }).map(|n| (n.id, n.text.clone())).collect();
        if day.is_none() && !reminders && !has(&["notes"]) {
            return None;
        }
        return Some(if v.is_empty() { t("There's nothing there to cancel. \u{1F43E}".into(), "Il n'y a rien à annuler. \u{1F43E}".into()) } else { crate::tasks::asks_to_clear(v, fr) });
    }
    let wake = has(&["wake me", "wake me up", "alarm", "alarms", "reveille moi", "reveil", "reveils", "reveiller"]);
    let off = starts(&["cancel ", "remove ", "stop ", "delete ", "turn off ", "no alarm", "no more alarm", "don t ", "dont ", "never ", "please cancel ", "please don t ", "annule", "enleve ", "supprime ", "arrete ", "coupe ", "plus de reveil", "ne ", "pas de "]);
    if wake && off && has(&["alarm", "alarms", "reveil", "reveils", "wake me up", "wake me", "reveille"]) {
        let day = crate::when::read(text).map(|t| t.div_euclid(1440));
        let mut s = crate::brain::store();
        let v: Vec<(u64, i64, Option<String>)> = s.open().filter(|n| UP.contains(&&*n.text)).filter_map(|n| Some((n.id, notes::parse(n.due.as_deref()?)?, n.every.clone()))).filter(|x| day.is_none_or(|d| x.1.div_euclid(1440) == d)).collect();
        for (id, at, every) in &v {
            // ("cancel tomorrow's alarm": the ones after it stay)
            match every.as_deref().filter(|_| day.is_some()).and_then(|e| notes::next(e, *at, *at)) {
                Some(next) => s.again(*id, next),
                None => s.set_done(*id, true),
            }
        }
        return Some(if v.is_empty() { t("There was no alarm set.".into(), "Il n'y avait pas de réveil.".into()) } else if day.is_some() { t("\u{2713} No alarm that day.".into(), "\u{2713} Pas de réveil ce jour-là.".into()) } else { t("\u{2713} No alarm any more. Sleep in!".into(), "\u{2713} Plus de réveil. Bonne grasse matinée !".into()) });
    }
    if off {
        // "don't remind me every day to take my pills", "cancel my reminder to..."
        let about = has(&["remind", "reminder", "reminders", "rappel", "rappelle", "rappeler"]).then(|| crate::when::every(text).map_or(text.to_string(), |e| e.1)).and_then(|s| [" to ", " de ", " d'", " d\u{2019}", " about "].iter().filter_map(|m| s.split_once(m)).map(|x| x.1.trim().to_string()).max_by_key(|x| x.len()))?;
        let r = crate::mind::read(&if fr { format!("annule le rappel pour {about}") } else { format!("cancel the reminder about {about}") }).filter(|r| r.want == "note_done")?;
        return Some(done(&r, fr));
    }
    if crate::knows::question(text) && !starts(&["can you", "could you", "will you", "peux tu", "tu peux"]) {
        return None;
    }
    let every = crate::when::every(text);
    let rest = every.as_ref().map_or(text.to_string(), |e| e.1.clone());
    if wake {
        let order = starts(&["wake", "set", "alarm", "please wake", "can you", "could you", "i need", "put", "new alarm", "reveil", "mets", "mettre", "peux tu", "tu peux", "programme", "every", "on ", "tous", "chaque", "tomorrow", "demain"]);
        if !order {
            return None;
        }
        // ("an alarm for 7" is at 7)
        let mut said: Vec<String> = rest.split_whitespace().map(String::from).collect();
        for i in 1..said.len() {
            if said[i].starts_with(|c: char| c.is_ascii_digit()) && matches!(&*said[i - 1].to_lowercase(), "for" | "pour") {
                said[i - 1] = if fr { "à" } else { "at" }.into();
            }
        }
        let rest = said.join(" ");
        let when = match &every {
            Some((e, _)) => crate::when::first(e, &rest, now),
            None => crate::when::read(&rest),
        };
        let Some(mut at) = when else {
            return Some(t("At what time? For example \"wake me up at 7\".".into(), "À quelle heure ? Par exemple « réveille-moi à 7h ».".into()));
        };
        // (seven is in the morning, for an alarm)
        let hour = at.rem_euclid(1440) / 60;
        let said = low.split(|c: char| !c.is_ascii_digit()).any(|d| d.parse::<i64>().is_ok_and(|d| d == hour));
        let steps = every.as_ref().is_some_and(|e| e.0.starts_with("min:"));
        if hour > 12 && !steps && !said && !has(&["pm", "p m", "in", "dans", "afternoon", "evening", "tonight", "soir", "aprem", "midi"]) && !low.contains("pm") {
            at = match &every {
                Some((e, _)) => crate::when::first_at(e, at.rem_euclid(1440) - 720, now).unwrap_or(at - 720),
                None => at - 720,
            };
            if at <= now {
                at += 1440;
            }
        }
        let mut s = crate::brain::store();
        let n = s.put(UP[fr as usize], "reminder", Some(notes::fmt(at)), "chat");
        if let Some((e, _)) = &every {
            s.repeat(n.id, e);
        }
        let d = nice(&notes::fmt(at), fr);
        let e = every.map(|e| format!(", {}", notes::often(&e.0, fr))).unwrap_or_default();
        return Some(t(format!("\u{2713} I'll wake you {d}{e}. (The PC has to be on and awake, with the sound up.)"), format!("\u{2713} Je te réveille {d}{e}. (Le PC doit être allumé et pas en veille, avec le son.)")));
    }
    // what comes back
    let (code, rest) = every?;
    let r = crate::mind::read(&rest)?;
    let asked = has(&["remind", "reminder", "rappelle", "rappel", "rappelle moi", "note", "notify"]);
    let timed = !r.joined('W').is_empty();
    if !(asked || r.want == "remind" || r.want == "plan" && timed || !starts(&["i ", "je ", "j ", "we ", "on ", "he ", "she "]) && crate::mind::read(text).is_some_and(|r| r.want == "plan" && r.sure > 0.8)) {
        const DO: &[&str] = &["tidy", "open", "launch", "timer", "zip", "delete", "copy", "move", "empty_bin", "sleep", "off", "restart", "lock", "play", "pause", "mute", "shot", "report", "close"];
        return (r.sure > 0.7 && DO.contains(&&*r.want)).then(|| t("I can't do that by myself again and again yet. But I can remind you: \"remind me every Friday to tidy my downloads\".".into(), "Je ne sais pas encore faire ça tout seul à chaque fois. Mais je peux te le rappeler : « rappelle-moi tous les vendredis de ranger mes téléchargements ».".into()));
    }
    let w = r.joined('W');
    let at = crate::when::first(&code, if w.is_empty() { &rest } else { &w }, now)?;
    let what = cap(&match r.whole('X') {
        x if !x.is_empty() && r.want != "plan" => bare(&x).to_string(),
        _ => r.without('W'),
    });
    if what.chars().count() < 2 || matches!(&*plain(&what), "remind me" | "rappelle moi" | "remind me to" | "rappelle moi de") {
        return Some(t("Remind you of what? For example \"remind me every day at 8 to take my pills\".".into(), "Te rappeler quoi ? Par exemple « rappelle-moi tous les jours à 8h de prendre mes médicaments ».".into()));
    }
    let mut s = crate::brain::store();
    let old = s.open().find(|n| plain(&n.text) == plain(&what) && n.every.is_some()).map(|n| n.id);
    let id = match old {
        Some(id) => {
            s.again(id, at);
            id
        }
        None => s.put(&what, "reminder", Some(notes::fmt(at)), "chat").id,
    };
    s.repeat(id, &code);
    let (e, d) = (notes::often(&code, fr), nice(&notes::fmt(at), fr));
    Some(t(format!("\u{2713} Noted: {what}, {e}. First time {d}."), format!("\u{2713} C'est noté : {what}, {e}. Première fois {d}.")))
}

/// The same order in the words he knows best: "set a reminder for 5pm to leave" is "remind me at
/// 5pm to leave".
pub fn plainer(text: &str) -> Option<String> {
    let low = text.trim().to_lowercase();
    const SAME: &[(&str, &str)] = &[
        ("set a reminder for ", "remind me at "), ("set a reminder at ", "remind me at "), ("set a reminder ", "remind me "), ("set me a reminder ", "remind me "), ("add a reminder ", "remind me "), ("create a reminder ", "remind me "), ("make a reminder ", "remind me "), ("put a reminder ", "remind me "), ("reminder to ", "remind me to "), ("note that ", "remind me that "), ("i need to ", "remind me to "),
        ("i have to ", "remind me to "), ("i must ", "remind me to "), ("i gotta ", "remind me to "), ("don't let me forget to ", "remind me to "), ("don't forget to ", "remind me to "), ("mets un rappel pour ", "rappelle-moi de "), ("mets-moi un rappel pour ", "rappelle-moi de "), ("crée un rappel pour ", "rappelle-moi de "), ("ajoute un rappel pour ", "rappelle-moi de "), ("je dois ", "rappelle-moi de "),
        ("il faut que je ", "rappelle-moi que je "), ("note que ", "rappelle-moi que "),
    ];
    let (a, b) = SAME.iter().find(|x| low.starts_with(x.0))?;
    // (cut in the text itself: small letters may be longer than big ones)
    let n = a.chars().count();
    let rest: String = text.trim().chars().skip(n).collect();
    (rest.chars().count() > 2).then(|| {
        // ("for 5pm to leave": to leave, at 5pm)
        if let Some((at, what)) = rest.split_once(" to ").filter(|x| *b == "remind me at " && x.0.starts_with(|c: char| c.is_ascii_digit())) {
            return format!("remind me to {what} at {at}");
        }
        let b = if *b == "remind me at " && !rest.starts_with(|c: char| c.is_ascii_digit()) { "remind me " } else { b };
        format!("{b}{rest}")
    })
}

/// "snooze 5 minutes", "snooze 5"
fn snooze_minutes(low: &str) -> Option<i64> {
    let n = low.split(' ').find_map(|w| w.parse::<i64>().ok()).filter(|n| (1..=600).contains(n))?;
    Some(if low.contains("hour") || low.contains("heure") { n * 60 } else { n })
}

/// Without its little "to" in front.
fn bare(x: &str) -> &str {
    ["to ", "de ", "d'", "d\u{2019}", "que ", "that "].iter().find_map(|p| x.strip_prefix(p)).unwrap_or(x)
}

/// He didn't get it: no made-up answer.
pub fn unknown(fr: bool) -> String {
    if !crate::writer::ready() {
        return if fr {
            "Hmm, ça je ne sais pas. Dis « apprends à parler » et je télécharge un plus grand cerveau (1,2 Go, il reste sur ce PC) : on pourra vraiment discuter. Sinon, je peux agir ici : « ouvre Spotify », « rappelle-moi d'appeler Sam à 18h »."
        } else {
            "Hmm, I don't know that. Say \"learn to talk\" and I'll fetch a bigger brain (1.2 GB, it stays on this PC), so we can really chat. Or let me do things here: \"open Spotify\", \"remind me to call Sam at 6\"."
        }
        .into();
    }
    t(
        fr,
        &[
            "That one is beyond my little brain. I'm good at doing things here: files, reminders, timers, music, checking the PC. Say \"what can you do\" to see it all, or teach me: \"when I say cinema, open Netflix\".",
            "Hmm, I don't know that. But I can do things on your PC: \"open Spotify\", \"tidy my downloads\", \"remind me to call Sam at 6\".",
        ],
        &[
            "Ça, c'est trop pour mon petit cerveau. Je suis doué pour faire des choses ici : fichiers, rappels, minuteurs, musique, état du PC. Dis « tu sais faire quoi » pour tout voir, ou apprends-moi : « quand je dis cinéma, ouvre Netflix ».",
            "Hmm, ça je ne sais pas. Mais je peux agir sur ton PC : « ouvre Spotify », « range mes téléchargements », « rappelle-moi d'appeler Sam à 18h ».",
        ],
    )
}

/// Taken for something he has a ready line for, but you are telling him something.
pub fn rather_talk(want: &str, text: &str) -> bool {
    let low = plain(text);
    let w: Vec<&str> = low.split(' ').collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    // ("une bonne note en maths" is from school)
    let school = ["bonne note", "mauvaise note", "sale note", "une note en", "eu une note", "good grade"].iter().any(|s| low.contains(s));
    match want {
        "note" | "remind" if school => true,
        "note" | "remind" => has(&["died", "dead", "sad", "tired", "sick", "exhausted", "lonely", "heartbroken", "mort", "morte", "decede", "triste", "malade", "epuise", "fatigue", "fatiguee"]) && !has(&["note", "remind", "remember", "rappelle", "retiens", "souviens", "oublie", "forget"]),
        "joke" => has(&["story", "stories", "histoire", "conte", "poem", "poeme"]),
        "bye" | "night" | "thanks" | "hello" => w.len() > 3 && !has(&["bye", "goodbye", "night", "later", "see", "talk", "care", "thanks", "thank", "merci", "revoir", "nuit", "ciao", "plus", "salut", "hello", "hi", "hey", "bonjour", "coucou", "morning", "bonsoir"]) && !low.contains("a bientot"),
        "notes" => crate::banter::going() && has(&["ask", "asked", "said", "say", "told", "talking", "dit", "demande", "parlait", "parle"]) && !has(&["note", "notes", "reminder", "reminders", "rappel", "rappels"]),
        _ => false,
    }
}

/// "Don't...": he leaves it.
pub fn refuses(low: &str) -> bool {
    let plain = low.trim_end_matches(['.', '!', ',']);
    if matches!(plain, "never mind" | "nevermind" | "forget it" | "nothing" | "laisse tomber" | "laisse" | "oublie" | "rien" | "non merci" | "no thanks") {
        return true;
    }
    let w: Vec<&str> = low.split(' ').collect();
    let (en, f) = (["don", "dont", "never"], ["ne", "surtout"]);
    let starts = w.iter().take(3).any(|x| en.contains(x) || f.contains(x)) || (low.starts_with("do not ") || low.starts_with("please do not "));
    // (only about something he could do: "don't you like bamboo" isn't)
    const DO: &[&str] = &[
        "delete", "remove", "touch", "move", "open", "close", "rename", "zip", "copy", "lock", "mute", "pause", "stop", "play", "skip", "tidy", "start", "turn", "shut", "supprime", "efface", "touche", "deplace", "ouvre", "ferme", "renomme", "jette", "verrouille", "coupe", "lance", "arrete", "range", "eteins",
    ];
    let order = w.iter().take(5).any(|x| DO.contains(x));
    (starts && order && !w.iter().any(|x| matches!(*x, "i" | "need" | "je" | "besoin" | "want" | "veux" | "you" | "tu"))) || (w.len() > 1 && DO.contains(&w[0]) && w[1] == "pas")
}

/// A line of the screen that is about you, not the news: it speaks to somebody, or names
/// something one goes to, and says at what time or day.
pub fn personal(line: &str) -> bool {
    const P: &[&str] = &[
        "you", "your", "we", "us", "our", "me", "my", "i", "let", "tu", "toi", "te", "ton", "ta", "tes", "on", "nous", "notre", "vous", "votre", "moi", "mon", "ma", "je", "meeting", "call", "appointment", "dentist", "doctor", "dinner", "lunch", "breakfast", "interview", "exam", "class", "deadline", "due", "flight", "sync", "review", "reunion",
        "rdv", "rendez", "diner", "dejeuner", "entretien", "examen", "cours", "medecin", "dentiste", "vol", "livraison", "delivery", "appel", "visite",
    ];
    // ("on" is French "we", and English for a day)
    let fr = french(line);
    plain(line).split(' ').any(|w| P.contains(&w) && (w != "on" || fr))
}

/// A job for his paws, but not which file (or you said not to).
pub fn which(want: &str, text: &str, fr: bool) -> String {
    if want.is_empty() || refuses(&plain(text)) {
        return t(fr, &["Okay, I'm not touching it. \u{1F43E}"], &["D'accord, je n'y touche pas. \u{1F43E}"]);
    }
    let (en, f) = match want {
        "move" => ("Move what, and where? For example \"move report.pdf to Documents\".", "Déplacer quoi, et où ? Par exemple « déplace rapport.pdf dans Documents »."),
        "copy" => ("Copy what, and where? For example \"copy report.pdf to the desktop\".", "Copier quoi, et où ? Par exemple « copie rapport.pdf sur le bureau »."),
        "rename" => ("Rename what, to what? For example \"rename photo1 to beach\".", "Renommer quoi, en quoi ? Par exemple « renomme photo1 en plage »."),
        "new_folder" => ("What should the folder be called?", "Il s'appelle comment, ce dossier ?"),
        "tidy" => ("Which folder shall I tidy? For example \"tidy my downloads\".", "Je range quel dossier ? Par exemple « range mes téléchargements »."),
        _ => ("Which file or folder? Tell me again with its name.", "Quel fichier ou dossier ? Redis-le-moi avec son nom."),
    };
    if fr { f } else { en }.into()
}

fn day_line(now: i64, fr: bool) -> String {
    let s = notes::fmt(now);
    let (y, m, d) = (&s[..4], s[5..7].parse::<usize>().unwrap_or(1) - 1, s[8..10].trim_start_matches('0'));
    if fr {
        const J: [&str; 7] = ["jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi"];
        const M: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
        format!("On est {} {d} {} {y}.", J[now.div_euclid(1440).rem_euclid(7) as usize], M[m])
    } else {
        const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        format!("It's {}, {} {d}, {y}.", notes::weekday(now), M[m])
    }
}

/// "20% off 50", "square root of 81", "7 squared".
fn more_sums(low: &str) -> Option<f64> {
    let v: Vec<f64> = low.replace('%', " % ").split_whitespace().filter_map(|w| w.trim_matches(|c| matches!(c, '?' | '$' | '\u{20ac}' | '\u{a3}' | '.' | ',')).replace(',', ".").parse().ok()).collect();
    let has = |v: &[&str]| v.iter().any(|x| low.contains(x));
    match v[..] {
        [a] if has(&["square root", "racine"]) && a >= 0.0 => Some(a.sqrt()),
        [a] if has(&["squared", "au carré", "au carre"]) => Some(a * a),
        [a] if has(&["cubed", "au cube"]) => Some(a * a * a),
        [a] if has(&["half of", "moitié de", "moitie de"]) => Some(a / 2.0),
        [a, b] if has(&["to the power", "puissance"]) => Some(a.powf(b)),
        [a, b] if has(&["%", "percent", "pour cent"]) && has(&[" off", "de réduction", "de reduction", "de remise", "discount", "de moins"]) => {
            // ("20% off 50", "50 with 20% off")
            let first = low.find(['%']).or(low.find("percent")).or(low.find("pour cent")).is_some_and(|p| low[..p].split_whitespace().filter(|w| w.starts_with(|c: char| c.is_ascii_digit() || c == '$')).count() == 1);
            let (off, of) = if first { (a, b) } else { (b, a) };
            // ("80 after 20% off: what was it before?" goes the other way)
            if has(&["before", "original", "initial", "avant", "d'origine"]) {
                return (off < 100.0).then(|| of / (1.0 - off / 100.0));
            }
            Some(of * (1.0 - off / 100.0))
        }
        _ => None,
    }
}

/// "12 fois 8", "what's 15 + 4": the answer.
fn sum(text: &str) -> Option<String> {
    let mut s = String::new();
    let low = text.to_lowercase();
    if let Some(r) = more_sums(&low).filter(|r| r.is_finite()) {
        return Some(format!("{r:.4}").trim_end_matches('0').trim_end_matches('.').to_string());
    }
    // "15% of 80"
    for of in [" of ", " de "] {
        if let Some((a, b)) = low.split_once(of) {
            let num = |s: &str| s.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter(|w| !w.is_empty()).last().and_then(|w| w.parse::<f64>().ok());
            if a.contains('%') || a.contains("percent") || a.contains("pour cent") {
                let r = format!("{:.4}", num(a)? * num(b)? / 100.0);
                return Some(r.trim_end_matches('0').trim_end_matches('.').to_string());
            }
        }
    }
    for c in low.replace("divided by", "/").replace("divisé par", "/").replace("divise par", "/").chars() {
        if matches!(c, '+' | '*' | '/' | 'x' | '×' | '÷' | '=' | '?') {
            // ("x" only between numbers; a letter in a word stays)
            s.push(' ');
            s.push(c);
            s.push(' ');
        } else {
            s.push(if c == ',' { '.' } else { c });
        }
    }
    let mut v: Vec<f64> = Vec::new();
    let mut ops: Vec<char> = Vec::new();
    for w in s.split_whitespace() {
        if let Ok(n) = w.trim_end_matches('.').parse::<f64>() {
            if v.len() != ops.len() {
                return None;
            }
            v.push(n);
        } else {
            let op = match w {
                "+" | "plus" => '+',
                "-" | "minus" | "moins" => '-',
                "*" | "x" | "×" | "times" | "fois" => '*',
                "/" | "÷" => '/',
                _ => continue,
            };
            if v.len() == ops.len() + 1 {
                ops.push(op);
            }
        }
    }
    if v.len() < 2 || ops.len() + 1 != v.len() {
        return None;
    }
    // (times before plus)
    let mut i = 0;
    while i < ops.len() {
        if matches!(ops[i], '*' | '/') {
            let b = v.remove(i + 1);
            v[i] = if ops.remove(i) == '*' { v[i] * b } else { v[i] / b };
        } else {
            i += 1;
        }
    }
    let r = ops.iter().zip(&v[1..]).fold(v[0], |a, (o, b)| if *o == '+' { a + b } else { a - b });
    r.is_finite().then(|| {
        let s = format!("{r:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    })
}

fn cap(s: &str) -> String {
    let mut c = s.trim().chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A moment, as he says it.
pub fn nice(due: &str, fr: bool) -> String {
    if !fr {
        return notes::nice(due);
    }
    let Some(m) = notes::parse(due) else { return due.into() };
    let r = m.rem_euclid(1440);
    let hm = format!("{}h{:02}", r / 60, r % 60);
    match m.div_euclid(1440) - notes::now().div_euclid(1440) {
        0 => format!("aujourd'hui à {hm}"),
        1 => format!("demain à {hm}"),
        -1 => format!("hier à {hm}"),
        _ => format!("le {}/{} à {hm}", &due[8..10], &due[5..7]),
    }
}

/// "remind me to...", "note that...", an appointment: into his notebook.
pub fn keep(r: &Read, fr: bool) -> String {
    let when = when(r);
    let what = match r.whole('X') {
        x if !x.is_empty() && r.want != "plan" => bare(&x).to_string(),
        // an appointment is kept as you said it
        _ if r.want == "plan" => {
            let s = r.without('W');
            let mut w: Vec<&str> = s.split_whitespace().collect();
            while w.last().is_some_and(|x| matches!(plain(x).as_str(), "on" | "at" | "for" | "the" | "le" | "a" | "pour" | "by" | "in" | "is")) {
                w.pop();
            }
            w.join(" ")
        }
        _ => return if fr { "Je note quoi ? Dis-moi par exemple « rappelle-moi d'appeler Sam demain à 18h ».".into() } else { "Note what? Say for example \"remind me to call Sam tomorrow at 6\".".into() },
    };
    let kind = match (&*r.want, when) {
        ("plan", _) => "event",
        (_, Some(_)) => "reminder",
        ("remind", None) => "todo",
        _ => "remember",
    };
    let Some(n) = crate::brain::store().add(&cap(&what), kind, when.map(notes::fmt), "chat") else {
        return if fr { format!("C'est déjà dans mon carnet : {}.", cap(&what)) } else { format!("I already have that: {}.", cap(&what)) };
    };
    match (&n.due, r.want.as_str()) {
        (Some(d), _) => if fr { format!("\u{2713} C'est noté : {}. Je te le rappelle {}.", n.text, nice(d, true)) } else { format!("\u{2713} Noted: {}. I'll remind you {}.", n.text, nice(d, false)) },
        (None, "remind") => if fr { format!("\u{2713} C'est sur ta liste : {}. Avec un moment (« demain à 18h »), je te le rappelle.", n.text) } else { format!("\u{2713} On your list: {}. Give me a time (\"tomorrow at 6\") and I'll remind you.", n.text) },
        _ => if fr { format!("\u{2713} C'est noté : {}.", n.text) } else { format!("\u{2713} Noted: {}.", n.text) },
    }
}

/// The moment in a sentence, when it is still to come.
pub fn when(r: &Read) -> Option<i64> {
    let w = r.joined('W');
    if w.is_empty() { None } else { crate::when::read(&w).filter(|t| *t >= notes::now()) }
}

/// "what do I have tomorrow?"
pub fn listing(text: &str, fr: bool) -> String {
    let day = crate::when::read(text).map(|t| t.div_euclid(1440));
    // ("this week" is not a day)
    let day = day.filter(|_| !["week", "semaine", "month", "mois"].iter().any(|w| plain(text).contains(w)));
    let s = crate::brain::store();
    let mut v: Vec<&notes::Note> = s.open().filter(|n| day.is_none() || n.due.as_deref().and_then(notes::parse).map(|t| t.div_euclid(1440)) == day).collect();
    v.sort_by_key(|n| (n.due.is_none(), n.due.clone(), std::cmp::Reverse(n.id)));
    if v.is_empty() {
        return match (day.is_some(), fr) {
            (true, false) => "Nothing planned that I know of. \u{1F43E}".into(),
            (true, true) => "Rien de prévu, à ma connaissance. \u{1F43E}".into(),
            (false, false) => "My notebook is empty. Tell me \"remind me to...\" or \"note that...\".".into(),
            (false, true) => "Mon carnet est vide. Dis-moi « rappelle-moi de... » ou « note que... ».".into(),
        };
    }
    let lines: Vec<String> = v
        .iter()
        .take(8)
        .map(|n| match &n.due {
            Some(d) => format!("\u{2022} {} \u{2014} {}{}", n.text, nice(d, fr), n.every.as_deref().map(|e| format!(", {}", notes::often(e, fr))).unwrap_or_default()),
            None => format!("\u{2022} {}", n.text),
        })
        .collect();
    format!("{}\n{}", if fr { "Voilà :" } else { "Here:" }, lines.join("\n"))
}

/// "I called the dentist": that note is done. "Cancel the reminder about the bread": it goes.
pub fn done(r: &Read, fr: bool) -> String {
    let off = plain(&r.said()).split(' ').any(|w| matches!(w, "cancel" | "delete" | "remove" | "forget" | "scratch" | "annule" | "annuler" | "supprime" | "oublie" | "enleve" | "retire" | "raye" | "efface"));
    let mut s = crate::brain::store();
    match (find(&s, &r.whole('X'), if off { 0.6 } else { 0.5 }, !off), off) {
        (Found::One(id), _) => {
            let t = s.notes.iter().find(|n| n.id == id).map(|n| n.text.clone()).unwrap_or_default();
            // (done for this time: it comes back)
            if let Some(d) = s.notes.iter().find(|n| n.id == id && !off && n.every.is_some()).and_then(|n| n.due.clone()) {
                let d = nice(&d, fr);
                return if fr { format!("\u{2713} Bravo ! Prochaine fois : {d}.") } else { format!("\u{2713} Well done! Next time: {d}.") };
            }
            s.set_done(id, true);
            match (off, fr) {
                (true, true) => format!("\u{2713} Annulé : {t}."),
                (true, false) => format!("\u{2713} Cancelled: {t}."),
                (_, true) => format!("\u{2713} Fait : {t}. Bravo !"),
                (_, false) => format!("\u{2713} Done: {t}. Well done!"),
            }
        }
        (Found::Some(v), _) => several(&v, fr),
        (Found::None, true) => not_there(fr),
        (Found::None, false) => if fr { "Bravo ! (Je n'avais pas ça dans mon carnet.)".into() } else { "Well done! (I didn't have that in my notebook.)".into() },
    }
}

fn not_there(fr: bool) -> String {
    if fr { "Je n'ai pas ça dans mon carnet. Dis « mes rappels » pour voir ce qu'il y a.".into() } else { "I don't have that in my notebook. Say \"my reminders\" to see what's there.".into() }
}

fn several(v: &[String], fr: bool) -> String {
    let v: Vec<String> = v.iter().map(|t| format!("\u{2022} {t}")).collect();
    format!("{}\n{}", if fr { "Il y en a plusieurs comme ça. Redis-le avec les mots de l'un d'eux :" } else { "There are several like that. Say it again with the words of one of them:" }, v.join("\n"))
}

/// "move my dentist appointment to Friday at 3": that note, another moment.
pub fn change(r: &Read, fr: bool) -> String {
    let mut s = crate::brain::store();
    let id = match find(&s, &r.whole('X'), 0.6, false) {
        Found::One(id) => id,
        Found::Some(v) => return several(&v, fr),
        Found::None => return not_there(fr),
    };
    let Some((text, old)) = s.notes.iter().find(|n| n.id == id).map(|n| (n.text.clone(), n.due.as_deref().and_then(notes::parse))) else { return not_there(fr) };
    let Some(when) = crate::when::moved(&r.joined('W'), old).filter(|t| *t >= notes::now()) else {
        return if fr { "À quand ? Par exemple « décale le dentiste à vendredi 15h ».".into() } else { "To when? For example \"move the dentist to Friday at 3\".".into() };
    };
    s.again(id, when);
    let d = nice(&notes::fmt(when), fr);
    if fr { format!("\u{2713} Changé : {text}, {d}.") } else { format!("\u{2713} Moved: {text}, {d}.") }
}

#[derive(Debug, PartialEq)]
enum Found {
    None,
    One(u64),
    /// it could be any of these
    Some(Vec<String>),
}

/// The same word, or nearly: "called" and "call", "appelé" and "appeler"; not "contract" and "contact".
fn akin(a: &str, b: &str) -> bool {
    let same = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let (x, y) = (a.chars().count(), b.chars().count());
    same == x.min(y) && (same >= 4 || x == y) || same >= 5
}

/// The note those words are about. `rung`: also one that rang lately and he may still ask about.
fn find(s: &notes::Store, said: &str, least: f32, rung: bool) -> Found {
    let words = |s: &str| -> Vec<String> { plain(s).split(' ').filter(|w| w.chars().count() > 2 && !matches!(*w, "the" | "les" | "des" | "une" | "mon" | "mes" | "with" | "avec" | "pour" | "for" | "and" | "about")).map(String::from).collect() };
    let small = |w: &str| ["reminder", "rappel", "appointment", "meeting", "rdv", "rendez", "vous", "reunion"].iter().any(|s| w.starts_with(s));
    let said = words(said);
    // ("the dentist appointment" is "call the dentist"; "the meeting" alone may be any meeting)
    let key: Vec<&String> = said.iter().filter(|w| !small(w)).collect();
    let score = |n: &notes::Note| {
        let v = words(&n.text);
        let here = v.iter().filter(|w| said.iter().any(|x| akin(x, w))).count() as f32 / v.len().max(1) as f32;
        let all = if key.is_empty() { 0.0 } else { key.iter().filter(|w| v.iter().any(|x| akin(x, w))).count() as f32 / key.len() as f32 };
        here.max(all * 0.9) + 0.05 * here.min(all)
    };
    let mut v: Vec<(f32, &notes::Note)> = s.notes.iter().filter(|n| !n.done || rung && n.reminded && n.check).map(|n| (score(n), n)).filter(|x| x.0 >= least).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let Some(first) = v.first().map(|x| x.0) else { return Found::None };
    let near: Vec<_> = v.iter().take_while(|x| first - x.0 < 0.04).map(|x| x.1).collect();
    if near.len() == 1 { Found::One(near[0].id) } else { Found::Some(near.iter().take(4).map(|n| n.text.clone()).collect()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_right_note_or_asks() {
        let mut s = notes::Store::default();
        let note = |id, text: &str| notes::Note { id, text: text.into(), kind: "reminder".into(), due: None, created: String::new(), source: "chat".into(), done: false, reminded: false, early: false, check: true, every: None };
        s.notes = vec![note(1, "Call mom"), note(2, "Pay the dentist invoice"), note(3, "Contact Paul")];
        assert_eq!(find(&s, "the call with Sam", 0.6, false), Found::None);
        assert_eq!(find(&s, "the contract", 0.5, true), Found::None);
        assert_eq!(find(&s, "my dentist appointment", 0.6, false), Found::One(2));
        s.notes.push(note(4, "Call the dentist"));
        assert!(matches!(find(&s, "my dentist appointment", 0.6, false), Found::Some(v) if v.len() == 2));
        assert_eq!(find(&s, "called the dentist", 0.5, true), Found::One(4));
        // it rang: "I called mom" still finds it
        (s.notes[0].done, s.notes[0].reminded) = (true, true);
        assert_eq!((find(&s, "called mom", 0.5, true), find(&s, "call mom", 0.6, false)), (Found::One(1), Found::None));
    }

    #[test]
    fn small_sums_and_languages() {
        assert_eq!(sum("combien font 12 fois 8").as_deref(), Some("96"));
        assert_eq!(sum("what's 2 + 3 * 4?").as_deref(), Some("14"));
        assert_eq!(sum("10 divided by 4").as_deref(), Some("2.5"));
        assert_eq!(sum("what's 15% of 80").as_deref(), Some("12"));
        assert_eq!(sum("5 / 0"), None);
        for no in ["dont lock the pc", "please don't delete my thesis", "ne supprime pas mes photos", "coupe pas le son"] {
            assert!(refuses(&plain(no)), "{no}");
        }
        for yes in ["i dont need the letter anymore delete it", "don't you like bamboo", "delete it", "don't let me forget to buy milk", "don't forget to call mom"] {
            assert!(!refuses(&plain(yes)), "{yes}");
        }
        assert!(personal("Project meeting moved to Monday 10:30") && !personal("BREAKING: markets fall on Friday"));
        assert_eq!(sum("i have 2 cats and 3 dogs"), None);
        for f in ["quelle heure est-il", "t'es mignon", "tu m'aimes ?", "mets mon cv sur le bureau", "zippe-le", "salut"] {
            assert!(french(f), "{f}");
        }
        for e in ["what time is it", "put my cv on the desktop", "open spotify", "hi momo", "don't lock my pc", "I'm sad"] {
            assert!(!french(e), "{e}");
        }
    }
}

#[cfg(test)]
mod at_him_tests {
    #[test]
    fn only_words_for_him_make_him_angry() {
        for t in ["you are stupid", "You're useless!", "stupid cat", "idiot", "shut up", "I hate you", "momo is dumb", "tu es nul", "t'es bête", "ta gueule", "je te déteste"] {
            assert!(super::at_him(t), "{t}");
        }
        for t in ["I'm so stupid", "i am an idiot", "my boss is an idiot", "he is useless", "this game is stupid", "je suis nul", "mon chef est un idiot", "c'est nul", "do you think I'm stupid?"] {
            assert!(!super::at_him(t), "{t}");
        }
    }
}
