//! 贴图解码与合成。像素统一为预乘 alpha 的 0xAARRGGBB，
//! 写进 32 位 DIB 时小端字节序正好是 BGRA。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

mod frame;
mod nine;

pub use frame::{Clip, Frame};
pub use nine::draw_nine_slice_gui;

pub struct Sprite {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

thread_local! {
    static CACHE: RefCell<HashMap<String, Rc<Sprite>>> = RefCell::new(HashMap::new());
}

fn premultiplied(pixel: &[u8]) -> u32 {
    let a = pixel[3] as u32;
    // 贴图基本只有全透明与不透明两种，边缘才需要真的乘
    if a == 255 {
        return 0xff00_0000 | (pixel[0] as u32) << 16 | (pixel[1] as u32) << 8 | pixel[2] as u32;
    }
    if a == 0 {
        return 0;
    }
    let r = pixel[0] as u32 * a / 255;
    let g = pixel[1] as u32 * a / 255;
    let b = pixel[2] as u32 * a / 255;
    (a << 24) | (r << 16) | (g << 8) | b
}

fn premultiply(rgba: &[u8]) -> Vec<u32> {
    rgba.chunks_exact(4).map(premultiplied).collect()
}

/// 按名字取贴图，名字见 `embedded::bytes`。
pub fn load(name: &str) -> Option<Rc<Sprite>> {
    CACHE.with(|cache| {
        if let Some(sprite) = cache.borrow().get(name) {
            return Some(sprite.clone());
        }
        let bytes = crate::assets::texture(name)?;
        let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let sprite = Rc::new(Sprite {
            width: image.width(),
            height: image.height(),
            pixels: premultiply(image.as_raw()),
        });
        cache.borrow_mut().insert(name.to_string(), sprite.clone());
        Some(sprite)
    })
}

/// 用后台线程解码好的 RGBA 组装贴图，只做像素预乘。
pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Sprite {
    Sprite {
        width: width.max(1),
        height: height.max(1),
        pixels: premultiply(rgba),
    }
}

impl Sprite {
    /// 只取左上角区域，用于原版 256x256 画布里的有效窗口
    pub fn cropped(&self, width: u32, height: u32) -> Sprite {
        if self.width == 0 || self.height == 0 {
            return Sprite {
                width: 1,
                height: 1,
                pixels: vec![0],
            };
        }
        let width = width.clamp(1, self.width);
        let height = height.clamp(1, self.height);
        let mut out = Sprite {
            width,
            height,
            pixels: vec![0; (width * height) as usize],
        };
        for y in 0..height {
            let src = (y * self.width) as usize;
            let dst = (y * width) as usize;
            out.pixels[dst..dst + width as usize]
                .copy_from_slice(&self.pixels[src..src + width as usize]);
        }
        out
    }

    /// 像素缩放，占位图按 Nearest 另存一份避免二次采样。
    pub fn resized(&self, width: u32, height: u32, smooth: bool) -> Sprite {
        let mut out = Sprite {
            width: width.max(1),
            height: height.max(1),
            pixels: vec![0; (width.max(1) * height.max(1)) as usize],
        };
        if self.width == 0 || self.height == 0 {
            return out;
        }
        for y in 0..out.height {
            let sy = (y as u64 * self.height as u64 / out.height as u64) as u32;
            let sy = sy.min(self.height - 1);
            for x in 0..out.width {
                let sx = (x as u64 * self.width as u64 / out.width as u64) as u32;
                let sx = sx.min(self.width - 1);
                let color = self.pixels[(sy * self.width + sx) as usize];
                if smooth || color != 0 {
                    out.pixels[(y * out.width + x) as usize] = color;
                }
            }
        }
        out
    }
}

fn blend(dst: &mut u32, src: u32) {
    let sa = src >> 24;
    if sa == 0 {
        return;
    }
    if sa == 255 {
        *dst = src;
        return;
    }
    let inv = 255 - sa;
    let dr = (*dst >> 16 & 0xff) * inv / 255;
    let dg = (*dst >> 8 & 0xff) * inv / 255;
    let db = (*dst & 0xff) * inv / 255;
    let out_a = sa + (*dst >> 24) * inv / 255;
    *dst = (out_a << 24)
        | (((src >> 16 & 0xff) + dr).min(255) << 16)
        | (((src >> 8 & 0xff) + dg).min(255) << 8)
        | ((src & 0xff) + db).min(255);
}
