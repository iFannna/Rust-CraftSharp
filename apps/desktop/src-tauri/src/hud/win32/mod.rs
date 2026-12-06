//! 分层窗口所需的 Win32 绑定与 32 位 DIB 封装。

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::ptr;

pub type Hwnd = isize;
pub type Hdc = isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct BlendFunction {
    blend_op: u8,
    blend_flags: u8,
    source_constant_alpha: u8,
    alpha_format: u8,
}

#[repr(C)]
pub struct UpdateLayeredWindowInfo {
    size: u32,
    dst: Hdc,
    dst_point: *const Point,
    size_point: *const Point,
    src: Hdc,
    src_point: *const Point,
    key: u32,
    blend: *const BlendFunction,
    flags: u32,
    dirty: *const Rect,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels: i32,
    y_pels: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
pub struct WndClassW {
    style: u32,
    wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
pub struct MonitorInfo {
    size: u32,
    pub monitor: Rect,
    pub work: Rect,
    flags: u32,
}

#[repr(C)]
pub struct TrackMouseEventData {
    size: u32,
    flags: u32,
    hwnd: Hwnd,
    hover: u32,
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(class: *const WndClassW) -> u16;
    pub fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: isize,
        instance: isize,
        param: *mut c_void,
    ) -> Hwnd;
    pub fn DefWindowProcW(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
    pub fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
    pub fn SetWindowPos(
        hwnd: Hwnd,
        after: isize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    pub fn UpdateLayeredWindow(
        hwnd: Hwnd,
        dst: Hdc,
        dst_point: *const Point,
        size: *const Point,
        src: Hdc,
        src_point: *const Point,
        key: u32,
        blend: *const BlendFunction,
        flags: u32,
    ) -> i32;
    pub fn UpdateLayeredWindowIndirect(hwnd: Hwnd, info: *const UpdateLayeredWindowInfo) -> i32;
    pub fn GetDC(hwnd: Hwnd) -> Hdc;
    pub fn ReleaseDC(hwnd: Hwnd, dc: Hdc) -> i32;
    pub fn GetCursorPos(point: *mut Point) -> i32;
    pub fn ClientToScreen(hwnd: Hwnd, point: *mut Point) -> i32;
    pub fn ScreenToClient(hwnd: Hwnd, point: *mut Point) -> i32;
    pub fn PostMessageW(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> i32;
    pub fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    pub fn MonitorFromWindow(hwnd: Hwnd, flags: u32) -> isize;
    pub fn MonitorFromPoint(point: Point, flags: u32) -> isize;
    pub fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    pub fn SetTimer(hwnd: Hwnd, id: usize, interval: u32, proc: usize) -> usize;
    pub fn KillTimer(hwnd: Hwnd, id: usize) -> i32;
    pub fn SetCapture(hwnd: Hwnd) -> Hwnd;
    pub fn ReleaseCapture() -> i32;
    pub fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    pub fn GetAsyncKeyState(key: i32) -> i16;
    pub fn ValidateRect(hwnd: Hwnd, rect: *const Rect) -> i32;
    pub fn TrackMouseEvent(data: *mut TrackMouseEventData) -> i32;
    pub fn LoadCursorW(instance: isize, name: *const u16) -> isize;
    pub fn GetShellWindow() -> Hwnd;
    pub fn GetWindowLongW(hwnd: Hwnd, index: i32) -> i32;
    pub fn SetWindowLongW(hwnd: Hwnd, index: i32, value: i32) -> i32;
    pub fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    pub fn WindowFromPoint(point: Point) -> Hwnd;
    pub fn SetWinEventHook(
        event_min: u32,
        event_max: u32,
        module: isize,
        proc_: Option<unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32)>,
        process: u32,
        thread: u32,
        flags: u32,
    ) -> isize;
    pub fn SetWindowsHookExW(
        id_hook: i32,
        proc_: Option<unsafe extern "system" fn(i32, usize, isize) -> isize>,
        module: isize,
        thread_id: u32,
    ) -> isize;
    pub fn CallNextHookEx(hook: isize, code: i32, wparam: usize, lparam: isize) -> isize;
    pub fn GetForegroundWindow() -> Hwnd;
    pub fn GetWindowThreadProcessId(hwnd: Hwnd, process: *mut u32) -> u32;
    pub fn AttachThreadInput(attach: u32, to: u32, enabled: i32) -> i32;
    pub fn SetFocus(hwnd: Hwnd) -> Hwnd;
    pub fn SwitchToThisWindow(hwnd: Hwnd, alt_tab: i32);
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: Hdc) -> Hdc;
    fn DeleteDC(dc: Hdc) -> i32;
    fn CreateDIBSection(
        dc: Hdc,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: isize,
        offset: u32,
    ) -> isize;
    fn SelectObject(dc: Hdc, object: isize) -> isize;
    fn DeleteObject(object: isize) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> isize;
    pub fn GetTickCount64() -> u64;
    pub fn GetCurrentThreadId() -> u32;
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
}

pub fn performance_millis() -> Option<u64> {
    let mut frequency = 0i64;
    let mut count = 0i64;
    // SAFETY: 只查询性能计数器。
    unsafe {
        if QueryPerformanceFrequency(&mut frequency) == 0 || frequency <= 0 {
            return None;
        }
        if QueryPerformanceCounter(&mut count) == 0 {
            return None;
        }
    }
    Some((count as f64 * 1000.0 / frequency as f64) as u64)
}

pub fn local_date() -> Option<(i32, u32, u32)> {
    local_system_time().map(|(year, month, day, _, _, _)| (year as i32, month as u32, day as u32))
}

/// 本地时间（时、分、秒），供时钟按本地世界时间取帧。
pub fn local_time() -> Option<(u32, u32, u32)> {
    local_system_time()
        .map(|(_, _, _, hour, minute, second)| (hour as u32, minute as u32, second as u32))
}

/// 读取一次系统本地时间：年、月、日、时、分、秒。
fn local_system_time() -> Option<(u16, u16, u16, u16, u16, u16)> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut time = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: 只读取本地时间。
    unsafe { GetLocalTime(&mut time) };
    (time.year > 0).then_some((
        time.year,
        time.month,
        time.day,
        time.hour,
        time.minute,
        time.second,
    ))
}

#[link(name = "winmm")]
extern "system" {
    pub fn timeBeginPeriod(period: u32) -> u32;
    pub fn timeEndPeriod(period: u32) -> u32;
}

pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const SW_SHOWNOACTIVATE: i32 = 4;
pub const SW_HIDE: i32 = 0;
pub const HWND_BOTTOM: isize = 1;
pub const HWND_TOPMOST: isize = -1;
pub const HWND_NOTOPMOST: isize = -2;
pub const GWL_EXSTYLE: i32 = -20;
pub const GWL_HWNDPARENT: i32 = -8;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const WH_KEYBOARD_LL: i32 = 13;
pub const WH_MOUSE_LL: i32 = 14;
pub const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
pub const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
pub const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
pub const ULW_ALPHA: u32 = 2;
pub const ULW_EX_NORESIZE: u32 = 0x0000_0002;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
pub const TME_LEAVE: u32 = 0x0000_0002;

pub const WM_PAINT: u32 = 0x000F;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const WM_APP: u32 = 0x8000;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_NCHITTEST: u32 = 0x0084;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const HTCLIENT: isize = 1;
pub const HTTRANSPARENT: isize = -1;
pub const MA_ACTIVATE: isize = 1;
pub const MA_NOACTIVATE: isize = 3;

mod dib;
mod window;

pub use dib::*;
pub use window::*;
