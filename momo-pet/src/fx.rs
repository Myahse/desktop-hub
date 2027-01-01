//! Everything around Momo that isn't Momo: the things he holds (a broom, a fishing rod, a tiny
//! laptop...), dust, sparks, bubbles and confetti, signs above his head, and things that fly
//! across the screen. His own pictures are never touched; all of this is drawn on top.
//!
//! The little pictures are written out here as letters, one letter per art pixel, and shown at
//! the same zoom as he is.

use crate::anim::Frame;
use crate::draw::{Canvas, Place};
use std::collections::HashMap;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

fn colour(c: char) -> u32 {
    match c {
        'k' => 0xff2a1a22, // outline
        'w' => 0xfffff6e8,
        'g' => 0xffb9bfca,
        'd' => 0xff6b7280,
        'r' => 0xffe5484d,
        'o' => 0xfff5923e,
        'y' => 0xffffd65c,
        'l' => 0xff63c667,
        'e' => 0xff2f8a4c,
        'c' => 0xff7fd8f7,
        'b' => 0xff3d8be8,
        'n' => 0xff17375e,
        'p' => 0xffff8fb8,
        'v' => 0xffa57bea,
        't' => 0xffa9713f,
        's' => 0xffdcb878,
        'a' => 0x90b4a89c, // dust, see-through (premultiplied below)
        'u' => 0x70bfe9ff, // a bubble's skin
        _ => 0,
    }
}

