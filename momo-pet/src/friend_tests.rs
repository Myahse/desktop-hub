use super::*;
use crate::pet::{Ground, Spot};

pub fn world(t: f32) -> World {
    let g = |y: f32, x0: f32, x1: f32, id| Ground { y, x0, x1, id, kind: Spot::Window, bottom: y + 260.0, wall_l: Some(x0), wall_r: Some(x1) };
    World {
        floor: Ground::floor(1000.0, 0.0, 1900.0), ledges: vec![g(720.0, 500.0, 1000.0, 5), g(560.0, 1250.0, 1750.0, 6), Ground { kind: Spot::Widget, bottom: 780.0, ..g(640.0, 60.0, 420.0, -102) }], caret: None, cursor: (950.0, 200.0), user_idle: 5.0, night: false, music: 0.0, beat: false,
        music_at: None, video: false, typing: 0.0, typing_in: None, sent: false, message: None, fg: Some(5), fg_changed: (t % 97.0) < 0.01, page_changed: false, music_app: None, perch_new: false, perching: false,
    }
}

/// An app's window with a row of tabs, a list at its left and cards, all to stand on.
pub fn room(l: f32, t: f32, r: f32, b: f32, body: f32) -> app::Room {
    let (w, h) = (r - l, b - t);
    let mut parts = vec![[l, t, r, b], [l, t + h * 0.07, r, b], [l + w * 0.02, t + h * 0.92, l + w * 0.98, b - 9.0]];
    parts.extend((0..4).map(|i| [l + w * 0.02, t + h * (0.30 + 0.16 * i as f32), l + w * 0.17, t + h * (0.42 + 0.16 * i as f32)]));
    parts.extend((0..6).map(|i| { let (x, y) = (l + w * (0.24 + 0.25 * (i % 3) as f32), t + h * (0.42 + 0.25 * (i / 3) as f32)); [x, y, x + w * 0.20, y + h * 0.19] }));
    app::Room { id: 8, at: [l, t, r, b], shelves: app::sort_out(&parts, [l, t, r, b], t, b, body), close: (r - 24.0, t + 17.0) }
}

/// The same, for the world: its upper edge, and its parts.
pub fn inside(r: &app::Room) -> Vec<Ground> {
    let [l, t, rt, b] = r.at;
    std::iter::once(Ground { y: t, x0: l + 8.0, x1: rt - 8.0, id: 8, kind: Spot::Window, bottom: b, wall_l: Some(l), wall_r: Some(rt) }).chain(r.grounds()).collect()
}

const MOOD: Mood = Mood { may: true, calm: true, learning: false, fr: false };

