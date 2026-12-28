//! What is behind the glass, live: Windows hands over the picture of a window (the desktop
//! with its icons and widgets, the app right behind) on the graphics card, where the lens
//! bends it. It never leaves there, and nothing is kept or sent: all
//! that is asked about it is how bright it is on the whole, so that the writing reads on it.

use super::lens::{Lens, Place, Rim};
use crate::native_bar::gfx::Gfx;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D11::{ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_TEXTURE2D_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Sent to the glass window when what is behind it has changed.
pub const WM_CHANGED: u32 = WM_APP + 94;

/// The least time between two pictures of the same window (in 100 ns): 120 a second (only
/// when it changes: a still window sends none, a film as many as it has).
const EVERY: i64 = 83_333;

/// The live picture of one window.
pub struct Live {
    pub hwnd: isize,
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    /// Only this much of it is had, from its corner on: what the glass can show.
    reach: (i32, i32),
    told: Arc<AtomicBool>,
    /// (held as long as it is shown: its texture goes back to the pool with it)
    now: Option<(Direct3D11CaptureFrame, ID3D11ShaderResourceView, (f32, f32))>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.now = None;
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Live {
    /// Starts looking at `hwnd`, as far as `reach`, for the glass window `glass`.
    pub fn new(gfx: &Gfx, hwnd: isize, glass: HWND, reach: (i32, i32)) -> Result<Self> {
        unsafe {
            let dxgi: IDXGIDevice = gfx.raw().0.cast()?;
            let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
            let make = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = make.CreateForWindow(HWND(hwnd as *mut _))?;
            let size = item.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, part(size, reach))?;
            let session = pool.CreateCaptureSession(&item)?;
            // (without this Windows draws a yellow frame around it: then rather not at all)
            session.SetIsBorderRequired(false)?;
            let _ = session.SetIsCursorCaptureEnabled(false);
            let _ = session.SetMinUpdateInterval(TimeSpan { Duration: EVERY });
            let told = Arc::new(AtomicBool::new(false));
            let (tell, to) = (told.clone(), glass.0 as isize);
            pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
                if !tell.swap(true, Ordering::SeqCst) {
                    let _ = PostMessageW(Some(HWND(to as *mut _)), WM_CHANGED, WPARAM(0), LPARAM(0));
                }
                Ok(())
            }))?;
            session.StartCapture()?;
            Ok(Self { hwnd, device, pool, session, size, reach, told, now: None })
        }
    }

    /// Takes its newest picture, if there is one.
    pub fn look(&mut self, gfx: &Gfx) -> bool {
        if !self.told.swap(false, Ordering::SeqCst) {
            return false;
        }
        let mut newest = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            newest = Some(f);
        }
        let Some(frame) = newest else { return false };
        let shown = || -> Result<_> {
            unsafe {
                let t: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                t.GetDesc(&mut desc);
                let mut view = None;
                gfx.raw().0.CreateShaderResourceView(&t, None, Some(&mut view))?;
                Ok((view.ok_or_else(windows::core::Error::empty)?, (desc.Width as f32, desc.Height as f32), frame.ContentSize()?))
            }
        };
        let Ok((view, dims, size)) = shown() else { return false };
        self.now = Some((frame, view, dims));
        if size != self.size && size.Width > 0 && size.Height > 0 {
            // it was resized: the next pictures come in its new size
            self.size = size;
            let _ = self.pool.Recreate(&self.device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, part(size, self.reach));
        }
        true
    }

    /// Its picture, that picture's size, and where the window is on the screen now.
    pub fn shown(&self) -> Option<(&ID3D11ShaderResourceView, (f32, f32), RECT)> {
        let (_, view, dims) = self.now.as_ref()?;
        Some((view, *dims, frame(self.hwnd)?))
    }
}

/// Where a window is seen on the screen.
fn frame(hwnd: isize) -> Option<RECT> {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    let mut r = RECT::default();
    unsafe { DwmGetWindowAttribute(HWND(hwnd as *mut _), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, std::mem::size_of::<RECT>() as u32) }.ok()?;
    Some(r)
}

