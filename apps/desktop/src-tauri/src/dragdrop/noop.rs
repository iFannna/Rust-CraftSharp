//! 未支持平台的拖放空实现。

use tauri::AppHandle;

#[derive(Clone, serde::Deserialize)]
pub struct Zone {
    pub id: String,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DragResult {
    pub dropped: bool,
    pub window: Option<String>,
    pub zone: Option<String>,
    pub same_source: bool,
    pub handled: bool,
}

pub fn install(_: &AppHandle, _: &str, _: isize) {}

pub fn install_all(_: &AppHandle) {}

pub fn set_zones(_: &str, _: Vec<Zone>) {}

pub fn set_hover_handler(_: impl Fn(&str, Option<&str>) + Send + Sync + 'static) {}

pub fn begin_file_drag(_: String, _: u32, _: Option<(String, String)>) -> DragResult {
    DragResult {
        dropped: false,
        window: None,
        zone: None,
        same_source: false,
        handled: false,
    }
}
