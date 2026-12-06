//! 文件系统与剪贴板命令。

/// 用系统默认程序打开路径
#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    crate::platform::open(&path)
}

/// 在文件管理器中定位路径
#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    crate::platform::reveal(&path)
}

/// 以管理员身份运行路径
#[tauri::command]
pub fn run_path_as_admin(path: String) -> Result<(), String> {
    crate::platform::run_as_admin(&path)
}

#[tauri::command]
pub fn path_exists(path: String) -> bool {
    crate::platform::exists(&path)
}

#[tauri::command]
pub fn copy_to_clipboard(text: String) -> Result<(), String> {
    crate::platform::copy_text(&text)
}

#[tauri::command]
pub fn read_clipboard_paths() -> Vec<String> {
    crate::platform::read_file_paths()
}

#[tauri::command]
pub fn rename_path(from: String, to: String) -> Result<(), String> {
    crate::platform::rename(&from, &to)
}
