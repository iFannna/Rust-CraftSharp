//! 玩家预览：宽/细手臂、皮肤、待机姿势与软件光栅化。
//! 物品栏与创造物品栏共用这一套渲染，装备层由调用方通过 `Extras` 叠加。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::hud::geom::{Mat3, Vec3};
use crate::hud::sprite::{self, Sprite};

pub(crate) mod parts;
pub(crate) mod raster;

pub(crate) use parts::{part_transform, statue_parts, Pose};
pub(crate) use raster::{cube_faces, push_layer, rasterize, Cube, Part, Quad};

use parts::{build_pose, build_skin_parts};

/// 与 `PlayerModel.createMesh` / `HumanoidModel.createMesh` 一致（模型像素，1/16 格）
const MODEL_SCALE: f32 = 0.9375;
const EYE_TRANSLATION_Y: f32 = 1.8 * 0.5 + 0.0625;
/// 实体 UI 光照（`light.glsl` 的 ENTITY_IN_UI 两盏方向光）
const LIGHT_0: Vec3 = Vec3::new(0.2, -1.0, 1.0);
const LIGHT_1: Vec3 = Vec3::new(-0.2, -1.0, 0.0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Wide,
    Slim,
}

#[derive(Clone)]
pub struct Skin {
    pub model: Model,
    pub texture: Rc<Sprite>,
    pub key: String,
}

/// 玩家预览的动画输入：`age` 为以游戏刻为单位的连续年龄，`swing` 为挥臂进度 0..1
#[derive(Clone, Copy, Default)]
pub struct Animation {
    pub age: f32,
    pub swing: Option<f32>,
}

/// 预览区域（GUI 像素）和每方块像素数，物品栏 49x70/30、创造 32x43/20
#[derive(Clone, Copy)]
pub struct Spec {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

/// 手持状态：是否持物、是否矛，决定手臂姿势
#[derive(Clone, Copy, Default)]
pub struct Hands {
    pub main: bool,
    pub off: bool,
    pub main_spear: bool,
    pub off_spear: bool,
}

/// 调用方叠加的装备层；`key` 参与缓存，内容相同时复用上一帧
pub struct Extras<'a> {
    pub key: u64,
    pub push: &'a dyn Fn(&Frame, &Pose, &[Part], Model, &mut Vec<Quad>),
}

pub struct Frame {
    root: Mat3,
    center: (f32, f32),
    scale: f32,
}

impl Frame {
    pub(crate) fn project(&self, world: Vec3) -> [f32; 3] {
        let world = Vec3::new(world.x, world.y - 1.501, world.z);
        let ready = self.root.apply(world);
        [
            self.center.0 + self.scale * ready.x,
            self.center.1 + self.scale * (ready.y + EYE_TRANSLATION_Y),
            -ready.z,
        ]
    }

    pub(crate) fn shade(&self, world_normal: Vec3) -> f32 {
        let normal = self.root.apply(world_normal);
        let view = Vec3::new(normal.x, normal.y, -normal.z);
        let d0 = view.dot(LIGHT_0) / LIGHT_0.length();
        let d1 = view.dot(LIGHT_1) / LIGHT_1.length();
        ((d0.max(0.0) + d1.max(0.0)) * 0.6 + 0.4).min(1.0)
    }
}

struct Entry {
    key: u64,
    unit: u32,
    sprite: Rc<Sprite>,
}

thread_local! {
    static CACHE: RefCell<HashMap<u8, Entry>> = RefCell::new(HashMap::new());
    static TEXTURES: RefCell<HashMap<String, Rc<Sprite>>> = RefCell::new(HashMap::new());
    static SHARED: RefCell<Option<Skin>> = const { RefCell::new(None) };
}

