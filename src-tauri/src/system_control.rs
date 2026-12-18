#[cfg(windows)]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt as _;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSessionInfo {
    pub title: String,
    pub artist: Option<String>,
    pub playing: bool,
    pub app: Option<String>,
    pub artwork: Option<String>,
    #[serde(default)]
    pub position_ms: Option<i64>,
    #[serde(default)]
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemControlsSnapshot {
    pub volume: f32,
    pub muted: bool,
    pub brightness: Option<u8>,
    pub media: Option<MediaSessionInfo>,
}

/// The last media read, shared by the web shell and the native taskbar so they do
/// not each start a PowerShell query for the same answer.
static MEDIA_CACHE: std::sync::Mutex<Option<(std::time::Instant, Option<MediaSessionInfo>)>> =
    std::sync::Mutex::new(None);

fn fetch_media_fresh() -> Option<MediaSessionInfo> {
    // Native read first (no PowerShell process); the script stays as the fallback.
    #[cfg(windows)]
    let found = match crate::media_native::fetch() {
        Ok(native) => windows_impl::with_browser_tab(native),
        Err(e) => {
            eprintln!("[media] native read failed ({e}); using PowerShell");
            windows_impl::fetch_media_session()
        }
    };
    #[cfg(not(windows))]
    let found = None;
    if let Ok(mut cache) = MEDIA_CACHE.lock() {
        *cache = Some((std::time::Instant::now(), found.clone()));
    }
    found
}

/// Drops the cached read, so the next one shows a play/pause at once.
pub fn media_forget() {
    if let Ok(mut cache) = MEDIA_CACHE.lock() {
        *cache = None;
    }
}

/// The media session, reusing a read younger than `max_age`.
pub fn media_cached(max_age: std::time::Duration) -> Option<MediaSessionInfo> {
    if let Ok(cache) = MEDIA_CACHE.lock() {
        if let Some((at, info)) = cache.as_ref() {
            if at.elapsed() < max_age {
                // The position moved on while the read sat in the cache.
                return info.clone().map(|mut m| {
                    if m.playing {
                        if let Some(pos) = m.position_ms.as_mut() {
                            *pos += at.elapsed().as_millis() as i64;
                            if let Some(dur) = m.duration_ms {
                                *pos = (*pos).min(dur);
                            }
                        }
                    }
                    m
                });
            }
        }
    }
    fetch_media_fresh()
}

#[tauri::command]
pub fn get_media_session() -> Option<MediaSessionInfo> {
    // Nothing shows media outside desktop mode; inside it the native bar reads it
    // too, so share a recent read rather than start another PowerShell.
    if !crate::native::desktop_active() {
        return None;
    }
    media_cached(std::time::Duration::from_millis(1500))
}

#[tauri::command]
pub fn get_system_controls() -> SystemControlsSnapshot {
    #[cfg(windows)]
    {
        return windows_impl::snapshot();
    }
    #[cfg(not(windows))]
    {
        SystemControlsSnapshot {
            volume: 0.5,
            muted: false,
            brightness: None,
            media: None,
        }
    }
}

/// Fast path for Control Center — volume/mute only (no PowerShell / media scan).
#[tauri::command]
pub fn get_system_controls_quick() -> SystemControlsSnapshot {
    #[cfg(windows)]
    {
        return windows_impl::snapshot_quick();
    }
    #[cfg(not(windows))]
    {
        SystemControlsSnapshot {
            volume: 0.5,
            muted: false,
            brightness: None,
            media: None,
        }
    }
}

#[tauri::command]
pub fn adjust_master_volume(delta: f32) -> Result<SystemControlsSnapshot, String> {
    #[cfg(windows)]
    {
        let (current, _) = crate::audio_endpoint::get_master_volume()?;
        windows_impl::set_volume((current + delta).clamp(0.0, 1.0))?;
        return Ok(windows_impl::snapshot());
    }
    #[cfg(not(windows))]
    {
        let _ = delta;
        Err("Volume control is only supported on Windows".into())
    }
}

