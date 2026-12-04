//! 生存物品栏页的玩家预览：完全按 26.3 原版 `InventoryScreen`
//! `extractEntityInInventoryFollowsMouse` + `GuiEntityRenderer` / `AvatarRenderer`
//! 的矩阵链实现（模型几何来自 `HumanoidModel` / `PlayerModel` 的硬编码定义）。

use std::cell::RefCell;
use std::rc::Rc;

use crate::hud::sprite::{self, Sprite};

const SKIN: &str = "entity/player/slim/alex";
/// 与 `PlayerModel.createMesh` / `HumanoidModel.createMesh` 一致（模型像素，1/16 格）。
const MODEL_SCALE: f32 = 0.9375;
const PIP_SCALE_PER_BLOCK: f32 = 20.0;
const EYE_TRANSLATION_Y: f32 = 1.8 * 0.5 + 0.0625;

thread_local! {
    static PREVIEW: RefCell<Option<(u32, [i32; 4], Rc<Sprite>)>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

#[derive(Clone, Copy)]
struct Mat3 {
    m: [f32; 9],
}

impl Mat3 {
    const fn identity() -> Mat3 {
        Mat3 { m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }
    }

    fn mul(self, other: Mat3) -> Mat3 {
        let a = self.m;
        let b = other.m;
        let mut m = [0.0f32; 9];
        for row in 0..3 {
            for column in 0..3 {
                m[row * 3 + column] = a[row * 3] * b[column]
                    + a[row * 3 + 1] * b[3 + column]
                    + a[row * 3 + 2] * b[6 + column];
            }
        }
        Mat3 { m }
    }

    fn apply(self, point: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0] * point.x + self.m[1] * point.y + self.m[2] * point.z,
            self.m[3] * point.x + self.m[4] * point.y + self.m[5] * point.z,
            self.m[6] * point.x + self.m[7] * point.y + self.m[8] * point.z,
        )
    }

    fn rotate_x(degrees: f32) -> Mat3 {
        let (s, c) = degrees.to_radians().sin_cos();
        Mat3 { m: [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c] }
    }

    fn rotate_y(degrees: f32) -> Mat3 {
        let (s, c) = degrees.to_radians().sin_cos();
        Mat3 { m: [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c] }
    }

    fn rotate_z(degrees: f32) -> Mat3 {
        let (s, c) = degrees.to_radians().sin_cos();
        Mat3 { m: [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0] }
    }

    fn scale(value: f32) -> Mat3 {
        Mat3 { m: [value, 0.0, 0.0, 0.0, value, 0.0, 0.0, 0.0, value] }
    }

    fn flip_xy() -> Mat3 {
        Mat3 { m: [-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0] }
    }
}

struct Quad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    shade: f32,
}


struct Cube {
    min: Vec3,
    size: Vec3,
    uv: (f32, f32),
    inflate: f32,
    mirror: bool,
}

struct Part {
    pivot: Vec3,
    rotation: Mat3,
    parent: Option<usize>,
    cubes: Vec<Cube>,
}

impl Cube {
    fn new(min: Vec3, size: Vec3, uv: (f32, f32), inflate: f32, mirror: bool) -> Cube {
        Cube { min, size, uv, inflate, mirror }
    }


}

