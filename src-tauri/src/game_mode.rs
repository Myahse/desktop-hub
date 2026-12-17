//! Game mode: while a game runs (Steam or any full-screen game, see `game.rs`), the
//! desktop gets out of the way.
//!
//! - Background work pauses (news, mail, feeds: the scheduler's pause switch) and RAM
//!   is freed once as the game starts.
//! - The mascots are put away; the bar hides and stops keeping its strip.
//! - Do not disturb: the island holds its notifications and, when you leave the game,
//!   says what you missed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::AppHandle;

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Polling was already paused by you before the game (leave it paused after).
static WAS_PAUSED: AtomicBool = AtomicBool::new(false);
/// The mascots were out when the game started (bring them back after).
static HAD_MASCOTS: AtomicBool = AtomicBool::new(false);
/// What the island held back: who it was from.
static HELD: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

/// A game started.
pub fn enter(app: &AppHandle) {
    if ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    WAS_PAUSED.store(crate::scheduler::POLLING_PAUSED.swap(true, Ordering::SeqCst), Ordering::SeqCst);
    let mascots = crate::shimeji::is_running();
    HAD_MASCOTS.store(mascots, Ordering::SeqCst);
    if mascots {
        crate::shimeji::stop();
    }
    if let Ok(mut h) = HELD.lock() {
        h.clear();
    }
    // free memory for the game, off the UI thread
    std::thread::spawn(|| {
        let _ = crate::memory::free_ram();
    });
    let _ = app;
}

/// The game ended. Returns what was held back, for the island to sum up.
pub fn leave(app: &AppHandle) -> Vec<String> {
    if !ACTIVE.swap(false, Ordering::SeqCst) {
        return Vec::new();
    }
    if !WAS_PAUSED.load(Ordering::SeqCst) {
        crate::scheduler::POLLING_PAUSED.store(false, Ordering::SeqCst);
    }
    if HAD_MASCOTS.swap(false, Ordering::SeqCst) && crate::native::desktop_active() {
        crate::shimeji::start(app);
    }
    HELD.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default()
}

/// Holds a notification back during a game.
pub fn hold(from: &str) {
    if let Ok(mut h) = HELD.lock() {
        h.push(from.to_string());
    }
}
