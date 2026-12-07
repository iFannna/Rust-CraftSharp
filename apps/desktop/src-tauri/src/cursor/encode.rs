//! CUR（ICO 光标容器）与 ANI（RIFF 动画光标）写入。

use image::RgbaImage;

/// images 按尺寸升序传入；每项为（边长、图像、热点）
pub fn encode_cur(images: &[(u32, &RgbaImage, (u16, u16))]) -> Vec<u8> {
    let header_len = 6 + 16 * images.len();
    let mut body = Vec::new();
    let mut offset = header_len as u32;
    let mut entries = Vec::with_capacity(images.len());

    for (size, image, hotspot) in images {
        let dib = dib(*size, image);
        entries.push((*size, *hotspot, offset, dib.len() as u32));
        offset += dib.len() as u32;
        body.extend_from_slice(&dib);
    }

    let mut out = Vec::with_capacity(header_len + body.len());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    for (size, (hotspot_x, hotspot_y), offset, length) in entries {
        let dimension = if size >= 256 { 0 } else { size as u8 };
        out.push(dimension);
        out.push(dimension);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&hotspot_x.to_le_bytes());
        out.extend_from_slice(&hotspot_y.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    out.extend_from_slice(&body);
    out
}

/// 多帧 ANI：每帧是一份包含全部尺寸的 CUR
pub fn encode_ani(frame_cursors: &[Vec<u8>], delay_ms: u32, size: u32) -> Vec<u8> {
    let frames = frame_cursors.len().max(1) as u32;
    let jiffies = (((delay_ms as u64) * 60 + 500) / 1000).max(1) as u32;
    let dimension = size.min(256) as u32;

    let mut anih = Vec::with_capacity(36);
    anih.extend_from_slice(&36u32.to_le_bytes());
    anih.extend_from_slice(&frames.to_le_bytes());
    anih.extend_from_slice(&frames.to_le_bytes());
    anih.extend_from_slice(&dimension.to_le_bytes());
    anih.extend_from_slice(&dimension.to_le_bytes());
    anih.extend_from_slice(&32u32.to_le_bytes());
    anih.extend_from_slice(&1u32.to_le_bytes());
    anih.extend_from_slice(&jiffies.to_le_bytes());
    anih.extend_from_slice(&1u32.to_le_bytes());

    let mut rate = Vec::with_capacity(frames as usize * 4);
    for _ in 0..frames {
        rate.extend_from_slice(&jiffies.to_le_bytes());
    }

    let mut fram = Vec::new();
    fram.extend_from_slice(b"fram");
    for cursor in frame_cursors {
        push_chunk(&mut fram, b"icon", cursor);
    }

    let mut body = Vec::new();
    push_chunk(&mut body, b"anih", &anih);
    push_chunk(&mut body, b"rate", &rate);
    push_chunk(&mut body, b"LIST", &fram);

    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"ACON");
    out.extend_from_slice(&body);
    out
}

fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

fn dib(size: u32, image: &RgbaImage) -> Vec<u8> {
    debug_assert_eq!(image.width(), size);
    debug_assert_eq!(image.height(), size);
    let mask_stride = ((size + 31) / 32) * 4;
    let mut out = Vec::with_capacity((40 + size * size * 4 + mask_stride * size) as usize);

    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(size * size * 4).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    for y in (0..size).rev() {
        for x in 0..size {
            let pixel = image.get_pixel(x, y);
            out.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    out.extend(std::iter::repeat(0u8).take((mask_stride * size) as usize));
    out
}
