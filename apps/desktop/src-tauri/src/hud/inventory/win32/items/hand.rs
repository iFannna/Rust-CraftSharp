use super::*;

pub(crate) fn sync_carried(state: &mut State) {
    let content = state.items.menu.carried.clone();
    let cursor = w::to_client(state.hwnd, w::cursor_pos());
    show_carried_content(state, content, (cursor.x as f32, cursor.y as f32));
    // 手持物品期间保持鼠标捕获，点击窗口外也能结算为丢弃
    let hwnd = state.hwnd;
    let wanted = state.items.menu.carried.is_some();
    if wanted != state.item_capture {
        state.item_capture = wanted;
        // SAFETY: 只捕获/释放本窗口的鼠标
        unsafe {
            if wanted {
                w::SetCapture(hwnd);
            } else {
                w::ReleaseCapture();
            }
        }
    }
}

/// 手持内容浮层：物品与文件共用同一个分层窗口和锚点（图标中心跟随光标）
pub(crate) fn show_carried_content(
    state: &mut State,
    content: Option<Content>,
    cursor: (f32, f32),
) {
    if content.is_some() {
        hide_tooltip(state);
    }
    if !matches!(content, Some(Content::File(_))) {
        state.file_carry_icon = None;
    }
    if let Some(Content::File(file)) = &content {
        if state.file_carry_icon.is_none() {
            state.file_carry_icon = file_sprite(state, &file.path);
        }
    }
    update_carried(state, content.as_ref(), cursor);
    ensure_carry_timer(state, state.visible && content.is_some());
}

fn ensure_carry_timer(state: &mut State, wanted: bool) {
    if wanted == state.carry_timer {
        return;
    }
    state.carry_timer = wanted;
    // SAFETY: 只设置/停止自身窗口定时器
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, TIMER_CARRY, 16, 0);
        } else {
            w::KillTimer(state.hwnd, TIMER_CARRY);
        }
    }
}

fn carried_frame(state: &State, content: &Content, cursor: (f32, f32), unit: f32) -> Option<Frame> {
    match content {
        Content::Item(stack) => {
            creative::carried_frame_for(stack.clone(), (cursor.0.max(1.0), cursor.1.max(1.0)), unit)
        }
        Content::File(file) => {
            let size = (18.0 * unit).round().max(1.0) as u32;
            let icon = state.file_carry_icon.clone()?;
            let icon = if file.enchantments.is_empty() {
                icon
            } else {
                crate::hud::items::file_glint(&icon).unwrap_or(icon)
            };
            let mut frame = Frame::new(size, size);
            frame.draw(icon.as_ref(), 0.0, 0.0, 16.0 * unit, 16.0 * unit);
            Some(frame)
        }
    }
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

fn file_sprite(state: &State, path: &str) -> Option<Rc<sprite::Sprite>> {
    crate::icons::cached(path, false, icon_size(state))
        .flatten()
        .map(|decoded| {
            Rc::new(sprite::from_rgba(
                decoded.size,
                decoded.size,
                &decoded.pixels,
            ))
        })
}

fn update_carried(state: &mut State, content: Option<&Content>, cursor: (f32, f32)) {
    if state.carried.hwnd == 0 {
        return;
    }
    let Some(content) = content else {
        hide_carried(state);
        return;
    };
    let unit = state.unit.max(1.0);
    let key = match content {
        Content::Item(stack) => CarryKey::Item(
            stack.def,
            stack.count,
            unit.round() as u32,
            enchant_key(&stack.enchantments),
            item::glint_frame(),
            crate::hud::items::tint_look(stack.components.as_deref()),
        ),
        Content::File(file) => CarryKey::File(
            unit.round() as u32,
            file.path.clone(),
            if file.enchantments.is_empty() {
                0
            } else {
                item::glint_frame()
            },
        ),
    };
    let mut content_changed = false;
    if state.carried.frame.is_none() || state.carried.key.as_ref() != Some(&key) {
        let Some(frame) = carried_frame(state, content, cursor, unit) else {
            hide_carried(state);
            return;
        };
        state.carried.size = (frame.width, frame.height);
        state.carried.frame = Some(frame);
        state.carried.dib = None;
        state.carried.key = Some(key);
        content_changed = true;
    }
    let (width, height) = state.carried.size;
    if width == 0 || height == 0 {
        return;
    }
    if state.carried.dib.is_none() {
        state.carried.dib = Dib::new(width, height);
    }
    if content_changed {
        if let (Some(frame), Some(dib)) = (&state.carried.frame, &state.carried.dib) {
            // SAFETY: 尺寸一致
            unsafe {
                std::ptr::copy_nonoverlapping(
                    frame.pixels.as_ptr(),
                    dib.bits,
                    (width * height) as usize,
                );
            }
        }
    }
    let cursor = w::cursor_pos();
    let x = cursor.x - (8.0 * unit).round() as i32;
    let y = cursor.y - (8.0 * unit).round() as i32;
    let moved = state.carried.origin != Some((x, y));
    if content_changed {
        if let Some(dib) = &state.carried.dib {
            w::update_layered(state.carried.hwnd, dib, x, y);
        }
        state.carried.origin = Some((x, y));
    } else if moved {
        // SAFETY: 只移动本窗口
        unsafe {
            w::SetWindowPos(
                state.carried.hwnd,
                w::HWND_TOPMOST,
                x,
                y,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        state.carried.origin = Some((x, y));
    }
    if !state.carried.shown {
        // SAFETY: 只显示本窗口并置顶
        unsafe {
            w::ShowWindow(state.carried.hwnd, w::SW_SHOWNOACTIVATE);
            w::SetWindowPos(
                state.carried.hwnd,
                w::HWND_TOPMOST,
                0,
                0,
                0,
                0,
                w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        state.carried.shown = true;
    }
}

pub(crate) fn hide_carried(state: &mut State) {
    if state.carried.hwnd != 0 && state.carried.shown {
        state.carried.shown = false;
        state.carried.origin = None;
        state.carried.key = None;
        // SAFETY: 只隐藏本窗口
        unsafe {
            w::ShowWindow(state.carried.hwnd, w::SW_HIDE);
        }
    }
}
