use super::*;
use crate::acting::{Actor, Now};
use crate::anim::Anim;
use crate::figure::{FEET, TOP};
use crate::outfit::Outfit;
use crate::pet::{Ground, Soul, Spot};

const WIDE: f32 = 1900.0;
const FLOOR: f32 = 1000.0;

fn world(win: Option<[f32; 4]>) -> World {
    let g = |r: [f32; 4]| Ground { y: r[1], x0: r[0], x1: r[2], id: 5, kind: Spot::Window, bottom: r[3], wall_l: Some(r[0]), wall_r: Some(r[2]) };
    World {
        floor: Ground::floor(FLOOR, 0.0, WIDE), ledges: win.into_iter().map(g).collect(), caret: None, cursor: (WIDE - 20.0, 30.0), user_idle: 9.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
        typing: 0.0, typing_in: None, sent: false, message: None, fg: win.map(|_| 5), fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
    }
}

/// One of them, as the program has him.
struct One {
    pet: Pet,
    actor: Actor,
    look: Outfit,
    was: (f32, f32),
}

impl One {
    fn new(anims: &[Anim], height: f32, x: f32, kiko: bool, seed: u64) -> One {
        let soul = if kiko { super::super::Home::default().soul } else { Soul { opens_folders: false, ..Default::default() } };
        let look = soul.outfit;
        let mut pet = Pet::new(anims, height, 1.0, x, FLOOR - 5.0, soul);
        pet.seed(seed);
        pet.scale = look.scale();
        let mut actor = Actor::new();
        actor.wear(look);
        One { pet, actor, look, was: (x, FLOOR) }
    }

    fn hand(&self) -> Hand {
        Hand { paws: self.actor.paws(), hwnd: HWND::default() }
    }

    fn go(&mut self, anims: &[Anim], w: &World, tall: f32, dt: f32) -> (crate::pet::Look, f32) {
        self.pet.update(anims, w, dt);
        let look = self.pet.look(anims, w);
        let px = tall * self.look.scale() / (TOP - FEET);
        let v = ((look.at.0 - self.was.0) / px / dt, (self.was.1 - look.at.1) / px / dt);
        self.was = look.at;
        let a = &anims[look.anim];
        self.actor.update(dt, &Now {
            name: &a.name, t: look.t, secs: a.duration(), side: a.view == crate::anim::View::Side, facing: self.pet.facing(), speed: v,
            pointer: (30.0, 9.0), rested: 9.0, landed: self.pet.landed, wall: look.wall, edge: look.edge.map(|e| FEET + e / px), live: self.pet.live(), ..Default::default()
        });
        (look, px)
    }
}

const PLACES: [Option<[f32; 4]>; 5] = [None, Some([500.0, 300.0, 1250.0, 985.0]), Some([0.0, 0.0, WIDE, FLOOR]), Some([0.0, 200.0, 900.0, 1000.0]), Some([1000.0, 150.0, WIDE, 990.0])];

/// Each of them, by both, from many places: he does it where there is room, it ends, and he is free again.
#[test]
fn whatever_he_does_alone_it_ends() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    let acts = [Act::Draw("cat"), Act::Draw("rocket"), Act::Write("Hello you".into()), Act::Ask(Q::Dance), Act::Ask(Q::Hug), Act::Peek, Act::Inspect, Act::Surf];
    for act in acts {
        let (mut done, mut no, mut longest) = (0, 0, 0.0f32);
        for n in 0..10u64 {
            let kiko = n % 2 == 1;
            let win = PLACES[(n / 2) as usize];
            let w = world(win);
            let mut a = One::new(&anims, 150.0, 120.0 + 170.0 * n as f32, kiko, n + 3);
            let mut s = Solo::new(n as u32 * 77 + 5);
            let who = usize::from(kiko);
            let (mut began, mut ended, mut drew, mut t, mut jump, mut signs) = (false, false, 0usize, 0.0f32, 0.0f32, 0);
            let mut was = a.pet.x;
            let mut hid = false;
            while t < 100.0 && !ended {
                t += dt;
                if (1.5..1.5 + dt).contains(&t) {
                    s.ask(who, act.clone());
                }
                a.go(&anims, &w, 129.0, dt);
                jump = jump.max((a.pet.x - was).abs());
                was = a.pet.x;
                if s.job.as_ref().is_some_and(|j| j.after && matches!(act, Act::Ask(_))) && t % 3.0 < dt {
                    CLICKED.with(|c| c.set(true));
                }
                let h = a.hand();
                let mut pets = if kiko { [None, Some(&mut a.pet)] } else { [Some(&mut a.pet), None] };
                let shows = s.tick_at(&mut pets, [h; 2], &w, true, true, true, false, dt, &mut || win.map(|r| (5, r, false)));
                signs += shows.iter().filter(|s| matches!(s, Shows::Sign(..))).count();
                began |= s.on();
                hid |= s.hides(who).is_some();
                if let Some((c, _)) = s.glass() {
                    drew = drew.max(c.px.iter().filter(|p| **p >> 24 > 40).count());
                }
                ended = t > 1.6 && !s.on();
            }
            assert!(ended, "{act:?} {n} never ends");
            if !began {
                assert_eq!(signs, 1, "{act:?} {n}: he says that there is no room");
                no += 1;
                continue;
            }
            assert!(jump < 14.0, "{act:?} {n}: he jumped {jump}");
            assert!(act == Act::Peek || drew > 60, "{act:?} {n}: nothing to see ({drew})");
            assert_eq!(hid, act == Act::Peek);
            // (and he goes on with his day)
            s.ask = None;
            for _ in 0..60 * 6 {
                a.pet.update(&anims, &w, dt);
            }
            assert!(!a.pet.rides() && !a.pet.in_scene(), "{act:?} {n}: {}", a.pet.status());
            (done, longest) = (done + 1, longest.max(t));
        }
        println!("{act:?}: {done} done, {no} without room, {longest:.0} s at most");
        assert!(done >= if matches!(act, Act::Peek | Act::Inspect) { 4 } else { 10 }, "{act:?} {done}");
    }
}

