//! 护甲、手持物、头部物品与 special 模型的渲染

use std::rc::Rc;

use serde_json::Value as Json;

use crate::hud::creative::data;
use crate::hud::item::icons;
use super::special::push_special_item;
use crate::hud::geom::{Mat3, Vec3};
use crate::hud::player::parts::{
    apply_armor_pose, build_armor_parts, build_elytra_parts, part_transform, Pose,
};
use crate::hud::player::{cube_faces, push_layer, Cube, Frame, Model, Part, Quad};
use crate::hud::resource::{json as asset_json, strip_ns};
use crate::hud::sprite::{self, Sprite};

/// 护甲模型纹理尺寸（`LayerDefinition.create(..., 64, 32)`）
const ARMOR_TEXTURE: (f32, f32) = (64.0, 32.0);
/// `CustomHeadLayer` 的骷髅缩放
const SKULL_SCALE: f32 = 1.1875;
/// 玩家头颅默认皮肤
const HEAD_SKIN: &str = "entity/player/wide/steve";

fn stack_def(def: u16) -> &'static data::Stack {
    &data::get().stacks[def as usize]
}

pub(super) fn item_id(def: u16) -> &'static str {
    let data = data::get();
    data.items[stack_def(def).item as usize].as_str()
}

/// 26.3 `ItemTags.SPEARS`
pub(super) fn is_spear(def: u16) -> bool {
    matches!(
        item_id(def),
        "minecraft:wooden_spear"
            | "minecraft:stone_spear"
            | "minecraft:copper_spear"
            | "minecraft:iron_spear"
            | "minecraft:golden_spear"
            | "minecraft:diamond_spear"
            | "minecraft:netherite_spear"
    )
}

/// 在共享的玩家本体之上叠加装备层
pub(super) fn push_equipment(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    pose: &Pose,
    skin_parts: &[Part],
    model: Model,
    equipment: &super::Equipment,
) {
    for slot in [1u8, 2, 3, 0] {
        push_armor(quads, frame, pose, equipment.armor[slot as usize], slot);
    }
    match &equipment.main_hand {
        Some(super::Held::Item(def)) => {
            push_held_item(quads, frame, skin_parts, model, *def, false)
        }
        Some(super::Held::File(sprite)) => {
            push_held_texture(quads, frame, skin_parts, model, sprite.clone(), false)
        }
        None => {}
    }
    match &equipment.offhand {
        Some(super::Held::Item(def)) => push_held_item(quads, frame, skin_parts, model, *def, true),
        Some(super::Held::File(sprite)) => {
            push_held_texture(quads, frame, skin_parts, model, sprite.clone(), true)
        }
        None => {}
    }
    if let Some(def) = equipment.armor[0] {
        push_head_item(quads, frame, pose.head, def);
    }
    if let Some(def) = equipment.armor[1] {
        push_elytra(quads, frame, def);
    }
}

/// 读取装备资源的某个图层（`humanoid` / `humanoid_leggings` / `wings`）。
fn equipment_layers(asset: &str, layer_type: &str, def: u16) -> Vec<(Rc<Sprite>, u32)> {
    let Some(json) = asset_json(&format!("minecraft/equipment/{}.json", strip_ns(asset))) else {
        return Vec::new();
    };
    let Some(layers) = json
        .pointer(&format!("/layers/{layer_type}"))
        .and_then(Json::as_array)
    else {
        return Vec::new();
    };
    let dyed = stack_def(def).dyed.unwrap_or(0) as u32 & 0xFFFFFF;
    let mut out = Vec::new();
    for layer in layers {
        let Some(texture) = layer.get("texture").and_then(Json::as_str) else {
            continue;
        };
        let path = format!("entity/equipment/{layer_type}/{}.png", strip_ns(texture));
        let Some(sprite) = sprite::load(&path) else {
            continue;
        };
        let undyed = layer
            .pointer("/dyeable/color_when_undyed")
            .and_then(Json::as_i64)
            .map(|color| color as u32 & 0xFFFFFF);
        let tint = match undyed {
            Some(_) if dyed != 0 => dyed,
            Some(undyed) => undyed,
            None => 0xFFFFFF,
        };
        out.push((sprite, tint));
    }
    out
}

