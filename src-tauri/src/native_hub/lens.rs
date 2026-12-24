//! The curved rim of the glass: the graphics card bends the wallpaper there, as a thick
//! piece of glass does (lens.hlsl). Drawn by a small shader straight onto the window's own
//! picture: Direct2D's effects would keep work pictures for every piece of glass.

use crate::native_bar::gfx::{Gfx, Sheet};
use std::mem::ManuallyDrop;
use windows::core::{Interface, Result, BOOL};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::{IDCompositionSurfaceFactory};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISurface;

/// What the shader is told (`Piece` in lens.hlsl).
#[repr(C)]
#[derive(Clone, Copy)]
struct Piece {
    size: [f32; 2],
    radius: f32,
    deep: f32,
    at: [f32; 2],
    per: [f32; 2],
    light: [f32; 2],
    corner: [f32; 2],
    waves: Waves,
}

/// A piece whose outline moves (the taskbar with the music): how far its top and its bottom
/// edge are raised, in pixels, at 64 places from left to right.
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct Waves {
    pub up: [f32; 64],
    pub low: [f32; 64],
}

impl Waves {
    pub const NONE: Waves = Waves { up: [0.0; 64], low: [0.0; 64] };
}

/// The rim of a piece of glass, in pixels of its window: left, top, width, height; what it
/// is cut to when its list is scrolled.
#[derive(Clone, Copy, PartialEq)]
pub struct Rim {
    pub r: [f32; 4],
    pub radius: f32,
    pub deep: f32,
    pub clip: Option<[f32; 4]>,
}

/// Where the wallpaper (or a window) is, in pixels of the glass window: its corner, its size.
#[derive(Clone, Copy, PartialEq)]
pub struct Place {
    pub at: (f32, f32),
    pub size: (f32, f32),
}

pub struct Lens {
    cx: ID3D11DeviceContext1,
    device: ID3D11Device,
    surfaces: IDCompositionSurfaceFactory,
    wall: ID3D11ShaderResourceView,
    whole: ID3D11VertexShader,
    bend: ID3D11PixelShader,
    seen: ID3D11PixelShader,
    /// One pixel, and its copy that can be read: how bright it is behind a piece.
    dot: (ID3D11Texture2D, ID3D11Texture2D),
    told: ID3D11Buffer,
    smooth: ID3D11SamplerState,
    /// The same, with nothing outside of the picture (windows end somewhere).
    ends: ID3D11SamplerState,
    over: ID3D11BlendState,
    cut: ID3D11RasterizerState,
}

/// The part of a rim that is seen, in a window of `size`.
fn seen(r: &Rim, size: (u32, u32)) -> Option<RECT> {
    let [x, y, w, h] = r.r;
    let mut s = [x.max(0.0), y.max(0.0), (x + w).min(size.0 as f32), (y + h).min(size.1 as f32)];
    if let Some(c) = r.clip {
        s = [s[0].max(c[0]), s[1].max(c[1]), s[2].min(c[2]), s[3].min(c[3])];
    }
    (s[2] > s[0] && s[3] > s[1]).then(|| RECT { left: s[0] as i32, top: s[1] as i32, right: s[2] as i32, bottom: s[3] as i32 })
}

