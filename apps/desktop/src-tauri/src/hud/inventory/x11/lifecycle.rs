use super::preview::sync_preview_timer;
use super::event::dispatch;
use super::icons::refresh_icons;
use super::layout::{rebuild_layout, scale_background};
use super::surface::render;
use super::tips::{hide_tooltip, refresh_tooltip};
use super::visibility::set_visible_inner;
use super::*;

pub(super) fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        slot.as_mut().map(f)
    })
}

pub fn init(app: &AppHandle) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = APP.set(app.clone());
    crate::hud::inventory::enchant::seed::init(app);
    host::attach_app(app);
    let options = Options {
        click_through: false,
        desktop: false,
        panel: true,
    };
    let Some(host) = Host::create("CraftSharpInventory", "物品栏", options, dispatch) else {
        STARTED.store(false, Ordering::SeqCst);
        return;
    };
    host.install_drop(app, "inventory");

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
        host,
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
        hover: None,
        enchant_hover: None,
        drop_hover: None,
        press: None,
        drag: None,
        drag_source: None,
        hidden_icon: None,
        moving: None,
        left_down: false,
        last_click_slot: None,
        last_click_at: 0,
        tooltip_slot: None,
        look_timer: false,
        redraws: 0,
        preview: None,
        preview_at: 0,
        last_look: None,
        frame: None,
        rect: None,
        shown: false,
        visible: false,
        hidden_status_bar: false,
        configured: false,
    };
    STATE.with(|cell| *cell.borrow_mut() = Some(state));
}

pub fn apply(config: InventoryCfg) {
    with_state(|state| {
        let style = layout::find_style(&config.style);
        let style_changed = style.file != state.style.file;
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

        let player = &state.config.player;
        crate::hud::player::configure(&player.skin_type, &player.skin_name, &player.skin_path);
        if style_changed {
            if let Some(sprite) = layout::container_sprite(style) {
                state.style = style;
                state.background_source = sprite;
                state.background_unit = 0.0;
            }
            hide_tooltip(state);
            state.hover = None;
            state.enchant_hover = None;
            state.drop_hover = None;
            state.press = None;
            state.drag = None;
            state.drag_source = None;
            state.hidden_icon = None;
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
        sync_preview_timer(state);
        render(state);
    });
}
