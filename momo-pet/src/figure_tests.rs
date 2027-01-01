use crate::{acting, anim, draw::Canvas, figure};

/// every move draws a whole figure, stays on its canvas, and is a real pose (no broken numbers)
#[test]
fn every_move_draws() {
    for m in anim::all(100.0) {
        let mut a = acting::Actor::new();
        for i in 0..40 {
            let n = acting::Now { name: &m.name, t: i as f32 / 60.0, secs: m.duration(), side: m.view == anim::View::Side, facing: 1.0, speed: (0.5, 0.0), rested: 9.0, dressed: true, ..Default::default() };
            a.update(1.0 / 60.0, &n);
        }
        let mut c = Canvas::new(260, 260);
        a.draw(&mut c, (130.0, 210.0), 100.0, false, 0.0);
        let seen = c.px.iter().filter(|p| **p >> 24 > 200).count();
        // (pulling himself up, he hangs below the edge at first)
        let least = if m.name == "mantle" { 2500 } else { 4000 };
        assert!((least..16000).contains(&seen), "{}: {seen}", m.name);
        assert!(a.head.0.is_finite() && a.head.1.is_finite(), "{}", m.name);
    }
}

/// thrown about, jumping across the screen, a slow computer: the springs never blow up
#[test]
fn springs_hold() {
    let mut a = acting::Actor::new();
    for i in 0..600 {
        let s = if i % 7 == 0 { 150.0f32 } else { -150.0 };
        let name = ["tumble", "held", "run", "sleep"][i / 30 % 4];
        a.update(0.05, &acting::Now { name, t: 0.1, secs: 1.0, side: i % 2 == 0, facing: s.signum(), speed: (s, -s), pointer: (900.0, -900.0), landed: i % 5 == 0, beat: true, ..Default::default() });
    }
    let mut c = Canvas::new(260, 260);
    a.draw(&mut c, (130.0, 210.0), 100.0, false, 0.3);
    assert!((60.0..200.0).contains(&a.head.0) && (20.0..210.0).contains(&a.head.1), "{:?}", a.head);
    assert!(figure::TOP > figure::FEET);
}

/// from any move into any other nothing jumps: what is seen from one picture to the next stays small,
/// and after a spin or a flip he doesn't wind back
#[test]
fn moves_flow() {
    // (what he does with his hands is never recorded: live_act.rs)
    let hands = ["pat", "give", "carry", "catch", "throw", "shove", "knock", "embrace", "haul", "speak", "attend", "draw", "inspect", "peek", "surf"];
    let all: Vec<_> = anim::all(100.0).into_iter().filter(|m| !hands.contains(&m.name.as_str())).collect();
    let mut a = acting::Actor::new();
    let mut c = Canvas::new(260, 260);
    let mut k = 7usize;
    for round in 0..60 {
        k = (k * 31 + 17) % all.len();
        let m = &all[k];
        let mut was: Option<(f32, f32)> = None;
        for i in 0..24 {
            let n = acting::Now { name: &m.name, t: i as f32 / 60.0, secs: m.duration(), side: m.view == anim::View::Side, facing: 1.0, rested: 9.0, pointer: (9.0, 0.0), ..Default::default() };
            a.update(1.0 / 60.0, &n);
            c.clear();
            a.draw(&mut c, (130.0, 210.0), 100.0, false, 0.0);
            // (the ones that turn over do travel)
            if !matches!(m.name.as_str(), "flip" | "roll" | "cartwheel" | "spin" | "tail_chase") && round > 0 {
                if let Some(w) = was {
                    let d = (a.head.0 - w.0).hypot(a.head.1 - w.1);
                    assert!(d < 9.0, "{}: {d}", m.name);
                }
            }
            was = Some(a.head);
        }
    }
    for turn in ["spin", "flip", "tail_chase"] {
        let m = all.iter().find(|m| m.name == turn).unwrap();
        let mut a = acting::Actor::new();
        for i in 0..(m.duration() * 60.0) as usize {
            a.update(1.0 / 60.0, &acting::Now { name: turn, t: i as f32 / 60.0, secs: m.duration(), rested: 9.0, pointer: (9.0, 0.0), ..Default::default() });
        }
        for i in 0..30 {
            a.update(1.0 / 60.0, &acting::Now { name: "idle", t: i as f32 / 60.0, secs: 2.0, rested: 9.0, pointer: (9.0, 0.0), ..Default::default() });
            c.clear();
            a.draw(&mut c, (130.0, 210.0), 100.0, false, 0.0);
            assert!(a.head.1 < 135.0, "{turn}: upside down again ({:?})", a.head);
        }
    }
}

/// whatever is on his head, he is whole and nothing is cut off
#[test]
fn every_outfit_draws() {
    for i in 0..crate::outfit::HEAD.len() {
        let mut a = acting::Actor::new();
        a.wear(crate::outfit::Outfit { head: i as u8, ..Default::default() });
        for name in ["idle", "walk", "sleep"] {
            a.update(1.0 / 60.0, &acting::Now { name, t: 0.5, secs: 2.0, rested: 9.0, ..Default::default() });
            let mut c = Canvas::new(260, 260);
            a.draw(&mut c, (130.0, 230.0), 100.0, false, 0.0);
            let seen = c.px.iter().filter(|p| **p >> 24 > 200).count();
            assert!((4000..14000).contains(&seen), "{i} {name}: {seen}");
            // nothing cut off at the top
            assert!(c.px[..260 * 4].iter().all(|p| p >> 24 == 0), "{i} {name}: too tall");
        }
    }
}

/// your pointer rushing at him makes him start back; coming slowly it doesn't
#[test]
fn a_rush_startles_him() {
    let far = |fast: bool| {
        let mut a = acting::Actor::new();
        let mut c = Canvas::new(260, 260);
        let mut most = 0.0f32;
        let mut first = None;
        for i in 0..90 {
            let s = i as f32 / 60.0;
            let x = if fast { (12.0 - (s - 0.5).max(0.0) * 90.0).max(1.0) } else { 3.0 - s };
            a.update(1.0 / 60.0, &acting::Now { name: "idle", t: s, secs: 2.0, pointer: (x, 0.0), rested: 0.0, ..Default::default() });
            a.draw(&mut c, (130.0, 210.0), 100.0, false, 0.0);
            if i == 29 {
                first = Some(a.head.0);
            }
            most = most.max(first.map_or(0.0, |f| f - a.head.0));
        }
        most
    };
    assert!(far(true) > far(false) + 4.0, "{} {}", far(true), far(false));
}

/// what he holds in one hand is in that hand, not in the air beside him
#[test]
fn held_things_are_in_his_hand() {
    for name in ["coffee", "eat"] {
        let mut a = acting::Actor::new();
        for i in 0..60 {
            a.update(1.0 / 60.0, &acting::Now { name, t: i as f32 / 60.0, secs: 3.4, rested: 9.0, ..Default::default() });
        }
        let mut c = Canvas::new(300, 300);
        a.draw(&mut c, (150.0, 220.0), 100.0, false, 0.0);
        let far = c.px.iter().enumerate().filter(|(i, p)| **p >> 24 > 200 && (*i % 300).abs_diff(150) > 48).count();
        assert!(far < 12, "{name}: {far} pixels far from him");
    }
}
