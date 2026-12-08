use super::slots::{draw_stack, draw_stack_count};
use super::*;

/// 光标跟随的手持物图标帧（独立分层窗口用）
/// 帧比图标多出 2 GUI 像素，容纳原版数量文字右下溢出的阴影
pub fn carried_frame(screen: &Screen, unit: f32) -> Option<Frame> {
    let carried = screen.menu.carried_item()?;
    let count = screen.carried_count()?;
    let size = (18.0 * unit).round().max(1.0) as u32;
    let icon = (16.0 * unit).round().max(1.0) as f32;
    let mut frame = Frame::new(size, size);
    let layout = Layout::new(unit);
    let stack = ItemStack {
        def: carried.def,
        count,
        enchantments: carried.enchantments,
    };
    draw_stack(
        &mut frame,
        &layout,
        screen.cursor,
        stack,
        Rect::new(0.0, 0.0, icon, icon),
    );
    Some(frame)
}

/// 光标跟随的手持物帧：与创造窗口相同，但不需要 `Screen`。
pub fn carried_frame_for(
    stack: ItemStack,
    cursor: (f32, f32),
    unit: f32,
) -> Option<Frame> {
    let size = (18.0 * unit).round().max(1.0) as u32;
    let icon = (16.0 * unit).round().max(1.0) as f32;
    let mut frame = Frame::new(size, size);
    let layout = Layout::new(unit);
    draw_stack_count(
        &mut frame,
        &layout,
        cursor,
        stack,
        Rect::new(0.0, 0.0, icon, icon),
        None,
    );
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
    let height = if lines.len() <= 1 {
        8.0
    } else {
        10.0 * lines.len() as f32
    };
    (width, height)
}

/// 绘制 tooltip 背景、边框与文字（目标帧尺寸 = (w+24)*unit x (h+24)*unit）。
pub fn draw_tooltip(frame: &mut Frame, lines: &[Vec<data::Run>], unit: f32) {
    let (text_width, text_height) = tooltip_size(lines);
    let width = (text_width + 24.0) * unit;
    let height = (text_height + 24.0) * unit;
    if let Some(background) = sprite::load("gui/sprites/tooltip/background.png") {
        sprite::draw_nine_slice_gui(
            frame,
            &background,
            100,
            100,
            9,
            0.0,
            0.0,
            width,
            height,
            unit,
            false,
        );
    }
    if let Some(border) = sprite::load("gui/sprites/tooltip/frame.png") {
        sprite::draw_nine_slice_gui(
            frame, &border, 100, 100, 10, 0.0, 0.0, width, height, unit, true,
        );
    }
    let layout = Layout::new(unit);
    let mut y = 12.0;
    for (index, line) in lines.iter().enumerate() {
        font::draw_runs(frame, &layout, 12.0, y, line, true);
        y += if index == 0 && lines.len() > 1 {
            12.0
        } else {
            10.0
        };
    }
}
