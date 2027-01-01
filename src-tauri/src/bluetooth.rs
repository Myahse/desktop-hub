//! Bluetooth devices: which are connected, what they are, and their battery.
//!
//! * Headsets, earbuds, controllers, mice and keyboards that report a battery to Windows
//!   give it through their device node (the same number the Settings app shows).
//! * PlayStation controllers tell it in their own signal (pads.rs).
//! * AirPods (and Beats) don't: their left, right and case batteries are in the short
//!   Bluetooth signals they send out. Those are read only while AirPods or Beats are
//!   connected to this PC, and only from the strongest nearby signal, so somebody else's
//!   earbuds don't show up.
//!
//! A background thread reads the list every 30 seconds while desktop mode is on (or right
//! away when a device connects).

use crate::device_art::{by_number, look, Look};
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
    /// it is being charged (only PlayStation controllers say so; earbuds: see `pods`)
    pub charging: bool,
    /// "audio", "input", "phone" or "other".
    pub kind: &'static str,
    pub pods: Option<Pods>,
    /// what it looks like
    pub look: Look,
    /// Apple's number for this model of earbuds, when Windows kept it
    pub apple: Option<u16>,
}

impl BtDevice {
    /// Its picture: AirPods renamed by their owner are still the model they say they are.
    pub fn look(&self) -> Look {
        self.pods.as_ref().map_or(self.look, |p| if p.model == "AirPods" { self.look } else { crate::device_art::look(p.model, "") })
    }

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
        let mut first = true;
        // something just came on: read often for a moment, its battery comes a little later
        let mut lively = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let woken = WAKE.swap(false, Ordering::SeqCst);
            if woken {
                lively = Instant::now() + Duration::from_secs(9);
            }
            let every = if Instant::now() < lively { 2 } else { 30 };
            if !(woken || last.elapsed() >= Duration::from_secs(every)) || !crate::native::desktop_active() {
                continue;
            }
            last = Instant::now();
            let mut list = read();
            let old = devices();
            // (known already, while the batteries are listened for)
            for d in list.iter_mut() {
                d.pods = old.iter().find(|o| o.name == d.name).and_then(|o| o.pods.clone());
            }
            if let Ok(mut l) = LIST.lock() {
                *l = list.clone();
            }
            // what wasn't there before (not what is on when the desktop starts)
            for d in list.iter().filter(|d| !first && !old.iter().any(|o| o.name == d.name)) {
                lively = Instant::now() + Duration::from_secs(9);
                crate::native_bar::device_card(d.clone());
            }
            first = false;
            // AirPods / Beats connected here: listen for their batteries a few seconds
            if let Some(d) = list.iter_mut().find(|d| d.kind == "audio" && (d.apple.is_some() || is_apple_audio(&d.name))) {
                // (nothing heard: the last reading stays a while; the case closes, the signal pauses)
                if let Some(p) = scan_pods(Duration::from_secs(6), d.apple) {
                    d.pods = Some(p);
                }
                if let Ok(mut l) = LIST.lock() {
                    *l = list;
                }
            }
        }
    });
}

/// Read again now (a device just connected).
pub fn refresh_now() {
    start();
    WAKE.store(true, Ordering::SeqCst);
}

/// The Bluetooth address at the end of a device's id ("...-aa:bb:cc:dd:ee:ff"), twelve small hex digits.
#[cfg(windows)]
fn address(id: &str) -> Option<String> {
    let a: String = id.rsplit('-').next()?.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().to_lowercase();
    (a.len() == 12).then_some(a)
}

/// Who made a paired device and its model number (Windows keeps them), from its id's end
/// ("...-aa:bb:cc:dd:ee:ff"): right even when it was given another name.
#[cfg(windows)]
fn made_by(id: &str) -> Option<(u16, u16)> {
    use windows::core::{w, HSTRING};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};
    let addr = address(id)?;
    let path = HSTRING::from(format!("SYSTEM\\CurrentControlSet\\Services\\BTHPORT\\Parameters\\Devices\\{addr}"));
    let read = |name| {
        let (mut v, mut len) = (0u32, 4u32);
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &path, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut len)) }.is_ok().then_some(v as u16)
    };
    Some((read(w!("VID"))?, read(w!("PID"))?))
}

