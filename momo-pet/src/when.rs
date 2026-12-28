//! "tomorrow at 6pm", "vendredi 18h30", "in 20 minutes", "le 5 janvier": the moment that means.

use crate::notes;

/// Minutes, as in notes.rs. `None`: no day nor time in it.
pub fn read(text: &str) -> Option<i64> {
    from(text, notes::now())
}

/// Another moment for something at `old`: "to 4pm" keeps its day, "to Friday" its hour.
pub fn moved(text: &str, old: Option<i64>) -> Option<i64> {
    around(text, notes::now(), old)
}

fn number(w: &str) -> Option<i64> {
    const N: [(&str, i64); 40] = [
        ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9), ("ten", 10), ("eleven", 11), ("twelve", 12), ("fifteen", 15), ("twenty", 20), ("thirty", 30), ("forty", 40), ("fifty", 50),
        ("un", 1), ("une", 1), ("deux", 2), ("trois", 3), ("quatre", 4), ("cinq", 5), ("sept", 7), ("huit", 8), ("neuf", 9), ("dix", 10), ("onze", 11), ("douze", 12), ("quinze", 15), ("vingt", 20), ("trente", 30), ("quarante", 40), ("cinquante", 50),
        ("a", 1), ("an", 1), ("couple", 2), ("first", 1), ("premier", 1), ("second", 2),
    ];
    w.parse().ok().filter(|n| (0..100_000).contains(n)).or_else(|| N.iter().find(|n| n.0 == w).map(|n| n.1))
}

fn month(w: &str) -> Option<i64> {
    const M: [&[&str]; 12] = [
        &["january", "jan", "janvier", "janv"], &["february", "feb", "fevrier", "fevr"], &["march", "mar", "mars"], &["april", "apr", "avril"], &["may", "mai"], &["june", "jun", "juin"],
        &["july", "jul", "juillet", "juil"], &["august", "aug", "aout"], &["september", "sept", "sep", "septembre"], &["october", "oct", "octobre"], &["november", "nov", "novembre"], &["december", "dec", "decembre"],
    ];
    M.iter().position(|m| m.contains(&w)).map(|i| i as i64 + 1)
}

/// (1 January 1970 was a Thursday)
fn weekday(w: &str) -> Option<i64> {
    const D: [&[&str]; 7] = [&["thursday", "thu", "thurs", "jeudi"], &["friday", "fri", "vendredi"], &["saturday", "sat", "samedi"], &["sunday", "dimanche"], &["monday", "mon", "lundi"], &["tuesday", "tue", "tues", "mardi"], &["wednesday", "wed", "mercredi"]];
    D.iter().position(|d| d.contains(&w)).map(|i| i as i64)
}

fn date(y: i64, m: i64, d: i64) -> Option<i64> {
    let s = format!("{y:04}-{m:02}-{d:02} 00:00");
    let t = notes::parse(&s)?;
    // (31 February isn't a day)
    (notes::fmt(t) == s).then(|| t.div_euclid(1440))
}

fn from(text: &str, now: i64) -> Option<i64> {
    around(text, now, None)
}

