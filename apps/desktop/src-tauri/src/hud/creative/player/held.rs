//! 护甲、手持物、头部物品与 special 模型的渲染

use std::rc::Rc;

use serde_json::Value as Json;

use super::super::geom::{self, euler, Mat3, Vec3};
use super::super::resource::{json as asset_json, strip_ns};
use super::super::{data, icons};
use super::parts::{apply_armor_pose, build_armor_parts, build_elytra_parts, part_transform, statue_parts, Pose};
use super::raster::{cube_faces, push_layer, Cube, Part, Quad};
use super::{Frame, ARMOR_TEXTURE, SKIN, SKULL_SCALE};
use crate::hud::sprite::{self, Sprite};

fn stack_def(def: u16) -> &'static data::Stack {
    &data::get().stacks[def as usize]
}

pub(super) fn item_id(def: u16) -> &'static str {
    let data = data::get();
    data.items[stack_def(def).item as usize].as_str()
}

/// 读取装备资源的某个图层（`humanoid` / `humanoid_leggings` / `wings`）。
fn equipment_layers(asset: &str, layer_type: &str, def: u16) -> Vec<(Rc<Sprite>, u32)> {
    let Some(json) = asset_json(&format!("minecraft/equipment/{}.json", strip_ns(asset))) else { return Vec::new() };
    let Some(layers) = json.pointer(&format!("/layers/{layer_type}")).and_then(Json::as_array) else { return Vec::new() };
    let dyed = stack_def(def).dyed.unwrap_or(0) as u32 & 0xFFFFFF;
    let mut out = Vec::new();
    for layer in layers {
        let Some(texture) = layer.get("texture").and_then(Json::as_str) else { continue };
        let path = format!("entity/equipment/{layer_type}/{}.png", strip_ns(texture));
        let Some(sprite) = sprite::load(&path) else { continue };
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

pub(super) fn push_armor(quads: &mut Vec<Quad>, frame: &Frame, pose: &Pose, def: Option<u16>, slot: u8) {
    let Some(def) = def else { return };
    let stack = stack_def(def);
    if stack.equip != Some(slot) {
        return;
    }
    let Some(asset) = &stack.equip_asset else { return };
    let layer_type = if slot == 2 { "humanoid_leggings" } else { "humanoid" };
    let mut parts = build_armor_parts(pose.head, slot);
    apply_armor_pose(&mut parts, slot, pose);
    for (texture, tint) in equipment_layers(asset, layer_type, def) {
        push_layer(quads, frame, &parts, &texture, ARMOR_TEXTURE, tint, false, 1.0, Vec3::ZERO);
    }
}

pub(super) fn push_elytra(quads: &mut Vec<Quad>, frame: &Frame, def: u16) {
    let stack = stack_def(def);
    let Some(asset) = &stack.equip_asset else { return };
    let parts = build_elytra_parts();
    for (texture, tint) in equipment_layers(asset, "wings", def) {
        push_layer(quads, frame, &parts, &texture, ARMOR_TEXTURE, tint, false, 1.0, Vec3::new(0.0, 0.0, 0.125));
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
        let matrices: Vec<(Mat3, Vec3, f32)> = (0..parts.len()).map(|index| part_transform(&parts, index)).collect();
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
                        let world = head_rot.apply(rotation.apply(local.scale(*scale)).add(*translation));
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
                    });
                }
            }
        }
        return;
    }
    if stack.equip_asset.is_some() {
        return;
    }
    let Some(item_quads) = icons::display_quads(def, "head", false) else { return };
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
        });
    }
}

/// 骷髅/头颅模型；返回 (纹理, 纹理尺寸, 是否半透明, 部件)。
fn skull_layer(id: &str) -> Option<(Rc<Sprite>, (f32, f32), bool, Vec<Part>)> {
    let head = |cubes: Vec<Cube>| vec![Part::new(Vec3::ZERO, Mat3::identity(), None, cubes)];
    match id {
        "minecraft:player_head" => {
            let texture = sprite::load(&format!("{SKIN}.png"))?;
            let parts = head(vec![
                Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), 0.0, false),
                Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (32.0, 0.0), 0.25, false),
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
    Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), 0.0, false)
}

