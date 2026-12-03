//! 光标制作器参数：素材来源、变换、热点与效果，统一做钳制与归一化。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 输出尺寸白名单，默认三档
pub const SIZES: [u32; 4] = [32, 64, 128, 256];

/// 默认描边色，接近原版光标的深灰
pub const DEFAULT_OUTLINE_COLOR: &str = "#FF181412";

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    /// MC 贴图，path 形如 item/diamond_sword.png
    Texture { path: String },
    /// 上传图片，data 为 base64 PNG
    Image { data: String },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    pub source: Source,
    /// 图标长边占画布比例
    pub scale: f32,
    /// 顺时针角度
    pub rotation: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// 图标中心在画布内的归一化坐标
    pub x: f32,
    pub y: f32,
    /// 热点在画布内的归一化坐标
    pub hotspot_x: f32,
    pub hotspot_y: f32,
    pub outline: bool,
    pub outline_width: u32,
    /// #AARRGGBB
    #[serde(default = "default_outline_color")]
    pub outline_color: String,
    pub glint: bool,
    pub glint_frames: u32,
    pub glint_delay: u32,
    #[serde(default = "default_glint_speed")]
    pub glint_speed: f32,
    pub glint_intensity: f32,
    pub sizes: Vec<u32>,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            source: Source::Texture { path: String::new() },
            scale: 1.0,
            rotation: 0.0,
            flip_x: false,
            flip_y: false,
            x: 0.5,
            y: 0.5,
            hotspot_x: 0.24,
            hotspot_y: 0.18,
            outline: false,
            outline_width: 1,
            outline_color: default_outline_color(),
            glint: false,
            glint_frames: 48,
            glint_delay: 33,
            glint_speed: default_glint_speed(),
            glint_intensity: 0.75,
            sizes: vec![32, 64, 128],
        }
    }
}

impl Design {
    pub fn normalized(mut self) -> Self {
        self.scale = clamp(self.scale, 0.1, 1.6).round_to(2);
        self.rotation = clamp(self.rotation, -360.0, 360.0).round_to(1);
        self.x = clamp(self.x, 0.0, 1.0).round_to(3);
        self.y = clamp(self.y, 0.0, 1.0).round_to(3);
        self.hotspot_x = clamp(self.hotspot_x, 0.0, 1.0).round_to(3);
        self.hotspot_y = clamp(self.hotspot_y, 0.0, 1.0).round_to(3);
        self.outline_width = self.outline_width.clamp(0, 3);
        self.outline_color = parse_outline_color(&self.outline_color).map_or_else(
            || DEFAULT_OUTLINE_COLOR.to_string(),
            |color| format!("#{:02X}{:02X}{:02X}{:02X}", color[3], color[0], color[1], color[2]),
        );
        self.glint_frames = self.glint_frames.clamp(8, 48);
        self.glint_delay = self.glint_delay.clamp(16, 400);
        self.glint_speed = clamp(self.glint_speed, 0.1, 1.0).round_to(2);
        self.glint_intensity = clamp(self.glint_intensity, 0.0, 1.0).round_to(2);

        let mut sizes: Vec<u32> = self
            .sizes
            .iter()
            .copied()
            .filter(|size| SIZES.contains(size))
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        if sizes.is_empty() {
            sizes = vec![32, 64, 128];
        }
        self.sizes = sizes;
        self
    }

    pub fn extension(&self) -> &'static str {
        if self.glint {
            "ani"
        } else {
            "cur"
        }
    }
}

pub fn default_glint_speed() -> f32 {
    0.5
}

pub fn default_outline_color() -> String {
    DEFAULT_OUTLINE_COLOR.to_string()
}

/// 解析 #AARRGGBB 或 #RRGGBB，返回 RGBA；无法解析时给出 None
pub fn parse_outline_color(value: &str) -> Option<[u8; 4]> {
    let hex = value.trim().trim_start_matches('#');
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    match hex.len() {
        6 => Some([channel(0..2)?, channel(2..4)?, channel(4..6)?, 0xFF]),
        8 => Some([channel(2..4)?, channel(4..6)?, channel(6..8)?, channel(0..2)?]),
        _ => None,
    }
}

fn clamp(value: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    }
}

trait RoundTo {
    fn round_to(self, digits: u32) -> Self;
}

impl RoundTo for f32 {
    fn round_to(self, digits: u32) -> Self {
        let factor = 10f32.powi(digits as i32);
        (self * factor).round() / factor
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPack {
    pub id: String,
    pub name: String,
    pub roles: BTreeMap<String, Design>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_out_of_range() {
        let design = Design {
            scale: 9.0,
            rotation: -400.0,
            x: 2.0,
            glint_frames: 99,
            sizes: vec![999, 64, 64, 32],
            ..Design::default()
        }
        .normalized();
        assert_eq!(design.scale, 1.6);
        assert_eq!(design.rotation, -360.0);
        assert_eq!(design.x, 1.0);
        assert_eq!(design.glint_frames, 48);
        assert_eq!(design.sizes, vec![32, 64]);
    }

    #[test]
    fn falls_back_to_default_sizes() {
        let design = Design { sizes: vec![], ..Design::default() }.normalized();
        assert_eq!(design.sizes, vec![32, 64, 128]);
    }

    #[test]
    fn extension_follows_glint() {
        assert_eq!(Design::default().extension(), "cur");
        assert_eq!(Design { glint: true, ..Design::default() }.extension(), "ani");
    }

    #[test]
    fn normalizes_outline_color() {
        let design = Design { outline_color: "#ff804020".into(), ..Design::default() }.normalized();
        assert_eq!(design.outline_color, "#FF804020");
        assert_eq!(parse_outline_color(&design.outline_color), Some([128, 64, 32, 255]));

        let short = Design { outline_color: "#3366cc".into(), ..Design::default() }.normalized();
        assert_eq!(short.outline_color, "#FF3366CC");

        let broken = Design { outline_color: "red".into(), ..Design::default() }.normalized();
        assert_eq!(broken.outline_color, DEFAULT_OUTLINE_COLOR);
    }
}
