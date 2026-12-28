//! GPU drawing for the native taskbar: Direct3D 11 → Direct2D for drawing,
//! DirectComposition to put the result on screen with per-pixel transparency, and
//! DirectWrite for text. The window has no redirection bitmap, so DWM composes our
//! visual directly: no GDI, no WebView.

use std::collections::HashMap;
use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::{HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END,
    D2D1_FIGURE_END_CLOSED,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Brush, ID2D1Device, ID2D1DeviceContext, ID2D1DeviceContext5,
    ID2D1Factory1, ID2D1StrokeStyle, ID2D1SvgDocument, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID,
    D2D1_LINE_JOIN_ROUND, D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    ID2D1Geometry, ID2D1LinearGradientBrush, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_OPTIONS,
    D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR, D2D1_BUFFER_PRECISION_8BPC_UNORM,
    D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT, D2D1_COLOR_SPACE_SRGB,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionDesktopDevice, IDCompositionSurface, IDCompositionTarget,
    IDCompositionVisual2, IDCompositionVisual3,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_BITMAP_OPTIONS_TARGET, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT, ID2D1Image, ID2D1RadialGradientBrush,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_BORDER_MODE_HARD, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D_SIZE_U};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows_numerics::{Matrix3x2, Vector2};

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn rounded(r: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }
}

/// Devices and factories, shared by every window of the bar (the bar and its popovers).
/// Pass as the weight to get handwriting (Segoe Script) instead of the UI font.
pub const SCRIPT: u32 = 9999;
/// Pass as the weight to get letters that are all as wide as each other (Consolas), for code.
pub const MONO: u32 = 9998;

pub struct Gfx {
    _device: std::sync::Arc<Shared>,
    pub factory: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    pub dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
    dcomp: IDCompositionDesktopDevice,
    formats: HashMap<(u32, u32, bool), IDWriteTextFormat>,
    svgs: HashMap<(&'static str, u32), Option<ID2D1SvgDocument>>,
    svg_docs: HashMap<u64, Option<ID2D1SvgDocument>>,
    /// Pictures of wireless devices (small ones for lists, big ones for the card).
    devices: HashMap<(crate::device_art::Look, String, bool, bool), Option<ID2D1Bitmap1>>,
    /// Text laid out already: shaping text is the costliest part of a frame, and the
    /// same labels are drawn every frame. Keyed by (text, format, box size).
    layouts: std::cell::RefCell<HashMap<(String, usize, u32, u32), IDWriteTextLayout>>,
    /// Brushes are made once per colour (and gradient colour sets once per set of stops):
    /// creating them anew for every shape of every frame was a large part of a frame.
    solids: std::cell::RefCell<HashMap<[u32; 4], ID2D1SolidColorBrush>>,
    stop_sets: std::cell::RefCell<HashMap<Vec<u32>, windows::Win32::Graphics::Direct2D::ID2D1GradientStopCollection1>>,
    round: Option<ID2D1StrokeStyle>,
    /// For what is recorded, to be drawn blurred; the grain of `grain`.
    side: Option<ID2D1DeviceContext>,
    /// A small picture that is drawn anew every frame (see `aside`).
    small: Option<(u32, u32, ID2D1Bitmap1)>,
    grain: Option<windows::Win32::Graphics::Direct2D::ID2D1BitmapBrush>,
}

impl Gfx {
    /// The bare devices, for what Direct2D doesn't draw.
    pub fn raw(&self) -> (&ID3D11Device, &IDCompositionDesktopDevice) {
        (&self._device._d3d, &self.dcomp)
    }
}

/// A picture that isn't drawn by Direct2D: the bent edges of the glass (native_hub/lens.rs).
pub struct Sheet {
    pub on: IDCompositionVisual2,
    pub surface: Option<(IDCompositionSurface, u32, u32)>,
}

/// One window's picture: a composition target, its root visual and a surface.
pub struct Layer {
    /// None for a picture inside another one, whose window is not its own to clear.
    target: Option<IDCompositionTarget>,
    dcomp: IDCompositionDesktopDevice,
    pub root: IDCompositionVisual2,
    surface: Option<(IDCompositionSurface, u32, u32)>,
    /// The rounded shape it is cut to: width, height, radius.
    cut: Option<(u32, u32, u32)>,
    /// The glass under it, and the picture itself on top of that (see `over_glass`).
    pub back: Option<Sheet>,
    page: Option<IDCompositionVisual2>,
}

/// Takes a picture off its window. Without it, Windows keeps the picture (and with it the
/// graphics device and its memory) long after the window is gone.
fn detach(dcomp: &IDCompositionDesktopDevice, target: Option<&IDCompositionTarget>, root: &IDCompositionVisual2) {
    unsafe {
        let _ = root.SetContent(None);
        if let Some(t) = target {
            let _ = t.SetRoot(None);
        }
        let _ = dcomp.Commit();
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        detach(&self.dcomp, self.target.as_ref(), &self.root);
    }
}

impl Layer {
    pub fn new(gfx: &Gfx, hwnd: HWND) -> Result<Self> {
        unsafe {
            let target = gfx.dcomp.CreateTargetForHwnd(hwnd, true)?;
            let root = gfx.dcomp.CreateVisual()?;
            target.SetRoot(&root)?;
            Ok(Self { target: Some(target), dcomp: gfx.dcomp.clone(), root, surface: None, cut: None, back: None, page: None })
        }
    }

    /// The same, with a `Sheet` of glass under what is drawn.
    pub fn over_glass(gfx: &Gfx, hwnd: HWND) -> Result<Self> {
        let mut layer = Self::new(gfx, hwnd)?;
        unsafe {
            let (on, page) = (gfx.dcomp.CreateVisual()?, gfx.dcomp.CreateVisual()?);
            layer.root.AddVisual(&on, true, None)?;
            layer.root.AddVisual(&page, true, &on)?;
            (layer.back, layer.page) = (Some(Sheet { on, surface: None }), Some(page));
        }
        Ok(layer)
    }

    /// Cuts the window's picture to a rounded shape (pixels), with smooth corners; radius 0:
    /// the whole of it.
    pub fn cut_round(&mut self, width: u32, height: u32, radius: u32) {
        if self.cut == Some((width, height, radius)) {
            return;
        }
        let made = || -> Result<()> {
            unsafe {
                let c = self.dcomp.CreateRectangleClip()?;
                c.SetLeft2(0.0)?;
                c.SetTop2(0.0)?;
                c.SetRight2(width as f32)?;
                c.SetBottom2(height as f32)?;
                let r = radius as f32;
                c.SetTopLeftRadiusX2(r)?;
                c.SetTopLeftRadiusY2(r)?;
                c.SetTopRightRadiusX2(r)?;
                c.SetTopRightRadiusY2(r)?;
                c.SetBottomLeftRadiusX2(r)?;
                c.SetBottomLeftRadiusY2(r)?;
                c.SetBottomRightRadiusX2(r)?;
                c.SetBottomRightRadiusY2(r)?;
                self.root.SetClip(&c)
            }
        };
        if made().is_ok() {
            self.cut = Some((width, height, radius));
        }
    }

    /// Opacity of everything in the window (used while it slides or fades).
    pub fn set_opacity(&self, opacity: f32) {
        unsafe {
            if let Ok(v3) = self.root.cast::<IDCompositionVisual3>() {
                let _ = v3.SetOpacity2(opacity.clamp(0.0, 1.0));
            }
        }
    }

    /// Starts a frame of `width`×`height` physical pixels and returns the device
    /// context, set up in DIPs (`scale` = DPI / 96) with the surface cleared. Draw,
    /// then call `end`.
    pub fn begin(&mut self, gfx: &Gfx, width: u32, height: u32, scale: f32) -> Result<ID2D1DeviceContext> {
        let width = width.max(1);
        let height = height.max(1);
        unsafe {
            // A window that changes size every frame (the island morphing, a panel growing)
            // used to get a new surface every frame; the graphics driver grows its pools to
            // keep up and never gives them back. Surfaces now come in 128-pixel steps and
            // are kept while the window fits (and isn't far smaller): what's past the
            // window's edge is never seen.
            let needs_new = !matches!(&self.surface, Some((_, w, h))
                if width <= *w && height <= *h && (*w as u64 * *h as u64) <= 4 * (width as u64 * height as u64).max(128 * 128));
            if needs_new {
                let step = |v: u32| v.div_ceil(128) * 128;
                let (width, height) = (step(width), step(height));
                let surface =
                    gfx.dcomp.CreateSurface(width, height, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                self.page.as_ref().unwrap_or(&self.root).SetContent(&surface)?;
                self.surface = Some((surface, width, height));
            }
            let Some((surface, _, _)) = &self.surface else {
                return Err(windows::core::Error::empty());
            };
            let mut offset = POINT::default();
            let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut offset)?;
            dc.SetDpi(96.0 * scale, 96.0 * scale);
            dc.SetTransform(&Matrix3x2::translation(offset.x as f32 / scale, offset.y as f32 / scale));
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            // Transparent surfaces cannot use ClearType.
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            Ok(dc)
        }
    }

