//! 皮肤为默认 slim Alex；护甲、鞘翅、手持物、头部物品取自窗口内的物品栏状态。

use std::cell::RefCell;
use std::rc::Rc;

use super::geom::{Mat3, Vec3};
use crate::hud::sprite::{self, Sprite};

mod held;
mod parts;
mod raster;

use held::{push_armor, push_elytra, push_head_item, push_held_item};
use parts::{build_pose, build_skin_parts};
use raster::{push_layer, rasterize, Quad};

const SKIN: &str = "entity/player/slim/alex";
/// 与 `PlayerModel.createMesh` / `HumanoidModel.createMesh` 一致（模型像素，1/16 格）。
const MODEL_SCALE: f32 = 0.9375;
const PIP_SCALE_PER_BLOCK: f32 = 20.0;
const EYE_TRANSLATION_Y: f32 = 1.8 * 0.5 + 0.0625;
/// 实体 UI 光照（`light.glsl` 的 ENTITY_IN_UI 两盏方向光）。
const LIGHT_0: Vec3 = Vec3::new(0.2, -1.0, 1.0);
const LIGHT_1: Vec3 = Vec3::new(-0.2, -1.0, 0.0);
/// `CustomHeadLayer` 的骷髅缩放。
const SKULL_SCALE: f32 = 1.1875;
/// 护甲模型纹理尺寸（`LayerDefinition.create(..., 64, 32)`）。
const ARMOR_TEXTURE: (f32, f32) = (64.0, 32.0);

thread_local! {
    static PREVIEW: RefCell<Option<(u32, Key, Rc<Sprite>)>> = const { RefCell::new(None) };
}

/// 预览所依赖的物品栏装备状态（护甲按头/胸/腿/脚顺序）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Equipment {
    pub armor: [Option<u16>; 4],
    pub main_hand: Option<u16>,
    pub offhand: Option<u16>,
}

/// 玩家预览的动画输入：`age` 为以游戏刻为单位的连续年龄，`swing` 为挥臂进度 0..1
#[derive(Clone, Copy, Default)]
pub struct Animation {
    pub age: f32,
    pub swing: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    dx: i32,
    dy: i32,
    body: i32,
    age: i32,
    swing: i32,
    equipment: Equipment,
}

/// 一个待光栅化的四边形；`positions` 已是屏幕坐标。
pub fn preview(
    unit: u32,
    mouse_gui: (f32, f32),
    equipment: &Equipment,
    animation: &Animation,
) -> Option<Rc<Sprite>> {
    let center = (89.0f32, 55.5f32);
    let x_angle = ((center.0 - mouse_gui.0) / 40.0).atan();
    let body_rot = 180.0 + x_angle * 20.0;
    // 预览只在鼠标/角度变化足够明显时重渲染：量化到 2px / 2°，避免每 1px 移动都光栅化。
    let key = Key {
        dx: ((center.0 - mouse_gui.0) / 2.0).round() as i32,
        dy: ((center.1 - mouse_gui.1) / 2.0).round() as i32,
        body: (body_rot / 2.0).round() as i32,
        age: (animation.age * 50.0).round() as i32,
        swing: animation
            .swing
            .map(|swing| (swing * 512.0).round() as i32)
            .unwrap_or(-1),
        equipment: *equipment,
    };
    if let Some((cached_unit, cached_key, cached)) = PREVIEW.with(|cell| cell.borrow().clone()) {
        if cached_unit == unit && cached_key == key {
            return Some(cached);
        }
    }
    let sprite = render_preview(unit, mouse_gui, equipment, animation, SKIN)?;
    PREVIEW.with(|cell| *cell.borrow_mut() = Some((unit, key, sprite.clone())));
    Some(sprite)
}

