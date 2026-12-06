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

use slots::{draw_slots, draw_stack};

const TITLE_COLOR: u32 = 0x404040;
const COUNT_COLOR: u32 = 0xFFFFFF;

mod regions;
mod slots;
#[cfg(test)]
mod tests;
mod tooltip;

pub use regions::{animated_regions, cursor_regions, hover_region, slot_rect};
pub use tooltip::{carried_frame, draw_tooltip, tooltip_size};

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
        frame.draw_source(
            &background,
            0,
            0,
            195,
            136,
            panel.x,
            panel.y,
            panel.w,
            panel.h,
        );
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
            let mouse_gui = (
                screen.cursor.0 / layout.unit(),
                screen.cursor.1 / layout.unit(),
            );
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
            if let Some(preview) = player::preview(
                layout.unit() as u32,
                mouse_gui,
                &equipment,
                &screen.animation(),
            ) {
                frame.draw(&preview, area.x, area.y, area.w, area.h);
            }
        }
    }

    // 6. 标题
    let tab = &data.tabs[screen.selected];
    if tab.title_visible {
        let (x, y) = (8.0, 6.0 + layout::PANEL_Y);
        font::draw_line(
            frame,
            layout,
            x,
            y,
            &tab.title[screen.lang],
            TITLE_COLOR,
            false,
        );
    }

    // 7. 悬停底色（背后层）
    if let Some(slot) = screen.hover {
        if let Some(rect) = slot_rect(layout, screen, slot) {
            if let Some(sprite) = sprite::load("gui/sprites/container/slot_highlight_back.png") {
                frame.draw(
                    &sprite,
                    rect.x - 4.0 * unit,
                    rect.y - 4.0 * unit,
                    24.0 * unit,
                    24.0 * unit,
                );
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
                frame.draw(
                    &sprite,
                    rect.x - 4.0 * unit,
                    rect.y - 4.0 * unit,
                    24.0 * unit,
                    24.0 * unit,
                );
            }
        }
    }

    #[cfg(not(windows))]
    if let Some(carried) = screen.menu.carried {
        if let Some(count) = screen.carried_count() {
            let mouse = screen.mouse;
            let x = mouse.0 - 8.0 * unit;
            let y = mouse.1 - 8.0 * unit;
            let stack = ItemStack {
                def: carried.def,
                count,
            };
            draw_stack(
                frame,
                layout,
                screen,
                stack,
                Rect::new(x, y, 16.0 * unit, 16.0 * unit),
            );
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
    sprite::load(&format!(
        "gui/sprites/container/creative_inventory/tab_{row}_{state}_{variant}.png"
    ))
}

fn draw_tab_background(frame: &mut Frame, layout: &Layout, index: usize, selected: bool) {
    let Some(sprite) = tab_sprite(index, selected) else {
        return;
    };
    let rect = layout.tab(&data::get().tabs[index]);
    frame.draw(&sprite, rect.x, rect.y, rect.w, rect.h);
}

fn draw_tab_icon(frame: &mut Frame, layout: &Layout, screen: &Screen, index: usize) {
    let tab = &data::get().tabs[index];
    let rect = layout.tab(tab);
    let unit = layout.unit();
    let icon_x = rect.x + 5.0 * unit;
    let icon_y = rect.y + if tab.row == data::Row::Top { 9.0 } else { 7.0 } * unit;
    draw_stack(
        frame,
        layout,
        screen,
        ItemStack {
            def: tab.icon,
            count: 1,
        },
        Rect::new(icon_x, icon_y, 16.0 * unit, 16.0 * unit),
    );
}

fn draw_scroller(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    let enabled = screen.can_scroll();
    let name = if enabled {
        "gui/sprites/container/creative_inventory/scroller.png"
    } else {
        "gui/sprites/container/creative_inventory/scroller_disabled.png"
    };
    let Some(sprite) = sprite::load(name) else {
        return;
    };
    let track = layout.scroller_track();
    frame.draw(
        &sprite,
        track.x,
        track.y + layout.scroller_offset(screen.scroll),
        12.0 * layout.unit(),
        15.0 * layout.unit(),
    );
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
    let width =
        |slice: &[char]| -> f32 { font::width(&slice.iter().collect::<String>(), screen.lang) };
    if let Some((sel_start, sel_end)) = screen.search.selection() {
        let s = sel_start.max(start);
        if sel_end > s {
            let left = x + width(&chars[start..s]);
            invert_rect(
                frame,
                left * unit,
                (y - 1.0) * unit,
                width(&chars[s..sel_end]) * unit,
                11.0 * unit,
            );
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
            frame.fill(
                (x + offset) * unit,
                (y - 1.0) * unit,
                unit,
                11.0 * unit,
                0xFFFFFFFF,
            );
        } else {
            font::draw_line(frame, layout, x + offset + 1.0, y, "_", 0xFFFFFF, true);
        }
    }
    // 输入法预编辑
    if !screen.search.preedit.is_empty() {
        let offset = width(&chars[start..cursor]);
        let preedit_width = font::width(&screen.search.preedit, screen.lang);
        font::draw_line(
            frame,
            layout,
            x + offset,
            y,
            &screen.search.preedit,
            0xFFFFFF,
            true,
        );
        frame.fill(
            (x + offset) * unit,
            (y + 9.0) * unit,
            preedit_width * unit,
            unit,
            0xFFFFFFFF,
        );
    }
}
