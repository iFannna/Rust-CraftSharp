use super::*;

pub(super) fn refresh_icons(state: &mut State) {
    let Some(config) = &state.config else { return };
    let scale = state.host.gui_scale();
    state.icon_scale = scale;
    let size = (layout::SLOT * scale).round().max(1.0) as u32;
    let show_target = config.show_target_icon;
    let paths: Vec<Option<String>> = (0..11)
        .map(|index| config.slot(index as i32).and_then(|slot| slot.path.clone()))
        .collect();
    let app = state.app.clone();
    let mut changed = false;

    for (index, path) in paths.into_iter().enumerate() {
        // 正在拖出的源格固定为空，后台解码完成也不装回去
        if index as i32 == state.drag_source {
            continue;
        }
        let key = match &path {
            Some(path) => format!("{size}|{show_target}|{}|{path}", file_stamp(path)),
            None => String::new(),
        };
        if !key.is_empty() && state.icon_keys[index] == key {
            continue;
        }
        state.icon_keys[index] = key.clone();
        state.missing[index] = false;

        let Some(path) = path else {
            state.icons[index] = None;
            changed = true;
            continue;
        };

        // 命中缓存直接装，未命中交给后台线程，旧图标先留着避免闪空
        match crate::icons::cached(&path, show_target, size) {
            Some(entry) => changed |= install_icon_value(state, &key, entry, size),
            None => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let decoded = crate::icons::decoded(&path, show_target, size);
                    let _ = app.run_on_main_thread(move || install_icon(&key, decoded, size));
                });
            }
        }
    }

    if changed {
        render(state);
    }
}

/// 后台解码完成：按 key 找到所有对应格子装上，已经换了配置的格子直接忽略。
pub fn install_icon(key: &str, entry: Option<Arc<crate::icons::Decoded>>, size: u32) {
    with_state(|state| {
        if install_icon_value(state, key, entry, size) {
            render(state);
        }
    });
}

pub(super) fn install_icon_value(
    state: &mut State,
    key: &str,
    entry: Option<Arc<crate::icons::Decoded>>,
    size: u32,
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
                state.icons[index] = Some(SlotIcon {
                    sprite: Rc::new(sprite::from_rgba(
                        decoded.size,
                        decoded.size,
                        &decoded.pixels,
                    )),
                });
                state.missing[index] = false;
            }
            None => {
                state.missing[index] = true;
                state.icons[index] = barrier_icon(size);
            }
        }
    }
    changed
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
