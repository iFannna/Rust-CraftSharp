use super::drag::{click_slot, outside, start_system_drag, update_hover};
use super::preview::on_timer;
use super::icons::refresh_icons;
use super::layout::rebuild_layout;
use super::lifecycle::with_state;
use super::surface::render;
use super::tips::{hide_tooltip, refresh_tooltip, sync_tooltip};
use super::visibility::{persist_position, request_close};
use super::*;

pub(super) fn dispatch(event: Event) {
    let drag_out = with_state(|state| match event {
        Event::Move(x, y) => on_move(state, x, y),
        Event::Leave => {
            on_leave(state);
            false
        }
        Event::Down(x, y) => {
            on_down(state, x, y);
            false
        }
        Event::Up(x, y) => {
            on_up(state, x, y);
            false
        }
        Event::Menu(x, y) => {
            on_menu(state, x, y);
            false
        }
        Event::KeyDown(key) => {
            on_key(state, key);
            false
        }
        Event::KeyUp(_) => false,
        Event::CaptureLost => {
            on_capture_lost(state);
            false
        }
        Event::Timer(id) => {
            on_timer(state, id);
            false
        }
        Event::DpiChanged => {
            rebuild_layout(state, false);
            refresh_icons(state);
            render(state);
            false
        }
        _ => false,
    })
    .unwrap_or(false);
    if drag_out {
        start_system_drag();
    }
}

/// 返回 true 表示拖拽离开物品栏，交由系统接管。
pub(super) fn on_move(state: &mut State, x: f32, y: f32) -> bool {
    if let Some((cursor, origin)) = state
        .moving
        .as_ref()
        .map(|moving| (moving.cursor, moving.origin))
    {
        let now = state.host.cursor();
        let nx = origin.0 + now.x - cursor.x;
        let ny = origin.1 + now.y - cursor.y;
        if let Some((_, _, width, height)) = state.rect {
            state.rect = Some((nx, ny, width, height));
        }
        render(state);
        return false;
    }

    if state.drag.is_some() {
        if outside(state, x, y) {
            return true;
        }
        if let Some(drag) = &mut state.drag {
            drag.x = x;
            drag.y = y;
            drag.target = layout::slot_at(&state.layout, x, y).unwrap_or(drag.source);
        }
        render(state);
        return false;
    }

    if let Some(press) = &state.press {
        let distance = ((x - press.x).powi(2) + (y - press.y).powi(2)).sqrt();
        let ready = host::ticks().saturating_sub(press.at) >= LONG_PRESS_MS;
        if ready && distance > DRAG_THRESHOLD {
            let source = press.slot;
            state.press = None;
            state.drag = Some(Drag {
                source,
                target: source,
                x,
                y,
            });
            state.hover = None;
            hide_tooltip(state);
            state.host.capture();
            render(state);
        }
        return false;
    }

    update_hover(state, layout::slot_at(&state.layout, x, y));
    if state.tooltip_slot.is_some() {
        refresh_tooltip(state);
    }
    false
}

pub(super) fn on_down(state: &mut State, x: f32, y: f32) {
    state.left_down = true;
    state.host.capture();
    state.host.focus();

    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        state.hover = None;
        sync_tooltip(state, None);
        if !state.config.locked {
            if let Some((wx, wy, _, _)) = state.rect {
                state.moving = Some(WindowMove {
                    cursor: state.host.cursor(),
                    origin: (wx, wy),
                });
            }
        }
        render(state);
        return;
    };
    state.press = Some(Press {
        slot: index,
        x,
        y,
        at: host::ticks(),
    });
}

pub(super) fn on_up(state: &mut State, x: f32, y: f32) {
    state.left_down = false;
    state.host.release();

    if state.moving.take().is_some() {
        persist_position(state);
        return;
    }

    if let Some(drag) = state.drag.take() {
        if drag.target != drag.source {
            let scope = state.config.scope();
            let source = state.layout.slots[drag.source].id.clone();
            let target = state.layout.slots[drag.target].id.clone();
            slots::swap(&scope, &source, &target);
            refresh_icons(state);
        }
        state.press = None;
        render(state);
        update_hover(state, layout::slot_at(&state.layout, x, y));
        return;
    }

    let Some(press) = state.press.take() else {
        return;
    };
    let distance = ((x - press.x).powi(2) + (y - press.y).powi(2)).sqrt();
    if distance <= DRAG_THRESHOLD {
        click_slot(state, press.slot);
    }
}

pub(super) fn on_menu(state: &mut State, x: f32, y: f32) {
    if state.drag.is_some() {
        return;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return;
    };
    let id = state.layout.slots[index].id.clone();
    let screen = state.host.to_screen(x as i32, y as i32);
    hide_tooltip(state);
    let _ = state.app.emit(
        "inventory-menu",
        serde_json::json!({ "slotId": id, "x": screen.x, "y": screen.y }),
    );
}

pub(super) fn on_leave(state: &mut State) {
    if state.moving.is_some() || state.drag.is_some() {
        return;
    }
    state.hover = None;
    state.press = None;
    sync_tooltip(state, None);
    render(state);
}

pub(super) fn on_capture_lost(state: &mut State) {
    state.press = None;
    if state.moving.take().is_some() {
        persist_position(state);
    }
    if state.drag.take().is_some() {
        render(state);
    }
}

pub(super) fn on_key(state: &mut State, key: u32) {
    if key == 0x1b {
        request_close(state);
        return;
    }
    let Some(name) = char::from_u32(key).map(|value| value.to_ascii_lowercase()) else {
        return;
    };
    if state
        .config
        .open_inventory
        .eq_ignore_ascii_case(&name.to_string())
    {
        request_close(state);
        return;
    }
    if !state
        .config
        .drop_key
        .eq_ignore_ascii_case(&name.to_string())
    {
        return;
    }
    let Some(index) = state.hover else { return };
    let scope = state.config.scope();
    let id = state.layout.slots[index].id.clone();
    if slots::get(&scope, &id).is_some() {
        slots::clear(&scope, &id);
        refresh_icons(state);
        hide_tooltip(state);
        render(state);
    }
}
