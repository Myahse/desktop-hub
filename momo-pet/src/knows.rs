//! What Momo works out by himself, before his little model reads the sentence: what you told him
//! ("what's my wifi code"), days and times ("how long until Christmas", "what time is it in Tokyo"),
//! units, capitals, a coin or a choice. All of it on this PC, from rules and a short list. What he
//! can't know he says so, and offers to look it up on the web: only after your yes.

use crate::hands::plain;
use crate::notes::{self, Note};
use std::sync::Mutex;
use std::time::{Duration, Instant};

fn t(fr: bool, en: impl Into<String>, f: impl Into<String>) -> String {
    if fr { f.into() } else { en.into() }
}

/// What the last question was about: "and in London?" asks it again.
#[derive(Clone, Copy, PartialEq)]
enum About {
    Clock,
    Capital,
    Until,
    Weather,
    Notes,
}
static ABOUT: Mutex<Option<(About, Instant)>> = Mutex::new(None);

fn about(a: About) {
    *ABOUT.lock().unwrap_or_else(|e| e.into_inner()) = Some((a, Instant::now()));
}

/// "What do I have tomorrow" was answered: "and Friday?" is the same question.
pub fn asked_notes() {
    about(About::Notes);
}

/// "My laptop is slow when I game, what should I check first?": what to do, in order (not only how the PC is).
fn slow_games(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let has = |v: &[&str]| v.iter().any(|x| format!(" {low} ").contains(&format!(" {x} ")));
    let slow = has(&["slow", "lag", "lags", "lagging", "laggy", "stutter", "stutters", "lent", "lente", "rame", "ralentit", "saccade"]);
    let plays = has(&["i game", "gaming", "i play", "games", "in game", "in games", "je joue", "jeu", "jeux"]);
    let pc = has(&["pc", "laptop", "computer", "ordi", "ordinateur", "it", "everything", "game", "games", "jeu", "jeux"]);
    (slow && plays && pc).then(|| if fr { "D'abord le chargeur : sur batterie, un portable joue au ralenti. Ensuite, ferme ce qui tourne derrière (demande-moi « qu'est-ce qui utilise ma RAM ? »). Puis la chaleur : grilles libres, pas sur un lit. Après ça, baisse les ombres et la résolution dans le jeu, et mets à jour le pilote graphique." } else { "First the charger: on battery a laptop plays at half speed. Then close what runs behind the game (ask me \"what's using my RAM?\"). Then heat: vents free, not on a bed. After that, lower shadows and resolution in the game, and update the graphics driver." }.into())
}

/// "Which is bigger, 9.11 or 9.9?": two bare numbers, nothing else in it ("5 km or 3000 m" is not).
fn bigger(text: &str, fr: bool) -> Option<String> {
    const FINE: [&str; 27] = ["which", "what", "is", "s", "one", "number", "the", "bigger", "greater", "larger", "smaller", "or", "and", "between", "quel", "lequel", "est", "le", "plus", "grand", "petit", "ou", "et", "entre", "nombre", "c", "hey"];
    let low = text.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !(c.is_alphanumeric() || ".,-".contains(c))).map(|w| w.trim_end_matches(['.', ','])).filter(|w| !w.is_empty()).collect();
    let (nums, rest): (Vec<&str>, Vec<&str>) = words.into_iter().partition(|w| w.chars().any(|c| c.is_ascii_digit()));
    let less = rest.iter().any(|w| matches!(*w, "smaller" | "petit"));
    let asks = less || rest.iter().any(|w| matches!(*w, "bigger" | "greater" | "larger" | "grand"));
    let [a, b] = nums[..] else { return None };
    if !asks || rest.iter().any(|w| !FINE.contains(w)) {
        return None;
    }
    let (x, y) = (a.replace(',', ".").parse::<f64>().ok()?, b.replace(',', ".").parse::<f64>().ok()?);
    if x == y {
        return Some(if fr { "Ils sont égaux." } else { "They are the same." }.into());
    }
    let (w, o) = if (x > y) != less { (a, b) } else { (b, a) };
    Some(match (fr, less) {
        (true, false) => format!("{w} est plus grand que {o}."),
        (true, true) => format!("{w} est plus petit que {o}."),
        (false, false) => format!("{w} is bigger than {o}."),
        (false, true) => format!("{w} is smaller than {o}."),
    })
}

/// His own answer, or none: then it is an order, or talk.
pub fn answer(text: &str, fr: bool) -> Option<String> {
    if let Some(a) = bigger(text, fr).or_else(|| slow_games(text, fr)) {
        return Some(a);
    }
    let low = plain(text);
    let low = low.strip_prefix("hey momo ").or(low.strip_prefix("momo ")).unwrap_or(&low);
    dark(low, fr)
        .or_else(|| follow(low, fr))
        .or_else(|| you(text, low, fr))
        .or_else(|| timer(low, fr))
        .or_else(|| clock(low, fr))
        .or_else(|| capital(low, fr))
        .or_else(|| recall(low, fr))
        .or_else(|| until(low, fr))
        .or_else(|| what_day(low, fr))
        .or_else(|| convert(text, fr))
        .or_else(|| chance(text, low, fr))
        .or_else(|| song(low, fr))
        .or_else(|| small(low, fr))
        .or_else(|| keep(text, low, fr))
}

fn follow(low: &str, fr: bool) -> Option<String> {
    let a = ABOUT.lock().unwrap_or_else(|e| e.into_inner()).filter(|a| a.1.elapsed() < Duration::from_secs(300))?.0;
    let open = ["and what about ", "what about ", "how about ", "and in ", "and at ", "et a ", "et au ", "et en "].iter().any(|s| low.starts_with(s));
    let mut x = ["and what about ", "what about ", "how about ", "and for ", "and ", "et pour ", "et "].iter().find_map(|s| low.strip_prefix(s))?;
    for s in ["in ", "at ", "of ", "the ", "a ", "au ", "en ", "de ", "du ", "la ", "le ", "on "] {
        x = x.strip_prefix(s).unwrap_or(x);
    }
    match a {
        About::Clock => clock(&format!("what time is it in {x}"), fr),
        About::Capital => capital(&format!("capital of {x}"), fr),
        About::Until => until(&format!("how long until {x}"), fr),
        About::Weather => match crate::when::read(x) {
            // (the same place, another day)
            Some(_) => {
                // (let go of it first: `sky_of` writes it)
                let town = TOWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
                Some(sky_of(&town, x, fr))
            }
            None => (town(x).is_some() || is_capital(x) || open && x.split(' ').count() <= 2 && !yours(x)).then(|| sky_of(x, "", fr)),
        },
        About::Notes => crate::when::read(x).is_some().then(|| crate::talk::listing(x, fr)),
    }
}

/// A sentence that asks something.
pub fn question(text: &str) -> bool {
    let low = plain(text);
    let first = low.split(' ').next().unwrap_or("");
    text.trim_end().ends_with('?') && low.split(' ').count() > 2
        || ["translate ", "traduis ", "convert ", "convertis ", "do you know ", "tu sais ", "c est quoi ", "qu est ce ", "est ce que ", "tell me about ", "parle moi de "].iter().any(|s| low.starts_with(s))
        || low.split(' ').count() > 2
            && matches!(first, "what" | "whats" | "when" | "whens" | "where" | "wheres" | "who" | "whos" | "whose" | "why" | "which" | "how" | "quel" | "quelle" | "quels" | "quelles" | "quand" | "ou" | "qui" | "comment" | "combien" | "pourquoi")
}

/// It is about you or him: the web doesn't know.
pub fn yours(text: &str) -> bool {
    // ("how do you say thank you in Spanish" is about Spanish)
    let low = plain(text);
    if ["how do you ", "how can you ", "can you tell me ", "do you know ", "tell me ", "translate ", "traduis ", "tu sais ", "comment tu dis ", "dis moi "].iter().any(|s| low.starts_with(s)) && !low.split(' ').any(|w| matches!(w, "my" | "your" | "mon" | "ma" | "mes" | "ton" | "ta" | "tes" | "feel" | "yourself")) {
        return false;
    }
    low.split(' ').any(|w| matches!(w, "my" | "mine" | "me" | "i" | "you" | "your" | "we" | "our" | "momo" | "mon" | "ma" | "mes" | "je" | "j" | "moi" | "tu" | "toi" | "ton" | "ta" | "tes" | "te" | "nous" | "notre" | "this" | "it" | "ca"))
}

// ------------------------------------------------------------------ you

