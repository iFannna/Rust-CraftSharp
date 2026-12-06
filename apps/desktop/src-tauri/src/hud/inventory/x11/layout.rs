use super::preview::{client_cursor, sync_preview_timer, update_preview_at};
use super::*;

/// 容器贴图按 GUI 缩放预放大一次，整窗重绘退化为同尺寸拷贝
pub(super) fn scale_background(
    source: &sprite::Sprite,
    layout: &layout::Layout,
    unit: f32,
) -> Rc<sprite::Sprite> {
    let width = (layout.image.0 as f32 * unit).round().max(1.0) as u32;
    let height = (layout.image.1 as f32 * unit).round().max(1.0) as u32;
    Rc::new(source.resized(width, height, false))
}

pub(super) fn rebuild_layout(state: &mut State, reposition: bool) {
    state.dpi = state.host.dpi().max(1.0);
    let monitor = state.host.primary_area();
    state.unit = crate::hud::gui::scale(
        monitor.right - monitor.left,
        monitor.bottom - monitor.top,
    ) as f32;
    state.layout = layout::compute(state.style, state.unit);
    if state.background_unit != state.unit {
        state.background = scale_background(&state.background_source, &state.layout, state.unit);
        state.background_unit = state.unit;
    }
    state.icons.resize(state.layout.slots.len(), None);
    state
        .icon_keys
        .resize(state.layout.slots.len(), String::new());
    if reposition || state.rect.is_none() {
        apply_geometry(state);
    } else if let Some((x, y, old_width, old_height)) = state.rect {
        let width = state.layout.width.ceil().max(1.0) as u32;
        let height = state.layout.height.ceil().max(1.0) as u32;
        if width != old_width || height != old_height {
            if state.config.remember_position {
                state.rect = Some((x, y, width, height));
            } else {
                // 缩放或样式变化导致尺寸变化，未记忆位置时重新居中
                apply_geometry(state);
            }
        }
    }
    sync_preview_timer(state);
    update_preview_at(state, client_cursor(state));
    push_drop_zones(state);
}

pub(super) fn push_drop_zones(state: &State) {
    let zones = state
        .layout
        .slots
        .iter()
        .map(|slot| crate::dragdrop::Zone {
            id: slot.id.clone(),
            left: slot.left as f64,
            top: slot.top as f64,
            width: slot.width as f64,
            height: slot.height as f64,
        })
        .collect();
    crate::dragdrop::set_zones("inventory", zones);
}

pub(super) fn apply_geometry(state: &mut State) {
    let width = state.layout.width.ceil().max(1.0) as u32;
    let height = state.layout.height.ceil().max(1.0) as u32;
    let saved = if state.config.remember_position {
        state.config.position.clone()
    } else {
        None
    };
    let work = state.host.work_area();
    let monitor = state.host.primary_area();
    let (gui_w, gui_h) = crate::hud::gui::screen_size(
        monitor.right - monitor.left,
        monitor.bottom - monitor.top,
    );
    let offset = crate::hud::gui::center(
        (gui_w, gui_h),
        (state.layout.image.0 as i32, state.layout.image.1 as i32),
    );
    let zoom = state.unit as i32;
    let centered = || (monitor.left + offset.0 * zoom, monitor.top + offset.1 * zoom);
    let (x, y) = match saved {
        Some(point) => {
            let x = (point.x as f32 * state.dpi).round() as i32;
            let y = (point.y as f32 * state.dpi).round() as i32;
            let visible = x + width as i32 > work.left
                && x < work.right
                && y + height as i32 > work.top
                && y < work.bottom;
            if visible {
                clamp_to_work(x, y, width, height, work)
            } else {
                centered()
            }
        }
        None => centered(),
    };
    state.rect = Some((x, y, width, height));
}

pub(super) fn clamp_to_work(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    work: host::Area,
) -> (i32, i32) {
    let max_x = (work.right - width as i32).max(work.left);
    let max_y = (work.bottom - height as i32).max(work.top);
    (x.clamp(work.left, max_x), y.clamp(work.top, max_y))
}
