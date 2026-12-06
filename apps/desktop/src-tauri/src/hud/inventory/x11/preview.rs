//! 玩家预览：原生光栅化与全局光标跟随。

use std::rc::Rc;

use crate::hud::player::{self, Animation, Hands, Spec};

use super::surface::render;
use super::*;

const PREVIEW_INTERVAL_MS: u32 = 16;

pub(super) fn on_timer(state: &mut State, id: usize) {
    if id == TIMER_LOOK {
        track_cursor(state);
    } else if id == TIMER_HOVER {
        state.host.timer(TIMER_HOVER, 0, false);
        state.hover_timer = false;
        render(state);
    } else if id == TIMER_REDRAW {
        if state.redraws == 0 {
            state.host.timer(TIMER_REDRAW, 0, false);
            return;
        }
        state.redraws -= 1;
        if state.redraws == 0 {
            state.host.timer(TIMER_REDRAW, 0, false);
        }
        render(state);
    }
}

/// 悬停停留一段时间后补绿色高亮，不阻塞鼠标移动
pub(super) fn arm_hover_timer(state: &mut State) {
    if state.hover_timer {
        return;
    }
    state.hover_timer = true;
    state.host.timer(TIMER_HOVER, HOVER_GREEN_MS as u32, true);
}

pub(super) fn sync_preview_timer(state: &mut State) {
    let wanted = state.visible && state.config.show_model && state.layout.player.is_some();
    if wanted == state.look_timer {
        return;
    }
    state.look_timer = wanted;
    state.host.timer(TIMER_LOOK, PREVIEW_INTERVAL_MS, wanted);
    if wanted {
        state.preview_at = host::ticks();
        state.last_look = None;
        if update_preview_at(state, client_cursor(state)) {
            render(state);
        }
    } else {
        state.preview = None;
    }
}

pub(super) fn client_cursor(state: &State) -> (f32, f32) {
    let cursor = state.host.cursor();
    let point = state.host.to_client(cursor.x, cursor.y);
    (point.x as f32, point.y as f32)
}

pub(super) fn track_cursor(state: &mut State) {
    let cursor = state.host.cursor();
    let anchor = state.rect.map(|(x, y, _, _)| (cursor.x, cursor.y, x, y));
    if state.last_look == anchor {
        return;
    }
    state.last_look = anchor;
    if update_preview_at(state, client_cursor(state)) {
        render(state);
    }
}

pub(super) fn update_preview_at(state: &mut State, point: (f32, f32)) -> bool {
    let next = build(state, point);
    let changed = match (&state.preview, &next) {
        (Some(old), Some(new)) => !Rc::ptr_eq(old, new),
        (None, None) => false,
        _ => true,
    };
    state.preview = next;
    changed
}

fn build(state: &State, point: (f32, f32)) -> Option<Rc<sprite::Sprite>> {
    let player = state.layout.player.as_ref()?;
    if !state.visible || !state.config.show_model {
        return None;
    }
    let unit = state.unit.max(1.0);
    let skin = player::skin()?;
    let age = host::ticks().saturating_sub(state.preview_at) as f32 / 50.0;
    player::preview(
        0,
        unit as u32,
        (
            (point.0 - player.left) / unit,
            (point.1 - player.top) / unit,
        ),
        &skin,
        Spec {
            width: player.width / unit,
            height: player.height / unit,
            scale: 30.0,
        },
        &Animation { age, swing: None },
        Hands::default(),
        None,
    )
}
