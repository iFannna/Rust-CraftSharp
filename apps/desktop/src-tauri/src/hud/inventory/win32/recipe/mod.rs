//! 容器派生结果：铁砧、砂轮与合成格配方

mod anvil;
mod brewing;
mod cooking;
pub(super) mod crafting;
mod grindstone;
mod loom;
mod smithing;
mod stonecutter;

use super::{items, State};
use crate::hud::item::menu::{Content, ItemStack, Slot};
use crate::hud::win32 as w;

pub(super) use anvil::Ui;
pub(super) use anvil::{click_field, focused, on_char, on_ime, on_key, on_preedit};

/// 输入变化后重算当前容器的结果格
pub(super) fn refresh(state: &mut State) {
    if state.creative.is_some() {
        return;
    }
    if anvil::active(state) {
        anvil::refresh(state);
    } else if grindstone::active(state) {
        grindstone::refresh(state);
    } else if crafting::active(state) {
        crafting::refresh(state);
    } else if smithing::active(state) {
        smithing::refresh(state);
    } else if cooking::active(state) {
        cooking::refresh(state);
    } else if brewing::active(state) {
        brewing::refresh(state);
    } else if loom::active(state) {
        loom::refresh(state);
    } else if stonecutter::active(state) {
        stonecutter::refresh(state);
    }
}

/// 点击结果格：结算取走；返回是否已处理
pub(super) fn take(state: &mut State, slot: Slot, quick: bool) -> bool {
    if anvil::active(state) && anvil::is_result(state, slot) {
        return anvil::take(state, quick);
    }
    if grindstone::active(state) && grindstone::is_result(state, slot) {
        return grindstone::take(state, quick);
    }
    if crafting::active(state) && crafting::is_result(state, slot) {
        return crafting::take(state, quick);
    }
    if smithing::active(state) && smithing::is_result(state, slot) {
        return smithing::take(state, quick);
    }
    if cooking::active(state) && cooking::is_result(state, slot) {
        return cooking::take(state, quick);
    }
    if loom::active(state) && result_slot(state, "loom_result") == Some(slot) {
        return loom::take(state, quick);
    }
    if stonecutter::active(state) && result_slot(state, "stonecutter_result") == Some(slot) {
        return stonecutter::take(state, quick);
    }
    false
}

/// 结果放入手持或背包；放不下时不结算
pub(super) fn deliver(state: &mut State, content: Content, quick: bool) -> bool {
    if quick {
        return state.items.menu.quick_store(content);
    }
    let menu = &mut state.items.menu;
    match (&menu.carried, &content) {
        (None, _) => {
            menu.carried = Some(content);
            true
        }
        (Some(Content::Item(current)), Content::Item(result)) if current.same(result) => {
            let max = ItemStack::max_stack(current.def);
            if current.count + result.count > max {
                return false;
            }
            if let Some(Content::Item(stack)) = menu.carried.as_mut() {
                stack.count += result.count;
            }
            true
        }
        _ => false,
    }
}

/// 把派生结果写回结果格；结果格不落盘
pub(super) fn set_result(state: &mut State, id: &str, content: Option<Content>) {
    let Some(slot) = items::slot_of(state, id) else {
        return;
    };
    state.items.menu.inventory.set_content(slot, content);
}

pub(super) fn result_slot(state: &State, id: &str) -> Option<Slot> {
    items::slot_of(state, id).filter(|slot| state.items.menu.is_result(*slot))
}

pub(super) fn input(state: &State, id: &str) -> Option<Content> {
    let slot = items::slot_of(state, id)?;
    state.items.menu.inventory.content(slot).cloned()
}

/// 消耗格子里的 1 件；空内容由调用方保证
pub(super) fn consume_one(state: &mut State, id: &str) {
    let Some(slot) = items::slot_of(state, id) else {
        return;
    };
    match state.items.menu.inventory.stack(slot) {
        Some(stack) if stack.count > 1 => {
            state.items.menu.inventory.set(
                slot,
                Some(ItemStack {
                    count: stack.count - 1,
                    ..stack
                }),
            );
        }
        _ => state.items.menu.inventory.set(slot, None),
    }
}

pub(super) fn anvil_active(state: &State) -> bool {
    anvil::active(state)
}

/// 当前样式是否带有派生结果格
pub(super) fn active(state: &State) -> bool {
    anvil::active(state)
        || grindstone::active(state)
        || crafting::active(state)
        || smithing::active(state)
        || cooking::active(state)
        || brewing::active(state)
        || loom::active(state)
        || stonecutter::active(state)
}

/// 名称框聚焦时按原版节奏闪烁光标；熔炉类界面按 50ms 推进一 tick
pub(super) fn sync_timer(state: &mut State) {
    let caret = state.visible
        && state.creative.is_none()
        && (anvil::focused(state) || super::recipe_book::search_focused(state));
    if caret != state.caret_timer {
        state.caret_timer = caret;
        // SAFETY: 只设置/停止自身窗口定时器
        unsafe {
            if caret {
                w::SetTimer(state.hwnd, super::TIMER_CARET, 300, 0);
            } else {
                w::KillTimer(state.hwnd, super::TIMER_CARET);
            }
        }
    }
    let kitchen = state.visible
        && state.creative.is_none()
        && (cooking::active(state) || brewing::active(state));
    if kitchen != state.kitchen_timer {
        state.kitchen_timer = kitchen;
        // SAFETY: 只设置/停止自身窗口定时器
        unsafe {
            if kitchen {
                w::SetTimer(state.hwnd, super::TIMER_KITCHEN, 50, 0);
            } else {
                w::KillTimer(state.hwnd, super::TIMER_KITCHEN);
            }
        }
    }
}

pub(super) fn on_tick(state: &mut State) {
    cooking::tick(state);
    brewing::tick(state);
}

pub(super) fn click_list(state: &mut State, x: f32, y: f32) -> bool {
    loom::click(state, x, y) || stonecutter::click(state, x, y)
}

pub(super) fn on_wheel(state: &mut State, delta: f32) -> bool {
    loom::wheel(state, delta) || stonecutter::wheel(state, delta)
}

pub(super) fn loom_view(state: &State) -> Option<super::draw::LoomView> {
    loom::view(state)
}

pub(super) fn stone_view(state: &State) -> Option<super::draw::StoneView> {
    stonecutter::view(state)
}

pub(super) fn clear(state: &mut State, id: &str) {
    if let Some(slot) = items::slot_of(state, id) {
        state.items.menu.inventory.set_content(slot, None);
    }
}
