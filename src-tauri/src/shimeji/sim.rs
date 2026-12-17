//! What a mascot does, tick by tick (25 a second), following its actions.xml and
//! behaviors.xml the way Shimeji-ee does: behaviours pick actions, actions move the
//! mascot along floors, walls and ceilings, fall, jump, get dragged and thrown, and
//! split in two.
//!
//! Everything is in DIPs with whole numbers, like Shimeji's pixels: borders are lines, and
//! "on a border" means exactly on it.

use super::conf::{Action, Child, Kind, Mascot};
use super::expr::{eval_attr, is_dynamic, random, Ctx, Val};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl R {
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
}

/// The world as the mascots see it this tick.
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub screen: R,
    pub work: R,
    /// The active window ("IE" in Shimeji): its frame, and where it was last tick.
    pub ie: Option<R>,
    pub ie_prev: Option<R>,
    /// Which window that is (its handle), now and last tick: tells a new window from a moved one.
    pub ie_id: Option<isize>,
    pub ie_prev_id: Option<isize>,
    pub cursor: (i32, i32),
    pub cursor_d: (i32, i32),
    pub total: usize,
    pub limit: usize,
    /// May mascots carry and throw your windows?
    pub allow_ie: bool,
}

/// Something that happened to the active window since last tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IeEvent {
    None,
    /// Another window came to the front.
    New,
    /// The same window moved or changed size.
    Moved { dx: i32, dy: i32 },
}

impl Env {
    pub fn ie_event(&self) -> IeEvent {
        match (self.ie_prev, self.ie, self.ie_prev_id, self.ie_id) {
            (_, Some(_), a, Some(b)) if a != Some(b) => IeEvent::New,
            (Some(p), Some(n), _, _) if p != n => IeEvent::Moved { dx: n.l - p.l, dy: n.t - p.t },
            _ => IeEvent::None,
        }
    }
    /// How far the active window moved since last tick (0 for a new window).
    fn ie_delta(&self) -> (i32, i32) {
        match self.ie_event() {
            IeEvent::Moved { dx, dy } => (dx, dy),
            _ => (0, 0),
        }
    }
    fn hline(y: i32, l: i32, r: i32, p: (i32, i32)) -> bool {
        p.1 == y && p.0 >= l && p.0 <= r
    }
    fn vline(x: i32, t: i32, b: i32, p: (i32, i32)) -> bool {
        p.0 == x && p.1 >= t && p.1 <= b
    }
    fn on_named(&self, path: &str, p: (i32, i32)) -> bool {
        let w = self.work;
        let s = self.screen;
        let ie = self.ie;
        let part = path.trim_start_matches("mascot.environment.").trim_end_matches(".isOn");
        match part {
            "floor" | "workArea.bottomBorder" => Self::hline(w.b, w.l, w.r, p),
            "ceiling" | "workArea.topBorder" => Self::hline(w.t, w.l, w.r, p),
            "workArea.leftBorder" => Self::vline(w.l, w.t, w.b, p),
            "workArea.rightBorder" => Self::vline(w.r, w.t, w.b, p),
            "screen.bottomBorder" => Self::hline(s.b, s.l, s.r, p),
            "screen.topBorder" => Self::hline(s.t, s.l, s.r, p),
            "screen.leftBorder" => Self::vline(s.l, s.t, s.b, p),
            "screen.rightBorder" => Self::vline(s.r, s.t, s.b, p),
            "activeIE.topBorder" => ie.is_some_and(|r| Self::hline(r.t, r.l, r.r, p)),
            "activeIE.bottomBorder" => ie.is_some_and(|r| Self::hline(r.b, r.l, r.r, p)),
            "activeIE.leftBorder" => ie.is_some_and(|r| Self::vline(r.l, r.t, r.b, p)),
            "activeIE.rightBorder" => ie.is_some_and(|r| Self::vline(r.r, r.t, r.b, p)),
            _ => false,
        }
    }
    /// On a border of this type: Floor (the floor or a window's top), Ceiling, Wall.
    pub fn on(&self, border: &str, p: (i32, i32)) -> bool {
        match border {
            "Floor" => self.on_named("floor", p) || self.on_named("activeIE.topBorder", p),
            "Ceiling" => self.on_named("ceiling", p) || self.on_named("activeIE.bottomBorder", p),
            "Wall" => {
                self.on_named("workArea.leftBorder", p)
                    || self.on_named("workArea.rightBorder", p)
                    || self.on_named("activeIE.leftBorder", p)
                    || self.on_named("activeIE.rightBorder", p)
            }
            _ => true,
        }
    }
    fn rect_val(r: R, key: &str) -> Val {
        Val::Num(match key {
            "left" | "x" => r.l,
            "right" => r.r,
            "top" | "y" => r.t,
            "bottom" => r.b,
            "width" => r.w(),
            "height" => r.h(),
            _ => return Val::Nothing,
        } as f64)
    }
}