fn around(text: &str, now: i64, old: Option<i64>) -> Option<i64> {
    // "6pm" is "6 pm", "18h30" is "18 h 30", "14:30" is "14 : 30"
    let mut s = String::new();
    let mut digit = false;
    for c in text.to_lowercase().chars() {
        if c == ':' || c == '/' {
            s.push(' ');
            s.push(c);
            s.push(' ');
            digit = false;
            continue;
        }
        let c = crate::hands::plain(&c.to_string()).chars().next().unwrap_or(' ');
        if c.is_ascii_digit() != digit {
            s.push(' ');
        }
        digit = c.is_ascii_digit();
        s.push(c);
    }
    let w: Vec<&str> = s.split_whitespace().collect();
    let at = |i: usize| w.get(i).copied().unwrap_or("");
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let seq = |v: &str| format!(" {} ", w.join(" ")).contains(&format!(" {v} "));
    let year = notes::fmt(now)[..4].parse::<i64>().ok()?;
    let today = now.div_euclid(1440);

    // from now on: "in 2 hours", "dans 3 jours"
    let mut day = None;
    if let Some(i) = w.iter().position(|x| matches!(*x, "in" | "dans" | "within" | "d")) {
        let mut j = i + 1;
        if at(j) == "a" && at(j + 1) == "couple" {
            j += 1;
        }
        let (n, unit) = match (at(j), at(j + 1)) {
            ("half", _) | ("une", "demi") => (Some(30), "minutes"),
            ("un", "quart") => (Some(15), "minutes"),
            (n, u) => (number(n), if u == "of" { at(j + 2) } else { u }),
        };
        if let Some(n) = n {
            match unit {
                "s" | "sec" | "secs" | "second" | "seconds" | "seconde" | "secondes" => return Some(now + (n + 59) / 60),
                "m" | "mn" | "min" | "mins" | "minute" | "minutes" => return Some(now + n),
                "h" | "hr" | "hour" | "hours" | "heure" | "heures" => {
                    let more = match (at(j + 2), at(j + 3), at(j + 4)) {
                        ("and", "a", "half") => 30,
                        ("et", "demie", _) | ("et", "demi", _) => 30,
                        ("and", m, _) | ("et", m, _) => number(m).unwrap_or(0),
                        (m, ..) => m.parse().unwrap_or(0),
                    };
                    return Some(now + n * 60 + more);
                }
                "day" | "days" | "jour" | "jours" => day = Some(today + n),
                "week" | "weeks" | "semaine" | "semaines" => day = Some(today + 7 * n),
                "month" | "months" | "mois" => day = Some(today + 30 * n),
                _ => {}
            }
        }
    }

    // the day
    let evening = has(&["tonight", "evening", "soir", "soiree", "night", "nuit"]);
    let mut used = vec![false; w.len()]; // numbers that belong to the date
    if seq("day after tomorrow") || seq("apres demain") {
        day = Some(today + 2);
    } else if has(&["tomorrow", "demain", "tmrw", "tmr"]) {
        day = Some(today + 1);
    } else if has(&["today", "tonight"]) || seq("aujourd hui") || seq("ce soir") || seq("ce matin") || seq("cet apres midi") || seq("cette nuit") || seq("this evening") || seq("this afternoon") || seq("this morning") {
        day = Some(today);
    } else if seq("next week") || seq("semaine prochaine") {
        day = Some(today + 7);
    } else if seq("next month") || seq("mois prochain") {
        day = Some(today + 30);
    } else if has(&["weekend"]) || seq("week end") {
        day = Some(today + (2 - today).rem_euclid(7));
    }
    for i in 0..w.len() {
        // 5/1, 05/01/2027: the day first, unless that can't be
        if at(i) == "/" && i > 0 {
            if let (Some(mut d), Some(mut m)) = (at(i - 1).parse::<i64>().ok(), at(i + 1).parse::<i64>().ok()) {
                if m > 12 && d <= 12 {
                    (d, m) = (m, d);
                }
                let y = (at(i + 2) == "/").then(|| at(i + 3).parse::<i64>().ok()).flatten().map(|y| if y < 100 { 2000 + y } else { y });
                day = date(y.unwrap_or(year), m, d).map(|t| if y.is_none() && t < today { date(year + 1, m, d).unwrap_or(t) } else { t }).or(day);
                for k in i - 1..(i + if y.is_some() { 4 } else { 2 }).min(w.len()) {
                    used[k] = true;
                }
                break;
            }
        }
        if let Some(m) = month(at(i)) {
            let skip = |k: usize| if matches!(at(k), "the") { k + 1 } else { k };
            let before = (i > 0).then(|| if matches!(at(i - 1), "th" | "st" | "nd" | "rd" | "er") && i > 1 { i - 2 } else if at(i - 1) == "of" && i > 1 { if matches!(at(i - 2), "th" | "st" | "nd" | "rd") && i > 2 { i - 3 } else { i - 2 } } else { i - 1 });
            let day_at = [before, Some(skip(i + 1))].into_iter().flatten().find(|k| number(at(*k)).is_some_and(|n| (1..=31).contains(&n)) && !matches!(at(*k), "a" | "an"));
            if let Some(k) = day_at {
                let d = number(at(k)).unwrap();
                let y = (i + 1..(i + 5).min(w.len())).find_map(|j| at(j).parse::<i64>().ok().filter(|y| (2020..2100).contains(y)).map(|y| (j, y)));
                if let Some((j, _)) = y {
                    used[j] = true;
                }
                if let Some(t) = date(y.map_or(year, |y| y.1), m, d) {
                    day = Some(if y.is_none() && t < today { date(year + 1, m, d).unwrap_or(t) } else { t });
                    used[k] = true;
                    break;
                }
            }
        }
    }
    let dated = used.iter().any(|u| *u);
    if let Some(d) = w.iter().find_map(|x| weekday(x)).filter(|_| !dated) {
        // ("friday" said on a friday is the next one)
        let mut n = (d - today).rem_euclid(7);
        if n == 0 {
            n = 7;
        }
        day = Some(today + n);
        // "samedi 14": the number is the date, and rules
        if let Some(i) = w.iter().position(|x| weekday(x).is_some()) {
            if let Some(d) = at(i + 1).parse::<i64>().ok().filter(|d| (1..=31).contains(d) && !matches!(at(i + 2), "h" | ":" | "heures" | "heure" | "am" | "pm")) {
                if matches!(w[i], "lundi" | "mardi" | "mercredi" | "jeudi" | "vendredi" | "samedi" | "dimanche") {
                    day = coming(today, d).or(day);
                    used[i + 1] = true;
                }
            }
        }
    }
    // "le 5", "on the 12th"
    if day.is_none() {
        for i in 0..w.len() {
            let th = matches!(at(i + 1), "th" | "st" | "nd" | "rd" | "er");
            if let Some(d) = at(i).parse::<i64>().ok().filter(|d| (1..=31).contains(d)) {
                if th || (i > 0 && at(i - 1) == "le" && !matches!(at(i + 1), "h" | ":" | "heures")) {
                    day = coming(today, d);
                    used[i] = true;
                    break;
                }
            }
        }
    }

    // the time
    let mut time = None;
    for i in 0..w.len() {
        if used[i] {
            continue;
        }
        let Some(h) = number(at(i)).filter(|h| (0..24).contains(h) && !matches!(at(i), "a" | "an" | "first" | "second" | "premier")) else { continue };
        let said_at = i > 0 && matches!(at(i - 1), "at" | "a" | "around" | "by" | "vers" | "about" | "avant" | "before" | "past" | "until");
        let (mut m, mut next) = (0, i + 1);
        let mut clear = false;
        if at(next) == ":" {
            if let Some(x) = at(next + 1).parse::<i64>().ok().filter(|x| *x < 60) {
                (m, next, clear) = (x, next + 2, true);
            }
        } else if matches!(at(next), "h" | "heure" | "heures") {
            clear = true;
            next += 1;
            if let Some(x) = at(next).parse::<i64>().ok().filter(|x| *x < 60) {
                (m, next) = (x, next + 1);
            } else if at(next) == "et" && matches!(at(next + 1), "demie" | "demi") {
                m = 30;
            } else if at(next) == "et" && at(next + 1) == "quart" {
                m = 15;
            }
        } else if said_at {
            // ("at 6 30")
            if let Some(x) = at(next).parse::<i64>().ok().filter(|x| (10..60).contains(x)) {
                (m, next) = (x, next + 1);
            }
        }
        if i > 1 && at(i - 1) == "past" && at(i - 2) == "half" {
            m = 30;
        }
        let half = match (at(next), at(next + 1)) {
            ("am", _) | ("a", "m") => Some(false),
            ("pm", _) | ("p", "m") => Some(true),
            _ => None,
        };
        if !(clear || said_at || half.is_some() || at(next) == "o" || at(next) == "oclock") {
            continue;
        }
        let french = matches!(at(i + 1), "h" | "heure" | "heures") || (i > 0 && matches!(at(i - 1), "a" | "vers"));
        let h = match half {
            Some(pm) => h % 12 + if pm { 12 } else { 0 },
            None if (1..12).contains(&h) && (evening || has(&["afternoon"]) || seq("apres midi")) => h + 12,
            // "at 6" is in the evening, "à 6h" isn't
            None if !french && !has(&["morning", "matin"]) && (1..=7).contains(&h) && !text.contains(&format!("0{h}")) => h + 12,
            None => h,
        };
        time = Some(h * 60 + m);
        break;
    }
    if time.is_none() {
        time = if has(&["noon", "midi"]) && !seq("apres midi") {
            Some(12 * 60)
        } else if has(&["midnight", "minuit"]) {
            Some(24 * 60 - 1)
        } else if has(&["afternoon"]) || seq("apres midi") {
            Some(15 * 60)
        } else if evening {
            Some(20 * 60)
        } else if has(&["morning", "matin"]) {
            Some(9 * 60)
        } else {
            None
        };
    }
    match (day, time) {
        (Some(d), Some(t)) => Some(d * 1440 + t),
        (Some(d), None) if old.is_some_and(|o| d * 1440 + o.rem_euclid(1440) > now) => old.map(|o| d * 1440 + o.rem_euclid(1440)),
        (None, Some(t)) if old.is_some_and(|o| o.div_euclid(1440) * 1440 + t > now) => old.map(|o| o.div_euclid(1440) * 1440 + t),
        (Some(d), None) if d == today => Some(now + 60),
        (Some(d), None) => Some(d * 1440 + 9 * 60),
        (None, Some(t)) => Some(if today * 1440 + t > now { today * 1440 + t } else { (today + 1) * 1440 + t }),
        (None, None) => None,
    }
}

