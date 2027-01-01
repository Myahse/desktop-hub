//! `--live folder [pictures a second]`: a film of him moving by balance (live.rs). Only the mouse and
//! the balls thrown at him follow a script; what he does about them is his own.

use crate::acting::Actor;
use crate::draw::Canvas;
use crate::figure::{FEET, TOP};
use crate::live::{Ask, Live};
use std::path::Path;

const W: usize = 960;
const H: usize = 440;
const TALL: f32 = 230.0;
const GROUND: f32 = 396.0;

/// the mouse: when it is where (x, height)
const MOUSE: &[(f32, f32, f32)] = &[
    (0.0, 1.5, 3.6), (0.8, 2.6, 4.6), (1.5, -2.4, 4.4), (2.3, -2.6, 2.2), (2.9, 0.6, 1.4), (6.6, 4.6, 1.2), (7.3, 4.6, 1.2),
    (7.7, -6.4, 1.6), (9.3, -6.4, 1.4), (9.5, -3.2, 1.6), (12.0, -3.0, 1.4), (12.5, 0.3, 5.6), (13.1, 0.8, 5.9), (13.6, 0.1, 5.7), (14.8, 0.4, 5.6),
    (15.4, 5.0, 4.0), (27.6, 5.0, 4.0), (28.0, 6.4, 1.2), (40.0, 6.4, 1.2),
];
/// balls: when they hit, from which side, how hard
const BALLS: &[(f32, f32, f32)] = &[(16.6, 1.0, 0.55), (18.4, -1.0, 1.9), (22.0, 1.0, 3.2), (30.2, -1.0, 3.0)];
const END: f32 = 37.5;
/// `STROLL`: a film of his walk alone. There and back, called back halfway, a few steps, a run, and home
const STROLL: &[(f32, f32, f32)] = &[
    (0.0, 1.2, 2.6), (0.8, 1.6, 2.4), (1.4, 6.8, 1.6), (5.6, 6.8, 1.6), (6.2, -7.0, 1.6), (12.6, -7.0, 1.8), (13.2, 7.0, 1.6), (15.6, 7.0, 1.6), (16.0, -5.0, 1.6),
    (19.4, -5.0, 1.6), (19.8, -2.4, 1.5), (22.0, -2.4, 1.5), (22.4, 7.0, 1.6), (26.0, 7.0, 1.6), (26.6, 0.4, 1.6), (31.0, 0.4, 2.6), (40.0, 0.6, 2.8),
];

fn mouse(way: &[(f32, f32, f32)], t: f32) -> [f32; 2] {
    let i = way.iter().rposition(|m| m.0 <= t).unwrap_or(0).min(way.len() - 2);
    let (a, b) = (way[i], way[i + 1]);
    let q = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let q = q * q * (3.0 - 2.0 * q);
    [a.1 + (b.1 - a.1) * q, a.2 + (b.2 - a.2) * q]
}

fn dab(px: &mut [u8], x: f32, y: f32, c: [f32; 3], a: f32) {
    if x < 0.0 || y < 0.0 || x >= W as f32 || y >= H as f32 {
        return;
    }
    let i = (y as usize * W + x as usize) * 3;
    for k in 0..3 {
        px[i + k] = (px[i + k] as f32 * (1.0 - a) + c[k] * a) as u8;
    }
}

