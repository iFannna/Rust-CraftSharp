use super::lifecycle::with_state;
use super::surface::render;
use super::*;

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

pub(super) fn sync_look_timer(state: &mut State) {
    let wanted = state.visible && state.config.show_model && state.layout.player.is_some();
    if wanted == state.look_timer {
        return;
    }
    state.look_timer = wanted;
    state.host.timer(TIMER_LOOK, LOOK_INTERVAL_MS, wanted);
    if wanted {
        state.last_look = None;
        track_cursor(state);
    }
}

pub(super) fn entity_xid(window: &tauri::WebviewWindow) -> Option<u32> {
    use gtk::glib::Cast;
    use gtk::prelude::*;

    let gtk_window = window.gtk_window().ok()?;
    let gdk_window = gtk_window.window()?;
    let x11 = gdk_window.downcast::<gdkx11::X11Window>().ok()?;
    Some(x11.xid() as u32)
}

pub(super) fn raise_entity(state: &mut State) {
    if !state.visible || !state.config.show_model {
        return;
    }
    let Some(window) = state.app.get_webview_window(ENTITY) else {
        return;
    };
    if let Some(xid) = entity_xid(&window) {
        state.host.restack_above(xid);
    }
}

/// 3D 覆盖层跟随物品栏一起直接出现，避免两个窗口各播一段开窗动画
pub(super) fn no_window_animation(window: &tauri::WebviewWindow) {
    use gtk::prelude::*;

    if let Ok(gtk_window) = window.gtk_window() {
        gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Menu);
    }
}

/// 离屏窗口完成贴图加载后登记：置顶、补发参数、显示并定位
pub fn entity_ready() {
    with_state(|state| {
        let Some(window) = state.app.get_webview_window(ENTITY) else {
            return;
        };
        no_window_animation(&window);
        let _ = window.set_always_on_top(true);
        state.entity_meta = None;
        sync_entity_setup(state);
        // 显示与隐藏都交给 place_entity，避免物品栏已关时窗口残留
        place_entity(state);
        raise_entity(state);
    });
}

pub(super) fn sync_entity_setup(state: &mut State) {
    if state.layout.player.is_none() || !state.config.show_model {
        state.entity_meta = None;
        let _ = state.app.emit_to(
            ENTITY,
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
    let _ = state.app.emit_to(ENTITY, "entity-setup", payload);
    let visible = state.visible && state.layout.player.is_some();
    let _ = state.app.emit_to(
        ENTITY,
        "entity-active",
        serde_json::json!({ "visible": visible }),
    );
}

/// 覆盖层贴住玩家区域；不可见或没有玩家区域时移出屏幕
pub(super) fn place_entity(state: &mut State) {
    let Some(window) = state.app.get_webview_window(ENTITY) else {
        return;
    };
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
        // 受管窗口移出屏幕会被窗口管理器拉回，直接收起来
        let _ = window.hide();
        let _ = state.app.emit_to(
            ENTITY,
            "entity-active",
            serde_json::json!({ "visible": false }),
        );
        return;
    };
    let _ = window.show();
    let _ = window.set_position(tauri::PhysicalPosition::new(left, top));
    let _ = window.set_size(tauri::PhysicalSize::new(width as u32, height as u32));
    raise_entity(state);
}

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
    let work = state.host.work_area();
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
        "bodyPitch": ratio_y * 10.0,
        "headPitch": ratio_y * 10.0,
    });
    let _ = state.app.emit_to(ENTITY, "entity-look", payload);
}

pub(super) fn track_cursor(state: &mut State) {
    let cursor = state.host.cursor();
    let Some((x, y, _, _)) = state.rect else {
        return;
    };
    let anchor = (cursor.x, cursor.y, x, y);
    if state.last_look == Some(anchor) {
        return;
    }
    state.last_look = Some(anchor);
    let point = state.host.to_client(cursor.x, cursor.y);
    sync_entity_look(state, point.x as f32, point.y as f32);
}