fn part(size: SizeInt32, reach: (i32, i32)) -> SizeInt32 {
    SizeInt32 { Width: size.Width.min(reach.0).max(1), Height: size.Height.min(reach.1).max(1) }
}

/// How far into the window at `win` glass at `glass` can see, from the window's corner.
fn reach(win: &RECT, glass: &RECT) -> (i32, i32) {
    let far = |to: i32, from: i32, size: i32| (to - from).clamp(1, size.max(1));
    (far(glass.right, win.left, win.right - win.left), far(glass.bottom, win.top, win.bottom - win.top))
}

/// Does a picture that goes as far as `has` do for `need`? (Not one far bigger than needed:
/// a whole maximized window is 30 MB, the strip under the island one.)
fn does(has: (i32, i32), need: (i32, i32)) -> bool {
    has.0 >= need.0 && has.1 >= need.1 && has.0 as i64 * has.1 as i64 <= 3 * roomy(need).0 as i64 * roomy(need).1 as i64
}

/// `need` with some room, so that a window that moves isn't asked for anew all the time.
fn roomy(need: (i32, i32)) -> (i32, i32) {
    (need.0 + 64, need.1 + need.1.min(192) / 2)
}

/// The live pictures some glass needs, the nearest window first.
#[derive(Default)]
pub struct Watch {
    live: Vec<Live>,
    /// Windows whose picture can't be had.
    refused: Vec<isize>,
    /// Asked for with another reach: they take over once their picture is there.
    next: Vec<Live>,
    /// How far into each window the glass saw last, and when that last changed.
    saw: Vec<(isize, (i32, i32))>,
    moved: Option<Instant>,
}

/// The glass, or what is behind it, moved less than this ago: it is still moving.
const STILL: Duration = Duration::from_millis(1000);

impl Watch {
    pub fn clear(&mut self) {
        self.live.clear();
        self.next.clear();
        self.refused.clear();
        self.saw.clear();
    }

    /// Follows these windows and no others, for the window `glass`; with each, the part of
    /// the screen it is wanted for. True if one of them looks
    /// different now.
    pub fn follow(&mut self, gfx: &Gfx, glass: HWND, want: &[(isize, RECT)]) -> bool {
        let before = self.live.len();
        let wanted = |h: isize| want.iter().any(|w| w.0 == h);
        self.live.retain(|l| wanted(l.hwnd));
        self.next.retain(|l| wanted(l.hwnd));
        self.refused.retain(|h| wanted(*h));
        self.saw.retain(|s| wanted(s.0));
        let mut changed = self.live.len() != before;
        for (h, part) in want {
            if self.refused.contains(h) {
                continue;
            }
            let Some(win) = frame(*h) else { continue };
            let need = reach(&win, part);
            match self.saw.iter_mut().find(|s| s.0 == *h) {
                Some(s) if s.1 != need => (s.1, self.moved) = (need, Some(Instant::now())),
                Some(_) => {}
                None => self.saw.push((*h, need)),
            }
            // (asking takes a moment: while something moves, once, for the whole window,
            // rather than again and again for a bit more of it)
            let moving = self.moved.is_some_and(|t| t.elapsed() < STILL);
            let whole = (win.right - win.left, win.bottom - win.top);
            let has = |all: &[Live]| all.iter().find(|l| l.hwnd == *h).map(|l| if moving { l.reach.0 >= need.0 && l.reach.1 >= need.1 } else { does(l.reach, need) });
            let (now, soon) = (has(&self.live), has(&self.next));
            if now == Some(true) {
                self.next.retain(|l| l.hwnd != *h);
            } else if soon != Some(true) {
                self.next.retain(|l| l.hwnd != *h);
                match Live::new(gfx, *h, glass, if moving { whole } else { roomy(need) }) {
                    Ok(l) if now.is_some() => self.next.push(l),
                    Ok(l) => self.live.push(l),
                    Err(_) => self.refused.push(*h),
                }
            }
        }
        self.live.sort_by_key(|l| want.iter().position(|w| w.0 == l.hwnd));
        changed | self.look(gfx)
    }

    /// Is there a new picture to be taken?
    pub fn waiting(&self) -> bool {
        self.live.iter().chain(&self.next).any(|l| l.told.load(Ordering::SeqCst))
    }

