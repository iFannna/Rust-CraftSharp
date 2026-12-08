use super::*;

/// 像素裁剪区，`right`/`bottom` 为开区间
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clip {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
    clip: Option<Clip>,
}

impl Frame {
    pub fn new(width: u32, height: u32) -> Self {
        Frame {
            width: width.max(1),
            height: height.max(1),
            pixels: vec![0; (width.max(1) * height.max(1)) as usize],
            clip: None,
        }
    }

    /// 只允许绘制到该区域；`None` 恢复整帧
    pub fn set_clip(&mut self, clip: Option<Clip>) {
        self.clip = clip;
    }

    fn visible(&self) -> Clip {
        let full = Clip {
            left: 0,
            top: 0,
            right: self.width as i32,
            bottom: self.height as i32,
        };
        match self.clip {
            None => full,
            Some(clip) => {
                let bounds = Clip {
                    left: clip.left.max(full.left),
                    top: clip.top.max(full.top),
                    right: clip.right.min(full.right),
                    bottom: clip.bottom.min(full.bottom),
                };
                if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
                    Clip {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    }
                } else {
                    bounds
                }
            }
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        let clip = self.visible();
        x >= clip.left && x < clip.right && y >= clip.top && y < clip.bottom
    }

    /// 区域是否与当前裁剪区相交，用来跳过与脏区无关的昂贵绘制
    pub fn touches(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        let clip = self.visible();
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        left < clip.right && right > clip.left && top < clip.bottom && bottom > clip.top
    }

    pub fn clear(&mut self) {
        let clip = self.visible();
        for y in clip.top..clip.bottom {
            let start = (y as u32 * self.width + clip.left as u32) as usize;
            self.pixels[start..start + (clip.right - clip.left) as usize].fill(0);
        }
    }

    /// 源-over 合成，坐标四边取整，和 Canvas 的 drawImage 行为一致。
    pub fn draw(&mut self, sprite: &Sprite, x: f32, y: f32, width: f32, height: f32) {
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let draw_width = (right - left).max(1);
        let draw_height = (bottom - top).max(1);
        if sprite.width == 0 || sprite.height == 0 {
            return;
        }
        let clip = self.visible();

        // 同尺寸时省掉逐像素的缩放换算，图标按原尺寸绘制时走这条路径
        if sprite.width == draw_width as u32 && sprite.height == draw_height as u32 {
            let x0 = left.max(clip.left);
            let x1 = right.min(clip.right);
            let y0 = top.max(clip.top);
            let y1 = bottom.min(clip.bottom);
            if x1 <= x0 || y1 <= y0 {
                return;
            }
            let stride = self.width as usize;
            let sprite_stride = sprite.width as usize;
            for dy in y0..y1 {
                let src_row = (dy - top) as usize * sprite_stride;
                let dst_row = dy as usize * stride;
                for dx in x0..x1 {
                    let color = sprite.pixels[src_row + (dx - left) as usize];
                    if color != 0 {
                        blend(&mut self.pixels[dst_row + dx as usize], color);
                    }
                }
            }
            return;
        }

        let row_start = (clip.top - top).clamp(0, draw_height) as usize;
        let row_end = (clip.bottom - top).clamp(0, draw_height) as usize;
        let col_start = (clip.left - left).clamp(0, draw_width) as usize;
        let col_end = (clip.right - left).clamp(0, draw_width) as usize;
        for row in row_start..row_end {
            let dy = top + row as i32;
            let sy = (row as u32 * sprite.height / draw_height as u32).min(sprite.height - 1);
            for col in col_start..col_end {
                let dx = left + col as i32;
                let sx = (col as u32 * sprite.width / draw_width as u32).min(sprite.width - 1);
                let color = sprite.pixels[(sy * sprite.width + sx) as usize];
                if color == 0 {
                    continue;
                }
                blend(
                    &mut self.pixels[(dy as u32 * self.width + dx as u32) as usize],
                    color,
                );
            }
        }
    }

