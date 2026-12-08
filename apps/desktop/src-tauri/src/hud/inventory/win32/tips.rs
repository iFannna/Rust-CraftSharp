use super::*;

pub(super) fn hide_tooltip(state: &mut State) {
    if state.tooltip_slot.take().is_some() {
        tooltip::hide();
    }
}

fn item_at(state: &State, index: usize) -> Option<SlotItem> {
    let slot = state.layout.slots.get(index)?;
    match state.items.map.get(index).copied().flatten() {
        Some(target) if state.items.menu.is_result(target) => state
            .items
            .menu
            .inventory
            .content(target)
            .and_then(super::items::to_slot_item),
        _ => slots::get(&state.config.scope(), &slot.id),
    }
}

pub(super) fn refresh_tooltip(state: &mut State) {
    let Some(index) = state.tooltip_slot else {
        return;
    };
    if !state.config.show_tooltip {
        hide_tooltip(state);
        return;
    }
    let Some(item) = item_at(state, index) else {
        hide_tooltip(state);
        return;
    };
    show_tooltip(state, &item);
}

pub(super) fn show_tooltip(state: &mut State, item: &SlotItem) {
    if !state.config.show_tooltip || state.rect.is_none() || state.items.menu.carried.is_some() {
        return;
    }
    let work = w::work_area(state.hwnd);
    let work = tooltip::RectF {
        left: work.left as f32,
        right: work.right as f32,
        bottom: work.bottom as f32,
    };
    let cursor = w::cursor_pos();
    let point = (cursor.x as f32, cursor.y as f32);
    if let Some((def, _count)) = crate::hud::items::stack(item) {
        let mut lines = crate::hud::item::item_tooltip(def, state.lang, state.advanced);
        if let Some(line) = lines.first_mut() {
            let color = crate::hud::item::item_name_color(def, state.lang, item.enchantments());
            if let SlotItem::Item {
                name: Some(name), ..
            } = item
            {
                line.clear();
                line.push(crate::hud::creative::Run {
                    text: name.clone(),
                    color,
                    flags: 0,
                });
            } else {
                for run in line.iter_mut() {
                    run.color = color;
                }
            }
        }
        if !item.enchantments().is_empty() {
            // 由附魔台转成的附魔书：丢弃创造数据里烘焙的单条词条行
            if matches!(item, SlotItem::Item { item, .. } if item == "minecraft:enchanted_book") {
                lines.truncate(1);
            }
            let at = lines.len().min(1);
            lines.splice(at..at, enchant_runs(item.enchantments(), state.lang));
        }
        tooltip::show_runs(&lines, state.unit, point, &work);
        return;
    }
    let mut lines = super::super::tooltip_lines(&state.config, item);
    if !item.enchantments().is_empty() {
        let at = lines.len().min(1);
        lines.splice(at..at, enchant_flat(item.enchantments(), state.lang));
    }
    tooltip::show_cursor(&lines, state.unit, point, &work);
}

fn enchant_runs(
    list: &[crate::slots::Enchantment],
    lang: usize,
) -> Vec<Vec<crate::hud::creative::Run>> {
    let data = crate::hud::inventory::enchant::data::get();
    list.iter()
        .map(|entry| {
            let text = data
                .index(&entry.id)
                .map(|index| crate::hud::inventory::enchant::names::fullname(index, entry.level as i32, lang))
                .unwrap_or_else(|| entry.id.clone());
            vec![crate::hud::creative::Run {
                text,
                color: 0xAAAAAA,
                flags: 0,
            }]
        })
        .collect()
}

fn enchant_flat(
    list: &[crate::slots::Enchantment],
    lang: usize,
) -> Vec<tooltip::TooltipLine> {
    let data = crate::hud::inventory::enchant::data::get();
    list.iter()
        .map(|entry| tooltip::TooltipLine {
            text: data
                .index(&entry.id)
                .map(|index| crate::hud::inventory::enchant::names::fullname(index, entry.level as i32, lang))
                .unwrap_or_else(|| entry.id.clone()),
            color: 0xAAAAAA,
        })
        .collect()
}

pub(super) fn sync_tooltip(state: &mut State, hover: Option<usize>) {
    if hover == state.tooltip_slot {
        return;
    }
    state.tooltip_slot = hover;
    match hover {
        Some(index) => {
            if state.config.show_tooltip {
                match item_at(state, index) {
                    Some(item) => show_tooltip(state, &item),
                    None => tooltip::hide(),
                }
            }
        }
        None => tooltip::hide(),
    }
}
