//! 输入法组合串读取与窗口级输入法关联，创造搜索框与铁砧名称框共用。

use std::ffi::c_void;

use super::*;

const GCS_COMPSTR: u32 = 0x0008;
const GCS_RESULTSTR: u32 = 0x0800;
const IACE_DEFAULT: u32 = 0x0010;

#[link(name = "imm32")]
extern "system" {
    fn ImmGetContext(hwnd: w::Hwnd) -> isize;
    fn ImmReleaseContext(hwnd: w::Hwnd, context: isize) -> i32;
    fn ImmGetCompositionStringW(
        context: isize,
        index: u32,
        buffer: *mut c_void,
        length: u32,
    ) -> i32;
    fn ImmAssociateContext(hwnd: w::Hwnd, context: isize) -> isize;
    fn ImmAssociateContextEx(hwnd: w::Hwnd, context: isize, flags: u32) -> i32;
}

/// 断开输入法：窗口激活时不再切回系统默认的中文输入
pub(super) fn detach(state: &mut State) {
    state.ime_linked = false;
    // SAFETY: 只解除本窗口的输入上下文关联
    unsafe {
        let context = ImmAssociateContext(state.hwnd, 0);
        if context != 0 {
            state.ime_context = context;
        }
    }
}

/// 只有搜索框或名称框获得焦点、且窗口在前台时才接入输入法
pub(super) fn sync(state: &mut State) {
    let wanted = state.visible && text_input(state) && foreground(state.hwnd);
    if wanted == state.ime_linked {
        return;
    }
    if !wanted {
        detach(state);
        return;
    }
    state.ime_linked = true;
    // SAFETY: 只把线程默认输入上下文关联到本窗口
    unsafe {
        if ImmAssociateContextEx(state.hwnd, 0, IACE_DEFAULT) == 0 && state.ime_context != 0 {
            ImmAssociateContext(state.hwnd, state.ime_context);
        }
    }
}

fn text_input(state: &State) -> bool {
    if let Some(view) = state.creative.as_ref() {
        return view.screen.search.focused;
    }
    super::recipe_book::search_focused(state) || super::recipe::focused(state)
}

fn foreground(hwnd: w::Hwnd) -> bool {
    // SAFETY: 只读取当前前台窗口
    unsafe { w::GetForegroundWindow() == hwnd }
}

fn ime_string(context: isize, flags: u32) -> String {
    let mut buffer = vec![0u16; 4096];
    // SAFETY: 缓冲区大小与类型符合 IMM32 约定
    let length = unsafe {
        ImmGetCompositionStringW(
            context,
            flags,
            buffer.as_mut_ptr() as *mut c_void,
            (buffer.len() * 2) as u32,
        )
    };
    if length <= 0 {
        return String::new();
    }
    let units = (length as usize / 2).min(buffer.len());
    String::from_utf16_lossy(&buffer[..units])
}

/// 读取一次输入法组合事件：已上屏文本与当前组合串
pub(super) fn read(hwnd: w::Hwnd, lparam: isize) -> (Option<String>, Option<String>) {
    // SAFETY: 只读取当前窗口的 IME 组合串
    let context = unsafe { ImmGetContext(hwnd) };
    if context == 0 {
        return (None, None);
    }
    let mut result = None;
    let mut preedit = None;
    if lparam as u32 & GCS_RESULTSTR != 0 {
        let text = ime_string(context, GCS_RESULTSTR);
        if !text.is_empty() {
            result = Some(text);
        }
    }
    if lparam as u32 & GCS_COMPSTR != 0 {
        preedit = Some(ime_string(context, GCS_COMPSTR));
    }
    // SAFETY: 与 ImmGetContext 成对释放
    unsafe {
        ImmReleaseContext(hwnd, context);
    }
    (result, preedit)
}
