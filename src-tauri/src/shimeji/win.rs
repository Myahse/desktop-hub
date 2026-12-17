//! The mascots on screen: one see-through, always-on-top window each, drawn with
//! Direct2D (the bar's toolkit), and the 25-ticks-a-second loop that moves them. Clicks go
//! through everywhere except the mascot's own pixels: there you can drag it, throw it, or
//! right-click for its menu.

use super::conf::{self, Mascot};
use super::rig::{self, Kind, Rig};
use super::sim::{Env, Runner, R};
use crate::native_bar::gfx::{rect, Gfx, Layer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tauri::AppHandle;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

/// The brain thinks 25 times a second; the live rig is drawn about 60 times a second.
const TICK_MS: u32 = 40;
const FRAME_MS: u32 = 15;
/// Most mascots at once (Breed stops there).
const LIMIT: usize = 50;

/// A mascot image: on the GPU for drawing, its alpha kept for hit-testing.
struct Img {
    bmp: ID2D1Bitmap1,
    w: u32,
    h: u32,
    alpha: Vec<u8>,
    /// Pixels per DIP: 2 for pictures named ...@2x.png (sharp on high-DPI screens).
    density: f32,
}

struct Pack {
    mascot: Rc<Mascot>,
    imgs: Vec<Option<Img>>,
    /// Drawn live by the rig (Momo): what pose each picture of the config stands for.
    kinds: Option<Vec<Kind>>,
    /// His painted body parts (parts/*.png); without them he is drawn with shapes.
    art: Option<rig::Art>,
}

struct Live {
    runner: Runner,
    pack: String,
    hwnd: HWND,
    layer: Layer,
    drawn: Option<(usize, bool)>,
    placed: Option<(i32, i32, i32, i32)>,
    /// Where the window's top-left is, in DIPs, and its size (for hit-testing).
    origin: (f32, f32, f32, f32),
    flip: bool,
    click_through: bool,
    /// The live body (rigged mascots), and where the feet were before the last brain tick.
    rig: Option<Rig>,
    prev_anchor: (i32, i32),
    /// Frame space → screen: the frame's top-left (DIPs) and the anchor x it mirrors round.
    frame: (f32, f32, f32),
}

struct World {
    app: AppHandle,
    gfx: Gfx,
    packs: HashMap<String, Pack>,
    live: Vec<Live>,
    env: Env,
    scale: f32,
    cursor_prev: (i32, i32),
}

thread_local! {
    static WORLD: RefCell<Option<World>> = const { RefCell::new(None) };
}

fn load_png(gfx: &Gfx, path: &std::path::Path) -> Option<Img> {
    let file = std::fs::File::open(path).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let px = &buf[..info.buffer_size()];
    let n = (w * h) as usize;
    let mut bgra = vec![0u8; n * 4];
    let mut alpha = vec![0u8; n];
    for i in 0..n {
        let (r, g, b, a) = match info.color_type {
            png::ColorType::Rgba => (px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]),
            png::ColorType::Rgb => (px[i * 3], px[i * 3 + 1], px[i * 3 + 2], 255),
            png::ColorType::GrayscaleAlpha => (px[i * 2], px[i * 2], px[i * 2], px[i * 2 + 1]),
            png::ColorType::Grayscale => (px[i], px[i], px[i], 255),
            _ => return None,
        };
        // premultiplied, as Direct2D wants it
        let m = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
        bgra[i * 4] = m(b);
        bgra[i * 4 + 1] = m(g);
        bgra[i * 4 + 2] = m(r);
        bgra[i * 4 + 3] = a;
        alpha[i] = a;
    }
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    let bmp = unsafe { gfx.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(bgra.as_ptr() as *const _), w * 4, &props).ok()? };
    let density = if path.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("@2x")) { 2.0 } else { 1.0 };
    Some(Img { bmp, w, h, alpha, density })
}

