use super::*;
use crate::pet::{Ground, Spot};

pub fn world(t: f32) -> World {
    let g = |y: f32, x0: f32, x1: f32, id| Ground { y, x0, x1, id, kind: Spot::Window, bottom: y + 260.0, wall_l: Some(x0), wall_r: Some(x1) };
    World {
        floor: Ground::floor(1000.0, 0.0, 1900.0), ledges: vec![g(720.0, 500.0, 1000.0, 5), g(560.0, 1250.0, 1750.0, 6)], caret: None, cursor: (950.0, 200.0), user_idle: 5.0, night: false, music: 0.0, beat: false,
        music_at: None, video: false, typing: 0.0, typing_in: None, sent: false, message: None, fg: Some(5), fg_changed: (t % 97.0) < 0.01, page_changed: false, music_app: None, perch_new: false, perching: false,
    }
}

const MOOD: Mood = Mood { may: true, calm: true, learning: false, fr: false };

fn two(anims: &[Anim], n: u64) -> (Pet, Pet, Duo) {
    let mut a = Pet::new(anims, 150.0, 1.0, 400.0 + 90.0 * n as f32, 990.0, Soul { opens_folders: false, ..Soul::roll(n * 31 + 5) });
    let mut b = Pet::new(anims, 150.0, 1.0, 1500.0 - 60.0 * n as f32, 990.0, Home::default().soul);
    a.seed(n * 2 + 1);
    b.seed(n * 2 + 2);
    b.scale = 0.8;
    (a, b, Duo::new(n as u32 * 7919 + 11))
}

/// Every move they are told to do is there.
#[test]
fn knows_every_move() {
    let anims = crate::anim::all(130.0);
    for n in ["wave", "giggle", "bow", "happy", "spin", "dance", "twist", "robot", "cheer", "sit_down", "read", "stand_up", "think", "guitar", "bop", "clap", "point", "nod", "surprised", "count", "seek", "cry", "pat", "give", "carry", "catch", "throw", "embrace", "shrug", "laugh", "type", "idle"] {
        assert!(anims.iter().any(|a| a.name == n), "{n}");
    }
}

/// Each thing they do together, from many places: it begins, it ends, and both are free again.
#[test]
fn whatever_they_do_it_ends() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    for what in [What::Hello, What::Dance, What::Read, What::Guitar, What::Tell, What::Tag, What::Hide, What::Pat, What::Hug, What::Ride, What::Up, What::Ball, What::Icon] {
        let (mut done, mut caught, mut found, mut most, mut longest, mut won, mut hearts) = (0, 0, 0, 0.0f32, 0.0f32, 0, 0);
        for n in 0..8 {
            let (mut a, mut b, mut d) = two(&anims, n);
            let (mut began, mut acted, mut on) = (false, false, 0.0f32);
            d.play.spare = Some(play::Icon { id: "x".into(), at: (120.0, 90.0), half: 38.0 });
            d.ask(Some(what));
            for i in 0..60 * 230 {
                let w = world(i as f32 * dt);
                let (xa, xb) = (a.x, b.x);
                a.update(&anims, &w, dt);
                b.update(&anims, &w, dt);
                for s in d.tick(&mut a, &mut b, &w, 150.0, &MOOD, dt) {
                    match s {
                        Shows::Sign(_, t, _) if t.contains("Got you") => caught += 1,
                        Shows::Sign(_, t, _) if t.contains("Found you") => found += 1,
                        Shows::Won(_) => won += 1,
                        Shows::Hearts(_) => hearts += 1,
                        _ => {}
                    }
                }
                assert!(a.x.is_finite() && b.x.is_finite());
                if a.on_ground() && b.on_ground() {
                    most = most.max((a.x - xa).abs()).max((b.x - xb).abs());
                }
                if std::env::var_os("SAY").is_some() && what == What::Hide && n < 3 && i % 40 == 0 && d.on() {
                    println!("{:.1} {:?} breath {:.1} | {:.0} {} | {:.0} {}", i as f32 * dt, d.stage, d.breath, a.x, a.status().split(" on=").next().unwrap(), b.x, b.status().split(" on=").next().unwrap());
                }
                began |= d.on();
                acted |= !matches!(d.stage, Stage::Apart | Stage::Meet(_));
                on += if d.on() { dt } else { 0.0 };
                if d.last != what && began {
                    panic!("{what:?} {n}: not possible");
                }
                if began && !d.on() {
                    break;
                }
            }
            longest = longest.max(on);
            assert!(began && !d.on(), "{what:?} {n}: {:?}", d.stage);
            done += i32::from(acted);
            for i in 0..240 {
                let w = world(i as f32 * dt);
                a.update(&anims, &w, dt);
                b.update(&anims, &w, dt);
            }
            assert!(!a.hidden() && !b.hidden(), "{what:?} {n}: still hiding");
            assert!(!a.carries && !b.carries && !b.rides() && !b.climbs() && d.play.prop.is_none(), "{what:?} {n}: not given back");
            let l = &d.play.lifts;
            assert!(l.len() % 2 == 0 && l.iter().skip(1).step_by(2).all(|l| !l.1), "{what:?} {n}: icon {l:?}");
        }
        println!("{what:?}: {done} of 8 came about, at most {longest:.0} s; caught {caught}, found {found}, won {won}, hearts {hearts}; {most:.1} px at most in one step");
        assert!(done >= 7);
        assert!(what != What::Tag || caught >= 12);
        assert!(what != What::Hide || found >= 4 && won >= 7);
    }
}

