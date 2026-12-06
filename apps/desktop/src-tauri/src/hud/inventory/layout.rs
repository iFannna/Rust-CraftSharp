//! 容器画布与槽位布局，数值全部来自 26.3 各 `Menu` 的 `addSlot` 与
//! `AbstractContainerScreen` 的 `imageWidth/imageHeight`，不再使用手测坐标。

use std::rc::Rc;

use crate::hud::gui::Rect;
use crate::hud::sprite::{self, Sprite};

pub const SLOT_SIZE: f32 = 16.0;
/// `AbstractContainerMenu.addStandardInventorySlots(x, y)`：快捷栏在 y + 58
const HOTBAR_GAP: f32 = 58.0;

/// 槽位分组：固定槽、规则网格、单行，以及坐骑预览这类自定义放置区。
enum Part {
    Slots(&'static [(&'static str, f32, f32)]),
    Grid {
        prefix: &'static str,
        x: f32,
        y: f32,
        cols: u8,
        rows: u8,
    },
    Row {
        prefix: &'static str,
        x: f32,
        y: f32,
        count: u8,
    },
    Zone {
        id: &'static str,
        x: f32,
        y: f32,
        size: f32,
    },
}

struct Spec {
    /// 原版 `imageWidth/imageHeight`
    image: (u32, u32),
    parts: &'static [Part],
    /// 标准背包块原点，对应 `addStandardInventorySlots`
    inventory: Option<(f32, f32)>,
    /// 玩家预览区域，只有原版物品栏有
    player: Option<Rect>,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub file: &'static str,
    spec: &'static Spec,
}

const STANDARD: Option<(f32, f32)> = Some((8.0, 84.0));

