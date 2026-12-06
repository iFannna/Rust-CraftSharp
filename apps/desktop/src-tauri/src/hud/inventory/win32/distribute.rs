use super::drag::{sweep_points, update_hover};
use super::entity::live_hover;
use super::icons::refresh_icons;
use super::surface::render;
use super::tips::hide_tooltip;
use super::*;

pub(super) fn distribute_to(state: &mut State, index: usize, path: &str) -> bool {
    let scope = state.config.scope();
    let id = state.layout.slots[index].id.clone();
    if slots::get(&scope, &id).is_some() {
        return false;
    }
    slots::set(
        &scope,
        &id,
        SlotItem {
            path: path.to_string(),
            display_name: None,
        },
    );
    true
}

pub(super) fn begin_distribute(state: &mut State, x: f32, y: f32) {
    if state.drag.is_some() || state.distribute.is_some() {
        return;
    }
    let Some(index) = inventory_draw::slot_at(&state.layout, x, y) else {
        return;
    };
    let scope = state.config.scope();
    let id = state.layout.slots[index].id.clone();
    let Some(item) = slots::get(&scope, &id) else {
        return;
    };

    state.press = None;
    state.distribute = Some(Distribute {
        source: index,
        path: item.path,
        last: None,
    });
    state.hover = None;
    state.drag = Some(Drag {
        source: index,
        target: index,
        x,
        y,
    });
    state.last_move = None;
    hide_tooltip(state);
    render(state);
}

pub(super) fn place_distribute(state: &mut State, x: f32, y: f32) {
    let Some(source) = state
        .distribute
        .as_ref()
        .map(|distribute| distribute.source)
    else {
        return;
    };
    let Some(index) = inventory_draw::slot_at(&state.layout, x, y) else {
        return;
    };
    if index == source {
        return;
    }
    let Some(path) = state
        .distribute
        .as_ref()
        .map(|distribute| distribute.path.clone())
    else {
        return;
    };
    if distribute_to(state, index, &path) {
        refresh_icons(state);
    }
}

/// 沿上一位置到当前位置的路径落格，一帧内跨过的格子一并写入。
pub(super) fn sweep_distribute(state: &mut State, previous: Option<(f32, f32)>, x: f32, y: f32) {
    if !state.left_down {
        return;
    }
    let Some((source, mut last, path)) = state
        .distribute
        .as_ref()
        .map(|distribute| (distribute.source, distribute.last, distribute.path.clone()))
    else {
        return;
    };

    let mut targets = Vec::new();
    for (point_x, point_y) in sweep_points(previous, x, y, state.unit * SWEEP_STEP) {
        let Some(index) = inventory_draw::slot_at(&state.layout, point_x, point_y) else {
            continue;
        };
        if index == source || last == Some(index) {
            continue;
        }
        last = Some(index);
        targets.push(index);
    }
    if let Some(distribute) = &mut state.distribute {
        distribute.last = last;
    }
    if targets.is_empty() {
        return;
    }

    let scope = state.config.scope();
    let mut items = Vec::new();
    for index in targets {
        let id = state.layout.slots[index].id.clone();
        if slots::get(&scope, &id).is_none() {
            items.push((
                id,
                SlotItem {
                    path: path.clone(),
                    display_name: None,
                },
            ));
        }
    }
    if !items.is_empty() {
        slots::set_many(&scope, items);
        refresh_icons(state);
    }
}

pub(super) fn end_distribute(state: &mut State) {
    state.distribute = None;
    state.drag = None;
    render(state);
}

pub(super) fn find_first_empty(state: &State, category: &str) -> Option<String> {
    let scope = state.config.scope();
    let ids: Vec<String> = if category == "hotbar" {
        (0..9).map(|index| format!("hotbar_{index}")).collect()
    } else {
        (0..27).map(|index| format!("inventory_{index}")).collect()
    };
    ids.into_iter().find(|id| slots::get(&scope, id).is_none())
}

pub(super) fn shift_move(state: &mut State, index: usize) -> bool {
    let scope = state.config.scope();
    let id = state.layout.slots[index].id.clone();
    if slots::get(&scope, &id).is_none() {
        return false;
    }

    let category = if id.starts_with("hotbar_") {
        "hotbar"
    } else if id.starts_with("inventory_") {
        "inventory"
    } else if matches!(id.as_str(), "helmet" | "chestplate" | "leggings" | "boots") {
        "armor"
    } else if id.starts_with("craft_") || id == "craft_result" {
        "craft"
    } else if id == "offhand" {
        "offhand"
    } else {
        return false;
    };

    let target_category = if category == "inventory" {
        "hotbar"
    } else {
        "inventory"
    };
    let Some(target) = find_first_empty(state, target_category) else {
        return false;
    };
    slots::move_to(&scope, &id, &target)
}

/// 进入新格子立即搬移；采样和鼠标消息共用这一个入口。
pub(super) fn shift_step(state: &mut State, x: f32, y: f32) {
    // 高亮先按实时光标刷新，再处理搬移，避免写盘和广播拖慢悬停
    update_hover(state, live_hover(state), false);

    let current = inventory_draw::slot_at(&state.layout, x, y);
    let mut moved = false;
    if let Some(index) = current {
        if state.last_shift_slot != Some(index) {
            state.last_shift_slot = Some(index);
            moved = shift_move(state, index);
            if moved {
                refresh_icons(state);
            }
        }
    }
    if moved {
        render(state);
    }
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