const ART: &[(&str, &str)] = &[
    ("heart", ".pp.pp./ppppppp/pwppppp/ppppppp/.ppppp./..ppp../...p..."),
    ("star", "...y.../...y.../.yywyy./yywwwyy/.yywyy./...y.../...y..."),
    ("zed", "vvvv/..v./.v../vvvv"),
    ("steam", ".aa./aaaa/.aa."),
    ("wow", ".yy./.yy./.yy./.yy./..../.yy."),
    ("spark", ".y./ywy/.y."),
    ("dust", ".aa./aaaa/aaaa/.aa."),
    ("puff", "..aaa../.aaaaa./aaaaaaa/aaaaaaa/.aaaaa."),
    ("drop", "..c../.ccc./.cwc./.ccc./..c.."),
    ("note", "..vvvv/..v..v/..v..v/.vv.vv/vvvvvv/.v..v."),
    ("zero", ".ll./l..l/l..l/l..l/.ll."),
    ("one", ".l./ll./.l./.l./lll"),
    ("bubble", "..uuu../.u...u./u.w...u/u.....u/u.....u/.u...u./..uuu.."),
    ("bulb", "..yyyy../.yywwyy./yywwwyyy/yywwyyyy/yyyyyyyy/.yyyyyy./..yooy../..gddg../..dggd../...dd..."),
    ("ask", ".yyy./yy.yy/...yy/..yy./..y../...../..y.."),
    ("ball", "..www../.wgwww./wwwgwww/wgwwwgw/wwwgwww/.wgwww./..www.."),
    ("leaf", "..ll/.lel/lel./l..."),
    ("snow", "..ww../.wwww./wwwwwg/wwwwwg/.wwgg./..gg.."),
    ("bolt", "...yy/..yy./.yyyy/...yy/..yy./.yy../.y..."),
    ("conf_r", "rr/rr"),
    ("conf_b", "bb/bb"),
    ("conf_y", "yy/yy"),
    ("conf_l", "ll/ll"),
    ("broom", "..........tt/.........tt./........tt../.......tt.../......tt..../.....tt...../...rrt....../..ssrr....../.ssssr....../sssss......./ssss......../sss........."),
    ("glass", "..kkkkk..../.kuuuuuk.../kuwwuuuuk../kuwuuuuuk../kuuuuuuuk../kuuuuuuuk../.kuuuuuk.../..kkkkktt../........ttt./.........ttt/..........tt"),
    ("laptop", ".kkkkkkkkkkkkk./.knnnnnnnnnnnk./.knlllnnnnnnnk./.knnnllllnnnnk./.knllnnnnnnnnk./.knnnlllllnnnk./.knnnnnnnnnnnk./.kkkkkkkkkkkkk./ggggggggggggggg/gdgdgdgdgdgdgdg/ggggggggggggggg"),
    ("rod", "...........ttt./..........tt..w/.........tt...w/........tt....w/.......tt.....w/......tt......w/.....tt.......w/....tt........w/...tt.........w/..tt..........w/.tt..........rr/tt...........ww"),
    ("fish", "...bbbb...b/.bbccccb.bb/bwkcccccbbb/bccccccccbb/.bbccccb.bb/...bbbb...b"),
    ("seed", "........../........../........../........../....l...../...ll...../.tttttttt./..tooooot./..toooot../..tttttt.."),
    ("sprout", "........../........../...ll.ll../...lelel../....le..../....e...../.tttttttt./..tooooot./..toooot../..tttttt.."),
    ("flower", "...pp.pp../..ppyypp../...pyyp.../..pp.pp.../.ll.e.ll../..llell.../.tttttttt./..tooooot./..toooot../..tttttt.."),
    ("camera", "....dddd..../kkkkkkkkkkkk/kddddddddryk/kddkkkkkdddk/kddkcwckkddk/kddkcccckddk/kddkkcckkddk/kddddkkddddk/kkkkkkkkkkkk"),
    ("hammer", ".kkkkkkk../kgggggggk./kggggggggk/kkkkkkkkk./...tt...../...tt...../...tt...../...tt...../...tt...../...tt....."),
    ("low", ".kkkkkkkkkk../kwwwwwwwwwk./krrwwwwwwwkk/krrwwwwwwwkk/krrwwwwwwwkk/kwwwwwwwwwk./.kkkkkkkkkk.."),
    ("full", ".kkkkkkkkkk../kwwwwwwwwwk./kllllllllwkk/klllyllllwkk/kllllllllwkk/kwwwwwwwwwk./.kkkkkkkkkk.."),
    ("plug", "..kk..kk../..gg..gg../.kkkkkkkk./.kwwwwwwk./.kwwwwwwk./..kwwwwk../...kkkk.../....kk..../....kk...."),
    ("nowifi", "r..kkkkkk...../.rkk....kk..../.kr......kk.../k..rkkkk..k.../...krr..kk..../..k..rr..k..../.....krr......./....k..rr....../......kkrr...../......kk.rr...."),
    ("wifi", "...bbbbbb.../.bbb....bbb./bb........bb/...bbbbbb.../..bb....bb../............/.....bb...../.....bb....."),
    ("mail", "kkkkkkkkkkkkk/kwkwwwwwwwkwk/kwwkwwwwwkwwk/kwwwkwwwkwwwk/kwwwwkwkwwwwk/kwwwwwrwwwwwk/kwwwwwwwwwwwk/kkkkkkkkkkkkk"),
    ("fan", "....kkkk..../..kkcccckk../.kccwccccck./.kcwwkcwwck./kcccwkkwwcck/kcckkkkkwcck/kccwwkkcccck/.kcwwckwwck./.kcccccwwck./..kkcccckk../....kkkk..../....dddd..../..dddddddd.."),
    ("pencil", ".........pp./........pppp/.......gppp./......yyg.../.....yyyy.../....yyyy..../...yyyy...../..yyyy....../.syyy......./.sss......../ks.........."),
    ("clock", "...kkkkkk.../.kkwwkwwkk../.kwwwkwwwk../kwwwwkwwwwk./kwwwwkwwwwk./kwwwwkkkkwk./kwwwwwwwwwk./.kwwwwwwwk../.kkwwwwwkk../...kkkkk..../..kk...kk..."),
    ("scope", "..........kk/........kkgk/......kkggk./....kkggkk../..kkggkk..../.kggkk....../.kkkk......./...kk......./..k.k......./.k...k....../k.....k....."),
    ("wand", "y...y....../..y......../.ywy......./..y.k....../y...kk...../.....kk..../......kk.../.......kk../........kk.") ,
    ("umbrella", ".....r...../..rrrrrrr../.rrwrrrwrr./rrrwrrrwrrr/r..r.t.r..r/.....t...../.....t...../.....t...../.....t...../...t.t...../...ttt....."),
    ("cloud", "....ggg....../..gggggggg.../.ggggggggggg./ggggggggggggg/.ddddddddddd."),
    ("box", "ssssssssssss/skkkkkkkkkks/tttttyytttts/ttttttttttts/ttttttttttts/ttttttttttts/ttttttttttts/tttttttttttt"),
    ("speaker", "....kk..b.../..kkwk...b../kkwwwk.b..b./kwwwwk..b.b./kwwwwk..b.b./kkwwwk.b..b./..kkwk...b../....kk..b..."),
    ("bin", ".kkkkkkkkk./kgggggggggk/.kkkkkkkkk./.kdgdgdgdk./.kdgdgdgdk./.kdgdgdgdk./.kdgdgdgdk./.kdgdgdgdk./.kdgdgdgdk./..kkkkkkk.."),
    ("rocket", "...rr.../..rrrr../..wwww../..wccw../..wccw../..wwww../.rwwwwr./rrwwwwrr/r..oo..r/...yy.../....o..."),
    ("kite", "....rr....../...rryy...../..rrryyy..../.rrrryyyy.../rrrrryyyyy../.bbbblllll../..bbbllll.../...bblll..../....bll...../.....l....../.....k....../......k...../.....k......"),
];

/// How a thing he holds moves.
#[derive(Clone, Copy, PartialEq)]
pub enum Move {
    Still,
    /// to and fro (a broom, a pencil)
    Sweep,
    /// up slowly, down hard
    Bang,
    Bob,
    /// over his head
    Above,
    /// grows: this picture, then the next ones
    Grow(&'static [&'static str]),
}

/// How the small stuff comes out of it.
#[derive(Clone, Copy, PartialEq)]
pub enum Flow {
    Rise,
    Spray,
    Rain,
    /// from all over him
    Around,
}

/// A little scene of his: what he does, what he holds, what flies around.
pub struct Scene {
    pub name: &'static str,
    /// (animation, seconds; 0: once)
    pub steps: &'static [(&'static str, f32)],
    pub prop: Option<(&'static str, Move)>,
    pub flow: Option<(&'static [&'static str], f32, Flow)>,
    /// what bursts out at the end
    pub end: &'static [&'static str],
}

