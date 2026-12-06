//! 物品栏：X11 宿主绘制、鼠标交互与实体预览跟随。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use super::InventoryCfg;
use crate::hud::host::{self, Event, Host, Options};
use crate::hud::inventory_draw::{self, Layout, SlotIcon, Style};
use crate::hud::sprite::{self, Frame};
use crate::hud::tooltip;
use crate::hud::{dragicon, overlay};
use crate::slots::{self, SlotItem};

const ENTITY: &str = "entity-view";
const TIMER_LOOK: usize = 1;
const TIMER_HOVER: usize = 2;
const TIMER_REDRAW: usize = 3;
const LOOK_INTERVAL_MS: u32 = 16;
const HOVER_GREEN_MS: u64 = 250;
const LONG_PRESS_MS: u64 = 150;
const DRAG_THRESHOLD: f32 = 10.0;
const DOUBLE_CLICK_MS: u64 = 500;
const OUTSIDE_MARGIN: f32 = 4.0;
const ICON_MIN: f32 = 32.0;
const ICON_MAX: f32 = 128.0;

struct Press {
    slot: usize,
    x: f32,
    y: f32,
    at: u64,
}

struct Drag {
    source: usize,
    target: usize,
    x: f32,
    y: f32,
}

struct WindowMove {
    cursor: host::Point,
    origin: (i32, i32),
}

pub struct State {
    app: AppHandle,
    host: Host,
    config: InventoryCfg,
    style: Style,
    layout: Layout,
    unit: f32,
    dpi: f32,
    background: Rc<sprite::Sprite>,
    icons: Vec<Option<SlotIcon>>,
    icon_keys: Vec<String>,
    hover: Option<usize>,
    hover_at: u64,
    drop_hover: Option<usize>,
    press: Option<Press>,
    drag: Option<Drag>,
    /// 已交给系统拖放的源格，期间图标不随数据刷新重新出现
    drag_source: Option<usize>,
    hidden_icon: Option<(Option<SlotIcon>, String)>,
    moving: Option<WindowMove>,
    left_down: bool,
    last_click_slot: Option<usize>,
    last_click_at: u64,
    tooltip_slot: Option<usize>,
    hover_timer: bool,
    look_timer: bool,
    redraws: u8,
    entity_meta: Option<String>,
    last_look: Option<(i32, i32, i32, i32)>,
    frame: Option<Frame>,
    rect: Option<(i32, i32, u32, u32)>,
    shown: bool,
    visible: bool,
    hidden_status_bar: bool,
    configured: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);

mod drag;
mod entity;
mod event;
mod icons;
mod layout;
mod lifecycle;
mod surface;
mod tips;
mod visibility;

pub use entity::entity_ready;
pub use lifecycle::{apply, init};
pub use visibility::{is_visible, set_drop_hover, set_visible, slots_changed};
