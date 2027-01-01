use super::*;
use crate::figure::Figure;

const DT: f32 = 1.0 / 60.0;

/// a foot on the ground stays on its spot, whatever he does; and so does the one that is drawn
#[test]
fn feet_hold() {
    let rig = Rig::of(&Figure::load());
    let mut l = Live::new(0.0, 7);
    let mut out = vec![Turn::NONE; rig.at.len()];
    let (mut worst, mut off, mut n) = (0.0f32, 0.0f32, 0);
    for i in 0..60 * 40 {
        let t = i as f32 * DT;
        let to = [3.0, -6.0, -5.2, 8.0, 0.0][(t / 8.0) as usize];
        if i % 400 == 390 {
            l.push([if i % 800 == 390 { 1.6 } else { -1.6 }, 0.4], 1.0);
        }
        let was = l.foot;
        l.update(DT, &Ask { to: Some(to), run: (t / 8.0) as usize % 2 == 1, look: None });
        l.pose(&rig, &mut out);
        for k in 0..2 {
            let f = l.foot[k];
            assert!(f.at[0].is_finite() && f.high >= -0.001, "{t}");
            if was[k].down && f.down && f.since > DT {
                worst = worst.max((f.at[0] - was[k].at[0]).hypot(f.at[1] - was[k].at[1]));
                let [th, sn, ft] = rig.leg[k];
                let w = out[rig.hips].then(&out[th]).then(&out[sn]).then(&out[ft]);
                // (the toes, which stay put even while the heel is up)
                let a = rig.at[ft];
                let toe = w.at([a[0], FEET, a[2] + TOE]);
                if f.pitch >= 0.0 {
                    off = off.max(toe[1] - FEET);
                    n += 1;
                }
            }
        }
    }
    println!("a foot slid {worst:.4}, was drawn {off:.3} off the ground at most ({n})");
    assert!(worst < 1e-4 && off < 0.09 && n > 200);
}

/// he gets where he wants, stops there, and stands
#[test]
fn arrives() {
    for (to, run) in [(4.0, false), (-3.0, false), (9.0, true), (-12.0, true), (1.6, false)] {
        let mut l = Live::new(0.0, 3);
        let ask = Ask { to: Some(to), run, look: None };
        let (mut top, mut back) = (0.0f32, 0.0f32);
        let (mut calm, mut calmest) = (0, 0);
        // (time enough to turn round to you, too, once he is there)
        for _ in 0..60 * 12 {
            l.update(DT, &ask);
            calm = if l.on == On::Both && l.v[0].hypot(l.v[1]) < 0.35 { calm + 1 } else { 0 };
            calmest = if (l.at[0] - to).abs() < 0.65 { calmest.max(calm) } else { calmest };
            top = top.max(l.v[0].abs());
            back = back.max((l.at[0] - to) * f32::signum(to));
        }
        println!("to {to}: at {:.2}, {:?}, top speed {top:.2}, went {back:.2} past", l.at[0], l.on);
        assert!((l.at[0] - to).abs() < 0.65, "{to}: {}", l.at[0]);
        assert!(calmest > 30 && l.v[0].abs() < 0.8, "{to}: never stood still there: {calmest} {:?} {:?}", l.on, l.v);
        assert!(top > if run { 2.6 } else { 0.35 } && top < 5.2, "{to}: {top}");
    }
}

/// called back in the middle of a run he brakes, turns, and comes: he doesn't slide along backwards
#[test]
fn turns_back() {
    let mut ok = true;
    for (run, slowest) in [(true, 2.0), (false, 2.0)] {
        for start in [1.6f32, 1.9, 2.2, 2.6, 3.1] {
            let mut l = Live::new(0.0, 21);
            let (mut back, mut turned) = (0.0f32, 0.0f32);
            for i in 0..60 * 9 {
                let t = i as f32 * DT;
                l.update(DT, &Ask { to: Some(if t < start { 40.0 } else { -40.0 }), run, look: None });
                // how long he goes one way and is turned the other
                back += if l.v[0].abs() > 0.6 && l.yaw.x.sin() * l.v[0].signum() < -0.5 { DT } else { 0.0 };
                turned = if t > start && l.v[0] > -0.4 { t - start } else { turned };
            }
            println!("run {run}, called at {start}: on his way back after {turned:.2}s, backwards for {back:.2}s");
            ok &= back < 0.45 && turned < slowest;
        }
    }
    assert!(ok);
}

