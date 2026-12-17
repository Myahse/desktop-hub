use crate::db::{get_setting, set_setting, DbState};
use crate::feed_service::{google_news_rss_url, refresh_all_feeds, refresh_all_topics};
use crate::models::*;
use chrono::{Datelike, Duration, Local, NaiveDate, Utc};
use rusqlite::{params, OptionalExtension};
use tauri::State;
use walkdir::WalkDir;

fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

fn today_local() -> String {
    Local::now().date_naive().to_string()
}

/* ---------- Settings ---------- */

#[tauri::command]
pub fn get_settings(db: State<DbState>) -> Result<AppSettings, String> {
    let conn = db.lock();
    Ok(AppSettings {
        news_refresh_minutes: get_setting(&conn, "news_refresh_minutes")?
            .parse()
            .unwrap_or(15),
        topic_refresh_minutes: get_setting(&conn, "topic_refresh_minutes")?
            .parse()
            .unwrap_or(25),
        music_folder: get_setting(&conn, "music_folder")?,
        last_music_track: get_setting(&conn, "last_music_track")?,
        brief_dismissed_day: get_setting(&conn, "brief_dismissed_day")?,
        polling_paused: get_setting(&conn, "polling_paused")? == "1",
        always_on_top: get_setting(&conn, "always_on_top")? != "0",
    })
}

#[tauri::command]
pub fn set_setting_value(db: State<DbState>, key: String, value: String) -> Result<(), String> {
    set_setting(&db.lock(), &key, &value)
}

#[tauri::command]
pub fn set_polling_paused(db: State<DbState>, paused: bool) -> Result<(), String> {
    crate::scheduler::POLLING_PAUSED.store(paused, std::sync::atomic::Ordering::Relaxed);
    set_setting(&db.lock(), "polling_paused", if paused { "1" } else { "0" })
}

/* ---------- Notes ---------- */