/// A new mascot asked for by a Breed action.
pub struct Spawn {
    pub at: (i32, i32),
    pub look_right: bool,
    pub behavior: String,
}

/// The mascot's body: where its feet are, which way it looks, what it shows.
pub struct Body {
    pub anchor: (i32, i32),
    pub look_right: bool,
    pub image: Option<usize>,
    /// The image is already drawn facing right (ImageRight): don't mirror it.
    pub image_is_right: bool,
    pub img_anchor: (i32, i32),
    pub dragging: bool,
    pub spawn: Vec<Spawn>,
}

struct C<'a> {
    body: &'a Body,
    env: &'a Env,
    vars: &'a HashMap<String, Val>,
}

impl Ctx for C<'_> {
    fn get(&self, path: &str) -> Val {
        if let Some(v) = self.vars.get(path) {
            return *v;
        }
        let a = self.body.anchor;
        let e = self.env;
        match path {
            "mascot.anchor" => return Val::Point(a.0 as f64, a.1 as f64),
            "mascot.anchor.x" => return Val::Num(a.0 as f64),
            "mascot.anchor.y" => return Val::Num(a.1 as f64),
            "mascot.lookRight" => return Val::Bool(self.body.look_right),
            "mascot.totalCount" | "mascot.count" => return Val::Num(e.total as f64),
            "mascot.environment.cursor" => return Val::Point(e.cursor.0 as f64, e.cursor.1 as f64),
            "mascot.environment.cursor.x" => return Val::Num(e.cursor.0 as f64),
            "mascot.environment.cursor.y" => return Val::Num(e.cursor.1 as f64),
            "mascot.environment.cursor.dx" => return Val::Num(e.cursor_d.0 as f64),
            "mascot.environment.cursor.dy" => return Val::Num(e.cursor_d.1 as f64),
            "mascot.environment.activeIE.visible" => return Val::Bool(e.ie.is_some()),
            // our own: how fast the active window is moving (pixels per tick)
            "mascot.environment.activeIE.dx" => return Val::Num(e.ie_delta().0 as f64),
            "mascot.environment.activeIE.dy" => return Val::Num(e.ie_delta().1 as f64),
            _ => {}
        }
        if let Some(rest) = path.strip_prefix("mascot.environment.") {
            let (which, key) = rest.split_once('.').unwrap_or((rest, ""));
            let r = match which {
                "screen" => Some(e.screen),
                "workArea" => Some(e.work),
                "activeIE" => e.ie,
                _ => None,
            };
            if let Some(r) = r {
                return Env::rect_val(r, key);
            }
            // no active window: its edges are off the screen, so nothing lands on them
            if which == "activeIE" {
                return Val::Num(-100000.0);
            }
        }
        Val::Nothing
    }
    fn call(&self, path: &str, args: &[Val]) -> Val {
        if path.ends_with(".isOn") {
            if let Some(Val::Point(x, y)) = args.first() {
                return Val::Bool(self.env.on_named(path, (*x as i32, *y as i32)));
            }
        }
        Val::Nothing
    }
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Run,
    Done,
    /// Not on its border any more: the mascot falls.
    Lost,
}

enum St {
    Plain,
    Seq { i: usize, cur: Option<Box<Inst>> },
    Sel { cur: Option<Box<Inst>> },
    Fall { vx: f64, vy: f64, mx: f64, my: f64, landed: bool },
    Drag { fx: f64, fdx: f64 },
}

/// A running action.
struct Inst {
    def: Rc<Action>,
    params: HashMap<String, String>,
    vars: HashMap<String, Val>,
    time: u32,
    st: St,
}

const NO_PARAMS: &[(&str, &str)] = &[];