    /// 只绘制精灵源矩形内的像素，扩展到目标矩形；进度条按比例裁剪用
    pub fn draw_part(
        &mut self,
        sprite: &Sprite,
        src: (u32, u32, u32, u32),
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) {
        let (mut sx, mut sy, mut sw, mut sh) = src;
        if sw == 0 || sh == 0 || sprite.width == 0 || sprite.height == 0 {
            return;
        }
        sx = sx.min(sprite.width);
        sy = sy.min(sprite.height);
        sw = sw.min(sprite.width - sx);
        sh = sh.min(sprite.height - sy);
        if sw == 0 || sh == 0 {
            return;
        }
        let clip = self.visible();
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let draw_width = (right - left).max(1);
        let draw_height = (bottom - top).max(1);
        for row in 0..draw_height {
            let dy = top + row;
            if dy < clip.top || dy >= clip.bottom {
                continue;
            }
            let src_y = sy + row as u32 * sh / draw_height as u32;
            for col in 0..draw_width {
                let dx = left + col;
                if dx < clip.left || dx >= clip.right {
                    continue;
                }
                let src_x = sx + col as u32 * sw / draw_width as u32;
                let color = sprite.pixels[(src_y * sprite.width + src_x) as usize];
                if color == 0 {
                    continue;
                }
                blend(
                    &mut self.pixels[(dy as u32 * self.width + dx as u32) as usize],
                    color,
                );
            }
        }
    }

    /// 水平翻转绘制，右副手槽用。
    pub fn draw_mirrored(&mut self, sprite: &Sprite, x: f32, y: f32, width: f32, height: f32) {
        let clip = self.visible();
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let draw_width = (right - left).max(1);
        let draw_height = (bottom - top).max(1);
        if sprite.width == 0 || sprite.height == 0 {
            return;
        }

        for row in 0..draw_height {
            let dy = top + row;
            if dy < clip.top || dy >= clip.bottom {
                continue;
            }
            let sy = (row as u32 * sprite.height / draw_height as u32).min(sprite.height - 1);
            for col in 0..draw_width {
                let dx = left + col;
                if dx < clip.left || dx >= clip.right {
                    continue;
                }
                let mirrored = draw_width as u32 - 1 - col as u32;
                let sx = (mirrored * sprite.width / draw_width as u32).min(sprite.width - 1);
                let color = sprite.pixels[(sy * sprite.width + sx) as usize];
                if color == 0 {
                    continue;
                }
                blend(
                    &mut self.pixels[(dy as u32 * self.width + dx as u32) as usize],
                    color,
                );
            }
        }
    }

    /// 按不透明度绘制，用于剪切态格子。
    pub fn draw_alpha(
        &mut self,
        sprite: &Sprite,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        alpha: u32,
    ) {
        let clip = self.visible();
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let draw_width = (right - left).max(1);
        let draw_height = (bottom - top).max(1);
        if sprite.width == 0 || sprite.height == 0 {
            return;
        }

        for row in 0..draw_height {
            let dy = top + row;
            if dy < clip.top || dy >= clip.bottom {
                continue;
            }
            let sy = (row as u32 * sprite.height / draw_height as u32).min(sprite.height - 1);
            for col in 0..draw_width {
                let dx = left + col;
                if dx < clip.left || dx >= clip.right {
                    continue;
                }
                let sx = (col as u32 * sprite.width / draw_width as u32).min(sprite.width - 1);
                let color = sprite.pixels[(sy * sprite.width + sx) as usize];
                if color == 0 {
                    continue;
                }
                let a = color >> 24;
                let scaled = (a * alpha / 255) << 24
                    | ((color >> 16 & 0xff) * alpha / 255) << 16
                    | ((color >> 8 & 0xff) * alpha / 255) << 8
                    | ((color & 0xff) * alpha / 255);
                blend(
                    &mut self.pixels[(dy as u32 * self.width + dx as u32) as usize],
                    scaled,
                );
            }
        }
    }