#[tauri::command]
pub fn list_notes(db: State<DbState>) -> Result<Vec<Note>, String> {
    let conn = db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT id, title, body, pinned, checklist_json, updated_at, created_at
             FROM notes ORDER BY pinned DESC, updated_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Note {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                pinned: r.get::<_, i64>(3)? == 1,
                checklist_json: r.get(4)?,
                updated_at: r.get(5)?,
                created_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub fn upsert_note(
    db: State<DbState>,
    id: Option<i64>,
    title: String,
    body: String,
    pinned: bool,
    checklist_json: String,
) -> Result<Note, String> {
    let conn = db.lock();
    let now = now_rfc3339();
    let note_id = if let Some(existing) = id {
        conn.execute(
            "UPDATE notes SET title=?1, body=?2, pinned=?3, checklist_json=?4, updated_at=?5 WHERE id=?6",
            params![title, body, pinned as i64, checklist_json, now, existing],
        )
        .map_err(|e| e.to_string())?;
        existing
    } else {
        conn.execute(
            "INSERT INTO notes (title, body, pinned, checklist_json, updated_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![title, body, pinned as i64, checklist_json, now],
        )
        .map_err(|e| e.to_string())?;
        conn.last_insert_rowid()
    };

    conn.query_row(
        "SELECT id, title, body, pinned, checklist_json, updated_at, created_at FROM notes WHERE id=?1",
        params![note_id],
        |r| {
            Ok(Note {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                pinned: r.get::<_, i64>(3)? == 1,
                checklist_json: r.get(4)?,
                updated_at: r.get(5)?,
                created_at: r.get(6)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_note(db: State<DbState>, id: i64) -> Result<(), String> {
    db.lock()
        .execute("DELETE FROM notes WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/* ---------- Events ---------- */

fn map_event(r: &rusqlite::Row<'_>) -> rusqlite::Result<EventItem> {
    Ok(EventItem {
        id: r.get(0)?,
        event_type: r.get(1)?,
        title: r.get(2)?,
        occurs_on: r.get(3)?,
        annual: r.get::<_, i64>(4)? == 1,
        notify_minutes_before: r.get(5)?,
        done: r.get::<_, i64>(6)? == 1,
        last_notified_on: r.get(7)?,
        created_at: r.get(8)?,
    })
}

#[tauri::command]
pub fn list_events(db: State<DbState>) -> Result<Vec<EventItem>, String> {
    let conn = db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT id, event_type, title, occurs_on, annual, notify_minutes_before, done, last_notified_on, created_at
             FROM events ORDER BY occurs_on ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], map_event)
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub fn upsert_event(
    db: State<DbState>,
    id: Option<i64>,
    event_type: String,
    title: String,
    occurs_on: String,
    annual: bool,
    notify_minutes_before: i64,
    done: bool,
) -> Result<EventItem, String> {
    let conn = db.lock();
    let now = now_rfc3339();
    let event_id = if let Some(existing) = id {
        conn.execute(
            "UPDATE events SET event_type=?1, title=?2, occurs_on=?3, annual=?4,
             notify_minutes_before=?5, done=?6 WHERE id=?7",
            params![
                event_type,
                title,
                occurs_on,
                annual as i64,
                notify_minutes_before,
                done as i64,
                existing
            ],
        )
        .map_err(|e| e.to_string())?;
        existing
    } else {
        conn.execute(
            "INSERT INTO events (event_type, title, occurs_on, annual, notify_minutes_before, done, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                event_type,
                title,
                occurs_on,
                annual as i64,
                notify_minutes_before,
                done as i64,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        conn.last_insert_rowid()
    };

    conn.query_row(
        "SELECT id, event_type, title, occurs_on, annual, notify_minutes_before, done, last_notified_on, created_at
         FROM events WHERE id=?1",
        params![event_id],
        map_event,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_event(db: State<DbState>, id: i64) -> Result<(), String> {
    db.lock()
        .execute("DELETE FROM events WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/* ---------- Feeds / Articles / Topics ---------- */

#[tauri::command]
pub fn list_feeds(db: State<DbState>) -> Result<Vec<Feed>, String> {
    let conn = db.lock();
    let mut stmt = conn
        .prepare("SELECT id, label, url, active FROM feeds ORDER BY id ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Feed {
                id: r.get(0)?,
                label: r.get(1)?,
                url: r.get(2)?,
                active: r.get::<_, i64>(3)? == 1,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub fn add_feed(db: State<DbState>, label: String, url: String) -> Result<Feed, String> {
    let conn = db.lock();
    conn.execute(
        "INSERT INTO feeds (label, url, active) VALUES (?1, ?2, 1)",
        params![label, url],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    Ok(Feed {
        id,
        label,
        url,
        active: true,
    })
}

#[tauri::command]
pub fn delete_feed(db: State<DbState>, id: i64) -> Result<(), String> {
    db.lock()
        .execute("DELETE FROM feeds WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn map_article(r: &rusqlite::Row<'_>) -> rusqlite::Result<Article> {
    Ok(Article {
        id: r.get(0)?,
        title: r.get(1)?,
        url: r.get(2)?,
        source: r.get(3)?,
        summary: r.get(4)?,
        image_url: r.get(5)?,
        published_at: r.get(6)?,
        feed_id: r.get(7)?,
        topic_id: r.get(8)?,
        seen: r.get::<_, i64>(9)? == 1,
        fetched_at: r.get(10)?,
    })
}

#[tauri::command]
pub fn list_articles(
    db: State<DbState>,
    topic_only: bool,
    limit: Option<i64>,
) -> Result<Vec<Article>, String> {
    let conn = db.lock();
    let lim = limit.unwrap_or(80);
    let sql = if topic_only {
        "SELECT id, title, url, source, summary, image_url, published_at, feed_id, topic_id, seen, fetched_at
         FROM articles WHERE topic_id IS NOT NULL
         ORDER BY fetched_at DESC LIMIT ?1"
    } else {
        "SELECT id, title, url, source, summary, image_url, published_at, feed_id, topic_id, seen, fetched_at
         FROM articles WHERE feed_id IS NOT NULL
         ORDER BY fetched_at DESC LIMIT ?1"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![lim], map_article)
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub fn mark_article_seen(db: State<DbState>, id: i64, seen: bool) -> Result<(), String> {
    db.lock()
        .execute(
            "UPDATE articles SET seen=?1 WHERE id=?2",
            params![seen as i64, id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_topics(db: State<DbState>) -> Result<Vec<Topic>, String> {
    let conn = db.lock();
    let mut stmt = conn
        .prepare("SELECT id, name, query, active, created_at FROM topics ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Topic {
                id: r.get(0)?,
                name: r.get(1)?,
                query: r.get(2)?,
                active: r.get::<_, i64>(3)? == 1,
                created_at: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub fn add_topic(db: State<DbState>, name: String, query: String) -> Result<Topic, String> {
    let conn = db.lock();
    let now = now_rfc3339();
    let q = if query.trim().is_empty() {
        name.clone()
    } else {
        query
    };
    conn.execute(
        "INSERT INTO topics (name, query, active, created_at) VALUES (?1, ?2, 1, ?3)",
        params![&name, &q, &now],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    Ok(Topic {
        id,
        name,
        query: q,
        active: true,
        created_at: now,
    })
}

#[tauri::command]
pub fn delete_topic(db: State<DbState>, id: i64) -> Result<(), String> {
    let conn = db.lock();
    conn.execute("DELETE FROM articles WHERE topic_id=?1", params![id])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM topics WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn set_topic_active(db: State<DbState>, id: i64, active: bool) -> Result<(), String> {
    db.lock()
        .execute(
            "UPDATE topics SET active=?1 WHERE id=?2",
            params![active as i64, id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn refresh_news(db: State<DbState>) -> Result<usize, String> {
    refresh_all_feeds(&db)
}

#[tauri::command]
pub fn refresh_topics(db: State<DbState>) -> Result<usize, String> {
    refresh_all_topics(&db)
}

#[tauri::command]
pub fn topic_rss_preview(query: String) -> String {
    google_news_rss_url(&query)
}

/* ---------- Morning Brief ---------- */

fn next_occurrence(occurs_on: &str, annual: bool, from: NaiveDate) -> Option<NaiveDate> {
    let base = NaiveDate::parse_from_str(occurs_on, "%Y-%m-%d").ok()?;
    if !annual {
        return Some(base);
    }
    let mut candidate = NaiveDate::from_ymd_opt(from.year(), base.month(), base.day())?;
    if candidate < from {
        candidate = NaiveDate::from_ymd_opt(from.year() + 1, base.month(), base.day())?;
    }
    Some(candidate)
}

#[tauri::command]
pub fn get_morning_brief(db: State<DbState>) -> Result<MorningBrief, String> {
    let today = today_local();
    let today_date = NaiveDate::parse_from_str(&today, "%Y-%m-%d").map_err(|e| e.to_string())?;
    let week_end = today_date + Duration::days(7);
    let conn = db.lock();
    let dismissed = get_setting(&conn, "brief_dismissed_day")? == today;

    let mut stmt = conn
        .prepare(
            "SELECT id, event_type, title, occurs_on, annual, notify_minutes_before, done, last_notified_on, created_at
             FROM events WHERE done = 0",
        )
        .map_err(|e| e.to_string())?;
    let all: Vec<EventItem> = stmt
        .query_map([], map_event)
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let mut events_today = Vec::new();
    let mut upcoming_events = Vec::new();
    for mut ev in all {
        if let Some(next) = next_occurrence(&ev.occurs_on, ev.annual, today_date) {
            let next_s = next.to_string();
            if next == today_date {
                ev.occurs_on = next_s;
                events_today.push(ev);
            } else if next > today_date && next <= week_end {
                ev.occurs_on = next_s;
                upcoming_events.push(ev);
            }
        }
    }
    upcoming_events.sort_by(|a, b| a.occurs_on.cmp(&b.occurs_on));

    let overnight_cutoff = (Utc::now() - Duration::hours(18)).to_rfc3339();
    let mut astmt = conn
        .prepare(
            "SELECT id, title, url, source, summary, image_url, published_at, feed_id, topic_id, seen, fetched_at
             FROM articles
             WHERE topic_id IS NOT NULL AND fetched_at >= ?1
             ORDER BY fetched_at DESC LIMIT 12",
        )
        .map_err(|e| e.to_string())?;
    let overnight_articles = astmt
        .query_map(params![overnight_cutoff], map_article)
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let mut nstmt = conn
        .prepare(
            "SELECT id, title, body, pinned, checklist_json, updated_at, created_at
             FROM notes WHERE pinned = 1 ORDER BY updated_at DESC LIMIT 8",
        )
        .map_err(|e| e.to_string())?;
    let pinned_notes = nstmt
        .query_map([], |r| {
            Ok(Note {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                pinned: r.get::<_, i64>(3)? == 1,
                checklist_json: r.get(4)?,
                updated_at: r.get(5)?,
                created_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(MorningBrief {
        date: today,
        dismissed,
        events_today,
        upcoming_events,
        overnight_articles,
        pinned_notes,
    })
}

#[tauri::command]
pub fn dismiss_morning_brief(db: State<DbState>) -> Result<(), String> {
    set_setting(&db.lock(), "brief_dismissed_day", &today_local())
}

#[tauri::command]
pub fn should_show_brief_first(db: State<DbState>) -> Result<bool, String> {
    let today = today_local();
    let dismissed = get_setting(&db.lock(), "brief_dismissed_day")?;
    Ok(dismissed != today)
}

/* ---------- Music ---------- */

#[tauri::command]
pub fn set_music_folder(db: State<DbState>, folder: String) -> Result<(), String> {
    set_setting(&db.lock(), "music_folder", &folder)
}

#[tauri::command]
pub fn list_music_tracks(db: State<DbState>) -> Result<Vec<MusicTrack>, String> {
    let folder = get_setting(&db.lock(), "music_folder")?;
    if folder.trim().is_empty() {
        return Ok(vec![]);
    }
    let exts = ["mp3", "wav", "flac", "ogg", "m4a", "aac"];
    let mut tracks = Vec::new();
    for entry in WalkDir::new(&folder).max_depth(4).into_iter().flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !exts.contains(&ext.as_str()) {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Track")
            .to_string();
        tracks.push(MusicTrack {
            name,
            path: path.to_string_lossy().to_string(),
        });
        if tracks.len() >= 500 {
            break;
        }
    }
    tracks.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(tracks)
}

#[tauri::command]
pub fn set_last_music_track(db: State<DbState>, path: String) -> Result<(), String> {
    set_setting(&db.lock(), "last_music_track", &path)
}

/* ---------- Reminder scan helper used by scheduler ---------- */

pub fn due_notifications(db: &DbState) -> Result<Vec<(i64, String, String)>, String> {
    let today = today_local();
    let today_date = NaiveDate::parse_from_str(&today, "%Y-%m-%d").map_err(|e| e.to_string())?;
    let now = Local::now();
    let conn = db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT id, event_type, title, occurs_on, annual, notify_minutes_before, last_notified_on
             FROM events WHERE done = 0",
        )
        .map_err(|e| e.to_string())?;

    let mut due = Vec::new();
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? == 1,
                r.get::<_, i64>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows.flatten() {
        let (id, event_type, title, occurs_on, annual, notify_before, last_notified) = row;
        if last_notified.as_deref() == Some(&today) {
            continue;
        }
        let Some(next) = next_occurrence(&occurs_on, annual, today_date) else {
            continue;
        };
        let notify_day = next
            .checked_sub_signed(Duration::minutes(notify_before.max(0)))
            .unwrap_or(next);
        // Fire on the notify day (morning-of style): once local date reaches notify_day and event day is today or later
        if now.date_naive() >= notify_day && now.date_naive() <= next {
            let label = match event_type.as_str() {
                "birthday" => format!("Birthday: {title}"),
                "reminder" => format!("Reminder: {title}"),
                _ => format!("Event: {title}"),
            };
            let body = if next == today_date {
                "Happening today".to_string()
            } else {
                format!("Coming up on {next}")
            };
            due.push((id, label, body));
        }
    }
    Ok(due)
}

pub fn mark_notified(db: &DbState, id: i64) -> Result<(), String> {
    db.lock()
        .execute(
            "UPDATE events SET last_notified_on=?1 WHERE id=?2",
            params![today_local(), id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_setting_cmd(db: State<DbState>, key: String) -> Result<Option<String>, String> {
    let conn = db.lock();
    conn.query_row(
        "SELECT value FROM settings WHERE key=?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}
