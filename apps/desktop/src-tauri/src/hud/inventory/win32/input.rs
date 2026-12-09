use super::distribute::{carrying, click_slot, shift_move, shift_step};
use super::drag::{begin_drag, outside, point_of, start_system_drag, sync_menu, update_hover};
use super::icons::refresh_icons;
use super::lifecycle::{rebuild_layout, refresh_monitor};
use super::preview::track_cursor;
use super::shift::{
    start_drop_sampler, start_shift_sampler, stop_drop_sampler, stop_shift_sampler,
};
use super::surface::{present_drag, render, render_slots};
use super::tips::{hide_tooltip, refresh_tooltip, sync_tooltip};
use super::visibility::persist_position;
use super::*;

const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_CHAR: u32 = 0x0102;
const WM_ACTIVATE: u32 = 0x0006;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
const WM_IME_COMPOSITION: u32 = 0x010F;

pub(super) fn handle_input(message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    match message {
        // 系统键只跟踪序列，继续交给默认处理，不吞掉 Alt 组合
        w::WM_SYSKEYDOWN | w::WM_SYSKEYUP => {
            with_state(|state| handle_message(state, message, wparam, lparam));
            None
        }
        w::WM_MOUSEMOVE
        | w::WM_LBUTTONDOWN
        | w::WM_LBUTTONUP
        | w::WM_MBUTTONDOWN
        | WM_RBUTTONDOWN
        | WM_MBUTTONUP
        | w::WM_RBUTTONUP
        | w::WM_KEYDOWN
        | w::WM_KEYUP
        | w::WM_MOUSELEAVE
        | w::WM_CAPTURECHANGED
        | w::WM_MOUSEWHEEL
        | WM_CHAR
        | WM_IME_STARTCOMPOSITION
        | WM_IME_ENDCOMPOSITION
        | WM_IME_COMPOSITION
        | w::WM_TIMER
        | WM_SHIFT_SAMPLE
        | WM_DROP_SAMPLE => {
            let drag_out = with_state(|state| {
                let drag_out = handle_message(state, message, wparam, lparam);
                ime::sync(state);
                drag_out
            })
            .unwrap_or(false);
            if drag_out {
                start_system_drag();
            }
            Some(0)
        }
        _ => None,
    }
}

