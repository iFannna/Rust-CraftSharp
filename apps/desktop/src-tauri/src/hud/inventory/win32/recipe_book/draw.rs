//! 合成书面板绘制：贴图、页签、搜索框、筛选、配方按钮、翻页与多配方浮层

use crate::hud::inventory::layout::Layout;
use crate::hud::sprite::{self, Frame};

use super::{PANEL_HEIGHT, PANEL_LEFT, PANEL_WIDTH};

const TEXT: u32 = 0xFFFFFF;
const HINT: u32 = 0xAAAAAA;
const PAGE_TEXT: u32 = 0xFFFFFF;

pub(crate) struct TabView {
    pub x: f32,
    pub y: f32,
    pub icons: [Option<u16>; 2],
    pub selected: bool,
}

pub(crate) struct SearchView {
    pub chars: Vec<char>,
    pub cursor: usize,
    pub selection: Option<(usize, usize)>,
    pub preedit: String,
    pub focused: bool,
    pub blink: bool,
}

pub(crate) struct ButtonView {
    pub x: f32,
    pub y: f32,
    pub def: u16,
    pub craftable: bool,
    pub multiple: bool,
    pub same: bool,
}

pub(crate) struct NavView {
    pub x: f32,
    pub hovered: bool,
}

pub(crate) struct OverlayButtonView {
    pub x: f32,
    pub y: f32,
    pub craftable: bool,
    pub hovered: bool,
    /// 每格的候选材料：横纵偏移与物品定义
    pub slots: Vec<(f32, f32, Vec<u16>)>,
}

pub(crate) struct OverlayView {
    pub x: f32,
    pub y: f32,
    pub columns: usize,
    pub rows: usize,
    pub buttons: Vec<OverlayButtonView>,
}

pub(crate) struct View {
    pub lang: usize,
    pub tabs: Vec<TabView>,
    pub search: SearchView,
    pub filter: bool,
    pub filter_hover: bool,
    pub buttons: Vec<ButtonView>,
    pub back: Option<NavView>,
    pub forward: Option<NavView>,
    pub page: Option<(usize, usize)>,
    pub overlay: Option<OverlayView>,
    pub index: usize,
}

fn load(name: &str) -> Option<std::rc::Rc<sprite::Sprite>> {
    if name.ends_with(".png") {
        sprite::load(name)
    } else {
        sprite::load(&format!("{name}.png"))
    }
}
pub(super) fn draw(frame: &mut Frame, unit: f32, view: &View) {
    let panel_x = PANEL_LEFT * unit;
    let panel_y = 0.0;
    if let Some(background) = load("gui/recipe_book") {
        frame.draw_part(
            &background,
            (1, 1, PANEL_WIDTH as u32, PANEL_HEIGHT as u32),
            panel_x,
            panel_y,
            PANEL_WIDTH * unit,
            PANEL_HEIGHT * unit,
        );
    }
    draw_search(frame, unit, view);
    for tab in &view.tabs {
        draw_tab(frame, unit, tab);
    }
    draw_filter(frame, unit, view);
    for button in &view.buttons {
        draw_recipe(frame, unit, button);
    }
    draw_pages(frame, unit, view);
    if let Some(overlay) = &view.overlay {
        draw_overlay(frame, unit, overlay, view.index);
    }
}

