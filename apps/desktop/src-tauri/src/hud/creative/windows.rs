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
    fn ImmGetCompositionStringW(context: isize, index: u32, buffer: *mut c_void, length: u32) -> i32;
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
        Damage { full: true, regions: Vec::new() }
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
        let merged = self.regions.iter().fold(clip, |acc, region| union(acc, *region));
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

pub fn init(app: AppHandle) {
    if WINDOW.with(|cell| cell.borrow().is_some()) {
        return;
    }
    // SAFETY: 固定类名与消息处理函数，窗口创建后由本线程持有。
    let hwnd = w::create_named_window("CraftSharpCreative", "创造物品栏", wndproc, 0);
    if hwnd == 0 {
        return;
    }
    let tooltip = TooltipWindow {
        hwnd: w::create_named_window("CraftSharpCreativeTip", "创造物品栏提示", tip_proc, w::WS_EX_TRANSPARENT),
        frame: None,
        dib: None,
        shown: false,
        size: (0, 0),
    };
    let overlay = OverlayWindow {
        hwnd: w::create_named_window("CraftSharpCreativeMask", "创造物品栏遮罩", mask_proc, w::WS_EX_TRANSPARENT),
        pixels: Vec::new(),
        dib: None,
        size: (0, 0),
        shown: false,
    };
    let carried = CarriedWindow {
        hwnd: w::create_named_window("CraftSharpCreativeCarried", "创造物品栏手持物", tip_proc, w::WS_EX_TRANSPARENT),
        frame: None,
        dib: None,
        size: (0, 0),
        shown: false,
        origin: None,
        key: (0, 0, 0, 0, 0),
    };
    let state = CreativeWindow {
        app,
        hwnd,
        screen: Screen::new(1),
        layout: Layout::new(4.0),
        frame: Frame::new(1, 1),
        dib: None,
        rect: (0, 0, 1, 1),
        shown: false,
        prev_foreground: 0,
        tooltip,
        overlay,
        carried,
        carried_capture: false,
        tooltip_key: 0,
        tooltip_cache: None,
        dirty: false,
        last_hover: None,
        last_drag: Vec::new(),
        last_cursor: (0.0, 0.0),
        tooltip_origin: None,
        frame_stop: Arc::new(AtomicBool::new(false)),
    };
    WINDOW.with(|cell| *cell.borrow_mut() = Some(state));
}

fn with_window<T>(f: impl FnOnce(&mut CreativeWindow) -> T) -> Option<T> {
    WINDOW.with(|cell| {
        // 重入保护：绘制/更新分层窗口时系统可能同步派发消息，此时直接忽略该消息。
        let Ok(mut slot) = cell.try_borrow_mut() else { return None };
        slot.as_mut().map(f)
    })
}

pub fn toggle(app: &AppHandle) {
    init(app.clone());
    with_window(|window| {
        if window.shown {
            close_inner(window);
        } else {
            open_inner(window);
        }
    });
}

fn open_inner(window: &mut CreativeWindow) {
    let _ = data::get();
    font::load();
    window.screen.set_language(super::language_index(&window.app));
    window.screen.on_open();
    window.screen.open = true;
    compute_layout(window);
    window.prev_foreground = unsafe { w::GetForegroundWindow() };
    show_overlay(window);
    present(window, Damage::full());
    window.dirty = false;
    window.tooltip_origin = None;
    window.tooltip_cache = None;
    // SAFETY: 只显示窗口并抢焦点，用于接收键盘输入。
    unsafe {
        w::ShowWindow(window.hwnd, w::SW_SHOWNOACTIVATE);
        w::SetForegroundWindow(window.hwnd);
    }
    w::focus_window(window.hwnd);
    window.shown = true;
    start_frames(window);

    refresh_tooltip(window);
}

