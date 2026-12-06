//! 文件拖放：Windows 走 OLE 拖放源/目标，Linux 走 XDND，其余平台空实现。

#[cfg(windows)]
mod win32;
#[cfg(windows)]
pub use win32::*;

#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
pub use x11::*;

#[cfg(not(any(windows, target_os = "linux")))]
mod noop;
#[cfg(not(any(windows, target_os = "linux")))]
pub use noop::*;
