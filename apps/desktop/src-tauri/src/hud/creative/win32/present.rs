use super::*;

pub(super) fn compute_layout(window: &mut CreativeWindow) {
    let monitor = w::monitor_rect(window.hwnd);
    let (unit, x, y, width, height) =
        layout::placement(monitor.right - monitor.left, monitor.bottom - monitor.top);
    window.layout = Layout::new(unit);
    let left = monitor.left + x;
    let top = monitor.top + y;
    window.rect = (left, top, width, height);

    window.frame = Frame::new(width, height);
    window.dib = None;
    // SAFETY: 只调整本窗口的位置和大小。
    unsafe {
        w::SetWindowPos(
            window.hwnd,
            w::HWND_TOPMOST,
            left,
            top,
            width as i32,
            height as i32,
            w::SWP_NOACTIVATE,
        );
    }
}

pub(super) fn present(window: &mut CreativeWindow, damage: Damage) {
    if damage.full {
        present_full(window);
    } else {
        for clip in &damage.regions {
            present_region(window, *clip);
        }
    }
    sync_baseline(window);
}

pub(super) fn present_full(window: &mut CreativeWindow) {
    draw::render(&mut window.frame, &window.layout, &window.screen);
    let (x, y, width, height) = window.rect;
    if window
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true)
    {
        window.dib = Dib::new(width, height);
    }
    let Some(dib) = &window.dib else { return };
    if window.frame.pixels.len() < (width * height) as usize {
        return;
    }
    // SAFETY: 尺寸已核对，帧缓冲与 DIB 像素数量一致。
    unsafe {
        ptr::copy_nonoverlapping(
            window.frame.pixels.as_ptr(),
            dib.bits,
            (width * height) as usize,
        );
    }
    w::update_layered(window.hwnd, dib, x, y);
}

/// 只重绘脏区：清空并重画裁剪区，再让系统只合成这一块
pub(super) fn present_region(window: &mut CreativeWindow, clip: Clip) {
    let (x, y, width, height) = window.rect;
    if window.frame.width != width || window.frame.height != height {
        present_full(window);
        return;
    }
    if window
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true)
    {
        window.dib = Dib::new(width, height);
    }
    let Some(dib) = &window.dib else { return };
    window.frame.set_clip(Some(clip));
    draw::render(&mut window.frame, &window.layout, &window.screen);
    window.frame.set_clip(None);
    w::present_rect(window.hwnd, &window.frame, dib, x, y, clip);
}

/// 呈现后把区域计算的状态基准对齐到当前界面
pub(super) fn sync_baseline(window: &mut CreativeWindow) {
    window.last_hover = window.screen.hover;
    window.last_cursor = window.screen.cursor;
    window.last_drag.clear();
    window
        .last_drag
        .extend_from_slice(window.screen.drag_slots());
}

/// 拖拽分配会改变所有预览格的数量，格数变化时整组重画
pub(super) fn damage_drag(window: &CreativeWindow, damage: &mut Damage) {
    let slots = window.screen.drag_slots();
    if slots.len() == window.last_drag.len() {
        return;
    }
    if slots.len() < window.last_drag.len() {
        damage.full = true;
        return;
    }
    for slot in slots {
        if let Some(rect) = draw::slot_rect(&window.layout, &window.screen, *slot) {
            damage.add(region_of(rect));
        }
    }
}

pub(super) fn show_overlay(window: &mut CreativeWindow) {
    let area = w::monitor_rect(window.hwnd);
    let width = (area.right - area.left).max(1) as u32;
    let height = (area.bottom - area.top).max(1) as u32;
    if window.overlay.size != (width, height) {
        let mut pixels = vec![0u32; (width * height) as usize];
        for row in 0..height {
            let t = (row as f32 + 0.5) / height as f32;
            let alpha = (0xC0 as f32 + 0x10 as f32 * t).round();
            let value = (alpha as u32).min(0xFF);
            let rgb = 0x10 * value / 255;
            let pixel = (value << 24) | (rgb << 16) | (rgb << 8) | rgb;
            let start = (row * width) as usize;
            pixels[start..start + width as usize].fill(pixel);
        }
        window.overlay.pixels = pixels;
        window.overlay.size = (width, height);
        window.overlay.dib = None;
    }
    let resized = window
        .overlay
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true);
    if resized {
        window.overlay.dib = Dib::new(width, height);
    }
    if let Some(dib) = &window.overlay.dib {
        // SAFETY: 尺寸一致。
        unsafe {
            ptr::copy_nonoverlapping(
                window.overlay.pixels.as_ptr(),
                dib.bits,
                (width * height) as usize,
            );
        }
        w::update_layered(window.overlay.hwnd, dib, area.left, area.top);
    }
    // SAFETY: 只显示遮罩窗口。
    unsafe {
        w::ShowWindow(window.overlay.hwnd, w::SW_SHOWNOACTIVATE);
    }
    window.overlay.shown = true;
}

pub(super) unsafe extern "system" fn mask_proc(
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
