//! 物品栏的通用物品能力：槽位内容、堆叠、拾取交换、3D 手持与装备、图标与名称。

pub mod equipment;
pub mod icons;
pub mod menu;
pub mod recipe;

mod containers;
mod durability;

use std::rc::Rc;

use crate::hud::creative::data::{self, Run};
use crate::hud::sprite::Sprite;

pub use containers::{
    can_smelt, is_banner, is_beacon_payment, is_brewing_fuel, is_brewing_reagent, is_fuel,
    is_loom_dye, is_loom_pattern, is_potion_input, is_smithing_addition, is_smithing_base,
    is_smithing_template, is_stonecutter_input, Cooking,
};
pub use durability::{is_repair_item, max_damage};
pub use equipment::{
    clear_main_hand, clear_offhand, preview_at, set_main_hand, set_offhand, Equipment, Held,
};
pub use icons::{animated, dynamic_token, glint_file, glint_frame, glint_item};

/// 物品定义在格子数据里的稳定标识：物品 id + 组件哈希。
pub fn item_ref(def: u16) -> (&'static str, u64) {
    data::stack_ref(def)
}

/// 由格子数据找回物品定义，数据更新后已不存在的物品返回 None。
pub fn find_item(id: &str, variant: u64) -> Option<u16> {
    data::find_stack(id, variant)
}

/// 物品名字与原版颜色，用于状态栏文件名标签。
pub fn item_label(def: u16, lang: usize) -> (String, u32) {
    data::stack_label(def, lang)
}

/// 附魔提升稀有度后的名字颜色：普通/罕见 → 稀有，稀有 → 史诗；
/// 附魔书的词条保存在存储词条里，原版不提升。
pub fn item_name_color(def: u16, lang: usize, enchantments: &[crate::slots::Enchantment]) -> u32 {
    let (_, base) = item_label(def, lang);
    if enchantments.is_empty() || item_ref(def).0 == "minecraft:enchanted_book" {
        return base;
    }
    match base {
        0xFFFFFF | 0xFFFF55 => 0x55FFFF,
        0x55FFFF => 0xFF55FF,
        _ => base,
    }
}

pub fn item_tooltip(def: u16, lang: usize, advanced: bool) -> Vec<Vec<Run>> {
    data::get().hover_tooltip(def as usize, lang, advanced)
}

pub fn item_icon(def: u16, unit: u32) -> Option<Rc<Sprite>> {
    icons::icon(def, unit)
}

/// 带组件染色的图标；look 见 `icons::icon_look`
pub fn item_icon_look(def: u16, unit: u32, look: u32) -> Option<Rc<Sprite>> {
    icons::icon_look(def, unit, look)
}

pub fn item_glint(def: u16, unit: u32, base: &Rc<Sprite>) -> Option<Rc<Sprite>> {
    icons::glint(def, unit, base)
}
