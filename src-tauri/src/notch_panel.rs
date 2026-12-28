//! The notch panel's system side: quick toggles (radios, dark theme, Night light), clipboard
//! history, audio outputs and the screen tools. The panel itself is native Direct2D
//! (`crate::notch_native`).

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

/// Opens the native notch panel on `tab` (home, clipboard, shelf, notes, timer, weather,
/// control), or closes it if it is already open.
pub fn toggle(app: &AppHandle, tab: &str) {
    crate::notch_native::toggle(app, tab);
}

fn hide_panel(_app: &AppHandle) {
    crate::notch_native::hide_panel();
}

// —— Control: quick toggles ——

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QuickState {
    pub wifi: Option<bool>,
    pub ssid: Option<String>,
    pub ethernet: bool,
    pub bluetooth: Option<bool>,
    pub dark: bool,
    pub night_light: Option<bool>,
}

pub(crate) fn quick_state_now() -> QuickState {
    // the radios straight from Windows (fast); the connection from netsh
    let net = crate::network::network_status();
    QuickState {
        wifi: radio_on(RadioKindPick::WiFi),
        ssid: net.ssid.clone().filter(|_| net.wifi),
        ethernet: net.connected && !net.wifi,
        bluetooth: radio_on(RadioKindPick::Bluetooth),
        dark: dark_mode(),
        night_light: night_light(),
    }
}

#[derive(Clone, Copy)]
enum RadioKindPick {
    WiFi,
    Bluetooth,
}

/// The PC's Wi-Fi or Bluetooth radio (Windows' radio API: the same switch as Quick Settings).
#[cfg(windows)]
fn radio(kind: RadioKindPick) -> Option<windows::Devices::Radios::Radio> {
    use windows::Devices::Radios::{Radio, RadioKind};
    let want = match kind {
        RadioKindPick::WiFi => RadioKind::WiFi,
        RadioKindPick::Bluetooth => RadioKind::Bluetooth,
    };
    let radios = Radio::GetRadiosAsync().ok()?.get().ok()?;
    radios.into_iter().find(|r| r.Kind().ok() == Some(want))
}

#[cfg(windows)]
fn radio_on(kind: RadioKindPick) -> Option<bool> {
    use windows::Devices::Radios::RadioState;
    let r = radio(kind)?;
    Some(r.State().ok()? == RadioState::On)
}

/// Switches "wifi" or "bluetooth", or "airplane" (every radio off, and back on).
#[cfg(windows)]
pub(crate) fn switch_radio(id: &str, on: bool) -> Result<(), String> {
    use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
    let (kinds, on): (&[RadioKind], bool) = match id {
        "wifi" => (&[RadioKind::WiFi], on),
        "bluetooth" => (&[RadioKind::Bluetooth], on),
        "airplane" => (&[RadioKind::WiFi, RadioKind::Bluetooth, RadioKind::MobileBroadband], !on),
        _ => return Err(format!("No such radio: {id}")),
    };
    let access = Radio::RequestAccessAsync().map_err(|e| e.to_string())?.get().map_err(|e| e.to_string())?;
    if access != RadioAccessStatus::Allowed {
        return Err("Windows didn't allow switching the radio".into());
    }
    let target = if on { RadioState::On } else { RadioState::Off };
    let radios = Radio::GetRadiosAsync().map_err(|e| e.to_string())?.get().map_err(|e| e.to_string())?;
    let mut result = Err("No such radio on this PC".to_string());
    for r in radios.into_iter().filter(|r| r.Kind().is_ok_and(|k| kinds.contains(&k))) {
        match r.SetStateAsync(target).and_then(|a| a.get()) {
            Ok(RadioAccessStatus::Allowed) => result = Ok(()),
            // one that won't switch: an error, unless another one did
            Ok(_) if result.is_err() => result = Err("Windows refused to switch the radio".into()),
            Err(e) if result.is_err() => result = Err(e.to_string()),
            _ => {}
        }
    }
    result
}

#[cfg(not(windows))]
fn radio_on(_kind: RadioKindPick) -> Option<bool> {
    None
}


