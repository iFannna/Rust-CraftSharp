use super::entity::{place_entity, sync_look_timer};
use super::icons::refresh_icons;
use super::shift::stop_shift_sampler;
use super::surface::render;
use super::tips::hide_tooltip;
use super::*;

pub fn set_visible_inner(state: &mut State) {
    let visible = state.config.visible;
    state.visible = visible;
    let show_model = state.config.show_model;
    if visible && show_model {
        // 控制页按需创建 3D 覆盖层，未打开物品栏或关闭模型时不占渲染进程
        let _ = state.app.emit("entity-view-warm", ());
    }
    let active = visible && show_model && state.layout.player.is_some();
    let _ = state.app.emit_to(
        "entity-view",
        "entity-active",
        serde_json::json!({ "visible": active }),
    );

    crate::hud::overlay::set_visible(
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
        if state.shown {
            // SAFETY: 蒙版先显示，物品栏再提到最前，并拿到键盘焦点处理 E/ESC/Q
            w::raise_overlay(state.hwnd);
            unsafe {
                w::SetForegroundWindow(state.hwnd);
            }
        }
    } else {
        if state.hidden_status_bar {
            state.hidden_status_bar = false;
            crate::hud::set_hidden_by_inventory(false);
        }
        hide_tooltip(state);
        stop_shift_sampler();
        state.tracked = false;
        state.press = None;
        state.drag = None;
        state.distribute = None;
        state.shift_sweeping = false;
        state.last_shift_slot = None;
        state.hover = None;
        state.drop_hover = None;
        state.q_down = false;
        state.last_move = None;
        if let Ok(mut sequence) = KEY_SEQUENCE.lock() {
            sequence.reset();
        }
        if state.shown {
            state.shown = false;
            // SAFETY: 只隐藏窗口
            unsafe {
                w::ShowWindow(state.hwnd, w::SW_HIDE);
            }
        }
        dragicon::hide("inventory");
    }
    place_entity(state);
    sync_look_timer(state);
}

/// 物品栏当前是否可见，供托盘菜单生成动态文案。
pub fn is_visible() -> bool {
    with_state(|state| state.visible).unwrap_or(false)
}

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

/// 收起物品栏并把可见性交回配置层持久化。
pub fn request_close(state: &mut State) {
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