fn piglin_head_parts() -> Vec<Part> {
    let head = Part::new(
        Vec3::ZERO,
        Mat3::identity(),
        None,
        vec![
            Cube::new(Vec3::new(-5.0, -8.0, -4.0), Vec3::new(10.0, 8.0, 8.0), (0.0, 0.0), 0.0, false),
            Cube::new(Vec3::new(-2.0, -4.0, -5.0), Vec3::new(4.0, 4.0, 1.0), (31.0, 1.0), 0.0, false),
            Cube::new(Vec3::new(2.0, -2.0, -5.0), Vec3::new(1.0, 2.0, 1.0), (2.0, 4.0), 0.0, false),
            Cube::new(Vec3::new(-3.0, -2.0, -5.0), Vec3::new(1.0, 2.0, 1.0), (2.0, 0.0), 0.0, false),
        ],
    );
    vec![
        head,
        Part::new(
            Vec3::new(4.5, -6.0, 0.0),
            Mat3::rotate_z(-0.7),
            Some(0),
            vec![Cube::new(Vec3::new(0.0, 0.0, -2.0), Vec3::new(1.0, 5.0, 4.0), (51.0, 6.0), 0.0, false)],
        ),
        Part::new(
            Vec3::new(-4.5, -6.0, 0.0),
            Mat3::rotate_z(0.7),
            Some(0),
            vec![Cube::new(Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 5.0, 4.0), (39.0, 6.0), 0.0, false)],
        ),
    ]
}

fn dragon_head_parts() -> Vec<Part> {
    let mut head = Part::new(
        Vec3::new(0.0, -7.986666 * 0.75, 0.0),
        Mat3::identity(),
        None,
        vec![
            Cube::new(Vec3::new(-6.0, -1.0, -24.0), Vec3::new(12.0, 5.0, 16.0), (176.0, 44.0), 0.0, false),
            Cube::new(Vec3::new(-8.0, -8.0, -10.0), Vec3::new(16.0, 16.0, 16.0), (112.0, 30.0), 0.0, false),
            Cube::new(Vec3::new(-5.0, -12.0, -4.0), Vec3::new(2.0, 4.0, 6.0), (0.0, 0.0), 0.0, true),
            Cube::new(Vec3::new(-5.0, -3.0, -22.0), Vec3::new(2.0, 2.0, 4.0), (112.0, 0.0), 0.0, true),
            Cube::new(Vec3::new(3.0, -12.0, -4.0), Vec3::new(2.0, 4.0, 6.0), (0.0, 0.0), 0.0, false),
            Cube::new(Vec3::new(3.0, -3.0, -22.0), Vec3::new(2.0, 2.0, 4.0), (112.0, 0.0), 0.0, false),
        ],
    );
    head.scale = 0.75;
    let jaw = Part::new(
        Vec3::new(0.0, 4.0, -8.0),
        Mat3::rotate_x(0.2),
        Some(0),
        vec![Cube::new(Vec3::new(-6.0, 0.0, -16.0), Vec3::new(12.0, 4.0, 16.0), (176.0, 65.0), 0.0, false)],
    );
    vec![head, jaw]
}

/// 手持物：`ItemInHandLayer` 的手部变换 + 物品的第三人称显示变换。
pub(super) fn push_held_item(quads: &mut Vec<Quad>, frame: &Frame, skin_parts: &[Part], def: u16, left_hand: bool) {
    let (rotation, translation) = hand_transform(skin_parts, left_hand);
    let context = if left_hand { "thirdperson_lefthand" } else { "thirdperson_righthand" };
    // 26.3 的 special 3D 模型（三叉戟/头颅/箱子/潜影盒/旗帜/雕像/潮涌核心/陶罐）。
    if push_special_item(quads, frame, rotation, translation, def, context, left_hand) {
        return;
    }
    if item_id(def) == "minecraft:shield" {
        push_shield(quads, frame, rotation, translation, left_hand);
        return;
    }
    let Some(item_quads) = icons::display_quads(def, context, left_hand) else { return };
    for quad in item_quads {
        let mut positions = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let world = rotation.apply(to_vec(quad.positions[index])).add(translation);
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
        });
    }
}