    /// Lets go of the surface (a hidden window); the next frame makes a new one.
    pub fn release(&mut self, gfx: &Gfx) {
        if self.surface.take().is_some() {
            unsafe {
                let _ = self.page.as_ref().unwrap_or(&self.root).SetContent(None);
                let _ = gfx.dcomp.Commit();
            }
        }
    }

    pub fn end(&self, gfx: &Gfx) -> Result<()> {
        unsafe {
            if let Some((surface, _, _)) = &self.surface {
                surface.EndDraw()?;
            }
            gfx.dcomp.Commit()
        }
    }
}

/// A second picture stacked on top of a window's main one (its own surface), so one part
/// of a window can be redrawn without the other: the taskbar's glass moves with the
/// music while its icons and text stay as they are.
pub struct ChildLayer {
    inner: Layer,
}

impl Layer {
    pub fn child(&self, gfx: &Gfx) -> Result<ChildLayer> {
        unsafe {
            let visual = gfx.dcomp.CreateVisual()?;
            // (above the picture itself, which is a child too when there is glass under it)
            match &self.page {
                Some(page) => self.root.AddVisual(&visual, true, page)?,
                None => self.root.AddVisual(&visual, true, None)?,
            }
            Ok(ChildLayer { inner: Layer { target: None, dcomp: self.dcomp.clone(), root: visual, surface: None, cut: None, back: None, page: None } })
        }
    }
}

impl ChildLayer {
    pub fn begin(&mut self, gfx: &Gfx, width: u32, height: u32, scale: f32) -> Result<ID2D1DeviceContext> {
        self.inner.begin(gfx, width, height, scale)
    }
    pub fn end(&self, gfx: &Gfx) -> Result<()> {
        self.inner.end(gfx)
    }
}

/// A big window that only shows a few parts (the desktop: its widgets and icons): a
/// virtual surface keeps memory only for the parts drawn, and each part is drawn on its
/// own, so a full-screen window costs what its widgets cover, not the whole screen.
type RECT = windows::Win32::Foundation::RECT;

pub struct PartsLayer {
    target: IDCompositionTarget,
    dcomp: IDCompositionDesktopDevice,
    pub root: IDCompositionVisual2,
    /// Its pieces of glass, under everything else, each a picture of its own.
    glass: IDCompositionVisual2,
    page: IDCompositionVisual2,
    sheets: Vec<Sheet>,
    surface: Option<(windows::Win32::Graphics::DirectComposition::IDCompositionVirtualSurface, u32, u32)>,
    parts: Vec<RECT>,
    drawing: bool,
}

impl Drop for PartsLayer {
    fn drop(&mut self) {
        detach(&self.dcomp, Some(&self.target), &self.root);
    }
}

impl PartsLayer {
    pub fn new(gfx: &Gfx, hwnd: HWND) -> Result<Self> {
        unsafe {
            let target = gfx.dcomp.CreateTargetForHwnd(hwnd, true)?;
            let root = gfx.dcomp.CreateVisual()?;
            target.SetRoot(&root)?;
            let (glass, page) = (gfx.dcomp.CreateVisual()?, gfx.dcomp.CreateVisual()?);
            root.AddVisual(&glass, true, None)?;
            root.AddVisual(&page, true, &glass)?;
            Ok(Self { target, dcomp: gfx.dcomp.clone(), root, glass, page, sheets: Vec::new(), surface: None, parts: Vec::new(), drawing: false })
        }
    }

    /// Sets the window's size (physical pixels) and the parts that show; everything else
    /// is let go.
    pub fn set_parts(&mut self, gfx: &Gfx, width: u32, height: u32, parts: &[RECT]) -> Result<()> {
        let (width, height) = (width.max(1), height.max(1));
        unsafe {
            match &self.surface {
                Some((_, w, h)) if *w == width && *h == height => {}
                Some((s, _, _)) => {
                    s.Resize(width, height)?;
                    self.surface = Some((s.clone(), width, height));
                    self.parts.clear();
                }
                None => {
                    let s = gfx.dcomp.CreateVirtualSurface(width, height, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                    self.page.SetContent(&s)?;
                    self.surface = Some((s, width, height));
                    self.parts.clear();
                }
            }
            if self.parts.as_slice() != parts {
                if let Some((s, _, _)) = &self.surface {
                    s.Trim(Some(parts))?;
                }
                self.parts = parts.to_vec();
            }
        }
        Ok(())
    }

    /// Starts drawing part `r` (physical pixels): the context is in DIPs of the whole
    /// window, clipped to the part and cleared there. Draw, then `end_part`.
    pub fn begin_part(&mut self, r: RECT, scale: f32) -> Result<ID2D1DeviceContext> {
        let Some((s, _, _)) = &self.surface else { return Err(windows::core::Error::empty()) };
        unsafe {
            let mut offset = POINT::default();
            let dc: ID2D1DeviceContext = s.BeginDraw(Some(&r), &mut offset)?;
            self.drawing = true;
            dc.SetDpi(96.0 * scale, 96.0 * scale);
            dc.SetTransform(&Matrix3x2::translation((offset.x - r.left) as f32 / scale, (offset.y - r.top) as f32 / scale));
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let clip = D2D_RECT_F { left: r.left as f32 / scale, top: r.top as f32 / scale, right: r.right as f32 / scale, bottom: r.bottom as f32 / scale };
            dc.PushAxisAlignedClip(&clip, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED);
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            Ok(dc)
        }
    }

    pub fn end_part(&mut self, dc: &ID2D1DeviceContext) {
        if !self.drawing {
            return;
        }
        self.drawing = false;
        unsafe {
            dc.PopAxisAlignedClip();
            if let Some((s, _, _)) = &self.surface {
                let _ = s.EndDraw();
            }
        }
    }

    /// The pictures for `count` pieces of glass.
    pub fn sheets(&mut self, gfx: &Gfx, count: usize) -> &mut [Sheet] {
        unsafe {
            while self.sheets.len() > count {
                if let Some(s) = self.sheets.pop() {
                    let _ = self.glass.RemoveVisual(&s.on);
                }
            }
            while self.sheets.len() < count {
                let Ok(on) = gfx.dcomp.CreateVisual() else { break };
                if self.glass.AddVisual(&on, true, None).is_err() {
                    break;
                }
                self.sheets.push(Sheet { on, surface: None });
            }
        }
        &mut self.sheets
    }

    pub fn commit(&self, gfx: &Gfx) {
        unsafe {
            let _ = gfx.dcomp.Commit();
        }
    }
}

/// A few small pictures shown many times (snowflakes): each is drawn once, and the copies
/// are layers that Windows' compositor moves, turns and blends. Nothing is redrawn.
pub struct Sprites {
    _target: IDCompositionTarget,
    root: IDCompositionVisual2,
    device: IDCompositionDesktopDevice,
    pictures: Vec<IDCompositionSurface>,
    copies: Vec<IDCompositionVisual2>,
}

impl Sprites {
    pub fn new(gfx: &Gfx, hwnd: HWND) -> Result<Self> {
        unsafe {
            let target = gfx.dcomp.CreateTargetForHwnd(hwnd, true)?;
            let root = gfx.dcomp.CreateVisual()?;
            target.SetRoot(&root)?;
            Ok(Self { _target: target, root, device: gfx.dcomp.clone(), pictures: Vec::new(), copies: Vec::new() })
        }
    }

    /// Draws one square picture, `size` DIPs across.
    pub fn picture(&mut self, gfx: &Gfx, size: f32, scale: f32, draw: impl FnOnce(&ID2D1DeviceContext)) -> Result<()> {
        let px = (size * scale).ceil().max(1.0) as u32;
        unsafe {
            let surface = gfx.dcomp.CreateSurface(px, px, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
            let mut offset = POINT::default();
            let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut offset)?;
            dc.SetDpi(96.0 * scale, 96.0 * scale);
            dc.SetTransform(&Matrix3x2::translation(offset.x as f32 / scale, offset.y as f32 / scale));
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            draw(&dc);
            surface.EndDraw()?;
            self.pictures.push(surface);
        }
        Ok(())
    }

    /// Adds a copy of picture `kind`; copies are numbered in the order they're added.
    pub fn add(&mut self, gfx: &Gfx, kind: usize) -> Result<()> {
        let Some(picture) = self.pictures.get(kind) else { return Err(windows::core::Error::empty()) };
        unsafe {
            let v = gfx.dcomp.CreateVisual()?;
            v.SetContent(picture)?;
            self.root.AddVisual(&v, true, None)?;
            self.copies.push(v);
        }
        Ok(())
    }

