use super::catalog::current_paths;
#[cfg(windows)]
use super::util::applied_dir;
use super::util::{cursor_root, extension_of, files_dir, is_supported, packs_dir, unsupported};
use super::*;

pub(super) enum Planned {
    /// 直接写入注册表的值，空串表示系统内置光标
    Value(String),
    /// 需要落到 applied 目录的文件
    Bytes(Vec<u8>, #[cfg_attr(not(windows), allow(dead_code))] String),
}

pub(super) fn resolve_candidate(
    root: &Path,
    library: &pack::Library,
    role: &str,
    key: &str,
) -> Result<Planned, String> {
    if let Some(rest) = key.strip_prefix("builtin:") {
        let (pack_id, pack_role) = rest
            .split_once('/')
            .ok_or_else(|| "光标来源无效".to_string())?;
        if pack_role != role {
            return Err("光标来源与角色不匹配".into());
        }
        let builtin = pack::builtin_packs()
            .into_iter()
            .find(|entry| entry.id == pack_id)
            .ok_or_else(|| "没有找到内置光标包".to_string())?;
        let rel = builtin
            .roles
            .get(role)
            .ok_or_else(|| "光标包缺少该角色".to_string())?;
        let bytes = builtin
            .files
            .get(rel.as_str())
            .ok_or_else(|| "内置光标文件缺失".to_string())?;
        if decode::preview(bytes).is_none() {
            return Err("不是有效的光标文件".into());
        }
        return Ok(Planned::Bytes(bytes.to_vec(), extension_of(rel)));
    }

    if let Some(rest) = key.strip_prefix("pack:") {
        let (pack_id, pack_role) = rest
            .split_once('/')
            .ok_or_else(|| "光标来源无效".to_string())?;
        if pack_role != role {
            return Err("光标来源与角色不匹配".into());
        }
        let entry = library
            .packs
            .iter()
            .find(|entry| entry.id == pack_id)
            .ok_or_else(|| "没有找到该光标包".to_string())?;
        let file = entry
            .roles
            .get(role)
            .ok_or_else(|| "光标包缺少该角色".to_string())?;
        let bytes = std::fs::read(packs_dir(root).join(&entry.id).join(file))
            .map_err(|error| format!("无法读取光标文件：{error}"))?;
        if decode::preview(&bytes).is_none() {
            return Err("不是有效的光标文件".into());
        }
        return Ok(Planned::Bytes(bytes, extension_of(file)));
    }

    if let Some(file_id) = key.strip_prefix("file:") {
        let entry = library
            .files
            .iter()
            .find(|entry| entry.id == file_id)
            .ok_or_else(|| "没有找到该光标文件".to_string())?;
        if entry.role != role {
            return Err("光标来源与角色不匹配".into());
        }
        let bytes = std::fs::read(files_dir(root).join(&entry.file))
            .map_err(|error| format!("无法读取光标文件：{error}"))?;
        if decode::preview(&bytes).is_none() {
            return Err("不是有效的光标文件".into());
        }
        return Ok(Planned::Bytes(bytes, extension_of(&entry.file)));
    }

    if let Some(rest) = key.strip_prefix("custom:") {
        let (pack_id, pack_role) = rest
            .split_once('/')
            .ok_or_else(|| "光标来源无效".to_string())?;
        if pack_role != role {
            return Err("光标来源与角色不匹配".into());
        }
        let pack = custom::find(library, pack_id).ok_or_else(|| "没有找到该方案".to_string())?;
        let design = pack
            .roles
            .get(role)
            .ok_or_else(|| "方案缺少该角色".to_string())?;
        let path = custom::pack_dir(root, pack_id).join(custom::file_name(role, design));
        let bytes = std::fs::read(&path).map_err(|error| format!("无法读取光标文件：{error}"))?;
        if decode::preview(&bytes).is_none() {
            return Err("方案里的光标文件损坏".into());
        }
        return Ok(Planned::Bytes(bytes, design.extension().to_string()));
    }

    Err("未知的光标来源".into())
}

fn default_planned(role: &'static roles::Role) -> Planned {
    #[cfg(windows)]
    {
        Planned::Value(roles::default_value(role))
    }
    #[cfg(target_os = "linux")]
    {
        // 空路径表示不写角色文件，交给主题 Inherits 回落到系统默认
        let _ = role;
        Planned::Value(String::new())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = role;
        Planned::Value(String::new())
    }
}

/// Windows：文件落到 applied 目录，再写注册表方案并刷新
#[cfg(windows)]
fn apply_windows(applied: &Path, plan: Vec<(&'static roles::Role, Planned)>) -> Result<(), String> {
    std::fs::create_dir_all(applied).map_err(|error| format!("无法创建光标目录：{error}"))?;

    // 按角色固定文件名覆盖写入，未变化的角色继续引用已有文件
    let mut values: Vec<(&'static roles::Role, String)> = Vec::with_capacity(plan.len());
    for (role, planned) in plan {
        let value = match planned {
            Planned::Value(value) => value,
            Planned::Bytes(bytes, ext) => {
                let file = format!("{}.{}", role.id, ext);
                std::fs::write(applied.join(&file), bytes)
                    .map_err(|error| format!("无法写入光标文件：{error}"))?;
                applied.join(&file).to_string_lossy().into_owned()
            }
        };
        values.push((role, value));
    }

    registry::write_all(&values, roles::APPLIED_SCHEME)?;
    registry::refresh()?;

    // 刷新成功后再清理不再被引用的旧文件，避免误删正在使用的光标
    let keep: std::collections::HashSet<String> = values
        .iter()
        .map(|(_, value)| value)
        .filter(|value| Path::new(value).starts_with(&applied))
        .cloned()
        .collect();
    if let Ok(entries) = std::fs::read_dir(&applied) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && !keep.contains(&path.to_string_lossy().into_owned()) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    Ok(())
}

/// Linux：把选中的文件统一转成 Xcursor 写进主题
#[cfg(target_os = "linux")]
fn apply_linux(plan: Vec<(&'static roles::Role, Planned)>) -> Result<(), String> {
    let mut values: Vec<(&'static roles::Role, Option<Vec<u8>>)> = Vec::with_capacity(plan.len());
    for (role, planned) in plan {
        let bytes = match planned {
            Planned::Value(path) if path.is_empty() => None,
            Planned::Value(path) => {
                Some(std::fs::read(&path).map_err(|error| format!("{}：{error}", role.id))?)
            }
            Planned::Bytes(bytes, _) => Some(bytes),
        };
        values.push((role, bytes));
    }
    linux::apply(&values)
}

fn apply_selection(app: &AppHandle, selection: BTreeMap<String, String>) -> Result<(), String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let root = cursor_root(app);
    let library = pack::load_library(&root);
    let current = current_paths()?;

    // 先全部解析校验，任何一步失败都不改动系统
    let mut plan: Vec<(&'static roles::Role, Planned)> = Vec::new();
    for role in roles::ROLES {
        let choice = selection
            .get(role.id)
            .map(String::as_str)
            .unwrap_or("current");
        let planned = match choice {
            "current" => {
                let path = current.get(role.id).cloned().unwrap_or_default();
                if path.is_empty() || !Path::new(&path).exists() {
                    default_planned(role)
                } else {
                    Planned::Value(path)
                }
            }
            "default" => default_planned(role),
            key => resolve_candidate(&root, &library, role.id, key)?,
        };
        plan.push((role, planned));
    }

    #[cfg(windows)]
    {
        apply_windows(&applied_dir(app), plan)
    }
    #[cfg(target_os = "linux")]
    {
        apply_linux(plan)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = plan;
        Err(unsupported())
    }
}

#[tauri::command]
pub async fn cursor_apply(
    app: AppHandle,
    selection: BTreeMap<String, String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || apply_selection(&app, selection))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn cursor_restore_default() -> Result<(), String> {
    if !is_supported() {
        return Err(unsupported());
    }
    #[cfg(windows)]
    {
        let values: Vec<(&'static roles::Role, String)> = roles::ROLES
            .iter()
            .map(|role| (role, roles::default_value(role)))
            .collect();
        registry::write_all(&values, roles::DEFAULT_SCHEME)?;
        registry::refresh()
    }
    #[cfg(target_os = "linux")]
    {
        linux::restore()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(unsupported())
    }
}

/// 只在系统当前方案由本应用设置时恢复默认，用户自己的方案保持不动
pub fn reset_if_applied() -> Result<bool, String> {
    if !is_supported() {
        return Ok(false);
    }
    #[cfg(windows)]
    {
        if registry::read_scheme()?.as_deref() != Some(roles::APPLIED_SCHEME) {
            return Ok(false);
        }
        cursor_restore_default()?;
        Ok(true)
    }
    #[cfg(target_os = "linux")]
    {
        // linux::restore 自己判断当前主题是否为 CraftSharp
        linux::restore()?;
        Ok(true)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Ok(false)
    }
}

#[tauri::command]
pub fn cursor_custom_load(
    app: AppHandle,
    id: Option<String>,
) -> Result<Option<CustomPack>, String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let root = cursor_root(&app);
    let library = pack::load_library(&root);
    Ok(id.and_then(|id| custom::find(&library, &id).cloned()))
}
