//! Xcursor 主题文件读写：多尺寸、逐帧延迟与预乘 ARGB。
//!
//! 格式为 `Xcur` 头加一组 TOC，每个图像块带名义尺寸、热点与延迟；
//! 像素按 libXcursor 约定以预乘 ARGB 存放。

use image::RgbaImage;

use super::decode::{self, DecodedFrame, PreviewFrame};

const MAGIC: &[u8; 4] = b"Xcur";
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const HEADER: u32 = 16;
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const VERSION: u32 = 0x1_0000;
const IMAGE_TYPE: u32 = 0xfffd_0002;
const COMMENT_TYPE: u32 = 0xfffe_0001;
const CHUNK_HEADER: u32 = 36;
const PREVIEW_STEPS: usize = 24;
/// 桌面最常用的 24px，其次补齐常见档位，避免 Xcursor 大比例缩放发虚
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const TARGET_SIZES: &[u32] = &[24, 32, 48, 64, 96, 128];

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

/// 写入一份 Xcursor 光标；帧按尺寸分组，缺失的常用尺寸用最近的大图降采样补齐
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn frame(size: u32, color: [u8; 4], hotspot: (u32, u32), delay: u32) -> DecodedFrame {
        let mut image = RgbaImage::new(size, size);
        for pixel in image.pixels_mut() {
            *pixel = Rgba(color);
        }
        DecodedFrame { image, hotspot, delay_ms: delay }
    }

    #[test]
    fn round_trips_pixels_and_hotspot() {
        let frames = vec![frame(32, [200, 40, 20, 255], (4, 3), 0)];
        let bytes = encode(&frames);
        let decoded = read(&bytes).expect("xcursor should decode");
        assert!(decoded.iter().any(|item| item.image.width() == 32));
        let item = decoded.iter().find(|item| item.image.width() == 32).unwrap();
        assert_eq!(item.hotspot, (4, 3));
        assert_eq!(item.image.get_pixel(8, 8), &Rgba([200, 40, 20, 255]));
    }

    #[test]
    fn adds_standard_sizes_with_scaled_hotspot() {
        let frames = vec![frame(64, [10, 120, 220, 255], (8, 4), 0)];
        let bytes = encode(&frames);
        let decoded = read(&bytes).unwrap();
        let sizes: Vec<u32> = decoded.iter().map(|item| item.image.width()).collect();
        assert!(sizes.contains(&24) && sizes.contains(&48) && sizes.contains(&64));
        let small = decoded.iter().find(|item| item.image.width() == 24).unwrap();
        assert_eq!(small.hotspot, (3, 2));
    }

    #[test]
    fn animation_keeps_frame_order_and_delay() {
        let frames = vec![
            frame(32, [255, 0, 0, 255], (0, 0), 50),
            frame(32, [0, 255, 0, 255], (0, 0), 70),
        ];
        let bytes = encode(&frames);
        let decoded = read(&bytes).unwrap();
        let red = decoded.iter().position(|item| item.image.get_pixel(0, 0)[0] == 255 && item.image.width() == 32).unwrap();
        let green = decoded.iter().position(|item| item.image.get_pixel(0, 0)[1] == 255 && item.image.width() == 32).unwrap();
        assert!(red < green);
        assert_eq!(decoded[red].delay_ms, 50);
        assert_eq!(decoded[green].delay_ms, 70);
    }

    #[test]
    fn stores_premultiplied_alpha() {
        let frames = vec![frame(32, [200, 40, 20, 128], (0, 0), 0)];
        let bytes = encode(&frames);
        let position = read_u32(&bytes, 16 + 8).unwrap() as usize;
        let start = position + CHUNK_HEADER as usize;
        let value = read_u32(&bytes, start + 4 * 4).unwrap();
        assert_eq!((value >> 24) & 255, 128);
        assert_eq!((value >> 16) & 255, 100);
        let decoded = read(&bytes).unwrap();
        let pixel = decoded[0].image.get_pixel(4, 4);
        // 预乘会损失不到 1 个色阶，允许 ±1
        assert!((pixel[0] as i32 - 200).abs() <= 1);
        assert!((pixel[1] as i32 - 40).abs() <= 1);
        assert!((pixel[2] as i32 - 20).abs() <= 1);
        assert_eq!(pixel[3], 128);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read(b"not a cursor").is_none());
        assert!(preview(&[0u8; 64]).is_none());
    }
}