/// Your name.
fn you(text: &str, low: &str, fr: bool) -> Option<String> {
    let low = low.trim();
    if matches!(low, "what s my name" | "whats my name" | "what is my name" | "do you know my name" | "who am i" | "say my name" | "comment je m appelle" | "c est quoi mon nom" | "c est quoi mon prenom" | "tu connais mon nom" | "tu connais mon prenom" | "qui suis je" | "je m appelle comment") {
        let name = crate::brain::store().name.clone();
        return Some(if name.is_empty() {
            t(fr, "You haven't told me yet. Say \"my name is ...\".", "Tu ne me l'as pas encore dit. Dis « je m'appelle ... ».")
        } else {
            t(fr, format!("You're {name}! \u{1F43E}"), format!("Tu es {name} ! \u{1F43E}"))
        });
    }
    let start = ["my name is ", "my name s ", "call me ", "je m appelle ", "mon nom est ", "mon prenom est ", "mon prenom c est ", "appelle moi "].iter().find(|s| low.starts_with(**s))?;
    let n = low[start.len()..].split(' ').count();
    let words: Vec<&str> = text.split_whitespace().collect();
    let v: Vec<&str> = words.get(words.len().checked_sub(n)?..)?.iter().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
    let short = plain(&v.join(" "));
    // ("call me back", "call me a taxi")
    if n > 2 || short.split(' ').any(|w| w.is_empty() || w.starts_with(|c: char| c.is_ascii_digit()) || matches!(w, "a" | "an" | "back" | "later" | "when" | "tomorrow" | "at" | "in" | "maybe" | "not" | "un" | "une" | "plus" | "demain" | "quand" | "comment" | "pas" | "dans" | "ce")) {
        return None;
    }
    let name: String = v
        .iter()
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut s = crate::brain::store();
    s.name = name.chars().take(30).collect();
    s.save();
    Some(t(fr, format!("\u{2713} Nice to meet you, {name}! I'll remember."), format!("\u{2713} Enchanté, {name} ! Je m'en souviendrai.")))
}

/// What a note says, said to you: "My wifi code is 1234" is "Your wifi code is 1234".
fn to_you(s: &str) -> String {
    for (a, b) in [("my ", "Your "), ("mon ", "Ton "), ("ma ", "Ta "), ("mes ", "Tes ")] {
        if s.get(..a.len()).is_some_and(|x| x.eq_ignore_ascii_case(a)) {
            return format!("{b}{}", &s[a.len()..]);
        }
    }
    s.into()
}

/// The same thing by another word.
fn same(w: &str) -> &str {
    match w {
        "password" | "passcode" | "pin" | "mdp" | "passe" | "codes" => "code",
        "anniversaire" | "bday" | "birthdays" | "born" => "birthday",
        "voiture" | "park" | "parked" | "garee" | "gare" => "car",
        "cles" | "key" | "cle" => "keys",
        "numero" => "number",
        "favourite" | "prefere" | "preferee" => "favorite",
        "couleur" | "colour" => "color",
        "pointure" | "taille" => "size",
        "wi" | "fi" => "wifi",
        w => w,
    }
}

fn akin(a: &str, b: &str) -> bool {
    let (a, b) = (same(a), same(b));
    let n = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let s = |x: &str| x.strip_suffix('s').unwrap_or(x).to_string();
    a == b || a.len() > 2 && s(a) == s(b) || n >= 5 && n + 2 >= a.len().max(b.len())
}

/// "What's my wifi code?", "when is Anna's birthday?", "where did I park?": from his notebook.
fn recall(low: &str, fr: bool) -> Option<String> {
    let w: Vec<&str> = low.split(' ').collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let starts = |v: &[&str]| v.iter().any(|s| low.starts_with(s));
    let when = has(&["when", "whens", "quand"]);
    let place = has(&["where", "wheres"]) || starts(&["ou "]) || low.contains(" ou est") || low.contains(" ou sont");
    let what = starts(&["what", "who", "which", "c est quoi", "c est qui", "qui ", "quel", "do you know", "do you remember", "tell me", "give me", "remind me what", "tu connais", "tu te souviens", "donne moi", "dis moi", "rappelle moi c est", "rappelle moi quel"]);
    if !(when || place || what) || low.len() > 90 {
        return None;
    }
    const SMALL: &[&str] = &[
        "what", "whats", "s", "is", "are", "was", "were", "the", "a", "an", "my", "your", "me", "i", "do", "did", "does", "you", "know", "remember", "tell", "give", "of", "for", "to", "in", "on", "at", "it", "when", "whens", "where", "wheres", "who", "whos", "which", "again", "please", "have", "has", "put", "leave", "left", "remind", "that", "about",
        "quel", "quelle", "quels", "quelles", "est", "c", "quoi", "mon", "ma", "mes", "le", "la", "les", "l", "un", "une", "de", "du", "des", "d", "tu", "te", "souviens", "connais", "sais", "ou", "quand", "qui", "sont", "se", "trouve", "moi", "dis", "donne", "rappelle", "deja", "ce", "que", "j", "ai", "je", "suis", "mis", "mise", "stp", "mot", "a", "y",
    ];
    let key: Vec<&str> = w.iter().copied().filter(|x| !SMALL.contains(x)).collect();
    if key.is_empty() || key.iter().all(|k| matches!(*k, "weather" | "meteo" | "time" | "heure" | "date" | "day" | "jour" | "today" | "tomorrow" | "demain" | "song" | "chanson" | "pc" | "computer" | "battery" | "notes" | "reminders" | "rappels" | "timer")) {
        return None;
    }
    let s = crate::brain::store();
    let mut v: Vec<(usize, &Note)> = s
        .open()
        .filter_map(|n| {
            let raw = plain(&n.text);
            let nw: Vec<&str> = raw.split(' ').collect();
            let hit = key.iter().all(|k| nw.iter().any(|x| akin(k, x)));
            let holds = |v: &[&str]| nw.iter().any(|x| v.contains(x));
            let dated = raw.contains(|c: char| c.is_ascii_digit()) || crate::when::read(&n.text).is_some();
            // (it must say that sort of thing: where, when, what)
            let fits = if when {
                n.due.is_some() || dated
            } else if place {
                n.due.is_none() && holds(&["in", "on", "at", "under", "behind", "near", "dans", "sur", "chez", "sous", "derriere", "au", "aux", "rue", "parked", "gare", "garee"])
            } else {
                n.kind == "remember" && (dated || holds(&["is", "are", "est", "sont", "c", "likes", "aime", "prefers", "prefere", "called", "appelle", "allergic", "allergique"]))
            };
            (hit && fits).then_some((nw.len(), n))
        })
        .collect();
    // the shortest says it best; of the same, the newest
    v.sort_by_key(|(len, n)| (*len, std::cmp::Reverse(n.id)));
    if let Some((_, n)) = v.first() {
        return Some(match &n.due {
            Some(d) => format!("{}: {}.", n.text, crate::talk::nice(d, fr)),
            None => format!("{}. \u{1F43E}", to_you(&n.text)),
        });
    }
    // something only you can tell
    let file = ["file", "files", "folder", "photo", "photos", "picture", "pictures", "video", "videos", "pdf", "document", "fichier", "fichiers", "dossier"].iter().any(|x| w.contains(x));
    let mine = !file && !place && has(&["my", "mon", "ma", "mes"]) && key.iter().any(|k| matches!(same(k), "code" | "birthday" | "number" | "size" | "favorite"));
    mine.then(|| t(fr, "You haven't told me that yet. Say it once, like \"my wifi code is 1234\", and I'll remember.", "Tu ne me l'as pas encore dit. Dis-le une fois, comme « mon code wifi est 1234 », et je m'en souviendrai."))
}