/// You write, reach for the place, or move the window: he leaves it at once, and is free.
#[test]
fn he_makes_way_at_once() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    for how in 0..4 {
        for act in [Act::Draw("sun"), Act::Peek, Act::Inspect, Act::Surf] {
            let mut win = [500.0, 300.0, 1250.0, 985.0];
            let mut a = One::new(&anims, 150.0, 400.0, false, 4);
            let mut s = Solo::new(9);
            let mut w = world(Some(win));
            let mut left = None;
            for i in 0..60 * 40 {
                let t = i as f32 * dt;
                if i == 60 {
                    s.ask(0, act.clone());
                }
                let busy = s.job.as_ref().is_some_and(|j| j.step == Step::Do && j.t > 2.0);
                if busy && left.is_none() {
                    left = Some(t);
                }
                let mut calm = true;
                let mut may = true;
                if left.is_some() {
                    match how {
                        0 => calm = false,
                        1 => may = false,
                        2 => win[0] += 80.0,
                        _ => {
                            s.job.iter_mut().for_each(|j| j.told = false);
                            (w.cursor, w.user_idle) = ((a.pet.x, a.pet.y - 50.0), 0.0);
                        }
                    }
                }
                a.go(&anims, &w, 129.0, dt);
                let h = a.hand();
                s.tick_at(&mut [Some(&mut a.pet), None], [h; 2], &w, may, calm, true, false, dt, &mut || Some((5, win, false)));
                if left.is_some_and(|l| t > l + 0.6) {
                    break;
                }
            }
            assert!(left.is_some(), "{act:?} never began");
            if how != 2 || matches!(act, Act::Peek | Act::Inspect) {
                assert!(!s.on(), "{act:?} goes on ({how})");
                assert!(s.glass().is_none() && !a.pet.rides());
            }
        }
    }
}

/// Of his own accord: never over a film, in your apps only when he may, and not one thing after the other.
#[test]
fn by_himself_he_keeps_to_the_rules() {
    let anims = crate::anim::all(130.0);
    let dt = 1.0 / 60.0;
    let run = |apps: bool, full: bool, idle: f32, win: Option<[f32; 4]>| {
        let mut w = world(win);
        w.user_idle = idle;
        let mut a = One::new(&anims, 150.0, 300.0, false, 8);
        let mut b = One::new(&anims, 150.0, 1500.0, true, 9);
        let mut s = Solo::new(4321);
        let (mut times, mut was, mut who) = (0, false, [0; 2]);
        for _ in 0..60 * 600 {
            a.go(&anims, &w, 129.0, dt);
            b.go(&anims, &w, 129.0, dt);
            let h = [a.hand(), b.hand()];
            s.tick_at(&mut [Some(&mut a.pet), Some(&mut b.pet)], h, &w, true, true, apps, false, dt, &mut || win.map(|r| (5, r, full)));
            if s.on() && !was {
                times += 1;
                who[s.job.as_ref().unwrap().who] += 1;
            }
            was = s.on();
        }
        (times, who)
    };
    let win = Some([500.0, 300.0, 1250.0, 985.0]);
    let (n, who) = run(true, false, 9.0, win);
    println!("in ten minutes: {n}, {who:?}");
    assert!((4..=13).contains(&n) && who.iter().all(|w| *w > 0));
    assert_eq!(run(false, false, 9.0, win).0, 0);
    assert_eq!(run(true, true, 9.0, win).0, 0);
    assert_eq!(run(true, false, 0.5, win).0, 0);
    assert!(run(false, false, 9.0, None).0 > 2);
}