/// pushed from any side he stays up: a little only moves him, more makes him step, and he comes to rest
#[test]
fn catches_himself() {
    for (i, p) in [0.35f32, 0.9, 1.6, 2.4].iter().enumerate() {
        for j in 0..8 {
            let a = j as f32 * PI / 4.0;
            let mut l = Live::new(0.0, 11 + j);
            for _ in 0..90 {
                l.update(DT, &Ask::default());
            }
            l.push([a.sin() * p, a.cos() * p], 1.0);
            let (mut steps, mut was, mut far) = (0, [true; 2], 0.0f32);
            let (mut last, mut calm, mut calmest) = (0, 0, 0);
            for f in 0..60 * 8 {
                l.update(DT, &Ask::default());
                for k in 0..2 {
                    if was[k] && !l.foot[k].down {
                        steps += 1;
                        last = f;
                    }
                    was[k] = l.foot[k].down;
                }
                calm = if l.on == On::Both && l.v[0].hypot(l.v[1]) < 0.35 { calm + 1 } else { 0 };
                calmest = calmest.max(calm);
                let mid = plus(l.foot[0].at, l.foot[1].at, 1.0).map(|x| x * 0.5);
                far = far.max((l.at[0] - mid[0]).hypot(l.at[1] - mid[1]));
            }
            println!("push {p} from {:.0}: {steps} steps, done after {:.1}s, {far:.2} off his feet, moved {:.2} {:.2}", a.to_degrees(), last as f32 * DT, l.at[0], l.at[1]);
            assert!(calmest > 30 && l.v[0].hypot(l.v[1]) < 1.2, "{p} {j}: never stood still: {calmest} {:?} {:?}", l.on, l.v);
            assert!(l.yaw.x.abs() < 2.2);
            assert!(far < 1.3, "{p} {j}: {far}");
            assert!(i > 0 || steps == 0, "a nudge should only sway him: {steps}");
            assert!(i < 3 || steps > 0);
        }
    }
}

/// once he is on his way, one step is like the next: as long, as quick, and no hurrying in between
#[test]
fn walks_evenly() {
    let mut l = Live::new(0.0, 11);
    let (mut steps, mut slow, mut fast) = (Vec::new(), 9.0f32, 0.0f32);
    let mut last: Option<(f32, f32)> = None;
    for i in 0..60 * 9 {
        let was = l.foot;
        l.update(DT, &Ask { to: Some(60.0), run: false, look: None });
        let t = i as f32 * DT;
        for k in 0..2 {
            if l.foot[k].down && !was[k].down {
                if let (Some((x, at)), true) = (last, t > 2.0) {
                    steps.push((l.foot[k].at[0] - x, t - at));
                }
                last = Some((l.foot[k].at[0], t));
            }
        }
        if t > 2.0 {
            (slow, fast) = (slow.min(l.v[0]), fast.max(l.v[0]));
        }
    }
    let most = |f: fn(&(f32, f32)) -> f32| steps.iter().map(f).fold((9.0f32, 0.0f32), |a, x| (a.0.min(x), a.1.max(x)));
    let (long, time) = (most(|s| s.0), most(|s| s.1));
    println!("{} steps, {long:.2?} long, {time:.2?} s, speed {slow:.2} to {fast:.2}", steps.len());
    assert!(steps.len() > 12 && long.0 > 0.8 && long.1 - long.0 < 0.12 && time.1 - time.0 < 0.06 && fast - slow < 0.2);
}

/// the dizzy spirals turn on his screen like a record: their own middle stays, and they never tip out of it
#[test]
fn spirals_lie_on_the_screen() {
    let f = Figure::load();
    for (p, side) in [("+e.spiral.R", -1.0), ("+e.spiral.L", 1.0)] {
        let n = f.looks(p);
        println!("{p} looks {n:.2?}");
        assert!((len(n) - 1.0).abs() < 1e-3 && n[2] > 0.5 && n[0] * side > 0.02);
    }
}

