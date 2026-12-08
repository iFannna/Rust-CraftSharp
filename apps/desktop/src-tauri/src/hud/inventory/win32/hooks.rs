//! 物品栏的拖放桥接与光标高亮，不涉及预览渲染。

use super::icons::{refresh_icons, refresh_icons_for};
use super::layout;
use super::surface::{render, render_slots};
use super::tips::{hide_tooltip, refresh_tooltip};
use super::*;

/// 外部拖放结束后由 dragdrop 调用，延迟把键盘焦点收回物品栏。
pub fn focus_after_drop(hwnd: w::Hwnd) {
    w::post_message(hwnd, WM_DROP_FOCUS, 0, 0);
}

/// 拖放回调内立即尝试收回焦点，此时进程通常仍有前台权限。
pub fn focus_now(hwnd: w::Hwnd) {
    w::focus_window(hwnd);
    with_state(|state| ime::sync(state));
}

/// 数据变化后刷新图标与画面；`Some(ids)` 只更新受影响的格子。
pub fn slots_changed(change: Option<&[String]>) {
    with_state(|state| {
        let Some(ids) = change else {
            // 外部数据（文件拖入、其他窗口操作）先同步界面模型
            if state.creative.is_some() {
                creative::sync_from_slots(state);
            } else {
                items::sync_from_slots(state);
            }
            // 窗口隐藏时不装载图标，显示时再按当前数据补齐
            if !state.visible {
                return;
            }
            refresh_icons(state);
            refresh_tooltip(state);
            render(state);
            return;
        };

        if !state.visible {
            return;
        }
        let mut indices = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(index) = layout::slot_index(&state.layout, id) else {
                continue;
            };
            if state.creative.is_some() {
                creative::sync_slot(state, id);
            } else {
                items::sync_slot(state, index);
            }
            indices.push(index);
        }
        if indices.is_empty() {
            return;
        }
        // 派生结果随输入变化，结果格图标与费用需要整体重算
        if recipe::active(state) {
            refresh_icons(state);
            render(state);
            return;
        }
        refresh_icons_for(state, Some(&indices));
        if state.tooltip_slot.is_some_and(|slot| indices.contains(&slot)) {
            refresh_tooltip(state);
        }
        render_slots(state, &indices);
    });
}

/// 外部文件拖入悬停，只影响蒙版显示。
pub fn set_drop_hover(zone: Option<&str>) {
    with_state(|state| {
        let next = match zone {
            Some(id) if state.config.hover_effect => layout::slot_index(&state.layout, id),
            _ => None,
        };
        if state.drop_hover != next {
            state.drop_hover = next;
            hide_tooltip(state);
            render(state);
        }
    });
}

/// 扫格期间高亮按当前真实光标取格，不使用排队中的采样坐标。
pub(super) fn live_hover(state: &State) -> Option<usize> {
    let cursor = w::cursor_pos();
    let point = w::to_client(state.hwnd, cursor);
    layout::slot_at(&state.layout, point.x as f32, point.y as f32)
}