/// An hour of the two of them, disturbed now and then: they do things together, never stay in one
/// another, and Momo is there at once when he is wanted.
#[test]
fn an_hour_of_two() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    let (mut kinds, mut times, mut inside, mut idle) = (std::collections::BTreeMap::<String, u32>::new(), 0, 0.0f32, 0.0f32);
    for n in 0..3 {
        let (mut a, mut b, mut d) = two(&anims, n + 20);
        let mut on = false;
        for i in 0..60 * 1200u32 {
            let t = i as f32 * dt;
            let w = world(t);
            a.update(&anims, &w, dt);
            b.update(&anims, &w, dt);
            // (you want something of Momo for five seconds, every five minutes)
            let called = t % 300.0 > 290.0 && t % 300.0 < 295.0;
            if called && t % 300.0 < 290.02 {
                a.errand_start();
            }
            d.tick(&mut a, &mut b, &w, 150.0, &Mood { may: !called, ..MOOD }, dt);
            assert!(!called || !d.on());
            if called && t % 300.0 > 294.98 {
                a.errand_end(true);
            }
            if d.on() && !on {
                times += 1;
                *kinds.entry(format!("{:?}", d.last)).or_default() += 1;
            }
            on = d.on();
            if !on && a.idle() && b.idle() {
                idle += dt;
                inside += if (a.x - b.x).hypot(a.y - b.y) < 40.0 { dt } else { 0.0 };
            }
        }
    }
    println!("{times} things together {kinds:?}; {inside:.1} s of {idle:.0} in one another");
    assert!(times > 12 && kinds.len() >= 4 && inside < 20.0);
}

#[test]
fn hears_about_his_friend() {
    for (s, w) in [("Bring your friend!", Want::Here(true)), ("send Kiko home", Want::Here(false)), ("call your friend Pixel", Want::Name("Pixel".into()))] {
        assert!(asked(s, false).is_some(), "{s}");
        assert!(WANT.lock().unwrap().contains(&w), "{s}");
        NAME.lock().unwrap().clear();
    }
    assert!(asked("joue à chat", true).is_some_and(|t| t.contains("Chat")));
    for s in ["call my friend Sam", "send a message to my friend", "play music", "play zuma", "what is a friend", "hide and seek", "my friend is called Anna", "open tag heuer"] {
        assert!(asked(s, false).is_none(), "{s}");
    }
}

