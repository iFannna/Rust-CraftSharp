//! 快捷移动：附魔台、铁砧、砂轮与合成格的 Shift 放入按原版语义。

use super::*;

const LAPIS: &str = "minecraft:lapis_lazuli";

/// 附魔台：青金石进副槽，其他物品/文件取一件进主槽；从输入格回背包走原版反向顺序
pub(in crate::hud::inventory::win32) fn shift(state: &mut State, from: Slot) -> bool {
    if state.creative.is_some() {
        return false;
    }
    let (Some(input), Some(lapis)) = (
        menu_slot(state, "enchanting_item"),
        menu_slot(state, "enchanting_lapis"),
    ) else {
        return quick_fill(state, from);
    };
    if from == input || from == lapis {
        if let Some(content) = state.items.menu.inventory.content(from).cloned() {
            fill(state, from, &content, &backpack_backward());
        }
        return true;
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

/// 铁砧、砂轮与工作台的 Shift 快捷放入；失败语义按各自原版菜单处理
pub(in crate::hud::inventory::win32) fn quick_fill(state: &mut State, from: Slot) -> bool {
    if state.creative.is_some() {
        return false;
    }
    if !matches!(from, Slot::Hotbar(_) | Slot::Main(_)) {
        return false;
    }
    let Some(content) = state.items.menu.inventory.content(from).cloned() else {
        return false;
    };
    if super::recipe::anvil_active(state) {
        if let Some(targets) = slots_of(state, &["anvil_input", "anvil_additional"]) {
            fill(state, from, &content, &targets);
        }
        // 铁砧放不下时原版不做任何后备操作
        return true;
    }
    if super::recipe::grindstone_active(state) {
        let Some(targets) = slots_of(state, &["target_item", "sacrificial_item"]) else {
            return true;
        };
        let full = targets
            .iter()
            .all(|slot| state.items.menu.inventory.content(*slot).is_some());
        // 两格都占用时原版在快捷栏与主背包之间对调
        if full {
            return false;
        }
        fill(state, from, &content, &targets);
        return true;
    }
    if super::recipe::crafting_active(state) {
        // 生存物品栏的 2x2 合成格原版不接受 Shift 填入
        if state.style.file != "crafting_table.png" {
            return false;
        }
        let targets = craft_slots(state);
        if targets.is_empty() {
            return false;
        }
        // 合成格放不下时回退到快捷栏与主背包对调
        return fill(state, from, &content, &targets);
    }
    false
}

/// 原版 moveItemStackTo：先补满同类栈，再放入第一个空且允许的格子
fn fill(state: &mut State, from: Slot, content: &Content, targets: &[Slot]) -> bool {
    match content {
        Content::Item(stack) => {
            let mut stack = stack.clone();
            let original = stack.count;
            let max_stack = ItemStack::max_stack(stack.def);
            for target in targets {
                let Some(existing) = state.items.menu.inventory.stack(*target) else {
                    continue;
                };
                if !existing.same(&stack) {
                    continue;
                }
                let max = state.items.menu.slot_max(*target, stack.def).min(max_stack);
                let space = max.saturating_sub(existing.count);
                if space == 0 {
                    continue;
                }
                let moved = space.min(stack.count);
                state.items.menu.inventory.set(
                    *target,
                    Some(ItemStack {
                        count: existing.count + moved,
                        ..existing
                    }),
                );
                stack.count -= moved;
                if stack.count == 0 {
                    break;
                }
            }
            if stack.count > 0 {
                for target in targets {
                    if state.items.menu.inventory.content(*target).is_some() {
                        continue;
                    }
                    if !state.items.menu.accepts(*target, content) {
                        continue;
                    }
                    let max = state.items.menu.slot_max(*target, stack.def).min(max_stack);
                    let moved = max.min(stack.count);
                    if moved == 0 {
                        continue;
                    }
                    state.items.menu.inventory.set(
                        *target,
                        Some(ItemStack {
                            count: moved,
                            ..stack.clone()
                        }),
                    );
                    stack.count -= moved;
                    break;
                }
            }
            if stack.count == original {
                return false;
            }
            state
                .items
                .menu
                .inventory
                .set(from, (stack.count > 0).then_some(stack));
            true
        }
        Content::File(file) => {
            for target in targets {
                if state.items.menu.inventory.content(*target).is_some() {
                    continue;
                }
                if !state.items.menu.accepts(*target, content) {
                    continue;
                }
                state
                    .items
                    .menu
                    .inventory
                    .set_content(*target, Some(Content::File(file.clone())));
                state.items.menu.inventory.set_content(from, None);
                return true;
            }
            false
        }
    }
}

fn slots_of(state: &State, ids: &[&str]) -> Option<Vec<Slot>> {
    ids.iter().map(|id| menu_slot(state, id)).collect()
}

fn craft_slots(state: &State) -> Vec<Slot> {
    state
        .layout
        .slots
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.id.starts_with("craft_") && entry.id != "craft_result")
        .filter_map(|(index, _)| state.items.map.get(index).copied().flatten())
        .collect()
}

/// 原版反向移动：快捷栏末尾到开头，再主背包末尾到开头
fn backpack_backward() -> Vec<Slot> {
    let mut order: Vec<Slot> = (0..9).rev().map(Slot::Hotbar).collect();
    order.extend((0..27).rev().map(Slot::Main));
    order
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

fn move_one(state: &mut State, from: Slot, stack: ItemStack, target: Slot) {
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
