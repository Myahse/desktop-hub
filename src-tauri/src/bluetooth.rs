//! Bluetooth devices: which are connected, what they are, and their battery.
//!
//! * Headsets, earbuds, controllers, mice and keyboards that report a battery to Windows
//!   give it through their device node (the same number the Settings app shows).
//! * AirPods (and Beats) don't: their left, right and case batteries are in the short
//!   Bluetooth signals they send out. Those are read only while AirPods or Beats are
//!   connected to this PC, and only from the strongest nearby signal, so somebody else's
//!   earbuds don't show up.
//!
//! A background thread reads the list every 30 seconds while desktop mode is on (or right
//! away when a device connects).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// AirPods' three batteries (0–100, None when that part is away) and what's charging.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Pods {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
    pub charging: (bool, bool, bool),
    pub model: &'static str,
}

impl Pods {
    /// The lower of the two earbuds (what runs out first).
    pub fn low(&self) -> Option<u8> {
        match (self.left, self.right) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// "L 80% · R 70% · Case 50%".
    pub fn line(&self) -> String {
        let part = |tag: &str, v: Option<u8>, c: bool| v.map(|v| format!("{tag} {v}%{}", if c { "⚡" } else { "" }));
        [part("L", self.left, self.charging.0), part("R", self.right, self.charging.1), part("Case", self.case, self.charging.2)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct BtDevice {
    pub name: String,
    /// 0–100 when the device reports it.
    pub battery: Option<u8>,
    /// "audio", "input", "phone" or "other".
    pub kind: &'static str,
    pub pods: Option<Pods>,
}

impl BtDevice {
    /// The battery to show: the earbuds' lower one for AirPods.
    pub fn level(&self) -> Option<u8> {
        self.pods.as_ref().and_then(Pods::low).or(self.battery)
    }
}

static LIST: Mutex<Vec<BtDevice>> = Mutex::new(Vec::new());
static RUNNING: AtomicBool = AtomicBool::new(false);
static WAKE: AtomicBool = AtomicBool::new(false);

/// The connected devices, as last read.
pub fn devices() -> Vec<BtDevice> {
    LIST.lock().map(|l| l.clone()).unwrap_or_default()
}

/// The connected device best matching `name` (an audio endpoint's "Headphones (Buds)" too).
pub fn find(name: &str) -> Option<BtDevice> {
    let want = key(name);
    devices().into_iter().find(|d| {
        let k = key(&d.name);
        k.len() >= 3 && (k.contains(&want) || want.contains(&k))
    })
}

/// Connected earbuds or a headset (the first audio device).
pub fn audio_now() -> Option<BtDevice> {
    devices().into_iter().find(|d| d.kind == "audio")
}

/// Starts the reader (once); it reads while desktop mode is on.
pub fn start() {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("bluetooth".into()).spawn(|| {
        let mut last = Instant::now() - Duration::from_secs(3600);
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let due = WAKE.swap(false, Ordering::SeqCst) || last.elapsed() >= Duration::from_secs(30);
            if !due || !crate::native::desktop_active() {
                continue;
            }
            last = Instant::now();
            let mut list = read();
            // AirPods / Beats connected here: listen for their batteries a few seconds
            if list.iter().any(|d| is_apple_audio(&d.name)) {
                let pods = scan_pods(Duration::from_secs(6));
                if let Some(d) = list.iter_mut().find(|d| is_apple_audio(&d.name)) {
                    if pods.is_some() {
                        d.pods = pods;
                    } else if let Some(old) = LIST.lock().ok().and_then(|l| l.iter().find(|o| o.name == d.name).and_then(|o| o.pods.clone())) {
                        // keep the last reading a while (the case closes, the signal pauses)
                        d.pods = Some(old);
                    }
                }
            }
            if let Ok(mut l) = LIST.lock() {
                *l = list;
            }
        }
    });
}

/// Read again now (a device just connected).
pub fn refresh_now() {
    start();
    WAKE.store(true, Ordering::SeqCst);
}

fn is_apple_audio(name: &str) -> bool {
    let l = name.to_lowercase();
    l.contains("airpods") || l.contains("beats") || l.contains("powerbeats")
}

/// "Headphones (Galaxy Buds2 Hands-Free AG)" → "galaxybuds2": what two names of one device share.
pub fn key(name: &str) -> String {
    let inner = match (name.find('('), name.rfind(')')) {
        (Some(a), Some(b)) if b > a + 1 => &name[a + 1..b],
        _ => name,
    };
    let mut l = inner.to_lowercase();
    for tail in ["hands-free ag audio", "hands-free ag", "hands-free", "stereo", "avrcp transport", " le"] {
        if let Some(i) = l.find(tail) {
            l.truncate(i);
        }
    }
    l.chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(windows)]
fn read() -> Vec<BtDevice> {
    use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice, BluetoothMajorClass};
    use windows::Devices::Enumeration::DeviceInformation;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let batteries = batteries();
    let battery = |name: &str| {
        let want = key(name);
        batteries.iter().find(|(k, _)| k.len() >= 3 && want.len() >= 3 && (k.contains(&want) || want.contains(k))).map(|(_, b)| *b)
    };
    let guess = |name: &str| {
        let l = name.to_lowercase();
        if ["buds", "pods", "headphone", "headset", "earbud", "beats", "speaker", "wh-", "wf-", "jbl", "bose", "soundcore", "audio"].iter().any(|w| l.contains(w)) {
            "audio"
        } else if ["mouse", "keyboard", "controller", "gamepad", "xbox", "dualsense", "pen", "trackpad"].iter().any(|w| l.contains(w)) {
            "input"
        } else if ["phone", "iphone", "galaxy s", "pixel"].iter().any(|w| l.contains(w)) {
            "phone"
        } else {
            "other"
        }
    };
    let mut out: Vec<BtDevice> = Vec::new();
    if let Ok(sel) = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected) {
        if let Ok(list) = DeviceInformation::FindAllAsyncAqsFilter(&sel).and_then(|op| op.get()) {
            for di in list {
                let name = di.Name().map(|s| s.to_string()).unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let kind = di
                    .Id()
                    .and_then(|id| BluetoothDevice::FromIdAsync(&id))
                    .and_then(|op| op.get())
                    .and_then(|d| d.ClassOfDevice())
                    .and_then(|c| c.MajorClass())
                    .map(|m| match m {
                        BluetoothMajorClass::AudioVideo => "audio",
                        BluetoothMajorClass::Peripheral => "input",
                        BluetoothMajorClass::Phone => "phone",
                        _ => guess(&name),
                    })
                    .unwrap_or_else(|_| guess(&name));
                out.push(BtDevice { battery: battery(&name), kind, pods: None, name });
            }
        }
    }
    if let Ok(sel) = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected) {
        if let Ok(list) = DeviceInformation::FindAllAsyncAqsFilter(&sel).and_then(|op| op.get()) {
            for di in list {
                let name = di.Name().map(|s| s.to_string()).unwrap_or_default();
                if name.is_empty() || out.iter().any(|d| key(&d.name) == key(&name)) {
                    continue;
                }
                out.push(BtDevice { battery: battery(&name), kind: guess(&name), pods: None, name });
            }
        }
    }
    // Xbox controllers (their battery comes through XInput, not Bluetooth)
    for (name, battery, _wired) in crate::gamer::controllers() {
        if !out.iter().any(|d| d.name.to_lowercase().contains("xbox")) {
            out.push(BtDevice { name, battery, kind: "input", pods: None });
        }
    }
    // earbuds and headsets first
    out.sort_by_key(|d| match d.kind {
        "audio" => 0,
        "input" => 1,
        "phone" => 2,
        _ => 3,
    });
    out
}