/// Flips a tile; returns the state read back afterwards.
pub(crate) fn quick_toggle(app: &AppHandle, id: &str) -> Result<QuickState, String> {
    {
        let id = id.to_string();
        match id.as_str() {
            "wifi" | "bluetooth" => {
                let kind = if id == "wifi" { RadioKindPick::WiFi } else { RadioKindPick::Bluetooth };
                let on = radio_on(kind).ok_or("No such radio on this PC")?;
                switch_radio(&id, !on)?;
                std::thread::sleep(Duration::from_millis(300));
            }
            "dark" => set_dark_mode(!dark_mode())?,
            "night" => {
                if set_night_light(!night_light().unwrap_or(false)).is_err() {
                    // couldn't flip it safely: open Windows' own switch instead
                    use tauri_plugin_opener::OpenerExt;
                    let _ = app.opener().open_url("ms-settings:nightlight", None::<&str>);
                }
            }
            "ethernet" => {
                use tauri_plugin_opener::OpenerExt;
                let _ = app.opener().open_url("ms-settings:network-ethernet", None::<&str>);
            }
            _ => {}
        }
        Ok(quick_state_now())
    }
}

#[cfg(windows)]
fn personalize_key(write: bool) -> Option<windows::Win32::System::Registry::HKEY> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
    let mut key = HKEY::default();
    let access = if write { KEY_SET_VALUE | KEY_READ } else { KEY_READ };
    unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), Some(0), access, &mut key)
            .ok()
            .ok()?;
    }
    Some(key)
}

#[cfg(windows)]
fn dark_mode() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegCloseKey, RegQueryValueExW};
    let Some(key) = personalize_key(false) else { return false };
    let mut data = [0u8; 4];
    let mut len = 4u32;
    let ok = unsafe { RegQueryValueExW(key, w!("AppsUseLightTheme"), None, None, Some(data.as_mut_ptr()), Some(&mut len)).is_ok() };
    unsafe {
        let _ = RegCloseKey(key);
    }
    ok && u32::from_le_bytes(data) == 0
}

#[cfg(windows)]
fn set_dark_mode(dark: bool) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Registry::{RegCloseKey, RegSetValueExW, REG_DWORD};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    let key = personalize_key(true).ok_or("Can't open the theme settings")?;
    let light: u32 = if dark { 0 } else { 1 };
    unsafe {
        for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
            let _ = RegSetValueExW(key, name, Some(0), REG_DWORD, Some(&light.to_le_bytes()));
        }
        let _ = RegCloseKey(key);
        // tell open apps (and the taskbar) the theme changed
        let what: Vec<u16> = "ImmersiveColorSet\0".encode_utf16().collect();
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    }
    Ok(())
}

/// Where Windows keeps Night light's on/off switch: a small settings blob ("Data").
#[cfg(windows)]
const NIGHT_KEY: windows::core::PCWSTR = windows::core::w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate"
);

#[cfg(windows)]
fn night_blob() -> Option<Vec<u8>> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let mut buf = vec![0u8; 512];
    let mut len = buf.len() as u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, NIGHT_KEY, w!("Data"), RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len))
            .ok()
            .ok()?;
    }
    buf.truncate(len as usize);
    (buf.len() > 24).then_some(buf)
}

#[cfg(windows)]
fn write_night_blob(data: &[u8]) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_BINARY};
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, NIGHT_KEY, w!("Data"), REG_BINARY.0, Some(data.as_ptr() as *const _), data.len() as u32)
            .ok()
            .map_err(|e| e.to_string())
    }
}

/// Night light's on/off. The blob is: a header with a timestamp (bytes 10–14, seconds as a
/// varint), `0E <len>`, then a payload `43 42 01 00 …` that starts with `10 00` while it is on
/// (learnt from Windows' own switch on this PC: off `…0E 13 43 42 01 00 D0 0A 02 C6 14 <time>…`,
/// on `…0E 15 43 42 01 00 10 00 D0 0A 02 C6 14 <time>…`).
#[cfg(windows)]
fn night_light() -> Option<bool> {
    let b = night_blob()?;
    night_layout_ok(&b).then(|| b[23] == 0x10 && b[24] == 0x00)
}

#[cfg(windows)]
fn night_layout_ok(b: &[u8]) -> bool {
    b.len() > 30 && b[..4] == [0x43, 0x42, 0x01, 0x00] && b[17] == 0x0E && b[19..23] == [0x43, 0x42, 0x01, 0x00] && 19 + b[18] as usize <= b.len()
}

fn varint(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}

