//! 创造物品栏的装备层：护甲、鞘翅、手持物与头部物品。
//! 玩家本体由 `hud::player` 渲染，这里只叠加物品。

mod held;
mod special;

use std::rc::Rc;

use super::layout::Layout;
use super::screen::Screen;
use crate::hud::player::{self, Extras, Frame, Hands, Model, Part, Pose, Quad, Spec};
use crate::hud::sprite::Sprite;

/// 预览所依赖的物品栏装备状态（护甲按头/胸/腿/脚顺序）
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Equipment {
    pub armor: [Option<u16>; 4],
    pub main_hand: Option<u16>,
    pub offhand: Option<u16>,
}

impl Equipment {
    fn of(screen: &Screen) -> Equipment {
        let inventory = &screen.menu.inventory;
        Equipment {
            armor: [
                inventory.armor[0].map(|stack| stack.def),
                inventory.armor[1].map(|stack| stack.def),
                inventory.armor[2].map(|stack| stack.def),
                inventory.armor[3].map(|stack| stack.def),
            ],
            // 独立窗口没有快捷栏选中格，主手取第 1 格
            main_hand: inventory.hotbar[0].map(|stack| stack.def),
            offhand: inventory.offhand.map(|stack| stack.def),
        }
    }

    fn hands(&self) -> Hands {
        Hands {
            main: self.main_hand.is_some(),
            off: self.offhand.is_some(),
            main_spear: self.main_hand.map(held::is_spear).unwrap_or(false),
            off_spear: self.offhand.map(held::is_spear).unwrap_or(false),
        }
    }

    fn key(&self) -> u64 {
        self.armor
            .iter()
            .chain([self.main_hand, self.offhand].iter())
            .fold(0xcbf29ce484222325u64, |hash, item| {
                let value = (*item).map_or(0, |def| def as u64 + 1);
                (hash ^ value).wrapping_mul(0x100000001b3)
            })
    }
}

pub fn preview(layout: &Layout, screen: &Screen, unit: u32) -> Option<Rc<Sprite>> {
    let area = layout.player_preview();
    let scale = unit as f32;
    let spec = Spec {
        width: area.w / scale,
        height: area.h / scale,
        scale: 20.0,
    };
    let mouse = (
        screen.cursor.0 / scale - area.x / scale,
        screen.cursor.1 / scale - area.y / scale,
    );
    let equipment = Equipment::of(screen);
    let skin = player::skin()?;
    let push = |frame: &Frame, pose: &Pose, skin_parts: &[Part], model: Model, quads: &mut Vec<Quad>| {
        held::push_equipment(quads, frame, pose, skin_parts, model, &equipment);
    };
    player::preview(
        1,
        unit,
        mouse,
        &skin,
        spec,
        &screen.animation(),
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
                main_hand: Some(def(item)),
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
