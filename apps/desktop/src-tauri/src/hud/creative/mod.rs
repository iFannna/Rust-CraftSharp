mod animation;
pub(crate) mod data;
pub(crate) mod draw;
pub mod font;
pub(crate) mod layout;
pub(crate) mod screen;
pub(crate) mod special;

#[cfg(windows)]
mod win32;
#[cfg(target_os = "linux")]
mod x11;

use tauri::AppHandle;

pub use data::{Kind, Run};
pub use draw::{carried_frame_for, draw_tooltip, tooltip_size};

pub fn init(app: &AppHandle) {
    #[cfg(windows)]
    win32::init(app.clone());
    #[cfg(target_os = "linux")]
    x11::init(app.clone());
    std::thread::spawn(|| {
        let _ = data::get();
        font::load();
    });
}

/// 前端全局设置：3D 模型动画渲染帧率
pub fn set_animation_fps(value: Option<&str>) {
    animation::set(value);
}

/// 调试页按钮：打开/关闭创造物品栏。命令线程不一定是窗口线程，统一切回主线程执行。
pub fn toggle(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        win32::toggle(&handle);
        #[cfg(target_os = "linux")]
        x11::toggle(&handle);
    });
}

/// 读取设置里的界面语言：0=英文、1=中文（与内嵌数据顺序一致）。
pub(crate) fn language_index(app: &AppHandle) -> usize {
    let Some(text) = crate::settings::read(app) else {
        return 1;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return 1;
    };
    match value
        .pointer("/system/language")
        .and_then(|value| value.as_str())
    {
        Some(language) if language.to_ascii_lowercase().starts_with("en") => 0,
        _ => 1,
    }
}

/// 本地时间换算成 26.3 世界刻（0 = 06:00、6000 = 正午、18000 = 午夜）。
pub fn local_day_ticks() -> f32 {
    #[cfg(windows)]
    if let Some((hour, minute, second)) = crate::hud::win32::local_time() {
        return seconds_to_day_ticks(hour, minute, second);
    }
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() % 86400)
        .unwrap_or(0) as u32;
    seconds_to_day_ticks(seconds / 3600, seconds / 60 % 60, seconds % 60)
}

fn seconds_to_day_ticks(hour: u32, minute: u32, second: u32) -> f32 {
    let seconds = hour * 3600 + minute * 60 + second;
    let ticks = seconds as f32 * (24000.0 / 86400.0);
    (ticks + 18000.0) % 24000.0
}

pub fn local_date() -> (i32, u32, u32) {
    #[cfg(windows)]
    if let Some(date) = crate::hud::win32::local_date() {
        return date;
    }
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() / 86400)
        .unwrap_or(0) as i64;
    let (year, month, day) = civil_from_days(days + 719468);
    (year, month, day)
}

/// Howard Hinnant 的 days → 公历日期算法（与 Java `LocalDate` 一致）。
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}