pub const CONFETTI: &[&str] = &["conf_r", "conf_b", "conf_y", "conf_l", "star"];

pub const SCENES: &[Scene] = &[
    // ---- you were rude
    Scene { name: "sulk", steps: &[("angry", 0.0)], prop: None, flow: None, end: &[] },
    // ---- he draws on the desktop (the drawing: flight.rs)
    Scene { name: "doodle", steps: &[("think", 0.0), ("play", 0.0), ("play", 0.0), ("happy", 0.0)], prop: Some(("pencil", Move::Sweep)), flow: None, end: &["star"] },
    // ---- by himself, when nothing happens
    Scene { name: "sweep", steps: &[("stand_up", 0.0), ("walk", 5.0), ("happy", 0.0)], prop: Some(("broom", Move::Sweep)), flow: Some((&["dust", "puff"], 0.13, Flow::Spray)), end: &["star"] },
    Scene { name: "code", steps: &[("sit_down", 0.0), ("read", 9.0), ("happy", 0.0)], prop: Some(("laptop", Move::Still)), flow: Some((&["zero", "one"], 0.22, Flow::Rise)), end: &["bulb"] },
    Scene { name: "fish", steps: &[("sit_down", 0.0), ("sit", 6.0), ("surprised", 0.0), ("happy", 0.0)], prop: Some(("rod", Move::Bob)), flow: Some((&["drop"], 0.9, Flow::Spray)), end: &["fish", "drop", "drop"] },
    Scene { name: "garden", steps: &[("sniff", 0.0), ("sit_down", 0.0), ("sit", 6.0), ("love", 0.0)], prop: Some(("seed", Move::Grow(&["seed", "sprout", "flower"]))), flow: Some((&["drop"], 0.35, Flow::Rain)), end: &["heart", "leaf"] },
    Scene { name: "bubbles", steps: &[("sit_down", 0.0), ("bop", 7.0), ("play", 0.0)], prop: None, flow: Some((&["bubble"], 0.3, Flow::Rise)), end: &["bubble"] },
    Scene { name: "fix", steps: &[("think", 0.0), ("scratch", 1.0), ("bop", 4.0), ("happy", 0.0)], prop: Some(("hammer", Move::Bang)), flow: Some((&["spark"], 0.16, Flow::Spray)), end: &["star"] },
    Scene { name: "explore", steps: &[("look_around", 2.5), ("sniff", 0.0), ("surprised", 0.0)], prop: Some(("glass", Move::Sweep)), flow: Some((&["ask"], 1.1, Flow::Rise)), end: &["bulb"] },
    Scene { name: "stars", steps: &[("sit_down", 0.0), ("look_around", 5.0), ("love", 0.0)], prop: Some(("scope", Move::Bob)), flow: Some((&["star", "spark"], 0.5, Flow::Rain)), end: &["star"] },
    Scene { name: "photo", steps: &[("look_around", 1.5), ("happy", 0.0), ("wave", 0.0)], prop: Some(("camera", Move::Bob)), flow: None, end: &["star", "spark"] },
    Scene { name: "magic", steps: &[("think", 0.0), ("happy", 0.0), ("surprised", 0.0), ("love", 0.0)], prop: Some(("wand", Move::Sweep)), flow: Some((&["spark", "star"], 0.12, Flow::Around)), end: CONFETTI },
    Scene { name: "kite", steps: &[("happy", 0.0), ("look_around", 6.0), ("happy", 0.0)], prop: Some(("kite", Move::Above)), flow: Some((&["leaf"], 0.5, Flow::Spray)), end: &["leaf"] },
    Scene { name: "snowball", steps: &[("play", 0.0), ("play", 0.0), ("happy", 0.0)], prop: Some(("snow", Move::Bob)), flow: Some((&["snow"], 0.4, Flow::Around)), end: &["snow"] },
    Scene { name: "rain", steps: &[("surprised", 0.0), ("sit_down", 0.0), ("sit", 5.0), ("stand_up", 0.0)], prop: Some(("umbrella", Move::Above)), flow: Some((&["drop"], 0.08, Flow::Rain)), end: &["drop"] },
    // ---- what happens on the computer
    Scene { name: "plugged", steps: &[("surprised", 0.0), ("happy", 0.0), ("dance", 0.0)], prop: Some(("plug", Move::Bob)), flow: Some((&["bolt", "spark"], 0.15, Flow::Around)), end: &["bolt"] },
    Scene { name: "unplugged", steps: &[("surprised", 0.0), ("look_around", 2.0)], prop: Some(("plug", Move::Sweep)), flow: None, end: &["puff"] },
    Scene { name: "low_battery", steps: &[("surprised", 0.0), ("yawn", 2.0), ("lie_down", 0.0), ("sleep", 5.0), ("wake", 0.0)], prop: Some(("low", Move::Above)), flow: Some((&["drop"], 0.6, Flow::Rise)), end: &["puff"] },
    Scene { name: "full_battery", steps: &[("happy", 0.0), ("dance", 0.0)], prop: Some(("full", Move::Above)), flow: Some((&["bolt"], 0.3, Flow::Around)), end: CONFETTI },
    Scene { name: "hot", steps: &[("surprised", 0.0), ("sit_down", 0.0), ("bop", 6.0), ("stand_up", 0.0)], prop: Some(("fan", Move::Bob)), flow: Some((&["drop"], 0.25, Flow::Around)), end: &["puff"] },
    Scene { name: "offline", steps: &[("surprised", 0.0), ("look_around", 4.0), ("think", 0.0)], prop: Some(("nowifi", Move::Above)), flow: Some((&["ask"], 0.9, Flow::Rise)), end: &["puff"] },
    Scene { name: "online", steps: &[("happy", 0.0), ("wave", 0.0)], prop: Some(("wifi", Move::Above)), flow: None, end: CONFETTI },
    Scene { name: "copied", steps: &[("sniff", 1.2), ("happy", 0.0)], prop: Some(("pencil", Move::Sweep)), flow: None, end: &["star"] },
    Scene { name: "mail", steps: &[("surprised", 0.0), ("wave", 0.0), ("happy", 0.0)], prop: Some(("mail", Move::Above)), flow: None, end: &["heart", "star"] },
    Scene { name: "hour", steps: &[("surprised", 0.0), ("wave", 0.0), ("bop", 2.5)], prop: Some(("clock", Move::Bob)), flow: Some((&["note"], 0.4, Flow::Rise)), end: &["star"] },
    Scene { name: "caught", steps: &[("happy", 0.0), ("sniff", 1.2)], prop: Some(("box", Move::Still)), flow: None, end: CONFETTI },
    // ---- what you ask for
    Scene { name: "launch", steps: &[("surprised", 0.0), ("happy", 0.0), ("wave", 0.0)], prop: None, flow: None, end: &["star"] },
    Scene { name: "loud", steps: &[("surprised", 0.0), ("bop", 2.5)], prop: Some(("speaker", Move::Bob)), flow: Some((&["note"], 0.2, Flow::Rise)), end: &["note"] },
    Scene { name: "quiet", steps: &[("sit_down", 0.0), ("yawn", 1.2)], prop: Some(("speaker", Move::Still)), flow: None, end: &["puff"] },
    Scene { name: "cheese", steps: &[("happy", 0.0), ("wave", 0.0)], prop: Some(("camera", Move::Bob)), flow: None, end: &["star", "spark", "star"] },
    Scene { name: "ring", steps: &[("surprised", 0.0), ("wave", 0.0), ("surprised", 0.0), ("dance", 0.0)], prop: Some(("clock", Move::Sweep)), flow: Some((&["note", "bolt"], 0.12, Flow::Around)), end: CONFETTI },
    Scene { name: "report", steps: &[("think", 0.0), ("read", 3.0), ("happy", 0.0)], prop: Some(("laptop", Move::Still)), flow: Some((&["zero", "one"], 0.2, Flow::Rise)), end: &["bulb"] },
    Scene { name: "check", steps: &[("surprised", 0.0), ("look_around", 2.0), ("sniff", 0.0), ("wave", 0.0)], prop: Some(("glass", Move::Sweep)), flow: Some((&["zero", "one"], 0.25, Flow::Rise)), end: &["bulb"] },
    Scene { name: "party", steps: &[("happy", 0.0), ("dance", 0.0), ("love", 0.0)], prop: None, flow: Some((CONFETTI, 0.06, Flow::Around)), end: CONFETTI },
];

