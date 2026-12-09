use super::icons::refresh_icons;
use super::input::wndproc;
use super::preview::{sync_preview_timer, update_preview_at};
use super::shift::{install_shift_sampler, stop_shift_sampler};
use super::surface::{render, render_preview};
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
    crate::hud::inventory::enchant::seed::init(app);
    crate::dragdrop::install(app, "inventory", hwnd);
    install_shift_sampler(hwnd);

    let style = layout::find_style("inventory.png");
    let background_source = layout::container_sprite(style).unwrap_or_else(|| {
        Rc::new(sprite::Sprite {
            width: 176,
            height: 166,
            pixels: Vec::new(),
        })
    });
    let layout = layout::compute(style, 6.0);
    let background = scale_background(&background_source, &layout, 6.0);

    let state = State {
        app: app.clone(),
        hwnd,
        config: InventoryCfg::default(),
        style,
        layout,
        unit: 6.0,
        dpi: 1.0,
        background_source,
        background,
        background_unit: 6.0,
        icons: Vec::new(),
        icon_keys: Vec::new(),
        drag_source: None,
        hidden_icon: None,
        hover: None,
        enchant_hover: None,
        drop_hover: None,
        press: None,
        drag: None,
        moving: None,
        file_carry_icon: None,
        shift_sweeping: false,
        last_shift_slot: None,
        left_down: false,
        q_down: false,
        last_dropped: None,
        last_move: None,
        last_click_slot: None,
        last_click_at: 0,
        tooltip_slot: None,
        preview: None,
        preview_at: 0,
        hurt_until: 0,
        monitor: (0, 0),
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
        items: items::ItemModel::new(),
        carried: items::create_carried(hwnd),
        carry_timer: false,
        item_capture: false,
        advanced: false,
        lang: 1,
        ime_context: 0,
        ime_linked: false,
        creative: None,
        creative_timer: false,
        anim_slots: Vec::new(),
        item_anim: false,
        cycle_at: 0,
        cycle_timer: false,
        book: crate::hud::inventory::enchant::book::Book::new(),
        book_timer: false,
        anvil: Default::default(),
        recipe_book: super::recipe_book::Book::new(),
        caret_timer: false,
        cook_input: None,
        cook_progress: 0,
        cook_time: 0,
        burn: 0,
        burn_total: 0,
        brew_progress: 0,
        brew_uses: 0,
        kitchen_timer: false,
        loom_item: None,
        loom_pattern: None,
        loom_scroll: 0,
        stone_input: None,
        stone_index: None,
        stone_scroll: 0,
    };
    STATE.with(|cell| *cell.borrow_mut() = Some(state));
    // 窗口创建后立即断开输入法关联，激活时不会切回默认中文输入
    with_state(|state| ime::detach(state));
}

/// 配置推送：重建布局、处理显隐、按需重载图标。
pub fn apply(config: InventoryCfg) {
    with_state(|state| {
        let style = layout::find_style(&config.style);
        let style_changed = style.file != state.style.file;
        let shared_changed = config.shared_data != state.config.shared_data;
        let visible_changed = config.visible != state.visible;
        let hide_changed = config.hide_status_bar != state.config.hide_status_bar;
        let overlay_changed = config.gray_overlay != state.config.gray_overlay
            || (config.gray_overlay_opacity - state.config.gray_overlay_opacity).abs()
                > f64::EPSILON;
        let model_changed = config.show_model != state.config.show_model;
        state.lang = crate::hud::creative::language_index();
        let creative = style.file == layout::CREATIVE_STYLE;
        let creative_changed = creative != state.creative.is_some();
        state.config = config;
        state.configured = true;
        let scope = state.config.scope();
        slots::register_scope("inventory", &scope.style, scope.shared);
        let player = &state.config.player;
        crate::hud::player::configure(&player.skin_type, &player.skin_name, &player.skin_path);
        if style_changed {
            if let Some(sprite) = layout::container_sprite(style) {
                state.style = style;
                state.background_source = sprite;
                state.background_unit = 0.0;
            }
        }
        if style_changed {
            // 样式变化后格子数量与位置都变了，旧索引一律作废
            hide_tooltip(state);
            state.cycle_at = w::ticks();
            state.hover = None;
            state.enchant_hover = None;
            state.drop_hover = None;
            state.press = None;
            state.drag = None;
            state.drag_source = None;
            state.hidden_icon = None;
            state.last_shift_slot = None;
            stop_shift_sampler();
            state.last_click_slot = None;
            state.book = crate::hud::inventory::enchant::book::Book::new();
            state.recipe_book.ghost.clear();
            state.recipe_book.overlay = None;
            state.recipe_book.page = 0;
            state.recipe_book.hover = super::recipe_book::Hover::None;
            state.recipe_book.button_hover = false;
        }
        if creative_changed {
            if creative {
                state.creative = Some(creative::CreativeState::new(state.unit, state.lang));
            } else {
                state.creative = None;
            }
            // 切换样式时手上的物品失效，浮层一并收起
            state.items.menu.carried = None;
            items::sync_carried(state);
        }
        super::recipe_book::enforce(state);
        rebuild_layout(state, style_changed || state.rect.is_none());
        if creative {
            creative::sync_from_slots(state);
            if shared_changed {
                if let Some(view) = state.creative.as_mut() {
                    view.saved_icons.clear();
                }
            }
        } else if style_changed || shared_changed {
            items::reset(state);
            items::sync_carried(state);
        } else {
            items::rebuild_map(state);
            recipe::refresh(state);
        }
        super::recipe_book::refresh(state);
        if state.config.visible {
            refresh_icons(state);
        }
        if visible_changed || model_changed || (state.visible && (overlay_changed || hide_changed))
        {
            set_visible_inner(state);
        }
        refresh_tooltip(state);
        sync_preview_timer(state);
        creative::sync_timer(state);
        render(state);
        ime::sync(state);
        // 已打开时切换成铁砧样式同样视为打开铁砧界面
        if style_changed && state.visible && !visible_changed {
            visibility::play_open_sound(state);
        }
    });
}

