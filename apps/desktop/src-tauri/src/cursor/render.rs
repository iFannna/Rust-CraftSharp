//! 光标合成：源贴图加描边后缩放、旋转、翻转、定位，再叠加附魔流光。
//! 预览与最终输出共用这一条渲染路径，保证所见即所得。

use image::RgbaImage;

use super::design::Design;

const OUTLINE_COLOR: [u8; 4] = [24, 20, 18, 255];
const GLINT_COLOR: [f32; 3] = [226.0, 198.0, 255.0];

pub struct Rendered {
    pub frames: Vec<(RgbaImage, u32)>,
    pub tip: Option<(f32, f32)>,
    pub hotspot_opaque: bool,
}

struct Sprite {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    /// 源贴图长边，缩放以它为基准，描边不改变图标本身大小
    longest: u32,
}

pub fn render(design: &Design, source: &RgbaImage, size: u32) -> Rendered {
    let size = size.clamp(16, 256);
    let sprite = decorated(source, design);
    let count = if design.glint { design.glint_frames as usize } else { 1 };
    // 与 ANI 的 1/60 秒时间单位对齐，预览节奏与最终文件一致
    let delay = if design.glint {
        (((design.glint_delay as u64) * 60 + 500) / 1000).max(1) as u32 * 1000 / 60
    } else {
        0
    };
    let mut frames = Vec::with_capacity(count);
    let mut tip = None;
    let mut hotspot_opaque = false;

    for index in 0..count {
        let mut canvas = compose(&sprite, design, size);
        if design.glint {
            apply_glint(canvas.as_mut(), size, index, count, design.glint_intensity);
        }
        if index == 0 {
            tip = find_tip(&canvas, size);
            hotspot_opaque = hotspot_alpha(&canvas, size, design) > 127;
        }
        frames.push((canvas, delay));
    }

    Rendered { frames, tip, hotspot_opaque }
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
                        pixels[target..target + 4].copy_from_slice(&OUTLINE_COLOR);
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

fn compose(sprite: &Sprite, design: &Design, size: u32) -> RgbaImage {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let factor = design.scale * size as f32 / sprite.longest.max(1) as f32;
    if factor <= 0.0 {
        return RgbaImage::from_raw(size, size, pixels).expect("canvas size");
    }

    let center_x = design.x * size as f32;
    let center_y = design.y * size as f32;
    let (sin, cos) = design.rotation.to_radians().sin_cos();
    let half_w = sprite.width as f32 / 2.0;
    let half_h = sprite.height as f32 / 2.0;
    let sprite_w = sprite.width as f32;
    let sprite_h = sprite.height as f32;

    for dy in 0..size {
        for dx in 0..size {
            let u = (dx as f32 + 0.5 - center_x) / factor;
            let v = (dy as f32 + 0.5 - center_y) / factor;
            let mut ru = u * cos + v * sin;
            let mut rv = -u * sin + v * cos;
            if design.flip_x {
                ru = -ru;
            }
            if design.flip_y {
                rv = -rv;
            }
            let sx = (ru + half_w).floor();
            let sy = (rv + half_h).floor();
            if sx < 0.0 || sy < 0.0 || sx >= sprite_w || sy >= sprite_h {
                continue;
            }
            let from = ((sy as u32 * sprite.width + sx as u32) * 4) as usize;
            if sprite.pixels[from + 3] == 0 {
                continue;
            }
            let target = ((dy * size + dx) * 4) as usize;
            pixels[target..target + 4].copy_from_slice(&sprite.pixels[from..from + 4]);
        }
    }

    RgbaImage::from_raw(size, size, pixels).expect("canvas size")
}

fn apply_glint(pixels: &mut [u8], size: u32, frame: usize, count: usize, intensity: f32) {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 || count <= 1 {
        return;
    }
    let denominator = (size * 2) as f32;
    let phase = frame as f32 / count as f32;

    for dy in 0..size {
        for dx in 0..size {
            let index = ((dy * size + dx) * 4) as usize;
            if pixels[index + 3] == 0 {
                continue;
            }
            let along = (dx + dy) as f32 / denominator;
            let offset = (along - phase).rem_euclid(1.0);
            let band = (1.0 - (offset / 0.28).min(1.0)).powf(1.4);
            let sparkle = (1.0 - ((offset - 0.16).abs() / 0.05).min(1.0)).max(0.0);
            let strength = ((band * 0.55 + sparkle * 0.45) * intensity).clamp(0.0, 1.0);
            if strength <= 0.001 {
                continue;
            }
            for channel in 0..3 {
                let value = pixels[index + channel] as f32;
                let mixed = value + (GLINT_COLOR[channel] - value) * strength * 0.9;
                pixels[index + channel] = mixed.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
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
