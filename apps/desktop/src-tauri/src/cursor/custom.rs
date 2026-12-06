//! 自制光标方案：渲染落盘、参数持久化与整套导出。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use image::RgbaImage;
use serde::Deserialize;

use super::design::{CustomPack, Design, Source};
use super::pack::{self, Library};
use super::{encode, render, roles, zip};

const MAX_SOURCE_CHARS: usize = 800_000;
const DIR: &str = "custom";
#[cfg(test)]
const EXPORT_DIR: &str = "export";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRequest {
    pub id: Option<String>,
    pub name: String,
    pub roles: BTreeMap<String, Design>,
    /// 贴图路径 → base64 PNG，仅 Texture 来源需要
    pub sources: BTreeMap<String, String>,
}

pub fn root_dir(root: &Path) -> PathBuf {
    root.join(DIR)
}

pub fn pack_dir(root: &Path, id: &str) -> PathBuf {
    root_dir(root).join(id)
}

pub fn file_name(role: &str, design: &Design) -> String {
    format!("{role}.{}", design.extension())
}

pub fn find<'a>(library: &'a Library, id: &str) -> Option<&'a CustomPack> {
    library.customs.iter().find(|pack| pack.id == id)
}

pub fn decode_source(encoded: &str) -> Result<RgbaImage, String> {
    if encoded.len() > MAX_SOURCE_CHARS {
        return Err("图片超过 600KB 限制".into());
    }
    let payload = encoded
        .split_once(",")
        .filter(|(head, _)| head.starts_with("data:"))
        .map_or(encoded, |(_, tail)| tail);
    let bytes = crate::base64::decode(payload)?;
    image::load_from_memory(&bytes)
        .map(|image| image.to_rgba8())
        .map_err(|error| format!("无法读取图片：{error}"))
}

pub fn prepare_source(design: &Design, encoded: &str) -> Result<RgbaImage, String> {
    prepare_source_kind(matches!(design.source, Source::Texture { .. }), encoded)
}

/// 按来源类型解码源图：贴图裁首帧方形，上传图限制长边
pub fn prepare_source_kind(texture: bool, encoded: &str) -> Result<RgbaImage, String> {
    let image = decode_source(encoded)?;
    if texture {
        // MC 动画贴图是竖向帧条，只取首帧方形区域
        if image.width() != image.height() {
            let side = image.width().min(image.height());
            return Ok(image::imageops::crop_imm(&image, 0, 0, side, side).to_image());
        }
        return Ok(image);
    }
    // 上传图片限制长边，避免超大图拖慢预览
    let longest = image.width().max(image.height());
    if longest > 512 {
        let scale = 512.0 / longest as f32;
        let width = ((image.width() as f32 * scale).round() as u32).max(1);
        let height = ((image.height() as f32 * scale).round() as u32).max(1);
        return Ok(image::imageops::resize(
            &image,
            width,
            height,
            image::imageops::FilterType::Nearest,
        ));
    }
    Ok(image)
}

pub fn source_image(
    design: &Design,
    sources: &BTreeMap<String, String>,
) -> Result<RgbaImage, String> {
    let encoded = match &design.source {
        Source::Texture { path } => {
            if path.trim().is_empty() {
                return Err("请选择图标".into());
            }
            sources
                .get(path)
                .ok_or_else(|| format!("缺少贴图数据：{path}"))?
        }
        Source::Image { data } => data,
    };
    prepare_source(design, encoded)
}

fn hotspot(size: u32, design: &Design) -> (u16, u16) {
    let max = size.saturating_sub(1);
    let x = ((design.hotspot_x * size as f32).floor() as u32).min(max);
    let y = ((design.hotspot_y * size as f32).floor() as u32).min(max);
    (x as u16, y as u16)
}

