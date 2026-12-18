#[cfg(windows)]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt as _;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemNotificationBadge {
    pub app_id: String,
    pub app_name: String,
    pub count: u32,
    pub icon: Option<String>,
    pub notification_ids: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_body: Option<String>,
    /// The newest notifications of this app (up to 12, newest first).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<RecentToast>,
}

/// One notification waiting in the notification centre.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentToast {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    /// The attribution line: browsers put the site there, Phone Link the phone app.
    #[serde(default)]
    pub attr: Option<String>,
    /// When it arrived (unix seconds).
    #[serde(default)]
    pub time: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemNotificationsSnapshot {
    pub access: String,
    pub badges: Vec<SystemNotificationBadge>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsSnapshot {
    access: String,
    notifications: Vec<PsGroup>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsGroup {
    app_id: String,
    app_name: String,
    count: u32,
    notification_ids: Vec<u32>,
    exe_path: Option<String>,
    latest_title: Option<String>,
    latest_body: Option<String>,
    #[serde(default)]
    recent: Vec<RecentToast>,
}

/// The last read, shared by the web shell and the native island.
static CACHE: std::sync::Mutex<Option<(std::time::Instant, SystemNotificationsSnapshot)>> = std::sync::Mutex::new(None);

/// The notification store's fingerprint (sizes and change times of Windows' notification
/// database and its journal): it changes when a notification arrives or goes away.
fn store_mark() -> Option<(u64, u64, u64, u64)> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft\\Windows\\Notifications");
    let stamp = |name: &str| {
        std::fs::metadata(dir.join(name)).ok().map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)))
    };
    let (a, b) = stamp("wpndatabase.db")?;
    let (c, d) = stamp("wpndatabase.db-wal").unwrap_or((0, 0));
    Some((a, b, c, d))
}

static MARK: std::sync::Mutex<Option<(u64, u64, u64, u64)>> = std::sync::Mutex::new(None);

/// Badges, read again only when Windows' notification store changed since the last read
/// (a file check, nearly free) or the last read is older than `max_age`. Reading them is
/// what costs (see `windows_impl::print_for_parent`), so this can be asked every second
/// or two.
pub fn notifications_if_changed(max_age: std::time::Duration) -> SystemNotificationsSnapshot {
    let mark = store_mark();
    let same = mark.is_some() && MARK.lock().ok().is_some_and(|m| *m == mark);
    if same {
        if let Ok(cache) = CACHE.lock() {
            if let Some((at, snap)) = cache.as_ref() {
                if at.elapsed() < max_age {
                    return snap.clone();
                }
            }
        }
    }
    let snap = fetch_notifications();
    if let Ok(mut m) = MARK.lock() {
        *m = mark;
    }
    snap
}

/// Badges, reusing a read younger than `max_age`.
pub fn notifications_cached(max_age: std::time::Duration) -> SystemNotificationsSnapshot {
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, snap)) = cache.as_ref() {
            if at.elapsed() < max_age {
                return snap.clone();
            }
        }
    }
    fetch_notifications()
}

/// The last read, without reading again (None before the first one).
pub fn peek() -> Option<SystemNotificationsSnapshot> {
    // LUCENT_PROBE_NOTIF=1: made-up notifications (to test the centre without real messages)
    if std::env::var("LUCENT_PROBE_NOTIF").is_ok_and(|v| v == "1") {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let t = |id: u32, title: &str, body: &str, ago: i64| RecentToast { id, title: Some(title.into()), body: Some(body.into()), attr: None, time: Some(now - ago) };
        let g = |id: &str, name: &str, recent: Vec<RecentToast>, count: u32| SystemNotificationBadge {
            app_id: id.into(),
            app_name: name.into(),
            count,
            icon: None,
            notification_ids: recent.iter().map(|r| r.id).collect(),
            latest_title: None,
            latest_body: None,
            recent,
        };
        return Some(SystemNotificationsSnapshot {
            access: "allowed".into(),
            badges: vec![
                g("Sample.Chat", "Chat app", vec![t(1, "Sample contact", "Sample message, just for testing", 40), t(2, "Another sample", "A second test line", 600)], 5),
                g("Sample.Mail", "Mail", vec![t(3, "Weekly report", "Your test report is ready", 3_700)], 1),
                g("Sample.Store", "Store", vec![t(4, "Updates installed", "3 apps were updated", 90_000)], 1),
            ],
        });
    }
    CACHE.lock().ok()?.as_ref().map(|(_, s)| s.clone())
}

