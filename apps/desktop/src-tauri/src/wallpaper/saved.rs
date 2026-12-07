//! 动态壁纸布局持久化：应用退出后重启仍能恢复同一套壁纸。

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::store::Transform;

const FILE: &str = "wallpaper-dynamic.json";

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub id: String,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub transform: Option<Transform>,
    #[serde(default)]
    pub span: bool,
}

fn path(app: &AppHandle) -> PathBuf {
    crate::paths::state(app).join(FILE)
}

pub fn load(app: &AppHandle) -> Vec<Saved> {
    fs::read(path(app))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, items: &[Saved]) {
    let file = path(app);
    if items.is_empty() {
        let _ = fs::remove_file(file);
        return;
    }
    let Ok(bytes) = serde_json::to_vec(items) else {
        return;
    };
    let temp = file.with_extension("tmp");
    if fs::write(&temp, bytes).is_ok() {
        let _ = fs::rename(&temp, &file);
    }
}
