use crate::db::{get_setting, set_setting, DbState};
use serde::{Deserialize, Serialize};
use tauri::State;

const DEFAULT_LAYOUT: &str = include_str!("default_layout.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopTile {
    pub id: String,
    pub kind: String,
    pub col: i64,
    pub row: i64,
    pub col_span: i64,
    pub row_span: i64,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub placement: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub config: Option<serde_json::Value>,
    /// Custom size in DIPs (overrides `size`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w_px: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h_px: Option<f64>,
    /// Tiles with the same group move together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopLayout {
    pub cols: i64,
    pub row_height: i64,
    pub tiles: Vec<DesktopTile>,
}

#[tauri::command]
pub fn get_desktop_layout(db: State<DbState>) -> Result<DesktopLayout, String> {
    load(&db)
}

/// The saved layout (or the default one).
pub fn load(db: &DbState) -> Result<DesktopLayout, String> {
    let raw = get_setting(&db.lock(), "desktop_layout").unwrap_or_default();
    if raw.trim().is_empty() {
        return serde_json::from_str(DEFAULT_LAYOUT).map_err(|e| e.to_string());
    }
    serde_json::from_str(&raw).map_err(|e| format!("Bad saved layout: {e}"))
}

#[tauri::command]
pub fn set_desktop_layout(db: State<DbState>, layout: DesktopLayout) -> Result<(), String> {
    save(&db, &layout)
}

pub fn save(db: &DbState, layout: &DesktopLayout) -> Result<(), String> {
    let json = serde_json::to_string(layout).map_err(|e| e.to_string())?;
    set_setting(&db.lock(), "desktop_layout", &json)
}
