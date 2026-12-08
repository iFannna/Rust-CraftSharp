//! 空槽循环图标：只在窗口可见、样式含循环图标且对应槽为空时按 20 tick/s 重绘该格。

use super::surface::render_slots;
use super::*;

const CYCLE_INTERVAL_MS: u32 = 50;

pub(super) fn sync_timer(state: &mut State) {
    let wanted = empty_cycle_slot(state).is_some();
    if wanted == state.cycle_timer {
        return;
    }
    state.cycle_timer = wanted;
    // SAFETY: 只设置/停止自身窗口定时器
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, TIMER_CYCLE, CYCLE_INTERVAL_MS, 0);
        } else {
            w::KillTimer(state.hwnd, TIMER_CYCLE);
        }
    }
}

pub(super) fn on_tick(state: &mut State) {
    match empty_cycle_slot(state) {
        Some(index) => render_slots(state, &[index]),
        None => sync_timer(state),
    }
}

fn empty_cycle_slot(state: &State) -> Option<usize> {
    if !state.visible || state.creative.is_some() {
        return None;
    }
    let decor = state
        .layout
        .decor
        .iter()
        .find(|decor| decor.cycle.is_some())?;
    let index = decor.slot?;
    let empty = state.icons.get(index).map_or(true, |icon| icon.is_none());
    empty.then_some(index)
}
