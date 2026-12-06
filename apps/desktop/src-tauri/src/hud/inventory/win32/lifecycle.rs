use super::entity::{place_entity, sync_entity_setup, sync_look_timer};
use super::icons::refresh_icons;
use super::input::wndproc;
use super::shift::{install_shift_sampler, stop_shift_sampler};
use super::surface::render;
use super::tips::{hide_tooltip, refresh_tooltip};
use super::visibility::set_visible_inner;
use super::*;

pub fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        slot.as_mut().map(f)
    })
}

pub fn init(app: &AppHandle) {
    let hwnd = w::create_named_window("CraftSharpInventory", "物品栏", wndproc, 0);
    if hwnd == 0 {
        return;
    }
    crate::dragdrop::install(app, "inventory", hwnd);
    install_shift_sampler(hwnd);

    let style = inventory_draw::find_style("inventory.png");
    let background = inventory_draw::container_sprite(style).unwrap_or_else(|| {
        Rc::new(sprite::Sprite {
            width: 176,
            height: 166,
            pixels: Vec::new(),
        })
    });
    let layout = inventory_draw::compute(style, 6.0, &background);

    let state = State {
        app: app.clone(),
        hwnd,
        config: InventoryCfg::default(),
        style,
        layout,
        unit: 6.0,
        dpi: 1.0,
        background,
        icons: Vec::new(),
        icon_keys: Vec::new(),
        drag_source: None,
        hidden_icon: None,
        hover: None,
        hover_at: 0,
        drop_hover: None,
        press: None,
        drag: None,
        moving: None,
        distribute: None,
        shift_sweeping: false,
        last_shift_slot: None,
        left_down: false,
        q_down: false,
        last_dropped: None,
        last_move: None,
        last_click_slot: None,
        last_click_at: 0,
        tooltip_slot: None,
        entity_meta: None,
        entity_hwnd: 0,
        look_cursor: None,
        look_timer: false,
        tracked: false,
        frame: None,
        dib: None,
        rect: None,
        shown: false,
        visible: false,
        hidden_status_bar: false,
        configured: false,
    };
    STATE.with(|cell| *cell.borrow_mut() = Some(state));
}

/// 配置推送：重建布局、处理显隐、按需重载图标。
pub fn apply(config: InventoryCfg) {
    with_state(|state| {
        let style = inventory_draw::find_style(&config.style);
        let style_changed = style.file != state.style.file;
        let shared_changed = config.shared_data != state.config.shared_data;
        let visible_changed = config.visible != state.visible;
        let hide_changed = config.hide_status_bar != state.config.hide_status_bar;
        let overlay_changed = config.gray_overlay != state.config.gray_overlay
            || (config.gray_overlay_opacity - state.config.gray_overlay_opacity).abs()
                > f64::EPSILON;
        let model_changed = config.show_model != state.config.show_model;
        state.config = config;
        state.configured = true;
        let scope = state.config.scope();
        slots::register_scope("inventory", &scope.style, scope.shared);
        // 分发期间每次落格都由原生即时刷新，配置回传只更新镜像，
        // 不再触发第二次布局/重绘，避免跟手浮层抖动
        let data_only = !style_changed
            && !shared_changed
            && !visible_changed
            && !hide_changed
            && !overlay_changed;
        if state.distribute.is_some() && data_only {
            return;
        }
        if style_changed {
            if let Some(sprite) = inventory_draw::container_sprite(style) {
                state.style = style;
                state.background = sprite;
            }
        }
        if style_changed {
            // 样式变化后格子数量与位置都变了，旧索引一律作废
            hide_tooltip(state);
            state.hover = None;
            state.drop_hover = None;
            state.press = None;
            state.drag = None;
            state.drag_source = None;
            state.hidden_icon = None;
            state.distribute = None;
            state.last_shift_slot = None;
            stop_shift_sampler();
            state.last_click_slot = None;
        }
        rebuild_layout(state, style_changed || state.rect.is_none());
        if state.config.visible {
            refresh_icons(state);
        }
        if visible_changed || model_changed || (state.visible && (overlay_changed || hide_changed))
        {
            set_visible_inner(state);
        }
        refresh_tooltip(state);
        sync_entity_setup(state);
        render(state);
    });
}

