use super::hooks::live_hover;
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
        .and_then(|id| layout::slot_index(&state.layout, id));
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

    let model = draw::Model {
        layout: &state.layout,
        background: &state.background,
        icons: &state.icons,
        hover,
        hover_green,
        player: state.preview.as_deref(),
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
    draw::draw(frame, &model);
    present(state);
}

/// 只重绘玩家区域，动画与光标跟随不触碰其他像素。
pub(super) fn render_preview(state: &mut State) {
    let width = state.layout.width.ceil().max(1.0) as u32;
    let height = state.layout.height.ceil().max(1.0) as u32;
    let sized = state
        .frame
        .as_ref()
        .map(|frame| frame.width == width && frame.height == height)
        .unwrap_or(false);
    if !sized {
        render(state);
        return;
    }
    let Some(clip) = draw::player_clip(&state.layout) else {
        return;
    };
    let preview = state.preview.clone();
    if let Some(frame) = state.frame.as_mut() {
        draw::draw_player(
            frame,
            &state.layout,
            &state.background,
            preview.as_deref(),
        );
    }
    if let (Some(dib), Some(frame), Some((x, y, _, _))) = (&state.dib, &state.frame, state.rect) {
        w::present_rect(state.hwnd, frame, dib, x, y, clip);
    }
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
