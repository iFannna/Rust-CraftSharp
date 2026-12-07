use std::rc::Rc;

use super::load::resolve_texture;
use super::*;

pub(crate) fn bake(model: &Model, tints: &[u32]) -> Vec<Quad> {
    if model.generated {
        return bake_generated(model, tints);
    }
    bake_elements(model, tints)
}

fn tint_of(tints: &[u32], index: i32) -> u32 {
    if index >= 0 {
        tints.get(index as usize).copied().unwrap_or(0xFFFFFF)
    } else {
        0xFFFFFF
    }
}

fn bake_generated(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    for layer in 0..8 {
        let key = format!("layer{layer}");
        let Some(texture) = model.textures.get(&key) else {
            break;
        };
        let Some(sprite) = load_texture(strip_ns(texture)) else {
            continue;
        };
        quads.extend(bake_extruded(&sprite, tint_of(tints, layer as i32)));
    }
    quads
}

/// 原版 `ItemModelGenerator.bakeExtrudedSprite`：正反两面（z 7.5/16 与 8.5/16）
/// 加上贴图 alpha 边界上的逐像素侧壁，厚度恰为 1/16
fn bake_extruded(sprite: &Rc<Sprite>, tint: u32) -> Vec<Quad> {
    bake_extruded_impl(sprite, tint, false)
}

/// 文件图标版本：贴图是高分辨率抗锯齿图，侧壁取色改为向内最近的实心 texel，
/// 否则边缘的半透明/预乘暗色会让侧壁看起来是空的
pub(crate) fn bake_extruded_icon(sprite: &Rc<Sprite>, tint: u32) -> Vec<Quad> {
    bake_extruded_impl(sprite, tint, true)
}