pub fn preview(unit: u32, mouse_gui: (f32, f32)) -> Option<Rc<Sprite>> {
    // 原版 InventoryScreen.extractEntityInInventoryFollowsMouse
    let center = (89.0f32, 55.5f32);
    let x_angle = ((center.0 - mouse_gui.0) / 40.0).atan(); // radians
    let y_angle = ((center.1 - mouse_gui.1) / 40.0).atan();
    let body_rot = 180.0 + x_angle * 20.0; // 原版把弧度数值直接当角度使用
    let head_y_rot = x_angle * 20.0;
    let head_x_rot = -y_angle * 20.0;
    let key = [
        (center.0 - mouse_gui.0).round() as i32,
        (center.1 - mouse_gui.1).round() as i32,
        (body_rot * 2.0).round() as i32,
        0,
    ];
    if let Some((cached_unit, cached_key, cached)) = PREVIEW.with(|cell| cell.borrow().clone()) {
        if cached_unit == unit && cached_key == key {
            return Some(cached);
        }
    }
    let skin = sprite::load(&format!("{SKIN}.png"))?;

    let width = 32 * unit;
    let height = 43 * unit;
    let center_x = width as f32 * 0.5;
    let center_y = height as f32 * 0.5;
    let scale = unit as f32 * PIP_SCALE_PER_BLOCK;
    let mut pixels = vec![0u32; (width * height) as usize];
    let mut depth = vec![f32::NEG_INFINITY; (width * height) as usize];

    let mut quads: Vec<Quad> = Vec::new();
    // 渲染器根变换（块坐标）：T(0, bboxH/2+0.0625) · Rz(π)·Rx(yAngle*20)
    //   · Ry(-xAngle*20) · F · S(0.9375) · T(0,-1.501)
    let outer = Mat3::rotate_z(180.0).mul(Mat3::rotate_x(y_angle * 20.0));
    let root = outer
        .mul(Mat3::rotate_y(-x_angle * 20.0))
        .mul(Mat3::flip_xy())
        .mul(Mat3::scale(MODEL_SCALE));

    let mut parts = build_parts(head_y_rot, head_x_rot);
    let matrices: Vec<(Mat3, Vec3)> = (0..parts.len()).map(|index| part_transform(&parts, index)).collect();
    for (part, matrix) in parts.iter_mut().zip(matrices.iter()) {
        for cube in part.cubes.drain(..) {
            for face in cube_faces(&cube) {
                let mut positions = [[0.0f32; 3]; 4];
                for index in 0..4 {
                    let local = Vec3::new(face.positions[index].x / 16.0, face.positions[index].y / 16.0, face.positions[index].z / 16.0);
                    let world = matrix.0.apply(local).add(matrix.1);
                    let world = Vec3::new(world.x, world.y - 1.501, world.z);
                    let ready = root.apply(world);
                    let x = center_x + scale * ready.x;
                    let y = center_y + scale * (ready.y + EYE_TRANSLATION_Y);
                    let z = -ready.z;
                    positions[index] = [x, y, z];
                }
                // entity.vsh：minecraft_mix_light，ENTITY_IN_UI 的两盏方向光（light.glsl）。
                let normal = root.apply(face.normal);
                let view_normal = Vec3::new(normal.x, normal.y, -normal.z);
                let light0 = Vec3::new(0.2, -1.0, 1.0);
                let light1 = Vec3::new(-0.2, -1.0, 0.0);
                let len0 = (light0.x * light0.x + light0.y * light0.y + light0.z * light0.z).sqrt();
                let len1 = (light1.x * light1.x + light1.y * light1.y + light1.z * light1.z).sqrt();
                let d0 = (view_normal.x * light0.x + view_normal.y * light0.y + view_normal.z * light0.z) / len0;
                let d1 = (view_normal.x * light1.x + view_normal.y * light1.y + view_normal.z * light1.z) / len1;
                let shade = ((d0.max(0.0) + d1.max(0.0)) * 0.6 + 0.4).min(1.0);
                quads.push(Quad { positions, uvs: face.uvs, shade });
            }
        }
    }
    // 原版由 GPU 光栅化 + 深度缓冲做面遮挡，这里只保留同等的深度测试。
    for quad in &quads {
        rasterize(quad, &skin, &mut pixels, &mut depth, width, height);
    }

    let sprite = Rc::new(Sprite { width, height, pixels });
    PREVIEW.with(|cell| *cell.borrow_mut() = Some((unit, key, sprite.clone())));
    Some(sprite)
}