pub(super) fn push_armor(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    pose: &Pose,
    def: Option<u16>,
    slot: u8,
) {
    let Some(def) = def else { return };
    let stack = stack_def(def);
    if stack.equip != Some(slot) {
        return;
    }
    let Some(asset) = &stack.equip_asset else {
        return;
    };
    let layer_type = if slot == 2 {
        "humanoid_leggings"
    } else {
        "humanoid"
    };
    let mut parts = build_armor_parts(pose.head, slot);
    apply_armor_pose(&mut parts, slot, pose);
    for (texture, tint) in equipment_layers(asset, layer_type, def) {
        push_layer(
            quads,
            frame,
            &parts,
            &texture,
            ARMOR_TEXTURE,
            tint,
            false,
            1.0,
            Vec3::ZERO,
        );
    }
}

pub(super) fn push_elytra(quads: &mut Vec<Quad>, frame: &Frame, def: u16) {
    let stack = stack_def(def);
    let Some(asset) = &stack.equip_asset else {
        return;
    };
    let parts = build_elytra_parts();
    for (texture, tint) in equipment_layers(asset, "wings", def) {
        push_layer(
            quads,
            frame,
            &parts,
            &texture,
            ARMOR_TEXTURE,
            tint,
            false,
            1.0,
            Vec3::new(0.0, 0.0, 0.125),
        );
    }
}

/// 头部装备：骷髅/头颅用骷髅模型，护甲用护甲层，其余用 `HEAD` 显示上下文的物品模型。
pub(super) fn push_head_item(quads: &mut Vec<Quad>, frame: &Frame, head_rot: Mat3, def: u16) {
    let stack = stack_def(def);
    if stack.equip != Some(0) {
        return;
    }
    let id = item_id(def);
    if let Some((texture, tex_size, translucent, parts)) = skull_layer(id) {
        // translateToHead 已把玩家头部旋转应用到骷髅模型上，再按 1.1875 缩放。
        let matrices: Vec<(Mat3, Vec3, f32)> = (0..parts.len())
            .map(|index| part_transform(&parts, index))
            .collect();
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
                        let world =
                            head_rot.apply(rotation.apply(local.scale(*scale)).add(*translation));
                        positions[index] = frame.project(world.scale(SKULL_SCALE));
                    }
                    quads.push(Quad {
                        positions,
                        uvs: face.uvs,
                        shade: frame.shade(head_rot.apply(rotation.apply(face.normal))),
                        tint: 0xFFFFFF,
                        texture: texture.clone(),
                        translucent,
                        cull: false,
                        conservative: false,
                    });
                }
            }
        }
        return;
    }
    if stack.equip_asset.is_some() {
        return;
    }
    let Some(item_quads) = icons::display_quads(def, "head", false) else {
        return;
    };
    let to_head = Mat3::rotate_y(std::f32::consts::PI).mul(Mat3::scale_xyz(0.625, -0.625, -0.625));
    let offset = Vec3::new(0.0, -0.25, 0.0);
    for quad in item_quads {
        let mut positions = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let point = to_head.apply(to_vec(quad.positions[index])).add(offset);
            let world = head_rot.apply(point);
            positions[index] = frame.project(world);
        }
        let normal = head_rot.apply(to_head.apply(to_vec(quad.normal)));
        quads.push(Quad {
            positions,
            uvs: quad.uvs,
            shade: frame.shade(normal),
            tint: quad.tint,
            texture: quad.texture,
            translucent: quad.translucent,
            // `CustomHeadLayer` 的负缩放使环绕方向与手持物相反，这里交给深度测试取近面。
            cull: false,
            conservative: quad.conservative,
        });
    }
}