/// 当前设置的皮肤，未配置时回退到宽版 Steve
pub fn skin() -> Option<Skin> {
    if let Some(skin) = SHARED.with(|cell| cell.borrow().clone()) {
        return Some(skin);
    }
    let skin = load_skin("wide", "steve", "")?;
    SHARED.with(|cell| *cell.borrow_mut() = Some(skin.clone()));
    Some(skin)
}

/// 物品栏配置推送皮肤；纹理与路径都没变时直接复用
pub fn configure(skin_type: &str, name: &str, path: &str) {
    let Some(skin) = load_skin(skin_type, name, path) else {
        return;
    };
    SHARED.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.as_ref().map(|old| old.key != skin.key).unwrap_or(true) {
            *slot = Some(skin);
        }
    });
}

fn load_skin(skin_type: &str, name: &str, path: &str) -> Option<Skin> {
    let model = if skin_type.eq_ignore_ascii_case("slim") {
        Model::Slim
    } else {
        Model::Wide
    };
    let key = skin_key(model, name, path);
    if let Some(texture) = texture(&key, model, name, path) {
        return Some(Skin {
            model,
            texture,
            key,
        });
    }
    // 皮肤文件失效或名称未知时回到默认 Steve，保证预览始终可用
    let fallback = "builtin|wide|steve";
    texture(fallback, Model::Wide, "steve", "").map(|texture| Skin {
        model: Model::Wide,
        texture,
        key: fallback.to_string(),
    })
}

fn skin_key(model: Model, name: &str, path: &str) -> String {
    if !path.is_empty() {
        let stamp = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis())
            .unwrap_or(0);
        format!("file|{path}|{stamp}")
    } else {
        let name = if name.is_empty() { "steve" } else { name };
        let dir = if model == Model::Slim { "slim" } else { "wide" };
        format!("builtin|{dir}|{name}")
    }
}

fn texture(key: &str, model: Model, name: &str, path: &str) -> Option<Rc<Sprite>> {
    if let Some(sprite) = TEXTURES.with(|cache| cache.borrow().get(key).cloned()) {
        return Some(sprite);
    }
    let sprite = if !path.is_empty() {
        let bytes = std::fs::read(path).ok()?;
        let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
        if (image.width(), image.height()) != (64, 64) {
            return None;
        }
        Rc::new(sprite::from_rgba(64, 64, image.as_raw()))
    } else {
        let name = if name.is_empty() { "steve" } else { name };
        let dir = if model == Model::Slim { "slim" } else { "wide" };
        sprite::load(&format!("entity/player/{dir}/{name}.png"))?
    };
    TEXTURES.with(|cache| cache.borrow_mut().insert(key.to_string(), sprite.clone()));
    Some(sprite)
}

/// 渲染预览。`mouse` 相对预览区域左上角，单位是 GUI 像素；`slot` 区分两个窗口的缓存。
pub fn preview(
    slot: u8,
    unit: u32,
    mouse: (f32, f32),
    skin: &Skin,
    spec: Spec,
    animation: &Animation,
    hands: Hands,
    extras: Option<Extras>,
) -> Option<Rc<Sprite>> {
    if spec.width <= 0.0 || spec.height <= 0.0 || spec.scale <= 0.0 {
        return None;
    }
    let center = (spec.width / 2.0, spec.height / 2.0);
    let x_angle = ((center.0 - mouse.0) / 40.0).atan();
    let body_rot = 180.0 + x_angle * 20.0;
    let key = hash(&[
        unit as u64,
        spec.width.to_bits() as u64,
        spec.height.to_bits() as u64,
        spec.scale.to_bits() as u64,
        hash_bytes(skin.key.as_bytes()),
        (((center.0 - mouse.0) / 2.0).round() as i32) as u64,
        (((center.1 - mouse.1) / 2.0).round() as i32) as u64,
        (body_rot / 2.0).round() as i64 as u64,
        (animation.age * 50.0).round() as i64 as u64,
        animation
            .swing
            .map(|swing| (swing * 512.0).round() as i64 as u64)
            .unwrap_or(u64::MAX),
        hands.main as u64
            | ((hands.off as u64) << 1)
            | ((hands.main_spear as u64) << 2)
            | ((hands.off_spear as u64) << 3),
        extras.as_ref().map(|extras| extras.key).unwrap_or(0),
    ]);
    if let Some(entry) = CACHE.with(|cache| {
        cache
            .borrow()
            .get(&slot)
            .filter(|entry| entry.key == key && entry.unit == unit)
            .map(|entry| entry.sprite.clone())
    }) {
        return Some(entry);
    }
    let sprite = render(unit, mouse, skin, spec, animation, hands, extras)?;
    CACHE.with(|cache| {
        cache.borrow_mut().insert(
            slot,
            Entry {
                key,
                unit,
                sprite: sprite.clone(),
            },
        )
    });
    Some(sprite)
}