pub(super) fn handle_message(
    state: &mut State,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> bool {
    match message {
        w::WM_MOUSEMOVE => return on_move(state, lparam),
        w::WM_LBUTTONDOWN => on_left_down(state, wparam, lparam),
        w::WM_LBUTTONUP => on_left_up(state, lparam),
        w::WM_MBUTTONDOWN => on_middle_down(state, lparam),
        WM_RBUTTONDOWN => on_right_down(state, lparam),
        WM_MBUTTONUP => {
            let (x, y) = point_of(lparam);
            if state.creative.is_some() {
                creative::on_middle_up(state, x, y);
            } else {
                items::on_middle_up(state, x, y);
            }
        }
        w::WM_RBUTTONUP => on_right_up(state, lparam),
        WM_SHIFT_SAMPLE => {
            if state.shift_sweeping && state.left_down {
                let (x, y) = point_of(lparam);
                shift_step(state, x, y);
            }
        }
        WM_DROP_SAMPLE => {
            if state.q_down {
                let (x, y) = point_of(lparam);
                drop::sample(state, x, y);
            }
        }
        w::WM_MOUSELEAVE => {
            state.tracked = false;
            state.hover = None;
            state.press = None;
            state.last_move = None;
            state.recipe_book.button_hover = false;
            enchant::hover(state, None);
            if state.creative.is_some() {
                creative::on_leave(state);
            } else {
                sync_tooltip(state, None);
                render(state);
            }
        }
        w::WM_MOUSEWHEEL => {
            let delta = (((wparam >> 16) & 0xffff) as u16 as i16) as f32 / 120.0;
            if state.creative.is_some() {
                creative::on_wheel(state, delta);
            } else {
                recipe::on_wheel(state, delta);
            }
        }
        WM_CHAR => {
            if state.creative.is_some() {
                creative::on_char(state, wparam as u32);
            } else if recipe_book::search_focused(state) {
                recipe_book::on_char(state, wparam as u32);
            } else if recipe::focused(state) {
                recipe::on_char(state, wparam as u32);
            }
        }
        WM_IME_STARTCOMPOSITION => {}
        WM_IME_ENDCOMPOSITION => {
            if state.creative.is_some() {
                creative::on_preedit(state, None);
            } else if recipe_book::search_focused(state) {
                recipe_book::on_preedit(state, None);
            } else if recipe::focused(state) {
                recipe::on_preedit(state, None);
            }
        }
        WM_IME_COMPOSITION => {
            if state.creative.is_some() {
                creative::on_ime(state, state.hwnd, lparam);
            } else if recipe_book::search_focused(state) {
                recipe_book::on_ime(state, state.hwnd, lparam);
            } else if recipe::focused(state) {
                recipe::on_ime(state, state.hwnd, lparam);
            }
        }
        w::WM_KEYDOWN | w::WM_SYSKEYDOWN => {
            on_key(state, crate::hotkeys::key_from_message(wparam, lparam))
        }
        w::WM_KEYUP | w::WM_SYSKEYUP => {
            on_key_up(state, crate::hotkeys::key_from_message(wparam, lparam))
        }
        w::WM_CAPTURECHANGED => {
            state.press = None;
            state.last_move = None;
            state.shift_sweeping = false;
            state.last_shift_slot = None;
            state.q_down = false;
            state.enchant_hover = None;
            stop_drop_sampler();
            items::cancel_input(state);
            state.item_capture = false;
            if state.creative.is_some() {
                creative::on_capture_lost(state);
            }
            stop_shift_sampler();
            if state.moving.take().is_some() {
                recipe_book::after_move(state);
                persist_position(state);
                refresh_monitor(state);
            }
            if state.drag.take().is_some() {
                render(state);
            }
        }
        w::WM_TIMER => {
            if wparam == TIMER_LOOK {
                track_cursor(state);
            } else if wparam == items::TIMER_CARRY {
                items::on_tick(state);
            } else if wparam == creative::TIMER_CREATIVE {
                creative::tick(state);
            } else if wparam == TIMER_ITEM {
                refresh_icons(state);
                let slots = state.anim_slots.clone();
                render_slots(state, &slots);
            } else if wparam == TIMER_CYCLE {
                cycle::on_tick(state);
            } else if wparam == TIMER_BOOK {
                enchant::on_tick(state);
            } else if wparam == TIMER_CARET {
                render(state);
            } else if wparam == TIMER_KITCHEN {
                recipe::on_tick(state);
            } else if wparam == recipe_book::TIMER_BOOK_UI {
                recipe_book::on_tick(state);
            }
        }
        _ => {}
    }
    false
}

pub(super) fn on_move(state: &mut State, lparam: isize) -> bool {
    let (x, y) = point_of(lparam);
    let previous = state.last_move.replace((x, y));

    if !state.tracked {
        state.tracked = true;
        w::track_leave(state.hwnd);
    }

    if state.moving.is_some() {
        if let Some(moving) = &state.moving {
            let cursor = w::cursor_pos();
            let nx = moving.origin.0 + cursor.x - moving.cursor.x;
            let ny = moving.origin.1 + cursor.y - moving.cursor.y;
            if let Some((_, _, width, height)) = state.rect {
                state.rect = Some((nx, ny, width, height));
            }
            // 内容未变，只把分层表面移到新位置；不重排层级，避免模型闪烁
            if let Some(dib) = &state.dib {
                w::update_layered(state.hwnd, dib, nx, ny);
            } else {
                render(state);
            }
        }
        // 窗口移动后客户区坐标整体变化，后续不能按旧位置插值
        state.last_move = None;
        return false;
    }

    if state.creative.is_some() {
        if creative::on_move(state, x, y) {
            drop::sweep(state, previous, x, y);
            return false;
        }
    } else {
        let gx = x / state.unit;
        let gy = y / state.unit;
        let hover = recipe_book::button_rect(state)
            .map(|rect| {
                gx >= rect.0 && gx < rect.0 + rect.2 && gy >= rect.1 && gy < rect.1 + rect.3
            })
            .unwrap_or(false);
        if hover != state.recipe_book.button_hover {
            state.recipe_book.button_hover = hover;
            render(state);
        }
        if recipe_book::on_move(state, x, y) {
            return false;
        }
    }
    if items::on_move(state, x, y) {
        return false;
    }

    if state.drag.is_some() {
        if outside(state, x, y) {
            return true;
        }
        if let Some(drag) = &mut state.drag {
            drag.x = x;
            drag.y = y;
            drag.target = layout::slot_at(&state.layout, x, y).unwrap_or(drag.source);
        }
        // 格子画面不随拖拽位置变化，只移动跟随光标的浮层
        present_drag(state);
        return false;
    }

    if state.shift_sweeping {
        if state.left_down {
            shift_step(state, x, y);
        }
        return false;
    }

    if let Some(press) = &state.press {
        let distance = ((x - press.x).powi(2) + (y - press.y).powi(2)).sqrt();
        let ready = w::ticks().saturating_sub(press.at) >= LONG_PRESS_MS;
        if ready && distance > DRAG_THRESHOLD {
            begin_drag(state, x, y);
        }
        return false;
    }

    let row = enchant::row_at(&state.layout, x, y);
    if row.is_some() {
        enchant::hover(state, row);
        return false;
    }
    if state.enchant_hover.is_some() {
        enchant::hover(state, None);
    }

    drop::sweep(state, previous, x, y);
    update_hover(state, layout::slot_at(&state.layout, x, y));
    // 同一格内移动时提示框跟随光标，内容不变只换位置
    if state.tooltip_slot.is_some() {
        refresh_tooltip(state);
    }
    false
}

pub(super) fn on_left_down(state: &mut State, wparam: usize, lparam: isize) {
    let (x, y) = point_of(lparam);
    state.left_down = true;
    state.last_move = Some((x, y));
    stop_shift_sampler();
    // SAFETY: 捕获鼠标，拖出窗口后仍能收到移动
    unsafe {
        w::SetCapture(state.hwnd);
    }
    if state.creative.is_some() {
        creative::remember_focus(state);
    }
    // SAFETY: 需要键盘焦点处理 E/ESC/Q，不影响置顶层级
    unsafe {
        w::SetForegroundWindow(state.hwnd);
    }

    if let Some(row) = enchant::row_at(&state.layout, x, y) {
        enchant::click(state, row);
        return;
    }
    if state.creative.is_none() {
        if recipe_book::on_left_down(state, x, y, wparam & 0x0004 != 0) {
            return;
        }
        let gx = x / state.unit;
        let gy = y / state.unit;
        if let Some(rect) = recipe_book::button_rect(state) {
            if gx >= rect.0 && gx < rect.0 + rect.2 && gy >= rect.1 && gy < rect.1 + rect.3 {
                recipe_book::toggle(state);
                return;
            }
        }
    }
    if recipe::click_field(state, x, y) {
        return;
    }
    if recipe::click_list(state, x, y) {
        return;
    }

    let shift = wparam & 0x0004 != 0;
    if let Some(index) = layout::slot_at(&state.layout, x, y) {
        if let Some(target) = items::map_slot(state, index) {
            if state.items.menu.is_result(target) {
                // 原版手上拿着东西时 Shift 取结果无效
                if shift && carrying(state) {
                    return;
                }
                recipe::take(state, target, shift);
                return;
            }
        }
    }
    // Shift 扫格对文件和物品统一处理；创造格与垃圾桶不在这份布局里，仍交给创造界面
    if shift {
        if carrying(state) {
            return;
        }
        if let Some(index) = layout::slot_at(&state.layout, x, y) {
            state.shift_sweeping = true;
            state.last_shift_slot = Some(index);
            if let Some(target) = shift_move(state, index) {
                refresh_icons(state);
                render_slots(state, &[index, target]);
            }
            start_shift_sampler();
            return;
        }
    }

    if state.creative.is_some() {
        if creative::on_left_down(state, x, y, shift) {
            return;
        }
    } else if items::on_left_down(state, x, y, shift) {
        return;
    }

    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        state.hover = None;
        sync_tooltip(state, None);
        if !state.config.locked {
            if let Some((wx, wy, _, _)) = state.rect {
                state.moving = Some(WindowMove {
                    cursor: w::cursor_pos(),
                    origin: (wx, wy),
                });
            }
        }
        render(state);
        return;
    };

    state.press = Some(Press {
        slot: index,
        x,
        y,
        at: w::ticks(),
    });
}

