//! 创造物品栏绘制。

use std::rc::Rc;

use super::data::{self, Kind};
use super::font;
use super::icons;
use super::layout::{self, Layout, Rect};
use super::menu::{ItemStack, Slot};
use super::player;
use super::screen::Screen;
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

    if screen.kind() == Kind::Inventory {
        let area = layout.player_preview();
        // 脏区与预览无关时跳过 3D 光栅化
        if frame.touches(area.x, area.y, area.w, area.h) {
            let mouse_gui = (screen.cursor.0 / layout.unit(), screen.cursor.1 / layout.unit());
            let inventory = &screen.menu.inventory;
            let equipment = player::Equipment {
                armor: [
                    inventory.armor[0].map(|stack| stack.def),
                    inventory.armor[1].map(|stack| stack.def),
                    inventory.armor[2].map(|stack| stack.def),
                    inventory.armor[3].map(|stack| stack.def),
                ],
                // 独立窗口没有快捷栏选中格，主手取第 1 格。
                main_hand: inventory.hotbar[0].map(|stack| stack.def),
                offhand: inventory.offhand.map(|stack| stack.def),
            };
            if let Some(preview) = player::preview(layout.unit() as u32, mouse_gui, &equipment, &screen.animation()) {
                frame.draw(&preview, area.x, area.y, area.w, area.h);
            }
        }
    }

    // 6. 标题
    let tab = &data.tabs[screen.selected];
    if tab.title_visible {
        let (x, y) = (8.0, 6.0 + layout::PANEL_Y);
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
            if screen.menu.inventory.armor[index].is_none() {
                if let Some(icon) = sprite::load(name) {
                    let rect = layout.armor_slot(index as u8);
                    frame.draw(&icon, rect.x, rect.y, 16.0 * unit, 16.0 * unit);
                }
            }
        }
        if screen.menu.inventory.offhand.is_none() {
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

    #[cfg(not(windows))]
    if let Some(carried) = screen.menu.carried {
        if let Some(count) = screen.carried_count() {
            let mouse = screen.mouse;
            let x = mouse.0 - 8.0 * unit;
            let y = mouse.1 - 8.0 * unit;
            let stack = ItemStack { def: carried.def, count };
            draw_stack(frame, layout, screen, stack, Rect::new(x, y, 16.0 * unit, 16.0 * unit));
        }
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
    let track = layout.scroller_track();
    frame.draw(&sprite, track.x, track.y + layout.scroller_offset(screen.scroll), 12.0 * layout.unit(), 15.0 * layout.unit());
}

fn invert_rect(frame: &mut Frame, x: f32, y: f32, width: f32, height: f32) {
    let left = x.round() as i32;
    let top = y.round() as i32;
    let right = (x + width).round() as i32;
    let bottom = (y + height).round() as i32;
    for py in top.max(0)..bottom.min(frame.height as i32) {
        for px in left.max(0)..right.min(frame.width as i32) {
            if !frame.contains(px, py) {
                continue;
            }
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
    let start = screen.search_display_start();
    let width = |slice: &[char]| -> f32 { font::width(&slice.iter().collect::<String>(), screen.lang) };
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

pub fn slot_rect(layout: &Layout, screen: &Screen, slot: Slot) -> Option<Rect> {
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

/// 悬停高亮覆盖的格子区域（四周各多 4 个 GUI 像素）
pub fn hover_region(layout: &Layout, screen: &Screen, slot: Slot) -> Option<Rect> {
    let rect = slot_rect(layout, screen, slot)?;
    let unit = layout.unit();
    Some(Rect::new(rect.x - 4.0 * unit, rect.y - 4.0 * unit, 24.0 * unit, 24.0 * unit))
}

/// 随时间变化的格子区域（附魔光效、动态贴图、时钟）
pub fn animated_regions(screen: &Screen, layout: &Layout) -> Vec<Rect> {
    regions(screen, layout, icons::animated)
}

/// 随光标方向变化的格子区域（指南针）
pub fn cursor_regions(screen: &Screen, layout: &Layout) -> Vec<Rect> {
    regions(screen, layout, icons::follows_cursor)
}

fn regions(screen: &Screen, layout: &Layout, wanted: fn(u16) -> bool) -> Vec<Rect> {
    let unit = layout.unit();
    let mut regions: Vec<Rect> = data::get()
        .tabs
        .iter()
        .filter(|tab| wanted(tab.icon))
        .map(|tab| {
            let rect = layout.tab(tab);
            let icon_y = rect.y + if tab.row == data::Row::Top { 9.0 } else { 7.0 } * unit;
            Rect::new(rect.x + 5.0 * unit, icon_y, 16.0 * unit, 16.0 * unit)
        })
        .collect();
    regions.extend(
        visible_slots(screen)
            .into_iter()
            .filter(|(_, stack)| stack.map(|stack| wanted(stack.def)).unwrap_or(false))
            .filter_map(|(slot, _)| slot_rect(layout, screen, slot)),
    );
    regions
}

/// 当前页面会绘制的格子与其中物品，按绘制顺序排列
fn visible_slots(screen: &Screen) -> Vec<(Slot, Option<ItemStack>)> {
    let kind = data::get().tabs[screen.selected].kind;
    let mut slots = Vec::with_capacity(45);
    if kind != Kind::Inventory {
        let start = screen.row_index() * 9;
        for cell in 0..45u8 {
            slots.push((Slot::Creative(cell), screen.items.get(start + cell as usize).copied().flatten()));
        }
    } else {
        let inventory = &screen.menu.inventory;
        for index in 0..4u8 {
            slots.push((Slot::Armor(index), inventory.armor[index as usize]));
        }
        slots.push((Slot::Offhand, inventory.offhand));
        for index in 0..27u8 {
            slots.push((Slot::Main(index), inventory.main[index as usize]));
        }
    }
    for index in 0..9u8 {
        slots.push((Slot::Hotbar(index), screen.menu.inventory.hotbar[index as usize]));
    }
    slots
}

fn draw_slots(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    for (slot, stack) in visible_slots(screen) {
        if let Some(rect) = slot_rect(layout, screen, slot) {
            draw_slot(frame, layout, screen, slot, rect, stack);
        }
    }
}

fn draw_slot(
    frame: &mut Frame,
    layout: &Layout,
    screen: &Screen,
    slot: Slot,
    rect: Rect,
    stack: Option<ItemStack>,
) {
    if let Some((preview, capped)) = screen.drag_preview(slot) {
        fill_white(frame, rect);
        let count = capped.then_some((preview.count, 0xFFFF55));
        draw_stack_count(frame, layout, screen, preview, rect, count);
        return;
    }
    if screen.drag_hides_slot(slot) {
        return;
    }
    if let Some(stack) = stack {
        draw_stack(frame, layout, screen, stack, rect);
    }
}

fn fill_white(frame: &mut Frame, rect: Rect) {
    let left = rect.x.round().max(0.0) as i32;
    let top = rect.y.round().max(0.0) as i32;
    let right = ((rect.x + rect.w).round() as i32).min(frame.width as i32);
    let bottom = ((rect.y + rect.h).round() as i32).min(frame.height as i32);
    for py in top..bottom {
        for px in left..right {
            if !frame.contains(px, py) {
                continue;
            }
            let index = (py as u32 * frame.width + px as u32) as usize;
            let dst = frame.pixels[index];
            let blend = |shift: u32| -> u32 {
                128 + ((dst >> shift & 0xff) * 127 / 255).min(255)
            };
            frame.pixels[index] = (blend(24) << 24) | (blend(16) << 16) | (blend(8) << 8) | blend(0);
        }
    }
}

fn draw_stack(frame: &mut Frame, layout: &Layout, screen: &Screen, stack: ItemStack, rect: Rect) {
    draw_stack_count(frame, layout, screen, stack, rect, None);
}

fn draw_stack_count(
    frame: &mut Frame,
    layout: &Layout,
    screen: &Screen,
    stack: ItemStack,
    rect: Rect,
    count: Option<(u16, u32)>,
) {
    let unit = layout.unit();
    let angle = (screen.cursor.1 - (rect.y + rect.h * 0.5))
        .atan2(screen.cursor.0 - (rect.x + rect.w * 0.5))
        .to_degrees();

    let Some(base) = icons::icon_angled(stack.def, unit as u32, Some(angle)) else { return };
    // 附魔光效按当前动画帧合成在基础图标上；相同图标（如全部附魔书）共用一次合成。
    let sprite = icons::glint(stack.def, unit as u32, &base).unwrap_or(base);
    frame.draw(&sprite, rect.x, rect.y, rect.w, rect.h);
    let (amount, color) = match count {
        Some((amount, color)) => (amount, color),
        None if stack.count > 1 => (stack.count, COUNT_COLOR),
        None => return,
    };
    let text = amount.to_string();
    let width = font::width(&text, 0);
    let x = rect.x / unit + 17.0 - width;
    let y = rect.y / unit + 9.0;
    font::draw_line(frame, layout, x, y, &text, color, true);
}

/// 光标跟随的手持物图标帧（独立分层窗口用）
/// 帧比图标多出 2 GUI 像素，容纳原版数量文字右下溢出的阴影
pub fn carried_frame(screen: &Screen, unit: f32) -> Option<Frame> {
    let carried = screen.menu.carried?;
    let count = screen.carried_count()?;
    let size = (18.0 * unit).round().max(1.0) as u32;
    let icon = (16.0 * unit).round().max(1.0) as f32;
    let mut frame = Frame::new(size, size);
    let layout = Layout::new(unit);
    let stack = ItemStack { def: carried.def, count };
    draw_stack(&mut frame, &layout, screen, stack, Rect::new(0.0, 0.0, icon, icon));
    Some(frame)
}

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
        font::draw_runs(frame, &layout, 12.0, y, line, true);
        y += if index == 0 && lines.len() > 1 { 12.0 } else { 10.0 };
    }
}








#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::creative::screen::Input;

    fn def(item: &str) -> u16 {
        crate::assets::init_dev_for_tests();
        let data = data::get();
        let item = data.items.iter().position(|id| id == item).expect("item");
        data.stacks.iter().position(|stack| stack.item as usize == item).expect("stack") as u16
    }

    fn center(rect: Rect) -> (f32, f32) {
        (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    fn render(screen: &Screen, layout: &Layout) -> Frame {
        let mut frame = Frame::new((layout::WINDOW_W * layout.unit()) as u32, (layout::WINDOW_H * layout.unit()) as u32);
        render_into(&mut frame, layout, screen);
        frame
    }

    fn render_into(frame: &mut Frame, layout: &Layout, screen: &Screen) {
        super::render(frame, layout, screen);
    }

    #[test]
    fn drag_preview_renders_slot_icons() {
        let layout = Layout::new(6.0);
        let mut screen = Screen::new(1);
        screen.on_open();
        let inventory = data::get().tabs.iter().position(|tab| tab.kind == Kind::Inventory).expect("inventory tab");
        screen.select_tab(inventory, true);
        let planks = def("minecraft:oak_planks");
        screen.menu.carried = Some(ItemStack { def: planks, count: 9 });
        let first = center(layout.main_slot(0));
        let second = center(layout.main_slot(1));
        screen.handle(Input::Down { x: first.0, y: first.1, button: 0, shift: false, ctrl: false }, &layout);
        screen.handle(Input::Move { x: first.0, y: first.1 }, &layout);
        screen.handle(Input::Move { x: second.0, y: second.1 }, &layout);
        let dragged = render(&screen, &layout);

        // 松开后的最终状态：两格各 4 个（9/2 向下取整）余 1。
        screen.handle(Input::Up { x: second.0, y: second.1, button: 0, shift: false }, &layout);
        let released = render(&screen, &layout);

        let count = |frame: &Frame, rect: Rect| -> usize {
            let (x, y) = (rect.x as u32, rect.y as u32);
            let mut total = 0;
            for py in y..(y + rect.h as u32) {
                for px in x..(x + rect.w as u32) {
                    if frame.pixels[(py * frame.width + px) as usize] >> 24 > 0 {
                        total += 1;
                    }
                }
            }
            total
        };
        let diff = |a: &Frame, b: &Frame, rect: Rect| -> usize {
            let (x, y) = (rect.x as u32, rect.y as u32);
            let mut total = 0;
            for py in y..(y + rect.h as u32) {
                for px in x..(x + rect.w as u32) {
                    let index = (py * a.width + px) as usize;
                    if a.pixels[index] != b.pixels[index] {
                        total += 1;
                    }
                }
            }
            total
        };
        // 拖拽预览槽位应已绘制，且原版会给预览加 50% 白底（与松手后不同）。
        assert!(count(&dragged, layout.main_slot(0)) > 0, "拖拽时应显示槽位预览");
        assert!(count(&dragged, layout.main_slot(1)) > 0, "拖拽时应显示槽位预览");
        assert!(diff(&dragged, &released, layout.main_slot(0)) > 0, "预览应带 50% 白底");
    }
}