#[tauri::command]
pub fn volume_nudge(direction: String) -> Result<SystemControlsSnapshot, String> {
    #[cfg(windows)]
    {
        crate::audio_endpoint::nudge_master_volume(&direction)?;
        return Ok(windows_impl::snapshot());
    }
    #[cfg(not(windows))]
    {
        let _ = direction;
        Err("Volume control is only supported on Windows".into())
    }
}

#[tauri::command]
pub fn set_master_volume(level: f32) -> Result<SystemControlsSnapshot, String> {
    #[cfg(windows)]
    {
        windows_impl::set_volume(level)?;
        return Ok(windows_impl::snapshot());
    }
    #[cfg(not(windows))]
    {
        let _ = level;
        Err("Volume control is only supported on Windows".into())
    }
}

#[tauri::command]
pub fn set_mute(muted: bool) -> Result<SystemControlsSnapshot, String> {
    #[cfg(windows)]
    {
        windows_impl::set_mute(muted)?;
        return Ok(windows_impl::snapshot());
    }
    #[cfg(not(windows))]
    {
        let _ = muted;
        Err("Mute control is only supported on Windows".into())
    }
}

/// The display brightness (0–100), or None where the screen has no control for it.
pub fn brightness_now() -> Option<u8> {
    get_system_controls().brightness
}

/// Sets the brightness without reading everything back afterwards.
pub fn set_brightness_only(level: u8) -> Result<(), String> {
    #[cfg(windows)]
    {
        return windows_impl::set_brightness(level);
    }
    #[cfg(not(windows))]
    {
        let _ = level;
        Ok(())
    }
}

#[tauri::command]
pub fn set_brightness(level: u8) -> Result<SystemControlsSnapshot, String> {
    #[cfg(windows)]
    {
        windows_impl::set_brightness(level)?;
        return Ok(windows_impl::snapshot());
    }
    #[cfg(not(windows))]
    {
        let _ = level;
        Err("Brightness control is only supported on Windows".into())
    }
}