/// what one sees moves without a jolt: his hips never change their speed all at once while he goes about
#[test]
fn flows() {
    let rig = Rig::of(&Figure::load());
    let mut out = vec![Turn::NONE; rig.at.len()];
    let (mut worst, mut hard, mut n) = (0.0f32, 0, 0);
    let (mut why, mut caught) = (std::collections::BTreeMap::new(), 0);
    for seed in 1..9 {
        let mut l = Live::new(0.0, seed * 577);
        let mut was = [[0.0f32; 3]; 2];
        for i in 0..60 * 24 {
            let to = [6.0, -4.0, 1.5, -1.0][(i / 360) as usize];
            l.update(DT, &Ask { to: Some(to), run: (i / 360) % 2 == 1, look: None });
            l.pose(&rig, &mut out);
            let h = out[rig.hips].at(rig.at[rig.hips]);
            let h = [h[0] + l.at[0], h[1], h[2]];
            if i > 2 {
                let a = len(std::array::from_fn(|k| h[k] - 2.0 * was[1][k] + was[0][k])) / DT;
                worst = worst.max(a);
                if a > 1.1 {
                    println!("JOLT {a:.2} seed {seed} at {:.2}s {:?} t {:.3} y {:.3} vy {:.2} drop {:.3} v {:.2} hips {:.3?} {:.3?} {:.3?}", i as f32 * DT, l.on, l.t, l.y, l.vy, l.drop.x, l.drop.v, was[0], was[1], h);
                }
                if a > 0.9 {
                    hard += 1;
                    *why.entry(format!("{:?}{} t {:.2} runs {} net {}", l.on, if l.want[0].abs() > 0.14 { " going" } else { "" }, (l.t * 20.0).round() / 20.0, l.runs, l.caught > caught)).or_insert(0) += 1;
                }
                caught = l.caught;
                n += 1;
            }
            was = [was[1], h];
        }
    }
    println!("hips change their speed by {worst:.2} at most from one picture to the next, by more than 0.9 in {hard} of {n}: {why:?}");
    assert!(worst < 2.2 && hard * 100 < n);
}

/// pushed too hard he falls, lies there, gets up by himself and stands: always, and without a jerk
#[test]
fn falls_and_gets_up() {
    let rig = Rig::of(&Figure::load());
    let mut out = vec![Turn::NONE; rig.at.len()];
    for j in 0..16 {
        let a = j as f32 * PI / 8.0;
        let mut l = Live::new(0.0, 31 + j);
        for _ in 0..90 {
            l.update(DT, &Ask::default());
        }
        l.push([a.sin() * 3.2, a.cos() * 3.2], 1.0);
        assert!(l.is_down());
        let back = l.down.as_ref().is_some_and(|d| d.back);
        let (mut low, mut up, mut jump) = (0.0f32, None, 0.0f32);
        let mut flat = 0.0f32;
        let mut was: Option<[f32; 3]> = None;
        let mut at = (0.0, None);
        for i in 0..60 * 9 {
            l.update(DT, &Ask::default());
            l.pose(&rig, &mut out);
            low = low.min(l.y);
            // (his back or his belly on the ground)
            flat = flat.max(l.chest[0].x.abs().min(l.hips[0].x.abs()) / 1.25);
            let head = out[rig.hips].then(&out[rig.spine]).then(&out[rig.chest]).then(&out[rig.head]).at(rig.at[rig.head]);
            assert!(head.iter().all(|x| x.is_finite()));
            let head = [head[0] + l.at[0], head[1], head[2]];
            let step = was.map_or(0.0, |w| len(sub(head, w)));
            if step > jump {
                (jump, at) = (step, (i as f32 * DT, l.down.as_ref().map(|d| (d.part, d.t))));
            }
            was = Some(head);
            if up.is_none() && !l.is_down() {
                up = Some(i as f32 * DT);
            }
        }
        println!("from {:.0}: back {back}, up after {up:.1?}s, head {jump:.2} in one picture {at:.2?}, {:?}", a.to_degrees(), l.on);
        assert!(low < -0.28 && flat > 0.95 && up.is_some_and(|u| (2.5..6.5).contains(&u)) && !l.is_down());
        assert!(jump < 0.22 && l.y.abs() < 0.2, "{jump} {}", l.y);
    }
}

