//! 合成格结果：先修复合成的受损同类物品，再匹配原版有序、无序与转化配方

use crate::hud::inventory::win32::{items, State};
use crate::hud::item::menu::{Content, ItemStack, Slot};
use crate::hud::item::recipe;

const RESULT: &str = "craft_result";

struct Plan {
    result: ItemStack,
    used: Vec<Slot>,
}

struct Grid {
    cells: Vec<Option<ItemStack>>,
    slots: Vec<Slot>,
    width: usize,
}

pub(super) fn active(state: &State) -> bool {
    matches!(
        state.style.file,
        "crafting_table.png" | "inventory.png" | "crafter.png"
    ) && items::slot_of(state, RESULT).is_some()
}

pub(super) fn is_result(state: &State, slot: Slot) -> bool {
    super::result_slot(state, RESULT) == Some(slot)
}

pub(super) fn refresh(state: &mut State) {
    let plan = compute(state);
    let content = plan.map(|plan| Content::Item(plan.result));
    super::set_result(state, RESULT, content);
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    if quick {
        let mut crafted = false;
        while let Some(plan) = compute(state) {
            if !super::deliver(state, Content::Item(plan.result), true) {
                break;
            }
            consume(state, &plan.used);
            crafted = true;
        }
        if crafted {
            items::after_change(state);
        }
        return crafted;
    }
    let Some(plan) = compute(state) else {
        return false;
    };
    if !super::deliver(state, Content::Item(plan.result), false) {
        return false;
    }
    consume(state, &plan.used);
    items::after_change(state);
    true
}

fn consume(state: &mut State, used: &[Slot]) {
    for slot in used {
        match state.items.menu.inventory.stack(*slot) {
            Some(stack) if stack.count > 1 => {
                state.items.menu.inventory.set(
                    *slot,
                    Some(ItemStack {
                        count: stack.count - 1,
                        ..stack
                    }),
                );
            }
            _ => state.items.menu.inventory.set(*slot, None),
        }
    }
}

fn compute(state: &State) -> Option<Plan> {
    let grid = grid(state)?;
    let cells: Vec<Option<&ItemStack>> = grid.cells.iter().map(Option::as_ref).collect();
    let crafted = recipe::craft(&cells, grid.width)?;
    let used = (0..grid.cells.len())
        .filter(|index| crafted.used & (1 << index) != 0)
        .map(|index| grid.slots[index])
        .collect();
    Some(Plan {
        result: crafted.result,
        used,
    })
}

fn grid(state: &State) -> Option<Grid> {
    let entries = entries(state)?;
    let width = width_of(&entries)?;
    let mut cells = Vec::with_capacity(entries.len());
    let mut slots = Vec::with_capacity(entries.len());
    for (_, _, target, _) in &entries {
        cells.push(state.items.menu.inventory.stack(*target));
        slots.push(*target);
    }
    Some(Grid {
        cells,
        slots,
        width,
    })
}

/// 合成格 id 与槽位，按 `craft_N` 顺序排列
fn entries(state: &State) -> Option<Vec<(u8, String, Slot, f32)>> {
    let mut entries = Vec::new();
    for (index, slot) in state.layout.slots.iter().enumerate() {
        let Some(order) = slot
            .id
            .strip_prefix("craft_")
            .and_then(|rest| rest.parse::<u8>().ok())
        else {
            continue;
        };
        let Some(target) = items::map_slot(state, index) else {
            continue;
        };
        entries.push((order, slot.id.clone(), target, slot.top));
    }
    entries.sort_by_key(|entry| entry.0);
    if entries.is_empty() {
        return None;
    }
    Some(entries)
}

fn width_of(entries: &[(u8, String, Slot, f32)]) -> Option<usize> {
    let top = entries.first()?.3;
    let width = entries.iter().take_while(|entry| entry.3 == top).count();
    (width > 0 && entries.len() % width == 0).then_some(width)
}

/// 合成格的格子 id 与宽度，合成书据此筛选配方
pub(crate) fn grid_slots(state: &State) -> Option<(Vec<String>, usize)> {
    let entries = entries(state)?;
    let width = width_of(&entries)?;
    Some((entries.into_iter().map(|entry| entry.1).collect(), width))
}

pub(crate) fn grid_dims(state: &State) -> Option<(usize, usize)> {
    let (slots, width) = grid_slots(state)?;
    Some((width, slots.len() / width))
}