/// 骷髅/头颅模型；返回 (纹理, 纹理尺寸, 是否半透明, 部件)。
pub(super) fn skull_layer(id: &str) -> Option<(Rc<Sprite>, (f32, f32), bool, Vec<Part>)> {
    let head = |cubes: Vec<Cube>| vec![Part::new(Vec3::ZERO, Mat3::identity(), None, cubes)];
    match id {
        "minecraft:player_head" => {
            let texture = sprite::load(&format!("{HEAD_SKIN}.png"))?;
            let parts = head(vec![
                Cube::new(
                    Vec3::new(-4.0, -8.0, -4.0),
                    Vec3::new(8.0, 8.0, 8.0),
                    (0.0, 0.0),
                    0.0,
                    false,
                ),
                Cube::new(
                    Vec3::new(-4.0, -8.0, -4.0),
                    Vec3::new(8.0, 8.0, 8.0),
                    (32.0, 0.0),
                    0.25,
                    false,
                ),
            ]);
            Some((texture, (64.0, 64.0), true, parts))
        }
        "minecraft:skeleton_skull" => {
            let texture = sprite::load("entity/skeleton/skeleton.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:wither_skeleton_skull" => {
            let texture = sprite::load("entity/skeleton/wither_skeleton.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:zombie_head" => {
            let texture = sprite::load("entity/zombie/zombie.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:creeper_head" => {
            let texture = sprite::load("entity/creeper/creeper.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:piglin_head" => {
            let texture = sprite::load("entity/piglin/piglin.png")?;
            Some((texture, (64.0, 64.0), false, piglin_head_parts()))
        }
        "minecraft:dragon_head" => {
            let texture = sprite::load("entity/enderdragon/dragon.png")?;
            Some((texture, (256.0, 256.0), false, dragon_head_parts()))
        }
        _ => None,
    }
}

fn head_cube() -> Cube {
    Cube::new(
        Vec3::new(-4.0, -8.0, -4.0),
        Vec3::new(8.0, 8.0, 8.0),
        (0.0, 0.0),
        0.0,
        false,
    )
}

fn piglin_head_parts() -> Vec<Part> {
    let head = Part::new(
        Vec3::ZERO,
        Mat3::identity(),
        None,
        vec![
            Cube::new(
                Vec3::new(-5.0, -8.0, -4.0),
                Vec3::new(10.0, 8.0, 8.0),
                (0.0, 0.0),
                0.0,
                false,
            ),
            Cube::new(
                Vec3::new(-2.0, -4.0, -5.0),
                Vec3::new(4.0, 4.0, 1.0),
                (31.0, 1.0),
                0.0,
                false,
            ),
            Cube::new(
                Vec3::new(2.0, -2.0, -5.0),
                Vec3::new(1.0, 2.0, 1.0),
                (2.0, 4.0),
                0.0,
                false,
            ),
            Cube::new(
                Vec3::new(-3.0, -2.0, -5.0),
                Vec3::new(1.0, 2.0, 1.0),
                (2.0, 0.0),
                0.0,
                false,
            ),
        ],
    );
    vec![
        head,
        Part::new(
            Vec3::new(4.5, -6.0, 0.0),
            Mat3::rotate_z(-0.7),
            Some(0),
            vec![Cube::new(
                Vec3::new(0.0, 0.0, -2.0),
                Vec3::new(1.0, 5.0, 4.0),
                (51.0, 6.0),
                0.0,
                false,
            )],
        ),
        Part::new(
            Vec3::new(-4.5, -6.0, 0.0),
            Mat3::rotate_z(0.7),
            Some(0),
            vec![Cube::new(
                Vec3::new(-1.0, 0.0, -2.0),
                Vec3::new(1.0, 5.0, 4.0),
                (39.0, 6.0),
                0.0,
                false,
            )],
        ),
    ]
}

fn dragon_head_parts() -> Vec<Part> {
    let mut head = Part::new(
        Vec3::new(0.0, -7.986666 * 0.75, 0.0),
        Mat3::identity(),
        None,
        vec![
            Cube::new(
                Vec3::new(-6.0, -1.0, -24.0),
                Vec3::new(12.0, 5.0, 16.0),
                (176.0, 44.0),
                0.0,
                false,
            ),
            Cube::new(
                Vec3::new(-8.0, -8.0, -10.0),
                Vec3::new(16.0, 16.0, 16.0),
                (112.0, 30.0),
                0.0,
                false,
            ),
            Cube::new(
                Vec3::new(-5.0, -12.0, -4.0),
                Vec3::new(2.0, 4.0, 6.0),
                (0.0, 0.0),
                0.0,
                true,
            ),
            Cube::new(
                Vec3::new(-5.0, -3.0, -22.0),
                Vec3::new(2.0, 2.0, 4.0),
                (112.0, 0.0),
                0.0,
                true,
            ),
            Cube::new(
                Vec3::new(3.0, -12.0, -4.0),
                Vec3::new(2.0, 4.0, 6.0),
                (0.0, 0.0),
                0.0,
                false,
            ),
            Cube::new(
                Vec3::new(3.0, -3.0, -22.0),
                Vec3::new(2.0, 2.0, 4.0),
                (112.0, 0.0),
                0.0,
                false,
            ),
        ],
    );
    head.scale = 0.75;
    let jaw = Part::new(
        Vec3::new(0.0, 4.0, -8.0),
        Mat3::rotate_x(0.2),
        Some(0),
        vec![Cube::new(
            Vec3::new(-6.0, 0.0, -16.0),
            Vec3::new(12.0, 4.0, 16.0),
            (176.0, 65.0),
            0.0,
            false,
        )],
    );
    vec![head, jaw]
}

/// 手持物：`ItemInHandLayer` 的手部变换 + 物品的第三人称显示变换。
pub(super) fn push_held_item(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    skin_parts: &[Part],
    model: Model,
    def: u16,
    left_hand: bool,
) {
    let (rotation, translation) = hand_transform(skin_parts, model, left_hand);
    let context = if left_hand {
        "thirdperson_lefthand"
    } else {
        "thirdperson_righthand"
    };
    // 26.3 的 special 3D 模型（三叉戟/头颅/箱子/潜影盒/旗帜/雕像/潮涌核心/陶罐）。
    if push_special_item(quads, frame, rotation, translation, def, context, left_hand) {
        return;
    }
    if item_id(def) == "minecraft:shield" {
        push_shield(quads, frame, rotation, translation, left_hand);
        return;
    }
    let Some(item_quads) = icons::display_quads(def, context, left_hand) else {
        return;
    };
    for quad in item_quads {
        let mut positions = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let world = rotation
                .apply(to_vec(quad.positions[index]))
                .add(translation);
            positions[index] = frame.project(world);
        }
        let normal = rotation.apply(to_vec(quad.normal));
        quads.push(Quad {
            positions,
            uvs: quad.uvs,
            shade: frame.shade(normal),
            tint: quad.tint,
            texture: quad.texture,
            translucent: quad.translucent,
            // generated 薄片（cull=false）交给深度测试；方块模型按原版剔除，避免零厚度面双面重叠。
            cull: quad.cull,
            conservative: quad.conservative,
        });
    }
}

/// 文件图标按原版 generated 2D 物品的 extruded 几何握在手里
fn push_held_texture(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    skin_parts: &[Part],
    model: Model,
    texture: Rc<Sprite>,
    left_hand: bool,
) {
    let Some(template) = generated_template() else {
        return;
    };
    let (rotation, translation) = hand_transform(skin_parts, model, left_hand);
    let context = if left_hand {
        "thirdperson_lefthand"
    } else {
        "thirdperson_righthand"
    };
    let Some(item_quads) = icons::display_icon(template, context, left_hand, &texture) else {
        return;
    };
    for quad in item_quads {
        let mut positions = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let world = rotation
                .apply(to_vec(quad.positions[index]))
                .add(translation);
            positions[index] = frame.project(world);
        }
        let normal = rotation.apply(to_vec(quad.normal));
        quads.push(Quad {
            positions,
            uvs: quad.uvs,
            shade: frame.shade(normal),
            tint: 0xFFFFFF,
            texture: texture.clone(),
            translucent: quad.translucent,
            cull: false,
            conservative: quad.conservative,
        });
    }
}

/// 用一张标准 generated 物品的模型几何作为 2D 手持模板。
fn generated_template() -> Option<u16> {
    static TEMPLATE: std::sync::OnceLock<Option<u16>> = std::sync::OnceLock::new();
    *TEMPLATE.get_or_init(|| {
        let data = data::get();
        let item = data.items.iter().position(|id| id == "minecraft:paper")?;
        data.stacks
            .iter()
            .position(|stack| stack.item as usize == item)
            .map(|def| def as u16)
    })
}

/// `translateToHand` + `ItemInHandLayer` 的固定旋转与偏移。
fn hand_transform(skin_parts: &[Part], model: Model, left_hand: bool) -> (Mat3, Vec3) {
    // slim 手臂在 x 上偏移 0.5 像素
    let arm_index = if left_hand { 6 } else { 4 };
    let (arm_rotation, arm_translation, _) = part_transform(skin_parts, arm_index);
    let offset = match model {
        Model::Slim if left_hand => -0.5 / 16.0,
        Model::Slim => 0.5 / 16.0,
        Model::Wide => 0.0,
    };
    let arm_translation = arm_translation.add(Vec3::new(offset, 0.0, 0.0));
    let turn =
        Mat3::rotate_x(-std::f32::consts::FRAC_PI_2).mul(Mat3::rotate_y(std::f32::consts::PI));
    let hand_offset = Vec3::new(
        if left_hand { -1.0 } else { 1.0 } / 16.0,
        2.0 / 16.0,
        -10.0 / 16.0,
    );
    let rotation = arm_rotation.mul(turn);
    let translation = arm_translation.add(arm_rotation.apply(turn.apply(hand_offset)));
    (rotation, translation)
}

fn push_shield(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    hand_rotation: Mat3,
    hand_translation: Vec3,
    left_hand: bool,
) {
    let Some(texture) = sprite::load("entity/shield/shield_base_nopattern.png") else {
        return;
    };
    let (display_rotation, display_translation) = if left_hand {
        (
            Mat3::rotate_y(-std::f32::consts::FRAC_PI_2),
            Vec3::new(-10.0, 6.0, 12.0).scale(1.0 / 16.0),
        )
    } else {
        (
            Mat3::rotate_y(std::f32::consts::FRAC_PI_2),
            Vec3::new(10.0, 6.0, -4.0).scale(1.0 / 16.0),
        )
    };
    let special = Mat3::scale_xyz(1.0, -1.0, -1.0);
    let cubes = [
        Cube::new(
            Vec3::new(-6.0, -11.0, -2.0),
            Vec3::new(12.0, 22.0, 1.0),
            (0.0, 0.0),
            0.0,
            false,
        ),
        Cube::new(
            Vec3::new(-1.0, -3.0, -1.0),
            Vec3::new(2.0, 6.0, 6.0),
            (26.0, 0.0),
            0.0,
            false,
        ),
    ];
    for cube in &cubes {
        for face in cube_faces(cube, (64.0, 64.0)) {
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let local = Vec3::new(
                    face.positions[index].x / 16.0,
                    face.positions[index].y / 16.0,
                    face.positions[index].z / 16.0,
                );
                let local = special.apply(local);
                let local = display_rotation
                    .apply(local.sub(Vec3::new(0.5, 0.5, 0.5)))
                    .add(display_translation);
                let world = hand_rotation.apply(local).add(hand_translation);
                positions[index] = frame.project(world);
            }
            let normal = hand_rotation.apply(display_rotation.apply(special.apply(face.normal)));
            quads.push(Quad {
                positions,
                uvs: face.uvs,
                shade: frame.shade(normal),
                tint: 0xFFFFFF,
                texture: texture.clone(),
                translucent: false,
                cull: false,
                conservative: false,
            });
        }
    }
}
pub(super) fn to_vec(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}
