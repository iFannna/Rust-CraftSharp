use super::*;

pub(super) fn tooltip_key(lines: &[Vec<data::Run>], lang: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    lang.hash(&mut hasher);
    for line in lines {
        for run in line {
            run.text.hash(&mut hasher);
            run.color.hash(&mut hasher);
        }
    }
    hasher.finish()
}

pub(super) fn refresh_tooltip(window: &mut CreativeWindow) {
    let content = TooltipContent {
        revision: window.screen.revision,
        hover: window.screen.hover,
        hover_tab: window.screen.hover_tab,
        carried: window.screen.menu.carried.is_some(),
        advanced: window.screen.advanced,
        lang: window.screen.lang,
    };
    if window
        .tooltip_cache
        .as_ref()
        .map(|cache| cache.content != content)
        .unwrap_or(true)
    {
        match window.screen.tooltip() {
            Some(lines) => {
                let size = draw::tooltip_size(&lines);
                let key = tooltip_key(&lines, window.screen.lang);
                window.tooltip_cache = Some(TooltipCache {
                    content,
                    lines,
                    size,
                    key,
                });
            }
            None => window.tooltip_cache = None,
        }
    }
    let Some(cache) = &window.tooltip_cache else {
        hide_tooltip(window);
        return;
    };
    let unit = window.layout.unit();
    let (text_width, text_height) = cache.size;
    let monitor = w::monitor_rect(window.hwnd);
    let gui_width = ((monitor.right - monitor.left) as f32 / unit).ceil();
    let gui_height = ((monitor.bottom - monitor.top) as f32 / unit).ceil();
    // 本窗口左上角在屏幕 GUI 坐标中的位置；鼠标换算成屏幕 GUI 坐标。
    let origin_x = (window.rect.0 - monitor.left) as f32 / unit;
    let origin_y = (window.rect.1 - monitor.top) as f32 / unit;
    let mouse_gui_x = origin_x + window.screen.mouse.0 / unit;
    let mouse_gui_y = origin_y + window.screen.mouse.1 / unit;
    // DefaultTooltipPositioner：文本锚点 (mouse+12, mouse-12)，越界翻转。
    let mut anchor_x = mouse_gui_x + 12.0;
    let mut anchor_y = mouse_gui_y - 12.0;
    if anchor_x + text_width > gui_width {
        anchor_x = (mouse_gui_x - 12.0 - text_width).max(4.0);
    }
    if anchor_y + text_height + 3.0 > gui_height {
        anchor_y = gui_height - (text_height + 3.0);
    }
    let box_x = anchor_x - 12.0;
    let box_y = anchor_y - 12.0;
    let pixel_width = ((text_width + 24.0) * unit).ceil().max(1.0) as u32;
    let pixel_height = ((text_height + 24.0) * unit).ceil().max(1.0) as u32;
    let content_changed = window.tooltip.size != (pixel_width, pixel_height)
        || window.tooltip.frame.is_none()
        || window.tooltip_key != cache.key;
    if content_changed {
        let mut frame = Frame::new(pixel_width, pixel_height);
        draw::draw_tooltip(&mut frame, &cache.lines, unit);
        window.tooltip.frame = Some(frame);
        window.tooltip.size = (pixel_width, pixel_height);
        window.tooltip.dib = None;
        window.tooltip_key = cache.key;
    }
    if window.tooltip.dib.is_none() {
        window.tooltip.dib = Dib::new(pixel_width, pixel_height);
    }
    let screen_x = monitor.left + (box_x * unit).round() as i32;
    let screen_y = monitor.top + (box_y * unit).round() as i32;
    let position_changed = window.tooltip_origin != Some((screen_x, screen_y));
    if content_changed {
        if let (Some(frame), Some(dib)) = (&window.tooltip.frame, &window.tooltip.dib) {
            // SAFETY: 尺寸一致。
            unsafe {
                ptr::copy_nonoverlapping(
                    frame.pixels.as_ptr(),
                    dib.bits,
                    (pixel_width * pixel_height) as usize,
                );
            }
            w::update_layered(window.tooltip.hwnd, dib, screen_x, screen_y);
        }
        window.tooltip_origin = Some((screen_x, screen_y));
    } else if position_changed {
        // 内容没变只是跟随光标移动：移动分层窗口比重画整张提示框便宜得多。
        // SAFETY: 只移动本窗口。
        unsafe {
            w::SetWindowPos(
                window.tooltip.hwnd,
                w::HWND_TOPMOST,
                screen_x,
                screen_y,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        window.tooltip_origin = Some((screen_x, screen_y));
    }
    if !window.tooltip.shown {
        // SAFETY: 只显示并提到置顶层，保证提示框在创造窗口之上。
        unsafe {
            w::ShowWindow(window.tooltip.hwnd, w::SW_SHOWNOACTIVATE);
            w::SetWindowPos(
                window.tooltip.hwnd,
                w::HWND_TOPMOST,
                0,
                0,
                0,
                0,
                w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        window.tooltip.shown = true;
    }
}

pub(super) fn hide_tooltip(window: &mut CreativeWindow) {
    if window.tooltip.shown {
        window.tooltip.shown = false;
        window.tooltip_origin = None;
        // SAFETY: 只隐藏提示窗口。
        unsafe {
            w::ShowWindow(window.tooltip.hwnd, w::SW_HIDE);
        }
    }
}

pub(super) unsafe extern "system" fn tip_proc(
    hwnd: w::Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        w::WM_ERASEBKGND => 1,
        w::WM_MOUSEACTIVATE => w::MA_NOACTIVATE,
        w::WM_PAINT => {
            w::validate(hwnd);
            0
        }
        _ => w::DefWindowProcW(hwnd, message, wparam, lparam),
    }
}