/// Opens the app a notification came from.
pub fn open_app(app_id: &str) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{app_id}")).creation_flags(CREATE_NO_WINDOW).spawn();
    }
}

#[tauri::command]
pub fn get_system_notifications() -> SystemNotificationsSnapshot {
    // Badges only show in desktop mode; outside it, answer from the last read.
    if !crate::native::desktop_active() {
        if let Ok(cache) = CACHE.lock() {
            if let Some((_, snap)) = cache.as_ref() {
                return snap.clone();
            }
        }
        return SystemNotificationsSnapshot { access: "idle".into(), badges: Vec::new() };
    }
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, snap)) = cache.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(6) {
                return snap.clone();
            }
        }
    }
    fetch_notifications()
}

fn fetch_notifications() -> SystemNotificationsSnapshot {
    #[cfg(windows)]
    {
        let snap = windows_impl::fetch();
        if let Ok(mut cache) = CACHE.lock() {
            *cache = Some((std::time::Instant::now(), snap.clone()));
        }
        return snap;
    }
    #[cfg(not(windows))]
    {
        SystemNotificationsSnapshot {
            access: "unsupported".into(),
            badges: Vec::new(),
        }
    }
}

/// The icon Windows has for an app id (its notification registration), as a data URI.
pub fn icon_for_app_id(app_id: &str) -> Option<String> {
    #[cfg(windows)]
    {
        return windows_impl::icon_for_aumid(app_id, None);
    }
    #[cfg(not(windows))]
    {
        let _ = app_id;
        None
    }
}

#[tauri::command]
pub fn request_system_notification_access() -> String {
    #[cfg(windows)]
    {
        return windows_impl::request_access();
    }
    #[cfg(not(windows))]
    {
        "unsupported".into()
    }
}

#[tauri::command]
pub fn clear_system_app_notifications(app_id: String, notification_ids: Vec<u32>) -> Result<(), String> {
    #[cfg(windows)]
    {
        return windows_impl::clear_notifications(&app_id, &notification_ids);
    }
    #[cfg(not(windows))]
    {
        let _ = (app_id, notification_ids);
        Err("System notifications are only supported on Windows".into())
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::collections::HashMap;
    use std::process::Command;
    use std::sync::{LazyLock, Mutex};

    static ICON_CACHE: LazyLock<Mutex<HashMap<String, Option<String>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));

    const GSMTC_RUNTIME: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1
} | Select-Object -First 1
function Await($WinRtTask, $ResultType) {
  if (-not $asTask) { return $null }
  $net = $asTask.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
  $net.Wait(-1) | Out-Null
  $net.Result
}
[Windows.UI.Notifications.Management.UserNotificationListener, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.UI.Notifications.Management.NotificationKinds, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.UI.Notifications.UserNotification, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.ApplicationModel.AppInfo, Windows.ApplicationModel, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType=WindowsRuntime] | Out-Null
function Get-ToastLines($notification) {
  $title = $null
  $body = $null
  $attr = $null
  try {
    $xmlDoc = New-Object Windows.Data.Xml.Dom.XmlDocument
    $xmlDoc.LoadXml($notification.Notification.Content.GetXml())
    $texts = @()
    foreach ($el in @($xmlDoc.GetElementsByTagName('text'))) {
      $t = [string]$el.InnerText.Trim()
      if (-not $t) { continue }
      if ([string]$el.GetAttribute('placement') -eq 'attribution') { $attr = $t } else { $texts += $t }
    }
    if ($texts.Count -gt 0) { $title = $texts[0] }
    if ($texts.Count -gt 1) { $body = ($texts[1..($texts.Count - 1)] -join ' ') }
  } catch {}
  return @{ title = $title; body = $body; attr = $attr }
}
function Get-AumidExe($appId) {
  if ([string]::IsNullOrWhiteSpace($appId)) { return $null }
  try {
    $app = [Windows.ApplicationModel.AppInfo]::GetFromAppUserModelId($appId)
    if ($app) {
      $path = [string]$app.ExecutablePath
      if (-not [string]::IsNullOrWhiteSpace($path)) { return $path }
    }
  } catch {}
  return $null
}
"#;

    const LIST_BODY: &str = r#"
