//! 切石机：输入物与可选配方列表

use crate::hud::inventory::win32::{draw, items, surface, State};
use crate::hud::item::menu::{Content, ItemStack};
use crate::hud::item::recipe;

const INPUT: &str = "stonecutter_input";
const RESULT: &str = "stonecutter_result";
const COLUMNS: usize = 4;
const ROWS: usize = 3;

pub(super) fn active(state: &State) -> bool {
    state.style.file == "stonecutter.png" && items::slot_of(state, RESULT).is_some()
}

fn recipes(state: &State) -> Vec<(u16, u16)> {
    let Some(input) = super::input(state, INPUT).and_then(|content| content.item()) else {
        return Vec::new();
    };
    recipe::get()
        .cutting_for(input.def)
        .into_iter()
        .map(|recipe| (recipe.result, recipe.count))
        .collect()
}

pub(super) fn refresh(state: &mut State) {
    let input = super::input(state, INPUT).and_then(|content| content.item());
    let def = input.map(|stack| stack.def);
    if def != state.stone_input {
        state.stone_input = def;
        state.stone_index = None;
        state.stone_scroll = 0;
    }
    let list = recipes(state);
    if state.stone_index.is_some_and(|index| index >= list.len()) {
        state.stone_index = None;
    }
    let rows = list.len().div_ceil(COLUMNS);
    state.stone_scroll = state.stone_scroll.min(rows.saturating_sub(ROWS));
    let content = state
        .stone_index
        .and_then(|index| list.get(index))
        .map(|(def, count)| Content::Item(ItemStack::new(*def, *count)));
    super::set_result(state, RESULT, content);
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    let Some(content) = super::input(state, RESULT) else {
        return false;
    };
    if !super::deliver(state, content, quick) {
        return false;
    }
    super::consume_one(state, INPUT);
    super::clear(state, RESULT);
    items::after_change(state);
    true
}

pub(super) fn click(state: &mut State, x: f32, y: f32) -> bool {
    if !active(state) {
        return false;
    }
    let unit = state.unit.max(1.0);
    let x = x / unit;
    let y = y / unit;
    if !(52.0..116.0).contains(&x) || !(16.0..70.0).contains(&y) {
        return false;
    }
    let list = recipes(state);
    let column = ((x - 52.0) / 16.0) as usize;
    let row = ((y - 16.0) / 18.0) as usize;
    let index = state.stone_scroll * COLUMNS + row * COLUMNS + column;
    if index < list.len() {
        state.stone_index = Some(index);
        super::refresh(state);
        items::after_change(state);
    }
    true
}

pub(super) fn wheel(state: &mut State, delta: f32) -> bool {
    if !active(state) {
        return false;
    }
    let rows = recipes(state).len().div_ceil(COLUMNS);
    let max = rows.saturating_sub(ROWS);
    if max == 0 {
        return true;
    }
    let step = if delta < 0.0 { 1 } else { -1 };
    state.stone_scroll = (state.stone_scroll as isize + step).clamp(0, max as isize) as usize;
    surface::render(state);
    true
}

pub(super) fn view(state: &State) -> Option<draw::StoneView> {
    if !active(state) {
        return None;
    }
    Some(draw::StoneView {
        recipes: recipes(state),
        selected: state.stone_index,
        scroll: state.stone_scroll,
    })
}
