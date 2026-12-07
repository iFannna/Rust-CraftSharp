//! 玩家预览：原生光栅化、全局光标跟随与局部重绘。

use std::rc::Rc;

use crate::hud::player::Animation;

use super::*;

const PREVIEW_INTERVAL_MS: u16 = 16;
/// 受伤红闪持续时长
const HURT_FLASH_MS: u64 = 500;

/// 物品栏可见、开启模型且当前容器有玩家区域时轮询光标。
pub(super) fn sync_preview_timer(state: &mut State) {
    let wanted = state.visible
        && state.config.show_model
        && state.layout.player.is_some()
        && state.creative.is_none();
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
/// 挥臂与受伤红闪期间即使光标未动也按帧重建，丢弃动画与其他窗口一致
pub(super) fn track_cursor(state: &mut State) {
    let cursor = w::cursor_pos();
    let anchor = state.rect.map(|(x, y, _, _)| (cursor.x, cursor.y, x, y));
    let now = w::ticks();
    let hurt = now < state.hurt_until;
    if state.hurt_until != 0 && !hurt {
        // 红闪结束，强制重建一帧去掉叠加
        state.hurt_until = 0;
        state.look_cursor = None;
    }
    let active = state.items.swing.progress(now).is_some() || hurt;
    if state.look_cursor == anchor && !active {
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

/// 血量下降时让玩家模型红闪；预览不可用时忽略
pub(crate) fn trigger_player_hurt() {
    let now = w::ticks();
    with_state(|state| {
        if !state.visible || !state.config.show_model {
            return;
        }
        if state.creative.is_some() {
            if let Some(view) = state.creative.as_mut() {
                view.screen.set_hurt(now + HURT_FLASH_MS);
            }
            super::surface::render(state);
            return;
        }
        if state.layout.player.is_none() {
            return;
        }
        state.hurt_until = now + HURT_FLASH_MS;
        if update_preview_at(state, client_cursor(state)) {
            super::surface::render_preview(state);
        }
    });
}

fn build(state: &State, point: (f32, f32)) -> Option<Rc<sprite::Sprite>> {
    let player = state.layout.player.as_ref()?;
    if !state.visible || !state.config.show_model {
        return None;
    }
    let now = w::ticks();
    let unit = state.unit.max(1.0);
    let age = now.saturating_sub(state.preview_at) as f32 / 50.0;
    let area = crate::hud::gui::Rect::new(player.left, player.top, player.width, player.height);
    let equipment = items::equipment(state);
    crate::hud::item::preview_at(
        area,
        unit.round() as u32,
        30.0,
        point,
        &Animation {
            age,
            swing: items::animation_swing(state),
            hurt: if now < state.hurt_until { 1 } else { 0 },
        },
        &equipment,
    )
}
