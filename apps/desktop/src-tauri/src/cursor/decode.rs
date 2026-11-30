//! .cur / .ani 解码：取首帧或动画步进，转成可直接显示的 PNG 帧。
//!
//! .cur 是 ICO 容器的光标变体，第 7、8 字节是热点而不是位深；
//! .ani 是 RIFF 容器，帧本身仍是完整的 .cur 字节。

use std::io::Cursor;

use image::RgbaImage;

/// 预览最多保留的动画步数，避免个别超长动画拖慢目录加载
const MAX_STEPS: usize = 24;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFrame {
    /// data:image/png;base64,... 直接给前端 img 使用
    pub png: String,
    pub delay_ms: u32,
}

pub fn preview(bytes: &[u8]) -> Option<Vec<PreviewFrame>> {
    if is_ani(bytes) {
        ani_frames(bytes).or_else(|| single_frame(bytes))
    } else {
        single_frame(bytes)
    }
}

pub fn preview_path(path: &std::path::Path) -> Option<Vec<PreviewFrame>> {
    preview(&std::fs::read(path).ok()?)
}

/// 制作器直接给合成好的图像编码，供预览使用
pub fn preview_frame(image: &RgbaImage, delay_ms: u32) -> Option<PreviewFrame> {
    Some(PreviewFrame { png: encode_png(image)?, delay_ms })
}

fn single_frame(bytes: &[u8]) -> Option<Vec<PreviewFrame>> {
    let image = cur_image(bytes)?;
    Some(vec![PreviewFrame { png: encode_png(&image)?, delay_ms: 0 }])
}

fn is_ani(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"ACON"
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(offset..offset + 2)?.try_into().ok()?))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

fn read_i32(data: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

struct Entry {
    offset: usize,
    size: usize,
    area: u64,
}

/// 取 ICO/CUR 中面积最大的图像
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
        let height = match data.get(base + 1)? {
            0 => 256u64,
            value => *value as u64,
        };
        let size = read_u32(data, base + 8)? as usize;
        let offset = read_u32(data, base + 12)? as usize;
        if size == 0 || offset.checked_add(size)? > data.len() {
            continue;
        }
        let area = width * height;
        if best.as_ref().map_or(true, |entry| area > entry.area) {
            best = Some(Entry { offset, size, area });
        }
    }
    best
}

