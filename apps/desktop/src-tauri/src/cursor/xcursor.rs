//! Xcursor 主题文件读写：多尺寸、逐帧延迟与预乘 ARGB。
//!
//! 格式为 `Xcur` 头加一组 TOC，每个图像块带名义尺寸、热点与延迟；
//! 像素按 libXcursor 约定以预乘 ARGB 存放。

use image::RgbaImage;

use super::decode::{self, DecodedFrame, PreviewFrame};

const MAGIC: &[u8; 4] = b"Xcur";
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const HEADER: u32 = 16;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const VERSION: u32 = 0x1_0000;
const IMAGE_TYPE: u32 = 0xfffd_0002;
const COMMENT_TYPE: u32 = 0xfffe_0001;
const CHUNK_HEADER: u32 = 36;
const PREVIEW_STEPS: usize = 24;
/// 桌面最常用的 24px，其次补齐常见档位，避免 Xcursor 大比例缩放发虚
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const TARGET_SIZES: &[u32] = &[24, 32, 48, 64, 96, 128];

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

/// 写入一份 Xcursor 光标；帧按尺寸分组，缺失的常用尺寸用最近的大图降采样补齐
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn encode(frames: &[DecodedFrame]) -> Vec<u8> {
    let mut groups: std::collections::BTreeMap<u32, Vec<DecodedFrame>> = std::collections::BTreeMap::new();
    for frame in frames {
        if frame.image.width() == 0 || frame.image.height() == 0 {
            continue;
        }
        let size = frame.image.width().max(frame.image.height());
        groups.entry(size).or_default().push(frame.clone());
    }

    let sources: Vec<u32> = groups.keys().copied().collect();
    for target in TARGET_SIZES {
        if groups.contains_key(target) {
            continue;
        }
        let Some(source) = sources.iter().copied().filter(|size| size > target).min() else {
            continue;
        };
        let Some(group) = groups.get(&source).cloned() else {
            continue;
        };
        let scaled: Vec<DecodedFrame> = group
            .into_iter()
            .map(|frame| {
                let image = image::imageops::resize(
                    &frame.image,
                    *target,
                    *target,
                    image::imageops::FilterType::Nearest,
                );
                let scale = |value: u32| ((value * target + source / 2) / source).min(target - 1);
                DecodedFrame {
                    image,
                    hotspot: (scale(frame.hotspot.0), scale(frame.hotspot.1)),
                    delay_ms: frame.delay_ms,
                }
            })
            .collect();
        groups.insert(*target, scaled);
    }

    let mut entries: Vec<(u32, &DecodedFrame)> = Vec::new();
    for (size, group) in &groups {
        for frame in group {
            entries.push((*size, frame));
        }
    }
    if entries.is_empty() {
        return Vec::new();
    }

    let count = entries.len() as u32;
    let mut out = Vec::with_capacity(HEADER as usize + count as usize * 12);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&HEADER.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut position = HEADER + count * 12;
    for (size, frame) in &entries {
        let width = frame.image.width();
        let height = frame.image.height();
        out.extend_from_slice(&IMAGE_TYPE.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&position.to_le_bytes());
        position += CHUNK_HEADER + width * height * 4;
    }

    for (size, frame) in &entries {
        let image = &frame.image;
        out.extend_from_slice(&CHUNK_HEADER.to_le_bytes());
        out.extend_from_slice(&IMAGE_TYPE.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&image.width().to_le_bytes());
        out.extend_from_slice(&image.height().to_le_bytes());
        out.extend_from_slice(&frame.hotspot.0.to_le_bytes());
        out.extend_from_slice(&frame.hotspot.1.to_le_bytes());
        out.extend_from_slice(&frame.delay_ms.to_le_bytes());
        for pixel in image.pixels() {
            let alpha = pixel[3] as u32;
            let premultiply = |channel: u8| ((channel as u32 * alpha + 127) / 255) as u32;
            let value = (alpha << 24)
                | (premultiply(pixel[0]) << 16)
                | (premultiply(pixel[1]) << 8)
                | premultiply(pixel[2]);
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out
}

/// 读取全部图像帧；损坏或非图像块直接跳过
pub fn read(bytes: &[u8]) -> Option<Vec<DecodedFrame>> {
    if bytes.len() < 16 || &bytes[0..4] != MAGIC {
        return None;
    }
    let tcount = read_u32(bytes, 12)? as usize;
    if tcount == 0 || tcount > 65_536 {
        return None;
    }
    let mut frames = Vec::new();
    for index in 0..tcount {
        let base = 16 + index * 12;
        let kind = read_u32(bytes, base)?;
        if kind == COMMENT_TYPE {
            continue;
        }
        if kind != IMAGE_TYPE {
            continue;
        }
        let position = read_u32(bytes, base + 8)? as usize;
        let chunk = read_u32(bytes, position)?;
        if chunk < CHUNK_HEADER {
            return None;
        }
        let width = read_u32(bytes, position + 16)? as usize;
        let height = read_u32(bytes, position + 20)? as usize;
        let xhot = read_u32(bytes, position + 24)?;
        let yhot = read_u32(bytes, position + 28)?;
        let delay = read_u32(bytes, position + 32)?;
        if width == 0 || height == 0 || width * height > 16_777_216 {
            return None;
        }
        let start = position.checked_add(CHUNK_HEADER as usize)?;
        let data = bytes.get(start..start.checked_add(width * height * 4)?)?;
        let mut pixels = Vec::with_capacity(width * height * 4);
        for pixel in data.chunks_exact(4) {
            let alpha = pixel[3];
            let straight = |channel: u8| -> u8 {
                if alpha == 0 {
                    0
                } else {
                    ((channel as u32 * 255 + alpha as u32 / 2) / alpha as u32).min(255) as u8
                }
            };
            pixels.extend_from_slice(&[straight(pixel[2]), straight(pixel[1]), straight(pixel[0]), alpha]);
        }
        frames.push(DecodedFrame {
            image: RgbaImage::from_raw(width as u32, height as u32, pixels)?,
            hotspot: (xhot, yhot),
            delay_ms: delay,
        });
    }
    Some(frames)
}

/// 预览取最接近 32px 的一档，并播放该档的全部帧
pub fn preview(bytes: &[u8]) -> Option<Vec<PreviewFrame>> {
    let frames = read(bytes)?;
    if frames.is_empty() {
        return None;
    }
    let best = frames
        .iter()
        .map(|frame| frame.image.width().max(frame.image.height()))
        .min_by_key(|size| (size.abs_diff(32), std::cmp::Reverse(*size)))?;
    let mut out = Vec::new();
    for frame in frames
        .iter()
        .filter(|frame| frame.image.width().max(frame.image.height()) == best)
        .take(PREVIEW_STEPS)
    {
        let preview = decode::preview_frame(&frame.image, frame.delay_ms)?;
        out.push(preview);
    }
    Some(out)
}
