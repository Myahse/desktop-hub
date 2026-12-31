//! What Momo asks Desktop Hub to do for you, because the Hub knows how: Wi-Fi and Bluetooth,
//! earbuds, your games, a song or a playlist, an app you usually open. One message
//! ({"do":"play","id":7,...}) and one answer ({"event":"did","id":7,"on":true,"text":"..."}).
//! Only Momo's own connection (this computer) gets here, and only after you asked him.

use serde_json::{json, Value};
use tauri::AppHandle;

/// What came of it: a word for how, and the name of the thing.
type Did = Result<(&'static str, String), (&'static str, String)>;

pub fn handle(app: &AppHandle, v: &Value) {
    let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let on = v["on"] == true;
    let did = match v["do"].as_str().unwrap_or("") {
        "radio" => radio(&s("what"), on),
        "earbuds" => earbuds(&s("name"), on),
        "play" => play(app, &s("name"), v["game"] == true, v["list"] == true),
        "open" => open(app, &s("name")),
        "code" => {
            crate::native_hub::open_code(app);
            Ok(("code", String::new()))
        }
        // he plays with this desktop icon, or has put it back
        "icon" => {
            crate::native_desk::lend(&s("name"), on);
            Ok(("icon", String::new()))
        }
        // the same with one of the taskbar's, and its picture
        "bar_icon" => {
            crate::native_bar::lend(&s("name"), on);
            Ok(("icon", String::new()))
        }
        // the hidden taskbar comes out while they play on it
        "bar_stay" => {
            crate::native_bar::stay(on);
            Ok(("bar", String::new()))
        }
        "bar_picture" => crate::native_bar::picture(&s("name")).map(|p| ("picture", p)).ok_or(("nothing", String::new())),
        // he pushes something of ours: it gives way and swings back
        "nudge" => {
            let by = |k: &str| (v[k].as_f64().unwrap_or(0.0) as f32).clamp(-1.0, 1.0);
            let (what, push) = (s("what"), (by("x"), by("y")));
            match what.as_str() {
                "widget" | "icon" => crate::native_desk::nudge(&what, &s("name"), push),
                _ => crate::native_bar::nudge(&what, &s("name"), push.1),
            }
            Ok(("nudge", String::new()))
        }
        "tell" => tell(app, &s("what"), &s("name")),
        _ => Err(("unknown", String::new())),
    };
    let (ok, (how, text)) = match did {
        Ok(d) => (true, d),
        Err(d) => (false, d),
    };
    crate::momo_link::send_json(json!({ "event": "did", "id": v["id"], "on": ok, "how": how, "text": text }));
}

/// What the Hub sees: the song that plays, or the weather (here, or in that town).
fn tell(app: &AppHandle, what: &str, town: &str) -> Did {
    let found = match what {
        "song" => crate::system_control::media_cached(std::time::Duration::from_secs(2)).filter(|m| m.playing && !m.title.is_empty()).map(|m| match m.artist.filter(|a| !a.is_empty()) {
            Some(a) => format!("{} \u{2014} {a}", m.title),
            None => m.title,
        }),
        "weather" => crate::native_bar::live::weather_line(app, town),
        _ => None,
    };
    found.map(|t| ("tell", t)).ok_or(("nothing", String::new()))
}

fn radio(what: &str, on: bool) -> Did {
    let what = match what {
        "wifi" => "wifi",
        "bluetooth" => "bluetooth",
        "airplane" => "airplane",
        "hotspot" => "hotspot",
        _ => return Err(("unknown", String::new())),
    };
    // (the radios at once; only the hotspot takes the longer way)
    let did = match what {
        "hotspot" => crate::network::apply_connectivity_toggle(what, on).map(|_| ()),
        _ => crate::notch_panel::switch_radio(what, on),
    };
    match did {
        Ok(_) => Ok((what, String::new())),
        Err(_) => Err((what, String::new())),
    }
}

