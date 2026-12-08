//! 容器派生结果：铁砧、砂轮与合成格修复。

mod anvil;
mod crafting;
mod grindstone;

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

pub(super) fn anvil_active(state: &State) -> bool {
    anvil::active(state)
}

pub(super) fn grindstone_active(state: &State) -> bool {
    grindstone::active(state)
}

pub(super) fn crafting_active(state: &State) -> bool {
    crafting::active(state)
}

/// 当前样式是否带有派生结果格
pub(super) fn active(state: &State) -> bool {
    anvil::active(state) || grindstone::active(state) || crafting::active(state)
}

/// 名称框聚焦时按原版节奏闪烁光标
pub(super) fn sync_timer(state: &mut State) {
    let wanted = state.visible && state.creative.is_none() && anvil::focused(state);
    if wanted == state.caret_timer {
        return;
    }
    state.caret_timer = wanted;
    // SAFETY: 只设置/停止自身窗口定时器
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, super::TIMER_CARET, 300, 0);
        } else {
            w::KillTimer(state.hwnd, super::TIMER_CARET);
        }
    }
}

pub(super) fn clear(state: &mut State, id: &str) {
    if let Some(slot) = items::slot_of(state, id) {
        state.items.menu.inventory.set_content(slot, None);
    }
}
