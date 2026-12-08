//! 丢弃键：物品与文件走同一条路径，只同步并重绘受影响的格子。

use super::tips::{hide_tooltip, refresh_tooltip};
use super::*;
use crate::hud::item;
use crate::hud::item::menu::{Content, ItemStack, Slot};

/// 丢弃结果：格子是否已空，决定提示框是刷新还是隐藏。
struct Dropped {
    index: usize,
    empty: bool,
}

fn carrying(state: &State) -> bool {
    match state.creative.as_ref() {
        Some(view) => view.screen.menu.carried.is_some(),
        None => state.items.menu.carried.is_some(),
    }
}

fn menu_slot(state: &State, index: usize, id: &str) -> Option<Slot> {
    if state.creative.is_some() {
        creative::slot_from_id(id)
    } else {
        items::map_slot(state, index)
    }
}

fn set_menu_content(state: &mut State, slot: Slot, content: Option<Content>) {
    if let Some(view) = state.creative.as_mut() {
        view.screen.menu.inventory.set_content(slot, content);
    } else {
        state.items.menu.inventory.set_content(slot, content);
    }
}

/// 丢弃多格内容：`amount` 为 `None` 时整组丢弃，文件始终整体丢弃。
/// 数据变化合并成一次提交，只回写受影响的菜单与图标。
fn discard_many(state: &mut State, indices: &[usize], amount: Option<u16>) -> Vec<Dropped> {
    let scope = state.config.scope();
    let mut sets = Vec::new();
    let mut clears = Vec::new();
    let mut dropped = Vec::new();
    for &index in indices {
        let Some(layout_slot) = state.layout.slots.get(index) else {
            continue;
        };
        let id = layout_slot.id.clone();
        let Some(stored) = slots::get(&scope, &id) else {
            continue;
        };
        let slot = menu_slot(state, index, &id);
        let (content, left) = match stored {
            SlotItem::File { .. } => {
                clears.push(id);
                (None, 0)
            }
            SlotItem::Item {
                item,
                count,
                variant,
                enchantments,
                damage,
                name,
                repair_cost,
                components,
            } => {
                let take = amount.unwrap_or(count).min(count);
                let left = count - take;
                match item::find_item(&item, variant) {
                    Some(def) if left > 0 => {
                        sets.push((
                            id,
                            SlotItem::Item {
                                item: item.clone(),
                                count: left,
                                variant,
                                enchantments: enchantments.clone(),
                                damage,
                                name: name.clone(),
                                repair_cost,
                                components: components.clone(),
                            },
                        ));
                        (
                            Some(Content::Item(ItemStack {
                                def,
                                count: left,
                                enchantments,
                                damage,
                                name,
                                repair_cost,
                                components: components.map(Box::new),
                            })),
                            left,
                        )
                    }
                    _ => {
                        clears.push(id);
                        (None, 0)
                    }
                }
            }
        };
        if let Some(slot) = slot {
            set_menu_content(state, slot, content);
        }
        state.icon_keys[index].clear();
        if left > 0 {
            if let Some(icon) = state.icons[index].as_mut() {
                icon.count = left;
            }
        } else {
            state.icons[index] = None;
        }
        dropped.push(Dropped {
            index,
            empty: left == 0,
        });
    }
    slots::update_many(&scope, sets, clears);
    dropped
}

fn redraw(state: &mut State, dropped: &[Dropped]) {
    if dropped.is_empty() {
        return;
    }
    let indices: Vec<usize> = dropped.iter().map(|entry| entry.index).collect();
    if state.creative.is_some() {
        creative::render_slots(state, &indices);
    } else {
        super::surface::render_slots(state, &indices);
    }
}

/// 配置的丢弃键是单个字母或数字时返回它的虚拟键码
pub(super) fn key_vk(state: &State) -> u32 {
    let value = state.config.drop_key.trim();
    let mut chars = value.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if ch.is_ascii_alphanumeric() => ch.to_ascii_uppercase() as u32,
        _ => 0,
    }
}

