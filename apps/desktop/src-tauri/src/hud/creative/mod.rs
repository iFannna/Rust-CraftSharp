//! 创造物品栏：26.3 原版参数、与物品栏一致的原生分层窗口。
//! 入口由调试页按钮调用，窗口懒加载；数据/字体在后台预热，首次打开不阻塞。

mod data;
mod draw;
pub mod font;
mod icons;
mod layout;
mod player;
mod screen;
mod special;

#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod linux;

use tauri::AppHandle;

pub fn init(app: &AppHandle) {
    #[cfg(windows)]
    windows::init(app.clone());
    #[cfg(target_os = "linux")]
    linux::init(app.clone());
    std::thread::spawn(|| {
        let _ = data::get();
        font::load();
    });
    if let Some(path) = std::env::var_os("CRAFTSHARP_CREATIVE_DRIVER") {
        let handle = app.clone();
        std::thread::spawn(move || {
            let path = std::path::PathBuf::from(path);
            let mut last = String::new();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(120));
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                let text = text.trim().to_string();
                if text.is_empty() || text == last {
                    continue;
                }
                last = text.clone();
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    #[cfg(windows)]
                    windows::debug_command(&text);
                });
            }
        });
    }

}

/// 调试页按钮：打开/关闭创造物品栏。命令线程不一定是窗口线程，统一切回主线程执行。
pub fn toggle(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        windows::toggle(&handle);
        #[cfg(target_os = "linux")]
        linux::toggle(&handle);
    });
}

pub fn close() {
    #[cfg(windows)]
    windows::close();
    #[cfg(target_os = "linux")]
    linux::close();
}

pub fn is_open() -> bool {
    #[cfg(windows)]
    {
        windows::is_open()
    }
    #[cfg(target_os = "linux")]
    {
        linux::is_open()
    }
}


/// 读取设置里的界面语言：0=英文、1=中文（与内嵌数据顺序一致）。
fn language_index(app: &AppHandle) -> usize {
    let Some(text) = crate::settings::read(app) else { return 1 };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { return 1 };
    match value.pointer("/system/language").and_then(|value| value.as_str()) {
        Some(language) if language.to_ascii_lowercase().starts_with("en") => 0,
        _ => 1,
    }
}






