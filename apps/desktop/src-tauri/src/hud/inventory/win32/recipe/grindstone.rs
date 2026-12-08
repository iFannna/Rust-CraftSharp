//! 砂轮：去除普通附魔、保留诅咒，取结果给经验。

use crate::hud::inventory::enchant::data;
use crate::hud::inventory::win32::{items, State};
use crate::hud::item::max_damage;
use crate::hud::item::menu::{Content, ItemStack, Slot};
use crate::hud::random::JavaRandom;
use crate::slots::Enchantment;
use std::time::{SystemTime, UNIX_EPOCH};

const TARGET: &str = "target_item";
const SACRIFICE: &str = "sacrificial_item";
const RESULT: &str = "grindstone_result";

struct Plan {
    result: Content,
    xp: i32,
}

pub(super) fn active(state: &State) -> bool {
    items::slot_of(state, RESULT).is_some()
}

pub(super) fn is_result(state: &State, slot: Slot) -> bool {
    super::result_slot(state, RESULT) == Some(slot)
}

pub(super) fn refresh(state: &mut State) {
    let target = super::input(state, TARGET);
    let sacrifice = super::input(state, SACRIFICE);
    super::set_result(
        state,
        RESULT,
        compute(target.as_ref(), sacrifice.as_ref()).map(|plan| plan.result),
    );
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    let target = super::input(state, TARGET);
    let sacrifice = super::input(state, SACRIFICE);
    let Some(plan) = compute(target.as_ref(), sacrifice.as_ref()) else {
        return false;
    };
    if !super::deliver(state, plan.result, quick) {
        return false;
    }
    super::clear(state, TARGET);
    super::clear(state, SACRIFICE);
    if plan.xp > 0 {
        if let Some(level) = crate::settings::custom_exp_level() {
            let next = level.saturating_add(plan.xp) as i64;
            let _ = crate::settings::set_custom_exp_level(&state.app, next);
        }
    }
    if state.config.grindstone_sound {
        crate::hud::sound::grindstone(state.config.grindstone_volume);
    }
    items::after_change(state);
    true
}

fn curse(id: &str) -> bool {
    data::get()
        .index(id)
        .and_then(|index| data::get().enchantment(index))
        .map(|info| info.curse)
        .unwrap_or(false)
}

fn min_cost(enchantment: &Enchantment) -> i32 {
    data::get()
        .index(&enchantment.id)
        .and_then(|index| data::get().enchantment(index))
        .map(|info| info.min_cost(enchantment.level as i32).max(0))
        .unwrap_or(0)
}

fn repair_cost(enchantments: &[Enchantment]) -> u32 {
    enchantments
        .iter()
        .filter(|entry| curse(&entry.id))
        .fold(0u32, |cost, _| cost.saturating_mul(2).saturating_add(1))
}

fn strip(enchantments: &[Enchantment]) -> Vec<Enchantment> {
    enchantments
        .iter()
        .filter(|entry| curse(&entry.id))
        .cloned()
        .collect()
}

fn xp(target: Option<&Content>, sacrifice: Option<&Content>) -> i32 {
    let sum: i32 = [target, sacrifice]
        .into_iter()
        .flatten()
        .flat_map(|content| match content {
            Content::Item(stack) => stack.enchantments.as_slice(),
            Content::File(file) => file.enchantments.as_slice(),
        })
        .filter(|entry| !curse(&entry.id))
        .map(min_cost)
        .sum();
    if sum <= 0 {
        return 0;
    }
    let half = (sum + 1) / 2;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as i64)
        .unwrap_or(0);
    let mut rng = JavaRandom::new(nanos);
    half + rng.next_int_bound(half)
}

fn compute(target: Option<&Content>, sacrifice: Option<&Content>) -> Option<Plan> {
    if target.is_none() && sacrifice.is_none() {
        return None;
    }
    let amount = xp(target, sacrifice);
    let result = match (target, sacrifice) {
        (Some(target), Some(sacrifice)) => merge(target, sacrifice)?,
        (Some(item), None) | (None, Some(item)) => single(item)?,
        (None, None) => return None,
    };
    Some(Plan { result, xp: amount })
}

fn single(item: &Content) -> Option<Content> {
    let enchantments = match item {
        Content::Item(stack) => &stack.enchantments,
        Content::File(file) => &file.enchantments,
    };
    if enchantments.is_empty() {
        return None;
    }
    Some(strip_all(item.clone()))
}

fn merge(target: &Content, sacrifice: &Content) -> Option<Content> {
    let (Content::Item(target), Content::Item(sacrifice)) = (target, sacrifice) else {
        return None;
    };
    if target.def != sacrifice.def || target.count > 1 || sacrifice.count > 1 {
        return None;
    }
    let mut enchantments = target.enchantments.clone();
    for source in &sacrifice.enchantments {
        match enchantments.iter_mut().find(|entry| entry.id == source.id) {
            Some(entry) => entry.level = entry.level.max(source.level),
            None => enchantments.push(source.clone()),
        }
    }
    let mut result = target.clone();
    if let Some(max) = max_damage(target.def) {
        let remaining = max.saturating_sub(target.damage) as u64
            + max.saturating_sub(sacrifice.damage) as u64
            + (max as u64) * 5 / 100;
        result.damage = (max as u64).saturating_sub(remaining) as u32;
        result.count = 1;
    } else {
        if !target.same(sacrifice) || ItemStack::max_stack(target.def) < 2 {
            return None;
        }
        result.count = 2;
    }
    Some(strip_all(Content::Item(result)))
}

/// 去掉非诅咒附魔；附魔书清空后变回普通书
fn strip_all(content: Content) -> Content {
    match content {
        Content::Item(mut stack) => {
            stack.enchantments = strip(&stack.enchantments);
            stack.repair_cost = repair_cost(&stack.enchantments);
            let id = crate::hud::item::item_ref(stack.def).0;
            if id == "minecraft:enchanted_book" && stack.enchantments.is_empty() {
                if let Some((item, variant)) = crate::hud::items::plain_book() {
                    if let Some(def) = crate::hud::item::find_item(&item, variant) {
                        stack.def = def;
                    }
                }
            }
            Content::Item(stack)
        }
        Content::File(mut file) => {
            file.enchantments = strip(&file.enchantments);
            Content::File(file)
        }
    }
}
