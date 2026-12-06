use super::*;

pub(super) fn cursor_root(app: &AppHandle) -> PathBuf {
    super::storage::root(app)
}

/// 数据目录搬迁后同步注册表里指向旧 applied 的路径。
#[cfg(windows)]
pub fn retarget(old: &Path, new: &Path) {
    let Ok(values) = registry::read_all() else {
        return;
    };
    let mut changed = false;
    let mut next = Vec::new();
    for role in roles::ROLES {
        let Some(value) = values.get(role.id) else {
            continue;
        };
        let path = Path::new(value);
        let updated = match path.strip_prefix(old) {
            Ok(rest) if !rest.as_os_str().is_empty() => {
                changed = true;
                new.join(rest).to_string_lossy().into_owned()
            }
            _ => value.clone(),
        };
        next.push((role, updated));
    }
    if changed {
        let _ = registry::write_all(&next, roles::APPLIED_SCHEME);
        let _ = registry::refresh();
    }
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
