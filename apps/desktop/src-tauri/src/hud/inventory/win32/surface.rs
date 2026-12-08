use super::hooks::live_hover;
use super::*;
use crate::hud::sprite::Clip;

pub(super) fn render(state: &mut State) {
    if state.creative.is_some() {
        cycle::sync_timer(state);
        creative::render_now(state);
        return;
    }
    ensure_surface(state);
    paint(state, None);
    present(state);
    cycle::sync_timer(state);
}

/// 只重绘给定格子所在区域，悬停与扫格不再整窗合成
pub(super) fn render_slots(state: &mut State, slots: &[usize]) {
    if state.creative.is_some() {
        creative::render_slots(state, slots);
        return;
    }
    ensure_surface(state);
    let mut clips: Vec<Clip> = Vec::with_capacity(slots.len());
    for index in slots {
        let Some(slot) = state.layout.slots.get(*index) else {
            continue;
        };
        let clip = Clip {
            left: slot.left.floor() as i32,
            top: slot.top.floor() as i32,
            right: (slot.left + slot.width).ceil() as i32,
            bottom: (slot.top + slot.height).ceil() as i32,
        };
        if !clips.contains(&clip) {
            clips.push(clip);
        }
    }
    for clip in clips {
        paint(state, Some(clip));
        present_clip(state, clip);
    }
}

fn ensure_surface(state: &mut State) {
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
}

fn paint(state: &mut State, clip: Option<Clip>) {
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
    let hover = if state.config.hover_effect || state.drop_hover.is_some() {
        state.drop_hover.or(hover_slot)
    } else {
        None
    };

    let drag_icon = match state.items.drag.as_ref() {
        Some(_) => match state.items.menu.carried.as_ref() {
            Some(crate::hud::item::menu::Content::Item(stack)) => {
                crate::hud::item::item_icon(stack.def, state.unit.round() as u32)
            }
            Some(crate::hud::item::menu::Content::File(_)) => state.file_carry_icon.clone(),
            None => None,
        },
        None => None,
    };
    let drag_indices: &[usize] = state
        .items
        .drag
        .as_ref()
        .map(|drag| drag.indices.as_slice())
        .unwrap_or(&[]);
    let drag_count = match (state.items.drag.as_ref(), state.items.menu.carried_item()) {
        (Some(drag), Some(stack)) => {
            let count = crate::hud::item::menu::Menu::drag_place_count(
                drag.slots.len(),
                drag.kind,
                stack,
            );
            (count > 1).then_some(count)
        }
        _ => None,
    };
    let model = draw::Model {
        layout: &state.layout,
        background: &state.background,
        icons: &state.icons,
        hover,
        player: state.preview.as_deref(),
        drag_source: state
            .drag
            .as_ref()
            .map(|drag| drag.source)
            .or(state.drag_source),
        drag_indices,
        drag_icon: drag_icon.as_deref(),
        drag_count,
        dimmed,
        now: w::ticks(),
        cycle_at: state.cycle_at,
    };

    let Some(frame) = &mut state.frame else {
        return;
    };
    frame.set_clip(clip);
    draw::draw(frame, &model);
    frame.set_clip(None);
}

/// 只重绘玩家区域，动画与光标跟随不触碰其他像素。
pub(super) fn render_preview(state: &mut State) {
    if state.creative.is_some() {
        return;
    }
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
    present_clip(state, clip);
}

fn present_clip(state: &mut State, clip: Clip) {
    if let (Some(dib), Some((x, y, _, _)), Some(frame)) = (&state.dib, state.rect, &state.frame) {
        w::present_rect(state.hwnd, frame, dib, x, y, clip);
    }
}

pub(super) fn present(state: &mut State) {
    present_drag(state);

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

/// 拖动或分发时浮层只跟随光标移动，不触发整窗重绘
pub(super) fn present_drag(state: &State) {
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
}
