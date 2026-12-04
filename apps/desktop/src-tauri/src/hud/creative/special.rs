//! 26.3 special 物品模型的运行时数据（由 scripts/creative/special.mjs 从 jar 导出）。
//! 只保留创造物品栏实际用到的 62 个物品：每个变体包含 GUi 矩阵、光照类型与若干图层。

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use super::data::Stack;

pub type Mat4 = [[f32; 4]; 4];

pub struct SpecialQuad {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub normal: [f32; 3],
}

pub struct SpecialLayer {
    pub texture: String,
    pub tint: u32,
    pub quads: Vec<SpecialQuad>,
}

pub struct Variant {
    pub matrix: Mat4,
    pub lighting: bool,
    pub kind: u8,
    pub selector: String,
    pub layers: Vec<SpecialLayer>,
}

static TABLE: OnceLock<HashMap<String, Vec<Variant>>> = OnceLock::new();

pub fn variants(item_id: &str) -> Option<&'static [Variant]> {
    let table = TABLE.get_or_init(load);
    let key = item_id.strip_prefix("minecraft:").unwrap_or(item_id);
    table.get(key).map(|list| list.as_slice())
}

fn load() -> HashMap<String, Vec<Variant>> {
    let bytes = include_bytes!("data/special.bin.gz");
    let mut decoder = flate2::read::GzDecoder::new(&bytes[..]);
    let mut data = Vec::new();
    if decoder.read_to_end(&mut data).is_err() {
        return HashMap::new();
    }
    let mut cursor = 0usize;
    let mut take = |length: usize| -> Option<&[u8]> {
        if cursor + length > data.len() {
            return None;
        }
        let slice = &data[cursor..cursor + length];
        cursor += length;
        Some(slice)
    };
    let mut result = HashMap::new();
    let Some(magic) = take(4) else { return result };
    if magic != b"CSSP" {
        return result;
    }
    let _ = take(1);
    let Some(count) = take(4) else { return result };
    let count = u32::from_le_bytes(count.try_into().unwrap()) as usize;
    for _ in 0..count {
        let Some(length) = take(2) else { return result };
        let id_length = u16::from_le_bytes(length.try_into().unwrap()) as usize;
        let Some(id) = take(id_length) else { return result };
        let id = String::from_utf8_lossy(id).to_string();
        let Some(list) = take(2) else { return result };
        let variant_count = u16::from_le_bytes(list.try_into().unwrap()) as usize;
        let mut variants = Vec::with_capacity(variant_count);
        for _ in 0..variant_count {
            let Some(matrix) = take(64) else { return result };
            let mut matrix_values = [[0.0f32; 4]; 4];
            for row in 0..4 {
                for column in 0..4 {
                    let offset = (row * 4 + column) * 4;
                    matrix_values[row][column] =
                        f32::from_le_bytes(matrix[offset..offset + 4].try_into().unwrap());
                }
            }
            let Some(lighting) = take(1) else { return result };
            let Some(kind) = take(1) else { return result };
            let Some(length) = take(2) else { return result };
            let selector_length = u16::from_le_bytes(length.try_into().unwrap()) as usize;
            let Some(selector) = take(selector_length) else { return result };
            let selector = String::from_utf8_lossy(selector).to_string();
            let Some(layers) = take(1) else { return result };
            let layer_count = layers[0] as usize;
            let mut variant_layers = Vec::with_capacity(layer_count);
            for _ in 0..layer_count {
                let Some(length) = take(2) else { return result };
                let texture_length = u16::from_le_bytes(length.try_into().unwrap()) as usize;
                let Some(texture) = take(texture_length) else { return result };
                let texture = String::from_utf8_lossy(texture).to_string();
                let Some(has_tint) = take(1) else { return result };
                let Some(tint) = take(4) else { return result };
                let tint = u32::from_le_bytes(tint.try_into().unwrap());
                let has_tint = has_tint[0] != 0;
                let Some(count) = take(2) else { return result };
                let quad_count = u16::from_le_bytes(count.try_into().unwrap()) as usize;
                let mut quads = Vec::with_capacity(quad_count);
                for _ in 0..quad_count {
                    let Some(raw) = take(4 * 3 * 4 + 4 * 2 * 4 + 3 * 4) else { return result };
                    let mut positions = [[0.0f32; 3]; 4];
                    let mut uvs = [[0.0f32; 2]; 4];
                    let mut offset = 0usize;
                    for position in &mut positions {
                        for value in position.iter_mut() {
                            *value = f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
                            offset += 4;
                        }
                    }
                    for uv in &mut uvs {
                        for value in uv.iter_mut() {
                            *value = f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
                            offset += 4;
                        }
                    }
                    let normal = [
                        f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap()),
                        f32::from_le_bytes(raw[offset + 4..offset + 8].try_into().unwrap()),
                        f32::from_le_bytes(raw[offset + 8..offset + 12].try_into().unwrap()),
                    ];
                    quads.push(SpecialQuad { positions, uvs, normal });
                }
                variant_layers.push(SpecialLayer {
                    texture,
                    tint: if has_tint { tint & 0xFFFFFF } else { 0 },
                    quads,
                });
            }
            variants.push(Variant {
                matrix: matrix_values,
                lighting: lighting[0] != 0,
                kind: kind[0],
                selector,
                layers: variant_layers,
            });
        }
        result.insert(id, variants);
    }
    result
}

/// 按物品状态挑选变体：铜像是 block_state pose；箱子按日期选择圣诞模型；其余取默认。
pub fn select<'a>(variants: &'a [Variant], stack: &Stack) -> Option<&'a Variant> {
    if let Some((_, pose)) = stack.block_state.iter().find(|(key, _)| key == "copper_golem_pose") {
        if let Some(variant) = variants.iter().find(|variant| &variant.selector == pose) {
            return Some(variant);
        }
    }
    if is_christmas() {
        if let Some(variant) = variants.iter().find(|variant| variant.kind == 1) {
            return Some(variant);
        }
    }
    variants
        .iter()
        .find(|variant| variant.kind == 0 && (variant.selector.is_empty() || variant.selector == "standing"))
        .or_else(|| variants.iter().find(|variant| variant.kind == 0))
        .or_else(|| variants.first())
}

fn is_christmas() -> bool {
    let Ok(duration) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        return false;
    };
    let days = duration.as_secs() / 86400;
    let (_, month, day) = civil_from_days(days as i64 + 719468);
    month == 12 && matches!(day, 24 | 25 | 26)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}



