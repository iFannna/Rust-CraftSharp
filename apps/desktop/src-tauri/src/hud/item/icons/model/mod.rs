//! 物品模型解析与几何烘焙

use std::collections::HashMap;
use std::rc::Rc;

use serde_json::Value as Json;

use super::data::{self, Stack};
use super::{clock_rotation, load_texture, GRASS_COLOR, MODELS, RENDER_LIVE};
use crate::hud::geom::{
    axis_rotation, identity, mul, normal_of, rotation_xyz, scaling, transform_point, translation,
    Mat4,
};
use crate::hud::resource::{json as asset_json, strip_ns};
use crate::hud::sprite::Sprite;

mod bake;
mod load;
mod resolve;

pub(super) use bake::{bake, bake_extruded_icon, sprite_translucent};
pub(super) use load::load_model;

pub(super) use resolve::{
    case_matches, condition_value, node_transform, resolve_node, select_value,
};

pub(super) struct Quad {
    pub(super) positions: [[f32; 3]; 4],
    pub(super) uvs: [[f32; 2]; 4],
    pub(super) normal: [f32; 3],
    pub(super) texture: Rc<Sprite>,
    pub(super) tint: u32,
    pub(super) solid: bool,
    pub(super) order: u32,
    pub(super) cull: bool,
    /// 挤出侧壁：高分辨率文件图标的侧壁是亚像素碎面片，渲染时需保守覆盖
    pub(super) wall: bool,
}

pub struct ItemQuad {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub normal: [f32; 3],
    pub texture: Rc<Sprite>,
    pub tint: u32,
    pub translucent: bool,
    /// 原版该四边形是否剔除背面；玩家预览里统一交给深度测试取近面，故此处仅保留信息。
    #[allow(dead_code)]
    pub cull: bool,
    /// 文件图标的挤出侧壁：渲染时做保守覆盖，避免弧线处露出夹层
    pub conservative: bool,
}

/// 取物品在指定显示上下文（如 `thirdperson_righthand`、`head`）下的模型四边形。
pub fn display_quads(def: u16, context: &str, left_hand: bool) -> Option<Vec<ItemQuad>> {
    display_quads_with(def, context, left_hand, None)
}

/// 用 `def` 的显示变换把一张图标按原版 generated 2D 物品渲染（正反两面 + 逐像素侧壁）
pub fn display_icon(
    def: u16,
    context: &str,
    left_hand: bool,
    icon: &Rc<Sprite>,
) -> Option<Vec<ItemQuad>> {
    display_quads_with(def, context, left_hand, Some(icon))
}

fn display_quads_with(
    def: u16,
    context: &str,
    left_hand: bool,
    icon: Option<&Rc<Sprite>>,
) -> Option<Vec<ItemQuad>> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    let item_id = &data.items[stack.item as usize];
    let item_json = asset_json(&format!("minecraft/items/{}.json", strip_ns(item_id)))?;
    let root = item_json.get("model")?;
    let mut plans = Vec::new();
    resolve_node(root, identity(), stack, &mut plans, 0, context);
    if plans.is_empty() {
        return None;
    }
    let fallback_context = context
        .strip_suffix("_lefthand")
        .map(|_| "thirdperson_righthand");
    let left_fix = left_hand && context.ends_with("lefthand");
    let mut quads = Vec::new();
    for plan in &plans {
        let Some(model) = load_model(&plan.model) else {
            continue;
        };
        let display = model
            .displays
            .get(context)
            .or_else(|| fallback_context.and_then(|name| model.displays.get(name)))
            .copied()
            .map(|display| display.matrix(left_fix))
            .unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
        let matrix = mul(&display, &plan.local);
        let baked = match icon {
            Some(icon) => bake_extruded_icon(icon, 0xFFFFFF),
            None => bake(&model, plan.tints.as_slice()),
        };
        for quad in baked {
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                positions[index] = transform_point(&matrix, quad.positions[index]);
            }
            let normal = normal_of(&matrix, quad.normal);
            quads.push(ItemQuad {
                positions,
                uvs: quad.uvs,
                normal,
                texture: quad.texture,
                tint: quad.tint,
                translucent: !quad.solid,
                cull: quad.cull,
                conservative: icon.is_some() && quad.wall,
            });
        }
    }
    if quads.is_empty() {
        None
    } else {
        Some(quads)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Face {
    fn normal(self) -> [f32; 3] {
        match self {
            Face::Down => [0.0, -1.0, 0.0],
            Face::Up => [0.0, 1.0, 0.0],
            Face::North => [0.0, 0.0, -1.0],
            Face::South => [0.0, 0.0, 1.0],
            Face::West => [-1.0, 0.0, 0.0],
            Face::East => [1.0, 0.0, 0.0],
        }
    }
}

struct ElementFace {
    face: Face,
    texture: String,
    uv: Option<[f32; 4]>,
    rotation: u8,
    tint: i32,
}

enum ElementRotation {
    Axis { axis: [f32; 3], angle: f32 },
    Euler { x: f32, y: f32, z: f32 },
}

struct Element {
    from: [f32; 3],
    to: [f32; 3],
    rotation: Option<(ElementRotation, [f32; 3], bool)>,
    faces: Vec<ElementFace>,
    /// 26.3 `shade_direction_override`：该元素所有面用这个方向做光照法线。
    shade_override: Option<[f32; 3]>,
}

pub(super) struct Model {
    elements: Vec<Element>,
    textures: HashMap<String, String>,
    pub(super) display_gui: Option<Mat4>,
    /// 各显示上下文的原始变换（第三人称手持、头盔等），按 26.3 `ItemTransform` 规则应用
    pub(super) displays: HashMap<String, DisplayTransform>,
    pub(super) gui_light_front: bool,
    generated: bool,
}

#[derive(Clone, Copy)]
pub(super) struct DisplayTransform {
    rotation: [f32; 3],
    translation: [f32; 3],
    scale: [f32; 3],
}

impl DisplayTransform {
    pub(super) fn matrix(self, left_hand: bool) -> Mat4 {
        let (tx, ty, tz) = if left_hand {
            (
                -self.translation[0],
                self.translation[1],
                self.translation[2],
            )
        } else {
            (
                self.translation[0],
                self.translation[1],
                self.translation[2],
            )
        };
        let (rx, ry, rz) = if left_hand {
            (self.rotation[0], -self.rotation[1], -self.rotation[2])
        } else {
            (self.rotation[0], self.rotation[1], self.rotation[2])
        };
        let mut m = translation(tx, ty, tz);
        m = mul(&m, &rotation_xyz(rx, ry, rz));
        m = mul(&m, &scaling(self.scale[0], self.scale[1], self.scale[2]));
        mul(&m, &translation(-0.5, -0.5, -0.5))
    }
}
