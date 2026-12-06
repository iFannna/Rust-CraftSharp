//! X11 文件拖放：XDND 目标端与拖出源端。
//! 自有窗口之间的拖放直接在本地完成，外部目标才走完整 XDND 协议。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Deserialize;
use tauri::AppHandle;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, KeyButMask, PropMode,
    SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass, SELECTION_NOTIFY_EVENT,
};
use x11rb::protocol::Event as XEvent;
use x11rb::rust_connection::RustConnection;

use crate::hud::sprite::{self, Sprite};

mod source;
mod target;

pub use source::{begin_file_drag, install_all};
pub use target::install;

const VERSION: u32 = 5;
const DATA_PROP: &str = "CRAFTSHARP_DRAG_DATA";
const TIME_PROP: &str = "CRAFTSHARP_DRAG_TIME";
const DRAG_OWNER: &str = "dragdrop";

/// 拖放接受区域，坐标为窗口客户区物理像素。
#[derive(Clone, Deserialize)]
pub struct Zone {
    pub id: String,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Zone {
    fn hit(&self, x: f64, y: f64) -> bool {
        x >= self.left
            && x <= self.left + self.width
            && y >= self.top
            && y <= self.top + self.height
    }
}

/// 拖放结果，语义与 Windows 端一致。
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DragResult {
    pub dropped: bool,
    pub window: Option<String>,
    pub zone: Option<String>,
    pub same_source: bool,
    pub handled: bool,
}

type HoverHandler = Arc<dyn Fn(&str, Option<&str>) + Send + Sync>;

fn hover_handler() -> &'static Mutex<Option<HoverHandler>> {
    static HANDLER: OnceLock<Mutex<Option<HoverHandler>>> = OnceLock::new();
    HANDLER.get_or_init(|| Mutex::new(None))
}

pub fn set_hover_handler(handler: impl Fn(&str, Option<&str>) + Send + Sync + 'static) {
    *hover_handler()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(handler));
}

/// 悬停回调必须在主线程执行，窗口状态是 thread_local。
fn report_hover(label: &str, zone: Option<&str>) {
    let handler = hover_handler()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    if let Some(handler) = handler {
        handler(label, zone);
    }
}

fn drag_source() -> &'static Mutex<Option<(String, String)>> {
    static SOURCE: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
    SOURCE.get_or_init(|| Mutex::new(None))
}

fn last_drop() -> &'static Mutex<Option<(String, String, bool, bool)>> {
    static DROP: OnceLock<Mutex<Option<(String, String, bool, bool)>>> = OnceLock::new();
    DROP.get_or_init(|| Mutex::new(None))
}

fn drag_source_pair() -> Option<(String, String)> {
    drag_source()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

fn is_drag_source(label: &str, zone: &str) -> bool {
    let source = drag_source()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    matches!(source.as_ref(), Some((source_label, source_zone)) if source_label == label && source_zone == zone)
}

/// 接受区域按窗口标签共享，注册与下发共用同一份。
fn zones() -> &'static Mutex<HashMap<String, Arc<Mutex<Vec<Zone>>>>> {
    static ZONES: OnceLock<Mutex<HashMap<String, Arc<Mutex<Vec<Zone>>>>>> = OnceLock::new();
    ZONES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn zone_slot(label: &str) -> Arc<Mutex<Vec<Zone>>> {
    let mut map = zones().lock().unwrap_or_else(|error| error.into_inner());
    map.entry(label.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(Vec::new())))
        .clone()
}

pub fn set_zones(label: &str, list: Vec<Zone>) {
    let slot = zone_slot(label);
    *slot.lock().unwrap_or_else(|error| error.into_inner()) = list;
}

/// 点击穿透的浮层不参与目标解析，避免拖拽图标挡住指针下的真实窗口。
fn helpers() -> &'static Mutex<HashSet<Window>> {
    static HELPERS: OnceLock<Mutex<HashSet<Window>>> = OnceLock::new();
    HELPERS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub fn register_helper(win: Window) {
    helpers()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(win);
}

/// 已安装拖放目标的本应用窗口，标签用于查接受区域与悬停反馈。
fn targets() -> &'static Mutex<HashMap<Window, String>> {
    static TARGETS: OnceLock<Mutex<HashMap<Window, String>>> = OnceLock::new();
    TARGETS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn local_label(win: Window) -> Option<String> {
    targets()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&win)
        .cloned()
}

#[derive(Clone, Copy)]
struct Atoms {
    aware: u32,
    enter: u32,
    position: u32,
    status: u32,
    leave: u32,
    drop: u32,
    finished: u32,
    selection: u32,
    type_list: u32,
    uri_list: u32,
    copy: u32,
    targets: u32,
    data: u32,
    time: u32,
}

fn atoms(conn: &RustConnection) -> Option<&'static Atoms> {
    static ATOMS: OnceLock<Option<Atoms>> = OnceLock::new();
    ATOMS
        .get_or_init(|| {
            let intern = |name: &str| {
                conn.intern_atom(false, name.as_bytes())
                    .ok()?
                    .reply()
                    .ok()
                    .map(|r| r.atom)
            };
            Some(Atoms {
                aware: intern("XdndAware")?,
                enter: intern("XdndEnter")?,
                position: intern("XdndPosition")?,
                status: intern("XdndStatus")?,
                leave: intern("XdndLeave")?,
                drop: intern("XdndDrop")?,
                finished: intern("XdndFinished")?,
                selection: intern("XdndSelection")?,
                type_list: intern("XdndTypeList")?,
                uri_list: intern("text/uri-list")?,
                copy: intern("XdndActionCopy")?,
                targets: intern("TARGETS")?,
                data: intern(DATA_PROP)?,
                time: intern(TIME_PROP)?,
            })
        })
        .as_ref()
}