/// Turns Night light on or off the way Windows' own switch does (see `night_light`):
/// add or drop the leading `10 00`, fix the length, and stamp both times with now so
/// Windows applies it. The old blob is saved first and put back if anything is off.
#[cfg(windows)]
fn set_night_light(on: bool) -> Result<(), String> {
    let old = night_blob().ok_or("Night light's setting isn't there")?;
    if !night_layout_ok(&old) {
        return Err("Unknown Night light format".into());
    }
    let now_on = old[23] == 0x10 && old[24] == 0x00;
    if now_on == on {
        return Ok(());
    }
    let mut new = old.clone();
    if on {
        // Windows' own "on" also carries D0 0A 02 (kept from the off form when present)
        let mut add = vec![0x10, 0x00];
        if new[23..26] != [0xD0, 0x0A, 0x02] {
            add.extend_from_slice(&[0xD0, 0x0A, 0x02]);
        }
        new.splice(23..23, add.iter().copied());
        new[18] += add.len() as u8;
    } else {
        new.drain(23..25);
        new[18] -= 2;
    }
    // the outer change stamp: seconds since 1970 (local), a 5-byte varint at 10..15
    // (Windows writes both stamps in local time)
    let now = chrono::Local::now();
    let secs = (now.timestamp() + now.offset().local_minus_utc() as i64).max(0) as u64;
    let stamp = varint(secs);
    if stamp.len() != 5 || new[15] != 0x2A {
        return Err("Unknown Night light format".into());
    }
    new[10..15].copy_from_slice(&stamp);
    // the inner stamp after C6 14: a FILETIME varint
    if let Some(at) = new.windows(2).position(|w| w == [0xC6, 0x14]).map(|i| i + 2).filter(|i| *i > 23) {
        if let Some(len) = new[at..].iter().position(|b| b & 0x80 == 0).map(|n| n + 1) {
            let filetime = secs * 10_000_000 + 116_444_736_000_000_000;
            let fresh = varint(filetime);
            let diff = fresh.len() as i32 - len as i32;
            new.splice(at..at + len, fresh);
            new[18] = (new[18] as i32 + diff) as u8;
        }
    }
    // keep a copy of the original next to the app's data, just in case
    if let Some(dir) = std::env::var_os("APPDATA") {
        let _ = std::fs::write(std::path::Path::new(&dir).join("com.widgetdesktop.app").join("nightlight-backup.bin"), &old);
    }
    write_night_blob(&new)?;
    std::thread::sleep(Duration::from_millis(250));
    if night_light() != Some(on) {
        let _ = write_night_blob(&old);
        return Err("Night light didn't switch".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn dark_mode() -> bool {
    false
}
#[cfg(not(windows))]
fn set_dark_mode(_dark: bool) -> Result<(), String> {
    Err("Windows only".into())
}
#[cfg(not(windows))]
fn night_light() -> Option<bool> {
    None
}
#[cfg(not(windows))]
fn set_night_light(_on: bool) -> Result<(), String> {
    Err("Windows only".into())
}

// —— Clipboard history (texts copied while the app runs) ——

static WATCHING: AtomicBool = AtomicBool::new(false);
static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn start_clipboard_watch() {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut last = 0u32;
        loop {
            #[cfg(windows)]
            let seq = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
            #[cfg(not(windows))]
            let seq = 0u32;
            if seq != last {
                last = seq;
                // a password manager marks its copies private: they are never kept
                if clip_is_private() {
                    std::thread::sleep(Duration::from_millis(700));
                    continue;
                }
                if let Some(text) = crate::shelf::clipboard_text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
                    if let Ok(mut h) = HISTORY.lock() {
                        h.retain(|x| *x != text);
                        h.insert(0, text.chars().take(4000).collect());
                        h.truncate(40);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(700));
        }
    });
}

/// The copy asks not to be kept (password managers set these formats).
fn clip_is_private() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::DataExchange::{IsClipboardFormatAvailable, RegisterClipboardFormatW};
        for name in [windows::core::w!("ExcludeClipboardContentFromMonitorProcessing"), windows::core::w!("Clipboard Viewer Ignore")] {
            let f = RegisterClipboardFormatW(name);
            if f != 0 && IsClipboardFormatAvailable(f).is_ok() {
                return true;
            }
        }
        // "CanIncludeInClipboardHistory" = 0: the app asks it not be kept
        use windows::Win32::Foundation::{HANDLE, HGLOBAL};
        use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        let f = RegisterClipboardFormatW(windows::core::w!("CanIncludeInClipboardHistory"));
        if f != 0 && IsClipboardFormatAvailable(f).is_ok() && OpenClipboard(None).is_ok() {
            let mut no = false;
            if let Ok(HANDLE(h)) = GetClipboardData(f) {
                let g = HGLOBAL(h);
                let p = GlobalLock(g) as *const u32;
                if !p.is_null() {
                    no = *p == 0;
                    let _ = GlobalUnlock(g);
                }
            }
            let _ = CloseClipboard();
            if no {
                return true;
            }
        }
    }
    false
}