/// (DUO=dir) A film of the two on a made-up desktop: `PART` of `MANY`, thirty pictures a second.
#[test]
#[ignore]
fn film() {
    let Ok(out) = std::env::var("DUO") else { return };
    let num = |k: &str, d: usize| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (part, many) = (num("PART", 0), num("MANY", 1));
    let _ = std::fs::create_dir_all(&out);
    let (w, h, height, dt) = (1280usize, 560usize, 170.0f32, 1.0 / 60.0);
    let tall = height * 0.86;
    let anims = crate::anim::all(tall);
    let mut a = Pet::new(&anims, height, 1.0, 250.0, 200.0, Soul { opens_folders: false, ..Default::default() });
    let mut b = Pet::new(&anims, height, 1.0, 1000.0, 120.0, Home::default().soul);
    (a.seed(5), b.seed(9));
    let look = Home::default().soul.outfit;
    b.scale = look.scale();
    let mut d = Duo::new(4242);
    d.next = 9999.0;
    let mut who = [(Actor::new(), Fx::new(2.0), 1.0f32, (0.0f32, 0.0f32)), (Actor::new(), Fx::new(2.0), look.scale(), (0.0, 0.0))];
    who[1].0.wear(look);
    let all = [What::Hello, What::Hide, What::Tag, What::Tell, What::Dance, What::Pat, What::Hug, What::Ride, What::Up, What::Ball, What::Icon, What::Help];
    // (LIST=help,ride: only these)
    let list: Vec<What> = std::env::var("LIST").map_or(all.to_vec(), |l| l.split(',').filter_map(|n| all.iter().find(|w| format!("{w:?}").to_lowercase() == n).copied()).collect());
    let home = play::Icon { id: "x".into(), at: (110.0, 120.0), half: 31.0 };
    let mut taken = false;
    let ball = play::ball((height * 0.23) as usize);
    let made = {
        let mut f = crate::anim::Frame { w: 40, h: 40, px: vec![0; 1600] };
        for (i, p) in f.px.iter_mut().enumerate() {
            let (x, y) = ((i % 40) as f32 - 19.5, (i / 40) as f32 - 19.5);
            let r = x.hypot(y);
            *p = if r < 18.0 { if x > -5.0 && x < 9.0 && y.abs() < (9.0 - x) * 0.7 { 0xffffffff } else { 0xff2f7df6 } } else { 0 };
        }
        play::tile(&f, 62)
    };
    let (mut i, mut rest) = (0, 0.0f32);
    for f in 0..60 * 180usize {
        let g = |y: f32, x0: f32, x1: f32, id| Ground { y, x0, x1, id, kind: Spot::Window, bottom: y + 190.0, wall_l: Some(x0), wall_r: Some(x1) };
        let mut wd = world(1.0);
        (wd.floor, wd.ledges, wd.cursor) = (Ground::floor(520.0, 0.0, w as f32), vec![g(290.0, 700.0, 1130.0, 7)], (640.0, 60.0));
        rest = if d.on() || b.fell() || !b.on_ground() { 0.0 } else { rest + dt };
        if rest > 2.5 {
            let Some(x) = list.get(i) else { break };
            d.play.spare = Some(home.clone());
            if *x == What::Help {
                b.come(520.0, -900.0);
            } else {
                d.ask(Some(*x));
            }
            (i, rest) = (i + 1, 0.0);
        }
        a.update(&anims, &wd, dt);
        b.update(&anims, &wd, dt);
        for s in d.tick(&mut a, &mut b, &wd, height, &MOOD, dt) {
            match s {
                Shows::Sign(k, t, secs) => who[k].1.sign(&t, secs),
                Shows::Stars(k) => {
                    let p = [(a.x, a.y - 110.0), (b.x, b.y - 90.0)][k];
                    who[k].1.burst(&["star", "spark"], p, 9);
                }
                Shows::Hearts(k) => {
                    let p = [a.head_at(), b.head_at()][k];
                    who[k].1.burst(&["heart"], (p.0, p.1 + 6.0), 6);
                }
                _ => {}
            }
        }
        for (_, on) in d.play.lifts.drain(..) {
            taken = on;
        }
        let mut c = Canvas::new(w, h);
        let shown = f % 2 == 0 && f / 2 % many == part;
        // (behind the window or the taskbar: drawn first, then what hides them)
        let paint = |c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, col: u32| (y0 as usize..(y1 as usize).min(h)).for_each(|y| c.px[y * w + x0 as usize..y * w + (x1 as usize).min(w)].fill(col));
        for front in [false, true] {
            for (k, p) in if b.rides() { [(1, &b), (0, &a)] } else { [(0, &a), (1, &b)] } {
                let hides = p.behind().is_some() || p.below().is_some();
                let look = p.look(&anims, &wd);
                let m = &anims[look.anim];
                let (actor, fx, scale, was) = &mut who[k];
                let px = tall * *scale / (TOP - FEET);
                let spot = fx::Spot { feet: look.at, head: (look.at.0, look.at.1 - tall * *scale * 0.98), side: 1.0, body: height };
                if !front {
                    let v = ((look.at.0 - was.0) / px / dt, (was.1 - look.at.1) / px / dt);
                    *was = look.at;
                    actor.update(dt, &Now { name: &m.name, t: look.t, secs: m.duration(), side: m.view == View::Side, facing: p.facing(), speed: if v.0.abs() > 160.0 || v.1.abs() > 160.0 { (0.0, 0.0) } else { v }, pointer: (12.0, 6.0), rested: 9.0, landed: p.landed, wall: look.wall, edge: look.edge.map(|e| FEET + e / px), live: p.live(), ..Default::default() });
                    fx.mood(&m.name, look.t, dt, &spot);
                    fx.tick(dt, &spot, p.running(), p.landed, false);
                }
                if shown && hides != front {
                    actor.draw(&mut c, look.at, tall * *scale, false, look.rot);
                    fx.draw(&mut c, &spot, (0.0, 0.0));
                }
            }
            if !front && shown {
                paint(&mut c, 700.0, 290.0, 1130.0, 314.0, 0xff464c62);
                paint(&mut c, 700.0, 314.0, 1130.0, 480.0, 0xffe2e6ee);
                paint(&mut c, 0.0, 520.0, w as f32, h as f32, 0xff2c303e);
            }
        }
        if shown {
            let mut put = |f: &crate::anim::Frame, at, rot| c.draw(f, &crate::draw::Place { pivot: (f.w as f32 * 0.5, f.h as f32 * 0.5), at, sx: 1.0, sy: 1.0, rot, nearest: false });
            if !taken {
                put(&made, home.at, 0.0);
            }
            if let Some(p) = d.play.prop {
                put(if p.icon { &made } else { &ball }, p.at, p.rot);
            }
            let px: Vec<u8> = c.px.iter().flat_map(|q| [16, 8, 0].iter().zip([130, 142, 172]).map(|(sh, bg)| ((q >> sh & 255) + bg * (255 - (q >> 24)) / 255).min(255) as u8).collect::<Vec<_>>()).collect();
            let _ = image::save_buffer(std::path::Path::new(&out).join(format!("{:05}.png", f / 2)), &px, w as u32, h as u32, image::ColorType::Rgb8);
        }
    }
}