/// up, and down again where he meant to; a slow computer changes nothing much
#[test]
fn jumps() {
    for dt in [DT, 0.05] {
        let mut l = Live::new(0.0, 5);
        l.jump(1.2);
        let mut top = 0.0f32;
        for _ in 0..(4.0 / dt) as usize {
            l.update(dt, &Ask::default());
            top = top.max(l.y);
        }
        println!("jumped {top:.2}");
        assert!((0.9..1.4).contains(&top) && l.on == On::Both && l.y.abs() < 0.12, "{top} {:?} {}", l.on, l.y);
    }
}

/// the same wish twice does not give the same steps
#[test]
fn never_twice() {
    let walk = |seed| {
        let mut l = Live::new(0.0, seed);
        (0..60 * 4).map(|_| { l.update(DT, &Ask { to: Some(9.0), run: false, look: None }); l.foot[0].at[0] }).collect::<Vec<_>>()
    };
    let (a, b) = (walk(5), walk(77_777));
    let d = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
    println!("differs by {d:.3}");
    assert!(d > 0.01);
}

/// he never steps off the edge, however he is pushed
#[test]
fn minds_the_edge() {
    let mut l = Live::new(0.0, 9);
    l.floor = [-3.0, 3.0];
    for i in 0..60 * 12 {
        if i == 400 {
            l.push([0.9, 0.0], 1.0);
        }
        l.update(DT, &Ask { to: Some(50.0), run: i < 300, look: None });
        assert!(l.foot.iter().all(|f| f.at[0] < 3.0), "{}: {:?}", i, l.foot.map(|f| f.at));
    }
    println!("stands at {:.2} of 3", l.at[0]);
    assert!(l.at[0] < 3.0);
}

/// twenty minutes of wishes that change all the time, shoves and jumps: he keeps his feet, always
#[test]
fn whatever_comes() {
    let (mut worst, mut deep, mut fast, mut n) = (0.0f32, 0.0f32, 0.0f32, 0);
    let (mut nets, mut jerk, mut falls) = (0, 0.0f32, 0);
    let mut why = std::collections::BTreeMap::new();
    for seed in 1..=20u32 {
        let mut l = Live::new(0.0, seed * 7919);
        l.floor = [-9.0, 9.0];
        let mut r = Live::new(0.0, seed * 104_729);
        let mut ask = Ask::default();
        for i in 0..60 * 60 {
            if r.rand() < 0.012 {
                ask = Ask { to: (r.rand() < 0.75).then(|| r.rand() * 18.0 - 9.0), run: r.rand() < 0.5, look: (r.rand() < 0.5).then(|| [r.rand() * 18.0 - 9.0, r.rand() * 6.0]) };
            }
            if r.rand() < 0.004 {
                l.push([r.rand() * 4.0 - 2.0, r.rand() * 1.2 - 0.6], 1.0);
            }
            if r.rand() < 0.002 {
                l.jump(1.2);
            }
            let (was, v) = (l.caught, l.v);
            l.update(DT, &ask);
            // (nothing jerks him from one picture to the next)
            jerk = jerk.max((l.v[0] - v[0]).hypot(l.v[1] - v[1]));
            if (l.v[0] - v[0]).hypot(l.v[1] - v[1]) > 0.75 {
                println!("JERK stroll {} halt {:?} seed {seed} {:.2}s {:?} t {:.2} down {:?} v {v:.2?} -> {:.2?} at {:.2?} runs {} net {} want {:.2?}", l.walk.on, l.walk.halt, i as f32 * DT, l.on, l.t, l.down.as_ref().map(|d| (d.part, d.t)), l.v, l.at, l.runs, l.caught > was, l.want);
            }
            nets += u32::from(l.caught > was);
            if l.caught > was {
                *why.entry(format!("{} going {} runs {} saving {}", match l.on { On::One(_) => "one foot".into(), o => format!("{o:?}") }, l.want[0].abs() > 0.14, l.runs, l.save > 0.0)).or_insert(0) += 1;
            }
            let mid = plus(l.foot[0].at, l.foot[1].at, 1.0).map(|x| x * 0.5);
            if l.is_down() {
                falls += 1;
                continue;
            }
            let off = (l.at[0] - mid[0]).hypot(l.at[1] - mid[1]);
            assert!(off < 2.2 && l.at[0].abs() < 9.9, "{seed} {:.2}: {off} {:?} {:?}", i as f32 * DT, l.at, l.on);
            worst = worst.max(off);
            deep = deep.max(l.at[1].abs());
            fast = fast.max(l.v[0].hypot(l.v[1]));
            n += 1;
        }
    }
    println!("{n} pictures: {worst:.2} off his feet at most, {deep:.2} towards or away from you, {fast:.2} fast; the net caught him in {:.2} % of them", nets as f32 / n as f32 * 100.0);
    println!("down for {:.1} % of the time", falls as f32 / (n + falls) as f32 * 100.0);
    println!("pictures: largest change of speed in one {jerk:.2}; by kind {why:?}");
    assert!(deep < 2.5 && fast < 7.0 && jerk < 1.0 && (nets as f32) < n as f32 * 0.08);
}

