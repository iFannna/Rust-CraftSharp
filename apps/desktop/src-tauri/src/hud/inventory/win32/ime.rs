//! 输入法组合串读取，创造搜索框与铁砧名称框共用。

use std::ffi::c_void;

use super::w;

const GCS_COMPSTR: u32 = 0x0008;
const GCS_RESULTSTR: u32 = 0x0800;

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
