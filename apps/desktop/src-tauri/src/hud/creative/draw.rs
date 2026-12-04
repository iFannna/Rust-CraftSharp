//! 创造物品栏绘制：全部按 26.3 原版 GUI 坐标与 16 进制贴图合成。

use std::rc::Rc;

use super::data::{self, Kind};
use super::font;
use super::icons;
use super::layout::{self, Layout, Rect, PANEL_Y};
use super::player;
use super::screen::{ItemStack, Screen, Slot};
use crate::hud::sprite::{self, Frame, Sprite};

const TITLE_COLOR: u32 = 0x404040;
const COUNT_COLOR: u32 = 0xFFFFFF;

pub fn render(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    let data = data::get();
    let unit = layout.unit();
    frame.clear();

    // 1. 未选中的标签页
    for (index, tab) in data.tabs.iter().enumerate() {
        if index != screen.selected {
            let _ = tab;
            draw_tab_background(frame, layout, index, false);
            draw_tab_icon(frame, layout, screen, index);
        }
    }

    // 2. 当前页容器背景
    let panel = layout.panel();
    if let Some(background) = container_texture(screen.selected) {
        // 容器贴图是 256x256 图集，只取左上 195x136 的有效区域。
        frame.draw_source(&background, 0, 0, 195, 136, panel.x, panel.y, panel.w, panel.h);
    }

    // 3. 滚动条（原版：只要当前页可滚动就画，滚不动时画禁用态）
    if data.tabs[screen.selected].scroll {
        draw_scroller(frame, layout, screen);
    }

    // 4. 搜索框文本
    if screen.kind() == Kind::Search {
        draw_search_text(frame, layout, screen);
    }

    // 5. 选中标签页
    draw_tab_background(frame, layout, screen.selected, true);
    draw_tab_icon(frame, layout, screen, screen.selected);

    // 生存物品栏页的玩家预览（原版在背景之后、槽位之前绘制）。
    if screen.kind() == Kind::Inventory {
        let mouse_gui = (screen.mouse.0 / layout.unit(), screen.mouse.1 / layout.unit());
        if let Some(preview) = player::preview(layout.unit() as u32, mouse_gui) {
            let area = layout.player_preview();
            frame.draw(&preview, area.x, area.y, area.w, area.h);
        }
    }

    // 6. 标题
    let tab = &data.tabs[screen.selected];
    if tab.title_visible {
        let (x, y) = panel_text(layout, 8.0, 6.0);
        font::draw_line(frame, layout, x, y, &tab.title[screen.lang], TITLE_COLOR, false);
    }

    // 7. 悬停底色（背后层）
    if let Some(slot) = screen.hover {
        if let Some(rect) = slot_rect(layout, screen, slot) {
            if let Some(sprite) = sprite::load("gui/sprites/container/slot_highlight_back.png") {
                frame.draw(&sprite, rect.x - 4.0 * unit, rect.y - 4.0 * unit, 24.0 * unit, 24.0 * unit);
            }
        }
    }

    // 8. 物品（生存页空槽先画装备槽位图标）
    if screen.kind() == Kind::Inventory {
        let unit = layout.unit();
        let armor_icons = [
            "container/slot/helmet.png",
            "container/slot/chestplate.png",
            "container/slot/leggings.png",
            "container/slot/boots.png",
        ];
        for (index, name) in armor_icons.iter().enumerate() {
            if screen.inventory.armor[index].is_none() {
                if let Some(icon) = sprite::load(name) {
                    let rect = layout.armor_slot(index as u8);
                    frame.draw(&icon, rect.x, rect.y, 16.0 * unit, 16.0 * unit);
                }
            }
        }
        if screen.inventory.offhand.is_none() {
            if let Some(icon) = sprite::load("container/slot/shield.png") {
                let rect = layout.offhand_slot();
                frame.draw(&icon, rect.x, rect.y, 16.0 * unit, 16.0 * unit);
            }
        }
    }
    draw_slots(frame, layout, screen);

    // 9. 悬停前景
    if let Some(slot) = screen.hover {
        if let Some(rect) = slot_rect(layout, screen, slot) {
            if let Some(sprite) = sprite::load("gui/sprites/container/slot_highlight_front.png") {
                frame.draw(&sprite, rect.x - 4.0 * unit, rect.y - 4.0 * unit, 24.0 * unit, 24.0 * unit);
            }
        }
    }

    // 10. 光标上的物品
    if let Some(carried) = screen.carried {
        let mouse = screen.mouse;
        let x = mouse.0 - 8.0 * unit;
        let y = mouse.1 - 8.0 * unit;
        draw_stack(frame, layout, screen, carried, Rect::new(x, y, 16.0 * unit, 16.0 * unit));
    }
}

fn container_texture(tab: usize) -> Option<Rc<Sprite>> {
    let background = data::get().tabs[tab].background;
    let name = match background {
        data::Background::Search => "gui/container/creative_inventory/tab_item_search.png",
        data::Background::Inventory => "gui/container/creative_inventory/tab_inventory.png",
        data::Background::Items => "gui/container/creative_inventory/tab_items.png",
    };
    sprite::load(name)
}

