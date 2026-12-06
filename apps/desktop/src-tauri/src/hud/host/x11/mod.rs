//! X11 后端：ARGB 覆盖窗口、位图提交、输入形状与鼠标事件。
//! 首版覆盖 HUD 的显示、置底与指针交互，键盘与全局钩子后续接入。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::AppHandle;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as ShapeExt, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt,
    CreateGCAux, CreateWindowAux, EventMask, GrabMode, ImageFormat, InputFocus, PropMode,
    Rectangle, StackMode, VisualClass, Window, WindowClass,
};
use x11rb::protocol::Event as XEvent;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::hotkeys::keys::key_map;
use crate::hud::host::{Area, Event, Options, Point};
use crate::hud::sprite::Frame;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// 最近一次真实指针事件时间，激活弹窗时用作时间戳，避免被焦点抢占策略拒绝
static LAST_INPUT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn attach_app(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

pub fn last_input_time() -> u32 {
    LAST_INPUT.load(Ordering::Relaxed)
}

pub fn ticks() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0)
}

pub struct Host {
    conn: Arc<RustConnection>,
    win: Window,
    gc: u32,
    screen: usize,
    dispatch: fn(Event),
    app: AppHandle,
    click_through: bool,
    managed: bool,
    panel: bool,
    band: f32,
    size: (u16, u16),
    mask: Vec<Rectangle>,
    root: Window,
    timers: Mutex<HashMap<usize, Arc<AtomicBool>>>,
}

mod host;
mod protocol;

pub(crate) use protocol::restack_top;