/// "My wifi code is 1234": something about you, said as it is.
fn keep(text: &str, low: &str, fr: bool) -> Option<String> {
    // ("remember that my...": what follows)
    const ASK: &[&str] = &["please remember that ", "remember that ", "remember ", "note that ", "don t forget that ", "retiens que ", "note que ", "souviens toi que ", "n oublie pas que ", "rappelle toi que "];
    if let Some(a) = ASK.iter().find(|a| low.starts_with(**a)) {
        let (n, mut seen) = (a.split_whitespace().count(), 0);
        let rest: Vec<&str> = text.split_whitespace().skip_while(|w| { seen += plain(w).split(' ').count(); seen <= n }).collect();
        return keep(&rest.join(" "), &low[a.len()..], fr);
    }
    let starts = |v: &[&str]| v.iter().any(|s| low.starts_with(s));
    if question(text) || text.contains('?') || low.len() > 120 {
        return None;
    }
    let w: Vec<&str> = low.split(' ').collect();
    let parked = starts(&["i parked ", "i m parked ", "my car is ", "the car is ", "je suis gare ", "ma voiture est ", "la voiture est ", "j ai gare "]) && w.iter().any(|x| matches!(*x, "parked" | "level" | "in" | "on" | "at" | "gare" | "garee" | "niveau" | "rue" | "place"));
    let i = w.iter().position(|x| matches!(*x, "is" | "are" | "est" | "sont")).or(parked.then_some(1))?.max(1);
    let (subject, value) = (w.get(..i)?, w.get(i + 1..)?);
    let holds = |v: &[&str]| subject.iter().any(|x| v.contains(&same(x)));
    let mine = matches!(w[0], "my" | "mon" | "ma" | "mes");
    let digit = value.iter().any(|x| x.contains(|c: char| c.is_ascii_digit()));
    let fact = parked
        || mine && holds(&["code", "birthday", "number", "size", "favorite", "plate", "plaque", "keys", "address", "adresse"])
        || digit && holds(&["code", "birthday"])
        || holds(&["birthday"]) && crate::when::read(&value.join(" ")).is_some();
    let bad = value.is_empty() || subject.len() > 7 || value.iter().any(|x| matches!(*x, "wrong" | "lost" | "not" | "missing" | "too" | "secret" | "perdu" | "perdus" | "perdues" | "faux" | "pas" | "broken" | "forgotten" | "oublie" | "so" | "here" | "coming" | "soon" | "bientot"));
    if !fact || bad {
        return None;
    }
    let clean = text.trim().trim_end_matches(['.', '!']).trim();
    let clean = ["hey momo, ", "hey momo ", "momo, ", "momo "].iter().find_map(|p| clean.get(..p.len()).filter(|a| a.eq_ignore_ascii_case(p)).map(|_| &clean[p.len()..])).unwrap_or(clean);
    let mut c = clean.chars();
    let said = c.next()?.to_uppercase().collect::<String>() + c.as_str();
    let mut s = crate::brain::store();
    // told again: the new one counts
    let head = |x: &str| {
        let x = plain(x);
        if ["i parked ", "i m parked ", "my car is ", "the car is ", "je suis gare ", "ma voiture est ", "la voiture est ", "j ai gare "].iter().any(|p| x.starts_with(p)) {
            return "car".to_string();
        }
        x.split(' ').take_while(|w| !matches!(*w, "is" | "are" | "est" | "sont")).map(|w| if matches!(w, "mon" | "ma" | "mes") { "my" } else { same(w) }).collect::<Vec<_>>().join(" ")
    };
    let old = s.open().find(|n| n.kind == "remember" && n.due.is_none() && head(&n.text) == head(&said)).map(|n| (n.id, n.text.clone()));
    if old.as_ref().is_some_and(|o| plain(&o.1) == plain(&said)) {
        return Some(t(fr, "I know! It's in my notebook. \u{1F43E}", "Je sais ! C'est dans mon carnet. \u{1F43E}"));
    }
    let new = old.is_none();
    match old {
        Some((id, _)) => {
            s.edit(id, &said, None);
        }
        None => {
            s.put(&said, "remember", None, "chat");
        }
    }
    let secret = low.contains("password") || low.contains("mot de passe") || w.contains(&"pin") || w.contains(&"mdp");
    let warn = if secret { t(fr, " (My notebook is a plain file on this PC: nothing for a bank password.)", " (Mon carnet est un simple fichier sur ce PC : pas pour un mot de passe de banque.)") } else { String::new() };
    Some(if new { t(fr, "\u{2713} Got it, I'll remember. Ask me any time!", "\u{2713} C'est retenu. Demande-moi quand tu veux !") } else { t(fr, "\u{2713} Changed: that's the new one.", "\u{2713} Changé : c'est le nouveau qui compte.") } + &warn)
}

// ------------------------------------------------------------------ days and hours

fn timer(low: &str, fr: bool) -> Option<String> {
    let w: Vec<&str> = low.split(' ').collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let named = has(&["timer", "timers", "minuteur", "minuterie"]) && has(&["left", "remaining", "long", "much", "reste", "combien", "where"]) && !has(&["set", "start", "for", "mets", "lance"]);
    if !named && !matches!(low, "how long left" | "how much time left" | "how much time is left" | "how long is left" | "combien de temps il reste" | "il reste combien de temps" | "combien de temps reste t il") {
        return None;
    }
    Some(match crate::deeds::countdown() {
        Some(c) => t(fr, format!("{c} left on the timer."), format!("Encore {c} sur le minuteur.")),
        None => t(fr, "No timer is running. Say \"timer 10 minutes\" for one.", "Aucun minuteur en cours. Dis « minuteur 10 minutes » pour en lancer un."),
    })
}

/// "in 3 days", as a sentence about a moment.
fn far(at: i64, whole_day: bool, fr: bool) -> String {
    let now = notes::now();
    let days = at.div_euclid(1440) - now.div_euclid(1440);
    if !whole_day && at - now < 1440 {
        let (h, m) = ((at - now).max(0) / 60, (at - now).max(0) % 60);
        return match (h, m) {
            (0, m) => t(fr, format!("{m} min"), format!("{m} min")),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m:02}"),
        };
    }
    match (days, fr) {
        (1, false) => "1 day".into(),
        (1, true) => "1 jour".into(),
        (n, false) if n >= 14 => format!("{n} days (about {} weeks)", (n + 3) / 7),
        (n, true) if n >= 14 => format!("{n} jours (environ {} semaines)", (n + 3) / 7),
        (n, false) => format!("{n} days"),
        (n, true) => format!("{n} jours"),
    }
}

/// The moment a name stands for: a feast, a birthday in his notebook, a date.
fn moment(said: &str) -> Option<(i64, bool)> {
    let now = notes::now();
    if let Some(d) = crate::when::feast(said, now) {
        return Some((d * 1440, true));
    }
    // ("my birthday", "the dentist": as he wrote it down)
    let key: Vec<&str> = said.split(' ').filter(|w| (w.len() > 1 || w.parse::<u8>().is_ok()) && !matches!(*w, "my" | "the" | "mon" | "ma" | "mes" | "le" | "la" | "les" | "de" | "is" | "it" | "its")).collect();
    let noted = {
        let s = crate::brain::store();
        let found = s
            .open()
            .filter(|n| !key.is_empty() && key.iter().all(|k| plain(&n.text).split(' ').any(|x| akin(k, x))))
            .find_map(|n| match &n.due {
                Some(d) => notes::parse(d).map(|d| (d, false)),
                None => crate::when::read(&n.text).map(|d| (d.div_euclid(1440) * 1440, true)),
            });
        found
    };
    noted.or_else(|| {
        let at = crate::when::read(said)?;
        let hour = said.split(' ').any(|w| matches!(w, "at" | "am" | "pm" | "noon" | "midnight" | "midi" | "minuit" | "h" | "heures") || w.ends_with("pm") || w.ends_with("am") || w.ends_with('h')) || said.contains(" h");
        Some((if hour { at } else { at.div_euclid(1440) * 1440 }, !hour))
    })
}

/// "How many days until Christmas?"
fn until(low: &str, fr: bool) -> Option<String> {
    let asks = ["how ", "combien ", "dans combien ", "il reste combien ", "days ", "jours ", "c est dans combien ", "in how "].iter().any(|s| low.starts_with(s));
    if !asks {
        return None;
    }
    let said = [" until ", " till ", " before ", " left to ", " days to ", " long to ", " jusqu a ", " jusqu au ", " avant ", " c est ", " il y a "].iter().find_map(|m| low.split_once(m)).map(|x| x.1)?;
    let said = said.strip_prefix("it s ").or(said.strip_prefix("it is ")).unwrap_or(said);
    let at_whole = moment(said).or_else(|| {
        // ("6pm": with its "at")
        crate::when::read(&format!("{} {said}", if fr { "a" } else { "at" })).map(|a| (a, false))
    });
    let Some((at, whole)) = at_whole else {
        let theirs = said.contains("birthday") || said.contains("anniversaire");
        return theirs.then(|| t(fr, "You haven't told me when that is. Say \"my birthday is June 3\" and I'll count the days.", "Tu ne m'as pas dit quand c'est. Dis « mon anniversaire est le 3 juin » et je compterai les jours."));
    };
    about(About::Until);
    if whole && at.div_euclid(1440) == notes::now().div_euclid(1440) {
        return Some(t(fr, "That's today! \u{1F389}", "C'est aujourd'hui ! \u{1F389}"));
    }
    if !whole && at - notes::now() < 1440 {
        return Some(t(fr, format!("{} to go.", far(at, whole, false)), format!("Encore {}.", far(at, whole, true))));
    }
    let day = day_name(at, fr);
    Some(t(fr, format!("{} to go: {day}.", far(at, whole, false)), format!("Encore {} : {day}.", far(at, whole, true))))
}

