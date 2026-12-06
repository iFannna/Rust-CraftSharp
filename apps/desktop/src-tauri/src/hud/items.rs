//! 格子内容的统一解析与图标合成，状态栏与各容器样式共用。

use std::rc::Rc;

use crate::hud::creative;
use crate::hud::sprite::Sprite;
use crate::slots::SlotItem;

/// 物品格解析为定义与数量；文件格返回 None。
pub fn stack(item: &SlotItem) -> Option<(u16, u16)> {
    let SlotItem::Item {
        item,
        count,
        variant,
    } = item
    else {
        return None;
    };
    creative::find_item(item, *variant).map(|def| (def, *count))
}

/// 物品图标（已合成附魔光效），尺寸为 16*unit。
pub fn icon(def: u16, unit: u32) -> Option<Rc<Sprite>> {
    let base = creative::item_icon(def, unit)?;
    Some(creative::item_glint(def, unit, &base).unwrap_or(base))
}

/// 图标是否随时间变化，决定窗口是否需要持续刷新。
pub fn animated(def: u16) -> bool {
    creative::animated(def) || creative::dynamic_token(def).is_some()
}