/// `translateToHand` + `ItemInHandLayer` 的固定旋转与偏移。
fn hand_transform(skin_parts: &[Part], left_hand: bool) -> (Mat3, Vec3) {
    // slim 手臂在 x 上偏移 0.5 像素。
    let arm_index = if left_hand { 6 } else { 4 };
    let (arm_rotation, arm_translation, _) = part_transform(skin_parts, arm_index);
    let offset = if left_hand { -0.5 } else { 0.5 } / 16.0;
    let arm_translation = arm_translation.add(Vec3::new(offset, 0.0, 0.0));
    let turn = Mat3::rotate_x(-std::f32::consts::FRAC_PI_2).mul(Mat3::rotate_y(std::f32::consts::PI));
    let hand_offset = Vec3::new(if left_hand { -1.0 } else { 1.0 } / 16.0, 2.0 / 16.0, -10.0 / 16.0);
    let rotation = arm_rotation.mul(turn);
    let translation = arm_translation.add(arm_rotation.apply(turn.apply(hand_offset)));
    (rotation, translation)
}

fn push_shield(quads: &mut Vec<Quad>, frame: &Frame, hand_rotation: Mat3, hand_translation: Vec3, left_hand: bool) {
    let Some(texture) = sprite::load("entity/shield/shield_base_nopattern.png") else { return };
    let (display_rotation, display_translation) = if left_hand {
        (Mat3::rotate_y(-std::f32::consts::FRAC_PI_2), Vec3::new(-10.0, 6.0, 12.0).scale(1.0 / 16.0))
    } else {
        (Mat3::rotate_y(std::f32::consts::FRAC_PI_2), Vec3::new(10.0, 6.0, -4.0).scale(1.0 / 16.0))
    };
    let special = Mat3::scale_xyz(1.0, -1.0, -1.0);
    let cubes = [
        Cube::new(Vec3::new(-6.0, -11.0, -2.0), Vec3::new(12.0, 22.0, 1.0), (0.0, 0.0), 0.0, false),
        Cube::new(Vec3::new(-1.0, -3.0, -1.0), Vec3::new(2.0, 6.0, 6.0), (26.0, 0.0), 0.0, false),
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
                let local = display_rotation.apply(local.sub(Vec3::new(0.5, 0.5, 0.5))).add(display_translation);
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
            });
        }
    }
}
fn to_vec(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}

pub(super) struct SpecialLayer {
    texture: Rc<Sprite>,
    tint: u32,
    /// 该层贴图尺寸；None 用 spec 的 tex_size。
    tex_size: Option<(f32, f32)>,
    parts: Vec<Part>,
}

/// 一个 special 3D 模型的渲染数据。
pub(super) struct SpecialSpec {
    tex_size: (f32, f32),
    translucent: bool,
    layers: Vec<SpecialLayer>,
}

fn push_special_item(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    hand_rotation: Mat3,
    hand_translation: Vec3,
    def: u16,
    context: &str,
    left_hand: bool,
) -> bool {
    let Some(special) = icons::special_held_model(def, context) else { return false };
    let Some(spec) = special_model_spec(&special) else { return false };
    let Some(display) = icons::display_matrix(&special.base, context, left_hand) else { return false };
    let matrix = geom::mul(&display, &special.local);
    for layer in &spec.layers {
        let tex_size = layer.tex_size.unwrap_or(spec.tex_size);
        let matrices: Vec<(Mat3, Vec3, f32)> = (0..layer.parts.len()).map(|index| part_transform(&layer.parts, index)).collect();
        for (part, (rotation, translation, scale)) in layer.parts.iter().zip(matrices.iter()) {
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
                        let world = geom::transform_point(&matrix, [world.x, world.y, world.z]);
                        let world = hand_rotation.apply(to_vec(world)).add(hand_translation);
                        positions[index] = frame.project(world);
                    }
                    let normal = rotation.apply(face.normal);
                    let normal = geom::normal_of(&matrix, [normal.x, normal.y, normal.z]);
                    let normal = hand_rotation.apply(to_vec(normal));
                    quads.push(Quad {
                        positions,
                        uvs: face.uvs,
                        shade: frame.shade(normal),
                        tint: layer.tint,
                        texture: layer.texture.clone(),
                        translucent: spec.translucent,
                        cull: true,
                    });
                }
            }
        }
    }
    true
}

/// 26.3 `DyeColor` 的 diffuse 颜色（旗帜旗面 tint 用）。
fn dye_color(name: &str) -> u32 {
    match name {
        "orange" => 0xF9801D,
        "magenta" => 0xC74EBD,
        "light_blue" => 0x3AB3DA,
        "yellow" => 0xFED83D,
        "lime" => 0x80C71F,
        "pink" => 0xF38BAA,
        "gray" => 0x474F52,
        "light_gray" => 0x9D9D97,
        "cyan" => 0x169C9C,
        "purple" => 0x8932B8,
        "blue" => 0x3C44AA,
        "brown" => 0x835432,
        "green" => 0x5E7C16,
        "red" => 0xB02E26,
        "black" => 0x1D1D21,
        _ => 0xF9FFFE,
    }
}