fn load_pack(gfx: &Gfx, dir: &std::path::Path) -> Result<Pack, String> {
    let mascot = conf::load(dir)?;
    // Momo is drawn live (his pictures only name poses), unless he has Kling clips
    if dir.file_name().is_some_and(|n| n == "Momo") && !dir.join("kling.json").exists() {
        let kinds = mascot.images.iter().map(|p| rig::kind_of(&p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())).collect();
        let n = mascot.images.len();
        let art = rig::Art::load(&gfx.dc, &dir.join("parts"));
        return Ok(Pack { mascot: Rc::new(mascot), imgs: (0..n).map(|_| None).collect(), kinds: Some(kinds), art });
    }
    let imgs: Vec<Option<Img>> = mascot.images.iter().map(|p| load_png(gfx, p)).collect();
    // A mascot whose pictures aren't drawn yet would only be an invisible window.
    if imgs.iter().all(|i| i.is_none()) {
        return Err("no pictures yet".into());
    }
    Ok(Pack { mascot: Rc::new(mascot), imgs, kinds: None, art: None })
}

fn to_r(r: RECT, s: f32) -> R {
    R { l: (r.left as f32 / s).round() as i32, t: (r.top as f32 / s).round() as i32, r: (r.right as f32 / s).round() as i32, b: (r.bottom as f32 / s).round() as i32 }
}

/// The active window, as mascots treat it: a normal app window in front.
fn active_window(scale: f32) -> Option<(R, isize)> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(fg, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        if cloaked != 0 {
            return None;
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(fg, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, std::mem::size_of::<RECT>() as u32).is_err() {
            GetWindowRect(fg, &mut r).ok()?;
        }
        if r.right - r.left < 120 || r.bottom - r.top < 80 {
            return None;
        }
        Some((to_r(r, scale), fg.0 as isize))
    }
}

impl World {
    fn read_env(&mut self) {
        unsafe {
            self.scale = GetDpiForSystem() as f32 / 96.0;
            let s = self.scale;
            let mut work = RECT::default();
            let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            let screen = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let cursor = ((pt.x as f32 / s).round() as i32, (pt.y as f32 / s).round() as i32);
            self.env.screen = to_r(screen, s);
            self.env.work = to_r(work, s);
            self.env.ie_prev = self.env.ie;
            self.env.ie_prev_id = self.env.ie_id;
            let ie = active_window(s);
            self.env.ie = ie.map(|w| w.0);
            self.env.ie_id = ie.map(|w| w.1);
            self.env.cursor_d = (cursor.0 - self.cursor_prev.0, cursor.1 - self.cursor_prev.1);
            self.env.cursor = cursor;
            self.cursor_prev = cursor;
            self.env.total = self.live.len();
            self.env.limit = LIMIT;
        }
    }

    fn spawn(&mut self, pack: &str, at: Option<(i32, i32)>, look_right: bool, behavior: &str) {
        let Some(p) = self.packs.get(pack) else { return };
        let w = self.env.work;
        let at = at.unwrap_or_else(|| {
            let x = w.l + 64 + (super::expr::random() * (w.w() - 128).max(1) as f64) as i32;
            (x, w.t + 100)
        });
        let runner = Runner::new(p.mascot.clone(), at, look_right, behavior, &self.env);
        let rig = p.kinds.as_ref().map(|_| if p.art.as_ref().is_some_and(|a| a.biped()) { Rig::new_biped() } else { Rig::new() });
        unsafe {
            let Ok(hinstance) = GetModuleHandleW(None) else { return };
            let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                w!("DesktopHubShimeji"),
                w!("Mascot"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance.into()),
                None,
            ) else {
                return;
            };
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            let Ok(layer) = Layer::new(&self.gfx, hwnd) else {
                let _ = DestroyWindow(hwnd);
                return;
            };
            self.live.push(Live {
                runner,
                pack: pack.to_string(),
                hwnd,
                layer,
                drawn: None,
                placed: None,
                origin: (0.0, 0.0, 0.0, 0.0),
                flip: false,
                click_through: true,
                prev_anchor: at,
                rig,
                frame: (0.0, 0.0, 64.0),
            });
        }
    }

    /// The brain: one Shimeji tick for every mascot.
    fn tick(&mut self) {
        self.read_env();
        let mut births = Vec::new();
        for l in &mut self.live {
            l.prev_anchor = l.runner.body.anchor;
            l.runner.tick(&self.env);
            for s in l.runner.body.spawn.drain(..) {
                births.push((l.pack.clone(), s));
            }
        }
        for (pack, s) in births {
            if self.live.len() < LIMIT {
                self.spawn(&pack, Some(s.at), s.look_right, &s.behavior);
            }
        }
    }

    /// Draws every mascot: pictures when they change, rigs every frame. `alpha` is how far
    /// we are between two brain ticks (0..1), `dt` the seconds since the last frame.
    fn render(&mut self, alpha: f32, dt: f32) {
        let scale = self.scale;
        let cursor = self.env.cursor;
        for l in &mut self.live {
            let Some(pack) = self.packs.get(&l.pack) else { continue };
            if let (Some(kinds), true) = (&pack.kinds, l.rig.is_some()) {
                draw_rig(&self.gfx, l, kinds, pack.art.as_ref(), alpha, dt, cursor, scale);
                hover_rig(l, cursor);
            } else {
                draw(&self.gfx, l, pack, scale);
                hover(l, pack, cursor);
            }
        }
    }

    fn find(&mut self, hwnd: HWND) -> Option<usize> {
        self.live.iter().position(|l| l.hwnd == hwnd)
    }

    fn remove(&mut self, i: usize) {
        let l = self.live.remove(i);
        unsafe {
            let _ = DestroyWindow(l.hwnd);
        }
    }
}

