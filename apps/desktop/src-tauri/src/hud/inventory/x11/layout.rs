use super::entity::{place_entity, sync_look_timer};
use super::*;

pub(super) fn rebuild_layout(state: &mut State, reposition: bool) {
    state.dpi = state.host.dpi().max(1.0);
    let monitor = state.host.primary_area();
    let logical_width = (monitor.right - monitor.left) as f32 / state.dpi;
    let scale = (logical_width / 2560.0 * 6.0).max(1.0);
    state.unit = scale * state.dpi;
    state.layout = inventory_draw::compute(state.style, state.unit, &state.background);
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
            state.rect = Some((x, y, width, height));
        }
    }
    place_entity(state);
    sync_look_timer(state);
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
    let centered = || {
        (
            work.left + ((work.right - work.left) - width as i32) / 2,
            work.top + ((work.bottom - work.top) - height as i32) / 2,
        )
    };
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
