//! 附魔台右侧三档位：底图、等级珠子、银河字母与成本数字。

use crate::hud::creative::font;
use crate::hud::inventory::layout::Layout;
use crate::hud::sprite::{self, Frame};

use super::names;
use super::View;

const SLOT: &str = "gui/sprites/container/enchanting_table/enchantment_slot.png";
const SLOT_DISABLED: &str = "gui/sprites/container/enchanting_table/enchantment_slot_disabled.png";
const SLOT_HOVERED: &str = "gui/sprites/container/enchanting_table/enchantment_slot_highlighted.png";
const LEVELS: [&str; 3] = [
    "gui/sprites/container/enchanting_table/level_1.png",
    "gui/sprites/container/enchanting_table/level_2.png",
    "gui/sprites/container/enchanting_table/level_3.png",
];
const LEVELS_DISABLED: [&str; 3] = [
    "gui/sprites/container/enchanting_table/level_1_disabled.png",
    "gui/sprites/container/enchanting_table/level_2_disabled.png",
    "gui/sprites/container/enchanting_table/level_3_disabled.png",
];

const TEXT: u32 = 0x685E4A;
const TEXT_HOVER: u32 = 0xFFFF80;
const TEXT_DISABLED: u32 = 0x342F25;
const COST: u32 = 0x80FF20;
const COST_DISABLED: u32 = 0x407F10;

pub fn draw(frame: &mut Frame, layout: &Layout, view: &View) {
    let unit = layout.unit;
    for (index, row) in layout.rows.iter().take(3).enumerate() {
        let cost = view.offers[index].cost;
        if cost <= 0 {
            draw_sprite(frame, SLOT_DISABLED, row.left, row.top, row.width, row.height);
            continue;
        }
        let (text, cost_color) = if view.enabled(index) {
            let hovered = view.hover == Some(index);
            draw_sprite(
                frame,
                if hovered { SLOT_HOVERED } else { SLOT },
                row.left,
                row.top,
                row.width,
                row.height,
            );
            draw_sprite(
                frame,
                LEVELS[index],
                row.left + unit,
                row.top + unit,
                16.0 * unit,
                16.0 * unit,
            );
            (if hovered { TEXT_HOVER } else { TEXT }, COST)
        } else {
            draw_sprite(frame, SLOT_DISABLED, row.left, row.top, row.width, row.height);
            draw_sprite(
                frame,
                LEVELS_DISABLED[index],
                row.left + unit,
                row.top + unit,
                16.0 * unit,
                16.0 * unit,
            );
            (TEXT_DISABLED, COST_DISABLED)
        };

        let cost_text = cost.to_string();
        let cost_width = font::width(&cost_text, 0);
        let max_width = 86.0 - cost_width;
        let line = names::truncate(&view.texts[index], max_width);
        let x = row.left / unit + 20.0;
        let y = row.top / unit + 2.0;
        names::draw(frame, x, y, line, unit, text);
        font::draw_at(
            frame,
            x + 86.0 - cost_width,
            y + 7.0,
            &cost_text,
            unit,
            cost_color,
            false,
        );
    }
}

fn draw_sprite(frame: &mut Frame, name: &str, left: f32, top: f32, width: f32, height: f32) {
    if let Some(sprite) = sprite::load(name) {
        frame.draw(&sprite, left, top, width, height);
    }
}