/// A taskbar with nine icons, a bin and the island.
pub fn bar(floor: f32, x: f32, wide: f32) -> Vec<desk::Thing> {
    let t = |kind: &str, i: i32, at: (f32, f32), half: (f32, f32)| desk::Thing { kind: kind.into(), id: format!("a{i}"), at, half };
    let mut v: Vec<_> = (0..9).map(|i| t("app", i, (x + 56.0 * i as f32, floor + 30.0), (22.0, 22.0))).collect();
    v.push(t("start", 20, (x - 70.0, floor + 30.0), (22.0, 22.0)));
    v.push(t("bin", 21, (x + 56.0 * 9.5, floor + 30.0), (22.0, 22.0)));
    v.push(t("island", 22, (wide * 0.5, 18.0), (90.0, 18.0)));
    v
}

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
    for what in [What::Hello, What::Dance, What::Read, What::Guitar, What::Tell, What::Tag, What::Hide, What::Pat, What::Hug, What::Ride, What::Up, What::Ball, What::Icon, What::Keys, What::Tile, What::Basket, What::Header, What::Bounce, What::Wave, What::Mole, What::War, What::Sled, What::Tower, What::Route, What::Cross, What::Squash, What::Slide] {
        let (mut done, mut caught, mut found, mut most, mut longest, mut won, mut hearts) = (0, 0, 0, 0.0f32, 0.0f32, 0, 0);
        for n in 0..8 {
            let (mut a, mut b, mut d) = two(&anims, n);
            let (mut began, mut acted, mut on) = (false, false, 0.0f32);
            d.play.spare = Some(play::Icon { id: "x".into(), at: (120.0, 90.0), half: 38.0 });
            d.play.bar = bar(1000.0, 700.0, 1900.0);
            d.play.tile = Some(play::Icon { id: "bar:a4".into(), at: (924.0, 1030.0), half: 22.0 });
            d.play.tiles = (3..6).map(|i| play::Icon { id: format!("bar:a{i}"), at: (700.0 + 56.0 * i as f32, 1030.0), half: 22.0 }).collect();
            let app = what.is_app().then(|| room(300.0 + 40.0 * n as f32, 260.0, 1500.0, 985.0, 150.0));
            d.play.room = app.clone();
            let mut pops = 0;
            let mut notes = 0;
            d.ask(Some(what));
            for i in 0..60 * 230 {
                let mut w = world(i as f32 * dt);
                if let Some(r) = &app {
                    w.ledges = inside(r);
                    if d.play.room.is_none() || !d.in_app() {
                        w.ledges.truncate(1);
                    }
                }
                let (xa, xb) = (a.x, b.x);
                a.update(&anims, &w, dt);
                b.update(&anims, &w, dt);
                for s in d.tick(&mut a, &mut b, &w, 150.0, &MOOD, dt) {
                    match s {
                        Shows::Sign(_, t, _) if t.contains("Got you") => caught += 1,
                        Shows::Sign(_, t, _) if t.contains("Found you") => found += 1,
                        Shows::Won(_) => won += 1,
                        Shows::Hearts(_) => hearts += 1,
                        Shows::Note(_) => notes += 1,
                        Shows::Pop(_) => pops += 1,
                        _ => {}
                    }
                }
                d.tread(0, &a, &w);
                d.tread(1, &b, &w);
                assert!(a.x.is_finite() && b.x.is_finite());
                if a.on_ground() && b.on_ground() {
                    most = most.max((a.x - xa).abs()).max((b.x - xb).abs());
                }
                if std::env::var("SAY").is_ok_and(|s| s == format!("{what:?}")) && n < 2 && i % 12 == 0 && d.on() {
                    println!("{:.1} {:?} {} left {} notes {notes} | {:.0} {} | {:.0} {}", i as f32 * dt, d.stage, d.n, d.play.left, a.x, a.status().split(" on=").next().unwrap(), b.x, b.status().split(" on=").next().unwrap());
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
            let count = |k: &str| d.play.pushes.iter().filter(|p| p.0 == k).count();
            match what {
                What::Route => assert!(pops >= 7, "{n}: only {pops} steps up"),
                What::Squash => assert!(pops >= 9, "{n}: {pops}"),
                What::Keys => assert!(notes >= 16 && count("app") >= 20, "{n}: {notes} notes, {}", count("app")),
                What::Basket => assert!(count("bin") + count("bin_rim") >= 4, "{n}"),
                What::Header => assert!(count("island") == 4, "{n}"),
                What::Bounce => assert!(count("widget") >= 8 && d.play.pushes.iter().filter(|p| p.0 == "widget").all(|p| p.1 == "2"), "{n}: {:?}", d.play.pushes),
                What::Tile | What::War | What::Sled => assert!(d.play.lifts.len() == 2, "{n}"),
                What::Tower => assert!(d.play.lifts.len() == 6, "{n} {:?}", d.play.lifts),
                What::Wave => assert!(count("app") >= 40, "{n} {}", count("app")),
                What::Mole => assert!(count("app") >= 20, "{n} {}", count("app")),
                _ => {}
            }
            let l = &d.play.lifts;
            assert!(l.iter().filter(|l| l.1).count() * 2 == l.len() && l.iter().rev().take(l.len().min(1)).all(|l| !l.1) && d.play.more.is_empty() && !a.pushes, "{what:?} {n}: icon {l:?}");
        }
        println!("{what:?}: {done} of 8 came about, at most {longest:.0} s; caught {caught}, found {found}, won {won}, hearts {hearts}; {most:.1} px at most in one step");
        assert!(done >= 7);
        assert!(what != What::Tag || caught >= 12);
        assert!(what != What::Hide || found >= 4 && won >= 7);
    }
}

/// You write, reach for something where they are, or put the window away: they are out of it at once.
#[test]
fn out_of_your_app() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    for how in 0..3 {
        let (mut a, mut b, mut d) = two(&anims, 3);
        let r = room(300.0, 260.0, 1500.0, 985.0, 150.0);
        d.play.room = Some(r.clone());
        d.ask(Some(What::Route));
        let mut left = None;
        for i in 0..60 * 40 {
            let t = i as f32 * dt;
            let mut w = world(t);
            w.ledges = inside(&r);
            if !d.in_app() {
                w.ledges.truncate(1);
            }
            let now = t > 9.0;
            if now && how == 1 {
                (w.cursor, w.user_idle) = ((a.x, a.y - 60.0), 0.0);
            }
            if now && how == 2 {
                d.play.room = None;
            }
            a.update(&anims, &w, dt);
            b.update(&anims, &w, dt);
            d.tick(&mut a, &mut b, &w, 150.0, &Mood { calm: !(now && how == 0), ..MOOD }, dt);
            assert!(now || t < 2.0 || d.in_app(), "{how}: not begun");
            if now && !d.on() {
                left = left.or(Some(t));
                if t > left.unwrap() + 3.0 {
                    break;
                }
            }
        }
        assert!(left.is_some_and(|t| t < 9.5), "{how}: {left:?}");
        assert!(!a.on_what().is_some_and(app::is_shelf) && !b.on_what().is_some_and(app::is_shelf), "{how}: still up there");
    }
}

