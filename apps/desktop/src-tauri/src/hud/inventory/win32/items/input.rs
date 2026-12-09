use super::*;

pub(crate) fn on_left_down(state: &mut State, x: f32, y: f32, shift: bool) -> bool {
    if state.items.menu.carried.is_some() {
        state.items.press = None;
        state.items.drag = Some(ItemDrag {
            kind: DragKind::Even,
            slots: Vec::new(),
            indices: Vec::new(),
        });
        hide_tooltip(state);
        return true;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return false;
    };
    if is_file_at(state, index) {
        return false;
    }
    let Some(target) = map_slot(state, index) else {
        return false;
    };
    if shift {
        if !super::quick::shift(state, target) {
            state.items.menu.quick_move(target);
        }
        after_change(state);
        return true;
    }
    state.items.press = Some(ItemPress {
        x,
        y,
        at: w::ticks(),
        button: 0,
    });
    hide_tooltip(state);
    true
}

pub(crate) fn on_left_up(state: &mut State, x: f32, y: f32) -> bool {
    let index = layout::slot_at(&state.layout, x, y);
    let target = index.and_then(|index| map_slot(state, index));
    let now = w::ticks();
    let outside = outside_window(state, x, y);

    if let Some(drag) = state.items.drag.take() {
        if drag.slots.is_empty() {
            if click_carried(state, target, false, now, outside) {
                state.items.last_press = Some((target, now, 0));
                return true;
            }
        } else {
            state.items.menu.drag_place(&drag.slots, drag.kind);
            after_change(state);
            state.items.last_press = Some((target, now, 0));
            return true;
        }
        state.items.last_press = Some((target, now, 0));
        return true;
    }

    let Some(press) = state.items.press.take() else {
        return false;
    };
    if press.button != 0 {
        return true;
    }
    let double = state
        .items
        .last_press
        .map(|(slot, at, button)| {
            slot == target && button == 0 && now.saturating_sub(at) < DOUBLE_CLICK_MS
        })
        .unwrap_or(false);
    state.items.last_press = Some((target, now, 0));
    let Some(target) = target else {
        return true;
    };
    let _ = (press.x, press.y, press.at);
    if double && state.items.menu.carried.is_some() {
        let order: Vec<Slot> = state.items.menu.inventory.slots().collect();
        state.items.menu.pickup_all(&order, false);
        after_change(state);
        return true;
    }
    state.items.menu.pickup(target, false);
    after_change(state);
    true
}

/// 手持物品时的一次点击：放下、合并，或双击收拢；点击界面外丢弃。
fn click_carried(
    state: &mut State,
    target: Option<Slot>,
    secondary: bool,
    now: u64,
    outside: bool,
) -> bool {
    let Some(target) = target else {
        if state.items.menu.carried.is_some() {
            if outside {
                drop_carried(state, secondary);
            }
            return true;
        }
        return false;
    };
    let double = state
        .items
        .last_press
        .map(|(slot, at, button)| {
            slot == Some(target) && button == 0 && now.saturating_sub(at) < DOUBLE_CLICK_MS
        })
        .unwrap_or(false);
    if double && !secondary {
        let order: Vec<Slot> = state.items.menu.inventory.slots().collect();
        state.items.menu.pickup_all(&order, false);
    } else {
        state.items.menu.pickup(target, secondary);
    }
    after_change(state);
    true
}

fn drop_carried(state: &mut State, secondary: bool) {
    if !state.items.menu.drop_carried(secondary) {
        return;
    }
    swing(state);
    after_change(state);
}

/// 原版只把界面贴图外的点击当作丢弃；客户区就是容器贴图加左侧合成书
fn outside_window(state: &State, x: f32, y: f32) -> bool {
    if super::super::recipe_book::panel_contains(state, x, y) {
        return false;
    }
    let left = state.layout.origin;
    let right = left + state.layout.image.0 as f32 * state.unit;
    let bottom = state.layout.image.1 as f32 * state.unit;
    x < left || y < 0.0 || x >= right || y >= bottom
}

