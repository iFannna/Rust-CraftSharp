//! 文件拖放：OLE 拖放目标统一接管窗口，提供系统缩略图与落点判定，
//! 并提供把格子文件拖出到资源管理器的拖放源。

#![allow(non_snake_case)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Deserialize;
use tauri::AppHandle;

const S_OK: i32 = 0;
const CLSCTX_INPROC_SERVER: u32 = 1;
const DROPEFFECT_NONE: u32 = 0;
const DROPEFFECT_COPY: u32 = 1;
const CF_HDROP: u16 = 15;
const DVASPECT_CONTENT: u32 = 1;
const TYMED_HGLOBAL: u32 = 1;
const DRAGDROP_S_DROP: i32 = 0x0004_0100;
const DRAGDROP_S_CANCEL: i32 = 0x0004_0101;
const DRAGDROP_S_USEDEFAULTCURSORS: i32 = 0x0004_0102;
const MK_LBUTTON: u32 = 0x0001;
const MK_RBUTTON: u32 = 0x0002;
const VK_LBUTTON: i32 = 0x01;
const VK_RBUTTON: i32 = 0x02;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

const IID_UNKNOWN: Guid = Guid {
    d1: 0,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_DROP_TARGET: Guid = Guid {
    d1: 0x0000_0122,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_DROP_SOURCE: Guid = Guid {
    d1: 0x0000_0121,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_DATA_OBJECT: Guid = Guid {
    d1: 0x0000_010E,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_SHELL_FOLDER: Guid = Guid {
    d1: 0x0002_14E6,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_DROP_TARGET_HELPER: Guid = Guid {
    d1: 0x4657_278B,
    d2: 0x411B,
    d3: 0x11D2,
    d4: [0x83, 0x9A, 0x00, 0xC0, 0x4F, 0xD9, 0x18, 0xD0],
};
// 拖拽图像与落点缩略图由同一个类实现，按 IID 取到不同接口
const CLSID_DRAG_DROP_HELPER: Guid = Guid {
    d1: 0x4657_278A,
    d2: 0x411B,
    d3: 0x11D2,
    d4: [0x83, 0x9A, 0x00, 0xC0, 0x4F, 0xD9, 0x18, 0xD0],
};
const IID_DRAG_SOURCE_HELPER: Guid = Guid {
    d1: 0xDE5B_F786,
    d2: 0x477A,
    d3: 0x11D2,
    d4: [0x83, 0x9D, 0x00, 0xC0, 0x4F, 0xD9, 0x18, 0xD0],
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PointL {
    x: i32,
    y: i32,
}

#[repr(C)]
struct FormatEtc {
    cf_format: u16,
    ptd: *mut c_void,
    dw_aspect: u32,
    lindex: i32,
    tymed: u32,
}

#[repr(C)]
#[derive(Default)]
struct StgMedium {
    tymed: u32,
    data: *mut c_void,
    unk: *mut c_void,
}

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

type HoverHandler = Arc<dyn Fn(&str, Option<&str>) + Send + Sync>;

fn hover_handler() -> &'static Mutex<Option<HoverHandler>> {
    static HANDLER: OnceLock<Mutex<Option<HoverHandler>>> = OnceLock::new();
    HANDLER.get_or_init(|| Mutex::new(None))
}

/// 拖入过程中命中的区域变化时回调，None 表示离开当前窗口。
pub fn set_hover_handler(handler: impl Fn(&str, Option<&str>) + Send + Sync + 'static) {
    *hover_handler()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(handler));
}

fn report_hover(label: &str, zone: Option<&str>) {
    let handler = hover_handler()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    if let Some(handler) = handler {
        handler(label, zone);
    }
}

/// 拖出结果：是否落地、落在哪个窗口与区域、是否落回发起拖出的原格子。
/// `handled` 表示数据已由 Rust 在落点处一次搬移，发起方不要再次清空格子。
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DragResult {
    pub dropped: bool,
    pub window: Option<String>,
    pub zone: Option<String>,
    pub same_source: bool,
    pub handled: bool,
}

/// 本次拖出的来源（窗口标签、格子 id），只用于识别落回原格子。
fn drag_source() -> &'static Mutex<Option<(String, String)>> {
    static SOURCE: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
    SOURCE.get_or_init(|| Mutex::new(None))
}

/// 拖出过程中最后一次在我们自己窗口里的落点。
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

/// 一个顶层窗口可能注册多个拖放目标，接受区域按窗口标签共享。
fn zones() -> &'static Mutex<HashMap<String, Arc<Mutex<Vec<Zone>>>>> {
    static ZONES: OnceLock<Mutex<HashMap<String, Arc<Mutex<Vec<Zone>>>>>> = OnceLock::new();
    ZONES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 取窗口的接受区域容器，注册与下发共用同一份，先到先创建。
fn zone_slot(label: &str) -> Arc<Mutex<Vec<Zone>>> {
    let mut map = zones().lock().unwrap_or_else(|error| error.into_inner());
    map.entry(label.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(Vec::new())))
        .clone()
}

/// 更新某个窗口的接受区域，窗口尚未注册时也会保留，注册时接上。
pub fn set_zones(label: &str, list: Vec<Zone>) {
    let slot = zone_slot(label);
    *slot.lock().unwrap_or_else(|error| error.into_inner()) = list;
}

#[repr(C)]
struct DropTarget {
    vtbl: *const DropTargetVtbl,
    refs: AtomicU32,
    app: AppHandle,
    label: String,
    /// 顶层窗口，客户端坐标换算与缩略图定位都以它为基准
    window: isize,
    zones: Arc<Mutex<Vec<Zone>>>,
    entered: AtomicBool,
    hover: Mutex<Option<String>>,
    helper: Mutex<Option<isize>>,
}

#[repr(C)]
struct DropTargetVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    drag_enter: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, PointL, *mut u32) -> i32,
    drag_over: unsafe extern "system" fn(*mut c_void, u32, PointL, *mut u32) -> i32,
    drag_leave: unsafe extern "system" fn(*mut c_void) -> i32,
    drop: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, PointL, *mut u32) -> i32,
}