#[cfg(not(windows))]
fn read() -> Vec<BtDevice> {
    Vec::new()
}

/// Every device node that reports a battery: (name key, 0–100).
#[cfg(windows)]
pub fn batteries() -> Vec<(String, u8)> {
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDevicePropertyW, SetupDiGetDeviceRegistryPropertyW, DIGCF_ALLCLASSES,
        DIGCF_PRESENT, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
    };
    use windows::Win32::Devices::Properties::DEVPROPTYPE;
    use windows::Win32::Foundation::DEVPROPKEY;
    let battery_key = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
    let mut out = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT) else { return out };
        let mut i = 0;
        loop {
            let mut d = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut d).is_err() {
                break;
            }
            i += 1;
            let mut t = DEVPROPTYPE(0);
            let mut b = [0u8; 4];
            if SetupDiGetDevicePropertyW(set, &d, &battery_key, &mut t, Some(&mut b), None, 0).is_err() {
                continue;
            }
            let mut nb = [0u8; 512];
            if SetupDiGetDeviceRegistryPropertyW(set, &d, SPDRP_FRIENDLYNAME, None, Some(&mut nb), None).is_err() {
                continue;
            }
            let w: Vec<u16> = nb.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            out.push((key(&String::from_utf16_lossy(&w)), b[0].min(100)));
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

