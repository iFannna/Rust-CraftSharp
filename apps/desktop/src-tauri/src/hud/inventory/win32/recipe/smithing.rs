//! 锻造台：下界合金升级与盔甲纹饰

use crate::hud::inventory::win32::{items, State};
use crate::hud::item::menu::{Content, ItemStack, Slot};
use crate::hud::item::recipe;
use crate::slots::Trim;

const RESULT: &str = "smithing_result";

pub(super) fn active(state: &State) -> bool {
    state.style.file == "smithing.png" && items::slot_of(state, RESULT).is_some()
}

pub(super) fn is_result(state: &State, slot: Slot) -> bool {
    super::result_slot(state, RESULT) == Some(slot)
}

pub(super) fn refresh(state: &mut State) {
    let content = compute(state).map(Content::Item);
    super::set_result(state, RESULT, content);
}

fn compute(state: &State) -> Option<ItemStack> {
    let template = super::input(state, "smithing_template")?.item()?;
    let base = super::input(state, "armor")?.item()?;
    let addition = super::input(state, "smithing_materials")?.item()?;
    let data = recipe::get();
    if let Some(recipe) = data.transform_for(template.def, base.def, addition.def) {
        return Some(ItemStack {
            def: recipe.result,
            count: 1,
            ..base
        });
    }
    let recipe = data.trim_for(template.def, base.def, addition.def)?;
    let mut components = base.components.as_deref().cloned().unwrap_or_default();
    components.trim = Some(Trim {
        pattern: recipe.pattern.clone(),
        material: recipe::Data::id_of(addition.def).to_string(),
    });
    Some(ItemStack {
        count: 1,
        components: Some(Box::new(components)),
        ..base
    })
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    let Some(content) = super::input(state, RESULT) else {
        return false;
    };
    if !super::deliver(state, content, quick) {
        return false;
    }
    for id in ["smithing_template", "armor", "smithing_materials"] {
        super::consume_one(state, id);
    }
    items::after_change(state);
    true
}
