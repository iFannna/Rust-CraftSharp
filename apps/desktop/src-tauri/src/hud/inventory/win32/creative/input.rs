//! 创造样式的输入转发：鼠标、滚轮、键盘、输入法与焦点。

use super::super::icons::refresh_icons;
use super::super::shift::start_drop_sampler;
use super::super::*;
use super::render::{render_now, sync_overlays};
use super::sync::{
    load_row, save_row, saved_row_at, sync_file_layout, sync_from_slots, sync_to_slots,
};
use super::{persist_slots, slot_id};
use crate::hud::clipboard;
use crate::hud::creative::screen::{HotbarModifier, Input, Update};
use crate::hud::creative::Kind;
use crate::slots::SlotItem;

fn file_content(state: &State, index: usize) -> bool {
    matches!(
        slots::get(&state.config.scope(), &state.layout.slots[index].id),
        Some(SlotItem::File { .. })
    )
}

fn file_hit(state: &State, x: f32, y: f32) -> Option<usize> {
    let index = layout::slot_at(&state.layout, x, y)?;
    file_content(state, index).then_some(index)
}

fn hotbar_modifier() -> HotbarModifier {
    if w::key_down(0x58) {
        HotbarModifier::Load
    } else if w::key_down(0x43) {
        HotbarModifier::Save
    } else {
        HotbarModifier::None
    }
}

pub(super) fn forward(state: &mut State, input: Input) -> Update {
    let Some(view) = state.creative.as_mut() else {
        return Default::default();
    };
    if let Input::Move { x, y } = input {
        view.screen.set_cursor((x, y));
    }
    view.screen.set_now(w::ticks());
    let update = view.screen.handle(input, &view.layout);
    if update.redraw {
        view.dirty = true;
    }
    update
}

pub(super) fn finish_input(state: &mut State, update: Update, sync: bool) {
    if update.close {
        request_close(state);
        return;
    }
    // Shift 点击垃圾桶：清空持久槽位，保存行不动
    if update.clear_all {
        let scope = state.config.scope();
        for slot in persist_slots() {
            if let Some(id) = slot_id(slot) {
                slots::clear(&scope, &id);
            }
        }
        sync_from_slots(state);
    }
    sync_file_layout(state);
    if sync {
        sync_to_slots(state);
        refresh_icons(state);
    }
    render_now(state);
    sync_overlays(state);
    sync_capture(state);
}

/// 手持物品期间保持鼠标捕获，点击窗口外也能结算为丢弃。
fn sync_capture(state: &mut State) {
    let hwnd = state.hwnd;
    let Some(view) = state.creative.as_mut() else {
        return;
    };
    let wanted = view.screen.menu.carried.is_some();
    if wanted == view.captured {
        return;
    }
    view.captured = wanted;
    // SAFETY: 只捕获/释放本窗口的鼠标
    unsafe {
        if wanted {
            w::SetCapture(hwnd);
        } else {
            w::ReleaseCapture();
        }
    }
}

pub(crate) fn remember_focus(state: &mut State) {
    let foreground = unsafe { w::GetForegroundWindow() };
    if foreground == 0 || foreground == state.hwnd {
        return;
    }
    if let Some(view) = state.creative.as_mut() {
        view.prev_foreground = foreground;
    }
}

fn release_focus(state: &mut State) {
    let previous = state
        .creative
        .as_ref()
        .map(|view| view.prev_foreground)
        .unwrap_or(0);
    if previous != 0 {
        // SAFETY: 只把前台还给打开前的窗口
        unsafe {
            w::SetForegroundWindow(previous);
        }
    }
}

pub(crate) fn on_move(state: &mut State, x: f32, y: f32) -> bool {
    let busy = state.press.is_some()
        || state.drag.is_some()
        || state.shift_sweeping;
    forward(state, Input::Move { x, y });
    if busy {
        return false;
    }
    state.hover = file_hit(state, x, y);
    true
}