#[test]
fn understands_what_you_ask() {
    let r = |t: &str| read(t, "kiko");
    assert_eq!(r("write Hello on the screen"), Some((0, Act::Write("Hello".into()))));
    assert_eq!(r("Momo, write \"Hi Sam\" on the glass!"), Some((0, Act::Write("Hi Sam".into()))));
    assert_eq!(r("écris Ça va sur l'écran"), Some((0, Act::Write("Ça va".into()))));
    assert_eq!(r("tell Kiko to peek"), Some((1, Act::Peek)));
    assert_eq!(r("look inside this app"), Some((0, Act::Inspect)));
    assert_eq!(r("go surfing"), Some((0, Act::Surf)));
    for no in ["write a letter to my boss", "write down that the desk is on the desktop", "write my whole homework about the french revolution on the screen", "look at my screen", "what is on the screen"] {
        assert_eq!(r(no), None, "{no}");
    }
    for q in Q::ALL {
        assert!(pen::writes(q.text(true)) && pen::writes(q.text(false)));
    }
}

/// The pictures of all of them with both, as the program puts them on the screen:
/// SOLO_FILM=dir cargo test solo_film -- --ignored
#[test]
#[ignore]
fn solo_film() {
    let Some(dir) = std::env::var_os("SOLO_FILM").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let (height, dt) = (230.0f32, 1.0 / 60.0);
    let tall = height * 0.86;
    let anims = crate::anim::all(tall);
    let (cw, ch, top) = (WIDE as usize, 520usize, FLOOR - 480.0);
    let win = [560.0f32, 560.0, 1300.0, 996.0];
    let acts = [(0usize, Act::Draw("cat")), (1, Act::Draw("rocket")), (0, Act::Ask(Q::Dance)), (1, Act::Ask(Q::Hug)), (0, Act::Peek), (1, Act::Peek), (0, Act::Inspect), (1, Act::Inspect), (0, Act::Surf)];
    for (n, (who, act)) in acts.into_iter().enumerate() {
        if std::env::var("PART").is_ok_and(|p| p != n.to_string()) {
            continue;
        }
        let over = matches!(act, Act::Peek | Act::Inspect).then_some(win);
        let w = world(over);
        let mut a = One::new(&anims, height, if who == 0 { 900.0 } else { 1500.0 }, who == 1, 7 + n as u64);
        let mut s = Solo::new(31);
        s.ask(who, act.clone());
        let (mut canvas, origin0) = (Canvas::new(cw, ch), (0.0f32, top));
        let (mut f, mut began, mut rest) = (0usize, false, 0);
        loop {
            let (look, px) = a.go(&anims, &w, tall, dt);
            let h = a.hand();
            let mut pets = if who == 1 { [None, Some(&mut a.pet)] } else { [Some(&mut a.pet), None] };
            if s.job.as_ref().is_some_and(|j| j.after && j.ready.is_some_and(|r| r > 6.0)) {
                CLICKED.with(|c| c.set(true));
            }
            s.tick_at(&mut pets, [h; 2], &w, true, true, true, false, dt, &mut || over.map(|r| (5, r, false)));
            began |= s.on();
            rest += usize::from(began && !s.on());
            f += 1;
            if rest > 60 || f > 60 * 70 {
                break;
            }
            if f % 4 != 0 {
                continue;
            }
            canvas.clear();
            a.actor.draw(&mut canvas, (look.at.0 - origin0.0, look.at.1 - origin0.1), tall * a.look.scale(), false, look.rot);
            if let Some(h) = s.hides(who) {
                h.cut(&mut canvas, origin0, a.actor.paws().map(|q| (look.at.0 + q[0] * px, look.at.1 - q[1] * px)), px);
            }
            if let Some((g, at)) = s.glass() {
                for y in 0..g.h {
                    for x in 0..g.w {
                        let (sx, sy) = (at.0 as i32 + x as i32, (at.1 - top) as i32 + y as i32);
                        let q = g.px[y * g.w + x];
                        if q != 0 && sx >= 0 && sy >= 0 && (sx as usize) < cw && (sy as usize) < ch {
                            let d = &mut canvas.px[sy as usize * cw + sx as usize];
                            *d = crate::draw::over(q, *d);
                        }
                    }
                }
            }
            let rgb: Vec<u8> = canvas.px.iter().enumerate().flat_map(|(i, q)| {
                let (x, y) = ((i % cw) as f32, (i / cw) as f32 + top);
                let bg = if y > FLOOR { [44.0, 48.0, 62.0] } else if over.is_some() && x > win[0] && x < win[2] && y > win[1] && y < win[3] { if y < win[1] + 30.0 { [70.0, 76.0, 98.0] } else { [236.0, 239.0, 245.0] } } else { [140.0, 154.0, 182.0f32] };
                let rest = (255 - (q >> 24)) as f32 / 255.0;
                [16, 8, 0].into_iter().zip(bg).map(move |(b, v)| (((q >> b) & 255) as f32 + v * rest).min(255.0) as u8).collect::<Vec<_>>()
            }).collect();
            let _ = image::save_buffer(dir.join(format!("{n}_{:04}.png", f / 4)), &rgb, cw as u32, ch as u32, image::ColorType::Rgb8);
        }
        println!("{n} {act:?}: {} pictures", f / 4);
    }
}
