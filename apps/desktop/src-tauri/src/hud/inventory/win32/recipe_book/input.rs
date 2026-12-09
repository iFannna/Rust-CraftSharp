//! 合成书的鼠标、键盘与输入法交互

use super::{draw, place, Hover, Overlay, OverlayButton, State};
use super::{PANEL_LEFT, PANEL_WIDTH, PER_PAGE, TAB_LEFT};
use crate::hud::item::recipe;
use crate::hud::win32 as w;

fn search_rect() -> (f32, f32, f32, f32) {
    (PANEL_LEFT + 8.0, 13.0, 98.0, 14.0)
}

fn filter_rect() -> (f32, f32, f32, f32) {
    (PANEL_LEFT + 110.0, 12.0, 26.0, 16.0)
}

fn page_rect(forward: bool) -> (f32, f32, f32, f32) {
    (
        if forward {
            PANEL_LEFT + 93.0
        } else {
            PANEL_LEFT + 38.0
        },
        137.0,
        12.0,
        17.0,
    )
}

fn inside(rect: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= rect.0 && x < rect.0 + rect.2 && y >= rect.1 && y < rect.1 + rect.3
}

fn button_rect(slot: usize) -> (f32, f32, f32, f32) {
    (
        PANEL_LEFT + 11.0 + 25.0 * (slot % 5) as f32,
        31.0 + 25.0 * (slot / 5) as f32,
        25.0,
        25.0,
    )
}

fn tab_at(state: &State, x: f32, y: f32) -> Option<usize> {
    let unit = state.unit;
    for (tab, top) in super::tab_rows(state) {
        let left = TAB_LEFT
            - if state.recipe_book.tab == tab {
                2.0
            } else {
                0.0
            };
        let rect = (left, top, 35.0, 27.0);
        if inside(rect, x / unit, y / unit) {
            return Some(tab);
        }
    }
    None
}

fn button_at(state: &State, x: f32, y: f32) -> Option<(usize, usize)> {
    let gx = x / state.unit;
    let gy = y / state.unit;
    for slot in 0..PER_PAGE {
        if inside(button_rect(slot), gx, gy) {
            let collection = state
                .recipe_book
                .visible()
                .get(state.recipe_book.page * PER_PAGE + slot)?;
            return Some((slot, *collection));
        }
    }
    None
}

fn overlay_button_at(state: &State, x: f32, y: f32) -> Option<usize> {
    let overlay = state.recipe_book.overlay.as_ref()?;
    let gx = x / state.unit;
    let gy = y / state.unit;
    overlay.buttons.iter().enumerate().position(|(slot, _)| {
        let left = overlay.x + 4.0 + 25.0 * (slot % overlay.columns) as f32;
        let top = overlay.y + 5.0 + 25.0 * (slot / overlay.columns) as f32;
        inside((left, top, 24.0, 24.0), gx, gy)
    })
}

fn hides(state: &mut State) {
    if state.recipe_book.tooltip {
        state.recipe_book.tooltip = false;
        crate::hud::tooltip::hide();
    }
}

fn set_hover(state: &mut State, hover: Hover) {
    if state.recipe_book.hover == hover {
        return;
    }
    state.recipe_book.hover = hover;
    super::super::surface::render(state);
}

fn show_item_tooltip(state: &mut State, def: u16, multiple: bool) {
    if !state.config.show_tooltip || state.items.menu.carried.is_some() {
        return;
    }
    let mut lines = crate::hud::item::item_tooltip(def, state.lang, state.advanced);
    if multiple {
        let text = if state.lang == 0 {
            "Right Click for More"
        } else {
            "右键查看更多"
        };
        lines.push(vec![crate::hud::creative::Run {
            text: text.into(),
            color: 0xFFFFFF,
            flags: 0,
        }]);
    }
    show_lines(state, lines);
}

fn show_lines(state: &mut State, lines: Vec<Vec<crate::hud::creative::Run>>) {
    if !state.config.show_tooltip || state.items.menu.carried.is_some() {
        return;
    }
    let work = w::work_area(state.hwnd);
    let work = crate::hud::tooltip::RectF {
        left: work.left as f32,
        right: work.right as f32,
        bottom: work.bottom as f32,
    };
    let cursor = w::cursor_pos();
    crate::hud::tooltip::show_runs(
        &lines,
        state.unit,
        (cursor.x as f32, cursor.y as f32),
        &work,
    );
    state.recipe_book.tooltip = true;
}

