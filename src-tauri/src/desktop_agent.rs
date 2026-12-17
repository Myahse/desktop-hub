use serde::Serialize;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopAgentContext {
    pub foreground: String,
    pub foreground_app: Option<String>,
    pub widgets_visible: bool,
    pub cursor_near_bottom: bool,
    pub cursor_near_top: bool,
}

#[tauri::command]
pub fn get_desktop_agent_context(app: AppHandle) -> DesktopAgentContext {
    #[cfg(windows)]
    {
        return native::desktop_agent_context(&app);
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        DesktopAgentContext {
            foreground: "desktop".into(),
            foreground_app: None,
            widgets_visible: true,
            cursor_near_bottom: false,
            cursor_near_top: false,
        }
    }
}

#[cfg(windows)]
mod native {
    use super::DesktopAgentContext;
    use crate::native;
    use tauri::AppHandle;

    pub fn desktop_agent_context(app: &AppHandle) -> DesktopAgentContext {
        let (foreground, foreground_app) = native::foreground_context(app);
        let (cursor_near_bottom, cursor_near_top) = native::cursor_screen_edges(72, 48);
        DesktopAgentContext {
            foreground,
            foreground_app,
            widgets_visible: native::widget_layer_is_visible(),
            cursor_near_bottom,
            cursor_near_top,
        }
    }
}
