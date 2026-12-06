use super::*;

/// 状态栏当前是否可见，供托盘菜单生成动态文案。
pub fn is_visible() -> bool {
    with_state(|state| state.visible).unwrap_or(false)
}

/// 状态栏整体显隐，设置面板与物品栏遮罩期间都走这里。
pub fn set_visible(value: bool) {
    with_state(|state| {
        let value = value && !state.hidden_by_inventory;
        if state.visible == value {
            return;
        }
        state.visible = value;
        if value {
            super::icons::refresh_icons(state);
            render(state);
        } else {
            state.host.timer(TIMER_SLOT, 0, false);
            if state.shown {
                state.shown = false;
                dragicon::hide("hud");
                state.host.hide();
            }
        }
    });
}

/// 物品栏打开时临时隐藏状态栏，关闭后按配置恢复。
pub fn set_hidden_by_inventory(hidden: bool) {
    with_state(|state| {
        if state.hidden_by_inventory == hidden {
            return;
        }
        state.hidden_by_inventory = hidden;
        state.visible = state
            .config
            .as_ref()
            .map(|config| config.visible && !hidden)
            .unwrap_or(false);
        if state.visible {
            render(state);
        } else {
            state.host.timer(TIMER_SLOT, 0, false);
            if state.shown {
                state.shown = false;
                dragicon::hide("hud");
                state.host.hide();
            }
        }
    });
}

pub fn hidden_by_inventory() -> bool {
    with_state(|state| state.hidden_by_inventory).unwrap_or(false)
}

/// 前台回到外部应用时把桌面层窗口重新置底，
/// 修正显示桌面恢复后窗口停在应用之上的 z 序。一次性归位，不切换置顶，不会闪。
pub fn repark_desktop_windows() {
    with_state(|state| {
        if state.shown {
            state.host.park();
        }
    });
    crate::hud::bossbar::repark_desktop();
    crate::hud::crosshair::repark_desktop();
}

/// 用户拖动结束后把位置换算成 CSS 像素交给前端落盘。
pub fn persist_position(state: &State) {
    let Some(rect) = &state.rect else { return };
    let remember = state
        .config
        .as_ref()
        .map(|config| config.remember_position)
        .unwrap_or(false);
    if !remember {
        return;
    }
    let dpi = state.host.dpi();
    // 落盘内容顶与内容高，顶部透明带不计入，恢复时按同一口径换算
    let band = state
        .layout
        .as_ref()
        .map(|layout| layout.content_top)
        .unwrap_or(0.0);
    let _ = state.app.emit(
        "hud-moved",
        serde_json::json!({
            "x": (rect.x as f32 / dpi).round() as i32,
            "y": ((rect.y as f32 + band) / dpi).round() as i32,
            "height": ((rect.height as f32 - band) / dpi).round() as i32,
        }),
    );
}
