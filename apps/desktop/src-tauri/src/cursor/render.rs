//! 光标合成：源贴图加描边后缩放、旋转、翻转、定位，再叠加原版附魔流光。
//!
//! 附魔参数取自 26.3 客户端：TextureTransform 的平移/旋转/缩放、
//! GlintAlpha 强度与 GLINT 混合公式，均按原版实现。

use std::sync::OnceLock;

use image::RgbaImage;

use super::design::{self, Design};

/// 未传入合法颜色时的描边色
const DEFAULT_OUTLINE_RGBA: [u8; 4] = [24, 20, 18, 255];
/// 原版贴图 misc/enchanted_glint_item.png
const GLINT_TEXTURE: &[u8] =
    include_bytes!("../../../../../assets/minecraft/textures/misc/enchanted_glint_item.png");
/// setupGlintTexturing 的固定参数
const GLINT_ROTATION: f32 = 0.17453292; // 10 度
const GLINT_SCALE: f32 = 8.0;
const GLINT_PERIOD_U_MS: f64 = 110000.0;
const GLINT_PERIOD_V_MS: f64 = 30000.0;
const GLINT_TIME_FACTOR: f64 = 8.0;

pub struct Rendered {
    pub frames: Vec<(RgbaImage, u32)>,
    pub tip: Option<(f32, f32)>,
    pub hotspot_opaque: bool,
    /// 图标未旋转时的半宽、半高，相对画布边长
    pub bounds: (f32, f32),
}

struct Sprite {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    /// 源贴图长边，缩放以它为基准，描边不改变图标本身大小
    longest: u32,
}

struct GlintTexture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

fn glint_texture() -> Option<&'static GlintTexture> {
    static CACHE: OnceLock<Option<GlintTexture>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let image = image::load_from_memory(GLINT_TEXTURE).ok()?.to_rgba8();
            Some(GlintTexture {
                width: image.width(),
                height: image.height(),
                pixels: image.into_raw(),
            })
        })
        .as_ref()
}

pub fn render(design: &Design, source: &RgbaImage, size: u32) -> Rendered {
    let size = size.clamp(16, 512);
    let sprite = decorated(source, design);
    let mapping = mapping(&sprite, design, size);
    let bounds = (
        mapping.half_w * mapping.factor / size as f32,
        mapping.half_h * mapping.factor / size as f32,
    );
    let count = if design.glint { design.glint_frames as usize } else { 1 };
    // 与 ANI 的 1/60 秒时间单位对齐，预览节奏与最终文件一致
    let delay = if design.glint {
        (((design.glint_delay as u64) * 60 + 500) / 1000).max(1) as u32 * 1000 / 60
    } else {
        0
    };
    let glint = if design.glint { glint_texture() } else { None };
    let mut frames = Vec::with_capacity(count);
    let mut tip = None;
    let mut hotspot_opaque = false;

    for index in 0..count {
        let mut canvas = compose(&sprite, design, size);
        if let Some(texture) = glint {
            apply_glint(&mut canvas, &sprite, design, size, index, delay, texture);
        }
        if index == 0 {
            tip = find_tip(&canvas, size);
            hotspot_opaque = hotspot_alpha(&canvas, size, design) > 127;
        }
        frames.push((canvas, delay));
    }

    // 原版流光没有循环点，ANI 却必须首尾相接；末段渐变回首帧，避免相位跳变
    if frames.len() > 1 {
        let fade = (frames.len() / 6).max(2).min(frames.len() - 1);
        let first = frames[0].0.clone();
        for offset in 0..fade {
            let index = frames.len() - fade + offset;
            let t = (offset + 1) as f32 / fade as f32;
            blend_into(&mut frames[index].0, &first, t);
        }
    }

    Rendered { frames, tip, hotspot_opaque, bounds }
}