    /// Puts copy `i` where `m` says (physical pixels); shown at the next `commit`.
    pub fn place(&self, i: usize, m: &Matrix3x2) {
        if let Some(v) = self.copies.get(i) {
            unsafe {
                let _ = v.SetTransform2(m);
            }
        }
    }

    /// How strongly copy `i` shows (0 to 1).
    pub fn fade(&self, i: usize, a: f32) {
        if let Some(v) = self.copies.get(i).and_then(|v| v.cast::<windows::Win32::Graphics::DirectComposition::IDCompositionVisual3>().ok()) {
            unsafe {
                let _ = v.SetOpacity2(a.clamp(0.0, 1.0));
            }
        }
    }

    pub fn commit(&self) {
        unsafe {
            let _ = self.device.Commit();
        }
    }
}

/// The lightest device that still draws everything we do. The driver keeps far less memory
/// for the older feature level, and without its own worker threads (measured on Intel
/// graphics: 191 MB down to 117 MB, and 27 fewer threads). Our drawing is small: it doesn't
/// need either.
fn d3d_device() -> Result<ID3D11Device> {
    use windows::Win32::Graphics::Direct3D::{D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0};
    use windows::Win32::Graphics::Direct3D11::D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
    let levels = [D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0];
    let mut last = None;
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let mut device = None;
        let made = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match made {
            Ok(()) => {
                if let Some(device) = device {
                    return Ok(device);
                }
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(windows::core::Error::empty))
}

/// One GPU device for everything that is always there. Every native window (bar, notch,
/// widgets, mascots) used to make its own Direct3D + Direct2D device, and each one costs the
/// graphics driver tens of MB. Now they share one, each thread with its own context.
/// (The big windows that open and close are apart, see `APART`.)
struct Shared {
    _d3d: ID3D11Device,
    factory: ID2D1Factory1,
    device: ID2D1Device,
}
// Direct3D 11 devices are free-threaded and the Direct2D factory is created
// multithreaded, so the device may be used from every window thread.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

static SHARED: std::sync::Mutex<Option<std::sync::Arc<Shared>>> = std::sync::Mutex::new(None);

fn shared() -> Result<std::sync::Arc<Shared>> {
    let mut slot = SHARED.lock().map_err(|_| windows::core::Error::empty())?;
    if let Some(s) = slot.as_ref() {
        return Ok(s.clone());
    }
    let s = make_device()?;
    *slot = Some(s.clone());
    let _ = std::thread::Builder::new().name("light".into()).spawn(stay_light);
    Ok(s)
}

/// The devices of the big windows, while they are open. The graphics driver makes its drawing
/// buffers bigger for a busy window (150 MB for the first frames of Tasks) and never smaller:
/// they only go with the device. So each of these windows has its own, gone when it closes.
static APART: std::sync::Mutex<Vec<std::sync::Weak<Shared>>> = std::sync::Mutex::new(Vec::new());

/// Every device in use: the shared one, and those of the open windows.
fn devices() -> Vec<std::sync::Arc<Shared>> {
    let mut all: Vec<_> = SHARED.lock().ok().and_then(|g| g.clone()).into_iter().collect();
    if let Ok(mut apart) = APART.lock() {
        apart.retain(|w| w.strong_count() > 0);
        all.extend(apart.iter().filter_map(|w| w.upgrade()));
    }
    all
}

fn make_device() -> Result<std::sync::Arc<Shared>> {
    unsafe {
        let d3d = d3d_device()?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        let factory: ID2D1Factory1 =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, Some(&D2D1_FACTORY_OPTIONS::default()))?;
        let device: ID2D1Device = factory.CreateDevice(&dxgi)?;
        // Direct2D keeps the images its effects make (blurs, shadows) without a limit; on
        // built-in graphics that's ordinary RAM. 48 MB is plenty for everything we draw.
        device.SetMaximumTextureMemory(48 * 1024 * 1024);
        Ok(std::sync::Arc::new(Shared { _d3d: d3d, factory, device }))
    }
}

/// Tells every heap of the process to give freed memory back to Windows promptly (by
/// default it keeps whole freed blocks, tens of MB, "for later").
pub fn optimize_heaps() {
    use windows::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
    // HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version = 1, Flags = 0 }
    #[repr(C)]
    struct Info {
        version: u32,
        flags: u32,
    }
    unsafe {
        let info = Info { version: 1, flags: 0 };
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&info as *const _ as *const _), std::mem::size_of::<Info>());
    }
}

/// Drops Direct2D's cached effect images (safe while other windows draw).
pub fn clear_cache() {
    unsafe {
        for s in devices() {
            s.device.ClearResources(2000);
        }
    }
}

/// How many pictures these are, and what they take in graphics memory, in MB (testing).
pub fn weigh<'a>(all: impl Iterator<Item = &'a ID2D1Bitmap1>) -> String {
    let (mut n, mut bytes) = (0, 0u64);
    for b in all {
        let s = unsafe { b.GetPixelSize() };
        n += 1;
        bytes += s.width as u64 * s.height as u64 * 4;
    }
    format!("{n} = {} MB", bytes >> 20)
}

/// Adds a line to the LUCENT_PROBE_MEM file (testing).
pub fn mem_note(what: &str) {
    use std::io::Write;
    if let Some(mut f) = std::env::var_os("LUCENT_PROBE_MEM").and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()) {
        let _ = writeln!(f, "{} MB ({}) | {what}", own_mb(), by_kind());
    }
}

/// A picture that is drawn small, and its small copy.
struct Small {
    of: ID2D1Bitmap1,
    copy: ID2D1Bitmap1,
    by: f32,
    used: std::time::Instant,
}
thread_local! {
    static SMALL: std::cell::RefCell<Vec<Small>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Draws the small copies: one for all.
    static HALVER: std::cell::RefCell<Option<ID2D1DeviceContext>> = const { std::cell::RefCell::new(None) };
}

/// Lets go of this thread's small copies (its window is closing, and its device with it).
pub fn forget_copies() {
    SMALL.with(|s| s.borrow_mut().clear());
    HALVER.with(|h| *h.borrow_mut() = None);
}

/// How many times to halve a picture drawn at `k` physical pixels for one of its own, so
/// that what is left to shrink is less than a half.
fn halvings(k: f32) -> u32 {
    let (mut k, mut n) = (k.max(0.001), 0);
    while k < 0.5 && n < 7 {
        (k, n) = (k * 2.0, n + 1);
    }
    n
}

/// The copy of `bitmap` to draw at the scale `k` (DIPs), and how many times smaller it is.
/// None and 1: the picture itself. Copies not drawn for a while are let go.
fn smaller(dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, k: f32) -> (Option<ID2D1Bitmap1>, f32) {
    let (mut dx, mut dy) = (96.0f32, 96.0f32);
    unsafe { dc.GetDpi(&mut dx, &mut dy) };
    let n = halvings(k * dx / 96.0);
    if n == 0 {
        return (None, 1.0);
    }
    let by = (1u32 << n) as f32;
    let now = std::time::Instant::now();
    SMALL.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|s| now.duration_since(s.used).as_secs() < 20);
        if let Some(s) = all.iter_mut().find(|s| s.of == *bitmap && s.by == by) {
            s.used = now;
            return (Some(s.copy.clone()), by);
        }
        let Some(copy) = halved(dc, bitmap, n) else { return (None, 1.0) };
        if all.len() >= 80 {
            all.remove(0);
        }
        all.push(Small { of: bitmap.clone(), copy: copy.clone(), by, used: now });
        (Some(copy), by)
    })
}

/// A picture halved `n` times: each pixel is the mean of four, which stays clean.
fn halved(dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, n: u32) -> Option<ID2D1Bitmap1> {
    unsafe {
        let device = dc.GetDevice().ok()?;
        let kept = HALVER.with(|h| h.borrow().clone()).filter(|c| c.GetDevice().is_ok_and(|d| d == device));
        let own = match kept {
            Some(c) => c,
            None => {
                let c = device.CreateDeviceContext(windows::Win32::Graphics::Direct2D::D2D1_DEVICE_CONTEXT_OPTIONS_NONE).ok()?;
                HALVER.with(|h| *h.borrow_mut() = Some(c.clone()));
                c
            }
        };
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let full = bitmap.GetSize();
        let mut from = bitmap.clone();
        for i in 1..=n {
            let by = (1u32 << i) as f32;
            let (w, h) = (full.width / by, full.height / by);
            let to = own.CreateBitmap(D2D_SIZE_U { width: (w.ceil() as u32).max(1), height: (h.ceil() as u32).max(1) }, None, 0, &props).ok()?;
            own.SetTarget(&to);
            own.BeginDraw();
            own.Clear(Some(&rgba(0, 0, 0, 0.0)));
            let part = rect(0.0, 0.0, w * 2.0, h * 2.0);
            own.DrawBitmap(&from, Some(&rect(0.0, 0.0, w, h)), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, Some(&part as *const D2D_RECT_F), None);
            let ok = own.EndDraw(None, None);
            own.SetTarget(None);
            ok.ok()?;
            from = to;
        }
        Some(from)
    }
}

