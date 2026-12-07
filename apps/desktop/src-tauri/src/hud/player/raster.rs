//! 几何体与软件光栅化

use std::rc::Rc;

use crate::hud::geom::{Mat3, Vec3};
use super::parts::part_transform;
use super::Frame;
use crate::hud::sprite::Sprite;

pub(crate) struct Quad {
    pub(crate) positions: [[f32; 3]; 4],
    pub(crate) uvs: [[f32; 2]; 4],
    pub(crate) shade: f32,
    pub(crate) tint: u32,
    pub(crate) texture: Rc<Sprite>,
    pub(crate) translucent: bool,
    pub(crate) cull: bool,
    /// 像素与三角形相交即覆盖；用于文件图标的亚像素挤出侧壁
    pub(crate) conservative: bool,
}

pub(crate) struct Cube {
    pub(crate) min: Vec3,
    pub(crate) size: Vec3,
    pub(crate) uv: (f32, f32),
    pub(crate) inflate: f32,
    pub(crate) mirror: bool,
    /// 可见面掩码（按 `cube_faces` 的 push 顺序：bit0 down、1 up、2 west、3 north、4 east、5 south；默认 0x3F）
    pub(crate) visible: u8,
}

impl Cube {
    pub(crate) const fn new(min: Vec3, size: Vec3, uv: (f32, f32), inflate: f32, mirror: bool) -> Cube {
        Cube { min, size, uv, inflate, mirror, visible: 0x3F }
    }

    pub(crate) const fn only(mut self, faces: u8) -> Cube {
        self.visible = faces;
        self
    }
}

pub(crate) struct Part {
    pub(crate) pivot: Vec3,
    pub(crate) rotation: Mat3,
    pub(crate) parent: Option<usize>,
    pub(crate) cubes: Vec<Cube>,
    /// `ModelPart` 的缩放（26.3 `PartPose` 支持每部件缩放，如龙首 0.75）
    pub(crate) scale: f32,
}

impl Part {
    pub(crate) const fn new(pivot: Vec3, rotation: Mat3, parent: Option<usize>, cubes: Vec<Cube>) -> Part {
        Part { pivot, rotation, parent, cubes, scale: 1.0 }
    }
}

/// 渲染一个由 `Part` 组成的图层
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_layer(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    parts: &[Part],
    texture: &Rc<Sprite>,
    tex_size: (f32, f32),
    tint: u32,
    translucent: bool,
    extra_scale: f32,
    extra_offset: Vec3,
) {
    let matrices: Vec<(Mat3, Vec3, f32)> = (0..parts.len()).map(|index| part_transform(parts, index)).collect();
    for (part, (rotation, translation, scale)) in parts.iter().zip(matrices.iter()) {
        for cube in &part.cubes {
            for face in cube_faces(cube, tex_size) {
                let mut positions = [[0.0f32; 3]; 4];
                for index in 0..4 {
                    let local = Vec3::new(
                        face.positions[index].x / 16.0,
                        face.positions[index].y / 16.0,
                        face.positions[index].z / 16.0,
                    );
                    let world = rotation.apply(local.scale(*scale)).add(*translation);
                    let world = world.scale(extra_scale).add(extra_offset);
                    positions[index] = frame.project(world);
                }
                let normal = rotation.apply(face.normal);
                quads.push(Quad {
                    positions,
                    uvs: face.uvs,
                    shade: frame.shade(normal),
                    tint,
                    texture: texture.clone(),
                    translucent,
                    cull: false,
                    conservative: false,
                });
            }
        }
    }
}

/// 一帧的骨骼姿势（对应原版 `HumanoidModel.setupAnim` 的站立/持物/挥臂/待机状态）。
pub(crate) struct FaceGeom {
    pub(crate) positions: [Vec3; 4],
    pub(crate) uvs: [[f32; 2]; 4],
    pub(crate) normal: Vec3,
}

pub(crate) fn cube_faces(cube: &Cube, tex_size: (f32, f32)) -> Vec<FaceGeom> {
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
    let (tw, th) = tex_size;
    let mut faces = Vec::new();
    let mut push = |vertices: [Vec3; 4], ua: f32, va: f32, ub: f32, vb: f32, normal: Vec3, mirror: bool| {
        let normal = if mirror && normal.x != 0.0 { Vec3::new(-normal.x, normal.y, normal.z) } else { normal };
        let mut positions = vertices;
        let mut uvs = [[ub / tw, va / th], [ua / tw, va / th], [ua / tw, vb / th], [ub / tw, vb / th]];
        if mirror {
            positions.swap(0, 3);
            positions.swap(1, 2);
            uvs.swap(0, 3);
            uvs.swap(1, 2);
        }
        faces.push(FaceGeom { positions, uvs, normal });
    };
    if cube.visible & 1 != 0 {
        push([l1, l0, t0, t1], u1, v0, u2, v1, Vec3::new(0.0, -1.0, 0.0), cube.mirror);
    }
    if cube.visible & 2 != 0 {
        push([t2, t3, l3, l2], u2, v1, u22, v0, Vec3::new(0.0, 1.0, 0.0), cube.mirror);
    }
    if cube.visible & 4 != 0 {
        push([t0, l0, l3, t3], u0, v1, u1, v2, Vec3::new(-1.0, 0.0, 0.0), cube.mirror);
    }
    if cube.visible & 8 != 0 {
        push([t1, t0, t3, t2], u1, v1, u2, v2, Vec3::new(0.0, 0.0, -1.0), cube.mirror);
    }
    if cube.visible & 16 != 0 {
        push([l1, t1, t2, l2], u2, v1, u3, v2, Vec3::new(1.0, 0.0, 0.0), cube.mirror);
    }
    if cube.visible & 32 != 0 {
        push([l0, l1, l2, l3], u3, v1, u4, v2, Vec3::new(0.0, 0.0, 1.0), cube.mirror);
    }
    faces
}

