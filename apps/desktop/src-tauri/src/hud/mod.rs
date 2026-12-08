//! 原生状态栏：分层窗口一次提交位图与窗口几何，尺寸变化不经过合成器。

mod config;
pub(crate) mod dragicon;
mod draw;
pub(crate) mod embedded;
pub(crate) mod geom;
pub(crate) mod gui;
pub(crate) mod host;
mod input;
pub(crate) mod items;
pub mod item;
mod layout;
mod random;
#[cfg(windows)]
pub(crate) mod sound;
pub(crate) mod sprite;
mod text;
#[cfg(windows)]
mod win32;
mod window;

pub mod bossbar;
pub mod cache;
pub(crate) mod clipboard;
pub mod creative;
pub mod crosshair;
pub mod inventory;
pub mod overlay;
pub(crate) mod player;
pub(crate) mod resource;
pub mod selection;
pub mod tooltip;

pub use config::HudConfig;
pub use window::{
    apply, hidden_by_inventory, init, is_visible, set_drop_hover, set_hidden_by_inventory,
    set_visible, slots_changed,
};
