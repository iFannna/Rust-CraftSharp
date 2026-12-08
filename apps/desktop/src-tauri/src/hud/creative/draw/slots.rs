use super::regions::visible_slots;
use super::*;
use crate::hud::item::menu::Content;

pub(super) fn draw_slots(
    frame: &mut Frame,
    layout: &Layout,
    screen: &Screen,
    file_icon: Option<&std::rc::Rc<crate::hud::sprite::Sprite>>,
) {
    for (slot, stack) in visible_slots(screen) {
        if let Some(rect) = slot_rect(layout, screen, slot) {
            draw_slot(frame, layout, screen, slot, rect, stack, file_icon);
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
    file_icon: Option<&std::rc::Rc<crate::hud::sprite::Sprite>>,
) {
    if let Some((preview, capped)) = screen.drag_preview(slot) {
        fill_white(frame, rect);
        match preview {
            Content::Item(stack) => {
                let count = capped.then_some((stack.count, 0xFFFF55));
                draw_stack_count(frame, layout, screen.cursor, stack, rect, count);
            }
            Content::File(_) => {
                if let Some(icon) = file_icon {
                    frame.draw(icon, rect.x, rect.y, rect.w, rect.h);
                }
            }
        }
        return;
    }
    if screen.drag_highlight(slot) {
        fill_white(frame, rect);
    }
    if screen.drag_hides_slot(slot) {
        return;
    }
    if let Some(stack) = stack {
        draw_stack(frame, layout, screen.cursor, stack, rect);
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
            let blend = |shift: u32| -> u32 { 128 + ((dst >> shift & 0xff) * 127 / 255).min(255) };
            frame.pixels[index] =
                (blend(24) << 24) | (blend(16) << 16) | (blend(8) << 8) | blend(0);
        }
    }
}

pub(super) fn draw_stack(
    frame: &mut Frame,
    layout: &Layout,
    cursor: (f32, f32),
    stack: ItemStack,
    rect: Rect,
) {
    draw_stack_count(frame, layout, cursor, stack, rect, None);
}

/// 按窗口物理像素绘制物品图标与数量；`cursor` 用于指南针朝向。
pub(super) fn draw_stack_count(
    frame: &mut Frame,
    layout: &Layout,
    cursor: (f32, f32),
    stack: ItemStack,
    rect: Rect,
    count: Option<(u16, u32)>,
) {
    let unit = layout.unit();
    let angle = (cursor.1 - (rect.y + rect.h * 0.5))
        .atan2(cursor.0 - (rect.x + rect.w * 0.5))
        .to_degrees();

    let look = crate::hud::items::tint_look(stack.components.as_deref());
    let base = if look == 0 {
        icons::icon_angled(stack.def, unit as u32, Some(angle))
    } else {
        icons::icon_look(stack.def, unit as u32, look)
    };
    let Some(base) = base else {
        return;
    };
    // 附魔光效按当前动画帧合成在基础图标上；已有静态光效的不重复叠加。
    let sprite = match icons::glint(stack.def, unit as u32, &base) {
        Some(sprite) => sprite,
        None if !stack.enchantments.is_empty() => {
            icons::glint_item(crate::hud::item::item_ref(stack.def).0, &base).unwrap_or(base)
        }
        None => base,
    };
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