pub(crate) fn on_left_down(state: &mut State, x: f32, y: f32, shift: bool) -> bool {
    if let Some(row) = saved_row_at(state, x, y) {
        load_row(state, row);
        return true;
    }
    let carrying = state
        .creative
        .as_ref()
        .map(|view| view.screen.menu.carried.is_some())
        .unwrap_or(false);
    if !carrying && file_hit(state, x, y).is_some() {
        return false;
    }
    // 面板空白处不消费，交给窗口层开始拖动
    let interactive = carrying
        || state
            .creative
            .as_ref()
            .is_some_and(|view| view.screen.interactive_at(&view.layout, x, y));
    if !interactive {
        return false;
    }
    let update = forward(
        state,
        Input::Down {
            x,
            y,
            button: 0,
            shift,
            ctrl: false,
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_left_up(state: &mut State, x: f32, y: f32) -> bool {
    if state.press.is_some()
        || state.drag.is_some()
        || state.shift_sweeping
    {
        return false;
    }
    let update = forward(
        state,
        Input::Up {
            x,
            y,
            button: 0,
            shift: w::key_down(0x10),
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_right_down(state: &mut State, x: f32, y: f32) -> bool {
    let carrying = state
        .creative
        .as_ref()
        .map(|view| view.screen.menu.carried.is_some())
        .unwrap_or(false);
    if !carrying && file_hit(state, x, y).is_some() {
        return false;
    }
    let update = forward(
        state,
        Input::Down {
            x,
            y,
            button: 1,
            shift: false,
            ctrl: false,
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_right_up(state: &mut State, x: f32, y: f32) -> bool {
    let carrying = state
        .creative
        .as_ref()
        .map(|view| view.screen.menu.carried.is_some())
        .unwrap_or(false);
    if !carrying && file_hit(state, x, y).is_some() {
        return false;
    }
    let update = forward(
        state,
        Input::Up {
            x,
            y,
            button: 1,
            shift: false,
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_middle_down(state: &mut State, x: f32, y: f32) -> bool {
    let carrying = state
        .creative
        .as_ref()
        .map(|view| view.screen.menu.carried.is_some())
        .unwrap_or(false);
    if !carrying {
        if let Some(index) = file_hit(state, x, y) {
            let id = state.layout.slots[index].id.clone();
            if let Some(slot) = super::slot_from_id(&id) {
                if let Some(view) = state.creative.as_mut() {
                    view.screen.menu.clone_slot(slot);
                    view.dirty = true;
                }
                let is_file = state
                    .creative
                    .as_ref()
                    .map(|view| view.screen.menu.has_file(slot))
                    .unwrap_or(false);
                state.file_carry_icon = if is_file {
                    state
                        .icons
                        .get(index)
                        .and_then(Option::as_ref)
                        .map(|icon| icon.sprite.clone())
                } else {
                    None
                };
                sync_overlays(state);
                render_now(state);
                return true;
            }
        }
    }
    let update = forward(
        state,
        Input::Down {
            x,
            y,
            button: 2,
            shift: false,
            ctrl: false,
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_middle_up(state: &mut State, x: f32, y: f32) -> bool {
    let dragging = state
        .creative
        .as_ref()
        .map(|view| !view.screen.drag_slots().is_empty())
        .unwrap_or(false);
    if !dragging {
        return false;
    }
    let update = forward(
        state,
        Input::Up {
            x,
            y,
            button: 2,
            shift: false,
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_wheel(state: &mut State, delta: f32) -> bool {
    let update = forward(state, Input::Wheel { delta });
    finish_input(state, update, false);
    true
}

pub(crate) fn on_key(state: &mut State, vk: u32) -> bool {
    let search_focused = state
        .creative
        .as_ref()
        .map(|view| view.screen.search.focused)
        .unwrap_or(false);
    if vk == 0x1B {
        if search_focused {
            if let Some(view) = state.creative.as_mut() {
                view.screen.search.focused = false;
                view.dirty = true;
            }
            render_now(state);
        } else {
            release_focus(state);
        }
        return true;
    }
    // F3+H 高级提示
    if vk == 0x48 && w::key_down(0x72) {
        if let Some(view) = state.creative.as_mut() {
            view.screen.toggle_advanced();
        }
        render_now(state);
        sync_overlays(state);
        return true;
    }
    // 搜索框剪贴板
    if search_focused && w::key_down(0x11) && matches!(vk, 0x43 | 0x58 | 0x56) {
        if let Some(view) = state.creative.as_mut() {
            match vk {
                0x43 => {
                    let text = view.screen.search_selected();
                    if !text.is_empty() {
                        clipboard::set(&text);
                    }
                }
                0x58 => {
                    let text = view.screen.search_cut();
                    if !text.is_empty() {
                        clipboard::set(&text);
                    }
                }
                _ => {
                    if let Some(text) = clipboard::get() {
                        let filtered: String = text.chars().filter(|ch| !ch.is_control()).collect();
                        if !filtered.is_empty() {
                            view.screen.search_paste(&filtered);
                        }
                    }
                }
            }
            view.dirty = true;
        }
        render_now(state);
        sync_overlays(state);
        return true;
    }
    // 快捷栏页：C 保存、X 读取保存行
    if (0x31..=0x39).contains(&vk) {
        let kind = state
            .creative
            .as_ref()
            .map(|view| view.screen.kind())
            .unwrap_or(Kind::Category);
        let modifier = hotbar_modifier();
        if kind == Kind::Hotbar && modifier != HotbarModifier::None {
            let row = (vk - 0x31) as usize;
            match modifier {
                HotbarModifier::Save => save_row(state, row),
                HotbarModifier::Load => load_row(state, row),
                HotbarModifier::None => {}
            }
            return true;
        }
    }
    // 文件与副手/快捷栏的交换：只要一侧是文件就走格子数据，原版物品交给创造界面
    if !search_focused {
        if let Some(view) = state.creative.as_ref() {
            if let Some(slot) = view.screen.hover {
                if let Some(id) = slot_id(slot) {
                    let scope = state.config.scope();
                    if vk == 0x46 && id != "offhand" {
                        let hover_file =
                            matches!(slots::get(&scope, &id), Some(SlotItem::File { .. }));
                        let off_file =
                            matches!(slots::get(&scope, "offhand"), Some(SlotItem::File { .. }));
                        if hover_file || off_file {
                            slots::swap(&scope, &id, "offhand");
                            sync_from_slots(state);
                            refresh_icons(state);
                            render_now(state);
                            sync_overlays(state);
                            return true;
                        }
                    }
                    if (0x31..=0x39).contains(&vk) {
                        let target = format!("hotbar_{}", vk - 0x31);
                        let hover_file =
                            matches!(slots::get(&scope, &id), Some(SlotItem::File { .. }));
                        let target_file =
                            matches!(slots::get(&scope, &target), Some(SlotItem::File { .. }));
                        if hover_file || target_file {
                            if id != target {
                                slots::swap(&scope, &id, &target);
                                sync_from_slots(state);
                                refresh_icons(state);
                                render_now(state);
                                sync_overlays(state);
                            }
                            return true;
                        }
                    }
                }
            }
        }
    }
    // 搜索框聚焦时按键一律交给输入法；其余把配置键映射成界面快捷键
    let mut vk = vk;
    if !search_focused {
        if let Some(character) = char::from_u32(vk) {
            let single = |value: &str| {
                let value = value.trim();
                value.chars().count() == 1 && value.eq_ignore_ascii_case(&character.to_string())
            };
            if single(&state.config.open_inventory) {
                request_close(state);
                return true;
            }
            if single(&state.config.drop_key) {
                vk = 0x51;
            }
        }
    }
    // 丢弃键与普通样式共用同一条清格路径
    if vk == 0x51 && !search_focused {
        state.q_down = true;
        state.last_dropped = None;
        start_drop_sampler(super::super::drop::key_vk(state));
        super::super::drop::press(state, w::key_down(0x11));
        return true;
    }
    let update = forward(
        state,
        Input::KeyDown {
            vk,
            shift: w::key_down(0x10),
            ctrl: w::key_down(0x11),
            alt: w::key_down(0x12),
            hotbar: HotbarModifier::None,
        },
    );
    finish_input(state, update, true);
    true
}

pub(crate) fn on_key_up(state: &mut State) {
    forward(state, Input::KeyUp);
}

pub(crate) fn on_leave(state: &mut State) {
    let update = forward(state, Input::Leave);
    finish_input(state, update, false);
}

pub(crate) fn on_capture_lost(state: &mut State) {
    if let Some(view) = state.creative.as_mut() {
        view.captured = false;
    }
    let update = forward(state, Input::CaptureLost);
    finish_input(state, update, false);
}

pub(crate) fn on_char(state: &mut State, value: u32) {
    let Some(character) = char::from_u32(value) else {
        return;
    };
    if character.is_control() {
        return;
    }
    let update = forward(state, Input::Text(character.to_string()));
    finish_input(state, update, false);
}

pub(crate) fn on_preedit(state: &mut State, text: Option<String>) {
    let update = forward(state, Input::Preedit(text));
    finish_input(state, update, false);
}

pub(crate) fn on_focus(state: &mut State, focused: bool) {
    let update = forward(state, Input::Focus(focused));
    finish_input(state, update, false);
}