/// Starts keeping the history (Desktop Hub calls it when it starts).
pub(crate) fn start_clipboard_history() {
    start_clipboard_watch();
}

pub(crate) fn clipboard_history() -> Vec<String> {
    start_clipboard_watch();
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

pub(crate) fn copy_text(text: &str) -> Result<(), String> {
    crate::shelf::copy_text_now(0, text)
}

pub(crate) fn clipboard_clear() {
    if let Ok(mut h) = HISTORY.lock() {
        h.clear();
    }
}

// —— Audio outputs ——

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
    pub default: bool,
}

#[cfg(windows)]
#[allow(non_snake_case)]
mod policy {
    use windows::core::{IUnknown, IUnknown_Vtbl, GUID, HRESULT, PCWSTR};
    use windows::Win32::Media::Audio::ERole;

    /// The (undocumented, long-stable) interface Windows' own sound panel uses to pick
    /// the default output.
    #[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self, id: PCWSTR, format: *mut *mut core::ffi::c_void) -> HRESULT;
        fn GetDeviceFormat(&self, id: PCWSTR, default: i32, format: *mut *mut core::ffi::c_void) -> HRESULT;
        fn ResetDeviceFormat(&self, id: PCWSTR) -> HRESULT;
        fn SetDeviceFormat(&self, id: PCWSTR, a: *mut core::ffi::c_void, b: *mut core::ffi::c_void) -> HRESULT;
        fn GetProcessingPeriod(&self, id: PCWSTR, default: i32, a: *mut i64, b: *mut i64) -> HRESULT;
        fn SetProcessingPeriod(&self, id: PCWSTR, a: *mut i64) -> HRESULT;
        fn GetShareMode(&self, id: PCWSTR, mode: *mut core::ffi::c_void) -> HRESULT;
        fn SetShareMode(&self, id: PCWSTR, mode: *mut core::ffi::c_void) -> HRESULT;
        fn GetPropertyValue(&self, id: PCWSTR, key: *const core::ffi::c_void, value: *mut core::ffi::c_void) -> HRESULT;
        fn SetPropertyValue(&self, id: PCWSTR, key: *const core::ffi::c_void, value: *mut core::ffi::c_void) -> HRESULT;
        fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
        fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
    }

    pub const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    /// Makes `id` the default output for every role.
    pub fn set_default(cfg: &IPolicyConfig, id: &[u16]) -> windows::core::Result<()> {
        use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia};
        for role in [eConsole, eMultimedia, eCommunications] {
            unsafe { cfg.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok()? };
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) fn list_outputs() -> Result<Vec<AudioOutput>, String> {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let default_id = en.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| d.GetId().ok()).and_then(|p| p.to_string().ok());
        let list = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(|e| e.to_string())?;
        let n = list.GetCount().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for i in 0..n {
            let Ok(dev) = list.Item(i) else { continue };
            let Some(id) = dev.GetId().ok().and_then(|p| p.to_string().ok()) else { continue };
            let name = dev
                .OpenPropertyStore(STGM_READ)
                .ok()
                .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName).ok())
                .map(|v| v.to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Speakers".into());
            out.push(AudioOutput { default: default_id.as_deref() == Some(id.as_str()), id, name });
        }
        Ok(out)
    }
}

#[cfg(windows)]
pub(crate) fn set_output(id: &str) -> Result<(), String> {
    use policy::{IPolicyConfig, CLSID_POLICY_CONFIG};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let cfg: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        policy::set_default(&cfg, &wide).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn list_outputs() -> Result<Vec<AudioOutput>, String> {
    Ok(Vec::new())
}
#[cfg(not(windows))]
pub(crate) fn set_output(_id: &str) -> Result<(), String> {
    Err("Windows only".into())
}


// —— Screen tools ——

#[cfg(windows)]
fn keys(combo: &[u16]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY};
    let mk = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } },
    };
    let mut inputs: Vec<INPUT> = combo.iter().map(|k| mk(*k, false)).collect();
    inputs.extend(combo.iter().rev().map(|k| mk(*k, true)));
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

const VK_LWIN: u16 = 0x5B;
const VK_SHIFT: u16 = 0x10;
const VK_SNAPSHOT: u16 = 0x2C;