/// Small letters and digits, one space between words.
fn plain(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            '\'' | '’' | '™' | '®' => '\u{0}',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .filter(|c| *c != '\u{0}')
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How well what you said names this: 0 not at all, 100 exactly.
fn like(said: &str, name: &str) -> u32 {
    let clean = |s: &str| plain(s).split(' ').filter(|w| !matches!(*w, "the" | "a" | "le" | "la" | "les" | "my" | "mon" | "mes")).map(String::from).collect::<Vec<_>>();
    let (a, b) = (clean(said), clean(name));
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    if a.concat() == b.concat() {
        return 100;
    }
    let short: String = b.iter().filter_map(|w| w.chars().next()).collect();
    if a.len() == 1 && a[0].len() >= 3 && a[0] == short {
        return 85;
    }
    if b.starts_with(&a) {
        return 80;
    }
    if a.iter().all(|w| b.contains(w)) { 65 } else { 0 }
}

fn earbuds(said: &str, on: bool) -> Did {
    let all: Vec<_> = crate::audio_out::outputs().into_iter().filter(|o| o.bluetooth).collect();
    let named = all.iter().map(|o| (like(said, &o.name), o)).filter(|x| x.0 >= 65).max_by_key(|x| x.0).map(|x| x.1);
    // "my earbuds": the ones there are
    let kind = |w: &str| plain(said).split(' ').any(|s| s.starts_with(w));
    let any = ["earbud", "headphone", "headset", "earphone", "buds", "speaker", "casque", "ecouteur", "enceinte", "airpods"].iter().any(|w| kind(w));
    let few: Vec<_> = all.iter().filter(|o| o.active != on).collect();
    let one = named.or_else(|| match (any, few.as_slice()) {
        (true, [one]) => Some(*one),
        (true, []) => all.first(),
        _ => None,
    });
    let Some(o) = one else {
        let names: Vec<&str> = all.iter().map(|o| o.name.as_str()).collect();
        return Err((if all.is_empty() { "none" } else { "which" }, names.join(", ")));
    };
    let ok = match (on, o.active) {
        (true, true) => crate::audio_out::set_default(&o.id),
        (true, false) => crate::audio_out::bt_connect(&o.id, true),
        (false, true) => crate::audio_out::bt_connect(&o.id, false),
        (false, false) => true,
    };
    if ok { Ok(("earbuds", o.name.clone())) } else { Err(("silent", o.name.clone())) }
}

/// The installed game those words name, if they do. `sure`: you said it is a game.
fn game<'a>(said: &str, all: &'a [crate::gamer::Game], sure: bool) -> Option<&'a crate::gamer::Game> {
    let least = if sure { 65 } else { 85 };
    all.iter().map(|g| (like(said, &g.name), g)).filter(|x| x.0 >= least).max_by_key(|(n, g)| (*n, std::cmp::Reverse(g.name.len()))).map(|x| x.1)
}

fn play(app: &AppHandle, said: &str, is_game: bool, is_list: bool) -> Did {
    if said.is_empty() {
        return Err(("unknown", String::new()));
    }
    if !is_list {
        let all = crate::gamer::library();
        if let Some(g) = game(said, &all, is_game) {
            if g.ready == crate::gamer::Ready::Missing {
                return Err(("not_here", g.name.clone()));
            }
            crate::gamer::launch(app, g);
            return Ok(("game", g.name.clone()));
        }
        if is_game {
            return Err(("no_game", said.into()));
        }
    }
    if !crate::spotify_here::installed() {
        return Err(("no_spotify", said.into()));
    }
    let other = crate::system_control::media_cached(std::time::Duration::from_secs(2)).filter(|m| m.playing).and_then(|m| m.app).filter(|a| !a.to_lowercase().contains("spotify"));
    let done = if is_list {
        crate::spotify_here::play_list(said).map(|n| ("list", n))
    } else {
        // (the catalogue tells whose song it is, or an artist's best known one)
        let Some(c) = crate::song_search::songs(said).into_iter().next() else { return Err(("no_song", said.into())) };
        crate::spotify_here::play_song(&c.title, &c.artist).map(|_| ("song", format!("{} \u{2014} {}", c.title, c.artist)))
    };
    crate::system_control::media_forget();
    match done {
        Ok(d) => {
            // one at a time
            if let Some(o) = other {
                let _ = crate::media_native::transport_for(&o, "pause");
            }
            Ok(d)
        }
        Err(_) => Err(("no_song", said.into())),
    }
}

/// An app you opened before, by its name.
fn open(app: &AppHandle, name: &str) -> Did {
    match crate::recent::apps(app).into_iter().find(|(a, _)| a.name == name) {
        Some((a, _)) => {
            crate::recent::open(app, &a);
            Ok(("open", a.name))
        }
        None => Err(("unknown", name.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_you_mean() {
        assert_eq!(like("the witcher 3", "The Witcher® 3: Wild Hunt"), 80);
        assert_eq!(like("rocket league", "Rocket League"), 100);
        assert_eq!(like("rdr", "Red Dead Redemption"), 85);
        assert_eq!(like("ma chanson", "Rocket League"), 0);
        assert_eq!(like("airpods", "Sam's AirPods Pro"), 65);
        assert_eq!(like("baldurs gate 3", "Baldur's Gate 3"), 100);
    }
}
