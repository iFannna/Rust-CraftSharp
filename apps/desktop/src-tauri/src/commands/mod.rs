//! 前端可调用的 Tauri 命令，按领域分组后统一导出。

mod app;
mod fs;
mod hud;
mod icon;
mod slots;
mod system;
mod wallpaper;

pub use app::*;
pub use fs::*;
pub use hud::*;
pub use icon::*;
pub use slots::*;
pub use system::*;
pub use wallpaper::*;
