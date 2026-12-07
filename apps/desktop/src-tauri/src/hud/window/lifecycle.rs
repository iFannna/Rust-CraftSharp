use super::event::dispatch;
use super::icons::refresh_icons;
use super::metrics::metrics_of;
use super::*;

pub fn init(app: &AppHandle) {
    // 状态栏属于桌面层：顶层窗口置底、点击不激活，所有者设为桌面以随显示桌面保留
    host::attach_app(app);
    let options = host::Options {
        click_through: false,
        desktop: true,
        panel: false,
    };
    let Some(host) = Host::create("CraftSharpHud", "CraftSharp HUD", options, dispatch) else {
        return;
    };
    host.install_drop(app, "hud");
    host.install_input();

    let state = State {
        app: app.clone(),
        host,
        config: None,
        style: None,
        icons: (0..11).map(|_| None).collect(),
        missing: vec![false; 11],
        icon_keys: vec![String::new(); 11],
        layout: None,
        rect: None,
        frame: None,
        selected: -1,
        hover: -1,
        drop_hover: -1,
        press: None,
        drag: None,
        drag_source: -1,
        moving: None,
        label: None,
        metrics: Metrics::default(),
        last_health: None,
        display_health: 0,
        last_health_ms: 0,
        health_blink_tick: 0,
        previous_air: None,
        air_burst: None,
        air_burst_ms: 0,
        tracked: false,
        shown: false,
        visible: true,
        hidden_by_inventory: false,
        zones_key: String::new(),
        icon_scale: 0.0,
        lang: 1,
        anim_slots: Vec::new(),
    };

    STATE.with(|cell| *cell.borrow_mut() = Some(state));
    let pending = PENDING.with(|cell| cell.borrow_mut().take());
    if let Some(config) = pending {
        apply(app, config);
    }
    preload_font(app);
    start_metrics(app);
}

/// 字体文件很大，提前在后台解析好，状态栏标签与 tooltip 首次显示不再停顿。
pub(super) fn preload_font(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // 状态栏标签用沙盒字体，tooltip 与 BOSS 条仍用 ab_glyph
        crate::hud::creative::font::load();
        if let Some(font) = text::parse() {
            let _ = app.run_on_main_thread(move || text::install(font));
        }
    });
}

/// 指标采集放到后台线程按秒采样，结果投递回窗口线程。
pub(super) fn start_metrics(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        let values = metrics_of();
        let failed = app
            .run_on_main_thread(move || {
                with_state(|state| tick_metrics(state, values));
                crate::hud::crosshair::set_metrics(values);
                crate::hud::bossbar::set_metrics(values);
            })
            .is_err();
        if failed {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}

/// 前端推送最新配置，窗口尺寸随可见元素变化，位图与几何同帧提交。
pub fn apply(app: &AppHandle, config: HudConfig) {
    crate::hud::creative::set_animation_fps(config.animation_fps.as_deref());
    if with_state(|state| apply_inner(state, config.clone())).is_none() {
        PENDING.with(|cell| *cell.borrow_mut() = Some(config));
        return;
    }
    let _ = app;
}

pub(super) fn apply_inner(state: &mut State, config: HudConfig) {
    let show_target = state.config.as_ref().map(|old| old.show_target_icon);
    let style_changed = state
        .config
        .as_ref()
        .map(|old| style_key(old) != style_key(&config))
        .unwrap_or(true);
    let icons_changed = show_target != Some(config.show_target_icon)
        || state
            .config
            .as_ref()
            .map(|old| slots_key(old) != slots_key(&config))
            .unwrap_or(true);

    if style_changed || state.style.is_none() {
        state.style = Some(FrameStyle::load(&config));
    }
    state.visible = config.visible && !state.hidden_by_inventory;
    if !config.show_file_name {
        state.label = None;
    }
    state.lang = crate::hud::creative::language_index();
    state.config = Some(config);
    // 拖放结束且源格已按新数据清空后，解除源格固定
    if state.drag_source >= 0
        && !matches!(
            slot_content(state.drag_source),
            Some(crate::slots::SlotItem::File { .. })
        )
    {
        state.drag_source = -1;
    }
    if !state
        .config
        .as_ref()
        .map(|config| config.hover_effect)
        .unwrap_or(false)
    {
        state.drop_hover = -1;
    }
    if icons_changed {
        refresh_icons(state);
    }
    render(state);
}

pub(super) fn style_key(config: &HudConfig) -> String {
    let elements = &config.elements;
    format!(
        "{}|{}|{}|{}",
        elements.health.style,
        elements.food.style,
        elements.absorbing.style,
        elements.exp_bar.style
    )
}

pub(super) fn slots_key(config: &HudConfig) -> String {
    let mut key = String::new();
    for slot in &config.slots {
        key.push_str(&slot.index.to_string());
        key.push('|');
        key.push_str(slot.path.as_deref().unwrap_or(""));
        key.push('|');
        key.push_str(slot.name.as_deref().unwrap_or(""));
        key.push(';');
    }
    key
}
