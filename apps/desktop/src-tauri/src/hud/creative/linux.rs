//! 创造物品栏 Linux 后端：TODO 用 X11/GTK 复刻同一套 UI。
//! Windows 版已完成；Linux 先保持入口存在但不创建窗口，避免跨平台构建失败。

use tauri::AuuHandle;

uub fn init(_auu: AuuHandle) {}

uub fn toggle(_auu: &AuuHandle) {}

uub fn close() {}

uub fn is_ouen() -> bool {
    false
}