#[tauri::command]
pub fn power_action(action: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        return windows_impl::power_action(&action);
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Err("Power actions are only supported on Windows".into())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioMeterSnapshot {
    pub peak: f32,
    pub channels: Vec<f32>,
}

/// The sound level right now (0..1) and whether it plays on Bluetooth (heard ~0.2 s
/// later than measured). Keeps its connection to the output open, so it can be read
/// many times a second (the taskbar's music wave).
pub fn audio_level_fast() -> (f32, bool) {
    #[cfg(windows)]
    {
        return windows_impl::fast_level();
    }
    #[cfg(not(windows))]
    {
        (0.0, false)
    }
}

#[tauri::command]
pub fn get_audio_meter() -> AudioMeterSnapshot {
    #[cfg(windows)]
    {
        return windows_impl::fetch_audio_meter();
    }
    #[cfg(not(windows))]
    {
        AudioMeterSnapshot {
            peak: 0.0,
            channels: vec![],
        }
    }
}

#[tauri::command]
pub fn capture_video_preview_artwork(title: String, app: Option<String>) -> Option<String> {
    #[cfg(windows)]
    {
        return windows_impl::capture_video_preview_artwork(&title, app.as_deref());
    }
    #[cfg(not(windows))]
    {
        let _ = (title, app);
        None
    }
}

#[tauri::command]
pub fn media_transport(action: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        return windows_impl::media_transport(&action);
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Err("Media control is only supported on Windows".into())
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{MediaSessionInfo, SystemControlsSnapshot};
    use std::process::Command;

    const GSMTC_RUNTIME: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1
} | Select-Object -First 1
if (-not $asTask) { exit 1 }
function Await($WinRtTask, $ResultType) {
  $net = $asTask.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
  $net.Wait(-1) | Out-Null
  $net.Result
}
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media, ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties, Windows.Media, ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.DataReader, Windows.Storage, ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.IRandomAccessStreamWithContentType, Windows.Storage, ContentType=WindowsRuntime] | Out-Null
# WinRT streams show no members to PowerShell, so read the cover through .NET's
# AsStreamForRead instead (reading it directly always failed: no artwork at all).
$asStreamForRead = [System.IO.WindowsRuntimeStreamExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsStreamForRead' -and $_.GetParameters().Count -eq 1
} | Select-Object -First 1
function Get-ArtworkBase64($thumbnailRef) {
  if ($null -eq $thumbnailRef -or $null -eq $asStreamForRead) { return $null }
  try {
    $stream = Await ($thumbnailRef.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
    $net = $asStreamForRead.Invoke($null, @($stream))
    $ms = New-Object System.IO.MemoryStream
    $net.CopyTo($ms)
    $bytes = $ms.ToArray()
    if ($bytes.Length -le 0) { return $null }
    $mime = 'image/jpeg'
    if ($bytes.Length -gt 4 -and $bytes[0] -eq 0x89 -and $bytes[1] -eq 0x50) { $mime = 'image/png' }
    # Some players hand over a full-size bitmap (Media Player: ~1.4 MB); a small
    # JPEG is all the taskbar and island need, read after read.
    if ($bytes.Length -gt 160000) {
      try {
        Add-Type -AssemblyName System.Drawing
        $ms.Position = 0
        $img = [System.Drawing.Image]::FromStream($ms)
        $scale = [Math]::Min(1.0, 320.0 / [Math]::Max($img.Width, $img.Height))
        $w = [Math]::Max(1, [int]($img.Width * $scale))
        $h = [Math]::Max(1, [int]($img.Height * $scale))
        $small = New-Object System.Drawing.Bitmap $w, $h
        $g = [System.Drawing.Graphics]::FromImage($small)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.DrawImage($img, 0, 0, $w, $h)
        $g.Dispose()
        $img.Dispose()
        $out = New-Object System.IO.MemoryStream
        $small.Save($out, [System.Drawing.Imaging.ImageFormat]::Jpeg)
        $small.Dispose()
        $bytes = $out.ToArray()
        $mime = 'image/jpeg'
      } catch {}
    }
    return ('data:' + $mime + ';base64,' + [Convert]::ToBase64String($bytes))
  } catch {
    return $null
  }
}
function Pick-MediaSession($mgr) {
  $sessions = @($mgr.GetSessions())
  $best = $null
  $bestScore = -999
  foreach ($session in $sessions) {
    try {
      $info = $session.GetPlaybackInfo()
      $status = $info.PlaybackStatus.ToString()
      if ($status -eq 'Closed') { continue }
      $score = switch ($status) {
        'Playing' { 1000 }
        'Paused'  { 500 }
        default   { 100 }
      }
      $app = [string]$session.SourceAppUserModelId
      # a music app first; browsers often say "playing" for a muted video or a forgotten tab
      if ($app -match 'Spotify|AppleMusic|Apple\.Music|iTunes|Deezer|Tidal|AmazonMusic|YouTube Music|YTMusic|ZuneMusic|VLC|foobar|AIMP|MusicBee|Winamp|SoundCloud') { $score += 80 }
      elseif ($app -match 'Brave|Chrome|Chromium|Edge|Opera|Vivaldi|Firefox|TheBrowserCompany') { $score -= 30 }
      try {
        $props = Await ($session.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
        $title = [string]$props.Title
        $subtitle = [string]$props.Subtitle
        if (-not [string]::IsNullOrWhiteSpace($title)) { $score += 25 }
        elseif (-not [string]::IsNullOrWhiteSpace($subtitle)) { $score += 15 }
      } catch {}
      if ($score -gt $bestScore) { $best = $session; $bestScore = $score }
    } catch {}
  }
  if ($best) { return $best }
  return $mgr.GetCurrentSession()
}
"#;

    const MEDIA_BODY: &str = r#"
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$session = Pick-MediaSession $mgr
if (-not $session) { exit 0 }
$props = Await ($session.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
$info = $session.GetPlaybackInfo()
$status = $info.PlaybackStatus.ToString()
if ($status -eq 'Closed') { exit 0 }
$title = [string]$props.Title
$artist = [string]$props.Artist
$subtitle = [string]$props.Subtitle
$albumArtist = [string]$props.AlbumArtist
if ([string]::IsNullOrWhiteSpace($title) -and -not [string]::IsNullOrWhiteSpace($subtitle)) { $title = $subtitle }
if ([string]::IsNullOrWhiteSpace($artist) -and -not [string]::IsNullOrWhiteSpace($albumArtist)) { $artist = $albumArtist }
if ([string]::IsNullOrWhiteSpace($artist) -and -not [string]::IsNullOrWhiteSpace($subtitle) -and $subtitle -ne $title) { $artist = $subtitle }
$app = [string]$session.SourceAppUserModelId
if ([string]::IsNullOrWhiteSpace($title)) {
  if ($app -match 'Brave') { $title = 'Brave' }
  elseif (-not [string]::IsNullOrWhiteSpace($app)) { $title = $app }
  else { $title = 'Now playing' }
}
$artwork = Get-ArtworkBase64 $props.Thumbnail
$positionMs = $null
$durationMs = $null
try {
  $timeline = $session.GetTimelineProperties()
  $dur = [int64]$timeline.EndTime.TotalMilliseconds
  if ($dur -gt 0) {
    $durationMs = $dur
    $positionMs = [int64]$timeline.Position.TotalMilliseconds
    # Many players only report the position when playback changes: add the time
    # since that report while it plays.
    if ($status -eq 'Playing') {
      try {
        $age = ([DateTimeOffset]::Now - $timeline.LastUpdatedTime).TotalMilliseconds
        if ($age -gt 0 -and $age -lt 86400000) { $positionMs = $positionMs + [int64]$age }
      } catch {}
    }
    if ($positionMs -lt 0) { $positionMs = 0 }
    if ($positionMs -gt $durationMs) { $positionMs = $durationMs }
  }
} catch {}
[PSCustomObject]@{
  title = $title
  artist = $(if ([string]::IsNullOrWhiteSpace($artist)) { $null } else { $artist })
  playing = ($status -eq 'Playing')
  app = $(if ([string]::IsNullOrWhiteSpace($app)) { $null } else { $app })
  artwork = $artwork
  positionMs = $positionMs
  durationMs = $durationMs
} | ConvertTo-Json -Compress
"#;

    fn media_script() -> String {
        format!("{GSMTC_RUNTIME}{MEDIA_BODY}")
    }

    pub fn fetch_media_session() -> Option<MediaSessionInfo> {
        let session = run_powershell(&media_script())
            .ok()
            .and_then(|text| {
                if text.is_empty() {
                    return None;
                }
                serde_json::from_str::<MediaSessionInfo>(&text).ok()
            });
        with_browser_tab(session)
    }

    /// Fills gaps in the Windows session from the best playing browser tab.
    pub fn with_browser_tab(mut session: Option<MediaSessionInfo>) -> Option<MediaSessionInfo> {

        if let Some(browser) = best_browser_media_tab() {
            if let Some(ref mut current) = session {
                sync_browser_tab(current, &browser);
            } else {
                session = Some(MediaSessionInfo {
                    playing: true,
                    ..browser
                });
            }
        }

        session.or_else(|| {
            best_browser_media_tab().map(|browser| MediaSessionInfo {
                playing: true,
                ..browser
            })
        })
    }

    fn sync_browser_tab(session: &mut MediaSessionInfo, browser: &MediaSessionInfo) {
        if browser.title.trim().is_empty() {
            return;
        }
        // Only music playing in a browser takes the tab's title: a song in Spotify (or
        // any app) keeps its own, whatever tab sits open in a browser.
        let from_browser = session.app.as_deref().is_some_and(|a| {
            let a = a.to_ascii_lowercase();
            ["brave", "chrome", "chromium", "edge", "opera", "vivaldi", "firefox"].iter().any(|b| a.contains(b))
        });
        if !from_browser {
            return;
        }
        let browser_changed = browser.title.trim() != session.title.trim();
        if browser_changed {
            session.title = browser.title.clone();
        }
        if session.app.is_none() {
            session.app = browser.app.clone();
        }
        if session.artist.is_none() {
            session.artist = browser.artist.clone();
        }
    }

    thread_local! {
        static BROWSER_BEST: std::cell::RefCell<Option<(MediaSessionInfo, i32)>> =
            const { std::cell::RefCell::new(None) };
    }

    fn best_browser_media_tab() -> Option<MediaSessionInfo> {
        use windows::core::BOOL;
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
        };

        unsafe extern "system" fn enum_window(hwnd: HWND, _: LPARAM) -> BOOL {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let title_len = GetWindowTextLengthW(hwnd);
            if title_len <= 0 {
                return BOOL(1);
            }
            let mut title_buf = vec![0u16; (title_len + 1) as usize];
            let read = GetWindowTextW(hwnd, &mut title_buf);
            if read <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&title_buf[..read as usize]);
            if let Some(media) = parse_browser_media_title(&title) {
                let foreground = GetForegroundWindow();
                let mut score = media.title.len() as i32;
                if foreground == hwnd {
                    score += 200;
                }
                if title.to_lowercase().contains("youtube") {
                    score += 30;
                }
                BROWSER_BEST.with(|slot| {
                    let mut best = slot.borrow_mut();
                    let replace = best.as_ref().map(|(_, s)| score > *s).unwrap_or(true);
                    if replace {
                        *best = Some((media, score));
                    }
                });
            }
            BOOL(1)
        }

        BROWSER_BEST.with(|slot| *slot.borrow_mut() = None);
        let _ = unsafe { EnumWindows(Some(enum_window), LPARAM(0)) };
        BROWSER_BEST.with(|slot| slot.borrow().as_ref().map(|(media, _)| media.clone()))
    }

    fn parse_browser_media_title(raw: &str) -> Option<MediaSessionInfo> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut title = trimmed.to_string();
        if let Some(rest) = title.strip_prefix('(') {
            if let Some(idx) = rest.find(") ") {
                title = rest[idx + 2..].to_string();
            }
        }

        let browsers = [
            (" - Brave", "Brave"),
            (" - Google Chrome", "Chrome"),
            (" - Microsoft Edge", "Edge"),
            (" - Mozilla Firefox", "Firefox"),
            (" - Opera", "Opera"),
            (" - Vivaldi", "Vivaldi"),
        ];
        let mut app = None;
        for (suffix, label) in browsers {
            if let Some(rest) = title.strip_suffix(suffix) {
                title = rest.to_string();
                app = Some(label.to_string());
                break;
            }
        }
        let app = app?;

        let sites = [
            " - YouTube",
            " - Netflix",
            " - Twitch",
            " - Spotify",
            " - Prime Video",
            " - Disney+",
            " - Hulu",
            " - Crunchyroll",
        ];
        for site in sites {
            if let Some(rest) = title.strip_suffix(site) {
                title = rest.to_string();
                break;
            }
        }

        let (main_title, artist) = if let Some((left, right)) = title.split_once(" | ") {
            (left.trim().to_string(), Some(right.trim().to_string()))
        } else {
            (title.trim().to_string(), None)
        };

        if main_title.is_empty() {
            return None;
        }

        Some(MediaSessionInfo {
            title: main_title,
            artist,
            playing: true,
            app: Some(app),
            artwork: None,
            position_ms: None,
            duration_ms: None,
        })
    }

    thread_local! {
        static PREVIEW_NEEDLE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
        static PREVIEW_APP_HINT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
        static PREVIEW_BEST: std::cell::RefCell<Option<(i64, i32)>> = const { std::cell::RefCell::new(None) };
    }

    pub fn capture_video_preview_artwork(title: &str, app: Option<&str>) -> Option<String> {
        find_browser_preview_hwnd(title, app)
            .and_then(|hwnd| crate::taskbar_apps::capture_window_artwork(hwnd, true))
    }

    fn find_browser_preview_hwnd(video_title: &str, app_hint: Option<&str>) -> Option<i64> {
        use windows::core::BOOL;
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
        };

        let needle = video_title.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        PREVIEW_NEEDLE.with(|slot| *slot.borrow_mut() = needle);
        PREVIEW_APP_HINT.with(|slot| *slot.borrow_mut() = app_hint.unwrap_or("").to_lowercase());
        PREVIEW_BEST.with(|slot| *slot.borrow_mut() = None);

        unsafe extern "system" fn enum_window(hwnd: HWND, _: LPARAM) -> BOOL {
            PREVIEW_BEST.with(|best_slot| {
                if !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let title_len = GetWindowTextLengthW(hwnd);
                if title_len <= 0 {
                    return BOOL(1);
                }
                let mut title_buf = vec![0u16; (title_len + 1) as usize];
                let read = GetWindowTextW(hwnd, &mut title_buf);
                if read <= 0 {
                    return BOOL(1);
                }
                let title = String::from_utf16_lossy(&title_buf[..read as usize]);
                let lower = title.to_lowercase();

                let browser_markers = [
                    " - google chrome",
                    " - brave",
                    " - microsoft edge",
                    " - mozilla firefox",
                    " - opera",
                    " - vivaldi",
                    " - youtube",
                    " - netflix",
                    " - twitch",
                ];
                if !browser_markers.iter().any(|marker| lower.contains(marker)) {
                    return BOOL(1);
                }

                let needle = PREVIEW_NEEDLE.with(|n| n.borrow().clone());
                let app_hint = PREVIEW_APP_HINT.with(|a| a.borrow().clone());
                let mut score = 0;
                if lower.contains(&needle) {
                    score += 100 + needle.len() as i32;
                } else {
                    for word in needle.split_whitespace().take(6) {
                        if word.len() >= 4 && lower.contains(word) {
                            score += 12;
                        }
                    }
                }
                if !app_hint.is_empty() && lower.contains(&app_hint) {
                    score += 20;
                }
                if lower.contains("youtube") {
                    score += 10;
                }
                if GetForegroundWindow() == hwnd {
                    score += 120;
                }
                if score <= 0 {
                    return BOOL(1);
                }

                let mut best = best_slot.borrow_mut();
                let replace = best.map(|(_, s)| score > s).unwrap_or(true);
                if replace {
                    *best = Some((hwnd.0 as i64, score));
                }
                BOOL(1)
            })
        }

        let _ = unsafe { EnumWindows(Some(enum_window), LPARAM(0)) };
        PREVIEW_BEST.with(|slot| slot.borrow().map(|(hwnd, _)| hwnd))
    }

    fn run_powershell(script: &str) -> Result<String, String> {
        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("powershell"), 0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| format!("PowerShell failed: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if stderr.is_empty() { stdout } else { stderr };
            if detail.is_empty() {
                return Err("PowerShell command failed".into());
            }
            return Err(detail);
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn snapshot_quick() -> SystemControlsSnapshot {
        let (volume, muted) = crate::audio_endpoint::get_master_volume().unwrap_or((0.5, false));
        SystemControlsSnapshot {
            volume,
            muted,
            brightness: None,
            media: None,
        }
    }

    pub fn snapshot() -> SystemControlsSnapshot {
        let brightness_script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$b = (Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1).CurrentBrightness
if ($null -eq $b) { 'null' } else { [string]$b }
"#;

        let (volume, muted) = crate::audio_endpoint::get_master_volume().unwrap_or((0.5, false));

        let brightness = run_powershell(brightness_script)
            .ok()
            .and_then(|t| {
                if t == "null" || t.is_empty() {
                    None
                } else {
                    t.parse::<u8>().ok()
                }
            });

        let media = super::media_cached(std::time::Duration::from_millis(1500));

        SystemControlsSnapshot {
            volume,
            muted,
            brightness,
            media,
        }
    }

    pub fn set_volume(level: f32) -> Result<(), String> {
        crate::audio_endpoint::set_master_volume(level)
    }

    pub fn set_mute(muted: bool) -> Result<(), String> {
        crate::audio_endpoint::set_master_mute(muted)
    }

    pub fn set_brightness(level: u8) -> Result<(), String> {
        let level = level.clamp(1, 100);
        let script = format!(
            r#"
$ErrorActionPreference = 'Stop'
$methods = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Select-Object -First 1
if (-not $methods) {{ throw 'Brightness control not available on this display' }}
Invoke-CimMethod -InputObject $methods -MethodName WmiSetBrightness -Arguments @{{ Timeout = 1; Brightness = {level} }} | Out-Null
"#
        );
        run_powershell(&script).map(|_| ())
    }

    pub fn power_action(action: &str) -> Result<(), String> {
        let script = match action.trim().to_ascii_lowercase().as_str() {
            "lock" => "rundll32.exe user32.dll,LockWorkStation",
            "sleep" => "rundll32.exe powrprof.dll,SetSuspendState 0,1,0",
            "restart" => "shutdown /r /t 0",
            "shutdown" | "shut-down" => "shutdown /s /t 0",
            "logout" | "sign-out" | "signout" => "shutdown /l",
            other => return Err(format!("Unknown power action: {other}")),
        };
        std::os::windows::process::CommandExt::creation_flags(&mut Command::new("cmd"), 0x0800_0000)
            .args(["/C", script])
            .spawn()
            .map_err(|e| format!("Could not run power action: {e}"))?;
        Ok(())
    }

    pub fn media_transport(action: &str) -> Result<(), String> {
        // Straight through Windows, on the same session the bar shows.
        let lower = action.trim().to_ascii_lowercase();
        if crate::media_native::transport(&lower).is_ok() {
            super::media_forget();
            return Ok(());
        }
        let ps_action = match action.trim().to_ascii_lowercase().as_str() {
            "play" | "pause" | "toggle" => "TryTogglePlayPauseAsync",
            "next" => "TrySkipNextAsync",
            "previous" | "prev" => "TrySkipPreviousAsync",
            other => return Err(format!("Unknown media action: {other}")),
        };
        let script = format!(
            "{GSMTC_RUNTIME}
$ErrorActionPreference = 'Stop'
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$session = Pick-MediaSession $mgr
if (-not $session) {{ throw 'No media session' }}
Await ($session.{ps_action}()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionPlaybackStatus])",
            ps_action = ps_action
        );
        run_powershell(&script).map(|_| ())
    }

    thread_local! {
        /// Every app's meter on every active output, re-read every few seconds.
        static SESSION_METERS: std::cell::RefCell<(Option<std::time::Instant>, Vec<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>)> =
            const { std::cell::RefCell::new((None, Vec::new())) };
    }

    thread_local! {
        /// The default output's meter and whether it is Bluetooth, re-checked every few seconds.
        static FAST: std::cell::RefCell<(Option<std::time::Instant>, Option<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>, bool)> =
            const { std::cell::RefCell::new((None, None, false)) };
    }

    pub fn fast_level() -> (f32, bool) {
        use windows::Win32::Foundation::PROPERTYKEY;
        use windows::Win32::Media::Audio::{eConsole, eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator};
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
        FAST.with(|cell| {
            let mut c = cell.borrow_mut();
            if c.0.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(3)) {
                let mut meter = None;
                let mut bt = false;
                unsafe {
                    if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                        if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) {
                            meter = dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok();
                            // PKEY_Device_EnumeratorName: "BTHENUM" / "BTHLEDEVICE" for Bluetooth
                            let key = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 24 };
                            if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                                if let Ok(v) = store.GetValue(&key) {
                                    if let Ok(p) = windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc(&v) {
                                        bt = p.to_string().unwrap_or_default().to_ascii_uppercase().starts_with("BTH");
                                        CoTaskMemFree(Some(p.0 as *const _));
                                    }
                                }
                            }
                        }
                    }
                }
                *c = (Some(std::time::Instant::now()), meter, bt);
            }
            let mut peak = c.1.as_ref().map(|m| unsafe { m.GetPeakValue().unwrap_or(0.0) }).unwrap_or(0.0).clamp(0.0, 1.0);
            if peak < 0.0005 {
                peak = session_peak().max(peak);
            }
            (peak, c.2)
        })
    }

    /// The loudest app on any output right now (0..1).
    fn session_peak() -> f32 {
        use windows::core::Interface;
        use windows::Win32::Media::Audio::{
            eRender, Endpoints::IAudioMeterInformation, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        };
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
        SESSION_METERS.with(|cell| {
            let mut c = cell.borrow_mut();
            let stale = c.0.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(3));
            if stale {
                let mut meters = Vec::new();
                unsafe {
                    if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                        if let Ok(devices) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                            let n = devices.GetCount().unwrap_or(0);
                            for i in 0..n {
                                let Ok(dev) = devices.Item(i) else { continue };
                                let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                                let Ok(list) = mgr.GetSessionEnumerator() else { continue };
                                let count = list.GetCount().unwrap_or(0);
                                for j in 0..count {
                                    if let Ok(session) = list.GetSession(j) {
                                        if let Ok(m) = session.cast::<IAudioMeterInformation>() {
                                            meters.push(m);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                *c = (Some(std::time::Instant::now()), meters);
            }
            c.1.iter().map(|m| unsafe { m.GetPeakValue().unwrap_or(0.0) }).fold(0.0f32, f32::max).clamp(0.0, 1.0)
        })
    }

    pub fn fetch_audio_meter() -> super::AudioMeterSnapshot {
        use super::AudioMeterSnapshot;
        use windows::Win32::Media::Audio::{
            Endpoints::IAudioMeterInformation, eConsole, eRender, MMDeviceEnumerator,
            IMMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        const BAR_COUNT: usize = 5;

        unsafe {
            let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return AudioMeterSnapshot {
                    peak: 0.0,
                    channels: vec![0.0; BAR_COUNT],
                };
            };
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
                return AudioMeterSnapshot {
                    peak: 0.0,
                    channels: vec![0.0; BAR_COUNT],
                };
            };
            let Ok(meter) = device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) else {
                return AudioMeterSnapshot {
                    peak: 0.0,
                    channels: vec![0.0; BAR_COUNT],
                };
            };

            let mut peak = meter.GetPeakValue().unwrap_or(0.0).clamp(0.0, 1.0);
            // Bluetooth earphones on Intel Smart Sound (and other "offloaded" outputs)
            // leave the speaker's own meter at 0 while music plays; each app's meter on
            // each output still follows the sound, so take the loudest of those.
            if peak < 0.0005 {
                peak = session_peak().max(peak);
            }
            let mut channels = Vec::with_capacity(BAR_COUNT);
            if let Ok(count) = meter.GetMeteringChannelCount() {
                let count = count.min(BAR_COUNT as u32) as usize;
                if count > 0 {
                    let mut raw = vec![0f32; count];
                    if meter.GetChannelsPeakValues(&mut raw).is_ok() {
                        channels.extend(raw.into_iter().map(|v| v.clamp(0.0, 1.0)));
                    }
                }
            }

            while channels.len() < BAR_COUNT {
                let idx = channels.len();
                let spread = 0.72 + 0.28 * ((idx as f32 + 1.0) / BAR_COUNT as f32);
                channels.push((peak * spread).clamp(0.0, 1.0));
            }

            AudioMeterSnapshot {
                peak,
                channels: channels.into_iter().take(BAR_COUNT).collect(),
            }
        }
    }
}
