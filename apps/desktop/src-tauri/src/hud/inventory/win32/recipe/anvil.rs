//! 铁砧：材料修复、耐久合并、附魔合并、重命名与费用。

use crate::hud::creative::screen::SearchBox;
use crate::hud::inventory::enchant::data;
use crate::hud::inventory::win32::{items, State};
use crate::hud::item::menu::{Content, FileRef, Slot};
use crate::hud::item::{is_repair_item, max_damage};
use crate::hud::win32 as w;
use crate::slots::{Enchantment, SlotItem};

const INPUT: &str = "anvil_input";
const ADDITION: &str = "anvil_additional";
const RESULT: &str = "anvil_result";

/// 铁砧界面状态：名称输入框、当前费用与输入快照
pub(crate) struct Ui {
    pub text: SearchBox,
    pub focused: bool,
    pub(crate) input: Option<SlotItem>,
    pub(crate) error: bool,
    pub cost: i32,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            text: SearchBox::default(),
            focused: false,
            input: None,
            error: false,
            cost: 0,
        }
    }
}

struct Plan {
    result: Content,
    cost: i32,
    repair_units: u16,
    only_renaming: bool,
}

pub(super) fn active(state: &State) -> bool {
    items::slot_of(state, RESULT).is_some()
}

pub(super) fn is_result(state: &State, slot: Slot) -> bool {
    super::result_slot(state, RESULT) == Some(slot)
}

pub(super) fn refresh(state: &mut State) {
    let input = super::input(state, INPUT);
    let addition = super::input(state, ADDITION);
    let current = input.as_ref().and_then(items::to_slot_item);
    if state.anvil.input != current {
        state.anvil.input = current;
        let text = default_name(state.lang, input.as_ref());
        state.anvil.text.clear();
        state.anvil.text.insert(&text);
        state
            .anvil
            .text
            .move_to(state.anvil.text.chars.len(), false);
    }
    let name = state.anvil.text.text();
    let plan = compute(state.lang, input.as_ref(), addition.as_ref(), &name);
    state.anvil.focused = input.is_some();
    state.anvil.error = (input.is_some() || addition.is_some()) && plan.is_none();
    state.anvil.cost = plan.as_ref().map_or(0, |plan| plan.cost);
    super::set_result(state, RESULT, plan.map(|plan| plan.result));
}

pub(super) fn take(state: &mut State, quick: bool) -> bool {
    let input = super::input(state, INPUT);
    let addition = super::input(state, ADDITION);
    let name = state.anvil.text.text();
    let Some(plan) = compute(state.lang, input.as_ref(), addition.as_ref(), &name) else {
        return false;
    };
    if !super::deliver(state, plan.result, quick) {
        return false;
    }
    super::clear(state, INPUT);
    if plan.repair_units > 0 {
        if let Some(slot) = items::slot_of(state, ADDITION) {
            let left = state
                .items
                .menu
                .inventory
                .stack(slot)
                .map(|stack| stack.count.saturating_sub(plan.repair_units))
                .unwrap_or(0);
            if left > 0 {
                if let Some(mut stack) = state.items.menu.inventory.stack(slot) {
                    stack.count = left;
                    state.items.menu.inventory.set(slot, Some(stack));
                }
            } else {
                state.items.menu.inventory.set(slot, None);
            }
        }
    } else if !plan.only_renaming {
        super::clear(state, ADDITION);
    }
    if let Some(level) = crate::settings::custom_exp_level() {
        let next = (level - plan.cost).max(0) as i64;
        let _ = crate::settings::set_custom_exp_level(&state.app, next);
    }
    if state.config.anvil_sound {
        crate::hud::sound::anvil(state.config.anvil_volume);
    }
    state.anvil.focused = false;
    items::after_change(state);
    true
}

fn default_name(lang: usize, input: Option<&Content>) -> String {
    match input {
        // 原版名称框显示物品的悬停名：重命名过的物品优先显示自定义名
        Some(Content::Item(stack)) => stack
            .name
            .clone()
            .unwrap_or_else(|| crate::hud::item::item_label(stack.def, lang).0),
        Some(Content::File(_)) => input
            .and_then(items::to_slot_item)
            .map(|item| crate::slots::display_name(&item))
            .unwrap_or_default(),
        None => String::new(),
    }
}

fn custom_name(content: &Content) -> Option<String> {
    match content {
        Content::Item(stack) => stack.name.clone(),
        Content::File(file) => file.display.clone(),
    }
}

fn list_of(content: &Content) -> &[Enchantment] {
    match content {
        Content::Item(stack) => &stack.enchantments,
        Content::File(file) => &file.enchantments,
    }
}

fn repair_cost(content: &Content) -> u32 {
    match content {
        Content::Item(stack) => stack.repair_cost,
        Content::File(_) => 0,
    }
}

fn count(content: &Content) -> u16 {
    match content {
        Content::Item(stack) => stack.count,
        Content::File(_) => 1,
    }
}