pub(crate) fn on_right_down(state: &mut State, x: f32, y: f32) -> bool {
    if state.items.menu.carried.is_some() {
        state.items.press = None;
        state.items.drag = Some(ItemDrag {
            kind: DragKind::Odd,
            slots: Vec::new(),
            indices: Vec::new(),
        });
        hide_tooltip(state);
        return true;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return false;
    };
    if is_file_at(state, index) {
        return false;
    }
    if map_slot(state, index).is_none() {
        return false;
    }
    state.items.press = Some(ItemPress {
        x,
        y,
        at: w::ticks(),
        button: 1,
    });
    hide_tooltip(state);
    true
}

pub(crate) fn on_right_up(state: &mut State, x: f32, y: f32) -> bool {
    let index = layout::slot_at(&state.layout, x, y);
    let target = index.and_then(|index| map_slot(state, index));
    let now = w::ticks();
    if let Some(drag) = state.items.drag.take() {
        if drag.slots.is_empty() {
            click_carried(state, target, true, now, outside_window(state, x, y));
        } else {
            state.items.menu.drag_place(&drag.slots, drag.kind);
            after_change(state);
        }
        return true;
    }
    let Some(press) = state.items.press.take() else {
        return false;
    };
    let _ = press;
    if let Some(target) = target {
        state.items.menu.pickup(target, true);
        after_change(state);
    }
    true
}

pub(crate) fn on_middle_down(state: &mut State, x: f32, y: f32) -> bool {
    if state.items.menu.carried.is_some() {
        state.items.drag = Some(ItemDrag {
            kind: DragKind::Clone,
            slots: Vec::new(),
            indices: Vec::new(),
        });
        return true;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return false;
    };
    let Some(target) = map_slot(state, index) else {
        return false;
    };
    if state.items.menu.is_result(target) {
        return true;
    }
    state.items.menu.clone_slot(target);
    state.file_carry_icon = if state.items.menu.has_file(target) {
        state
            .icons
            .get(index)
            .and_then(Option::as_ref)
            .map(|icon| icon.sprite.clone())
    } else {
        None
    };
    after_change(state);
    true
}

pub(crate) fn on_move(state: &mut State, x: f32, y: f32) -> bool {
    let index = layout::slot_at(&state.layout, x, y);
    if state.items.drag.is_some() {
        if let Some(index) = index {
            if let Some(target) = map_slot(state, index) {
                let (slots, kind) = match &state.items.drag {
                    Some(drag) => (drag.slots.clone(), drag.kind),
                    None => (Vec::new(), DragKind::Even),
                };
                if !slots.contains(&target) && state.items.menu.drag_accepts(target, &slots, kind) {
                    if let Some(drag) = &mut state.items.drag {
                        drag.slots.push(target);
                        drag.indices.push(index);
                    }
                }
            }
        }
        let previous = state.hover;
        state.hover = index;
        hide_tooltip(state);
        // 分发期间手持物浮层跟随光标，目标格即时更新
        sync_carried(state);
        if previous != index {
            let mut slots = Vec::new();
            slots.extend(previous);
            slots.extend(index);
            super::surface::render_slots(state, &slots);
        }
        return true;
    }
    false
}