fn close_inner(window: &mut CreativeWindow) {
    if !window.shown {
        return;
    }
    window.shown = false;
    window.screen.open = false;
    stop_frames(window);
    // SAFETY: 只隐藏自己创建的窗口。
    unsafe {
        w::ShowWindow(window.hwnd, w::SW_HIDE);
        w::ShowWindow(window.tooltip.hwnd, w::SW_HIDE);
        w::ShowWindow(window.overlay.hwnd, w::SW_HIDE);
    }
    window.tooltip.shown = false;
    window.tooltip_origin = None;
    window.tooltip_cache = None;
    hide_carried(window);
    if window.carried_capture {
        window.carried_capture = false;
        // SAFETY: 只释放本窗口的鼠标捕获。
        unsafe {
            w::ReleaseCapture();
        }
    }
    window.overlay.shown = false;
    window.dirty = false;
    if window.prev_foreground != 0 && window.prev_foreground != window.hwnd {
        // SAFETY: 只把前台还给打开前的窗口。
        unsafe {
            w::SetForegroundWindow(window.prev_foreground);
        }
    }
}

fn compute_layout(window: &mut CreativeWindow) {
    let monitor = w::monitor_rect(window.hwnd);
    let (unit, x, y, width, height) =
        layout::placement(monitor.right - monitor.left, monitor.bottom - monitor.top);
    window.layout = Layout::new(unit);
    window.rect = (monitor.left + x, monitor.top + y, width, height);

    window.frame = Frame::new(width, height);
    window.dib = None;
    // SAFETY: 只调整本窗口的位置和大小。
    unsafe {
        w::SetWindowPos(
            window.hwnd,
            w::HWND_TOPMOST,
            x,
            y,
            width as i32,
            height as i32,
            w::SWP_NOACTIVATE,
        );
    }
}

fn present(window: &mut CreativeWindow, damage: Damage) {
    if damage.full {
        present_full(window);
    } else {
        for clip in &damage.regions {
            present_region(window, *clip);
        }
    }
    sync_baseline(window);
}

fn present_full(window: &mut CreativeWindow) {
    draw::render(&mut window.frame, &window.layout, &window.screen);
    let (x, y, width, height) = window.rect;
    if window
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true)
    {
        window.dib = Dib::new(width, height);
    }
    let Some(dib) = &window.dib else { return };
    if window.frame.pixels.len() < (width * height) as usize {
        return;
    }
    // SAFETY: 尺寸已核对，帧缓冲与 DIB 像素数量一致。
    unsafe {
        ptr::copy_nonoverlapping(window.frame.pixels.as_ptr(), dib.bits, (width * height) as usize);
    }
    w::update_layered(window.hwnd, dib, x, y);
}

/// 只重绘脏区：清空并重画裁剪区，再让系统只合成这一块
fn present_region(window: &mut CreativeWindow, clip: Clip) {
    let (x, y, width, height) = window.rect;
    if window.frame.width != width || window.frame.height != height {
        present_full(window);
        return;
    }
    if window
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true)
    {
        window.dib = Dib::new(width, height);
    }
    let Some(dib) = &window.dib else { return };
    window.frame.set_clip(Some(clip));
    draw::render(&mut window.frame, &window.layout, &window.screen);
    window.frame.set_clip(None);
    w::present_rect(window.hwnd, &window.frame, dib, x, y, clip);
}

/// 呈现后把区域计算的状态基准对齐到当前界面
fn sync_baseline(window: &mut CreativeWindow) {
    window.last_hover = window.screen.hover;
    window.last_cursor = window.screen.cursor;
    window.last_drag.clear();
    window.last_drag.extend_from_slice(window.screen.drag_slots());
}

/// 拖拽分配会改变所有预览格的数量，格数变化时整组重画
fn damage_drag(window: &CreativeWindow, damage: &mut Damage) {
    let slots = window.screen.drag_slots();
    if slots.len() == window.last_drag.len() {
        return;
    }
    if slots.len() < window.last_drag.len() {
        damage.full = true;
        return;
    }
    for slot in slots {
        if let Some(rect) = draw::slot_rect(&window.layout, &window.screen, *slot) {
            damage.add(region_of(rect));
        }
    }
}