fn render_role(
    role: &str,
    design: &Design,
    sources: &BTreeMap<String, String>,
) -> Result<(String, Vec<u8>), String> {
    let source = source_image(design, sources).map_err(|error| format!("{role}：{error}"))?;
    let mut per_size: Vec<Vec<RgbaImage>> = Vec::with_capacity(design.sizes.len());
    let mut frame_count = 1usize;
    let mut delay = 0u32;

    for size in &design.sizes {
        let rendered = render::render(design, &source, *size);
        frame_count = frame_count.max(rendered.frames.len());
        delay = rendered
            .frames
            .first()
            .map(|(_, delay)| *delay)
            .unwrap_or(delay);
        per_size.push(
            rendered
                .frames
                .into_iter()
                .map(|(image, _)| image)
                .collect(),
        );
    }

    // Windows 的 ANI 加载器读不了同时含 128 与 256 的帧，动画去掉 256 保留其余档位
    let frame_slots: Vec<(usize, u32)> = design
        .sizes
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, size)| !(design.glint && design.sizes.contains(&128) && *size == 256))
        .collect();

    let build_frame = |index: usize| {
        let images: Vec<(u32, &RgbaImage, (u16, u16))> = frame_slots
            .iter()
            .map(|(slot, size)| (*size, &per_size[*slot][index], hotspot(*size, design)))
            .collect();
        encode::encode_cur(&images)
    };

    let bytes = if design.glint {
        let cursors: Vec<Vec<u8>> = (0..frame_count).map(build_frame).collect();
        let largest = frame_slots
            .iter()
            .map(|(_, size)| *size)
            .max()
            .unwrap_or(32);
        encode::encode_ani(&cursors, delay, largest)
    } else {
        build_frame(0)
    };
    Ok((file_name(role, design), bytes))
}

pub fn save(root: &Path, library: &mut Library, request: SaveRequest) -> Result<String, String> {
    let name: String = request.name.trim().chars().take(40).collect();
    if name.is_empty() {
        return Err("请填写方案名称".into());
    }

    let mut designs = BTreeMap::new();
    for (role, design) in request.roles {
        if roles::by_id(&role).is_none() {
            continue;
        }
        designs.insert(role, design.normalized());
    }
    if designs.is_empty() {
        return Err("至少设置一个角色".into());
    }

    let id = match &request.id {
        Some(id) => {
            if find(library, id).is_none() {
                return Err("方案不存在".into());
            }
            id.clone()
        }
        None => pack::unique_id(&pack::slug(&name), |candidate| {
            find(library, candidate).is_some()
        }),
    };

    // 先全部渲染，任何角色失败都不落盘
    let mut files = Vec::with_capacity(designs.len());
    for (role, design) in &designs {
        files.push(render_role(role, design, &request.sources)?);
    }

    let dir = pack_dir(root, &id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|error| format!("无法清理旧方案：{error}"))?;
    }
    std::fs::create_dir_all(&dir).map_err(|error| format!("无法创建方案目录：{error}"))?;
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes)
            .map_err(|error| format!("无法写入光标文件：{error}"))?;
    }

    let pack = CustomPack {
        id: id.clone(),
        name,
        roles: designs,
    };
    match library.customs.iter_mut().find(|entry| entry.id == id) {
        Some(existing) => *existing = pack,
        None => library.customs.push(pack),
    }
    if let Err(error) = pack::save_library(root, library) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(error);
    }
    Ok(id)
}

fn pack_entries(root: &Path, pack: &CustomPack) -> Result<Vec<(String, Vec<u8>)>, String> {
    let dir = pack_dir(root, &pack.id);
    let mut entries = Vec::new();
    let mut manifest_roles = serde_json::Map::new();

    for (role, design) in &pack.roles {
        let file = file_name(role, design);
        let bytes =
            std::fs::read(dir.join(&file)).map_err(|error| format!("无法读取 {file}：{error}"))?;
        manifest_roles.insert(role.clone(), serde_json::Value::String(file.clone()));
        entries.push((file, bytes));
    }
    if entries.is_empty() {
        return Err("方案还没有可导出的光标".into());
    }

    let manifest = serde_json::json!({ "name": pack.name, "roles": manifest_roles });
    entries.insert(
        0,
        (
            "manifest.json".to_string(),
            serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?,
        ),
    );
    Ok(entries)
}

#[cfg(test)]
pub fn export(root: &Path, library: &Library, id: &str) -> Result<String, String> {
    let pack = find(library, id).ok_or_else(|| "方案不存在".to_string())?;
    let entries = pack_entries(root, pack)?;

    let export = root.join(EXPORT_DIR);
    std::fs::create_dir_all(&export).map_err(|error| format!("无法创建导出目录：{error}"))?;
    let target = export.join(format!("{}.zip", safe_file_name(&pack.name)));
    std::fs::write(&target, zip::write_stored(&entries))
        .map_err(|error| format!("无法写入导出文件：{error}"))?;
    Ok(target.to_string_lossy().into_owned())
}

/// 整套方案的导出文件名与 zip 内容，由调用方选择保存路径
pub fn pack_zip(root: &Path, library: &Library, id: &str) -> Result<(String, Vec<u8>), String> {
    let pack = find(library, id).ok_or_else(|| "方案不存在".to_string())?;
    let entries = pack_entries(root, pack)?;
    Ok((safe_file_name(&pack.name), zip::write_stored(&entries)))
}

