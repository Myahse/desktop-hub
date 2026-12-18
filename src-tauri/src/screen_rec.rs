//! Screen recording: the main screen to an MP4 in `Videos\Desktop Hub`, 30 frames a second.
//!
//! Frames come from Windows' own screen capture (the one with the privacy border) and go
//! straight to the graphics card's H.264 encoder through Media Foundation, so the picture
//! never passes through the processor. With the sound the PC plays (not the microphone).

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

    /// What the PC plays, captured as it plays (Windows' "loopback" of the speakers):
    /// 16-bit stereo samples piling up in `buf` until the recorder takes them.
    struct Loopback {
        rate: u32,
        buf: std::sync::Arc<std::sync::Mutex<Vec<i16>>>,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl Drop for Loopback {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
        }
    }

    fn loopback() -> Option<Loopback> {
        use std::sync::atomic::AtomicBool;
        use std::sync::{Arc, Mutex};
        use windows::Win32::Media::Audio::{
            eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
        };
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
        let buf = Arc::new(Mutex::new(Vec::<i16>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::sync_channel::<u32>(1);
        let (b2, s2) = (buf.clone(), stop.clone());
        std::thread::Builder::new()
            .name("rec-sound".into())
            .spawn(move || unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                let go = || -> windows::core::Result<(IAudioClient, IAudioCaptureClient, u32, u16, bool)> {
                    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
                    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
                    let fmt = client.GetMixFormat()?;
                    let (rate, ch, bits, tag) = ((*fmt).nSamplesPerSec, (*fmt).nChannels, (*fmt).wBitsPerSample, (*fmt).wFormatTag);
                    // float (plain, or "extensible" at 32 bits) or 16-bit whole numbers
                    let float = tag == 3 || (tag == 0xFFFE && bits == 32);
                    let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 10_000_000, 0, fmt, None);
                    CoTaskMemFree(Some(fmt as *const _));
                    r?;
                    if !float && bits != 16 {
                        return Err(windows::core::Error::from_win32());
                    }
                    let cap: IAudioCaptureClient = client.GetService()?;
                    client.Start()?;
                    Ok((client, cap, rate, ch, float))
                };
                let Ok((client, cap, rate, ch, float)) = go() else {
                    let _ = tx.send(0);
                    return;
                };
                let _ = tx.send(rate);
                let ch = ch.max(1) as usize;
                while !s2.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(10));
                    while cap.GetNextPacketSize().unwrap_or(0) > 0 {
                        let mut data: *mut u8 = std::ptr::null_mut();
                        let (mut frames, mut flags) = (0u32, 0u32);
                        if cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                            break;
                        }
                        let n = frames as usize;
                        let mut out = Vec::with_capacity(n * 2);
                        let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                        for f in 0..n {
                            for c in 0..2 {
                                // mono plays on both sides; more channels: the first two
                                let src = c.min(ch - 1);
                                let v = if silent {
                                    0
                                } else if float {
                                    let x = *(data as *const f32).add(f * ch + src);
                                    (x.clamp(-1.0, 1.0) * 32767.0) as i16
                                } else {
                                    *(data as *const i16).add(f * ch + src)
                                };
                                out.push(v);
                            }
                        }
                        let _ = cap.ReleaseBuffer(frames);
                        if let Ok(mut b) = b2.lock() {
                            b.extend_from_slice(&out);
                        }
                    }
                }
                let _ = client.Stop();
            })
            .ok()?;
        let rate = rx.recv_timeout(Duration::from_secs(3)).ok().filter(|r| *r == 44100 || *r == 48000)?;
        Some(Loopback { rate, buf, stop })
    }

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

            // the sound the PC plays, as AAC beside the picture (left out if it can't be had)
            let sound = loopback().and_then(|lb| {
                let add = || -> windows::core::Result<u32> {
                    let out = MFCreateMediaType()?;
                    out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    out.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
                    out.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, lb.rate)?;
                    out.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?;
                    let s = writer.AddStream(&out)?;
                    let inp = MFCreateMediaType()?;
                    inp.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    inp.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
                    inp.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, lb.rate)?;
                    inp.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    inp.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    inp.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                    inp.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, lb.rate * 4)?;
                    writer.SetInputMediaType(s, &inp, None)?;
                    Ok(s)
                };
                add().ok().map(|s| (s, lb))
            });
            let mut sound_written: u64 = 0;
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
                        // the sound starts with the picture too
                        if let Some((_, lb)) = sound.as_ref() {
                            if let Ok(mut b) = lb.buf.lock() {
                                b.clear();
                            }
                        }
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
                // the sound so far; silence fills the gaps (nothing playing sends nothing)
                if let Some((astream, lb)) = sound.as_ref() {
                    let rate = lb.rate as u64;
                    let mut pcm: Vec<i16> = lb.buf.lock().map(|mut b| std::mem::take(&mut *b)).unwrap_or_default();
                    let expected = (start.elapsed().as_secs_f64() * rate as f64) as u64;
                    let have = sound_written + pcm.len() as u64 / 2;
                    if have + rate / 10 < expected {
                        pcm.extend(std::iter::repeat(0).take(((expected - have) * 2) as usize));
                    }
                    let frames = pcm.len() as u64 / 2;
                    if frames > 0 {
                        let bytes = (frames * 4) as u32;
                        let mb = MFCreateMemoryBuffer(bytes)?;
                        let mut p: *mut u8 = std::ptr::null_mut();
                        mb.Lock(&mut p, None, None)?;
                        std::ptr::copy_nonoverlapping(pcm.as_ptr() as *const u8, p, bytes as usize);
                        mb.Unlock()?;
                        mb.SetCurrentLength(bytes)?;
                        let s = MFCreateSample()?;
                        s.AddBuffer(&mb)?;
                        s.SetSampleTime((sound_written * 10_000_000 / rate) as i64)?;
                        s.SetSampleDuration((frames * 10_000_000 / rate) as i64)?;
                        writer.WriteSample(*astream, &s)?;
                        sound_written += frames;
                    }
                }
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