fn show_overlay(window: &mut CreativeWindow) {
    let area = w::monitor_rect(window.hwnd);
    let width = (area.right - area.left).max(1) as u32;
    let height = (area.bottom - area.top).max(1) as u32;
    if window.overlay.size != (width, height) {
        let mut pixels = vec![0u32; (width * height) as usize];
        for row in 0..height {
            let t = (row as f32 + 0.5) / height as f32;
            let alpha = (0xC0 as f32 + 0x10 as f32 * t).round();
            let value = (alpha as u32).min(0xFF);
            let rgb = 0x10 * value / 255;
            let pixel = (value << 24) | (rgb << 16) | (rgb << 8) | rgb;
            let start = (row * width) as usize;
            pixels[start..start + width as usize].fill(pixel);
        }
        window.overlay.pixels = pixels;
        window.overlay.size = (width, height);
        window.overlay.dib = None;
    }
    let resized = window
        .overlay
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true);
    if resized {
        window.overlay.dib = Dib::new(width, height);
    }
    if let Some(dib) = &window.overlay.dib {
        // SAFETY: 尺寸一致。
        unsafe {
            ptr::copy_nonoverlapping(window.overlay.pixels.as_ptr(), dib.bits, (width * height) as usize);
        }
        w::update_layered(window.overlay.hwnd, dib, area.left, area.top);
    }
    // SAFETY: 只显示遮罩窗口。
    unsafe {
        w::ShowWindow(window.overlay.hwnd, w::SW_SHOWNOACTIVATE);
    }
    window.overlay.shown = true;
}

