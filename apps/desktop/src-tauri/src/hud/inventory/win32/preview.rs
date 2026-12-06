//! 玩家预览：原生光栅化、全局光标跟随与局部重绘。

use std::rc::Rc;

use crate::hud::player::{self, Animation, Hands, Spec};

use super::*;

const PREVIEW_INTERVAL_MS: u16 = 16;

/// 物品栏可见、开启模型且当前容器有玩家区域时轮询光标。
pub(super) fn sync_preview_timer(state: &mut State) {
    let wanted = state.visible && state.config.show_model && state.layout.player.is_some();
    if wanted == state.look_timer {
        return;
    }
    state.look_timer = wanted;
    // SAFETY: 定时器只绑定自身窗口
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, TIMER_LOOK, PREVIEW_INTERVAL_MS as u32, 0);
        } else {
            w::KillTimer(state.hwnd, TIMER_LOOK);
        }
    }
    if wanted {
        state.preview_at = w::ticks();
        state.look_cursor = None;
        if update_preview_at(state, client_cursor(state)) {
            super::surface::render_preview(state);
        }
    } else {
        state.preview = None;
    }
}

/// 读取全局光标位置并更新跟随角度，覆盖物品栏以外的屏幕区域。
pub(super) fn track_cursor(state: &mut State) {
    let cursor = w::cursor_pos();
    let anchor = state.rect.map(|(x, y, _, _)| (cursor.x, cursor.y, x, y));
    if state.look_cursor == anchor {
        return;
    }
    state.look_cursor = anchor;
    let point = w::to_client(state.hwnd, cursor);
    if update_preview_at(state, (point.x as f32, point.y as f32)) {
        super::surface::render_preview(state);
    }
}

pub(super) fn client_cursor(state: &State) -> (f32, f32) {
    let point = w::to_client(state.hwnd, w::cursor_pos());
    (point.x as f32, point.y as f32)
}

/// 用窗口客户区坐标更新预览，返回缓存贴图是否变化。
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
    let age = w::ticks().saturating_sub(state.preview_at) as f32 / 50.0;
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