    /// Takes the newest pictures. True if there were any.
    pub fn look(&mut self, gfx: &Gfx) -> bool {
        let mut changed = false;
        for mut l in std::mem::take(&mut self.next) {
            if !l.look(gfx) {
                self.next.push(l);
                continue;
            }
            match self.live.iter_mut().find(|o| o.hwnd == l.hwnd) {
                Some(o) => *o = l,
                None => self.live.push(l),
            }
            changed = true;
        }
        for l in &mut self.live {
            changed |= l.look(gfx);
        }
        changed
    }

    /// Their pictures, the furthest first, as seen from glass whose corner is at `at`.
    pub fn pieces(&self, at: (i32, i32)) -> Vec<Piece> {
        let place = |l: &Live| {
            let (view, size, r) = l.shown()?;
            Some((l.hwnd, view.clone(), Place { at: ((r.left - at.0) as f32, (r.top - at.1) as f32), size }))
        };
        self.live.iter().rev().filter_map(place).collect()
    }
}

pub type Piece = (isize, ID3D11ShaderResourceView, Place);

/// The rims that can be bent as they are: not where a window lies behind whose picture isn't
/// there (glass whose corner is at `at` on the screen).
pub fn known(rims: &[Rim], behind: &[(isize, [i32; 4])], live: &[Piece], at: (i32, i32)) -> Vec<Rim> {
    let free = |r: &&Rim| {
        let (x, y) = (r.r[0] as i32 + at.0, r.r[1] as i32 + at.1);
        !behind.iter().any(|(h, w)| x < w[2] && x + r.r[2] as i32 > w[0] && y < w[3] && y + r.r[3] as i32 > w[1] && !live.iter().any(|l| l.0 == *h))
    };
    rims.iter().filter(free).copied().collect()
}

/// The wallpaper's picture, for the glass to bend: its longer side at most this.
const WALL_MOST: u32 = 1920;

/// Which wallpaper it is: Windows may put another picture under the same name, or lay it
/// out another way.
pub type Which = (Option<String>, Option<std::time::SystemTime>, u32);

pub fn which_wall() -> Which {
    let path = crate::desktop_icons::wallpaper_path();
    let at = path.as_ref().and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
    (path, at, super::ui::wallpaper_style())
}

/// The wallpaper, and how Windows lays it out.
pub struct Wall {
    pub which: Which,
    pic: (f32, f32),
    style: u32,
    pub lens: Option<Lens>,
}

impl Wall {
    pub fn load(gfx: &Gfx) -> Self {
        let which = which_wall();
        let bmp = which.0.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| gfx.decode_max(&b, WALL_MOST));
        let pic = bmp.as_ref().map(|b| unsafe { b.GetPixelSize() }).map_or((0.0, 0.0), |s| (s.width as f32, s.height as f32));
        Self { pic, style: which.2, which, lens: bmp.and_then(|b| Lens::new(gfx, &b).ok()) }
    }

    /// Where it is, seen from glass whose corner is at `at` on the screen `m`.
    pub fn place(&self, m: &RECT, at: (i32, i32)) -> Option<Place> {
        // (the lyrics lie over it)
        if crate::lyric_desk::shows() {
            return None;
        }
        let (k, off) = super::ui::wall_fit(self.style, self.pic, ((m.right - m.left) as f32, (m.bottom - m.top) as f32))?;
        Some(Place { at: ((m.left - at.0) as f32 + off.0, (m.top - at.1) as f32 + off.1), size: (self.pic.0 * k.0, self.pic.1 * k.1) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_part_the_glass_can_see_is_had() {
        let app = RECT { left: 0, top: 0, right: 2560, bottom: 1500 };
        // the island, at the top: a strip
        let need = reach(&app, &RECT { left: 1000, top: 0, right: 1500, bottom: 40 });
        assert_eq!(need, (1500, 40));
        assert!(does(roomy(need), need) && !does((2560, 1500), need));
        // the taskbar, at the bottom: all of it, never more than there is
        assert_eq!(reach(&app, &RECT { left: 200, top: 1480, right: 2700, bottom: 1590 }), (2560, 1500));
        assert!(!does((1564, 60), (1500, 90)));
    }
}
