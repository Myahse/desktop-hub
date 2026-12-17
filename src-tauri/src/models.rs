use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feed {
    pub id: i64,
    pub label: String,
    pub url: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Article {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub source: Option<String>,
    pub summary: Option<String>,
    pub image_url: Option<String>,
    pub published_at: Option<String>,
    pub feed_id: Option<i64>,
    pub topic_id: Option<i64>,
    pub seen: bool,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    pub id: i64,
    pub name: String,
    pub query: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub pinned: bool,
    pub checklist_json: String,
    pub updated_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventItem {
    pub id: i64,
    pub event_type: String,
    pub title: String,
    pub occurs_on: String,
    pub annual: bool,
    pub notify_minutes_before: i64,
    pub done: bool,
    pub last_notified_on: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MorningBrief {
    pub date: String,
    pub dismissed: bool,
    pub events_today: Vec<EventItem>,
    pub upcoming_events: Vec<EventItem>,
    pub overnight_articles: Vec<Article>,
    pub pinned_notes: Vec<Note>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicTrack {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub news_refresh_minutes: i64,
    pub topic_refresh_minutes: i64,
    pub music_folder: String,
    pub last_music_track: String,
    pub brief_dismissed_day: String,
    pub polling_paused: bool,
    pub always_on_top: bool,
}