pub(super) fn on_left_up(state: &mut State, lparam: isize) {
    state.left_down = false;
    stop_shift_sampler();
    // 分配拖拽或创造界面手持物品时先保留捕获，结算完再由各自逻辑决定是否释放
    let hold_capture = (state.creative.is_none() && state.items.drag.is_some())
        || state
            .creative
            .as_ref()
            .map(|view| view.screen.menu.carried.is_some())
            .unwrap_or(false);
    if !hold_capture {
        // SAFETY: 释放鼠标捕获
        unsafe {
            w::ReleaseCapture();
        }
    }
    let (x, y) = point_of(lparam);

    if state.moving.is_some() {
        state.moving = None;
        recipe_book::after_move(state);
        persist_position(state);
        refresh_monitor(state);
        return;
    }

    recipe_book::on_left_up(state);
    if state.creative.is_none() {
        recipe_book::slot(state, layout::slot_at(&state.layout, x, y));
    }

    if state.shift_sweeping {
        state.shift_sweeping = false;
        state.last_shift_slot = None;
        return;
    }

    if state.creative.is_some() {
        if creative::on_left_up(state, x, y) {
            return;
        }
    } else if items::on_left_up(state, x, y) {
        return;
    }

    if let Some(drag) = state.drag.take() {
        if drag.target != drag.source {
            let scope = state.config.scope();
            let source = state.layout.slots[drag.source].id.clone();
            let target = state.layout.slots[drag.target].id.clone();
            slots::swap(&scope, &source, &target);
            sync_menu(state);
            refresh_icons(state);
        }
        state.press = None;
        render(state);
        update_hover(state, layout::slot_at(&state.layout, x, y));
        return;
    }

    let Some(press) = state.press.take() else {
        return;
    };
    let distance = ((x - press.x).powi(2) + (y - press.y).powi(2)).sqrt();
    if distance <= DRAG_THRESHOLD {
        click_slot(state, press.slot);
    }
}