fn tab_sprite(index: usize, selected: bool) -> Option<Rc<Sprite>> {
    let tab = &data::get().tabs[index];
    let row = match tab.row {
        data::Row::Top => "top",
        data::Row::Bottom => "bottom",
    };
    let state = if selected { "selected" } else { "unselected" };
    let variant = (tab.col as usize + 1).clamp(1, 7);
    sprite::load(&format!("gui/sprites/container/creative_inventory/tab_{row}_{state}_{variant}.png"))
}

fn draw_tab_background(frame: &mut Frame, layout: &Layout, index: usize, selected: bool) {
    let Some(sprite) = tab_sprite(index, selected) else { return };
    let rect = layout.tab(&data::get().tabs[index]);
    frame.draw(&sprite, rect.x, rect.y, rect.w, rect.h);
}

fn draw_tab_icon(frame: &mut Frame, layout: &Layout, screen: &Screen, index: usize) {
    let tab = &data::get().tabs[index];
    let rect = layout.tab(tab);
    let unit = layout.unit();
    let icon_x = rect.x + 5.0 * unit;
    let icon_y = rect.y + if tab.row == data::Row::Top { 9.0 } else { 7.0 } * unit;
    draw_stack(frame, layout, screen, ItemStack { def: tab.icon, count: 1 }, Rect::new(icon_x, icon_y, 16.0 * unit, 16.0 * unit));
}

fn draw_scroller(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    let enabled = screen.can_scroll();
    let name = if enabled {
        "gui/sprites/container/creative_inventory/scroller.png"
    } else {
        "gui/sprites/container/creative_inventory/scroller_disabled.png"
    };
    let Some(sprite) = sprite::load(name) else { return };
    let unit = layout.unit();
    let track = layout.scroller_track();
    // 原版：yscr = top + 18，滑块 y = yscr + int(95 * scrollOffs)。
    let offset = (95.0 * screen.scroll).round() * unit;
    frame.draw(&sprite, track.x, track.y + offset, 12.0 * unit, 15.0 * unit);
}

fn invert_rect(frame: &mut Frame, x: f32, y: f32, width: f32, height: f32) {
    let left = x.round() as i32;
    let top = y.round() as i32;
    let right = (x + width).round() as i32;
    let bottom = (y + height).round() as i32;
    for py in top.max(0)..bottom.min(frame.height as i32) {
        for px in left.max(0)..right.min(frame.width as i32) {
            let index = (py as u32 * frame.width + px as u32) as usize;
            let pixel = frame.pixels[index];
            if pixel >> 24 == 0 {
                continue;
            }
            let r = 255 - (pixel >> 16 & 0xff);
            let g = 255 - (pixel >> 8 & 0xff);
            let b = 255 - (pixel & 0xff);
            frame.pixels[index] = (pixel & 0xff00_0000) | (r << 16) | (g << 8) | b;
        }
    }
}

fn draw_search_text(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    let box_rect = layout.search_box();
    let unit = layout.unit();
    let (x, y) = (box_rect.x / unit, box_rect.y / unit);
    const INNER_WIDTH: f32 = 80.0;
    let chars = &screen.search.chars;
    let cursor = screen.search.cursor.min(chars.len());
    // 原版 EditBox：保证光标在可视区内，超宽时左侧滚动。
    let mut start = 0usize;
    while start < cursor {
        let piece: String = chars[start..cursor].iter().collect();
        if font::width(&piece, screen.lang) <= INNER_WIDTH {
            break;
        }
        start += 1;
    }
    let width = |slice: &[char]| -> f32 { font::width(&slice.iter().collect::<String>(), screen.lang) };
    // 选中区：原版 GUI_INVERT + GUI_TEXT_HIGHLIGHT（近似为反色矩形）
    if let Some((sel_start, sel_end)) = screen.search.selection() {
        let s = sel_start.max(start);
        if sel_end > s {
            let left = x + width(&chars[start..s]);
            invert_rect(frame, left * unit, (y - 1.0) * unit, width(&chars[s..sel_end]) * unit, 11.0 * unit);
        }
    }
    // 可见文本
    let mut display = String::new();
    let mut display_width = 0.0;
    for ch in &chars[start..] {
        let one: String = std::iter::once(*ch).collect();
        let advance = font::width(&one, screen.lang);
        if display_width + advance > INNER_WIDTH {
            break;
        }
        display.push(*ch);
        display_width += advance;
    }
    font::draw_line(frame, layout, x, y, &display, 0xFFFFFF, true);
    // 光标：原版在不处于末尾时画 1×11 竖线，末尾画 "_" 字符。
    if screen.search.focused && screen.cursor_blink() {
        let offset = width(&chars[start..cursor]);
        if cursor < chars.len() {
            frame.fill((x + offset) * unit, (y - 1.0) * unit, unit, 11.0 * unit, 0xFFFFFFFF);
        } else {
            font::draw_line(frame, layout, x + offset + 1.0, y, "_", 0xFFFFFF, true);
        }
    }
    // 输入法预编辑
    if !screen.search.preedit.is_empty() {
        let offset = width(&chars[start..cursor]);
        let preedit_width = font::width(&screen.search.preedit, screen.lang);
        font::draw_line(frame, layout, x + offset, y, &screen.search.preedit, 0xFFFFFF, true);
        frame.fill((x + offset) * unit, (y + 9.0) * unit, preedit_width * unit, unit, 0xFFFFFFFF);
    }
}

