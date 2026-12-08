//! 创造样式与格子数据的双向同步、快捷栏页的保存行。

use super::super::icons::refresh_icons;
use super::super::items::content_of;
use super::super::lifecycle::push_drop_zones;
use super::super::surface;
use super::super::*;
use super::{persist_slots, slot_from_id, slot_id, TRASH_ID};
use crate::hud::creative::layout as cl;
use crate::hud::creative::Kind;
use crate::hud::item;
use crate::hud::item::menu::{Content, FileRef, ItemStack};
use crate::slots::SlotItem;

/// 切换标签页会改变可见的文件格，布局与落点随之更新。
pub(crate) fn sync_file_layout(state: &mut State) {
    let Some(view) = state.creative.as_mut() else {
        return;
    };
    view.refresh_file_layout();
    let changed = view.file_layout.slots.len() != state.layout.slots.len()
        || view
            .file_layout
            .slots
            .iter()
            .zip(state.layout.slots.iter())
            .any(|(left, right)| left.id != right.id);
    if !changed {
        return;
    }
    view.dirty = true;
    let layout = view.file_layout.clone();
    state.layout = layout;
    state.icons.resize(state.layout.slots.len(), None);
    state
        .icon_keys
        .resize(state.layout.slots.len(), String::new());
    push_drop_zones(state);
    refresh_icons(state);
}

/// 单个格子变化：只同步对应的物品槽位。
pub(crate) fn sync_slot(state: &mut State, id: &str) {
    let Some(slot) = slot_from_id(id) else {
        return;
    };
    let content = content_of(&state.config.scope(), id);
    if let Some(view) = state.creative.as_mut() {
        view.screen.menu.inventory.set_content(slot, content);
    }
}

/// 外部数据同步到创造界面模型；丢弃格写入的文件直接丢弃。
pub(crate) fn sync_from_slots(state: &mut State) {
    let Some(view) = state.creative.as_mut() else {
        return;
    };
    let scope = state.config.scope();
    if slots::get(&scope, TRASH_ID).is_some() {
        slots::clear(&scope, TRASH_ID);
    }
    for slot in persist_slots() {
        let Some(id) = slot_id(slot) else { continue };
        let content = match slots::get(&scope, &id) {
            Some(SlotItem::File {
                path,
                display_name,
                enchantments,
            }) => Some(Content::File(FileRef {
                path,
                display: display_name,
                enchantments,
            })),
            Some(SlotItem::Item {
                item,
                count,
                variant,
                enchantments,
                damage,
                name,
                repair_cost,
                components,
            }) => item::find_item(&item, variant).map(|def| {
                Content::Item(ItemStack {
                    def,
                    count,
                    enchantments,
                    damage,
                    name,
                    repair_cost,
                    components: components.clone().map(Box::new),
                })
            }),
            None => None,
        };
        view.screen.menu.inventory.set_content(slot, content);
    }
    let mut cells = Vec::new();
    for row in 0..9 {
        for col in 0..9 {
            if slots::get(&scope, &saved_id(row, col)).is_some() {
                cells.push((row as u8, col as u8));
            }
        }
    }
    view.screen.set_hidden_hotbar(cells);
    view.refresh_file_layout();
    view.dirty = true;
    let layout = view.file_layout.clone();
    state.layout = layout;
    push_drop_zones(state);
}

/// 界面模型写回格子数据；无来源可换时，普通格放入物品会替换该格文件。一次提交完成。
pub(crate) fn sync_to_slots(state: &mut State) {
    let Some(view) = state.creative.as_mut() else {
        return;
    };
    let scope = state.config.scope();
    let mut sets = Vec::new();
    let mut clears = Vec::new();
    for slot in persist_slots() {
        let Some(id) = slot_id(slot) else { continue };
        let current = view.screen.menu.inventory.content(slot).cloned();
        let stored = slots::get(&scope, &id);
        match current {
            Some(Content::Item(stack)) => {
                let (item, variant) = item::item_ref(stack.def);
                let item = SlotItem::Item {
                    item: item.to_string(),
                    count: stack.count,
                    variant,
                    enchantments: stack.enchantments,
                    damage: stack.damage,
                    name: stack.name,
                    repair_cost: stack.repair_cost,
                    components: stack.components.map(|components| *components),
                };
                if stored.as_ref() != Some(&item) {
                    sets.push((id, item));
                }
            }
            Some(Content::File(file)) => {
                let item = SlotItem::File {
                    path: file.path,
                    display_name: file.display,
                    enchantments: file.enchantments,
                };
                if stored.as_ref() != Some(&item) {
                    sets.push((id, item));
                }
            }
            None => {
                if matches!(stored, Some(SlotItem::Item { .. })) {
                    clears.push(id);
                }
            }
        }
    }
    slots::update_many(&scope, sets, clears);
}