#[test]
#[ignore]
fn trace() {
    let v = |n: &str, d: f32| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let mut l = Live::new(0.0, 3);
    let mut on = l.on;
    let (to, run, px, pz) = (v("TO", 0.0), v("RUN", 0.0) > 0.0, v("PX", 0.0), v("PZ", 0.0));
    for i in 0..(v("SECS", 6.0) * 60.0) as i32 {
        if i == 90 && px.hypot(pz) > 0.0 {
            l.push([px, pz], 1.0);
        }
        l.update(DT, &Ask { to: (to != 0.0).then_some(to), run, look: None });
        if (l.on != on || i % 8 == 0) && i as f32 * DT >= v("FROM", 0.0) {
            println!("{:.2} {:?} yaw {:.2} at {:.2} {:.2} v {:.2} {:.2} want {:.2} {:.2} feet {:.2} {:.2} | {:.2} {:.2} y {:.2}", i as f32 * DT, l.on, l.yaw.x, l.at[0], l.at[1], l.v[0], l.v[1], l.want[0], l.want[1], l.foot[0].at[0], l.foot[0].at[1], l.foot[1].at[0], l.foot[1].at[1], l.y);
        }
        on = l.on;
    }
}

/// `cargo test film -- --ignored`: draws the film with this very build
#[test]
#[ignore]
fn film() {
    if let Ok(to) = std::env::var("FILM") {
        crate::live_film::run(std::path::Path::new(&to), 60);
    }
}

/// where the parts of him are, picture by picture, to lay next to an animator's
#[test]
#[ignore]
fn parts() {
    let v = |n: &str, d: f32| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let rig = Rig::of(&Figure::load());
    let mut out = vec![Turn::NONE; rig.at.len()];
    let mut l = Live::new(0.0, 3);
    for i in 0..(v("SECS", 6.0) * 60.0) as i32 {
        if i == 90 && v("PX", 0.0) != 0.0 {
            l.push([v("PX", 0.0), 0.0], 1.0);
        }
        l.update(DT, &Ask { to: (v("TO", 0.0) != 0.0).then_some(v("TO", 0.0)), run: v("RUN", 0.0) > 0.0, look: None });
        if i % 2 == 0 {
            l.pose(&rig, &mut out);
            let hips = out[rig.hips];
            let chest = hips.then(&out[rig.spine]).then(&out[rig.chest]);
            let head = chest.then(&out[rig.head]);
            print!("P {:.3}", i as f32 * DT);
            let limb = |a: Turn, b: [usize; 3]| a.then(&out[b[0]]).then(&out[b[1]]).then(&out[b[2]]).at(rig.at[b[2]]);
            for p in [hips.at(rig.at[rig.hips]), chest.at(rig.at[rig.chest]), head.at([0.0, 1.0, 0.0]), limb(chest, rig.arm[0]), limb(chest, rig.arm[1]), limb(hips, rig.leg[0]), limb(hips, rig.leg[1])] {
                print!(" {:.4} {:.4} {:.4}", p[0] + l.at[0], p[1], p[2]);
            }
            println!();
        }
    }
}

/// `DESK=folder`: a film of him on a made-up desktop
#[test]
#[ignore]
fn desk() {
    crate::live_film::desk(std::path::Path::new(&std::env::var("DESK").unwrap_or_else(|_| "desk".into())));
}

