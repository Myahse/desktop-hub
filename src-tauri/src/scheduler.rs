use crate::ambient;
use crate::commands::{due_notifications, mark_notified};
use crate::db::{get_setting, DbState};
use crate::feed_service::{refresh_all_feeds, refresh_all_topics};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub static POLLING_PAUSED: AtomicBool = AtomicBool::new(false);

pub fn start(app: AppHandle, db: DbState) {
    let app_news = app.clone();
    let db_news = Arc::clone(&db);
    thread::spawn(move || {
        // Initial pull shortly after launch
        thread::sleep(Duration::from_secs(3));
        loop {
            if !POLLING_PAUSED.load(Ordering::Relaxed) {
                let minutes: u64 = get_setting(&db_news.lock(), "news_refresh_minutes")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(15)
                    .max(5);
                if let Err(e) = refresh_all_feeds(&db_news) {
                    eprintln!("news poll error: {e}");
                }
                let _ = app_news;
                thread::sleep(Duration::from_secs(minutes * 60));
            } else {
                thread::sleep(Duration::from_secs(15));
            }
        }
    });

    let db_topics = Arc::clone(&db);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(8));
        loop {
            if !POLLING_PAUSED.load(Ordering::Relaxed) {
                let minutes: u64 = get_setting(&db_topics.lock(), "topic_refresh_minutes")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(25)
                    .max(5);
                if let Err(e) = refresh_all_topics(&db_topics) {
                    eprintln!("topic poll error: {e}");
                }
                thread::sleep(Duration::from_secs(minutes * 60));
            } else {
                thread::sleep(Duration::from_secs(15));
            }
        }
    });

    let app_reminders = app.clone();
    let db_reminders = Arc::clone(&db);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        loop {
            match due_notifications(&db_reminders) {
                Ok(items) => {
                    for (id, title, body) in items {
                        let _ = app_reminders
                            .notification()
                            .builder()
                            .title(&title)
                            .body(&body)
                            .show();
                        let _ = mark_notified(&db_reminders, id);
                        ambient::react_for_reminder(&app_reminders, &db_reminders);
                    }
                }
                Err(e) => eprintln!("reminder scan error: {e}"),
            }
            thread::sleep(Duration::from_secs(60));
        }
    });
}
