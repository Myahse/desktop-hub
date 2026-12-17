use crate::connections::YoutubeVideo;
use crate::db::DbState;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YoutubeChannel {
    pub id: i64,
    pub label: String,
    pub source_url: String,
    pub rss_url: String,
}

#[tauri::command]
pub fn list_youtube_channels(db: State<DbState>) -> Result<Vec<YoutubeChannel>, String> {
    list_channels(&db)
}

#[tauri::command]
pub async fn add_youtube_channel(
    db: State<'_, DbState>,
    url: String,
) -> Result<YoutubeChannel, String> {
    let input = url.trim().to_string();
    if input.is_empty() {
        return Err("Paste a YouTube channel link, like youtube.com/@name".into());
    }
    let resolved = tauri::async_runtime::spawn_blocking(move || resolve_channel(&input))
        .await
        .map_err(|e| e.to_string())??;
    db.lock()
        .execute(
            "INSERT INTO youtube_channels (label, source_url, rss_url) VALUES (?1, ?2, ?3)",
            params![resolved.label, resolved.source_url, resolved.rss_url],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "That channel is already added".into()
            } else {
                e.to_string()
            }
        })?;
    list_channels(&db)?
        .into_iter()
        .find(|c| c.rss_url == resolved.rss_url)
        .ok_or_else(|| "Saved but could not reload the channel".into())
}

#[tauri::command]
pub fn delete_youtube_channel(db: State<DbState>, id: i64) -> Result<(), String> {
    db.lock()
        .execute("DELETE FROM youtube_channels WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

struct ResolvedChannel {
    label: String,
    source_url: String,
    rss_url: String,
}

pub fn fetch_rss_videos(db: &DbState, limit: i64) -> Result<Vec<YoutubeVideo>, String> {
    let channels = list_channels(db)?;
    if channels.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for ch in channels {
        match fetch_channel_videos(&ch) {
            Ok(mut items) => out.append(&mut items),
            Err(e) => eprintln!("YouTube RSS failed for {}: {e}", ch.rss_url),
        }
    }
    out.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    out.truncate(limit.clamp(1, 30) as usize);
    Ok(out)
}

fn list_channels(db: &DbState) -> Result<Vec<YoutubeChannel>, String> {
    let conn = db.lock();
    let mut stmt = conn
        .prepare("SELECT id, label, source_url, rss_url FROM youtube_channels ORDER BY id DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(YoutubeChannel {
                id: r.get(0)?,
                label: r.get(1)?,
                source_url: r.get(2)?,
                rss_url: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

fn http_get(url: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::limited(8))
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .build()
        .map_err(|e| e.to_string())?;
    let res = client.get(url).send().map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("YouTube returned HTTP {}", res.status()));
    }
    res.text().map_err(|e| e.to_string())
}

fn resolve_channel(input: &str) -> Result<ResolvedChannel, String> {
    let trimmed = input.trim();
    let channel_id = extract_uc_id(trimmed)
        .map(|s| s.to_string())
        .or_else(|| query_param(trimmed, "channel_id"));
    let source_url = if trimmed.starts_with("http") {
        trimmed.to_string()
    } else if trimmed.starts_with('@') {
        format!("https://www.youtube.com/{trimmed}")
    } else if extract_uc_id(trimmed).is_some() {
        format!("https://www.youtube.com/channel/{trimmed}")
    } else {
        format!("https://www.youtube.com/@{}", trimmed.trim_start_matches('@'))
    };

    let id = if let Some(id) = channel_id {
        id
    } else {
        let html = http_get(&source_url)?;
        extract_uc_id(&html)
            .map(|s| s.to_string())
            .or_else(|| query_param(&html, "channel_id"))
            .ok_or_else(|| {
                "Could not find that channel. Open it in the browser and paste the address bar (youtube.com/@name). Google Cloud is not used."
                    .to_string()
            })?
            .to_string()
    };

    let rss_url = format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}");
    let xml = http_get(&rss_url)?;
    let label = xml_tag(&xml, "title")
        .map(decode_xml)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "YouTube channel".into());
    Ok(ResolvedChannel {
        label,
        source_url,
        rss_url,
    })
}

fn fetch_channel_videos(ch: &YoutubeChannel) -> Result<Vec<YoutubeVideo>, String> {
    let xml = http_get(&ch.rss_url)?;
    Ok(parse_atom(&xml, &ch.label))
}

fn parse_atom(xml: &str, channel_fallback: &str) -> Vec<YoutubeVideo> {
    let mut out = Vec::new();
    for chunk in xml.split("<entry").skip(1) {
        let entry = chunk.split("</entry>").next().unwrap_or(chunk);
        let id = xml_tag(entry, "yt:videoId")
            .or_else(|| {
                query_param(entry, "v").filter(|v| v.len() >= 8)
            })
            .or_else(|| {
                xml_tag(entry, "id").and_then(|s| s.strip_prefix("yt:video:").map(|v| v.to_string()))
            });
        let Some(id) = id.filter(|s| !s.is_empty()) else {
            continue;
        };
        let title = xml_tag(entry, "title")
            .map(decode_xml)
            .unwrap_or_else(|| "Untitled".into());
        let channel = xml_tag(entry, "name")
            .map(decode_xml)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| channel_fallback.to_string());
        let published_at = xml_tag(entry, "published");
        out.push(YoutubeVideo {
            id: id.clone(),
            title,
            channel,
            thumbnail: Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            published_at,
            url: format!("https://www.youtube.com/watch?v={id}"),
        });
    }
    out
}

fn extract_uc_id(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    if trimmed.starts_with("UC")
        && trimmed.len() >= 24
        && trimmed[..24]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(&trimmed[..24]);
    }
    for prefix in [
        "feeds/videos.xml?channel_id=",
        "\"channelId\":\"",
        "\"browseId\":\"",
        "/channel/",
        "channel_id=",
    ] {
        if let Some(pos) = text.find(prefix) {
            let rest = text.get(pos + prefix.len()..)?;
            if rest.starts_with("UC") {
                let id = rest.get(..24)?;
                if id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Some(id);
                }
            }
        }
    }
    None
}

fn query_param(text: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let start = text.find(&needle)? + needle.len();
    let rest = text.get(start..)?;
    let end = rest
        .find(|c: char| c == '&' || c == '"' || c == '\'' || c == '<' || c == ' ' || c == '?' || c == '\\')
        .unwrap_or(rest.len().min(64));
    let value = rest.get(..end)?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_youtube_atom_entry() {
        let xml = r#"<?xml version="1.0"?>
<feed>
  <entry>
    <yt:videoId>abcdefghijk</yt:videoId>
    <title>Hello</title>
    <name>A Channel</name>
    <published>2026-09-17T12:00:00+00:00</published>
  </entry>
</feed>"#;
        let videos = parse_atom(xml, "Fallback");
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].id, "abcdefghijk");
        assert_eq!(videos[0].title, "Hello");
        assert_eq!(videos[0].channel, "A Channel");
    }
}

fn xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after = xml.get(start + open.len()..)?;
    let inner_start = after.find('>')? + 1;
    let close = format!("</{tag}>");
    let inner = after.get(inner_start..)?;
    let end = inner.find(&close)?;
    Some(inner.get(..end)?.trim().to_string())
}

fn decode_xml(value: String) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}
