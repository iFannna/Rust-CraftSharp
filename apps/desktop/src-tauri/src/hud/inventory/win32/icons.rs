use super::surface::render;
use super::*;

pub(super) fn file_stamp(path: &str) -> u128 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

pub(super) fn icon_size(state: &State) -> u32 {
    (state.layout.slot_size.round() as f32).clamp(ICON_MIN, ICON_MAX) as u32
}

pub(super) fn refresh_icons(state: &mut State) {
    refresh_icons_for(state, None);
}

/// `only` 为 Some 时只刷新这些格子，其余保持现状。
pub(super) fn refresh_icons_for(state: &mut State, only: Option<&[usize]>) {
    let scope = state.config.scope();
    let size = icon_size(state);
    let unit = state.unit.max(1.0).round() as u32;
    let show_target = false;
    let count = state.layout.slots.len();
    // 数据变化可能早于第一次配置推送，图标缓存按当前布局补齐
    if state.icons.len() != count {
        state.icons.resize(count, None);
    }
    if state.icon_keys.len() != count {
        state.icon_keys.resize(count, String::new());
    }

    let mut animated = match only {
        Some(_) => std::mem::take(&mut state.anim_slots),
        None => Vec::new(),
    };
    for (index, slot) in state.layout.slots.iter().enumerate() {
        if let Some(only) = only {
            if !only.contains(&index) {
                continue;
            }
            animated.retain(|value| *value != index);
        }
        if state.drag_source == Some(index) {
            state.icons[index] = None;
            state.icon_keys[index].clear();
            continue;
        }
        let content = state
            .items
            .map
            .get(index)
            .copied()
            .flatten()
            .filter(|slot| state.items.menu.is_result(*slot))
            .and_then(|slot| state.items.menu.inventory.content(slot))
            .and_then(super::items::to_slot_item)
            .or_else(|| slots::get(&scope, &slot.id));
        let stack = content.as_ref().and_then(crate::hud::items::stack);
        let look = match &content {
            Some(SlotItem::Item { components, .. }) => {
                crate::hud::items::tint_look(components.as_ref())
            }
            _ => 0,
        };
        let enchanted = content
            .as_ref()
            .map_or(false, |item| !item.enchantments().is_empty());
        let animated_item = stack
            .map(|(def, _)| crate::hud::items::animated(def))
            .unwrap_or(false)
            || enchanted;
        if animated_item {
            animated.push(index);
        }
        let damage = match (&content, stack) {
            (Some(SlotItem::Item { damage: value, .. }), Some((def, _))) if *value > 0 => {
                crate::hud::item::max_damage(def).map(|max| (*value, max))
            }
            _ => None,
        };
        let key = match &content {
            Some(SlotItem::File { path, .. }) => {
                format!(
                    "{size}|{show_target}|{}|{}|{}",
                    file_stamp(path),
                    path,
                    enchant_key(content.as_ref().unwrap().enchantments())
                )
            }
            Some(SlotItem::Item { .. }) => stack
                .map(|(def, count)| {
                    format!(
                        "item|{unit}|{def}|{count}|{look}|{}|{damage:?}",
                        enchant_key(content.as_ref().unwrap().enchantments())
                    )
                })
                .unwrap_or_default(),
            None => String::new(),
        };
        // 动态物品每次都要重画，缓存键相同也要重新合成光效
        if !animated_item && state.icon_keys[index] == key {
            continue;
        }
        state.icon_keys[index] = key.clone();

        if let Some((def, count)) = stack {
            state.icons[index] = crate::hud::items::icon_enchanted_look(def, unit, enchanted, look)
                .map(|sprite| SlotIcon {
                    sprite,
                    count,
                    damage,
                });
            continue;
        }

        let Some(SlotItem::File { path, .. }) = content else {
            state.icons[index] = None;
            continue;
        };

        match crate::icons::cached(&path, show_target, size) {
            Some(entry) => state.icons[index] = icon_from(entry, size, enchanted),
            None => {
                let app = state.app.clone();
                std::thread::spawn(move || {
                    let decoded = crate::icons::decoded(&path, show_target, size);
                    let app_for_install = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        install_icon(&app_for_install, &key, decoded, size, enchanted);
                    });
                });
            }
        }
    }
    state.anim_slots = animated;
    sync_anim_timer(state);
}

fn enchant_key(list: &[crate::slots::Enchantment]) -> String {
    let mut key = String::new();
    for entry in list {
        key.push_str(&entry.id);
        key.push(':');
        key.push_str(&entry.level.to_string());
        key.push(';');
    }
    key
}

/// 有动态物品时按 20fps 重绘，静止物品不启动定时器。
pub(super) fn sync_anim_timer(state: &mut State) {
    let wanted = state.visible && state.creative.is_none() && !state.anim_slots.is_empty();
    if wanted == state.item_anim {
        return;
    }
    state.item_anim = wanted;
    // SAFETY: 只设置/停止自身窗口定时器
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, super::TIMER_ITEM, 50, 0);
        } else {
            w::KillTimer(state.hwnd, super::TIMER_ITEM);
        }
    }
}

pub(super) fn icon_from(
    entry: Option<std::sync::Arc<crate::icons::Decoded>>,
    size: u32,
    enchanted: bool,
) -> Option<SlotIcon> {
    let sprite = match entry {
        Some(decoded) => Rc::new(sprite::from_rgba(
            decoded.size,
            decoded.size,
            &decoded.pixels,
        )),
        None => {
            let raw = sprite::load("item/barrier.png")?;
            Rc::new(raw.resized(size, size, false))
        }
    };
    let sprite = if enchanted {
        crate::hud::items::file_glint(&sprite).unwrap_or(sprite)
    } else {
        sprite
    };
    Some(SlotIcon {
        sprite,
        count: 1,
        damage: None,
    })
}

pub(super) fn install_icon(
    app: &AppHandle,
    key: &str,
    decoded: Option<std::sync::Arc<crate::icons::Decoded>>,
    size: u32,
    enchanted: bool,
) {
    let _ = app;
    with_state(|state| {
        for index in 0..state.icon_keys.len() {
            // 数据换了 key 就对不上；拖动源由拖出守卫负责
            if state.icon_keys[index] != key || state.drag_source == Some(index) {
                continue;
            }
            state.icons[index] = icon_from(decoded.clone(), size, enchanted);
        }
        render(state);
    });
}
