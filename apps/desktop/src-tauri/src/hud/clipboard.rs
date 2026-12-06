//! 搜索框的剪贴板读写。

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::ptr;

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> isize;
        fn SetClipboardData(format: u32, data: isize) -> isize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
        fn GlobalLock(handle: isize) -> *mut c_void;
        fn GlobalUnlock(handle: isize) -> i32;
        fn GlobalFree(handle: isize) -> isize;
    }

    pub fn get() -> Option<String> {
        // SAFETY: 剪贴板读写都在本线程完成，句柄只在本函数内使用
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
            let pointer = GlobalLock(handle) as *mut u16;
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

    pub fn set(text: &str) {
        let encoded: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: 固定的 Win32 剪贴板流程
        unsafe {
            if OpenClipboard(0) == 0 {
                return;
            }
            EmptyClipboard();
            let handle = GlobalAlloc(GMEM_MOVEABLE, encoded.len() * 2);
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
}

#[cfg(windows)]
pub use win32::{get, set};

#[cfg(not(windows))]
pub fn get() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn set(_text: &str) {}