fn draw_search(frame: &mut Frame, unit: f32, view: &View) {
    let x = PANEL_LEFT + 25.0;
    let y = 13.0;
    let name = if view.search.focused {
        "text_field_highlighted"
    } else {
        "text_field"
    };
    if let Some(border) = load(&format!("widget/{name}.png")) {
        sprite::draw_nine_slice_gui(
            frame,
            &border,
            200,
            20,
            1,
            x * unit,
            y * unit,
            81.0 * unit,
            14.0 * unit,
            unit,
            false,
        );
    }
    let chars = &view.search.chars;
    let widths: Vec<f32> = chars
        .iter()
        .map(|ch| crate::hud::creative::font::width(&ch.to_string(), 0))
        .collect();
    let mut start = 0usize;
    let cursor = view.search.cursor.min(chars.len());
    while start < cursor && widths[start..cursor].iter().sum::<f32>() > 73.0 {
        start += 1;
    }
    if let Some((from, to)) = view.search.selection {
        let end = to.min(chars.len());
        let begin = from.max(start);
        if end > begin {
            let left = 4.0 + widths[start..begin].iter().sum::<f32>();
            let width = widths[begin..end].iter().sum::<f32>();
            frame.fill(
                (PANEL_LEFT + 25.0 + left) * unit,
                (y + 2.0) * unit,
                width * unit,
                10.0 * unit,
                0x40404040,
            );
        }
    }
    let text: String = chars[start..].iter().collect();
    let text = {
        let mut width = 0.0;
        let mut out = String::new();
        for ch in text.chars() {
            let one: String = std::iter::once(ch).collect();
            let advance = crate::hud::creative::font::width(&one, 0);
            if width + advance > 73.0 {
                break;
            }
            width += advance;
            out.push(ch);
        }
        out
    };
    let row = (PANEL_LEFT + 25.0 + 4.0, y + 3.0);
    if chars.is_empty() && !view.search.focused {
        let hint = if view.lang == 0 {
            "Search..."
        } else {
            "搜索..."
        };
        crate::hud::creative::font::draw_at(frame, row.0, row.1, hint, unit, HINT, true);
    } else {
        crate::hud::creative::font::draw_at(frame, row.0, row.1, &text, unit, TEXT, true);
    }
    let pen = 4.0 + widths[start..cursor].iter().sum::<f32>();
    if !view.search.preedit.is_empty() {
        let text = &view.search.preedit;
        let width = crate::hud::creative::font::width(text, 0);
        crate::hud::creative::font::draw_at(
            frame,
            PANEL_LEFT + 25.0 + pen,
            row.1,
            text,
            unit,
            TEXT,
            true,
        );
        frame.fill(
            (PANEL_LEFT + 25.0 + pen) * unit,
            (row.1 + 9.0) * unit,
            width * unit,
            unit,
            0xFFFFFFFF,
        );
    } else if view.search.focused && view.search.blink {
        if cursor < chars.len() {
            frame.fill(
                (PANEL_LEFT + 25.0 + pen) * unit,
                (row.1 - 1.0) * unit,
                unit,
                10.0 * unit,
                0xFFFFFFFF,
            );
        } else {
            crate::hud::creative::font::draw_at(
                frame,
                PANEL_LEFT + 25.0 + pen + 1.0,
                row.1,
                "_",
                unit,
                TEXT,
                true,
            );
        }
    }
}

fn draw_tab(frame: &mut Frame, unit: f32, tab: &TabView) {
    let name = if tab.selected { "tab_selected" } else { "tab" };
    let x = if tab.selected { tab.x - 2.0 } else { tab.x };
    if let Some(sprite) = load(&format!("recipe_book/{name}")) {
        frame.draw(&sprite, x * unit, tab.y * unit, 35.0 * unit, 27.0 * unit);
    }
    let shift = if tab.selected { -2.0 } else { 0.0 };
    let icons: Vec<(f32, u16)> = match tab.icons {
        [Some(first), Some(second)] => vec![(3.0, first), (14.0, second)],
        [Some(first), None] => vec![(9.0, first)],
        _ => Vec::new(),
    };
    for (offset, def) in icons {
        if let Some(icon) = crate::hud::item::item_icon_look(def, unit.round() as u32, 0) {
            frame.draw(
                &icon,
                (x + offset + shift) * unit,
                (tab.y + 5.0) * unit,
                16.0 * unit,
                16.0 * unit,
            );
        }
    }
}

fn draw_filter(frame: &mut Frame, unit: f32, view: &View) {
    let name = match (view.filter, view.filter_hover) {
        (true, true) => "filter_enabled_highlighted",
        (true, false) => "filter_enabled",
        (false, true) => "filter_disabled_highlighted",
        (false, false) => "filter_disabled",
    };
    if let Some(sprite) = load(&format!("recipe_book/{name}")) {
        frame.draw(
            &sprite,
            (PANEL_LEFT + 110.0) * unit,
            12.0 * unit,
            26.0 * unit,
            16.0 * unit,
        );
    }
}