pub fn run(out: &Path, fps: usize) {
    let _ = std::fs::create_dir_all(out);
    let var = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (part, many) = (var("PART", 0), var("MANY", 1).max(1));
    let mut actor = Actor::new();
    let mut l = Live::new(0.0, 20_261);
    let unit = TALL / (TOP - FEET);
    l.floor = [-9.2, 9.2];
    let mut to: Option<f32> = None;
    let mut above = None;
    let (mut jumped, mut n) = (false, 0);
    let mut hits = [None::<[f32; 2]>; 4];
    let strolls = std::env::var("STROLL").is_ok();
    let (way, end) = if strolls { (STROLL, 32.0) } else { (MOUSE, END) };
    let balls = if strolls { &BALLS[..0] } else { BALLS };
    for f in 0..(end * 60.0) as usize {
        let t = f as f32 / 60.0;
        let mut m = mouse(way, t);
        // (for the jump it hangs right above him)
        if t > 12.0 && !strolls {
            let over = *above.get_or_insert(l.at[0]);
            m[0] += (over - 0.3) * ((t - 12.0) * 2.0).min(1.0) * ((15.4 - t) * 1.6).clamp(0.0, 1.0);
        }
        // he goes after the mouse when it is too far away to touch
        let off = m[0] - l.at[0];
        let resting = !strolls && (15.0..27.8).contains(&t);
        if !resting && m[1] < 3.0 && off.abs() > 1.6 {
            to = Some(m[0] - off.signum() * 0.7);
        } else if resting || m[1] > 3.0 {
            to = None;
        }
        if t > 13.0 && !jumped && !strolls {
            jumped = true;
            l.jump(1.25);
        }
        let look = (!resting || t < 15.8).then_some(m);
        for (i, b) in balls.iter().enumerate() {
            if t >= b.0 && hits[i].is_none() {
                hits[i] = Some([l.at[0] + b.1 * 0.95, 2.2]);
                l.push([-b.1 * b.2, 0.0], 1.0);
            }
        }
        // a ball coming is something to look at
        let ball = balls.iter().zip(&hits).find(|(b, h)| h.is_none() && b.0 - t < 0.35).map(|(b, _)| [l.at[0] + b.1 * 3.0, 2.4]);
        l.update(1.0 / 60.0, &Ask { to, run: if strolls { (22.0..26.0).contains(&t) } else { to.is_some_and(|x| (x - l.at[0]).abs() > 5.0) }, look: ball.or(look) });
        if std::env::var("SAY").is_ok() {
            if f % 12 == 0 {
                println!("{t:.1} mouse {:.1} to {to:.1?} at {:.2} v {:.2} yaw {:.2} down {}", m[0], l.at[0], l.v[0], l.facing(), l.is_down());
            }
            continue;
        }
        if f % (60 / fps) != 0 {
            continue;
        }
        // (several of them at once: each draws its share)
        n += 1;
        if (n - 1) % many != part {
            continue;
        }
        let mut c = Canvas::new(W, H);
        actor.balanced(&l, &mut c, (W as f32 * 0.5 + l.at[0] * unit, GROUND), TALL);
        let mut px: Vec<u8> = c.px.iter().enumerate().flat_map(|(i, p)| {
            let y = i / W;
            let bg = if y as f32 > GROUND + 2.0 { [44, 48, 62] } else { [112 + (y / 9) as u32, 124 + (y / 9) as u32, 158 + (y / 12) as u32] };
            let rest = 255 - (p >> 24);
            [16, 8, 0].iter().zip(bg).map(|(sh, bg)| ((p >> sh & 255) + bg * rest / 255).min(255) as u8).collect::<Vec<_>>()
        }).collect();
        let screen = |p: [f32; 2]| (W as f32 * 0.5 + p[0] * unit, GROUND - p[1] * unit);
        for (b, h) in balls.iter().zip(&hits) {
            let r = 9.0 + 5.0 * b.2;
            let p = match h {
                // flies in, bounces off
                None if b.0 - t < 0.9 => [l.at[0] + b.1 * (0.95 + (b.0 - t) * 11.0), 2.2 + 3.0 * (b.0 - t) - 3.0 * (b.0 - t).powi(2)],
                Some(p) if t - b.0 < 1.6 => {
                    let s = t - b.0;
                    [p[0] + b.1 * s * 3.4, (p[1] + 2.4 * s - 7.0 * s * s).max(r / unit)]
                }
                _ => continue,
            };
            let (x, y) = screen(p);
            for j in -(r as i32) - 1..=r as i32 + 1 {
                for i in -(r as i32) - 1..=r as i32 + 1 {
                    let d = (i as f32).hypot(j as f32);
                    let light = 1.0 - ((i as f32 + r * 0.35).hypot(j as f32 + r * 0.4) / (r * 1.7)).min(1.0) * 0.6;
                    dab(&mut px, x + i as f32, y + j as f32, [255.0 * light, 150.0 * light, 60.0 * light], (r - d + 0.5).clamp(0.0, 1.0));
                }
            }
        }
        let (x, y) = screen(m);
        for j in 0..22 {
            for i in 0..16 {
                let (a, b) = (i as f32, j as f32);
                let d = (a * 0.72 + 0.5).min(b - a * 1.02).min(17.5 - b + a * 0.42);
                if d > -1.2 {
                    let white = (d - 0.7).clamp(0.0, 1.0) * 255.0;
                    dab(&mut px, x + a, y + b, [white; 3], (d + 1.2).clamp(0.0, 1.0));
                }
            }
        }
        let _ = image::save_buffer(out.join(format!("{:04}.png", n - 1)), &px, W as u32, H as u32, image::ColorType::Rgb8);
    }
    println!("{n} pictures");
}