fn using_book(addition: &Content) -> bool {
    match addition {
        Content::File(file) => !file.enchantments.is_empty(),
        Content::Item(stack) => {
            crate::hud::item::item_ref(stack.def).0 == "minecraft:enchanted_book"
        }
    }
}

fn compute(
    lang: usize,
    input: Option<&Content>,
    addition: Option<&Content>,
    text: &str,
) -> Option<Plan> {
    let input = input?;
    let mut enchantments: Vec<Enchantment> = list_of(input).to_vec();
    let mut price = 0i32;
    let mut repair_units = 0u16;
    let book = addition.map(using_book).unwrap_or(false);
    let mut damage = match input {
        Content::Item(stack) => stack.damage,
        Content::File(_) => 0,
    };

    if let Some(addition) = addition {
        let repair = match (input, addition) {
            (Content::Item(stack), Content::Item(material)) => {
                max_damage(stack.def).map(|max| (max, is_repair_item(stack.def, material.def)))
            }
            _ => None,
        };
        if let Some((max, true)) = repair {
            let step = max / 4;
            let mut repair_amount = step.min(damage);
            if repair_amount == 0 {
                return None;
            }
            let Content::Item(material) = addition else {
                return None;
            };
            while repair_amount > 0 && repair_units < material.count {
                damage -= repair_amount;
                repair_units += 1;
                price += 1;
                repair_amount = step.min(damage);
            }
        } else {
            if !book {
                let (Content::Item(stack), Content::Item(target)) = (input, addition) else {
                    return None;
                };
                if stack.def != target.def || max_damage(stack.def).is_none() {
                    return None;
                }
            }
            if let (Content::Item(stack), Content::Item(target)) = (input, addition) {
                if let Some(max) = max_damage(stack.def) {
                    if !book {
                        let remaining = max.saturating_sub(stack.damage) as u64
                            + max.saturating_sub(target.damage) as u64
                            + (max as u64) * 12 / 100;
                        let merged = (max as u64).saturating_sub(remaining) as u32;
                        if merged < stack.damage {
                            damage = merged;
                            price += 2;
                        }
                    }
                }
            }
            let mut any_compatible = false;
            let mut any_incompatible = false;
            for source in list_of(addition) {
                let Some(index) = data::get().index(&source.id) else {
                    continue;
                };
                let current = enchantments
                    .iter()
                    .find(|entry| entry.id == source.id)
                    .map(|entry| entry.level)
                    .unwrap_or(0);
                let mut level = if current == source.level {
                    source.level + 1
                } else {
                    current.max(source.level)
                };
                let mut compatible = true;
                for other in &enchantments {
                    if other.id == source.id {
                        continue;
                    }
                    if let Some(other_index) = data::get().index(&other.id) {
                        if data::get().incompatible(index, other_index) {
                            compatible = false;
                            price += 1;
                        }
                    }
                }
                if !compatible {
                    any_incompatible = true;
                    continue;
                }
                any_compatible = true;
                let info = data::get().enchantment(index)?;
                level = level.min(info.max_level as u16);
                match enchantments.iter_mut().find(|entry| entry.id == source.id) {
                    Some(entry) => entry.level = level,
                    None => enchantments.push(Enchantment {
                        id: source.id.clone(),
                        level,
                    }),
                }
                let mut fee = info.anvil_cost.max(0);
                if book {
                    fee = (fee / 2).max(1);
                }
                price = price.saturating_add(fee.saturating_mul(level as i32));
                if count(input) > 1 {
                    price = 40;
                }
            }
            if any_incompatible && !any_compatible {
                return None;
            }
        }
    }

    let custom = custom_name(input);
    let base = default_name(lang, Some(input));
    let current = custom.clone().unwrap_or_else(|| base.clone());
    let shown: String = current.chars().take(50).collect();
    let mut naming = 0;
    let mut name = custom;
    if !text.trim().is_empty() {
        if text != shown {
            naming = 1;
            name = Some(text.to_string());
        }
    } else if name.is_some() {
        naming = 1;
        name = None;
    }
    price += naming;
    if price <= 0 {
        return None;
    }

    let mut cost = repair_cost(input) as i64 + price as i64;
    cost = cost.min(i32::MAX as i64);
    let only_renaming = naming == price;
    if only_renaming {
        cost = cost.min(39);
    }
    let mut base_cost = repair_cost(input);
    if let Some(addition) = addition {
        base_cost = base_cost.max(repair_cost(addition));
    }
    if naming != price || naming == 0 {
        base_cost = base_cost.saturating_mul(2).saturating_add(1);
    }

    let result = match input {
        Content::Item(stack) => {
            let mut result = stack.clone();
            result.enchantments = enchantments;
            result.damage = damage;
            result.name = name;
            result.repair_cost = base_cost;
            if !result.enchantments.is_empty()
                && crate::hud::item::item_ref(result.def).0 == "minecraft:book"
            {
                if let Some((item, variant)) = crate::hud::items::enchanted_book() {
                    if let Some(def) = crate::hud::item::find_item(&item, variant) {
                        result.def = def;
                    }
                }
            }
            Content::Item(result)
        }
        Content::File(file) => Content::File(FileRef {
            path: file.path.clone(),
            display: name,
            enchantments,
        }),
    };
    Some(Plan {
        result,
        cost: cost as i32,
        repair_units,
        only_renaming,
    })
}

