//! 容器画布与槽位布局，数值全部来自 26.3 各 `Menu` 的 `addSlot` 与
//! `AbstractContainerScreen` 的 `imageWidth/imageHeight`，不再使用手测坐标。

use std::rc::Rc;

use crate::hud::gui::Rect;
use crate::hud::sprite::{self, Sprite};

pub const SLOT_SIZE: f32 = 16.0;
/// `AbstractContainerMenu.addStandardInventorySlots(x, y)`：快捷栏在 y + 58
const HOTBAR_GAP: f32 = 58.0;

/// `AbstractMountInventoryScreen` 的槽框与空槽占位图标
const SLOT_FRAME: &str = "gui/sprites/container/slot.png";
const SADDLE_GHOST: &str = "gui/sprites/container/slot/saddle.png";
const HORSE_ARMOR_GHOST: &str = "gui/sprites/container/slot/horse_armor.png";
const NAUTILUS_ARMOR_GHOST: &str = "gui/sprites/container/slot/nautilus_armor_inventory.png";
/// `SmithingScreen` 模板格的循环图标
const SMITHING_TEMPLATES: &[&str] = &[
    "gui/sprites/container/slot/smithing_template_armor_trim.png",
    "gui/sprites/container/slot/smithing_template_netherite_upgrade.png",
];

/// `AbstractContainerScreen` 左上标题，按 [英文, 中文]；背包名统一为底部的“物品栏”
const TITLES: &[(&str, &str, &str, f32)] = &[
    ("anvil.png", "Repair & Name", "修复和命名", 60.0),
    ("crafting_table.png", "Crafting", "合成", 8.0),
    ("enchanting_table.png", "Enchanting", "附魔", 8.0),
    ("grindstone.png", "Repair & Disenchant", "修复与祛魔", 8.0),
];

/// 槽位分组：固定槽、规则网格、单行，以及原版槽位装饰。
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
    /// 静态槽位底框，绘制在背景之上
    Frame {
        sprite: &'static str,
        x: f32,
        y: f32,
        size: f32,
    },
    /// 空槽占位图标，绑定槽位 id
    Ghost {
        slot: &'static str,
        sprite: &'static str,
    },
    /// 空槽循环图标，按原版 30 tick 轮换并交叉淡入
    Cycling {
        slot: &'static str,
        sprites: &'static [&'static str],
    },
    /// 附魔台右侧三档位区域，坐标来自 `EnchantmentScreen`
    EnchantRows,
}