/// (live_tests.rs, desk) The whole of him on a made-up desktop, a floor and a window: his brain (pet.rs)
/// told where to go, picked up, thrown, the window pulled from under him.
#[cfg(test)]
pub fn desk(out: &Path) {
    use crate::pet::{Ground, Pet, Soul, Spot, World};
    let _ = std::fs::create_dir_all(out);
    let (w, h, height) = (1280usize, 560usize, 190.0f32);
    let tall = height * 0.86;
    let anims = crate::anim::all(tall);
    let mut p = Pet::new(&anims, height, 1.0, 300.0, 200.0, Soul { playful: 0.2, curious: 0.0, shy: 0.0, ..Default::default() });
    p.seed(5);
    let mut actor = Actor::new();
    let floor = Ground::floor(520.0, 0.0, w as f32);
    let (mut slide, mut was, mut n, mut above) = (0.0f32, (p.x, p.y), 0, 0);
    let (mut held, mut cursor) = (false, (1200.0f32, 60.0f32));
    let end = 44.0;
    for f in 0..(end * 60.0) as usize {
        let t = f as f32 / 60.0;
        let at = |s: f32| f == (s * 60.0) as usize;
        if (24.0..25.2).contains(&t) {
            slide += 1.6;
        }
        let win = Ground { y: 270.0, x0: 690.0 + slide, x1: 1090.0 + slide, id: 7, kind: Spot::Window, bottom: 470.0, wall_l: Some(690.0 + slide), wall_r: Some(1090.0 + slide) };
        if at(2.0) { p.command("walk_to", Some(560.0)); }
        if at(6.0) { p.command("walk_to", Some(140.0)); }
        if at(9.0) { p.errand_start(); }
        if at(10.5) { p.errand_go(7, 900.0); }
        if at(17.0) { p.errand_end(true); }
        if at(22.5) { p.command("wave", None); }
        if at(27.0) { p.errand_start(); p.errand_go(0, 420.0); }
        if at(32.0) { p.errand_end(true); }
        if at(35.0) { cursor = (p.x, p.y - 150.0); p.pick_up(&anims, cursor); held = true; }
        if held {
            let q = t - 35.0;
            cursor = if q < 1.0 { (cursor.0, cursor.1 - 2.0) } else { (cursor.0 + 26.0, cursor.1 - 4.0) };
            p.drag(&anims, cursor);
            if q > 1.2 { p.release(); held = false; cursor = (1200.0, 60.0); }
        }
        let world = World {
            floor, ledges: vec![win], caret: None, cursor, user_idle: 9.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        };
        p.update(&anims, &world, 1.0 / 60.0);
        let look = p.look(&anims, &world);
        let a = &anims[look.anim];
        let px = tall / (TOP - FEET);
        let v = ((look.at.0 - was.0) / px * 60.0, (was.1 - look.at.1) / px * 60.0);
        was = look.at;
        let v = if v.0.abs() > 160.0 || v.1.abs() > 160.0 { (0.0, 0.0) } else { v };
        actor.update(1.0 / 60.0, &crate::acting::Now {
            name: &a.name, t: look.t, secs: a.duration(), side: a.view == crate::anim::View::Side, facing: p.facing(), speed: v,
            pointer: (30.0, 9.0), rested: 9.0, landed: p.landed, wall: look.wall, edge: look.edge.map(|e| FEET + e / px), live: p.live(), ..Default::default()
        });
        if std::env::var("SAY").is_ok() {
            above += 1;
            if above % 15 == 0 { println!("{t:.2} {} at {:.0},{:.0} v {:.1} live {} {}", a.name, p.x, p.y, v.0, p.live().is_some(), p.status()); }
            continue;
        }
        let (part, many) = (std::env::var("PART").ok().and_then(|v| v.parse().ok()).unwrap_or(0), std::env::var("MANY").ok().and_then(|v| v.parse().ok()).unwrap_or(1));
        n += 1;
        if (n - 1) % many != part {
            continue;
        }
        let mut c = Canvas::new(w, h);
        actor.draw(&mut c, look.at, tall, p.is_held(), look.rot);
        let mut px: Vec<u8> = c.px.iter().enumerate().flat_map(|(i, q)| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let bg = if y > floor.y { [44, 48, 62] } else if x > win.x0 && x < win.x1 && y > win.y && y < win.bottom { if y < win.y + 24.0 { [70, 76, 98] } else { [226, 230, 238] } } else { [130, 142, 172] };
            let rest = 255 - (q >> 24);
            [16, 8, 0].iter().zip(bg).map(|(sh, bg)| ((q >> sh & 255) + bg * rest / 255).min(255) as u8).collect::<Vec<_>>()
        }).collect();
        for j in 0..9 { for i in 0..9 { let k = ((cursor.1 as i32 + j).clamp(0, h as i32 - 1) as usize * w + (cursor.0 as i32 + i).clamp(0, w as i32 - 1) as usize) * 3; px[k..k + 3].fill(255); } }
        let _ = image::save_buffer(out.join(format!("{:04}.png", n - 1)), &px, w as u32, h as u32, image::ColorType::Rgb8);
    }
}

/// What he says in the film.
#[cfg(test)]
pub const LINES: [&str; 4] = [
    "Hello! I'm Momo, and this is my new voice.",
    "It lives on your computer, and nobody else can hear me. Look, my mouth follows every word!",
    "Et je parle fran\u{e7}ais aussi, avec les mains.",
    "So, what are we doing today?",
];

