//! 织布机：旗帜、染料与图案列表

use crate::hud::inventory::win32::{draw, items, surface, State};
use crate::hud::item::menu::{Content, ItemStack};
use crate::hud::item::recipe;
use crate::slots::BannerLayer;

const BANNER: &str = "loom_banner";
const DYE: &str = "loom_dye";
const PATTERN: &str = "loom_pattern";
const RESULT: &str = "loom_result";
const COLUMNS: usize = 4;
const ROWS: usize = 4;
const MAX_LAYERS: usize = 6;

pub(super) fn active(state: &State) -> bool {
    state.style.file == "loom.png" && items::slot_of(state, RESULT).is_some()
}

pub(super) fn patterns(state: &State) -> Vec<String> {
    let data = recipe::get();
    match super::input(state, PATTERN).and_then(|content| content.item()) {
        Some(stack) => data
            .patterns(stack.def)
            .map(<[String]>::to_vec)
            .unwrap_or_default(),
        None => data.base_patterns().to_vec(),
    }
}

pub(super) fn refresh(state: &mut State) {
    let item = super::input(state, PATTERN)
        .and_then(|content| content.item())
        .map(|stack| stack.def);
    if item != state.loom_item {
        state.loom_item = item;
        state.loom_pattern = None;
        state.loom_scroll = 0;
    }
    let patterns = patterns(state);
    if let Some(index) = state.loom_pattern {
        if index >= patterns.len() {
            state.loom_pattern = None;
        }
    }
    if state.loom_pattern.is_none() && patterns.len() == 1 {
        state.loom_pattern = Some(0);
    }
    clamp_scroll(state, patterns.len());
    let content = result(state, &patterns).map(Content::Item);
    super::set_result(state, RESULT, content);
}

fn clamp_scroll(state: &mut State, len: usize) {
    let rows = len.div_ceil(COLUMNS);
    let max = rows.saturating_sub(ROWS);
    state.loom_scroll = state.loom_scroll.min(max);
}

fn result(state: &State, patterns: &[String]) -> Option<ItemStack> {
    let banner = super::input(state, BANNER)?.item()?;
    if !recipe::Data::id_of(banner.def).ends_with("_banner") {
        return None;
    }
    let dye = super::input(state, DYE)?.item()?;
    let color = recipe::get().dye_item(recipe::Data::id_of(dye.def))?;
    let pattern = patterns.get(state.loom_pattern?)?;
    let mut components = banner.components.as_deref().cloned().unwrap_or_default();
    if components.banner.len() >= MAX_LAYERS {
        return None;
    }
    components.banner.push(BannerLayer {
        pattern: pattern.clone(),
        color: color.name.clone(),
    });
    Some(ItemStack {
        count: 1,
        components: Some(Box::new(components)),
        ..banner
    })
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    let Some(content) = super::input(state, RESULT) else {
        return false;
    };
    if !super::deliver(state, content, quick) {
        return false;
    }
    super::consume_one(state, BANNER);
    super::consume_one(state, DYE);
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
    if !(60.0..116.0).contains(&x) || !(13.0..69.0).contains(&y) {
        return false;
    }
    let patterns = patterns(state);
    let column = ((x - 60.0) / 14.0) as usize;
    let row = ((y - 13.0) / 14.0) as usize;
    let index = state.loom_scroll * COLUMNS + row * COLUMNS + column;
    if index < patterns.len() {
        state.loom_pattern = Some(index);
        super::refresh(state);
        items::after_change(state);
    }
    true
}

pub(super) fn wheel(state: &mut State, delta: f32) -> bool {
    if !active(state) {
        return false;
    }
    let len = patterns(state).len();
    let rows = len.div_ceil(COLUMNS);
    let max = rows.saturating_sub(ROWS);
    if max == 0 {
        return true;
    }
    let step = if delta < 0.0 { 1 } else { -1 };
    state.loom_scroll = (state.loom_scroll as isize + step).clamp(0, max as isize) as usize;
    surface::render(state);
    true
}

pub(super) fn view(state: &State) -> Option<draw::LoomView> {
    if !active(state) {
        return None;
    }
    let patterns = patterns(state);
    let overflow = super::input(state, BANNER)
        .and_then(|content| content.item())
        .and_then(|stack| stack.components)
        .map(|components| components.banner.len() >= MAX_LAYERS)
        .unwrap_or(false);
    Some(draw::LoomView {
        patterns,
        selected: state.loom_pattern,
        scroll: state.loom_scroll,
        overflow,
    })
}
