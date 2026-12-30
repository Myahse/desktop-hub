//! The card where you choose how he looks: every line steps through what there is, and he wears it at once.

use crate::glass::{Glass, Part};
use crate::outfit::{Outfit, ALL};

pub struct Wardrobe {
    card: Glass,
    fr: bool,
    /// how he looked when you opened it
    before: Outfit,
}

pub fn parts(o: &Outfit, fr: bool) -> Vec<Part> {
    let t = |a: &str, b: &str| if fr { b } else { a }.to_string();
    let mut v = vec![Part::Title(t("How shall I look?", "Je m'habille comment ?"))];
    let mut o = *o;
    for (name, en, f, all) in ALL {
        let x = &all[(*o.slot(name) as usize).min(all.len() - 1)];
        let dot = (x.part.is_empty() && !matches!(*name, "head" | "face" | "neck" | "back" | "size")).then_some(x.rgb);
        v.push(Part::Step(name, t(en, f), t(x.en, x.fr), dot));
    }
    v.push(Part::Buttons(vec![("back", t("Undo", "Annuler"), false), ("luck", t("Surprise me", "Au hasard"), false), ("close", t("Done", "Terminé"), true)]));
    v
}

impl Wardrobe {
    pub fn new(at: (f32, f32), o: &Outfit, fr: bool) -> Option<Wardrobe> {
        Some(Wardrobe { card: Glass::card(parts(o, fr), at)?, fr, before: *o })
    }

    /// True when he has something else on now.
    pub fn tick(&mut self, o: &mut Outfit, mut luck: impl FnMut() -> f32) -> bool {
        let was = *o;
        match self.card.tick().as_deref() {
            Some("close") => self.card.leave(),
            Some("back") => *o = self.before,
            Some("luck") => o.surprise(&mut luck),
            Some(id) => {
                if let Some((name, up)) = id.strip_suffix("#+").map(|n| (n, true)).or(id.strip_suffix("#-").map(|n| (n, false))) {
                    if let Some(n) = ALL.iter().find(|a| a.0 == name).map(|a| a.3.len() as u8) {
                        let s = o.slot(name);
                        *s = if up { (*s + 1) % n } else { (*s + n - 1) % n };
                    }
                }
            }
            None => {}
        }
        if *o != was {
            self.card.renew(parts(o, self.fr));
        }
        *o != was
    }

    pub fn close(&mut self) {
        self.card.leave();
    }

    pub fn over(&self) -> bool {
        self.card.gone()
    }
}
