//! 物品栏原生窗口：容器背景、格子图标、悬停蒙版、拖动与文件拖放。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{mpsc, Once, OnceLock};
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use super::draw;
use super::layout::{self, Layout, SlotIcon, Style};
use super::InventoryCfg;
use crate::hud::sprite::{self, Frame};
use crate::hud::tooltip;
use crate::hud::win32::Dib;
use crate::hud::{dragicon, win32 as w};
use crate::slots::{self, SlotItem};

/// 原版动态物品图标（附魔光效、动画贴图）的刷新定时器
pub(super) const TIMER_ITEM: usize = 7;
/// 空槽循环图标的刷新定时器
pub(super) const TIMER_CYCLE: usize = 8;
/// 附魔台悬浮书动画定时器
const TIMER_BOOK: usize = 9;
/// 铁砧名称框光标闪烁定时器
const TIMER_CARET: usize = 10;
/// 熔炉与酿造台的 1 tick 定时器
const TIMER_KITCHEN: usize = 11;
/// 屏幕范围的光标跟踪定时器
const TIMER_LOOK: usize = 2;
/// 扫格期间由采样线程投递的光标位置消息
const WM_SHIFT_SAMPLE: u32 = w::WM_APP + 1;
/// 丢弃键按住期间由采样线程投递的光标位置消息
const WM_DROP_SAMPLE: u32 = w::WM_APP + 2;
/// 外部拖放结束后收回前台焦点
const WM_DROP_FOCUS: u32 = w::WM_APP + 3;
/// 采样间隔：鼠标消息会被系统合并，直接轮询光标才能跟上快速扫格
const SHIFT_SAMPLE_MS: u64 = 1;
const LONG_PRESS_MS: u64 = 150;
const DRAG_THRESHOLD: f32 = 10.0;
const DOUBLE_CLICK_MS: u64 = 500;
const OUTSIDE_MARGIN: f32 = 4.0;
/// 扫格插值的步长，按界面像素计，保证穿过任意格子都至少采样三次
const SWEEP_STEP: f32 = 6.0;
/// 单次移动补采样的上限，防止异常坐标跳变拖住消息循环
const SWEEP_MAX_POINTS: usize = 128;
const ICON_MIN: f32 = 32.0;
const ICON_MAX: f32 = 128.0;

static SHIFT_SAMPLING: AtomicBool = AtomicBool::new(false);
static SHIFT_HWND: AtomicIsize = AtomicIsize::new(0);
static SHIFT_WAKE: OnceLock<mpsc::Sender<()>> = OnceLock::new();

/// 扫格期间不用系统合并后的鼠标消息，改为固定频率采样光标位置。
pub struct Press {
    slot: usize,
    x: f32,
    y: f32,
    at: u64,
}

pub struct Drag {
    source: usize,
    target: usize,
    x: f32,
    y: f32,
}

struct WindowMove {
    cursor: w::Point,
    origin: (i32, i32),
}

/// 物品栏内的局部快捷键序列
static KEY_SEQUENCE: std::sync::Mutex<crate::hotkeys::SequenceState> =
    std::sync::Mutex::new(crate::hotkeys::SequenceState::new());

mod creative;
mod cycle;
mod distribute;
mod drag;
mod drop;
mod enchant;
mod hooks;
mod icons;
mod ime;
mod input;
mod items;
mod lifecycle;
mod preview;
mod recipe;
mod recipe_book;
mod shift;
mod surface;
mod tips;
mod visibility;

pub use hooks::{focus_after_drop, focus_now, set_drop_hover, slots_changed};
pub use lifecycle::{apply, init, with_state};
pub(super) use preview::trigger_player_hurt;
pub use visibility::{is_visible, request_close, set_visible};

