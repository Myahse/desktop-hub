//! Time-synced lyrics for the floating music player, from LRCLIB (lrclib.net), a free
//! public lyrics database. Only the track's title, artist and length are sent; the
//! player asks only while its "Live lyrics" setting is on.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    /// Where the line starts, in milliseconds from the track's start.
    pub at_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// Empty when only plain (unsynced) lyrics exist.
    pub lines: Vec<LyricLine>,
    pub instrumental: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibTrack {
    synced_lyrics: Option<String>,
    #[serde(default)]
    instrumental: bool,
}

const API: &str = "https://lrclib.net/api";
const MAX_CACHE: usize = 64;

static CACHE: Mutex<Option<HashMap<String, Option<Lyrics>>>> = Mutex::new(None);

#[tauri::command]
pub async fn get_lyrics(
    title: String,
    artist: String,
    duration_ms: Option<u64>,
) -> Result<Option<Lyrics>, String> {
    tauri::async_runtime::spawn_blocking(move || lookup(&title, &artist, duration_ms))
        .await
        .map_err(|e| e.to_string())
}

/// "[01:23.45] words" → (83450, "words"). A line may carry several stamps.
fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            let stamp = &stripped[..end];
            rest = stripped[end + 1..].trim_start();
            let Some((m, s)) = stamp.split_once(':') else { continue };
            let (Ok(m), Ok(s)) = (m.trim().parse::<u64>(), s.trim().parse::<f64>()) else {
                continue;
            };
            stamps.push(m * 60_000 + (s * 1000.0).round() as u64);
        }
        for at_ms in stamps {
            lines.push(LyricLine { at_ms, text: rest.to_string() });
        }
    }
    lines.sort_by_key(|l| l.at_ms);
    lines
}

/// Media apps often append " - Topic", "(Official Video)" and the like.
fn clean(text: &str) -> String {
    let mut out = text.to_string();
    for cut in [" (Official", " [Official", " (Lyric", " [Lyric", " (Audio", " - Topic", " (feat.", " ft."] {
        if let Some(i) = out.find(cut) {
            out.truncate(i);
        }
    }
    out.trim().to_string()
}

fn fetch(client: &reqwest::blocking::Client, url: &str, query: &[(&str, String)]) -> Option<Vec<LrclibTrack>> {
    let resp = client.get(url).query(query).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().ok()?;
    if body.trim_start().starts_with('[') {
        serde_json::from_str::<Vec<LrclibTrack>>(&body).ok()
    } else {
        serde_json::from_str::<LrclibTrack>(&body).ok().map(|t| vec![t])
    }
}

/// Looks the lyrics up (cached), blocking: call it off the UI thread.
pub fn lookup(title: &str, artist: &str, duration_ms: Option<u64>) -> Option<Lyrics> {
    let title = clean(title);
    let artist = clean(artist);
    if title.is_empty() {
        return None;
    }
    let key = format!("{}|{}", artist.to_lowercase(), title.to_lowercase());
    if let Ok(guard) = CACHE.lock() {
        if let Some(hit) = guard.as_ref().and_then(|c| c.get(&key)) {
            return hit.clone();
        }
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("desktop-hub/0.1 (taskbar lyrics)")
        .build()
        .ok()?;

    let mut query = vec![("track_name", title.clone()), ("artist_name", artist.clone())];
    if let Some(ms) = duration_ms.filter(|ms| *ms > 0) {
        query.push(("duration", (ms / 1000).to_string()));
    }
    let tracks = fetch(&client, &format!("{API}/get"), &query)
        .or_else(|| fetch(&client, &format!("{API}/search"), &query[..2]));

    let found = tracks.and_then(|tracks| {
        // Prefer a synced version; an instrumental track has no lines at all.
        let synced = tracks.iter().find(|t| t.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty()));
        match synced {
            Some(t) => Some(Lyrics {
                lines: parse_lrc(t.synced_lyrics.as_deref().unwrap_or_default()),
                instrumental: false,
            }),
            None if tracks.iter().any(|t| t.instrumental) => Some(Lyrics { lines: Vec::new(), instrumental: true }),
            None => None,
        }
    });

    if let Ok(mut guard) = CACHE.lock() {
        let cache = guard.get_or_insert_with(HashMap::new);
        if cache.len() >= MAX_CACHE {
            cache.clear();
        }
        cache.insert(key, found.clone());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{clean, parse_lrc};

    #[test]
    fn parses_stamped_lines() {
        let lines = parse_lrc("[00:12.50] Hello\n[01:02.00][01:30.25]Chorus\n[ar:Someone]\nno stamp");
        let got: Vec<_> = lines.iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(got, vec![(12_500, "Hello"), (62_000, "Chorus"), (90_250, "Chorus")]);
    }

    #[test]
    fn cleans_video_titles() {
        assert_eq!(clean("Song Name (Official Video)"), "Song Name");
        assert_eq!(clean("Artist - Topic"), "Artist");
    }
}