/// Apple's number for its earbuds and headphones (0x20..).
fn apple_model(made: Option<(u16, u16)>) -> Option<u16> {
    made.filter(|(v, p)| matches!(v, 0x004C | 0x05AC) && p >> 8 == 0x20).map(|m| m.1)
}

fn is_apple_audio(name: &str) -> bool {
    let l = name.to_lowercase();
    l.contains("airpods") || l.contains("beats") || l.contains("powerbeats")
}

/// "Headphones (Galaxy Buds2 Hands-Free AG)" → "galaxybuds2": what two names of one device share.
pub fn key(name: &str) -> String {
    let inner = match (name.find('('), name.rfind(')')) {
        // (not the L of "Joy-Con (L)")
        (Some(a), Some(b)) if b > a + 3 => &name[a + 1..b],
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
    use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice, BluetoothMajorClass, BluetoothMinorClass};
    use windows::Devices::Enumeration::DeviceInformation;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let batteries = batteries();
    let battery = |name: &str| {
        let want = key(name);
        batteries.iter().find(|(k, _)| k.len() >= 3 && want.len() >= 3 && (k.contains(&want) || want.contains(k))).map(|(_, b)| *b)
    };
    let sony = crate::pads::sony();
    // (by its address; when it doesn't say it, the only one of that model)
    let listed = std::cell::RefCell::new(Vec::new());
    let pad = |id: Option<String>, made: Option<(u16, u16)>| {
        let here = || sony.iter();
        let addr = id.and_then(|id| address(&id));
        here().find(|p| !p.address.is_empty() && Some(&p.address) == addr.as_ref()).or_else(|| {
            let mut same = here().filter(|p| p.address.is_empty() && made == Some((0x054C, p.model)));
            same.next().filter(|_| same.next().is_none())
        }).inspect(|p| listed.borrow_mut().push(*p))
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
                let made = di.Id().ok().and_then(|id| made_by(&id.to_string()));
                let pad = pad(di.Id().ok().map(|id| id.to_string()), made);
                let class = di.Id().and_then(|id| BluetoothDevice::FromIdAsync(&id)).and_then(|op| op.get()).and_then(|d| d.ClassOfDevice());
                let major = class.as_ref().map_err(|e| e.clone()).and_then(|c| c.MajorClass());
                let sort = match (&major, class.as_ref().ok().and_then(|c| c.MinorClass().ok()).unwrap_or_default()) {
                    (Ok(BluetoothMajorClass::AudioVideo), BluetoothMinorClass::AudioVideoLoudspeaker | BluetoothMinorClass::AudioVideoPortableAudio | BluetoothMinorClass::AudioVideoHifiAudioDevice) => "speaker",
                    (Ok(BluetoothMajorClass::AudioVideo), _) => "headphones",
                    (Ok(BluetoothMajorClass::Peripheral), BluetoothMinorClass::PeripheralGamepad | BluetoothMinorClass::PeripheralJoystick) => "pad",
                    (Ok(BluetoothMajorClass::Peripheral), BluetoothMinorClass::PeripheralDigitalPen | BluetoothMinorClass::PeripheralDigitizerTablet) => "pen",
                    (Ok(BluetoothMajorClass::Phone), _) => "phone",
                    // (what else is typed on or pointed with says so in two bits of its number)
                    (Ok(BluetoothMajorClass::Peripheral), _) => match class.as_ref().ok().and_then(|c| c.RawValue().ok()).unwrap_or(0) >> 6 & 3 {
                        1 | 3 => "keyboard",
                        2 => "mouse",
                        _ => "",
                    },
                    _ => "",
                };
                let kind = major
                    .map(|m| match m {
                        BluetoothMajorClass::AudioVideo => "audio",
                        BluetoothMajorClass::Peripheral => "input",
                        BluetoothMajorClass::Phone => "phone",
                        _ => guess(&name),
                    })
                    .unwrap_or_else(|_| guess(&name));
                out.push(BtDevice { battery: pad.and_then(|p| p.battery).or_else(|| battery(&name)), charging: pad.is_some_and(|p| p.charging), kind, pods: None, look: by_number(made).unwrap_or_else(|| look(&name, sort)), apple: apple_model(made), name });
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
                let made = di.Id().ok().and_then(|id| made_by(&id.to_string()));
                // (the newer kind says what it is by a number: 15 is what you hold or type on)
                let sort = di
                    .Id()
                    .and_then(|id| BluetoothLEDevice::FromIdAsync(&id))
                    .and_then(|op| op.get())
                    .and_then(|d| d.Appearance())
                    .and_then(|a| Ok((a.Category()?, a.SubCategory()?)))
                    .map_or("", |a| match a {
                        (15, 1) => "keyboard",
                        (15, 2) => "mouse",
                        (15, 3 | 4) => "pad",
                        (15, 5 | 7) => "pen",
                        (3, _) => "watch",
                        (1, _) => "phone",
                        _ => "",
                    });
                let kind = if sort.is_empty() { guess(&name) } else if matches!(sort, "watch") { "other" } else if sort == "phone" { "phone" } else { "input" };
                out.push(BtDevice { battery: battery(&name), charging: false, kind, pods: None, look: by_number(made).unwrap_or_else(|| look(&name, sort)), apple: apple_model(made), name });
            }
        }
    }
    // PlayStation controllers on a cable (one that is on Bluetooth too is in the list already)
    for p in sony.iter().filter(|p| p.wired && !listed.borrow().iter().any(|l| std::ptr::eq(*l, *p))) {
        let look = by_number(Some((0x054C, p.model))).unwrap_or(Look::Pad);
        out.push(BtDevice { name: p.name.into(), battery: p.battery, charging: p.charging, kind: "input", pods: None, look, apple: None });
    }
    // Xbox controllers (their battery comes through XInput, not Bluetooth)
    // (those on Bluetooth are in the list already)
    let listed = out.iter().filter(|d| d.look == Look::Xbox).count();
    for (name, battery, _wired) in crate::gamer::controllers().into_iter().skip(listed) {
        out.push(BtDevice { name, battery, charging: false, kind: "input", pods: None, look: Look::Xbox, apple: None });
    }
    // LUCENT_PROBE_DEVICES=1 (testing): made-up ones
    if std::env::var_os("LUCENT_PROBE_DEVICES").is_some() {
        for (name, battery) in [("Test DualSense", Some(60)), ("Test Xbox Controller", Some(15)), ("Test Mouse", None), ("Test Keyboard", Some(90))] {
            out.push(BtDevice { name: name.into(), battery, charging: name.contains("DualSense"), kind: "input", pods: None, look: look(name, ""), apple: None });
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

/// Listens for AirPods' signal (of this `model`, if known) for up to `for_` and reads the closest one's batteries.
#[cfg(windows)]
fn scan_pods(for_: Duration, model: Option<u16>) -> Option<Pods> {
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
            // (somebody else's, of another model)
            if model.is_some_and(|m| v.len() > 4 && u16::from_be_bytes([v[4], v[3]]) != m) {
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
    // until they are heard (and a moment more, for closer ones), or something else came on
    let end = Instant::now() + for_;
    while Instant::now() < end && !WAKE.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(400));
        if best.lock().is_ok_and(|b| b.is_some()) {
            std::thread::sleep(Duration::from_millis(400));
            break;
        }
    }
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    best.lock().ok().and_then(|mut g| g.take()).map(|(_, p)| p)
}

#[cfg(not(windows))]
fn scan_pods(_: Duration, _: Option<u16>) -> Option<Pods> {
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

#[cfg(all(test, windows))]
mod tests {
    /// The controllers connected now, as the app lists them: `cargo test pads_in_the_list -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn pads_in_the_list() {
        for d in super::read().iter().filter(|d| d.look.is_pad()) {
            println!("{:?} battery {:?} charging {}", d.look, d.battery, d.charging);
        }
    }
}