pub(super) fn rebuild_layout(state: &mut State, reposition: bool) {
    state.dpi = w::dpi_of(state.hwnd).max(1.0);
    let monitor = w::monitor_rect(state.hwnd);
    let logical_width = (monitor.right - monitor.left) as f32 / state.dpi;
    let scale = (logical_width / 2560.0 * 6.0).max(1.0);
    state.unit = scale * state.dpi;
    state.layout = inventory_draw::compute(state.style, state.unit, &state.background);
    state.icons.resize(state.layout.slots.len(), None);
    state
        .icon_keys
        .resize(state.layout.slots.len(), String::new());
    if reposition || state.rect.is_none() {
        apply_geometry(state);
    } else if let Some((x, y, old_width, old_height)) = state.rect {
        let width = state.layout.width.ceil().max(1.0) as u32;
        let height = state.layout.height.ceil().max(1.0) as u32;
        // 数据变化也会走到这里，尺寸没变时不要重设窗口，
        // 否则每次分发都会把物品栏重新提层，拖拽浮层闪一下
        if width != old_width || height != old_height {
            // SAFETY: 只调整自身窗口矩形，不激活
            unsafe {
                w::SetWindowPos(
                    state.hwnd,
                    w::HWND_TOPMOST,
                    x,
                    y,
                    width as i32,
                    height as i32,
                    w::SWP_NOACTIVATE,
                );
            }
        }
        state.rect = Some((x, y, width, height));
    }
    place_entity(state);
    sync_look_timer(state);
    push_drop_zones(state);
}

pub(super) fn apply_geometry(state: &mut State) {
    let width = state.layout.width.ceil().max(1.0) as u32;
    let height = state.layout.height.ceil().max(1.0) as u32;

    let saved = if state.config.remember_position {
        state.config.position.clone()
    } else {
        None
    };
    let work = w::work_area(state.hwnd);
    let centered = || {
        (
            work.left + ((work.right - work.left) - width as i32) / 2,
            work.top + ((work.bottom - work.top) - height as i32) / 2,
        )
    };
    let (x, y) = match saved {
        Some(point) => {
            let x = (point.x as f32 * state.dpi).round() as i32;
            let y = (point.y as f32 * state.dpi).round() as i32;
            let visible = x + width as i32 > work.left
                && x < work.right
                && y + height as i32 > work.top
                && y < work.bottom;
            if visible {
                clamp_to_work(x, y, width, height, work)
            } else {
                centered()
            }
        }
        None => centered(),
    };

    // SAFETY: 只调整自身窗口矩形，不激活
    unsafe {
        w::SetWindowPos(
            state.hwnd,
            w::HWND_TOPMOST,
            x,
            y,
            width as i32,
            height as i32,
            w::SWP_NOACTIVATE,
        );
    }
    state.rect = Some((x, y, width, height));
}

pub(super) fn clamp_to_work(x: i32, y: i32, width: u32, height: u32, work: w::Rect) -> (i32, i32) {
    let max_x = (work.right - width as i32).max(work.left);
    let max_y = (work.bottom - height as i32).max(work.top);
    (x.clamp(work.left, max_x), y.clamp(work.top, max_y))
}

pub(super) fn push_drop_zones(state: &State) {
    let zones = state
        .layout
        .slots
        .iter()
        .map(|slot| crate::dragdrop::Zone {
            id: slot.id.clone(),
            left: slot.left as f64,
            top: slot.top as f64,
            width: slot.width as f64,
            height: slot.height as f64,
        })
        .collect();
    crate::dragdrop::set_zones("inventory", zones);
}