pub fn scene(name: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|s| s.name == name)
}

struct Bit {
    pic: &'static str,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// how much it falls
    g: f32,
    age: f32,
    life: f32,
}

/// Where he is, for what is drawn around him (screen pixels).
#[derive(Clone, Copy)]
pub struct Spot {
    pub feet: (f32, f32),
    pub head: (f32, f32),
    /// +1: he looks to the right
    pub side: f32,
    pub body: f32,
}

pub struct Fx {
    art: HashMap<&'static str, Frame>,
    bits: Vec<Bit>,
    unit: f32,
    now: Option<(&'static Scene, f32)>,
    /// what he holds outside of a scene (errands), and what comes out of it: set every frame
    pub hold: Option<(&'static str, Move)>,
    pub spray: Option<(&'static [&'static str], f32, Flow)>,
    /// the side things are held on, gliding over when he turns
    side: f32,
    held_for: f32,
    next: f32,
    sign: Option<(String, Frame, f32)>,
    flyers: Vec<Flyer>,
    rng: u32,
    t: f32,
}

impl Fx {
    pub fn new(unit: f32) -> Fx {
        let z = (unit.round() as usize).max(1);
        let art = ART.iter().map(|(n, a)| (*n, picture(a, z))).collect();
        Fx { art, bits: vec![], unit, now: None, hold: None, spray: None, side: 1.0, held_for: 0.0, next: 0.0, sign: None, flyers: vec![], rng: 0x9E37_79B9, t: 0.0 }
    }

    pub fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn play(&mut self, s: &'static Scene) {
        self.now = Some((s, 0.0));
        self.next = 0.0;
    }

    /// Something is drawn around him now.
    pub fn showing(&self) -> bool {
        self.now.is_some() || self.hold.is_some() || self.spray.is_some() || self.sign.is_some() || !self.bits.is_empty()
    }

    pub fn playing(&self) -> bool {
        self.now.is_some()
    }

    /// He was picked up, or something more important came.
    pub fn stop(&mut self) {
        self.now = None;
        self.hold = None;
        self.spray = None;
    }