/// Between any two poses he keeps his size: no leg grows, no foot goes through the floor.
#[test]
fn halfway_he_keeps_his_shape() {
    let rig = Rig::of(&Figure::load());
    let mut poses: Vec<Vec<Turn>> = Vec::new();
    for to in [-30.0f32, 0.0, 30.0] {
        for i in 0..4u32 {
            let mut l = Live::new(0.0, 7 + i);
            for _ in 0..90 + i * 9 {
                l.update(1.0 / 60.0, &Ask { to: Some(to), run: i % 2 == 1, look: None });
            }
            let mut v = vec![Turn::NONE; rig.at.len()];
            l.pose(&rig, &mut v);
            poses.push(v);
        }
    }
    let (mut low, mut long, mut ends) = (0.0f32, 0.0f32, 0.0f32);
    for a in &poses {
        for b in &poses {
            for k in 0..=10 {
                let mut o = b.clone();
                rig.between(a, &mut o, k as f32 / 10.0);
                for [th, sn, ft] in rig.leg {
                    let x = &rig.at;
                    let t = o[rig.hips].then(&o[th]);
                    let s = t.then(&o[sn]);
                    let f = s.then(&o[ft]);
                    long = long.max(len(sub(s.at(x[ft]), t.at(x[th]))) / (len(sub(x[sn], x[th])) + len(sub(x[ft], x[sn]))));
                    low = low.min(f.at(x[ft])[1] - x[ft][1]);
                    if k == 10 {
                        let e = b[rig.hips].then(&b[th]).then(&b[sn]).then(&b[ft]);
                        ends = ends.max(len(sub(e.at(x[ft]), f.at(x[ft]))));
                    }
                }
            }
        }
    }
    println!("at most {long:.2} times as long, {low:.2} under the floor, {ends:.3} off at the end");
    assert!(long < 1.36 && low > -0.12 && ends < 0.01);
}

/// (GAITS=dir) His walks, and how he stands about, as pictures: `PART` 0 to 6.
#[test]
#[ignore]
fn gaits_film() {
    let Ok(out) = std::env::var("GAITS") else { return };
    crate::live_film::gaits(std::path::Path::new(&out));
}

/// However he feels: he gets there, no foot slides, and he stands; and standing about he stays where he is.
#[test]
fn walks_by_mood() {
    for m in [Mood::Plain, Mood::Happy, Mood::Proud, Mood::Easy, Mood::Tired, Mood::Sneaky] {
        for seed in 0..4 {
            let mut l = Live::new(0.0, 5 + seed * 3);
            l.feeling(m);
            let (mut slid, mut at) = (0.0f32, None);
            for i in 0..60 * 34 {
                let to = if i < 60 * 17 { 8.0 } else { -3.0 };
                let was = l.foot;
                l.update(DT, &Ask { to: Some(to), run: false, look: None });
                for k in 0..2 {
                    if was[k].down && l.foot[k].down && l.foot[k].since > DT {
                        slid = slid.max((l.foot[k].at[0] - was[k].at[0]).hypot(l.foot[k].at[1] - was[k].at[1]));
                    }
                }
                if (l.at[0] - 8.0).abs() < 0.65 && at.is_none() {
                    at = Some(i as f32 * DT);
                }
                assert!(!l.is_down() && l.y > -0.7 && l.y < 0.35 && l.scare.x < 0.9, "{m:?} {i}: y {:.2} scare {:.2}", l.y, l.scare.x);
            }
            println!("{m:?}: there after {at:?}, slid {slid:.4}, at {:.2}", l.at[0]);
            assert!(at.is_some() && (l.at[0] + 3.0).abs() < 0.65 && slid < 0.002 && l.v[0].abs() < 0.4, "{m:?} {seed}: at {:.2}", l.at[0]);
            l.idles(true);
            let mut did = std::collections::HashSet::new();
            for _ in 0..60 * 60 {
                l.update(DT, &Ask::default());
                did.insert(l.habit.kind);
                assert!(!l.is_down() && (l.at[0] + 3.0).abs() < 1.2 && l.scare.x < 0.9, "{m:?} standing: {:.2}", l.at[0]);
            }
            assert!(did.len() > 3, "{m:?} only ever did {did:?}");
        }
    }
}

