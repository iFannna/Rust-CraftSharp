//! 应用级命令：标题栏分屏命中与全局热键。

use tauri::AppHandle;

/// 给自定义标题栏安装最大化按钮分屏命中。
#[tauri::command]
pub fn install_caption_hook(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = window.set_maximizable(true);
        let hwnd = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
        let label = window.label().to_string();
        let hook_app = app.clone();
        app.run_on_main_thread(move || {
            crate::platform::install_caption_hook(hwnd, hook_app, label);
        })
        .map_err(|error| error.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let _ = (app, window);
    }
    Ok(())
}

#[tauri::command]
pub fn register_hotkeys(app: AppHandle, actions: Vec<String>) {
    #[cfg(any(windows, target_os = "linux"))]
    crate::hotkeys::register(&app, actions);
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (app, actions);
}

#[tauri::command]
pub fn hotkey_failures() -> Vec<String> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        crate::hotkeys::failures()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Vec::new()
    }
}