fn blend_into(target: &mut RgbaImage, other: &RgbaImage, t: f32) {
    let keep = 1.0 - t;
    for (pixel, reference) in target
        .as_mut()
        .chunks_exact_mut(4)
        .zip(other.as_raw().chunks_exact(4))
    {
        for channel in 0..4 {
            pixel[channel] = (pixel[channel] as f32 * keep + reference[channel] as f32 * t).round() as u8;
        }
    }
}

fn decorated(source: &RgbaImage, design: &Design) -> Sprite {
    let pad = design.outline_width.min(3) as i64;
    if !design.outline || pad == 0 {
        return Sprite {
            width: source.width(),
            height: source.height(),
            pixels: source.as_raw().clone(),
            longest: source.width().max(source.height()),
        };
    }

    let width = source.width() + pad as u32 * 2;
    let height = source.height() + pad as u32 * 2;
    let outline_color =
        design::parse_outline_color(&design.outline_color).unwrap_or(DEFAULT_OUTLINE_RGBA);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let src = source.as_raw();
    let src_w = source.width() as i64;
    let src_h = source.height() as i64;
    let opaque = |x: i64, y: i64| -> bool {
        x >= 0 && y >= 0 && x < src_w && y < src_h && src[((y as u32 * source.width() + x as u32) * 4 + 3) as usize] > 0
    };

    for y in 0..height {
        for x in 0..width {
            let sx = x as i64 - pad;
            let sy = y as i64 - pad;
            let target = ((y * width + x) * 4) as usize;
            if opaque(sx, sy) {
                let from = ((sy as u32 * source.width() + sx as u32) * 4) as usize;
                pixels[target..target + 4].copy_from_slice(&src[from..from + 4]);
                continue;
            }
            'edge: for oy in -pad..=pad {
                for ox in -pad..=pad {
                    if opaque(sx + ox, sy + oy) {
                        pixels[target..target + 4].copy_from_slice(&outline_color);
                        break 'edge;
                    }
                }
            }
        }
    }

    Sprite {
        width,
        height,
        pixels,
        longest: source.width().max(source.height()),
    }
}

struct Mapping {
    factor: f32,
    sin: f32,
    cos: f32,
    center_x: f32,
    center_y: f32,
    half_w: f32,
    half_h: f32,
    flip_x: bool,
    flip_y: bool,
    sprite_w: f32,
    sprite_h: f32,
}

fn mapping(sprite: &Sprite, design: &Design, size: u32) -> Mapping {
    let factor = design.scale * size as f32 / sprite.longest.max(1) as f32;
    let (sin, cos) = design.rotation.to_radians().sin_cos();
    Mapping {
        factor: if factor <= 0.0 { f32::EPSILON } else { factor },
        sin,
        cos,
        center_x: design.x * size as f32,
        center_y: design.y * size as f32,
        half_w: sprite.width as f32 / 2.0,
        half_h: sprite.height as f32 / 2.0,
        flip_x: design.flip_x,
        flip_y: design.flip_y,
        sprite_w: sprite.width as f32,
        sprite_h: sprite.height as f32,
    }
}

/// 画布像素映射回源贴图像素，描边与附魔共用同一套变换
fn sample_sprite(mapping: &Mapping, dx: u32, dy: u32) -> Option<(u32, u32)> {
    let u = (dx as f32 + 0.5 - mapping.center_x) / mapping.factor;
    let v = (dy as f32 + 0.5 - mapping.center_y) / mapping.factor;
    let mut ru = u * mapping.cos + v * mapping.sin;
    let mut rv = -u * mapping.sin + v * mapping.cos;
    if mapping.flip_x {
        ru = -ru;
    }
    if mapping.flip_y {
        rv = -rv;
    }
    let sx = (ru + mapping.half_w).floor();
    let sy = (rv + mapping.half_h).floor();
    if sx < 0.0 || sy < 0.0 || sx >= mapping.sprite_w || sy >= mapping.sprite_h {
        return None;
    }
    Some((sx as u32, sy as u32))
}