/// (HANDS=dir) Each thing he does with his hands, as pictures: `PART` of `MANY`.
#[test]
#[ignore]
fn hands_film() {
    let Ok(out) = std::env::var("HANDS") else { return };
    crate::live_film::hands(std::path::Path::new(&out));
}

/// Fond of you, cross, banging his head: no foot slides under him, no two times are the same, and he ends
/// on his feet, also when he is called away, bumped into or picked up in the middle of it.
#[test]
fn feelings_come_and_go() {
    for act in [Act::Love, Act::Angry, Act::Bang, Act::Draw, Act::Inspect, Act::Peek, Act::Surf] {
        let mut ends = Vec::new();
        for n in 0..16u32 {
            let mut l = Live::new(0.0, 11 + n * 5);
            let (mut slid, mut left, mut calm) = (0.0f32, 0.0f32, 0);
            let cut = [f32::MAX, 1.3, 2.9, 4.1][n as usize % 4];
            for i in 0..60 * 12 {
                let t = i as f32 * DT - 0.5;
                let on = t >= 0.0 && t < cut.min(7.4);
                let aim = matches!(act, Act::Draw | Act::Inspect | Act::Peek).then(|| [1.2 + 0.4 * (t * 1.3).sin(), 1.8 + 0.4 * (t * 1.7).cos()]);
                l.does(if on { act } else { Act::No }, t.max(0.0), aim, i % 29 == 0, DT);
                let (was, high) = (l.foot.map(|f| f.at), l.foot.map(|f| f.high));
                if n % 8 == 5 && i == 108 {
                    l.push([0.9, 0.0], 1.0);
                }
                l.update(DT, &Ask { to: (n % 4 == 2 && t > cut).then_some(3.0), run: false, look: None });
                for k in 0..2 {
                    if on && n % 4 == 0 && l.foot[k].high < 0.015 && high[k] < 0.015 {
                        slid = slid.max((l.foot[k].at[0] - was[k][0]).hypot(l.foot[k].at[1] - was[k][1]));
                    }
                }
                if n % 4 == 0 && (t - 5.0).abs() < 0.01 {
                    left = l.chest[2].x + l.hips[1].x * 3.0 + l.head[1].x;
                }
                // (a small step to stand better is his own affair)
                calm += i32::from(t > 9.5 && l.on == On::Both && l.v[0].abs() < 0.4);
                assert!(!(t > 9.5 && l.is_down()) && l.at[0].is_finite() && l.y > -0.65 && l.y < 0.35, "{act:?} {n} {t:.2}: y {:.2}", l.y);
            }
            assert!(calm > 30, "{act:?} {n}: {calm} {}", l.say());
            assert!(slid < 0.02, "{act:?} {n}: a foot slid {slid:.3}");
            if n % 4 == 0 {
                ends.push(left);
            }
        }
        assert!((0..ends.len()).all(|i| (0..i).all(|j| (ends[i] - ends[j]).abs() > 1e-3)), "{act:?} always the same: {ends:?}");
    }
}

/// In your hand: his legs come after, he folds his arms in the end, and lands on his feet.
#[test]
fn held_he_swings() {
    let rig = Rig::of(&Figure::load());
    let mut out = vec![Turn::NONE; rig.at.len()];
    for seed in 0..6 {
        let mut l = Live::new(0.0, 3 + seed);
        for _ in 0..30 {
            l.update(DT, &Ask::default());
        }
        l.held([0.0; 2]);
        l.update(DT, &Ask::default());
        assert!(l.scared() > 0.45);
        let mut worst = 0.0f32;
        for i in 0..60 * 9 {
            let t = i as f32 * DT;
            let v = if t < 3.0 { [(t * 6.0).sin() * 70.0, (t * 9.0).cos() * 60.0] } else { [0.0; 2] };
            l.held(v);
            l.update(DT, &Ask::default());
            l.pose(&rig, &mut out);
            for p in rig.leg {
                let f = out[rig.hips].then(&out[p[0]]).then(&out[p[1]]).then(&out[p[2]]).at(rig.at[p[2]]);
                worst = worst.max((f[0] - rig.at[p[2]][0]).abs());
                assert!(f[1] < rig.at[p[2]][1] + 1.2 && f[1] > rig.at[p[2]][1] - 0.4, "{seed} {t:.2} {f:?}");
            }
        }
        assert!(worst > 0.25 && worst < 1.3, "his legs swung {worst:.2}");
        assert_eq!(l.face(), 4);
        for _ in 0..20 {
            l.fly([2.0, -8.0], 0.0);
            l.update(DT, &Ask::default());
        }
        l.touch(false);
        for _ in 0..180 {
            l.update(DT, &Ask::default());
        }
        assert!(l.on == On::Both && !l.is_down() && l.y.abs() < 0.15 && l.foot.iter().all(|f| f.high < 0.02), "{seed}: {}", l.say());
    }
}

