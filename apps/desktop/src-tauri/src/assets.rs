//! 安装目录里的 Minecraft 资源：叠加层优先，其次安装包，开发态回退仓库。

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use tauri::http::{header, Response, StatusCode};
use tauri::Manager;

struct Roots {
    overlay: PathBuf,
    install: PathBuf,
    dev: Option<PathBuf>,
}

static ROOTS: OnceLock<Roots> = OnceLock::new();
static FONT: OnceLock<Option<Vec<u8>>> = OnceLock::new();

pub fn init(app: &tauri::AppHandle) {
    let install = app
        .path()
        .resource_dir()
        .map(|dir| dir.join("assets"))
        .unwrap_or_default();
    #[cfg(debug_assertions)]
    let dev = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../assets"));
    #[cfg(not(debug_assertions))]
    let dev = None;
    let _ = ROOTS.set(Roots {
        overlay: crate::paths::assets(app),
        install,
        dev,
    });
}

/// 单元测试用：只指向仓库 assets，便于离线渲染检查。
#[cfg(test)]
pub fn init_dev_for_tests() {
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../assets");
    let _ = ROOTS.set(Roots {
        overlay: PathBuf::new(),
        install: PathBuf::new(),
        dev: Some(dev),
    });
}

fn safe(rel: &str) -> Option<&Path> {
    let path = Path::new(rel);
    if path.is_absolute() {
        return None;
    }
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then_some(path)
}

pub fn read(rel: &str) -> Option<Vec<u8>> {
    let rel = safe(rel)?;
    let roots = ROOTS.get()?;
    let mut candidates = vec![roots.overlay.join(rel)];
    // 调试构建优先仓库 assets，避免 target 里过期的资源副本覆盖开发中的改动；安装包仍用 install。
    if let Some(dev) = &roots.dev {
        candidates.push(dev.join(rel));
    }
    candidates.push(roots.install.join(rel));
    candidates.into_iter().find_map(|path| fs::read(path).ok())
}

/// 读取目录下参与运行的资源文件，返回相对该目录的路径与内容
pub fn list_files(rel: &str) -> Vec<(String, Vec<u8>)> {
    let Some(rel) = safe(rel) else { return Vec::new() };
    let Some(roots) = ROOTS.get() else { return Vec::new() };
    let mut candidates = vec![roots.overlay.join(rel)];
    if let Some(dev) = &roots.dev {
        candidates.push(dev.join(rel));
    }
    candidates.push(roots.install.join(rel));
    let Some(dir) = candidates.into_iter().find(|path| path.is_dir()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_files(&dir, &dir, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let lower = rel.to_lowercase();
        let usable = lower.ends_with(".json")
            || lower.ends_with(".cur")
            || lower.ends_with(".ani")
            || lower.ends_with(".inf");
        if usable {
            if let Ok(bytes) = fs::read(&path) {
                out.push((rel, bytes));
            }
        }
    }
}

/// 贴图路径：`gui/`、`item/`、`block/` 等前缀直接落在 textures 下，
/// 其余按旧约定视为 gui/sprites 内的相对名。
fn texture_rel(name: &str) -> String {
    const ROOTED: [&str; 7] = ["gui/", "item/", "block/", "entity/", "misc/", "painting/", "font/"];
    if ROOTED.iter().any(|prefix| name.starts_with(prefix)) {
        format!("minecraft/textures/{name}")
    } else {
        format!("minecraft/textures/gui/sprites/{name}")
    }
}

/// HUD 贴图：用户文件优先，缺失时回退编译期内置。
pub fn texture(name: &str) -> Option<Vec<u8>> {
    read(&texture_rel(name)).or_else(|| crate::hud::embedded::bytes(name).map(<[u8]>::to_vec))
}

pub fn font() -> Option<&'static [u8]> {
    FONT.get_or_init(|| read("fonts/unifont-16.0.04.ttf")).as_deref()
}

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "png" => "image/png",
        "json" => "application/json",
        "ttf" => "font/ttf",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ogg" => "audio/ogg",
        "cur" | "ani" => "application/octet-stream",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

pub fn response(path: &str) -> Response<Vec<u8>> {
    let rel = path.trim_start_matches('/').strip_prefix("assets/").unwrap_or_default();
    let body = read(rel);
    match body {
        Some(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime(rel))
            .header(header::CACHE_CONTROL, "public, max-age=3600")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(bytes)
            .unwrap_or_else(|_| Response::new(Vec::new())),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(Vec::new())
            .unwrap_or_else(|_| Response::new(Vec::new())),
    }
}

