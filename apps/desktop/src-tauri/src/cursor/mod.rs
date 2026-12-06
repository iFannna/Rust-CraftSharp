//! 光标分区：内置与导入光标方案、系统光标状态与应用。
//!
//! 应用时先把每个角色的文件落到 `applied` 目录，再写注册表方案并刷新，
//! 这样删除导入库或内置更新都不会影响系统当前正在使用的光标。

mod custom;
mod decode;
mod design;
mod encode;
mod export_dialog;
#[cfg(target_os = "linux")]
mod linux;
mod pack;
#[cfg(windows)]
mod registry;
mod render;
mod roles;
mod xcursor;
mod zip;

pub(crate) mod apply;
pub(crate) mod catalog;
pub(crate) mod import;
pub(crate) mod preview;
pub(crate) mod storage;
#[cfg(all(test, windows))]
mod tests;
mod util;

pub use apply::cursor_restore_default;
#[cfg(windows)]
pub use util::retarget;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use decode::PreviewFrame;
use design::{CustomPack, Design};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// builtin:<pack>/<role>、pack:<pack>/<role> 或 file:<id>
    pub key: String,
    pub frames: Vec<PreviewFrame>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackView {
    pub id: String,
    pub name: String,
    pub source: &'static str,
    pub preview: Vec<PreviewFrame>,
    pub roles: BTreeMap<String, Candidate>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub id: String,
    pub role: String,
    pub name: String,
    pub frames: Vec<PreviewFrame>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub supported: bool,
    pub roles: Vec<&'static str>,
    pub packs: Vec<PackView>,
    pub files: Vec<FileView>,
    /// Windows 默认方案每角色的预览，供「系统默认」选项使用
    pub defaults: BTreeMap<String, Vec<PreviewFrame>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleState {
    pub id: &'static str,
    pub frames: Vec<PreviewFrame>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderView {
    pub frames: Vec<PreviewFrame>,
    pub tip: Option<(f32, f32)>,
    pub hotspot_opaque: bool,
    /// 图标未旋转时的半宽、半高，相对画布边长
    pub bounds: (f32, f32),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpriteView {
    pub width: u32,
    pub height: u32,
    /// 原始 RGBA 字节的 base64
    pub pixels: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFile {
    pub name: String,
    pub data_base64: String,
}

const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_PACK_BYTES: usize = 24 * 1024 * 1024;
const MAX_ENTRIES: usize = 64;
