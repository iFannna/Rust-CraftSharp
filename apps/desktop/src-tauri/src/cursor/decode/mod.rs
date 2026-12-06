//! .cur / .ani 解码：取首帧或动画步进，转成可直接显示的 PNG 帧。
//!
//! .cur 是 ICO 容器的光标变体，第 7、8 字节是热点而不是位深；
//! .ani 是 RIFF 容器，帧本身仍是完整的 .cur 字节。

use std::io::Cursor;

use image::RgbaImage;

/// 预览最多保留的动画步数，避免个别超长动画拖慢目录加载
const MAX_STEPS: usize = 24;
/// 预览尺寸：选最接近这个边长的图像，大图缩到小尺寸会丢掉一像素宽的描边
const PREVIEW_SIZE: u64 = 32;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFrame {
    /// data:image/png;base64,... 直接给前端 img 使用
    pub png: String,
    pub delay_ms: u32,
}

/// 应用光标用的完整帧：保留原始尺寸与热点，不再缩到预览大小
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
#[derive(Clone)]
pub struct DecodedFrame {
    pub image: RgbaImage,
    pub hotspot: (u32, u32),
    pub delay_ms: u32,
}

pub fn preview(bytes: &[u8]) -> Option<Vec<PreviewFrame>> {
    if is_xcursor(bytes) {
        return super::xcursor::preview(bytes);
    }
    if is_ani(bytes) {
        ani_frames(bytes).or_else(|| single_frame(bytes))
    } else {
        single_frame(bytes)
    }
}

pub fn is_xcursor(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && &bytes[0..4] == b"Xcur"
}

/// 解出全部尺寸与动画帧，供 Linux 的 Xcursor 转换使用
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub fn all_frames(bytes: &[u8]) -> Option<Vec<DecodedFrame>> {
    if is_xcursor(bytes) {
        return super::xcursor::read(bytes);
    }
    if is_ani(bytes) {
        return ani_all_frames(bytes);
    }
    directory_frames(bytes, 0)
}

/// 解析 ICO/CUR 目录，逐项保留热点与尺寸
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn directory_frames(data: &[u8], delay_ms: u32) -> Option<Vec<DecodedFrame>> {
    let kind = read_u16(data, 2)?;
    if kind != 1 && kind != 2 {
        return None;
    }
    let count = read_u16(data, 4)? as usize;
    if count == 0 || count > 256 {
        return None;
    }
    let mut frames = Vec::new();
    for index in 0..count {
        let base = 6 + index * 16;
        let hotspot = (
            read_u16(data, base + 4)? as u32,
            read_u16(data, base + 6)? as u32,
        );
        let size = read_u32(data, base + 8)? as usize;
        let offset = read_u32(data, base + 12)? as usize;
        let end = offset.checked_add(size)?;
        if size == 0 || end > data.len() {
            continue;
        }
        let Some(image) = blob_image(&data[offset..end]) else {
            continue;
        };
        frames.push(DecodedFrame {
            image,
            hotspot,
            delay_ms,
        });
    }
    if frames.is_empty() {
        None
    } else {
        Some(frames)
    }
}

