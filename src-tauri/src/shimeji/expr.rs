//! The small JavaScript expressions Shimeji configs carry: `${…}` (worked out once, when
//! an action starts) and `#{…}` (worked out every tick). Numbers, true/false, dotted
//! names (`mascot.environment.workArea.left`), calls (`Math.random()`,
//! `….floor.isOn(mascot.anchor)`), arithmetic, comparisons, `&& || !` and `? :`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Val {
    Num(f64),
    Bool(bool),
    Point(f64, f64),
    Nothing,
}

impl Val {
    pub fn num(self) -> f64 {
        match self {
            Val::Num(n) => n,
            Val::Bool(b) => b as i32 as f64,
            _ => f64::NAN,
        }
    }
    pub fn truthy(self) -> bool {
        match self {
            Val::Num(n) => n != 0.0 && !n.is_nan(),
            Val::Bool(b) => b,
            Val::Point(..) => true,
            Val::Nothing => false,
        }
    }
}

/// What names mean: the mascot, its surroundings, the action's own variables.
pub trait Ctx {
    fn get(&self, path: &str) -> Val;
    fn call(&self, path: &str, args: &[Val]) -> Val;
}

#[derive(Debug)]
enum E {
    Num(f64),
    Bool(bool),
    Path(String),
    Call(String, Vec<E>),
    Neg(Box<E>),
    Not(Box<E>),
    Bin(&'static str, Box<E>, Box<E>),
    Cond(Box<E>, Box<E>, Box<E>),
}

#[derive(Debug, Clone, PartialEq)]
enum T {
    Num(f64),
    Id(String),
    Op(&'static str),
    LP,
    RP,
    Comma,
}

const OPS: [&str; 19] = ["===", "!==", "==", "!=", "<=", ">=", "&&", "||", "<", ">", "+", "-", "*", "/", "%", "!", "?", ":", "."];

fn lex(s: &str) -> Option<Vec<T>> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let st = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            out.push(T::Num(c[st..i].iter().collect::<String>().parse().ok()?));
        } else if ch.is_alphabetic() || ch == '_' || ch == '$' {
            // a dotted name: a.b.c
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$' || (c[i] == '.' && c.get(i + 1).is_some_and(|n| n.is_alphabetic() || *n == '_'))) {
                i += 1;
            }
            out.push(T::Id(c[st..i].iter().collect()));
        } else if ch == '(' {
            out.push(T::LP);
            i += 1;
        } else if ch == ')' {
            out.push(T::RP);
            i += 1;
        } else if ch == ',' {
            out.push(T::Comma);
            i += 1;
        } else {
            let rest: String = c[i..(i + 3).min(c.len())].iter().collect();
            let op = OPS.iter().find(|o| rest.starts_with(**o))?;
            out.push(T::Op(op));
            i += op.len();
        }
    }
    Some(out)
}