/// Where the memory is: graphics upload buffers, blocks over 1 MB, the rest (testing).
fn by_kind() -> String {
    use windows::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_PRIVATE};
    let (mut at, mut upload, mut big, mut small) = (0usize, 0usize, 0usize, 0usize);
    let mut m = MEMORY_BASIC_INFORMATION::default();
    while unsafe { VirtualQuery(Some(at as *const _), &mut m, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) } != 0 {
        if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE {
            *if m.Protect.0 & 0x400 != 0 { &mut upload } else if m.RegionSize >= 1 << 20 { &mut big } else { &mut small } += m.RegionSize;
        }
        at = m.BaseAddress as usize + m.RegionSize;
    }
    format!("upload {} big {} small {}", upload >> 20, big >> 20, small >> 20)
}

/// This process's own memory, in MB.
fn own_mb() -> usize {
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    let mut c = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    unsafe {
        let _ = K32GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &mut c, c.cb);
    }
    c.PagefileUsage >> 20
}

/// While music moves things all day, the graphics driver never sees a quiet moment and keeps
/// its upload buffers (32 MB each) for good. Every few seconds, what isn't used is let go.
fn stay_light() {
    let log = std::env::var_os("LUCENT_PROBE_MEM");
    loop {
        std::thread::sleep(std::time::Duration::from_secs(4));
        let before = own_mb();
        if before < 125 {
            continue;
        }
        let at = std::time::Instant::now();
        for s in devices() {
            unsafe {
                s.device.ClearResources(3000);
                if let (Ok(lock), Ok(cx)) = (s.factory.cast::<windows::Win32::Graphics::Direct2D::ID2D1Multithread>(), s._d3d.GetImmediateContext()) {
                    lock.Enter();
                    cx.Flush();
                    if let Ok(d3) = s._d3d.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice3>() {
                        d3.Trim();
                    }
                    lock.Leave();
                }
            }
        }
        if let Some(f) = &log {
            use std::io::Write;
            let took = at.elapsed().as_millis();
            std::thread::sleep(std::time::Duration::from_millis(500));
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
                let _ = writeln!(f, "{before} -> {} MB, {took} ms", own_mb());
            }
        }
    }
}

/// Gives memory back while nothing moves: Direct2D's cached images, the graphics
/// driver's temporary buffers, freed heap pages, and the pages nobody is touching.
pub fn trim() {
    unsafe {
        for s in devices() {
            s.device.ClearResources(0);
            // what was let go is only given back once the driver's queue is flushed
            if let (Ok(lock), Ok(cx)) = (s.factory.cast::<windows::Win32::Graphics::Direct2D::ID2D1Multithread>(), s._d3d.GetImmediateContext()) {
                lock.Enter();
                cx.Flush();
                lock.Leave();
            }
            if let Ok(d3) = s._d3d.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice3>() {
                d3.Trim();
            }
        }
        optimize_heaps();
        if let Ok(heap) = windows::Win32::System::Memory::GetProcessHeap() {
            let _ = windows::Win32::System::Memory::HeapCompact(heap, windows::Win32::System::Memory::HEAP_FLAGS(0));
        }
        let _ = windows::Win32::System::ProcessStatus::K32EmptyWorkingSet(windows::Win32::System::Threading::GetCurrentProcess());
    }
}

/// A gradient's stops in small steps (place, red, green, blue, share of the opacity), and its
/// opacity: that of its strongest stop.
fn colour_key(stops: &[(f32, D2D1_COLOR_F)]) -> (Vec<u32>, f32) {
    let most = stops.iter().map(|(_, c)| c.a).fold(0.0f32, f32::max).clamp(0.0, 1.0);
    let step = |x: f32, n: f32| (x.clamp(0.0, 1.0) * n).round() as u32;
    let share = |a: f32| if most > 0.0 { step(a / most, 64.0) } else { 0 };
    (stops.iter().flat_map(|(p, c)| [step(*p, 512.0), step(c.r, 85.0), step(c.g, 85.0), step(c.b, 85.0), share(c.a)]).collect(), most)
}

impl Gfx {
    pub fn new() -> Result<Self> {
        Self::on(shared()?)
    }

    /// With a device of its own, which goes with it (see `APART`).
    pub fn apart() -> Result<Self> {
        let own = make_device()?;
        if let Ok(mut apart) = APART.lock() {
            apart.push(std::sync::Arc::downgrade(&own));
        }
        Self::on(own)
    }

    /// Waits until what was just let go is off the screen, so that a device of its own can go.
    pub fn settle(&self) {
        unsafe {
            let _ = self.dcomp.Commit();
            let _ = self.dcomp.WaitForCommitCompletion();
        }
    }