fn cur_image(data: &[u8]) -> Option<RgbaImage> {
    let entry = best_entry(data)?;
    let blob = &data[entry.offset..entry.offset + entry.size];
    // 现代光标多数直接内嵌 PNG
    if blob.starts_with(&[0x89, b'P', b'N', b'G']) {
        return image::load_from_memory(blob).ok().map(|image| image.to_rgba8());
    }
    decode_dib(blob)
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
        let count = if colors_used > 0 { colors_used } else { 1usize << bpp };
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
                    let index = if column % 2 == 0 { byte >> 4 } else { byte & 0x0f } as usize;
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

struct AniHeader {
    steps: usize,
    default_rate: u32,
}

fn parse_ani(data: &[u8]) -> Option<(AniHeader, Vec<(usize, usize)>, Vec<u32>, Vec<u16>)> {
    let mut header: Option<AniHeader> = None;
    let mut rates = Vec::new();
    let mut sequence = Vec::new();
    let mut icons: Vec<(usize, usize)> = Vec::new();
    let mut position = 12usize;

    while position + 8 <= data.len() {
        let id = &data[position..position + 4];
        let size = read_u32(data, position + 4)? as usize;
        let start = position + 8;
        let end = start.checked_add(size)?;
        if end > data.len() {
            break;
        }
        let chunk = &data[start..end];
        match id {
            b"anih" if chunk.len() >= 36 => {
                header = Some(AniHeader {
                    steps: read_u32(chunk, 8).unwrap_or(0) as usize,
                    default_rate: read_u32(chunk, 28).unwrap_or(6).max(1),
                });
            }
            b"rate" => {
                rates = chunk
                    .chunks_exact(4)
                    .filter_map(|bytes| read_u32(bytes, 0).map(|value| value.max(1)))
                    .collect();
            }
            b"seq " => {
                sequence = chunk
                    .chunks_exact(2)
                    .filter_map(|bytes| read_u16(bytes, 0))
                    .collect();
            }
            b"LIST" if chunk.len() >= 4 && &chunk[0..4] == b"fram" => {
                let mut inner = 4usize;
                while inner + 8 <= chunk.len() {
                    let sub_id = &chunk[inner..inner + 4];
                    let sub_size = read_u32(chunk, inner + 4)? as usize;
                    let sub_start = inner + 8;
                    let sub_end = sub_start.checked_add(sub_size)?;
                    if sub_end > chunk.len() {
                        break;
                    }
                    if sub_id == b"icon" {
                        icons.push((start + sub_start, sub_size));
                    }
                    inner = sub_end + (sub_size & 1);
                }
            }
            _ => {}
        }
        position = end + (size & 1);
    }

    let header = header?;
    Some((header, icons, rates, sequence))
}

fn ani_frames(data: &[u8]) -> Option<Vec<PreviewFrame>> {
    let (header, icons, rates, sequence) = parse_ani(data)?;
    if icons.is_empty() {
        return None;
    }
    let steps = header
        .steps
        .max(rates.len())
        .max(sequence.len())
        .max(icons.len())
        .min(MAX_STEPS);
    let mut frames = Vec::new();
    let mut seen: Vec<(usize, RgbaImage)> = Vec::new();
    for step in 0..steps {
        let frame_index = sequence.get(step).map(|value| *value as usize).unwrap_or(step) % icons.len();
        let image = match seen.iter().find(|(index, _)| *index == frame_index) {
            Some((_, image)) => image.clone(),
            None => {
                let (offset, size) = icons[frame_index];
                let decoded = cur_image(&data[offset..offset + size])?;
                seen.push((frame_index, decoded.clone()));
                decoded
            }
        };
        frames.push(PreviewFrame {
            png: encode_png(&image)?,
            delay_ms: rates.get(step).copied().unwrap_or(header.default_rate) * 1000 / 60,
        });
    }
    Some(frames)
}

fn encode_png(image: &RgbaImage) -> Option<String> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .ok()?;
    Some(format!("data:image/png;base64,{}", crate::base64(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 生成一个 2x2 的 32bpp 光标：上半红、下半蓝，全不透明
    fn sample_cur() -> Vec<u8> {
        let width = 2u32;
        let height = 2u32;
        let xor_stride = ((width * 32 + 31) / 32 * 4) as usize;
        let xor_len = xor_stride * height as usize;
        let and_stride = ((width + 31) / 32 * 4) as usize;
        let and_len = and_stride * height as usize;
        let dib_size = 40 + xor_len + and_len;
        let mut dib = vec![0u8; dib_size];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&(width as i32).to_le_bytes());
        dib[8..12].copy_from_slice(&((height * 2) as i32).to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        // 第一行（存储在下半部分）蓝，第二行红
        let row0 = 40;
        dib[row0..row0 + 4].copy_from_slice(&[255, 0, 0, 255]);
        dib[row0 + 4..row0 + 8].copy_from_slice(&[255, 0, 0, 255]);
        let row1 = 40 + xor_stride;
        dib[row1..row1 + 4].copy_from_slice(&[0, 0, 255, 255]);
        dib[row1 + 4..row1 + 8].copy_from_slice(&[0, 0, 255, 255]);

        let mut cur = vec![0u8; 6 + 16];
        cur[2..4].copy_from_slice(&2u16.to_le_bytes());
        cur[4..6].copy_from_slice(&1u16.to_le_bytes());
        cur[6] = width as u8;
        cur[7] = height as u8;
        cur[10..12].copy_from_slice(&0u16.to_le_bytes());
        cur[12..14].copy_from_slice(&0u16.to_le_bytes());
        cur[14..18].copy_from_slice(&(dib.len() as u32).to_le_bytes());
        cur[18..22].copy_from_slice(&22u32.to_le_bytes());
        cur.extend_from_slice(&dib);
        cur
    }

    #[test]
    fn decodes_static_cur() {
        let frames = preview(&sample_cur()).expect("cursor should decode");
        assert_eq!(frames.len(), 1);
        assert!(frames[0].png.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn decodes_ani_with_two_icons() {
        let icon = sample_cur();
        let mut fram = Vec::new();
        fram.extend_from_slice(b"fram");
        for _ in 0..2 {
            fram.extend_from_slice(b"icon");
            fram.extend_from_slice(&(icon.len() as u32).to_le_bytes());
            fram.extend_from_slice(&icon);
        }
        let mut anim = Vec::new();
        anim.extend_from_slice(b"ACON");

        let mut anih = vec![0u8; 36];
        anih[0..4].copy_from_slice(&36u32.to_le_bytes());
        anih[4..8].copy_from_slice(&2u32.to_le_bytes());
        anih[8..12].copy_from_slice(&2u32.to_le_bytes());
        anih[28..32].copy_from_slice(&6u32.to_le_bytes());

        let mut body = Vec::new();
        body.extend_from_slice(b"anih");
        body.extend_from_slice(&(anih.len() as u32).to_le_bytes());
        body.extend_from_slice(&anih);
        body.extend_from_slice(b"rate");
        body.extend_from_slice(&8u32.to_le_bytes());
        body.extend_from_slice(&6u32.to_le_bytes());
        body.extend_from_slice(&12u32.to_le_bytes());
        body.extend_from_slice(b"LIST");
        body.extend_from_slice(&(fram.len() as u32).to_le_bytes());
        body.extend_from_slice(&fram);

        let mut riff = Vec::new();
        riff.extend_from_slice(b"RIFF");
        riff.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
        riff.extend_from_slice(&anim);
        riff.extend_from_slice(&body);

        let frames = preview(&riff).expect("ani should decode");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].delay_ms, 100);
        assert_eq!(frames[1].delay_ms, 200);
    }

    #[test]
    fn rejects_garbage() {
        assert!(preview(&[]).is_none());
        assert!(preview(&[0u8; 64]).is_none());
    }
}
