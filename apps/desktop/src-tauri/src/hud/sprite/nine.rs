use super::*;

/// 九宫格贴图：四角不拉伸，边单向拉伸，中心双向拉伸。
pub fn draw_nine_slice(
    frame: &mut Frame,
    sprite: &Sprite,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    source_border: u32,
    target_border: u32,
) {
    let border = source_border;
    if border == 0 || sprite.width <= border * 2 || sprite.height <= border * 2 {
        return;
    }
    let target = target_border.max(1);
    if width < (target * 2) as f32 || height < (target * 2) as f32 {
        return;
    }

    let source_x = [0, border, sprite.width - border];
    let source_w = [border, sprite.width - border * 2, border];
    let target_x = [x, x + target as f32, x + width - target as f32];
    let target_w = [target as f32, width - (target * 2) as f32, target as f32];

    let source_y = [0, border, sprite.height - border];
    let source_h = [border, sprite.height - border * 2, border];
    let target_y = [y, y + target as f32, y + height - target as f32];
    let target_h = [target as f32, height - (target * 2) as f32, target as f32];

    for row in 0..3 {
        for column in 0..3 {
            frame.draw_source(
                sprite,
                source_x[column],
                source_y[row],
                source_w[column],
                source_h[row],
                target_x[column],
                target_y[row],
                target_w[column],
                target_h[row],
            );
        }
    }
}

pub fn draw_nine_slice_gui(
    frame: &mut Frame,
    sprite: &Sprite,
    declared_w: u32,
    declared_h: u32,
    border: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    unit: f32,
    stretch_inner: bool,
) {
    if width <= 0.0 || height <= 0.0 || declared_w == 0 || declared_h == 0 {
        return;
    }
    let b = border as f32;
    let bw = (b * unit).min(width * 0.5).floor().max(0.0);
    let bh = (b * unit).min(height * 0.5).floor().max(0.0);
    let xs = [x, x + bw, x + width - bw];
    let xw = [bw, width - bw * 2.0, bw];
    let ys = [y, y + bh, y + height - bh];
    let yh = [bh, height - bh * 2.0, bh];
    let src_x = [0.0, b, declared_w as f32 - b];
    let src_w = [b, declared_w as f32 - b * 2.0, b];
    let src_y = [0.0, b, declared_h as f32 - b];
    let src_h = [b, declared_h as f32 - b * 2.0, b];
    let scale_x = sprite.width as f32 / declared_w as f32;
    let scale_y = sprite.height as f32 / declared_h as f32;
    for row in 0..3 {
        if yh[row] <= 0.0 {
            continue;
        }
        for column in 0..3 {
            if xw[column] <= 0.0 {
                continue;
            }
            let dx0 = xs[column].round() as i32;
            let dy0 = ys[row].round() as i32;
            let dx1 = (xs[column] + xw[column]).round() as i32;
            let dy1 = (ys[row] + yh[row]).round() as i32;
            let segw = (xw[column] / unit).max(1.0);
            let segh = (yh[row] / unit).max(1.0);
            let tile = row == 1 && column == 1 && !stretch_inner;
            for py in dy0..dy1 {
                let local_y = (py as f32 + 0.5 - ys[row]) / unit;
                let sy_declared = if tile {
                    src_y[row] + local_y.rem_euclid(src_h[row].max(1.0))
                } else {
                    src_y[row] + local_y / segh * src_h[row]
                };
                let sy = (sy_declared * scale_y)
                    .floor()
                    .clamp(0.0, sprite.height as f32 - 1.0) as u32;
                for px in dx0..dx1 {
                    let local_x = (px as f32 + 0.5 - xs[column]) / unit;
                    let sx_declared = if tile {
                        src_x[column] + local_x.rem_euclid(src_w[column].max(1.0))
                    } else {
                        src_x[column] + local_x / segw * src_w[column]
                    };
                    let sx = (sx_declared * scale_x)
                        .floor()
                        .clamp(0.0, sprite.width as f32 - 1.0) as u32;
                    let color = sprite.pixels[(sy * sprite.width + sx) as usize];
                    if color >> 24 == 0 {
                        continue;
                    }
                    if frame.contains(px, py) {
                        blend(
                            &mut frame.pixels[(py as u32 * frame.width + px as u32) as usize],
                            color,
                        );
                    }
                }
            }
        }
    }
}