fn compose(sprite: &Sprite, design: &Design, size: u32) -> RgbaImage {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let mapping = mapping(sprite, design, size);
    for dy in 0..size {
        for dx in 0..size {
            let Some((sx, sy)) = sample_sprite(&mapping, dx, dy) else {
                continue;
            };
            let from = ((sy * sprite.width + sx) * 4) as usize;
            if sprite.pixels[from + 3] == 0 {
                continue;
            }
            let target = ((dy * size + dx) * 4) as usize;
            pixels[target..target + 4].copy_from_slice(&sprite.pixels[from..from + 4]);
        }
    }
    RgbaImage::from_raw(size, size, pixels).expect("canvas size")
}

/// 原版公式：glint = GlintAlpha * texture(TextureMat * UV0)，颜色叠加 glint²
fn apply_glint(
    canvas: &mut RgbaImage,
    sprite: &Sprite,
    design: &Design,
    size: u32,
    frame: usize,
    step_ms: u32,
    texture: &GlintTexture,
) {
    let strength = design.glint_intensity.clamp(0.0, 1.0);
    if strength <= 0.0 || step_ms == 0 {
        return;
    }
    let mapping = mapping(sprite, design, size);
    let time = frame as f64 * step_ms as f64 * design.glint_speed as f64 * GLINT_TIME_FACTOR;
    let offset_u = (time.rem_euclid(GLINT_PERIOD_U_MS) / GLINT_PERIOD_U_MS) as f32;
    let offset_v = (time.rem_euclid(GLINT_PERIOD_V_MS) / GLINT_PERIOD_V_MS) as f32;
    let (sin, cos) = GLINT_ROTATION.sin_cos();
    let uv_span = sprite.width as f32 / 1024.0;
    let alpha_floor = (strength * 255.0).round().clamp(0.0, 255.0) as u8;
    let pixels = canvas.as_mut();

    for dy in 0..size {
        for dx in 0..size {
            let target = ((dy * size + dx) * 4) as usize;
            if pixels[target + 3] == 0 {
                continue;
            }
            let Some((sx, sy)) = sample_sprite(&mapping, dx, dy) else {
                continue;
            };
            let u0 = (sx as f32 + 0.5) / mapping.sprite_w * uv_span;
            let v0 = (sy as f32 + 0.5) / mapping.sprite_h * uv_span;
            let su = u0 * GLINT_SCALE;
            let sv = v0 * GLINT_SCALE;
            let glint_u = -offset_u + su * cos - sv * sin;
            let glint_v = offset_v + su * sin + sv * cos;
            let sample = sample_glint(texture, glint_u, glint_v);
            for channel in 0..3 {
                let glint = sample[channel] * strength;
                let add = glint * glint * 255.0;
                let value = pixels[target + channel] as f32 + add;
                pixels[target + channel] = value.round().clamp(0.0, 255.0) as u8;
            }
            if pixels[target + 3] < alpha_floor {
                pixels[target + 3] = alpha_floor;
            }
        }
    }
}

/// 双线性采样，UV 超出范围按原版 repeat 处理
fn sample_glint(texture: &GlintTexture, u: f32, v: f32) -> [f32; 4] {
    let width = texture.width as i64;
    let height = texture.height as i64;
    let x = u * width as f32 - 0.5;
    let y = v * height as f32 - 0.5;
    let x0 = x.floor();
    let y0 = y.floor();
    let tx = x - x0;
    let ty = y - y0;
    let mut out = [0.0f32; 4];

    for (xi, wx) in [(x0, 1.0 - tx), (x0 + 1.0, tx)] {
        for (yi, wy) in [(y0, 1.0 - ty), (y0 + 1.0, ty)] {
            let px = (xi as i64).rem_euclid(width) as usize;
            let py = (yi as i64).rem_euclid(height) as usize;
            let index = ((py * texture.width as usize) + px) * 4;
            let weight = wx * wy;
            for channel in 0..4 {
                out[channel] += texture.pixels[index + channel] as f32 / 255.0 * weight;
            }
        }
    }
    out
}