$listener = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
$access = Await ($listener.RequestAccessAsync()) ([Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus])
$accessStr = [string]$access
if ($accessStr -ne 'Allowed') {
  @{ access = $accessStr; notifications = @() } | ConvertTo-Json -Compress
  exit 0
}
$kinds = [Windows.UI.Notifications.Management.NotificationKinds]::Toast
$list = Await ($listener.GetNotificationsAsync($kinds)) ([Windows.Foundation.Collections.IVectorView[Windows.UI.Notifications.UserNotification]])
$groups = @{}
if ($list) {
  for ($i = 0; $i -lt $list.Size; $i++) {
    try {
      $n = $list.GetAt($i)
      $appId = [string]$n.AppInfo.AppUserModelId
      if ([string]::IsNullOrWhiteSpace($appId)) { continue }
      $appName = [string]$n.AppInfo.DisplayInfo.DisplayName
      if ([string]::IsNullOrWhiteSpace($appName)) { $appName = $appId }
      if (-not $groups.ContainsKey($appId)) {
        $groups[$appId] = @{
          appId = $appId
          appName = $appName
          count = 0
          notificationIds = @()
          exePath = (Get-AumidExe $appId)
          latestTitle = $null
          latestBody = $null
          latestId = 0
          recent = @()
        }
      }
      $groups[$appId].count++
      $nid = [uint32]$n.Id
      $groups[$appId].notificationIds += $nid
      $lines = Get-ToastLines $n
      $short = $lines.body
      if ($short -and $short.Length -gt 220) { $short = $short.Substring(0, 220) }
      $when = $null
      try { $when = [int64]$n.CreationTime.ToUnixTimeSeconds() } catch {}
      $groups[$appId].recent += ,@{ id = $nid; title = $lines.title; body = $short; attr = $lines.attr; time = $when }
      if ($nid -ge [uint32]$groups[$appId].latestId) {
        $groups[$appId].latestId = $nid
        if ($lines.title) { $groups[$appId].latestTitle = $lines.title }
        if ($lines.body) { $groups[$appId].latestBody = $lines.body }
      }
    } catch {}
  }
}
foreach ($g in @($groups.Values)) { $g.recent = @($g.recent | Sort-Object { [uint32]$_.id } -Descending | Select-Object -First 12) }
@{ access = 'Allowed'; notifications = @($groups.Values) } | ConvertTo-Json -Compress -Depth 6
"#;

    const ACCESS_BODY: &str = r#"
