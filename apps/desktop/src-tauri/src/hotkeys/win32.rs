use std::sync::atomic::{AtomicIsize, Ordering};

use tauri::AppHandle;

use super::*;

#[cfg(windows)]
const WM_KEYDOWN: u32 = 0x0100;
#[cfg(windows)]
const WM_KEYUP: u32 = 0x0101;
#[cfg(windows)]
const WM_SYSKEYDOWN: u32 = 0x0104;
#[cfg(windows)]
const WM_SYSKEYUP: u32 = 0x0105;
#[cfg(windows)]
const WH_KEYBOARD_LL: i32 = 13;
/// KBDLLHOOKSTRUCT.flags 的扩展键位，用于区分右侧 Ctrl/Alt
#[cfg(windows)]
pub(crate) const LLKHF_EXTENDED: u32 = 0x01;

#[cfg(windows)]
#[repr(C)]
#[allow(dead_code)]
struct KeyboardHookData {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    extra_info: usize,
}
#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(
        id_hook: i32,
        proc: Option<unsafe extern "system" fn(i32, usize, isize) -> isize>,
        hmod: isize,
        thread_id: u32,
    ) -> isize;
    fn CallNextHookEx(hook: isize, code: i32, wparam: usize, lparam: isize) -> isize;
    fn GetForegroundWindow() -> isize;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcessId() -> u32;
}

#[cfg(windows)]
static HOOK: AtomicIsize = AtomicIsize::new(0);
/// 注册一批热键，下标即热键 id；失败项通过事件和查询命令回传。
#[cfg(windows)]
pub fn register(app: &AppHandle, actions: Vec<String>) {
    let _ = APP.set(app.clone());

    if let Ok(mut pending) = PENDING.lock() {
        *pending = actions;
    }

    // 钩子挂在主线程的消息循环上，WebView 聚焦时也能稳定回调
    if HOOK.load(Ordering::SeqCst) == 0 {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if HOOK.load(Ordering::SeqCst) == 0 {
                unsafe {
                    let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), 0, 0);
                    if hook != 0 {
                        HOOK.store(hook, Ordering::SeqCst);
                    } else {
                        eprintln!(
                            "全局快捷键钩子安装失败 {:?}",
                            std::io::Error::last_os_error()
                        );
                    }
                }
            }
            apply_hotkeys(&handle);
        });
        return;
    }

    apply_hotkeys(app);
}
/// 前台窗口属于本进程时由窗口自己的输入路径处理，钩子让路，避免重复触发
#[cfg(windows)]
fn foreground_is_app() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd == 0 {
        return false;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid != 0 && pid == unsafe { GetCurrentProcessId() }
}

/// 钩子与窗口消息里的修饰键只有通用码，按扫描码和扩展位还原左右
#[cfg(windows)]
pub(crate) fn normalized_key(vk: u32, scan: u32, extended: bool) -> u32 {
    match vk {
        0x10 => {
            if scan & 0xff == 0x36 {
                0xA1
            } else {
                0xA0
            }
        }
        0x11 => {
            if extended {
                0xA3
            } else {
                0xA2
            }
        }
        0x12 => {
            if extended {
                0xA5
            } else {
                0xA4
            }
        }
        _ => vk,
    }
}

/// 从窗口按键消息的 lParam 还原左右明确的虚拟键码
#[cfg(windows)]
pub(crate) fn key_from_message(wparam: usize, lparam: isize) -> u32 {
    let scan = ((lparam >> 16) & 0xff) as u32;
    let extended = (lparam >> 24) & 1 != 0;
    normalized_key(wparam as u32, scan, extended)
}
#[cfg(windows)]
unsafe extern "system" fn keyboard_hook(code: i32, wparam: usize, lparam: isize) -> isize {
    if code >= 0 && !foreground_is_app() && HOOK_ACTIVE.load(Ordering::Relaxed) {
        let data = &*(lparam as *const KeyboardHookData);
        let vk = normalized_key(
            data.vk_code,
            data.scan_code,
            data.flags & LLKHF_EXTENDED != 0,
        );
        match wparam as u32 {
            WM_KEYDOWN | WM_SYSKEYDOWN => on_hook_down(vk),
            WM_KEYUP | WM_SYSKEYUP => on_hook_up(vk),
            _ => {}
        }
    }
    // 钩子只负责触发，不拦截系统与应用的按键
    CallNextHookEx(HOOK.load(Ordering::SeqCst), code, wparam, lparam)
}
#[cfg(windows)]
pub(super) fn backend_ready() -> bool {
    HOOK.load(Ordering::SeqCst) != 0
}
