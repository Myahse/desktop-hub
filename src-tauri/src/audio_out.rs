//! Where the sound goes: the speakers, headphones and Bluetooth earbuds Windows knows,
//! switching the default one, and connecting or disconnecting Bluetooth audio.
//!
//! Windows has no public call for either, so this uses what its own sound settings use:
//! the audio policy interface to set the default output, and the Bluetooth audio driver's
//! "reconnect" / "disconnect" request, reached through the output's device topology.

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: String,
    /// "Speakers (Realtek Audio)" → shown as is; Bluetooth: the device's own name.
    pub name: String,
    /// Plugged in / connected now.
    pub active: bool,
    pub default: bool,
    pub bluetooth: bool,
    pub battery: Option<u8>,
}

#[cfg(windows)]
mod win {
    use super::Output;
    use windows::core::{interface, IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, PCWSTR};
    use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        eCommunications, eConsole, eMultimedia, eRender, IConnector, IDeviceTopology, IMMDevice, IMMDeviceEnumerator, IPart, MMDeviceEnumerator,
        DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED,
    };
    use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSPROPERTY_ONESHOT_DISCONNECT, KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_GET, KSPROPSETID_BtAudio};
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
    use windows::Win32::Foundation::PROPERTYKEY;

    /// Windows' audio policy (what Sound settings uses to pick the default output).
    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    unsafe trait IPolicyConfig: IUnknown {
        fn get_mix_format(&self) -> HRESULT;
        fn get_device_format(&self) -> HRESULT;
        fn reset_device_format(&self) -> HRESULT;
        fn set_device_format(&self) -> HRESULT;
        fn get_processing_period(&self) -> HRESULT;
        fn set_processing_period(&self) -> HRESULT;
        fn get_share_mode(&self) -> HRESULT;
        fn set_share_mode(&self) -> HRESULT;
        fn get_property_value(&self) -> HRESULT;
        fn set_property_value(&self) -> HRESULT;
        fn set_default_endpoint(&self, id: PCWSTR, role: u32) -> HRESULT;
    }
    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    fn enumerator() -> Option<IMMDeviceEnumerator> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
        }
    }

    unsafe fn prop(dev: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let v = store.GetValue(key).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }

    /// The device behind an output (its kernel-streaming filter), to ask the Bluetooth driver.
    unsafe fn filter_of(en: &IMMDeviceEnumerator, dev: &IMMDevice) -> Option<(IMMDevice, String)> {
        let topo: IDeviceTopology = dev.Activate(CLSCTX_ALL, None).ok()?;
        let conn: IConnector = topo.GetConnector(0).ok()?;
        let other: IConnector = conn.GetConnectedTo().ok()?;
        let part: IPart = other.cast().ok()?;
        let ftopo = part.GetTopologyObject().ok()?;
        let fid = ftopo.GetDeviceId().ok()?;
        let id = fid.to_string().ok()?;
        CoTaskMemFree(Some(fid.0 as *const _));
        let fdev = en.GetDevice(PCWSTR(id.encode_utf16().chain(Some(0)).collect::<Vec<_>>().as_ptr())).ok()?;
        Some((fdev, id))
    }

    pub fn outputs() -> Vec<Output> {
        let Some(en) = enumerator() else { return Vec::new() };
        let enum_key = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 24 };
        let name_key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
        let batteries = crate::bluetooth::batteries();
        let mut out = Vec::new();
        unsafe {
            let default = en.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| d.GetId().ok()).and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            });
            let Ok(list) = en.EnumAudioEndpoints(eRender, windows::Win32::Media::Audio::DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0)) else { return out };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(dev) = list.Item(i) else { continue };
                let Some(id) = dev.GetId().ok().and_then(|p| {
                    let s = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                }) else {
                    continue;
                };
                let state = dev.GetState().unwrap_or_default();
                let bluetooth = prop(&dev, &enum_key).is_some_and(|e| e.to_ascii_uppercase().starts_with("BTH"));
                // unplugged wired jacks are just noise: only Bluetooth ones can be reconnected
                if state != DEVICE_STATE_ACTIVE && !bluetooth {
                    continue;
                }
                let full = prop(&dev, &name_key).unwrap_or_else(|| "Output".into());
                let name = if bluetooth {
                    match (full.find('('), full.rfind(')')) {
                        (Some(a), Some(b)) if b > a + 1 => full[a + 1..b].to_string(),
                        _ => full.clone(),
                    }
                } else {
                    full.clone()
                };
                let key = crate::bluetooth::key(&name);
                let battery = if bluetooth {
                    batteries.iter().find(|(k, _)| k.len() >= 3 && key.len() >= 3 && (k.contains(&key) || key.contains(k))).map(|(_, b)| *b)
                } else {
                    None
                };
                out.push(Output { default: default.as_deref() == Some(id.as_str()), active: state == DEVICE_STATE_ACTIVE, bluetooth, battery, name, id });
            }
        }
        // the one playing first, then connected, then the Bluetooth ones to connect
        out.sort_by_key(|o| (!o.default, !o.active));
        out
    }

    pub fn set_default(id: &str) -> bool {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(policy) = CoCreateInstance::<_, IPolicyConfig>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) else { return false };
            let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            let mut ok = true;
            for role in [eConsole, eMultimedia, eCommunications] {
                ok &= policy.set_default_endpoint(PCWSTR(wide.as_ptr()), role.0 as u32).is_ok();
            }
            ok
        }
    }

    pub fn bt_connect(id: &str, connect: bool) -> bool {
        let Some(en) = enumerator() else { return false };
        unsafe {
            let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            let Ok(dev) = en.GetDevice(PCWSTR(wide.as_ptr())) else { return false };
            let Some((filter, fid)) = filter_of(&en, &dev) else { return false };
            if !fid.to_ascii_uppercase().contains("BTH") {
                return false;
            }
            let Ok(ks) = filter.Activate::<IKsControl>(CLSCTX_ALL, None) else { return false };
            let mut p = KSIDENTIFIER::default();
            p.Anonymous.Anonymous.Set = KSPROPSETID_BtAudio;
            p.Anonymous.Anonymous.Id = (if connect { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT }).0 as u32;
            p.Anonymous.Anonymous.Flags = KSPROPERTY_TYPE_GET;
            let mut got = 0u32;
            ks.KsProperty(&p, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut got).is_ok()
        }
    }
}

#[cfg(windows)]
pub use win::{bt_connect, outputs, set_default};

#[cfg(not(windows))]
pub fn outputs() -> Vec<Output> {
    Vec::new()
}
#[cfg(not(windows))]
pub fn set_default(_: &str) -> bool {
    false
}
#[cfg(not(windows))]
pub fn bt_connect(_: &str, _: bool) -> bool {
    false
}
