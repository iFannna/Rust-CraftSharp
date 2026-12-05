//! settings.json：前端配置的唯一持久化文件，启动时注入 WebView 的 localStorage。

use std::fs;
use std::path::PathBuf;

use tauri::AppHandle;

fn path(app: &AppHandle) -> PathBuf {
    crate::paths::settings(app)
}

pub fn read(app: &AppHandle) -> Option<String> {
    fs::read_to_string(path(app)).ok()
}

/// 原生层启动时读取全局 3D 动画帧率，未配置时回退垂直同步
pub fn animation_fps(app: &AppHandle) -> Option<String> {
    read_json(app)?
        .get("system")?
        .get("animationFps")?
        .as_str()
        .map(str::to_owned)
}

fn read_json(app: &AppHandle) -> Option<serde_json::Value> {
    serde_json::from_str(&read(app)?).ok()
}

fn write_value(app: &AppHandle, value: &serde_json::Value) -> Result<(), String> {
    let path = path(app);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, value.to_string()).map_err(|error| error.to_string())?;
    fs::rename(&temp, &path).map_err(|error| error.to_string())
}

/// 原子写入；非法 JSON 直接拒绝，避免把设置文件写坏。
pub fn write(app: &AppHandle, payload: &str) -> Result<(), String> {
    let next: serde_json::Value =
        serde_json::from_str(payload).map_err(|error| error.to_string())?;
    if !next.is_object() {
        return Err("设置必须是 JSON 对象".into());
    }
    write_value(app, &next)
}

/// 在页面脚本之前把文件内容写进 localStorage，前端保持同步读取。
pub fn init_script(app: &AppHandle) -> String {
    let moves = serde_json::to_string(&crate::paths::migrations(app)).unwrap_or_else(|_| "[]".into());
    let mut script = format!("window.__CRAFTSHARP_MOVED__={moves};");
    match read_json(app).and_then(|value| serde_json::to_string(&value.to_string()).ok()) {
        Some(literal) => script.push_str(&format!(
            "window.__CRAFTSHARP_SETTINGS_EXISTS__=true;\
             try{{localStorage.setItem(\"craftsharp.config.v1\",{literal})}}catch(e){{}}"
        )),
        None => script.push_str("window.__CRAFTSHARP_SETTINGS_EXISTS__=false;"),
    }
    script
}