/// The next day of the month with this number.
fn coming(today: i64, d: i64) -> Option<i64> {
    (today..today + 62).find(|t| notes::fmt(t * 1440)[8..10].parse() == Ok(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_moment_keeps_the_rest() {
        let (now, old) = (notes::parse("2026-12-28 10:00").unwrap(), notes::parse("2027-01-01 15:00"));
        let to = |s: &str| around(s, now, old).map(notes::fmt).unwrap();
        assert_eq!((to("to 4pm"), to("saturday"), to("tomorrow at 9am")), ("2027-01-01 16:00".into(), "2027-01-02 15:00".into(), "2026-12-29 09:00".into()));
    }

    #[test]
    fn days_and_times() {
        // a Monday
        let now = notes::parse("2026-12-28 10:15").unwrap();
        for (said, want) in [
            ("tomorrow at 6pm", "2026-12-29 18:00"),
            ("demain à 18h", "2026-12-29 18:00"),
            ("demain à 18h30", "2026-12-29 18:30"),
            ("vendredi 9h", "2027-01-01 09:00"),
            ("on friday", "2027-01-01 09:00"),
            ("monday at 10am", "2027-01-04 10:00"),
            ("tonight at 8", "2026-12-28 20:00"),
            ("ce soir", "2026-12-28 20:00"),
            ("in 40 minutes", "2026-12-28 10:55"),
            ("dans une demi-heure", "2026-12-28 10:45"),
            ("in 2 hours", "2026-12-28 12:15"),
            ("dans 1h30", "2026-12-28 11:45"),
            ("in an hour and a half", "2026-12-28 11:45"),
            ("in 3 days", "2026-12-31 09:00"),
            ("le 5", "2027-01-05 09:00"),
            ("January 12 at 10:30 AM", "2027-01-12 10:30"),
            ("the 3rd of february", "2027-02-03 09:00"),
            ("le 5 janvier à 14h", "2027-01-05 14:00"),
            ("on 31/12 at 23:00", "2026-12-31 23:00"),
            ("Thursday at 15:00", "2026-12-31 15:00"),
            ("saturday 8pm", "2027-01-02 20:00"),
            ("at 9", "2026-12-29 09:00"),
            ("at 6", "2026-12-28 18:00"),
            ("at half past two", "2026-12-28 14:30"),
            ("à midi", "2026-12-28 12:00"),
            ("samedi 2 à 20h", "2027-01-02 20:00"),
            ("next week", "2027-01-04 09:00"),
            ("tomorrow morning", "2026-12-29 09:00"),
            ("this weekend", "2027-01-02 09:00"),
            ("après-demain à 8h", "2026-12-30 08:00"),
            ("05/01/2027", "2027-01-05 09:00"),
        ] {
            assert_eq!(from(said, now).map(notes::fmt).as_deref(), Some(want), "{said}");
        }
        for no in ["the dentist", "a report", "room 12", ""] {
            assert_eq!(from(no, now), None, "{no}");
        }
    }
}
