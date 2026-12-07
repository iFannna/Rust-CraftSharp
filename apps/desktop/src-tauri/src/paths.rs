//! 安装目录与用户数据目录：Windows 数据跟随安装目录，Linux 保持在 XDG 配置目录。

use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

pub fn data_root(app: &AppHandle) -> PathBuf {
    #[cfg(windows)]
    {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| app.path().app_local_data_dir().unwrap_or_default())
            .join("data")
    }
    #[cfg(not(windows))]
    {
        let config = app.path().app_config_dir().unwrap_or_default();
        config
            .parent()
            .map_or_else(|| config.clone(), |parent| parent.join("CraftSharp"))
    }
}

pub fn settings(app: &AppHandle) -> PathBuf {
    data_root(app).join("settings.json")
}

pub fn assets(app: &AppHandle) -> PathBuf {
    data_root(app).join("assets")
}

/// 内部状态目录，统一放在安装目录下并隐藏，不散落到用户目录。
pub fn state(app: &AppHandle) -> PathBuf {
    data_root(app).join(".state")
}

pub fn init(app: &AppHandle) {
    let root = data_root(app);
    let state = state(app);
    let _ = fs::create_dir_all(root.join("assets"));
    let _ = fs::create_dir_all(&state);
    hide(&state);
}

/// 内部状态目录在资源管理器里默认不可见。
#[cfg(windows)]
fn hide(path: &Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("attrib")
        .arg("+h")
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(not(windows))]
fn hide(_: &Path) {}
