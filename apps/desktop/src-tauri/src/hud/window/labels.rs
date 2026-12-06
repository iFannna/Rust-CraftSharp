use super::*;

pub(super) fn label_alpha(label: &Label, now: u64) -> f32 {
    let elapsed = now.saturating_sub(label.shown_at);
    const SHOW: u64 = 2000;
    const FADE: u64 = 500;
    if elapsed < SHOW {
        1.0
    } else if elapsed < SHOW + FADE {
        1.0 - (elapsed - SHOW) as f32 / FADE as f32
    } else {
        0.0
    }
}

pub fn show_label(state: &mut State, slot: i32) {
    if slot < 2 {
        state.label = None;
        return;
    }
    let Some(config) = &state.config else { return };
    if !config.show_file_name {
        state.label = None;
        return;
    }
    let Some(item) = config.slot(slot) else {
        state.label = None;
        return;
    };
    if state.missing.get(slot as usize).copied().unwrap_or(false) {
        state.label = None;
        return;
    }
    let Some(name) = item.name.clone() else {
        state.label = None;
        return;
    };
    let color = match config.file_name_color.as_str() {
        "auto" | "" => text::auto_color(&name),
        value => text::parse_color(value),
    };
    state.label = Some(Label {
        text: name,
        color,
        shown_at: host::ticks(),
    });
}

/// 外部文件拖入悬停：只影响选中框，不改变鼠标悬停状态。
pub fn set_drop_hover(zone: Option<&str>) {
    with_state(|state| {
        let enabled = state
            .config
            .as_ref()
            .map(|config| config.hover_effect)
            .unwrap_or(false);
        let next = match zone {
            Some(id) if enabled => layout::slot_index(id).unwrap_or(-1),
            _ => -1,
        };
        if state.drop_hover != next {
            state.drop_hover = next;
            render(state);
        }
    });
}
