//! 创造样式的 3D 手持与悬停提示。

use super::super::*;
use super::{pending_icons, slot_id};
use crate::hud::item::menu::Slot;
use crate::hud::inventory::tooltip_lines;
use crate::slots::SlotItem;

/// 主手：仅共享数据模式跟随 HUD 选中格；文件用图标、物品用原版模型。
pub(super) fn main_hand(state: &State) -> Option<crate::hud::item::Held> {
    if !state.config.shared_data {
        return None;
    }
    let selected = crate::hud::selection::get();
    if !(0..9).contains(&selected) {
        return None;
    }
    let Some(view) = state.creative.as_ref() else {
        return None;
    };
    let slot = Slot::Hotbar(selected as u8);
    if let Some(stack) = view.screen.menu.inventory.stack(slot) {
        return Some(crate::hud::item::Held::Item(stack.def));
    }
    let id = format!("hotbar_{selected}");
    let index = layout::slot_index(&state.layout, &id)?;
    let icon = state.icons.get(index).and_then(Option::as_ref)?;
    Some(crate::hud::item::Held::File(icon.sprite.clone()))
}

/// 副手：物品取原版模型，文件取图标；不在文件布局里的标签页按需缓存图标。
pub(super) fn off_hand(state: &mut State) -> Option<crate::hud::item::Held> {
    if let Some(stack) = state
        .creative
        .as_ref()?
        .screen
        .menu
        .inventory
        .stack(Slot::Offhand)
    {
        return Some(crate::hud::item::Held::Item(stack.def));
    }
    let path = state
        .creative
        .as_ref()?
        .screen
        .menu
        .file(Slot::Offhand)
        .map(|file| file.path.clone())?;
    if let Some(index) = layout::slot_index(&state.layout, "offhand") {
        if let Some(icon) = state.icons.get(index).and_then(Option::as_ref) {
            return Some(crate::hud::item::Held::File(icon.sprite.clone()));
        }
    }
    let unit = state.unit.max(1.0);
    let key = format!("{}|{path}", unit.round() as u32);
    if let Some(view) = state.creative.as_ref() {
        if let Some((cached, sprite)) = &view.offhand_icon {
            if *cached == key {
                return Some(crate::hud::item::Held::File(sprite.clone()));
            }
        }
    }
    let size = (16.0 * unit).round().max(1.0) as u32;
    let sprite = crate::icons::cached(&path, false, size)
        .flatten()
        .map(|decoded| {
            std::rc::Rc::new(sprite::from_rgba(
                decoded.size,
                decoded.size,
                &decoded.pixels,
            ))
        });
    if let (Some(view), Some(sprite)) = (state.creative.as_mut(), sprite.clone()) {
        view.offhand_icon = Some((key.clone(), sprite));
    }
    if sprite.is_none() {
        spawn_offhand(&state.app, key, path, size);
    }
    sprite.map(crate::hud::item::Held::File)
}

fn spawn_offhand(app: &AppHandle, key: String, path: String, size: u32) {
    let pending_key = format!("offhand|{key}");
    {
        let Ok(mut pending) = pending_icons().lock() else {
            return;
        };
        if !pending.insert(pending_key.clone()) {
            return;
        }
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let decoded = crate::icons::decoded(&path, false, size);
        let _ = app.run_on_main_thread(move || {
            if let Ok(mut pending) = pending_icons().lock() {
                pending.remove(&pending_key);
            }
            let sprite = decoded.map(|decoded| {
                std::rc::Rc::new(sprite::from_rgba(
                    decoded.size,
                    decoded.size,
                    &decoded.pixels,
                ))
            });
            super::super::with_state(|state| {
                if let Some(view) = state.creative.as_mut() {
                    if let Some(sprite) = sprite {
                        view.offhand_icon = Some((key, sprite));
                    }
                    view.dirty = true;
                }
                surface::render(state);
            });
        });
    });
}

/// 提示内容：文件格用文件提示，物品与标签页用创造提示。
pub(super) fn refresh_tooltip(state: &mut State) {
    let Some(view) = state.creative.as_ref() else {
        return;
    };
    let cursor = w::cursor_pos();
    let work = w::work_area(state.hwnd);
    let work = tooltip::RectF {
        left: work.left as f32,
        top: work.top as f32,
        right: work.right as f32,
        bottom: work.bottom as f32,
    };
    let point = (cursor.x as f32, cursor.y as f32);
    let scope = state.config.scope();
    let hover = view.screen.hover;
    if view.screen.menu.carried.is_some() {
        crate::hud::tooltip::hide();
        return;
    }
    if let Some(slot) = hover {
        if let Some(id) = slot_id(slot) {
            if let Some(item @ SlotItem::File { .. }) = slots::get(&scope, &id) {
                let lines = tooltip_lines(&state.config, &item);
                crate::hud::tooltip::show_cursor(&lines, state.unit, point, &work);
                return;
            }
        }
    }
    match view.screen.tooltip() {
        Some(lines) => crate::hud::tooltip::show_runs(&lines, state.unit, point, &work),
        None => crate::hud::tooltip::hide(),
    }
}