struct P {
    t: Vec<T>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<&T> {
        self.t.get(self.i)
    }
    fn op(&mut self, o: &str) -> bool {
        if matches!(self.peek(), Some(T::Op(x)) if *x == o) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Option<E> {
        let c = self.or()?;
        if self.op("?") {
            let a = self.expr()?;
            if !self.op(":") {
                return None;
            }
            let b = self.expr()?;
            return Some(E::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Some(c)
    }
    fn bin(&mut self, ops: &[&'static str], next: fn(&mut P) -> Option<E>) -> Option<E> {
        let mut l = next(self)?;
        'outer: loop {
            for o in ops {
                if self.op(o) {
                    let r = next(self)?;
                    l = E::Bin(o, Box::new(l), Box::new(r));
                    continue 'outer;
                }
            }
            return Some(l);
        }
    }
    fn or(&mut self) -> Option<E> {
        self.bin(&["||"], P::and)
    }
    fn and(&mut self) -> Option<E> {
        self.bin(&["&&"], P::eq)
    }
    fn eq(&mut self) -> Option<E> {
        self.bin(&["===", "!==", "==", "!="], P::rel)
    }
    fn rel(&mut self) -> Option<E> {
        self.bin(&["<=", ">=", "<", ">"], P::add)
    }
    fn add(&mut self) -> Option<E> {
        self.bin(&["+", "-"], P::mul)
    }
    fn mul(&mut self) -> Option<E> {
        self.bin(&["*", "/", "%"], P::un)
    }
    fn un(&mut self) -> Option<E> {
        if self.op("-") {
            return Some(E::Neg(Box::new(self.un()?)));
        }
        if self.op("+") {
            return self.un();
        }
        if self.op("!") {
            return Some(E::Not(Box::new(self.un()?)));
        }
        self.prim()
    }
    fn prim(&mut self) -> Option<E> {
        let t = self.t.get(self.i)?.clone();
        self.i += 1;
        match t {
            T::Num(n) => Some(E::Num(n)),
            T::Id(id) => {
                if id == "true" {
                    return Some(E::Bool(true));
                }
                if id == "false" {
                    return Some(E::Bool(false));
                }
                if self.peek() == Some(&T::LP) {
                    self.i += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(&T::RP) {
                        loop {
                            args.push(self.expr()?);
                            if self.peek() == Some(&T::Comma) {
                                self.i += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if self.peek() != Some(&T::RP) {
                        return None;
                    }
                    self.i += 1;
                    return Some(E::Call(id, args));
                }
                Some(E::Path(id))
            }
            T::LP => {
                let e = self.expr()?;
                if self.peek() != Some(&T::RP) {
                    return None;
                }
                self.i += 1;
                Some(e)
            }
            _ => None,
        }
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<Rc<E>>>> = RefCell::new(HashMap::new());
}

fn parse(src: &str) -> Option<Rc<E>> {
    CACHE.with(|c| {
        if let Some(e) = c.borrow().get(src) {
            return e.clone();
        }
        let parsed = lex(src).and_then(|t| {
            let mut p = P { t, i: 0 };
            let e = p.expr()?;
            (p.i == p.t.len()).then_some(e)
        });
        if parsed.is_none() {
            eprintln!("[shimeji] can't read expression: {src}");
        }
        let parsed = parsed.map(Rc::new);
        c.borrow_mut().insert(src.to_string(), parsed.clone());
        parsed
    })
}

pub fn random() -> f64 {
    use std::cell::Cell;
    thread_local!(static S: Cell<u64> = Cell::new(0x9E3779B97F4A7C15 ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)));
    S.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}

fn ev(e: &E, ctx: &dyn Ctx) -> Val {
    match e {
        E::Num(n) => Val::Num(*n),
        E::Bool(b) => Val::Bool(*b),
        E::Path(p) => match p.as_str() {
            // a few configs write Math.random without the brackets
            "Math.random" => Val::Num(random()),
            "Math.PI" => Val::Num(std::f64::consts::PI),
            _ => ctx.get(p),
        },
        E::Call(f, args) => {
            let a: Vec<Val> = args.iter().map(|x| ev(x, ctx)).collect();
            let n = |i: usize| a.get(i).map(|v| v.num()).unwrap_or(f64::NAN);
            match f.as_str() {
                "Math.random" => Val::Num(random()),
                "Math.floor" => Val::Num(n(0).floor()),
                "Math.ceil" => Val::Num(n(0).ceil()),
                "Math.round" => Val::Num(n(0).round()),
                "Math.abs" => Val::Num(n(0).abs()),
                "Math.sqrt" => Val::Num(n(0).sqrt()),
                "Math.sin" => Val::Num(n(0).sin()),
                "Math.cos" => Val::Num(n(0).cos()),
                "Math.min" => Val::Num(a.iter().map(|v| v.num()).fold(f64::INFINITY, f64::min)),
                "Math.max" => Val::Num(a.iter().map(|v| v.num()).fold(f64::NEG_INFINITY, f64::max)),
                _ => ctx.call(f, &a),
            }
        }
        E::Neg(x) => Val::Num(-ev(x, ctx).num()),
        E::Not(x) => Val::Bool(!ev(x, ctx).truthy()),
        E::Cond(c, a, b) => {
            if ev(c, ctx).truthy() {
                ev(a, ctx)
            } else {
                ev(b, ctx)
            }
        }
        E::Bin(op, l, r) => {
            if *op == "&&" {
                let lv = ev(l, ctx);
                return if lv.truthy() { ev(r, ctx) } else { lv };
            }
            if *op == "||" {
                let lv = ev(l, ctx);
                return if lv.truthy() { lv } else { ev(r, ctx) };
            }
            let (a, b) = (ev(l, ctx), ev(r, ctx));
            let (x, y) = (a.num(), b.num());
            match *op {
                "+" => Val::Num(x + y),
                "-" => Val::Num(x - y),
                "*" => Val::Num(x * y),
                "/" => Val::Num(x / y),
                "%" => Val::Num(x % y),
                "<" => Val::Bool(x < y),
                ">" => Val::Bool(x > y),
                "<=" => Val::Bool(x <= y),
                ">=" => Val::Bool(x >= y),
                "==" | "===" => Val::Bool(if let (Val::Bool(p), Val::Bool(q)) = (a, b) { p == q } else { x == y }),
                "!=" | "!==" => Val::Bool(if let (Val::Bool(p), Val::Bool(q)) = (a, b) { p != q } else { x != y }),
                _ => Val::Nothing,
            }
        }
    }
}

/// Works out an attribute value: `${…}` / `#{…}` expressions, numbers, true/false.
pub fn eval_attr(raw: &str, ctx: &dyn Ctx) -> Val {
    let s = raw.trim();
    if (s.starts_with("${") || s.starts_with("#{")) && s.ends_with('}') {
        return parse(&s[2..s.len() - 1]).map(|e| ev(&e, ctx)).unwrap_or(Val::Nothing);
    }
    if let Ok(n) = s.parse::<f64>() {
        return Val::Num(n);
    }
    match s {
        "true" => Val::Bool(true),
        "false" => Val::Bool(false),
        _ => Val::Nothing,
    }
}

/// `#{…}` values change every tick; everything else is fixed once worked out.
pub fn is_dynamic(raw: &str) -> bool {
    raw.trim_start().starts_with("#{")
}

#[cfg(test)]
mod tests {
    use super::*;
    struct C;
    impl Ctx for C {
        fn get(&self, p: &str) -> Val {
            match p {
                "mascot.anchor.x" => Val::Num(10.0),
                "mascot.environment.cursor.x" => Val::Num(50.0),
                "mascot.lookRight" => Val::Bool(true),
                "mascot.anchor" => Val::Point(10.0, 20.0),
                _ => Val::Nothing,
            }
        }
        fn call(&self, p: &str, a: &[Val]) -> Val {
            Val::Bool(p.ends_with("isOn") && a.first() == Some(&Val::Point(10.0, 20.0)))
        }
    }
    #[test]
    fn reads_configs() {
        assert_eq!(eval_attr("${mascot.anchor.x < mascot.environment.cursor.x}", &C), Val::Bool(true));
        assert_eq!(eval_attr("${mascot.lookRight ? 10 : -10}", &C), Val::Num(10.0));
        assert_eq!(eval_attr("#{mascot.environment.floor.isOn(mascot.anchor) || false}", &C), Val::Bool(true));
        assert_eq!(eval_attr("${!mascot.environment.floor.isOn(mascot.anchor)}", &C), Val::Bool(false));
        assert_eq!(eval_attr("${(1+2)*3 - 4 % 3}", &C), Val::Num(8.0));
        let r = eval_attr("${100+Math.random()*100}", &C).num();
        assert!((100.0..200.0).contains(&r));
        assert_eq!(eval_attr("64", &C), Val::Num(64.0));
    }
}