const fn ghost(slot: &'static str, sprite: &'static str) -> Part {
    Part::Ghost { slot, sprite }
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

const ANVIL: Spec = Spec {
    image: (176, 166),
    // AnvilMenu：左侧两格输入，右侧结果
    parts: &[Part::Slots(&[
        ("anvil_input", 27.0, 47.0),
        ("anvil_additional", 76.0, 47.0),
        ("anvil_result", 134.0, 47.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const BEACON: Spec = Spec {
    image: (230, 219),
    // BeaconMenu：支付格；背包块整体右移
    parts: &[Part::Slots(&[("beacon_payment", 136.0, 110.0)])],
    inventory: Some((36.0, 137.0)),
    player: None,
};

const BLAST_FURNACE: Spec = Spec {
    image: (176, 166),
    // AbstractFurnaceMenu：原料、燃料、产物
    parts: &[Part::Slots(&[
        ("blast_furnace_input", 56.0, 17.0),
        ("blast_furnace_fuel", 56.0, 53.0),
        ("blast_furnace_result", 116.0, 35.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const BREWING: Spec = Spec {
    image: (176, 166),
    // BrewingStandMenu：燃料、原料、三瓶药水
    parts: &[
        Part::Slots(&[
            ("blaze_powder", 17.0, 17.0),
            ("materials", 79.0, 17.0),
            ("potion_0", 56.0, 51.0),
            ("potion_1", 79.0, 58.0),
            ("potion_2", 102.0, 51.0),
        ]),
        ghost(
            "blaze_powder",
            "gui/sprites/container/slot/brewing_fuel.png",
        ),
        ghost("potion_0", "gui/sprites/container/slot/potion.png"),
        ghost("potion_1", "gui/sprites/container/slot/potion.png"),
        ghost("potion_2", "gui/sprites/container/slot/potion.png"),
    ],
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

const ENCHANTING: Spec = Spec {
    image: (176, 166),
    // EnchantmentMenu：待附魔物品与青金石
    parts: &[
        Part::Slots(&[
            ("enchanting_item", 15.0, 47.0),
            ("enchanting_lapis", 35.0, 47.0),
        ]),
        ghost(
            "enchanting_lapis",
            "gui/sprites/container/slot/lapis_lazuli.png",
        ),
        Part::EnchantRows,
    ],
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
    // HorseInventoryMenu：鞍与身体护甲；普通马没有储物格
    parts: &[
        Part::Slots(&[("saddle", 8.0, 18.0), ("horse_armor", 8.0, 36.0)]),
        Part::Frame {
            sprite: SLOT_FRAME,
            x: 7.0,
            y: 17.0,
            size: 18.0,
        },
        Part::Frame {
            sprite: SLOT_FRAME,
            x: 7.0,
            y: 35.0,
            size: 18.0,
        },
        ghost("saddle", SADDLE_GHOST),
        ghost("horse_armor", HORSE_ARMOR_GHOST),
    ],
    inventory: STANDARD,
    player: None,
};

const INVENTORY: Spec = Spec {
    image: (176, 166),
    // InventoryMenu：合成结果、2x2 合成格、四件护甲、副手
    parts: &[
        Part::Slots(&[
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
        ]),
        ghost("helmet", "gui/sprites/container/slot/helmet.png"),
        ghost("chestplate", "gui/sprites/container/slot/chestplate.png"),
        ghost("leggings", "gui/sprites/container/slot/leggings.png"),
        ghost("boots", "gui/sprites/container/slot/boots.png"),
        ghost("offhand", "gui/sprites/container/slot/shield.png"),
    ],
    inventory: STANDARD,
    player: Some(Rect::new(26.0, 8.0, 49.0, 70.0)),
};

const LOOM: Spec = Spec {
    image: (176, 166),
    // LoomMenu：旗帜、染料、图案与结果
    parts: &[
        Part::Slots(&[
            ("loom_banner", 13.0, 26.0),
            ("loom_dye", 33.0, 26.0),
            ("loom_pattern", 23.0, 45.0),
            ("loom_result", 143.0, 57.0),
        ]),
        ghost("loom_banner", "gui/sprites/container/slot/banner.png"),
        ghost("loom_dye", "gui/sprites/container/slot/dye.png"),
        ghost(
            "loom_pattern",
            "gui/sprites/container/slot/banner_pattern.png",
        ),
    ],
    inventory: STANDARD,
    player: None,
};

const NAUTILUS: Spec = Spec {
    image: (176, 166),
    // NautilusInventoryMenu：鞍与身体护甲，没有储物格
    parts: &[
        Part::Slots(&[("saddle", 8.0, 18.0), ("nautilus_armor", 8.0, 36.0)]),
        Part::Frame {
            sprite: SLOT_FRAME,
            x: 7.0,
            y: 17.0,
            size: 18.0,
        },
        Part::Frame {
            sprite: SLOT_FRAME,
            x: 7.0,
            y: 35.0,
            size: 18.0,
        },
        ghost("saddle", SADDLE_GHOST),
        ghost("nautilus_armor", NAUTILUS_ARMOR_GHOST),
    ],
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
    parts: &[
        Part::Slots(&[
            ("smithing_template", 8.0, 48.0),
            ("armor", 26.0, 48.0),
            ("smithing_materials", 44.0, 48.0),
            ("smithing_result", 98.0, 48.0),
        ]),
        Part::Cycling {
            slot: "smithing_template",
            sprites: SMITHING_TEMPLATES,
        },
    ],
    inventory: STANDARD,
    player: None,
};

const SMOKER: Spec = Spec {
    image: (176, 166),
    // AbstractFurnaceMenu：原料、燃料、产物
    parts: &[Part::Slots(&[
        ("smoker_input", 56.0, 17.0),
        ("smoker_fuel", 56.0, 53.0),
        ("smoker_result", 116.0, 35.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const STONECUTTER: Spec = Spec {
    image: (176, 166),
    // StonecutterMenu：左侧输入，右侧结果
    parts: &[Part::Slots(&[
        ("stonecutter_input", 20.0, 33.0),
        ("stonecutter_result", 143.0, 33.0),
    ])],
    inventory: STANDARD,
    player: None,
};

const VILLAGER: Spec = Spec {
    image: (276, 166),
    // MerchantMenu：两格交易输入与结果；背包块右移
    parts: &[Part::Slots(&[
        ("villager_input_0", 136.0, 37.0),
        ("villager_input_1", 162.0, 37.0),
        ("villager_result", 220.0, 37.0),
    ])],
    inventory: Some((108.0, 84.0)),
    player: None,
};

/// 完整创造界面样式：布局由创造模块提供，这里只用于样式选择与预览
pub const CREATIVE_STYLE: &str = "creative_inventory/tab_inventory.png";

pub const STYLES: [Style; 23] = [
    Style {
        file: "anvil.png",
        spec: &ANVIL,
    },
    Style {
        file: "beacon.png",
        spec: &BEACON,
    },
    Style {
        file: "blast_furnace.png",
        spec: &BLAST_FURNACE,
    },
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
        file: "enchanting_table.png",
        spec: &ENCHANTING,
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
        file: "loom.png",
        spec: &LOOM,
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
        file: "smoker.png",
        spec: &SMOKER,
    },
    Style {
        file: "stonecutter.png",
        spec: &STONECUTTER,
    },
    Style {
        file: "villager.png",
        spec: &VILLAGER,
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
    /// 受损物品的（损伤, 最大耐久），用于原版耐久条
    pub damage: Option<(u32, u32)>,
}

/// 槽位装饰：静态底框，或绑定空槽的占位图标
#[derive(Clone)]
pub struct Decor {
    pub sprite: &'static str,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// 绑定的槽下标；静态底框为 None
    pub slot: Option<usize>,
    /// 循环图标列表；静态装饰为 None
    pub cycle: Option<&'static [&'static str]>,
}

#[derive(Clone)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub image: (u32, u32),
    /// 容器贴图在客户区里的横向原点；合成表展开后整体右移
    pub origin: f32,
    pub unit: f32,
    pub slot_size: f32,
    pub slots: Vec<SlotBox>,
    /// 原版槽框与空槽占位图标
    pub decor: Vec<Decor>,
    /// 附魔台右侧档位矩形
    pub rows: Vec<SlotBox>,
    /// 玩家预览区域，3D 帧合成位置
    pub player: Option<SlotBox>,
    /// 原版界面标题与背包名；只有补过标题的样式有值
    pub title: Option<(&'static str, &'static str)>,
    /// 界面标题横坐标，铁砧为 60
    pub title_x: f32,
    /// 背包名基线（`imageHeight - 94`）
    pub label_y: f32,
    /// 全部格子的外接矩形，拖出判定用
    pub bounds: (f32, f32, f32, f32),
}

impl Layout {
    /// 把容器整体横向平移，合成表面板占住左侧空间
    pub fn shift(&mut self, dx: f32) {
        if dx == 0.0 {
            return;
        }
        for slot in &mut self.slots {
            slot.left += dx;
        }
        for decor in &mut self.decor {
            decor.left += dx;
        }
        for row in &mut self.rows {
            row.left += dx;
        }
        if let Some(player) = self.player.as_mut() {
            player.left += dx;
        }
        self.title_x += dx / self.unit;
        self.origin += dx;
        self.width += dx;
        self.bounds.0 += dx;
        self.bounds.2 += dx;
    }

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
        origin: 0.0,
        unit,
        slot_size: SLOT_SIZE * unit,
        slots: Vec::new(),
        decor: Vec::new(),
        rows: Vec::new(),
        player: None,
        title: TITLES
            .iter()
            .find(|entry| entry.0 == style.file)
            .map(|entry| (entry.1, entry.2)),
        title_x: TITLES
            .iter()
            .find(|entry| entry.0 == style.file)
            .map(|entry| entry.3)
            .unwrap_or(8.0),
        label_y: spec.image.1 as f32 - 94.0,
        bounds: (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
    };

    let mut ghosts: Vec<(&'static str, &'static str)> = Vec::new();
    let mut cycles: Vec<(&'static str, &'static [&'static str])> = Vec::new();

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
            Part::Frame { sprite, x, y, size } => layout.decor.push(Decor {
                sprite: *sprite,
                left: x * unit,
                top: y * unit,
                width: size * unit,
                height: size * unit,
                slot: None,
                cycle: None,
            }),
            Part::Ghost { slot, sprite } => ghosts.push((*slot, *sprite)),
            Part::Cycling { slot, sprites } => cycles.push((*slot, *sprites)),
            Part::EnchantRows => {
                for index in 0..3 {
                    layout.rows.push(SlotBox {
                        id: format!("enchant_row_{index}"),
                        left: 60.0 * unit,
                        top: (14.0 + 19.0 * index as f32) * unit,
                        width: 108.0 * unit,
                        height: 19.0 * unit,
                    });
                }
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

    for (id, sprite) in ghosts {
        let Some((index, slot)) = layout
            .slots
            .iter()
            .enumerate()
            .find(|(_, slot)| slot.id == id)
        else {
            continue;
        };
        let (left, top, width, height) = (slot.left, slot.top, slot.width, slot.height);
        layout.decor.push(Decor {
            sprite,
            left,
            top,
            width,
            height,
            slot: Some(index),
            cycle: None,
        });
    }

    for (id, sprites) in cycles {
        let Some((index, slot)) = layout
            .slots
            .iter()
            .enumerate()
            .find(|(_, slot)| slot.id == id)
        else {
            continue;
        };
        let (left, top, width, height) = (slot.left, slot.top, slot.width, slot.height);
        layout.decor.push(Decor {
            sprite: sprites[0],
            left,
            top,
            width,
            height,
            slot: Some(index),
            cycle: Some(sprites),
        });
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