fn blob_image(blob: &[u8]) -> Option<RgbaImage> {
    if blob.starts_with(&[0x89, b'P', b'N', b'G']) {
        return image::load_from_memory(blob)
            .ok()
            .map(|image| image.to_rgba8());
    }
    decode_dib(blob)
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn ani_all_frames(data: &[u8]) -> Option<Vec<DecodedFrame>> {
    let (header, icons, rates, sequence) = parse_ani(data)?;
    if icons.is_empty() {
        return None;
    }
    let steps = header
        .steps
        .max(rates.len())
        .max(sequence.len())
        .max(icons.len());
    if steps == 0 || steps > 10_000 {
        return None;
    }
    let mut frames = Vec::new();
    for step in 0..steps {
        let index = sequence
            .get(step)
            .map(|value| *value as usize)
            .unwrap_or(step)
            % icons.len();
        let (offset, size) = icons[index];
        let end = offset.checked_add(size)?;
        let delay = rates.get(step).copied().unwrap_or(header.default_rate) * 1000 / 60;
        if let Some(mut decoded) = directory_frames(data.get(offset..end)?, delay) {
            frames.append(&mut decoded);
        }
    }
    if frames.is_empty() {
        None
    } else {
        Some(frames)
    }
}

pub fn preview_path(path: &std::path::Path) -> Option<Vec<PreviewFrame>> {
    preview(&std::fs::read(path).ok()?)
}

/// 制作器直接给合成好的图像编码，供预览使用
pub fn preview_frame(image: &RgbaImage, delay_ms: u32) -> Option<PreviewFrame> {
    Some(PreviewFrame {
        png: encode_png(image)?,
        delay_ms,
    })
}

fn single_frame(bytes: &[u8]) -> Option<Vec<PreviewFrame>> {
    let image = cur_image(bytes)?;
    Some(vec![PreviewFrame {
        png: encode_png(&image)?,
        delay_ms: 0,
    }])
}

fn is_ani(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"ACON"
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_i32(data: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

struct Entry {
    offset: usize,
    size: usize,
    distance: u64,
}

/// 取 ICO/CUR 中最接近预览尺寸的图像
fn best_entry(data: &[u8]) -> Option<Entry> {
    let kind = read_u16(data, 2)?;
    if kind != 1 && kind != 2 {
        return None;
    }
    let count = read_u16(data, 4)? as usize;
    let mut best: Option<Entry> = None;
    for index in 0..count {
        let base = 6 + index * 16;
        let width = match data.get(base)? {
            0 => 256u64,
            value => *value as u64,
        };
        let size = read_u32(data, base + 8)? as usize;
        let offset = read_u32(data, base + 12)? as usize;
        if size == 0 || offset.checked_add(size)? > data.len() {
            continue;
        }
        let distance = width.abs_diff(PREVIEW_SIZE);
        if best
            .as_ref()
            .map_or(true, |entry| distance < entry.distance)
        {
            best = Some(Entry {
                offset,
                size,
                distance,
            });
        }
    }
    best
}

fn cur_image(data: &[u8]) -> Option<RgbaImage> {
    let entry = best_entry(data)?;
    blob_image(&data[entry.offset..entry.offset + entry.size])
}

/// 解析 DIB：XOR 位图加上 1bpp 的 AND 遮罩
fn decode_dib(blob: &[u8]) -> Option<RgbaImage> {
    let header_size = read_u32(blob, 0)? as usize;
    if header_size < 40 || blob.len() < header_size {
        return None;
    }
    let width = read_i32(blob, 4)?.unsigned_abs();
    let stored_height = read_i32(blob, 8)?;
    let bpp = read_u16(blob, 14)? as u32;
    let compression = read_u32(blob, 16)?;
    let colors_used = read_u32(blob, 32)? as usize;
    if width == 0 || stored_height == 0 || compression != 0 {
        return None;
    }
    if !matches!(bpp, 1 | 4 | 8 | 24 | 32) {
        return None;
    }
    // 光标 DIB 的高度包含 XOR 与 AND 两部分
    let height = stored_height.unsigned_abs() as usize / 2;
    if height == 0 {
        return None;
    }

    let palette_len = if bpp <= 8 {
        let count = if colors_used > 0 {
            colors_used
        } else {
            1usize << bpp
        };
        count.min(256)
    } else {
        0
    };
    let palette_offset = header_size;
    let xor_offset = palette_offset + palette_len * 4;
    let xor_stride = ((width as usize * bpp as usize) + 31) / 32 * 4;
    let xor_len = xor_stride.checked_mul(height)?;
    let and_offset = xor_offset.checked_add(xor_len)?;
    let and_stride = ((width as usize) + 31) / 32 * 4;
    if and_offset > blob.len() {
        return None;
    }
    let has_mask = and_offset + and_stride * height <= blob.len();

    let mut pixels = vec![0u8; (width as usize * height as usize * 4) as usize];

    let palette_at = |index: usize| -> Option<(u8, u8, u8)> {
        let base = palette_offset.checked_add(index.checked_mul(4)?)?;
        let blue = *blob.get(base)?;
        let green = *blob.get(base + 1)?;
        let red = *blob.get(base + 2)?;
        Some((red, green, blue))
    };

    let mut any_alpha = false;
    for row in 0..height {
        // 像素行自下而上存储
        let source_row = height - 1 - row;
        let xor_row = xor_offset + source_row * xor_stride;
        for column in 0..width as usize {
            let pixel = xor_row + column * (bpp as usize / 8).max(1);
            let (red, green, blue, alpha) = match bpp {
                32 => {
                    let blue = *blob.get(pixel)?;
                    let green = *blob.get(pixel + 1)?;
                    let red = *blob.get(pixel + 2)?;
                    let alpha = *blob.get(pixel + 3)?;
                    (red, green, blue, alpha)
                }
                24 => {
                    let blue = *blob.get(pixel)?;
                    let green = *blob.get(pixel + 1)?;
                    let red = *blob.get(pixel + 2)?;
                    (red, green, blue, 255)
                }
                8 => {
                    let index = *blob.get(pixel)? as usize;
                    let (red, green, blue) = palette_at(index)?;
                    (red, green, blue, 255)
                }
                4 => {
                    let byte = *blob.get(xor_row + column / 2)?;
                    let index = if column % 2 == 0 {
                        byte >> 4
                    } else {
                        byte & 0x0f
                    } as usize;
                    let (red, green, blue) = palette_at(index)?;
                    (red, green, blue, 255)
                }
                _ => {
                    let byte = *blob.get(xor_row + column / 8)?;
                    let index = ((byte >> (7 - column % 8)) & 0x01) as usize;
                    let (red, green, blue) = palette_at(index)?;
                    (red, green, blue, 255)
                }
            };
            any_alpha |= alpha != 0;
            let target = (row * width as usize + column) * 4;
            pixels[target] = red;
            pixels[target + 1] = green;
            pixels[target + 2] = blue;
            pixels[target + 3] = alpha;
        }
    }

    // AND 遮罩：1 表示透明；32bpp 全零 alpha 的旧光标也靠它取透明度
    if has_mask && (bpp < 32 || !any_alpha) {
        for row in 0..height {
            let source_row = height - 1 - row;
            let and_row = and_offset + source_row * and_stride;
            for column in 0..width as usize {
                let byte = *blob.get(and_row + column / 8)?;
                let transparent = (byte >> (7 - column % 8)) & 0x01 == 1;
                if transparent {
                    pixels[(row * width as usize + column) * 4 + 3] = 0;
                } else if bpp < 32 {
                    pixels[(row * width as usize + column) * 4 + 3] = 255;
                }
            }
        }
    }

    RgbaImage::from_raw(width, height as u32, pixels)
}

mod ani;
#[cfg(test)]
mod tests;

use ani::{ani_frames, encode_png, parse_ani};