impl Inst {
    fn new(def: Rc<Action>, extra: &HashMap<String, String>, parent: &HashMap<String, Val>, body: &Body, env: &Env) -> Inst {
        let mut params = def.attrs.clone();
        params.extend(extra.iter().map(|(k, v)| (k.clone(), v.clone())));
        let mut vars = parent.clone();
        for (k, v) in &params {
            if !is_dynamic(v) {
                let val = eval_attr(v, &C { body, env, vars: &vars });
                if val != Val::Nothing {
                    vars.insert(k.clone(), val);
                }
            }
        }
        let st = match &def.kind {
            Kind::Sequence => St::Seq { i: 0, cur: None },
            Kind::Select => St::Sel { cur: None },
            Kind::Embedded(c) if c == "Fall" => St::Fall { vx: f64::NAN, vy: 0.0, mx: 0.0, my: 0.0, landed: false },
            Kind::Embedded(c) if c == "Dragged" => St::Drag { fx: body.anchor.0 as f64, fdx: 0.0 },
            _ => St::Plain,
        };
        let _ = NO_PARAMS;
        Inst { def, params, vars, time: 0, st }
    }

    fn param(&self, name: &str, body: &Body, env: &Env) -> Option<Val> {
        if let Some(raw) = self.params.get(name) {
            if is_dynamic(raw) {
                let v = eval_attr(raw, &C { body, env, vars: &self.vars });
                return (v != Val::Nothing).then_some(v);
            }
        }
        self.vars.get(name).copied()
    }

    fn num(&self, name: &str, body: &Body, env: &Env, default: f64) -> f64 {
        self.param(name, body, env).map(|v| v.num()).filter(|n| n.is_finite()).unwrap_or(default)
    }

    /// The animation to show: the first whose condition holds.
    fn anim_index(&self, body: &Body, env: &Env) -> Option<usize> {
        self.def.anims.iter().position(|a| a.cond.as_ref().is_none_or(|c| eval_attr(c, &C { body, env, vars: &self.vars }).truthy()))
    }

    /// Shows the pose for this tick and moves by its velocity; returns the velocity used.
    fn show(&self, body: &mut Body, env: &Env, flip_vy_down: Option<bool>) -> (i32, i32) {
        let Some(ai) = self.anim_index(body, env) else { return (0, 0) };
        let Some(pose) = self.def.anims[ai].at(self.time) else { return (0, 0) };
        let right_img = body.look_right && pose.image_right.is_some();
        body.image = if right_img { pose.image_right } else { pose.image };
        body.image_is_right = right_img;
        body.img_anchor = pose.anchor;
        let vx = if body.look_right { -pose.velocity.0 } else { pose.velocity.0 };
        let mut vy = pose.velocity.1;
        if let Some(down) = flip_vy_down {
            if vy != 0 {
                vy = vy.abs() * if down { 1 } else { -1 };
            }
        }
        body.anchor.0 += vx;
        body.anchor.1 += vy;
        (vx, vy)
    }

    fn child(&self, k: &Child, m: &Mascot, body: &Body, env: &Env) -> Option<Inst> {
        let empty = HashMap::new();
        let (def, extra) = match k {
            Child::Inline(a) => (a.clone(), &empty),
            Child::Ref(name, p) => (m.actions.get(name)?.clone(), p),
        };
        Some(Inst::new(def, extra, &self.vars, body, env))
    }