/// F 与副手交换、数字键与快捷栏交换，按格子数据整体搬运，文件与物品一视同仁。
pub(crate) fn on_key(state: &mut State, key: u32, _ctrl: bool) -> bool {
    let Some(index) = state.hover else {
        return false;
    };
    let Some(layout_slot) = state.layout.slots.get(index) else {
        return false;
    };
    let source = layout_slot.id.clone();
    let target = if key == 0x46 {
        "offhand".to_string()
    } else if (0x31..=0x39).contains(&key) {
        format!("hotbar_{}", key - 0x31)
    } else {
        return false;
    };
    if source == target || layout::slot_index(&state.layout, &target).is_none() {
        return true;
    }
    if map_slot(state, index).is_some_and(|slot| state.items.menu.is_result(slot)) {
        return true;
    }
    let target_index = layout::slot_index(&state.layout, &target).unwrap_or(0);
    if map_slot(state, target_index).is_some_and(|slot| state.items.menu.is_result(slot)) {
        return true;
    }
    let scope = state.config.scope();
    if grindstone_input(&source) && !accepts_grindstone(slots::get(&scope, &target).as_ref()) {
        return true;
    }
    if grindstone_input(&target) && !accepts_grindstone(slots::get(&scope, &source).as_ref()) {
        return true;
    }
    if source == "enchanting_item" {
        let incoming =
            matches!(slots::get(&scope, &target), Some(SlotItem::Item { count, .. }) if count > 1);
        if incoming {
            // EnchantmentMenu 输入格上限 1：整组物品只拆一件进格，其余留在原格
            if !split_into_input(state, &source, &target) {
                return true;
            }
            hide_tooltip(state);
            sync_from_slots(state);
            refresh_icons(state);
            sync_carried(state);
            render(state);
            return true;
        }
    }
    slots::swap(&scope, &source, &target);
    hide_tooltip(state);
    sync_from_slots(state);
    refresh_icons(state);
    sync_carried(state);
    render(state);
    true
}

fn grindstone_input(id: &str) -> bool {
    matches!(id, "target_item" | "sacrificial_item")
}

/// 砂轮输入只接受可损坏或有附魔的物品
fn accepts_grindstone(item: Option<&SlotItem>) -> bool {
    let Some(item) = item else {
        return true;
    };
    match item {
        SlotItem::Item {
            item,
            variant,
            enchantments,
            ..
        } => {
            !enchantments.is_empty()
                || crate::hud::item::find_item(item, *variant)
                    .and_then(crate::hud::item::max_damage)
                    .is_some()
        }
        SlotItem::File { enchantments, .. } => !enchantments.is_empty(),
    }
}

/// 交换进附魔输入格时只放 1 件；被替换的内容移到第一个空格，原版无空格时掉落。
fn split_into_input(state: &State, input: &str, partner: &str) -> bool {
    let scope = state.config.scope();
    let Some(SlotItem::Item {
        item,
        count,
        variant,
        enchantments,
        damage,
        name,
        repair_cost,
        components,
    }) = slots::get(&scope, partner)
    else {
        return false;
    };
    if count < 2 {
        return false;
    }
    let mut sets = Vec::new();
    if let Some(old) = slots::get(&scope, input) {
        let Some(free) = free_inventory_slot(state) else {
            return false;
        };
        sets.push((free, old));
    }
    sets.push((
        input.to_string(),
        SlotItem::Item {
            item: item.clone(),
            count: 1,
            variant,
            enchantments: enchantments.clone(),
            damage,
            name: name.clone(),
            repair_cost,
            components: components.clone(),
        },
    ));
    sets.push((
        partner.to_string(),
        SlotItem::Item {
            item,
            count: count - 1,
            variant,
            enchantments,
            damage,
            name,
            repair_cost,
            components,
        },
    ));
    slots::update_many(&scope, sets, Vec::new());
    true
}

pub(crate) fn on_tick(state: &mut State) {
    let content = if let Some(view) = state.creative.as_ref() {
        view.screen.menu.carried.clone()
    } else {
        state.items.menu.carried.clone()
    };
    let cursor = w::to_client(state.hwnd, w::cursor_pos());
    show_carried_content(state, content, (cursor.x as f32, cursor.y as f32));
    state.items.swing.advance(w::ticks());
}

pub(crate) fn animation_swing(state: &State) -> Option<f32> {
    state.items.swing.progress(w::ticks())
}

pub(crate) fn on_middle_up(state: &mut State, _x: f32, _y: f32) -> bool {
    let Some(drag) = state.items.drag.take() else {
        return false;
    };
    if !drag.slots.is_empty() {
        state.items.menu.drag_place(&drag.slots, drag.kind);
        after_change(state);
    }
    true
}
