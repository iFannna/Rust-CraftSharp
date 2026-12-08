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
        return false;
    };
    if from == input || from == lapis {
        return false;
    }
    let Some(content) = state.items.menu.inventory.content(from).cloned() else {
        return true;
    };
    match content {
        Content::Item(stack) if crate::hud::item::item_ref(stack.def).0 == LAPIS => {
            move_lapis(state, from, stack, lapis);
        }
        Content::Item(stack) => move_one(state, from, stack.def, stack.count, stack.enchantments, input),
        Content::File(file) => move_file(state, from, file, input),
    }
    true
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
                        def: stack.def,
                        count: moved,
                        enchantments: stack.enchantments.clone(),
                    }),
                );
                stack.count -= moved;
            }
        }
        Some(Content::Item(existing)) if existing.def == stack.def => {
            let max = ItemStack::max_stack(stack.def);
            let space = max.saturating_sub(existing.count);
            let moved = space.min(stack.count);
            if moved > 0 {
                inventory.set(
                    target,
                    Some(ItemStack {
                        def: existing.def,
                        count: existing.count + moved,
                        enchantments: existing.enchantments,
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
    def: u16,
    count: u16,
    enchantments: Vec<crate::slots::Enchantment>,
    target: Slot,
) {
    let inventory = &mut state.items.menu.inventory;
    if inventory.content(target).is_some() {
        return;
    }
    inventory.set(
        target,
        Some(ItemStack {
            def,
            count: 1,
            enchantments: enchantments.clone(),
        }),
    );
    if count <= 1 {
        inventory.set(from, None);
    } else {
        inventory.set(
            from,
            Some(ItemStack {
                def,
                count: count - 1,
                enchantments,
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
