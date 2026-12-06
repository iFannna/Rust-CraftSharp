use super::icons::refresh_icons;
use super::surface::render;
use super::tips::{hide_tooltip, refresh_tooltip};
use super::*;

pub fn entity_ready() {
    with_state(|state| {
        use tauri::Manager;

        let window = state.app.get_webview_window("entity-view");
        #[cfg(windows)]
        {
            state.entity_hwnd = window
                .as_ref()
                .and_then(|window| window.hwnd().ok())
                .map(|hwnd| hwnd.0 as isize)
                .unwrap_or(0);
        }
        #[cfg(not(windows))]
        {
            let _ = &window;
            state.entity_hwnd = 0;
        }
        if state.entity_hwnd != 0 {
            w::set_overlay_style(state.entity_hwnd);
        }
        state.entity_meta = None;
        sync_entity_setup(state);
        place_entity(state);
        // 页面挂载完成后再显示，位置由 place_entity 决定，不抢物品栏焦点
        if state.entity_hwnd != 0 {
            // SAFETY: 只显示自己创建的覆盖层窗口
            unsafe {
                w::ShowWindow(state.entity_hwnd, w::SW_SHOWNOACTIVATE);
            }
        }
    });
}

/// 3D 覆盖层贴住玩家区域；不可见或当前容器没有玩家区域时移出屏幕。
pub(super) fn place_entity(state: &mut State) {
    if state.entity_hwnd == 0 {
        return;
    }
    let target = if state.visible && state.config.show_model {
        state
            .rect
            .zip(state.layout.player.as_ref())
            .map(|((x, y, _, _), player)| {
                (
                    x + player.left.round() as i32,
                    y + player.top.round() as i32,
                    player.width.round().max(1.0) as i32,
                    player.height.round().max(1.0) as i32,
                )
            })
    } else {
        None
    };
    let Some((left, top, width, height)) = target else {
        // SAFETY: 只移动自身窗口
        unsafe {
            w::SetWindowPos(
                state.entity_hwnd,
                0,
                -32000,
                -32000,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE,
            );
        }
        return;
    };
    // SAFETY: 提到置顶带最前，保证盖在物品栏之上，且不抢焦点
    unsafe {
        w::SetWindowPos(
            state.entity_hwnd,
            w::HWND_TOPMOST,
            left,
            top,
            width,
            height,
            w::SWP_NOACTIVATE,
        );
    }
}

/// 外部拖放结束后由 dragdrop 调用，延迟把键盘焦点收回物品栏。
pub fn focus_after_drop(hwnd: w::Hwnd) {
    w::post_message(hwnd, WM_DROP_FOCUS, 0, 0);
}

/// 拖放回调内立即尝试收回焦点，此时进程通常仍有前台权限。
pub fn focus_now(hwnd: w::Hwnd) {
    w::focus_window(hwnd);
}

/// 玩家预览尺寸或皮肤变化时下发一次重建
pub(super) fn sync_entity_setup(state: &mut State) {
    if state.layout.player.is_none() || !state.config.show_model {
        // 当前容器没有玩家区域或已关闭 3D 模型，覆盖层留在屏幕外并停止渲染
        state.entity_meta = None;
        let _ = state.app.emit_to(
            "entity-view",
            "entity-active",
            serde_json::json!({ "visible": false }),
        );
        return;
    }
    let cfg = &state.config.player;
    let key = format!("{}|{}|{}", cfg.skin_name, cfg.skin_type, cfg.skin_path);
    if state.entity_meta.as_deref() == Some(key.as_str()) {
        return;
    }
    state.entity_meta = Some(key);
    let payload = serde_json::json!({
        "skin": if cfg.skin_name.is_empty() { "steve" } else { cfg.skin_name.as_str() },
        "skinType": if cfg.skin_type.is_empty() { "wide" } else { cfg.skin_type.as_str() },
        "skinPath": cfg.skin_path,
    });
    let _ = state.app.emit_to("entity-view", "entity-setup", payload);
    let visible = state.visible && state.layout.player.is_some();
    let _ = state.app.emit_to(
        "entity-view",
        "entity-active",
        serde_json::json!({ "visible": visible }),
    );
}

/// 换算头身跟随角度
pub(super) fn sync_entity_look(state: &mut State, x: f32, y: f32) {
    if !state.visible {
        return;
    }
    let Some(player) = &state.layout.player else {
        return;
    };
    let Some((rx, ry, _, _)) = state.rect else {
        return;
    };
    let unit = state.unit.max(0.001);
    let margin = 6.0 * unit;
    let display = (player.height - 12.0 * unit).max(1.0);
    let neck_x = rx as f32 + player.left + player.width / 2.0;
    let neck_y = ry as f32 + player.top + player.height - margin + display * (24.0 / 32.0);
    let cursor_x = rx as f32 + x;
    let cursor_y = ry as f32 + y;
    let work = w::work_area(state.hwnd);
    let max_x = (neck_x - work.left as f32)
        .max(work.right as f32 - neck_x)
        .max(1.0);
    let max_y = (neck_y - work.top as f32)
        .max(work.bottom as f32 - neck_y)
        .max(1.0);
    let ratio_x = ((cursor_x - neck_x) / max_x).clamp(-1.0, 1.0);
    let ratio_y = ((cursor_y - neck_y) / max_y).clamp(-1.0, 1.0);
    let payload = serde_json::json!({
        "bodyYaw": ratio_x * 45.0,
        // 模型正面朝 +z：绕 X 轴正角度低头，光标在下方时 ratio_y 为正
        "bodyPitch": ratio_y * 10.0,
        "headPitch": ratio_y * 10.0,
    });
    let _ = state.app.emit_to("entity-view", "entity-look", payload);
}

/// 读取全局光标位置并更新跟随角度，覆盖物品栏以外的屏幕区域。
pub(super) fn track_cursor(state: &mut State) {
    let cursor = w::cursor_pos();
    let anchor = state.rect.map(|(x, y, _, _)| (cursor.x, cursor.y, x, y));
    if state.look_cursor == anchor {
        return;
    }
    let point = w::to_client(state.hwnd, cursor);
    sync_entity_look(state, point.x as f32, point.y as f32);
    state.look_cursor = anchor;
}

/// 物品栏可见、开启 3D 模型且当前容器有玩家区域时，按刷新率轮询光标。
pub(super) fn sync_look_timer(state: &mut State) {
    let wanted = state.visible && state.config.show_model && state.layout.player.is_some();
    if wanted == state.look_timer {
        return;
    }
    state.look_timer = wanted;
    // SAFETY: 定时器只绑定自身窗口
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, TIMER_LOOK, LOOK_INTERVAL_MS as u32, 0);
        } else {
            w::KillTimer(state.hwnd, TIMER_LOOK);
        }
    }
    if wanted {
        state.look_cursor = None;
        track_cursor(state);
    }
}

/// 数据变化后刷新图标与画面。
pub fn slots_changed() {
    with_state(|state| {
        // 窗口隐藏时不装载图标，显示时再按当前数据补齐
        if !state.visible {
            return;
        }
        refresh_icons(state);
        refresh_tooltip(state);
        render(state);
    });
}

/// 外部文件拖入悬停，只影响蒙版显示。
pub fn set_drop_hover(zone: Option<&str>) {
    with_state(|state| {
        let next = match zone {
            Some(id) if state.config.hover_effect => inventory_draw::slot_index(&state.layout, id),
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
    inventory_draw::slot_at(&state.layout, point.x as f32, point.y as f32)
}