pub(super) fn on_middle_down(state: &mut State, lparam: isize) {
    let (x, y) = point_of(lparam);
    stop_shift_sampler();
    if state.creative.is_some() {
        if creative::on_middle_down(state, x, y) {
            return;
        }
    } else if items::on_middle_down(state, x, y) {
        return;
    }
    if let Some(index) = layout::slot_at(&state.layout, x, y) {
        if let Some(target) = items::map_slot(state, index) {
            if state.items.menu.is_result(target) {
                return;
            }
        }
    }
    // SAFETY: 捕获鼠标，按住中键拖动
    unsafe {
        w::SetCapture(state.hwnd);
    }
}

pub(super) fn on_right_down(state: &mut State, lparam: isize) {
    let (x, y) = point_of(lparam);
    state.last_move = Some((x, y));
    if state.creative.is_some() {
        creative::on_right_down(state, x, y);
        return;
    }
    if recipe_book::on_right_down(state, x, y) {
        return;
    }
    if state.creative.is_none() {
        recipe_book::slot(state, layout::slot_at(&state.layout, x, y));
    }
    if let Some(index) = layout::slot_at(&state.layout, x, y) {
        if let Some(target) = items::map_slot(state, index) {
            if state.items.menu.is_result(target) {
                recipe::take(state, target, false);
                return;
            }
        }
    }
    items::on_right_down(state, x, y);
}

pub(super) fn on_right_up(state: &mut State, lparam: isize) {
    if state.drag.is_some() {
        return;
    }
    let (x, y) = point_of(lparam);
    if state.creative.is_some() && creative::on_right_up(state, x, y) {
        return;
    }
    if state.creative.is_none() && items::on_right_up(state, x, y) {
        return;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return;
    };
    if let Some(target) = items::map_slot(state, index) {
        if state.items.menu.is_result(target) {
            return;
        }
    }
    let id = state.layout.slots[index].id.clone();
    let screen = w::to_screen(
        state.hwnd,
        w::Point {
            x: x as i32,
            y: y as i32,
        },
    );
    hide_tooltip(state);
    // 菜单仍由现有 WebView 提供，这里只交出格子与屏幕坐标
    let _ = state.app.emit(
        "inventory-menu",
        serde_json::json!({ "slotId": id, "x": screen.x, "y": screen.y }),
    );
}

