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
    show_tooltip(state, index, &item);
}

pub(super) fn show_tooltip(state: &mut State, index: usize, item: &SlotItem) {
    if !state.config.show_tooltip {
        return;
    }
    let Some((x, y, _, _)) = state.rect else {
        return;
    };
    let slot = &state.layout.slots[index];
    let anchor = tooltip::RectF {
        left: x as f32 + slot.left,
        top: y as f32 + slot.top,
        right: x as f32 + slot.left + slot.width,
        bottom: y as f32 + slot.top + slot.height,
    };
    let work = w::work_area(state.hwnd);
    let work = tooltip::RectF {
        left: work.left as f32,
        top: work.top as f32,
        right: work.right as f32,
        bottom: work.bottom as f32,
    };
    let lines = super::super::tooltip_lines(&state.config, item);
    tooltip::show(&lines, state.unit, &anchor, &work);
}

pub(super) fn sync_tooltip(state: &mut State, hover: Option<usize>) {
    if hover == state.tooltip_slot {
        return;
    }
    state.tooltip_slot = hover;
    match hover {
        Some(index) => {
            if state.config.show_tooltip {
                if let Some(item) = slots::get(&state.config.scope(), &state.layout.slots[index].id)
                {
                    show_tooltip(state, index, &item);
                }
            }
        }
        None => tooltip::hide(),
    }
}
