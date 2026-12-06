use super::entity::raise_entity;
use super::*;

pub(super) fn hover_green(state: &State, index: usize) -> bool {
    slots::get(&state.config.scope(), &state.layout.slots[index].id).is_some()
        && host::ticks().saturating_sub(state.hover_at) >= HOVER_GREEN_MS
}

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
    let dimmed = state
        .config
        .cut_slot
        .as_deref()
        .and_then(|id| inventory_draw::slot_index(&state.layout, id));
    let hover = state.drop_hover.or(state.hover);
    let green = state
        .hover
        .filter(|index| state.drop_hover.is_none() && hover_green(state, *index))
        .is_some();

    let model = inventory_draw::Model {
        layout: &state.layout,
        background: &state.background,
        icons: &state.icons,
        hover,
        hover_green: green,
        show_player: state.config.show_model,
        drag_source: state
            .drag
            .as_ref()
            .map(|drag| drag.source)
            .or(state.drag_source),
        dimmed,
    };
    let Some(frame) = &mut state.frame else {
        return;
    };
    inventory_draw::draw(frame, &model);
    present(state);
}

pub(super) fn present(state: &mut State) {
    // 先映射并提层，再写像素，避免被遮挡过的区域留下旧画面
    if state.visible && !state.shown {
        state.shown = true;
        state.host.show();
        state.host.focus();
        state.host.raise();
        raise_entity(state);
        // 映射完成前提交的帧会被 mutter 丢弃，映射后再补两帧
        state.redraws = 2;
        state.host.timer(TIMER_REDRAW, 120, true);
    }

    if let (Some(drag), Some(origin)) = (&state.drag, state.rect) {
        if let Some(Some(icon)) = state.icons.get(drag.source) {
            dragicon::show(
                "inventory",
                &icon.sprite,
                origin.0 + drag.x.round() as i32,
                origin.1 + drag.y.round() as i32,
            );
        }
    } else {
        dragicon::hide("inventory");
    }

    if let (Some((x, y, _, _)), Some(frame)) = (state.rect, state.frame.as_ref()) {
        state.host.present(frame, x, y);
    }
}