/// 方法顺序按 shobjidl.h：DragEnter、DragLeave、DragOver、Drop、Show
#[repr(C)]
struct DropTargetHelperVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    drag_enter:
        unsafe extern "system" fn(*mut c_void, isize, *mut c_void, *const PointL, u32) -> i32,
    drag_leave: unsafe extern "system" fn(*mut c_void) -> i32,
    drag_over: unsafe extern "system" fn(*mut c_void, *const PointL, u32) -> i32,
    drop: unsafe extern "system" fn(*mut c_void, *mut c_void, *const PointL, u32) -> i32,
    show: unsafe extern "system" fn(*mut c_void, i32) -> i32,
}

/// 只用到 IDataObject 的 GetData。
#[repr(C)]
struct DataObjectVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_data: unsafe extern "system" fn(*mut c_void, *const FormatEtc, *mut StgMedium) -> i32,
    get_data_here: unsafe extern "system" fn(*mut c_void, *const FormatEtc, *mut StgMedium) -> i32,
    query_get_data: unsafe extern "system" fn(*mut c_void, *const FormatEtc) -> i32,
}

#[repr(C)]
struct DropSource {
    vtbl: *const DropSourceVtbl,
    refs: AtomicU32,
    /// 首次查询时按键已经抬起说明是误触发，直接取消避免凭空落一份文件
    armed: AtomicBool,
}

#[repr(C)]
struct DropSourceVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    query_continue_drag: unsafe extern "system" fn(*mut c_void, i32, u32) -> i32,
    give_feedback: unsafe extern "system" fn(*mut c_void, u32) -> i32,
}

#[repr(C)]
struct DragSourceHelperVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    initialize_from_bitmap:
        unsafe extern "system" fn(*mut c_void, *const ShDragImage, *mut c_void) -> i32,
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct ShDragImage {
    size: Size,
    offset: PointL,
    image: isize,
    color_key: u32,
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
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

mod install;
mod source;
mod target;
#[cfg(test)]
mod tests;

pub use install::{install, install_all};
pub use source::begin_file_drag;

#[link(name = "ole32")]
extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> i32;
    fn OleUninitialize();
    fn CoCreateInstance(
        class: *const Guid,
        outer: *mut c_void,
        context: u32,
        iid: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
    fn CoTaskMemFree(ptr: *mut c_void);
    fn ReleaseStgMedium(medium: *mut StgMedium);
    fn RegisterDragDrop(hwnd: isize, target: *mut c_void) -> i32;
    fn RevokeDragDrop(hwnd: isize) -> i32;
    fn DoDragDrop(data: *mut c_void, source: *mut c_void, effects: u32, out: *mut u32) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn DragQueryFileW(drop: isize, file: u32, buffer: *mut u16, size: u32) -> u32;
    fn SHParseDisplayName(
        name: *const u16,
        attributes: *mut c_void,
        pidl: *mut *mut c_void,
        flags: u32,
        eaten: *mut u32,
    ) -> i32;
    fn SHCreateDataObject(
        folder: *mut c_void,
        count: u32,
        items: *const *mut c_void,
        inner: *mut c_void,
        iid: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
    fn SHBindToParent(
        pidl: *const c_void,
        iid: *const Guid,
        out: *mut *mut c_void,
        child: *mut *mut c_void,
    ) -> i32;
    fn SHGetIDListFromObject(object: *mut c_void, pidl: *mut *mut c_void) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn EnumChildWindows(
        hwnd: isize,
        callback: Option<unsafe extern "system" fn(isize, isize) -> i32>,
        context: isize,
    ) -> i32;
    fn ScreenToClient(hwnd: isize, point: *mut PointL) -> i32;
    fn GetAsyncKeyState(key: i32) -> i16;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(
        dc: isize,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: isize,
        offset: u32,
    ) -> isize;
    fn DeleteObject(object: isize) -> i32;
}