    /// Nothing of his stays on the screen, nor what is still flying.
    pub fn clear(&mut self) {
        self.stop();
        self.sign = None;
        self.bits.clear();
        self.flyers.clear();
    }

    /// A small sign above his head for a while.
    pub fn sign(&mut self, text: &str, secs: f32) {
        if self.sign.as_ref().is_some_and(|s| s.0 == text) {
            self.sign.as_mut().unwrap().2 = secs;
        } else if let Some(f) = words(text, self.unit) {
            self.sign = Some((text.to_string(), f, secs));
        }
    }

    pub fn bit(&mut self, pic: &'static str, at: (f32, f32), v: (f32, f32), g: f32, life: f32) {
        if self.bits.len() < 90 {
            self.bits.push(Bit { pic, x: at.0, y: at.1, vx: v.0, vy: v.1, g, age: 0.0, life });
        }
    }

    pub fn burst(&mut self, pics: &[&'static str], at: (f32, f32), n: usize) {
        let k = self.unit / 2.0;
        for i in 0..n {
            let a = self.rand() * std::f32::consts::TAU;
            let v = (60.0 + 130.0 * self.rand()) * k;
            let life = 0.5 + 0.6 * self.rand();
            self.bit(pics[i % pics.len()], at, (a.cos() * v, a.sin() * v - 90.0 * k), 320.0 * k, life);
        }
    }

    /// Something flies over the screen, in an arc; `true` spin: tumbling.
    pub fn fly(&mut self, f: Frame, from: (f32, f32), to: (f32, f32), secs: f32, arc: f32, spin: bool, end: &'static [&'static str]) {
        if self.flyers.len() < 6 {
            if let Some(w) = Flyer::new(f, from, to, secs, arc, spin, end) {
                self.flyers.push(w);
            }
        }
    }

    /// A little burst anywhere on the screen, away from him: small stars that fly off.
    pub fn pop(&mut self, at: (f32, f32)) {
        for i in 0..4 {
            let a = (0.4 + i as f32 * 1.55).sin_cos();
            let r = 70.0 * self.unit / 2.0;
            self.throw(["star", "spark"][i % 2], at, (at.0 + a.1 * r, at.1 + a.0 * r), 0.42, 14.0, true, &[]);
        }
    }

    /// One of the little pictures flies.
    pub fn throw(&mut self, name: &str, from: (f32, f32), to: (f32, f32), secs: f32, arc: f32, spin: bool, end: &'static [&'static str]) {
        if let Some(f) = self.art.get(name).map(twin) {
            self.fly(f, from, to, secs, arc, spin, end);
        }
    }

    /// The little things a move brings with it: hearts, notes, a "?", Zzz. `t`: seconds into it.
    pub fn mood(&mut self, name: &str, t: f32, dt: f32, at: &Spot) {
        let (pic, every, once) = match name {
            "sleep" => ("zed", 3.2, false),
            "love" => ("heart", 0.45, false),
            "dance" => ("note", 0.5, false),
            "bop" | "bop_cool" | "listen" | "guitar" | "guitar_cool" => ("note", 1.5, false),
            "dizzy" => ("star", 0.35, false),
            "teeter" | "fall_scared" => ("drop", 0.4, false),
            "coffee" => ("steam", 1.1, false),
            "think" => ("ask", 0.35, true),
            "surprised" => ("wow", 0.05, true),
            "cry" => ("drop", 0.3, false),
            "kiss" | "hug" => ("heart", 0.5, false),
            "doze" => ("zed", 2.4, false),
            "headbang" | "robot" | "twist" | "drum" => ("note", 0.6, false),
            "tada" | "trophy" | "hero" => ("star", 0.5, false),
            _ => return,
        };
        // (the moment one is due falls in this frame)
        let n = (t / every).floor();
        if n < 1.0 || (t - dt) / every >= n || once && n > 1.0 {
            return;
        }
        let (k, r) = (self.unit / 2.0, self.rand() - 0.5);
        let (x, y) = at.head;
        let b = at.body;
        match name {
            "coffee" => self.bit(pic, (at.feet.0 + b * 0.05, at.feet.1 - b * 0.42), (r * 8.0 * k, -16.0 * k), 0.0, 1.2),
            "teeter" | "fall_scared" => self.bit(pic, (x + b * 0.34, y + b * 0.1), ((30.0 + r * 30.0) * k, -30.0 * k), 160.0 * k, 0.6),
            "dizzy" => self.bit(pic, (x + r * b * 0.7, y - b * 0.04), (-r * 90.0 * k, -8.0 * k), 0.0, 0.7),
            "think" | "surprised" => self.bit(pic, (x + b * 0.36, y - b * 0.05), (0.0, -7.0 * k), 0.0, 1.1),
            _ => self.bit(pic, (x + b * (0.30 + r * 0.25), y + b * 0.02), ((9.0 + r * 26.0) * k, -24.0 * k), 0.0, 1.6),
        }
    }