/// (live_tests.rs, talk_film) He tells you something, close by: mouth, hands and face.
#[cfg(test)]
pub fn talk(out: &Path) {
    use crate::pet::{Ground, Pet, Soul, World};
    let _ = std::fs::create_dir_all(out);
    let var = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (part, many) = (var("PART", 0), var("MANY", 1));
    let (w, h, height, dt) = (var("WIDE", 640), var("HIGH", 520), var("TALL", 420) as f32, 1.0 / 60.0);
    let tall = height * 0.86;
    let anims = crate::anim::all(tall);
    let mut p = Pet::new(&anims, height, 1.0, w as f32 * 0.5, h as f32 - 41.0, Soul { playful: 0.0, curious: 0.0, shy: 0.0, cuddly: 0.0, ..Default::default() });
    p.seed(5);
    let mut actor = Actor::new();
    let floor = Ground::floor(h as f32 - 40.0, 0.0, w as f32);
    p.errand_start();
    // (with his real voice when it has been recorded: voice.rs, spoken)
    let sounds: Vec<Vec<(f32, i32)>> = (0..LINES.len()).map(|n| std::fs::read_to_string(out.join(format!("../spoken/line{n}.txt"))).unwrap_or_default().lines().filter_map(|l| l.split_once(' ').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).collect()).collect();
    // (or his own voice, that knows his mouth: natural.rs, natural_talk)
    let own: Vec<Vec<(f32, crate::mouth::Say)>> = (0..LINES.len()).map(|n| std::fs::read_to_string(out.join(format!("../spoken/line{n}.own"))).unwrap_or_default().lines().filter_map(|l| l.split_once(' ').and_then(|(a, b)| Some((a.parse().ok()?, crate::mouth::ALL[b.parse::<usize>().ok()?])))).collect()).collect();
    let mut at = 1.0;
    let lines: Vec<(f32, &str, f32)> = LINES.iter().zip(&sounds).zip(&own).map(|((l, s), o)| {
        let secs = o.last().map(|x| x.0).or(s.last().map(|x| x.0 + 0.1)).unwrap_or(crate::mouth::secs(l));
        let one = (at, *l, secs);
        at += secs + 1.5;
        one
    }).collect();
    if part == 0 {
        println!("LINES {}", lines.iter().map(|l| format!("{:.2}", l.0)).collect::<Vec<_>>().join(" "));
    }
    for f in 0..(at * 60.0) as usize {
        let t = f as f32 * dt;
        let now = lines.iter().rev().find(|l| t >= l.0).filter(|l| t - l.0 < l.2);
        p.say = now.map(|l| {
            let n = LINES.iter().position(|x| *x == l.1).unwrap();
            if let Some(x) = own[n].iter().rev().find(|x| x.0 <= t - l.0) {
                return x.1;
            }
            let s = &sounds[n];
            if s.is_empty() { crate::mouth::of_text(l.1, t - l.0) } else { crate::mouth::of_viseme(s.iter().rev().find(|x| x.0 <= t - l.0).map_or(0, |x| x.1)) }
        });
        if let Some(l) = lines.iter().find(|l| f == (l.0 * 60.0) as usize) {
            p.command("answer", Some(l.2 + 1.0));
        }
        let world = World {
            floor, ledges: vec![], caret: None, cursor: (9000.0, 60.0), user_idle: 9.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        };
        p.update(&anims, &world, dt);
        let look = p.look(&anims, &world);
        let a = &anims[look.anim];
        actor.update(dt, &crate::acting::Now { name: &a.name, t: look.t, secs: a.duration(), facing: p.facing(), pointer: (30.0, 9.0), rested: 9.0, talking: p.say, live: p.live(), ..Default::default() });
        if f % 2 != 0 || f / 2 % many != part {
            continue;
        }
        let mut c = Canvas::new(w, h);
        actor.draw(&mut c, look.at, tall, p.is_held(), look.rot);
        let px: Vec<u8> = c.px.iter().enumerate().flat_map(|(i, q)| {
            let bg = if (i / w) as f32 > floor.y { [44, 48, 62] } else { [130, 142, 172] };
            let rest = 255 - (q >> 24);
            [16, 8, 0].iter().zip(bg).map(|(sh, bg)| ((q >> sh & 255) + bg * rest / 255).min(255) as u8).collect::<Vec<_>>()
        }).collect();
        let _ = image::save_buffer(out.join(format!("{:05}.png", f / 2)), &px, w as u32, h as u32, image::ColorType::Rgb8);
    }
}

/// (live_tests.rs, hands_film) What he does with his hands, one after the other, on the same made-up desktop.
#[cfg(test)]
pub fn hands(out: &Path) {
    use crate::pet::{Ground, Pet, Soul, Spot, World};
    let _ = std::fs::create_dir_all(out);
    let var = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (part, many) = (var("PART", 0), var("MANY", 1));
    let (w, h, height, dt) = (1280usize, 560usize, 190.0f32, 1.0 / 60.0);
    let tall = height * 0.86;
    let anims = crate::anim::all(tall);
    let mut p = Pet::new(&anims, height, 1.0, 330.0, 519.0, Soul { playful: 0.0, curious: 0.0, shy: 0.0, cuddly: 0.0, ..Default::default() });
    p.seed(5);
    let mut actor = Actor::new();
    let floor = Ground::floor(520.0, 0.0, w as f32);
    let win = Ground { y: 290.0, x0: 690.0, x1: 1090.0, id: 7, kind: Spot::Window, bottom: 470.0, wall_l: Some(690.0), wall_r: Some(1090.0) };
    let mut was = (p.x, p.y);
    let mut cursor = (1200.0f32, 60.0f32);
    p.errand_start();
    for f in 0..60 * 53usize {
        let t = f as f32 * dt;
        let at = |s: f32| f == (s * 60.0) as usize;
        if at(2.0) { p.game_steps(&[("wave", 0.0)]); }
        if at(5.6) { p.game_steps(&[("dance", 16.5)]); }
        if at(22.5) { p.game_steps(&[("cheer", 0.0)]); }
        if at(24.5) { p.game_steps(&[("knock", 0.0)]); }
        if at(27.5) { p.carries = true; p.errand_go(0, 480.0); }
        if at(31.0) { p.carries = false; p.game_steps(&[("throw", 0.0), ("catch", 1.0)]); }
        let world = World {
            floor, ledges: vec![win], caret: None, cursor, user_idle: 9.0, night: false, music: 1.0, beat: f % 29 == 0, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        };
        if at(33.5) { assert!(p.shove(&world)); }
        if at(39.0) { assert!(p.game_climb(&win, 0.0, &world)); }
        if at(43.5) { p.errand_go(0, 400.0); }
        if at(47.0) { cursor = (p.x + 40.0, p.y - 270.0); p.hang_on(cursor.0, cursor.1); }
        if t > 49.0 && t < 50.5 { cursor.0 += 3.0; }
        p.update(&anims, &world, dt);
        let look = p.look(&anims, &world);
        let a = &anims[look.anim];
        let px = tall / (TOP - FEET);
        let v = ((look.at.0 - was.0) / px / dt, (was.1 - look.at.1) / px / dt);
        was = look.at;
        let v = if v.0.abs() > 160.0 || v.1.abs() > 160.0 { (0.0, 0.0) } else { v };
        actor.update(dt, &crate::acting::Now {
            name: &a.name, t: look.t, secs: a.duration(), side: a.view == crate::anim::View::Side, facing: p.facing(), speed: v,
            pointer: (30.0, 9.0), rested: 9.0, landed: p.landed, wall: look.wall, edge: look.edge.map(|e| FEET + e / px), live: p.live(), ..Default::default()
        });
        if f % 2 != 0 || f / 2 % many != part {
            continue;
        }
        let mut c = Canvas::new(w, h);
        actor.draw(&mut c, look.at, tall, p.is_held(), look.rot);
        let mut px: Vec<u8> = c.px.iter().enumerate().flat_map(|(i, q)| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let bg = if y > floor.y { [44, 48, 62] } else if x > win.x0 && x < win.x1 && y > win.y && y < win.bottom { if y < win.y + 24.0 { [70, 76, 98] } else { [226, 230, 238] } } else { [130, 142, 172] };
            let rest = 255 - (q >> 24);
            [16, 8, 0].iter().zip(bg).map(|(sh, bg)| ((q >> sh & 255) + bg * rest / 255).min(255) as u8).collect::<Vec<_>>()
        }).collect();
        for j in 0..14i32 { for i in 0..=j * 2 / 3 { let k = ((cursor.1 as i32 + j).clamp(0, h as i32 - 1) as usize * w + (cursor.0 as i32 + i).clamp(0, w as i32 - 1) as usize) * 3; px[k..k + 3].fill(255); } }
        let _ = image::save_buffer(out.join(format!("{:05}.png", f / 2)), &px, w as u32, h as u32, image::ColorType::Rgb8);
    }
}

