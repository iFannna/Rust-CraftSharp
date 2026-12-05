//! 物品模型解析与几何烘焙

use std::collections::HashMap;
use std::rc::Rc;

use serde_json::Value as Json;

use super::data::{self, Stack};
use super::super::geom::{axis_rotation, identity, mul, normal_of, rotation_xyz, scaling, transform_point, translation, Mat4};
use super::super::resource::{json as asset_json, strip_ns};
use super::{clock_rotation, load_texture, GRASS_COLOR, MODELS, RENDER_LIVE};
use crate::hud::sprite::Sprite;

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
}

/// 取物品在指定显示上下文（如 `thirdperson_righthand`、`head`）下的模型四边形。
pub fn display_quads(def: u16, context: &str, left_hand: bool) -> Option<Vec<ItemQuad>> {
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
    let fallback_context = context.strip_suffix("_lefthand").map(|_| "thirdperson_righthand");
    let left_fix = left_hand && context.ends_with("lefthand");
    let mut quads = Vec::new();
    for plan in &plans {
        let Some(model) = load_model(&plan.model) else { continue };
        let display = model
            .displays
            .get(context)
            .or_else(|| fallback_context.and_then(|name| model.displays.get(name)))
            .copied()
            .map(|display| display.matrix(left_fix))
            .unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
        let matrix = mul(&display, &plan.local);
        let mut baked = bake(&model, plan.tints.as_slice());
        if model.generated {
            baked.extend(generated_side_quads(&model, plan.tints.as_slice()));
        }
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
                // generated 模型是 1/16 薄片，剔除方向容易判错，交给深度测试；方块模型按原版剔除。
                cull: quad.cull && !model.generated,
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
            (-self.translation[0], self.translation[1], self.translation[2])
        } else {
            (self.translation[0], self.translation[1], self.translation[2])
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

pub(super) fn load_model(id: &str) -> Option<Rc<Model>> {
    let id = strip_ns(id).to_string();
    if let Some(model) = MODELS.with(|cache| cache.borrow().get(&id).cloned()) {
        return Some(model);
    }
    let json = asset_json(&format!("minecraft/models/{id}.json"))?;
    let parent = json.get("parent").and_then(Json::as_str).map(strip_ns).map(str::to_string);
    let parent_model = parent.as_deref().and_then(|parent| {
        if parent == "builtin/generated" {
            None
        } else {
            load_model(parent)
        }
    });
    let generated = parent.as_deref() == Some("builtin/generated")
        || parent_model.as_ref().map(|model| model.generated).unwrap_or(false);

    let mut textures = parent_model.as_ref().map(|model| model.textures.clone()).unwrap_or_default();
    if let Some(map) = json.get("textures").and_then(Json::as_object) {
        for (key, value) in map {
            let resolved = match value {
                Json::String(text) => text.clone(),
                other => other
                    .get("sprite")
                    .and_then(Json::as_str)
                    .map(str::to_string)
                    .unwrap_or_default(),
            };
            if !resolved.is_empty() {
                textures.insert(key.clone(), resolved);
            }
        }
    }

    let display_gui = json
        .pointer("/display/gui")
        .and_then(parse_transform)
        .or_else(|| parent_model.as_ref().and_then(|model| model.display_gui));
    let mut displays = parent_model.as_ref().map(|model| model.displays.clone()).unwrap_or_default();
    if let Some(map) = json.get("display").and_then(Json::as_object) {
        for (context, value) in map {
            if let Some(display) = parse_display(value) {
                displays.insert(context.clone(), display);
            }
        }
    }
    let gui_light_front = match json.get("gui_light").and_then(Json::as_str) {
        Some("front") => true,
        Some(_) => false,
        None => parent_model.as_ref().map(|model| model.gui_light_front).unwrap_or(false),
    };

    let elements = match json.get("elements").and_then(Json::as_array) {
        Some(list) => list.iter().filter_map(parse_element).collect(),
        None => parent_model.as_ref().map(|model| clone_elements(&model.elements)).unwrap_or_default(),
    };

    let model = Rc::new(Model { elements, textures, display_gui, displays, gui_light_front, generated });
    MODELS.with(|cache| cache.borrow_mut().insert(id, model.clone()));
    Some(model)
}

fn parse_display(value: &Json) -> Option<DisplayTransform> {
    let rotation = value
        .get("rotation")
        .and_then(Json::as_array)
        .map(|list| {
            [
                list.first().and_then(Json::as_f64).unwrap_or(0.0) as f32,
                list.get(1).and_then(Json::as_f64).unwrap_or(0.0) as f32,
                list.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32,
            ]
        })
        .unwrap_or([0.0; 3]);
    let translation = value
        .get("translation")
        .and_then(Json::as_array)
        .map(|list| {
            [
                (list.first().and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0).clamp(-5.0, 5.0),
                (list.get(1).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0).clamp(-5.0, 5.0),
                (list.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0).clamp(-5.0, 5.0),
            ]
        })
        .unwrap_or([0.0; 3]);
    let scale = value
        .get("scale")
        .and_then(Json::as_array)
        .map(|list| {
            [
                (list.first().and_then(Json::as_f64).unwrap_or(1.0) as f32).clamp(-4.0, 4.0),
                (list.get(1).and_then(Json::as_f64).unwrap_or(1.0) as f32).clamp(-4.0, 4.0),
                (list.get(2).and_then(Json::as_f64).unwrap_or(1.0) as f32).clamp(-4.0, 4.0),
            ]
        })
        .unwrap_or([1.0; 3]);
    Some(DisplayTransform { rotation, translation, scale })
}

fn clone_elements(elements: &[Element]) -> Vec<Element> {
    elements
        .iter()
        .map(|element| Element {
            from: element.from,
            to: element.to,
            rotation: element.rotation.as_ref().map(|(value, origin, rescale)| (match value {
                ElementRotation::Axis { axis, angle } => ElementRotation::Axis { axis: *axis, angle: *angle },
                ElementRotation::Euler { x, y, z } => ElementRotation::Euler { x: *x, y: *y, z: *z },
            }, *origin, *rescale)),
            faces: element
                .faces
                .iter()
                .map(|face| ElementFace {
                    face: face.face,
                    texture: face.texture.clone(),
                    uv: face.uv,
                    rotation: face.rotation,
                    tint: face.tint,
                })
                .collect(),
            shade_override: element.shade_override,
        })
        .collect()
}

fn parse_transform(value: &Json) -> Option<Mat4> {
    let rotation = value.get("rotation").and_then(Json::as_array)?;
    let rotation = [
        rotation.first()?.as_f64()? as f32,
        rotation.get(1)?.as_f64()? as f32,
        rotation.get(2)?.as_f64()? as f32,
    ];
    let translation_vec = value
        .get("translation")
        .and_then(Json::as_array)
        .map(|list| {
            [
                list.first().and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0,
                list.get(1).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0,
                list.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0,
            ]
        })
        .unwrap_or([0.0; 3]);
    let translation_vec = translation_vec.map(|value| value.clamp(-5.0, 5.0));
    let scale = value
        .get("scale")
        .and_then(Json::as_array)
        .map(|list| {
            [
                list.first().and_then(Json::as_f64).unwrap_or(1.0) as f32,
                list.get(1).and_then(Json::as_f64).unwrap_or(1.0) as f32,
                list.get(2).and_then(Json::as_f64).unwrap_or(1.0) as f32,
            ]
        })
        .unwrap_or([1.0; 3]);
    let scale = scale.map(|value| value.clamp(-4.0, 4.0));
    let mut m = translation(translation_vec[0], translation_vec[1], translation_vec[2]);
    m = mul(&m, &rotation_xyz(rotation[0], rotation[1], rotation[2]));
    m = mul(&m, &scaling(scale[0], scale[1], scale[2]));
    Some(mul(&m, &translation(-0.5, -0.5, -0.5)))
}

fn parse_element(value: &Json) -> Option<Element> {
    let from = vec3(value.get("from")?)?;
    let to = vec3(value.get("to")?)?;
    let rotation = value.get("rotation").and_then(|rotation| {
        let origin = vec3(rotation.get("origin")?)?;
        let origin = [origin[0] / 16.0, origin[1] / 16.0, origin[2] / 16.0];
        let rescale = rotation.get("rescale").and_then(Json::as_bool).unwrap_or(false);
        if rotation.get("axis").is_some() {
            let angle = rotation.get("angle").and_then(Json::as_f64)? as f32;
            let axis = match rotation.get("axis").and_then(Json::as_str).unwrap_or("y") {
                "x" => [1.0, 0.0, 0.0],
                "z" => [0.0, 0.0, 1.0],
                _ => [0.0, 1.0, 0.0],
            };
            Some((ElementRotation::Axis { axis, angle }, origin, rescale))
        } else {
            let x = rotation.get("x").and_then(Json::as_f64).unwrap_or(0.0) as f32;
            let y = rotation.get("y").and_then(Json::as_f64).unwrap_or(0.0) as f32;
            let z = rotation.get("z").and_then(Json::as_f64).unwrap_or(0.0) as f32;
            Some((ElementRotation::Euler { x, y, z }, origin, rescale))
        }
    });
    let mut faces = Vec::new();
    if let Some(map) = value.get("faces").and_then(Json::as_object) {
        for (name, face) in map {
            let face_kind = match name.as_str() {
                "down" => Face::Down,
                "up" => Face::Up,
                "north" => Face::North,
                "south" => Face::South,
                "west" => Face::West,
                "east" => Face::East,
                _ => continue,
            };
            let Some(texture) = face.get("texture").and_then(Json::as_str) else { continue };
            let uv = face.get("uv").and_then(Json::as_array).and_then(|uv| {
                Some([uv.first()?.as_f64()? as f32, uv.get(1)?.as_f64()? as f32, uv.get(2)?.as_f64()? as f32, uv.get(3)?.as_f64()? as f32])
            });
            faces.push(ElementFace {
                face: face_kind,
                texture: texture.to_string(),
                uv,
                rotation: face.get("rotation").and_then(Json::as_f64).unwrap_or(0.0) as u8,
                tint: face.get("tintindex").and_then(Json::as_i64).unwrap_or(-1) as i32,
            });
        }
    }
    let shade_override = value
        .get("shade_direction_override")
        .and_then(Json::as_str)
        .and_then(|name| match name {
            "down" => Some([0.0, -1.0, 0.0]),
            "up" => Some([0.0, 1.0, 0.0]),
            "north" => Some([0.0, 0.0, -1.0]),
            "south" => Some([0.0, 0.0, 1.0]),
            "west" => Some([-1.0, 0.0, 0.0]),
            "east" => Some([1.0, 0.0, 0.0]),
            _ => None,
        });
    Some(Element {
        from: [from[0] / 16.0, from[1] / 16.0, from[2] / 16.0],
        to: [to[0] / 16.0, to[1] / 16.0, to[2] / 16.0],
        rotation,
        faces,
        shade_override,
    })
}

fn vec3(value: &Json) -> Option<[f32; 3]> {
    let list = value.as_array()?;
    Some([
        list.first()?.as_f64()? as f32,
        list.get(1)?.as_f64()? as f32,
        list.get(2)?.as_f64()? as f32,
    ])
}

fn resolve_texture(model: &Model, reference: &str) -> Option<String> {
    let mut current = reference;
    for _ in 0..8 {
        // 26.3 允许不带 `#` 的贴图槽引用（如 heavy_core / bamboo_large_leaves）。
        let key = current.strip_prefix('#').unwrap_or(current);
        let value = model.textures.get(key)?;
        if value.starts_with('#') || model.textures.contains_key(value.as_str()) {
            current = value;
            continue;
        }
        return Some(strip_ns(value).to_string());
    }
    None
}

pub(super) struct Plan {
    pub(super) model: String,
    pub(super) local: Mat4,
    pub(super) tints: Vec<u32>,
}

pub fn node_transform(node: &Json) -> Mat4 {
    // Transformation: T · R(left_rotation) · S · R(right_rotation)
    let Some(value) = node.get("transformation") else { return identity() };
    if let Some(array) = value.as_array() {
        if array.len() == 16 {
            let mut m = [[0.0f32; 4]; 4];
            for row in 0..4 {
                for col in 0..4 {
                    m[row][col] = array[row * 4 + col].as_f64().unwrap_or(0.0) as f32;
                }
            }
            return m;
        }
    }
    let translation_vec = vec3(value.get("translation").unwrap_or(&Json::Null)).unwrap_or([0.0; 3]);
    let scale = vec3(value.get("scale").unwrap_or(&Json::Null)).unwrap_or([1.0; 3]);
    let left = quaternion(value.get("left_rotation"));
    let right = quaternion(value.get("right_rotation"));
    let mut m = translation(translation_vec[0], translation_vec[1], translation_vec[2]);
    m = mul(&m, &quaternion_matrix(left));
    m = mul(&m, &scaling(scale[0], scale[1], scale[2]));
    mul(&m, &quaternion_matrix(right))
}

fn quaternion(value: Option<&Json>) -> Option<[f32; 4]> {
    let list = value?.as_array()?;
    Some([
        list.first()?.as_f64()? as f32,
        list.get(1)?.as_f64()? as f32,
        list.get(2)?.as_f64()? as f32,
        list.get(3)?.as_f64()? as f32,
    ])
}

fn quaternion_matrix(q: Option<[f32; 4]>) -> Mat4 {
    let Some([x, y, z, w]) = q else { return identity() };
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        [1.0 - (yy + zz), xy - wz, xz + wy, 0.0],
        [xy + wz, 1.0 - (xx + zz), yz - wx, 0.0],
        [xz - wy, yz + wx, 1.0 - (xx + yy), 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub(super) fn resolve_node(node: &Json, inherited: Mat4, stack: &Stack, out: &mut Vec<Plan>, depth: u32, context: &str) {
    if depth > 12 {
        return;
    }
    let local = mul(&inherited, &node_transform(node));
    let kind = node.get("type").and_then(Json::as_str).unwrap_or("");
    match kind {
        "minecraft:model" => {
            if let Some(model) = node.get("model").and_then(Json::as_str) {
                out.push(Plan { model: model.to_string(), local, tints: tint_colors(node, stack) });
            }
        }
        "minecraft:empty" => {}
        "minecraft:composite" => {
            if let Some(models) = node.get("models").and_then(Json::as_array) {
                for child in models {
                    resolve_node(child, local, stack, out, depth + 1, context);
                }
            }
        }
        "minecraft:select" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            let value = select_value(property, node, stack, context);
            let mut chosen = None;
            if let Some(value) = &value {
                if let Some(cases) = node.get("cases").and_then(Json::as_array) {
                    for case in cases {
                        if case_matches(case.get("when"), value) {
                            chosen = case.get("model");
                            break;
                        }
                    }
                }
            }
            let chosen = chosen.or_else(|| node.get("fallback"));
            if let Some(model) = chosen {
                resolve_node(model, local, stack, out, depth + 1, context);
            }
        }
        "minecraft:condition" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            let value = condition_value(property, node, stack);
            let branch = if value { "on_true" } else { "on_false" };
            if let Some(model) = node.get(branch) {
                resolve_node(model, local, stack, out, depth + 1, context);
            }
        }
        "minecraft:range_dispatch" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            if property == "minecraft:time" {
                RENDER_LIVE.with(|cell| cell.set(true));
            }
            let scale = node.get("scale").and_then(Json::as_f64).unwrap_or(1.0) as f32;
            let value = range_value(property, node, stack) * scale;
            let mut chosen = None;
            if !value.is_nan() {
                if let Some(entries) = node.get("entries").and_then(Json::as_array) {
                    let mut best: Option<(f64, &Json)> = None;
                    for entry in entries {
                        let threshold = entry.get("threshold").and_then(Json::as_f64).unwrap_or(0.0);
                        if (threshold as f32) <= value
                            && best.map(|(best, _)| threshold >= best).unwrap_or(true)
                        {
                            best = Some((threshold, entry));
                        }
                    }
                    chosen = best.and_then(|(_, entry)| entry.get("model"));
                }
            }
            let chosen = chosen.or_else(|| node.get("fallback"));
            if let Some(model) = chosen {
                resolve_node(model, local, stack, out, depth + 1, context);
            }
        }
        "minecraft:special" => {
            // 兜底：用 base 平面模型代替 special 渲染器。
            if let Some(base) = node.get("base").and_then(Json::as_str) {
                out.push(Plan { model: base.to_string(), local, tints: Vec::new() });
            }
        }
        _ => {}
    }
}

pub(super) fn case_matches(when: Option<&Json>, value: &str) -> bool {
    match when {
        Some(Json::String(text)) => text == value,
        Some(Json::Array(list)) => list.iter().any(|item| item.as_str() == Some(value)),
        _ => false,
    }
}

pub(super) fn select_value(property: &str, node: &Json, stack: &Stack, context: &str) -> Option<String> {
    match property {
        // 26.3 的矛/三叉戟等按显示上下文切换模型（手持用 *_in_hand），不能写死 gui。
        "minecraft:display_context" => Some(context.to_string()),
        "minecraft:context_dimension" => Some("minecraft:overworld".to_string()),
        "minecraft:block_state" => {
            let key = node.get("block_state_property").and_then(Json::as_str)?;
            stack.block_state.iter().find(|(name, _)| name == key).map(|(_, value)| value.clone())
        }
        "minecraft:charge_type" => Some("none".to_string()),
        "minecraft:local_time" => local_time(node),
        "minecraft:main_hand" => None,
        "minecraft:trim_material" | "minecraft:component" | "minecraft:custom_model_data" => None,
        _ => None,
    }
}

fn local_time(node: &Json) -> Option<String> {
    let pattern = node.get("pattern").and_then(Json::as_str).unwrap_or("");
    if pattern != "MM-dd" {
        return None;
    }
    let (_, month, day) = crate::hud::creative::local_date();
    Some(format!("{month:02}-{day:02}"))
}

pub(super) fn condition_value(property: &str, _node: &Json, stack: &Stack) -> bool {
    match property {
        "minecraft:has_component" => {
            // 26.3 创造物品里真正影响图标的只有 dyed_color 与 lodestone_tracker。
            // 这里保守返回 false，wolf_armor 的染色模型由 dye 兜底。
            false
        }
        "minecraft:damaged" | "minecraft:broken" => false,
        "minecraft:using_item" | "minecraft:fishing_rod/cast" => false,
        "minecraft:bundle/has_selected_item" => false,
        "minecraft:selected" | "minecraft:carried" | "minecraft:view_entity" => false,
        "minecraft:extended_view" => false,
        "minecraft:keybind_down" => false,
        "minecraft:custom_model_data" => false,
        _ => {
            let _ = stack;
            false
        }
    }
}

pub(super) fn range_value(property: &str, _node: &Json, stack: &Stack) -> f32 {
    match property {
        "minecraft:count" => stack.max_stack.max(1) as f32,
        "minecraft:time" => clock_rotation(),
        _ => 0.0,
    }
}

fn tint_colors(node: &Json, stack: &Stack) -> Vec<u32> {
    let Some(list) = node.get("tints").and_then(Json::as_array) else { return Vec::new() };
    list.iter()
        .map(|tint| {
            let kind = tint.get("type").and_then(Json::as_str).unwrap_or("");
            let default = tint.get("default").and_then(Json::as_i64).unwrap_or(0xFFFFFF) as u32 & 0xFFFFFF;
            match kind {
                "minecraft:constant" => tint.get("value").and_then(Json::as_i64).unwrap_or(0xFFFFFF) as u32 & 0xFFFFFF,
                "minecraft:dye" => stack.dyed.map(|color| color as u32 & 0xFFFFFF).unwrap_or(default),
                "minecraft:potion" => stack.potion.map(|color| color as u32 & 0xFFFFFF).unwrap_or(default),
                "minecraft:firework" => stack.firework.map(|color| color as u32 & 0xFFFFFF).unwrap_or(default),
                "minecraft:grass" => GRASS_COLOR,
                _ => default,
            }
        })
        .collect()
}

pub(super) struct Quad {
    pub(super) positions: [[f32; 3]; 4],
    pub(super) uvs: [[f32; 2]; 4],
    pub(super) normal: [f32; 3],
    pub(super) texture: Rc<Sprite>,
    pub(super) tint: u32,
    pub(super) solid: bool,
    pub(super) order: u32,
    pub(super) cull: bool,
}

pub(super) fn bake(model: &Model, tints: &[u32]) -> Vec<Quad> {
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
        let Some(texture) = model.textures.get(&key) else { break };
        let Some(sprite) = load_texture(strip_ns(texture)) else { continue };
        let translucent = sprite_translucent(&sprite);
        let tint = tint_of(tints, layer as i32);
        // 正面（SOUTH）
        quads.push(Quad {
            positions: [[0.0, 1.0, 0.53125], [0.0, 0.0, 0.53125], [1.0, 0.0, 0.53125], [1.0, 1.0, 0.53125]],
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
            positions: [[1.0, 1.0, 0.46875], [1.0, 0.0, 0.46875], [0.0, 0.0, 0.46875], [0.0, 1.0, 0.46875]],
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

fn generated_side_quads(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    let (z0, z1) = (7.5 / 16.0, 8.5 / 16.0);
    for layer in 0..8 {
        let key = format!("layer{layer}");
        let Some(texture) = model.textures.get(&key) else { break };
        let Some(sprite) = load_texture(strip_ns(texture)) else { continue };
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
                        [[px0, py_top, z0], [px1, py_top, z0], [px1, py_top, z1], [px0, py_top, z1]],
                        [[u0, v0h], [u1, v0h], [u1, v1h], [u0, v1h]],
                        [0.0, 1.0, 0.0],
                    );
                }
                if !opaque(x, y + 1) {
                    push(
                        [[px0, py_bot, z0], [px1, py_bot, z0], [px1, py_bot, z1], [px0, py_bot, z1]],
                        [[u0, v0h], [u1, v0h], [u1, v1h], [u0, v1h]],
                        [0.0, -1.0, 0.0],
                    );
                }
                if !opaque(x - 1, y) {
                    push(
                        [[px0, py_bot, z0], [px0, py_bot, z1], [px0, py_top, z1], [px0, py_top, z0]],
                        [[u0, v0v], [u1, v0v], [u1, v1v], [u0, v1v]],
                        [-1.0, 0.0, 0.0],
                    );
                }
                if !opaque(x + 1, y) {
                    push(
                        [[px1, py_bot, z0], [px1, py_bot, z1], [px1, py_top, z1], [px1, py_top, z0]],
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
            let Some(texture_name) = resolve_texture(model, &face.texture) else { continue };
            let Some(sprite) = load_texture(&texture_name) else { continue };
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
            let uv = face.uv.unwrap_or_else(|| default_uv(face.face, element.from, element.to));
            let shift = (face.rotation as usize / 90) % 4;
            let mut uvs = [[0.0f32; 2]; 4];
            for index in 0..4 {
                let rotated = (index + shift) % 4;
                let u = if rotated == 0 || rotated == 1 { uv[0] } else { uv[2] };
                let v = if rotated == 0 || rotated == 3 { uv[1] } else { uv[3] };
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
        for (axis_index, unit) in [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].iter().enumerate() {
            let transformed = [
                r[0][0] * unit[0] + r[0][1] * unit[1] + r[0][2] * unit[2],
                r[1][0] * unit[0] + r[1][1] * unit[1] + r[1][2] * unit[2],
                r[2][0] * unit[0] + r[2][1] * unit[1] + r[2][2] * unit[2],
            ];
            let max = transformed[0].abs().max(transformed[1].abs()).max(transformed[2].abs()).max(1e-6);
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

pub(super) fn sprite_translucent(sprite: &Sprite) -> bool {
    // 半透明判定：物品纹理基本是二值 alpha，只有玻璃等少量纹理存在中间 alpha。
    sprite.pixels.iter().any(|pixel| {
        let alpha = pixel >> 24;
        alpha > 0 && alpha < 255
    })
}
