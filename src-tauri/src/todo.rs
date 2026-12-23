//! Your to-do list: one list, shared by the Hub's Tasks page and the To-do widgets.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const KEY: &str = "todo_list";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub text: String,
    pub done: bool,
}

/// None: no list saved yet.
pub fn list(app: &AppHandle) -> Option<Vec<Item>> {
    let db = app.try_state::<crate::db::DbState>()?;
    let raw = crate::db::get_setting(&db.lock(), KEY).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save(app: &AppHandle, items: &[Item]) {
    if let (Some(db), Ok(s)) = (app.try_state::<crate::db::DbState>(), serde_json::to_string(items)) {
        let _ = crate::db::set_setting(&db.lock(), KEY, &s);
    }
    crate::native_desk::wake();
}