    /// `running`, `landed`: what his feet do. `scene_on`: he is still in his scene.
    pub fn tick(&mut self, dt: f32, at: &Spot, running: bool, landed: bool, scene_on: bool) {
        self.t += dt;
        let k = self.unit / 2.0;
        // (on an errand the thing he works on lies to his right)
        let side = if self.hold.is_some() { 1.0 } else { at.side };
        self.side += (side - self.side) * (dt * 14.0).min(1.0);
        let at = &Spot { side, ..*at };
        if running && self.t % 0.11 < dt {
            let v = (-at.side * (30.0 + 50.0 * self.rand()) * k, -20.0 * self.rand() * k);
            self.bit("dust", (at.feet.0 - at.side * at.body * 0.2, at.feet.1 - 4.0), v, -20.0, 0.45);
        }
        if landed {
            for s in [-1.0, -0.6, 0.6, 1.0] {
                self.bit("puff", (at.feet.0 + s * 14.0 * k, at.feet.1 - 5.0), (s * 95.0 * k, -18.0 * k), 0.0, 0.4);
            }
        }
        if let Some((s, t)) = &mut self.now {
            let (s, t0) = (*s, *t);
            *t += dt;
            if !scene_on && t0 > 0.3 {
                self.now = None;
                if !s.end.is_empty() {
                    let mid = (at.feet.0, at.feet.1 - at.body * 0.6);
                    self.burst(s.end, mid, if s.end.len() > 3 { 22 } else { 8 });
                }
            }
        }
        let on = self.now.and_then(|(s, t)| s.flow.map(|f| (f, t)));
        if let Some(((pics, every, flow), t0)) = self.spray.map(|f| (f, self.held_for)).or(on) {
            {
                if t0 >= self.next || self.next > t0 + 3.0 {
                    self.next = t0 + every * (0.6 + 0.8 * self.rand());
                    let pic = pics[((self.rand() * pics.len() as f32) as usize).min(pics.len() - 1)];
                    let (r, q) = (self.rand() - 0.5, self.rand());
                    let front = (at.feet.0 + at.side * at.body * 0.5, at.feet.1 - at.body * 0.1);
                    match flow {
                        Flow::Rise => self.bit(pic, (front.0 + r * at.body * 0.3, front.1 - at.body * 0.3), (r * 40.0 * k, -(35.0 + 35.0 * q) * k), 0.0, 1.5),
                        Flow::Spray => self.bit(pic, front, (at.side * (40.0 + 90.0 * q) * k, -(30.0 + 60.0 * q) * k), 170.0 * k, 0.6),
                        Flow::Rain => self.bit(pic, (at.feet.0 + r * at.body * 1.5, at.head.1 - at.body * 0.3), (0.0, (120.0 + 60.0 * q) * k), 0.0, 0.75),
                        Flow::Around => self.bit(pic, (at.feet.0 + r * at.body, at.feet.1 - at.body * (0.2 + 0.7 * q)), (r * 90.0 * k, -50.0 * k), 90.0 * k, 0.8),
                    }
                }
            }
        }
        self.held_for = if self.hold.is_some() { self.held_for + dt } else { 0.0 };
        for b in &mut self.bits {
            b.age += dt;
            b.vy += b.g * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        self.bits.retain(|b| b.age < b.life);
        if let Some(s) = &mut self.sign {
            s.2 -= dt;
        }
        if self.sign.as_ref().is_some_and(|s| s.2 <= 0.0) {
            self.sign = None;
        }
        let mut done = Vec::new();
        self.flyers.retain_mut(|f| {
            let on = f.step(dt);
            if !on {
                done.push((f.end, f.to));
            }
            on
        });
        for (pics, at) in done {
            if !pics.is_empty() {
                self.burst(pics, at, 8);
            }
        }
    }

    /// Draws it all over him. `origin`: the canvas' corner on the screen.
    pub fn draw(&self, c: &mut Canvas, at: &Spot, origin: (f32, f32)) {
        let on = |p: (f32, f32)| ((p.0 - origin.0).round(), (p.1 - origin.1).round());
        let held = self.hold.map(|h| (h, self.held_for)).or(self.now.and_then(|(s, t)| s.prop.map(|p| (p, t))));
        if let Some(((name, how), t)) = held {
            let pic = match how {
                Move::Grow(all) => all[((t / 2.4) as usize).min(all.len() - 1)],
                _ => name,
            };
            if let Some(f) = self.art.get(pic) {
                let pop = (t / 0.2).min(1.0);
                let (w, h) = (f.w as f32, f.h as f32);
                let (mut p, mut rot) = ((at.feet.0 + self.side * at.body * 0.6, at.feet.1), 0.0);
                match how {
                    Move::Sweep => {
                        rot = 0.32 * (t * 7.0).sin();
                        p.1 -= at.body * 0.05;
                    }
                    Move::Bang => {
                        let c = (t * 2.6).fract();
                        p.1 -= at.body * 0.14;
                        rot = if c < 0.7 { -0.9 * c / 0.7 } else { -0.9 + 1.2 * (c - 0.7) / 0.3 };
                    }
                    Move::Bob => p.1 -= at.body * 0.12 + 3.0 * (t * 5.0).sin(),
                    Move::Above => p = (at.head.0, at.head.1 - at.body * 0.04 + 2.0 * (t * 3.0).sin()),
                    _ => {}
                }
                let mirror = if at.side < 0.0 && !matches!(name, "laptop" | "clock") { -1.0 } else { 1.0 };
                c.draw(f, &Place { pivot: (w * 0.5, h), at: on(p), sx: pop * mirror, sy: pop, rot, nearest: rot == 0.0 });
            }
        }
        for b in &self.bits {
            if let Some(f) = self.art.get(b.pic) {
                // it shrinks away at the end
                let s = ((b.life - b.age) / (b.life * 0.35)).clamp(0.05, 1.0);
                c.draw(f, &Place { pivot: (f.w as f32 * 0.5, f.h as f32 * 0.5), at: on((b.x, b.y)), sx: s, sy: s, rot: 0.0, nearest: false });
            }
        }
        if let Some((_, f, left)) = &self.sign {
            let s = (left / 0.15).min(1.0);
            let lift = match held {
                Some(((name, Move::Above), _)) => 8.0 + self.art.get(name).map_or(0.0, |f| f.h as f32),
                _ => 6.0,
            };
            let y = (at.head.1 - origin.1 - lift).max(f.h as f32 + 1.0);
            let half = f.w as f32 * 0.5;
            let x = (at.head.0 - origin.0).clamp(half, (c.w as f32 - half).max(half));
            c.draw(f, &Place { pivot: (half, f.h as f32), at: (x.round(), y.round()), sx: s, sy: s, rot: 0.0, nearest: false });
        }
    }
}

pub fn twin(f: &Frame) -> Frame {
    Frame { w: f.w, h: f.h, px: f.px.clone() }
}

/// A picture from its letters, `z` screen pixels per letter.
fn picture(art: &str, z: usize) -> Frame {
    let rows: Vec<Vec<char>> = art.split('/').map(|r| r.chars().collect()).collect();
    let (w, h) = (rows.iter().map(|r| r.len()).max().unwrap_or(1), rows.len());
    // the things he holds: twice the size in the same art pixels, corners filled in (Scale2x)
    let (rows, w, h) = if w < 9 { (rows, w, h) } else { (twice(&rows, w), w * 2, h * 2) };
    // soft: the letter that weighs most around each spot, so the steps become curves
    let spot = |x: f32, y: f32| {
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let mut sums: [(char, f32); 9] = [('.', 0.0); 9];
        for j in cy - 1..=cy + 1 {
            for i in cx - 1..=cx + 1 {
                let c = if i < 0 || j < 0 { '.' } else { rows.get(j as usize).and_then(|r| r.get(i as usize)).copied().unwrap_or('.') };
                let d = (i as f32 + 0.5 - x).powi(2) + (j as f32 + 0.5 - y).powi(2);
                let v = (-d * 2.2).exp() * if c == '.' { 0.8 } else { 1.0 };
                let k = sums.iter().position(|s| s.0 == c || s.1 == 0.0).unwrap_or(0);
                sums[k] = (c, sums[k].1 + v);
            }
        }
        sums.iter().fold(('.', 0.0), |a, b| if b.1 > a.1 { *b } else { a }).0
    };
    let mut px = vec![0u32; w * z * h * z];
    for (i, p) in px.iter_mut().enumerate() {
        let (x, y) = ((i % (w * z)) as f32, (i / (w * z)) as f32);
        let mut sum = [0u32; 4];
        for k in 0..9 {
            let c = colour(spot((x + (k % 3) as f32 / 3.0 + 0.17) / z as f32, (y + (k / 3) as f32 / 3.0 + 0.17) / z as f32));
            let a = c >> 24;
            for (s, v) in sum.iter_mut().zip([a, (c >> 16 & 255) * a / 255, (c >> 8 & 255) * a / 255, (c & 255) * a / 255]) {
                *s += v;
            }
        }
        *p = sum[0] / 9 << 24 | sum[1] / 9 << 16 | sum[2] / 9 << 8 | sum[3] / 9;
    }
    Frame { w: w * z, h: h * z, px }
}

fn twice(rows: &[Vec<char>], w: usize) -> Vec<Vec<char>> {
    let at = |x: i32, y: i32| if x < 0 || y < 0 { '.' } else { rows.get(y as usize).and_then(|r| r.get(x as usize)).copied().unwrap_or('.') };
    (0..rows.len() as i32 * 2)
        .map(|y| {
            (0..w as i32 * 2)
                .map(|x| {
                    let (i, j) = (x / 2, y / 2);
                    let (side, other) = if x % 2 == 0 { (at(i - 1, j), at(i + 1, j)) } else { (at(i + 1, j), at(i - 1, j)) };
                    let (near, far) = if y % 2 == 0 { (at(i, j - 1), at(i, j + 1)) } else { (at(i, j + 1), at(i, j - 1)) };
                    if side == near && side != far && near != other { near } else { at(i, j) }
                })
                .collect()
        })
        .collect()
}

/// White words on a small dark sign.
fn words(text: &str, unit: f32) -> Option<Frame> {
    let mut t: Vec<u16> = text.chars().take(28).collect::<String>().encode_utf16().collect();
    let size = (unit * 7.0) as i32;
    unsafe {
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(-size, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe UI"));
        let old = SelectObject(dc, font.into());
        let mut r = RECT::default();
        DrawTextW(dc, &mut t, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        let pad = size / 2;
        let (w, h) = (r.right + pad * 2, r.bottom + pad / 2);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let mut out = None;
        if let Ok(b) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let was = SelectObject(dc, b.into());
            SetTextColor(dc, COLORREF(0xffffff));
            SetBkMode(dc, TRANSPARENT);
            let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
            DrawTextW(dc, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            let _ = GdiFlush();
            let src = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
            let round = h as f32 * 0.35;
            let px = src
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let (x, y) = ((i as i32 % w) as f32 + 0.5, (i as i32 / w) as f32 + 0.5);
                    // outside the round corners?
                    let dx = (round - x).max(x - (w as f32 - round)).max(0.0);
                    let dy = (round - y).max(y - (h as f32 - round)).max(0.0);
                    if dx * dx + dy * dy > round * round {
                        return 0;
                    }
                    let a = p & 255;
                    let mix = |c: u32| (c * (255 - a) + 255 * a) / 255;
                    0xff00_0000 | mix(0x2a) << 16 | mix(0x24) << 8 | mix(0x30)
                })
                .collect();
            out = Some(Frame { w: w as usize, h: h as usize, px });
            SelectObject(dc, was);
            let _ = DeleteObject(b.into());
        }
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        out
    }
}

// ------------------------------------------------------------------ things that fly

/// A see-through window with one picture in it, crossing the screen. Clicks go through it.
pub struct Flyer {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    was: HGDIOBJ,
    bits: *mut u32,
    canvas: Canvas,
    pic: Frame,
    from: (f32, f32),
    to: (f32, f32),
    t: f32,
    secs: f32,
    arc: f32,
    spin: bool,
    end: &'static [&'static str],
}

