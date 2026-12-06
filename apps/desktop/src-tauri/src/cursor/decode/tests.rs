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
fn all_frames_keeps_sizes_and_hotspots() {
    use crate::cursor::encode;
    let small = image::RgbaImage::from_pixel(16, 16, image::Rgba([10, 20, 30, 255]));
    let large = image::RgbaImage::from_pixel(32, 32, image::Rgba([40, 50, 60, 255]));
    let bytes = encode::encode_cur(&[(16, &small, (2, 3)), (32, &large, (4, 5))]);
    let frames = all_frames(&bytes).expect("cur should decode");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].hotspot, (2, 3));
    assert_eq!(frames[1].hotspot, (4, 5));
    assert_eq!(frames[1].image.width(), 32);
}

#[test]
fn all_frames_expands_ani_steps() {
    use crate::cursor::encode;
    let image = image::RgbaImage::from_pixel(16, 16, image::Rgba([90, 60, 20, 255]));
    let cursor = encode::encode_cur(&[(16, &image, (1, 1))]);
    let bytes = encode::encode_ani(&[cursor.clone(), cursor], 100, 16);
    let frames = all_frames(&bytes).expect("ani should decode");
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|frame| frame.delay_ms == 100));
}

#[test]
fn rejects_garbage() {
    assert!(preview(&[]).is_none());
    assert!(preview(&[0u8; 64]).is_none());
}