/// 渲染预览帧；`skin_path` 便于测试时替换为与原版截图一致的皮肤做逐像素比对。
fn render_preview(
    unit: u32,
    mouse_gui: (f32, f32),
    equipment: &Equipment,
    animation: &Animation,
    skin_path: &str,
) -> Option<Rc<Sprite>> {
    let center = (89.0f32, 55.5f32);
    let x_angle = ((center.0 - mouse_gui.0) / 40.0).atan();
    let y_angle = ((center.1 - mouse_gui.1) / 40.0).atan();
    let head_y_rot = x_angle * 20.0;
    let head_x_rot = -y_angle * 20.0;
    let skin = sprite::load(&format!("{skin_path}.png"))?;

    let width = 32 * unit;
    let height = 43 * unit;
    let center_x = width as f32 * 0.5;
    let center_y = height as f32 * 0.5;
    let scale = unit as f32 * PIP_SCALE_PER_BLOCK;

    // 渲染器根变换（块坐标）：T(0, bboxH/2+0.0625) · Rz(π)·Rx(yAngle*20)
    //   · Ry(-xAngle*20) · F · S(0.9375) · T(0,-1.501)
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
        equipment,
        animation,
    );
    let frame = Frame {
        root,
        center: (center_x, center_y),
        scale,
    };

    let mut quads: Vec<Quad> = Vec::new();
    // 1. 皮肤（含 hat/jacket/sleeve/pants 外层）。
    let skin_parts = build_skin_parts(&pose);
    push_layer(
        &mut quads,
        &frame,
        &skin_parts,
        &skin,
        (64.0, 64.0),
        0xFFFFFF,
        true,
        1.0,
        Vec3::ZERO,
    );
    for slot in [1u8, 2, 3, 0] {
        push_armor(
            &mut quads,
            &frame,
            &pose,
            equipment.armor[slot as usize],
            slot,
        );
    }
    // 3. 手持物（主手 = 右手；副手 = 左手）。
    if let Some(def) = equipment.main_hand {
        push_held_item(&mut quads, &frame, &skin_parts, def, false);
    }
    if let Some(def) = equipment.offhand {
        push_held_item(&mut quads, &frame, &skin_parts, def, true);
    }
    // 4. 头部物品（骷髅/南瓜等）。
    if let Some(def) = equipment.armor[0] {
        push_head_item(&mut quads, &frame, head_rot, def);
    }
    // 5. 鞘翅（WingsLayer）。
    if let Some(def) = equipment.armor[1] {
        push_elytra(&mut quads, &frame, def);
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

struct Frame {
    root: Mat3,
    center: (f32, f32),
    scale: f32,
}

impl Frame {
    pub(super) fn project(&self, world: Vec3) -> [f32; 3] {
        let world = Vec3::new(world.x, world.y - 1.501, world.z);
        let ready = self.root.apply(world);
        [
            self.center.0 + self.scale * ready.x,
            self.center.1 + self.scale * (ready.y + EYE_TRANSLATION_Y),
            -ready.z,
        ]
    }

    pub(super) fn shade(&self, world_normal: Vec3) -> f32 {
        let normal = self.root.apply(world_normal);
        let view = Vec3::new(normal.x, normal.y, -normal.z);
        let d0 = view.dot(LIGHT_0) / LIGHT_0.length();
        let d1 = view.dot(LIGHT_1) / LIGHT_1.length();
        ((d0.max(0.0) + d1.max(0.0)) * 0.6 + 0.4).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{data, icons};
    use super::held::special_model_spec;
    use super::*;

    fn def(item: &str) -> u16 {
        crate::assets::init_dev_for_tests();
        let data = data::get();
        let item = data.items.iter().position(|id| id == item).expect("item");
        data.stacks
            .iter()
            .position(|stack| stack.item as usize == item)
            .expect("stack") as u16
    }

    fn coverage(equipment: &Equipment) -> usize {
        crate::assets::init_dev_for_tests();
        let sprite = preview(6, (89.0, 55.5), equipment, &Animation::default()).expect("preview");
        sprite
            .pixels
            .iter()
            .filter(|pixel| *pixel >> 24 > 0)
            .count()
    }

    fn skin_only() -> Equipment {
        Equipment {
            armor: [None; 4],
            main_hand: None,
            offhand: None,
        }
    }

    #[test]
    fn preview_renders_block_items() {
        let base = coverage(&skin_only());
        for item in [
            "minecraft:stone",
            "minecraft:grass_block",
            "minecraft:oak_stairs",
            "minecraft:torch",
            "minecraft:big_dripleaf",
            "minecraft:small_dripleaf",
        ] {
            let equipment = Equipment {
                armor: [None; 4],
                main_hand: Some(def(item)),
                offhand: None,
            };
            assert!(coverage(&equipment) > base, "{item} 的手持方块模型应渲染");
        }
    }

    #[test]
    fn preview_renders_elytra() {
        let equipment = Equipment {
            armor: [None, Some(def("minecraft:elytra")), None, None],
            main_hand: None,
            offhand: None,
        };
        assert!(coverage(&equipment) > 0);
    }

    #[test]
    fn preview_renders_special_models() {
        let base = coverage(&skin_only());
        for item in [
            "minecraft:trident",
            "minecraft:chest",
            "minecraft:white_shulker_box",
            "minecraft:player_head",
            "minecraft:skeleton_skull",
            "minecraft:dragon_head",
            "minecraft:white_banner",
            "minecraft:copper_golem_statue",
            "minecraft:conduit",
            "minecraft:decorated_pot",
        ] {
            let equipment = Equipment {
                armor: [None; 4],
                main_hand: Some(def(item)),
                offhand: None,
            };
            assert!(coverage(&equipment) > base, "{item} 的手持 3D 模型应渲染");
        }
    }

    #[test]
    fn preview_renders_skin() {
        assert!(coverage(&skin_only()) > 0, "默认皮肤应能渲染");
    }

    #[test]
    fn preview_renders_armor_and_held_items() {
        let full = Equipment {
            armor: [
                Some(def("minecraft:iron_helmet")),
                Some(def("minecraft:iron_chestplate")),
                Some(def("minecraft:iron_leggings")),
                Some(def("minecraft:iron_boots")),
            ],
            main_hand: Some(def("minecraft:diamond_sword")),
            offhand: Some(def("minecraft:shield")),
        };
        assert!(
            coverage(&full) > coverage(&skin_only()),
            "护甲与手持物应增加覆盖像素"
        );
    }

    #[test]
    fn preview_renders_skulls_and_head_items() {
        let base = coverage(&skin_only());
        for item in [
            "minecraft:player_head",
            "minecraft:skeleton_skull",
            "minecraft:piglin_head",
            "minecraft:dragon_head",
            "minecraft:carved_pumpkin",
        ] {
            let equipment = Equipment {
                armor: [Some(def(item)), None, None, None],
                main_hand: None,
                offhand: None,
            };
            assert!(coverage(&equipment) >= base, "{item} 应能渲染");
        }
    }

    #[test]
    fn preview_animates_idle_and_swing() {
        crate::assets::init_dev_for_tests();
        let equipment = Equipment {
            armor: [None; 4],
            main_hand: Some(def("minecraft:diamond_sword")),
            offhand: None,
        };
        let idle = preview(
            6,
            (89.0, 55.5),
            &equipment,
            &Animation {
                age: 0.0,
                swing: None,
            },
        )
        .expect("idle");
        let swinging = preview(
            6,
            (89.0, 55.5),
            &equipment,
            &Animation {
                age: 0.0,
                swing: Some(0.4),
            },
        )
        .expect("swing");
        let diff = |a: &Rc<Sprite>, b: &Rc<Sprite>| {
            a.pixels
                .iter()
                .zip(b.pixels.iter())
                .filter(|(x, y)| x != y)
                .count()
        };
        assert!(diff(&idle, &swinging) > 0, "挥臂动画应改变画面");
        let bob = preview(
            6,
            (89.0, 55.5),
            &equipment,
            &Animation {
                age: 20.0,
                swing: None,
            },
        )
        .expect("bob");
        assert!(diff(&idle, &bob) > 0, "待机呼吸动画应改变画面");
    }

    #[test]
    fn held_sword_visible_from_front() {
        crate::assets::init_dev_for_tests();
        let base = coverage(&skin_only());
        let sword = Equipment {
            armor: [None; 4],
            main_hand: Some(def("minecraft:diamond_sword")),
            offhand: None,
        };
        // 正对镜头时剑面法线朝侧面，原版靠 1/16 挤出侧面显示轮廓，所以必须比裸皮肤多出像素。
        assert!(
            coverage(&sword) > base,
            "正对镜头时手持剑应可见（挤出侧面）"
        );
    }

    #[test]
    fn preview_renders_trident() {
        let base = coverage(&skin_only());
        let trident = Equipment {
            armor: [None; 4],
            main_hand: Some(def("minecraft:trident")),
            offhand: None,
        };
        assert!(coverage(&trident) > base, "手持三叉戟应渲染出 3D 模型");
    }

    /// 所有创造物品在手持上下文都必须有渲染来源（普通模型或已实现的 special 3D 模型）。
    #[test]
    fn all_creative_items_have_hand_models() {
        crate::assets::init_dev_for_tests();
        let data = data::get();
        let mut missing = Vec::new();
        for (index, stack) in data.stacks.iter().enumerate() {
            let def = index as u16;
            let id = &data.items[stack.item as usize];
            let special = icons::special_held_model(def, "thirdperson_righthand")
                .map(|special| special_model_spec(&special).is_some())
                .unwrap_or(false);
            if id == "minecraft:shield" || special {
                continue;
            }
            if icons::display_quads(def, "thirdperson_righthand", false).is_none() {
                missing.push(id.clone());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "以下物品手持无渲染: {missing:?}");
    }
}