    /// 按整条宽度映射源坐标，只画到裁剪线为止。
    /// 不改变行跨距，进度不足时也不会错位。
    pub fn draw_column_clipped(
        &mut self,
        sprite: &Sprite,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        clip_right: f32,
    ) {
        let clip = self.visible();
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let draw_width = (right - left).max(1);
        let draw_height = (bottom - top).max(1);
        let limit = clip_right.round() as i32;
        if sprite.width == 0 || sprite.height == 0 {
            return;
        }

        for row in 0..draw_height {
            let dy = top + row;
            if dy < clip.top || dy >= clip.bottom {
                continue;
            }
            let sy = (row as u32 * sprite.height / draw_height as u32).min(sprite.height - 1);
            for col in 0..draw_width {
                let dx = left + col;
                if dx >= limit {
                    break;
                }
                if dx < clip.left || dx >= clip.right {
                    continue;
                }
                let sx = (col as u32 * sprite.width / draw_width as u32).min(sprite.width - 1);
                let color = sprite.pixels[(sy * sprite.width + sx) as usize];
                if color == 0 {
                    continue;
                }
                blend(
                    &mut self.pixels[(dy as u32 * self.width + dx as u32) as usize],
                    color,
                );
            }
        }
    }

    /// 用半透明色铺满矩形，悬停蒙版用。
    pub fn fill(&mut self, x: f32, y: f32, width: f32, height: f32, color: u32) {
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let clip = self.visible();
        for dy in top.max(clip.top)..bottom.min(clip.bottom) {
            for dx in left.max(clip.left)..right.min(clip.right) {
                blend(
                    &mut self.pixels[(dy as u32 * self.width + dx as u32) as usize],
                    color,
                );
            }
        }
    }

    /// 从源图指定区域取样，缩放绘制到目标区域，九宫格边角用。
    pub fn draw_source(
        &mut self,
        sprite: &Sprite,
        source_x: u32,
        source_y: u32,
        source_width: u32,
        source_height: u32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) {
        if source_width == 0 || source_height == 0 || sprite.width == 0 {
            return;
        }
        let left = x.round() as i32;
        let top = y.round() as i32;
        let right = (x + width).round() as i32;
        let bottom = (y + height).round() as i32;
        let draw_width = (right - left).max(1);
        let draw_height = (bottom - top).max(1);

        // 预计算源坐标：窗口底图/提示框九宫格的缩放绘制是逐帧热点，避免每像素整数乘除。
        let sx_table: Vec<u32> = (0..draw_width)
            .map(|col| {
                source_x + (col as u32 * source_width / draw_width as u32).min(source_width - 1)
            })
            .collect();
        let sy_table: Vec<u32> = (0..draw_height)
            .map(|row| {
                source_y + (row as u32 * source_height / draw_height as u32).min(source_height - 1)
            })
            .collect();
        let stride = self.width as usize;
        let sprite_stride = sprite.width as usize;
        let clip = self.visible();
        // 只遍历裁剪区覆盖的行列，局部重绘的代价与脏区面积成正比
        let row_start = (clip.top - top).clamp(0, draw_height) as usize;
        let row_end = (clip.bottom - top).clamp(0, draw_height) as usize;
        let col_start = (clip.left - left).clamp(0, draw_width) as usize;
        let col_end = (clip.right - left).clamp(0, draw_width) as usize;
        for row in row_start..row_end {
            let sy = sy_table[row];
            if sy >= sprite.height {
                continue;
            }
            let dy = top + row as i32;
            let src_row = sy as usize * sprite_stride;
            let dst_row = dy as usize * stride;
            for col in col_start..col_end {
                let sx = sx_table[col];
                if sx >= sprite.width {
                    continue;
                }
                let color = sprite.pixels[src_row + sx as usize];
                if color == 0 {
                    continue;
                }
                blend(
                    &mut self.pixels[dst_row + (left + col as i32) as usize],
                    color,
                );
            }
        }
    }
}
