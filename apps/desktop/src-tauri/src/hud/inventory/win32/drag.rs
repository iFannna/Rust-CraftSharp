use super::icons::{icon_size, refresh_icons};
use super::surface::{render, render_slots};
use super::tips::{hide_tooltip, sync_tooltip};
use super::*;

pub(super) fn point_of(lparam: isize) -> (f32, f32) {
    let x = (lparam & 0xffff) as i16 as f32;
    let y = ((lparam >> 16) & 0xffff) as i16 as f32;
    (x, y)
}

/// 上一位置到当前位置之间的采样点：系统会合并鼠标移动消息，
/// 只处理落点会跳过快速划过的一两个格子。
pub(super) fn sweep_points(
    previous: Option<(f32, f32)>,
    x: f32,
    y: f32,
    step: f32,
) -> Vec<(f32, f32)> {
    let Some((from_x, from_y)) = previous else {
        return vec![(x, y)];
    };
    let dx = x - from_x;
    let dy = y - from_y;
    let distance = (dx * dx + dy * dy).sqrt();
    if distance <= step {
        return vec![(x, y)];
    }
    let count = ((distance / step).ceil() as usize).min(SWEEP_MAX_POINTS);
    let mut points = Vec::with_capacity(count);
    for index in 1..=count {
        let t = index as f32 / count as f32;
        points.push((from_x + dx * t, from_y + dy * t));
    }
    points
}

pub(super) fn outside(state: &State, x: f32, y: f32) -> bool {
    let (left, top, right, bottom) = state.layout.bounds;
    let margin = OUTSIDE_MARGIN * state.dpi;
    x < left - margin || y < top - margin || x > right + margin || y > bottom + margin
}

pub(super) fn drop_path(state: &mut State, previous: Option<(f32, f32)>, x: f32, y: f32) -> bool {
    if !state.q_down {
        return false;
    }
    let scope = state.config.scope();
    let mut ids = Vec::new();
    for (point_x, point_y) in sweep_points(previous, x, y, state.unit * SWEEP_STEP) {
        let Some(index) = layout::slot_at(&state.layout, point_x, point_y) else {
            continue;
        };
        if state.last_dropped == Some(index) {
            continue;
        }
        state.last_dropped = Some(index);
        let id = state.layout.slots[index].id.clone();
        if slots::get(&scope, &id).is_some() {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return false;
    }
    let hover_dropped = state
        .hover
        .map(|index| ids.contains(&state.layout.slots[index].id))
        .unwrap_or(false);
    slots::clear_many(&scope, ids);
    if hover_dropped {
        hide_tooltip(state);
    }
    sync_menu(state);
    refresh_icons(state);
    true
}

pub(super) fn update_hover(state: &mut State, hover: Option<usize>, force_render: bool) {
    let previous = state.hover;
    let changed = hover != previous;
    if changed {
        state.hover = hover;
    }
    sync_tooltip(state, hover);
    if force_render {
        render(state);
    } else if changed {
        let mut slots = Vec::with_capacity(2);
        slots.extend(previous);
        slots.extend(hover);
        render_slots(state, &slots);
    }
}

pub(super) fn begin_drag(state: &mut State, x: f32, y: f32) {
    let Some(press) = state.press.take() else {
        return;
    };
    state.drag = Some(Drag {
        source: press.slot,
        target: press.slot,
        x,
        y,
    });
    state.hover = None;
    hide_tooltip(state);
    render(state);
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
    dragicon::hide("inventory");
    render(state);

    let size = icon_size(state);
    Some((path, size, slot))
}

/// 文件数据变化后同步样式菜单，两个窗口共用
pub(super) fn sync_menu(state: &mut State) {
    if state.creative.is_some() {
        creative::sync_from_slots(state);
    } else {
        items::sync_from_slots(state);
    }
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
        sync_menu(state);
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

/// 系统拖放会阻塞消息循环，只在 State 未被借用时调用。
/// 阻塞期间本窗口仍能收到其它窗口发起的拖入悬停与落点。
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