/// 铁砧名称框是否持有输入焦点
pub(crate) fn focused(state: &State) -> bool {
    active(state) && state.anvil.focused
}


/// 点击名称框：命中则聚焦并定位光标，返回是否命中
pub(crate) fn click_field(state: &mut State, x: f32, y: f32) -> bool {
    if !active(state) {
        return false;
    }
    let unit = state.unit;
    let left = 62.0 * unit;
    let top = 24.0 * unit;
    let width = 103.0 * unit;
    let height = 12.0 * unit;
    if x < left || x >= left + width || y < top || y >= top + height {
        return false;
    }
    if state.anvil.input.is_none() {
        return true;
    }
    state.tooltip_slot = None;
    super::super::tips::hide_tooltip(state);
    let widths: Vec<f32> = state
        .anvil
        .text
        .chars
        .iter()
        .map(|ch| crate::hud::creative::font::width(&ch.to_string(), 0))
        .collect();
    let cursor = state.anvil.text.cursor.min(widths.len());
    let cursor_px: f32 = widths[..cursor].iter().sum();
    let offset = (cursor_px - 103.0 + 4.0).max(0.0);
    let mut skipped = 0.0;
    let mut start_index = 0;
    while start_index < widths.len() && skipped + widths[start_index] <= offset {
        skipped += widths[start_index];
        start_index += 1;
    }
    let target = (x - left) / unit + skipped;
    let mut pen = 0.0;
    let mut index = start_index;
    for (position, width) in widths.iter().enumerate().skip(start_index) {
        if pen + width / 2.0 > target {
            break;
        }
        pen += width;
        index = position + 1;
    }
    state.anvil.text.move_to(index, false);
    items::after_change(state);
    true
}

pub(crate) fn on_char(state: &mut State, value: u32) {
    let Some(ch) = char::from_u32(value) else {
        return;
    };
    if ch.is_control() {
        return;
    }
    state.anvil.text.insert(&ch.to_string());
    items::after_change(state);
}

pub(crate) fn on_key(state: &mut State, vk: u32) -> bool {
    if !focused(state) {
        return false;
    }
    let ctrl = w::key_down(0x11);
    match vk {
        0x08 => {
            state.anvil.text.backspace(ctrl);
        }
        0x2E => {
            state.anvil.text.delete(ctrl);
        }
        0x25 => {
            let cursor = state.anvil.text.cursor;
            let target = if ctrl {
                state.anvil.text.word_position(-1, cursor)
            } else {
                cursor.saturating_sub(1)
            };
            state.anvil.text.move_to(target, w::key_down(0x10));
        }
        0x27 => {
            let cursor = state.anvil.text.cursor;
            let target = if ctrl {
                state.anvil.text.word_position(1, cursor)
            } else {
                (cursor + 1).min(state.anvil.text.chars.len())
            };
            state.anvil.text.move_to(target, w::key_down(0x10));
        }
        0x24 => {
            let extend = w::key_down(0x10);
            state.anvil.text.move_to(0, extend);
        }
        0x23 => {
            let extend = w::key_down(0x10);
            let end = state.anvil.text.chars.len();
            state.anvil.text.move_to(end, extend);
        }
        0x41 if ctrl => state.anvil.text.select_all(),
        0x43 if ctrl => {
            let text = state.anvil.text.selected_text();
            if !text.is_empty() {
                crate::hud::clipboard::set(&text);
            }
        }
        0x58 if ctrl => {
            let text = state.anvil.text.selected_text();
            if !text.is_empty() {
                crate::hud::clipboard::set(&text);
                state.anvil.text.delete_selected();
            }
        }
        0x56 if ctrl => {
            if let Some(text) = crate::hud::clipboard::get() {
                let filtered: String = text.chars().filter(|ch| !ch.is_control()).collect();
                if !filtered.is_empty() {
                    state.anvil.text.insert(&filtered);
                }
            }
        }
        _ => return false,
    }
    items::after_change(state);
    true
}

pub(crate) fn on_preedit(state: &mut State, text: Option<String>) {
    state.anvil.text.preedit = text.unwrap_or_default();
    items::after_change(state);
}

pub(crate) fn on_commit(state: &mut State, text: String) {
    state.anvil.text.insert(&text);
    state.anvil.text.preedit.clear();
    items::after_change(state);
}

/// 输入法组合事件：已上屏文本写入，组合串只更新预编辑
pub(crate) fn on_ime(state: &mut State, hwnd: w::Hwnd, lparam: isize) {
    let (result, preedit) = super::super::ime::read(hwnd, lparam);
    if let Some(text) = result {
        on_commit(state, text);
    }
    if let Some(text) = preedit {
        on_preedit(state, Some(text));
    }
}
