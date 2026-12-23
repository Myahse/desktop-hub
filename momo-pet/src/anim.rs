//! Momo's animations: folders of PNG frames made by the art pipeline (art/make_frames.py),
//! each with an anim.json. Frames are scaled once at load to Momo's on-screen size and kept
//! as premultiplied BGRA, ready to blend into the layered window.

use serde::Deserialize;
use std::path::{Path, PathBuf};

pub struct Frame {
    pub w: usize,
    pub h: usize,
    /// premultiplied BGRA, one u32 per pixel (0xAARRGGBB)
    pub px: Vec<u32>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Front,
    /// seen from the side, facing left in the pictures
    Side,
}

#[derive(Deserialize)]
struct Meta {
    fps: f32,
    #[serde(default)]
    looping: bool,
    /// where his feet are, in source pixels
    anchor: [f32; 2],
    #[serde(default)]
    view: View,
    /// walking speed that matches the steps, in source pixels per second
    #[serde(default)]
    speed: f32,
    /// a point to hold him by (top of the head), in source pixels
    #[serde(default)]
    grab: Option<[f32; 2]>,
    /// pixel art: scale by whole numbers, no smoothing
    #[serde(default)]
    pixel: bool,
}

pub struct Anim {
    pub name: String,
    pub fps: f32,
    pub looping: bool,
    pub view: View,
    pub anchor: (f32, f32),
    pub grab: (f32, f32),
    /// on-screen pixels per second
    pub speed: f32,
    pub pixel: bool,
    pub frames: Vec<Frame>,
}

impl Anim {
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 / self.fps
    }
    pub fn frame_at(&self, t: f32) -> &Frame {
        let n = self.frames.len();
        let i = (t * self.fps).max(0.0) as usize;
        let i = if self.looping { i % n } else { i.min(n - 1) };
        &self.frames[i]
    }
}

pub fn anims_dir() -> PathBuf {
    // next to the exe (installed), else the project's art folder (cargo run)
    if let Ok(exe) = std::env::current_exe() {
        let d = exe.with_file_name("anims");
        if d.is_dir() {
            return d;
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("art").join("anims")
}

fn frame_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "png"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Loads every animation. `height` is how tall Momo should stand on screen (pixels), measured
/// on "idle"; pixel-art animations round that to a whole-number zoom so pixels stay square.
/// Returns the animations and the zoom used. `dressed`: with his Christmas clothes on (the
/// pictures in each animation's "xmas" folder, made by art/pixel/xmas.py).
pub fn load_all(height: f32, dressed: bool) -> Result<(Vec<Anim>, f32), String> {
    let root = anims_dir();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
        .map_err(|e| format!("no animations in {}: {e}", root.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("anim.json").is_file())
        .collect();
    dirs.sort();

    // one scale for every animation, so Momo keeps his size: from the idle pose's height
    let idle = root.join("idle");
    let first = frame_files(&idle).into_iter().next().ok_or("the idle animation is missing")?;
    let img = image::open(&first).map_err(|e| e.to_string())?.to_rgba8();
    let src_h = img.height() as f32;
    let pixel = std::fs::read_to_string(idle.join("anim.json")).is_ok_and(|t| t.contains("\"pixel\": true"));
    let scale = if pixel { (height / src_h).round().max(1.0) } else { height / src_h };

    let mut out = Vec::new();
    for d in dirs {
        let meta: Meta = serde_json::from_str(&std::fs::read_to_string(d.join("anim.json")).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{}: {e}", d.display()))?;
        let mut frames = Vec::new();
        for f in frame_files(&d) {
            let mut img = image::open(&f).map_err(|e| format!("{}: {e}", f.display()))?.to_rgba8();
            if dressed {
                // (without them he just goes as he is)
                if let Some(c) = f.file_name().and_then(|n| image::open(d.join("xmas").join(n)).ok()) {
                    image::imageops::overlay(&mut img, &c.to_rgba8(), 0, 0);
                }
            }
            frames.push(prepare(img, scale, meta.pixel));
        }
        if frames.is_empty() {
            continue;
        }
        let grab = meta.grab.unwrap_or([meta.anchor[0], 0.0]);
        out.push(Anim {
            name: d.file_name().unwrap().to_string_lossy().into_owned(),
            fps: meta.fps,
            looping: meta.looping,
            view: meta.view,
            anchor: (meta.anchor[0] * scale, meta.anchor[1] * scale),
            grab: (grab[0] * scale, grab[1] * scale),
            speed: meta.speed * scale,
            pixel: meta.pixel,
            frames,
        });
    }
    Ok((out, scale))
}

fn prepare(mut img: image::RgbaImage, scale: f32, pixel: bool) -> Frame {
    // premultiply first so the resize does not drag dark fringes in from transparent pixels
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + 127) / 255) as u8;
        }
    }
    let w = ((img.width() as f32 * scale).round() as u32).max(1);
    let h = ((img.height() as f32 * scale).round() as u32).max(1);
    let filter = if pixel { image::imageops::FilterType::Nearest } else { image::imageops::FilterType::Lanczos3 };
    let img = image::imageops::resize(&img, w, h, filter);
    let px = img
        .pixels()
        .map(|p| {
            let a = p[3];
            let c = |v: u8| v.min(a) as u32; // Lanczos can ring past alpha
            (a as u32) << 24 | c(p[0]) << 16 | c(p[1]) << 8 | c(p[2])
        })
        .collect();
    Frame { w: w as usize, h: h as usize, px }
}