fn draw_recipe(frame: &mut Frame, unit: f32, button: &ButtonView) {
    let name = match (button.craftable, button.multiple) {
        (true, true) => "slot_many_craftable",
        (true, false) => "slot_craftable",
        (false, true) => "slot_many_uncraftable",
        (false, false) => "slot_uncraftable",
    };
    if let Some(sprite) = load(&format!("recipe_book/{name}")) {
        frame.draw(
            &sprite,
            button.x * unit,
            button.y * unit,
            25.0 * unit,
            25.0 * unit,
        );
    }
    let Some(icon) = crate::hud::item::item_icon_look(button.def, unit.round() as u32, 0) else {
        return;
    };
    let offset = if button.multiple && button.same {
        3.0
    } else {
        4.0
    };
    if button.multiple && button.same {
        frame.draw(
            &icon,
            (button.x + offset + 2.0) * unit,
            (button.y + offset + 2.0) * unit,
            16.0 * unit,
            16.0 * unit,
        );
    }
    frame.draw(
        &icon,
        (button.x + offset) * unit,
        (button.y + offset) * unit,
        16.0 * unit,
        16.0 * unit,
    );
}

fn draw_pages(frame: &mut Frame, unit: f32, view: &View) {
    if let Some((current, total)) = view.page {
        let text = format!("{}/{}", current, total);
        let width = crate::hud::creative::font::width(&text, 0);
        crate::hud::creative::font::draw_at(
            frame,
            PANEL_LEFT + 73.0 - width / 2.0,
            141.0,
            &text,
            unit,
            PAGE_TEXT,
            true,
        );
    }
    if let Some(back) = &view.back {
        let name = if back.hovered {
            "page_backward_highlighted"
        } else {
            "page_backward"
        };
        if let Some(sprite) = load(&format!("recipe_book/{name}")) {
            frame.draw(
                &sprite,
                back.x * unit,
                137.0 * unit,
                12.0 * unit,
                17.0 * unit,
            );
        }
    }
    if let Some(forward) = &view.forward {
        let name = if forward.hovered {
            "page_forward_highlighted"
        } else {
            "page_forward"
        };
        if let Some(sprite) = load(&format!("recipe_book/{name}")) {
            frame.draw(
                &sprite,
                forward.x * unit,
                137.0 * unit,
                12.0 * unit,
                17.0 * unit,
            );
        }
    }
}

fn draw_overlay(frame: &mut Frame, unit: f32, overlay: &OverlayView, index: usize) {
    if let Some(background) = load("recipe_book/overlay_recipe") {
        sprite::draw_nine_slice_gui(
            frame,
            &background,
            32,
            32,
            4,
            overlay.x * unit,
            overlay.y * unit,
            (overlay.columns * 25 + 8) as f32 * unit,
            (overlay.rows * 25 + 8) as f32 * unit,
            unit,
            false,
        );
    }
    for button in &overlay.buttons {
        let name = match (button.craftable, button.hovered) {
            (true, true) => "crafting_overlay_highlighted",
            (true, false) => "crafting_overlay",
            (false, true) => "crafting_overlay_disabled_highlighted",
            (false, false) => "crafting_overlay_disabled",
        };
        if let Some(sprite) = load(&format!("recipe_book/{name}")) {
            frame.draw(
                &sprite,
                button.x * unit,
                button.y * unit,
                24.0 * unit,
                24.0 * unit,
            );
        }
        for (dx, dy, defs) in &button.slots {
            if defs.is_empty() {
                continue;
            }
            let def = defs[index % defs.len()];
            if let Some(icon) = crate::hud::item::item_icon_look(def, unit.round() as u32, 0) {
                frame.draw(
                    &icon,
                    (button.x + 2.0 + dx) * unit,
                    (button.y + 2.0 + dy) * unit,
                    6.0 * unit,
                    6.0 * unit,
                );
            }
        }
    }
}

/// 容器上的小绿书按钮
pub(super) fn draw_button(frame: &mut Frame, layout: &Layout, x: f32, y: f32, hovered: bool) {
    let unit = layout.unit;
    let name = if hovered {
        "recipe_book/button_highlighted"
    } else {
        "recipe_book/button"
    };
    if let Some(sprite) = load(name) {
        frame.draw(
            &sprite,
            layout.origin + x * unit,
            y * unit,
            20.0 * unit,
            18.0 * unit,
        );
    }
}

/// 输入时定位搜索框，返回点击处的字符下标
pub(super) fn search_cursor(chars: &[char], x: f32) -> usize {
    let mut pen = 0.0;
    for (index, ch) in chars.iter().enumerate() {
        let one: String = std::iter::once(*ch).collect();
        let width = crate::hud::creative::font::width(&one, 0);
        if x < pen + width / 2.0 {
            return index;
        }
        pen += width;
    }
    chars.len()
}
