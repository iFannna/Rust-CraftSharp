use super::carried::update_carried;
use super::present::present;
use super::tooltip::refresh_tooltip;
use super::window::{close_inner, with_window};
use super::*;

pub(super) fn process_input(window: &mut CreativeWindow, input: Input) {
    let is_move = matches!(input, Input::Move { .. });
    if let Input::Move { x, y } = &input {
        window.screen.set_cursor((*x, *y));
    }
    window.screen.set_now(w::ticks());
    let update = window.screen.handle(input, &window.layout);
    if let Some(clipboard) = update.clipboard {
        handle_clipboard(window, clipboard);
    }
    if update.redraw {
        window.dirty = true;
    }
    if update.close {
        close_inner(window);
        return;
    }
    // 鼠标移动只登记脏标记，由帧线程统一重绘；点击/按键等立即反馈。
    if window.dirty && !is_move {
        present(window, Damage::full());
        window.dirty = false;
    }
    let slots = window.screen.take_damage_slots();
    if !slots.is_empty() {
        let mut damage = Damage::default();
        for slot in slots {
            if let Some(rect) = draw::slot_rect(&window.layout, &window.screen, slot) {
                damage.add(region_of(rect));
            }
        }
        present(window, damage);
    }
    // 手持物品期间捕获鼠标：这样窗口外的点击也能收到，松开即视为丢弃。
    let carrying = window.shown && window.screen.menu.carried.is_some();
    if carrying != window.carried_capture {
        window.carried_capture = carrying;
        // SAFETY: 只设置/释放本窗口的鼠标捕获。
        unsafe {
            if carrying {
                w::SetCapture(window.hwnd);
            } else {
                w::ReleaseCapture();
            }
        }
    }
    update_carried(window);
    refresh_tooltip(window);
}

/// 绘制并定位跟随光标的手持物分层窗口；内容不变时只移动窗口。
pub(super) fn handle_clipboard(window: &mut CreativeWindow, action: screen::ClipboardAction) {
    match action {
        screen::ClipboardAction::Copy => {
            let text = window.screen.search.selected_text();
            if !text.is_empty() {
                set_clipboard(&text);
            }
        }
        screen::ClipboardAction::Cut => {
            let text = window.screen.search.selected_text();
            if !text.is_empty() {
                set_clipboard(&text);
                window.screen.search.delete_selected();
                window.screen.refresh_search();
            }
        }
        screen::ClipboardAction::Paste => {
            if let Some(text) = get_clipboard() {
                let filtered: String = text.chars().filter(|ch| !ch.is_control()).collect();
                if !filtered.is_empty() {
                    let update = window.screen.handle(Input::Text(filtered), &window.layout);
                    if update.redraw {
                        present(window, Damage::full());
                    }
                }
            }
        }
    }
}

pub(super) fn get_clipboard() -> Option<String> {
    // SAFETY: 剪贴板读写均在本线程完成，句柄只在本函数内使用。
    unsafe {
        if OpenClipboard(0) == 0 {
            return None;
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            CloseClipboard();
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle == 0 {
            CloseClipboard();
            return None;
        }
        let pointer = GlobalLock(handle) as *const u16;
        if pointer.is_null() {
            CloseClipboard();
            return None;
        }
        let mut len = 0;
        while *pointer.add(len) != 0 && len < 1_000_000 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(pointer, len);
        let text = String::from_utf16_lossy(slice);
        GlobalUnlock(handle);
        CloseClipboard();
        Some(text)
    }
}

pub(super) fn set_clipboard(text: &str) {
    let encoded: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: 固定的 Win32 剪贴板流程。
    unsafe {
        if OpenClipboard(0) == 0 {
            return;
        }
        EmptyClipboard();
        let bytes = encoded.len() * 2;
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle == 0 {
            CloseClipboard();
            return;
        }
        let pointer = GlobalLock(handle) as *mut u16;
        if pointer.is_null() {
            GlobalFree(handle);
            CloseClipboard();
            return;
        }
        ptr::copy_nonoverlapping(encoded.as_ptr(), pointer, encoded.len());
        GlobalUnlock(handle);
        SetClipboardData(CF_UNICODETEXT, handle);
        CloseClipboard();
    }
}

pub(super) fn client_point_at(_hwnd: w::Hwnd, lparam: isize) -> (f32, f32) {
    // WM_MOUSE* 的 lParam 已经是客户区坐标，不能再做屏幕到客户区的换算。
    let x = (lparam & 0xffff) as u16 as i16 as f32;
    let y = ((lparam >> 16) & 0xffff) as u16 as i16 as f32;
    (x, y)
}

pub(super) unsafe fn ime_string(context: isize, flags: u32) -> String {
    let mut buffer = vec![0u16; 4096];
    // SAFETY: 缓冲区大小与类型符合 IMM32 约定。
    let length = ImmGetCompositionStringW(
        context,
        flags,
        buffer.as_mut_ptr() as *mut c_void,
        (buffer.len() * 2) as u32,
    );
    if length <= 0 {
        return String::new();
    }
    let units = length as usize / 2;
    String::from_utf16_lossy(&buffer[..units.min(buffer.len())])
}

pub(super) fn handle_ime(hwnd: w::Hwnd, lparam: isize) {
    // SAFETY: 仅读取当前窗口的 IME 组合串。
    let context = unsafe { ImmGetContext(hwnd) };
    if context == 0 {
        return;
    }
    if lparam as u32 & GCS_RESULTSTR != 0 {
        let text = unsafe { ime_string(context, GCS_RESULTSTR) };
        if !text.is_empty() {
            with_window(|window| {
                process_input(window, Input::Preedit(None));
                process_input(window, Input::Text(text));
            });
        }
    }
    if lparam as u32 & GCS_COMPSTR != 0 {
        let text = unsafe { ime_string(context, GCS_COMPSTR) };
        with_window(|window| process_input(window, Input::Preedit(Some(text))));
    }
    // SAFETY: 与 ImmGetContext 成对释放。
    unsafe {
        ImmReleaseContext(hwnd, context);
    }
}