/// 采样线程驱动：光标进入新格子丢一个（Ctrl 整组），按键松开后不再触发
pub(super) fn sample(state: &mut State, x: f32, y: f32) {
    let vk = key_vk(state);
    if vk != 0 && !w::key_down(vk as i32) {
        state.q_down = false;
        return;
    }
    if carrying(state) {
        return;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        state.last_dropped = None;
        return;
    };
    if state.last_dropped == Some(index) {
        return;
    }
    state.last_dropped = Some(index);
    let amount = if w::key_down(0x11) { None } else { Some(1) };
    let dropped = discard_many(state, &[index], amount);
    if dropped.is_empty() {
        return;
    }
    settle_tooltip(state, &dropped);
    trigger_swing(state);
    redraw(state, &dropped);
}

fn hover_index(state: &State) -> Option<usize> {
    if let Some(view) = state.creative.as_ref() {
        let id = creative::slot_id(view.screen.hover?)?;
        layout::slot_index(&state.layout, &id)
    } else {
        state.hover
    }
}

fn trigger_swing(state: &mut State) {
    if let Some(view) = state.creative.as_mut() {
        view.screen.start_swing();
    } else {
        state.items.swing.trigger(w::ticks());
    }
}

/// 丢弃后提示框跟随新数量：格子空了才隐藏，还有剩余就原地刷新。
fn settle_tooltip(state: &mut State, dropped: &[Dropped]) {
    let Some(slot) = state.tooltip_slot else {
        return;
    };
    let Some(entry) = dropped.iter().find(|entry| entry.index == slot) else {
        return;
    };
    if entry.empty {
        hide_tooltip(state);
    } else {
        refresh_tooltip(state);
    }
}

/// 丢弃键按住时沿路径清格；一次移动内经过的格子合并处理。
pub(super) fn sweep(state: &mut State, previous: Option<(f32, f32)>, x: f32, y: f32) -> bool {
    if !state.q_down || carrying(state) {
        return false;
    }
    // 松开后残留的移动消息不再触发扫格
    let vk = key_vk(state);
    if vk != 0 && !w::key_down(vk as i32) {
        state.q_down = false;
        return false;
    }
    if state.press.is_some()
        || state.drag.is_some()
        || state.moving.is_some()
        || state.shift_sweeping
    {
        return false;
    }
    let mut indices = Vec::new();
    for (point_x, point_y) in drag::sweep_points(previous, x, y, state.unit * SWEEP_STEP) {
        let Some(index) = layout::slot_at(&state.layout, point_x, point_y) else {
            continue;
        };
        if state.last_dropped == Some(index) {
            continue;
        }
        state.last_dropped = Some(index);
        indices.push(index);
    }
    let amount = if w::key_down(0x11) { None } else { Some(1) };
    let dropped = discard_many(state, &indices, amount);
    if dropped.is_empty() {
        return false;
    }
    settle_tooltip(state, &dropped);
    // 扫格丢弃同样播放挥臂，动作未播完时只排队一次
    trigger_swing(state);
    redraw(state, &dropped);
    true
}

/// 丢弃键按下：物品丢 1 个（Ctrl 整组），文件整体丢弃。
pub(super) fn press(state: &mut State, ctrl: bool) -> bool {
    // 松开后残留的键盘重复消息不再触发
    let vk = key_vk(state);
    if vk != 0 && !w::key_down(vk as i32) {
        state.q_down = false;
        return false;
    }
    if carrying(state) {
        return false;
    }
    let Some(index) = hover_index(state) else {
        return false;
    };
    let amount = if ctrl { None } else { Some(1) };
    let dropped = discard_many(state, &[index], amount);
    if dropped.is_empty() {
        return false;
    }
    // 本格已经按一次按键结算，扫格不能再把剩余整组带走
    state.last_dropped = Some(index);
    settle_tooltip(state, &dropped);
    trigger_swing(state);
    redraw(state, &dropped);
    true
}