    /// Works out this tick's `#{…}` values, so other expressions can use them by name
    /// (e.g. an animation's `#{TargetY < mascot.anchor.y}`).
    fn refresh(&mut self, body: &Body, env: &Env) {
        let dynamic: Vec<(String, String)> = self.params.iter().filter(|(_, v)| is_dynamic(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        for (k, raw) in dynamic {
            let v = eval_attr(&raw, &C { body, env, vars: &self.vars });
            if v != Val::Nothing {
                self.vars.insert(k, v);
            }
        }
    }

    fn tick(&mut self, m: &Mascot, body: &mut Body, env: &Env) -> Step {
        self.refresh(body, env);
        if let Some(c) = self.params.get("Condition") {
            if !eval_attr(c, &C { body, env, vars: &self.vars }).truthy() {
                return Step::Done;
            }
        }
        let border_ok = |body: &Body| self.def.border.as_deref().is_none_or(|b| env.on(b, body.anchor));
        match self.def.kind.clone() {
            Kind::Stay => {
                if !border_ok(body) {
                    return Step::Lost;
                }
                let dur = self.num("Duration", body, env, f64::INFINITY);
                if (self.time as f64) >= dur {
                    return Step::Done;
                }
                self.show(body, env, None);
                self.time += 1;
                Step::Run
            }
            Kind::Animate => {
                if !border_ok(body) {
                    return Step::Lost;
                }
                let total = self.anim_index(body, env).map(|i| self.def.anims[i].total()).unwrap_or(0);
                if self.time >= total {
                    return Step::Done;
                }
                self.show(body, env, None);
                self.time += 1;
                Step::Run
            }
            Kind::Move => {
                if !border_ok(body) {
                    return Step::Lost;
                }
                let tx = self.param("TargetX", body, env).map(|v| v.num()).filter(|n| n.is_finite()).map(|n| n as i32);
                let ty = self.param("TargetY", body, env).map(|v| v.num()).filter(|n| n.is_finite()).map(|n| n as i32);
                if let Some(tx) = tx {
                    if body.anchor.0 == tx && ty.is_none_or(|ty| body.anchor.1 == ty) {
                        return Step::Done;
                    }
                    if body.anchor.0 != tx {
                        body.look_right = body.anchor.0 < tx;
                    }
                }
                let down = ty.map(|ty| body.anchor.1 < ty);
                if let (Some(ty), None) = (ty, tx) {
                    if body.anchor.1 == ty {
                        return Step::Done;
                    }
                }
                self.show(body, env, down);
                if let Some(tx) = tx {
                    if (body.look_right && body.anchor.0 >= tx) || (!body.look_right && body.anchor.0 <= tx) {
                        body.anchor.0 = tx;
                    }
                }
                if let (Some(ty), Some(d)) = (ty, down) {
                    if (d && body.anchor.1 >= ty) || (!d && body.anchor.1 <= ty) {
                        body.anchor.1 = ty;
                    }
                }
                self.time += 1;
                let dur = self.num("Duration", body, env, f64::INFINITY);
                if tx.is_none() && ty.is_none() && (self.time as f64) >= dur {
                    return Step::Done;
                }
                Step::Run
            }
            Kind::Sequence => {
                let looping = self.params.get("Loop").is_some_and(|l| l.trim() == "true");
                let n = self.def.kids.len();
                let mut guard = 0;
                loop {
                    guard += 1;
                    if guard > n * 2 + 2 {
                        return Step::Run;
                    }
                    let St::Seq { i, cur } = &mut self.st else { return Step::Done };
                    if cur.is_none() {
                        if *i >= n {
                            if looping && n > 0 {
                                *i = 0;
                            } else {
                                return Step::Done;
                            }
                        }
                        let idx = *i;
                        let made = self.child(&self.def.kids[idx], m, body, env);
                        let St::Seq { i, cur } = &mut self.st else { return Step::Done };
                        match made {
                            Some(c) => *cur = Some(Box::new(c)),
                            None => {
                                *i += 1;
                                continue;
                            }
                        }
                    }
                    let St::Seq { i, cur } = &mut self.st else { return Step::Done };
                    match cur.as_mut().unwrap().tick(m, body, env) {
                        Step::Run => return Step::Run,
                        Step::Lost => return Step::Lost,
                        Step::Done => {
                            *cur = None;
                            *i += 1;
                        }
                    }
                }
            }
            Kind::Select => {
                if let St::Sel { cur: Some(c) } = &mut self.st {
                    return c.tick(m, body, env);
                }
                for k in 0..self.def.kids.len() {
                    let Some(mut c) = self.child(&self.def.kids[k], m, body, env) else { continue };
                    match c.tick(m, body, env) {
                        Step::Done => continue,
                        s => {
                            self.st = St::Sel { cur: Some(Box::new(c)) };
                            return s;
                        }
                    }
                }
                Step::Done
            }
            Kind::Embedded(class) => self.embedded(&class, body, env),
        }
    }

    fn embedded(&mut self, class: &str, body: &mut Body, env: &Env) -> Step {
        match class {
            "Look" => {
                body.look_right = self.param("LookRight", body, env).map(|v| v.truthy()).unwrap_or(!body.look_right);
                Step::Done
            }
            "Offset" => {
                body.anchor.0 += self.num("X", body, env, 0.0) as i32;
                body.anchor.1 += self.num("Y", body, env, 0.0) as i32;
                Step::Done
            }
            "Fall" => self.fall(body, env),
            "Jump" => {
                // a spot it can actually reach: inside the work area
                let w = env.work;
                let tx = self.num("TargetX", body, env, body.anchor.0 as f64).clamp(w.l as f64, w.r as f64);
                let ty = self.num("TargetY", body, env, body.anchor.1 as f64).clamp((w.t - 256) as f64, w.b as f64);
                let v = self.num("VelocityParam", body, env, 20.0).max(1.0);
                if self.time > 250 {
                    // never stuck mid-air: land where it is and carry on
                    return Step::Done;
                }
                let dx = tx - body.anchor.0 as f64;
                let dy = ty - body.anchor.1 as f64 - dx.abs() / 2.0;
                let dist = (dx * dx + dy * dy).sqrt();
                if dx.abs() >= 1.0 {
                    body.look_right = dx > 0.0;
                }
                self.show(body, env, None);
                if dist <= v {
                    body.anchor = (tx as i32, ty as i32);
                    return Step::Done;
                }
                body.anchor.0 += (v * dx / dist) as i32;
                body.anchor.1 += (v * dy / dist) as i32;
                self.time += 1;
                Step::Run
            }
            "Dragged" => {
                if !body.dragging {
                    return Step::Done;
                }
                // the feet swing behind the pointer like a pendulum
                let cx = env.cursor.0 as f64;
                if let St::Drag { fx, fdx } = &mut self.st {
                    *fdx = (*fdx + (cx - *fx) * 0.1) * 0.8;
                    *fx += *fdx;
                    self.vars.insert("FootX".into(), Val::Num(*fx));
                    self.vars.insert("FootDX".into(), Val::Num(*fdx));
                }
                body.anchor = (env.cursor.0, env.cursor.1 + 120);
                let keep = body.anchor;
                self.show(body, env, None);
                body.anchor = keep;
                self.time += 1;
                let dur = self.num("Duration", body, env, f64::INFINITY);
                if (self.time as f64) >= dur {
                    return Step::Done;
                }
                Step::Run
            }
            "Regist" => {
                let total = self.anim_index(body, env).map(|i| self.def.anims[i].total()).unwrap_or(0);
                if self.time >= total {
                    // wriggled free
                    body.dragging = false;
                    return Step::Done;
                }
                let keep = body.anchor;
                self.show(body, env, None);
                body.anchor = keep;
                self.time += 1;
                Step::Run
            }
            "Breed" => {
                let total = self.anim_index(body, env).map(|i| self.def.anims[i].total()).unwrap_or(0);
                if self.time >= total {
                    if env.total < env.limit {
                        let bx = self.num("BornX", body, env, 0.0) as i32;
                        let by = self.num("BornY", body, env, 0.0) as i32;
                        let behavior = self.param_str("BornBehavior").unwrap_or_else(|| "Fall".into());
                        body.spawn.push(Spawn {
                            at: (body.anchor.0 + if body.look_right { -bx } else { bx }, body.anchor.1 + by),
                            look_right: body.look_right,
                            behavior,
                        });
                    }
                    return Step::Done;
                }
                self.show(body, env, None);
                self.time += 1;
                Step::Run
            }
            // Carrying and throwing your windows: only when allowed.
            "WalkWithIE" | "FallWithIE" | "ThrowIE" if !env.allow_ie => Step::Done,
            _ => {
                // anything else: play its animation once
                let total = self.anim_index(body, env).map(|i| self.def.anims[i].total()).unwrap_or(0);
                if self.time >= total {
                    return Step::Done;
                }
                self.show(body, env, None);
                self.time += 1;
                Step::Run
            }
        }
    }

    fn param_str(&self, name: &str) -> Option<String> {
        self.params.get(name).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    fn fall(&mut self, body: &mut Body, env: &Env) -> Step {
        let g = self.num("Gravity", body, env, 2.0);
        let rx = self.num("RegistanceX", body, env, 0.05);
        let ry = self.num("RegistanceY", body, env, 0.1);
        let ivx = self.num("InitialVX", body, env, 0.0);
        let ivy = self.num("InitialVY", body, env, 0.0);
        let St::Fall { vx, vy, mx, my, landed } = &mut self.st else { return Step::Done };
        if vx.is_nan() {
            *vx = ivx;
            *vy = ivy;
        }
        if *landed || (*vy >= 0.0 && env.on("Floor", body.anchor)) {
            return Step::Done;
        }
        *vx -= *vx * rx;
        *vy += g - *vy * ry;
        *mx += *vx;
        *my += *vy;
        let (dx, dy) = (mx.trunc() as i32, my.trunc() as i32);
        *mx -= dx as f64;
        *my -= dy as f64;
        if vx.abs() > 0.5 {
            body.look_right = *vx > 0.0;
        }
        // step a pixel at a time so no floor or window top is skipped
        let steps = dx.abs().max(dy.abs());
        let w = env.work;
        for k in 1..=steps {
            let nx = body.anchor.0 + if (k * dx.abs()) / steps.max(1) > ((k - 1) * dx.abs()) / steps.max(1) { dx.signum() } else { 0 };
            let ny = body.anchor.1 + if (k * dy.abs()) / steps.max(1) > ((k - 1) * dy.abs()) / steps.max(1) { dy.signum() } else { 0 };
            body.anchor = (nx.clamp(w.l, w.r), ny.max(w.t));
            if nx <= w.l || nx >= w.r {
                *vx = 0.0;
            }
            if dy > 0 && env.on("Floor", body.anchor) {
                *landed = true;
                *vy = 0.0;
                break;
            }
            if body.anchor.1 > w.b {
                body.anchor.1 = w.b;
                *landed = true;
                break;
            }
        }
        let keep = body.anchor;
        let look = body.look_right;
        self.show(body, env, None);
        body.anchor = keep;
        body.look_right = look;
        self.time += 1;
        Step::Run
    }
}

/// One mascot: its config, its body, and what it's doing.
pub struct Runner {
    pub mascot: Rc<Mascot>,
    pub body: Body,
    pub behavior: String,
    act: Option<Inst>,
    /// Ticks before he reacts to another window event.
    calm: u32,
    /// How many behaviours he has started (tells a repeat apart from one long behaviour).
    pub started: u64,
}

/// A window moving faster than this (pixels per tick) shakes him off it.
const SHAKE: i32 = 45;
/// After reacting to a window, he ignores the next ones for a while (ticks).
const CALM: u32 = 250;
/// Behaviours a window event never interrupts.
const BUSY: [&str; 8] = ["Dragged", "Thrown", "Fall", "ShakenOff", "Dizzy", "NoticeWindow", "WatchWindow", "JumpOnWindow"];

impl Runner {
    pub fn new(mascot: Rc<Mascot>, at: (i32, i32), look_right: bool, behavior: &str, env: &Env) -> Runner {
        let mut r = Runner {
            mascot,
            body: Body { anchor: at, look_right, image: None, image_is_right: false, img_anchor: (64, 128), dragging: false, spawn: Vec::new() },
            behavior: String::new(),
            act: None,
            calm: 0,
            started: 0,
        };
        r.set_behavior(behavior, env);
        r
    }

    pub fn set_behavior(&mut self, name: &str, env: &Env) {
        self.behavior = name.to_string();
        self.started += 1;
        let action = self.mascot.behavior(name).map(|b| b.action.clone()).unwrap_or_else(|| name.to_string());
        let def = self.mascot.actions.get(&action).cloned().or_else(|| self.mascot.actions.get("Falling").cloned());
        self.act = def.map(|d| Inst::new(d, &HashMap::new(), &HashMap::new(), &self.body, env));
    }

    /// A behaviour's conditions all hold.
    fn ok(&self, conds: &[String], env: &Env) -> bool {
        let vars = HashMap::new();
        conds.iter().all(|c| eval_attr(c, &C { body: &self.body, env, vars: &vars }).truthy())
    }

    fn next_behavior(&mut self, env: &Env) {
        let m = self.mascot.clone();
        let general = || m.behaviors.iter().filter(|b| b.freq > 0.0 && self.ok(&b.conds, env)).map(|b| (b.name.clone(), b.freq)).collect::<Vec<_>>();
        let mut list = match m.behavior(&self.behavior).and_then(|b| b.next.clone()) {
            Some((add, refs)) => {
                let mut l: Vec<(String, f64)> = refs.iter().filter(|r| r.freq > 0.0 && self.ok(&r.conds, env)).map(|r| (r.name.clone(), r.freq)).collect();
                if add {
                    l.extend(general());
                }
                l
            }
            None => general(),
        };
        if list.is_empty() {
            list = general();
        }
        let total: f64 = list.iter().map(|x| x.1).sum();
        let mut pick = random() * total;
        let mut chosen = "Fall".to_string();
        for (n, f) in list {
            pick -= f;
            if pick <= 0.0 {
                chosen = n;
                break;
            }
        }
        self.set_behavior(&chosen, env);
    }

    /// The active window: ride along when it moves, get shaken off when it's yanked, and
    /// (mascots that have these behaviours) notice new windows and watch moving ones.
    fn react_to_windows(&mut self, env: &Env) {
        self.calm = self.calm.saturating_sub(1);
        let ev = env.ie_event();
        if self.body.dragging {
            return;
        }
        let has = |n: &str| self.mascot.behavior(n).is_some();
        if let (IeEvent::Moved { dx, dy }, Some(prev), Some(now)) = (ev, env.ie_prev, env.ie) {
            let a = self.body.anchor;
            let on = Env::hline(prev.t, prev.l, prev.r, a) || Env::hline(prev.b, prev.l, prev.r, a) || Env::vline(prev.l, prev.t, prev.b, a) || Env::vline(prev.r, prev.t, prev.b, a);
            if on {
                if dx.abs() + dy.abs() > SHAKE && has("ShakenOff") && self.behavior != "ShakenOff" {
                    // yanked: he loses his grip and flies off
                    self.set_behavior("ShakenOff", env);
                    self.calm = CALM;
                    return;
                }
                self.body.anchor.0 += now.l - prev.l;
                self.body.anchor.1 += now.t - prev.t;
                return;
            }
        }
        if self.calm > 0 || !env.on("Floor", self.body.anchor) || BUSY.contains(&self.behavior.as_str()) {
            return;
        }
        let pick = match ev {
            IeEvent::New if random() < 0.75 => "NoticeWindow",
            IeEvent::Moved { .. } if random() < 0.08 => "WatchWindow",
            _ => return,
        };
        if has(pick) {
            self.set_behavior(pick, env);
            self.calm = CALM;
        }
    }

    /// One tick: run the action; when it ends pick the next behaviour, when the ground goes
    /// from under it, fall.
    pub fn tick(&mut self, env: &Env) {
        self.react_to_windows(env);
        if self.act.is_none() {
            self.next_behavior(env);
        }
        let m = self.mascot.clone();
        let step = match self.act.as_mut() {
            Some(a) => a.tick(&m, &mut self.body, env),
            None => Step::Done,
        };
        match step {
            Step::Run => {}
            Step::Done => self.next_behavior(env),
            Step::Lost => {
                let name = if self.mascot.behavior("Fall").is_some() { "Fall" } else { "Falling" };
                self.set_behavior(name, env);
            }
        }
        // never off the screen
        let s = env.screen;
        self.body.anchor.0 = self.body.anchor.0.clamp(s.l - 64, s.r + 64);
        self.body.anchor.1 = self.body.anchor.1.clamp(s.t - 256, s.b + 256);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn momo_lives_a_while() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/shimeji/pack/img/Momo");
        let m = Rc::new(super::super::conf::load(&dir).expect("Momo loads"));
        assert!(m.actions.len() > 40, "actions: {}", m.actions.len());
        assert!(m.behavior("Fall").is_some() && m.behavior("Dragged").is_some() && m.behavior("Thrown").is_some());
        let screen = R { l: 0, t: 0, r: 2048, b: 1280 };
        let mut env = Env { screen, work: R { b: 1240, ..screen }, total: 1, limit: 50, ..Default::default() };
        env.ie = Some(R { l: 600, t: 500, r: 1400, b: 1000 });
        env.ie_prev = env.ie;
        let mut r = Runner::new(m, (1000, 100), false, "Fall", &env);
        let mut seen = std::collections::BTreeSet::new();
        let mut landed = false;
        for _ in 0..6000 {
            r.tick(&env);
            seen.insert(r.behavior.clone());
            if env.on("Floor", r.body.anchor) {
                landed = true;
            }
            let a = r.body.anchor;
            assert!(a.0 >= -64 && a.0 <= 2112 && a.1 >= -256 && a.1 <= 1536, "off the screen: {a:?} in {}", r.behavior);
        }
        eprintln!("behaviours seen: {seen:?}");
        assert!(landed, "never landed");
        assert!(seen.len() >= 3, "too few behaviours: {seen:?}");
        // picked up and thrown
        r.body.dragging = true;
        r.set_behavior("Dragged", &env);
        env.cursor = (800, 300);
        for _ in 0..30 {
            r.tick(&env);
        }
        assert_eq!(r.body.anchor, (800, 420));
        r.body.dragging = false;
        env.cursor_d = (25, -10);
        r.set_behavior("Thrown", &env);
        for _ in 0..400 {
            r.tick(&env);
        }
        assert!(r.behavior != "Thrown", "still flying");
    }
}


#[cfg(test)]
mod personality {
    use super::*;

    fn momo() -> Rc<Mascot> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/shimeji/pack/img/Momo");
        Rc::new(super::super::conf::load(&dir).unwrap())
    }

    #[test]
    fn momo_is_himself() {
        let screen = R { l: 0, t: 0, r: 2048, b: 1280 };
        let mut env = Env { screen, work: R { b: 1240, ..screen }, total: 1, limit: 50, ..Default::default() };
        let mut seen: HashMap<String, u32> = HashMap::new();
        let mut longest = (0u32, String::new());
        for run in 0..6 {
            let mut r = Runner::new(momo(), (400 + run * 200, 1000), false, "Fall", &env);
            let (mut last, mut since, mut n) = (String::new(), 0u32, 0u64);
            for t in 0..30000 {
                // the pointer wanders near him
                env.cursor = (r.body.anchor.0 + ((t / 500) % 7) as i32 * 90 - 270, 1180);
                r.tick(&env);
                if r.started != n {
                    *seen.entry(r.behavior.clone()).or_default() += 1;
                    last = r.behavior.clone();
                    n = r.started;
                    since = 0;
                } else {
                    since += 1;
                    if since > longest.0 {
                        longest = (since, last.clone());
                    }
                }
            }
        }
        let mut list: Vec<_> = seen.iter().collect();
        list.sort_by(|a, b| b.1.cmp(a.1));
        eprintln!("behaviours (times chosen): {list:?}");
        eprintln!("longest single behaviour: {} ticks ({})", longest.0, longest.1);
        for b in ["VisitPointer", "Peek", "HopAbout", "Nap", "Zoomies"] {
            assert!(seen.contains_key(b), "never did {b}");
        }
        assert!(longest.0 < 4000, "stuck in {} for {} ticks", longest.1, longest.0);

        // thrown onto the floor: dizzy afterwards
        let mut r = Runner::new(momo(), (1000, 900), false, "Fall", &env);
        let mut dizzy = false;
        for _ in 0..10 {
            r.body.dragging = false;
            env.cursor_d = (12, -6);
            r.set_behavior("Thrown", &env);
            for _ in 0..600 {
                r.tick(&env);
                dizzy |= r.behavior == "Dizzy";
            }
        }
        assert!(dizzy, "never dizzy after being thrown");
    }

    #[test]
    fn momo_and_windows() {
        let screen = R { l: 0, t: 0, r: 2048, b: 1280 };
        let win = R { l: 700, t: 600, r: 1400, b: 1100 };
        let base = Env { screen, work: R { b: 1240, ..screen }, total: 1, limit: 50, ..Default::default() };
        // a window comes to the front: he notices it, and sometimes ends up on top of it
        let (mut noticed, mut on_top) = (0, 0);
        for _ in 0..12 {
            let mut env = base.clone();
            let mut r = Runner::new(momo(), (200, 1240), false, "SitDown", &env);
            for _ in 0..30 {
                r.tick(&env);
            }
            env.ie = Some(win);
            env.ie_id = Some(7);
            r.tick(&env);
            noticed += (r.behavior == "NoticeWindow") as i32;
            env.ie_prev = env.ie;
            env.ie_prev_id = env.ie_id;
            for _ in 0..2500 {
                r.tick(&env);
                if r.body.anchor.1 == win.t && r.body.anchor.0 >= win.l && r.body.anchor.0 <= win.r {
                    on_top += 1;
                    break;
                }
            }
        }
        eprintln!("noticed {noticed}/12, got on top {on_top}/12");
        assert!(noticed >= 4, "hardly notices new windows: {noticed}/12");
        assert!(on_top >= 3, "hardly gets onto windows: {on_top}/12");

        // standing on the window: a slow drag carries him, a yank throws him off
        let mut env = base.clone();
        env.ie = Some(win);
        env.ie_prev = env.ie;
        env.ie_id = Some(7);
        env.ie_prev_id = env.ie_id;
        let mut r = Runner::new(momo(), (1000, win.t), false, "SitDown", &env);
        r.tick(&env);
        let moved = R { l: win.l + 10, r: win.r + 10, t: win.t - 5, b: win.b - 5 };
        env.ie_prev = env.ie;
        env.ie = Some(moved);
        let before = r.body.anchor;
        r.tick(&env);
        assert_eq!((r.body.anchor.0 - before.0, r.body.anchor.1 - before.1).1, -5, "didn't ride the window");
        env.ie_prev = env.ie;
        env.ie = Some(R { l: moved.l + 90, r: moved.r + 90, ..moved });
        r.tick(&env);
        assert_eq!(r.behavior, "ShakenOff", "not shaken off by a yank");
    }
}