fn build_parts(head_y_rot: f32, head_x_rot: f32) -> Vec<Part> {
    // 索引：0 head, 1 hat, 2 body, 3 jacket, 4 right_arm, 5 right_sleeve,
    //       6 left_arm, 7 left_sleeve, 8 right_leg, 9 right_pants, 10 left_leg, 11 left_pants
    let head_rotation = Mat3::rotate_y(head_y_rot).mul(Mat3::rotate_x(head_x_rot));
    let leg_right = Mat3::rotate_z(0.005).mul(Mat3::rotate_y(0.005));
    let leg_left = Mat3::rotate_z(-0.005).mul(Mat3::rotate_y(-0.005));
    vec![
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: head_rotation,
            parent: None,
            cubes: vec![Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), 0.0, false)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: Some(0),
            cubes: vec![Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (32.0, 0.0), 0.5, false)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: None,
            cubes: vec![Cube::new(Vec3::new(-4.0, 0.0, -2.0), Vec3::new(8.0, 12.0, 4.0), (16.0, 16.0), 0.0, false)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: Some(2),
            cubes: vec![Cube::new(Vec3::new(-4.0, 0.0, -2.0), Vec3::new(8.0, 12.0, 4.0), (16.0, 32.0), 0.25, false)],
        },
        // 右臂（slim：3 宽）
        Part {
            pivot: Vec3::new(-5.0, 2.0, 0.0),
            rotation: Mat3::identity(),
            parent: None,
            cubes: vec![Cube::new(Vec3::new(-2.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (40.0, 16.0), 0.0, false)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: Some(4),
            cubes: vec![Cube::new(Vec3::new(-2.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (40.0, 32.0), 0.25, false)],
        },
        // 左臂（slim：3 宽，mirror）
        Part {
            pivot: Vec3::new(5.0, 2.0, 0.0),
            rotation: Mat3::identity(),
            parent: None,
            cubes: vec![Cube::new(Vec3::new(-1.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (32.0, 48.0), 0.0, true)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: Some(6),
            cubes: vec![Cube::new(Vec3::new(-1.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (48.0, 48.0), 0.25, false)],
        },
        // 右腿
        Part {
            pivot: Vec3::new(-1.9, 12.0, 0.0),
            rotation: leg_right,
            parent: None,
            cubes: vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 16.0), 0.0, false)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: Some(8),
            cubes: vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 32.0), 0.25, false)],
        },
        // 左腿（mirror）
        Part {
            pivot: Vec3::new(1.9, 12.0, 0.0),
            rotation: leg_left,
            parent: None,
            cubes: vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 16.0), 0.0, true)],
        },
        Part {
            pivot: Vec3::new(0.0, 0.0, 0.0),
            rotation: Mat3::identity(),
            parent: Some(10),
            cubes: vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 48.0), 0.25, false)],
        },
    ]
}

/// 返回 (旋转, 平移)：把模型像素坐标变换到“实体渲染器坐标系（块）”。
fn part_transform(parts: &[Part], index: usize) -> (Mat3, Vec3) {
    let part = &parts[index];
    let pivot = Vec3::new(part.pivot.x / 16.0, part.pivot.y / 16.0, part.pivot.z / 16.0);
    let (mut rotation, mut translation) = match part.parent {
        Some(parent) => part_transform(parts, parent),
        None => (Mat3::identity(), Vec3::new(0.0, 0.0, 0.0)),
    };
    // parent · T(pivot) · R
    translation = rotation.apply(pivot).add(translation);
    rotation = rotation.mul(part.rotation);
    (rotation, translation)
}

struct FaceGeom {
    positions: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    normal: Vec3,
}

