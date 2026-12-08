//! 附魔台：成本推导、银河字母文本、真实词条与界面状态。

pub mod book;
pub mod data;
pub mod draw;
pub mod names;
pub mod roll;
pub mod seed;

use crate::slots::SlotItem;

pub use roll::{Entry, Offer};

pub fn row_at(layout: &crate::hud::inventory::layout::Layout, x: f32, y: f32) -> Option<usize> {
    layout.rows.iter().position(|row| {
        x >= row.left && x < row.left + row.width && y >= row.top && y < row.top + row.height
    })
}

pub struct View {
    pub offers: [Offer; 3],
    pub texts: [String; 3],
    pub hover: Option<usize>,
    pub lapis: u16,
}

impl View {
    /// 档位可用：只看成本；青金石不设门槛，有则按成本扣减
    pub fn enabled(&self, slot: usize) -> bool {
        self.offers[slot].cost > 0
    }
}

pub fn view(
    seed: i32,
    item: Option<&SlotItem>,
    bookcases: u8,
    lapis: u16,
    hover: Option<usize>,
) -> View {
    let offers = roll::offers(seed, roll::candidate(item), bookcases);
    let texts = names::row_texts(seed, std::array::from_fn(|index| offers[index].cost));
    View {
        offers,
        texts,
        hover,
        lapis,
    }
}

/// 附加魔后的内容；普通书转换为附魔书。
pub fn enchant(item: &SlotItem, list: &[Entry]) -> Option<SlotItem> {
    if list.is_empty() {
        return None;
    }
    let merged = roll::merge(item.enchantments(), list);
    match item {
        SlotItem::File {
            path, display_name, ..
        } => Some(SlotItem::File {
            path: path.clone(),
            display_name: display_name.clone(),
            enchantments: merged,
        }),
        SlotItem::Item {
            item,
            count,
            variant,
            damage,
            name,
            repair_cost,
            components,
            ..
        } => {
            let (id, variant) = if item == "minecraft:book" {
                crate::hud::items::enchanted_book()?
            } else {
                (item.clone(), *variant)
            };
            Some(SlotItem::Item {
                item: id,
                count: *count,
                variant,
                enchantments: merged,
                damage: *damage,
                name: name.clone(),
                repair_cost: *repair_cost,
                components: components.clone(),
            })
        }
    }
}