fn slot_rect(layout: &Layout, screen: &Screen, slot: Slot) -> Option<Rect> {
    let data_tab = &data::get().tabs[screen.selected];
    match slot {
        Slot::Creative(cell) => {
            let row = cell / 9;
            let col = cell % 9;
            Some(layout.slot(row, col))
        }
        Slot::Hotbar(index) => Some(layout.hotbar_slot(index)),
        Slot::Main(index) => Some(layout.main_slot(index)),
        Slot::Armor(index) => Some(layout.armor_slot(index)),
        Slot::Offhand => Some(layout.offhand_slot()),
        Slot::Trash => data_tab.kind.eq(&Kind::Inventory).then(|| layout.trash_slot()),
    }
}

fn draw_slots(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    let data = data::get();
    let kind = data.tabs[screen.selected].kind;
    if kind != Kind::Inventory {
        let rows = screen.row_index();
        for cell in 0..45u8 {
            let index = rows * 9 + cell as usize;
            if let Some(Some(def)) = screen.items.get(index) {
                draw_stack(frame, layout, screen, ItemStack::one(*def), layout.slot(cell / 9, cell % 9));
            }
        }
    } else {
        for index in 0..4u8 {
            if let Some(stack) = screen.inventory.armor[index as usize] {
                draw_stack(frame, layout, screen, stack, layout.armor_slot(index));
            }
        }
        if let Some(stack) = screen.inventory.offhand {
            draw_stack(frame, layout, screen, stack, layout.offhand_slot());
        }
        for index in 0..27u8 {
            if let Some(stack) = screen.inventory.main[index as usize] {
                draw_stack(frame, layout, screen, stack, layout.main_slot(index));
            }
        }
        let _ = data;
    }
    for index in 0..9u8 {
        if let Some(stack) = screen.inventory.hotbar[index as usize] {
            draw_stack(frame, layout, screen, stack, layout.hotbar_slot(index));
        }
    }
}

fn draw_stack(frame: &mut Frame, layout: &Layout, screen: &Screen, stack: ItemStack, rect: Rect) {
    let unit = layout.unit();
    let angle = (screen.cursor.1 - (rect.y + rect.h * 0.5))
        .atan2(screen.cursor.0 - (rect.x + rect.w * 0.5))
        .to_degrees();

    let Some(sprite) = icons::icon_angled(stack.def, unit as u32, Some(angle)) else { return };
    frame.draw(&sprite, rect.x, rect.y, rect.w, rect.h);
    if stack.count > 1 {
        let unit = layout.unit();
        let text = stack.count.to_string();
        let width = font::width(&text, 0);
        let x = rect.x / unit + 17.0 - width;
        let y = rect.y / unit + 9.0;
        font::draw_line(frame, layout, x, y, &text, COUNT_COLOR, true);
    }
}

fn panel_text(layout: &Layout, x: f32, y: f32) -> (f32, f32) {
    (x, y + PANEL_Y)
}

#[allow(dead_code)]
fn unused(layout: &Layout) -> f32 {
    layout::PANEL_W
}



/// 原版 tooltip 的文字区域尺寸（GUI 像素）：w=最大行宽，h=单行 8 或多行 10n。
pub fn tooltip_size(lines: &[Vec<data::Run>]) -> (f32, f32) {
    let mut width: f32 = 0.0;
    for line in lines {
        let mut line_width = 0.0;
        for run in line {
            line_width += font::width(&run.text, 0);
        }
        width = width.max(line_width);
    }
    let height = if lines.len() <= 1 { 8.0 } else { 10.0 * lines.len() as f32 };
    (width, height)
}

/// 绘制 tooltip 背景、边框与文字（目标帧尺寸 = (w+24)*unit x (h+24)*unit）。
pub fn draw_tooltip(frame: &mut Frame, lines: &[Vec<data::Run>], unit: f32) {
    let (text_width, text_height) = tooltip_size(lines);
    let width = (text_width + 24.0) * unit;
    let height = (text_height + 24.0) * unit;
    if let Some(background) = sprite::load("gui/sprites/tooltip/background.png") {
        sprite::draw_nine_slice_gui(frame, &background, 100, 100, 9, 0.0, 0.0, width, height, unit, false);
    }
    if let Some(border) = sprite::load("gui/sprites/tooltip/frame.png") {
        sprite::draw_nine_slice_gui(frame, &border, 100, 100, 10, 0.0, 0.0, width, height, unit, true);
    }
    let layout = Layout::new(unit);
    let mut y = 12.0;
    for (index, line) in lines.iter().enumerate() {
        let mut pen = 12.0;
        for run in line {
            font::draw_line(frame, &layout, pen, y, &run.text, run.color, true);
            pen += font::width(&run.text, 0);
        }
        y += if index == 0 && lines.len() > 1 { 12.0 } else { 10.0 };
    }
}







