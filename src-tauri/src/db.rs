use parking_lot::Mutex;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Arc;

pub type DbState = Arc<Mutex<Connection>>;

pub fn open_db(app_data_dir: PathBuf) -> Result<DbState, String> {
    std::fs::create_dir_all(&app_data_dir).map_err(|e| e.to_string())?;
    let db_path = app_data_dir.join("hub.db");
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 5000;
         PRAGMA synchronous = NORMAL;",
    )
    .map_err(|e| e.to_string())?;
    migrate(&conn)?;
    seed_defaults(&conn)?;
    heal_feeds(&conn)?;
    Ok(Arc::new(Mutex::new(conn)))
}

fn migrate(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS feeds (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            label TEXT NOT NULL,
            url TEXT NOT NULL UNIQUE,
            active INTEGER NOT NULL DEFAULT 1
        );

        CREATE TABLE IF NOT EXISTS topics (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            query TEXT NOT NULL,
            active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS articles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            url TEXT NOT NULL UNIQUE,
            source TEXT,
            summary TEXT,
            image_url TEXT,
            published_at TEXT,
            feed_id INTEGER,
            topic_id INTEGER,
            seen INTEGER NOT NULL DEFAULT 0,
            fetched_at TEXT NOT NULL,
            FOREIGN KEY(feed_id) REFERENCES feeds(id) ON DELETE SET NULL,
            FOREIGN KEY(topic_id) REFERENCES topics(id) ON DELETE SET NULL
        );

        CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL DEFAULT '',
            body TEXT NOT NULL DEFAULT '',
            pinned INTEGER NOT NULL DEFAULT 0,
            checklist_json TEXT NOT NULL DEFAULT '[]',
            updated_at TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            event_type TEXT NOT NULL,
            title TEXT NOT NULL,
            occurs_on TEXT NOT NULL,
            annual INTEGER NOT NULL DEFAULT 0,
            notify_minutes_before INTEGER NOT NULL DEFAULT 0,
            done INTEGER NOT NULL DEFAULT 0,
            last_notified_on TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS connections (
            provider TEXT PRIMARY KEY,
            client_id TEXT NOT NULL DEFAULT '',
            client_secret TEXT NOT NULL DEFAULT '',
            access_token TEXT,
            refresh_token TEXT,
            expires_at TEXT,
            account_label TEXT,
            connected INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS youtube_channels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            label TEXT NOT NULL,
            source_url TEXT NOT NULL,
            rss_url TEXT NOT NULL UNIQUE
        );
        "#,
    )
    .map_err(|e| e.to_string())?;

    // Existing DBs created before image_url — ignore if column already exists
    let _ = conn.execute("ALTER TABLE articles ADD COLUMN image_url TEXT", []);
    let _ = conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS connections (
            provider TEXT PRIMARY KEY,
            client_id TEXT NOT NULL DEFAULT '',
            client_secret TEXT NOT NULL DEFAULT '',
            access_token TEXT,
            refresh_token TEXT,
            expires_at TEXT,
            account_label TEXT,
            connected INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS youtube_channels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            label TEXT NOT NULL,
            source_url TEXT NOT NULL,
            rss_url TEXT NOT NULL UNIQUE
        );
        "#,
    );
    Ok(())
}

const DEFAULT_FEEDS: &[(&str, &str)] = &[
    ("BBC News", "https://feeds.bbci.co.uk/news/rss.xml"),
    ("NPR News", "https://feeds.npr.org/1001/rss.xml"),
    ("NASA", "https://www.nasa.gov/rss/dyn/breaking_news.rss"),
    ("Guardian World", "https://www.theguardian.com/world/rss"),
];

/// Feeds that often return HTML/cloudflare pages or are unreliable.
const BROKEN_FEED_URLS: &[&str] = &[
    "https://www.theverge.com/rss/index.xml",
    "https://hnrss.org/frontpage",
];

fn seed_defaults(conn: &Connection) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM feeds", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;

    if count == 0 {
        for (label, url) in DEFAULT_FEEDS {
            conn.execute(
                "INSERT OR IGNORE INTO feeds (label, url, active) VALUES (?1, ?2, 1)",
                params![label, url],
            )
            .map_err(|e| e.to_string())?;
        }
    }

    let settings = [
        ("news_refresh_minutes", "15"),
        ("topic_refresh_minutes", "25"),
        ("music_folder", ""),
        ("last_music_track", ""),
        ("brief_dismissed_day", ""),
        ("polling_paused", "0"),
        ("always_on_top", "1"),
        ("ambient_enabled", "0"),
        ("ambient_keyboard", "1"),
        ("ambient_wallpaper", "0"),
        ("ambient_openrgb_host", "127.0.0.1:6742"),
        ("ambient_last_r", "212"),
        ("ambient_last_g", "163"),
        ("ambient_last_b", "92"),
        ("ambient_last_reason", ""),
        ("pin_source", "news"),
        ("pin_notifications", "1"),
        ("pin_active", "0"),
        ("pin_layer", "float"),
        ("pin_x", ""),
        ("pin_y", ""),
        ("pin_w", ""),
        ("pin_h", ""),
    ];
    for (key, value) in settings {
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn heal_feeds(conn: &Connection) -> Result<(), String> {
    for url in BROKEN_FEED_URLS {
        conn.execute("DELETE FROM feeds WHERE url = ?1", params![url])
            .map_err(|e| e.to_string())?;
    }
    for (label, url) in DEFAULT_FEEDS {
        conn.execute(
            "INSERT OR IGNORE INTO feeds (label, url, active) VALUES (?1, ?2, 1)",
            params![label, url],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<String, String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
