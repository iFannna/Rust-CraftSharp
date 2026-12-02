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

/// 旧目录到新目录的前缀映射，前端用它修正配置里保存的绝对路径。
pub fn migrations(app: &AppHandle) -> Vec<(String, String)> {
    let root = data_root(app).to_string_lossy().into_owned();
    let Ok(config) = app.path().app_config_dir() else {
        return Vec::new();
    };
    let legacy = config
        .parent()
        .map_or_else(|| config.clone(), |parent| parent.join("CraftSharp"))
        .to_string_lossy()
        .into_owned();
    vec![
        (config.to_string_lossy().into_owned(), state(app).to_string_lossy().into_owned()),
        (legacy, root),
    ]
}

/// 首次启动时把旧位置的数据并入安装目录；目标已存在时不覆盖。
pub fn init(app: &AppHandle) {
    let root = data_root(app);
    let state = state(app);
    let _ = fs::create_dir_all(root.join("assets"));
    let _ = fs::create_dir_all(&state);
    hide(&state);

    let Ok(config) = app.path().app_config_dir() else { return };
    for name in [
        "slots.json",
        "skins",
        "app-icon.png",
        "tray-icon.png",
        "wallpaper-root",
        "wallpaper-cleanup",
        "wallpaper-session.bin",
        "wallpaper-dynamic.json",
        "hud-cache.json",
    ] {
        let from = config.join(name);
        let to = state.join(name);
        if from.is_dir() {
            let _ = merge_dir(&from, &to);
        } else {
            let _ = merge_file(&from, &to);
        }
    }

    #[cfg(windows)]
    {
        let legacy = config
            .parent()
            .map_or_else(|| config.clone(), |parent| parent.join("CraftSharp"));
        let moved_cursors = merge_dir(&legacy.join("cursors"), &root.join("cursors"));
        let _ = merge_dir(&legacy.join("wallpapers"), &root.join("wallpapers"));
        let _ = merge_file(&legacy.join("wallpaper-root"), &state.join("wallpaper-root"));
        if moved_cursors {
            crate::cursor::retarget(
                &legacy.join("cursors").join("applied"),
                &root.join("cursors").join("applied"),
            );
        }
        let _ = fs::remove_dir(&config);
        let _ = fs::remove_dir(&legacy);
    }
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

/// 目录整体搬迁；跨盘时复制后删除旧目录。返回是否真的搬动过。
fn merge_dir(from: &Path, to: &Path) -> bool {
    if !from.is_dir() || to.exists() {
        return false;
    }
    if let Some(parent) = to.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::rename(from, to).is_ok() {
        return true;
    }
    if copy_tree(from, to).is_err() {
        return false;
    }
    let _ = fs::remove_dir_all(from);
    true
}

fn merge_file(from: &Path, to: &Path) -> bool {
    if !from.is_file() || to.exists() {
        return false;
    }
    if let Some(parent) = to.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::rename(from, to).is_ok() {
        return true;
    }
    fs::copy(from, to).is_ok() && fs::remove_file(from).is_ok()
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}
