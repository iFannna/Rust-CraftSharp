//! 生存物品栏页的玩家预览：读取 26.3 的玩家模型 UV 元数据，静态站立渲染默认皮肤。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value as Json;

use crate::hud::sprite::{self, Sprite};

const LIGHT_0: [f32; 3] = [-0.22251903, -0.17149864, 0.9597258];
const LIGHT_1: [f32; 3] = [-0.21501216, -0.97182536, 0.09656782];
const MODEL: &str = "minecraft/textures/entity/player/uv/slim.json";
const SKIN: &str = "entity/player/slim/alex";

thread_local! {
    /// (unit, quantized yaw, quantized pitch, sprite)
    static PREVIEW: RefCell<Option<(u32, i32, i32, Rc<Sprite>)>> = const { RefCell::new(None) };
}

struct Quad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    shade: f32,
}

#[derive(Clone, Copy)]
struct FaceUv {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

pub fn preview(unit: u32, mouse_gui: (f32, f32)) -> Option<Rc<Sprite>> {
    // 原版玩家预览随鼠标转动：以预览区中心为基准计算 yaw/pitch。
    let center = (89.0f32, 55.5f32);
    let x_angle = ((center.0 - mouse_gui.0) / 40.0).atan();
    let y_angle = ((center.1 - mouse_gui.1) / 40.0).atan();
    let yaw = x_angle * 20.0f32.to_radians();
    let pitch = -y_angle * 20.0f32.to_radians();
    let key_yaw = (yaw.to_degrees() * 2.0).round() as i32;
    let key_pitch = (pitch.to_degrees() * 2.0).round() as i32;
    if let Some((cached_unit, cached_yaw, cached_pitch, cached)) = PREVIEW.with(|cell| cell.borrow().clone()) {
        if cached_unit == unit && cached_yaw == key_yaw && cached_pitch == key_pitch {
            return Some(cached);
        }
    }
    let skin = sprite::load(&format!("{SKIN}.png"))?;
    let metadata = crate::assets::read(MODEL)?;
    let json: Json = serde_json::from_slice(&metadata).ok()?;
    let texture_size = json.get("textureSize").and_then(Json::as_object)?;
    let texture_width = texture_size.get("width")?.as_f64()? as f32;
    let texture_height = texture_size.get("height")?.as_f64()? as f32;
    let width = 32 * unit;
    let height = 43 * unit;
    let scale = unit as f32 * 1.2;
    let center_x = width as f32 * 0.5;
    let feet_y = height as f32 - 10.0;
    let mut pixels = vec![0u32; (width * height) as usize];
    let mut depth = vec![f32::NEG_INFINITY; (width * height) as usize];
    let mut quads: Vec<Quad> = Vec::new();

    let parts = json.get("parts")?.as_object()?;
    const ORDER: [&str; 12] = [
        "head", "body", "rightArm", "leftArm", "rightLeg", "leftLeg", "outerHead", "outerBody", "outerRightArm",
        "outerLeftArm", "outerRightLeg", "outerLeftLeg",
    ];
    for name in ORDER {
        let Some(part) = parts.get(name) else { continue };
        let size = part.get("size")?.as_object()?;
        let position = part.get("position")?.as_object()?;
        let (w, h, d) = (
            size.get("width")?.as_f64()? as f32,
            size.get("height")?.as_f64()? as f32,
            size.get("depth")?.as_f64()? as f32,
        );
        let (px, py) = (position.get("x")?.as_f64()? as f32, position.get("y")?.as_f64()? as f32);
        // 模型元数据中脚底在 y=-4，换算成脚底 y=0、y 向上。
        let min = [px - w * 0.5, py - h * 0.5 + 4.0, -(d * 0.5)];
        let max = [px + w * 0.5, py + h * 0.5 + 4.0, d * 0.5];
        let uv = part.get("uv")?.as_object()?;
        for (face_index, face_name) in ["top", "bottom", "right", "front", "left", "back"].iter().enumerate() {
            let Some(rect) = uv.get(*face_name) else { continue };
            let face_uv = FaceUv {
                x: rect.get("x")?.as_f64()? as f32,
                y: rect.get("y")?.as_f64()? as f32,
                w: rect.get("w")?.as_f64()? as f32,
                h: rect.get("h")?.as_f64()? as f32,
            };
            let corners = face_corners(face_index, min, max);
            let u0 = face_uv.x / texture_width;
            let v0 = face_uv.y / texture_height;
            let u1 = (face_uv.x + face_uv.w) / texture_width;
            let v1 = (face_uv.y + face_uv.h) / texture_height;
            let mut positions = [[0.0f32; 3]; 4];
            let (sin_yaw, cos_yaw) = yaw.sin_cos();
            let (sin_pitch, cos_pitch) = pitch.sin_cos();
            for index in 0..4 {
                let point = corners[index];
                // 绕身体中心 (y=16) 旋转 yaw/pitch。
                let x = point[0];
                let y = point[1] - 16.0;
                let z = point[2];
                let x1 = x * cos_yaw + z * sin_yaw;
                let z1 = -x * sin_yaw + z * cos_yaw;
                let y1 = y * cos_pitch - z1 * sin_pitch;
                let z2 = y * sin_pitch + z1 * cos_pitch;
                let screen_x = center_x + x1 * scale;
                let screen_y = feet_y - (y1 + 16.0) * scale;
                positions[index] = [screen_x, screen_y, z2 * scale];
            }
            let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
            let normal = face_normal(face_index);
            let shade = ((dot(LIGHT_0, normal).max(0.0) + dot(LIGHT_1, normal).max(0.0)) * 0.6 + 0.4).min(1.0);
            quads.push(Quad { positions, uvs, shade });
        }
    }

    for quad in &quads {
        rasterize(quad, &skin, &mut pixels, &mut depth, width, height);
    }
    let sprite = Rc::new(Sprite { width, height, pixels });
    PREVIEW.with(|cell| *cell.borrow_mut() = Some((unit, key_yaw, key_pitch, sprite.clone())));
    Some(sprite)
}

fn face_normal(face: usize) -> [f32; 3] {
    match face {
        0 => [0.0, 1.0, 0.0],
        1 => [0.0, -1.0, 0.0],
        2 => [1.0, 0.0, 0.0],
        3 => [0.0, 0.0, 1.0],
        4 => [-1.0, 0.0, 0.0],
        _ => [0.0, 0.0, -1.0],
    }
}

fn face_corners(face: usize, min: [f32; 3], max: [f32; 3]) -> [[f32; 3]; 4] {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    match face {
        0 => [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]],
        1 => [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]],
        2 => [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]],
        3 => [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]],
        4 => [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]],
        _ => [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]],
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn edge(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn rasterize(quad: &Quad, skin: &Rc<Sprite>, pixels: &mut [u32], depth: &mut [f32], width: u32, height: u32) {
    for triangle in [[0usize, 1, 2], [0, 2, 3]] {
        let a = quad.positions[triangle[0]];
        let b = quad.positions[triangle[1]];
        let c = quad.positions[triangle[2]];
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            continue;
        }
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as u32;
        let max_x = (a[0].max(b[0]).max(c[0]).ceil() as i32).max(0) as u32;
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as u32;
        let max_y = (a[1].max(b[1]).max(c[1]).ceil() as i32).max(0) as u32;
        let max_x = max_x.min(width);
        let max_y = max_y.min(height);
        for y in min_y..max_y {
            for x in min_x..max_x {
                let point = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
                let w0 = edge(b, c, point) / area;
                let w1 = edge(c, a, point) / area;
                let w2 = edge(a, b, point) / area;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                let index = (y * width + x) as usize;
                if z < depth[index] {
                    continue;
                }
                let u = w0 * quad.uvs[triangle[0]][0] + w1 * quad.uvs[triangle[1]][0] + w2 * quad.uvs[triangle[2]][0];
                let v = w0 * quad.uvs[triangle[0]][1] + w1 * quad.uvs[triangle[1]][1] + w2 * quad.uvs[triangle[2]][1];
                let tex_x = ((u * skin.width as f32) as i32).clamp(0, skin.width as i32 - 1) as u32;
                let tex_y = ((v * skin.height as f32) as i32).clamp(0, skin.height as i32 - 1) as u32;
                let texel = skin.pixels[(tex_y * skin.width + tex_x) as usize];
                let alpha = texel >> 24;
                if alpha < 26 {
                    continue;
                }
                let inv = 255.0 / alpha as f32;
                let r = ((texel >> 16 & 0xff) as f32 * inv * quad.shade).min(255.0) as u32;
                let g = ((texel >> 8 & 0xff) as f32 * inv * quad.shade).min(255.0) as u32;
                let bl = ((texel & 0xff) as f32 * inv * quad.shade).min(255.0) as u32;
                pixels[index] = (alpha << 24) | (r * alpha / 255) << 16 | (g * alpha / 255) << 8 | (bl * alpha / 255);
                depth[index] = z;
            }
        }
    }
}


