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
        assert!((4000..16000).contains(&seen), "{}: {seen}", m.name);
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
