use super::labels::{label_alpha, label_expired};
use super::*;

/// 生命值闪烁 200/100/200，空气破裂持续 200ms。
pub fn tick_anim(state: &mut State) {
    let now = host::ticks();
    if state.heart_step > 0 && now >= state.heart_at {
        match state.heart_step {
            1 => {
                state.heart_flash = None;
                state.heart_step = 2;
                state.heart_at = now + 100;
            }
            2 => {
                state.heart_flash = Some(state.heart_previous);
                state.heart_step = 3;
                state.heart_at = now + 200;
            }
            _ => {
                state.heart_flash = None;
                state.heart_step = 0;
            }
        }
    }
    if state.air_burst.is_some() && now >= state.air_at {
        state.air_burst = None;
    }
    if state
        .label
        .as_ref()
        .map(|label| label_expired(label, now))
        .unwrap_or(false)
    {
        state.label = None;
    }
    render(state);
}

pub(super) fn schedule_anim(state: &mut State) {
    let needs = state.air_burst.is_some() || state.heart_step > 0 || label_active(state);
    state.host.timer(TIMER_ANIM, 40, needs);
}

pub(super) fn label_active(state: &State) -> bool {
    state
        .label
        .as_ref()
        .map(|label| label_alpha(label, host::ticks()) > 0.0)
        .unwrap_or(false)
}