    fn on(shared: std::sync::Arc<Shared>) -> Result<Self> {
        unsafe {
            let factory = shared.factory.clone();
            let device = shared.device.clone();
            let dc = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let dcomp: IDCompositionDesktopDevice = DCompositionCreateDevice2(&device)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let round = factory
                .CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES1 {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        dashCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        miterLimit: 10.0,
                        dashStyle: D2D1_DASH_STYLE_SOLID,
                        dashOffset: 0.0,
                        transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
                    },
                    None,
                )
                .ok()
                .map(|style| style.into());
            Ok(Self { _device: shared, factory, dc, dwrite, wic, dcomp, formats: HashMap::new(), svgs: HashMap::new(), svg_docs: HashMap::new(), devices: HashMap::new(), layouts: Default::default(), solids: Default::default(), stop_sets: Default::default(), round, side: None,
                small: None, grain: None })
        }
    }

    /// Round line ends, for clock hands.
    pub fn round_caps(&self) -> Option<ID2D1StrokeStyle> {
        self.round.clone()
    }

    /// Draws one of the shell's line icons (24×24 SVG body) at `x, y`, `size` DIPs.
    pub fn icon(&mut self, dc: &ID2D1DeviceContext, name: &'static str, x: f32, y: f32, size: f32, color: (u8, u8, u8, f32)) {
        let key = (name, u32::from_be_bytes([color.0, color.1, color.2, (color.3 * 255.0) as u8]));
        if !self.svgs.contains_key(&key) {
            let doc = super::icons::markup(name, color).and_then(|svg| unsafe {
                let stream = SHCreateMemStream(Some(svg.as_bytes()))?;
                let dc5: ID2D1DeviceContext5 = self.dc.cast().ok()?;
                dc5.CreateSvgDocument(&stream, D2D_SIZE_F { width: 24.0, height: 24.0 }).ok()
            });
            self.svgs.insert(key, doc);
        }
        let Some(Some(doc)) = self.svgs.get(&key) else { return };
        unsafe {
            let Ok(dc5) = dc.cast::<ID2D1DeviceContext5>() else { return };
            let _ = doc.SetViewportSize(D2D_SIZE_F { width: size, height: size });
            let mut base = Matrix3x2::identity();
            dc.GetTransform(&mut base);
            dc.SetTransform(&(Matrix3x2::translation(x, y) * base));
            dc5.DrawSvgDocument(doc);
            dc.SetTransform(&base);
        }
    }

    /// The picture of a wireless device, in a square of `size` DIPs at `x, y`.
    #[allow(clippy::too_many_arguments)]
    pub fn device(&mut self, dc: &ID2D1DeviceContext, look: crate::device_art::Look, name: &str, case: bool, x: f32, y: f32, size: f32, opacity: f32) {
        let small = size <= 44.0;
        let key = (look, name.to_string(), case, small);
        if !self.devices.contains_key(&key) {
            if self.devices.len() >= 16 {
                self.devices.clear();
            }
            let made = self.decode_max(&crate::device_art::picture(look, name, case), if small { 88 } else { 288 });
            self.devices.insert(key.clone(), made);
        }
        let Some(Some(pic)) = self.devices.get(&key) else { return };
        // (a picture of yours needn't be square)
        let s = unsafe { pic.GetSize() };
        let k = size / s.width.max(s.height).max(1.0);
        let (w, h) = (s.width * k, s.height * k);
        Self::draw_bitmap(dc, pic, rect(x + (size - w) / 2.0, y + (size - h) / 2.0, w, h), opacity, None);
    }

    /// Lets go of the big ones (the card is gone).
    pub fn devices_done(&mut self) {
        self.devices.retain(|k, _| k.3);
    }

    /// Draws any SVG markup (with its own viewBox) into `w`×`h` DIPs at `x, y`. Documents are
    /// cached by their text (kept small: widgets redraw the same few shapes).
    pub fn svg(&mut self, dc: &ID2D1DeviceContext, markup: &str, x: f32, y: f32, w: f32, h: f32) {
        use std::hash::{Hash, Hasher};
        let mut hs = std::collections::hash_map::DefaultHasher::new();
        markup.hash(&mut hs);
        let key = hs.finish();
        if !self.svg_docs.contains_key(&key) {
            if self.svg_docs.len() > 600 {
                self.svg_docs.clear();
            }
            let doc = unsafe {
                SHCreateMemStream(Some(markup.as_bytes())).and_then(|stream| {
                    let dc5: ID2D1DeviceContext5 = self.dc.cast().ok()?;
                    dc5.CreateSvgDocument(&stream, D2D_SIZE_F { width: w.max(1.0), height: h.max(1.0) }).ok()
                })
            };
            self.svg_docs.insert(key, doc);
        }
        let Some(Some(doc)) = self.svg_docs.get(&key) else { return };
        unsafe {
            let Ok(dc5) = dc.cast::<ID2D1DeviceContext5>() else { return };
            let _ = doc.SetViewportSize(D2D_SIZE_F { width: w.max(1.0), height: h.max(1.0) });
            let mut base = Matrix3x2::identity();
            dc.GetTransform(&mut base);
            dc.SetTransform(&(Matrix3x2::translation(x, y) * base));
            dc5.DrawSvgDocument(doc);
            dc.SetTransform(&base);
        }
    }

    /// A shape processed once ("realized"), so it can be filled or outlined many times in
    /// a frame without Direct2D working it out again each time.
    pub fn realize(dc: &ID2D1DeviceContext, shape: &windows::Win32::Graphics::Direct2D::ID2D1PathGeometry, stroke: Option<f32>) -> Option<windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization> {
        use windows::core::Interface;
        use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext1;
        unsafe {
            let dc1: ID2D1DeviceContext1 = dc.cast().ok()?;
            let (mut dx, mut dy) = (96.0f32, 96.0f32);
            dc.GetDpi(&mut dx, &mut dy);
            // the default flattening (0.25 px), measured in screen pixels
            let tol = 0.25 * 96.0 / dx.max(1.0);
            match stroke {
                None => dc1.CreateFilledGeometryRealization(shape, tol).ok(),
                Some(w) => dc1.CreateStrokedGeometryRealization(shape, tol, w, None).ok(),
            }
        }
    }

    pub fn draw_realized(dc: &ID2D1DeviceContext, r: &windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization, brush: &ID2D1Brush) {
        use windows::core::Interface;
        use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext1;
        unsafe {
            if let Ok(dc1) = dc.cast::<ID2D1DeviceContext1>() {
                dc1.DrawGeometryRealization(r, brush);
            }
        }
    }

    pub fn solid(&self, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
        let key = [color.r.to_bits(), color.g.to_bits(), color.b.to_bits(), color.a.to_bits()];
        if let Some(b) = self.solids.borrow().get(&key) {
            return Some(b.clone());
        }
        let made = unsafe { self.dc.CreateSolidColorBrush(&color, None).ok() }?;
        let mut cache = self.solids.borrow_mut();
        if cache.len() > 800 {
            cache.clear();
        }
        cache.insert(key, made.clone());
        Some(made)
    }

    /// The colour table of a gradient, and how opaque to draw it. Each table is a picture in
    /// graphics memory: a glow that breathes with the music used to make a new one on every
    /// frame. Now only the opacity changes, and nearly equal colours share a table.
    fn colours(&self, stops: &[(f32, D2D1_COLOR_F)]) -> Option<(windows::Win32::Graphics::Direct2D::ID2D1GradientStopCollection1, f32)> {
        let (key, opacity) = colour_key(stops);
        if let Some(c) = self.stop_sets.borrow().get(&key) {
            return Some((c.clone(), opacity));
        }
        let list: Vec<D2D1_GRADIENT_STOP> = key
            .chunks_exact(5)
            .map(|k| D2D1_GRADIENT_STOP {
                position: k[0] as f32 / 512.0,
                color: D2D1_COLOR_F { r: k[1] as f32 / 85.0, g: k[2] as f32 / 85.0, b: k[3] as f32 / 85.0, a: k[4] as f32 / 64.0 },
            })
            .collect();
        let made = unsafe {
            self.dc
                .CreateGradientStopCollection(
                    &list,
                    D2D1_COLOR_SPACE_SRGB,
                    D2D1_COLOR_SPACE_SRGB,
                    D2D1_BUFFER_PRECISION_8BPC_UNORM,
                    D2D1_EXTEND_MODE_CLAMP,
                    D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT,
                )
                .ok()?
        };
        let mut cache = self.stop_sets.borrow_mut();
        if cache.len() > 200 {
            cache.clear();
        }
        cache.insert(key, made.clone());
        Some((made, opacity))
    }

    /// A vertical (or any direction) gradient from `from` to `to` with the given stops.
    pub fn gradient(&self, from: (f32, f32), to: (f32, f32), stops: &[(f32, D2D1_COLOR_F)]) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let (collection, opacity) = self.colours(stops)?;
            let brush = self.dc
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2 { X: from.0, Y: from.1 },
                        endPoint: Vector2 { X: to.0, Y: to.1 },
                    },
                    None,
                    &collection,
                )
                .ok()?;
            brush.SetOpacity(opacity);
            Some(brush)
        }
    }

    /// A radial gradient (soft glows); move it with SetCenter / SetRadiusX / SetRadiusY.
    pub fn radial(&self, center: (f32, f32), rx: f32, ry: f32, stops: &[(f32, D2D1_COLOR_F)]) -> Option<ID2D1RadialGradientBrush> {
        unsafe {
            let (collection, opacity) = self.colours(stops)?;
            let brush = self.dc
                .CreateRadialGradientBrush(
                    &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: Vector2 { X: center.0, Y: center.1 },
                        gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
                        radiusX: rx,
                        radiusY: ry,
                    },
                    None,
                    &collection,
                )
                .ok()?;
            brush.SetOpacity(opacity);
            Some(brush)
        }
    }

    pub fn text_format(&mut self, size: f32, weight: u32, center: bool) -> Option<IDWriteTextFormat> {
        let key = ((size * 10.0) as u32, weight, center);
        if let Some(f) = self.formats.get(&key) {
            return Some(f.clone());
        }
        // `SCRIPT` as the weight asks for handwriting (the island's "hello").
        let script = weight == SCRIPT;
        let mono = weight == MONO;
        let weight = if script { 700 } else if mono { 400 } else { weight };
        unsafe {
            let format = self
                .dwrite
                .CreateTextFormat(
                    if script { w!("Segoe Script") } else if mono { w!("Consolas") } else { w!("Segoe UI Variable Text") },
                    None,
                    DWRITE_FONT_WEIGHT(weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-us"),
                )
                .or_else(|_| {
                    self.dwrite.CreateTextFormat(
                        w!("Segoe UI"),
                        None,
                        DWRITE_FONT_WEIGHT(weight as i32),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        w!("en-us"),
                    )
                })
                .ok()?;
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = format.SetTextAlignment(if center { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING });
            if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&format) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = format.SetTrimming(&trimming, &sign);
            }
            self.formats.insert(key, format.clone());
            Some(format)
        }
    }

    /// A wrapping, top-aligned format for paragraphs (cached apart from the one-line ones).
    #[allow(dead_code)]
    const _SCRIPT: u32 = SCRIPT;
    pub fn paragraph_format(&mut self, size: f32, weight: u32) -> Option<IDWriteTextFormat> {
        let key = ((size * 10.0) as u32 + 1_000_000, weight, false);
        if let Some(f) = self.formats.get(&key) {
            return Some(f.clone());
        }
        unsafe {
            let format = self
                .dwrite
                .CreateTextFormat(
                    if weight == MONO { w!("Consolas") } else { w!("Segoe UI Variable Text") },
                    None,
                    DWRITE_FONT_WEIGHT(if weight == MONO { 400 } else { weight as i32 }),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-us"),
                )
                .ok()?;
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            let _ = format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            self.formats.insert(key, format.clone());
            Some(format)
        }
    }

    /// Height of `text` wrapped to `width` DIPs.
    pub fn wrapped_height(&mut self, text: &str, size: f32, weight: u32, width: f32) -> f32 {
        let Some(format) = self.paragraph_format(size, weight) else { return 0.0 };
        let Some(layout) = self.layout(text, &format, width, 100_000.0) else { return 0.0 };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = layout.GetMetrics(&mut metrics);
        }
        metrics.height
    }

    /// Draws `text` wrapped inside `area` (clipped to it).
    pub fn draw_wrapped(&mut self, dc: &ID2D1DeviceContext, text: &str, area: D2D_RECT_F, size: f32, weight: u32, brush: &ID2D1Brush) {
        let Some(format) = self.paragraph_format(size, weight) else { return };
        let Some(layout) = self.layout(text, &format, area.right - area.left, area.bottom - area.top) else { return };
        unsafe {
            dc.DrawTextLayout(Vector2 { X: area.left, Y: area.top }, &layout, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }

    pub fn layout(&self, text: &str, format: &IDWriteTextFormat, max_w: f32, max_h: f32) -> Option<IDWriteTextLayout> {
        use windows::core::Interface;
        let key = (text.to_string(), format.as_raw() as usize, max_w.max(1.0).to_bits(), max_h.max(1.0).to_bits());
        if let Some(found) = self.layouts.borrow().get(&key) {
            return Some(found.clone());
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let made = unsafe { self.dwrite.CreateTextLayout(&wide, format, max_w.max(1.0), max_h.max(1.0)).ok() }?;
        let mut cache = self.layouts.borrow_mut();
        if cache.len() > 600 {
            // texts change (the clock, titles): start over rather than grow forever
            cache.clear();
        }
        cache.insert(key, made.clone());
        Some(made)
    }

    /// Natural width of `text` in DIPs.
    pub fn text_width(&mut self, text: &str, size: f32, weight: u32) -> f32 {
        let Some(format) = self.text_format(size, weight, false) else { return 0.0 };
        let Some(layout) = self.layout(text, &format, 4000.0, 100.0) else { return 0.0 };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = layout.GetMetrics(&mut metrics);
        }
        metrics.widthIncludingTrailingWhitespace
    }

    pub fn draw_text(
        &mut self,
        dc: &ID2D1DeviceContext,
        text: &str,
        area: D2D_RECT_F,
        size: f32,
        weight: u32,
        center: bool,
        brush: &ID2D1Brush,
    ) {
        let Some(format) = self.text_format(size, weight, center) else { return };
        let Some(layout) = self.layout(text, &format, area.right - area.left, area.bottom - area.top) else { return };
        unsafe {
            dc.DrawTextLayout(Vector2 { X: area.left, Y: area.top }, &layout, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }

    /// Draws centred text with colour fonts on (emoji keep their colours).
    pub fn draw_text_color(&mut self, dc: &ID2D1DeviceContext, text: &str, area: D2D_RECT_F, size: f32, brush: &ID2D1Brush) {
        use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT};
        let Some(format) = self.text_format(size, 400, true) else { return };
        let Some(layout) = self.layout(text, &format, area.right - area.left, area.bottom - area.top) else { return };
        unsafe {
            dc.DrawTextLayout(
                Vector2 { X: area.left, Y: area.top },
                &layout,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
    }

    /// Decodes an image no wider than `max_w` pixels: big pictures (a 4K wallpaper) are
    /// scaled down while decoding, so the full-size copy (tens of MB) never exists.
    pub fn decode_max(&self, bytes: &[u8], max_w: u32) -> Option<ID2D1Bitmap1> {
        unsafe {
            let stream = self.wic.CreateStream().ok()?;
            stream.InitializeFromMemory(bytes).ok()?;
            let decoder = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h).ok()?;
            // the longer side at most `max_w` (a tall picture is capped too)
            let long = w.max(h);
            let source: IWICBitmapSource = if long > max_w && w > 0 && h > 0 {
                let (nw, nh) = (((w as u64 * max_w as u64) / long as u64).max(1) as u32, ((h as u64 * max_w as u64) / long as u64).max(1) as u32);
                let scaler = self.wic.CreateBitmapScaler().ok()?;
                scaler.Initialize(&frame, nw, nh, WICBitmapInterpolationModeFant).ok()?;
                scaler.cast().ok()?
            } else {
                frame.cast().ok()?
            };
            let converter = self.wic.CreateFormatConverter().ok()?;
            converter
                .Initialize(&source, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)
                .ok()?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            self.dc.CreateBitmapFromWicBitmap(&converter, Some(&props)).ok()
        }
    }

    /// Decodes an image (PNG, JPEG…) into a bitmap the bar can draw, at most 1024 pixels on
    /// its longer side: nothing here shows a picture bigger than that, and a full-size
    /// photo costs ~10 MB once decoded.
    pub fn decode(&self, bytes: &[u8]) -> Option<ID2D1Bitmap1> {
        self.decode_max(bytes, 1024)
    }

    /// The colour an image is "about": a saturation-weighted average of a small copy,
    /// ignoring near-black and near-white pixels, brightened enough to glow.
    pub fn accent_of(&self, bytes: &[u8]) -> Option<(u8, u8, u8)> {
        accent_from_pixels(&self.tiny(bytes)?)
    }

    /// How bright an image is on the whole, 0 to 1.
    pub fn light_of(&self, bytes: &[u8]) -> Option<f32> {
        let px = self.tiny(bytes)?;
        let sum: f32 = px.chunks_exact(4).map(|p| 0.11 * p[0] as f32 + 0.59 * p[1] as f32 + 0.3 * p[2] as f32).sum();
        Some(sum / (px.len() / 4) as f32 / 255.0)
    }

    /// 16×16 pixels of an image (BGRA).
    fn tiny(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        const N: u32 = 16;
        unsafe {
            let stream = self.wic.CreateStream().ok()?;
            stream.InitializeFromMemory(bytes).ok()?;
            let decoder = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let scaler = self.wic.CreateBitmapScaler().ok()?;
            scaler.Initialize(&frame, N, N, WICBitmapInterpolationModeFant).ok()?;
            let converter = self.wic.CreateFormatConverter().ok()?;
            let source: IWICBitmapSource = scaler.cast().ok()?;
            converter
                .Initialize(&source, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)
                .ok()?;
            let mut px = vec![0u8; (N * N * 4) as usize];
            converter.CopyPixels(std::ptr::null(), N * 4, &mut px).ok()?;
            Some(px)
        }
    }

    /// A softly blurred copy of `bitmap` at `w`×`h` DIPs (the expanded player's backdrop).
    pub fn blurred(&self, bitmap: &ID2D1Bitmap1, w: f32, h: f32, sigma: f32) -> Option<ID2D1Bitmap1> {
        unsafe {
            let size = bitmap.GetSize();
            if size.width < 1.0 || size.height < 1.0 {
                return None;
            }
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let target = self
                .dc
                .CreateBitmap(D2D_SIZE_U { width: w.ceil() as u32, height: h.ceil() as u32 }, None, 0, &props)
                .ok()?;
            let effect = self.dc.CreateEffect(&CLSID_D2D1GaussianBlur).ok()?;
            effect.SetInput(0, bitmap, true);
            effect.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes()).ok()?;
            effect
                .SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())
                .ok()?;
            let output: ID2D1Image = effect.GetOutput().ok()?;
            let previous = self.dc.GetTarget().ok();
            self.dc.SetTarget(&target);
            self.dc.BeginDraw();
            self.dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            // Scale the cover to fill the backdrop, then blur it.
            let fill = (w / size.width).max(h / size.height);
            self.dc.SetTransform(&(Matrix3x2::translation(-(size.width) / 2.0, -(size.height) / 2.0)
                * Matrix3x2 { M11: fill, M12: 0.0, M21: 0.0, M22: fill, M31: 0.0, M32: 0.0 }
                * Matrix3x2::translation(w / 2.0, h / 2.0)));
            self.dc.DrawImage(&output, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            self.dc.SetTransform(&Matrix3x2::identity());
            let done = self.dc.EndDraw(None, None);
            self.dc.SetTarget(previous.as_ref());
            done.ok()?;
            Some(target)
        }
    }

    /// (Direct2D's own high-quality scaler makes the graphics driver set tens of MB aside and
    /// keep them: a picture shown much smaller goes through a small copy instead.)
    pub fn draw_bitmap(dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, dest: D2D_RECT_F, opacity: f32, src: Option<D2D_RECT_F>) {
        unsafe {
            let size = bitmap.GetSize();
            let src = src.unwrap_or(rect(0.0, 0.0, size.width, size.height));
            let k = ((dest.right - dest.left) / (src.right - src.left).max(0.01)).max((dest.bottom - dest.top) / (src.bottom - src.top).max(0.01));
            let (small, by) = smaller(dc, bitmap, k);
            let mode = if k * by >= 1.0 { D2D1_INTERPOLATION_MODE_LINEAR } else { D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR };
            let src = rect(src.left / by, src.top / by, (src.right - src.left) / by, (src.bottom - src.top) / by);
            dc.DrawBitmap(small.as_ref().unwrap_or(bitmap), Some(&dest), opacity, mode, Some(&src as *const D2D_RECT_F), None);
        }
    }

    /// Fills a rounded shape with the part `src` of a bitmap, in one go: no layer to cut the
    /// corners and no heavy scaler, which cost tens of MB with many pictures in a frame.
    /// False when that can't be done.
    pub fn fill_bitmap(dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, area: &D2D1_ROUNDED_RECT, src: D2D_RECT_F) -> bool {
        use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_EXTEND_MODE_CLAMP};
        let r = area.rect;
        let k = (r.right - r.left) / (src.right - src.left).max(0.01);
        unsafe {
            let (small, by) = smaller(dc, bitmap, k);
            let (bitmap, k, src) = (small.as_ref().unwrap_or(bitmap), k * by, rect(src.left / by, src.top / by, (src.right - src.left) / by, (src.bottom - src.top) / by));
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR };
            let Ok(brush) = dc.CreateBitmapBrush(bitmap, Some(&props), None) else { return false };
            brush.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: r.left - src.left * k, M32: r.top - src.top * k });
            dc.FillRoundedRectangle(area, &brush);
        }
        true
    }

    /// A bitmap filling `area` (cropped), as strong as `mask` says at each point.
    pub fn fill_masked(&self, dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, area: D2D_RECT_F, mask: &ID2D1Brush) {
        use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_EXTEND_MODE_CLAMP};
        unsafe {
            let size = bitmap.GetSize();
            let (w, h) = (area.right - area.left, area.bottom - area.top);
            let k = (w / size.width.max(1.0)).max(h / size.height.max(1.0));
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            let (Ok(shape), Ok(brush)) = (self.factory.CreateRectangleGeometry(&area), dc.CreateBitmapBrush(bitmap, Some(&props), None)) else { return };
            brush.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: area.left + (w - size.width * k) / 2.0, M32: area.top + (h - size.height * k) / 2.0 });
            dc.FillGeometry(&shape, &brush, mask);
        }
    }

    /// Draws a bitmap turned in space: `m` takes a point of `dest` to the screen, with depth.
    pub fn draw_bitmap_3d(dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, dest: D2D_RECT_F, opacity: f32, m: &windows_numerics::Matrix4x4) {
        unsafe {
            dc.DrawBitmap(bitmap, Some(&dest), opacity, D2D1_INTERPOLATION_MODE_LINEAR, None, Some(m as *const _));
        }
    }

    /// Draws something once into a picture of `w`×`h` pixels.
    pub fn picture(&mut self, w: u32, h: u32, draw: impl FnOnce(&mut Gfx, &ID2D1DeviceContext)) -> Option<ID2D1Bitmap1> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let dc = self.dc.clone();
        unsafe {
            let target = dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props).ok()?;
            let previous = dc.GetTarget().ok();
            dc.SetTarget(&target);
            dc.BeginDraw();
            dc.SetTransform(&Matrix3x2::identity());
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            draw(self, &dc);
            let done = dc.EndDraw(None, None);
            dc.SetTarget(previous.as_ref());
            done.ok()?;
            Some(target)
        }
    }

    /// Starts a recording: draw on the context it gives, then `recorded`.
    pub fn record(&mut self) -> Option<(windows::Win32::Graphics::Direct2D::ID2D1CommandList, ID2D1DeviceContext)> {
        unsafe {
            if self.side.is_none() {
                self.side = self.dc.GetDevice().ok()?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).ok();
            }
            let dc = self.side.clone()?;
            let list = dc.CreateCommandList().ok()?;
            dc.SetTarget(&list);
            dc.BeginDraw();
            dc.SetTransform(&Matrix3x2::identity());
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            Some((list, dc))
        }
    }

    pub fn recorded(list: &windows::Win32::Graphics::Direct2D::ID2D1CommandList, dc: &ID2D1DeviceContext) -> bool {
        unsafe {
            let done = dc.EndDraw(None, None);
            dc.SetTarget(None);
            done.is_ok() && list.Close().is_ok()
        }
    }

    /// A picture to draw on beside the frame being drawn (then `EndDraw` on its context).
    /// `keep`: the same one each time, for what is drawn anew every frame.
    pub fn aside(&mut self, w: u32, h: u32, keep: bool) -> Option<(ID2D1Bitmap1, ID2D1DeviceContext)> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        unsafe {
            if self.side.is_none() {
                self.side = self.dc.GetDevice().ok()?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).ok();
            }
            let dc = self.side.clone()?;
            let pic = match self.small.as_ref().filter(|s| keep && (s.0, s.1) == (w, h)) {
                Some(s) => s.2.clone(),
                None => dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props).ok()?,
            };
            if keep {
                self.small = Some((w, h, pic.clone()));
            }
            dc.SetTarget(&pic);
            dc.BeginDraw();
            dc.SetTransform(&Matrix3x2::identity());
            dc.Clear(Some(&rgba(0, 0, 0, 0.0)));
            Some((pic, dc))
        }
    }

    pub fn aside_done(dc: &ID2D1DeviceContext) {
        unsafe {
            let _ = dc.EndDraw(None, None);
            dc.SetTarget(None);
        }
    }

    /// A colour emoji as a picture, `px` wide, with a soft shadow under it.
    pub fn emoji(&mut self, text: &str, px: u32) -> Option<ID2D1Bitmap1> {
        use windows::Win32::Graphics::Direct2D::{CLSID_D2D1Shadow, D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION};
        let s = px as f32;
        let ink: windows::Win32::Graphics::Direct2D::ID2D1Brush = self.solid(rgba(0, 0, 0, 1.0))?.into();
        let (list, dc) = self.record()?;
        self.draw_text_color(&dc, text, rect(0.0, s * 0.06, s, s * 0.9), (s * 0.60).round(), &ink);
        if !Self::recorded(&list, &dc) {
            return None;
        }
        let (pic, dc) = self.aside(px, px, false)?;
        unsafe {
            if let Ok(shade) = dc.CreateEffect(&CLSID_D2D1Shadow) {
                shade.SetInput(0, &list, true);
                let _ = shade.SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &(s * 0.03).to_le_bytes());
                if let Ok(out) = shade.GetOutput() {
                    let faded = Self::push_opacity(&dc, rect(0.0, 0.0, s, s), 0.5);
                    dc.DrawImage(&out, Some(&Vector2 { X: s * 0.02, Y: s * 0.05 }), None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
                    if faded {
                        Self::pop_clip(&dc);
                    }
                }
            }
            dc.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        }
        Self::aside_done(&dc);
        Some(pic)
    }

    /// A shape made ready for the graphics card, to be drawn many times: its inside, and its
    /// edge `fat` wide.
    pub fn ready(&self, dc: &ID2D1DeviceContext, g: &windows::Win32::Graphics::Direct2D::ID2D1PathGeometry1, fat: f32) -> Vec<windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization> {
        use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext1;
        let Ok(dc) = dc.cast::<ID2D1DeviceContext1>() else { return Vec::new() };
        unsafe {
            let inside = dc.CreateFilledGeometryRealization(g, 0.12).ok();
            let edge = if fat > 0.0 { dc.CreateStrokedGeometryRealization(g, 0.12, fat, self.round_stroke()).ok() } else { None };
            inside.into_iter().chain(edge).collect()
        }
    }

    pub fn draw_ready(dc: &ID2D1DeviceContext, all: &[windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization], b: &windows::Win32::Graphics::Direct2D::ID2D1Brush) {
        if let Ok(dc) = dc.cast::<windows::Win32::Graphics::Direct2D::ID2D1DeviceContext1>() {
            for r in all {
                unsafe { dc.DrawGeometryRealization(r, b) };
            }
        }
    }

    /// Draws a recording with a dark shadow round it.
    pub fn draw_shaded(&self, dc: &ID2D1DeviceContext, list: &windows::Win32::Graphics::Direct2D::ID2D1CommandList, sigma: f32) {
        use windows::Win32::Graphics::Direct2D::{CLSID_D2D1Shadow, D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION};
        unsafe {
            if let Ok(shade) = dc.CreateEffect(&CLSID_D2D1Shadow) {
                shade.SetInput(0, list, true);
                let _ = shade.SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes());
                if let Ok(out) = shade.GetOutput() {
                    // (twice: thin lines cast little)
                    for _ in 0..2 {
                        dc.DrawImage(&out, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
                    }
                }
            }
            dc.DrawImage(list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        }
    }

    /// Draws a recording out of focus: all round, or smeared one way (`along`, in degrees).
    pub fn draw_blurred(&self, dc: &ID2D1DeviceContext, list: &windows::Win32::Graphics::Direct2D::ID2D1CommandList, sigma: f32, along: Option<f32>) {
        use windows::Win32::Graphics::Direct2D::{CLSID_D2D1DirectionalBlur, D2D1_DIRECTIONALBLUR_PROP_ANGLE, D2D1_DIRECTIONALBLUR_PROP_STANDARD_DEVIATION};
        let draw = || -> Result<()> {
            unsafe {
                let effect = dc.CreateEffect(if along.is_some() { &CLSID_D2D1DirectionalBlur } else { &CLSID_D2D1GaussianBlur })?;
                effect.SetInput(0, list, true);
                let wide = if along.is_some() { D2D1_DIRECTIONALBLUR_PROP_STANDARD_DEVIATION.0 } else { D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 };
                effect.SetValue(wide as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.max(0.1).to_le_bytes())?;
                if let Some(a) = along {
                    effect.SetValue(D2D1_DIRECTIONALBLUR_PROP_ANGLE.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &a.to_le_bytes())?;
                }
                let output: ID2D1Image = effect.GetOutput()?;
                dc.DrawImage(&output, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            }
            Ok(())
        };
        let _ = draw();
    }

    /// Fine film grain, as a brush: `at` moves it, `a` is how strong.
    pub fn grain(&mut self, at: (f32, f32), a: f32) -> Option<windows::Win32::Graphics::Direct2D::ID2D1Brush> {
        use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_EXTEND_MODE_WRAP};
        const N: u32 = 256;
        if self.grain.is_none() {
            let mut x = 0x2545_F491u32;
            let px: Vec<u8> = (0..N * N)
                .flat_map(|_| {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    // light or dark specks, more or less strong (colours already times alpha)
                    let v = (x & 0xFF) as i32 - 128;
                    let a = (v.unsigned_abs() * 2).min(255) as u8;
                    if v > 0 { [a, a, a, a] } else { [0, 0, 0, a] }
                })
                .collect();
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let wrap = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            unsafe {
                let bitmap = self.dc.CreateBitmap(D2D_SIZE_U { width: N, height: N }, Some(px.as_ptr().cast()), N * 4, &props).ok()?;
                let target: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = &self.dc;
                self.grain = target.CreateBitmapBrush(&bitmap, Some(&wrap), None).ok();
            }
        }
        let b = self.grain.as_ref()?;
        unsafe {
            b.SetTransform(&Matrix3x2::translation(at.0, at.1));
            b.SetOpacity(a);
        }
        b.cast().ok()
    }

    pub fn round_stroke(&self) -> Option<&ID2D1StrokeStyle> {
        self.round.as_ref()
    }

    /// A picture's colours, made `n`×`n` small (BGRA).
    pub fn pixels(&mut self, bitmap: &ID2D1Bitmap1, n: u32) -> Option<Vec<u8>> {
        let small = self.picture(n, n, |_, dc| Self::draw_bitmap(dc, bitmap, rect(0.0, 0.0, n as f32, n as f32), 1.0, None))?;
        self.read_back(&small)
    }

    /// The pixels of a picture, row by row (BGRA).
    pub fn read_back(&self, bitmap: &ID2D1Bitmap1) -> Option<Vec<u8>> {
        use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_MAP_OPTIONS_READ};
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        unsafe {
            let size = bitmap.GetPixelSize();
            let copy = self.dc.CreateBitmap(size, None, 0, &props).ok()?;
            copy.CopyFromBitmap(None, bitmap, None).ok()?;
            let map = copy.Map(D2D1_MAP_OPTIONS_READ).ok()?;
            let row = size.width as usize * 4;
            let mut px = Vec::with_capacity(row * size.height as usize);
            for y in 0..size.height as usize {
                px.extend_from_slice(std::slice::from_raw_parts(map.bits.add(y * map.pitch as usize), row));
            }
            let _ = copy.Unmap();
            Some(px)
        }
    }

    /// Clips what follows to a rounded rectangle until `pop_clip`.
    pub fn push_rounded_clip(&self, dc: &ID2D1DeviceContext, area: D2D1_ROUNDED_RECT) -> bool {
        unsafe {
            let Ok(geometry) = self.factory.CreateRoundedRectangleGeometry(&area) else { return false };
            let geometry: ID2D1Geometry = match geometry.cast() {
                Ok(g) => g,
                Err(_) => return false,
            };
            let params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: area.rect,
                geometricMask: std::mem::ManuallyDrop::new(Some(geometry)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            dc.PushLayer(&params, None);
            // The layer holds its own reference to the mask.
            let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
            true
        }
    }

    /// Everything drawn until `pop_clip` is this see-through, as one picture.
    pub fn push_opacity(dc: &ID2D1DeviceContext, area: D2D_RECT_F, opacity: f32) -> bool {
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: area,
            geometricMask: std::mem::ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe { dc.PushLayer(&params, None) };
        true
    }

    pub fn pop_clip(dc: &ID2D1DeviceContext) {
        unsafe { dc.PopLayer() };
    }

    /// Strokes a line through `points` (charts).
    pub fn stroke_path(
        &self,
        dc: &ID2D1DeviceContext,
        points: &[(f32, f32)],
        color: D2D1_COLOR_F,
        width: f32,
        begin: D2D1_FIGURE_BEGIN,
        end: D2D1_FIGURE_END,
    ) {
        if points.len() < 2 {
            return;
        }
        unsafe {
            let Ok(path) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(Vector2 { X: points[0].0, Y: points[0].1 }, begin);
            for p in &points[1..] {
                sink.AddLine(Vector2 { X: p.0, Y: p.1 });
            }
            sink.EndFigure(end);
            if sink.Close().is_err() {
                return;
            }
            let Some(brush) = self.solid(color) else { return };
            // round joins at every point of a long, smooth line only make work for the driver
            let style = if points.len() > 40 { None } else { self.round.as_ref() };
            dc.DrawGeometry(&path, &brush, width, style);
        }
    }

    /// Fills a closed polygon (media glyphs).
    pub fn fill_polygon(&self, dc: &ID2D1DeviceContext, points: &[(f32, f32)], brush: &ID2D1Brush) {
        if points.len() < 3 {
            return;
        }
        unsafe {
            let Ok(path) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(Vector2 { X: points[0].0, Y: points[0].1 }, D2D1_FIGURE_BEGIN_FILLED);
            for p in &points[1..] {
                sink.AddLine(Vector2 { X: p.0, Y: p.1 });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() {
                return;
            }
            dc.FillGeometry(&path, brush, None);
        }
    }
}

/// Picks the colour a cover is "about" from BGRA pixels (see `Gfx::accent_of`).
pub fn accent_from_pixels(px: &[u8]) -> Option<(u8, u8, u8)> {
    let (mut r, mut g, mut b, mut weight) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for p in px.chunks_exact(4) {
        let (pb, pg, pr) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let max = pr.max(pg).max(pb);
        let min = pr.min(pg).min(pb);
        if max < 0.12 || min > 0.92 {
            continue;
        }
        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
        let w = 0.08 + sat * sat * max;
        r += pr * w;
        g += pg * w;
        b += pb * w;
        weight += w;
    }
    if weight <= 0.0 {
        return None;
    }
    let (mut r, mut g, mut b) = (r / weight, g / weight, b / weight);
    // Bright enough to read as light on black glass.
    let max = r.max(g).max(b).max(0.001);
    let lift = (0.82 / max).min(2.6);
    r = (r * lift).min(1.0);
    g = (g * lift).min(1.0);
    b = (b * lift).min(1.0);
    Some(((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8))
}

#[cfg(test)]
mod tests {
    use super::accent_from_pixels;

    #[test]
    fn small_pictures_use_a_small_copy() {
        assert_eq!([2.0, 1.0, 0.5, 0.49, 0.25, 0.1, 0.0].map(super::halvings), [0, 0, 0, 1, 1, 3, 7]);
    }

    #[test]
    fn a_breathing_glow_keeps_its_colours() {
        use super::{colour_key, rgba};
        let glow = |a: f32| colour_key(&[(0.0, rgba(40, 200, 90, a)), (0.5, rgba(40, 200, 90, a * 0.5)), (1.0, rgba(40, 200, 90, 0.0))]);
        assert_eq!(glow(0.2).0, glow(0.83).0);
        assert!((glow(0.83).1 - 0.83).abs() < 0.001 && glow(0.0).1 == 0.0);
        assert_ne!(glow(0.5).0, colour_key(&[(0.0, rgba(200, 40, 90, 0.5)), (0.5, rgba(40, 200, 90, 0.25)), (1.0, rgba(40, 200, 90, 0.0))]).0);
    }

    #[test]
    fn accent_prefers_colour_over_grey() {
        // 3 grey pixels, 1 saturated red one (BGRA).
        let px = [128, 128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255, 20, 20, 220, 255];
        let (r, g, b) = accent_from_pixels(&px).unwrap();
        assert!(r > g && r > b, "{r} {g} {b}");
        // Black and white only: nothing to pick.
        assert!(accent_from_pixels(&[0, 0, 0, 255, 255, 255, 255, 255]).is_none());
    }
}
