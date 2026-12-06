use super::*;

pub(super) fn render_single_model(model_id: &str, unit: u32) -> Option<Sprite> {
    let model = load_model(model_id)?;
    let matrix = model
        .display_gui
        .unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
    let mut quads = bake(&model, &[]);
    for (order, quad) in quads.iter_mut().enumerate() {
        let mut screen = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let point = transform_point(&matrix, quad.positions[index]);
            screen[index] = [
                16.0 * unit as f32 * (0.5 + point[0]),
                16.0 * unit as f32 * (0.5 - point[1]),
                16.0 * unit as f32 * point[2],
            ];
        }
        let transformed = normal_of(&matrix, quad.normal);
        let normal = [transformed[0], -transformed[1], transformed[2]];
        let shade =
            ((dot(LIGHT_FLAT_0, normal).max(0.0) + dot(LIGHT_FLAT_1, normal).max(0.0)) * 0.6 + 0.4)
                .min(1.0);
        let tint = quad.tint & 0xFFFFFF;
        let r = ((tint >> 16 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
        let g = ((tint >> 8 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
        let b = ((tint & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
        quad.tint = (r << 16) | (g << 8) | b;
        quad.positions = screen;
        quad.order = order as u32;
    }
    finish_quads(quads, unit)
}

pub(super) fn load_texture(path: &str) -> Option<Rc<Sprite>> {
    if let Some(animation) = animation(path) {
        RENDER_ANIMATED.with(|cell| {
            if let Some(list) = cell.borrow_mut().as_mut() {
                if !list.iter().any(|item| item == path) {
                    list.push(path.to_string());
                }
            }
        });
        return animation_frame(path, &animation, RENDER_TICK.with(Cell::get));
    }
    texture(path)
}

/// 原始贴图（动画贴图为整条竖帧）。
fn texture(path: &str) -> Option<Rc<Sprite>> {
    let key = path.to_string();
    if let Some(cached) = TEXTURES.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let sprite = sprite::load(&format!("{path}.png"));
    TEXTURES.with(|cache| cache.borrow_mut().insert(key, sprite.clone()));
    sprite
}

fn animation(path: &str) -> Option<Rc<Animation>> {
    if let Some(cached) = ANIMATIONS.with(|cache| cache.borrow().get(path).cloned()) {
        return cached;
    }
    let parsed = parse_animation(path);
    ANIMATIONS.with(|cache| cache.borrow_mut().insert(path.to_string(), parsed.clone()));
    parsed
}

fn parse_animation(path: &str) -> Option<Rc<Animation>> {
    let bytes = crate::assets::read(&format!("minecraft/textures/{path}.png.mcmeta"))?;
    let json: Json = serde_json::from_slice(&bytes).ok()?;
    let animation = json.get("animation")?;
    let sprite = texture(path)?;
    let frame_width = animation
        .get("width")
        .and_then(Json::as_u64)
        .map(|value| value as u32)
        .unwrap_or(sprite.width);
    let frame_height = animation
        .get("height")
        .and_then(Json::as_u64)
        .map(|value| value as u32)
        .unwrap_or_else(|| sprite.width.min(sprite.height));
    let frame_width = frame_width.min(sprite.width).max(1);
    let frame_height = frame_height.min(sprite.height).max(1);
    let frame_count = (sprite.height / frame_height).max(1);
    let frametime = animation
        .get("frametime")
        .and_then(Json::as_u64)
        .unwrap_or(1)
        .max(1) as u32;
    let interpolate = animation
        .get("interpolate")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let frames: Vec<(u32, u32)> = match animation.get("frames").and_then(Json::as_array) {
        Some(list) => list
            .iter()
            .filter_map(|entry| match entry {
                Json::Number(number) => Some((number.as_u64()? as u32 % frame_count, frametime)),
                Json::Object(_) => Some((
                    entry.get("index").and_then(Json::as_u64)? as u32 % frame_count,
                    entry
                        .get("time")
                        .and_then(Json::as_u64)
                        .unwrap_or(frametime as u64)
                        .max(1) as u32,
                )),
                _ => None,
            })
            .collect(),
        None => (0..frame_count).map(|index| (index, frametime)).collect(),
    };
    if frames.is_empty() {
        return None;
    }
    Some(Rc::new(Animation {
        frame_width,
        frame_height,
        frames,
        interpolate,
        start_tick: animation_tick(),
    }))
}

fn animation_frame(path: &str, animation: &Animation, tick: u64) -> Option<Rc<Sprite>> {
    let total: u32 = animation.frames.iter().map(|(_, time)| *time).sum();
    if total == 0 {
        return frame_sprite(path, animation, animation.frames[0].0);
    }
    let mut position = (tick.saturating_sub(animation.start_tick) % total as u64) as u32;
    let mut index = 0usize;
    while index + 1 < animation.frames.len() && position >= animation.frames[index].1 {
        position -= animation.frames[index].1;
        index += 1;
    }
    let (frame, time) = animation.frames[index];
    if !animation.interpolate {
        return frame_sprite(path, animation, frame);
    }
    let next = animation.frames[(index + 1) % animation.frames.len()].0;
    let blend = position as f32 / time.max(1) as f32;
    let first = frame_sprite(path, animation, frame)?;
    let second = frame_sprite(path, animation, next)?;
    Some(Rc::new(blend_sprites(&first, &second, blend)))
}

fn frame_sprite(path: &str, animation: &Animation, frame: u32) -> Option<Rc<Sprite>> {
    let key = (path.to_string(), frame);
    if let Some(cached) = FRAMES.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(cached);
    }
    let sprite = texture(path)?;
    let (width, height) = (animation.frame_width, animation.frame_height);
    let rows = (sprite.height / height).max(1);
    let frame = frame.min(rows - 1);
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for row in 0..height {
        let start = ((frame * height + row) * sprite.width) as usize;
        pixels.extend_from_slice(&sprite.pixels[start..start + width as usize]);
    }
    let sprite = Rc::new(Sprite {
        width,
        height,
        pixels,
    });
    FRAMES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 1024 {
            cache.clear();
        }
        cache.insert(key, sprite.clone());
    });
    Some(sprite)
}

fn blend_sprites(first: &Sprite, second: &Sprite, blend: f32) -> Sprite {
    let blend = blend.clamp(0.0, 1.0);
    let mut pixels = Vec::with_capacity(first.pixels.len());
    for (a, b) in first.pixels.iter().zip(second.pixels.iter()) {
        let mix = |shift: u32| -> u32 {
            let a = ((a >> shift) & 0xff) as f32;
            let b = ((b >> shift) & 0xff) as f32;
            ((a + (b - a) * blend).round() as u32).min(255)
        };
        pixels.push((mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | mix(0));
    }
    Sprite {
        width: first.width,
        height: first.height,
        pixels,
    }
}
