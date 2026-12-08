use super::*;
use crate::hud::items;
use crate::slots::{self, SlotItem};

pub(super) fn refresh_icons(state: &mut State) {
    refresh_icons_for(state, None);
}

/// `only` 为 Some 时只刷新这些格子的图标。
pub(super) fn refresh_icons_for(state: &mut State, only: Option<&[usize]>) {
    let scale = state.host.gui_scale();
    state.icon_scale = scale;
    let size = (layout::SLOT * scale).round().max(1.0) as u32;
    let show_target = state
        .config
        .as_ref()
        .map(|config| config.show_target_icon)
        .unwrap_or(false);
    let scope = slots::Scope::hotbar();
    let targets: Vec<(usize, Option<SlotItem>)> = match only {
        Some(indices) => indices
            .iter()
            .copied()
            .filter(|index| *index < 11)
            .map(|index| (index, slots::get(&scope, &layout::slot_id(index as i32))))
            .collect(),
        None => (0..11)
            .map(|index| (index, slots::get(&scope, &layout::slot_id(index as i32))))
            .collect(),
    };
    let app = state.app.clone();
    let mut changed = false;
    let mut animated = match only {
        Some(_) => std::mem::take(&mut state.anim_slots),
        None => Vec::new(),
    };

    for (index, content) in targets {
        if only.is_some() {
            animated.retain(|value| *value != index);
        }
        // 正在拖出的源格固定为空，后台解码完成也不装回去
        if index as i32 == state.drag_source {
            continue;
        }
        let item = content.as_ref().and_then(items::stack);
        let look = match &content {
            Some(SlotItem::Item { components, .. }) => items::tint_look(components.as_ref()),
            _ => 0,
        };
        let enchanted = content
            .as_ref()
            .map_or(false, |entry| !entry.enchantments().is_empty());
        let animated_item = item.map(|(def, _)| items::animated(def)).unwrap_or(false) || enchanted;
        if animated_item {
            animated.push(index);
        }
        let key = match &content {
            Some(SlotItem::File { path, .. }) => {
                format!(
                    "{size}|{show_target}|{}|{path}|{}",
                    file_stamp(path),
                    enchant_key(content.as_ref().unwrap().enchantments())
                )
            }
            Some(SlotItem::Item { .. }) => match item {
                Some((def, count)) => format!(
                    "item|{size}|{def}|{count}|{look}|{}",
                    enchant_key(content.as_ref().unwrap().enchantments())
                ),
                None => String::new(),
            },
            None => String::new(),
        };
        // 动态物品每次都要重新合成光效
        if !animated_item && !key.is_empty() && state.icon_keys[index] == key {
            continue;
        }
        state.icon_keys[index] = key.clone();
        state.missing[index] = false;

        if let Some((def, count)) = item {
            state.icons[index] =
                items::icon_enchanted_look(def, scale.max(1.0) as u32, enchanted, look)
                    .map(|sprite| SlotIcon { sprite, count });
            changed = true;
            continue;
        }

        let Some(SlotItem::File { path, .. }) = content else {
            state.icons[index] = None;
            changed = true;
            continue;
        };

        // 命中缓存直接装，未命中交给后台线程，旧图标先留着避免闪空
        match crate::icons::cached(&path, show_target, size) {
            Some(entry) => changed |= install_icon_value(state, &key, entry, size, enchanted),
            None => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let decoded = crate::icons::decoded(&path, show_target, size);
                    let _ = app
                        .run_on_main_thread(move || install_icon(&key, decoded, size, enchanted));
                });
            }
        }
    }

    state.anim_slots = animated;
    state.host.timer(
        TIMER_SLOT,
        50,
        state.visible && !state.anim_slots.is_empty(),
    );
    if changed {
        render(state);
    }
}

/// 后台解码完成：按 key 找到所有对应格子装上，已经换了配置的格子直接忽略。
pub fn install_icon(
    key: &str,
    entry: Option<Arc<crate::icons::Decoded>>,
    size: u32,
    enchanted: bool,
) {
    with_state(|state| {
        if install_icon_value(state, key, entry, size, enchanted) {
            render(state);
        }
    });
}

pub(super) fn install_icon_value(
    state: &mut State,
    key: &str,
    entry: Option<Arc<crate::icons::Decoded>>,
    size: u32,
    enchanted: bool,
) -> bool {
    let mut changed = false;
    for index in 0..state.icon_keys.len() {
        if state.icon_keys[index] != key {
            continue;
        }
        if index as i32 == state.drag_source {
            continue;
        }
        changed = true;
        match &entry {
            Some(decoded) => {
                let base = Rc::new(sprite::from_rgba(
                    decoded.size,
                    decoded.size,
                    &decoded.pixels,
                ));
                let sprite = if enchanted {
                    items::file_glint(&base).unwrap_or(base)
                } else {
                    base
                };
                state.icons[index] = Some(SlotIcon { sprite, count: 1 });
                state.missing[index] = false;
            }
            None => {
                state.missing[index] = true;
                state.icons[index] = barrier_icon(size).map(|icon| {
                    let sprite = if enchanted {
                        items::file_glint(&icon.sprite).unwrap_or(icon.sprite)
                    } else {
                        icon.sprite
                    };
                    SlotIcon {
                        sprite,
                        count: icon.count,
                    }
                });
            }
        }
    }
    changed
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

pub(super) fn file_stamp(path: &str) -> u128 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

pub(super) fn barrier_icon(size: u32) -> Option<SlotIcon> {
    let raw = sprite::load("item/barrier.png")?;
    Some(SlotIcon {
        sprite: Rc::new(raw.resized(size, size, false)),
        count: 1,
    })
}

/// 交换两个格子的图标缓存，落点立即生效，配置回传时不再重载。
pub fn swap_icons(state: &mut State, from: i32, to: i32) {
    let (from, to) = (from as usize, to as usize);
    if from == to || from >= state.icons.len() || to >= state.icons.len() {
        return;
    }
    state.icons.swap(from, to);
    state.icon_keys.swap(from, to);
    state.missing.swap(from, to);
}