fn find_tip(image: &RgbaImage, size: u32) -> Option<(f32, f32)> {
    let mut best: Option<(u32, u32)> = None;
    for y in 0..size {
        for x in 0..size {
            if image.get_pixel(x, y)[3] <= 127 {
                continue;
            }
            let better = best.map_or(true, |(bx, by)| x + y < bx + by || (x + y == bx + by && y < by));
            if better {
                best = Some((x, y));
            }
        }
    }
    best.map(|(x, y)| ((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32))
}

fn hotspot_alpha(image: &RgbaImage, size: u32, design: &Design) -> u8 {
    let x = (design.hotspot_x * size as f32).floor().clamp(0.0, size as f32 - 1.0) as u32;
    let y = (design.hotspot_y * size as f32).floor().clamp(0.0, size as f32 - 1.0) as u32;
    image.get_pixel(x, y)[3]
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn solid(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
        let mut image = RgbaImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                image.put_pixel(x, y, Rgba(color));
            }
        }
        image
    }

    fn opaque_at(image: &RgbaImage, x: u32, y: u32) -> bool {
        image.get_pixel(x, y)[3] > 0
    }

    #[test]
    fn centers_static_cursor() {
        let source = solid(4, 4, [200, 40, 40, 255]);
        let design = Design { scale: 1.0, rotation: 0.0, outline: false, ..Design::default() };
        let rendered = render(&design, &source, 16);
        assert_eq!(rendered.frames.len(), 1);
        assert!(opaque_at(&rendered.frames[0].0, 8, 8));
        assert!(rendered.hotspot_opaque);
        assert!(rendered.tip.is_some());
        assert!((rendered.bounds.0 - 0.5).abs() < 1e-6);
        assert!((rendered.bounds.1 - 0.5).abs() < 1e-6);
    }

    #[test]
    fn transparent_hotspot_is_reported() {
        let source = solid(4, 4, [200, 40, 40, 255]);
        let design = Design {
            scale: 0.3,
            rotation: 0.0,
            outline: false,
            hotspot_x: 0.02,
            hotspot_y: 0.02,
            ..Design::default()
        };
        let rendered = render(&design, &source, 64);
        assert!(!rendered.hotspot_opaque);
    }

    #[test]
    fn glint_produces_steps_with_delay() {
        let source = solid(4, 4, [90, 60, 200, 255]);
        let design = Design { glint: true, glint_frames: 6, glint_delay: 100, ..Design::default() };
        let rendered = render(&design, &source, 32);
        assert_eq!(rendered.frames.len(), 6);
        assert!(rendered.frames.iter().all(|(_, delay)| *delay == 100));
        assert_ne!(
            rendered.frames[0].0.as_raw(),
            rendered.frames[2].0.as_raw(),
            "附魔纹理应随时间移动"
        );
        assert_eq!(
            rendered.frames[0].0.as_raw(),
            rendered.frames[5].0.as_raw(),
            "末帧渐变回首帧，循环处不应跳变"
        );
    }

    #[test]
    fn outline_extends_alpha() {
        let source = solid(4, 4, [200, 40, 40, 255]);
        let base = Design { scale: 0.5, rotation: 0.0, outline: false, ..Design::default() };
        let plain = render(&base, &source, 32);
        let outlined = render(&Design { outline: true, ..base.clone() }, &source, 32);
        let count = |image: &RgbaImage| image.pixels().filter(|pixel| pixel[3] > 0).count();
        assert!(count(&outlined.frames[0].0) > count(&plain.frames[0].0));
    }

    #[test]
    fn flip_mirrors_pixels() {
        let mut source = solid(4, 4, [0, 0, 0, 0]);
        source.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        source.put_pixel(3, 0, Rgba([0, 0, 255, 255]));
        let base = Design { scale: 1.0, rotation: 0.0, outline: false, ..Design::default() };
        let flipped = Design { flip_x: true, ..base.clone() };
        let normal = render(&base, &source, 16).frames[0].0.clone();
        let mirrored = render(&flipped, &source, 16).frames[0].0.clone();
        assert_ne!(normal.as_raw(), mirrored.as_raw());
    }
}
