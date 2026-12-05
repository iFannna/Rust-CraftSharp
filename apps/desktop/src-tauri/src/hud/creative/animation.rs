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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_values() {
        set(Some("60"));
        assert_eq!(fps(), 60);
        set(Some("144"));
        assert_eq!(fps(), 144);
        set(Some("unlimited"));
        assert_eq!(fps(), UNLIMITED);
        set(Some("vsync"));
        assert_eq!(fps(), VSYNC);
        set(Some("unknown"));
        assert_eq!(fps(), VSYNC);
        set(None);
        assert_eq!(fps(), VSYNC);
    }
}