/// 容器贴图按 GUI 缩放预放大一次，整窗重绘退化为同尺寸拷贝
fn scale_background(
    source: &sprite::Sprite,
    layout: &layout::Layout,
    unit: f32,
) -> Rc<sprite::Sprite> {
    let width = (layout.image.0 as f32 * unit).round().max(1.0) as u32;
    let height = (layout.image.1 as f32 * unit).round().max(1.0) as u32;
    // 原版容器贴图是 256x256 画布，只取布局记录的有效区域
    let region = source.cropped(layout.image.0, layout.image.1);
    Rc::new(region.resized(width, height, false))
}

pub(super) fn rebuild_layout(state: &mut State, reposition: bool) {
    state.dpi = w::dpi_of(state.hwnd).max(1.0);
    let monitor = w::monitor_rect(state.hwnd);
    state.monitor = (monitor.right - monitor.left, monitor.bottom - monitor.top);
    state.unit = crate::hud::gui::scale(state.monitor.0, state.monitor.1) as f32;
    if let Some(view) = state.creative.as_mut() {
        view.set_unit(state.unit);
        state.layout = view.file_layout.clone();
    } else {
        state.layout = layout::compute(state.style, state.unit);
        if state.recipe_book.open && super::recipe_book::supports(state.style.file) {
            state.layout.shift(super::recipe_book::OFFSET * state.unit);
        }
        if state.background_unit != state.unit {
            state.background =
                scale_background(&state.background_source, &state.layout, state.unit);
            state.background_unit = state.unit;
        }
    }
    state.icons.resize(state.layout.slots.len(), None);
    state
        .icon_keys
        .resize(state.layout.slots.len(), String::new());
    if state.recipe_book.open || state.recipe_book.anchor.is_some() {
        super::recipe_book::position(state);
    } else if reposition || state.rect.is_none() {
        apply_geometry(state);
    } else if let Some((x, y, old_width, old_height)) = state.rect {
        let width = state.layout.width.ceil().max(1.0) as u32;
        let height = state.layout.height.ceil().max(1.0) as u32;
        // 数据变化也会走到这里，尺寸没变时不要重设窗口，
        // 否则每次分发都会把物品栏重新提层，拖拽浮层闪一下
        if width != old_width || height != old_height {
            if state.config.remember_position {
                let work = w::work_area(state.hwnd);
                let (x, y) = clamp_to_work(x, y, width, height, work);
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
            } else {
                // 缩放或样式变化导致尺寸变化，未记忆位置时重新居中
                apply_geometry(state);
            }
        }
    }
    sync_preview_timer(state);
    if update_preview_at(state, super::preview::client_cursor(state)) {
        render_preview(state);
    }
    push_drop_zones(state);
}

/// 窗口移到不同分辨率的显示器后重新取 GUI 缩放。
pub(super) fn refresh_monitor(state: &mut State) {
    let monitor = w::monitor_rect(state.hwnd);
    let size = (monitor.right - monitor.left, monitor.bottom - monitor.top);
    if size == state.monitor {
        return;
    }
    rebuild_layout(state, false);
    refresh_icons(state);
    render(state);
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
    let monitor = w::monitor_rect(state.hwnd);
    let (gui_w, gui_h) =
        crate::hud::gui::screen_size(monitor.right - monitor.left, monitor.bottom - monitor.top);
    let offset = crate::hud::gui::center(
        (gui_w, gui_h),
        (state.layout.image.0 as i32, state.layout.image.1 as i32),
    );
    let zoom = state.unit as i32;
    let centered = || {
        (
            monitor.left + offset.0 * zoom,
            monitor.top + offset.1 * zoom,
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
    let mut zones: Vec<crate::dragdrop::Zone> = state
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
    // 创造样式的丢弃格：写入的文件由同步逻辑直接丢弃
    if let Some(view) = state.creative.as_ref() {
        if view.screen.kind() == crate::hud::creative::Kind::Inventory {
            if let Some(rect) = crate::hud::creative::draw::slot_rect(
                &view.layout,
                &view.screen,
                crate::hud::item::menu::Slot::Trash,
            ) {
                let size = 16.0 * view.layout.unit();
                zones.push(crate::dragdrop::Zone {
                    id: creative::TRASH_ID.to_string(),
                    left: rect.x as f64,
                    top: rect.y as f64,
                    width: size as f64,
                    height: size as f64,
                });
            }
        }
    }
    crate::dragdrop::set_zones("inventory", zones);
}
