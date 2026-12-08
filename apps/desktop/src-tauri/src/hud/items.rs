//! 格子内容的统一解析与图标合成，状态栏与各容器样式共用。

use std::rc::Rc;
use std::sync::OnceLock;

use crate::hud::item;
use crate::hud::sprite::Sprite;
use crate::slots::SlotItem;

/// 物品格解析为定义与数量；文件格返回 None。
pub fn stack(item: &SlotItem) -> Option<(u16, u16)> {
    let SlotItem::Item {
        item,
        count,
        variant,
        ..
    } = item
    else {
        return None;
    };
    item::find_item(item, *variant).map(|def| (def, *count))
}

/// 组件染色后的图标；`look` 来自 `tint_look`
pub fn icon_enchanted_look(def: u16, unit: u32, enchanted: bool, look: u32) -> Option<Rc<Sprite>> {
    let base = item::item_icon_look(def, unit, look)?;
    if let Some(sprite) = item::item_glint(def, unit, &base) {
        return Some(sprite);
    }
    if enchanted {
        if let Some(sprite) = item::glint_item(item::item_ref(def).0, &base) {
            return Some(sprite);
        }
    }
    Some(base)
}

/// 组件到图标染色的编码：0 表示默认，其余为颜色加一
pub fn tint_look(components: Option<&crate::slots::Components>) -> u32 {
    let Some(components) = components else {
        return 0;
    };
    if let Some(color) = components.color {
        return (color & 0xFFFFFF) + 1;
    }
    components
        .explosion
        .as_ref()
        .and_then(|explosion| explosion.colors.first())
        .map(|color| (color & 0xFFFFFF) + 1)
        .unwrap_or(0)
}

/// 文件图标的附魔光效（固定位相）。
pub fn file_glint(base: &Rc<Sprite>) -> Option<Rc<Sprite>> {
    item::glint_file(base)
}

/// 第一个指定物品的稳定标识
fn first(id: &str) -> Option<(String, u64)> {
    let data = crate::hud::creative::data::get();
    for (index, stack) in data.stacks.iter().enumerate() {
        if data.items[stack.item as usize] == id {
            let (id, variant) = item::item_ref(index as u16);
            return Some((id.to_string(), variant));
        }
    }
    None
}

/// 第一个附魔书的稳定标识，普通书附魔后使用。
pub fn enchanted_book() -> Option<(String, u64)> {
    static BOOK: OnceLock<Option<(String, u64)>> = OnceLock::new();
    BOOK.get_or_init(|| first("minecraft:enchanted_book"))
        .clone()
}

/// 第一个普通书的稳定标识，附魔书去除全部附魔后使用。
pub fn plain_book() -> Option<(String, u64)> {
    static BOOK: OnceLock<Option<(String, u64)>> = OnceLock::new();
    BOOK.get_or_init(|| first("minecraft:book")).clone()
}

/// 图标是否随时间变化，决定窗口是否需要持续刷新。
pub fn animated(def: u16) -> bool {
    item::animated(def) || item::dynamic_token(def).is_some()
}