unsafe extern "system" fn proc_(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

impl Flyer {
    fn new(pic: Frame, from: (f32, f32), to: (f32, f32), secs: f32, arc: f32, spin: bool, end: &'static [&'static str]) -> Option<Flyer> {
        let side = ((pic.w.max(pic.h) as f32) * 1.45).ceil() as i32;
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            let class = w!("MomoFlyer");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst, lpszClassName: class, ..Default::default() });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(ex, class, w!(""), WS_POPUP, 0, 0, side, side, None, None, Some(inst), None).ok()?;
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: side, biHeight: -side, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                let _ = DestroyWindow(hwnd);
                return None;
            };
            let was = SelectObject(dc, dib.into());
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(Flyer { hwnd, dc, dib, was, bits: bits as *mut u32, canvas: Canvas::new(side as usize, side as usize), pic, from, to, t: 0.0, secs, arc, spin, end })
        }
    }

    /// One that goes where it is put.
    pub fn still(pic: Frame) -> Option<Flyer> {
        Flyer::new(pic, (0.0, 0.0), (0.0, 0.0), 1.0, 0.0, false, &[]).map(|mut f| {
            f.t = 9.0;
            f
        })
    }

    pub fn put(&mut self, at: (f32, f32), rot: f32) {
        // (its first picture, or it moved)
        let moved = (at.0 - self.to.0).abs().max((at.1 - self.to.1).abs()) > 0.4 || (rot - self.arc).abs() > 0.02;
        if self.t < 1.0 && !moved {
            return;
        }
        (self.t, self.to, self.arc) = (0.0, at, rot);
        self.paint(at, rot);
    }

    /// False when it has arrived.
    fn step(&mut self, dt: f32) -> bool {
        self.t += dt;
        let q = self.t / self.secs;
        if q >= 1.0 {
            return false;
        }
        let x = self.from.0 + (self.to.0 - self.from.0) * q;
        let y = self.from.1 + (self.to.1 - self.from.1) * q - self.arc * 4.0 * q * (1.0 - q);
        let rot = if self.spin { self.t * 11.0 } else { 0.18 * (self.t * 6.0).sin() };
        self.paint((x, y), rot);
        true
    }

    fn paint(&mut self, (x, y): (f32, f32), rot: f32) {
        let mid = self.canvas.w as f32 * 0.5;
        self.canvas.clear();
        self.canvas.draw(&self.pic, &Place { pivot: (self.pic.w as f32 * 0.5, self.pic.h as f32 * 0.5), at: (mid, mid), sx: 1.0, sy: 1.0, rot, nearest: false });
        unsafe {
            std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, self.canvas.px.len());
            let pos = POINT { x: (x - mid) as i32, y: (y - mid) as i32 };
            let size = SIZE { cx: self.canvas.w as i32, cy: self.canvas.h as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&pos), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }
}

impl Drop for Flyer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.was);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_has_its_pictures() {
        let have = |n: &str| ART.iter().any(|a| a.0 == n);
        let moves = crate::anim::all(100.0);
        for s in SCENES {
            let grown: &[&str] = match s.prop {
                Some((_, Move::Grow(g))) => g,
                _ => &[],
            };
            let all = s.prop.iter().map(|p| p.0).chain(s.flow.iter().flat_map(|f| f.0.iter().copied())).chain(s.end.iter().copied()).chain(grown.iter().copied());
            for n in all {
                assert!(have(n), "{}: {n}", s.name);
            }
            for (a, _) in s.steps {
                assert!(moves.iter().any(|m| m.name == *a), "{}: {a}", s.name);
            }
        }
        for (n, a) in ART {
            assert!(a.chars().all(|c| c == '/' || c == '.' || colour(c) != 0), "{n}");
        }
    }
}
