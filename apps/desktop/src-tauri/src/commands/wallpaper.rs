//! 壁纸命令：列表、存储目录与布局应用。

use tauri::AppHandle;

/// 拉取壁纸列表，网络请求放到阻塞线程
#[tauri::command]
pub async fn wallpaper_list(
    page: u32,
    kind: String,
    sort: String,
) -> Result<crate::wallpaper::Page, String> {
    tauri::async_runtime::spawn_blocking(move || crate::wallpaper::list(page, &kind, &sort))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn wallpaper_monitors(app: AppHandle) -> Vec<crate::wallpaper::MonitorInfo> {
    tauri::async_runtime::spawn_blocking(move || crate::wallpaper::monitors(&app))
        .await
        .unwrap_or_default()
}

/// 应用整套壁纸布局：同步、按屏独立或跨屏拼接
#[tauri::command]
pub async fn wallpaper_apply_layout(
    app: AppHandle,
    plan: serde_json::Value,
) -> Result<crate::wallpaper::ApplyResult, String> {
    let plan: crate::wallpaper::layout::Plan =
        serde_json::from_value(plan).map_err(|error| format!("壁纸参数无效：{error}"))?;
    tauri::async_runtime::spawn_blocking(move || crate::wallpaper::apply_plan(&app, plan))
        .await
        .map_err(|error| error.to_string())?
}

/// 另存为对话框必须由主线程打开，异步命令里等待结果
#[tauri::command]
pub async fn wallpaper_pick_path(window: tauri::Window, title: String) -> Option<String> {
    use tauri::Manager;

    #[cfg(windows)]
    let owner = window
        .hwnd()
        .ok()
        .map(|handle| handle.0 as isize)
        .unwrap_or(0);
    #[cfg(not(windows))]
    let owner = 0;
    let app = window.app_handle().clone();
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    app.run_on_main_thread(move || {
        let _ = sender.try_send(crate::wallpaper::pick(&title, owner));
    })
    .ok()?;
    receiver.recv().await.flatten()
}

#[tauri::command]
pub async fn wallpaper_export(id: String, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::wallpaper::export(&id, &path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn wallpaper_session() -> bool {
    crate::wallpaper::session()
}

#[tauri::command]
pub fn wallpaper_storage(app: AppHandle) -> String {
    crate::wallpaper::storage_path(&app)
}

/// 切换壁纸存储目录，复制期间不中断正在播放的动态壁纸
#[tauri::command]
pub async fn wallpaper_migrate_storage(app: AppHandle, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::wallpaper::migrate_storage(&app, &path))
        .await
        .map_err(|error| error.to_string())?
}

/// 文件夹选择器同样必须由主线程打开
#[tauri::command]
pub async fn wallpaper_pick_folder(window: tauri::Window, title: String) -> Option<String> {
    use tauri::Manager;

    #[cfg(windows)]
    let owner = window
        .hwnd()
        .ok()
        .map(|handle| handle.0 as isize)
        .unwrap_or(0);
    #[cfg(not(windows))]
    let owner = 0;
    let app = window.app_handle().clone();
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    app.run_on_main_thread(move || {
        let _ = sender.try_send(crate::wallpaper::pick_folder(&title, owner));
    })
    .ok()?;
    receiver.recv().await.flatten()
}

/// 恢复默认存储目录，同时把缓存迁回应用数据目录
#[tauri::command]
pub async fn wallpaper_reset_storage(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::wallpaper::reset_storage(&app))
        .await
        .map_err(|error| error.to_string())?
}

/// 在资源管理器中打开存储目录
#[tauri::command]
pub fn wallpaper_open_storage(app: AppHandle) -> Result<(), String> {
    crate::wallpaper::open_storage(&app)
}

#[tauri::command]
pub fn wallpaper_watch_login(app: AppHandle) {
    crate::wallpaper::watch_login(&app);
}

#[tauri::command]
pub fn wallpaper_logout(app: AppHandle) {
    crate::wallpaper::logout(&app);
}