/// 按 special 模型类型构建几何与贴图。
pub(super) fn special_model_spec(special: &icons::SpecialHeld) -> Option<SpecialSpec> {
    let params = &special.params;
    let id = |key: &str| params.get(key).and_then(Json::as_str).unwrap_or("").to_string();
    match special.kind.as_str() {
        "minecraft:trident" => Some(SpecialSpec {
            tex_size: (32.0, 32.0),
            translucent: false,
            layers: vec![SpecialLayer {
                texture: sprite::load("entity/trident/trident.png")?,
                tint: 0xFFFFFF,
                tex_size: None,
                parts: vec![Part::new(
                    Vec3::ZERO,
                    Mat3::identity(),
                    None,
                    vec![
                        Cube::new(Vec3::new(-0.5, 2.0, -0.5), Vec3::new(1.0, 25.0, 1.0), (0.0, 6.0), 0.0, false),
                        Cube::new(Vec3::new(-1.5, 0.0, -0.5), Vec3::new(3.0, 2.0, 1.0), (4.0, 0.0), 0.0, false),
                        Cube::new(Vec3::new(-2.5, -3.0, -0.5), Vec3::new(1.0, 4.0, 1.0), (4.0, 3.0), 0.0, false),
                        Cube::new(Vec3::new(-0.5, -4.0, -0.5), Vec3::new(1.0, 4.0, 1.0), (0.0, 0.0), 0.0, false),
                        Cube::new(Vec3::new(1.5, -3.0, -0.5), Vec3::new(1.0, 4.0, 1.0), (4.0, 3.0), 0.0, true),
                    ],
                )],
            }],
        }),
        "minecraft:head" | "minecraft:player_head" => {
            let skull_id = if special.kind == "minecraft:player_head" {
                "minecraft:player_head"
            } else {
                match id("kind").as_str() {
                    "skeleton" => "minecraft:skeleton_skull",
                    "wither_skeleton" => "minecraft:wither_skeleton_skull",
                    "zombie" => "minecraft:zombie_head",
                    "creeper" => "minecraft:creeper_head",
                    "piglin" => "minecraft:piglin_head",
                    "dragon" => "minecraft:dragon_head",
                    _ => return None,
                }
            };
            let (texture, tex_size, translucent, parts) = skull_layer(skull_id)?;
            Some(SpecialSpec { tex_size, translucent, layers: vec![SpecialLayer { texture, tint: 0xFFFFFF, tex_size: None, parts }] })
        }
        "minecraft:chest" => {
            let texture = id("texture");
            let name = texture.strip_prefix("minecraft:").unwrap_or(&texture);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![SpecialLayer {
                    texture: sprite::load(&format!("entity/chest/{name}.png"))?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: vec![Part::new(
                        Vec3::ZERO,
                        Mat3::identity(),
                        None,
                        vec![
                            Cube::new(Vec3::new(1.0, 0.0, 1.0), Vec3::new(14.0, 10.0, 14.0), (0.0, 19.0), 0.0, false),
                            Cube::new(Vec3::new(1.0, 9.0, 1.0), Vec3::new(14.0, 5.0, 14.0), (0.0, 0.0), 0.0, false),
                            Cube::new(Vec3::new(7.0, 7.0, 15.0), Vec3::new(2.0, 4.0, 1.0), (0.0, 0.0), 0.0, false),
                        ],
                    )],
                }],
            })
        }
        "minecraft:shulker_box" => {
            let texture = id("texture");
            let name = texture.strip_prefix("minecraft:").unwrap_or(&texture);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![SpecialLayer {
                    texture: sprite::load(&format!("entity/shulker/{name}.png"))?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: vec![Part::new(
                        Vec3::ZERO,
                        Mat3::identity(),
                        None,
                        vec![
                            Cube::new(Vec3::new(-8.0, 8.0, -8.0), Vec3::new(16.0, 12.0, 16.0), (0.0, 0.0), 0.0, false),
                            Cube::new(Vec3::new(-8.0, 16.0, -8.0), Vec3::new(16.0, 8.0, 16.0), (0.0, 28.0), 0.0, false),
                        ],
                    )],
                }],
            })
        }
        "minecraft:conduit" => Some(SpecialSpec {
            tex_size: (32.0, 16.0),
            translucent: false,
            layers: vec![SpecialLayer {
                texture: sprite::load("entity/conduit/base.png")?,
                tint: 0xFFFFFF,
                tex_size: None,
                parts: vec![Part::new(
                    Vec3::ZERO,
                    Mat3::identity(),
                    None,
                    vec![Cube::new(Vec3::new(-3.0, -3.0, -3.0), Vec3::new(6.0, 6.0, 6.0), (0.0, 0.0), 0.0, false)],
                )],
            }],
        }),
        "minecraft:banner" => {
            let pole = Part::new(
                Vec3::ZERO,
                Mat3::identity(),
                None,
                vec![Cube::new(Vec3::new(-1.0, -42.0, -1.0), Vec3::new(2.0, 42.0, 2.0), (44.0, 0.0), 0.0, false)],
            );
            let bar = Part::new(
                Vec3::ZERO,
                Mat3::identity(),
                None,
                vec![Cube::new(Vec3::new(-10.0, -44.0, -1.0), Vec3::new(20.0, 2.0, 2.0), (0.0, 42.0), 0.0, false)],
            );
            let flag = |rotation: Mat3| {
                Part::new(
                    Vec3::new(0.0, -44.0, 0.0),
                    rotation,
                    None,
                    vec![Cube::new(Vec3::new(-10.0, 0.0, -2.0), Vec3::new(20.0, 40.0, 1.0), (0.0, 0.0), 0.0, false)],
                )
            };
            let tilt = Mat3::rotate_x(-0.0025 * std::f32::consts::PI);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![
                    SpecialLayer {
                        texture: sprite::load("entity/banner/banner_base.png")?,
                        tint: 0xFFFFFF,
                        tex_size: None,
                        parts: vec![pole, bar, flag(tilt)],
                    },
                    SpecialLayer {
                        texture: sprite::load("entity/banner/base.png")?,
                        tint: dye_color(&id("color")),
                        tex_size: None,
                        parts: vec![flag(tilt)],
                    },
                ],
            })
        }
        "minecraft:copper_golem_statue" => {
            let texture = id("texture");
            let name = texture
                .strip_prefix("minecraft:")
                .unwrap_or(&texture)
                .strip_prefix("textures/")
                .unwrap_or(&texture);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![SpecialLayer {
                    texture: sprite::load(name)?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: statue_parts(&id("pose"))?,
                }],
            })
        }
        "minecraft:decorated_pot" => Some(SpecialSpec {
            tex_size: (32.0, 32.0),
            translucent: false,
            layers: vec![
                SpecialLayer {
                    texture: sprite::load("entity/decorated_pot/decorated_pot_base.png")?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: vec![
                        Part::new(
                            Vec3::new(0.0, 37.0, 16.0),
                            euler(std::f32::consts::PI, 0.0, 0.0),
                            None,
                            vec![
                                Cube::new(Vec3::new(4.0, 17.0, 4.0), Vec3::new(8.0, 3.0, 8.0), (0.0, 0.0), -0.1, false),
                                Cube::new(Vec3::new(5.0, 20.0, 5.0), Vec3::new(6.0, 1.0, 6.0), (0.0, 5.0), 0.2, false),
                            ],
                        ),
                        Part::new(
                            Vec3::new(1.0, 16.0, 1.0),
                            Mat3::identity(),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 0.0, 14.0), (-14.0, 13.0), 0.0, false)],
                        ),
                        Part::new(
                            Vec3::new(1.0, 0.0, 1.0),
                            Mat3::identity(),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 0.0, 14.0), (-14.0, 13.0), 0.0, false)],
                        ),
                    ],
                },
                SpecialLayer {
                    texture: sprite::load("entity/decorated_pot/decorated_pot_side.png")?,
                    tint: 0xFFFFFF,
                    tex_size: Some((16.0, 16.0)),
                    parts: vec![
                        Part::new(
                            Vec3::new(1.0, 16.0, 15.0),
                            euler(std::f32::consts::PI, 0.0, 0.0),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(15.0, 16.0, 1.0),
                            euler(0.0, 0.0, std::f32::consts::PI),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(1.0, 16.0, 1.0),
                            euler(0.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(15.0, 16.0, 15.0),
                            euler(0.0, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                    ],
                },
            ],
        }),
        _ => None,
    }
}


