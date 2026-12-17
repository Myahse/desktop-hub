use crate::db::{get_setting, DbState};
use chrono::Utc;
use rusqlite::params;
use rss::Channel;
use std::io::BufReader;
use std::time::Duration;

pub fn refresh_all_feeds(db: &DbState) -> Result<usize, String> {
    if get_setting(&db.lock(), "polling_paused").unwrap_or_default() == "1" {
        return Ok(0);
    }

    let feeds: Vec<(i64, String, String)> = {
        let conn = db.lock();
        let mut stmt = conn
            .prepare("SELECT id, label, url FROM feeds WHERE active = 1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?;
        rows.filter_map(|r| r.ok()).collect()
    };

    let mut inserted = 0;
    for (feed_id, label, url) in feeds {
        match fetch_and_store(db, Some(feed_id), None, &label, &url) {
            Ok(n) => inserted += n,
            Err(e) => eprintln!("feed refresh failed for {}: {}", url, e),
        }
    }
    Ok(inserted)
}

pub fn refresh_all_topics(db: &DbState) -> Result<usize, String> {
    if get_setting(&db.lock(), "polling_paused").unwrap_or_default() == "1" {
        return Ok(0);
    }

    let topics: Vec<(i64, String, String)> = {
        let conn = db.lock();
        let mut stmt = conn
            .prepare("SELECT id, name, query FROM topics WHERE active = 1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?;
        rows.filter_map(|r| r.ok()).collect()
    };

    let mut inserted = 0;
    for (topic_id, name, query) in topics {
        let url = google_news_rss_url(&query);
        match fetch_and_store(db, None, Some(topic_id), &name, &url) {
            Ok(n) => inserted += n,
            Err(e) => eprintln!("topic refresh failed for {}: {}", query, e),
        }
    }
    Ok(inserted)
}

pub fn google_news_rss_url(query: &str) -> String {
    format!(
        "https://news.google.com/rss/search?q={}&hl=en-US&gl=US&ceid=US:en",
        urlencoding::encode(query)
    )
}

fn fetch_and_store(
    db: &DbState,
    feed_id: Option<i64>,
    topic_id: Option<i64>,
    source: &str,
    url: &str,
) -> Result<usize, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(
            "Mozilla/5.0 (compatible; DesktopHub/0.1; +https://github.com/local/desktop-hub)",
        )
        .build()
        .map_err(|e| e.to_string())?;

    let response = client.get(url).send().map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let bytes = response.bytes().map_err(|e| e.to_string())?;
    let trimmed = trim_bom(&bytes);
    if looks_like_html(trimmed) {
        return Err("feed returned HTML instead of RSS/Atom".into());
    }
    let channel = Channel::read_from(BufReader::new(trimmed)).map_err(|e| e.to_string())?;

    let now = Utc::now().to_rfc3339();
    let mut inserted = 0;
    let items: Vec<_> = channel.items().iter().cloned().collect();

    for item in items {
        let title = item.title().unwrap_or("Untitled").to_string();
        let link = match item.link() {
            Some(l) if !l.is_empty() => l.to_string(),
            _ => continue,
        };
        let description = item.description().unwrap_or("");
        let summary = {
            let s = strip_html(description);
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        };
        let published = item.pub_date().map(|s| s.to_string());
        let image_url = extract_image_url(&item);

        let changed = {
            let conn = db.lock();
            conn.execute(
                "INSERT INTO articles
                 (title, url, source, summary, image_url, published_at, feed_id, topic_id, seen, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9)
                 ON CONFLICT(url) DO UPDATE SET
                   title = excluded.title,
                   summary = COALESCE(excluded.summary, articles.summary),
                   image_url = COALESCE(excluded.image_url, articles.image_url),
                   source = COALESCE(excluded.source, articles.source),
                   published_at = COALESCE(excluded.published_at, articles.published_at),
                   feed_id = COALESCE(excluded.feed_id, articles.feed_id),
                   topic_id = COALESCE(excluded.topic_id, articles.topic_id)",
                params![
                    title,
                    link,
                    source,
                    summary,
                    image_url,
                    published,
                    feed_id,
                    topic_id,
                    now
                ],
            )
            .map_err(|e| e.to_string())?
        };
        if changed > 0 {
            inserted += 1;
        }
    }
    Ok(inserted)
}

fn trim_bom(bytes: &[u8]) -> &[u8] {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    }
}

fn looks_like_html(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_lowercase();
    let t = head.trim_start();
    t.starts_with("<!doctype html") || t.starts_with("<html")
}

fn extract_image_url(item: &rss::Item) -> Option<String> {
    if let Some(enc) = item.enclosure() {
        let url = enc.url();
        let mime = enc.mime_type();
        if mime.starts_with("image/") || looks_like_image_url(url) {
            return Some(url.to_string());
        }
    }

    // media:thumbnail / media:content
    if let Some(media) = item.extensions().get("media") {
        for key in ["thumbnail", "content"] {
            if let Some(exts) = media.get(key) {
                for ext in exts {
                    if let Some(url) = ext.attrs().get("url") {
                        if looks_like_image_url(url) || key == "thumbnail" {
                            return Some(url.clone());
                        }
                        let medium = ext.attrs().get("medium").map(|s| s.as_str()).unwrap_or("");
                        let mime = ext.attrs().get("type").map(|s| s.as_str()).unwrap_or("");
                        if medium == "image" || mime.starts_with("image/") {
                            return Some(url.clone());
                        }
                    }
                }
            }
        }
    }

    if let Some(desc) = item.description() {
        if let Some(url) = first_img_src(desc) {
            return Some(url);
        }
    }

    if let Some(content) = item.content() {
        if let Some(url) = first_img_src(content) {
            return Some(url);
        }
    }

    None
}

fn first_img_src(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let mut search_from = 0;
    while let Some(rel) = lower[search_from..].find("<img") {
        let start = search_from + rel;
        let rest = &html[start..];
        let end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..end];
        let tag_l = tag.to_lowercase();
        for attr in ["src=\"", "src='", "data-src=\"", "data-src='"] {
            if let Some(pos) = tag_l.find(attr) {
                let after = &tag[pos + attr.len()..];
                let quote = attr.chars().last().unwrap_or('"');
                if let Some(endq) = after.find(quote) {
                    let url = after[..endq].trim();
                    if looks_like_image_url(url) || url.starts_with("http") {
                        return Some(html_unescape(url));
                    }
                }
            }
        }
        search_from = start + 4;
    }
    None
}

fn looks_like_image_url(url: &str) -> bool {
    let u = url.to_lowercase();
    u.starts_with("http")
        && (u.contains(".jpg")
            || u.contains(".jpeg")
            || u.contains(".png")
            || u.contains(".webp")
            || u.contains(".gif")
            || u.contains("image")
            || u.contains("img")
            || u.contains("photo")
            || u.contains("media"))
}

fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    html_unescape(&out).trim().chars().take(400).collect()
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