fn bake_extruded_impl(sprite: &Rc<Sprite>, tint: u32, icon: bool) -> Vec<Quad> {
    let (width, height) = (sprite.width, sprite.height);
    let (wf, hf) = (width as f32, height as f32);
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let solid = !sprite_translucent(sprite);
    let (z0, z1) = (7.5 / 16.0, 8.5 / 16.0);
    let mut quads = Vec::new();
    let mut push = |positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], normal: [f32; 3], wall: bool| {
        quads.push(Quad {
            positions,
            uvs,
            normal,
            texture: sprite.clone(),
            tint,
            solid,
            order: 0,
            cull: false,
            wall,
        });
    };
    // 正面（SOUTH）与背面（NORTH），背面 UV 水平镜像
    push(
        [
            [0.0, 1.0, z1],
            [0.0, 0.0, z1],
            [1.0, 0.0, z1],
            [1.0, 1.0, z1],
        ],
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        [0.0, 0.0, 1.0],
        false,
    );
    push(
        [
            [1.0, 1.0, z0],
            [1.0, 0.0, z0],
            [0.0, 0.0, z0],
            [0.0, 1.0, z0],
        ],
        [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
        [0.0, 0.0, -1.0],
        false,
    );
    let opaque = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            return false;
        }
        sprite.pixels[(y as u32 * width + x as u32) as usize] >> 24 >= 26
    };
    let alpha_at = |x: i32, y: i32| sprite.pixels[(y as u32 * width + x as u32) as usize] >> 24;
    // 沿墙内法线寻找最近的实心 texel 取色；细笔画找不到全不透明时取最实的一个
    let solid_uv = |x: i32, y: i32, dx: i32, dy: i32| -> [f32; 2] {
        let limit = (width.max(height) as i32 / 8).clamp(4, 32);
        let (mut sx, mut sy) = (x, y);
        let mut best = alpha_at(x, y);
        for step in 1..=limit {
            let (nx, ny) = (x + dx * step, y + dy * step);
            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                break;
            }
            let alpha = alpha_at(nx, ny);
            if alpha > best {
                best = alpha;
                (sx, sy) = (nx, ny);
            }
            if alpha == 255 {
                break;
            }
        }
        [(sx as f32 + 0.5) / wf, (sy as f32 + 0.5) / hf]
    };
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            if !opaque(x, y) {
                continue;
            }
            let left = x as f32 / wf;
            let right = (x as f32 + 1.0) / wf;
            let top = 1.0 - y as f32 / hf;
            let bottom = 1.0 - (y as f32 + 1.0) / hf;
            let u0 = (x as f32 + 0.1) / wf;
            let u1 = (x as f32 + 0.9) / wf;
            // 水平面沿贴图纵深，竖直面反向
            let (v_a, v_b) = ((y as f32 + 0.1) / hf, (y as f32 + 0.9) / hf);
            if !opaque(x, y - 1) {
                let uvs = if icon {
                    [solid_uv(x, y, 0, 1); 4]
                } else {
                    [[u0, v_a], [u0, v_b], [u1, v_b], [u1, v_a]]
                };
                push(
                    [
                        [left, top, z0],
                        [left, top, z1],
                        [right, top, z1],
                        [right, top, z0],
                    ],
                    uvs,
                    [0.0, 1.0, 0.0],
                    true,
                );
            }
            if !opaque(x, y + 1) {
                let uvs = if icon {
                    [solid_uv(x, y, 0, -1); 4]
                } else {
                    [[u0, v_a], [u0, v_b], [u1, v_b], [u1, v_a]]
                };
                push(
                    [
                        [left, bottom, z1],
                        [left, bottom, z0],
                        [right, bottom, z0],
                        [right, bottom, z1],
                    ],
                    uvs,
                    [0.0, -1.0, 0.0],
                    true,
                );
            }
            if !opaque(x - 1, y) {
                let uvs = if icon {
                    [solid_uv(x, y, 1, 0); 4]
                } else {
                    [[u0, v_b], [u0, v_a], [u1, v_a], [u1, v_b]]
                };
                push(
                    [
                        [left, top, z1],
                        [left, bottom, z1],
                        [left, bottom, z0],
                        [left, top, z0],
                    ],
                    uvs,
                    [1.0, 0.0, 0.0],
                    true,
                );
            }
            if !opaque(x + 1, y) {
                let uvs = if icon {
                    [solid_uv(x, y, -1, 0); 4]
                } else {
                    [[u0, v_b], [u0, v_a], [u1, v_a], [u1, v_b]]
                };
                push(
                    [
                        [right, top, z0],
                        [right, bottom, z0],
                        [right, bottom, z1],
                        [right, top, z1],
                    ],
                    uvs,
                    [-1.0, 0.0, 0.0],
                    true,
                );
            }
        }
    }
    quads
}

fn bake_elements(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    for element in &model.elements {
        let rotation = element.rotation.as_ref().map(element_rotation_matrix);
        for face in &element.faces {
            let Some(texture_name) = resolve_texture(model, &face.texture) else {
                continue;
            };
            let Some(sprite) = load_texture(&texture_name) else {
                continue;
            };
            let mut vertices = face_vertices(face.face, element.from, element.to);
            let mut normal = face.face.normal();
            if let Some(matrix) = &rotation {
                for vertex in &mut vertices {
                    *vertex = transform_point(matrix, *vertex);
                }
                normal = normal_of(matrix, normal);
            }
            if let Some(override_dir) = element.shade_override {
                normal = override_dir;
            }
            let uv = face
                .uv
                .unwrap_or_else(|| default_uv(face.face, element.from, element.to));
            let shift = (face.rotation as usize / 90) % 4;
            let mut uvs = [[0.0f32; 2]; 4];
            for index in 0..4 {
                let rotated = (index + shift) % 4;
                let u = if rotated == 0 || rotated == 1 {
                    uv[0]
                } else {
                    uv[2]
                };
                let v = if rotated == 0 || rotated == 3 {
                    uv[1]
                } else {
                    uv[3]
                };
                uvs[index] = [u / 16.0, v / 16.0];
            }
            let translucent = sprite_translucent(&sprite);
            quads.push(Quad {
                positions: vertices,
                uvs,
                normal,
                texture: sprite,
                tint: tint_of(tints, face.tint),
                solid: !translucent,
                order: 0,
                cull: true,
                wall: false,
            });
        }
    }
    quads
}