/// Runs a screen tool. Returns text for the page to show (a QR code's SVG, a result).
/// Runs a screen tool (on a worker: it may wait). Returns text to show: a QR code's SVG, or a note.
pub(crate) fn run_tool(app: &AppHandle, tool: &str) -> Result<Option<String>, String> {
    use tauri_plugin_opener::OpenerExt;
    // tools that act on the screen first get the panel out of the way
    if matches!(tool, "snip" | "full" | "text" | "color" | "record" | "command") {
        hide_panel(app);
        std::thread::sleep(Duration::from_millis(180));
    }
    match tool {
        "snip" => {
            let _ = app.opener().open_url("ms-screenclip:", None::<&str>);
        }
        #[cfg(windows)]
        "full" => {
            keys(&[VK_LWIN, VK_SNAPSHOT]);
            crate::native_bar::notch_toast("Screenshot saved", "Pictures › Screenshots", "camera");
        }
        #[cfg(windows)]
        "record" => keys(&[VK_LWIN, VK_SHIFT, b'R' as u16]),
        #[cfg(windows)]
        "command" => keys(&[VK_LWIN, b'R' as u16]),
        "text" => {
            let _ = app.opener().open_url("ms-screenclip:", None::<&str>);
            std::thread::spawn(ocr_next_snip);
        }
        "color" => {
            std::thread::spawn(pick_color);
        }
        "clean" => {
            let text = crate::shelf::clipboard_text().ok_or("The clipboard has no text")?;
            let clean = clean_text(&text);
            crate::shelf::copy_text_now(0, &clean)?;
            return Ok(Some("Clean text copied".into()));
        }
        "qr" => {
            let text = crate::shelf::clipboard_text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).ok_or("Copy some text or a link first")?;
            let code = qrcode::QrCode::new(text.as_bytes()).map_err(|e| e.to_string())?;
            let svg = code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(180, 180)
                .dark_color(qrcode::render::svg::Color("#000000"))
                .light_color(qrcode::render::svg::Color("#ffffff"))
                .build();
            return Ok(Some(svg));
        }
        _ => {}
    }
    Ok(None)
}

/// Plain text from anything copied: no stray spaces, tabs or blank-line runs, smart
/// quotes and odd dashes made plain.
fn clean_text(s: &str) -> String {
    let s = s
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201C}', '\u{201D}'], "\"")
        .replace(['\u{2013}', '\u{2014}'], "-")
        .replace('\u{00A0}', " ")
        .replace('\u{200B}', "");
    let mut out = Vec::new();
    let mut blank = false;
    for line in s.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if !blank && !out.is_empty() {
                out.push(String::new());
            }
            blank = true;
        } else {
            out.push(line);
            blank = false;
        }
    }
    out.join("\n").trim().to_string()
}

/// Waits for the snip to land on the clipboard, reads its text with Windows' own OCR,
/// and copies that text.
fn ocr_next_snip() {
    #[cfg(windows)]
    {
        let start = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        for _ in 0..120 {
            std::thread::sleep(Duration::from_millis(250));
            let now = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
            if now == start {
                continue;
            }
            match clipboard_bgra().and_then(|(w, h, px)| ocr(w, h, px)) {
                Some(text) if !text.trim().is_empty() => {
                    let _ = crate::shelf::copy_text_now(0, text.trim());
                    let n = text.chars().count();
                    crate::native_bar::notch_toast("Text copied", &format!("{n} characters from the screen"), "copy");
                }
                _ => crate::native_bar::notch_toast("No text found", "Try a larger area", "search"),
            }
            return;
        }
    }
}

