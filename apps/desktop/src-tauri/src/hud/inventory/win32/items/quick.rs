//! 附魔台样式的快速移动：青金石进副槽，其他物品/文件取一件进主槽。

use super::*;

const LAPIS: &str = "minecraft:lapis_lazuli";

/// 返回 true 表示已按附魔台规则处理，不再走通用快捷移动。
pub(in crate::hud::inventory::win32) fn shift(state: &mut State, from: Slot) -> bool {
    if state.creative.is_some() || state.layout.rows.is_empty() {
        return false;
    }
    let (Some(input), Some(lapis)) = (
        menu_slot(state, "enchanting_item"),
        menu_slot(state, "enchanting_lapis"),
    ) else {
        return quick_fill(state, from);
    };
    if from == input || from == lapis {
        return false;
    }
    let Some(content) = state.items.menu.inventory.content(from).cloned() else {
        return true;
    };
    match content.clone() {
        Content::Item(stack) if crate::hud::item::item_ref(stack.def).0 == LAPIS => {
            move_lapis(state, from, stack, lapis);
        }
        Content::Item(stack) => move_one(state, from, stack, input),
        Content::File(file) => move_file(state, from, file, input),
    }
    true
}

/// 铁砧、砂轮与合成格的 Shift 快捷放入；没有可用目标时交回通用快捷移动
pub(in crate::hud::inventory::win32) fn quick_fill(state: &mut State, from: Slot) -> bool {
    if state.creative.is_some() || state.layout.rows.is_empty() {
        return false;
    }
    if !matches!(from, Slot::Hotbar(_) | Slot::Main(_)) {
        return false;
    }
    let Some(content) = state.items.menu.inventory.content(from).cloned() else {
        return false;
    };
    let ids: &[&str] = if super::recipe::anvil_active(state) {
        &["anvil_input", "anvil_additional"]
    } else if super::recipe::grindstone_active(state) {
        &["target_item", "sacrificial_item"]
    } else if super::recipe::crafting_active(state) {
        &[]
    } else {
        return false;
    };
    let target = if ids.is_empty() {
        craft_target(state)
    } else {
        ids.iter().find_map(|id| empty_slot(state, id))
    };
    let Some(target) = target else {
        return false;
    };
    if !state.items.menu.accepts(target, &content) {
        return false;
    }
    match content {
        Content::Item(stack) => {
            let max = state.items.menu.slot_max(target, stack.def);
            let count = stack.count.min(max);
            if count == 0 {
                return false;
            }
            let mut placed = stack.clone();
            placed.count = count;
            state.items.menu.inventory.set(target, Some(placed));
            if stack.count > count {
                state.items.menu.inventory.set(
                    from,
                    Some(ItemStack {
                        count: stack.count - count,
                        ..stack
                    }),
                );
            } else {
                state.items.menu.inventory.set(from, None);
            }
        }
        Content::File(file) => {
            state
                .items
                .menu
                .inventory
                .set_content(target, Some(Content::File(file)));
            state.items.menu.inventory.set_content(from, None);
        }
    }
    true
}

fn empty_slot(state: &State, id: &str) -> Option<Slot> {
    let index = layout::slot_index(&state.layout, id)?;
    let slot = state.items.map.get(index).copied().flatten()?;
    state.items.menu.inventory.content(slot).is_none().then_some(slot)
}

fn craft_target(state: &State) -> Option<Slot> {
    for (index, entry) in state.layout.slots.iter().enumerate() {
        if !entry.id.starts_with("craft_") || entry.id == "craft_result" {
            continue;
        }
        let Some(slot) = state.items.map.get(index).copied().flatten() else {
            continue;
        };
        if state.items.menu.inventory.content(slot).is_none() {
            return Some(slot);
        }
    }
    None
}

fn menu_slot(state: &State, id: &str) -> Option<Slot> {
    let index = layout::slot_index(&state.layout, id)?;
    state.items.map.get(index).copied().flatten()
}

fn move_lapis(state: &mut State, from: Slot, mut stack: ItemStack, target: Slot) {
    let inventory = &mut state.items.menu.inventory;
    match inventory.content(target).cloned() {
        None => {
            let max = ItemStack::max_stack(stack.def);
            let moved = max.min(stack.count);
            if moved > 0 {
                inventory.set(
                    target,
                    Some(ItemStack {
                        count: moved,
                        ..stack.clone()
                    }),
                );
                stack.count -= moved;
            }
        }
        Some(Content::Item(existing)) if existing.same(&stack) => {
            let max = ItemStack::max_stack(stack.def);
            let space = max.saturating_sub(existing.count);
            let moved = space.min(stack.count);
            if moved > 0 {
                inventory.set(
                    target,
                    Some(ItemStack {
                        count: existing.count + moved,
                        ..existing
                    }),
                );
                stack.count -= moved;
            }
        }
        _ => {}
    }
    if stack.count == 0 {
        inventory.set(from, None);
    } else {
        inventory.set(from, Some(stack));
    }
}

fn move_one(
    state: &mut State,
    from: Slot,
    stack: ItemStack,
    target: Slot,
) {
    let inventory = &mut state.items.menu.inventory;
    if inventory.content(target).is_some() {
        return;
    }
    let count = stack.count;
    inventory.set(
        target,
        Some(ItemStack {
            count: 1,
            ..stack.clone()
        }),
    );
    if count <= 1 {
        inventory.set(from, None);
    } else {
        inventory.set(
            from,
            Some(ItemStack {
                count: count - 1,
                ..stack
            }),
        );
    }
}

fn move_file(state: &mut State, from: Slot, file: crate::hud::item::menu::FileRef, target: Slot) {
    let inventory = &mut state.items.menu.inventory;
    if inventory.content(target).is_some() {
        return;
    }
    inventory.set_content(target, Some(Content::File(file)));
    inventory.set_content(from, None);
}
