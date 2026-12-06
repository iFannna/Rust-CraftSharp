//! MC GUI 缩放与通用矩形，全部以 26.3 `Window.calculateScale(0, false)` 为准。

/// 原版自动缩放的最小可用尺寸
pub const MIN_WIDTH: i32 = 320;
pub const MIN_HEIGHT: i32 = 240;

/// 一个 MC GUI 像素对应的物理像素数
pub fn scale(framebuffer_width: i32, framebuffer_height: i32) -> i32 {
    let mut scale = 1;
    while scale < framebuffer_width
        && scale < framebuffer_height
        && framebuffer_width / (scale + 1) >= MIN_WIDTH
        && framebuffer_height / (scale + 1) >= MIN_HEIGHT
    {
        scale += 1;
    }
    scale
}

/// 显示器物理尺寸换算成 GUI 像素尺寸
pub fn screen_size(width: i32, height: i32) -> (i32, i32) {
    let unit = scale(width, height);
    ((width + unit - 1) / unit, (height + unit - 1) / unit)
}

/// 原版 `(width - imageWidth) / 2` 居中，返回 GUI 像素偏移
pub fn center(area: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    ((area.0 - size.0) / 2, (area.1 - size.1) / 2)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_vanilla_auto_scale() {
        assert_eq!(scale(320, 240), 1);
        assert_eq!(scale(1366, 768), 3);
        assert_eq!(scale(1920, 1080), 4);
        assert_eq!(scale(2560, 1440), 6);
        assert_eq!(scale(3440, 1440), 6);
        assert_eq!(scale(3840, 2160), 9);
    }

    #[test]
    fn screen_size_uses_ceil() {
        assert_eq!(screen_size(1920, 1080), (480, 270));
        assert_eq!(screen_size(2560, 1440), (427, 240));
    }

    #[test]
    fn center_places_panel_like_vanilla() {
        assert_eq!(center((480, 270), (176, 166)), (152, 52));
        assert_eq!(center((427, 240), (195, 136)), (116, 52));
    }
}
