use super::entity::live_hover;
use super::*;

pub(super) fn render(state: &mut State) {
    let width = state.layout.width.ceil().max(1.0) as u32;
    let height = state.layout.height.ceil().max(1.0) as u32;
    if state
        .frame
        .as_ref()
        .map(|frame| frame.width != width || frame.height != height)
        .unwrap_or(true)
    {
        state.frame = Some(Frame::new(width, height));
    }
    if state
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true)
    {
        state.dib = Dib::new(width, height);
    }
    let dimmed = state
        .config
        .cut_slot
        .as_deref()
        .and_then(|id| inventory_draw::slot_index(&state.layout, id));
    let hover_slot = if state.shift_sweeping && state.left_down {
        live_hover(state)
    } else {
        state.hover
    };
    let hover = state.drop_hover.or(hover_slot);
    let hover_green = state.drop_hover.is_none()
        && hover_slot
            .filter(|index| Some(*index) == state.hover)
            .map(|index| hover_green(state, index))
            .unwrap_or(false);

    let model = inventory_draw::Model {
        layout: &state.layout,
        background: &state.background,
        icons: &state.icons,
        hover,
        hover_green,
        show_player: state.config.show_model,
        drag_source: if state.distribute.is_some() {
            None
        } else {
            state
                .drag
                .as_ref()
                .map(|drag| drag.source)
                .or(state.drag_source)
        },
        dimmed,
    };

    let Some(frame) = &mut state.frame else {
        return;
    };
    inventory_draw::draw(frame, &model);
    present(state);
}

pub(super) fn present(state: &mut State) {
    if let (Some(drag), Some(origin)) = (&state.drag, state.rect) {
        if let Some(Some(icon)) = state.icons.get(drag.source) {
            dragicon::show(
                "inventory",
                &icon.sprite,
                origin.0 + drag.x.round() as i32,
                origin.1 + drag.y.round() as i32,
            );
        }
    } else if state.drag_source.is_none() {
        dragicon::hide("inventory");
    }

    if let (Some(dib), Some((x, y, _, _)), Some(frame)) = (&state.dib, state.rect, &state.frame) {
        w::present(state.hwnd, frame, dib, x, y);
    }

    if state.visible && !state.shown {
        state.shown = true;
        // SAFETY: 只显示窗口
        unsafe {
            w::ShowWindow(state.hwnd, w::SW_SHOWNOACTIVATE);
        }
    }
}

pub(super) fn hover_green(state: &State, index: usize) -> bool {
    slots::get(&state.config.scope(), &state.layout.slots[index].id).is_some()
        && w::ticks().saturating_sub(state.hover_at) >= HOVER_GREEN_MS
}
