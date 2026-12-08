use super::*;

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
        Slot::Trash => data_tab
            .kind
            .eq(&Kind::Inventory)
            .then(|| layout.trash_slot()),
        Slot::Extra(_) => None,
    }
}

/// 悬停高亮覆盖的格子区域（四周各多 4 个 GUI 像素）
pub fn hover_region(layout: &Layout, screen: &Screen, slot: Slot) -> Option<Rect> {
    let rect = slot_rect(layout, screen, slot)?;
    let unit = layout.unit();
    Some(Rect::new(
        rect.x - 4.0 * unit,
        rect.y - 4.0 * unit,
        24.0 * unit,
        24.0 * unit,
    ))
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
            .filter(|(_, stack)| stack.as_ref().is_some_and(|stack| wanted(stack.def)))
            .filter_map(|(slot, _)| slot_rect(layout, screen, slot)),
    );
    regions
}

/// 当前页面会绘制的格子与其中物品，按绘制顺序排列
pub(super) fn visible_slots(screen: &Screen) -> Vec<(Slot, Option<ItemStack>)> {
    let kind = data::get().tabs[screen.selected].kind;
    let mut slots = Vec::with_capacity(45);
    if kind != Kind::Inventory {
        let start = screen.row_index() * 9;
        for cell in 0..45u8 {
            slots.push((
                Slot::Creative(cell),
                screen.items.get(start + cell as usize).cloned().flatten(),
            ));
        }
    } else {
        let inventory = &screen.menu.inventory;
        for index in 0..4u8 {
            slots.push((Slot::Armor(index), inventory.stack(Slot::Armor(index))));
        }
        slots.push((Slot::Offhand, inventory.stack(Slot::Offhand)));
        for index in 0..27u8 {
            slots.push((Slot::Main(index), inventory.stack(Slot::Main(index))));
        }
    }
    for index in 0..9u8 {
        slots.push((
            Slot::Hotbar(index),
            screen.menu.inventory.stack(Slot::Hotbar(index)),
        ));
    }
    slots
}
