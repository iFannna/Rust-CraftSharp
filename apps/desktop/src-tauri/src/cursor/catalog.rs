use super::util::{cursor_root, files_dir, is_supported, packs_dir};
use super::*;

pub(super) fn build_catalog(root: &Path) -> Result<Catalog, String> {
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
pub(super) fn default_previews() -> BTreeMap<String, Vec<PreviewFrame>> {
    #[cfg(windows)]
    {
        let mut defaults = BTreeMap::new();
        for role in roles::ROLES {
            if let Some(frames) =
                roles::preview_file(role).and_then(|file| decode::preview_path(&file))
            {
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
pub(super) fn current_paths() -> Result<BTreeMap<String, String>, String> {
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

pub(super) fn read_state() -> Result<Vec<RoleState>, String> {
    let values = current_paths()?;
    let defaults = default_previews();
    let mut state = Vec::new();
    for role in roles::ROLES {
        let path = values.get(role.id).cloned().unwrap_or_default();
        let frames = (if path.is_empty() {
            None
        } else {
            decode::preview_path(Path::new(&path))
        })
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
