#[cfg(windows)]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt as _;
use serde::{Deserialize, Serialize};
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkStatus {
    pub connected: bool,
    pub wifi: bool,
    pub ssid: Option<String>,
    pub signal: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: Option<u8>,
    pub secured: bool,
    pub connected: bool,
    pub saved: bool,
    pub in_range: bool,
    pub auth: Option<String>,
    pub encryption: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiSnapshot {
    pub current: NetworkStatus,
    pub networks: Vec<WifiNetwork>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothDevice {
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothStatus {
    pub available: bool,
    pub enabled: bool,
    pub devices: Vec<BluetoothDevice>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectivityLink {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    pub toggleable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectivitySnapshot {
    pub wifi: WifiSnapshot,
    pub wifi_enabled: bool,
    pub bluetooth: BluetoothStatus,
    pub links: Vec<ConnectivityLink>,
}

struct LinkStates {
    hotspot_on: bool,
    airplane_on: bool,
    vpn_connected: bool,
    vpn_name: Option<String>,
    ethernet_connected: bool,
    ethernet_enabled: bool,
    nearby_on: bool,
}

/// The menu bar polls these every few seconds and each one shells out to `netsh` or
/// PowerShell. Sync commands run on the main thread, where that child process would
/// stall every window, so they run on the blocking pool instead.
async fn off_main_thread<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_network_status() -> Result<NetworkStatus, String> {
    off_main_thread(network_status).await
}

pub(crate) fn network_status() -> NetworkStatus {
    #[cfg(windows)]
    {
        return windows_impl::status();
    }
    #[cfg(not(windows))]
    {
        NetworkStatus {
            connected: true,
            wifi: false,
            ssid: None,
            signal: None,
        }
    }
}

#[tauri::command]
pub async fn list_wifi_networks() -> Result<WifiSnapshot, String> {
    off_main_thread(wifi_snapshot).await
}

fn wifi_snapshot() -> WifiSnapshot {
    #[cfg(windows)]
    {
        return windows_impl::wifi_snapshot();
    }
    #[cfg(not(windows))]
    {
        WifiSnapshot {
            current: network_status(),
            networks: Vec::new(),
        }
    }
}

#[tauri::command]
pub fn connect_wifi(
    app: tauri::AppHandle,
    ssid: String,
    password: Option<String>,
) -> Result<(), String> {
    let ssid = ssid.trim().to_string();
    if ssid.is_empty() {
        return Err("Network name is empty".into());
    }
    let password = password
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty());
    #[cfg(windows)]
    {
        return windows_impl::connect_wifi(&app, &ssid, password.as_deref());
    }
    #[cfg(not(windows))]
    {
        let _ = (app, password);
        Err("Wi‑Fi connect is only supported on Windows".into())
    }
}

#[tauri::command]
pub fn open_wifi_settings(app: tauri::AppHandle) -> Result<(), String> {
    open_connectivity_setting(app, "wifi".into())
}

#[tauri::command]
pub async fn get_connectivity_panel() -> Result<ConnectivitySnapshot, String> {
    off_main_thread(connectivity_snapshot).await
}

/// What the bar's status chip shows, read straight from Windows (no `netsh`), so it
/// is cheap enough to read every couple of seconds.
#[derive(Debug, Clone, Default)]
pub struct NetQuick {
    pub connected: bool,
    pub internet: bool,
    pub wifi: bool,
    pub ssid: Option<String>,
    /// Signal strength 0–5, for Wi-Fi.
    pub bars: u8,
}

pub fn quick_net() -> NetQuick {
    #[cfg(windows)]
    {
        use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
        let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
            return NetQuick::default();
        };
        let level = profile.GetNetworkConnectivityLevel().unwrap_or(NetworkConnectivityLevel::None);
        let wifi = profile.IsWlanConnectionProfile().unwrap_or(false);
        let ssid = if wifi {
            profile
                .WlanConnectionProfileDetails()
                .and_then(|d| d.GetConnectedSsid())
                .map(|s| s.to_string())
                .ok()
                .filter(|s| !s.is_empty())
        } else {
            None
        };
        let bars = profile.GetSignalBars().and_then(|v| v.Value()).unwrap_or(if wifi { 3 } else { 0 });
        return NetQuick {
            connected: level != NetworkConnectivityLevel::None,
            internet: level == NetworkConnectivityLevel::InternetAccess,
            wifi,
            ssid,
            bars,
        };
    }
    #[cfg(not(windows))]
    NetQuick { connected: true, internet: true, ..Default::default() }
}

pub fn connectivity_snapshot() -> ConnectivitySnapshot {
    #[cfg(windows)]
    {
        return windows_impl::connectivity_snapshot();
    }
    #[cfg(not(windows))]
    {
        ConnectivitySnapshot {
            wifi: wifi_snapshot(),
            wifi_enabled: true,
            bluetooth: BluetoothStatus {
                available: false,
                enabled: false,
                devices: Vec::new(),
            },
            links: build_links(&LinkStates {
                hotspot_on: false,
                airplane_on: false,
                vpn_connected: false,
                vpn_name: None,
                ethernet_connected: false,
                ethernet_enabled: false,
                nearby_on: false,
            }),
        }
    }
}

#[tauri::command]
pub async fn set_connectivity_toggle(setting: String, enabled: bool) -> Result<ConnectivitySnapshot, String> {
    off_main_thread(move || apply_connectivity_toggle(&setting, enabled)).await?
}

pub fn apply_connectivity_toggle(setting: &str, enabled: bool) -> Result<ConnectivitySnapshot, String> {
    #[cfg(windows)]
    {
        windows_impl::set_connectivity_toggle(setting, enabled)?;
        std::thread::sleep(std::time::Duration::from_millis(450));
        return Ok(windows_impl::connectivity_snapshot());
    }
    #[cfg(not(windows))]
    {
        let _ = (setting, enabled);
        Err("Connectivity toggles are only supported on Windows".into())
    }
}

#[tauri::command]
pub fn launch_connectivity_action(setting: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        return windows_impl::launch_connectivity_action(&setting);
    }
    #[cfg(not(windows))]
    {
        let _ = setting;
        Err("Connectivity actions are only supported on Windows".into())
    }
}

#[tauri::command]
pub fn open_connectivity_setting(app: tauri::AppHandle, setting: String) -> Result<(), String> {
    let uri = match setting.trim().to_ascii_lowercase().as_str() {
        "wifi" => "ms-settings:network-wifi",
        "bluetooth" => "ms-settings:bluetooth",
        "screenshare" | "screen-share" | "project" | "cast" => "ms-settings:project",
        "hotspot" | "mobile-hotspot" => "ms-settings:network-mobilehotspot",
        "airplane" | "airplane-mode" => "ms-settings:network-airplanemode",
        "vpn" => "ms-settings:network-vpn",
        "ethernet" => "ms-settings:network-ethernet",
        "nearby" | "nearby-sharing" => "ms-settings:sharedexperiences",
        "network" | "network-status" => "ms-settings:network-status",
        other => return Err(format!("Unknown connectivity setting: {other}")),
    };
    app.opener()
        .open_url(uri, None::<&str>)
        .map_err(|e| format!("Could not open settings: {e}"))
}

fn build_links(states: &LinkStates) -> Vec<ConnectivityLink> {
    let ethernet_detail = if !states.ethernet_enabled {
        "Adapter off".to_string()
    } else if states.ethernet_connected {
        "Connected".to_string()
    } else {
        "Not connected".to_string()
    };
    let vpn_detail = if states.vpn_connected {
        states
            .vpn_name
            .clone()
            .unwrap_or_else(|| "Connected".into())
    } else {
        "Not connected".to_string()
    };
    vec![
        ConnectivityLink {
            id: "screenshare".into(),
            label: "Screen Sharing".into(),
            detail: Some("Connect to wireless display".into()),
            enabled: None,
            toggleable: false,
        },
        ConnectivityLink {
            id: "hotspot".into(),
            label: "Mobile Hotspot".into(),
            detail: None,
            enabled: Some(states.hotspot_on),
            toggleable: true,
        },
        ConnectivityLink {
            id: "airplane".into(),
            label: "Airplane Mode".into(),
            detail: None,
            enabled: Some(states.airplane_on),
            toggleable: true,
        },
        ConnectivityLink {
            id: "vpn".into(),
            label: "VPN".into(),
            detail: Some(vpn_detail),
            enabled: Some(states.vpn_connected),
            toggleable: true,
        },
        ConnectivityLink {
            id: "ethernet".into(),
            label: "Ethernet".into(),
            detail: Some(ethernet_detail),
            enabled: Some(states.ethernet_enabled),
            toggleable: true,
        },
        ConnectivityLink {
            id: "nearby".into(),
            label: "Nearby Sharing".into(),
            detail: None,
            enabled: Some(states.nearby_on),
            toggleable: true,
        },
        ConnectivityLink {
            id: "network".into(),
            label: "Network Settings".into(),
            detail: Some("Open all network settings".into()),
            enabled: None,
            toggleable: false,
        },
    ]
}

#[tauri::command]
pub fn open_system_search(app: tauri::AppHandle, query: Option<String>) -> Result<(), String> {
    let target = match query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(q) => format!("ms-search:{q}"),
        None => "ms-search:".into(),
    };
    app.opener()
        .open_url(&target, None::<&str>)
        .map_err(|e| format!("Could not open search: {e}"))
}

#[cfg(windows)]
mod windows_impl {
    use super::{
        BluetoothDevice, BluetoothStatus, ConnectivitySnapshot, LinkStates, NetworkStatus,
        WifiNetwork, WifiSnapshot, build_links,
    };
    use std::collections::HashMap;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use tauri::AppHandle;

    struct ProfileCache {
        loaded_at: Instant,
        profiles: Vec<SavedProfile>,
    }

    static PROFILE_CACHE: Mutex<Option<ProfileCache>> = Mutex::new(None);
    const PROFILE_CACHE_TTL: Duration = Duration::from_secs(45);

    #[derive(Debug, Clone)]
    struct SavedProfile {
        profile_name: String,
        ssid: String,
    }

    pub fn status() -> NetworkStatus {
        if let Some(wifi) = wifi_from_netsh() {
            return wifi;
        }
        if ethernet_from_netsh() {
            return NetworkStatus {
                connected: true,
                wifi: false,
                ssid: None,
                signal: None,
            };
        }
        NetworkStatus {
            connected: false,
            wifi: false,
            ssid: None,
            signal: None,
        }
    }

    fn invalidate_profile_cache() {
        if let Ok(mut cache) = PROFILE_CACHE.lock() {
            *cache = None;
        }
    }

    pub fn wifi_snapshot() -> WifiSnapshot {
        let current = status();
        let profiles = load_saved_profiles_cached();
        let mut networks = scan_wifi_networks();
        apply_saved_and_connected(&mut networks, &profiles, &current);

        for profile in &profiles {
            if networks
                .iter()
                .any(|n| ssid_eq(&n.ssid, &profile.ssid))
            {
                continue;
            }
            let connected = current
                .ssid
                .as_ref()
                .map(|s| ssid_eq(s, &profile.ssid))
                .unwrap_or(false);
            networks.push(WifiNetwork {
                ssid: profile.ssid.clone(),
                signal: None,
                secured: true,
                connected,
                saved: true,
                in_range: false,
                auth: None,
                encryption: None,
            });
        }

        networks.sort_by(|a, b| {
            b.connected
                .cmp(&a.connected)
                .then(b.saved.cmp(&a.saved))
                .then(b.in_range.cmp(&a.in_range))
                .then(b.signal.unwrap_or(0).cmp(&a.signal.unwrap_or(0)))
                .then(a.ssid.cmp(&b.ssid))
        });
        WifiSnapshot { current, networks }
    }

    fn apply_saved_and_connected(
        networks: &mut [WifiNetwork],
        profiles: &[SavedProfile],
        current: &NetworkStatus,
    ) {
        for net in networks.iter_mut() {
            net.in_range = true;
            net.saved = profile_for_ssid(profiles, &net.ssid).is_some();
            net.connected = current
                .ssid
                .as_ref()
                .map(|s| ssid_eq(s, &net.ssid))
                .unwrap_or(false);
        }
    }

    pub fn connect_wifi(_app: &AppHandle, ssid: &str, password: Option<&str>) -> Result<(), String> {
        let profiles = load_saved_profiles_cached();
        if let Some(profile) = profile_for_ssid(&profiles, ssid) {
            let result = connect_with_profile(&profile.profile_name, &profile.ssid);
            if result.is_ok() {
                invalidate_profile_cache();
            }
            return result;
        }

        let scanned = scan_wifi_networks();
        let network = scanned
            .iter()
            .find(|n| ssid_eq(&n.ssid, ssid))
            .cloned();

        let Some(net) = network else {
            return Err(format!(
                "“{ssid}” was not found — move closer or pick a saved network"
            ));
        };

        if net.connected {
            return Ok(());
        }

        if net.secured {
            let Some(password) = password else {
                return Err(format!("Password required for “{ssid}”"));
            };
            add_wifi_profile(&net, Some(password))?;
            invalidate_profile_cache();
            let profiles = load_saved_profiles_cached();
            let profile = profile_for_ssid(&profiles, ssid)
                .ok_or_else(|| format!("Profile for “{ssid}” was not saved"))?;
            connect_with_profile(&profile.profile_name, &profile.ssid)
        } else {
            add_wifi_profile(&net, None)?;
            invalidate_profile_cache();
            connect_with_profile(ssid, ssid)
        }
    }

    fn connect_with_profile(profile_name: &str, ssid: &str) -> Result<(), String> {
        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000)
            .args([
                "wlan",
                "connect",
                &format!("name={profile_name}"),
                &format!("ssid={ssid}"),
            ])
            .output()
            .map_err(|e| format!("Could not run netsh: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "Could not connect to “{ssid}”. {} {}",
            stdout.trim(),
            stderr.trim()
        )
        .trim()
        .to_string())
    }

    fn load_saved_profiles_cached() -> Vec<SavedProfile> {
        if let Ok(cache) = PROFILE_CACHE.lock() {
            if let Some(entry) = cache.as_ref() {
                if entry.loaded_at.elapsed() < PROFILE_CACHE_TTL {
                    return entry.profiles.clone();
                }
            }
        }
        let profiles = load_saved_profiles_uncached();
        if let Ok(mut cache) = PROFILE_CACHE.lock() {
            *cache = Some(ProfileCache {
                loaded_at: Instant::now(),
                profiles: profiles.clone(),
            });
        }
        profiles
    }

    fn load_saved_profiles_uncached() -> Vec<SavedProfile> {
        list_profile_names()
            .into_iter()
            .filter_map(|profile_name| {
                let ssid = profile_ssid(&profile_name)?;
                Some(SavedProfile { profile_name, ssid })
            })
            .collect()
    }

    fn list_profile_names() -> Vec<String> {
        let output = match std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000).args(["wlan", "show", "profiles"]).output() {
            Ok(out) if out.status.success() => out,
            _ => return Vec::new(),
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let mut names = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if !trimmed.contains("Profile") || !trimmed.contains(':') {
                continue;
            }
            let Some((_, name)) = trimmed.rsplit_once(':') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() || name.eq_ignore_ascii_case("<None>") {
                continue;
            }
            if trimmed.contains("Profiles on interface") || trimmed.contains("Group policy") {
                continue;
            }
            if !names.iter().any(|n: &String| n.eq_ignore_ascii_case(name)) {
                names.push(name.to_string());
            }
        }
        names
    }

    fn profile_ssid(profile_name: &str) -> Option<String> {
        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000)
            .args(["wlan", "show", "profile", &format!("name={profile_name}")])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let trimmed = line.trim();
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with("ssid name") {
                let rest = trimmed.split_once(':').map(|(_, v)| v.trim())?;
                return Some(rest.trim_matches('"').trim().to_string());
            }
        }
        None
    }

    fn profile_for_ssid<'a>(profiles: &'a [SavedProfile], ssid: &str) -> Option<&'a SavedProfile> {
        profiles.iter().find(|p| ssid_eq(&p.ssid, ssid) || ssid_eq(&p.profile_name, ssid))
    }

    fn ssid_eq(a: &str, b: &str) -> bool {
        a.trim().eq_ignore_ascii_case(b.trim())
    }

    fn add_wifi_profile(net: &WifiNetwork, password: Option<&str>) -> Result<(), String> {
        let (authentication, encryption) = map_auth_encryption(
            net.auth.as_deref().unwrap_or("WPA2-Personal"),
            net.encryption.as_deref().unwrap_or("CCMP"),
            net.secured,
        )?;
        if authentication.eq_ignore_ascii_case("enterprise") {
            return Err(format!(
                "“{}” uses enterprise login — use Wi‑Fi Settings",
                net.ssid
            ));
        }
        let xml = build_profile_xml(&net.ssid, &authentication, &encryption, password);
        let path = temp_profile_path(&net.ssid)?;
        fs::write(&path, xml).map_err(|e| format!("Could not write Wi‑Fi profile: {e}"))?;
        let result = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000)
            .args([
                "wlan",
                "add",
                "profile",
                &format!("filename={}", path.display()),
                "user=all",
            ])
            .output()
            .map_err(|e| format!("Could not run netsh: {e}"));
        let _ = fs::remove_file(&path);
        let output = result?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "Could not save profile for “{}”. {} {}",
            net.ssid,
            stdout.trim(),
            stderr.trim()
        )
        .trim()
        .to_string())
    }

    fn temp_profile_path(ssid: &str) -> Result<PathBuf, String> {
        let mut path = std::env::temp_dir();
        let safe: String = ssid
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(24)
            .collect();
        path.push(format!("desktop-hub-wifi-{safe}.xml"));
        Ok(path)
    }

    fn xml_escape(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    fn build_profile_xml(
        ssid: &str,
        authentication: &str,
        encryption: &str,
        password: Option<&str>,
    ) -> String {
        let ssid_xml = xml_escape(ssid);
        let auth_xml = xml_escape(authentication);
        let enc_xml = xml_escape(encryption);
        let key_block = if authentication.eq_ignore_ascii_case("open") {
            String::new()
        } else if let Some(password) = password {
            format!(
                r#"<sharedKey>
                <keyType>passPhrase</keyType>
                <protected>false</protected>
                <keyMaterial>{}</keyMaterial>
            </sharedKey>"#,
                xml_escape(password)
            )
        } else {
            String::new()
        };
        format!(
            r#"<?xml version="1.0"?>
<WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1">
    <name>{ssid_xml}</name>
    <SSIDConfig>
        <SSID>
            <name>{ssid_xml}</name>
        </SSID>
    </SSIDConfig>
    <connectionType>ESS</connectionType>
    <connectionMode>auto</connectionMode>
    <MSM>
        <security>
            <authEncryption>
                <authentication>{auth_xml}</authentication>
                <encryption>{enc_xml}</encryption>
                <useOneX>false</useOneX>
            </authEncryption>
            {key_block}
        </security>
    </MSM>
</WLANProfile>"#
        )
    }

    fn map_auth_encryption(
        auth: &str,
        encryption: &str,
        secured: bool,
    ) -> Result<(String, String), String> {
        let auth_l = auth.to_ascii_lowercase();
        let enc_l = encryption.to_ascii_lowercase();
        if !secured || auth_l.contains("open") {
            return Ok(("open".into(), "none".into()));
        }
        if auth_l.contains("enterprise") || auth_l.contains("802.1x") {
            return Ok(("enterprise".into(), "none".into()));
        }
        if auth_l.contains("wpa3") {
            return Ok(("WPA3SAE".into(), "AES".into()));
        }
        if auth_l.contains("wpa2") {
            let enc = if enc_l.contains("tkip") { "TKIP" } else { "AES" };
            return Ok(("WPA2PSK".into(), enc.into()));
        }
        if auth_l.contains("wpa") {
            let enc = if enc_l.contains("tkip") { "TKIP" } else { "AES" };
            return Ok(("WPAPSK".into(), enc.into()));
        }
        Ok(("WPA2PSK".into(), "AES".into()))
    }

    fn scan_wifi_networks() -> Vec<WifiNetwork> {
        let output = match std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000)
            .args(["wlan", "show", "networks", "mode=bssid"])
            .output()
        {
            Ok(out) if out.status.success() => out,
            _ => return Vec::new(),
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let mut map: HashMap<String, WifiNetwork> = HashMap::new();
        let mut current_ssid: Option<String> = None;

        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("SSID ") {
                if trimmed.starts_with("BSSID") {
                    continue;
                }
                if let Some(name) = rest.split_once(':').map(|(_, v)| v.trim()) {
                    if !name.is_empty() {
                        current_ssid = Some(name.to_string());
                        map.entry(name.to_string()).or_insert_with(|| WifiNetwork {
                            ssid: name.to_string(),
                            signal: None,
                            secured: true,
                            connected: false,
                            saved: false,
                            in_range: true,
                            auth: None,
                            encryption: None,
                        });
                    }
                }
            } else if let Some((key, value)) = netsh_field(trimmed) {
                let Some(entry) = current_ssid.as_ref().and_then(|ssid| map.get_mut(ssid)) else {
                    continue;
                };
                match key {
                    "Authentication" => {
                        entry.secured = !value.eq_ignore_ascii_case("open");
                        entry.auth = Some(value.to_string());
                    }
                    "Encryption" => entry.encryption = Some(value.to_string()),
                    "Signal" => {
                        if let Some(sig) = parse_signal(value) {
                            entry.signal = Some(entry.signal.map(|s| s.max(sig)).unwrap_or(sig));
                        }
                    }
                    _ => {}
                }
            }
        }

        map.into_values().collect()
    }

    /// Splits a `netsh` line such as `    State          : connected` into its key and
    /// value. The padding sits between the key and the colon, so stripping a key prefix
    /// and then a leading ':' leaves the colon in place; split on the first colon instead.
    fn netsh_field(line: &str) -> Option<(&str, &str)> {
        let (key, value) = line.split_once(':')?;
        Some((key.trim(), value.trim()))
    }

    fn parse_signal(value: &str) -> Option<u8> {
        value.trim_end_matches('%').trim().parse::<u8>().ok()
    }

    fn wifi_from_netsh() -> Option<NetworkStatus> {
        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000)
            .args(["wlan", "show", "interfaces"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut ssid: Option<String> = None;
        let mut signal: Option<u8> = None;
        let mut connected = false;
        for line in text.lines() {
            match netsh_field(line) {
                Some(("State", value)) => connected = value.eq_ignore_ascii_case("connected"),
                Some(("SSID", value)) if !value.is_empty() => ssid = Some(value.to_string()),
                Some(("Signal", value)) => signal = parse_signal(value),
                _ => {}
            }
        }
        if !connected {
            return None;
        }
        Some(NetworkStatus {
            connected: true,
            wifi: true,
            ssid,
            signal,
        })
    }

    const PS_PREAMBLE: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Initialize-AwaitHelper {
  if (-not ('Await' -as [type])) {
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    $asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
      $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and -not $_.IsGenericMethodDefinition -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
    })[0]
    function global:Await($WinRtTask, $ResultType) {
      $net = $asTask.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
      $net.Wait(-1) | Out-Null
      $net.Result
    }
  }
}
Initialize-AwaitHelper
"#;

    fn is_elevated() -> bool {
        use windows::Win32::UI::Shell::IsUserAnAdmin;
        unsafe { IsUserAnAdmin().as_bool() }
    }

    fn toggle_needs_elevation(setting: &str) -> bool {
        matches!(
            setting.trim().to_ascii_lowercase().as_str(),
            "hotspot" | "ethernet" | "vpn" | "airplane"
        )
    }

    fn run_powershell(script: &str) -> Result<String, String> {
        let full = format!("{PS_PREAMBLE}\n{script}");
        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("powershell"), 0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-Command", &full])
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

    fn run_powershell_elevated(script: &str) -> Result<(), String> {
        let full = format!(
            "{PS_PREAMBLE}\n$ErrorActionPreference = 'Stop'\ntry {{\n{script}\n}} catch {{ Write-Error $_.Exception.Message; exit 1 }}"
        );
        let temp_dir = std::env::temp_dir();
        let script_path = temp_dir.join(format!(
            "desktop-hub-elev-{}-{}.ps1",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::write(&script_path, &full)
            .map_err(|e| format!("Could not write elevation script: {e}"))?;

        let script_arg = script_path.to_string_lossy().replace('\'', "''");
        let launcher = format!(
            "$p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File','{script_arg}'); exit $p.ExitCode"
        );
        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("powershell"), 0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-Command", &launcher])
            .output()
            .map_err(|e| format!("Could not request administrator approval: {e}"))?;

        let _ = std::fs::remove_file(&script_path);

        if output.status.success() {
            return Ok(());
        }

        let code = output.status.code().unwrap_or(-1);
        if code == 1223 {
            return Err("Administrator approval was cancelled".into());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        if detail.is_empty() {
            Err(format!("Elevated command failed (exit {code})"))
        } else {
            Err(detail)
        }
    }

    fn run_powershell_for_toggle(setting: &str, script: &str) -> Result<(), String> {
        if is_elevated() || !toggle_needs_elevation(setting) {
            run_powershell(script).map(|_| ())
        } else {
            run_powershell_elevated(script)
        }
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RawExtras {
        wifi_enabled: bool,
        airplane_on: bool,
        hotspot_on: bool,
        nearby_on: bool,
        vpn_connected: bool,
        vpn_name: Option<String>,
        ethernet_connected: bool,
        ethernet_enabled: bool,
        bluetooth: RawBluetooth,
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RawBluetooth {
        available: bool,
        enabled: bool,
        devices: Vec<BluetoothDevice>,
    }

    fn connectivity_extras() -> RawExtras {
        let script = r#"
[Windows.Devices.Radios.Radio,Windows.System.Devices,ContentType=WindowsRuntime] | Out-Null
[Windows.Networking.Connectivity.NetworkInformation,Windows.Networking.Connectivity,ContentType=WindowsRuntime] | Out-Null
[Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager,Windows.Networking.NetworkOperators,ContentType=WindowsRuntime] | Out-Null

$wifiEnabled = $false
$btEnabled = $false
$radios = Await ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]])
foreach ($radio in $radios) {
  if ($radio.Kind -eq 'WiFi') { $wifiEnabled = ($radio.State -eq 'On') }
  if ($radio.Kind -eq 'Bluetooth') { $btEnabled = ($radio.State -eq 'On') }
}

$airplaneOn = $false
$sysRadio = (Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\RadioManagement\SystemRadioState' -ErrorAction SilentlyContinue).SystemRadioState
if ($sysRadio -eq 1) { $airplaneOn = $true }
if (-not $airplaneOn -and $radios.Count -gt 0) {
  $kinds = @('WiFi','Bluetooth','MobileBroadband')
  $tracked = @($radios | Where-Object { $kinds -contains $_.Kind.ToString() })
  if ($tracked.Count -gt 0 -and ($tracked | Where-Object { $_.State -eq 'On' }).Count -eq 0) {
    $airplaneOn = $true
  }
}

$hotspotOn = $false
try {
  $profile = [Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile()
  if ($profile) {
    $mgr = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager]::CreateFromConnectionProfile($profile)
    $hotspotOn = ($mgr.TetheringOperationalState.ToString() -eq 'On')
  }
} catch {}

$nearbyOn = $false
$nearby = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CrossDevice\CrossDeviceSettings' -ErrorAction SilentlyContinue
if ($nearby -and $nearby.NearbySharingEnabled -eq 1) { $nearbyOn = $true }

$vpnConnected = $false
$vpnName = $null
$vpn = Get-VpnConnection -ErrorAction SilentlyContinue | Where-Object { $_.ConnectionStatus -eq 'Connected' } | Select-Object -First 1
if ($vpn) {
  $vpnConnected = $true
  $vpnName = [string]$vpn.Name
}

$ethernetConnected = $false
$ethernetEnabled = $false
$eth = Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object {
  $_.InterfaceDescription -notmatch 'Wi-Fi|Wireless|Virtual|Hyper-V|Bluetooth|TAP|TUN|VPN|WFP|Miniport|Loopback'
} | Select-Object -First 1
if ($eth) {
  $ethernetEnabled = ($eth.AdminStatus -eq 'Up')
  $ethernetConnected = ($eth.Status -eq 'Up')
}

$skip = 'Enumerator|Protocol|Service|Radio|Transport|Gatt|Device Identification|Personal Area Network|Bluetooth LE Generic|Microsoft Bluetooth Enumerator|Generic Attribute Profile|Generic Access Profile'
$devices = @()
Get-PnpDevice -Class Bluetooth | ForEach-Object {
  $name = $_.FriendlyName
  if (-not $name) { return }
  if ($name -match $skip) { return }
  $devices += [PSCustomObject]@{
    name = $name
    connected = ($_.Status -eq 'OK')
  }
}
$btRadio = Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Where-Object { $_.FriendlyName -match 'Radio|Adapter' } | Select-Object -First 1
$btAvailable = ($null -ne $btRadio) -or ($devices.Count -gt 0)

[PSCustomObject]@{
  wifiEnabled = [bool]$wifiEnabled
  airplaneOn = [bool]$airplaneOn
  hotspotOn = [bool]$hotspotOn
  nearbyOn = [bool]$nearbyOn
  vpnConnected = [bool]$vpnConnected
  vpnName = $vpnName
  ethernetConnected = [bool]$ethernetConnected
  ethernetEnabled = [bool]$ethernetEnabled
  bluetooth = [PSCustomObject]@{
    available = [bool]$btAvailable
    enabled = [bool]$btEnabled
    devices = @($devices | Select-Object -First 8)
  }
} | ConvertTo-Json -Compress -Depth 5
"#;
        match run_powershell(script).and_then(|text| {
            if text.is_empty() {
                Err("Empty connectivity state".into())
            } else {
                Ok(text)
            }
        }) {
            Ok(text) => serde_json::from_str(&text).unwrap_or(RawExtras {
                wifi_enabled: true,
                airplane_on: false,
                hotspot_on: false,
                nearby_on: false,
                vpn_connected: false,
                vpn_name: None,
                ethernet_connected: ethernet_from_netsh(),
                ethernet_enabled: true,
                bluetooth: RawBluetooth {
                    available: false,
                    enabled: false,
                    devices: Vec::new(),
                },
            }),
            Err(_) => RawExtras {
                wifi_enabled: true,
                airplane_on: false,
                hotspot_on: false,
                nearby_on: false,
                vpn_connected: false,
                vpn_name: None,
                ethernet_connected: ethernet_from_netsh(),
                ethernet_enabled: true,
                bluetooth: RawBluetooth {
                    available: false,
                    enabled: false,
                    devices: Vec::new(),
                },
            },
        }
    }

    pub fn connectivity_snapshot() -> ConnectivitySnapshot {
        let wifi = wifi_snapshot();
        let extras = connectivity_extras();
        ConnectivitySnapshot {
            wifi_enabled: extras.wifi_enabled,
            bluetooth: BluetoothStatus {
                available: extras.bluetooth.available,
                enabled: extras.bluetooth.enabled,
                devices: extras.bluetooth.devices,
            },
            links: build_links(&LinkStates {
                hotspot_on: extras.hotspot_on,
                airplane_on: extras.airplane_on,
                vpn_connected: extras.vpn_connected,
                vpn_name: extras.vpn_name,
                ethernet_connected: extras.ethernet_connected,
                ethernet_enabled: extras.ethernet_enabled,
                nearby_on: extras.nearby_on,
            }),
            wifi,
        }
    }

    pub fn set_connectivity_toggle(setting: &str, enabled: bool) -> Result<(), String> {
        let on = if enabled { "$true" } else { "$false" };
        let script = match setting.trim().to_ascii_lowercase().as_str() {
            "wifi" => format!(
                r#"
[Windows.Devices.Radios.Radio,Windows.System.Devices,ContentType=WindowsRuntime] | Out-Null
$target = [Windows.Devices.Radios.RadioState]::$(if ({on}) {{ 'On' }} else {{ 'Off' }})
$radios = Await ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]])
$radio = $radios | Where-Object {{ $_.Kind -eq 'WiFi' }} | Select-Object -First 1
if (-not $radio) {{ throw 'Wi-Fi radio not found' }}
$access = Await ($radio.SetStateAsync($target)) ([Windows.Devices.Radios.RadioAccessStatus])
if ($access.ToString() -ne 'Allowed') {{ throw "Could not change Wi-Fi ($access)" }}
"#
            ),
            "bluetooth" => format!(
                r#"
[Windows.Devices.Radios.Radio,Windows.System.Devices,ContentType=WindowsRuntime] | Out-Null
$target = [Windows.Devices.Radios.RadioState]::$(if ({on}) {{ 'On' }} else {{ 'Off' }})
$radios = Await ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]])
$radio = $radios | Where-Object {{ $_.Kind -eq 'Bluetooth' }} | Select-Object -First 1
if (-not $radio) {{ throw 'Bluetooth radio not found' }}
$access = Await ($radio.SetStateAsync($target)) ([Windows.Devices.Radios.RadioAccessStatus])
if ($access.ToString() -ne 'Allowed') {{ throw "Could not change Bluetooth ($access)" }}
"#
            ),
            "airplane" => format!(
                r#"
[Windows.Devices.Radios.Radio,Windows.System.Devices,ContentType=WindowsRuntime] | Out-Null
$target = [Windows.Devices.Radios.RadioState]::$(if ({on}) {{ 'Off' }} else {{ 'On' }})
$kinds = @([Windows.Devices.Radios.RadioKind]::WiFi, [Windows.Devices.Radios.RadioKind]::Bluetooth, [Windows.Devices.Radios.RadioKind]::MobileBroadband)
$radios = Await ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]])
$changed = $false
foreach ($radio in $radios) {{
  if ($kinds -notcontains $radio.Kind) {{ continue }}
  $access = Await ($radio.SetStateAsync($target)) ([Windows.Devices.Radios.RadioAccessStatus])
  if ($access.ToString() -eq 'Allowed') {{ $changed = $true }}
}}
if (-not $changed) {{ throw 'Could not change airplane mode' }}
"#
            ),
            "hotspot" => format!(
                r#"
[Windows.Networking.Connectivity.NetworkInformation,Windows.Networking.Connectivity,ContentType=WindowsRuntime] | Out-Null
[Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager,Windows.Networking.NetworkOperators,ContentType=WindowsRuntime] | Out-Null
$profile = [Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile()
if (-not $profile) {{ throw 'No internet connection profile for hotspot' }}
$mgr = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager]::CreateFromConnectionProfile($profile)
if ({on}) {{
  $result = Await ($mgr.StartTetheringAsync()) ([Windows.Networking.NetworkOperators.NetworkOperatorTetheringOperationResult])
  if ($result.Status.ToString() -ne 'Success') {{ throw "Could not start hotspot ($($result.Status))" }}
}} else {{
  $result = Await ($mgr.StopTetheringAsync()) ([Windows.Networking.NetworkOperators.NetworkOperatorTetheringOperationResult])
  if ($result.Status.ToString() -ne 'Success') {{ throw "Could not stop hotspot ($($result.Status))" }}
}}
"#
            ),
            "nearby" => format!(
                r#"
$path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CrossDevice\CrossDeviceSettings'
if (-not (Test-Path $path)) {{ New-Item -Path $path -Force | Out-Null }}
Set-ItemProperty -Path $path -Name NearbySharingEnabled -Value $(if ({on}) {{ 1 }} else {{ 0 }}) -Type DWord
"#
            ),
            "ethernet" => format!(
                r#"
$eth = Get-NetAdapter -Physical -ErrorAction Stop | Where-Object {{
  $_.InterfaceDescription -notmatch 'Wi-Fi|Wireless|Virtual|Hyper-V|Bluetooth|TAP|TUN|VPN|WFP|Miniport|Loopback'
}} | Select-Object -First 1
if (-not $eth) {{ throw 'Ethernet adapter not found' }}
if ({on}) {{
  Enable-NetAdapter -Name $eth.Name -Confirm:$false | Out-Null
}} else {{
  Disable-NetAdapter -Name $eth.Name -Confirm:$false | Out-Null
}}
"#
            ),
            "vpn" => format!(
                r#"
$connected = Get-VpnConnection -ErrorAction SilentlyContinue | Where-Object {{ $_.ConnectionStatus -eq 'Connected' }} | Select-Object -First 1
if ({on}) {{
  if ($connected) {{ exit 0 }}
  $vpn = Get-VpnConnection -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $vpn) {{ throw 'No VPN profile found' }}
  $proc = Start-Process -FilePath 'rasdial.exe' -ArgumentList @([string]$vpn.Name) -Wait -PassThru -WindowStyle Hidden
  if ($proc.ExitCode -ne 0) {{ throw "Could not connect VPN ($($vpn.Name))" }}
}} else {{
  if (-not $connected) {{ exit 0 }}
  $proc = Start-Process -FilePath 'rasphone.exe' -ArgumentList @('-d', [string]$connected.Name) -Wait -PassThru -WindowStyle Hidden
  if ($proc.ExitCode -ne 0) {{ throw "Could not disconnect VPN ($($connected.Name))" }}
}}
"#
            ),
            other => return Err(format!("Unknown connectivity toggle: {other}")),
        };
        run_powershell_for_toggle(setting, &script)
    }

    pub fn launch_connectivity_action(setting: &str) -> Result<(), String> {
        match setting.trim().to_ascii_lowercase().as_str() {
            "screenshare" | "screen-share" | "project" | "cast" => {
                let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
                let path = PathBuf::from(system_root).join("System32").join("DisplaySwitch.exe");
                Command::new(path)
                    .spawn()
                    .map_err(|e| format!("Could not open screen sharing menu: {e}"))?;
                Ok(())
            }
            other => Err(format!("Unknown connectivity action: {other}")),
        }
    }

    fn ethernet_from_netsh() -> bool {
        let output = match std::os::windows::process::CommandExt::creation_flags(&mut Command::new("netsh"), 0x0800_0000)
            .args(["interface", "show", "interface"])
            .output()
        {
            Ok(out) if out.status.success() => out,
            _ => return false,
        };
        // Columns: Admin State | State | Type | Interface Name (the name may hold spaces).
        // Every physical adapter is "Dedicated", so tunnels and virtual switches are told
        // apart by name: they report Connected even with no route out.
        const VIRTUAL: &[&str] = &[
            "loopback", "tailscale", "zerotier", "vethernet", "vpn", "bluetooth", "virtualbox",
            "vmware", "hyper-v", "wsl",
        ];
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines().skip(3) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 || !cols[1].eq_ignore_ascii_case("Connected") {
                continue;
            }
            let name = cols[3..].join(" ").to_ascii_lowercase();
            if !VIRTUAL.iter().any(|v| name.contains(v)) {
                return true;
            }
        }
        false
    }
}
