use super::util::{cursor_root, is_supported, unsupported};
use super::*;

#[tauri::command]
pub async fn cursor_custom_render(
    design: Design,
    source: String,
    size: Option<u32>,
) -> Result<RenderView, String> {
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
            pixels: crate::base64::encode(image.as_raw()),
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
        frames
            .push(decode::preview_frame(&image, delay).ok_or_else(|| "预览编码失败".to_string())?);
    }
    Ok(RenderView {
        frames,
        tip,
        hotspot_opaque,
        bounds,
    })
}

#[tauri::command]
pub async fn cursor_custom_save(
    app: AppHandle,
    request: custom::SaveRequest,
) -> Result<String, String> {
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
    let owner = window
        .hwnd()
        .ok()
        .map(|handle| handle.0 as isize)
        .unwrap_or(0);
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
