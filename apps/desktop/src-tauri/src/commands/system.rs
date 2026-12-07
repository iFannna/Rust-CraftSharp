//! 系统集成命令：指标、开机自启、窗口层级与数据清理。

use tauri::AppHandle;

/// BOSS 血条数据映射：电池、内存、CPU、GPU 占用，取值 0-1。
#[tauri::command]
pub async fn system_metrics() -> crate::metrics::SystemMetrics {
    tauri::async_runtime::spawn_blocking(crate::metrics::collect)
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub fn set_autostart(enabled: bool, open_settings: bool) -> Result<(), String> {
    crate::autostart::set(enabled, open_settings)
}

/// 更新 HUD 窗口的可命中矩形，透明像素穿透到桌面。
#[tauri::command]
pub fn set_hit_mask(app: AppHandle, label: String, runs: Vec<[i32; 4]>) {
    #[cfg(windows)]
    crate::hitmask::update(&app, &label, runs);
    #[cfg(not(windows))]
    let _ = (app, label, runs);
}

/// 自绘窗口拖动，返回拖动结束后的物理像素位置。
#[tauri::command]
pub async fn drag_window(app: AppHandle, label: String) -> Option<[i32; 2]> {
    use tauri::Manager;

    let window = app.get_webview_window(&label)?;
    tauri::async_runtime::spawn_blocking(move || crate::windowdrag::drag(&window))
        .await
        .ok()
        .flatten()
        .map(|(x, y)| [x, y])
}

/// 显示或隐藏 Windows 桌面图标。
#[tauri::command]
pub fn toggle_desktop_icons() -> Result<(), String> {
    crate::desktop::toggle()
}

#[tauri::command]
pub fn exit_app(app: AppHandle) {
    crate::slots::flush();
    app.exit(0);
}

/// 调试页清除数据：清理应用自身数据并写回默认配置，保留已打开窗口
#[tauri::command]
pub async fn clear_app_data(app: AppHandle, payload: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::appdata::clear(&app, &payload))
        .await
        .map_err(|error| error.to_string())?
}

/// 清除数据后重新加载配置驱动的窗口；设置面板保留当前页面与开发者模式
#[tauri::command]
pub fn reload_app_windows(app: AppHandle) {
    use tauri::Manager;

    for label in ["hud", "entity-preview"] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.reload();
        }
    }
}

/// WebView 自行 show 后补一次置顶，X11 下由平台层完成。
#[tauri::command]
pub fn raise_window(app: AppHandle, label: String) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.set_focus();
        crate::platform::raise(&window);
    }
}

/// Linux 上经窗口管理器激活窗口，使其提到当前活动窗口之上并取得焦点
#[tauri::command]
pub fn activate_window(app: AppHandle, label: String) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(&label) {
        crate::platform::focus(&window);
    }
}

/// 物品栏是菜单类置顶窗口，普通弹窗会被它盖住；物品栏可见时把弹窗也归到同类
#[tauri::command]
pub fn prepare_dialog_window(app: AppHandle, label: String) {
    use tauri::Manager;
    if !crate::hud::inventory::is_visible() {
        return;
    }
    if let Some(window) = app.get_webview_window(&label) {
        crate::platform::prepare_menu(&window);
    }
}

/// 菜单窗口显示前定好窗口类型，避免映射完成后窗口管理器不再重新分层
#[tauri::command]
pub fn prepare_menu_window(app: AppHandle, label: String) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(&label) {
        crate::platform::prepare_menu(&window);
    }
}

/// 独立弹窗显示后叠到同层浮层最上，Linux 菜单被物品栏压住时使用
#[tauri::command]
pub fn restack_window(app: AppHandle, label: String) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(&label) {
        crate::platform::restack_top(&window);
        // 只有菜单调用这里：菜单类窗口不会自动拿到焦点，关闭条件也只能由真实输入判定
        crate::platform::focus(&window);
        crate::platform::watch_menu_close(&app, &label);
    }
}