/// Draws the mascot's current image (mirrored when it looks right) and moves its window.
fn draw(gfx: &Gfx, l: &mut Live, pack: &Pack, scale: f32) {
    let b = &l.runner.body;
    let Some(idx) = b.image else { return };
    let Some(Some(img)) = pack.imgs.get(idx) else { return };
    let flip = b.look_right && !b.image_is_right;
    let (w, h) = (img.w as f32 / img.density, img.h as f32 / img.density);
    let ax = if flip { w - b.img_anchor.0 as f32 } else { b.img_anchor.0 as f32 };
    let (left, top) = (b.anchor.0 as f32 - ax, b.anchor.1 as f32 - b.img_anchor.1 as f32);
    l.origin = (left, top, w, h);
    l.flip = flip;
    let (pw, ph) = ((w * scale).ceil() as i32, (h * scale).ceil() as i32);
    let place = ((left * scale).round() as i32, (top * scale).round() as i32, pw, ph);
    if l.placed != Some(place) {
        l.placed = Some(place);
        unsafe {
            let _ = SetWindowPos(l.hwnd, Some(HWND_TOPMOST), place.0, place.1, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    if l.drawn == Some((idx, flip)) {
        return;
    }
    l.drawn = Some((idx, flip));
    let Ok(dc) = l.layer.begin(gfx, pw as u32, ph as u32, scale) else { return };
    unsafe {
        if flip {
            let mut base = Matrix3x2::identity();
            dc.GetTransform(&mut base);
            dc.SetTransform(&(Matrix3x2::scale_around(-1.0, 1.0, Vector2 { X: w / 2.0, Y: 0.0 }) * base));
        }
    }
    Gfx::draw_bitmap(&dc, &img.bmp, rect(0.0, 0.0, w, h), 1.0, None);
    let _ = l.layer.end(gfx);
}

/// Draws a rigged mascot this frame, its window following its (smoothed) feet.
#[allow(clippy::too_many_arguments)]
fn draw_rig(gfx: &Gfx, l: &mut Live, kinds: &[Kind], art: Option<&rig::Art>, alpha: f32, dt: f32, cursor: (i32, i32), scale: f32) {
    let b = &l.runner.body;
    let (cur, prev) = (b.anchor, l.prev_anchor);
    let jump = (cur.0 - prev.0).abs() + (cur.1 - prev.1).abs() > 120;
    let a = if jump || b.dragging { 1.0 } else { alpha.clamp(0.0, 1.0) };
    let anchor = (prev.0 as f32 + (cur.0 - prev.0) as f32 * a, prev.1 as f32 + (cur.1 - prev.1) as f32 * a);
    let kind = b.image.and_then(|i| kinds.get(i).copied()).unwrap_or(Kind::Stand);
    let img_anchor = (b.img_anchor.0 as f32, b.img_anchor.1 as f32);
    let look_right = b.look_right;
    let Some(rig) = l.rig.as_mut() else { return };
    rig.update(&rig::Input { kind, anchor, img_anchor, look_right, cursor: (cursor.0 as f32, cursor.1 as f32), dt });
    // the 128 frame's top-left on screen; the window has a margin round it
    let origin = (anchor.0 - img_anchor.0, anchor.1 - img_anchor.1);
    let (wx, wy) = (origin.0 - rig::MARGIN, origin.1 - rig::MARGIN);
    let (px, py) = ((wx * scale).floor(), (wy * scale).floor());
    // what rounding the window to whole pixels left over, drawn inside it
    let (fx, fy) = ((wx * scale - px) / scale, (wy * scale - py) / scale);
    let size = (rig::CANVAS * scale).ceil() as i32 + 2;
    let place = (px as i32, py as i32, size, size);
    if l.placed != Some(place) {
        l.placed = Some(place);
        unsafe {
            let _ = SetWindowPos(l.hwnd, Some(HWND_TOPMOST), place.0, place.1, size, size, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    l.frame = (origin.0, origin.1, img_anchor.0);
    let Ok(dc) = l.layer.begin(gfx, size as u32, size as u32, scale) else { return };
    {
        let factory: &windows::Win32::Graphics::Direct2D::ID2D1Factory = &gfx.factory;
        let paint = rig::Paint::new(&dc, factory);
        match art {
            Some(a) if a.biped() => paint.momo_toy(rig, (rig::MARGIN + fx, rig::MARGIN + fy), img_anchor.0, a),
            Some(a) => paint.momo_art(rig, (rig::MARGIN + fx, rig::MARGIN + fy), img_anchor.0, a),
            None => paint.momo(rig, (rig::MARGIN + fx, rig::MARGIN + fy), img_anchor.0),
        }
    }
    let _ = l.layer.end(gfx);
}

/// Clicks pass through except over the rigged mascot's body.
fn hover_rig(l: &mut Live, cursor: (i32, i32)) {
    let solid = l.runner.body.dragging || {
        let (ox, oy, ax) = l.frame;
        let mut q = (cursor.0 as f32 - ox, cursor.1 as f32 - oy);
        if let Some(rig) = &l.rig {
            if rig.face < 0.0 {
                q.0 = 2.0 * ax - q.0;
            }
            rig.hit(q)
        } else {
            false
        }
    };
    if solid == !l.click_through {
        return;
    }
    l.click_through = !solid;
    unsafe {
        let ex = GetWindowLongPtrW(l.hwnd, GWL_EXSTYLE);
        let t = WS_EX_TRANSPARENT.0 as isize;
        let _ = SetWindowLongPtrW(l.hwnd, GWL_EXSTYLE, if solid { ex & !t } else { ex | t });
    }
}

/// Clicks pass through except over the mascot's own pixels.
fn hover(l: &mut Live, pack: &Pack, cursor: (i32, i32)) {
    let (left, top, w, h) = l.origin;
    let (x, y) = (cursor.0 as f32 - left, cursor.1 as f32 - top);
    let mut solid = false;
    if l.runner.body.dragging {
        solid = true;
    } else if x >= 0.0 && y >= 0.0 && x < w && y < h {
        if let Some(Some(img)) = l.runner.body.image.and_then(|i| pack.imgs.get(i)) {
            let ix = ((if l.flip { w - 1.0 - x } else { x }) * img.density) as u32;
            let iy = (y * img.density) as u32;
            solid = img.alpha.get((iy * img.w + ix.min(img.w - 1)) as usize).is_some_and(|a| *a > 40);
        }
    }
    if solid == !l.click_through {
        return;
    }
    l.click_through = !solid;
    unsafe {
        let ex = GetWindowLongPtrW(l.hwnd, GWL_EXSTYLE);
        let t = WS_EX_TRANSPARENT.0 as isize;
        let _ = SetWindowLongPtrW(l.hwnd, GWL_EXSTYLE, if solid { ex & !t } else { ex | t });
    }
}

fn with_world<T>(f: impl FnOnce(&mut World) -> T) -> Option<T> {
    WORLD.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().map(f)))
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            // picked up
            with_world(|w| {
                if let Some(i) = w.find(hwnd) {
                    let env = w.env.clone();
                    let r = &mut w.live[i].runner;
                    r.body.dragging = true;
                    r.set_behavior("Dragged", &env);
                }
            });
            unsafe {
                SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            if msg == WM_LBUTTONUP {
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            // let go: thrown with the pointer's speed
            with_world(|w| {
                if let Some(i) = w.find(hwnd) {
                    let env = w.env.clone();
                    let r = &mut w.live[i].runner;
                    if r.body.dragging {
                        r.body.dragging = false;
                        r.set_behavior("Thrown", &env);
                    }
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            menu(hwnd);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn menu(hwnd: HWND) {
    let Some((pack, n)) = with_world(|w| w.find(hwnd).map(|i| (w.live[i].pack.clone(), w.live.len()))).flatten() else { return };
    let cmd = unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(m, MF_STRING, 1, w!("Another one"));
        let _ = AppendMenuW(m, MF_STRING, 2, w!("Follow the pointer"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(m, MF_STRING, 3, w!("Put this one away"));
        if n > 1 {
            let _ = AppendMenuW(m, MF_STRING, 4, w!("Put them all away"));
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None);
        let _ = DestroyMenu(m);
        c.0
    };
    with_world(|w| {
        let Some(i) = w.find(hwnd) else { return };
        let env = w.env.clone();
        match cmd {
            1 => {
                let look = w.live[i].runner.body.look_right;
                w.spawn(&pack, None, look, "Fall");
            }
            2 => w.live[i].runner.set_behavior("ChaseMouse", &env),
            3 => w.remove(i),
            4 => {
                while !w.live.is_empty() {
                    w.remove(0);
                }
            }
            _ => {}
        }
    });
}

pub fn run(app: AppHandle) -> Result<(), String> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let hinstance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hinstance.into(),
            lpszClassName: w!("DesktopHubShimeji"),
            hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let gfx = Gfx::new().map_err(|e| e.to_string())?;
        let mut packs = HashMap::new();
        let root = super::mascots_dir(&app).ok_or("no mascots folder")?;
        for name in super::chosen(&app) {
            match load_pack(&gfx, &root.join(&name)) {
                Ok(p) => {
                    packs.insert(name, p);
                }
                Err(e) => eprintln!("[shimeji] {name}: {e}"),
            }
        }
        if packs.is_empty() {
            return Err("no mascots to run".into());
        }
        let names: Vec<String> = packs.keys().cloned().collect();
        let mut world = World { app, gfx, packs, live: Vec::new(), env: Env::default(), scale: 1.0, cursor_prev: (0, 0) };
        world.read_env();
        for n in names {
            world.spawn(&n, None, false, "Fall");
        }
        WORLD.with(|w| *w.borrow_mut() = Some(world));
        SetTimer(None, 0, FRAME_MS, None);
        let tick = std::time::Duration::from_millis(TICK_MS as u64);
        let mut last_tick = std::time::Instant::now();
        let mut last_frame = std::time::Instant::now();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && msg.hwnd.0.is_null() {
                let now = std::time::Instant::now();
                // the brain at its own steady pace (catching up a little if we fell behind)
                if now.duration_since(last_tick) > tick * 6 {
                    last_tick = now - tick;
                }
                while now.duration_since(last_tick) >= tick {
                    with_world(|w| w.tick());
                    last_tick += tick;
                }
                let alpha = now.duration_since(last_tick).as_secs_f32() / tick.as_secs_f32();
                let dt = now.duration_since(last_frame).as_secs_f32();
                last_frame = now;
                with_world(|w| w.render(alpha, dt));
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        WORLD.with(|w| {
            if let Some(mut world) = w.borrow_mut().take() {
                while !world.live.is_empty() {
                    world.remove(0);
                }
                let _ = &world.app;
            }
        });
    }
    Ok(())
}
