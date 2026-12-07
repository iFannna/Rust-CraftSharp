//! 原生状态栏窗口：布局、绘制与窗口几何在同一次提交里完成。

#![allow(non_snake_case)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::hud::config::{HudConfig, Metrics};
use crate::hud::dragicon;
use crate::hud::draw::{self, FrameStyle, Overlay, SlotIcon};
use crate::hud::host::{self, Event, Host, Point};
use crate::hud::input;
use crate::hud::layout::{self, Layout};
use crate::hud::sprite::{self, Frame};
use crate::hud::text;

const TIMER_ANIM: usize = 2;
/// 原版动态物品图标的刷新定时器
const TIMER_SLOT: usize = 3;

pub struct Press {
    pub slot: i32,
    pub x: f32,
    pub y: f32,
    pub at: u64,
}

pub struct Drag {
    pub source: i32,
    pub target: i32,
    pub x: f32,
    pub y: f32,
}

/// 按住空白区域拖动整个状态栏
pub struct Move {
    pub cursor: Point,
    pub origin: (i32, i32),
}

pub struct Label {
    pub text: String,
    pub color: u32,
    /// 剩余显示 tick，20 tick/s
    pub timer: i32,
    /// 被选中内容的身份，切换内容时才重置计时
    pub key: String,
}

impl Label {
    /// 透明度：timer 40 时满值，归零后由 tick 清理
    pub fn alpha(&self) -> u8 {
        (self.timer.clamp(0, 40) as f32 * 25.6).min(255.0) as u8
    }
}

pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub height: u32,
    pub core_left: f32,
}

pub struct State {
    pub app: AppHandle,
    pub host: Host,
    pub config: Option<HudConfig>,
    pub style: Option<FrameStyle>,
    pub icons: Vec<Option<SlotIcon>>,
    pub missing: Vec<bool>,
    pub icon_keys: Vec<String>,
    pub layout: Option<Layout>,
    pub rect: Option<Rect>,
    pub frame: Option<Frame>,
    pub selected: i32,
    pub hover: i32,
    /// 外部文件拖入时命中的格子，与鼠标悬停独立
    pub drop_hover: i32,
    pub press: Option<Press>,
    pub drag: Option<Drag>,
    /// 已交给系统拖放的源格，拖放结束前固定为空，图标刷新跳过它
    pub drag_source: i32,
    pub moving: Option<Move>,
    pub label: Option<Label>,
    pub metrics: Metrics,
    /// 上一次采样的生命值，None 表示首次尚无基线
    pub last_health: Option<i32>,
    /// 显示用的生命值，变化后延迟追平当前值
    pub display_health: i32,
    pub last_health_ms: u64,
    /// 生命白闪结束的 tick
    pub health_blink_tick: u32,
    /// 上一次采样的空气值
    pub previous_air: Option<f32>,
    /// 空气破裂的泡泡区间 [from, to)
    pub air_burst: Option<(i32, i32)>,
    pub air_burst_ms: u64,
    pub tracked: bool,
    pub shown: bool,
    pub visible: bool,
    /// 物品栏打开期间临时隐藏状态栏，配置里的可见性不变
    pub hidden_by_inventory: bool,
    /// 拖放接受区域的布局指纹，变化时才重算
    pub zones_key: String,
    /// 图标解码采用的 GUI 缩放，跨显示器后据此补齐
    pub icon_scale: f32,
    /// 界面语言：物品名字与提示用
    pub lang: usize,
    /// 当前随时间变化的原版物品图标所在格子
    anim_slots: Vec<usize>,
}

/// 统一 20 tick/s 的 tick 号
pub fn tick_now(now_ms: u64) -> u32 {
    (now_ms / 50) as u32
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    // 窗口创建前到达的配置先缓存，初始化后补绘
    static PENDING: RefCell<Option<HudConfig>> = const { RefCell::new(None) };
}

/// 渲染期间的重入消息直接忽略，避免 RefCell 冲突。
pub fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        slot.as_mut().map(f)
    })
}

/// 快捷栏某个全局格子的当前内容。
pub(crate) fn slot_content(index: i32) -> Option<crate::slots::SlotItem> {
    crate::slots::get(&crate::slots::Scope::hotbar(), &layout::slot_id(index))
}

/// 格子数据变化：图标与窗口内容立即跟上，不依赖配置回传。
/// `Some(ids)` 只处理快捷栏里受影响的格子。
pub fn slots_changed(change: Option<&[String]>) {
    with_state(|state| match change {
        None => {
            icons::refresh_icons(state);
            surface::render(state);
        }
        Some(ids) => {
            let mut indices = Vec::new();
            for id in ids {
                if let Some(index) = layout::slot_index(id) {
                    if (0..11).contains(&index) {
                        indices.push(index as usize);
                    }
                }
            }
            if indices.is_empty() {
                return;
            }
            icons::refresh_icons_for(state, Some(&indices));
        }
    });
}

mod animation;
mod event;
mod icons;
mod labels;
mod lifecycle;
mod metrics;
mod placement;
mod surface;
mod visibility;

pub use icons::swap_icons;
pub use labels::{set_drop_hover, show_label};
pub use lifecycle::{apply, init};
pub use metrics::tick_metrics;
pub use surface::render;
pub use visibility::{
    hidden_by_inventory, is_visible, persist_position, repark_desktop_windows,
    set_hidden_by_inventory, set_visible,
};