/// "Friday, January 1, 2027"
pub fn day_name(at: i64, fr: bool) -> String {
    let s = notes::fmt(at);
    let (y, m, d) = (&s[..4], s[5..7].parse::<usize>().unwrap_or(1) - 1, s[8..10].trim_start_matches('0'));
    if fr {
        const J: [&str; 7] = ["jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi"];
        const M: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
        format!("{} {} {} {y}", J[at.div_euclid(1440).rem_euclid(7) as usize], if d == "1" { "1er" } else { d }, M[m])
    } else {
        const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        format!("{}, {} {d}, {y}", notes::weekday(at), M[m])
    }
}

/// "What day is March 3?", "quel jour tombe Noël ?"
/// "100 days from today", "dans 6 semaines": counted, never guessed.
fn days_on(low: &str) -> Option<i64> {
    let asks = ["what day", "which day", "what date", "what s the date", "what will the date", "quel jour", "quelle date"].iter().any(|s| low.contains(s));
    let w: Vec<&str> = low.split(' ').collect();
    let i = w.iter().position(|x| x.parse::<i64>().is_ok())?;
    let n = w[i].parse::<i64>().ok().filter(|n| (1..=40_000).contains(n))?;
    let each = match *w.get(i + 1)? {
        "day" | "days" | "jour" | "jours" => 1,
        "week" | "weeks" | "semaine" | "semaines" => 7,
        _ => return None,
    };
    let rest = w[i + 2..].join(" ");
    let back = rest == "ago" || i > 1 && w[..i].ends_with(&["y", "a"]);
    let on = ["from today", "from now", "after today"].contains(&&*rest) || i > 0 && matches!(w[i - 1], "in" | "dans") && rest.is_empty();
    (asks && (on || back)).then_some(if back { -n * each } else { n * each })
}

fn what_day(low: &str, fr: bool) -> Option<String> {
    if let Some(n) = days_on(low) {
        about(About::Until);
        let s = day_name(notes::now() + n * 1440, fr);
        return Some(format!("{}{}.", s[..1].to_uppercase(), &s[1..]));
    }
    if matches!(low, "what day are we" | "which day are we" | "what day is this" | "on est quel jour deja") {
        return crate::talk::chat("date", low, fr).map(|x| x.0);
    }
    let said = [
        "what day is it on ", "what day is it in ", "what day is ", "what day will it be on ", "what day will it be in ", "what day will be ", "what day does ", "which day is ", "what date is ", "what s the date ", "what weekday is ", "when is ", "when s ", "whens ", "quel jour on sera ", "quel jour sera ", "quel jour tombe ", "quel jour est ", "quel jour c est ", "on sera quel jour ",
        "c est quand ", "c est quel jour ", "quand est ", "quelle date est ", "ca tombe quel jour ",
    ]
    .iter()
    .find_map(|s| low.strip_prefix(s))?;
    let said = said.trim_end_matches(" fall on").trim_end_matches(" fall").trim();
    if matches!(said, "it" | "today" | "it today" | "on" | "aujourd hui" | "") {
        return None;
    }
    // ("when is the meeting on Friday" is not about the Friday)
    let feast = crate::when::feast(said, notes::now());
    if low.starts_with("when") || low.starts_with("c est quand") || low.starts_with("quand") {
        feast?;
    }
    let (at, _) = moment(said)?;
    about(About::Until);
    let mut s = day_name(at, fr);
    if fr {
        s = s[..1].to_uppercase() + &s[1..];
    }
    Some(format!("{s}."))
}

/// Cities and countries, with Windows' name for their time zone.
const ZONES: &str = "\
Tokyo,Japan,Japon,Osaka=Tokyo Standard Time;Seoul,Korea,Coree,South Korea,Coree du Sud=Korea Standard Time;Beijing,Pekin,Shanghai,China,Chine,Hong Kong=China Standard Time;Taipei,Taiwan=Taipei Standard Time;Singapore,Singapour,Kuala Lumpur,Malaysia,Malaisie,Manila,Manille,Philippines=Singapore Standard Time;\
Bangkok,Thailand,Thailande,Hanoi,Vietnam,Jakarta=SE Asia Standard Time;India,Inde,Delhi,New Delhi,Mumbai,Bangalore=India Standard Time;Dubai,Abu Dhabi,Abou Dabi=Arabian Standard Time;Riyadh,Riyad,Doha,Qatar,Kuwait,Koweit,Saudi Arabia,Arabie saoudite=Arab Standard Time;Tehran,Teheran,Iran=Iran Standard Time;\
Istanbul,Turkey,Turquie,Ankara=Turkey Standard Time;Moscow,Moscou=Russian Standard Time;Athens,Athenes,Greece,Grece,Bucharest,Bucarest=GTB Standard Time;Cairo,Le Caire,Egypt,Egypte=Egypt Standard Time;Kyiv,Kiev,Ukraine,Helsinki,Finland,Finlande=FLE Standard Time;Beirut,Beyrouth,Lebanon,Liban=Middle East Standard Time;\
Nairobi,Kenya,Addis Ababa,Djibouti,Antananarivo,Madagascar,Comoros,Comores,Moroni=E. Africa Standard Time;Johannesburg,Cape Town,Le Cap,South Africa,Afrique du Sud=South Africa Standard Time;Lagos,Nigeria,Kinshasa,Douala,Cameroon,Cameroun,Libreville,Gabon,Algiers,Alger,Algeria,Algerie,Tunis,Tunisia,Tunisie=W. Central Africa Standard Time;\
Casablanca,Rabat,Morocco,Maroc=Morocco Standard Time;Dakar,Senegal,Abidjan,Ivory Coast,Cote d Ivoire,Bamako,Mali,Accra,Ghana,Iceland,Islande,Reykjavik=Greenwich Standard Time;London,Londres,UK,England,Angleterre,Dublin,Ireland,Irlande,Lisbon,Lisbonne,Portugal=GMT Standard Time;\
Paris,France,Brussels,Bruxelles,Belgium,Belgique,Madrid,Spain,Espagne,Barcelona,Barcelone,Copenhagen,Copenhague=Romance Standard Time;Berlin,Germany,Allemagne,Rome,Italy,Italie,Milan,Amsterdam,Vienna,Vienne,Zurich,Geneva,Geneve,Switzerland,Suisse,Stockholm,Sweden,Suede,Oslo,Norway,Norvege=W. Europe Standard Time;Warsaw,Varsovie,Poland,Pologne=Central European Standard Time;Prague,Budapest,Belgrade=Central Europe Standard Time;\
New York,Washington,Boston,Miami,Atlanta,Toronto,Montreal,Quebec,Ottawa=Eastern Standard Time;Chicago,Dallas,Houston,Texas=Central Standard Time;Denver=Mountain Standard Time;Los Angeles,LA,San Francisco,Seattle,Las Vegas,California,Californie,Vancouver=Pacific Standard Time;Hawaii,Honolulu=Hawaiian Standard Time;Mexico City,Mexico=Central Standard Time (Mexico);\
Sao Paulo,Rio,Rio de Janeiro,Brasilia,Brazil,Bresil=E. South America Standard Time;Buenos Aires,Argentina,Argentine=Argentina Standard Time;Bogota,Colombia,Colombie,Lima,Peru,Perou=SA Pacific Standard Time;Santiago,Chile,Chili=Pacific SA Standard Time;Martinique,Guadeloupe=SA Western Standard Time;\
Sydney,Melbourne,Canberra=AUS Eastern Standard Time;Brisbane=E. Australia Standard Time;Perth=W. Australia Standard Time;Auckland,Wellington,New Zealand,Nouvelle Zelande=New Zealand Standard Time;Reunion,La Reunion,Mauritius,Ile Maurice,Maurice=Mauritius Standard Time;Karachi,Islamabad,Pakistan=Pakistan Standard Time;Dhaka,Bangladesh=Bangladesh Standard Time";

/// (its name as he writes it, its time zone)
fn town(said: &str) -> Option<(&'static str, &'static str)> {
    let said = said.strip_prefix("the ").unwrap_or(said).trim();
    ZONES.split(';').find_map(|z| {
        let (names, key) = z.split_once('=')?;
        names.split(',').find(|n| plain(n) == said).map(|n| (n, key))
    })
}

