use super::*;

/// 生命值延迟追平的时间
const HEALTH_SETTLE_MS: u64 = 1000;
/// 空气破裂展示时间
const AIR_BURST_MS: u64 = 200;

pub fn tick_anim(state: &mut State) {
    let now = host::ticks();
    // 显示值在动画 tick 里追平，白闪窗口过后才落到新值
    if now.saturating_sub(state.last_health_ms) > HEALTH_SETTLE_MS {
        if let Some(current) = state.last_health {
            state.display_health = current;
        }
    }
    if state.air_burst.is_some() && now.saturating_sub(state.air_burst_ms) >= AIR_BURST_MS {
        state.air_burst = None;
    }
    // 标签每 50ms 减一，归零后释放并收回透明带
    let mut expire = false;
    if let Some(label) = state.label.as_mut() {
        label.timer -= 1;
        expire = label.timer <= 0;
    }
    if expire {
        state.label = None;
    }
    render(state);
}

pub(super) fn schedule_anim(state: &mut State) {
    let label_active = state
        .label
        .as_ref()
        .map(|label| label.timer > 0)
        .unwrap_or(false);
    let needs = label_active || anim_needed(state);
    state.host.timer(TIMER_ANIM, 50, needs);
}

/// 任一持续动画成立时保持定时器运行
pub(super) fn anim_needed(state: &State) -> bool {
    let tick = tick_now(host::ticks());
    if state.health_blink_tick > tick {
        return true;
    }
    if state
        .last_health
        .map(|current| current != state.display_health)
        .unwrap_or(false)
    {
        return true;
    }
    if state.air_burst.is_some() {
        return true;
    }
    let Some(config) = &state.config else {
        return false;
    };
    let elements = &config.elements;
    let health = elements.health.resolved(&state.metrics);
    // 吸收元素不可见时不参与低血量判定
    let absorption = if elements.absorbing.visible {
        elements.absorbing.resolved(&state.metrics)
    } else {
        0.0
    };
    // 低血量抖动与空气、食物动画都受各自 regen 开关控制
    if elements.health.regen
        && elements.health.visible
        && health.ceil() + absorption.ceil() <= 4.0
    {
        return true;
    }
    if elements.food.regen && elements.food.visible && elements.food.saturation <= 0.0 {
        return true;
    }
    if elements.air.regen && elements.air.visible {
        let air = elements.air.resolved(&state.metrics);
        let max = elements.air.max.max(1.0);
        let full = ((air / max - 2.0 / 300.0) * 10.0).ceil().clamp(0.0, 10.0);
        let empty = 10.0 - (air / max * 10.0).ceil().clamp(0.0, 10.0);
        if full <= 0.0 || empty >= 10.0 {
            return true;
        }
    }
    false
}
