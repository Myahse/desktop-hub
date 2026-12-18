//! Every native widget, by category (each category file owns its widgets).

use super::kit::Def;
use std::sync::OnceLock;

pub mod apps;
pub mod appwidgets;
mod reply;
mod chat_open;
pub mod fun;
pub mod info;
pub mod media;
pub mod otaku;
pub mod design;
pub mod games;
pub mod productivity;
pub mod system;
pub mod time;

/// All widgets, in gallery order.
pub fn all() -> &'static [Def] {
    static ALL: OnceLock<Vec<Def>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = Vec::new();
        v.extend(time::defs());
        v.extend(system::defs());
        v.extend(productivity::defs());
        v.extend(info::defs());
        v.extend(media::defs());
        v.extend(fun::defs());
        v.extend(apps::defs());
        v.extend(appwidgets::defs());
        v.extend(otaku::defs());
        v.extend(design::defs());
        v.extend(games::defs());
        v
    })
}

pub fn find(id: &str) -> Option<&'static Def> {
    all().iter().find(|d| d.id == id)
}
