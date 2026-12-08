use super::*;

/// 标签显示 40 tick，即 2 秒
pub(super) const LABEL_TICKS: i32 = 40;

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
    let (text, color, key) = match content {
        crate::slots::SlotItem::File {
            path,
            display_name,
            ..
        } => {
            if !config.show_file_name || state.missing.get(slot as usize).copied().unwrap_or(false) {
                state.label = None;
                return;
            }
            let Some(configured) = config.slot(slot).and_then(|slot| slot.name.clone()) else {
                state.label = None;
                return;
            };
            // 铁砧重命名优先显示，否则沿用状态栏自己的文件名
            let name = display_name
                .filter(|name| !name.is_empty())
                .unwrap_or(configured);
            let color = match config.file_name_color.as_str() {
                "auto" | "" => text::auto_color(&name),
                value => text::parse_color(value),
            };
            let key = format!("f:{path}|{name}|{color}");
            (name, color, key)
        }
        crate::slots::SlotItem::Item {
            item,
            variant,
            enchantments,
            name,
            ..
        } => {
            let Some(def) = crate::hud::item::find_item(&item, variant) else {
                state.label = None;
                return;
            };
            let (base, _) = crate::hud::item::item_label(def, state.lang);
            let text = name.unwrap_or(base);
            let color = crate::hud::item::item_name_color(def, state.lang, &enchantments);
            let key = format!("i:{item}|{variant}|{text}|{color}");
            (text, color, key)
        }
    };
    // 同一内容保持原有计时，避免重绘与闪烁
    if state
        .label
        .as_ref()
        .map(|label| label.key == key)
        .unwrap_or(false)
    {
        return;
    }
    state.label = Some(Label {
        text,
        color,
        timer: LABEL_TICKS,
        key,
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
