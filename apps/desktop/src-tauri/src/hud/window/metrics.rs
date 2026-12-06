use super::*;

pub fn tick_metrics(state: &mut State, metrics: Metrics) {
    state.metrics = metrics;
    let Some(config) = state.config.clone() else {
        return;
    };
    let health = config.elements.health.resolved(&state.metrics);
    let air = config.elements.air.resolved(&state.metrics);
    let now = host::ticks();

    if let Some((previous_health, previous_air)) = state.previous {
        let health_element = &config.elements.health;
        if previous_health != health && health_element.regen && !health_element.custom {
            state.heart_flash = Some(previous_health);
            state.heart_previous = previous_health;
            state.heart_step = 1;
            state.heart_at = now + 200;
        }
        let air_element = &config.elements.air;
        if air < previous_air && air_element.regen && !air_element.custom {
            state.air_burst = Some((
                (air / 2.0).floor() as i32,
                (previous_air / 2.0).floor() as i32,
            ));
            state.air_at = now + 200;
        }
    }
    state.previous = Some((health, air));
    render(state);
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
