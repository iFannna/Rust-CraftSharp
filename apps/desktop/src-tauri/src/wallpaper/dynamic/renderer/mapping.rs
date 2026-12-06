use super::*;

pub(super) fn source_rect_for(
    frame_w: u32,
    frame_h: u32,
    width: i32,
    height: i32,
    transform: Option<Transform>,
) -> RECT {
    let rect = source_rect(
        frame_w as f64,
        frame_h as f64,
        width as f64,
        height as f64,
        transform.unwrap_or_default(),
    );
    RECT {
        left: rect.0.round().max(0.0) as i32,
        top: rect.1.round().max(0.0) as i32,
        right: (rect.0 + rect.2).round().min(frame_w as f64) as i32,
        bottom: (rect.1 + rect.3).round().min(frame_h as f64) as i32,
    }
}

/// 拼接模式：把虚拟桌面的可见区域映射到当前显示器对应的源像素
pub(super) fn span_source(
    frame_w: u32,
    frame_h: u32,
    monitor: Bounds,
    virtual_bounds: Bounds,
    transform: Option<Transform>,
) -> RECT {
    let vw = virtual_bounds.width().max(1) as f64;
    let vh = virtual_bounds.height().max(1) as f64;
    let (rx, ry, rw, _) = source_rect(
        frame_w as f64,
        frame_h as f64,
        vw,
        vh,
        transform.unwrap_or_default(),
    );
    let scale = (vw / rw.max(1.0)).max(f64::EPSILON);
    let ox = (monitor.left - virtual_bounds.left) as f64;
    let oy = (monitor.top - virtual_bounds.top) as f64;
    RECT {
        left: (rx + ox / scale).round().max(0.0) as i32,
        top: (ry + oy / scale).round().max(0.0) as i32,
        right: (rx + (ox + monitor.width() as f64) / scale)
            .round()
            .min(frame_w as f64) as i32,
        bottom: (ry + (oy + monitor.height() as f64) / scale)
            .round()
            .min(frame_h as f64) as i32,
    }
}
