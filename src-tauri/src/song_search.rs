//! Finds songs, albums and their covers in Apple's public music catalogue (no account, no
//! key). Only what is looked for is sent: the words typed, or a song's title and artist.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cover {
    pub title: String,
    pub artist: String,
    pub album: bool,
    /// The picture's address (300 pixels).
    pub art: String,
}

/// Text as it goes in an address.
pub fn enc(s: &str) -> String {
    s.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn ask(term: &str, entity: &str, by: Option<&str>, limit: usize) -> Option<Value> {
    static CLIENT: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    let client = CLIENT.get_or_init(|| reqwest::blocking::Client::builder().timeout(Duration::from_secs(8)).build().ok()).as_ref()?;
    let by = by.map(|a| format!("&attribute={a}")).unwrap_or_default();
    let url = format!("https://itunes.apple.com/search?media=music&entity={entity}&limit={limit}&term={}{by}", enc(term));
    let res = client.get(url).send().ok()?;
    res.status().is_success().then(|| res.text().ok()).flatten().and_then(|t| serde_json::from_str(&t).ok())
}

/// The covers in an answer, each title once.
fn covers(v: &Value, album: bool) -> Vec<Cover> {
    let mut out: Vec<Cover> = Vec::new();
    for r in v.get("results").and_then(|r| r.as_array()).into_iter().flatten() {
        let get = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let title = get(if album { "collectionName" } else { "trackName" });
        let art = get("artworkUrl100").replace("100x100", "300x300");
        let c = Cover { title, artist: get("artistName"), album, art };
        let same = |o: &Cover| o.title.eq_ignore_ascii_case(&c.title) && o.artist.eq_ignore_ascii_case(&c.artist);
        if !c.title.is_empty() && !c.art.is_empty() && !out.iter().any(same) {
            out.push(c);
        }
    }
    out
}

/// Songs for what was typed.
pub fn songs(words: &str) -> Vec<Cover> {
    ask(words, "song", None, 25).map(|v| covers(&v, false)).unwrap_or_default().into_iter().take(12).collect()
}

/// The first artist of "A, B & C feat. D".
pub fn first_artist(artist: &str) -> &str {
    [",", " & ", " feat", " ft.", " x ", ";"].iter().filter_map(|s| artist.find(s)).min().map_or(artist, |i| &artist[..i]).trim()
}

/// An artist's albums.
pub fn albums(artist: &str) -> Vec<Cover> {
    let who = first_artist(artist).to_lowercase();
    if who.is_empty() {
        return Vec::new();
    }
    let all = ask(&who, "album", Some("artistTerm"), 40).map(|v| covers(&v, true)).unwrap_or_default();
    all.into_iter().filter(|c| c.artist.to_lowercase().contains(&who)).take(12).collect()
}

/// A song's cover, remembered while the app runs (None is remembered too).
pub fn cover_of(title: &str, artist: &str) -> Option<String> {
    static SEEN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
    let key = format!("{title}\u{1}{artist}").to_lowercase();
    if let Some(found) = SEEN.lock().ok()?.get_or_insert_default().get(&key) {
        return found.clone();
    }
    let v = ask(&format!("{title} {}", first_artist(artist)), "song", None, 1)?;
    let art = covers(&v, false).into_iter().next().map(|c| c.art);
    SEEN.lock().ok()?.get_or_insert_default().insert(key, art.clone());
    art
}

/// The 30-second sample Apple gives of a song (or of an album's first one): (address, title, artist).
pub fn sample(title: &str, artist: &str) -> Option<(String, String, String)> {
    let v = ask(&format!("{title} {}", first_artist(artist)), "song", None, 10)?;
    pick_sample(&v, artist)
}

/// The first one by that artist: better nothing than somebody else's song.
fn pick_sample(v: &Value, artist: &str) -> Option<(String, String, String)> {
    let who = first_artist(artist).to_lowercase();
    v.get("results")?.as_array()?.iter().find_map(|r| {
        let get = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let (url, by) = (get("previewUrl"), get("artistName"));
        (url.starts_with("https://") && by.to_lowercase().contains(&who)).then(|| (url, get("trackName"), by))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_by_the_same_artist() {
        let v = serde_json::json!({"results": [
            {"trackName": "Demo", "artistName": "Someone", "previewUrl": "https://x/1.m4a"},
            {"trackName": "Demo", "artistName": "The Band", "previewUrl": "https://x/2.m4a"}
        ]});
        assert_eq!(pick_sample(&v, "Band feat. X").unwrap().0, "https://x/2.m4a");
        assert!(pick_sample(&v, "Nobody").is_none());
    }

    /// Asks Apple and plays without a sound: `cargo test plays_a_sample -- --ignored`.
    #[test]
    #[ignore]
    fn plays_a_sample() {
        let (url, title, artist) = sample("Jingle Bells", "Frank Sinatra").expect("a sample");
        crate::local_music::play_sample_silently(&url, &title, &artist).expect("it plays");
    }

    #[test]
    fn reads_covers_once_each() {
        let v = serde_json::json!({"results": [
            {"trackName": "Demo", "artistName": "Band", "artworkUrl100": "https://x/100x100bb.jpg"},
            {"trackName": "demo", "artistName": "band", "artworkUrl100": "https://x/other.jpg"},
            {"trackName": "", "artistName": "Band", "artworkUrl100": "https://x/a.jpg"}
        ]});
        let c = covers(&v, false);
        assert_eq!((c.len(), c[0].art.as_str()), (1, "https://x/300x300bb.jpg"));
        assert_eq!((first_artist("A, B & C"), first_artist("Solo feat. D"), first_artist("One")), ("A", "Solo", "One"));
        assert_eq!(enc(" a&é "), "a%26%C3%A9");
    }
}
