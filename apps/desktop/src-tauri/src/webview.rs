//! WebView2 行为收紧与开发者模式。

use tauri::AppHandle;

/// 隐藏窗口默认会被 WebView2 降频，设置面板和 HUD 控制页要等首次显示才补渲染。
/// 启动时关掉后台降频与遮挡判定，让隐藏页在启动阶段就完成加载。
#[cfg(windows)]
pub fn keep_hidden_webviews_active() {
    const FLAGS: &str = "--disable-background-timer-throttling --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-features=CalculateNativeWinOcclusion";
    let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    if existing.contains("disable-background-timer-throttling") {
        return;
    }
    let merged = if existing.is_empty() {
        FLAGS.to_string()
    } else {
        format!("{existing} {FLAGS}")
    };
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", merged);
}

/// 收紧 WebView2：关掉自带右键菜单与缩放，开发者工具和浏览器快捷键交给开发者模式控制
#[cfg(windows)]
pub fn harden_webviews(app: &AppHandle) {
    use tauri::Manager;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface;

    for window in app.webview_windows().values() {
        let _ = window.with_webview(|webview| unsafe {
            let controller = webview.controller();
            let Ok(core) = controller.CoreWebView2() else {
                return;
            };
            let Ok(settings) = core.Settings() else {
                return;
            };
            let _ = settings.SetAreDefaultContextMenusEnabled(false);
            let _ = settings.SetIsZoomControlEnabled(false);
            let _ = settings.SetAreDevToolsEnabled(false);
            if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
                let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(false);
            }
        });
    }
}

/// 开发者模式：放开或收起全部 WebView 的开发者工具与浏览器快捷键
#[cfg(windows)]
fn set_webview_dev_mode(app: &AppHandle, enabled: bool) {
    use tauri::Manager;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface;

    for window in app.webview_windows().values() {
        let _ = window.with_webview(move |webview| unsafe {
            let controller = webview.controller();
            let Ok(core) = controller.CoreWebView2() else {
                return;
            };
            let Ok(settings) = core.Settings() else {
                return;
            };
            let _ = settings.SetAreDevToolsEnabled(enabled);
            let _ = settings.SetAreDefaultContextMenusEnabled(enabled);
            let _ = settings.SetIsZoomControlEnabled(enabled);
            if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
                let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(enabled);
            }
        });
    }
}

/// 开发者模式状态由设置面板切换，所有窗口共享
static DEV_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 前端切换开发者模式，未支持平台直接忽略
#[tauri::command]
pub fn set_dev_mode(app: AppHandle, enabled: bool) {
    use tauri::Emitter;

    DEV_MODE.store(enabled, std::sync::atomic::Ordering::Relaxed);
    #[cfg(windows)]
    set_webview_dev_mode(&app, enabled);
    // 广播给已打开的所有窗口，页面层的拦截随之放开或收回
    let _ = app.emit("dev-mode-changed", enabled);
}

/// 新打开的窗口查询当前开发者模式状态
#[tauri::command]
pub fn dev_mode_state() -> bool {
    DEV_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

/// 打开调用窗口的开发者工具，仅在开发者模式解锁后由前端触发
#[tauri::command]
pub fn open_devtools(window: tauri::WebviewWindow) {
    window.open_devtools();
}
