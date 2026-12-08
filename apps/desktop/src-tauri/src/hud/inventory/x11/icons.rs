use super::lifecycle::with_state;
use super::surface::render;
use super::*;

pub(super) fn icon_size(state: &State) -> u32 {
    state.layout.slot_size.round().clamp(ICON_MIN, ICON_MAX) as u32
}

/// 拖动中的源格固定留空，系统拖放期间也不被刷新命中。
pub(super) fn drag_source(state: &State, index: usize) -> bool {
    state.drag_source == Some(index) || state.drag.as_ref().map(|drag| drag.source) == Some(index)
}

pub(super) fn file_stamp(path: &str) -> u128 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

pub(super) fn icon_from(entry: Option<Arc<crate::icons::Decoded>>, size: u32) -> Option<SlotIcon> {
    match entry {
        Some(decoded) => Some(SlotIcon {
            sprite: Rc::new(sprite::from_rgba(
                decoded.size,
                decoded.size,
                &decoded.pixels,
            )),
            count: 1,
            damage: None,
        }),
        None => barrier_icon(size),
    }
}

pub(super) fn barrier_icon(size: u32) -> Option<SlotIcon> {
    let raw = sprite::load("item/barrier.png")?;
    Some(SlotIcon {
        sprite: Rc::new(raw.resized(size, size, false)),
        count: 1,
        damage: None,
    })
}

pub(super) fn install_icon(
    app: &AppHandle,
    key: &str,
    decoded: Option<Arc<crate::icons::Decoded>>,
    size: u32,
) {
    let _ = app;
    with_state(|state| {
        for index in 0..state.icon_keys.len() {
            if state.icon_keys[index] != key || drag_source(state, index) {
                continue;
            }
            state.icons[index] = icon_from(decoded.clone(), size);
        }
        render(state);
    });
}

pub(super) fn refresh_icons(state: &mut State) {
    let scope = state.config.scope();
    let size = icon_size(state);
    let count = state.layout.slots.len();
    if state.icons.len() != count {
        state.icons.resize(count, None);
    }
    if state.icon_keys.len() != count {
        state.icon_keys.resize(count, String::new());
    }
    for (index, slot) in state.layout.slots.iter().enumerate() {
        if drag_source(state, index) {
            state.icons[index] = None;
            state.icon_keys[index].clear();
            continue;
        }
        let item = slots::get(&scope, &slot.id);
        let path = item.as_ref().and_then(SlotItem::path).map(str::to_string);
        let key = match &path {
            Some(path) => format!("{size}|{}", file_stamp(path)),
            None => String::new(),
        };
        if state.icon_keys[index] == key {
            continue;
        }
        state.icon_keys[index] = key.clone();
        let Some(path) = path else {
            state.icons[index] = None;
            continue;
        };
        match crate::icons::cached(&path, false, size) {
            Some(entry) => state.icons[index] = icon_from(entry, size),
            None => {
                let app = state.app.clone();
                std::thread::spawn(move || {
                    let decoded = crate::icons::decoded(&path, false, size);
                    let app_for_install = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        install_icon(&app_for_install, &key, decoded, size);
                    });
                });
            }
        }
    }
}