impl Lens {
    pub fn new(gfx: &Gfx, wall: &ID2D1Bitmap1) -> Result<Self> {
        let (device, dcomp) = gfx.raw();
        unsafe {
            let size = wall.GetPixelSize();
            let desc = D3D11_TEXTURE2D_DESC {
                Width: size.width,
                Height: size.height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                ..Default::default()
            };
            let mut t = None;
            device.CreateTexture2D(&desc, None, Some(&mut t))?;
            let t: ID3D11Texture2D = some(t)?;
            // the picture is copied there by Direct2D
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: ManuallyDrop::new(None),
            };
            let to = gfx.dc.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, Some(&props))?;
            to.CopyFromBitmap(None, wall, None)?;
            let (mut view, mut whole, mut bend, mut told, mut smooth, mut ends, mut over, mut cut) = (None, None, None, None, None, None, None, None);
            device.CreateShaderResourceView(&t, None, Some(&mut view))?;
            device.CreateVertexShader(include_bytes!("lens_whole.cso"), None, Some(&mut whole))?;
            device.CreatePixelShader(include_bytes!("lens.cso"), None, Some(&mut bend))?;
            let mut seen = None;
            device.CreatePixelShader(include_bytes!("lens_seen.cso"), None, Some(&mut seen))?;
            let one = |usage, bind: i32, cpu: i32| -> Result<ID3D11Texture2D> {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: 1,
                    Height: 1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: usage,
                    BindFlags: bind as u32,
                    CPUAccessFlags: cpu as u32,
                    ..Default::default()
                };
                let mut t = None;
                device.CreateTexture2D(&desc, None, Some(&mut t))?;
                some(t)
            };
            let dot = (one(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0, 0)?, one(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0)?);
            let desc = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Piece>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            device.CreateBuffer(&desc, None, Some(&mut told))?;
            let desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_MIRROR,
                AddressV: D3D11_TEXTURE_ADDRESS_MIRROR,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                MaxAnisotropy: 1,
                ..Default::default()
            };
            device.CreateSamplerState(&desc, Some(&mut smooth))?;
            let desc = D3D11_SAMPLER_DESC { AddressU: D3D11_TEXTURE_ADDRESS_BORDER, AddressV: D3D11_TEXTURE_ADDRESS_BORDER, ..desc };
            device.CreateSamplerState(&desc, Some(&mut ends))?;
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: BOOL(1),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&desc, Some(&mut over))?;
            let desc = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: BOOL(1), ScissorEnable: BOOL(1), ..Default::default() };
            device.CreateRasterizerState(&desc, Some(&mut cut))?;
            Ok(Self {
                cx: device.GetImmediateContext()?.cast()?,
                surfaces: dcomp.CreateSurfaceFactory(device)?,
                device: device.clone(),
                wall: some(view)?,
                whole: some(whole)?,
                bend: some(bend)?,
                seen: some(seen)?,
                dot,
                told: some(told)?,
                smooth: some(smooth)?,
                ends: some(ends)?,
                over: some(over)?,
                cut: some(cut)?,
            })
        }
    }

    /// Draws these rims as the picture `sheet`, `size` pixels big. `live`: the windows
    /// between it and the wallpaper, the furthest first. It is seen at the next commit.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, gfx: &Gfx, sheet: &mut Sheet, size: (u32, u32), rims: &[Rim], waves: Option<&Waves>, wall: Place, live: &[(ID3D11ShaderResourceView, Place)], light: (f32, f32)) -> Result<()> {
        unsafe {
            // (in steps of 128 pixels, like the other pictures: see `Layer::begin`)
            if !matches!(&sheet.surface, Some((_, w, h)) if size.0 <= *w && size.1 <= *h && (*w as u64 * *h as u64) <= 4 * (size.0 as u64 * size.1 as u64).max(128 * 128)) {
                let (w, h) = (size.0.div_ceil(128) * 128, size.1.div_ceil(128) * 128);
                let s = self.surfaces.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                sheet.on.SetContent(&s)?;
                sheet.surface = Some((s, w, h));
            }
            let Some((surface, _, _)) = &sheet.surface else { return Ok(()) };
            // Direct2D uses the same device from other threads
            let lock: ID2D1Multithread = gfx.factory.cast()?;
            lock.Enter();
            let mut off = POINT::default();
            let done = surface.BeginDraw::<ID3D11Texture2D>(None, &mut off).and_then(|t| {
                let drawn = self.paint(&t, (off.x, off.y), size, rims, waves, wall, live, light);
                surface.EndDraw().and(drawn)
            });
            lock.Leave();
            done
        }
    }

    /// How bright it is behind `area` (left, top, width, height in the glass window), and how
    /// much that varies: 0 to 1. Worked out on the graphics card; only these two numbers
    /// leave it.
    pub fn bright(&self, gfx: &Gfx, area: [f32; 4], wall: Place, live: &[(ID3D11ShaderResourceView, Place)]) -> Result<(f32, f32)> {
        let lock: ID2D1Multithread = gfx.factory.cast()?;
        unsafe {
            lock.Enter();
            let got = self.gauge(area, wall, live);
            self.cx.ClearState();
            lock.Leave();
            got
        }
    }

    unsafe fn gauge(&self, area: [f32; 4], wall: Place, live: &[(ID3D11ShaderResourceView, Place)]) -> Result<(f32, f32)> {
        let cx = &self.cx;
        let mut target = None;
        self.device.CreateRenderTargetView(&self.dot.0, None, Some(&mut target))?;
        let target: ID3D11RenderTargetView = some(target)?;
        cx.ClearRenderTargetView(&target, &[0.0; 4]);
        cx.OMSetRenderTargets(Some(&[Some(target)]), None);
        cx.OMSetBlendState(&self.over, None, u32::MAX);
        cx.RSSetState(None);
        cx.IASetInputLayout(None);
        cx.GSSetShader(None, None);
        cx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: 1.0, Height: 1.0, MinDepth: 0.0, MaxDepth: 1.0 }]));
        cx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        cx.VSSetShader(&self.whole, None);
        cx.PSSetShader(&self.seen, None);
        cx.PSSetConstantBuffers(0, Some(&[Some(self.told.clone())]));
        let [x, y, w, h] = area;
        for i in 0..=live.len() {
            let (view, place) = if i == 0 { (&self.wall, &wall) } else { (&live[i - 1].0, &live[i - 1].1) };
            let p = Piece {
                size: [w, h],
                radius: 0.0,
                deep: 0.0,
                at: [place.at.0 - x, place.at.1 - y],
                per: [1.0 / place.size.0, 1.0 / place.size.1],
                light: [0.0; 2],
                corner: [0.0; 2],
                waves: Waves::NONE,
            };
            cx.UpdateSubresource(&self.told, 0, None, &p as *const Piece as _, 0, 0);
            cx.PSSetShaderResources(0, Some(&[Some(view.clone())]));
            cx.PSSetSamplers(0, Some(&[Some(if i == 0 { &self.smooth } else { &self.ends }.clone())]));
            cx.Draw(3, 0);
        }
        cx.CopyResource(&self.dot.1, &self.dot.0);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        cx.Map(&self.dot.1, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let [mean, square] = *(map.pData as *const [f32; 2]);
        cx.Unmap(&self.dot.1, 0);
        Ok((mean.clamp(0.0, 1.0), (square - mean * mean).max(0.0).sqrt()))
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint(&self, t: &ID3D11Texture2D, off: (i32, i32), size: (u32, u32), rims: &[Rim], waves: Option<&Waves>, wall: Place, live: &[(ID3D11ShaderResourceView, Place)], light: (f32, f32)) -> Result<()> {
        let cx = &self.cx;
        let mut target = None;
        self.device.CreateRenderTargetView(t, None, Some(&mut target))?;
        let target: ID3D11RenderTargetView = some(target)?;
        // (the texture may hold other pictures too: only this one's place is touched)
        let mine = RECT { left: off.0, top: off.1, right: off.0 + size.0 as i32, bottom: off.1 + size.1 as i32 };
        cx.ClearView(&target, &[0.0; 4], Some(&[mine]));
        cx.OMSetRenderTargets(Some(&[Some(target)]), None);
        cx.OMSetBlendState(&self.over, None, u32::MAX);
        cx.RSSetState(&self.cut);
        cx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: off.0 as f32, TopLeftY: off.1 as f32, Width: size.0 as f32, Height: size.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
        cx.IASetInputLayout(None);
        cx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        cx.VSSetShader(&self.whole, None);
        cx.GSSetShader(None, None);
        cx.PSSetShader(&self.bend, None);
        cx.PSSetConstantBuffers(0, Some(&[Some(self.told.clone())]));
        for r in rims {
            let Some(mut s) = seen(r, size) else { continue };
            if let Some(w) = waves {
                s.top = (s.top - w.up.iter().fold(0.0f32, |a, b| a.max(*b)).ceil() as i32).max(0);
            }
            let [x, y, w, h] = r.r;
            cx.RSSetScissorRects(Some(&[RECT { left: s.left + off.0, top: s.top + off.1, right: s.right + off.0, bottom: s.bottom + off.1 }]));
            // the wallpaper, then each window over it, as they lie
            for i in 0..=live.len() {
                let (view, place) = if i == 0 { (&self.wall, &wall) } else { (&live[i - 1].0, &live[i - 1].1) };
                let lit = if i == live.len() { [light.0, light.1] } else { [0.0; 2] };
                let p = Piece {
                    size: [w, h],
                    radius: r.radius,
                    deep: r.deep,
                    at: [place.at.0 - x, place.at.1 - y],
                    per: [1.0 / place.size.0, 1.0 / place.size.1],
                    light: lit,
                    corner: [off.0 as f32 + x, off.1 as f32 + y],
                    waves: *waves.unwrap_or(&Waves::NONE),
                };
                cx.UpdateSubresource(&self.told, 0, None, &p as *const Piece as _, 0, 0);
                cx.PSSetShaderResources(0, Some(&[Some(view.clone())]));
                cx.PSSetSamplers(0, Some(&[Some(if i == 0 { &self.smooth } else { &self.ends }.clone())]));
                cx.Draw(3, 0);
            }
        }
        cx.ClearState();
        Ok(())
    }
}

