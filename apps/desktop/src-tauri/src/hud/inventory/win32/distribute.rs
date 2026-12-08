use super::drag::update_hover;
use super::hooks::live_hover;
use super::icons::refresh_icons;
use super::*;

/// 返回搬移到的目标格；菜单内部完成移送并刷新，这里没有布局目标
pub(super) fn shift_move(state: &mut State, index: usize) -> Option<usize> {
    shift_menu_item(state, index);
    None
}

/// 原版快捷移动只在手上为空时生效
pub(super) fn carrying(state: &State) -> bool {
    state
        .creative
        .as_ref()
        .map(|view| view.screen.menu.carried.is_some())
        .unwrap_or_else(|| state.items.menu.carried.is_some())
}

/// 文件与物品都走样式菜单的快速移送
fn shift_menu_item(state: &mut State, index: usize) -> bool {
    if carrying(state) {
        return false;
    }
    let Some(id) = state.layout.slots.get(index).map(|slot| slot.id.clone()) else {
        return false;
    };
    if state.creative.is_some() {
        let Some(slot) = creative::slot_from_id(&id) else {
            return false;
        };
        let Some(view) = state.creative.as_mut() else {
            return false;
        };
        if view.screen.menu.inventory.content(slot).is_none() {
            return false;
        }
        view.screen.menu.quick_move(slot);
        view.dirty = true;
        creative::sync_to_slots(state);
        refresh_icons(state);
        creative::render_now(state);
        return true;
    }
    let Some(slot) = state.items.map.get(index).copied().flatten() else {
        return false;
    };
    if state.items.menu.inventory.content(slot).is_none() {
        return false;
    }
    if !items::quick_shift(state, slot) {
        state.items.menu.quick_move(slot);
    }
    items::after_change(state);
    true
}

/// 进入新格子立即搬移；采样和鼠标消息共用这一个入口。
pub(super) fn shift_step(state: &mut State, x: f32, y: f32) {
    // 高亮先按实时光标刷新，再处理搬移，避免写盘和广播拖慢悬停
    update_hover(state, live_hover(state));

    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return;
    };
    if state.last_shift_slot == Some(index) {
        return;
    }
    state.last_shift_slot = Some(index);
    shift_move(state, index);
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
    let now = w::ticks();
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
