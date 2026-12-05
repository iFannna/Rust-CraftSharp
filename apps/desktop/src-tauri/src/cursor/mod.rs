//! 光标分区：内置与导入光标方案、系统光标状态与应用。
//!
//! 应用时先把每个角色的文件落到 `applied` 目录，再写注册表方案并刷新，
//! 这样删除导入库或内置更新都不会影响系统当前正在使用的光标。

mod custom;
mod decode;
mod design;
mod encode;
mod export_dialog;
#[cfg(target_os = "linux")]
mod linux;
mod pack;
#[cfg(windows)]
mod registry;
mod render;
mod roles;
mod xcursor;
mod zip;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use decode::PreviewFrame;
use design::{CustomPack, Design};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// builtin:<pack>/<role>、pack:<pack>/<role> 或 file:<id>
    pub key: String,
    pub frames: Vec<PreviewFrame>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackView {
    pub id: String,
    pub name: String,
    pub source: &'static str,
    pub preview: Vec<PreviewFrame>,
    pub roles: BTreeMap<String, Candidate>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub id: String,
    pub role: String,
    pub name: String,
    pub frames: Vec<PreviewFrame>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub supported: bool,
    pub roles: Vec<&'static str>,
    pub packs: Vec<PackView>,
    pub files: Vec<FileView>,
    /// Windows 默认方案每角色的预览，供「系统默认」选项使用
    pub defaults: BTreeMap<String, Vec<PreviewFrame>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleState {
    pub id: &'static str,
    pub frames: Vec<PreviewFrame>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderView {
    pub frames: Vec<PreviewFrame>,
    pub tip: Option<(f32, f32)>,
    pub hotspot_opaque: bool,
    /// 图标未旋转时的半宽、半高，相对画布边长
    pub bounds: (f32, f32),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpriteView {
    pub width: u32,
    pub height: u32,
    /// 原始 RGBA 字节的 base64
    pub pixels: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFile {
    pub name: String,
    pub data_base64: String,
}

const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_PACK_BYTES: usize = 24 * 1024 * 1024;
const MAX_ENTRIES: usize = 64;

fn cursor_root(app: &AppHandle) -> PathBuf {
    crate::paths::data_root(app).join("cursors")
}

/// 数据目录搬迁后同步注册表里指向旧 applied 的路径。
#[cfg(windows)]
pub fn retarget(old: &Path, new: &Path) {
    let Ok(values) = registry::read_all() else { return };
    let mut changed = false;
    let mut next = Vec::new();
    for role in roles::ROLES {
        let Some(value) = values.get(role.id) else { continue };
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

fn packs_dir(root: &Path) -> PathBuf {
    root.join("packs")
}

fn files_dir(root: &Path) -> PathBuf {
    root.join("files")
}

#[cfg(windows)]
fn applied_dir(root: &Path) -> PathBuf {
    root.join("applied")
}

fn unsupported() -> String {
    "系统光标替换支持 Windows 与 Linux".into()
}

fn clean_name(raw: &str) -> String {
    let name: String = raw.trim().chars().take(60).collect();
    if name.trim().is_empty() {
        "Cursor".into()
    } else {
        name
    }
}

fn extension_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .filter(|ext| ext == "cur" || ext == "ani")
        .unwrap_or_else(|| "cur".into())
}

fn is_supported() -> bool {
    cfg!(windows) || cfg!(target_os = "linux")
}

fn build_catalog(root: &Path) -> Result<Catalog, String> {
    let role_ids = roles::ROLES.iter().map(|role| role.id).collect();
    if !is_supported() {
        return Ok(Catalog {
            supported: false,
            roles: role_ids,
            packs: Vec::new(),
            files: Vec::new(),
            defaults: BTreeMap::new(),
        });
    }

    let mut packs = Vec::new();
    for builtin in pack::builtin_packs() {
        let mut candidates = BTreeMap::new();
        for (role, rel) in &builtin.roles {
            let Some(bytes) = builtin.files.get(rel.as_str()) else {
                continue;
            };
            let Some(frames) = decode::preview(bytes) else {
                continue;
            };
            candidates.insert(
                role.clone(),
                Candidate {
                    key: format!("builtin:{}/{}", builtin.id, role),
                    frames,
                },
            );
        }
        if candidates.is_empty() {
            continue;
        }
        let preview = candidates
            .get("arrow")
            .or_else(|| candidates.values().next())
            .map(|candidate| candidate.frames.clone())
            .unwrap_or_default();
        packs.push(PackView {
            id: builtin.id.clone(),
            name: builtin.name.clone(),
            source: "builtin",
            preview,
            roles: candidates,
        });
    }

    let library = pack::load_library(&root);
    for entry in &library.packs {
        let dir = packs_dir(&root).join(&entry.id);
        let mut candidates = BTreeMap::new();
        for (role, file) in &entry.roles {
            let Some(frames) = decode::preview_path(&dir.join(file)) else {
                continue;
            };
            candidates.insert(
                role.clone(),
                Candidate {
                    key: format!("pack:{}/{}", entry.id, role),
                    frames,
                },
            );
        }
        if candidates.is_empty() {
            continue;
        }
        let preview = candidates
            .get("arrow")
            .or_else(|| candidates.values().next())
            .map(|candidate| candidate.frames.clone())
            .unwrap_or_default();
        packs.push(PackView {
            id: entry.id.clone(),
            name: entry.name.clone(),
            source: "imported",
            preview,
            roles: candidates,
        });
    }

    for entry in &library.customs {
        let dir = custom::pack_dir(&root, &entry.id);
        let mut candidates = BTreeMap::new();
        for (role, design) in &entry.roles {
            let path = dir.join(custom::file_name(role, design));
            let Some(frames) = decode::preview_path(&path) else {
                continue;
            };
            candidates.insert(
                role.clone(),
                Candidate {
                    key: format!("custom:{}/{}", entry.id, role),
                    frames,
                },
            );
        }
        if candidates.is_empty() {
            continue;
        }
        let preview = candidates
            .get("arrow")
            .or_else(|| candidates.values().next())
            .map(|candidate| candidate.frames.clone())
            .unwrap_or_default();
        packs.push(PackView {
            id: entry.id.clone(),
            name: entry.name.clone(),
            source: "custom",
            preview,
            roles: candidates,
        });
    }

    let mut files = Vec::new();
    for entry in &library.files {
        let frames = decode::preview_path(&files_dir(&root).join(&entry.file)).unwrap_or_default();
        files.push(FileView {
            id: entry.id.clone(),
            role: entry.role.clone(),
            name: entry.name.clone(),
            frames,
        });
    }

    let defaults = default_previews();

    Ok(Catalog {
        supported: true,
        roles: role_ids,
        packs,
        files,
        defaults,
    })
}

/// 各角色的系统默认光标预览，供「系统默认」与未设置角色展示
fn default_previews() -> BTreeMap<String, Vec<PreviewFrame>> {
    #[cfg(windows)]
    {
        let mut defaults = BTreeMap::new();
        for role in roles::ROLES {
            if let Some(frames) = roles::preview_file(role).and_then(|file| decode::preview_path(&file)) {
                defaults.insert(role.id.to_string(), frames);
            }
        }
        defaults
    }
    #[cfg(target_os = "linux")]
    {
        let mut defaults = BTreeMap::new();
        for (id, path) in linux::default_paths() {
            if let Some(frames) = decode::preview_path(&path) {
                defaults.insert(id.to_string(), frames);
            }
        }
        defaults
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        BTreeMap::new()
    }
}

/// 当前系统光标文件：Windows 读注册表，Linux 读生效主题
fn current_paths() -> Result<BTreeMap<String, String>, String> {
    #[cfg(windows)]
    {
        registry::read_all()
    }
    #[cfg(target_os = "linux")]
    {
        Ok(linux::current_paths()
            .into_iter()
            .map(|(id, path)| (id.to_string(), path.to_string_lossy().into_owned()))
            .collect())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Ok(BTreeMap::new())
    }
}

#[tauri::command]
pub async fn cursor_defaults() -> Result<BTreeMap<String, Vec<PreviewFrame>>, String> {
    tauri::async_runtime::spawn_blocking(default_previews)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn cursor_catalog(app: AppHandle) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = cursor_root(&app);
        build_catalog(&root)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn read_state() -> Result<Vec<RoleState>, String> {
    let values = current_paths()?;
    let defaults = default_previews();
    let mut state = Vec::new();
    for role in roles::ROLES {
        let path = values.get(role.id).cloned().unwrap_or_default();
        let frames = (if path.is_empty() { None } else { decode::preview_path(Path::new(&path)) })
            .or_else(|| defaults.get(role.id).cloned())
            .unwrap_or_default();
        state.push(RoleState {
            id: role.id,
            frames,
        });
    }
    Ok(state)
}

#[tauri::command]
pub async fn cursor_state() -> Result<Vec<RoleState>, String> {
    tauri::async_runtime::spawn_blocking(read_state)
        .await
        .map_err(|error| error.to_string())?
}

fn collect_entries(files: Vec<ImportFile>) -> Result<Vec<(String, Vec<u8>)>, String> {
    if files.len() > MAX_ENTRIES {
        return Err(format!("单包最多 {MAX_ENTRIES} 个文件"));
    }
    let mut total = 0usize;
    let mut entries = Vec::new();
    for file in files {
        let bytes = crate::base64_decode(&file.data_base64)?;
        total = total.saturating_add(bytes.len());
        if total > MAX_PACK_BYTES {
            return Err("光标包超过 24MB 限制".into());
        }
        entries.push((file.name, bytes));
    }
    Ok(entries)
}

fn import_pack(app: &AppHandle, name: String, entries: Vec<(String, Vec<u8>)>) -> Result<Catalog, String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let root = cursor_root(app);
    let mut library = pack::load_library(&root);

    let chosen = pack::select_roles(&entries);
    if chosen.is_empty() {
        return Err("没有识别到光标文件".into());
    }

    let source: BTreeMap<&str, &[u8]> = entries
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();

    let mut roles_map = BTreeMap::new();
    let mut payload: Vec<(String, Vec<u8>)> = Vec::new();
    for (role, original) in &chosen {
        let Some(bytes) = source.get(original.as_str()) else {
            continue;
        };
        if roles::by_id(role).is_none() || decode::preview(bytes).is_none() {
            continue;
        }
        let file = format!("{role}.{}", extension_of(original));
        roles_map.insert(role.clone(), file.clone());
        payload.push((file, bytes.to_vec()));
    }
    if roles_map.is_empty() {
        return Err("没有可用的光标文件".into());
    }

    let base = pack::slug(&name);
    let id = pack::unique_id(&base, |candidate| {
        library.packs.iter().any(|entry| entry.id == candidate)
    });
    let dir = packs_dir(&root).join(&id);
    std::fs::create_dir_all(&dir).map_err(|error| format!("无法创建光标目录：{error}"))?;
    for (file, bytes) in payload {
        std::fs::write(dir.join(file), bytes).map_err(|error| format!("无法写入光标文件：{error}"))?;
    }

    library.packs.push(pack::LibraryPack {
        id,
        name: clean_name(&name),
        roles: roles_map,
    });
    pack::save_library(&root, &library)?;
    build_catalog(&root)
}

#[tauri::command]
pub async fn cursor_import_zip(app: AppHandle, name: String, data_base64: String) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !is_supported() {
            return Err(unsupported());
        }
        if data_base64.len() > MAX_PACK_BYTES * 2 {
            return Err("光标包超过 24MB 限制".into());
        }
        let bytes = crate::base64_decode(&data_base64)?;
        let entries = zip::entries(&bytes)?;
        import_pack(&app, name, entries)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn cursor_import_files(
    app: AppHandle,
    name: String,
    files: Vec<ImportFile>,
) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !is_supported() {
            return Err(unsupported());
        }
        let entries = collect_entries(files)?;
        import_pack(&app, name, entries)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn cursor_import_file(
    app: AppHandle,
    role: String,
    name: String,
    data_base64: String,
) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || import_file(app, role, name, data_base64))
        .await
        .map_err(|error| error.to_string())?
}

fn import_file(app: AppHandle, role: String, name: String, data_base64: String) -> Result<Catalog, String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let role = roles::by_id(&role).ok_or_else(|| "未知的光标角色".to_string())?;
    let bytes = crate::base64_decode(&data_base64)?;
    if bytes.len() > MAX_TOTAL_BYTES {
        return Err("光标文件超过 8MB 限制".into());
    }
    if decode::preview(&bytes).is_none() {
        return Err("不是有效的光标文件".into());
    }

    let root = cursor_root(&app);
    let mut library = pack::load_library(&root);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let id = pack::unique_id(&format!("f{stamp}"), |candidate| {
        library.files.iter().any(|entry| entry.id == candidate)
    });
    let file = format!("{id}.{}", extension_of(&name));
    let dir = files_dir(&root);
    std::fs::create_dir_all(&dir).map_err(|error| format!("无法创建光标目录：{error}"))?;
    std::fs::write(dir.join(&file), &bytes).map_err(|error| format!("无法写入光标文件：{error}"))?;

    let display = name
        .rsplit_once('.')
        .map_or(name.clone(), |(stem, _)| stem.to_string());
    library.files.push(pack::LibraryFile {
        id,
        role: role.id.to_string(),
        name: clean_name(&display),
        file,
    });
    pack::save_library(&root, &library)?;
    build_catalog(&root)
}

#[tauri::command]
pub async fn cursor_delete_source(app: AppHandle, kind: String, id: String) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || delete_source(app, kind, id))
        .await
        .map_err(|error| error.to_string())?
}

