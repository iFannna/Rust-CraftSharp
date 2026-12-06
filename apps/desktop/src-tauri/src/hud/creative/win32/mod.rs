//! 创造物品栏 Windows 原生窗口：分层窗口、输入/IME、提示框与灰色遮罩。

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use super::data;
use super::draw;
use super::font;
use super::layout::{self, Layout};
use super::menu::Slot;
use super::screen::{self, HotbarModifier, Input, Screen};
use crate::hud::sprite::{Clip, Frame};
use crate::hud::win32 as w;
use crate::hud::win32::Dib;

const WM_FRAME: u32 = w::WM_APP + 1;
const WM_CHAR: u32 = 0x0102;
const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
const WM_IME_COMPOSITION: u32 = 0x010F;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_CLOSE: u32 = 0x0010;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const GCS_COMPSTR: u32 = 0x0008;
const GCS_RESULTSTR: u32 = 0x0800;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_C: i32 = 0x43;
const VK_X: i32 = 0x58;
const VK_H: i32 = 0x48;
const VK_F3: i32 = 0x72;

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

#[link(name = "user32")]
extern "system" {
    fn OpenClipboard(hwnd: w::Hwnd) -> i32;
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

#[link(name = "dwmapi")]
extern "system" {
    fn DwmFlush() -> i32;
}

/// 已有帧消息在队列中；放在窗口状态之外，重入绘制丢失消息时也能立刻复位
static FRAME_PENDING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static WINDOW: RefCell<Option<CreativeWindow>> = const { RefCell::new(None) };
}

struct TooltipWindow {
    hwnd: w::Hwnd,
    frame: Option<Frame>,
    dib: Option<Dib>,
    shown: bool,
    size: (u32, u32),
}

struct OverlayWindow {
    hwnd: w::Hwnd,
    pixels: Vec<u32>,
    dib: Option<Dib>,
    size: (u32, u32),
    shown: bool,
}

struct CreativeWindow {
    app: AppHandle,
    hwnd: w::Hwnd,
    screen: Screen,
    layout: Layout,
    frame: Frame,
    dib: Option<Dib>,
    rect: (i32, i32, u32, u32),
    shown: bool,
    prev_foreground: isize,
    tooltip: TooltipWindow,
    overlay: OverlayWindow,
    tooltip_key: u64,
    /// 跟随光标的手持物分层窗口（可超出创造窗口范围）。
    carried: CarriedWindow,
    /// 手持物品期间是否已捕获鼠标（用于检测窗口外点击并丢弃物品）。
    carried_capture: bool,
    /// 上次刷新提示框时的输入状态；空闲帧直接跳过内容计算。
    tooltip_cache: Option<TooltipCache>,
    /// 状态已变化、等待下一次定时器统一整窗重绘
    dirty: bool,
    /// 上一次呈现时的悬停格、拖拽格与光标位置，用于计算局部重绘区域
    last_hover: Option<Slot>,
    last_drag: Vec<Slot>,
    last_cursor: (f32, f32),
    /// 提示框窗口当前所在的屏幕坐标，位置没变时只移动窗口不重画。
    tooltip_origin: Option<(i32, i32)>,
    /// 3D 动画帧调度线程；只投递消息，停止时置位即可，不阻塞窗口线程
    frame_stop: Arc<AtomicBool>,
}

/// 单帧最多提交的脏区数量；超出后合并为一个大区域
const MAX_REGIONS: usize = 8;

/// 待重绘区域；相交的区域会合并，整窗重绘优先
#[derive(Default)]
struct Damage {
    full: bool,
    regions: Vec<Clip>,
}

impl Damage {
    fn full() -> Damage {
        Damage {
            full: true,
            regions: Vec::new(),
        }
    }

    fn add(&mut self, clip: Clip) {
        if self.full {
            return;
        }
        for region in &mut self.regions {
            if overlaps(*region, clip) {
                *region = union(*region, clip);
                return;
            }
        }
        if self.regions.len() < MAX_REGIONS {
            self.regions.push(clip);
            return;
        }
        let merged = self
            .regions
            .iter()
            .fold(clip, |acc, region| union(acc, *region));
        self.regions.clear();
        self.regions.push(merged);
    }
}

fn overlaps(a: Clip, b: Clip) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

fn union(a: Clip, b: Clip) -> Clip {
    Clip {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// 逻辑矩形转像素裁剪区，向外取整避免边缘漏画
fn region_of(rect: layout::Rect) -> Clip {
    Clip {
        left: rect.x.floor() as i32 - 1,
        top: rect.y.floor() as i32 - 1,
        right: (rect.x + rect.w).ceil() as i32 + 1,
        bottom: (rect.y + rect.h).ceil() as i32 + 1,
    }
}

/// 决定提示框内容的输入；相同则复用已排版的文本
#[derive(Clone, Copy, PartialEq)]
struct TooltipContent {
    revision: u64,
    hover: Option<Slot>,
    hover_tab: Option<usize>,
    carried: bool,
    advanced: bool,
    lang: usize,
}

/// 已排版好的提示框文本；位置每帧单独计算，不触发重排版
struct TooltipCache {
    content: TooltipContent,
    lines: Vec<Vec<data::Run>>,
    size: (f32, f32),
    key: u64,
}

struct CarriedWindow {
    hwnd: w::Hwnd,
    frame: Option<Frame>,
    dib: Option<Dib>,
    size: (u32, u32),
    shown: bool,
    origin: Option<(i32, i32)>,
    /// (物品定义, 数量, 附魔光效帧, 单位, 指南针角度量化值)
    key: (u16, u16, u64, u32, i32),
}

mod carried;
#[cfg(debug_assertions)]
mod debug;
mod frame;
mod input;
mod present;
#[cfg(test)]
mod tests;
mod tooltip;
mod window;

#[cfg(debug_assertions)]
pub use debug::debug_command;
pub use window::{init, toggle};