pub(super) fn on_key_up(state: &mut State, key: u32) {
    state.q_down = false;
    state.last_dropped = None;
    stop_drop_sampler();
    if state.creative.is_some() {
        creative::on_key_up(state);
        return;
    }
    if recipe::focused(state) || recipe_book::search_focused(state) {
        return;
    }
    let (released_all, tap, tap_overflow) = {
        let Ok(mut sequence) = KEY_SEQUENCE.lock() else {
            return;
        };
        sequence.release(key);
        (
            sequence.is_empty(),
            sequence.tap().to_vec(),
            sequence.tap_overflow(),
        )
    };

    if !released_all {
        return;
    }

    // 物品栏聚焦时钩子让路，由窗口按当前绑定广播全局快捷键
    crate::hotkeys::dispatch(&tap, tap_overflow);

    if let Ok(mut sequence) = KEY_SEQUENCE.lock() {
        sequence.reset();
    }
}

pub(super) fn on_key(state: &mut State, key: u32) {
    if state.creative.is_some() {
        creative::on_key(state, key);
        return;
    }
    if recipe_book::search_focused(state) {
        recipe_book::on_key(state, key);
        return;
    }
    if key == 0x1b {
        request_close(state);
        return;
    }
    // F3+H：高级物品提示
    if key == 0x48 && w::key_down(0x72) {
        state.advanced = !state.advanced;
        refresh_tooltip(state);
        return;
    }
    if recipe::focused(state) {
        recipe::on_key(state, key);
        return;
    }
    if items::on_key(state, key, false) {
        return;
    }

    let drop_key = state.config.drop_key.clone();
    let open_key = state.config.open_inventory.clone();
    let Ok(mut sequence) = KEY_SEQUENCE.lock() else {
        return;
    };
    sequence.press(key);

    // 一次按下只关闭一次，自动重复不反复切换
    if !sequence.fired() && sequence.matches(&open_key) {
        sequence.mark_fired();
        drop(sequence);
        request_close(state);
        return;
    }

    // 自动重复继续触发，实现按住连续丢弃
    let drop_match = sequence.matches(&drop_key);
    drop(sequence);

    if drop_match {
        state.q_down = true;
        state.last_dropped = None;
        start_drop_sampler(drop::key_vk(state));
        drop::press(state, w::key_down(0x11));
    }
}

pub(super) unsafe extern "system" fn wndproc(
    hwnd: w::Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        w::WM_MOUSEACTIVATE => return w::MA_ACTIVATE,
        w::WM_ERASEBKGND => return 1,
        w::WM_PAINT => {
            w::validate(hwnd);
            return 0;
        }
        w::WM_NCHITTEST => {
            // 创造样式按像素穿透，标签之间的空白不挡桌面
            let transparent = with_state(|state| {
                if state.creative.is_none() {
                    return false;
                }
                let mut point = w::Point {
                    x: (lparam & 0xffff) as u16 as i16 as i32,
                    y: ((lparam >> 16) & 0xffff) as u16 as i16 as i32,
                };
                // SAFETY: 只做坐标换算
                unsafe {
                    w::ScreenToClient(state.hwnd, &mut point);
                }
                let Some(frame) = state.frame.as_ref() else {
                    return false;
                };
                if point.x < 0
                    || point.y < 0
                    || point.x >= frame.width as i32
                    || point.y >= frame.height as i32
                {
                    return true;
                }
                frame.pixels[(point.y as u32 * frame.width + point.x as u32) as usize] >> 24 == 0
            })
            .unwrap_or(false);
            return if transparent {
                w::HTTRANSPARENT
            } else {
                w::HTCLIENT
            };
        }
        WM_ACTIVATE => {
            // 激活瞬间同步输入法关联，避免首个按键落进默认中文输入
            with_state(|state| ime::sync(state));
        }
        WM_KILLFOCUS => {
            with_state(|state| {
                if state.creative.is_some() {
                    creative::on_focus(state, false);
                }
                ime::detach(state);
            });
            return 0;
        }
        w::WM_DPICHANGED => {
            with_state(|state| {
                rebuild_layout(state, false);
                refresh_icons(state);
                render(state);
            });
            return 0;
        }
        WM_DROP_FOCUS => {
            // OLE 拖放结束后前台仍在资源管理器，这里收回键盘焦点
            w::focus_window(hwnd);
            with_state(|state| ime::sync(state));
            return 0;
        }
        _ => {}
    }
    if let Some(result) = handle_input(message, wparam, lparam) {
        return result;
    }
    w::DefWindowProcW(hwnd, message, wparam, lparam)
}