/// 单个角色的导出文件名、文件内容与扩展名
pub fn role_export(
    root: &Path,
    library: &Library,
    id: &str,
    role: &str,
) -> Result<(String, Vec<u8>, &'static str), String> {
    let pack = find(library, id).ok_or_else(|| "方案不存在".to_string())?;
    let design = pack
        .roles
        .get(role)
        .ok_or_else(|| "当前角色还没有保存".to_string())?;
    let file = file_name(role, design);
    let bytes = std::fs::read(pack_dir(root, id).join(&file))
        .map_err(|error| format!("无法读取 {file}：{error}"))?;
    let stem = format!("{}-{}", safe_file_name(&pack.name), safe_file_name(role));
    Ok((stem, bytes, design.extension()))
}

pub fn remove(root: &Path, library: &mut Library, id: &str) -> Result<(), String> {
    let before = library.customs.len();
    library.customs.retain(|pack| pack.id != id);
    if library.customs.len() == before {
        return Err("没有找到该方案".into());
    }
    let _ = std::fs::remove_dir_all(pack_dir(root, id));
    pack::save_library(root, library)
}

fn safe_file_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                )
            {
                '-'
            } else {
                character
            }
        })
        .take(40)
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "cursor".into()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::super::design::Source;
    use super::*;
    use std::collections::BTreeMap;

    fn temp_root() -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("craftsharp-cursor-{stamp}"));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn source_base64() -> String {
        let image = RgbaImage::from_pixel(4, 4, image::Rgba([200, 60, 60, 255]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        crate::base64::encode(&bytes)
    }

    fn request(glint: bool) -> SaveRequest {
        let mut sources = BTreeMap::new();
        sources.insert("item/test.png".to_string(), source_base64());
        let mut roles = BTreeMap::new();
        roles.insert(
            "arrow".to_string(),
            Design {
                source: Source::Texture {
                    path: "item/test.png".into(),
                },
                sizes: vec![32, 64],
                glint,
                ..Design::default()
            },
        );
        SaveRequest {
            id: None,
            name: "测试方案".into(),
            roles,
            sources,
        }
    }

    #[test]
    fn saves_loads_and_exports() {
        let root = temp_root();
        let mut library = Library::default();
        let id = save(&root, &mut library, request(false)).unwrap();
        assert!(pack_dir(&root, &id).join("arrow.cur").exists());
        assert_eq!(find(&library, &id).unwrap().name, "测试方案");

        let path = export(&root, &library, &id).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let entries = zip::entries(&bytes).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "arrow.cur");

        remove(&root, &mut library, &id).unwrap();
        assert!(find(&library, &id).is_none());
        assert!(!pack_dir(&root, &id).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn keeps_unicode_export_names() {
        assert_eq!(safe_file_name("我的方案"), "我的方案");
        assert_eq!(safe_file_name("a/b:c*?"), "a-b-c--");
        assert_eq!(safe_file_name("..."), "cursor");
    }

    #[test]
    fn animated_design_writes_ani() {
        let root = temp_root();
        let mut library = Library::default();
        let id = save(&root, &mut library, request(true)).unwrap();
        assert!(pack_dir(&root, &id).join("arrow.ani").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_unknown_role_and_missing_source() {
        let mut library = Library::default();
        let root = temp_root();
        let mut bad = request(false);
        bad.roles.insert("nope".into(), Design::default());
        bad.sources.clear();
        assert!(save(&root, &mut library, bad).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    #[cfg(windows)]
    fn windows_loads_glint_ani_with_256() {
        use windows::core::HSTRING;
        use windows::Win32::UI::WindowsAndMessaging::LoadCursorFromFileW;

        let mut sources = BTreeMap::new();
        sources.insert("item/test.png".to_string(), source_base64());
        let design = Design {
            source: Source::Texture {
                path: "item/test.png".into(),
            },
            sizes: vec![32, 64, 128, 256],
            glint: true,
            glint_frames: 6,
            ..Design::default()
        };
        let (_, bytes) = render_role("hand", &design, &sources).expect("应能生成动画光标");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("craftsharp-glint-{stamp}.ani"));
        std::fs::write(&path, &bytes).unwrap();
        let wide = HSTRING::from(path.to_string_lossy().as_ref());
        // SAFETY: 只读取临时文件，不改变系统光标
        let handle =
            unsafe { LoadCursorFromFileW(&wide) }.expect("Windows 应能加载含 256 档位的动画光标");
        assert!(!handle.is_invalid());
        let _ = std::fs::remove_file(&path);
    }
}