pub(crate) fn edge(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

pub(crate) fn rasterize(quad: &Quad, pixels: &mut [u32], depth: &mut [f32], width: u32, height: u32) {
    let tint = quad.tint;
    let shade = quad.shade;
    let tr = (tint >> 16 & 0xff) as f32 / 255.0;
    let tg = (tint >> 8 & 0xff) as f32 / 255.0;
    let tb = (tint & 0xff) as f32 / 255.0;
    let tex_w = quad.texture.width as f32;
    let tex_h = quad.texture.height as f32;
    let tex_w_max = quad.texture.width as i32 - 1;
    let tex_h_max = quad.texture.height as i32 - 1;
    let translucent = quad.translucent;
    for triangle in [[0usize, 1, 2], [0, 2, 3]] {
        let a = quad.positions[triangle[0]];
        let b = quad.positions[triangle[1]];
        let c = quad.positions[triangle[2]];
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            continue;
        }
        if quad.cull && area > 0.0 {
            continue;
        }
        let inv = 1.0 / area;
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as u32;
        let max_x = ((a[0].max(b[0]).max(c[0]).ceil() as i32).max(0) as u32).min(width);
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as u32;
        let max_y = ((a[1].max(b[1]).max(c[1]).ceil() as i32).max(0) as u32).min(height);
        if min_x >= max_x || min_y >= max_y {
            continue;
        }
        // 边函数在像素中心处的值与增量（避免逐像素除法与重复点积）。
        let [u0, v0] = quad.uvs[triangle[0]];
        let [u1, v1] = quad.uvs[triangle[1]];
        let [u2, v2] = quad.uvs[triangle[2]];
        let (z0, z1, z2) = (a[2], b[2], c[2]);
        let step = |p: [f32; 3], q: [f32; 3]| (-(q[1] - p[1]) * inv, (q[0] - p[0]) * inv);
        let (d0x, d0y) = step(b, c);
        let (d1x, d1y) = step(c, a);
        let (d2x, d2y) = step(a, b);
        // 保守覆盖：像素正方形与三角形相交即写入，容许亚像素宽度的侧壁
        let (s0, s1, s2) = if quad.conservative {
            (
                0.5 * (d0x.abs() + d0y.abs()),
                0.5 * (d1x.abs() + d1y.abs()),
                0.5 * (d2x.abs() + d2y.abs()),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        let start_x = min_x as f32 + 0.5;
        let start_y = min_y as f32 + 0.5;
        let base0 = edge(b, c, [start_x, start_y, 0.0]) * inv;
        let base1 = edge(c, a, [start_x, start_y, 0.0]) * inv;
        let base2 = edge(a, b, [start_x, start_y, 0.0]) * inv;
        let mut row0 = base0;
        let mut row1 = base1;
        let mut row2 = base2;
        for y in min_y..max_y {
            let mut w0 = row0;
            let mut w1 = row1;
            let mut w2 = row2;
            let mut u = w0 * u0 + w1 * u1 + w2 * u2;
            let mut v = w0 * v0 + w1 * v1 + w2 * v2;
            let mut z = w0 * z0 + w1 * z1 + w2 * z2;
            let du = d0x * u0 + d1x * u1 + d2x * u2;
            let dv = d0x * v0 + d1x * v1 + d2x * v2;
            let dz = d0x * z0 + d1x * z1 + d2x * z2;
            let mut index = (y * width + min_x) as usize;
            for _x in min_x..max_x {
                if w0 + s0 >= -1e-4 && w1 + s1 >= -1e-4 && w2 + s2 >= -1e-4 && z >= depth[index] {
                    let tex_x = ((u * tex_w) as i32).clamp(0, tex_w_max) as u32;
                    let tex_y = ((v * tex_h) as i32).clamp(0, tex_h_max) as u32;
                    let texel = quad.texture.pixels[(tex_y * quad.texture.width + tex_x) as usize];
                    let alpha = texel >> 24;
                    if alpha >= 26 {
                        let sr = ((texel >> 16 & 0xff) as f32 * tr * shade) as u32;
                        let sg = ((texel >> 8 & 0xff) as f32 * tg * shade) as u32;
                        let sb = ((texel & 0xff) as f32 * tb * shade) as u32;
                        let src = (alpha << 24) | (sr * alpha / 255) << 16 | (sg * alpha / 255) << 8 | (sb * alpha / 255);
                        if !translucent || alpha >= 255 {
                            pixels[index] = src;
                        } else {
                            // entityTranslucent / 半透明物品：预乘 alpha 的 source-over 混合。
                            let dst = pixels[index];
                            let inv_a = 255 - alpha;
                            let da = dst >> 24;
                            let dr = (dst >> 16 & 0xff) * inv_a / 255;
                            let dg = (dst >> 8 & 0xff) * inv_a / 255;
                            let db = (dst & 0xff) * inv_a / 255;
                            let out_a = alpha + da * inv_a / 255;
                            pixels[index] = (out_a << 24)
                                | ((sr * alpha / 255 + dr).min(255) << 16)
                                | ((sg * alpha / 255 + dg).min(255) << 8)
                                | ((sb * alpha / 255 + db).min(255));
                        }
                        depth[index] = z;
                    }
                }
                w0 += d0x;
                w1 += d1x;
                w2 += d2x;
                u += du;
                v += dv;
                z += dz;
                index += 1;
            }
            row0 += d0y;
            row1 += d1y;
            row2 += d2y;
        }
    }
}

