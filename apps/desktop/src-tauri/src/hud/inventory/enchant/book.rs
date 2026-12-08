//! 附魔台悬浮书：`BookModel` 的软件光栅化，以及 `EnchantmentScreen.tickBook` 的开合与翻页

use std::rc::Rc;

use crate::hud::geom::{Mat3, Vec3};
use crate::hud::player::raster::{cube_faces, rasterize, Cube, Quad};
use crate::hud::random::JavaRandom;
use crate::hud::sprite::{self, Sprite};
use crate::slots::SlotItem;

const TEXTURE: &str = "entity/enchantment/enchanting_table_book.png";
const TEX: (f32, f32) = (64.0, 32.0);
/// `EnchantmentScreen.extractBook` 的绘制矩形与模型缩放
pub const LEFT: f32 = 14.0;
pub const TOP: f32 = 14.0;
pub const WIDTH: f32 = 38.0;
pub const HEIGHT: f32 = 31.0;
const SCALE: f32 = 40.0;
const TRANSLATE_Y: f32 = 17.0;
const TICK_MS: u64 = 50;
/// `Lighting.ENTITY_IN_UI` 的两盏方向光
const LIGHT_0: Vec3 = Vec3::new(0.2, -1.0, 1.0);
const LIGHT_1: Vec3 = Vec3::new(-0.2, -1.0, 0.0);

pub struct Book {
    flip: f32,
    o_flip: f32,
    flip_t: f32,
    flip_a: f32,
    open: f32,
    o_open: f32,
    target: bool,
    last: Option<SlotItem>,
    rng: JavaRandom,
    tick_at: u64,
    started: bool,
}

impl Book {
    pub fn new() -> Book {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as i64)
            .unwrap_or(1);
        Book {
            flip: 0.0,
            o_flip: 0.0,
            flip_t: 0.0,
            flip_a: 0.0,
            open: 0.0,
            o_open: 0.0,
            target: false,
            last: None,
            rng: JavaRandom::new(seed),
            tick_at: 0,
            started: false,
        }
    }

    /// 按 50ms 的原版刻推进；输入物品与档位状态由调用方提供
    pub fn tick(&mut self, item: Option<&SlotItem>, open: bool, now: u64) {
        if !self.started {
            self.started = true;
            self.tick_at = now.saturating_sub(TICK_MS);
        }
        let mut steps = 0;
        while now.saturating_sub(self.tick_at) >= TICK_MS && steps < 4 {
            self.tick_at += TICK_MS;
            self.step(item, open);
            steps += 1;
        }
    }

    fn step(&mut self, item: Option<&SlotItem>, open: bool) {
        if self.last.as_ref() != item {
            self.last = item.cloned();
            loop {
                self.flip_t +=
                    (self.rng.next_int_bound(4) - self.rng.next_int_bound(4)) as f32;
                if !(self.flip <= self.flip_t + 1.0 && self.flip >= self.flip_t - 1.0) {
                    break;
                }
            }
        }
        self.o_flip = self.flip;
        self.o_open = self.open;
        self.open += if open { 0.2 } else { -0.2 };
        self.open = self.open.clamp(0.0, 1.0);
        self.target = open;
        let diff = ((self.flip_t - self.flip) * 0.4).clamp(-0.2, 0.2);
        self.flip_a += (diff - self.flip_a) * 0.9;
        self.flip += self.flip_a;
    }

    /// 当前插值帧；与 `EnchantmentScreen` 的部分刻插值一致
    pub fn frame(&self, now: u64) -> (f32, f32) {
        let alpha = (now.saturating_sub(self.tick_at) as f32 / TICK_MS as f32).clamp(0.0, 1.0);
        (
            self.o_open + (self.open - self.o_open) * alpha,
            self.o_flip + (self.flip - self.o_flip) * alpha,
        )
    }

    /// 输入变化或仍在运动时需要定时器继续推进
    pub fn needs_tick(&self, item: Option<&SlotItem>, open: bool) -> bool {
        let target = if open { 1.0 } else { 0.0 };
        self.last.as_ref() != item
            || self.target != open
            || (self.open - target).abs() > 1e-4
            || (self.flip - self.flip_t).abs() > 1e-3
            || self.flip_a.abs() > 1e-3
    }
}

