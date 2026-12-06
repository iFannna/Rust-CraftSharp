//! 静态壁纸与显示器枚举：IDesktopWallpaper 按屏设置，Fill 位置写注册表，失败降级 SPI。

use std::path::Path;

use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub device_path: String,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub primary: bool,
    /// 物理像素到逻辑坐标的比例；仅 X11 窗口定位使用
    #[serde(skip)]
    #[cfg_attr(windows, allow(dead_code))]
    pub scale_factor: f64,
}

impl MonitorInfo {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// 枚举在场显示器；Linux 走 Tauri 后端，X11 与 Wayland 都能拿到
pub fn monitors(app: &AppHandle) -> Vec<MonitorInfo> {
    #[cfg(windows)]
    {
        let _ = app;
        monitors_native()
    }
    #[cfg(target_os = "linux")]
    {
        linux::monitors(app)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = app;
        Vec::new()
    }
}

/// Windows 动态壁纸内部直接取 COM 枚举，不依赖 Tauri 窗口
#[cfg(windows)]
pub fn monitors_native() -> Vec<MonitorInfo> {
    com::Desktop::new()
        .map(|desktop| desktop.monitors())
        .unwrap_or_default()
}

/// 各平台静态壁纸的最小能力描述：能否逐屏设置、能否跨屏拼接
pub fn per_monitor() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(target_os = "linux")]
    {
        linux::per_monitor()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}

/// 设置全部显示器为同一张图
pub fn apply(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        ensure_fill();
        if let Some(desktop) = com::Desktop::new() {
            let list = desktop.monitors();
            let mut applied = 0;
            for monitor in &list {
                if desktop.set(&monitor.device_path, path) {
                    applied += 1;
                }
            }
            if applied > 0 {
                return Ok(());
            }
        }
        return if set_global(path) {
            Ok(())
        } else {
            Err("设置壁纸失败".into())
        };
    }
    #[cfg(target_os = "linux")]
    {
        linux::apply(path)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = path;
        Err("当前平台未实现".into())
    }
}

/// 跨屏拼接：系统原生 spanned 一眼铺满全部屏幕，不能逐屏设置时使用
pub fn apply_span(source: &Path) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::apply_span(source)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = source;
        Err("当前平台未实现".into())
    }
}

/// 只设置指定显示器，COM 不可用时直接失败，避免误改所有屏幕
pub fn set_for(device_path: &str, path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let Some(desktop) = com::Desktop::new() else {
            return Err("无法访问桌面壁纸接口".into());
        };
        ensure_fill();
        if desktop.set(device_path, path) {
            Ok(())
        } else {
            Err(format!("显示器设置失败：{device_path}"))
        }
    }
    #[cfg(target_os = "linux")]
    {
        linux::set_for(device_path, path)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (device_path, path);
        Err("当前平台未实现".into())
    }
}

#[cfg(windows)]
fn ensure_fill() {
    use std::os::windows::ffi::OsStrExt;

    const HKEY_CURRENT_USER: isize = 0x8000_0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            key: isize,
            sub_key: *const u16,
            options: u32,
            desired: u32,
            result: *mut isize,
        ) -> i32;
        fn RegSetValueExW(
            key: isize,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            len: u32,
        ) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }

    fn wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    // SAFETY: 只写当前用户 Control Panel\Desktop 的两个字符串值；
    // Win11 上 SetPosition 返回 S_OK 却会异步改回 Fit，显示位置只能靠注册表维护
    unsafe {
        let sub_key = wide(r"Control Panel\Desktop");
        let mut key: isize = 0;
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return;
        }
        for (name, value) in [("WallpaperStyle", "10"), ("TileWallpaper", "0")] {
            let name = wide(name);
            let value = wide(value);
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr() as *const u8,
                (value.len() * 2) as u32,
            );
        }
        RegCloseKey(key);
    }
}

#[cfg(windows)]
fn set_global(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;

    const SPI_SETDESKWALLPAPER: u32 = 0x0014;
    const SPIF_UPDATEINIFILE: u32 = 0x01;
    const SPIF_SENDWININICHANGE: u32 = 0x02;

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            value: *mut std::ffi::c_void,
            flags: u32,
        ) -> i32;
    }

    let path: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: 传入以 NUL 结尾的路径，系统只读取
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            path.as_ptr() as *mut std::ffi::c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDWININICHANGE,
        ) != 0
    }
}

#[cfg(windows)]
mod com;

#[cfg(target_os = "linux")]
mod linux;