fn some<T>(v: Option<T>) -> Result<T> {
    v.ok_or_else(windows::core::Error::empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_gets_what_it_expects() {
        assert_eq!(std::mem::size_of::<Piece>(), 48 + 512);
        assert_eq!((std::mem::offset_of!(Piece, at), std::mem::offset_of!(Piece, light)), (16, 32));
        assert_eq!(&include_bytes!("lens.cso")[..4], b"DXBC");
        assert_eq!(&include_bytes!("lens_whole.cso")[..4], b"DXBC");
        assert_eq!(&include_bytes!("lens_seen.cso")[..4], b"DXBC");
    }

    #[test]
    fn only_what_is_seen_is_drawn() {
        let r = |r, clip| Rim { r, radius: 8.0, deep: 8.0, clip };
        let as_is = seen(&r([10.0, 10.0, 50.0, 20.0], None), (100, 100)).unwrap();
        assert_eq!((as_is.left, as_is.top, as_is.right, as_is.bottom), (10, 10, 60, 30));
        let cut = seen(&r([-10.0, 80.0, 50.0, 40.0], Some([0.0, 0.0, 100.0, 90.0])), (100, 100)).unwrap();
        assert_eq!((cut.left, cut.top, cut.right, cut.bottom), (0, 80, 40, 90));
        assert!(seen(&r([0.0, 95.0, 50.0, 20.0], Some([0.0, 0.0, 100.0, 90.0])), (100, 100)).is_none());
    }
}