$listener = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
$access = Await ($listener.RequestAccessAsync()) ([Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus])
[string]$access
"#;

    fn run_powershell(script: &str) -> Result<String, String> {
        let output = Command::new("powershell").creation_flags(0x0800_0000)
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

    pub fn icon_for_aumid(app_id: &str, exe_path: Option<&str>) -> Option<String> {
        if let Ok(cache) = ICON_CACHE.lock() {
            if let Some(cached) = cache.get(app_id) {
                return cached.clone();
            }
        }

        let icon = exe_path
            .and_then(|path| crate::taskbar_apps::icon_for_exe_path(path))
            .or_else(|| icon_from_aumid_registry(app_id))
            .or_else(|| crate::desktop_icons::aumid_icon_uri(app_id, 48));

        if let Ok(mut cache) = ICON_CACHE.lock() {
            cache.insert(app_id.to_string(), icon.clone());
        }
        icon
    }

    fn icon_from_aumid_registry(app_id: &str) -> Option<String> {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_VALUE_TYPE, RRF_RT_REG_SZ,
        };

        let subkey = format!("Software\\Classes\\AppUserModelId\\{app_id}");
        let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_wide.as_ptr()),
                Some(0),
                KEY_READ,
                &mut key,
            )
            .is_err()
            {
                return None;
            }

            let value_name: Vec<u16> = "IconUri\0".encode_utf16().collect();
            let mut buf = vec![0u16; 1024];
            let mut buf_size = (buf.len() * 2) as u32;
            let mut kind = REG_VALUE_TYPE::default();
            let result = RegGetValueW(
                key,
                PCWSTR::null(),
                PCWSTR(value_name.as_ptr()),
                RRF_RT_REG_SZ,
                Some(&mut kind),
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut buf_size),
            );
            let _ = RegCloseKey(key);
            if result.is_err() {
                return None;
            }
            let len = (buf_size as usize / 2).saturating_sub(1);
            let uri = String::from_utf16_lossy(&buf[..len]);
            let path = uri
                .trim()
                .strip_prefix("file:///")
                .or_else(|| uri.strip_prefix("file://"))
                .unwrap_or(uri.trim())
                .replace('/', "\\");
            crate::taskbar_apps::icon_for_exe_path(&path)
        }
    }

    pub fn request_access() -> String {
        run_powershell(&format!("{GSMTC_RUNTIME}{ACCESS_BODY}"))
            .unwrap_or_else(|_| "Denied".into())
    }

    /// Reads the notification centre through the Windows API directly (no PowerShell
    /// process, so it is cheap enough to do every few seconds). None: not allowed yet, or
    /// the API failed — the PowerShell read (which can ask for access) runs instead.
    fn read_native() -> Option<PsSnapshot> {
        std::thread::spawn(|| -> Option<PsSnapshot> {
            use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
            use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let listener = UserNotificationListener::Current().ok()?;
            if listener.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
                return None;
            }
            let list = listener.GetNotificationsAsync(NotificationKinds::Toast).ok()?.get().ok()?;
            let generic = KnownNotificationBindings::ToastGeneric().ok()?;
            // (app id) → group, in arrival order
            let mut groups: Vec<PsGroup> = Vec::new();
            for n in list {
                let Ok(info) = n.AppInfo() else { continue };
                let app_id = info.AppUserModelId().map(|s| s.to_string()).unwrap_or_default();
                if app_id.trim().is_empty() {
                    continue;
                }
                let app_name = info.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
                let id = n.Id().unwrap_or(0);
                let time = n.CreationTime().ok().map(|t| (t.UniversalTime - 116_444_736_000_000_000) / 10_000_000);
                let mut texts: Vec<String> = n
                    .Notification()
                    .and_then(|x| x.Visual())
                    .and_then(|v| v.GetBinding(&generic).or_else(|_| v.Bindings().and_then(|b| b.GetAt(0))))
                    .and_then(|b| b.GetTextElements())
                    .map(|els| els.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().trim().to_string()).filter(|t| !t.is_empty()).collect())
                    .unwrap_or_default();
                // a site name at the end ("web.whatsapp.com") is the attribution line
                let attr = if texts.len() >= 2 && texts.last().is_some_and(|t| !t.contains(' ') && t.contains('.')) { texts.pop() } else { None };
                let title = texts.first().cloned();
                let body = (texts.len() > 1).then(|| texts[1..].join(" ")).map(|b| b.chars().take(220).collect::<String>());
                let g = match groups.iter_mut().position(|g| g.app_id == app_id) {
                    Some(i) => &mut groups[i],
                    None => {
                        groups.push(PsGroup {
                            app_id: app_id.clone(),
                            app_name: if app_name.is_empty() { app_id.clone() } else { app_name },
                            count: 0,
                            notification_ids: Vec::new(),
                            exe_path: None,
                            latest_title: None,
                            latest_body: None,
                            recent: Vec::new(),
                        });
                        groups.last_mut().unwrap()
                    }
                };
                g.count += 1;
                g.notification_ids.push(id);
                g.recent.push(RecentToast { id, title, body, attr, time });
            }
            for g in &mut groups {
                g.recent.sort_by(|a, b| b.id.cmp(&a.id));
                g.recent.truncate(12);
                g.latest_title = g.recent.first().and_then(|t| t.title.clone());
                g.latest_body = g.recent.first().and_then(|t| t.body.clone());
            }
            Some(PsSnapshot { access: "Allowed".into(), notifications: groups })
        })
        .join()
        .ok()
        .flatten()
    }

    /// `desktop-hub.exe --read-notifications`: reads them, prints them (JSON) and exits.
    /// Windows loads every notification's full contents (pictures, links) into the
    /// process that asks, and that memory never comes back; asked from this short run,
    /// it all goes away when it ends.
    pub fn print_for_parent() {
        if let Some(snap) = read_native() {
            println!("{}", serde_json::to_string(&snap).unwrap_or_default());
        }
    }

    /// Reads them through a short run of this program (see `print_for_parent`).
    fn fetch_via_helper() -> Option<SystemNotificationsSnapshot> {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let exe = std::env::current_exe().ok()?;
        let out = std::process::Command::new(exe).arg("--read-notifications").creation_flags(CREATE_NO_WINDOW).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let parsed: PsSnapshot = serde_json::from_str(text.trim()).ok()?;
        Some(snapshot_from(parsed))
    }

    pub fn fetch() -> SystemNotificationsSnapshot {
        if let Some(snap) = fetch_via_helper() {
            return snap;
        }
        // the helper couldn't run: read them here
        if let Some(snap) = read_native() {
            return snapshot_from(snap);
        }
        let parsed = run_powershell(&format!("{GSMTC_RUNTIME}{LIST_BODY}"))
            .ok()
            .and_then(|text| serde_json::from_str::<PsSnapshot>(&text).ok());

        let Some(parsed) = parsed else {
            return SystemNotificationsSnapshot {
                access: "Denied".into(),
                badges: Vec::new(),
            };
        };

        snapshot_from(parsed)
    }

    fn snapshot_from(parsed: PsSnapshot) -> SystemNotificationsSnapshot {
        let badges = parsed
            .notifications
            .into_iter()
            .filter(|group| group.count > 0)
            .map(|group| {
                let icon = icon_for_aumid(&group.app_id, group.exe_path.as_deref());
                SystemNotificationBadge {
                    app_id: group.app_id,
                    app_name: group.app_name,
                    count: group.count,
                    icon,
                    notification_ids: group.notification_ids,
                    latest_title: group.latest_title,
                    latest_body: group.latest_body,
                    recent: group.recent,
                }
            })
            .collect();

        SystemNotificationsSnapshot {
            access: parsed.access,
            badges,
        }
    }

    pub fn clear_notifications(_app_id: &str, notification_ids: &[u32]) -> Result<(), String> {
        if notification_ids.is_empty() {
            return Ok(());
        }
        let ids = notification_ids.to_vec();
        let native = std::thread::spawn(move || -> bool {
            use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let Ok(l) = UserNotificationListener::Current() else { return false };
            if l.GetAccessStatus().ok() != Some(UserNotificationListenerAccessStatus::Allowed) {
                return false;
            }
            for id in ids {
                let _ = l.RemoveNotification(id);
            }
            true
        })
        .join()
        .unwrap_or(false);
        if native {
            return Ok(());
        }
        let ids = notification_ids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let body = format!(
            r#"
$listener = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
$ids = @({ids})
foreach ($id in $ids) {{
  try {{ [void]$listener.RemoveNotification([uint32]$id) }} catch {{}}
}}
"#
        );
        run_powershell(&format!("{GSMTC_RUNTIME}{body}"))?;
        Ok(())
    }
}

/// `--read-notifications`: print them for the main program and exit (see `print_for_parent`).
pub fn try_cli() -> bool {
    if !std::env::args().any(|a| a == "--read-notifications") {
        return false;
    }
    #[cfg(windows)]
    windows_impl::print_for_parent();
    true
}
