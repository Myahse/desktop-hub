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
    "I can move, copy, rename, zip, unzip, find, open, tidy and bin your files; set timers, set, move or cancel reminders; keep notes; change the sound and the music; take a screenshot; close apps, put two windows side by side, switch Wi-Fi and Bluetooth, connect your earbuds, start a game, play a song or a playlist, search the web, change the brightness or dark mode, empty the bin, and put the PC to sleep, restart it or turn it off; and check what slows it. Several things at once is fine: \"close Word and open Spotify\". Teach me your own words: \"when I say cinema, open Netflix\". Just say it your way: \"put my report on the desktop\", \"remind me to call Sam tomorrow at 6\".",
    "Je peux déplacer, copier, renommer, zipper, dézipper, trouver, ouvrir, ranger et jeter tes fichiers ; mettre des minuteurs, mettre, décaler ou annuler des rappels ; garder des notes ; régler le son et la musique ; faire une capture d'écran ; fermer des applis, mettre deux fenêtres côte à côte, couper le Wi-Fi ou le Bluetooth, connecter tes écouteurs, lancer un jeu, jouer une chanson ou une playlist, chercher sur internet, régler la luminosité ou le mode sombre, vider la corbeille, mettre le PC en veille, le redémarrer ou l'éteindre ; et voir ce qui le ralentit. Plusieurs choses à la fois, ça va : « ferme Word et ouvre Spotify ». Apprends-moi tes mots : « quand je dis cinéma, ouvre Netflix ». Dis-le à ta façon : « mets mon rapport sur le bureau », « rappelle-moi d'appeler Sam demain à 18h ».",
];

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
        "who" => (t(fr, &["I'm Momo, a red panda, and I live in your computer. I think with a tiny brain made just for me: it's inside me, it needs no internet, and nothing you tell me leaves this PC."], &["Je suis Momo, un panda roux, et j'habite dans ton ordinateur. Je réfléchis avec un tout petit cerveau fait rien que pour moi : il est en moi, sans internet, et rien de ce que tu me dis ne quitte ce PC."]), None),
        "can" => (CAN[fr as usize].to_string(), None),
        "joke" => (
            t(
                fr,
                &[
                    "Why did the computer go to the doctor? It had a virus!",
                    "I tried to catch some fog on your desktop. I mist.",
                    "Why was the file sad? Nobody ever opened up to it.",
                    "What's a red panda's favourite key? The space bar: more room to nap.",
                    "There are 10 kinds of people: those who read binary, and those who don't.",
                    "Why did the folder go to school? To get organised.",
                ],
                &[
                    "Pourquoi l'ordinateur va chez le médecin ? Il a attrapé un virus !",
                    "Quelle est la touche préférée d'un panda roux ? La barre d'espace : plus de place pour la sieste.",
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
        "love" => (t(fr, &["Aww! \u{1F9E1} You're my favourite human.", "Stop it, I'm turning even redder!", "That goes straight to my tail. Thank you!"], &["Oh ! \u{1F9E1} Tu es mon humain préféré.", "Arrête, je deviens encore plus roux !", "Ça me va droit à la queue. Merci !"]), None),
        "insult" => (t(fr, &["Ouch. I'm still learning. Tell me how you'd like it done?", "Noted, and forgiven. \u{1F43E}"], &["Aïe. J'apprends encore. Dis-moi comment tu voudrais que je fasse ?", "C'est noté, et pardonné. \u{1F43E}"]), None),
        "sad" => (
            t(
                fr,
                &["I'm sorry it's a hard one. I'm right here. Maybe some music, or a call to someone you like?", "Come here, warm tail hug. \u{1F9E1} If it stays heavy, talk to someone you trust: they'd want to know."],
                &["Désolé que ce soit dur. Je suis là, juste à côté. Un peu de musique, ou un appel à quelqu'un que tu aimes ?", "Viens, câlin de queue bien chaude. \u{1F9E1} Si ça reste lourd, parles-en à quelqu'un de confiance : il voudrait le savoir."],
            ),
            None,
        ),
        "bored" => (t(fr, &["Watch this! \u{1F43E} Or say \"tidy my downloads\": I love that one.", "Let me entertain you! Then maybe a game?"], &["Regarde ça ! \u{1F43E} Ou dis « range mes téléchargements » : j'adore.", "Je vais te distraire ! Et après, un jeu ?"]), Some("magic")),
        "weather" => (t(fr, &["I can't see outside from in here. The weather is in Desktop Hub's weather widget."], &["Je ne vois pas dehors d'ici. La météo est dans le widget météo de Desktop Hub."]), None),
        _ => {
            let n = sum(text)?;
            (if fr { format!("Ça fait {n}.") } else { format!("That's {n}.") }, None)
        }
    };
    Some((s, scene))
}

/// He didn't get it: no made-up answer.
pub fn unknown(fr: bool) -> String {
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

/// "12 fois 8", "what's 15 + 4": the answer.
fn sum(text: &str) -> Option<String> {
    let mut s = String::new();
    let low = text.to_lowercase();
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
        x if !x.is_empty() && r.want != "plan" => ["to ", "de ", "d'", "d’", "que ", "that "].iter().find_map(|p| x.strip_prefix(p)).unwrap_or(&x).to_string(),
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
            Some(d) => format!("\u{2022} {} \u{2014} {}", n.text, nice(d, fr)),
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
        let note = |id, text: &str| notes::Note { id, text: text.into(), kind: "reminder".into(), due: None, created: String::new(), source: "chat".into(), done: false, reminded: false, early: false, check: true };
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