#[cfg(not(windows))]
pub fn batteries() -> Vec<(String, u8)> {
    Vec::new()
}

/// Listens for AirPods' signal for `for_` and reads the closest one's batteries.
#[cfg(windows)]
fn scan_pods(for_: Duration) -> Option<Pods> {
    use windows::Devices::Bluetooth::Advertisement::{
        BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher, BluetoothLEScanningMode,
    };
    use windows::Foundation::TypedEventHandler;
    use windows::Storage::Streams::DataReader;
    let watcher = BluetoothLEAdvertisementWatcher::new().ok()?;
    let _ = watcher.SetScanningMode(BluetoothLEScanningMode::Passive);
    let best: Arc<Mutex<Option<(i16, Pods)>>> = Arc::new(Mutex::new(None));
    let slot = best.clone();
    let handler = TypedEventHandler::<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementReceivedEventArgs>::new(move |_, args| {
        let Some(a) = args.as_ref() else { return Ok(()) };
        let rssi = a.RawSignalStrengthInDBm().unwrap_or(-127);
        // only earbuds right next to this PC
        if rssi < -70 {
            return Ok(());
        }
        let Ok(adv) = a.Advertisement() else { return Ok(()) };
        let Ok(list) = adv.ManufacturerData() else { return Ok(()) };
        for md in list {
            if md.CompanyId().unwrap_or(0) != 0x004C {
                continue;
            }
            let Ok(buf) = md.Data() else { continue };
            let n = buf.Length().unwrap_or(0) as usize;
            let mut v = vec![0u8; n];
            if DataReader::FromBuffer(&buf).and_then(|r| r.ReadBytes(&mut v)).is_err() {
                continue;
            }
            if let Some(p) = parse_pods(&v) {
                if let Ok(mut g) = slot.lock() {
                    if g.as_ref().is_none_or(|(r, _)| rssi > *r) {
                        *g = Some((rssi, p));
                    }
                }
            }
        }
        Ok(())
    });
    let token = watcher.Received(&handler).ok()?;
    if watcher.Start().is_err() {
        return None;
    }
    std::thread::sleep(for_);
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    best.lock().ok().and_then(|mut g| g.take()).map(|(_, p)| p)
}

#[cfg(not(windows))]
fn scan_pods(_: Duration) -> Option<Pods> {
    None
}

/// Apple's "proximity pairing" message (company 0x004C, type 0x07): AirPods' batteries in
/// tenths (15 = that part isn't there), which earbud is which, and what's charging.
fn parse_pods(v: &[u8]) -> Option<Pods> {
    if v.len() < 8 || v[0] != 0x07 {
        return None;
    }
    let (status, batt, chg) = (v[5], v[6], v[7]);
    // the two earbuds swap places in the message depending on which one talks
    let flip = status & 0x20 == 0;
    let (hi, lo) = (batt >> 4, batt & 0x0f);
    let (left, right) = if flip { (hi, lo) } else { (lo, hi) };
    let case = chg & 0x0f;
    let flags = chg >> 4;
    let pct = |n: u8| (n <= 10).then_some((n * 10).min(100));
    let model = match (v[3], v[4]) {
        (0x02, 0x20) => "AirPods",
        (0x0F, 0x20) => "AirPods (2nd gen)",
        (0x13, 0x20) => "AirPods (3rd gen)",
        (0x19, 0x20) | (0x1B, 0x20) => "AirPods 4",
        (0x0E, 0x20) => "AirPods Pro",
        (0x14, 0x20) | (0x24, 0x20) => "AirPods Pro 2",
        (0x0A, 0x20) => "AirPods Max",
        _ => "AirPods",
    };
    let p = Pods {
        left: pct(left),
        right: pct(right),
        case: pct(case),
        charging: (flags & if flip { 0b010 } else { 0b001 } != 0, flags & if flip { 0b001 } else { 0b010 } != 0, flags & 0b100 != 0),
        model,
    };
    // nothing readable: not a battery message
    (p.left.is_some() || p.right.is_some() || p.case.is_some()).then_some(p)
}
