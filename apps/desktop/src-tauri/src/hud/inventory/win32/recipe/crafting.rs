//! 合成格结果：先修复合成的受损同类物品，再匹配原版有序、无序与转化配方

use crate::hud::inventory::enchant::data;
use crate::hud::inventory::win32::{items, State};
use crate::hud::item::max_damage;
use crate::hud::item::menu::{Content, ItemStack, Slot};
use crate::hud::item::recipe;
use crate::slots::Enchantment;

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
    repair(&grid).or_else(|| matched(&grid))
}

fn grid(state: &State) -> Option<Grid> {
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
        let stack = state.items.menu.inventory.stack(target);
        entries.push((order, slot.top, target, stack));
    }
    entries.sort_by_key(|entry| entry.0);
    let top = entries.first()?.1;
    let width = entries.iter().take_while(|entry| entry.1 == top).count();
    if width == 0 || entries.len() % width != 0 {
        return None;
    }
    Some(Grid {
        cells: entries.iter().map(|entry| entry.3.clone()).collect(),
        slots: entries.iter().map(|entry| entry.2).collect(),
        width,
    })
}

fn repair(grid: &Grid) -> Option<Plan> {
    let mut entries = Vec::new();
    for (index, cell) in grid.cells.iter().enumerate() {
        if let Some(stack) = cell {
            entries.push((index, stack));
        }
    }
    if entries.len() != 2 {
        return None;
    }
    let (first_index, first) = entries[0];
    let (second_index, second) = entries[1];
    if first.def != second.def
        || first.count != 1
        || second.count != 1
        || first.damage == 0
        || second.damage == 0
    {
        return None;
    }
    let max = max_damage(first.def)?;
    let remaining = max.saturating_sub(first.damage) as u64
        + max.saturating_sub(second.damage) as u64
        + (max as u64) * 5 / 100;
    let damage = (max as u64).saturating_sub(remaining) as u32;
    let mut enchantments: Vec<Enchantment> = Vec::new();
    for entry in first.enchantments.iter().chain(second.enchantments.iter()) {
        if !is_curse(&entry.id) {
            continue;
        }
        match enchantments.iter_mut().find(|other| other.id == entry.id) {
            Some(other) => other.level = other.level.max(entry.level),
            None => enchantments.push(entry.clone()),
        }
    }
    Some(Plan {
        result: ItemStack {
            def: first.def,
            count: 1,
            enchantments,
            damage,
            name: None,
            repair_cost: 0,
        },
        used: vec![grid.slots[first_index], grid.slots[second_index]],
    })
}

fn matched(grid: &Grid) -> Option<Plan> {
    let cells: Vec<Option<&ItemStack>> = grid.cells.iter().map(Option::as_ref).collect();
    let found = recipe::get().find(&cells, grid.width)?;
    let recipe = found.recipe;
    let used = (0..grid.cells.len())
        .filter(|index| found.used & (1 << index) != 0)
        .map(|index| grid.slots[index])
        .collect();
    Some(Plan {
        result: ItemStack::new(recipe.result, recipe.count),
        used,
    })
}

fn is_curse(id: &str) -> bool {
    data::get()
        .index(id)
        .and_then(|index| data::get().enchantment(index))
        .map(|info| info.curse)
        .unwrap_or(false)
}
