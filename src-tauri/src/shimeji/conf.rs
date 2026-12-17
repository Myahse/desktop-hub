//! Reads a Shimeji mascot: `conf/actions.xml`, `conf/behaviors.xml` and its images —
//! the format Shimeji-ee and Shijima-Qt use, so community mascots run here too.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A generic XML element (local names, namespaces dropped).
#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<El>,
}

impl El {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    fn attr_map(&self) -> HashMap<String, String> {
        self.attrs.iter().cloned().collect()
    }
}

fn parse_xml(text: &str) -> Result<El, String> {
    use quick_xml::events::{BytesStart, Event};
    use quick_xml::Reader;
    let mut r = Reader::from_str(text);
    r.config_mut().trim_text(true);
    let mut stack: Vec<El> = vec![El { name: "#root".into(), ..Default::default() }];
    let start = |e: &BytesStart| -> El {
        let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
        let attrs = e
            .attributes()
            .flatten()
            .map(|a| {
                let k = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                let v = a.unescape_value().map(|v| v.to_string()).unwrap_or_else(|_| String::from_utf8_lossy(&a.value).to_string());
                (k, v)
            })
            .collect();
        El { name, attrs, kids: Vec::new() }
    };
    loop {
        match r.read_event().map_err(|e| format!("xml: {e}"))? {
            Event::Start(e) => stack.push(start(&e)),
            Event::Empty(e) => {
                let el = start(&e);
                stack.last_mut().unwrap().kids.push(el);
            }
            Event::End(_) => {
                let el = stack.pop().ok_or("xml: unbalanced")?;
                stack.last_mut().ok_or("xml: unbalanced")?.kids.push(el);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    stack.pop().ok_or_else(|| "xml: empty".to_string())
}

// Some mascots use the original Japanese config; map its names to the English ones.
fn en(name: &str) -> &str {
    match name {
        "マスコット" => "Mascot",
        "動作リスト" => "ActionList",
        "動作" => "Action",
        "動作参照" => "ActionReference",
        "アニメーション" => "Animation",
        "ポーズ" => "Pose",
        "行動リスト" => "BehaviorList",
        "行動" => "Behavior",
        "行動参照" => "BehaviorReference",
        "次の行動リスト" => "NextBehavior",
        "条件" => "Condition",
        "名前" => "Name",
        "種類" => "Type",
        "クラス" => "Class",
        "枠" => "BorderType",
        "画像" => "Image",
        "画像の基準座標" => "ImageAnchor",
        "移動速度" => "Velocity",
        "長さ" => "Duration",
        "頻度" => "Frequency",
        "追加" => "Add",
        "繰り返し" => "Loop",
        "固定" => "Stay",
        "移動" => "Move",
        "静止" => "Animate",
        "複合" => "Sequence",
        "選択" => "Select",
        "組み込み" => "Embedded",
        "地面" => "Floor",
        "壁" => "Wall",
        "天井" => "Ceiling",
        "目的地X" => "TargetX",
        "目的地Y" => "TargetY",
        _ => name,
    }
}

fn english(mut e: El) -> El {
    e.name = en(&e.name).to_string();
    e.attrs = e.attrs.into_iter().map(|(k, v)| (en(&k).to_string(), en(&v).to_string())).collect();
    e.kids = e.kids.into_iter().map(english).collect();
    e
}

#[derive(Debug, Clone)]
pub struct Pose {
    pub image: Option<usize>,
    pub image_right: Option<usize>,
    /// Where the anchor (the foot point) sits in the image, image pixels.
    pub anchor: (i32, i32),
    pub velocity: (i32, i32),
    pub duration: u32,
}

#[derive(Debug, Clone)]
pub struct Anim {
    pub cond: Option<String>,
    pub poses: Vec<Pose>,
}

impl Anim {
    pub fn total(&self) -> u32 {
        self.poses.iter().map(|p| p.duration.max(1)).sum::<u32>().max(1)
    }
    /// The pose at `t` ticks into the animation (looping).
    pub fn at(&self, t: u32) -> Option<&Pose> {
        let total = self.total();
        let mut t = t % total;
        for p in &self.poses {
            let d = p.duration.max(1);
            if t < d {
                return Some(p);
            }
            t -= d;
        }
        self.poses.last()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Stay,
    Move,
    Animate,
    Sequence,
    Select,
    /// A built-in action, by the last part of its Java class name (Fall, Jump, Dragged…).
    Embedded(String),
}

#[derive(Debug)]
pub struct Action {
    pub name: String,
    pub kind: Kind,
    pub border: Option<String>,
    pub attrs: HashMap<String, String>,
    pub anims: Vec<Anim>,
    pub kids: Vec<Child>,
}

#[derive(Debug)]
pub enum Child {
    Inline(Rc<Action>),
    Ref(String, HashMap<String, String>),
}

#[derive(Debug, Clone)]
pub struct NextRef {
    pub name: String,
    pub freq: f64,
    pub conds: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Behavior {
    pub name: String,
    pub action: String,
    pub freq: f64,
    pub hidden: bool,
    pub conds: Vec<String>,
    /// (add to the usual list?, the next behaviours)
    pub next: Option<(bool, Vec<NextRef>)>,
}

#[derive(Debug)]
pub struct Mascot {
    pub name: String,
    pub dir: PathBuf,
    pub actions: HashMap<String, Rc<Action>>,
    pub behaviors: Vec<Behavior>,
    pub images: Vec<PathBuf>,
}

impl Mascot {
    pub fn behavior(&self, name: &str) -> Option<&Behavior> {
        self.behaviors.iter().find(|b| b.name == name)
    }
}

struct Builder<'a> {
    img_dir: &'a Path,
    images: Vec<PathBuf>,
    index: HashMap<String, usize>,
}

impl Builder<'_> {
    fn image(&mut self, path: Option<&str>) -> Option<usize> {
        let p = path?.trim().trim_start_matches(['/', '\\']).to_string();
        if p.is_empty() {
            return None;
        }
        if let Some(i) = self.index.get(&p) {
            return Some(*i);
        }
        let i = self.images.len();
        self.images.push(self.img_dir.join(&p));
        self.index.insert(p, i);
        Some(i)
    }

    fn pair(s: Option<&str>) -> (i32, i32) {
        let mut it = s.unwrap_or("0,0").split(',').map(|v| v.trim().parse::<f64>().unwrap_or(0.0) as i32);
        (it.next().unwrap_or(0), it.next().unwrap_or(0))
    }

    fn anim(&mut self, e: &El) -> Anim {
        let poses = e
            .kids
            .iter()
            .filter(|k| k.name == "Pose")
            .map(|p| Pose {
                image: self.image(p.attr("Image")),
                image_right: self.image(p.attr("ImageRight")),
                anchor: Self::pair(p.attr("ImageAnchor")),
                velocity: Self::pair(p.attr("Velocity")),
                duration: p.attr("Duration").and_then(|d| d.trim().parse::<f64>().ok()).unwrap_or(1.0).max(1.0) as u32,
            })
            .collect();
        Anim { cond: e.attr("Condition").map(str::to_string), poses }
    }

    fn action(&mut self, e: &El) -> Action {
        let ty = e.attr("Type").unwrap_or("Stay");
        let kind = match ty {
            "Move" => Kind::Move,
            "Animate" => Kind::Animate,
            "Sequence" => Kind::Sequence,
            "Select" => Kind::Select,
            "Embedded" => Kind::Embedded(e.attr("Class").unwrap_or("").rsplit('.').next().unwrap_or("").to_string()),
            _ => Kind::Stay,
        };
        let anims = e.kids.iter().filter(|k| k.name == "Animation").map(|a| self.anim(a)).collect();
        let kids = e
            .kids
            .iter()
            .filter_map(|k| match k.name.as_str() {
                "Action" => Some(Child::Inline(Rc::new(self.action(k)))),
                "ActionReference" => {
                    let mut params = k.attr_map();
                    let name = params.remove("Name").unwrap_or_default();
                    Some(Child::Ref(name, params))
                }
                _ => None,
            })
            .collect();
        let mut attrs = e.attr_map();
        let name = attrs.remove("Name").unwrap_or_default();
        let border = attrs.remove("BorderType");
        Action { name, kind, border, attrs, anims, kids }
    }
}

fn collect_actions(e: &El, b: &mut Builder, out: &mut HashMap<String, Rc<Action>>) {
    for k in &e.kids {
        if k.name == "Action" {
            let a = Rc::new(b.action(k));
            // named inline actions can be referenced too
            register(&a, out);
        } else {
            collect_actions(k, b, out);
        }
    }
}

fn register(a: &Rc<Action>, out: &mut HashMap<String, Rc<Action>>) {
    if !a.name.is_empty() {
        out.entry(a.name.clone()).or_insert_with(|| a.clone());
    }
    for k in &a.kids {
        if let Child::Inline(c) = k {
            register(c, out);
        }
    }
}

fn freq(e: &El) -> f64 {
    e.attr("Frequency").and_then(|f| f.trim().parse().ok()).unwrap_or(0.0)
}

fn next_refs(e: &El, conds: &[String], out: &mut Vec<NextRef>) {
    for k in &e.kids {
        match k.name.as_str() {
            "BehaviorReference" => {
                let mut c = conds.to_vec();
                if let Some(x) = k.attr("Condition") {
                    c.push(x.to_string());
                }
                out.push(NextRef { name: k.attr("Name").unwrap_or("").to_string(), freq: freq(k), conds: c });
            }
            "Condition" => {
                let mut c = conds.to_vec();
                if let Some(x) = k.attr("Condition") {
                    c.push(x.to_string());
                }
                next_refs(k, &c, out);
            }
            _ => {}
        }
    }
}

fn collect_behaviors(e: &El, conds: &[String], out: &mut Vec<Behavior>) {
    for k in &e.kids {
        match k.name.as_str() {
            "Behavior" => {
                let name = k.attr("Name").unwrap_or("").to_string();
                let mut c = conds.to_vec();
                if let Some(x) = k.attr("Condition") {
                    c.push(x.to_string());
                }
                let next = k.kids.iter().find(|n| n.name == "NextBehavior").map(|n| {
                    let add = n.attr("Add").map(|a| a.trim() == "true").unwrap_or(true);
                    let mut refs = Vec::new();
                    next_refs(n, &[], &mut refs);
                    (add, refs)
                });
                out.push(Behavior {
                    action: k.attr("Action").unwrap_or(&name).to_string(),
                    name,
                    freq: freq(k),
                    hidden: k.attr("Hidden").is_some_and(|h| h.trim() == "true"),
                    conds: c,
                    next,
                });
            }
            "Condition" => {
                let mut c = conds.to_vec();
                if let Some(x) = k.attr("Condition") {
                    c.push(x.to_string());
                }
                collect_behaviors(k, &c, out);
            }
            _ => collect_behaviors(k, conds, out),
        }
    }
}

fn read(path: &Path) -> Result<El, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    parse_xml(text.trim_start_matches('\u{feff}')).map(english)
}

/// Finds a file in the mascot's own conf folder first, then a shared one beside it.
fn conf_file(dir: &Path, file: &str) -> Option<PathBuf> {
    let candidates = [dir.join("conf").join(file), dir.join("../../conf").join(file), dir.join(file)];
    candidates.into_iter().find(|p| p.exists())
}

/// Loads the mascot in `dir` (the folder holding its images and, usually, `conf/`).
pub fn load(dir: &Path) -> Result<Mascot, String> {
    let actions_path = conf_file(dir, "actions.xml").ok_or("no actions.xml")?;
    let behaviors_path = conf_file(dir, "behaviors.xml").ok_or("no behaviors.xml")?;
    let mut b = Builder { img_dir: dir, images: Vec::new(), index: HashMap::new() };
    let mut actions = HashMap::new();
    collect_actions(&read(&actions_path)?, &mut b, &mut actions);
    let mut behaviors = Vec::new();
    collect_behaviors(&read(&behaviors_path)?, &[], &mut behaviors);
    if actions.is_empty() || behaviors.is_empty() {
        return Err("no actions or behaviours".into());
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Mascot".into());
    Ok(Mascot { name, dir: dir.to_path_buf(), actions, behaviors, images: b.images })
}
