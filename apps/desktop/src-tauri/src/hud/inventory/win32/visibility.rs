use super::icons::refresh_icons;
use super::preview::sync_preview_timer;
use super::shift::stop_shift_sampler;
use super::surface::render;
use super::tips::hide_tooltip;
use super::*;

pub fn set_visible_inner(state: &mut State) {
    let visible = state.config.visible;
    let was_visible = state.visible;
    // 重新打开时按当前显示器刷新缩放；此时仍视为隐藏，避免提前呈现
    if visible && !was_visible {
        super::lifecycle::rebuild_layout(state, !state.config.remember_position);
        state.cycle_at = w::ticks();
        // 原版每次打开界面都会重建书本动画与名称框状态
        state.book = crate::hud::inventory::enchant::book::Book::new();
        state.anvil = Default::default();
        play_open_sound(state);
    }
    state.visible = visible;
    if !visible {
        state.anvil.focused = false;
    }
    super::recipe::sync_timer(state);
    sync_preview_timer(state);

    crate::hud::overlay::set_visible(
        visible && state.config.gray_overlay,
        state.config.gray_overlay_opacity,
    );

    if visible {
        if state.config.hide_status_bar && !crate::hud::hidden_by_inventory() {
            state.hidden_status_bar = true;
            crate::hud::set_hidden_by_inventory(true);
        }
        if state.creative.is_some() {
            creative::sync_from_slots(state);
        } else {
            items::sync_from_slots(state);
        }
        refresh_icons(state);
        render(state);
        creative::sync_timer(state);
        if state.shown {
            // SAFETY: 蒙版先显示，物品栏再提到最前，并拿到键盘焦点处理 E/ESC/Q
            w::raise_overlay(state.hwnd);
            if state.creative.is_some() {
                creative::remember_focus(state);
            }
            unsafe {
                w::SetForegroundWindow(state.hwnd);
            }
        }
    } else {
        if state.hidden_status_bar {
            state.hidden_status_bar = false;
            crate::hud::set_hidden_by_inventory(false);
        }
        hide_tooltip(state);
        stop_shift_sampler();
        super::shift::stop_drop_sampler();
        state.tracked = false;
        state.press = None;
        state.drag = None;
        state.items.menu.carried = None;
        items::cancel_input(state);
        items::hide_carried(state);
        if let Some(view) = state.creative.as_mut() {
            view.screen.menu.carried = None;
            view.screen.search.focused = false;
            view.dirty = true;
            view.captured = false;
        }
        if state.carry_timer {
            state.carry_timer = false;
            // SAFETY: 只停自身定时器
            unsafe {
                w::KillTimer(state.hwnd, items::TIMER_CARRY);
            }
        }
        creative::sync_timer(state);
        icons::sync_anim_timer(state);
        cycle::sync_timer(state);
        enchant::sync_timer(state);
        state.shift_sweeping = false;
        state.last_shift_slot = None;
        state.hover = None;
        state.drop_hover = None;
        state.q_down = false;
        state.last_move = None;
        if let Ok(mut sequence) = KEY_SEQUENCE.lock() {
            sequence.reset();
        }
        if state.shown {
            state.shown = false;
            // SAFETY: 只隐藏窗口
            unsafe {
                w::ShowWindow(state.hwnd, w::SW_HIDE);
            }
        }
        dragicon::hide("inventory");
    }
    super::recipe_book::sync_timer(state);
    ime::sync(state);
}

/// 物品栏当前是否可见，供托盘菜单生成动态文案。
pub fn is_visible() -> bool {
    with_state(|state| state.visible).unwrap_or(false)
}

/// 打开铁砧样式时播放原版放置音效，音量跟随铁砧操作音效
pub(super) fn play_open_sound(state: &State) {
    if state.config.anvil_open_sound && state.style.file == "anvil.png" {
        crate::hud::sound::anvil_place(state.config.anvil_volume);
    }
}

pub fn set_visible(visible: bool) {
    with_state(|state| {
        if state.config.visible == visible {
            return;
        }
        state.config.visible = visible;
        // 配置尚未到达时只记下目标状态，第一份配置会按它显示
        if !state.configured {
            return;
        }
        set_visible_inner(state);
    });
}

/// 收起物品栏并把可见性交回配置层持久化。
pub fn request_close(state: &mut State) {
    state.config.visible = false;
    set_visible_inner(state);
    let _ = state.app.emit("inventory-visibility", false);
}

pub(super) fn persist_position(state: &State) {
    if !state.config.remember_position {
        return;
    }
    let Some((x, y)) = super::recipe_book::closed_anchor(state) else {
        return;
    };
    let _ = state.app.emit(
        "inventory-moved",
        serde_json::json!({
            "x": (x as f32 / state.dpi).round() as i32,
            "y": (y as f32 / state.dpi).round() as i32,
        }),
    );
}
