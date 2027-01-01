//! The Hub's channels. Each page keeps its own state and loads its data on worker
//! threads through `Slot`, calling the same Rust functions the web Hub's commands do.

mod ambient;
mod brief;
pub mod code;
pub mod common;
mod connect;
mod events;
pub mod games;
mod games_looks;
pub mod goals;
mod learn;
mod mail;
pub mod music;
mod news;
mod notes;
pub mod settings;
pub mod tasks;
mod todo_list;
mod welcome;
mod topics;
mod youtube;

use super::ui::Ui;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page {
    Brief,
    News,
    Topics,
    YouTube,
    Mail,
    Notes,
    Tasks,
    Goals,
    Music,
    Games,
    Learn,
    Code,
    Events,
    Ambient,
    Connect,
    Settings,
    Welcome,
}

pub const PAGES: [(Page, &str, &str); 17] = [
    (Page::Brief, "Brief", "brief"),
    (Page::News, "News", "news"),
    (Page::Topics, "Topics", "hash"),
    (Page::YouTube, "YouTube", "youtube"),
    (Page::Mail, "Mail", "mail"),
    (Page::Notes, "Notes", "note"),
    (Page::Tasks, "Tasks", "tasks"),
    (Page::Goals, "Goals", "goal"),
    (Page::Music, "Music", "music"),
    (Page::Games, "Games", "gamepad"),
    (Page::Learn, "Learn", "learn"),
    (Page::Code, "Code", "code"),
    (Page::Events, "Events", "calendar"),
    (Page::Ambient, "Ambient", "bulb"),
    (Page::Connect, "Connect", "link"),
    (Page::Settings, "Settings", "settings"),
    (Page::Welcome, "Welcome", "sparkle"),
];

impl Page {
    pub fn from_id(id: &str) -> Option<Page> {
        PAGES.iter().find(|(_, label, _)| label.eq_ignore_ascii_case(id)).map(|(p, _, _)| *p)
    }

    /// The window of its own, for the pages that aren't in the Hub.
    pub fn window(self) -> Option<&'static super::own_window::Win> {
        match self {
            Page::Music => Some(&super::own_window::MUSIC),
            Page::Games => Some(&super::own_window::GAMES),
            Page::Tasks => Some(&super::own_window::TASKS),
            Page::Goals => Some(&super::own_window::GOALS),
            Page::Code => Some(&super::own_window::CODE),
            _ => None,
        }
    }
}

/// A value loaded on a worker thread; the Hub redraws when it lands.
pub struct Slot<T>(Arc<Mutex<Option<T>>>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Send + 'static> Slot<T> {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }

    pub fn load(&self, f: impl FnOnce() -> T + Send + 'static) {
        let slot = self.0.clone();
        std::thread::spawn(move || {
            let v = f();
            if let Ok(mut s) = slot.lock() {
                *s = Some(v);
            }
            super::imp::wake();
        });
    }

    pub fn take(&self) -> Option<T> {
        self.0.lock().ok().and_then(|mut s| s.take())
    }
}

/// What a page gets besides the toolkit.
pub struct Ctx<'a> {
    pub app: &'a AppHandle,
    /// Where the page draws.
    pub area: D2D_RECT_F,
    /// Set to switch to another page.
    pub goto: Option<Page>,
}

/// Every page's state.
pub struct Pages {
    brief: brief::Brief,
    news: news::News,
    topics: topics::Topics,
    youtube: youtube::YouTube,
    mail: mail::Mail,
    notes: notes::Notes,
    learn: learn::Learn,
    events: events::Events,
    ambient: ambient::Ambient,
    connect: connect::Connect,
    settings: settings::Settings,
    welcome: welcome::Welcome,
}

impl Pages {
    pub fn new() -> Self {
        Self {
            brief: brief::Brief::new(),
            news: news::News::new(),
            topics: topics::Topics::new(),
            youtube: youtube::YouTube::new(),
            mail: mail::Mail::new(),
            notes: notes::Notes::new(),
            learn: learn::Learn::new(),
            events: events::Events::new(),
            ambient: ambient::Ambient::new(),
            connect: connect::Connect::new(),
            settings: settings::Settings::new(),
            welcome: welcome::Welcome::new(),
        }
    }

    pub fn paint(&mut self, page: Page, ui: &mut Ui, ctx: &mut Ctx) {
        match page {
            Page::Brief => self.brief.paint(ui, ctx),
            Page::News => self.news.paint(ui, ctx),
            Page::Topics => self.topics.paint(ui, ctx),
            Page::YouTube => self.youtube.paint(ui, ctx),
            Page::Mail => self.mail.paint(ui, ctx),
            Page::Notes => self.notes.paint(ui, ctx),
            // their own windows (`own_window`)
            Page::Music | Page::Games | Page::Tasks | Page::Goals | Page::Code => {}
            Page::Learn => self.learn.paint(ui, ctx),
            Page::Events => self.events.paint(ui, ctx),
            Page::Ambient => self.ambient.paint(ui, ctx),
            Page::Connect => self.connect.paint(ui, ctx),
            Page::Settings => self.settings.paint(ui, ctx),
            Page::Welcome => self.welcome.paint(ui, ctx),
        }
    }
}
