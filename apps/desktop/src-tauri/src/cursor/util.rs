use super::*;

pub(super) fn cursor_root(app: &AppHandle) -> PathBuf {
    super::storage::root(app)
}

pub(super) fn packs_dir(root: &Path) -> PathBuf {
    root.join("packs")
}

pub(super) fn files_dir(root: &Path) -> PathBuf {
    root.join("files")
}

/// 已应用光标固定在安装目录，注册表引用不随方案存储位置变化
#[cfg(windows)]
pub(super) fn applied_dir(app: &AppHandle) -> PathBuf {
    crate::paths::data_root(app).join("cursors").join("applied")
}

pub(super) fn unsupported() -> String {
    "系统光标替换支持 Windows 与 Linux".into()
}

pub(super) fn clean_name(raw: &str) -> String {
    let name: String = raw.trim().chars().take(60).collect();
    if name.trim().is_empty() {
        "Cursor".into()
    } else {
        name
    }
}

pub(super) fn extension_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .filter(|ext| ext == "cur" || ext == "ani")
        .unwrap_or_else(|| "cur".into())
}

pub(super) fn is_supported() -> bool {
    cfg!(windows) || cfg!(target_os = "linux")
}