/// The taskbar comes out under them and goes away again: it lifts them, nobody falls.
#[test]
fn lifted_by_the_taskbar() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    let (mut a, mut b, mut d) = two(&anims, 2);
    d.next = 9999.0;
    let mut floor = 1000.0f32;
    for i in 0..60 * 60 {
        let t = i as f32 * dt;
        let to = if (5.0..50.0).contains(&t) { 930.0 } else { 1000.0 };
        floor += (to - floor).clamp(-260.0 * dt, 260.0 * dt);
        let mut w = world(t);
        w.floor.y = floor;
        w.ledges.clear();
        if (t - 6.0).abs() < dt * 0.5 {
            d.play.bar = bar(930.0, 700.0, 1900.0);
            d.ask(Some(What::Keys));
        }
        a.update(&anims, &w, dt);
        b.update(&anims, &w, dt);
        d.tick(&mut a, &mut b, &w, 150.0, &MOOD, dt);
        d.tread(0, &a, &w);
        for p in [&a, &b] {
            assert!(!p.fell() && p.y < floor + 6.0, "{t:.2}: {} under {floor}", p.y);
        }
        assert!(t < 9.0 || t > 9.1 || d.on());
    }
    assert!(!d.on() && d.play.pushes.len() >= 20);
    assert!((a.y - 1000.0).abs() < 3.0 && (b.y - 1000.0).abs() < 3.0, "{} {}", a.y, b.y);
}

