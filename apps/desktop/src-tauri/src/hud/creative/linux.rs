//! 创造物品栏 Linux 后端：TODO 用 X11/GTK 复刻同一套 UI。
//! Windows 版已完成；Linux 先保持入口存在但不创建窗口，避免跨平台构建失败。

use tauri::AppHandle;

pub fn init(_app: AppHandle) {}

pub fn toggle(_app: &AppHandle) {}

pub fn close() {}

pub fn is_open() -> bool {
    false
}
