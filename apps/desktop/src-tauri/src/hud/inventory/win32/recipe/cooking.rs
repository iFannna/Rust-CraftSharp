//! 熔炉、高炉与烟熏炉：燃烧、烹饪进度与产物

use crate::hud::inventory::win32::{icons, items, surface, State};
use crate::hud::item::menu::{ItemStack, Slot};
use crate::hud::item::recipe;

struct Spec {
    kind: u8,
    input: &'static str,
    fuel: &'static str,
    result: &'static str,
}

const STYLES: [(&str, Spec); 3] = [
    (
        "furnace.png",
        Spec {
            kind: 0,
            input: "smelting_materials",
            fuel: "fuel",
            result: "smelting_result",
        },
    ),
    (
        "blast_furnace.png",
        Spec {
            kind: 1,
            input: "blast_furnace_input",
            fuel: "blast_furnace_fuel",
            result: "blast_furnace_result",
        },
    ),
    (
        "smoker.png",
        Spec {
            kind: 2,
            input: "smoker_input",
            fuel: "smoker_fuel",
            result: "smoker_result",
        },
    ),
];

fn spec(state: &State) -> Option<&'static Spec> {
    STYLES
        .iter()
        .find(|(style, _)| *style == state.style.file)
        .map(|(_, spec)| spec)
}

pub(super) fn active(state: &State) -> bool {
    spec(state).is_some_and(|spec| items::slot_of(state, spec.result).is_some())
}

pub(super) fn is_result(state: &State, slot: Slot) -> bool {
    spec(state)
        .and_then(|spec| super::result_slot(state, spec.result))
        .is_some_and(|result| result == slot)
}

pub(super) fn refresh(state: &mut State) {
    let Some(spec) = spec(state) else {
        reset_progress(state);
        return;
    };
    let input = super::input(state, spec.input).and_then(|content| content.item());
    if input.as_ref().map(|stack| stack.def) != state.cook_input {
        state.cook_input = input.as_ref().map(|stack| stack.def);
        state.cook_progress = 0;
    }
}

fn reset_progress(state: &mut State) {
    state.cook_input = None;
    state.cook_progress = 0;
    state.cook_time = 0;
    state.burn = 0;
    state.burn_total = 0;
}

pub(super) fn tick(state: &mut State) {
    let Some(spec) = spec(state) else {
        return;
    };
    let data = recipe::get();
    let input = super::input(state, spec.input).and_then(|content| content.item());
    let fuel = super::input(state, spec.fuel).and_then(|content| content.item());
    if input.as_ref().map(|stack| stack.def) != state.cook_input {
        state.cook_input = input.as_ref().map(|stack| stack.def);
        state.cook_progress = 0;
    }
    let cooking = input
        .as_ref()
        .and_then(|stack| data.cooking_at(spec.kind, stack.def));
    let fits = cooking
        .map(|recipe| fits(state, spec.result, recipe.result, recipe.count))
        .unwrap_or(false);
    let can_cook = cooking.is_some() && fits;

    let mut changed = false;
    if state.burn > 0 {
        state.burn -= 1;
        changed = true;
    } else if can_cook {
        if let Some(ticks) = fuel.as_ref().and_then(|stack| data.fuel(stack.def)) {
            state.burn_total = ticks;
            state.burn = ticks;
            super::consume_one(state, spec.fuel);
            changed = true;
        }
    }

    if can_cook && state.burn > 0 {
        let recipe = cooking.expect("cooking");
        state.cook_time = recipe.time;
        state.cook_progress += 1;
        changed = true;
        if state.cook_progress >= recipe.time {
            state.cook_progress = 0;
            super::consume_one(state, spec.input);
            store(state, spec.result, recipe.result, recipe.count);
        }
    } else if state.cook_progress != 0 {
        state.cook_progress = 0;
        changed = true;
    }
    if changed {
        repaint(state, spec);
    }
}

fn fits(state: &State, id: &str, def: u16, count: u16) -> bool {
    let Some(slot) = items::slot_of(state, id) else {
        return false;
    };
    match state.items.menu.inventory.stack(slot) {
        Some(existing) => {
            let result = ItemStack::new(def, count);
            existing.same(&result) && existing.count + count <= ItemStack::max_stack(def)
        }
        None => true,
    }
}

fn store(state: &mut State, id: &str, def: u16, count: u16) {
    let Some(slot) = items::slot_of(state, id) else {
        return;
    };
    let result = match state.items.menu.inventory.stack(slot) {
        Some(existing) => ItemStack {
            count: existing.count + count,
            ..existing
        },
        None => ItemStack::new(def, count),
    };
    state.items.menu.inventory.set(slot, Some(result));
}

fn repaint(state: &mut State, spec: &Spec) {
    let indices: Vec<usize> = [spec.input, spec.fuel, spec.result]
        .into_iter()
        .filter_map(|id| items::layout_index(state, id))
        .collect();
    icons::refresh_icons_for(state, Some(&indices));
    surface::render(state);
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    let Some(spec) = spec(state) else {
        return false;
    };
    let Some(content) = super::input(state, spec.result) else {
        return false;
    };
    if !super::deliver(state, content, quick) {
        return false;
    }
    super::clear(state, spec.result);
    items::after_change(state);
    true
}
