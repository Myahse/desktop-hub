//! Your own music files, played by Windows' media player. It lives apart from the Hub, so
//! the music goes on when the Hub closes, and Windows sees it like any player: the island,
//! the taskbar and the keyboard's keys control it.

use crate::models::MusicTrack;
use std::sync::Mutex;
use windows::core::HSTRING;
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::MediaPlaybackType;
use windows::Media::Playback::{MediaCommandEnablingRule, MediaPlaybackItem, MediaPlayer};

struct Local {
    player: Option<MediaPlayer>,
    tracks: Vec<MusicTrack>,
    current: Option<String>,
}

static LOCAL: Mutex<Local> = Mutex::new(Local { player: None, tracks: Vec::new(), current: None });

fn file_uri(path: &str) -> String {
    let enc: String = path
        .replace('\\', "/")
        .chars()
        .map(|c| match c {
            ' ' => "%20".to_string(),
            '#' => "%23".to_string(),
            '%' => "%25".to_string(),
            '?' => "%3F".to_string(),
            c => c.to_string(),
        })
        .collect();
    format!("file:///{}", enc.trim_start_matches('/'))
}

/// "Artist - Title.mp3" → (title, artist).
pub fn names(file: &str) -> (String, String) {
    let stem = match file.rsplit_once('.') {
        Some((s, ext)) if ext.len() <= 4 && !ext.contains(' ') => s,
        _ => file,
    };
    match stem.split_once(" - ") {
        Some((a, t)) if !a.trim().is_empty() && !t.trim().is_empty() => (t.trim().into(), a.trim().into()),
        _ => (stem.trim().into(), String::new()),
    }
}

pub fn set_tracks(tracks: Vec<MusicTrack>) {
    if let Ok(mut l) = LOCAL.lock() {
        l.tracks = tracks;
    }
}

pub fn current() -> Option<String> {
    LOCAL.lock().ok()?.current.clone()
}

/// The next track (or the previous one), round the list.
fn step(by: i64) {
    let path = {
        let Ok(l) = LOCAL.lock() else { return };
        let n = l.tracks.len() as i64;
        if n == 0 {
            return;
        }
        let at = l.current.as_ref().and_then(|c| l.tracks.iter().position(|t| &t.path == c)).map_or(-1, |i| i as i64);
        l.tracks[(at + by).rem_euclid(n) as usize].path.clone()
    };
    let _ = play(&path);
}

fn new_player() -> windows::core::Result<MediaPlayer> {
    let p = MediaPlayer::new()?;
    // these come from the player's own thread: step elsewhere, it changes the player
    p.MediaEnded(&TypedEventHandler::new(|_, _| {
        std::thread::spawn(|| step(1));
        Ok(())
    }))?;
    let keys = p.CommandManager()?;
    keys.NextBehavior()?.SetEnablingRule(MediaCommandEnablingRule::Always)?;
    keys.PreviousBehavior()?.SetEnablingRule(MediaCommandEnablingRule::Always)?;
    keys.NextReceived(&TypedEventHandler::new(|_, _| {
        std::thread::spawn(|| step(1));
        Ok(())
    }))?;
    keys.PreviousReceived(&TypedEventHandler::new(|_, _| {
        std::thread::spawn(|| step(-1));
        Ok(())
    }))?;
    Ok(p)
}

/// Plays a file (off the UI thread).
pub fn play(path: &str) -> Result<(), String> {
    let run = || -> windows::core::Result<()> {
        let source = MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(file_uri(path)))?)?;
        let item = MediaPlaybackItem::Create(&source)?;
        let (title, artist) = names(path.rsplit(['\\', '/']).next().unwrap_or(path));
        let show = item.GetDisplayProperties()?;
        show.SetType(MediaPlaybackType::Music)?;
        show.MusicProperties()?.SetTitle(&HSTRING::from(title))?;
        show.MusicProperties()?.SetArtist(&HSTRING::from(artist))?;
        item.ApplyDisplayProperties(&show)?;
        let mut l = LOCAL.lock().map_err(|_| windows::core::Error::empty())?;
        if l.player.is_none() {
            l.player = Some(new_player()?);
        }
        l.current = Some(path.to_string());
        if let Some(p) = &l.player {
            p.SetSource(&item)?;
            p.Play()?;
        }
        Ok(())
    };
    run().map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_files() {
        assert_eq!(super::names("Some Band - A Song.mp3"), ("A Song".into(), "Some Band".into()));
        assert_eq!(super::names("Just.a name.flac"), ("Just.a name".into(), String::new()));
        assert_eq!(super::file_uri(r"C:\My Music\a#1.mp3"), "file:///C:/My%20Music/a%231.mp3");
    }
}