const BREWING: Spec = Spec {
    image: (176, 166),
    // BrewingStandMenu：燃料、原料、三瓶药水
    parts: &[Part::Slots(&[
        ("blaze_powder", 17.0, 17.0),
        ("materials", 79.0, 17.0),
        ("potion_0", 56.0, 51.0),
        ("potion_1", 79.0, 58.0),
        ("potion_2", 102.0, 51.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const CARTOGRAPHY: Spec = Spec {
    image: (176, 166),
    parts: &[Part::Slots(&[
        ("paper", 15.0, 15.0),
        ("compass", 15.0, 52.0),
        ("map", 145.0, 39.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const CRAFTER: Spec = Spec {
    image: (176, 166),
    parts: &[
        Part::Grid {
            prefix: "craft_",
            x: 26.0,
            y: 17.0,
            cols: 3,
            rows: 3,
        },
        Part::Slots(&[("craft_result", 134.0, 35.0)]),
    ],
    inventory: STANDARD,
    player: None,
};

const CRAFTING_TABLE: Spec = Spec {
    image: (176, 166),
    parts: &[
        Part::Grid {
            prefix: "craft_",
            x: 30.0,
            y: 17.0,
            cols: 3,
            rows: 3,
        },
        Part::Slots(&[("craft_result", 124.0, 35.0)]),
    ],
    inventory: STANDARD,
    player: None,
};

const DISPENSER: Spec = Spec {
    image: (176, 166),
    parts: &[Part::Grid {
        prefix: "dispenser_item_",
        x: 62.0,
        y: 17.0,
        cols: 3,
        rows: 3,
    }],
    inventory: STANDARD,
    player: None,
};

const FURNACE: Spec = Spec {
    image: (176, 166),
    parts: &[Part::Slots(&[
        ("smelting_materials", 56.0, 17.0),
        ("smelting_result", 116.0, 35.0),
        ("fuel", 56.0, 53.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const GENERIC_54: Spec = Spec {
    image: (176, 222),
    parts: &[Part::Grid {
        prefix: "box_",
        x: 8.0,
        y: 18.0,
        cols: 9,
        rows: 6,
    }],
    // ChestMenu.sixRows：18 + 6 * 18 + 13
    inventory: Some((8.0, 139.0)),
    player: None,
};

const GRINDSTONE: Spec = Spec {
    image: (176, 166),
    parts: &[Part::Slots(&[
        ("target_item", 49.0, 19.0),
        ("sacrificial_item", 49.0, 40.0),
        ("grindstone_result", 129.0, 34.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const HOPPER: Spec = Spec {
    image: (176, 133),
    parts: &[Part::Row {
        prefix: "hopper_item_",
        x: 44.0,
        y: 20.0,
        count: 5,
    }],
    inventory: Some((8.0, 51.0)),
    player: None,
};

const HORSE: Spec = Spec {
    image: (176, 166),
    // 坐骑预览区：原版在这里渲染马，应用把它作为整体放置区，坐标沿用预览框
    parts: &[Part::Zone {
        id: "horse",
        x: 26.0,
        y: 18.0,
        size: 52.0,
    }],
    inventory: STANDARD,
    player: None,
};

const INVENTORY: Spec = Spec {
    image: (176, 166),
    // InventoryMenu：合成结果、2x2 合成格、四件护甲、副手
    parts: &[Part::Slots(&[
        ("craft_result", 154.0, 28.0),
        ("craft_0", 98.0, 18.0),
        ("craft_1", 116.0, 18.0),
        ("craft_2", 98.0, 36.0),
        ("craft_3", 116.0, 36.0),
        ("helmet", 8.0, 8.0),
        ("chestplate", 8.0, 26.0),
        ("leggings", 8.0, 44.0),
        ("boots", 8.0, 62.0),
        ("offhand", 77.0, 62.0),
    ])],
    inventory: STANDARD,
    player: Some(Rect::new(26.0, 8.0, 49.0, 70.0)),
};

const NAUTILUS: Spec = Spec {
    image: (176, 166),
    parts: &[Part::Zone {
        id: "nautilus",
        x: 26.0,
        y: 18.0,
        size: 52.0,
    }],
    inventory: STANDARD,
    player: None,
};

const SHULKER_BOX: Spec = Spec {
    image: (176, 166),
    parts: &[Part::Grid {
        prefix: "box_",
        x: 8.0,
        y: 18.0,
        cols: 9,
        rows: 3,
    }],
    inventory: STANDARD,
    player: None,
};

const SMITHING: Spec = Spec {
    image: (176, 166),
    // SmithingMenu：模板、底材、材料、结果
    parts: &[Part::Slots(&[
        ("smithing_template", 8.0, 48.0),
        ("armor", 26.0, 48.0),
        ("smithing_materials", 44.0, 48.0),
        ("smithing_result", 98.0, 48.0),
    ])],
    inventory: STANDARD,
    player: None,
};

/// 完整创造界面样式：布局由创造模块提供，这里只用于样式选择与预览
pub const CREATIVE_STYLE: &str = "creative_inventory/tab_items.png";

pub const STYLES: [Style; 15] = [
    Style {
        file: "brewing_stand.png",
        spec: &BREWING,
    },
    Style {
        file: "cartography_table.png",
        spec: &CARTOGRAPHY,
    },
    Style {
        file: "crafter.png",
        spec: &CRAFTER,
    },
    Style {
        file: "crafting_table.png",
        spec: &CRAFTING_TABLE,
    },
    Style {
        file: "dispenser.png",
        spec: &DISPENSER,
    },
    Style {
        file: "furnace.png",
        spec: &FURNACE,
    },
    Style {
        file: "generic_54.png",
        spec: &GENERIC_54,
    },
    Style {
        file: "grindstone.png",
        spec: &GRINDSTONE,
    },
    Style {
        file: "hopper.png",
        spec: &HOPPER,
    },
    Style {
        file: "horse.png",
        spec: &HORSE,
    },
    Style {
        file: "inventory.png",
        spec: &INVENTORY,
    },
    Style {
        file: "nautilus.png",
        spec: &NAUTILUS,
    },
    Style {
        file: "shulker_box.png",
        spec: &SHULKER_BOX,
    },
    Style {
        file: "smithing.png",
        spec: &SMITHING,
    },
    Style {
        file: CREATIVE_STYLE,
        spec: &INVENTORY,
    },
];

const DEFAULT_STYLE: &str = "inventory.png";

pub fn find_style(file: &str) -> Style {
    // 创造界面暂只支持 Windows，其他平台回落到默认样式
    let file = if cfg!(not(windows)) && file == CREATIVE_STYLE {
        DEFAULT_STYLE
    } else {
        file
    };
    STYLES
        .iter()
        .copied()
        .find(|style| style.file == file)
        .unwrap_or_else(|| {
            STYLES
                .iter()
                .copied()
                .find(|style| style.file == DEFAULT_STYLE)
                .unwrap()
        })
}

pub fn container_sprite(style: Style) -> Option<Rc<Sprite>> {
    sprite::load(&format!("gui/container/{}", style.file))
}

#[derive(Clone)]
pub struct SlotBox {
    pub id: String,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone)]
pub struct SlotIcon {
    pub sprite: Rc<Sprite>,
    /// 原版物品堆叠数量；文件图标为 1
    pub count: u16,
}

#[derive(Clone)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub image: (u32, u32),
    pub unit: f32,
    pub slot_size: f32,
    pub slots: Vec<SlotBox>,
    /// 玩家预览区域，3D 帧合成位置
    pub player: Option<SlotBox>,
    /// 全部格子的外接矩形，拖出判定用
    pub bounds: (f32, f32, f32, f32),
}

impl Layout {
    fn push(&mut self, id: String, x: f32, y: f32, size: f32) {
        let unit = self.unit;
        let slot = SlotBox {
            id,
            left: x * unit,
            top: y * unit,
            width: size * unit,
            height: size * unit,
        };
        self.bounds.0 = self.bounds.0.min(slot.left);
        self.bounds.1 = self.bounds.1.min(slot.top);
        self.bounds.2 = self.bounds.2.max(slot.left + slot.width);
        self.bounds.3 = self.bounds.3.max(slot.top + slot.height);
        self.slots.push(slot);
    }
}

pub fn compute(style: Style, unit: f32) -> Layout {
    let spec = style.spec;
    let mut layout = Layout {
        width: spec.image.0 as f32 * unit,
        height: spec.image.1 as f32 * unit,
        image: spec.image,
        unit,
        slot_size: SLOT_SIZE * unit,
        slots: Vec::new(),
        player: None,
        bounds: (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
    };

    for part in spec.parts {
        match part {
            Part::Slots(slots) => {
                for (id, x, y) in *slots {
                    layout.push((*id).to_string(), *x, *y, SLOT_SIZE);
                }
            }
            Part::Grid {
                prefix,
                x,
                y,
                cols,
                rows,
            } => {
                for row in 0..*rows {
                    for col in 0..*cols {
                        let index = row as u32 * *cols as u32 + col as u32;
                        layout.push(
                            format!("{prefix}{index}"),
                            x + col as f32 * 18.0,
                            y + row as f32 * 18.0,
                            SLOT_SIZE,
                        );
                    }
                }
            }
            Part::Row {
                prefix,
                x,
                y,
                count,
            } => {
                for col in 0..*count {
                    layout.push(
                        format!("{prefix}{col}"),
                        x + col as f32 * 18.0,
                        *y,
                        SLOT_SIZE,
                    );
                }
            }
            Part::Zone { id, x, y, size } => {
                layout.push((*id).to_string(), *x, *y, *size);
            }
        }
    }

    if let Some((x, y)) = spec.inventory {
        for row in 0..3 {
            for col in 0..9 {
                layout.push(
                    format!("inventory_{}", row * 9 + col),
                    x + col as f32 * 18.0,
                    y + row as f32 * 18.0,
                    SLOT_SIZE,
                );
            }
        }
        for col in 0..9 {
            layout.push(
                format!("hotbar_{col}"),
                x + col as f32 * 18.0,
                y + HOTBAR_GAP,
                SLOT_SIZE,
            );
        }
    }

    if layout.slots.is_empty() {
        layout.bounds = (0.0, 0.0, 0.0, 0.0);
    }

    if let Some(rect) = spec.player {
        layout.player = Some(SlotBox {
            id: "player".into(),
            left: rect.x * unit,
            top: rect.y * unit,
            width: rect.w * unit,
            height: rect.h * unit,
        });
    }

    layout
}

pub fn slot_at(layout: &Layout, x: f32, y: f32) -> Option<usize> {
    layout.slots.iter().position(|slot| {
        x >= slot.left && x < slot.left + slot.width && y >= slot.top && y < slot.top + slot.height
    })
}

pub fn slot_index(layout: &Layout, id: &str) -> Option<usize> {
    layout.slots.iter().position(|slot| slot.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_matches_vanilla_slot_positions() {
        let layout = compute(find_style("inventory.png"), 1.0);
        let slot = |id: &str| {
            let index = slot_index(&layout, id).expect(id);
            let slot = &layout.slots[index];
            (slot.left, slot.top)
        };
        assert_eq!(slot("craft_result"), (154.0, 28.0));
        assert_eq!(slot("craft_0"), (98.0, 18.0));
        assert_eq!(slot("craft_3"), (116.0, 36.0));
        assert_eq!(slot("helmet"), (8.0, 8.0));
        assert_eq!(slot("boots"), (8.0, 62.0));
        assert_eq!(slot("offhand"), (77.0, 62.0));
        assert_eq!(slot("inventory_0"), (8.0, 84.0));
        assert_eq!(slot("inventory_26"), (152.0, 120.0));
        assert_eq!(slot("hotbar_0"), (8.0, 142.0));
        let player = layout.player.as_ref().expect("player");
        assert_eq!((player.left, player.top, player.width, player.height), (26.0, 8.0, 49.0, 70.0));
    }

    #[test]
    fn standard_inventory_block_is_shared() {
        for style in STYLES {
            let layout = compute(style, 2.0);
            let hotbar = &layout.slots[slot_index(&layout, "hotbar_0").expect("hotbar")];
            let inventory = &layout.slots[slot_index(&layout, "inventory_0").expect("inventory")];
            assert_eq!(hotbar.top - inventory.top, 58.0 * 2.0, "{}", style.file);
        }
    }

    #[test]
    fn result_slots_use_vanilla_size() {
        for (file, id) in [
            ("crafting_table.png", "craft_result"),
            ("furnace.png", "smelting_result"),
            ("cartography_table.png", "map"),
        ] {
            let layout = compute(find_style(file), 1.0);
            let index = slot_index(&layout, id).expect(id);
            assert_eq!(layout.slots[index].width, 16.0, "{file}");
        }
    }
}