pub(crate) fn saved_id(row: usize, col: usize) -> String {
    format!("saved_hotbar_{row}_{col}")
}

/// 快捷栏页保存当前快捷栏的文件图标。
pub(crate) fn save_row(state: &mut State, row: usize) {
    let scope = state.config.scope();
    let mut keep = Vec::new();
    let mut drop_ids = Vec::new();
    for col in 0..9 {
        let id = saved_id(row, col);
        match slots::get(&scope, &format!("hotbar_{col}")) {
            Some(item @ SlotItem::File { .. }) => keep.push((id, item)),
            _ => drop_ids.push(id),
        }
    }
    slots::clear_many(&scope, drop_ids);
    slots::set_many(&scope, keep);
    sync_saved_cells(state);
    if let Some(view) = state.creative.as_mut() {
        view.dirty = true;
    }
    surface::render(state);
}

fn sync_saved_cells(state: &mut State) {
    let scope = state.config.scope();
    let mut cells = Vec::new();
    for row in 0..9 {
        for col in 0..9 {
            if slots::get(&scope, &saved_id(row, col)).is_some() {
                cells.push((row as u8, col as u8));
            }
        }
    }
    if let Some(view) = state.creative.as_mut() {
        view.screen.set_hidden_hotbar(cells);
    }
}

/// 快捷栏页读取保存行：先清空快捷栏，再写入保存的文件。
pub(crate) fn load_row(state: &mut State, row: usize) {
    let scope = state.config.scope();
    for col in 0..9 {
        slots::clear(&scope, &format!("hotbar_{col}"));
    }
    if let Some(view) = state.creative.as_mut() {
        view.screen.menu.inventory.clear_hotbar();
    }
    for col in 0..9 {
        if let Some(item @ SlotItem::File { .. }) = slots::get(&scope, &saved_id(row, col)) {
            slots::set(&scope, &format!("hotbar_{col}"), item);
        }
    }
    sync_from_slots(state);
    if let Some(view) = state.creative.as_mut() {
        view.refresh_file_layout();
        view.dirty = true;
    }
    refresh_icons(state);
    surface::render(state);
}

pub(crate) fn saved_file(state: &State, row: usize, col: usize) -> Option<SlotItem> {
    match slots::get(&state.config.scope(), &saved_id(row, col)) {
        Some(item @ SlotItem::File { .. }) => Some(item),
        _ => None,
    }
}

/// 快捷栏页某个格子对应的保存行；不在快捷栏页或不可见时返回 None。
pub(crate) fn saved_row_at(state: &State, x: f32, y: f32) -> Option<usize> {
    let view = state.creative.as_ref()?;
    if view.screen.kind() != Kind::Hotbar {
        return None;
    }
    let unit = view.layout.unit();
    let gx = x / unit - cl::GRID_X;
    let gy = y / unit - cl::PANEL_Y - cl::GRID_Y;
    if gx < 0.0 || gy < 0.0 {
        return None;
    }
    let col = (gx / cl::SLOT) as u8;
    let row = (gy / cl::SLOT) as u8;
    if col >= cl::GRID_COLS || row >= cl::GRID_ROWS {
        return None;
    }
    if !view.layout.slot(row, col).contains(x, y) {
        return None;
    }
    let global_row = view.screen.row_index() + row as usize;
    // 整行只要保存过文件，点该行任意格都读取这一行
    if (0..9).any(|col| saved_file(state, global_row, col).is_some()) {
        Some(global_row)
    } else {
        None
    }
}
