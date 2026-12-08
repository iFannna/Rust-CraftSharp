//! 合成格修复配方：两个同类受损物品合成，修复耐久并只保留诅咒。

use crate::hud::inventory::enchant::data;
use crate::hud::inventory::win32::{items, State};
use crate::hud::item::max_damage;
use crate::hud::item::menu::{Content, ItemStack, Slot};
use crate::slots::Enchantment;

const RESULT: &str = "craft_result";

struct Plan {
    result: ItemStack,
    used: Vec<Slot>,
}

pub(super) fn active(state: &State) -> bool {
    matches!(state.style.file, "crafting_table.png" | "inventory.png")
        && items::slot_of(state, RESULT).is_some()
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
    let Some(plan) = compute(state) else {
        return false;
    };
    if !super::deliver(state, Content::Item(plan.result), quick) {
        return false;
    }
    for slot in plan.used {
        match state.items.menu.inventory.stack(slot) {
            Some(stack) if stack.count > 1 => {
                state.items.menu.inventory.set(
                    slot,
                    Some(ItemStack {
                        count: stack.count - 1,
                        ..stack
                    }),
                );
            }
            _ => state.items.menu.inventory.set(slot, None),
        }
    }
    items::after_change(state);
    true
}

fn compute(state: &State) -> Option<Plan> {
    let mut entries = Vec::new();
    for (index, slot) in state.layout.slots.iter().enumerate() {
        if !slot.id.starts_with("craft_") || slot.id == RESULT {
            continue;
        }
        let Some(target) = state.items.map.get(index).copied().flatten() else {
            continue;
        };
        if let Some(Content::Item(stack)) = state.items.menu.inventory.content(target) {
            entries.push((target, stack.clone()));
        }
    }
    if entries.len() != 2 {
        return None;
    }
    let (first_slot, first) = &entries[0];
    let (second_slot, second) = &entries[1];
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
        used: vec![*first_slot, *second_slot],
    })
}

fn is_curse(id: &str) -> bool {
    data::get()
        .index(id)
        .and_then(|index| data::get().enchantment(index))
        .map(|info| info.curse)
        .unwrap_or(false)
}
