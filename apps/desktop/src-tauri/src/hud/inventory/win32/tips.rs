use super::*;

pub(super) fn hide_tooltip(state: &mut State) {
    if state.tooltip_slot.take().is_some() {
        tooltip::hide();
    }
}

fn item_at(state: &State, index: usize) -> Option<SlotItem> {
    if let Some(item) = super::recipe_book::ghost_item(state, index) {
        return Some(item);
    }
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
        if let SlotItem::Item {
            components: Some(components),
            ..
        } = item
        {
            lines.extend(component_runs(components, state.lang));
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
                .map(|index| {
                    crate::hud::inventory::enchant::names::fullname(index, entry.level as i32, lang)
                })
                .unwrap_or_else(|| entry.id.clone());
            vec![crate::hud::creative::Run {
                text,
                color: 0xAAAAAA,
                flags: 0,
            }]
        })
        .collect()
}

fn enchant_flat(list: &[crate::slots::Enchantment], lang: usize) -> Vec<tooltip::TooltipLine> {
    let data = crate::hud::inventory::enchant::data::get();
    list.iter()
        .map(|entry| tooltip::TooltipLine {
            text: data
                .index(&entry.id)
                .map(|index| {
                    crate::hud::inventory::enchant::names::fullname(index, entry.level as i32, lang)
                })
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

fn component_runs(
    components: &crate::slots::Components,
    lang: usize,
) -> Vec<Vec<crate::hud::creative::Run>> {
    use crate::hud::creative::Run;
    let mut lines: Vec<Vec<Run>> = Vec::new();
    let mut add = |text: String| {
        lines.push(vec![Run {
            text,
            color: 0xAAAAAA,
            flags: 0,
        }]);
    };
    if components.color.is_some() {
        add(if lang == 1 {
            "已染色".into()
        } else {
            "Dyed".into()
        });
    }
    if let Some(trim) = &components.trim {
        add(format!(
            "{}: {} / {}",
            if lang == 1 { "纹饰" } else { "Trim" },
            pretty(&trim.pattern),
            pretty(&trim.material)
        ));
    }
    if let Some(firework) = &components.firework {
        add(format!(
            "{}: {}",
            if lang == 1 {
                "飞行时间"
            } else {
                "Flight Duration"
            },
            firework.flight
        ));
        for explosion in &firework.explosions {
            add(explosion_text(explosion));
        }
    }
    if let Some(explosion) = &components.explosion {
        if components.firework.is_none() {
            add(explosion_text(explosion));
        }
    }
    for effect in &components.effects {
        add(format!(
            "{} ({})",
            pretty(&effect.id),
            duration(effect.duration)
        ));
    }
    if let Some(map) = &components.map {
        add(format!(
            "{}: {}{}",
            if lang == 1 { "比例尺" } else { "Scale" },
            map.scale,
            if map.locked {
                if lang == 1 {
                    "（已锁定）"
                } else {
                    " (Locked)"
                }
            } else {
                ""
            }
        ));
    }
    if let Some(book) = &components.book {
        add(format!("{} {}", book.title, book.author));
    }
    if let Some(pot) = &components.pot {
        let sherds: Vec<String> = pot
            .sherds
            .iter()
            .filter_map(|sherd| sherd.as_deref().map(pretty))
            .collect();
        if !sherds.is_empty() {
            add(sherds.join(", "));
        }
    }
    lines
}

fn explosion_text(explosion: &crate::slots::Explosion) -> String {
    let mut parts = vec![pretty(&explosion.shape)];
    let colors: Vec<String> = explosion
        .colors
        .iter()
        .map(|color| dye_name(*color))
        .collect();
    if !colors.is_empty() {
        parts.push(colors.join(", "));
    }
    if explosion.trail {
        parts.push("Trail".into());
    }
    if explosion.flicker {
        parts.push("Flicker".into());
    }
    parts.join(", ")
}

fn dye_name(color: u32) -> String {
    crate::hud::item::recipe::get()
        .dyes
        .iter()
        .find(|dye| dye.firework == color)
        .map(|dye| pretty(&dye.name))
        .unwrap_or_else(|| format!("#{color:06X}"))
}

fn duration(ticks: u32) -> String {
    let seconds = ticks / 20;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn pretty(id: &str) -> String {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let mut text = String::new();
    for word in name.split('_') {
        if word.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            text.extend(first.to_uppercase());
            text.push_str(chars.as_str());
        }
    }
    text
}
