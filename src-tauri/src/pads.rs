//! PlayStation controllers (DualSense, DualSense Edge, DualShock 4): their battery, by cable or Bluetooth.
//!
//! Windows doesn't pass it on, but the controller says it in every signal it sends. This only listens: nothing is
//! sent to the controller, and the game keeps getting every press. Over Bluetooth a controller that no game or Steam
//! has woken fully yet sends a short signal without the battery; it isn't woken for this, because older games no
//! longer understand it afterwards.

#[derive(Clone, Debug, PartialEq)]
pub struct Sony {
    pub name: &'static str,
    pub model: u16,
    pub wired: bool,
    /// 0–100 (it tells it in steps of ten)
    pub battery: Option<u8>,
    pub charging: bool,
    /// its Bluetooth address, twelve small hex digits (empty when it doesn't say)
    pub address: String,
}

/// (model, wired) of a Sony controller, from its path in Windows.
fn model(path: &str) -> Option<(u16, bool)> {
    let p = path.to_lowercase();
    let (at, wired) = match (p.find("vid_054c&pid_"), p.find("vid&0002054c_pid&")) {
        (Some(i), _) => (i + 13, true),
        (_, Some(i)) => (i + 17, false),
        _ => return None,
    };
    let m = u16::from_str_radix(p.get(at..at + 4)?, 16).ok()?;
    name(m).map(|_| (m, wired))
}

fn name(model: u16) -> Option<&'static str> {
    Some(match model {
        0x0CE6 => "DualSense",
        0x0DF2 => "DualSense Edge",
        0x05C4 | 0x09CC => "DualShock 4",
        _ => return None,
    })
}

/// The battery in one signal: (percent, charging).
fn battery(model: u16, wired: bool, s: &[u8]) -> Option<(u8, bool)> {
    let step = |n: u8| (n * 10 + 5).min(100);
    if matches!(model, 0x0CE6 | 0x0DF2) {
        let b = match (wired, s.first()?) {
            (true, 0x01) if s.len() >= 64 => s[53],
            (false, 0x31) if s.len() >= 78 => s[54],
            _ => return None,
        };
        return match (b >> 4, b & 0x0f) {
            (0, n) if n <= 10 => Some((step(n), false)),
            (1, n) if n <= 10 => Some((step(n), true)),
            (2, _) => Some((100, true)),
            // (too warm or too cold to charge: no number then)
            _ => None,
        };
    }
    let b = match (wired, s.first()?) {
        (true, 0x01) if s.len() >= 64 => s[30],
        (false, 0x11) if s.len() >= 78 => s[32],
        _ => return None,
    };
    match (b & 0x10 != 0, b & 0x0f) {
        (true, n) if n < 10 => Some((step(n), true)),
        (true, 10 | 11) => Some((100, true)),
        (false, n) if n <= 10 => Some((step(n), false)),
        _ => None,
    }
}

/// One that is on a cable and on Bluetooth at once is one controller: the cable's news go to the other.
fn together(all: Vec<Sony>) -> Vec<Sony> {
    let (cable, mut out): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| p.wired);
    for c in cable {
        // (by its address; one that doesn't say it goes with the first of its model that is still alone)
        let same = |p: &&mut Sony| !p.wired && p.model == c.model && if c.address.is_empty() || p.address.is_empty() { true } else { p.address == c.address };
        match out.iter_mut().find(same) {
            Some(p) => {
                p.wired = true;
                p.charging |= c.charging;
                p.battery = c.battery.or(p.battery);
            }
            None => out.push(c),
        }
    }
    out
}

/// The Sony controllers on this PC now.
#[cfg(windows)]
pub fn sony() -> Vec<Sony> {
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    // (everything you hold or type on)
    let hid = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
    let mut out = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&hid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return out };
        for i in 0.. {
            let mut d = SP_DEVICE_INTERFACE_DATA { cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set, None, &hid, i, &mut d).is_err() {
                break;
            }
            // (u32s: the struct wants to start at a multiple of four)
            let mut b = [0u32; 512];
            let detail = b.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &d, Some(detail), std::mem::size_of_val(&b) as u32, None, None).is_err() {
                continue;
            }
            let path = PCWSTR(std::ptr::addr_of!((*detail).DevicePath) as *const u16);
            let Some((model, wired)) = path.to_string().ok().and_then(|p| model(&p)) else { continue };
            let (address, level) = listen(path, model, wired).unwrap_or_default();
            out.push(Sony { name: name(model).unwrap_or("Controller"), model, wired, battery: level.map(|l| l.0), charging: level.is_some_and(|l| l.1), address });
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    together(out)
}

#[cfg(not(windows))]
pub fn sony() -> Vec<Sony> {
    Vec::new()
}