/// (live_tests.rs, feel_film) Fond of you, cross, banging his head, and in your hand.
#[cfg(test)]
pub fn feel(out: &Path) {
    use crate::pet::{Ground, Pet, Soul, World};
    let _ = std::fs::create_dir_all(out);
    let var = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (part, many) = (var("PART", 0), var("MANY", 1));
    let (w, h, height, dt) = (1280usize, 560usize, 190.0f32, 1.0 / 60.0);
    let tall = height * 0.86;
    let anims = crate::anim::all(tall);
    let mut p = Pet::new(&anims, height, 1.0, 330.0, 519.0, Soul { playful: 0.0, curious: 0.0, shy: 0.0, cuddly: 0.0, ..Default::default() });
    p.seed(5);
    let mut actor = Actor::new();
    let floor = Ground::floor(520.0, 0.0, w as f32);
    let mut was = (p.x, p.y);
    let mut cursor = (1200.0f32, 60.0f32);
    p.errand_start();
    for f in 0..60 * 52usize {
        let t = f as f32 * dt;
        let at = |s: f32| f == (s * 60.0) as usize;
        if at(1.0) { p.game_steps(&[("love", 0.0)]); }
        if at(8.0) { p.game_steps(&[("angry", 0.0)]); }
        if at(16.5) { p.game_steps(&[("headbang", 0.0)]); }
        if at(25.5) { p.game_steps(&[("love", 0.0)]); }
        // the hand: takes him up, waits, to and fro, waits long, and throws him gently
        if at(33.0) { cursor = (p.x, p.y - tall); p.pick_up(&anims, cursor); }
        if (33.0..48.0).contains(&t) {
            let q = t - 33.0;
            let s = |a: f32, b: f32| { let x = ((q - a) / (b - a)).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
            cursor = (330.0 + 520.0 * s(2.6, 3.4) - 420.0 * s(4.2, 4.9) + 300.0 * s(5.4, 6.2) - 160.0 * s(13.9, 14.9), 519.0 - tall - 170.0 * s(0.0, 0.8) + 60.0 * s(6.4, 6.7) - 60.0 * s(6.7, 7.0));
            p.drag(&anims, cursor);
        }
        if at(48.0) { p.release(); cursor = (1200.0, 60.0); }
        let world = World {
            floor, ledges: vec![], caret: None, cursor, user_idle: 9.0, night: false, music: 1.0, beat: f % 29 == 0, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        };
        p.update(&anims, &world, dt);
        let look = p.look(&anims, &world);
        let a = &anims[look.anim];
        let px = tall / (TOP - FEET);
        let v = ((look.at.0 - was.0) / px / dt, (was.1 - look.at.1) / px / dt);
        was = look.at;
        let v = if v.0.abs() > 160.0 || v.1.abs() > 160.0 { (0.0, 0.0) } else { v };
        actor.update(dt, &crate::acting::Now {
            name: &a.name, t: look.t, secs: a.duration(), side: a.view == crate::anim::View::Side, facing: p.facing(), speed: v,
            pointer: (30.0, 9.0), rested: 9.0, landed: p.landed, wall: look.wall, edge: look.edge.map(|e| FEET + e / px), live: p.live(), ..Default::default()
        });
        if f % 2 != 0 || f / 2 % many != part {
            continue;
        }
        let mut c = Canvas::new(w, h);
        actor.draw(&mut c, look.at, tall, p.is_held(), look.rot);
        let mut px: Vec<u8> = c.px.iter().enumerate().flat_map(|(i, q)| {
            let y = (i / w) as f32;
            let bg = if y > floor.y { [44, 48, 62] } else { [130, 142, 172] };
            let rest = 255 - (q >> 24);
            [16, 8, 0].iter().zip(bg).map(|(sh, bg)| ((q >> sh & 255) + bg * rest / 255).min(255) as u8).collect::<Vec<_>>()
        }).collect();
        for j in 0..14i32 { for i in 0..=j * 2 / 3 { let k = ((cursor.1 as i32 + j).clamp(0, h as i32 - 1) as usize * w + (cursor.0 as i32 + i).clamp(0, w as i32 - 1) as usize) * 3; px[k..k + 3].fill(255); } }
        let _ = image::save_buffer(out.join(format!("{:05}.png", f / 2)), &px, w as u32, h as u32, image::ColorType::Rgb8);
    }
}

/// (live_tests.rs, does_film) He draws and writes, looks round an edge, looks closely, surfs, and asks you
/// something: `PART` is the scene.
#[cfg(test)]
pub fn does(out: &Path) {
    use crate::pen::{self, Sketch};
    use crate::pet::{Ground, Pet, Soul, World};
    let _ = std::fs::create_dir_all(out);
    let scene = std::env::var("PART").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let (w, h, height, dt) = (1280usize, 560usize, 260.0f32, 1.0 / 60.0);
    let tall = height * 0.86;
    let px = tall / (TOP - FEET);
    let anims = crate::anim::all(tall);
    let floor = Ground::floor(520.0, 0.0, w as f32);
    let win = [470.0f32, 130.0, 960.0, 519.0];
    // (what is behind: a desktop, and a window with something in it)
    let back = |x: f32, y: f32| -> [f32; 3] { if y > floor.y { [44.0, 48.0, 62.0] } else { [122.0 + y * 0.03, 136.0 + y * 0.03, 170.0] } };
    let front = |x: f32, y: f32| -> Option<[f32; 3]> {
        if x < win[0] || x > win[2] || y < win[1] || y > win[3] {
            return None;
        }
        let (u, v) = (x - win[0], y - win[1]);
        let bar = |a: f32, b: f32, c: f32, d: f32| u > a && u < b && v > c && v < d;
        Some(if v < 30.0 { [70.0, 76.0, 98.0] }
            else if bar(24.0, 200.0, 50.0, 200.0) { if (u - 150.0).hypot(v - 92.0) < 20.0 { [250.0, 205.0, 90.0] } else if v > 150.0 + 24.0 * ((u - 24.0) * 0.045).sin() { [84.0, 150.0, 110.0] } else { [140.0, 190.0, 230.0] } }
            else if (52.0..360.0).contains(&v) && u > 224.0 && u < 250.0 + 200.0 * (1.0 - 0.35 * ((v / 22.0).floor() * 2.3).sin().abs()) && v % 22.0 < 7.0 { [120.0, 126.0, 142.0] }
            else if bar(24.0, 200.0, 230.0, 262.0) { [240.0, 134.0, 78.0] }
            else { [236.0, 239.0, 245.0] })
    };
    let (x, secs) = [(520.0f32, 22.0f32), (win[2] - 74.0, 8.0), (win[2] + 60.0, 9.8), (-100.0, 11.0), (560.0, 21.6)][scene];
    let mut p = Pet::new(&anims, height, 1.0, x.max(60.0), 519.0, Soul { playful: 0.0, curious: 0.0, shy: 0.0, cuddly: 0.0, ..Default::default() });
    p.seed(5 + scene as u64);
    let mut actor = Actor::new();
    p.errand_start();
    let mut was = (p.x, p.y);
    let base = p.x;
    let unit = |q: [f32; 2]| (base + q[0] * px, 519.0 - q[1] * px);
    let mut lines = vec![];
    if scene == 0 {
        lines = pen::thing("cat", [-3.3, 0.36], 2.05);
    }
    if scene == 4 {
        lines = pen::line("Play?", [-3.1, 1.75], 0.85);
    }
    let mut sketch = Sketch::new(lines);
    let (mut finished, mut rides, mut alt) = (None::<f32>, 0.0f32, 0.0f32);
    for f in 0..(secs * 60.0) as usize {
        let t = f as f32 * dt;
        let at = |s: f32| f == (s * 60.0) as usize;
        let start = [0.6, 0.6, 0.6, 0.2, 3.6][scene];
        let drawing = matches!(scene, 0 | 4) && t > start;
        match scene {
            0 | 4 => {
                if scene == 4 && at(0.5) { p.game_steps(&[("knock", 0.0)]); }
                if at(start) { p.game_steps(&[("draw", 60.0)]); }
                if drawing {
                    if let Some(a) = sketch.wants() {
                        let a = unit(a);
                        p.hand_to(a.0, a.1);
                    } else if finished.is_none() {
                        finished = Some(t);
                    }
                }
                if finished.is_some_and(|q| t > q + 3.0 && t < q + 3.0 + dt * 1.5) { p.game_steps(if scene == 0 { &[("cheer", 0.0)] } else { &[("attend", 2.0), ("knock", 1.3), ("attend", 9.0)] }); }
            }
            1 => {
                if at(start) { p.game_steps(&[("peek", 0.0)]); }
                p.hand_to(win[2], 400.0);
            }
            2 => {
                if at(start) { p.game_steps(&[("inspect", 8.5)]); }
                let q = (t - start).max(0.0);
                // (from place to place, as eyes go: there at once, and a look)
                let spots = [(-40.0, 340.0), (-66.0, 388.0), (-34.0, 420.0), (-70.0, 322.0), (-58.0, 372.0)];
                let k = ((q - 0.4).max(0.0) / 0.88) as usize;
                let s = spots[k.min(if q < 6.3 { 3 } else { 4 })];
                p.hand_to(win[2] + s.0, s.1);
            }
            _ => {
                if at(start) { p.game_steps(&[("surf", 60.0)]); }
                rides = t;
                alt += (p.live().map_or(0.0, |l| l.tip()) * 330.0 - alt * 0.45) * dt;
            }
        }
        let world = World {
            floor, ledges: vec![], caret: None, cursor: (1240.0, 60.0), user_idle: 9.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        };
        p.update(&anims, &world, dt);
        let look = p.look(&anims, &world);
        let a = &anims[look.anim];
        let v = ((look.at.0 - was.0) / px / dt, (was.1 - look.at.1) / px / dt);
        was = look.at;
        actor.update(dt, &crate::acting::Now {
            name: &a.name, t: look.t, secs: a.duration(), side: a.view == crate::anim::View::Side, facing: p.facing(), speed: v,
            pointer: (30.0, 9.0), rested: 9.0, landed: p.landed, wall: look.wall, edge: look.edge.map(|e| FEET + e / px), live: p.live(), ..Default::default()
        });
        let paw = actor.paws().map(|q| (p.x + q[0] * px, p.y - q[1] * px));
        let (tool, held) = p.live().map_or(([0.0; 2], 0.0), |l| l.tool());
        let pen_at = (paw[0].0 + tool[0] * px, paw[0].1 - tool[1] * px);
        if drawing {
            sketch.go([(pen_at.0 - base) / px, (519.0 - pen_at.1) / px], 2.1, dt);
        }
        if f % 2 != 0 {
            continue;
        }
        let mut c = Canvas::new(w, h);
        let orange = [240.0, 134.0, 78.0];
        let mut at = look.at;
        if scene == 3 {
            // the board: a little window of a browser, that floats in and out again
            let q = rides / secs;
            let r = p.live().map_or(0.0, |l| l.tip());
            // (nose up, and it climbs)
            at = (-150.0 + 1600.0 * (q - 0.07 * (q * 9.0).sin() / 1.4), 420.0 - alt);
            let (cs, sn) = (r.cos(), -r.sin());
            let b = |x: f32, y: f32| (at.0 + x * cs - y * sn, at.1 + x * sn + y * cs);
            pen::ink(&mut c, &[b(-92.0, 13.0), b(92.0, 13.0)], 13.0, [246.0, 247.0, 250.0], 1.0);
            pen::ink(&mut c, &[b(-95.0, 5.0), b(95.0, 5.0)], 4.5, orange, 1.0);
            pen::ink(&mut c, &[b(-60.0, 16.0), b(58.0, 16.0)], 4.0, [206.0, 211.0, 222.0], 1.0);
            for (i, k) in [(0, [235.0, 95.0, 85.0]), (1, [245.0, 190.0, 80.0]), (2, [95.0, 190.0, 115.0])] {
                pen::ink(&mut c, &[b(-92.0 + 9.0 * i as f32, 16.0)], 2.8, k, 1.0);
            }
            for i in 0..3 {
                let z = (rides * 1.7 + i as f32 * 0.37).fract();
                let (a, e) = (b(-112.0 - 70.0 * z, 2.0 + 11.0 * i as f32), b(-128.0 - 100.0 * z, 2.0 + 11.0 * i as f32));
                pen::ink(&mut c, &[a, e], 1.8, [255.0; 3], 0.8 * (1.0 - z));
            }
        }
        actor.draw(&mut c, at, tall, p.is_held(), look.rot);
        if drawing && held > 0.05 {
            // (a pencil as long as his arm: from its tip through his paw, and out behind)
            let d = (paw[0].0 - pen_at.0, paw[0].1 - pen_at.1);
            let b = |k: f32| (paw[0].0 + d.0 * (k - 1.0) * held, paw[0].1 + d.1 * (k - 1.0) * held);
            pen::ink(&mut c, &[pen_at, b(0.24)], 2.2, [60.0, 64.0, 84.0], 1.0);
            pen::ink(&mut c, &[b(0.14), b(0.26)], 3.6, [250.0, 222.0, 184.0], 1.0);
            pen::ink(&mut c, &[b(0.28), b(1.42)], 5.4, orange, 1.0);
            pen::ink(&mut c, &[b(0.30), b(1.40)], 1.5, [255.0, 176.0, 120.0], 1.0);
            pen::ink(&mut c, &[b(1.47), b(1.56)], 5.4, [240.0, 170.0, 190.0], 1.0);
        }
        // what he draws is on the glass: before him, and before his pen
        if let Some(gone) = Some(finished.map_or(1.0, |q| 1.0 - ((t - q - if scene == 4 { 7.6 } else { 5.0 }) / 0.8).clamp(0.0, 1.0))).filter(|g| *g > 0.0 && scene != 3) {
            for l in &sketch.ink {
                let l: Vec<_> = l.iter().map(|q| unit(*q)).collect();
                pen::ink(&mut c, &l, 5.2, [255.0; 3], gone * 0.95);
            }
            for l in &sketch.ink {
                let l: Vec<_> = l.iter().map(|q| unit(*q)).collect();
                pen::ink(&mut c, &l, 2.9, orange, gone);
            }
        }
        let lens = (scene == 2 && held > 0.05).then(|| { (paw[0].0 + tool[0] * px, paw[0].1 - tool[1] * px) });
        let shown = |x: f32, y: f32| front(x, y).filter(|_| scene == 1 || scene == 2).unwrap_or(back(x, y));
        let mut rgb: Vec<u8> = Vec::with_capacity(w * h * 3);
        for (i, q) in c.px.iter().enumerate() {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            // (behind the window he is not seen)
            // (but for the paw that holds its edge)
            let hides = scene == 1 && x < win[2] && y > win[1] && (t < start + 0.2 || paw.iter().all(|q| q.0 < win[2] - 12.0 || (x - q.0).hypot(y - q.1) > 15.0));
            let mut bg = shown(x, y);
            let rest = (255 - (q >> 24)) as f32 / 255.0;
            if !hides {
                bg = [0, 1, 2].map(|k| ((q >> (16 - 8 * k)) & 255) as f32 + bg[k] * rest);
            }
            rgb.extend(bg.map(|v| v.clamp(0.0, 255.0) as u8));
        }
        // (the lens has a handle, to his paw)
        if let Some(l) = lens {
            let mut c2 = Canvas::new(w, h);
            let was = rgb.clone();
            let r = 30.0 * held;
            for y in ((l.1 - r - 4.0).max(0.0) as usize)..((l.1 + r + 4.0).min(h as f32) as usize) {
                for x in ((l.0 - r - 4.0).max(0.0) as usize)..((l.0 + r + 4.0).min(w as f32) as usize) {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let d = (fx - l.0).hypot(fy - l.1);
                    let (sx, sy) = ((l.0 + (fx - l.0) / 1.9).clamp(0.0, w as f32 - 1.0) as usize, (l.1 + (fy - l.1) / 1.9).clamp(0.0, h as f32 - 1.0) as usize);
                    let rim = (3.4 - (d - r).abs()).clamp(0.0, 1.0);
                    for k in 0..3 {
                        let q = &mut rgb[(y * w + x) * 3 + k];
                        let v = if d < r { was[(sy * w + sx) * 3 + k] as f32 * 0.93 + 16.0 } else { *q as f32 };
                        *q = (v * (1.0 - rim) + orange[k] * rim) as u8;
                    }
                }
            }
            let (ex, ey) = ((paw[0].0 - l.0), (paw[0].1 - l.1));
            let far = ex.hypot(ey).max(1.0);
            pen::ink(&mut c2, &[(l.0 + ex / far * (r + 3.0), l.1 + ey / far * (r + 3.0)), (l.0 + ex * 1.12, l.1 + ey * 1.12)], 4.0, [60.0, 64.0, 84.0], 1.0);
            for (i, q) in c2.px.iter().enumerate().filter(|(_, q)| **q != 0) {
                let rest = (255 - (q >> 24)) as f32 / 255.0;
                for k in 0..3 { rgb[i * 3 + k] = (((q >> (16 - 8 * k)) & 255) as f32 + rgb[i * 3 + k] as f32 * rest) as u8; }
            }
        }
        let _ = image::save_buffer(out.join(format!("{scene}{:04}.png", f / 2)), &rgb, w as u32, h as u32, image::ColorType::Rgb8);
    }
}

/// How he goes, by how he feels (`PART` 0 to 5), and what he does when he stands about (6).
pub fn gaits(out: &Path) {
    use crate::live::Mood;
    let _ = std::fs::create_dir_all(out);
    let part = std::env::var("PART").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let (w, h, ground, unit) = (1280usize, 560usize, 486.0f32, TALL / (TOP - FEET));
    let mut actor = Actor::new();
    let stands = part == 6;
    let mut l = Live::new(if stands { 0.0 } else { -8.2 }, 31 + part as u32);
    l.feeling([Mood::Plain, Mood::Happy, Mood::Proud, Mood::Easy, Mood::Tired, Mood::Sneaky, Mood::Plain][part]);
    l.idles(stands);
    let (mut there, mut way) = (0.0, 3.0);
    let mut f = 0;
    loop {
        let t = f as f32 / 60.0;
        if stands && t > 30.0 || !stands && (l.at[0] > 12.8 || t > 14.0) {
            break;
        }
        // (across, a stop in the middle, and on)
        if !stands && way < 5.0 && (l.at[0] - way).abs() < 0.6 && l.v[0].abs() < 0.2 {
            there += 1.0 / 60.0;
            if there > 1.3 {
                way = 20.0;
            }
        }
        l.update(1.0 / 60.0, &Ask { to: (!stands).then_some(way), run: false, look: None });
        if f % 2 == 0 {
            let mut c = Canvas::new(w, h);
            actor.balanced(&l, &mut c, (w as f32 * 0.5 + l.at[0] * unit, ground), TALL);
            let px: Vec<u8> = c.px.iter().enumerate().flat_map(|(i, p)| {
                let y = i / w;
                let bg = if y as f32 > ground + 2.0 { [44, 48, 62] } else { [112 + (y / 9) as u32, 124 + (y / 9) as u32, 158 + (y / 12) as u32] };
                let rest = 255 - (p >> 24);
                [16, 8, 0].iter().zip(bg).map(|(sh, bg)| ((p >> sh & 255) + bg * rest / 255).min(255) as u8).collect::<Vec<_>>()
            }).collect();
            let _ = image::save_buffer(out.join(format!("{part}{:04}.png", f / 2)), &px, w as u32, h as u32, image::ColorType::Rgb8);
        }
        f += 1;
    }
}
