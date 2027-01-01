//! The moves the pet knows, by name: how long each takes and which way it is seen. How the body does
//! them is worked out live (acting.rs).

pub struct Frame {
    pub w: usize,
    pub h: usize,
    /// premultiplied BGRA, one u32 per pixel (0xAARRGGBB)
    pub px: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Front,
    /// seen from the side, going somewhere
    Side,
}

pub struct Anim {
    pub name: String,
    secs: f32,
    pub looping: bool,
    pub view: View,
    /// where the feet are, and the top of the head from there
    pub anchor: (f32, f32),
    pub grab: (f32, f32),
    /// on-screen pixels per second
    pub speed: f32,
}

impl Anim {
    pub fn duration(&self) -> f32 {
        self.secs
    }
}

use View::{Front, Side};

/// (name, seconds, over and over, view, body heights a second)
const ALL: &[(&str, f32, bool, View, f32)] = &[
    ("air", 0.375, true, Side, 0.0),
    ("blink", 0.4, false, Front, 0.0),
    ("bop", 2.0, true, Front, 0.0),
    ("bop_cool", 2.0, true, Front, 0.0),
    ("bump", 0.6, false, Side, 0.0),
    ("coffee", 6.8, true, Front, 0.0),
    ("crouch", 0.22, false, Side, 0.0),
    ("dance", 7.6, false, Front, 0.0),
    ("dizzy", 1.6, false, Front, 0.0),
    ("eat", 3.6, false, Front, 0.0),
    ("fall_scared", 0.375, true, Side, 0.0),
    ("guitar", 4.0, true, Front, 0.0),
    ("guitar_cool", 4.0, true, Front, 0.0),
    ("happy", 1.3, false, Front, 0.0),
    ("happy_sheet", 0.9, false, Front, 0.0),
    ("held", 2.0, true, Front, 0.0),
    ("hurt", 0.5, false, Front, 0.0),
    ("idle", 2.0, true, Front, 0.0),
    ("land", 0.35, false, Side, 0.0),
    ("land_hard", 0.6, false, Front, 0.0),
    ("leap", 0.375, true, Side, 0.0),
    ("lie_down", 1.0, false, Front, 0.0),
    ("listen", 2.0, true, Front, 0.0),
    ("look_around", 4.6, true, Front, 0.0),
    ("love", 5.6, false, Front, 0.0),
    ("play", 0.9, false, Front, 0.0),
    ("pounce_ready", 0.3, false, Side, 0.0),
    ("read", 2.4, true, Front, 0.0),
    ("rise", 0.18, false, Side, 0.0),
    ("run", 0.43, true, Side, 0.95),
    ("scratch", 1.1, false, Front, 0.0),
    ("settle", 0.25, false, Front, 0.0),
    ("sit", 0.75, true, Front, 0.0),
    ("sit_down", 0.5, true, Front, 0.0),
    ("sleep", 4.0, true, Front, 0.0),
    ("sniff", 1.8, true, Front, 0.0),
    ("stand_up", 0.4, false, Front, 0.0),
    ("surprised", 0.9, false, Front, 0.0),
    ("teeter", 0.6, true, Side, 0.0),
    ("think", 2.4, false, Front, 0.0),
    ("trip", 0.7, false, Side, 0.0),
    ("tumble", 0.375, true, Side, 0.0),
    ("wake", 0.9, false, Front, 0.0),
    ("walk", 0.72, true, Side, 0.55),
    ("watch_l", 2.0, true, Front, 0.0),
    ("watch_r", 2.0, true, Front, 0.0),
    ("wave", 3.2, false, Front, 0.0),
    // talks to you; listens to you
    ("speak", 2.0, true, Front, 0.0),
    ("attend", 2.0, true, Front, 0.0),
    ("yawn", 2.2, true, Front, 0.0),
    // (with his hands: live_act.rs)
    ("pat", 2.6, false, Front, 0.0),
    ("give", 2.0, true, Front, 0.0),
    ("carry", 2.0, true, Front, 0.0),
    ("catch", 1.2, true, Front, 0.0),
    ("throw", 0.95, false, Front, 0.0),
    ("shove", 2.7, false, Front, 0.0),
    ("haul", 4.8, true, Front, 0.0),
    ("knock", 2.7, false, Front, 0.0),
    ("embrace", 2.6, false, Front, 0.0),
    ("angry", 7.4, false, Front, 0.0),
    ("balloon", 4.0, true, Front, 0.0),
    ("bow", 1.9, false, Front, 0.0),
    ("cartwheel", 1.2, false, Front, 0.0),
    ("cheer", 1.6, false, Front, 0.0),
    ("clap", 1.8, false, Front, 0.0),
    ("count", 2.0, true, Front, 0.0),
    ("cry", 3.0, true, Front, 0.0),
    ("doze", 6.8, true, Front, 0.0),
    ("drum", 2.9, true, Front, 0.0),
    ("facepalm", 2.0, false, Front, 0.0),
    ("flip", 1.0, false, Front, 0.0),
    ("float", 4.0, true, Front, 0.0),
    ("gamepad", 7.0, true, Front, 0.0),
    ("giggle", 1.9, false, Front, 0.0),
    ("headbang", 7.8, false, Front, 0.0),
    ("draw", 4.0, true, Front, 0.0),
    ("inspect", 4.0, true, Front, 0.0),
    ("peek", 6.9, false, Front, 0.0),
    ("surf", 4.0, true, Front, 0.0),
    ("hero", 2.4, false, Front, 0.0),
    ("hug", 2.4, false, Front, 0.0),
    ("jacks", 2.6, true, Front, 0.0),
    ("karate", 2.3, false, Front, 0.0),
    ("kiss", 1.8, false, Front, 0.0),
    ("laugh", 2.8, false, Front, 0.0),
    ("no", 1.2, false, Front, 0.0),
    ("nod", 1.1, false, Front, 0.0),
    ("peekaboo", 2.4, false, Front, 0.0),
    ("point", 1.8, false, Front, 0.0),
    ("robot", 3.6, false, Front, 0.0),
    ("roll", 1.2, false, Front, 0.0),
    ("salute", 1.6, false, Front, 0.0),
    ("seek", 4.2, true, Front, 0.0),
    ("shiver", 2.0, true, Front, 0.0),
    ("shrug", 1.5, false, Front, 0.0),
    ("shush", 1.8, false, Front, 0.0),
    ("sneeze", 1.9, false, Front, 0.0),
    ("spin", 3.8, false, Front, 0.0),
    ("stretch", 2.6, false, Front, 0.0),
    ("tada", 1.7, false, Front, 0.0),
    ("tail_chase", 2.4, false, Front, 0.0),
    ("trophy", 2.6, false, Front, 0.0),
    ("twist", 3.2, false, Front, 0.0),
    ("type", 3.0, true, Front, 0.0),
    ("mantle", 2.6, false, Front, 0.0),
    ("wiggle", 1.6, false, Front, 0.0),
    ("wink", 1.2, false, Front, 0.0),
];

/// Every move, for a pet this tall (feet to the top of the hood, screen pixels).
pub fn all(height: f32) -> Vec<Anim> {
    ALL.iter()
        .map(|&(name, secs, looping, view, speed)| Anim { name: name.into(), secs, looping, view, anchor: (0.0, 0.0), grab: (0.0, -height), speed: speed * height })
        .collect()
}