pub struct State {
    app: AppHandle,
    hwnd: w::Hwnd,
    config: InventoryCfg,
    style: Style,
    layout: Layout,
    unit: f32,
    dpi: f32,
    /// 原始容器贴图，按 GUI 缩放预放大后供逐帧整块拷贝
    background_source: Rc<sprite::Sprite>,
    background: Rc<sprite::Sprite>,
    background_unit: f32,
    icons: Vec<Option<SlotIcon>>,
    icon_keys: Vec<String>,
    /// 已交给系统拖放的格子，拖放结束前不参与图标刷新
    drag_source: Option<usize>,
    /// 拖出交接时暂存的图标与 key，取消时还回
    hidden_icon: Option<(Option<SlotIcon>, String)>,
    hover: Option<usize>,
    /// 附魔台右侧档位悬停
    enchant_hover: Option<usize>,
    drop_hover: Option<usize>,
    press: Option<Press>,
    drag: Option<Drag>,
    moving: Option<WindowMove>,
    /// 手持文件在拖拽预览里使用的图标
    file_carry_icon: Option<Rc<crate::hud::sprite::Sprite>>,
    shift_sweeping: bool,
    last_shift_slot: Option<usize>,
    left_down: bool,
    q_down: bool,
    last_dropped: Option<usize>,
    /// 上一次鼠标位置，扫格时用它补齐两帧之间跳过的格子
    last_move: Option<(f32, f32)>,
    last_click_slot: Option<usize>,
    last_click_at: u64,
    tooltip_slot: Option<usize>,
    /// 原生光栅化的玩家预览
    preview: Option<Rc<sprite::Sprite>>,
    /// 预览动画起始时刻
    preview_at: u64,
    /// 受伤红闪到期时刻，早于当前时间表示正常
    hurt_until: u64,
    /// 最近一次布局采用的显示器物理尺寸
    monitor: (i32, i32),
    /// 上一次已下发的（光标位置 + 窗口位置），空闲时不重复采样
    look_cursor: Option<(i32, i32, i32, i32)>,
    /// 光标跟踪定时器是否在运行
    look_timer: bool,
    tracked: bool,
    frame: Option<Frame>,
    dib: Option<Dib>,
    rect: Option<(i32, i32, u32, u32)>,
    shown: bool,
    visible: bool,
    hidden_status_bar: bool,
    /// 第一份配置到达前不显示窗口，避免用默认样式闪一下
    configured: bool,
    /// 原版物品模型与交互状态
    items: items::ItemModel,
    /// 跟随光标的手持物分层窗口
    carried: items::CarriedWindow,
    /// 手持物跟随定时器是否在运行
    carry_timer: bool,
    /// 手持物品期间是否由本窗口持有鼠标捕获
    item_capture: bool,
    /// 高级提示（F3+H）
    advanced: bool,
    /// 界面语言：物品名字与提示用
    lang: usize,
    /// 断开输入法关联前保存的默认输入上下文
    ime_context: isize,
    /// 当前是否接入了输入法
    ime_linked: bool,
    /// 创造样式状态；其他样式为 None
    creative: Option<creative::CreativeState>,
    /// 创造样式的帧定时器是否在运行
    creative_timer: bool,
    /// 当前随时间变化的原版物品图标所在格子
    anim_slots: Vec<usize>,
    /// 动态物品定时器是否在运行
    item_anim: bool,
    /// 空槽循环图标的起始时刻
    cycle_at: u64,
    /// 循环图标定时器是否在运行
    cycle_timer: bool,
    /// 附魔台悬浮书的开合与翻页
    book: crate::hud::inventory::enchant::book::Book,
    /// 悬浮书定时器是否在运行
    book_timer: bool,
    /// 铁砧名称框与费用
    anvil: recipe::Ui,
    /// 合成书面板状态
    recipe_book: recipe_book::Book,
    /// 铁砧光标闪烁定时器是否在运行
    caret_timer: bool,
    /// 熔炉类烹饪输入与进度
    pub(super) cook_input: Option<u16>,
    pub(super) cook_progress: u16,
    pub(super) cook_time: u16,
    pub(super) burn: u16,
    pub(super) burn_total: u16,
    /// 酿造进度与剩余燃料次数
    pub(super) brew_progress: u16,
    pub(super) brew_uses: u16,
    /// 工作站定时器是否在运行
    pub(super) kitchen_timer: bool,
    /// 织布机图案物品、选中图案与滚动行
    pub(super) loom_item: Option<u16>,
    pub(super) loom_pattern: Option<usize>,
    pub(super) loom_scroll: usize,
    /// 切石机输入、选中配方与滚动行
    pub(super) stone_input: Option<u16>,
    pub(super) stone_index: Option<usize>,
    pub(super) stone_scroll: usize,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}
