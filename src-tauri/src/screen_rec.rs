//! Screen recording: the main screen to an MP4 in `Videos\Desktop Hub`, 30 frames a second.
//!
//! Frames come from Windows' own screen capture (the one with the privacy border) and go
//! straight to the graphics card's H.264 encoder through Media Foundation, so the picture
//! never passes through the processor. Video only (no sound) for now.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

static RECORDING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// When it started, and the file it's writing.
static NOW: Mutex<Option<(Instant, std::path::PathBuf)>> = Mutex::new(None);
/// The last file saved (or the error), for the island to say.
static DONE: Mutex<Option<Result<std::path::PathBuf, String>>> = Mutex::new(None);

pub fn recording() -> Option<Instant> {
    NOW.lock().ok().and_then(|n| n.as_ref().map(|(t, _)| *t))
}

/// A recording just ended and the island hasn't said so yet.
pub fn take_done_peek() -> bool {
    DONE.lock().map(|d| d.is_some()).unwrap_or(false)
}

/// The recording that just ended: its file, or what went wrong (taken once).
pub fn take_done() -> Option<Result<std::path::PathBuf, String>> {
    DONE.lock().ok().and_then(|mut d| d.take())
}

/// Starts recording, or stops it if it's running.
pub fn toggle() {
    if RECORDING.load(Ordering::SeqCst) {
        STOP.store(true, Ordering::SeqCst);
        return;
    }
    let dir = dirs_videos().join("Desktop Hub");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("Recording {}.mp4", chrono::Local::now().format("%Y-%m-%d %H%M%S")));
    RECORDING.store(true, Ordering::SeqCst);
    STOP.store(false, Ordering::SeqCst);
    let _ = std::thread::Builder::new().name("screen-rec".into()).spawn(move || {
        if let Ok(mut n) = NOW.lock() {
            *n = Some((Instant::now(), path.clone()));
        }
        #[cfg(windows)]
        let r = win::record(&path);
        #[cfg(not(windows))]
        let r: Result<(), String> = Err("Recording works on Windows only".into());
        if let Ok(mut n) = NOW.lock() {
            *n = None;
        }
        if let Ok(mut d) = DONE.lock() {
            *d = Some(r.map(|_| path));
        }
        RECORDING.store(false, Ordering::SeqCst);
    });
}

fn dirs_videos() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Videos")).unwrap_or_else(|| ".".into())
}

/// Opens the folder with the recording selected.
pub fn reveal(path: &std::path::Path) {
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
}

#[cfg(windows)]
mod win {
    use super::STOP;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    use windows::core::{Interface, HSTRING};
    use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::{HMODULE, POINT};
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

    const FPS: u32 = 30;

    pub fn record(path: &std::path::Path) -> Result<(), String> {
        unsafe { run(path) }.map_err(|e| e.message().to_string())
    }

    unsafe fn run(path: &std::path::Path) -> windows::core::Result<()> {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        // the graphics device, shared by the capture and the encoder
        let mut device: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
        let device = device.ok_or_else(|| windows::core::Error::from_win32())?;
        let ctx = ctx.ok_or_else(|| windows::core::Error::from_win32())?;
        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            let _ = mt.SetMultithreadProtected(true);
        }
        let dxgi: IDXGIDevice = device.cast()?;
        let rt_device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;

        // the main screen
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = interop.CreateForMonitor(mon)?;
        let size = item.Size()?;
        // the encoder wants even sizes
        let (w, h) = ((size.Width as u32) & !1, (size.Height as u32) & !1);
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt_device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(true);

        // the MP4 writer, encoding on the graphics card
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let result = (|| -> windows::core::Result<()> {
            let mut token = 0u32;
            let mut manager: Option<IMFDXGIDeviceManager> = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(|| windows::core::Error::from_win32())?;
            manager.ResetDevice(&device, token)?;
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 3)?;
            let attrs = attrs.ok_or_else(|| windows::core::Error::from_win32())?;
            attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            attrs.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &manager)?;
            attrs.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attrs)?;

            let frame_size = ((w as u64) << 32) | h as u64;
            let rate = ((FPS as u64) << 32) | 1;
            let out = MFCreateMediaType()?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, (w * h * FPS / 8).clamp(4_000_000, 24_000_000))?;
            out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            out.SetUINT64(&MF_MT_FRAME_SIZE, frame_size)?;
            out.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
            out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            let stream = writer.AddStream(&out)?;
            let input = MFCreateMediaType()?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_ARGB32)?;
            input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            input.SetUINT64(&MF_MT_FRAME_SIZE, frame_size)?;
            input.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
            input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            writer.SetInputMediaType(stream, &input, None)?;
            writer.BeginWriting()?;

            // our own copy of each frame (the capture reuses its textures)
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            // a few frames in turn (the encoder may still hold the one before)
            let mut ring: Vec<ID3D11Texture2D> = Vec::new();
            for _ in 0..6 {
                let mut t: Option<ID3D11Texture2D> = None;
                device.CreateTexture2D(&desc, None, Some(&mut t))?;
                ring.extend(t);
            }
            let mut slot = 0usize;
            session.StartCapture()?;
            let mut start = Instant::now();
            let frame_len = 10_000_000i64 / FPS as i64;
            let mut last: Option<ID3D11Texture2D> = None;
            let mut n = 0i64;
            while !STOP.load(Ordering::SeqCst) {
                // a frame each 1/30 s: the newest from the screen, or the last one again
                let due = start + Duration::from_nanos((n as u64) * 1_000_000_000 / FPS as u64);
                let now = Instant::now();
                if due > now {
                    std::thread::sleep(due - now);
                }
                let mut newest = None;
                while let Ok(f) = pool.TryGetNextFrame() {
                    newest = Some(f);
                }
                if let Some(f) = newest {
                    // the video starts with the first picture
                    if last.is_none() {
                        start = Instant::now();
                        n = 0;
                    }
                    let access: IDirect3DDxgiInterfaceAccess = f.Surface()?.cast()?;
                    let src: ID3D11Texture2D = access.GetInterface()?;
                    let copy = ring[slot % ring.len()].clone();
                    slot += 1;
                    let region = windows::Win32::Graphics::Direct3D11::D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
                    ctx.CopySubresourceRegion(&copy, 0, 0, 0, 0, &src, 0, Some(&region));
                    last = Some(copy);
                }
                let Some(tex) = last.as_ref() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false)?;
                if let Ok(b2) = buffer.cast::<IMF2DBuffer>() {
                    if let Ok(len) = b2.GetContiguousLength() {
                        let _ = buffer.SetCurrentLength(len);
                    }
                }
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                sample.SetSampleTime(n * frame_len)?;
                sample.SetSampleDuration(frame_len)?;
                writer.WriteSample(stream, &sample)?;
                n += 1;
            }
            let _ = session.Close();
            writer.Finalize()?;
            Ok(())
        })();
        let _ = pool.Close();
        let _ = MFShutdown();
        result
    }
}