/// 返回是否落在面板区域，调用方据此跳过格子悬停
pub(crate) fn on_move(state: &mut State, x: f32, y: f32) -> bool {
    if !state.recipe_book.open || state.creative.is_some() {
        return false;
    }
    let gx = x / state.unit;
    let gy = y / state.unit;
    if let Some(overlay) = state.recipe_book.overlay.as_mut() {
        let mut hover = None;
        for slot in 0..overlay.buttons.len() {
            let left = overlay.x + 4.0 + 25.0 * (slot % overlay.columns) as f32;
            let top = overlay.y + 5.0 + 25.0 * (slot / overlay.columns) as f32;
            if inside((left, top, 24.0, 24.0), gx, gy) {
                hover = Some(slot);
                break;
            }
        }
        if overlay.hover != hover {
            overlay.hover = hover;
            super::super::surface::render(state);
        }
        if state.recipe_book.overlay.is_some() {
            hides(state);
        }
        return false;
    }
    if !super::panel_contains(state, x, y) {
        if state.recipe_book.hover != Hover::None {
            state.recipe_book.hover = Hover::None;
            hides(state);
            super::super::drag::update_hover(state, None);
            super::super::surface::render(state);
        }
        return false;
    }
    super::super::drag::update_hover(state, None);
    if state.recipe_book.search_drag && state.left_down {
        let inner = (x / state.unit) - (PANEL_LEFT + 29.0);
        let cursor = draw::search_cursor(&state.recipe_book.search.chars, inner);
        state.recipe_book.search.move_to(cursor, true);
        super::super::surface::render(state);
        return true;
    }
    let hover = if inside(search_rect(), gx, gy) {
        Hover::Search
    } else if inside(filter_rect(), gx, gy) {
        Hover::Filter
    } else if let Some(tab) = tab_at(state, x, y) {
        Hover::Tab(tab)
    } else if inside(page_rect(false), gx, gy) && state.recipe_book.page > 0 {
        Hover::Page(false)
    } else if inside(page_rect(true), gx, gy)
        && state.recipe_book.page + 1 < state.recipe_book.pages()
    {
        Hover::Page(true)
    } else if let Some((_, collection)) = button_at(state, x, y) {
        Hover::Recipe(collection)
    } else {
        Hover::None
    };
    set_hover(state, hover);
    if !matches!(
        hover,
        Hover::Recipe(_) | Hover::Filter | Hover::Page(_)
    ) {
        hides(state);
    }
    match hover {
        Hover::Recipe(collection) => {
            let entries = state.recipe_book.entries(collection);
            if let Some(current) = entries.get(state.recipe_book.index() % entries.len().max(1)) {
                let def = recipe::get().recipes()[*current].result;
                show_item_tooltip(state, def, entries.len() > 1);
            }
        }
        Hover::Filter => {
            let text = if state.lang == 0 {
                if state.recipe_book.filter {
                    "Showing Craftable"
                } else {
                    "Showing All"
                }
            } else {
                if state.recipe_book.filter {
                    "仅显示可合成"
                } else {
                    "显示全部"
                }
            };
            show_lines(
                state,
                vec![vec![crate::hud::creative::Run {
                    text: text.into(),
                    color: 0xFFFFFF,
                    flags: 0,
                }]],
            );
        }
        Hover::Page(forward) => {
            let text = if state.lang == 0 {
                if forward {
                    "Next Page"
                } else {
                    "Previous Page"
                }
            } else {
                if forward {
                    "下一页"
                } else {
                    "上一页"
                }
            };
            show_lines(
                state,
                vec![vec![crate::hud::creative::Run {
                    text: text.into(),
                    color: 0xFFFFFF,
                    flags: 0,
                }]],
            );
        }
        _ => {}
    }
    true
}

