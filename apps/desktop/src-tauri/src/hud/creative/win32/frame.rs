use super::carried::update_carried;
use super::present::{damage_drag, present};
use super::tooltip::refresh_tooltip;
use super::*;

pub(super) fn modifiers() -> (bool, bool, bool) {
    // SAFETY: 只查询按键状态。
    unsafe {
        let shift = w::GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000 != 0;
        let ctrl = w::GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000 != 0;
        let alt = w::GetAsyncKeyState(VK_MENU) as u16 & 0x8000 != 0;
        (shift, ctrl, alt)
    }
}

pub(super) fn hotbar_modifier() -> HotbarModifier {
    // SAFETY: 只查询按键状态。
    unsafe {
        if w::GetAsyncKeyState(VK_X) as u16 & 0x8000 != 0 {
            HotbarModifier::Load
        } else if w::GetAsyncKeyState(VK_C) as u16 & 0x8000 != 0 {
            HotbarModifier::Save
        } else {
            HotbarModifier::None
        }
    }
}

pub(super) fn tick(window: &mut CreativeWindow) {
    if window.shown {
        // 全局光标：桌面窗口没有进入窗口的鼠标事件，指南针/玩家预览需要跟随屏幕真实光标。
        let point = w::to_client(window.hwnd, w::cursor_pos());
        window.screen.set_cursor((point.x as f32, point.y as f32));
    }
    let update = window
        .screen
        .handle(Input::Tick { now_ms: w::ticks() }, &window.layout);
    let mut damage = Damage::default();
    if window.dirty || update.redraw {
        damage.full = true;
    }
    window.dirty = false;

    let cursor_moved = window.screen.cursor != window.last_cursor;
    if update.animated {
        for rect in draw::animated_regions(&window.screen, &window.layout) {
            damage.add(region_of(rect));
        }
    }
    if cursor_moved {
        for rect in draw::cursor_regions(&window.screen, &window.layout) {
            damage.add(region_of(rect));
        }
    }
    if window.screen.hover != window.last_hover {
        let previous = window.last_hover;
        let hovered = window.screen.hover;
        for slot in previous.into_iter().chain(hovered) {
            if let Some(rect) = draw::hover_region(&window.layout, &window.screen, slot) {
                damage.add(region_of(rect));
            }
        }
    }
    damage_drag(window, &mut damage);
    // 生存页的 3D 预览每个动画帧都变，只重绘预览区域
    if window.screen.kind() == data::Kind::Inventory {
        damage.add(region_of(window.layout.player_preview()));
    }
    present(window, damage);
    update_carried(window);
    refresh_tooltip(window);
}

pub(super) fn start_frames(window: &mut CreativeWindow) {
    stop_frames(window);
    FRAME_PENDING.store(false, Ordering::Release);
    let stop = Arc::new(AtomicBool::new(false));
    window.frame_stop = stop.clone();
    let hwnd = window.hwnd;
    // 不持有 JoinHandle：DwmFlush 在桌面空闲时可能长时间不返回，不能阻塞关闭窗口
    thread::spawn(move || frame_loop(hwnd, stop));
}

pub(super) fn stop_frames(window: &mut CreativeWindow) {
    window.frame_stop.store(true, Ordering::Release);
}

/// 按全局挡位给窗口线程投递帧消息；垂直同步用 DWM 合成等待，固定挡位用高精度计时器
pub(super) fn frame_loop(hwnd: w::Hwnd, stop: Arc<AtomicBool>) {
    // SAFETY: 与 timeEndPeriod 成对，提升 sleep 精度
    unsafe { w::timeBeginPeriod(1) };
    let mut deadline = Instant::now();
    while !stop.load(Ordering::Acquire) {
        match super::super::animation::fps() {
            super::super::animation::VSYNC => unsafe {
                DwmFlush();
            },
            super::super::animation::UNLIMITED => thread::yield_now(),
            fps => {
                deadline += Duration::from_secs_f64(1.0 / fps as f64);
                let now = Instant::now();
                if deadline > now {
                    thread::sleep(deadline - now);
                } else {
                    deadline = now;
                }
            }
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        if FRAME_PENDING.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        FRAME_PENDING.store(true, Ordering::Release);
        // SAFETY: 只向本窗口投递自定义帧消息
        unsafe {
            w::PostMessageW(hwnd, WM_FRAME, 0, 0);
        }
    }
    // SAFETY: 与 timeBeginPeriod 成对
    unsafe { w::timeEndPeriod(1) };
}