/// (FEEL=dir) Fond, cross, banging his head, held: `PART` of `MANY`.
#[test]
#[ignore]
fn feel_film() {
    let Ok(out) = std::env::var("FEEL") else { return };
    crate::live_film::feel(std::path::Path::new(&out));
}

/// (DOES=dir) He draws, writes, peeks, looks closely, surfs: `PART` of `MANY`.
#[test]
#[ignore]
fn does_film() {
    let Ok(out) = std::env::var("DOES") else { return };
    crate::live_film::does(std::path::Path::new(&out));
}

/// (TALK=dir) He tells you something: `PART` of `MANY`.
#[test]
#[ignore]
fn talk_film() {
    let Ok(out) = std::env::var("TALK") else { return };
    crate::live_film::talk(std::path::Path::new(&out));
}

/// Hanging from the pointer, up a window and pushing at one: each ends with him on his feet, and a quick
/// pointer shakes him off at once.
#[test]
fn what_he_grabs_he_lets_go() {
    use crate::pet::{Ground, Pet, Soul, Spot, World};
    let anims = crate::anim::all(150.0);
    let dt = 1.0 / 60.0;
    let win = Ground { y: 600.0, x0: 900.0, x1: 1500.0, id: 7, kind: Spot::Window, bottom: 960.0, wall_l: Some(900.0), wall_r: Some(1500.0) };
    let mut hung = 0;
    for n in 0..24u64 {
        let mut p = Pet::new(&anims, 170.0, 1.0, 500.0 + 12.0 * n as f32, 999.0, Soul { opens_folders: false, ..Soul::roll(n + 3) });
        p.seed(n * 7 + 1);
        let mut cursor = (560.0f32, 760.0f32);
        let (mut off, mut was) = (0.0f32, false);
        for i in 0..60 * 24 {
            if i == 180 {
                p.errand_start();
                match n % 3 {
                    0 => p.hang_on(p.x + 40.0, p.y - 260.0),
                    1 => assert!(p.game_climb(&win, 0.0, &World { ledges: vec![win], ..world(cursor) })),
                    _ => assert!(p.shove(&World { ledges: vec![win], ..world(cursor) })),
                }
                if n % 3 == 0 {
                    cursor = (p.x + 40.0, p.y - 260.0);
                }
            }
            if p.hangs() {
                hung += u32::from(!was);
                off += dt;
                if n % 2 == 1 && off > 1.0 {
                    cursor.0 += 60.0; // (you take it away)
                }
            }
            assert!(!(was && !p.hangs()) || off < 9.0);
            assert!(n % 2 == 0 || off < 2.2, "{n}: he hangs on");
            was = p.hangs();
            p.update(&anims, &World { ledges: vec![win], ..world(cursor) }, dt);
            assert!(p.x.is_finite() && p.y.is_finite() && p.y < 1001.0, "{n}: {} {}", p.x, p.y);
        }
        assert!(p.can_play() && !p.hangs() && !p.climbs() && p.waits(), "{n}: {}", p.status());
        assert!(n % 3 != 1 || p.on_what() == Some(7), "{n}: not up there");
    }
    assert!(hung >= 7, "{hung}");

    fn world(cursor: (f32, f32)) -> World {
        World {
            floor: Ground::floor(1000.0, 0.0, 1900.0), ledges: vec![], caret: None, cursor, user_idle: 5.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        }
    }
}
