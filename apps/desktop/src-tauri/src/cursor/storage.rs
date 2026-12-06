//! 光标方案存储根目录：路径记录、无感迁移与恢复默认。
//!
//! 只迁移方案数据条目，`applied` 目录固定在安装目录，切换位置不影响注册表。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

const ROOT_FILE: &str = "cursor-root";
const FOLDER: &str = "CraftSharp";
const LEAF: &str = "cursors";
/// 方案数据条目，迁移与清理都只碰这些
const ITEMS: [&str; 4] = ["library.json", "packs", "files", "custom"];

fn state_dir(app: &AppHandle) -> PathBuf {
    crate::paths::state(app)
}

fn default_root(app: &AppHandle) -> PathBuf {
    crate::paths::data_root(app).join(LEAF)
}

/// 当前方案根；未设置时使用安装目录下的 cursors
pub fn root(app: &AppHandle) -> PathBuf {
    let configured = fs::read_to_string(state_dir(app).join(ROOT_FILE))
        .ok()
        .and_then(|text| {
            let path = text.trim_end_matches(['\r', '\n']).to_owned();
            (!path.is_empty()).then(|| PathBuf::from(path))
        });
    configured.unwrap_or_else(|| default_root(app))
}

pub fn current(app: &AppHandle) -> String {
    root(app).to_string_lossy().into_owned()
}

/// 在资源管理器中打开当前存储目录
pub fn open(app: &AppHandle) -> Result<(), String> {
    let dir = root(app);
    fs::create_dir_all(&dir).map_err(|error| format!("无法打开文件夹：{error}"))?;
    crate::platform::open(&dir.to_string_lossy())
}

/// 用户选中的父目录与实际存储目录之间的封装规则
fn target_for(picked: &Path) -> PathBuf {
    if named(picked, LEAF) && picked.parent().is_some_and(|parent| named(parent, FOLDER)) {
        return picked.to_path_buf();
    }
    if named(picked, FOLDER) {
        return picked.join(LEAF);
    }
    picked.join(FOLDER).join(LEAF)
}

fn named(path: &Path, value: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case(value))
}

/// 切换存储根：先复制方案数据，再切换配置，最后清理旧目录
pub fn migrate(app: &AppHandle, target: &str) -> Result<String, String> {
    let picked = PathBuf::from(target.trim());
    if !picked.is_absolute() {
        return Err("请选择完整的文件夹路径".into());
    }
    fs::create_dir_all(&picked).map_err(|error| format!("无法创建目标文件夹：{error}"))?;
    let picked =
        plain(&fs::canonicalize(&picked).map_err(|error| format!("目标文件夹不可用：{error}"))?);
    let dir = target_for(&picked);
    fs::create_dir_all(&dir).map_err(|error| format!("无法创建存储目录：{error}"))?;
    let new = fs::canonicalize(&dir).map_err(|error| format!("存储目录不可用：{error}"))?;

    let old = fs::canonicalize(root(app)).ok();
    if old.as_ref() == Some(&new) {
        return Ok(plain(&new).to_string_lossy().into_owned());
    }
    if let Some(old) = &old {
        copy_items(old, &new).map_err(|error| format!("迁移光标方案失败：{error}"))?;
    }

    let stored = plain(&new);
    write_root(app, &stored)?;
    if let Some(old) = old {
        prune_items(&old);
    }
    Ok(stored.to_string_lossy().into_owned())
}

/// 恢复默认存储目录，并把现有方案数据迁回
pub fn reset(app: &AppHandle) -> Result<String, String> {
    let setting = state_dir(app).join(ROOT_FILE);
    let default = default_root(app);
    let default_plain = plain(&default).to_string_lossy().into_owned();
    let current = root(app);

    if fs::canonicalize(&current).ok() == fs::canonicalize(&default).ok() {
        let _ = fs::remove_file(setting);
        let _ = fs::create_dir_all(&default);
        return Ok(default_plain);
    }

    let old = fs::canonicalize(&current).ok();
    fs::create_dir_all(&default).map_err(|error| format!("无法创建默认目录：{error}"))?;
    if let Some(old) = &old {
        copy_items(old, &default).map_err(|error| format!("迁移光标方案失败：{error}"))?;
    }

    let _ = fs::remove_file(setting);
    if let Some(old) = old {
        prune_items(&old);
    }
    Ok(default_plain)
}

/// 去掉 canonicalize 在 Windows 上附加的 verbatim 前缀，保持路径可读
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

fn copy_items(src: &Path, dst: &Path) -> io::Result<()> {
    for name in ITEMS {
        let from = src.join(name);
        let to = dst.join(name);
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else if from.is_file() {
            copy_file(&from, &to)?;
        }
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        // 目标目录可能就在源目录内部，跳过祖先以免递归
        if dst.starts_with(&path) {
            continue;
        }
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            copy_file(&path, &target)?;
        }
    }
    Ok(())
}

fn copy_file(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst).map(|_| ())
}

/// 只清理本应用的方案数据，目录里其他内容保持原样
fn prune_items(dir: &Path) {
    for name in ITEMS {
        let path = dir.join(name);
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
    let _ = fs::remove_dir(dir);
}

fn write_root(app: &AppHandle, path: &Path) -> Result<(), String> {
    let dir = state_dir(app);
    fs::create_dir_all(&dir).map_err(|error| format!("写入存储设置失败：{error}"))?;
    let temp = dir.join(format!("{ROOT_FILE}.tmp"));
    fs::write(&temp, path.to_string_lossy().as_bytes())
        .map_err(|error| format!("写入存储设置失败：{error}"))?;
    fs::rename(&temp, dir.join(ROOT_FILE)).map_err(|error| format!("写入存储设置失败：{error}"))
}

#[tauri::command]
pub fn cursor_storage(app: AppHandle) -> String {
    current(&app)
}

#[tauri::command]
pub async fn cursor_migrate_storage(app: AppHandle, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || migrate(&app, &path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn cursor_reset_storage(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || reset(&app))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn cursor_open_storage(app: AppHandle) -> Result<(), String> {
    open(&app)
}