/// 渲染一帧；坐标与单位由布局的 GUI 缩放给出
pub fn render(unit: f32, open: f32, flip: f32) -> Option<Rc<Sprite>> {
    let texture = sprite::load(TEXTURE)?;
    let width = (WIDTH * unit).round().max(1.0) as u32;
    let height = (HEIGHT * unit).round().max(1.0) as u32;
    // `BookModel.State.forAnimation(0, ...)`：openness = 1.25 * open
    let openness = 1.25 * open;
    let page = |offset: f32| {
        let value = flip + offset;
        let value = value - value.floor();
        (value * 1.6 - 0.3).clamp(0.0, 1.0)
    };
    let page1 = page(0.25);
    let page2 = page(0.75);
    let sway = openness.sin();
    let degrees = -(1.0 - open) * 90.0 - 90.0;
    let shift = Vec3::new(
        (1.0 - open) * 0.2,
        (1.0 - open) * 0.1,
        (1.0 - open) * 0.25,
    );
    let rx180 = Mat3::rotate_x(std::f32::consts::PI);
    let inner = Mat3::rotate_y(degrees.to_radians());
    let tilt = Mat3::rotate_x(25f32.to_radians());
    let ry180 = Mat3::rotate_y(std::f32::consts::PI);
    let camera = ry180.mul(tilt).mul(inner).mul(rx180);

    let cube = |min: (f32, f32, f32),
                size: (f32, f32, f32),
                uv: (f32, f32)|
     -> Cube {
        Cube::new(
            Vec3::new(min.0, min.1, min.2),
            Vec3::new(size.0, size.1, size.2),
            uv,
            0.0,
            false,
        )
    };
    let parts = [
        (
            Vec3::new(0.0, 0.0, -1.0),
            Mat3::rotate_y(std::f32::consts::PI + openness),
            cube((-6.0, -5.0, -0.005), (6.0, 10.0, 0.005), (0.0, 0.0)),
        ),
        (
            Vec3::new(0.0, 0.0, 1.0),
            Mat3::rotate_y(-openness),
            cube((0.0, -5.0, -0.005), (6.0, 10.0, 0.005), (16.0, 0.0)),
        ),
        (
            Vec3::ZERO,
            Mat3::rotate_y(std::f32::consts::FRAC_PI_2),
            cube((-1.0, -5.0, 0.0), (2.0, 10.0, 0.005), (12.0, 0.0)),
        ),
        (
            Vec3::new(sway, 0.0, 0.0),
            Mat3::rotate_y(openness),
            cube((0.0, -4.0, -0.99), (5.0, 8.0, 1.0), (0.0, 10.0)),
        ),
        (
            Vec3::new(sway, 0.0, 0.0),
            Mat3::rotate_y(-openness),
            cube((0.0, -4.0, -0.01), (5.0, 8.0, 1.0), (12.0, 10.0)),
        ),
        (
            Vec3::new(sway, 0.0, 0.0),
            Mat3::rotate_y(openness - openness * 2.0 * page1),
            cube((0.0, -4.0, 0.0), (5.0, 8.0, 0.005), (24.0, 10.0)),
        ),
        (
            Vec3::new(sway, 0.0, 0.0),
            Mat3::rotate_y(openness - openness * 2.0 * page2),
            cube((0.0, -4.0, 0.0), (5.0, 8.0, 0.005), (24.0, 10.0)),
        ),
    ];

    let scale = SCALE * unit;
    let center = (width as f32 * 0.5, TRANSLATE_Y * unit);
    let mut quads: Vec<Quad> = Vec::new();
    for (pivot, rotation, cube) in parts {
        let pivot = pivot.scale(1.0 / 16.0);
        for face in cube_faces(&cube, TEX) {
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let local = Vec3::new(
                    face.positions[index].x / 16.0,
                    face.positions[index].y / 16.0,
                    face.positions[index].z / 16.0,
                );
                let world = pivot.add(rotation.apply(local));
                let posed = inner.apply(rx180.apply(world)).add(shift);
                let viewed = ry180.apply(tilt.apply(posed));
                positions[index] = [
                    center.0 + scale * viewed.x,
                    center.1 + scale * viewed.y,
                    -viewed.z,
                ];
            }
            let normal = camera.apply(rotation.apply(face.normal));
            quads.push(Quad {
                positions,
                uvs: face.uvs,
                shade: shade(normal),
                tint: 0xFFFFFF,
                texture: texture.clone(),
                translucent: false,
                cull: false,
                conservative: false,
            });
        }
    }

    let mut pixels = vec![0u32; (width * height) as usize];
    let mut depth = vec![f32::NEG_INFINITY; (width * height) as usize];
    for quad in &quads {
        rasterize(quad, &mut pixels, &mut depth, width, height);
    }
    Some(Rc::new(Sprite {
        width,
        height,
        pixels,
    }))
}

fn shade(normal: Vec3) -> f32 {
    let view = Vec3::new(normal.x, normal.y, -normal.z);
    let d0 = view.dot(LIGHT_0) / LIGHT_0.length();
    let d1 = view.dot(LIGHT_1) / LIGHT_1.length();
    ((d0.max(0.0) + d1.max(0.0)) * 0.6 + 0.4).min(1.0)
}
