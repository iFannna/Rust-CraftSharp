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
        let translucent = sprite_translucent(&sprite);
        let tint = tint_of(tints, layer as i32);
        // 正面（SOUTH）
        quads.push(Quad {
            positions: [
                [0.0, 1.0, 0.53125],
                [0.0, 0.0, 0.53125],
                [1.0, 0.0, 0.53125],
                [1.0, 1.0, 0.53125],
            ],
            uvs: [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            normal: [0.0, 0.0, 1.0],
            texture: sprite.clone(),
            tint,
            solid: !translucent,
            order: 0,
            cull: true,
        });
        // 背面（NORTH）
        quads.push(Quad {
            positions: [
                [1.0, 1.0, 0.46875],
                [1.0, 0.0, 0.46875],
                [0.0, 0.0, 0.46875],
                [0.0, 1.0, 0.46875],
            ],
            uvs: [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
            normal: [0.0, 0.0, -1.0],
            texture: sprite,
            tint,
            solid: !translucent,
            order: 0,
            cull: true,
        });
    }
    quads
}

pub(super) fn generated_side_quads(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    let (z0, z1) = (7.5 / 16.0, 8.5 / 16.0);
    for layer in 0..8 {
        let key = format!("layer{layer}");
        let Some(texture) = model.textures.get(&key) else {
            break;
        };
        let Some(sprite) = load_texture(strip_ns(texture)) else {
            continue;
        };
        let translucent = sprite_translucent(&sprite);
        let tint = tint_of(tints, layer as i32);
        let (width, height) = (sprite.width, sprite.height);
        if width == 0 || height == 0 {
            continue;
        }
        let opaque = |x: i32, y: i32| -> bool {
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                return false;
            }
            sprite.pixels[(y as u32 * width + x as u32) as usize] >> 24 >= 26
        };
        let (wf, hf) = (width as f32, height as f32);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if !opaque(x, y) {
                    continue;
                }
                let px0 = x as f32 / wf;
                let px1 = (x as f32 + 1.0) / wf;
                let py_top = 1.0 - y as f32 / hf;
                let py_bot = 1.0 - (y as f32 + 1.0) / hf;
                let u0 = (x as f32 + 0.1) / wf;
                let u1 = (x as f32 + 0.9) / wf;
                let v0h = (y as f32 + 0.1) / hf;
                let v1h = (y as f32 + 0.9) / hf;
                let v0v = (y as f32 + 0.9) / hf;
                let v1v = (y as f32 + 0.1) / hf;
                let mut push = |positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], normal: [f32; 3]| {
                    quads.push(Quad {
                        positions,
                        uvs,
                        normal,
                        texture: sprite.clone(),
                        tint,
                        solid: !translucent,
                        order: 0,
                        cull: false,
                    });
                };
                if !opaque(x, y - 1) {
                    push(
                        [
                            [px0, py_top, z0],
                            [px1, py_top, z0],
                            [px1, py_top, z1],
                            [px0, py_top, z1],
                        ],
                        [[u0, v0h], [u1, v0h], [u1, v1h], [u0, v1h]],
                        [0.0, 1.0, 0.0],
                    );
                }
                if !opaque(x, y + 1) {
                    push(
                        [
                            [px0, py_bot, z0],
                            [px1, py_bot, z0],
                            [px1, py_bot, z1],
                            [px0, py_bot, z1],
                        ],
                        [[u0, v0h], [u1, v0h], [u1, v1h], [u0, v1h]],
                        [0.0, -1.0, 0.0],
                    );
                }
                if !opaque(x - 1, y) {
                    push(
                        [
                            [px0, py_bot, z0],
                            [px0, py_bot, z1],
                            [px0, py_top, z1],
                            [px0, py_top, z0],
                        ],
                        [[u0, v0v], [u1, v0v], [u1, v1v], [u0, v1v]],
                        [-1.0, 0.0, 0.0],
                    );
                }
                if !opaque(x + 1, y) {
                    push(
                        [
                            [px1, py_bot, z0],
                            [px1, py_bot, z1],
                            [px1, py_top, z1],
                            [px1, py_top, z0],
                        ],
                        [[u0, v0v], [u1, v0v], [u1, v1v], [u0, v1v]],
                        [1.0, 0.0, 0.0],
                    );
                }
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