fn element_rotation_matrix(rotation: &(ElementRotation, [f32; 3], bool)) -> Mat4 {
    let (value, origin, rescale) = rotation;
    let mut r = match value {
        ElementRotation::Axis { axis, angle } => axis_rotation(*axis, *angle),
        ElementRotation::Euler { x, y, z } => {
            let rz = rotation_xyz(0.0, 0.0, *z);
            let ry = rotation_xyz(0.0, *y, 0.0);
            let rx = rotation_xyz(*x, 0.0, 0.0);
            mul(&mul(&rz, &ry), &rx)
        }
    };
    if *rescale {
        let mut factors = [1.0f32; 3];
        for (axis_index, unit) in [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            .iter()
            .enumerate()
        {
            let transformed = [
                r[0][0] * unit[0] + r[0][1] * unit[1] + r[0][2] * unit[2],
                r[1][0] * unit[0] + r[1][1] * unit[1] + r[1][2] * unit[2],
                r[2][0] * unit[0] + r[2][1] * unit[1] + r[2][2] * unit[2],
            ];
            let max = transformed[0]
                .abs()
                .max(transformed[1].abs())
                .max(transformed[2].abs())
                .max(1e-6);
            factors[axis_index] = 1.0 / max;
        }
        for row in 0..3 {
            for column in 0..3 {
                r[row][column] *= factors[column];
            }
        }
    }
    let back = translation(origin[0], origin[1], origin[2]);
    let forth = translation(-origin[0], -origin[1], -origin[2]);
    mul(&mul(&back, &r), &forth)
}

fn face_vertices(face: Face, from: [f32; 3], to: [f32; 3]) -> [[f32; 3]; 4] {
    let [x1, y1, z1] = from;
    let [x2, y2, z2] = to;
    match face {
        Face::Down => [[x1, y1, z2], [x1, y1, z1], [x2, y1, z1], [x2, y1, z2]],
        Face::Up => [[x1, y2, z1], [x1, y2, z2], [x2, y2, z2], [x2, y2, z1]],
        Face::North => [[x2, y2, z1], [x2, y1, z1], [x1, y1, z1], [x1, y2, z1]],
        Face::South => [[x1, y2, z2], [x1, y1, z2], [x2, y1, z2], [x2, y2, z2]],
        Face::West => [[x1, y2, z1], [x1, y1, z1], [x1, y1, z2], [x1, y2, z2]],
        Face::East => [[x2, y2, z2], [x2, y1, z2], [x2, y1, z1], [x2, y2, z1]],
    }
}

fn default_uv(face: Face, from: [f32; 3], to: [f32; 3]) -> [f32; 4] {
    let [x1, y1, z1] = [from[0] * 16.0, from[1] * 16.0, from[2] * 16.0];
    let [x2, y2, z2] = [to[0] * 16.0, to[1] * 16.0, to[2] * 16.0];
    match face {
        Face::Down => [x1, 16.0 - z2, x2, 16.0 - z1],
        Face::Up => [x1, z1, x2, z2],
        Face::North => [16.0 - x2, 16.0 - y2, 16.0 - x1, 16.0 - y1],
        Face::South => [x1, 16.0 - y2, x2, 16.0 - y1],
        Face::West => [z1, 16.0 - y2, z2, 16.0 - y1],
        Face::East => [16.0 - z2, 16.0 - y2, 16.0 - z1, 16.0 - y1],
    }
}

pub(crate) fn sprite_translucent(sprite: &Sprite) -> bool {
    // 半透明判定：物品纹理基本是二值 alpha，只有玻璃等少量纹理存在中间 alpha。
    sprite.pixels.iter().any(|pixel| {
        let alpha = pixel >> 24;
        alpha > 0 && alpha < 255
    })
}