/// Hears a few of its signals (a third of a second at most): its address, and its battery if they tell it.
#[cfg(windows)]
unsafe fn listen(path: windows::core::PCWSTR, model: u16, wired: bool) -> Option<(String, Option<(u8, bool)>)> {
    use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetSerialNumberString;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::{CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    let h = CreateFileW(path, GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
    let mut serial = [0u16; 64];
    let told = HidD_GetSerialNumberString(h, serial.as_mut_ptr() as *mut _, std::mem::size_of_val(&serial) as u32);
    let mut address = String::from_utf16_lossy(&serial).chars().take_while(|c| *c != '\0').filter(char::is_ascii_hexdigit).collect::<String>().to_lowercase();
    if !told || address.len() != 12 {
        address.clear();
    }
    let mut level = None;
    if let Ok(event) = CreateEventW(None, true, false, None) {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(330);
        while level.is_none() {
            let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
            if left == 0 {
                break;
            }
            let (mut s, mut n) = ([0u8; 600], 0u32);
            let mut o = OVERLAPPED { hEvent: event, ..Default::default() };
            let asked = ReadFile(h, Some(&mut s), None, Some(&mut o));
            if asked.is_err_and(|e| e.code() != windows::Win32::Foundation::ERROR_IO_PENDING.to_hresult()) {
                break;
            }
            let heard = WaitForSingleObject(event, left) == WAIT_OBJECT_0;
            if !heard {
                let _ = CancelIoEx(h, Some(&o));
            }
            // (waits until Windows has let go of `s`)
            if GetOverlappedResult(h, &o, &mut n, true).is_err() {
                break;
            }
            level = battery(model, wired, &s[..(n as usize).min(s.len())]);
        }
        let _ = CloseHandle(event);
    }
    let _ = CloseHandle(h);
    Some((address, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_controllers() {
        assert_eq!(model(r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#8&1&1&0000#{4d1e55b2}"), Some((0x0CE6, false)));
        assert_eq!(model(r"\\?\HID#VID_054C&PID_0DF2&MI_03#8&1&0&0000#{4d1e55b2}"), Some((0x0DF2, true)));
        assert_eq!(model(r"\\?\hid#vid_054c&pid_0268#1"), None);
        assert_eq!(model(r"\\?\hid#vid_046d&pid_c52b#1"), None);
    }

    #[test]
    fn reads_the_battery() {
        let s = |id: u8, len: usize, at: usize, b: u8| {
            let mut v = vec![0u8; len];
            (v[0], v[at]) = (id, b);
            v
        };
        let five = 0x0CE6;
        assert_eq!(battery(five, false, &s(0x31, 78, 54, 0x03)), Some((35, false)));
        assert_eq!(battery(five, false, &s(0x31, 78, 54, 0x0a)), Some((100, false)));
        assert_eq!(battery(five, true, &s(0x01, 64, 53, 0x17)), Some((75, true)));
        assert_eq!(battery(five, true, &s(0x01, 64, 53, 0x2a)), Some((100, true)));
        // too warm, the short signal, nothing
        assert_eq!(battery(five, true, &s(0x01, 64, 53, 0xa5)), None);
        assert_eq!(battery(five, false, &s(0x01, 10, 9, 0x03)), None);
        assert_eq!(battery(five, false, &[]), None);
        let four = 0x09CC;
        assert_eq!(battery(four, true, &s(0x01, 64, 30, 0x1b)), Some((100, true)));
        assert_eq!(battery(four, false, &s(0x11, 78, 32, 0x04)), Some((45, false)));
        assert_eq!(battery(four, false, &s(0x01, 10, 9, 0x04)), None);
    }

    #[test]
    fn one_controller_is_one() {
        let p = |wired, battery, charging, address: &str| Sony { name: "DualSense", model: 0x0CE6, wired, battery, charging, address: address.into() };
        // on both at once, with and without its address on the cable
        for a in ["", "aabbccddeeff"] {
            assert_eq!(together(vec![p(true, Some(45), true, a), p(false, None, false, "aabbccddeeff")]), vec![p(true, Some(45), true, "aabbccddeeff")]);
        }
        // two different ones
        assert_eq!(together(vec![p(true, Some(45), true, "000000000001"), p(false, Some(85), false, "aabbccddeeff")]).len(), 2);
        // two without an address on cables, one on Bluetooth
        assert_eq!(together(vec![p(true, Some(45), true, ""), p(true, Some(95), true, ""), p(false, Some(45), false, "aabbccddeeff")]).len(), 2);
    }

    /// The real one, when it is on: `cargo test the_pad_here -- --ignored --nocapture` (its address isn't printed).
    #[test]
    #[ignore]
    fn the_pad_here() {
        let at = std::time::Instant::now();
        for p in sony() {
            println!("{} wired {} battery {:?} charging {} address {}", p.name, p.wired, p.battery, p.charging, p.address.len());
        }
        println!("{} ms", at.elapsed().as_millis());
    }
}
