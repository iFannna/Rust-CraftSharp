//! 创造物品栏的装备层：护甲、鞘翅、手持物与头部物品。
//! 玩家本体由 `hud::player` 渲染，这里只叠加物品。

mod held;
mod special;

use std::rc::Rc;

use super::layout::{Layout, Rect};
use super::screen::Screen;
use crate::hud::player::{self, Animation, Extras, Frame, Hands, Model, Part, Pose, Quad, Spec};
use crate::hud::sprite::Sprite;

/// 手上的东西：创造物品用原版模型，桌面文件用图标贴图按 2D 物品渲染。
#[derive(Clone)]
pub enum Held {
    Item(u16),
    File(Rc<Sprite>),
}

/// 预览所依赖的装备状态（护甲按头/胸/腿/脚顺序）。
#[derive(Clone)]
pub struct Equipment {
    pub armor: [Option<u16>; 4],
    pub main_hand: Option<Held>,
    pub offhand: Option<Held>,
}

impl Equipment {
    pub fn new(
        armor: [Option<u16>; 4],
        main_hand: Option<Held>,
        offhand: Option<Held>,
    ) -> Equipment {
        Equipment {
            armor,
            main_hand,
            offhand,
        }
    }

    /// 独立创造窗口没有 HUD 选中格，主手沿用快捷栏第 1 格。
    /// 物品栏窗口里的创造样式会先用 `set_main_hand` 指定选中格。
    fn of(screen: &Screen) -> Equipment {
        let inventory = &screen.menu.inventory;
        let main = main_hand_override()
            .unwrap_or_else(|| inventory.hotbar[0].map(|stack| Held::Item(stack.def)));
        Equipment::new(
            [
                inventory.armor[0].map(|stack| stack.def),
                inventory.armor[1].map(|stack| stack.def),
                inventory.armor[2].map(|stack| stack.def),
                inventory.armor[3].map(|stack| stack.def),
            ],
            main,
            offhand_override()
                .unwrap_or_else(|| inventory.offhand.map(|stack| Held::Item(stack.def))),
        )
    }

    fn hands(&self) -> Hands {
        let spear = |held: &Option<Held>| match held {
            Some(Held::Item(def)) => held::is_spear(*def),
            _ => false,
        };
        Hands {
            main: self.main_hand.is_some(),
            off: self.offhand.is_some(),
            main_spear: spear(&self.main_hand),
            off_spear: spear(&self.offhand),
        }
    }

    fn key(&self) -> u64 {
        let held = |held: &Option<Held>| match held {
            Some(Held::Item(def)) => *def as u64 + 1,
            Some(Held::File(sprite)) => {
                (Rc::as_ptr(sprite) as usize as u64) ^ 0xa5a5_0000
            }
            None => 0,
        };
        self.armor
            .iter()
            .map(|item| item.map_or(0, |def| def as u64 + 1))
            .chain([held(&self.main_hand), held(&self.offhand)])
            .fold(0xcbf29ce484222325u64, |hash, value| {
                (hash ^ value).wrapping_mul(0x100000001b3)
            })
    }
}

thread_local! {
    /// 外层 Some 表示调用方接管；内层 None 表示明确空手
    static MAIN_HAND: std::cell::RefCell<Option<Option<Held>>> = const { std::cell::RefCell::new(None) };
    static OFFHAND: std::cell::RefCell<Option<Option<Held>>> = const { std::cell::RefCell::new(None) };
}

pub fn set_main_hand(hand: Option<Held>) {
    MAIN_HAND.with(|cell| *cell.borrow_mut() = Some(hand));
}

pub fn clear_main_hand() {
    MAIN_HAND.with(|cell| *cell.borrow_mut() = None);
}

pub fn set_offhand(hand: Option<Held>) {
    OFFHAND.with(|cell| *cell.borrow_mut() = Some(hand));
}

pub fn clear_offhand() {
    OFFHAND.with(|cell| *cell.borrow_mut() = None);
}

fn main_hand_override() -> Option<Option<Held>> {
    MAIN_HAND.with(|cell| cell.borrow().clone())
}

fn offhand_override() -> Option<Option<Held>> {
    OFFHAND.with(|cell| cell.borrow().clone())
}

/// 创造界面里的玩家预览（区域与光标取自创造布局）。
pub fn preview(layout: &Layout, screen: &Screen, unit: u32) -> Option<Rc<Sprite>> {
    let area = layout.player_preview();
    let equipment = Equipment::of(screen);
    preview_at(
        Rect::new(area.x, area.y, area.w, area.h),
        unit,
        20.0,
        screen.cursor,
        &screen.animation(),
        &equipment,
    )
}

/// 通用玩家预览：区域与光标均为窗口物理像素，`unit` 为 GUI 缩放，`scale` 为每方块像素数。
pub fn preview_at(
    area: Rect,
    unit: u32,
    model_scale: f32,
    cursor: (f32, f32),
    animation: &Animation,
    equipment: &Equipment,
) -> Option<Rc<Sprite>> {
    let scale = unit as f32;
    let spec = Spec {
        width: area.w / scale,
        height: area.h / scale,
        scale: model_scale,
    };
    let mouse = (cursor.0 / scale - area.x / scale, cursor.1 / scale - area.y / scale);
    let skin = player::skin()?;
    let push = |frame: &Frame, pose: &Pose, skin_parts: &[Part], model: Model, quads: &mut Vec<Quad>| {
        held::push_equipment(quads, frame, pose, skin_parts, model, equipment);
    };
    player::preview(
        1,
        unit,
        mouse,
        &skin,
        spec,
        animation,
        equipment.hands(),
        Some(Extras {
            key: equipment.key(),
            push: &push,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::player::{self, Animation, Model, Spec};

    fn def(item: &str) -> u16 {
        crate::assets::init_dev_for_tests();
        let data = super::super::data::get();
        let item = data.items.iter().position(|id| id == item).expect("item");
        data.stacks
            .iter()
            .position(|stack| stack.item as usize == item)
            .expect("stack") as u16
    }

    fn coverage(equipment: &Equipment) -> usize {
        crate::assets::init_dev_for_tests();
        let skin = player::skin().expect("skin");
        let push = |frame: &Frame, pose: &Pose, parts: &[Part], model: Model, quads: &mut Vec<Quad>| {
            held::push_equipment(quads, frame, pose, parts, model, equipment);
        };
        let sprite = player::preview(
            1,
            6,
            (16.0, 21.5),
            &skin,
            Spec {
                width: 32.0,
                height: 43.0,
                scale: 20.0,
            },
            &Animation::default(),
            equipment.hands(),
            Some(Extras {
                key: equipment.key(),
                push: &push,
            }),
        )
        .expect("preview");
        sprite
            .pixels
            .iter()
            .filter(|pixel| *pixel >> 24 > 0)
            .count()
    }

    fn skin_only() -> Equipment {
        Equipment::new([None; 4], None, None)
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
                main_hand: Some(Held::Item(def(item))),
                ..skin_only()
            };
            assert!(coverage(&equipment) > base, "{item} 的手持方块模型应渲染");
        }
    }

    #[test]
    fn preview_renders_elytra() {
        let equipment = Equipment {
            armor: [None, Some(def("minecraft:elytra")), None, None],
            ..skin_only()
        };
        assert!(coverage(&equipment) > 0);
    }
}