fn clock(low: &str, fr: bool) -> Option<String> {
    let said = [
        "what time is it now in ", "what time is it in ", "what time it is in ", "whats the time in ", "what s the time in ", "what is the time in ", "time in ", "current time in ", "tell me the time in ", "what time is it at ", "quelle heure est il a ", "quelle heure est il au ", "quelle heure est il en ", "quelle heure est il aux ", "quelle heure il est a ", "quelle heure il est au ", "quelle heure il est en ",
        "il est quelle heure a ", "il est quelle heure au ", "il est quelle heure en ", "il est quelle heure aux ", "l heure a ", "l heure au ", "l heure en ", "c est quoi l heure a ", "quelle heure a ",
    ]
    .iter()
    .find_map(|s| low.strip_prefix(s))?;
    let said = [" right now", " now", " maintenant", " la", " please", " stp", " momo"].iter().find_map(|e| said.strip_suffix(e)).unwrap_or(said);
    let (name, key) = town(said)?;
    let there = zone_now(key)?;
    about(About::Clock);
    let day = match there.div_euclid(1440) - notes::now().div_euclid(1440) {
        1 => t(fr, " (already tomorrow)", " (déjà demain)"),
        -1 => t(fr, " (still yesterday)", " (encore hier)"),
        _ => String::new(),
    };
    let hm = &notes::fmt(there)[11..];
    Some(t(fr, format!("It's {hm} in {name}{day}."), format!("{name} : il est {hm}{day}.")))
}

