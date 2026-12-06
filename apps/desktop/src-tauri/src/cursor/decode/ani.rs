use super::*;

pub(super) struct AniHeader {
    pub(super) steps: usize,
    pub(super) default_rate: u32,
}

pub(super) fn parse_ani(
    data: &[u8],
) -> Option<(AniHeader, Vec<(usize, usize)>, Vec<u32>, Vec<u16>)> {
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

pub(super) fn ani_frames(data: &[u8]) -> Option<Vec<PreviewFrame>> {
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
        let frame_index = sequence
            .get(step)
            .map(|value| *value as usize)
            .unwrap_or(step)
            % icons.len();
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

pub(super) fn encode_png(image: &RgbaImage) -> Option<String> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        crate::base64::encode(&bytes)
    ))
}
