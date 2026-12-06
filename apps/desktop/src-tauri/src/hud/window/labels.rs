use super::*;

pub(super) const SHOW_MS: u64 = 2000;
pub(super) const FADE_MS: u64 = 500;

pub(super) fn label_alpha(label: &Label, now: u64) -> f32 {
    let elapsed = now.saturating_sub(label.shown_at);
    if elapsed < SHOW_MS {
        1.0
    } else if elapsed < SHOW_MS + FADE_MS {
        1.0 - (elapsed - SHOW_MS) as f32 / FADE_MS as f32
    } else {
        0.0
    }
}

/// 淡出结束后释放标签，窗口随之收回透明带
pub(super) fn label_expired(label: &Label, now: u64) -> bool {
    now.saturating_sub(label.shown_at) >= SHOW_MS + FADE_MS
}

pub fn show_label(state: &mut State, slot: i32) {
    if slot < 2 {
        state.label = None;
        return;
    }
    let Some(content) = slot_content(slot) else {
        state.label = None;
        return;
    };
    let Some(config) = &state.config else { return };
    let label = match content {
        crate::slots::SlotItem::File { .. } => {
            if !config.show_file_name || state.missing.get(slot as usize).copied().unwrap_or(false) {
                state.label = None;
                return;
            }
            let Some(name) = config.slot(slot).and_then(|slot| slot.name.clone()) else {
                state.label = None;
                return;
            };
            let color = match config.file_name_color.as_str() {
                "auto" | "" => text::auto_color(&name),
                value => text::parse_color(value),
            };
            Label {
                text: name,
                color,
                shown_at: host::ticks(),
            }
        }
        crate::slots::SlotItem::Item { item, variant, .. } => {
            let Some(def) = crate::hud::creative::find_item(&item, variant) else {
                state.label = None;
                return;
            };
            let (text, color) = crate::hud::creative::item_label(def, state.lang);
            Label {
                text,
                color,
                shown_at: host::ticks(),
            }
        }
    };
    state.label = Some(label);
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