/// The clipboard's image as top-down BGRA pixels.
#[cfg(windows)]
fn clipboard_bgra() -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    const CF_DIB: u32 = 8;
    unsafe {
        OpenClipboard(None).ok()?;
        let result = (|| {
            let h: HANDLE = GetClipboardData(CF_DIB).ok()?;
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u8;
            if p.is_null() {
                return None;
            }
            let size = GlobalSize(g);
            let bytes = std::slice::from_raw_parts(p, size).to_vec();
            let _ = GlobalUnlock(g);
            let hdr: BITMAPINFOHEADER = std::ptr::read_unaligned(bytes.as_ptr() as *const BITMAPINFOHEADER);
            let (w, hh) = (hdr.biWidth, hdr.biHeight);
            let bottom_up = hh > 0;
            let (w, h) = (w as u32, hh.unsigned_abs());
            let bpp = hdr.biBitCount as u32;
            if !(bpp == 24 || bpp == 32) || w == 0 || h == 0 {
                return None;
            }
            let mut off = hdr.biSize as usize;
            if hdr.biCompression == 3 && hdr.biSize == 40 {
                off += 12; // BI_BITFIELDS masks follow a plain header
            }
            let stride = ((w * bpp + 31) / 32 * 4) as usize;
            let mut out = vec![0u8; (w * h * 4) as usize];
            for y in 0..h as usize {
                let src_y = if bottom_up { h as usize - 1 - y } else { y };
                let row = bytes.get(off + src_y * stride..off + src_y * stride + stride)?;
                for x in 0..w as usize {
                    let s = x * (bpp as usize / 8);
                    let d = (y * w as usize + x) * 4;
                    out[d] = row[s];
                    out[d + 1] = row[s + 1];
                    out[d + 2] = row[s + 2];
                    out[d + 3] = 255;
                }
            }
            Some((w, h, out))
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(windows)]
fn ocr(w: u32, h: u32, px: Vec<u8>) -> Option<String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(&px).ok()?;
    let buffer = writer.DetachBuffer().ok()?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32).ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
    let mut lines = Vec::new();
    for line in result.Lines().ok()? {
        if let Ok(t) = line.Text() {
            lines.push(t.to_string());
        }
    }
    Some(lines.join("\n"))
}

/// Eyedropper: the next click anywhere picks that pixel's colour (copied as #RRGGBB);
/// Esc or 20 seconds cancel.
fn pick_color() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
        use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        use windows::Win32::UI::WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GetCursorPos, PeekMessageW, SetWindowsHookExW, UnhookWindowsHookEx, MSG, PM_REMOVE,
            WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
        };
        static PICKED: AtomicBool = AtomicBool::new(false);
        static SWALLOW_UP: AtomicBool = AtomicBool::new(false);
        PICKED.store(false, Ordering::SeqCst);
        unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
            if code >= 0 {
                if w.0 as u32 == WM_LBUTTONDOWN && !PICKED.load(Ordering::SeqCst) {
                    PICKED.store(true, Ordering::SeqCst);
                    SWALLOW_UP.store(true, Ordering::SeqCst);
                    return LRESULT(1);
                }
                if w.0 as u32 == WM_LBUTTONUP && SWALLOW_UP.swap(false, Ordering::SeqCst) {
                    return LRESULT(1);
                }
            }
            unsafe { CallNextHookEx(None, code, w, l) }
        }
        crate::native_bar::notch_toast("Pick a colour", "Click anywhere · Esc to cancel", "palette");
        let Ok(h) = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0) else { return };
        let mut msg = MSG::default();
        let start = std::time::Instant::now();
        while !PICKED.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(20) {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = DispatchMessageW(&msg);
            }
            if GetAsyncKeyState(0x1B) as u16 & 0x8000 != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // let the swallowed button-up pass through the hook first
        let until = std::time::Instant::now() + Duration::from_millis(400);
        while SWALLOW_UP.load(Ordering::SeqCst) && std::time::Instant::now() < until {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = UnhookWindowsHookEx(h);
        if !PICKED.load(Ordering::SeqCst) {
            return;
        }
        let mut pt = Default::default();
        let _ = GetCursorPos(&mut pt);
        let dc = GetDC(None);
        let c = GetPixel(dc, pt.x, pt.y).0;
        ReleaseDC(None, dc);
        let hex = format!("#{:02X}{:02X}{:02X}", c & 0xff, (c >> 8) & 0xff, (c >> 16) & 0xff);
        let _ = crate::shelf::copy_text_now(0, &hex);
        crate::native_bar::notch_toast("Colour copied", &hex, "palette");
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Switches on only what is on already: nothing changes, but Windows says whether we may.
    #[test]
    #[ignore = "asks this PC's own radios"]
    fn radios_answer() {
        for (id, kind) in [("wifi", super::RadioKindPick::WiFi), ("bluetooth", super::RadioKindPick::Bluetooth)] {
            if super::radio_on(kind) == Some(true) {
                super::switch_radio(id, true).unwrap();
                println!("{id}: ok");
            }
        }
        let t = std::time::Instant::now();
        let c = crate::network::connectivity_snapshot();
        println!("read in {:?}", t.elapsed());
        println!("reads wifi {} bluetooth {}", c.wifi_enabled, c.bluetooth.enabled);
        assert_eq!(Some(c.wifi_enabled), super::radio_on(super::RadioKindPick::WiFi));
    }
}
