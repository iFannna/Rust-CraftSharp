use super::*;

pub(super) fn hide_tooltip(state: &mut State) {
    if state.tooltip_slot.take().is_some() {
        tooltip::hide();
    }
}

pub(super) fn refresh_tooltip(state: &mut State) {
    let Some(index) = state.tooltip_slot else {
        return;
    };
    let slot = &state.layout.slots[index];
    if !state.config.show_tooltip {
        hide_tooltip(state);
        return;
    }
    let Some(item) = slots::get(&state.config.scope(), &slot.id) else {
        hide_tooltip(state);
        return;
    };
    show_tooltip(state, &item);
}

pub(super) fn show_tooltip(state: &mut State, item: &SlotItem) {
    if !state.config.show_tooltip || state.rect.is_none() || state.items.menu.carried.is_some() {
        return;
    }
    let work = w::work_area(state.hwnd);
    let work = tooltip::RectF {
        left: work.left as f32,
        top: work.top as f32,
        right: work.right as f32,
        bottom: work.bottom as f32,
    };
    let cursor = w::cursor_pos();
    let point = (cursor.x as f32, cursor.y as f32);
    if let Some((def, _count)) = crate::hud::items::stack(item) {
        tooltip::show_item(def, state.lang, state.advanced, state.unit, point, &work);
        return;
    }
    let lines = super::super::tooltip_lines(&state.config, item);
    tooltip::show_cursor(&lines, state.unit, point, &work);
}

pub(super) fn sync_tooltip(state: &mut State, hover: Option<usize>) {
    if hover == state.tooltip_slot {
        return;
    }
    state.tooltip_slot = hover;
    match hover {
        Some(index) => {
            if state.config.show_tooltip {
                match slots::get(&state.config.scope(), &state.layout.slots[index].id) {
                    Some(item) => show_tooltip(state, &item),
                    None => tooltip::hide(),
                }
            }
        }
        None => tooltip::hide(),
    }
}
