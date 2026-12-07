use super::preview::sync_preview_timer;
use super::icons::refresh_icons;
use super::lifecycle::with_state;
use super::surface::render;
use super::tips::{hide_tooltip, refresh_tooltip};
use super::*;

pub fn set_visible(visible: bool) {
    with_state(|state| {
        if state.config.visible == visible {
            return;
        }
        state.config.visible = visible;
        // 配置尚未到达时只记下目标状态，第一份配置会按它显示
        if !state.configured {
            return;
        }
        set_visible_inner(state);
    });
}

pub fn is_visible() -> bool {
    with_state(|state| state.visible).unwrap_or(false)
}

pub fn set_drop_hover(zone: Option<&str>) {
    with_state(|state| {
        state.drop_hover = zone.and_then(|id| layout::slot_index(&state.layout, id));
        render(state);
    });
}

pub fn slots_changed(_change: Option<&[String]>) {
    with_state(|state| {
        if !state.visible {
            return;
        }
        refresh_icons(state);
        refresh_tooltip(state);
        render(state);
    });
}

pub(super) fn set_visible_inner(state: &mut State) {
    let visible = state.config.visible;
    let was_visible = state.visible;
    // 重新打开时按当前显示器刷新缩放；此时仍视为隐藏，避免提前呈现
    if visible && !was_visible {
        layout::rebuild_layout(state, !state.config.remember_position);
    }
    state.visible = visible;
    sync_preview_timer(state);

    overlay::set_visible(
        visible && state.config.gray_overlay,
        state.config.gray_overlay_opacity,
    );

    if visible {
        if state.config.hide_status_bar && !crate::hud::hidden_by_inventory() {
            state.hidden_status_bar = true;
            crate::hud::set_hidden_by_inventory(true);
        }
        refresh_icons(state);
        render(state);
    } else {
        if state.hidden_status_bar {
            state.hidden_status_bar = false;
            crate::hud::set_hidden_by_inventory(false);
        }
        hide_tooltip(state);
        state.press = None;
        state.drag = None;
        state.drag_source = None;
        state.hidden_icon = None;
        state.hover = None;
        state.drop_hover = None;
        state.moving = None;
        state.left_down = false;
        state.last_click_slot = None;
        if state.shown {
            state.shown = false;
            state.host.hide();
        }
        state.host.timer(TIMER_REDRAW, 0, false);
        state.redraws = 0;
        dragicon::hide("inventory");
    }
}

pub(super) fn request_close(state: &mut State) {
    state.config.visible = false;
    set_visible_inner(state);
    let _ = state.app.emit("inventory-visibility", false);
}

pub(super) fn persist_position(state: &State) {
    if !state.config.remember_position {
        return;
    }
    let Some((x, y, _, _)) = state.rect else {
        return;
    };
    let _ = state.app.emit(
        "inventory-moved",
        serde_json::json!({
            "x": (x as f32 / state.dpi).round() as i32,
            "y": (y as f32 / state.dpi).round() as i32,
        }),
    );
}
