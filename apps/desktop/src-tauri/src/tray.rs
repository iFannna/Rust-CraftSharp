//! 托盘图标与设置面板入口。

use tauri::AppHandle;

/// 托盘鼠标抬起事件，坐标是屏幕物理像素，供前端在光标处弹菜单。
#[derive(Clone, serde::Serialize)]
pub struct TrayPointer {
    pub button: &'static str,
    pub x: f64,
    pub y: f64,
}

/// 菜单动态文案需要的实时状态。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayState {
    status_bar: bool,
    inventory: bool,
    desktop_icons: bool,
    double_click_ms: u32,
}

#[tauri::command]
pub fn tray_state() -> TrayState {
    TrayState {
        status_bar: crate::hud::is_visible(),
        inventory: crate::hud::inventory::is_visible(),
        desktop_icons: crate::desktop::is_visible(),
        double_click_ms: double_click_ms(),
    }
}

#[cfg(windows)]
fn double_click_ms() -> u32 {
    #[link(name = "user32")]
    extern "system" {
        fn GetDoubleClickTime() -> u32;
    }
    // SAFETY: 只读取系统双击间隔
    unsafe { GetDoubleClickTime() }
}

#[cfg(not(windows))]
fn double_click_ms() -> u32 {
    500
}

pub fn show_settings(app: &AppHandle) {
    use tauri::Manager;

    let Some(window) = app.get_webview_window("settings") else {
        return;
    };
    let _ = window.set_skip_taskbar(false);
    let _ = window.show();
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    let _ = window.set_focus();
    crate::platform::raise(&window);
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::Emitter;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("CraftSharp")
        .on_tray_icon_event(|tray, event| {
            let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            else {
                return;
            };
            let button = match button {
                MouseButton::Left => "left",
                MouseButton::Right => "right",
                MouseButton::Middle => "middle",
            };
            let _ = tray.app_handle().emit(
                "tray-pointer",
                TrayPointer {
                    button,
                    x: position.x,
                    y: position.y,
                },
            );
        });

    if let Some(icon) =
        crate::appicon::tray_icon(app).or_else(|| app.default_window_icon().cloned())
    {
        builder = builder.icon(icon);
    }

    // Linux 托盘只有原生菜单，不派发点击事件
    #[cfg(target_os = "linux")]
    {
        use tauri::menu::{Menu, MenuItem};
        let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
        let exit = MenuItem::with_id(app, "exit", "退出", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&settings, &exit])?;
        builder = builder
            .menu(&menu)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "settings" => show_settings(app),
                "exit" => {
                    crate::slots::flush();
                    app.exit(0)
                }
                _ => {}
            });
    }

    builder.build(app)?;
    Ok(())
}