/// 打开多配方浮层，位置按原版边界收缩
fn open_overlay(state: &mut State, collection: usize, x: f32, y: f32) {
    let entries = state.recipe_book.entries(collection);
    let craftable: Vec<usize> = entries
        .iter()
        .copied()
        .filter(|recipe| state.recipe_book.craftable(*recipe))
        .collect();
    let uncraftable: Vec<usize> = if state.recipe_book.filter {
        Vec::new()
    } else {
        entries
            .iter()
            .copied()
            .filter(|recipe| !state.recipe_book.craftable(*recipe))
            .collect()
    };
    let total = craftable.len() + uncraftable.len();
    if total == 0 {
        return;
    }
    let columns = if total <= 16 { 4 } else { 5 };
    let rows = total.div_ceil(columns);
    let center_x = PANEL_LEFT + PANEL_WIDTH / 2.0;
    let center_y = 13.0 + 166.0 / 2.0;
    let mut left = x;
    let right = left + total.min(columns) as f32 * 25.0;
    if right > center_x + 50.0 {
        left -= 25.0 * ((right - (center_x + 50.0)) / 25.0).floor();
    }
    let mut top = y;
    let bottom = top + rows as f32 * 25.0;
    if bottom > center_y + 50.0 {
        top -= 25.0 * ((bottom - (center_y + 50.0)) / 25.0).ceil();
    }
    if top < center_y - 100.0 {
        top -= 25.0 * ((top - (center_y - 100.0)) / 25.0).ceil();
    }
    let mut buttons = Vec::new();
    for entry in craftable.iter().chain(uncraftable.iter()) {
        buttons.push(OverlayButton {
            recipe: *entry,
            craftable: state.recipe_book.craftable(*entry),
        });
    }
    state.recipe_book.overlay = Some(Overlay {
        buttons,
        x: left,
        y: top,
        columns,
        hover: None,
    });
    super::super::surface::render(state);
}

pub(crate) fn on_left_down(state: &mut State, x: f32, y: f32, shift: bool) -> bool {
    if !state.recipe_book.open || state.creative.is_some() {
        return false;
    }
    if state.recipe_book.overlay.is_some() {
        let placed = overlay_button_at(state, x, y).and_then(|slot| {
            state
                .recipe_book
                .overlay
                .as_ref()
                .and_then(|overlay| overlay.buttons.get(slot))
                .map(|button| button.recipe)
        });
        state.recipe_book.overlay = None;
        hides(state);
        if let Some(recipe) = placed {
            place::place(state, recipe, shift);
        } else {
            super::super::surface::render(state);
        }
        return true;
    }
    let gx = x / state.unit;
    let gy = y / state.unit;
    if !super::panel_contains(state, x, y) {
        if state.recipe_book.focused {
            state.recipe_book.focused = false;
            super::super::surface::render(state);
        }
        return false;
    }
    if inside(page_rect(true), gx, gy) && state.recipe_book.page + 1 < state.recipe_book.pages() {
        state.recipe_book.page += 1;
        hides(state);
        super::super::surface::render(state);
        return true;
    }
    if inside(page_rect(false), gx, gy) && state.recipe_book.page > 0 {
        state.recipe_book.page -= 1;
        hides(state);
        super::super::surface::render(state);
        return true;
    }
    if let Some((_slot, collection)) = button_at(state, x, y) {
        let entries = state.recipe_book.entries(collection);
        if entries.is_empty() {
            return true;
        }
        let current = entries[state.recipe_book.index() % entries.len()];
        state.recipe_book.focused = false;
        state.recipe_book.overlay = None;
        hides(state);
        place::place(state, current, shift);
        return true;
    }
    if inside(search_rect(), gx, gy) {
        state.recipe_book.focused = true;
        state.recipe_book.focus_at = w::ticks();
        state.recipe_book.search_drag = true;
        let inner = gx - (PANEL_LEFT + 29.0);
        let cursor = draw::search_cursor(&state.recipe_book.search.chars, inner);
        state.recipe_book.search.move_to(cursor, false);
        super::super::surface::render(state);
        super::super::ime::sync(state);
        return true;
    }
    if inside(filter_rect(), gx, gy) {
        super::filter_changed(state);
        super::super::surface::render(state);
        return true;
    }
    if let Some(tab) = tab_at(state, x, y) {
        super::tab_changed(state, tab);
        super::super::surface::render(state);
        return true;
    }
    if state.recipe_book.focused {
        state.recipe_book.focused = false;
        super::super::surface::render(state);
    }
    true
}