fn process_input(window: &mut CreativeWindow, input: Input) {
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
fn update_carried(window: &mut CreativeWindow) {
    let Some(carried) = window.screen.menu.carried else {
        hide_carried(window);
        return;
    };
    let Some(count) = window.screen.carried_count() else {
        hide_carried(window);
        return;
    };
    let unit = window.layout.unit();
    let stack = &data::get().stacks[carried.def as usize];
    let glint = if stack.glint { super::icons::glint_frame() } else { 0 };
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
                ptr::copy_nonoverlapping(frame.pixels.as_ptr(), dib.bits, (width * height) as usize);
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

fn hide_carried(window: &mut CreativeWindow) {
    if window.carried.shown {
        window.carried.shown = false;
        window.carried.origin = None;
        // SAFETY: 只隐藏手持物窗口。
        unsafe {
            w::ShowWindow(window.carried.hwnd, w::SW_HIDE);
        }
    }
}

fn handle_clipboard(window: &mut CreativeWindow, action: screen::ClipboardAction) {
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

fn get_clipboard() -> Option<String> {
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

fn set_clipboard(text: &str) {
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

fn tooltip_key(lines: &[Vec<data::Run>], lang: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    lang.hash(&mut hasher);
    for line in lines {
        for run in line {
            run.text.hash(&mut hasher);
            run.color.hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn refresh_tooltip(window: &mut CreativeWindow) {
    let content = TooltipContent {
        revision: window.screen.revision,
        hover: window.screen.hover,
        hover_tab: window.screen.hover_tab,
        carried: window.screen.menu.carried.is_some(),
        advanced: window.screen.advanced,
        lang: window.screen.lang,
    };
    if window.tooltip_cache.as_ref().map(|cache| cache.content != content).unwrap_or(true) {
        match window.screen.tooltip() {
            Some(lines) => {
                let size = draw::tooltip_size(&lines);
                let key = tooltip_key(&lines, window.screen.lang);
                window.tooltip_cache = Some(TooltipCache { content, lines, size, key });
            }
            None => window.tooltip_cache = None,
        }
    }
    let Some(cache) = &window.tooltip_cache else {
        hide_tooltip(window);
        return;
    };
    let unit = window.layout.unit();
    let (text_width, text_height) = cache.size;
    let monitor = w::monitor_rect(window.hwnd);
    let gui_width = ((monitor.right - monitor.left) as f32 / unit).ceil();
    let gui_height = ((monitor.bottom - monitor.top) as f32 / unit).ceil();
    // 本窗口左上角在屏幕 GUI 坐标中的位置；鼠标换算成屏幕 GUI 坐标。
    let origin_x = (window.rect.0 - monitor.left) as f32 / unit;
    let origin_y = (window.rect.1 - monitor.top) as f32 / unit;
    let mouse_gui_x = origin_x + window.screen.mouse.0 / unit;
    let mouse_gui_y = origin_y + window.screen.mouse.1 / unit;
    // DefaultTooltipPositioner：文本锚点 (mouse+12, mouse-12)，越界翻转。
    let mut anchor_x = mouse_gui_x + 12.0;
    let mut anchor_y = mouse_gui_y - 12.0;
    if anchor_x + text_width > gui_width {
        anchor_x = (mouse_gui_x - 12.0 - text_width).max(4.0);
    }
    if anchor_y + text_height + 3.0 > gui_height {
        anchor_y = gui_height - (text_height + 3.0);
    }
    let box_x = anchor_x - 12.0;
    let box_y = anchor_y - 12.0;
    let pixel_width = ((text_width + 24.0) * unit).ceil().max(1.0) as u32;
    let pixel_height = ((text_height + 24.0) * unit).ceil().max(1.0) as u32;
    let content_changed =
        window.tooltip.size != (pixel_width, pixel_height) || window.tooltip.frame.is_none() || window.tooltip_key != cache.key;
    if content_changed {
        let mut frame = Frame::new(pixel_width, pixel_height);
        draw::draw_tooltip(&mut frame, &cache.lines, unit);
        window.tooltip.frame = Some(frame);
        window.tooltip.size = (pixel_width, pixel_height);
        window.tooltip.dib = None;
        window.tooltip_key = cache.key;
    }
    if window.tooltip.dib.is_none() {
        window.tooltip.dib = Dib::new(pixel_width, pixel_height);
    }
    let screen_x = monitor.left + (box_x * unit).round() as i32;
    let screen_y = monitor.top + (box_y * unit).round() as i32;
    let position_changed = window.tooltip_origin != Some((screen_x, screen_y));
    if content_changed {
        if let (Some(frame), Some(dib)) = (&window.tooltip.frame, &window.tooltip.dib) {
            // SAFETY: 尺寸一致。
            unsafe {
                ptr::copy_nonoverlapping(frame.pixels.as_ptr(), dib.bits, (pixel_width * pixel_height) as usize);
            }
            w::update_layered(window.tooltip.hwnd, dib, screen_x, screen_y);
        }
        window.tooltip_origin = Some((screen_x, screen_y));
    } else if position_changed {
        // 内容没变只是跟随光标移动：移动分层窗口比重画整张提示框便宜得多。
        // SAFETY: 只移动本窗口。
        unsafe {
            w::SetWindowPos(
                window.tooltip.hwnd,
                w::HWND_TOPMOST,
                screen_x,
                screen_y,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        window.tooltip_origin = Some((screen_x, screen_y));
    }
    if !window.tooltip.shown {
        // SAFETY: 只显示并提到置顶层，保证提示框在创造窗口之上。
        unsafe {
            w::ShowWindow(window.tooltip.hwnd, w::SW_SHOWNOACTIVATE);
            w::SetWindowPos(
                window.tooltip.hwnd,
                w::HWND_TOPMOST,
                0,
                0,
                0,
                0,
                w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        window.tooltip.shown = true;
    }
}

fn hide_tooltip(window: &mut CreativeWindow) {
    if window.tooltip.shown {
        window.tooltip.shown = false;
        window.tooltip_origin = None;
        // SAFETY: 只隐藏提示窗口。
        unsafe {
            w::ShowWindow(window.tooltip.hwnd, w::SW_HIDE);
        }
    }
}


fn modifiers() -> (bool, bool, bool) {
    // SAFETY: 只查询按键状态。
    unsafe {
        let shift = w::GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000 != 0;
        let ctrl = w::GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000 != 0;
        let alt = w::GetAsyncKeyState(VK_MENU) as u16 & 0x8000 != 0;
        (shift, ctrl, alt)
    }
}

fn hotbar_modifier() -> HotbarModifier {
    // SAFETY: 只查询按键状态。
    unsafe {
        if w::GetAsyncKeyState(VK_X) as u16 & 0x8000 != 0 {
            HotbarModifier::Load
        } else if w::GetAsyncKeyState(VK_C) as u16 & 0x8000 != 0 {
            HotbarModifier::Save
        } else {
            HotbarModifier::None
        }
    }
}

fn tick(window: &mut CreativeWindow) {
    if window.shown {
        // 全局光标：桌面窗口没有进入窗口的鼠标事件，指南针/玩家预览需要跟随屏幕真实光标。
        let point = w::to_client(window.hwnd, w::cursor_pos());
        window.screen.set_cursor((point.x as f32, point.y as f32));
    }
    let update = window.screen.handle(Input::Tick { now_ms: w::ticks() }, &window.layout);
    let mut damage = Damage::default();
    if window.dirty || update.redraw {
        damage.full = true;
    }
    window.dirty = false;

    let cursor_moved = window.screen.cursor != window.last_cursor;
    if update.animated {
        for rect in draw::animated_regions(&window.screen, &window.layout) {
            damage.add(region_of(rect));
        }
    }
    if cursor_moved {
        for rect in draw::cursor_regions(&window.screen, &window.layout) {
            damage.add(region_of(rect));
        }
    }
    if window.screen.hover != window.last_hover {
        let previous = window.last_hover;
        let hovered = window.screen.hover;
        for slot in previous.into_iter().chain(hovered) {
            if let Some(rect) = draw::hover_region(&window.layout, &window.screen, slot) {
                damage.add(region_of(rect));
            }
        }
    }
    damage_drag(window, &mut damage);
    // 生存页的 3D 预览每个动画帧都变，只重绘预览区域
    if window.screen.kind() == data::Kind::Inventory {
        damage.add(region_of(window.layout.player_preview()));
    }
    present(window, damage);
    update_carried(window);
    refresh_tooltip(window);
}

fn start_frames(window: &mut CreativeWindow) {
    stop_frames(window);
    FRAME_PENDING.store(false, Ordering::Release);
    let stop = Arc::new(AtomicBool::new(false));
    window.frame_stop = stop.clone();
    let hwnd = window.hwnd;
    // 不持有 JoinHandle：DwmFlush 在桌面空闲时可能长时间不返回，不能阻塞关闭窗口
    thread::spawn(move || frame_loop(hwnd, stop));
}

fn stop_frames(window: &mut CreativeWindow) {
    window.frame_stop.store(true, Ordering::Release);
}

/// 按全局挡位给窗口线程投递帧消息；垂直同步用 DWM 合成等待，固定挡位用高精度计时器
fn frame_loop(hwnd: w::Hwnd, stop: Arc<AtomicBool>) {
    // SAFETY: 与 timeEndPeriod 成对，提升 sleep 精度
    unsafe { w::timeBeginPeriod(1) };
    let mut deadline = Instant::now();
    while !stop.load(Ordering::Acquire) {
        match super::animation::fps() {
            super::animation::VSYNC => unsafe {
                DwmFlush();
            },
            super::animation::UNLIMITED => thread::yield_now(),
            fps => {
                deadline += Duration::from_secs_f64(1.0 / fps as f64);
                let now = Instant::now();
                if deadline > now {
                    thread::sleep(deadline - now);
                } else {
                    deadline = now;
                }
            }
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        if FRAME_PENDING.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        FRAME_PENDING.store(true, Ordering::Release);
        // SAFETY: 只向本窗口投递自定义帧消息
        unsafe {
            w::PostMessageW(hwnd, WM_FRAME, 0, 0);
        }
    }
    // SAFETY: 与 timeBeginPeriod 成对
    unsafe { w::timeEndPeriod(1) };
}

unsafe extern "system" fn wndproc(hwnd: w::Hwnd, message: u32, wparam: usize, lparam: isize) -> isize {
    match message {
        w::WM_MOUSEACTIVATE => return w::MA_ACTIVATE,
        w::WM_ERASEBKGND => return 1,
        w::WM_PAINT => {
            w::validate(hwnd);
            return 0;
        }
        w::WM_NCHITTEST => {
            let alpha = with_window(|window| {
                let mut point = w::Point { x: (lparam & 0xffff) as u16 as i16 as i32, y: ((lparam >> 16) & 0xffff) as u16 as i16 as i32 };
                // SAFETY: 只做坐标换算。
                unsafe {
                    w::ScreenToClient(hwnd, &mut point);
                }
                let (x, y) = (point.x, point.y);
                if x < 0 || y < 0 || x >= window.frame.width as i32 || y >= window.frame.height as i32 {
                    return 0u32;
                }
                window.frame.pixels[(y as u32 * window.frame.width + x as u32) as usize] >> 24
            });
            return if alpha.unwrap_or(0) == 0 { w::HTTRANSPARENT } else { w::HTCLIENT };
        }
        WM_FRAME => {
            FRAME_PENDING.store(false, Ordering::Release);
            with_window(|window| {
                if window.shown {
                    tick(window);
                }
            });
            return 0;
        }
        w::WM_MOUSEMOVE => {
            let point = client_point_at(hwnd, lparam);

            with_window(|window| {
                w::track_leave(hwnd);
                process_input(window, Input::Move { x: point.0, y: point.1 });
            });
            return 0;
        }
        w::WM_MOUSELEAVE => {
            with_window(|window| process_input(window, Input::Leave));
            return 0;
        }
        w::WM_LBUTTONDOWN | WM_RBUTTONDOWN | w::WM_MBUTTONDOWN => {
            let (x, y) = client_point_at(hwnd, lparam);

            let button = match message {
                w::WM_LBUTTONDOWN => 0,
                WM_RBUTTONDOWN => 1,
                _ => 2,
            };
            let (async_shift, async_ctrl, _) = modifiers();
            let shift = async_shift || wparam & 0x0004 != 0;
            let ctrl = async_ctrl || wparam & 0x0008 != 0;
            // SAFETY: 捕获鼠标以便在窗口外也能收到松开。
            unsafe {
                w::SetCapture(hwnd);
            }
            with_window(|window| process_input(window, Input::Down { x, y, button, shift, ctrl }));
            return 0;
        }
        w::WM_LBUTTONUP | w::WM_RBUTTONUP | WM_MBUTTONUP => {
            let (x, y) = client_point_at(hwnd, lparam);
            let button = match message {
                w::WM_LBUTTONUP => 0,
                w::WM_RBUTTONUP => 1,
                _ => 2,
            };
            let (async_shift, _, _) = modifiers();
            let shift = async_shift || wparam & 0x0004 != 0;
            // 先结算松开事件再释放捕获：ReleaseCapture 会同步触发 WM_CAPTURECHANGED，
            // 其中的 reset_press 会清掉 skip_release/拖拽状态，顺序反了会把一次点击结算两次。
            with_window(|window| process_input(window, Input::Up { x, y, button, shift }));
            // 手持物品期间保持捕获，这样窗口外的点击/松开也能收到（用于丢弃）。
            let keep_capture = with_window(|window| window.carried_capture).unwrap_or(false);
            if !keep_capture {
                // SAFETY: 释放本次按下捕获的鼠标。
                unsafe {
                    w::ReleaseCapture();
                }
            }
            return 0;
        }
        w::WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xffff) as u16 as i16 as f32 / 120.0;
            with_window(|window| process_input(window, Input::Wheel { delta }));
            return 0;
        }
        w::WM_KEYDOWN => {
            let vk = wparam as u32;
            let (shift, ctrl, alt) = modifiers();
            if vk == VK_H as u32 && unsafe { w::GetAsyncKeyState(VK_F3) as u16 & 0x8000 != 0 } {
                with_window(|window| {
                    window.screen.toggle_advanced();
                    present(window, Damage::full());
                    refresh_tooltip(window);
                });
                return 0;
            }
            with_window(|window| {
                process_input(
                    window,
                    Input::KeyDown {
                        vk,
                        shift,
                        ctrl,
                        alt,
                        hotbar: hotbar_modifier(),
                    },
                )
            });
            return 0;
        }
        w::WM_SYSKEYDOWN => return w::DefWindowProcW(hwnd, message, wparam, lparam),
        w::WM_KEYUP | w::WM_SYSKEYUP => {
            with_window(|window| process_input(window, Input::KeyUp));
            return 0;
        }
        WM_CHAR => {
            let ch = wparam as u32;
            if ch >= 0x20 && ch != 0x7f {
                if let Some(ch) = char::from_u32(ch) {
                    with_window(|window| process_input(window, Input::Text(ch.to_string())));
                }
            }
            return 0;
        }
        WM_IME_STARTCOMPOSITION => return 0,
        WM_IME_ENDCOMPOSITION => {
            with_window(|window| process_input(window, Input::Preedit(None)));
            return 0;
        }
        WM_IME_COMPOSITION => {
            handle_ime(hwnd, lparam);
            return 0;
        }
        w::WM_CAPTURECHANGED => {
            with_window(|window| {
                // 捕获被外部抢走时清掉标记，下次事件会重新 SetCapture。
                window.carried_capture = false;
                process_input(window, Input::CaptureLost);
            });
            return 0;
        }
        WM_SETFOCUS => return 0,
        WM_KILLFOCUS => {
            with_window(|window| process_input(window, Input::Focus(false)));
            return 0;
        }
        WM_CLOSE => {
            with_window(close_inner);
            return 0;
        }
        w::WM_DPICHANGED => {
            with_window(|window| {
                compute_layout(window);
                if window.shown {
                    present(window, Damage::full());
                }
            });
            return 0;
        }
        _ => {}
    }
    w::DefWindowProcW(hwnd, message, wparam, lparam)
}

fn client_point_at(_hwnd: w::Hwnd, lparam: isize) -> (f32, f32) {
    // WM_MOUSE* 的 lParam 已经是客户区坐标，不能再做屏幕到客户区的换算。
    let x = (lparam & 0xffff) as u16 as i16 as f32;
    let y = ((lparam >> 16) & 0xffff) as u16 as i16 as f32;
    (x, y)
}

unsafe fn ime_string(context: isize, flags: u32) -> String {
    let mut buffer = vec![0u16; 4096];
    // SAFETY: 缓冲区大小与类型符合 IMM32 约定。
    let length = ImmGetCompositionStringW(context, flags, buffer.as_mut_ptr() as *mut c_void, (buffer.len() * 2) as u32);
    if length <= 0 {
        return String::new();
    }
    let units = length as usize / 2;
    String::from_utf16_lossy(&buffer[..units.min(buffer.len())])
}

fn handle_ime(hwnd: w::Hwnd, lparam: isize) {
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

unsafe extern "system" fn tip_proc(hwnd: w::Hwnd, message: u32, wparam: usize, lparam: isize) -> isize {
    match message {
        w::WM_ERASEBKGND => 1,
        w::WM_MOUSEACTIVATE => w::MA_NOACTIVATE,
        w::WM_PAINT => {
            w::validate(hwnd);
            0
        }
        _ => w::DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe extern "system" fn mask_proc(hwnd: w::Hwnd, message: u32, wparam: usize, lparam: isize) -> isize {
    match message {
        w::WM_ERASEBKGND => 1,
        w::WM_MOUSEACTIVATE => w::MA_NOACTIVATE,
        w::WM_PAINT => {
            w::validate(hwnd);
            0
        }
        _ => w::DefWindowProcW(hwnd, message, wparam, lparam),
    }
}




/// 开发对照：把 PNG 帧写入磁盘
#[cfg(debug_assertions)]
fn write_frame(frame: &Frame, path: &str) {
    let mut rgba = Vec::with_capacity((frame.width * frame.height * 4) as usize);
    for pixel in &frame.pixels {
        let alpha = pixel >> 24;
        let r = if alpha > 0 { ((pixel >> 16 & 0xff) * 255 / alpha).min(255) } else { 0 };
        let g = if alpha > 0 { ((pixel >> 8 & 0xff) * 255 / alpha).min(255) } else { 0 };
        let b = if alpha > 0 { ((pixel & 0xff) * 255 / alpha).min(255) } else { 0 };
        rgba.extend_from_slice(&[r as u8, g as u8, b as u8, alpha as u8]);
    }
    let _ = image::save_buffer_with_format(
        path,
        &rgba,
        frame.width,
        frame.height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    );
}

/// 开发对照：命令驱动界面状态并截图（仅在 CRAFTSHARP_CREATIVE_DRIVER 启用时使用）
#[cfg(debug_assertions)]
pub fn debug_command(command: &str) {
    with_window(|window| {
        let (name, value) = command.split_once(':').unwrap_or((command, ""));
        match name {
            "open" => {
                if !window.shown {
                    open_inner(window);
                }
            }
            "close" => close_inner(window),
            "tab" => {
                if let Ok(index) = value.parse::<usize>() {
                    window.screen.select_tab(index, true);
                    present(window, Damage::full());
                }
            }
            "search" => {
                window.screen.debug_set_search(value);
                present(window, Damage::full());
                refresh_tooltip(window);
            }
            "row" => {
                if let Ok(row) = value.parse::<usize>() {
                    window.screen.debug_set_row(row);
                    present(window, Damage::full());
                }
            }
            "hover" => {
                if let Some((x, y)) = value.split_once(',') {
                    if let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>()) {
                        let layout = Layout::new(window.layout.unit());
                        window.screen.handle(Input::Move { x, y }, &layout);
                        present(window, Damage::full());
                        refresh_tooltip(window);
                    }
                }
            }
            "icon" => {
                if let Some((def, path)) = value.split_once(',') {
                    if let Ok(def) = def.parse::<u16>() {
                        if let Some(sprite) = super::icons::icon(def, window.layout.unit() as u32) {
                            let frame = Frame::from_pixels(sprite.width, sprite.height, sprite.pixels.clone());
                            write_frame(&frame, path);
                        }
                    }
                }
            }
            "allicons" => {
                let unit = window.layout.unit() as u32;
                let dir = std::path::PathBuf::from(value);
                let _ = std::fs::create_dir_all(&dir);
                let data = data::get();
                for def in 0..data.stacks.len() as u16 {
                    if let Some(sprite) = super::icons::icon(def, unit) {
                        let frame = Frame::from_pixels(sprite.width, sprite.height, sprite.pixels.clone());
                        write_frame(&frame, dir.join(format!("{def}.png")).to_string_lossy().as_ref());
                    }
                }
            }

            "dump" => {
                present(window, Damage::full());
                write_frame(&window.frame, value);
                if let Some(tooltip) = &window.tooltip.frame {
                    write_frame(tooltip, &format!("{value}.tooltip.png"));
                }
            }
            _ => {}
        }
    });
}






#[cfg(test)]
mod tests {
    use super::*;

    fn clip(left: i32, top: i32, right: i32, bottom: i32) -> Clip {
        Clip { left, top, right, bottom }
    }

    #[test]
    fn damage_merges_overlapping_regions() {
        let mut damage = Damage::default();
        damage.add(clip(0, 0, 10, 10));
        damage.add(clip(5, 5, 15, 15));
        assert_eq!(damage.regions.len(), 1);
        assert_eq!(damage.regions[0], clip(0, 0, 15, 15));
    }

    #[test]
    fn damage_keeps_disjoint_regions_separate() {
        let mut damage = Damage::default();
        damage.add(clip(0, 0, 5, 5));
        damage.add(clip(20, 20, 25, 25));
        assert_eq!(damage.regions.len(), 2);
    }

    #[test]
    fn damage_merges_overflow_into_single_region() {
        let mut damage = Damage::default();
        for index in 0..=MAX_REGIONS {
            let x = index as i32 * 100;
            damage.add(clip(x, 0, x + 10, 10));
        }
        assert_eq!(damage.regions.len(), 1);
        assert_eq!(damage.regions[0], clip(0, 0, MAX_REGIONS as i32 * 100 + 10, 10));
    }
}
