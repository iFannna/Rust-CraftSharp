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
    let scope = state.config.scope();
    let size = icon_size(state);
    let show_target = false;
    let count = state.layout.slots.len();
    // 数据变化可能早于第一次配置推送，图标缓存按当前布局补齐
    if state.icons.len() != count {
        state.icons.resize(count, None);
    }
    if state.icon_keys.len() != count {
        state.icon_keys.resize(count, String::new());
    }

    for (index, slot) in state.layout.slots.iter().enumerate() {
        if state.drag_source == Some(index) {
            state.icons[index] = None;
            state.icon_keys[index].clear();
            continue;
        }
        let item = slots::get(&scope, &slot.id);
        let key = match &item {
            Some(item) => format!(
                "{size}|{show_target}|{}|{}",
                file_stamp(&item.path),
                item.path
            ),
            None => String::new(),
        };
        if state.icon_keys[index] == key {
            continue;
        }
        state.icon_keys[index] = key.clone();
        let Some(item) = item else {
            state.icons[index] = None;
            continue;
        };

        match crate::icons::cached(&item.path, show_target, size) {
            Some(entry) => state.icons[index] = icon_from(entry, size),
            None => {
                let app = state.app.clone();
                let path = item.path.clone();
                std::thread::spawn(move || {
                    let decoded = crate::icons::decoded(&path, show_target, size);
                    let app_for_install = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        install_icon(&app_for_install, &key, decoded, size);
                    });
                });
            }
        }
    }
}

pub(super) fn icon_from(
    entry: Option<std::sync::Arc<crate::icons::Decoded>>,
    size: u32,
) -> Option<SlotIcon> {
    match entry {
        Some(decoded) => Some(SlotIcon {
            sprite: Rc::new(sprite::from_rgba(
                decoded.size,
                decoded.size,
                &decoded.pixels,
            )),
        }),
        None => barrier_icon(size),
    }
}

pub(super) fn barrier_icon(size: u32) -> Option<SlotIcon> {
    let raw = sprite::load("item/barrier.png")?;
    Some(SlotIcon {
        sprite: Rc::new(raw.resized(size, size, false)),
    })
}

pub(super) fn install_icon(
    app: &AppHandle,
    key: &str,
    decoded: Option<std::sync::Arc<crate::icons::Decoded>>,
    size: u32,
) {
    let _ = app;
    with_state(|state| {
        for index in 0..state.icon_keys.len() {
            // 数据换了 key 就对不上；拖动源由拖出守卫负责
            if state.icon_keys[index] != key || state.drag_source == Some(index) {
                continue;
            }
            state.icons[index] = icon_from(decoded.clone(), size);
        }
        render(state);
    });
}
