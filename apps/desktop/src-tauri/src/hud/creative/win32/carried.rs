use super::*;

pub(super) fn update_carried(window: &mut CreativeWindow) {
    let Some(carried) = window.screen.menu.carried_item() else {
        hide_carried(window);
        return;
    };
    let Some(count) = window.screen.carried_count() else {
        hide_carried(window);
        return;
    };
    let unit = window.layout.unit();
    let stack = &data::get().stacks[carried.def as usize];
    let glint = if stack.glint {
        crate::hud::item::icons::glint_frame()
    } else {
        0
    };
    // 指南针图标会按光标方向取帧，把光标方向量化后放进缓存键。
    let angle = (window.screen.cursor.1 - 48.0).atan2(window.screen.cursor.0 - 48.0);
    let key = (carried.def, count, glint, unit as u32, (angle * 8.0) as i32);
    let content_changed = window.carried.key != key || window.carried.frame.is_none();
    if content_changed {
        match super::draw::carried_frame(&window.screen, unit) {
            Some(frame) => {
                window.carried.size = (frame.width, frame.height);
                window.carried.frame = Some(frame);
                window.carried.dib = None;
                window.carried.key = key;
            }
            None => {
                hide_carried(window);
                return;
            }
        }
    }
    let (width, height) = window.carried.size;
    if width == 0 || height == 0 {
        return;
    }
    if window.carried.dib.is_none() {
        window.carried.dib = Dib::new(width, height);
    }
    if content_changed {
        if let (Some(frame), Some(dib)) = (&window.carried.frame, &window.carried.dib) {
            // SAFETY: 尺寸一致。
            unsafe {
                ptr::copy_nonoverlapping(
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
    let moved = window.carried.origin != Some((x, y));
    if content_changed {
        if let Some(dib) = &window.carried.dib {
            w::update_layered(window.carried.hwnd, dib, x, y);
        }
        window.carried.origin = Some((x, y));
    } else if moved {
        // SAFETY: 只移动本窗口。
        unsafe {
            w::SetWindowPos(
                window.carried.hwnd,
                w::HWND_TOPMOST,
                x,
                y,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        window.carried.origin = Some((x, y));
    }
    if !window.carried.shown {
        // SAFETY: 只显示并提到置顶层，保证图标在创造窗口之上。
        unsafe {
            w::ShowWindow(window.carried.hwnd, w::SW_SHOWNOACTIVATE);
            w::SetWindowPos(
                window.carried.hwnd,
                w::HWND_TOPMOST,
                0,
                0,
                0,
                0,
                w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        window.carried.shown = true;
    }
}

pub(super) fn hide_carried(window: &mut CreativeWindow) {
    if window.carried.shown {
        window.carried.shown = false;
        window.carried.origin = None;
        // SAFETY: 只隐藏手持物窗口。
        unsafe {
            w::ShowWindow(window.carried.hwnd, w::SW_HIDE);
        }
    }
}
