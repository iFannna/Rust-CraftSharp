use super::preview::arm_hover_timer;
use super::icons::{icon_size, refresh_icons};
use super::lifecycle::with_state;
use super::surface::render;
use super::tips::sync_tooltip;
use super::*;

pub(super) fn update_hover(state: &mut State, hover: Option<usize>) {
    if hover == state.hover {
        return;
    }
    state.hover = hover;
    state.hover_at = host::ticks();
    if hover.is_some() {
        arm_hover_timer(state);
    }
    sync_tooltip(state, hover);
    render(state);
}

pub(super) fn outside(state: &State, x: f32, y: f32) -> bool {
    let (left, top, right, bottom) = state.layout.bounds;
    let margin = OUTSIDE_MARGIN * state.dpi;
    x < left - margin || y < top - margin || x > right + margin || y > bottom + margin
}

/// 拖出交接：先把图标从格子里拿掉并清掉 key，系统拖放期间该格不再刷新。
pub(super) fn prepare_drag_out(state: &mut State) -> Option<(String, u32, String)> {
    let drag = state.drag.take()?;
    state.press = None;
    state.hover = None;
    sync_tooltip(state, None);

    let scope = state.config.scope();
    let slot = state.layout.slots[drag.source].id.clone();
    let Some(SlotItem::File { path, .. }) = slots::get(&scope, &slot) else {
        render(state);
        return None;
    };
    if slots::is_missing(&path) {
        render(state);
        return None;
    }

    let hidden = state.icons.get(drag.source).cloned().unwrap_or(None);
    let hidden_key = if drag.source < state.icon_keys.len() {
        std::mem::take(&mut state.icon_keys[drag.source])
    } else {
        String::new()
    };
    if drag.source < state.icons.len() {
        state.icons[drag.source] = None;
    }
    state.hidden_icon = Some((hidden, hidden_key));
    state.drag_source = Some(drag.source);
    // 交出去之前释放指针，否则系统拖放期间事件仍被本窗口独占
    state.host.release();
    dragicon::hide("inventory");
    render(state);

    let size = icon_size(state);
    Some((path, size, slot))
}

pub(super) fn finish_drag_out(
    state: &mut State,
    source: usize,
    result: crate::dragdrop::DragResult,
) {
    state.drag_source = None;
    if result.dropped && !result.same_source {
        // 落在本应用的格子上时数据已经由 Rust 一次搬走；
        // 落到桌面或资源管理器时只清空格子
        if !result.handled {
            let scope = state.config.scope();
            let id = state.layout.slots[source].id.clone();
            slots::clear(&scope, &id);
        }
        state.hidden_icon = None;
        refresh_icons(state);
        render(state);
        return;
    }

    if let Some((hidden, key)) = state.hidden_icon.take() {
        if source < state.icons.len() {
            state.icons[source] = hidden;
        }
        if source < state.icon_keys.len() {
            state.icon_keys[source] = key;
        }
    }
    refresh_icons(state);
    render(state);
}

/// 系统拖放会阻塞当前线程，只在 State 未被借用时调用。
pub(super) fn start_system_drag() {
    let Some((Some(job), Some(source))) = with_state(|state| {
        let source = state.drag.as_ref().map(|drag| drag.source);
        let job = prepare_drag_out(state);
        (job, source)
    }) else {
        return;
    };

    let (path, size, slot) = job;
    let result =
        crate::dragdrop::begin_file_drag(path, size, Some(("inventory".to_string(), slot)));
    with_state(|state| finish_drag_out(state, source, result));
}

pub(super) fn click_slot(state: &mut State, index: usize) {
    let scope = state.config.scope();
    let id = state.layout.slots[index].id.clone();
    if slots::get(&scope, &id).is_none() {
        return;
    }
    if state.config.click_mode == "single" {
        let _ = state.app.emit("inventory-open", &id);
        return;
    }
    let now = host::ticks();
    let double = state.last_click_slot == Some(index)
        && now.saturating_sub(state.last_click_at) < DOUBLE_CLICK_MS;
    if double {
        state.last_click_slot = None;
        state.last_click_at = 0;
        let _ = state.app.emit("inventory-open", &id);
    } else {
        state.last_click_slot = Some(index);
        state.last_click_at = now;
    }
}