#[test]
fn out_of_your_line() {
    let f = (0.0, 1900.0);
    let there = |x, y, l, r, h| aside((x, y), (l, r, h), f, 150.0);
    assert_eq!(there(500.0, 1000.0, 1200.0, 1600.0, 960.0), None); // beside it
    assert_eq!(there(1300.0, 400.0, 1200.0, 1600.0, 960.0), None); // far above it
    let x = there(1300.0, 1000.0, 1200.0, 1600.0, 960.0).unwrap();
    assert!(x < 1200.0 - 90.0 && there(x, 1000.0, 1200.0, 1600.0, 960.0).is_none());
    let x = there(300.0, 1000.0, 60.0, 900.0, 960.0).unwrap();
    assert!(x > 900.0 && there(x, 1000.0, 60.0, 900.0, 960.0).is_none());
    // a box over the whole width: to its end, and there he stays
    let x = there(700.0, 1000.0, 10.0, 1890.0, 960.0).unwrap();
    assert!(there(x, 1000.0, 10.0, 1890.0, 960.0).is_none());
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
    let (w, h, height, dt) = (1280usize, 680usize, 170.0f32, 1.0 / 60.0);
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
    let all = [What::Hello, What::Hide, What::Tag, What::Tell, What::Dance, What::Pat, What::Hug, What::Ride, What::Up, What::Ball, What::Icon, What::Help, What::Keys, What::Tile, What::Basket, What::Header, What::Bounce, What::Wave, What::Mole, What::War, What::Sled, What::Tower, What::Route, What::Cross, What::Squash, What::Slide];
    // (LIST=help,ride: only these)
    let list: Vec<What> = std::env::var("LIST").map_or(all.to_vec(), |l| l.split(',').filter_map(|n| all.iter().find(|w| format!("{w:?}").to_lowercase() == n).copied()).collect());
    let home = play::Icon { id: "x".into(), at: (110.0, 120.0), half: 31.0 };
    let mut taken: Vec<String> = vec![];
    // Desktop Hub's side of it: what is pushed swings back (native_bar, native_desk)
    let things = bar(600.0, 420.0, w as f32);
    let mut sway = std::collections::HashMap::<String, [f32; 4]>::new();
    let mut gulp = 9.0f32;
    let glass = |c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, col: [f32; 4]| {
        for y in (y0.max(0.0) as usize)..(y1.min(h as f32) as usize) {
            for x in (x0.max(0.0) as usize)..(x1.min(w as f32) as usize) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = ((x0 + r - px).max(px - x1 + r).max(0.0)).hypot((y0 + r - py).max(py - y1 + r).max(0.0));
                let a = (r - d + 0.5).clamp(0.0, 1.0) * col[3];
                let q = &mut c.px[y * w + x];
                let mix = |sh: u32, v: f32| (((*q >> sh & 255) as f32 * (1.0 - a) + v * a) as u32).min(255) << sh;
                *q = mix(24, 255.0) | mix(16, col[0]) | mix(8, col[1]) | mix(0, col[2]);
            }
        }
    };
    const HUES: [[f32; 3]; 9] = [[70.0, 140.0, 250.0], [250.0, 120.0, 60.0], [40.0, 190.0, 110.0], [235.0, 70.0, 100.0], [150.0, 100.0, 240.0], [245.0, 190.0, 50.0], [40.0, 180.0, 210.0], [240.0, 110.0, 190.0], [120.0, 200.0, 70.0]];
    let hue = |id: Option<&str>| id.and_then(|i| i.strip_prefix("bar:a")?.parse::<usize>().ok()).unwrap_or(4).min(8);
    let small: [crate::anim::Frame; 9] = std::array::from_fn(|n9| {
        let (n, mut f) = (44usize, crate::anim::Frame { w: 44, h: 44, px: vec![0; 44 * 44] });
        for (i, p) in f.px.iter_mut().enumerate() {
            let d = |v: usize| ((v as f32 - 21.5).abs() - 12.0).max(0.0);
            if d(i % n).hypot(d(i / n)) < 10.0 {
                let c = if (i % n) as f32 > 15.0 && (i % n) as f32 + ((i / n) as f32 - 21.5).abs() < 32.0 { [255.0; 3] } else { HUES[n9] };
                *p = 0xff000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
            }
        }
        f
    });
    let boards: Vec<_> = small.iter().map(more::board).collect();
    let sheet = desk::paper((height * 0.17) as usize);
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
    let app = list.iter().all(|w| w.is_app()).then(|| room(330.0, 150.0, 1250.0, 592.0, height));
    for f in 0..60 * 240usize {
        let g = |y: f32, x0: f32, x1: f32, id| Ground { y, x0, x1, id, kind: Spot::Window, bottom: y + 230.0, wall_l: Some(x0), wall_r: Some(x1) };
        let mut wd = world(1.0);
        (wd.floor, wd.ledges, wd.cursor) = (Ground::floor(600.0, 0.0, w as f32), vec![g(330.0, 800.0, 1200.0, 7), Ground { kind: Spot::Widget, bottom: 480.0, ..g(350.0, 40.0, 360.0, -100) }], (640.0, 90.0));
        if let Some(r) = &app {
            wd.ledges = inside(r);
            if !d.in_app() || d.play.room.is_none() {
                wd.ledges.truncate(1);
            }
        }
        rest = if d.on() || b.fell() || !b.on_ground() { 0.0 } else { rest + dt };
        if rest > 2.5 {
            let Some(x) = list.get(i) else { break };
            d.play.room = app.clone();
            d.play.spare = Some(home.clone());
            d.play.bar = things.clone();
            d.play.tile = Some(play::Icon { id: "bar:a4".into(), at: things[4].at, half: 22.0 });
            d.play.tiles = (2..5).map(|i| play::Icon { id: format!("bar:a{i}"), at: things[i].at, half: 22.0 }).collect();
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
                Shows::Pop(at) => who[0].1.pop(at),
                Shows::Note(at) => who[0].1.bit("note", at, (30.0 * (at.0 * 0.7).sin(), -150.0), 40.0, 1.1),
                _ => {}
            }
        }
        (d.tread(0, &a, &wd), d.tread(1, &b, &wd));
        for (id, on) in d.play.lifts.drain(..) {
            taken.retain(|t| *t != id);
            if on {
                taken.push(id);
            }
        }
        for (what, id, x, y) in d.play.pushes.drain(..) {
            if what == "bin" {
                gulp = 0.0;
                continue;
            }
            let e = sway.entry(if what == "app" { id } else { what.replace("_rim", "") }).or_default();
            (e[2], e[3]) = (e[2] + 210.0 * x, e[3] + if what == "app" { if y < 0.0 { 420.0 } else { 150.0 } } else { 210.0 } * y);
        }
        gulp += dt;
        for (k, s) in sway.iter_mut() {
            let (stiff, damp) = if k == "widget" { (330.0, 9.5) } else if k == "island" { (240.0, 14.0) } else { (520.0, 13.0) };
            for j in 0..2 {
                s[j + 2] += (-stiff * s[j] - damp * s[j + 2]) * dt;
                s[j] = (s[j] + s[j + 2] * dt).clamp(-14.0, if k == "widget" || k == "island" { 11.0 } else { 5.5 });
            }
        }
        let by = |k: &str| sway.get(k).map_or((0.0, 0.0), |s| (s[0], s[1]));
        let mut c = Canvas::new(w, h);
        let shown = f % 2 == 0 && f / 2 % many == part;
        if shown {
            if let Some(r) = &app {
                let [l, t, rt, b] = r.at;
                glass(&mut c, l, t, rt, b, 12.0, [246.0, 247.0, 250.0, 1.0]);
                glass(&mut c, l, t, rt, t + 31.0, 12.0, [58.0, 64.0, 86.0, 1.0]);
                glass(&mut c, rt - 46.0, t, rt, t + 31.0, 8.0, [226.0, 60.0, 66.0, 1.0]);
                for i in 0..13 {
                    let k = i as f32 - 6.0;
                    for s in [k, -k] {
                        glass(&mut c, r.close.0 + k - 1.2, r.close.1 + s - 1.2, r.close.0 + k + 1.2, r.close.1 + s + 1.2, 1.0, [255.0, 255.0, 255.0, 1.0]);
                    }
                }
                for (i, s) in r.shelves.iter().enumerate() {
                    let h = HUES[i % 9];
                    glass(&mut c, s[0], s[2], s[1], s[3], 9.0, [h[0] * 0.35 + 165.0, h[1] * 0.35 + 165.0, h[2] * 0.35 + 165.0, 1.0]);
                }
            }
            // the widget on the desktop
            let s = by("widget");
            let (x, y) = (40.0 + s.0, 350.0 + s.1);
            glass(&mut c, x, y, x + 320.0, y + 130.0, 22.0, [245.0, 248.0, 255.0, 0.62]);
            for i in 0..5 {
                let up = [40.0, 66.0, 52.0, 78.0, 60.0][i];
                glass(&mut c, x + 28.0 + 56.0 * i as f32, y + 112.0 - up, x + 64.0 + 56.0 * i as f32, y + 112.0, 8.0, [HUES[i][0], HUES[i][1], HUES[i][2], 0.85]);
            }
        }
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
            // (the app lies behind them)
            if let (true, true, Some(r)) = (!front, shown, &app) {
                let _ = r;
            } else if !front && shown {
                paint(&mut c, 800.0, 330.0, 1200.0, 354.0, 0xff464c62);
                paint(&mut c, 800.0, 354.0, 1200.0, 560.0, 0xffe2e6ee);
            }
            if !front && shown {
                glass(&mut c, 310.0, 600.0, 1000.0, 662.0, 30.0, [38.0, 42.0, 58.0, 0.92]);
                for (i, t) in things.iter().enumerate() {
                    let s = by(if t.kind == "app" { &t.id } else { &t.kind });
                    let (x, y, r) = (t.at.0, t.at.1 + s.1, 22.0);
                    match t.kind.as_str() {
                        "app" if taken.contains(&format!("bar:{}", t.id)) => {}
                        "app" => {
                            // (flatter as it goes down)
                            let f = r * (1.0 - 0.03 * s.1);
                            glass(&mut c, x - r * (1.0 + 0.012 * s.1), y + r - 2.0 * f, x + r * (1.0 + 0.012 * s.1), y + r, 10.0, [HUES[i][0], HUES[i][1], HUES[i][2], 1.0]);
                            glass(&mut c, x - 9.0, y - 9.0, x + 9.0, y + 9.0, [9.0, 4.0, 6.0][i % 3], [255.0, 255.0, 255.0, 0.92]);
                        }
                        "start" => glass(&mut c, x - r, y - r, x + r, y + r, 11.0, [16.0, 16.0, 20.0, 1.0]),
                        "bin" => {
                            let lid = if gulp < 0.7 { 14.0 * (gulp / 0.7 * std::f32::consts::PI).sin() } else { 0.0 };
                            glass(&mut c, x - 15.0, y - 12.0, x + 15.0, y + 20.0, 6.0, [220.0, 228.0, 240.0, 0.95]);
                            glass(&mut c, x - 18.0, y - 18.0 - lid, x + 18.0, y - 13.0 - lid, 2.5, [250.0, 252.0, 255.0, 1.0]);
                        }
                        _ => {
                            let s = s.1;
                            glass(&mut c, 550.0 + s, -30.0, 730.0 - s, 36.0 + s, 18.0, [10.0, 10.0, 12.0, 1.0]);
                        }
                    }
                }
            }
        }
        if shown {
            let mut put = |f: &crate::anim::Frame, at, rot| c.draw(f, &crate::draw::Place { pivot: (f.w as f32 * 0.5, f.h as f32 * 0.5), at, sx: 1.0, sy: 1.0, rot, nearest: false });
            if !taken.contains(&"x".to_string()) {
                put(&made, home.at, 0.0);
            }
            if let Some(p) = d.play.prop {
                put(if p.paper { &sheet } else if !p.icon { &ball } else if taken.contains(&"x".to_string()) { &made } else { if p.flat { &boards[hue(d.play.taken())] } else { &small[hue(d.play.taken())] } }, p.at, p.rot);
            }
            for l in &d.play.more {
                put(&small[hue(Some(&l.icon.id))], l.at, l.rot);
            }
            let px: Vec<u8> = c.px.iter().flat_map(|q| [16, 8, 0].iter().zip([130, 142, 172]).map(|(sh, bg)| ((q >> sh & 255) + bg * (255 - (q >> 24)) / 255).min(255) as u8).collect::<Vec<_>>()).collect();
            let _ = image::save_buffer(std::path::Path::new(&out).join(format!("{:05}.png", f / 2)), &px, w as u32, h as u32, image::ColorType::Rgb8);
        }
    }
}
