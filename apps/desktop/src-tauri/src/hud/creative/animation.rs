//! 3D 模型动画的全局渲染帧率设置

use std::sync::atomic::{AtomicU32, Ordering};

/// 跟随显示器刷新率
pub const VSYNC: u32 = 0;
/// 按渲染能力尽快出帧
pub const UNLIMITED: u32 = u32::MAX;

static FPS: AtomicU32 = AtomicU32::new(VSYNC);

/// 解析前端设置值，未知值回退垂直同步
pub fn set(value: Option<&str>) {
    FPS.store(
        match value.unwrap_or("vsync") {
            "60" => 60,
            "90" => 90,
            "120" => 120,
            "144" => 144,
            "unlimited" => UNLIMITED,
            _ => VSYNC,
        },
        Ordering::Relaxed,
    );
}

pub fn fps() -> u32 {
    FPS.load(Ordering::Relaxed)
}
