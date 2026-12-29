//! How long nobody has touched the PC. Some devices (a PS5 controller, a pen tablet, a tired
//! touchpad) tell Windows all the time that they were touched, so the pointer has to have
//! moved, or something to have been pressed: whether, never which. (The hub does the same.)

use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// a hand resting on the mouse isn't somebody coming back
const FAR: i32 = 24;

#[derive(Clone, Copy)]
struct Seen {
    at: (i32, i32),
    touched: Instant,
    looked: Instant,
}

impl Seen {
    fn look(was: Option<Self>, now: (i32, i32), key: bool, time: Instant) -> Self {
        match was {
            Some(s) if !key
                && (s.at.0 - now.0).abs() <= FAR
                && (s.at.1 - now.1).abs() <= FAR
                && time.duration_since(s.looked).as_secs() < 5 => Self { looked: time, ..s },
            _ => Self { at: now, touched: time, looked: time },
        }
    }
}

/// Seconds since somebody used the mouse or keyboard.
pub fn secs() -> f32 {
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let told = told();
    let now = Instant::now();
    let Ok(mut seen) = SEEN.lock() else { return told };
    // ten looks a second are plenty
    let s = match *seen {
        Some(s) if now.duration_since(s.looked) < Duration::from_millis(100) => s,
        was => {
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_err() {
                return told;
            }
            // (0xC3-0xDA: a controller's sticks and buttons, which may drift)
            let key = told < 5.0 && (1..=254).any(|v| !(0xC3..=0xDA).contains(&v) && unsafe { GetAsyncKeyState(v) } < 0);
            Seen::look(was, (p.x, p.y), key, now)
        }
    };
    *seen = Some(s);
    told.max(now.duration_since(s.touched).as_secs_f32())
}

/// What Windows says about it.
fn told() -> f32 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut li).as_bool() {
            GetTickCount().wrapping_sub(li.dwTime) as f32 / 1000.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_noisy_controller_is_not_somebody() {
        let t = Instant::now();
        let at = |n| t + Duration::from_secs(n);
        let mut s = Seen::look(None, (500, 500), false, t);
        for i in 1..=300 {
            s = Seen::look(Some(s), (500 + (i % 3) as i32, 500), false, at(i));
        }
        assert_eq!(s.touched, t);
        // a key, or the pointer going somewhere
        assert_eq!(Seen::look(Some(s), (500, 500), true, at(301)).touched, at(301));
        assert_eq!(Seen::look(Some(s), (560, 500), false, at(301)).touched, at(301));
        // not looked at for a while: who knows
        assert_eq!(Seen::look(Some(s), (500, 500), false, at(310)).touched, at(310));
    }
}
