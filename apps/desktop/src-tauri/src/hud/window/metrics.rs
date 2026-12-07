use super::*;

pub fn tick_metrics(state: &mut State, metrics: Metrics) {
    state.metrics = metrics;
    let Some(config) = state.config.clone() else {
        return;
    };
    let health = config.elements.health.resolved(&state.metrics);
    let air = config.elements.air.resolved(&state.metrics);
    let now = host::ticks();
    let tick = tick_now(now);

    let health_current = health.round() as i32;
    let mut dropped = false;
    if let Some(last) = state.last_health {
        if health_current != last {
            // 首次拿到指标只记录基线，不触发动画
            state.last_health_ms = now;
            if health_current > last {
                state.health_blink_tick = tick.wrapping_add(10);
            } else {
                state.health_blink_tick = tick.wrapping_add(20);
                dropped = true;
            }
        }
    } else {
        state.display_health = health_current;
    }
    state.last_health = Some(health_current);
    if dropped && config.elements.health.inventory_hurt_animation {
        crate::hud::inventory::trigger_player_hurt();
    }

    if let Some(previous) = state.previous_air {
        if air < previous {
            let max = config.elements.air.max;
            let bubbles = config.elements.air.max_i() / 2;
            state.air_burst = air_burst_range(air, previous, max, bubbles);
            state.air_burst_ms = now;
        }
    }
    state.previous_air = Some(air);
    render(state);
}

/// 空气下降时按比例算出破裂的泡泡区间，尾部向上取整
fn air_burst_range(air: f32, previous: f32, max: f32, bubbles: i32) -> Option<(i32, i32)> {
    if max <= 0.0 || bubbles <= 0 {
        return None;
    }
    let ratio = |value: f32| ((value / max * bubbles as f32).ceil() as i32).clamp(0, bubbles);
    let (from, to) = (ratio(air), ratio(previous));
    if from >= to {
        return None;
    }
    Some((from, to))
}

pub(super) fn metrics_of() -> Metrics {
    let value = crate::metrics::collect();
    Metrics {
        battery: value.battery,
        memory: value.memory,
        cpu: value.cpu,
        gpu: value.gpu,
    }
}
