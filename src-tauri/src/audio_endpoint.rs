#[cfg(windows)]
mod win {
    use std::sync::Mutex;

    use windows::Win32::Media::Audio::{
        Endpoints::IAudioEndpointVolume, eConsole, eRender, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
    };

    static AUDIO_LOCK: Mutex<()> = Mutex::new(());

    fn endpoint_volume() -> Result<IAudioEndpointVolume, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("Audio device enumerator failed: {e}"))?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| format!("Default audio endpoint failed: {e}"))?;
            device
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .map_err(|e| format!("Audio volume interface failed: {e}"))
        }
    }

    fn tap_key(vk: VIRTUAL_KEY) {
        unsafe {
            let down = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        dwFlags: Default::default(),
                        ..Default::default()
                    },
                },
            };
            let up = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            };
            let inputs = [down, up];
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn get_master_volume() -> Result<(f32, bool), String> {
        let _guard = AUDIO_LOCK.lock().map_err(|e| format!("Audio lock failed: {e}"))?;
        unsafe {
            let volume = endpoint_volume()?;
            let level = volume
                .GetMasterVolumeLevelScalar()
                .map_err(|e| format!("Read volume failed: {e}"))?
                .clamp(0.0, 1.0);
            let muted = volume
                .GetMute()
                .map_err(|e| format!("Read mute failed: {e}"))?
                .as_bool();
            Ok((level, muted))
        }
    }

    pub fn set_master_volume(level: f32) -> Result<(), String> {
        let _guard = AUDIO_LOCK.lock().map_err(|e| format!("Audio lock failed: {e}"))?;
        unsafe {
            let volume = endpoint_volume()?;
            volume
                .SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
                .map_err(|e| format!("Set volume failed: {e}"))
        }
    }

    pub fn set_master_mute(muted: bool) -> Result<(), String> {
        let _guard = AUDIO_LOCK.lock().map_err(|e| format!("Audio lock failed: {e}"))?;
        unsafe {
            let volume = endpoint_volume()?;
            volume
                .SetMute(muted, std::ptr::null())
                .map_err(|e| format!("Set mute failed: {e}"))
        }
    }

    pub fn nudge_master_volume(direction: &str) -> Result<(), String> {
        let _guard = AUDIO_LOCK.lock().map_err(|e| format!("Audio lock failed: {e}"))?;
        let vk = match direction.trim().to_ascii_lowercase().as_str() {
            "up" | "volume_up" | "louder" => VK_VOLUME_UP,
            "down" | "volume_down" | "quieter" => VK_VOLUME_DOWN,
            "mute" | "toggle_mute" => VK_VOLUME_MUTE,
            other => return Err(format!("Unknown volume direction: {other}")),
        };
        tap_key(vk);
        Ok(())
    }
}

#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
pub fn get_master_volume() -> Result<(f32, bool), String> {
    Ok((0.5, false))
}

#[cfg(not(windows))]
pub fn set_master_volume(_level: f32) -> Result<(), String> {
    Err("Volume control is only supported on Windows".into())
}

#[cfg(not(windows))]
pub fn set_master_mute(_muted: bool) -> Result<(), String> {
    Err("Mute control is only supported on Windows".into())
}

#[cfg(not(windows))]
pub fn nudge_master_volume(_direction: &str) -> Result<(), String> {
    Err("Volume control is only supported on Windows".into())
}