fn render(
    unit: u32,
    mouse: (f32, f32),
    skin: &Skin,
    spec: Spec,
    animation: &Animation,
    hands: Hands,
    extras: Option<Extras>,
) -> Option<Rc<Sprite>> {
    let width = (spec.width * unit as f32).round().max(1.0) as u32;
    let height = (spec.height * unit as f32).round().max(1.0) as u32;
    let center_gui = (spec.width / 2.0, spec.height / 2.0);
    let x_angle = ((center_gui.0 - mouse.0) / 40.0).atan();
    let y_angle = ((center_gui.1 - mouse.1) / 40.0).atan();
    let head_y_rot = x_angle * 20.0;
    let head_x_rot = -y_angle * 20.0;

    let outer = Mat3::rotate_z(std::f32::consts::PI).mul(Mat3::rotate_x(
        y_angle * 20.0 * std::f32::consts::PI / 180.0,
    ));
    let root = outer
        .mul(Mat3::rotate_y(
            -x_angle * 20.0 * std::f32::consts::PI / 180.0,
        ))
        .mul(Mat3::flip_xy())
        .mul(Mat3::scale(MODEL_SCALE));
    let head_rot = Mat3::rotate_y(head_y_rot * std::f32::consts::PI / 180.0)
        .mul(Mat3::rotate_x(head_x_rot * std::f32::consts::PI / 180.0));
    let pose = build_pose(
        head_rot,
        head_y_rot * std::f32::consts::PI / 180.0,
        head_x_rot * std::f32::consts::PI / 180.0,
        animation,
        hands,
    );
    let skin_parts = build_skin_parts(&pose, skin.model);
    let frame = Frame {
        root,
        center: (width as f32 * 0.5, height as f32 * 0.5),
        scale: unit as f32 * spec.scale,
    };

    let mut quads: Vec<Quad> = Vec::new();
    push_layer(
        &mut quads,
        &frame,
        &skin_parts,
        &skin.texture,
        (64.0, 64.0),
        0xFFFFFF,
        true,
        1.0,
        Vec3::ZERO,
    );
    if let Some(extras) = extras {
        (extras.push)(&frame, &pose, &skin_parts, skin.model, &mut quads);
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

fn hash(values: &[u64]) -> u64 {
    values
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, value| {
            (hash ^ value).wrapping_mul(0x100000001b3)
        })
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ *byte as u64).wrapping_mul(0x100000001b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_both_skin_models() {
        crate::assets::init_dev_for_tests();
        for (skin_type, name) in [("wide", "steve"), ("slim", "alex")] {
            let skin = load_skin(skin_type, name, "").expect("skin");
            let sprite = preview(
                2,
                4,
                (16.0, 21.5),
                &skin,
                Spec {
                    width: 32.0,
                    height: 43.0,
                    scale: 20.0,
                },
                &Animation::default(),
                Hands::default(),
                None,
            )
            .expect("preview");
            assert!(
                sprite.pixels.iter().any(|pixel| *pixel >> 24 > 0),
                "{skin_type} 皮肤应渲染"
            );
        }
    }
}
