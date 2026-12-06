use super::catalog::build_catalog;
use super::util::{
    clean_name, cursor_root, extension_of, files_dir, is_supported, packs_dir, unsupported,
};
use super::*;

fn collect_entries(files: Vec<ImportFile>) -> Result<Vec<(String, Vec<u8>)>, String> {
    if files.len() > MAX_ENTRIES {
        return Err(format!("单包最多 {MAX_ENTRIES} 个文件"));
    }
    let mut total = 0usize;
    let mut entries = Vec::new();
    for file in files {
        let bytes = crate::base64::decode(&file.data_base64)?;
        total = total.saturating_add(bytes.len());
        if total > MAX_PACK_BYTES {
            return Err("光标包超过 24MB 限制".into());
        }
        entries.push((file.name, bytes));
    }
    Ok(entries)
}

fn import_pack(
    app: &AppHandle,
    name: String,
    entries: Vec<(String, Vec<u8>)>,
) -> Result<Catalog, String> {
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
        std::fs::write(dir.join(file), bytes)
            .map_err(|error| format!("无法写入光标文件：{error}"))?;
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
pub async fn cursor_import_zip(
    app: AppHandle,
    name: String,
    data_base64: String,
) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !is_supported() {
            return Err(unsupported());
        }
        if data_base64.len() > MAX_PACK_BYTES * 2 {
            return Err("光标包超过 24MB 限制".into());
        }
        let bytes = crate::base64::decode(&data_base64)?;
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

fn import_file(
    app: AppHandle,
    role: String,
    name: String,
    data_base64: String,
) -> Result<Catalog, String> {
    if !is_supported() {
        return Err(unsupported());
    }
    let role = roles::by_id(&role).ok_or_else(|| "未知的光标角色".to_string())?;
    let bytes = crate::base64::decode(&data_base64)?;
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
    std::fs::write(dir.join(&file), &bytes)
        .map_err(|error| format!("无法写入光标文件：{error}"))?;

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
pub async fn cursor_delete_source(
    app: AppHandle,
    kind: String,
    id: String,
) -> Result<Catalog, String> {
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
