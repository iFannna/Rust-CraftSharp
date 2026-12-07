use super::*;

pub(super) fn initial_position(
    state: &State,
    config: &HudConfig,
    width: u32,
    height: u32,
    band: f32,
) -> (i32, i32) {
    let dpi = state.host.dpi();
    if config.remember_position {
        if let Some(position) = &config.position {
            // 记录的是内容高度，不含顶部透明带
            let height_css = (height as f32 - band) / dpi;
            let saved_height = config.position_height.unwrap_or(height_css.ceil() as i32) as f32;
            let bottom = position.y as f32 + saved_height.max(height_css);
            return (
                (position.x as f32 * dpi).round() as i32,
                (bottom * dpi - height as f32).round() as i32,
            );
        }
    }
    let work = state.host.work_area();
    (
        work.left + ((work.right - work.left) - width as i32) / 2,
        work.bottom - height as i32,
    )
}

pub(super) fn apply_metrics(config: &mut HudConfig, metrics: &Metrics) {
    let elements = &mut config.elements;
    for element in [
        &mut elements.health,
        &mut elements.food,
        &mut elements.air,
        &mut elements.armor,
        &mut elements.absorbing,
        &mut elements.exp_bar,
    ] {
        element.value = element.resolved(metrics);
    }
    // 等级数字与进度分开解析，进度固定 0..100
    let level = elements.exp_bar.resolved_level(metrics);
    elements.exp_bar.level_value = level as f32;
}

/// 状态行的动画参数，绘制前按 tick 汇总一次
pub(super) struct AnimState {
    pub tick: u32,
    pub health_current: i32,
    pub health_display: i32,
    pub health_blink: bool,
    pub health_regen: bool,
    pub food_regen: bool,
    pub air_regen: bool,
    pub air_burst: Option<(i32, i32)>,
}

pub(super) fn build_overlay<'a>(
    config: &HudConfig,
    icons: &'a [Option<SlotIcon>],
    hover: i32,
    drop_hover: i32,
    selected: i32,
    drag: Option<&Drag>,
    anim: AnimState,
) -> Overlay<'a> {
    let icon = drag.and_then(|drag| icons.get(drag.source as usize)?.as_ref());
    Overlay {
        hover_slot: hover,
        drop_hover_slot: drop_hover,
        selected_slot: selected,
        dimmed_slot: config.cut_slot,
        drag: icon,
        drag_source: drag.map(|drag| drag.source).unwrap_or(-1),
        drag_target: drag.map(|drag| drag.target).unwrap_or(-1),
        tick: anim.tick,
        health_current: anim.health_current,
        health_display: anim.health_display,
        health_blink: anim.health_blink,
        health_regen: anim.health_regen,
        food_regen: anim.food_regen,
        air_regen: anim.air_regen,
        air_burst: anim.air_burst,
    }
}

/// 窗口显隐、缩放或副手变化时刷新拖放接受区域。
pub(super) fn update_drop_zones(state: &mut State, layout: &Layout) {
    let key = format!(
        "{:.2}|{:.2}|{:.2}|{:.2}|{}|{}{}",
        layout.scale,
        layout.core_left,
        layout.hotbar_top,
        layout.slot_size,
        layout.visible.hotbar,
        layout.offhand.left,
        layout.offhand.right
    );
    if key == state.zones_key {
        return;
    }
    state.zones_key = key;

    let mut zones = Vec::new();
    if layout.visible.hotbar {
        let mut push = |index: i32, rect: layout::Rect| {
            zones.push(crate::dragdrop::Zone {
                id: layout::slot_id(index),
                left: rect.left as f64,
                top: rect.top as f64,
                width: rect.width as f64,
                height: rect.height as f64,
            });
        };
        for index in 0..9 {
            push(index + 2, layout.slot_drop_rect(index));
        }
        if layout.offhand.left {
            push(0, layout.offhand_drop_rect(0));
        }
        if layout.offhand.right {
            push(1, layout.offhand_drop_rect(1));
        }
    }
    crate::dragdrop::set_zones("hud", zones);
}