pub(crate) fn on_right_down(state: &mut State, x: f32, y: f32) -> bool {
    if !state.recipe_book.open || state.creative.is_some() {
        return false;
    }
    if state.recipe_book.overlay.is_some() {
        state.recipe_book.overlay = None;
        super::super::surface::render(state);
        return true;
    }
    if !super::panel_contains(state, x, y) {
        return false;
    }
    if let Some((slot, collection)) = button_at(state, x, y) {
        let entries = state.recipe_book.entries(collection);
        if entries.len() > 1 {
            let (x, y, _, _) = button_rect(slot);
            open_overlay(state, collection, x, y);
        }
    }
    true
}

pub(crate) fn on_left_up(state: &mut State) {
    state.recipe_book.search_drag = false;
}

pub(crate) fn on_key(state: &mut State, vk: u32) {
    if vk == 0x1B {
        state.recipe_book.focused = false;
        super::super::surface::render(state);
        return;
    }
    if vk == 0x0D {
        if let Some(index) = state.recipe_book.last_recipe {
            place::place(state, index, w::key_down(0x10));
        }
        return;
    }
    let ctrl = w::key_down(0x11);
    let search = &mut state.recipe_book.search;
    match vk {
        0x08 => search.backspace(ctrl),
        0x2E => search.delete(ctrl),
        0x25 => {
            let target = if ctrl {
                search.word_position(-1, search.cursor)
            } else {
                search.cursor.saturating_sub(1)
            };
            search.move_to(target, w::key_down(0x10));
        }
        0x27 => {
            let target = if ctrl {
                search.word_position(1, search.cursor)
            } else {
                (search.cursor + 1).min(search.chars.len())
            };
            search.move_to(target, w::key_down(0x10));
        }
        0x24 => {
            let extend = w::key_down(0x10);
            search.move_to(0, extend);
        }
        0x23 => {
            let extend = w::key_down(0x10);
            let end = search.chars.len();
            search.move_to(end, extend);
        }
        0x41 if ctrl => search.select_all(),
        0x43 if ctrl => {
            let text = search.selected_text();
            if !text.is_empty() {
                crate::hud::clipboard::set(&text);
            }
        }
        0x58 if ctrl => {
            let text = search.selected_text();
            if !text.is_empty() {
                crate::hud::clipboard::set(&text);
                search.delete_selected();
            }
        }
        0x56 if ctrl => {
            if let Some(text) = crate::hud::clipboard::get() {
                let filtered: String = text.chars().filter(|ch| !ch.is_control()).collect();
                if !filtered.is_empty() {
                    search.insert(&filtered);
                }
            }
        }
        _ => return,
    }
    super::search_changed(state);
    super::super::surface::render(state);
}

pub(crate) fn on_char(state: &mut State, value: u32) {
    let Some(ch) = char::from_u32(value) else {
        return;
    };
    if ch.is_control() {
        return;
    }
    state.recipe_book.search.insert(&ch.to_string());
    super::search_changed(state);
    super::super::surface::render(state);
}

pub(crate) fn on_preedit(state: &mut State, text: Option<String>) {
    state.recipe_book.search.preedit = text.unwrap_or_default();
    super::super::surface::render(state);
}

pub(crate) fn on_ime(state: &mut State, hwnd: w::Hwnd, lparam: isize) {
    let (result, preedit) = super::super::ime::read(hwnd, lparam);
    if let Some(text) = result {
        state.recipe_book.search.insert(&text);
        state.recipe_book.search.preedit.clear();
        super::search_changed(state);
    }
    if let Some(text) = preedit {
        state.recipe_book.search.preedit = text;
    }
    super::super::surface::render(state);
}

/// 点击配方后清掉幽灵配方；由格子点击路径调用
pub(crate) fn slot(state: &mut State, index: Option<usize>) {
    if let Some(index) = index {
        super::slot_clicked(state, index);
    }
}