fn cube_faces(cube: &Cube) -> Vec<FaceGeom> {
    // 完全按 26.3 ModelPart.Cube / Polygon 的顶点与 UV 排布。
    let grow = cube.inflate;
    let mut min = Vec3::new(cube.min.x - grow, cube.min.y - grow, cube.min.z - grow);
    let mut max = Vec3::new(
        cube.min.x + cube.size.x + grow,
        cube.min.y + cube.size.y + grow,
        cube.min.z + cube.size.z + grow,
    );
    if cube.mirror {
        std::mem::swap(&mut min.x, &mut max.x);
    }
    let (x0, y0, z0) = (min.x, min.y, min.z);
    let (x1, y1, z1) = (max.x, max.y, max.z);
    let t0 = Vec3::new(x0, y0, z0);
    let t1 = Vec3::new(x1, y0, z0);
    let t2 = Vec3::new(x1, y1, z0);
    let t3 = Vec3::new(x0, y1, z0);
    let l0 = Vec3::new(x0, y0, z1);
    let l1 = Vec3::new(x1, y0, z1);
    let l2 = Vec3::new(x1, y1, z1);
    let l3 = Vec3::new(x0, y1, z1);
    let (u, v) = cube.uv;
    let (w, h, d) = (cube.size.x, cube.size.y, cube.size.z);
    let u0 = u;
    let u1 = u + d;
    let u2 = u + d + w;
    let u22 = u + d + w + w;
    let u3 = u + d + w + d;
    let u4 = u + d + w + d + w;
    let v0 = v;
    let v1 = v + d;
    let v2 = v + d + h;
    let mut faces = Vec::new();
    let mut push = |vertices: [Vec3; 4], ua: f32, va: f32, ub: f32, vb: f32, normal: Vec3, mirror: bool| {
        let mut positions = vertices;
        let mut uvs = [[ub / 64.0, va / 64.0], [ua / 64.0, va / 64.0], [ua / 64.0, vb / 64.0], [ub / 64.0, vb / 64.0]];
        if mirror {
            positions.swap(0, 3);
            positions.swap(1, 2);
            uvs.swap(0, 3);
            uvs.swap(1, 2);
        }
        faces.push(FaceGeom { positions, uvs, normal });
    };
    push([l1, l0, t0, t1], u1, v0, u2, v1, Vec3::new(0.0, -1.0, 0.0), cube.mirror);
    push([t2, t3, l3, l2], u2, v1, u22, v0, Vec3::new(0.0, 1.0, 0.0), cube.mirror);
    push([t0, l0, l3, t3], u0, v1, u1, v2, Vec3::new(-1.0, 0.0, 0.0), cube.mirror);
    push([t1, t0, t3, t2], u1, v1, u2, v2, Vec3::new(0.0, 0.0, -1.0), cube.mirror);
    push([l1, t1, t2, l2], u2, v1, u3, v2, Vec3::new(1.0, 0.0, 0.0), cube.mirror);
    push([l0, l1, l2, l3], u3, v1, u4, v2, Vec3::new(0.0, 0.0, 1.0), cube.mirror);
    faces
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
                let shade = quad.shade;
                let sr = ((texel >> 16 & 0xff) as f32 * shade) as u32;
                let sg = ((texel >> 8 & 0xff) as f32 * shade) as u32;
                let sb = ((texel & 0xff) as f32 * shade) as u32;
                let src = (alpha << 24) | (sr * alpha / 255) << 16 | (sg * alpha / 255) << 8 | (sb * alpha / 255);
                if alpha >= 255 {
                    pixels[index] = src;
                } else {
                    // PlayerModel 使用 entityTranslucent：预乘 alpha 的 source-over 混合。
                    let dst = pixels[index];
                    let inv = 255 - alpha;
                    let da = dst >> 24;
                    let dr = (dst >> 16 & 0xff) * inv / 255;
                    let dg = (dst >> 8 & 0xff) * inv / 255;
                    let db = (dst & 0xff) * inv / 255;
                    let out_a = alpha + da * inv / 255;
                    pixels[index] = (out_a << 24)
                        | ((sr * alpha / 255 + dr).min(255) << 16)
                        | ((sg * alpha / 255 + dg).min(255) << 8)
                        | ((sb * alpha / 255 + db).min(255));
                }
                depth[index] = z;
            }
        }
    }
}