fn delete_source(app: AppHandle, kind: String, id: String) -> Result<Catalog, String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let root = cursor_root(&app);
    let mut library = pack::load_library(&root);
    match kind.as_str() {
        "pack" => {
            let original = library.packs.len();
            library.packs.retain(|entry| entry.id != id);
            if library.packs.len() == original {
                return Err("没有找到该光标包".into());
            }
            let _ = std::fs::remove_dir_all(packs_dir(&root).join(&id));
        }
        "file" => {
            let entry = library
                .files
                .iter()
                .find(|entry| entry.id == id)
                .cloned()
                .ok_or_else(|| "没有找到该光标文件".to_string())?;
            library.files.retain(|entry| entry.id != id);
            let _ = std::fs::remove_file(files_dir(&root).join(&entry.file));
        }
        "custom" => {
            custom::remove(&root, &mut library, &id)?;
            return build_catalog(&root);
        }
        _ => return Err("未知的删除类型".into()),
    }
    pack::save_library(&root, &library)?;
    build_catalog(&root)
}

enum Planned {
    /// 直接写入注册表的值，空串表示系统内置光标
    Value(String),
    /// 需要落到 applied 目录的文件
    Bytes(Vec<u8>, #[cfg_attr(not(windows), allow(dead_code))] String),
}

fn resolve_candidate(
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
fn apply_windows(root: &Path, plan: Vec<(&'static roles::Role, Planned)>) -> Result<(), String> {
    let applied = applied_dir(root);
    std::fs::create_dir_all(&applied).map_err(|error| format!("无法创建光标目录：{error}"))?;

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
            Planned::Value(path) => Some(
                std::fs::read(&path).map_err(|error| format!("{}：{error}", role.id))?,
            ),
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
        let choice = selection.get(role.id).map(String::as_str).unwrap_or("current");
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
        apply_windows(&root, plan)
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
pub async fn cursor_apply(app: AppHandle, selection: BTreeMap<String, String>) -> Result<(), String> {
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

#[tauri::command]
pub fn cursor_custom_load(app: AppHandle, id: Option<String>) -> Result<Option<CustomPack>, String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let root = cursor_root(&app);
    let library = pack::load_library(&root);
    Ok(id.and_then(|id| custom::find(&library, &id).cloned()))
}

#[tauri::command]
pub async fn cursor_custom_render(design: Design, source: String, size: Option<u32>) -> Result<RenderView, String> {
    tauri::async_runtime::spawn_blocking(move || render_preview(design, source, size))
        .await
        .map_err(|error| error.to_string())?
}

/// 前端实时合成用的源图：与预览渲染同一套解码与预处理，保证像素一致
#[tauri::command]
pub async fn cursor_custom_sprite(source: String, texture: bool) -> Result<SpriteView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if source.trim().is_empty() {
            return Err("缺少图片数据".into());
        }
        let image = custom::prepare_source_kind(texture, &source)?;
        Ok(SpriteView {
            width: image.width(),
            height: image.height(),
            pixels: crate::base64(image.as_raw()),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn render_preview(design: Design, source: String, size: Option<u32>) -> Result<RenderView, String> {
    if source.trim().is_empty() {
        return Err("缺少图片数据".into());
    }
    let design = design.normalized();
    let image = custom::prepare_source(&design, &source)?;
    let rendered = render::render(&design, &image, size.unwrap_or(128));
    let bounds = rendered.bounds;
    let tip = rendered.tip;
    let hotspot_opaque = rendered.hotspot_opaque;
    let mut frames = Vec::with_capacity(rendered.frames.len());
    for (image, delay) in rendered.frames {
        frames.push(decode::preview_frame(&image, delay).ok_or_else(|| "预览编码失败".to_string())?);
    }
    Ok(RenderView { frames, tip, hotspot_opaque, bounds })
}

#[tauri::command]
pub async fn cursor_custom_save(app: AppHandle, request: custom::SaveRequest) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !is_supported() {
            return Err(unsupported());
        }
        let root = cursor_root(&app);
        let mut library = pack::load_library(&root);
        custom::save(&root, &mut library, request)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 导出整套方案或单个角色，由用户在系统另存为对话框里选择路径
#[tauri::command]
pub async fn cursor_custom_export(
    window: tauri::Window,
    id: String,
    title: String,
    role: Option<String>,
) -> Result<Option<String>, String> {
    use tauri::Manager;

    if !is_supported() {
        return Err(unsupported());
    }
    let app = window.app_handle().clone();
    let root = cursor_root(&app);

    let (default_name, bytes, ext) = tauri::async_runtime::spawn_blocking(move || {
        let library = pack::load_library(&root);
        match role {
            Some(role) => {
                let (stem, bytes, ext) = custom::role_export(&root, &library, &id, &role)?;
                Ok::<_, String>((format!("{stem}.{ext}"), bytes, ext.to_string()))
            }
            None => {
                let (stem, bytes) = custom::pack_zip(&root, &library, &id)?;
                Ok((format!("{stem}.zip"), bytes, "zip".to_string()))
            }
        }
    })
    .await
    .map_err(|error| error.to_string())??;

    #[cfg(windows)]
    let owner = window.hwnd().ok().map(|handle| handle.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let owner = 0;

    let filter_label = match ext.as_str() {
        "ani" => "Animated cursor",
        "cur" => "Cursor",
        _ => "ZIP archive",
    };
    let dialog_title = title;
    let dialog_name = default_name;
    let dialog_ext = ext;
    let app = window.app_handle().clone();
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    app.run_on_main_thread(move || {
        let _ = sender.try_send(export_dialog::pick_save(
            &dialog_title,
            &dialog_name,
            filter_label,
            &dialog_ext,
            owner,
        ));
    })
    .map_err(|error| error.to_string())?;

    let Some(path) = receiver.recv().await.flatten() else {
        return Ok(None);
    };
    let target = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&target, bytes).map_err(|error| format!("无法写入导出文件：{error}"))
    })
    .await
    .map_err(|error| error.to_string())??;

    Ok(Some(path))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use design::Source;

    fn temp_root() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("craftsharp-catalog-{stamp}"));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn png_base64() -> String {
        let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([60, 160, 90, 255]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        crate::base64(&bytes)
    }

    #[test]
    #[cfg(windows)]
    fn catalog_lists_custom_pack_and_resolves_apply() {
        let root = temp_root();
        let mut library = pack::Library::default();
        let mut roles = BTreeMap::new();
        roles.insert(
            "arrow".to_string(),
            Design {
                source: Source::Texture { path: "item/test.png".into() },
                sizes: vec![32],
                ..Design::default()
            },
        );
        let mut sources = BTreeMap::new();
        sources.insert("item/test.png".to_string(), png_base64());
        let id = custom::save(
            &root,
            &mut library,
            custom::SaveRequest { id: None, name: "测试方案".into(), roles, sources },
        )
        .unwrap();

        let catalog = build_catalog(&root).unwrap();
        let pack = catalog
            .packs
            .iter()
            .find(|entry| entry.source == "custom" && entry.id == id)
            .expect("custom pack should be listed");
        let key = pack.roles.get("arrow").expect("arrow candidate").key.clone();
        assert_eq!(key, format!("custom:{id}/arrow"));
        assert!(pack.preview.first().is_some());

        let planned = resolve_candidate(&root, &library, "arrow", &key).unwrap();
        assert!(matches!(planned, Planned::Bytes(..)));
        let _ = std::fs::remove_dir_all(root);
    }
}
