//! 图标与皮肤预览命令。

use tauri::AppHandle;

/// 获取格子图标，返回目标尺寸的 Data URL；解码与缩放都在后台线程。
#[tauri::command]
pub async fn slot_icon(path: String, show_target_icon: bool, size: Option<u32>) -> Option<String> {
    let size = size.unwrap_or(32);
    tauri::async_runtime::spawn_blocking(move || {
        crate::icons::data_url(&path, show_target_icon, size)
    })
    .await
    .ok()
    .flatten()
}

/// 自定义皮肤读为 data URL，预览与物品栏共用
#[tauri::command]
pub fn read_skin_data_url(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
    let image = image::load_from_memory(&bytes).map_err(|error| error.to_string())?;
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        crate::base64::encode(&png)
    ))
}

/// 更换应用图标：托盘、窗口、程序文件与快捷方式一起更新
#[tauri::command]
pub async fn set_app_icon(app: AppHandle, png: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::appicon::apply(&app, png))
        .await
        .map_err(|error| error.to_string())?
}

/// 窗口页面挂载后同步当前应用图标，覆盖运行期新建的弹窗与预览窗口
#[tauri::command]
pub async fn sync_window_icon(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), String> {
    crate::appicon::apply_to_window(&app, &window)
}
