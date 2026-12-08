//! 酿造台：燃料、原料与三瓶药水的转化

use crate::hud::inventory::win32::{icons, items, surface, State};
use crate::hud::item::menu::ItemStack;
use crate::hud::item::recipe;

const FUEL: &str = "blaze_powder";
const REAGENT: &str = "materials";
const POTIONS: [&str; 3] = ["potion_0", "potion_1", "potion_2"];
const BREW_TIME: u16 = 400;
const FUEL_USES: u16 = 20;

pub(super) fn active(state: &State) -> bool {
    state.style.file == "brewing_stand.png" && items::slot_of(state, POTIONS[0]).is_some()
}

pub(super) fn refresh(state: &mut State) {
    if !active(state) {
        state.brew_progress = 0;
        state.brew_uses = 0;
    }
}

pub(super) fn tick(state: &mut State) {
    if !active(state) {
        return;
    }
    let data = recipe::get();
    let Some(reagent) = super::input(state, REAGENT).and_then(|content| content.item()) else {
        state.brew_progress = 0;
        return;
    };
    let mut brews = Vec::new();
    for slot in POTIONS {
        let Some(potion) = super::input(state, slot).and_then(|content| content.item()) else {
            continue;
        };
        let Some(recipe) = data.brew_for(potion.def, reagent.def) else {
            continue;
        };
        let Some(def) = data.potion_def(&recipe.output, recipe.output_potion) else {
            continue;
        };
        brews.push((slot, def));
    }
    if brews.is_empty() {
        state.brew_progress = 0;
        return;
    }
    if state.brew_uses == 0 {
        let Some(fuel) = super::input(state, FUEL).and_then(|content| content.item()) else {
            state.brew_progress = 0;
            return;
        };
        if recipe::Data::id_of(fuel.def) != "minecraft:blaze_powder" {
            state.brew_progress = 0;
            return;
        }
        super::consume_one(state, FUEL);
        state.brew_uses = FUEL_USES;
    }
    state.brew_progress += 1;
    if state.brew_progress >= BREW_TIME {
        state.brew_progress = 0;
        state.brew_uses = state.brew_uses.saturating_sub(1);
        super::consume_one(state, REAGENT);
        for (slot, def) in brews {
            if let Some(slot) = items::slot_of(state, slot) {
                let stack = state
                    .items
                    .menu
                    .inventory
                    .stack(slot)
                    .map(|stack| ItemStack {
                        def,
                        count: 1,
                        ..stack
                    })
                    .unwrap_or(ItemStack::new(def, 1));
                state.items.menu.inventory.set(slot, Some(stack));
            }
        }
    }
    repaint(state);
}

fn repaint(state: &mut State) {
    let indices: Vec<usize> = [FUEL, REAGENT, POTIONS[0], POTIONS[1], POTIONS[2]]
        .into_iter()
        .filter_map(|id| items::layout_index(state, id))
        .collect();
    icons::refresh_icons_for(state, Some(&indices));
    surface::render(state);
}
