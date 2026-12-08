use super::*;

pub fn glint_frame() -> u64 {
    now_millis() / GLINT_STEP_MS
}

/// 原版光效按顶点 UV0（图集坐标）采样，坐标来自运行时 items 图集。
pub fn glint(def: u16, _unit: u32, base: &Rc<Sprite>) -> Option<Rc<Sprite>> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    if !stack.glint {
        return None;
    }
    let item = data.items[stack.item as usize].as_str();
    let position = atlas::get().position(item)?;
    compose(base, position, glint_frame())
}

/// 附魔后强制叠加光效的普通物品。
pub fn glint_item(item: &str, base: &Rc<Sprite>) -> Option<Rc<Sprite>> {
    let position = atlas::get().position(item)?;
    compose(base, position, glint_frame())
}

/// 文件图标没有原版图集坐标，用固定位相合成。
pub fn glint_file(base: &Rc<Sprite>) -> Option<Rc<Sprite>> {
    compose(base, (0, 0), glint_frame())
}

fn compose(base: &Rc<Sprite>, (sprite_x, sprite_y): (u32, u32), frame: u64) -> Option<Rc<Sprite>> {
    let size = base.width;
    let generation = ICON_GENERATION.with(Cell::get);
    let key = (Rc::as_ptr(base) as usize, size, sprite_x, sprite_y);
    if let Some((cached_generation, cached_frame, sprite)) =
        GLINT_ICONS.with(|cache| cache.borrow().get(&key).cloned())
    {
        if cached_generation == generation && cached_frame == frame {
            return Some(sprite);
        }
    }
    let overlay = glint_overlay(size, frame, sprite_x, sprite_y)?;
    let sprite = Rc::new(compose_glint(base, &overlay));
    GLINT_ICONS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(key, (generation, frame, sprite.clone()));
    });
    Some(sprite)
}

/// 生成指定精灵当前动画帧的加色叠加层。
fn glint_overlay(size: u32, frame: u64, sprite_x: u32, sprite_y: u32) -> Option<Rc<GlintOverlay>> {
    let key = (size, frame, sprite_x, sprite_y);
    if let Some(cached) = GLINT_OVERLAYS.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(cached);
    }
    let texture = GLINT_TEXTURE.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            *cell = sprite::load("misc/enchanted_glint_item.png");
        }
        cell.clone()
    })?;
    let atlas = atlas::get();
    // setupGlintTexturing：millis = Util.getMillis() * glintSpeed * 8，默认 glintSpeed 0.5。
    let millis = (frame * GLINT_STEP_MS) as f64 * 4.0;
    let offset0 = (millis % 110000.0) / 110000.0;
    let offset1 = (millis % 30000.0) / 30000.0;
    let angle = 10.0_f64.to_radians();
    let (sin, cos) = angle.sin_cos();
    let width = texture.width as f64;
    let height = texture.height as f64;
    let u0 = (sprite_x as f64 + ITEM_ATLAS_PADDING) / atlas.width;
    let v0 = (sprite_y as f64 + ITEM_ATLAS_PADDING) / atlas.height;
    let span_u = ITEM_SPRITE / atlas.width;
    let span_v = ITEM_SPRITE / atlas.height;
    let mut adds = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        let local_v = (py as f64 + 0.5) / size as f64;
        for px in 0..size {
            let local_u = (px as f64 + 0.5) / size as f64;
            // 顶点 UV0 是图集坐标，TextureMat = T(-offset0, offset1) · Rz(10°) · S(8)。
            let atlas_u = u0 + span_u * local_u;
            let atlas_v = v0 + span_v * local_v;
            let glint_u = 8.0 * (atlas_u * cos - atlas_v * sin) - offset0;
            let glint_v = 8.0 * (atlas_u * sin + atlas_v * cos) + offset1;
            // GL_REPEAT + LINEAR：换算到纹素中心后做双线性采样。
            let texel_x = glint_u * width - 0.5;
            let texel_y = glint_v * height - 0.5;
            let base_x = texel_x.floor();
            let base_y = texel_y.floor();
            let fx = (texel_x - base_x) as f32;
            let fy = (texel_y - base_y) as f32;
            let sample = |ix: i64, iy: i64| -> [f32; 3] {
                let xi = ix.rem_euclid(texture.width as i64) as u32;
                let yi = iy.rem_euclid(texture.height as i64) as u32;
                let texel = texture.pixels[(yi * texture.width + xi) as usize];
                [
                    (texel >> 16 & 0xff) as f32 / 255.0,
                    (texel >> 8 & 0xff) as f32 / 255.0,
                    (texel & 0xff) as f32 / 255.0,
                ]
            };
            let base_x = base_x as i64;
            let base_y = base_y as i64;
            let s00 = sample(base_x, base_y);
            let s10 = sample(base_x + 1, base_y);
            let s01 = sample(base_x, base_y + 1);
            let s11 = sample(base_x + 1, base_y + 1);
            let mut add = 0u32;
            for (channel, shift) in [(0usize, 16u32), (1, 8), (2, 0)] {
                let top = s00[channel] * (1.0 - fx) + s10[channel] * fx;
                let bottom = s01[channel] * (1.0 - fx) + s11[channel] * fx;
                let value = (top * (1.0 - fy) + bottom * fy) * 0.75;
                let squared = (value * value * 255.0).round().clamp(0.0, 255.0) as u32;
                add |= squared << shift;
            }
            adds.push(add);
        }
    }
    let overlay = Rc::new(GlintOverlay { adds });
    GLINT_OVERLAYS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 32 {
            cache.clear();
        }
        cache.insert(key, overlay.clone());
    });
    Some(overlay)
}

/// 与 item.fsh 的 GLINT 分支一致：color.a = max(color.a, GlintAlpha)，color.rgb += glint.rgb²。
fn compose_glint(base: &Sprite, overlay: &GlintOverlay) -> Sprite {
    let mut pixels = base.pixels.clone();
    for (pixel, add) in pixels.iter_mut().zip(overlay.adds.iter()) {
        let color = *pixel;
        let alpha = color >> 24;
        if alpha < 26 {
            continue;
        }
        let (r, g, b) = if alpha == 255 {
            (color >> 16 & 0xff, color >> 8 & 0xff, color & 0xff)
        } else {
            // 预乘像素还原成直通色后再叠加。
            let inverse = 255.0 / alpha as f32;
            (
                (((color >> 16 & 0xff) as f32 * inverse).round() as u32).min(255),
                (((color >> 8 & 0xff) as f32 * inverse).round() as u32).min(255),
                (((color & 0xff) as f32 * inverse).round() as u32).min(255),
            )
        };
        let out_alpha = alpha.max(GLINT_ALPHA);
        let premultiply = |value: u32| -> u32 { (value.min(255) * out_alpha / 255).min(255) };
        let out_r = premultiply(r + (add >> 16 & 0xff));
        let out_g = premultiply(g + (add >> 8 & 0xff));
        let out_b = premultiply(b + (add & 0xff));
        *pixel = (out_alpha << 24) | (out_r << 16) | (out_g << 8) | out_b;
    }
    Sprite {
        width: base.width,
        height: base.height,
        pixels,
    }
}