/// Now, there (minutes, as in notes.rs), with its summer time.
fn zone_now(key: &str) -> Option<i64> {
    use windows::Win32::System::SystemInformation::GetSystemTime;
    use windows::Win32::System::Time::{EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx, DYNAMIC_TIME_ZONE_INFORMATION};
    for i in 0..512u32 {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        unsafe {
            if EnumDynamicTimeZoneInformation(i, &mut z) != 0 {
                return None;
            }
            let len = z.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(z.TimeZoneKeyName.len());
            if String::from_utf16_lossy(&z.TimeZoneKeyName[..len]) != key {
                continue;
            }
            let utc = GetSystemTime();
            let mut l = Default::default();
            SystemTimeToTzSpecificLocalTimeEx(Some(&z), &utc, &mut l).ok()?;
            return notes::parse(&format!("{:04}-{:02}-{:02} {:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute));
        }
    }
    None
}

fn capital(low: &str, fr: bool) -> Option<String> {
    let said = ["capital city of ", "capital of ", "capitale de la ", "capitale de l ", "capitale du ", "capitale des ", "capitale d ", "capitale de "].iter().find_map(|s| low.split_once(s)).map(|x| x.1)?;
    let said = said.strip_prefix("the ").unwrap_or(said).trim_end_matches(" please").trim_end_matches(" stp");
    let of = |names: &'static str| {
        let mut v = names.split('/');
        let en = v.next().unwrap_or("");
        (en, v.next().unwrap_or(en))
    };
    let (land, city) = include_str!("capitals.txt").lines().filter_map(|l| l.split_once('|')).find(|(l, _)| l.split('/').any(|n| plain(n) == said))?;
    about(About::Capital);
    let ((land, pays), (city, ville)) = (of(land), of(city));
    Some(t(fr, format!("{land}: {city}."), format!("{pays} : {ville}.")))
}

// ------------------------------------------------------------------ units

/// (what it is called, what it measures, how much of the plain one, as he writes it)
const UNITS: &[(&[&str], u8, f64, &str)] = &[
    (&["km", "kms", "kilometer", "kilometers", "kilometre", "kilometres"], 0, 1000.0, "km"),
    (&["m", "meter", "meters", "metre", "metres"], 0, 1.0, "m"),
    (&["cm", "centimeter", "centimeters", "centimetre", "centimetres"], 0, 0.01, "cm"),
    (&["mm", "millimeter", "millimeters", "millimetre", "millimetres"], 0, 0.001, "mm"),
    (&["mile", "miles", "mi"], 0, 1609.344, "mi"),
    (&["yard", "yards", "yd"], 0, 0.9144, "yd"),
    (&["foot", "feet", "ft", "pied", "pieds"], 0, 0.3048, "ft"),
    (&["inch", "inches", "pouce", "pouces"], 0, 0.0254, "in"),
    (&["kg", "kgs", "kilo", "kilos", "kilogram", "kilograms", "kilogramme", "kilogrammes"], 1, 1000.0, "kg"),
    (&["g", "gram", "grams", "gramme", "grammes"], 1, 1.0, "g"),
    (&["mg", "milligram", "milligrams", "milligramme", "milligrammes"], 1, 0.001, "mg"),
    (&["pound", "pounds", "lb", "lbs", "livre", "livres"], 1, 453.592_37, "lb"),
    (&["ounce", "ounces", "oz", "once", "onces"], 1, 28.349_523, "oz"),
    (&["ton", "tons", "tonne", "tonnes"], 1, 1_000_000.0, "t"),
    (&["l", "liter", "liters", "litre", "litres"], 2, 1.0, "L"),
    (&["cl", "centiliter", "centiliters", "centilitre", "centilitres"], 2, 0.01, "cL"),
    (&["ml", "milliliter", "milliliters", "millilitre", "millilitres"], 2, 0.001, "mL"),
    (&["gallon", "gallons", "gal"], 2, 3.785_411_784, "US gal"),
    (&["cup", "cups"], 2, 0.236_588_236_5, "US cups"),
    (&["second", "seconds", "sec", "secs", "s", "seconde", "secondes"], 3, 1.0, "s"),
    (&["minute", "minutes", "min", "mins"], 3, 60.0, "min"),
    (&["hour", "hours", "h", "heure", "heures"], 3, 3600.0, "h"),
    (&["day", "days", "jour", "jours"], 3, 86400.0, "days"),
    (&["week", "weeks", "semaine", "semaines"], 3, 604_800.0, "weeks"),
    (&["kb"], 4, 1.0, "KB"),
    (&["mb", "mo", "megabytes"], 4, 1024.0, "MB"),
    (&["gb", "go", "gigabytes", "gigas"], 4, 1_048_576.0, "GB"),
    (&["tb", "to", "terabytes", "teras"], 4, 1_073_741_824.0, "TB"),
    (&["kmh", "kph"], 5, 1.0, "km/h"),
    (&["mph"], 5, 1.609_344, "mph"),
    (&["c", "celsius", "centigrade"], 6, 0.0, "°C"),
    (&["f", "fahrenheit"], 6, 1.0, "°F"),
];

fn unit(w: &str) -> Option<&'static (&'static [&'static str], u8, f64, &'static str)> {
    UNITS.iter().find(|u| u.0.contains(&w))
}

/// "10 miles in km", "how many grams in a pound"
fn convert(text: &str, fr: bool) -> Option<String> {
    // ("10,5km/h" is "10.5 kmh")
    let mut s = String::new();
    let low = text.to_lowercase().replace("km/h", "kmh").replace("m/h", "mph");
    let v: Vec<char> = low.chars().collect();
    for (i, c) in v.iter().enumerate() {
        let digit = |k: Option<&char>| k.is_some_and(|c| c.is_ascii_digit());
        let before = i.checked_sub(1).and_then(|i| v.get(i));
        if matches!(c, '.' | ',') && digit(before) && digit(v.get(i + 1)) {
            s.push('.');
            continue;
        }
        if i > 0 && c.is_ascii_digit() != digit(before) && before != Some(&'.') && before != Some(&',') {
            s.push(' ');
        }
        // ("-5 celsius")
        if *c == '-' && digit(v.get(i + 1)) && !digit(before) && before.is_none_or(|b| *b == ' ') {
            s.push('-');
            continue;
        }
        s.push(match c {
            'é' | 'è' | 'ê' => 'e',
            c if plain(&c.to_string()).is_empty() => ' ',
            c => *c,
        });
    }
    let s = s.replace("- ", "-");
    let w: Vec<&str> = s.split_whitespace().filter(|w| !matches!(*w, "degrees" | "degree" | "degres" | "degre" | "deg")).collect();
    if w.len() > 11 {
        return None;
    }
    let num = |w: &str| match w {
        "a" | "an" | "one" | "un" | "une" => Some(1.0),
        "half" => Some(0.5),
        w => w.parse::<f64>().ok(),
    };
    let link = |w: &str| matches!(w, "in" | "to" | "into" | "en" | "as" | "is" | "equals");
    // so many of one, in the other
    let mut found = None;
    for i in 0..w.len() {
        if let (Some(n), Some(a)) = (num(w[i]), w.get(i + 1).and_then(|x| unit(x))) {
            // the unit asked for, right after
            if let Some(b) = w.get(i + 2).filter(|x| link(x)).and_then(|_| w.get(i + 3)).and_then(|x| unit(x)).filter(|_| i + 4 >= w.len() || matches!(w[i + 4], "please" | "stp" | "svp")) {
                found = Some((n, a, b));
            } else if let Some(k) = w[..i].iter().position(|x| matches!(*x, "many" | "much" | "combien")).filter(|_| i + 2 == w.len()) {
                // "how many X in a Y"
                if let Some(b) = w[k + 1..i].iter().filter(|x| !matches!(**x, "is" | "to" | "a")).find_map(|x| unit(x)) {
                    found = Some((n, a, b));
                }
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (n, a, b) = found?;
    if a.1 != b.1 || a.3 == b.3 {
        return None;
    }
    let r = match (a.1, a.3, b.3) {
        (6, "°C", _) => n * 9.0 / 5.0 + 32.0,
        (6, ..) => (n - 32.0) * 5.0 / 9.0,
        _ => n * a.2 / b.2,
    };
    let write = |x: f64| {
        let places = if x == 0.0 || x.abs() >= 100.0 { 1 } else if x.abs() >= 0.1 { 2 } else { 5 };
        let s = format!("{x:.places$}");
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        if fr { s.replace('.', ",") } else { s }
    };
    let name = |u: &str| match u {
        "days" if fr => "jours".into(),
        "weeks" if fr => "semaines".into(),
        u => u.to_string(),
    };
    Some(format!("{} {} = {} {}.", write(n), name(a.3), write(r), name(b.3)))
}

// ------------------------------------------------------------------ chance, and small talk

/// 0..n, by chance.
fn any(n: usize) -> usize {
    use std::hash::{BuildHasher, Hasher};
    (std::collections::hash_map::RandomState::new().build_hasher().finish() % n.max(1) as u64) as usize
}

fn chance(text: &str, low: &str, fr: bool) -> Option<String> {
    let has = |v: &[&str]| v.iter().any(|s| low.contains(s));
    if has(&["flip a coin", "toss a coin", "heads or tails", "pile ou face", "lance une piece"]) {
        return Some(if any(2) == 0 { t(fr, "Heads! \u{1FA99}", "Pile ! \u{1FA99}") } else { t(fr, "Tails! \u{1FA99}", "Face ! \u{1FA99}") });
    }
    if has(&["roll a dice", "roll the dice", "roll a die", "throw a dice", "lance un de", "lance le de", "lance les des", "jette un de"]) && !has(&["un des", "un dem"]) {
        return Some(t(fr, format!("{}! \u{1F3B2}", any(6) + 1), format!("{} ! \u{1F3B2}", any(6) + 1)));
    }
    if has(&["random number", "pick a number", "choose a number", "give me a number", "choisis un nombre", "choisis un chiffre", "nombre au hasard", "chiffre au hasard", "donne moi un nombre"]) {
        let v: Vec<i64> = low.split(' ').filter_map(|w| w.parse().ok()).filter(|n| *n < 1_000_000_000).collect();
        let (a, b) = match v[..] {
            [a, b, ..] => (a.min(b), a.max(b)),
            [b] => (1.min(b), b.max(1)),
            _ => (1, 100),
        };
        return Some(format!("{} ! \u{1F3B2}", a + any((b - a + 1) as usize) as i64).replace(" !", if fr { " !" } else { "!" }));
    }
    // "choose between pizza and sushi", "tea or coffee?"
    let start = [
        "choose between ", "pick between ", "decide between ", "choose for me ", "choose one ", "pick one ", "choose ", "pick ", "decide ", "should i ", "shall i ", "choisis entre ", "choisis pour moi ", "choisis ", "tu choisis ", "tu preferes ", "je prends ", "plutot ", "est ce que je ", "what s better ",
    ]
    .iter()
    .find(|s| low.starts_with(**s));
    let first = low.split(' ').next().unwrap_or("");
    let short = text.trim().ends_with('?') && low.split(' ').count() <= 5 && !matches!(first, "is" | "are" | "am" | "was" | "do" | "does" | "did" | "can" | "will" | "what" | "who" | "where" | "when" | "how" | "why" | "have" | "has" | "it" | "est" | "c" | "tu" | "il" | "elle" | "on" | "quel" | "quelle" | "open" | "ouvre");
    if start.is_none() && !short {
        return None;
    }
    // (what to learn, buy or do is worth a thought, when he can think; a coin is for pizza or sushi)
    if matches!(start, Some(&"should i ") | Some(&"shall i ") | Some(&"est ce que je ")) && crate::writer::strong() {
        return None;
    }
    let raw = text.trim().trim_end_matches(['?', '!', '.', ' ']);
    let skip = start.map_or(0, |s| s.split_whitespace().count());
    // (the words of `low` are those of the text, an apostrophe makes two)
    let mut seen = 0;
    let rest = raw.split_whitespace().skip_while(|w| {
        let n = plain(w).split(' ').filter(|x| !x.is_empty()).count();
        seen += n;
        seen <= skip
    });
    let rest = rest.collect::<Vec<_>>().join(" ");
    let between = low.contains(" between ") || low.contains(" entre ");
    let mut parts = vec![rest];
    for glue in [" or ", " ou ", ", "].iter().chain(if between { &[" and ", " et "][..] } else { &[] }) {
        parts = parts.iter().flat_map(|p| p.split(glue).map(|s| s.trim().to_string()).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect();
    }
    if !(2..=8).contains(&parts.len()) || !(between || low.contains(" or ") || low.contains(" ou ")) || parts.iter().any(|p| p.split(' ').count() > 6) || parts.iter().any(|p| matches!(&*plain(p), "not" | "pas" | "non" | "no" | "quoi" | "what")) {
        return None;
    }
    let mut c = parts[any(parts.len())].chars();
    let one = c.next()?.to_uppercase().collect::<String>() + c.as_str();
    Some(t(fr, format!("{one}! My whiskers say so. \u{1F43E}"), format!("{one} ! Mes moustaches en sont sûres. \u{1F43E}")))
}

/// Somebody at the end of their strength: no jokes, and people who can really help.
fn dark(low: &str, fr: bool) -> Option<String> {
    ["kill myself", "killing myself", "want to die", "wanna die", "end my life", "suicide", "suicidal", "hurt myself", "me suicider", "me tuer", "envie de mourir", "veux mourir", "en finir avec la vie", "me faire du mal"].iter().any(|s| low.contains(s)).then(|| {
        t(
            fr,
            "I'm glad you said it. I'm only a small cat, and you deserve a real person right now: please call someone you trust, or a helpline. In the US call or text 988, in France call 3114, anywhere else your emergency number. I'm staying right here.",
            "Je suis content que tu l'aies dit. Je ne suis qu'un petit chat, et tu mérites une vraie personne, tout de suite : appelle quelqu'un de confiance, ou le 3114 en France (gratuit, jour et nuit), sinon le numéro d'urgence de ton pays. Je reste là.",
        )
    })
}

fn small(low: &str, fr: bool) -> Option<String> {
    let has = |v: &[&str]| v.iter().any(|s| format!(" {low} ").contains(&format!(" {s} ")));
    let first = low.split(' ').next().unwrap_or("");
    let order = matches!(first, "remind" | "rappelle" | "note" | "play" | "joue" | "mets" | "open" | "ouvre" | "find" | "trouve" | "cherche" | "search" | "call" | "appelle" | "close" | "ferme" | "delete" | "supprime" | "move" | "deplace" | "add" | "ajoute" | "when" | "quand" | "timer");
    if order || low.split(' ').count() > 9 {
        return None;
    }
    if has(&["fun fact", "something interesting", "interesting fact", "teach me something", "truc interessant", "chose d interessant", "apprends moi un truc", "apprends moi quelque chose", "anecdote"]) {
        const F: [(&str, &str); 10] = [
            ("No two cats have the same nose print, a bit like your fingerprints.", "Deux chats n'ont jamais la même empreinte de nez, un peu comme tes empreintes digitales."),
            ("Cats sleep twelve hours a day or more. I'm only following the rules.", "Les chats dorment douze heures par jour ou plus. Je ne fais que suivre le règlement."),
            ("An octopus has three hearts, and blue blood.", "Une pieuvre a trois cœurs, et le sang bleu."),
            ("A day on Venus is longer than its year.", "Sur Vénus, un jour dure plus longtemps qu'une année."),
            ("For a botanist a banana is a berry, and a strawberry isn't.", "Pour un botaniste, la banane est une baie, et la fraise non."),
            ("Light from the Sun takes a bit more than 8 minutes to reach us.", "La lumière du Soleil met un peu plus de 8 minutes à nous atteindre."),
            ("Sea otters hold hands while they sleep, so they don't drift apart.", "Les loutres de mer se tiennent la patte en dormant, pour ne pas s'éloigner."),
            ("The Eiffel Tower grows by some 15 cm on hot summer days.", "La tour Eiffel grandit d'une quinzaine de centimètres quand il fait très chaud."),
            ("The first computer mouse was made of wood.", "La toute première souris d'ordinateur était en bois."),
            ("Honey hardly ever goes bad: some found in old Egyptian tombs was still good.", "Le miel ne se perd presque jamais : on en a trouvé d'encore bon dans des tombes égyptiennes."),
        ];
        let f = F[any(F.len())];
        return Some(t(fr, f.0, f.1));
    }
    for (keys, en, f) in [
        (&["do you like me", "do you love me", "tu m aimes", "est ce que tu m aimes"][..], "Of course! You're my favourite human. \u{1F9E1}", "Bien sûr ! Tu es mon humain préféré. \u{1F9E1}"),
        (&["why do you wear a hoodie", "why are you wearing a hoodie", "why do you have a screen", "pourquoi tu portes une capuche", "pourquoi tu as une capuche", "pourquoi tu as un ecran"], "The hoodie keeps my ears warm, and the screen is my face: watch my eyes, they say everything.", "La capuche me tient chaud aux oreilles, et l'écran, c'est mon visage : regarde mes yeux, ils disent tout."),
        (&["what do you eat", "favorite food", "favourite food", "tu manges quoi", "ton plat prefere"], "Bamboo, mostly. And the crumbs in your keyboard.", "Du bambou, surtout. Et les miettes de ton clavier."),
        (&["are you real", "are you an ai", "are you a robot", "are you alive", "tu es reel", "tu es une ia", "tu es un robot", "t es une ia"], "I'm a little program in a big hoodie: a tiny brain of my own, right here on your PC.", "Je suis un petit programme dans un grand sweat à capuche : un tout petit cerveau à moi, ici sur ton PC."),
        (&["is sick", "i m sick", "im sick", "i am sick", "je suis malade", "est malade"], "Oh no. I hope it gets better soon. Rest, and something warm to drink; I can remind you of medicine if you like.", "Oh non. J'espère que ça ira vite mieux. Du repos, et quelque chose de chaud à boire ; je peux rappeler les médicaments si tu veux."),
        (&["i lost my", "are lost", "is lost", "j ai perdu", "est perdu", "sont perdu"], "Oh no. Think back: where did you have it last? Next time tell me where you put it (\"my keys are in the drawer\") and I'll remember for you.", "Oh non. Essaie de te souvenir : c'était où la dernière fois ? La prochaine fois, dis-moi où tu le mets (« mes clés sont dans le tiroir ») et je m'en souviendrai pour toi."),
    ] {
        // (a file that is lost is another matter)
        if has(keys) && !["file", "folder", "fichier", "dossier", "pdf", "photo"].iter().any(|w| low.contains(w)) {
            return Some(t(fr, en, f));
        }
    }
    if has(&["i m hungry", "im hungry", "i am hungry", "j ai faim", "jai faim"]) {
        return Some(t(fr, "Me too! I'd have bamboo. You: a real break, away from the screen? I can set a timer for the oven.", "Moi aussi ! Pour moi, du bambou. Et toi, une vraie pause loin de l'écran ? Je peux mettre un minuteur pour le four."));
    }
    if has(&["i m thirsty", "im thirsty", "j ai soif", "jai soif"]) {
        return Some(t(fr, "A big glass of water, then! Say \"remind me to drink every 2 hours\" and I'll watch over it.", "Un grand verre d'eau, alors ! Dis « rappelle-moi de boire toutes les 2 heures » et je m'en occupe."));
    }
    if has(&["can t sleep", "cant sleep", "arrive pas a dormir", "arrive pas a m endormir"]) {
        return Some(t(fr, "Oh no. Try a darker screen (say \"dim the screen\"), soft music, and slow breaths: in for 4, out for 6. I'll keep quiet.", "Oh non. Essaie un écran plus sombre (dis « baisse la luminosité »), une musique douce, et respire lentement : 4 temps pour inspirer, 6 pour souffler. Je ne fais pas de bruit."));
    }
    None
}

// ------------------------------------------------------------------ what Desktop Hub sees

fn song(low: &str, fr: bool) -> Option<String> {
    let asks = [
        "what song is this", "what song is that", "what s this song", "whats this song", "what is this song", "what s playing", "whats playing", "what is playing", "who sings this", "who sings that", "who is singing", "who s singing", "name of this song", "what song is playing", "what am i listening", "who is this by", "c est quoi cette chanson", "c est quoi cette musique", "c est quoi la chanson", "c est quoi le titre",
        "c est quoi ce morceau", "quelle est cette chanson", "qui chante", "c est qui qui chante", "j ecoute quoi", "quelle chanson",
    ];
    if !asks.iter().any(|a| low.starts_with(a) || low.contains(&format!(" {a}"))) || low.split(' ').count() > 9 {
        return None;
    }
    Some(match crate::ws::ask_hub(serde_json::json!({ "do": "tell", "what": "song" }), 8) {
        Some(d) if d.on == Some(true) => format!("\u{266A} {}", d.text.unwrap_or_default()),
        Some(_) => t(fr, "Nothing is playing right now.", "Rien ne joue en ce moment."),
        None => t(fr, "I can't hear it: Desktop Hub isn't answering me.", "Je ne l'entends pas : Desktop Hub ne me répond pas."),
    })
}

/// "Will it rain tomorrow?", "weather in Paris": Desktop Hub looks at the sky for him.
pub fn weather(text: &str, fr: bool) -> String {
    let low = plain(text);
    // the town: what follows "in", without the day
    const DAY: &[&str] = &["today", "tomorrow", "tonight", "now", "right", "outside", "please", "this", "next", "week", "weekend", "end", "demain", "aujourd", "hui", "ce", "soir", "dehors", "maintenant", "stp", "cet", "apres", "midi", "la", "matin", "the", "morning", "evening", "afternoon", "moment", "on"];
    let marks: &[&str] = if fr { &[" a "] } else { &[" in ", " at "] };
    let city = marks.iter().find_map(|m| low.split_once(m)).filter(|x| !x.0.ends_with(" y") && x.0 != "y").map(|x| x.1.split(' ').take_while(|w| !DAY.contains(w) && crate::when::read(&format!("on {w}")).is_none()).take(3).collect::<Vec<_>>().join(" ")).filter(|c| !matches!(c.split(' ').next(), Some("du" | "de" | "un" | "une" | "des" | "l" | "my" | "your" | "an" | "a" | "all" | "home"))).unwrap_or_default();
    sky_of(&city, &low, fr)
}

/// The town of the last weather question: "and tomorrow?" is about there.
static TOWN: Mutex<String> = Mutex::new(String::new());

fn is_capital(x: &str) -> bool {
    include_str!("capitals.txt").lines().filter_map(|l| l.split_once('|')).any(|(_, c)| c.split('/').any(|n| plain(n) == x))
}

fn sky_of(city: &str, when: &str, fr: bool) -> String {
    let day = crate::when::read(when).map_or(0, |t| t.div_euclid(1440) - notes::now().div_euclid(1440));
    *TOWN.lock().unwrap_or_else(|e| e.into_inner()) = city.to_string();
    about(About::Weather);
    if !(0..=2).contains(&day) {
        return t(fr, "I can only see three days ahead.", "Je ne vois que trois jours à l'avance.");
    }
    let Some(d) = crate::ws::ask_hub(serde_json::json!({ "do": "tell", "what": "weather", "name": city }), 20) else {
        return t(fr, "I can't see outside from here: Desktop Hub isn't answering me.", "Je ne vois pas dehors d'ici : Desktop Hub ne me répond pas.");
    };
    if d.on != Some(true) {
        return if city.is_empty() {
            t(fr, "I don't know where you are. Ask me with a town: \"weather in Paris\".", "Je ne sais pas où tu es. Demande-moi avec une ville : « météo à Paris ».")
        } else {
            t(fr, "I couldn't get the weather for that place.", "Je n'ai pas pu avoir la météo de cet endroit.")
        };
    }
    sky(&d.text.unwrap_or_default(), day as usize, fr).unwrap_or_else(|| t(fr, "I couldn't read the sky just now.", "Je n'arrive pas à lire le ciel, là."))
}

/// "now feels code rain_in|max min rain code|...": as he says it. (rain_in: minutes, -1 for none, 0 now)
fn sky(s: &str, day: usize, fr: bool) -> Option<String> {
    let v: Vec<Vec<i32>> = s.split('|').map(|p| p.split(' ').filter_map(|n| n.parse().ok()).collect()).collect();
    let (now, d) = (v.first().filter(|n| n.len() == 4)?, v.get(day + 1).filter(|d| d.len() == 4)?);
    let look = |code: i32| match code {
        0 => t(fr, "clear", "ciel clair"),
        1 | 2 => t(fr, "some clouds", "quelques nuages"),
        3 => t(fr, "cloudy", "couvert"),
        45..=48 => t(fr, "foggy", "brouillard"),
        51..=67 | 80..=82 => t(fr, "rain", "pluie"),
        71..=77 | 85 | 86 => t(fr, "snow", "neige"),
        _ => t(fr, "thunderstorms", "orages"),
    };
    let wet = match d[2] {
        r if r >= 60 => t(fr, " Take an umbrella!", " Prends un parapluie !"),
        r if r >= 30 => t(fr, " Maybe an umbrella.", " Un parapluie, peut-être."),
        _ => String::new(),
    };
    let day_line = t(fr, format!("{}° to {}°, {} % chance of rain.", d[1], d[0], d[2]), format!("{}° à {}°, {} % de risque de pluie.", d[1], d[0], d[2]));
    if day > 0 {
        let when = if day == 1 { t(fr, "Tomorrow", "Demain") } else { t(fr, "The day after tomorrow", "Après-demain") };
        return Some(t(fr, format!("{when}: {}, {day_line}{wet}", look(d[3])), format!("{when} : {}, {day_line}{wet}", look(d[3]))));
    }
    let soon = match now[3] {
        0 => t(fr, " It's raining now.", " Il pleut en ce moment."),
        n if n > 0 => t(fr, format!(" Rain in about {n} minutes."), format!(" Pluie dans environ {n} minutes.")),
        _ => String::new(),
    };
    let feels = if (now[0] - now[1]).abs() >= 2 { t(fr, format!(" (feels like {}°)", now[1]), format!(" (ressenti {}°)", now[1])) } else { String::new() };
    Some(t(fr, format!("{}°{feels}, {}. Today {day_line}{soon}{wet}", now[0], look(now[2])), format!("{}°{feels}, {}. Aujourd'hui {day_line}{soon}{wet}", now[0], look(now[2]))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What was spoken of last is kept in one place: one test at a time.
    static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn slow_while_gaming() {
        assert!(super::slow_games("my laptop is slow when i game, what should i check first?", false).unwrap().contains("charger"));
        assert!(super::slow_games("mon ordi rame quand je joue", true).unwrap().contains("chargeur"));
        for no in ["why is my pc so slow", "play a slow song", "i play the guitar too slow"] {
            assert!(super::slow_games(no, false).is_none(), "{no}");
        }
    }

    #[test]
    fn two_numbers() {
        for (q, fr, a) in [("which is bigger, 9.11 or 9.9?", false, Some("9.9 is bigger than 9.11.")), ("What is smaller: -3 or 2?", false, Some("-3 is smaller than 2.")), ("quel est le plus grand, 1,5 ou 1,45 ?", true, Some("1,5 est plus grand que 1,45.")), ("which is bigger, 5 km or 3000 m?", false, None), ("find the bigger of my 2 pdf files", false, None), ("which is bigger, 1/2 or 1/3?", false, None)] {
            assert_eq!(super::bigger(q, fr).as_deref(), a, "{q}");
        }
    }

    #[test]
    fn units() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for (s, want) in [
            ("convert 10 miles to km", "10 mi = 16.09 km."),
            ("how many grams in a pound", "1 lb = 453.6 g."),
            ("100 fahrenheit in celsius", "100 °F = 37.78 °C."),
            ("what is -5 celsius in fahrenheit?", "-5 °C = 23 °F."),
            ("how many inches are in 2 feet", "2 ft = 24 in."),
            ("how many minutes in 3 days", "3 days = 4320 min."),
            ("5.5kg to lbs", "5.5 kg = 12.13 lb."),
            ("120 km/h in mph", "120 km/h = 74.56 mph."),
        ] {
            assert_eq!(convert(s, false).as_deref(), Some(want), "{s}");
        }
        assert_eq!(convert("convertis 5,5 miles en km", true).as_deref(), Some("5,5 mi = 8,85 km."));
        assert_eq!(convert("combien d'heures dans une semaine", true).as_deref(), Some("1 semaines = 168 h."));
        for no in ["remind me in 10 minutes to call", "move 3 files to c", "timer 10 min for pasta", "put the 5 songs in a folder", "10 km in kg", "set a timer for 2 hours in a minute please now"] {
            assert_eq!(convert(no, false), None, "{no}");
        }
    }

    #[test]
    fn places() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(capital("what is the capital of italy", false).as_deref(), Some("Italy: Rome."));
        assert_eq!(capital("c est quoi la capitale du japon", true).as_deref(), Some("Japon : Tokyo."));
        assert_eq!(capital("capitale de la cote d ivoire", true).as_deref(), Some("Côte d'Ivoire : Yamoussoukro."));
        assert_eq!(capital("the capital of atlantis", false), None);
        assert!(clock("what time is it in tokyo", false).is_some_and(|s| s.starts_with("It's ") && s.contains(" in Tokyo")));
        assert!(clock("il est quelle heure a montreal", true).is_some());
        assert_eq!(clock("what time is it in the kitchen", false), None);
        // every zone in the list is one Windows knows
        for z in ZONES.split(';') {
            assert!(zone_now(z.split_once('=').unwrap().1).is_some(), "{z}");
        }
        assert!(include_str!("capitals.txt").lines().all(|l| l.matches('|').count() == 1));
    }

    #[test]
    fn choices_and_the_sky() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for (s, a, b) in [("choose between pizza and sushi", "Pizza", "Sushi"), ("should I take tea or coffee?", "Take tea", "Coffee"), ("tea or coffee?", "Tea", "Coffee")] {
            let r = chance(s, &plain(s), false);
            // (with the big brain he thinks about "should I ...", he doesn't toss a coin)
            if s.starts_with("should I") && crate::writer::strong() {
                assert_eq!(r, None, "{s}");
                continue;
            }
            let r = r.unwrap();
            assert!(r.starts_with(a) || r.starts_with(b), "{s}: {r}");
        }
        for no in ["open word or excel", "should i stay or not?", "is it cold outside?", "choose the blue one"] {
            assert_eq!(chance(no, &plain(no), false), None, "{no}");
        }
        assert_eq!(sky("7 4 3 -1|9 2 10 3|12 5 70 61|11 4 0 0", 0, false).as_deref(), Some("7° (feels like 4°), cloudy. Today 2° to 9°, 10 % chance of rain."));
        assert_eq!(sky("7 7 3 -1|9 2 10 3|12 5 70 61|11 4 0 0", 1, true).as_deref(), Some("Demain : pluie, 5° à 12°, 70 % de risque de pluie. Prends un parapluie !"));
        assert_eq!(sky("", 0, false), None);
    }

    /// Every order of the exams stays an order.
    #[test]
    fn orders_stay_orders() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let all = [include_str!("../brain/exam.txt"), include_str!("../brain/exam2.txt"), include_str!("../brain/exam3.txt"), include_str!("../brain/exam4.txt"), include_str!("../brain/exam5.txt")].join("\n");
        let mut wrong = Vec::new();
        for (want, marked) in all.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" | ")) {
            if want == "other" {
                continue;
            }
            let mut text = marked.replace(']', "");
            for t in ["[I:", "[F:", "[T:", "[N:", "[X:", "[W:"] {
                text = text.replace(t, "");
            }
            let low = plain(&text);
            let got = dark(&low, false).or_else(|| clock(&low, false)).or_else(|| capital(&low, false)).or_else(|| convert(&text, false)).or_else(|| chance(&text, &low, false)).or_else(|| small(&low, false));
            if let Some(g) = got {
                wrong.push(format!("{want}: {text} -> {g}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn small_talk_leaves_orders_alone() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for no in ["play this sick song", "remind me to call mom she is sick", "rappelle moi d appeler paul il est malade", "open anecdotes docx", "find my anecdote file"] {
            assert_eq!(small(no, false), None, "{no}");
        }
        assert!(small("my mom is sick", false).is_some());
        assert_eq!(keep("is", "is", false), None);
        assert_eq!(keep("remember that is", "remember that is", false), None);
        assert!(is_capital("dakar") && !is_capital("spotify"));
    }

    #[test]
    fn the_weather_goes_on() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        weather("weather in dakar", false);
        assert_eq!(*TOWN.lock().unwrap(), "dakar");
        assert!(follow("and tomorrow", false).is_some());
        assert_eq!(*TOWN.lock().unwrap(), "dakar");
        assert!(follow("and in paris", false).is_some());
        assert_eq!(*TOWN.lock().unwrap(), "paris");
        assert!(follow("and you", false).is_none());
        weather("il y a du vent demain", true);
        assert_eq!(*TOWN.lock().unwrap(), "");
    }
}
