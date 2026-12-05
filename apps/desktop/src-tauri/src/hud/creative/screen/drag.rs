use super::*;

impl Screen {
    pub(super) fn on_move(&mut self, layout: &Layout, x: f32, y: f32) {
        if self.scroll_drag {
            self.drag_scroll(layout, y);
            return;
        }
        if self.search_drag {
            self.move_search_cursor(layout, x, true);
            return;
        }
        let hover = self.slot_at(layout, x, y);
        let hover_tab = self.tab_at(layout, x, y);
        if let Some(slot) = hover {
            if self.drag_accepts(slot) {
                let mut added = false;
                if let Some(drag) = &mut self.drag {
                    if !drag.slots.contains(&slot) {
                        drag.slots.push(slot);
                        added = true;
                    }
                }
                if added {
                    self.recalculate_drag_remaining();
                }
            }
        }
        self.hover = hover;
        self.hover_tab = hover_tab;
    }

    pub(super) fn drag_accepts(&self, slot: Slot) -> bool {
        if matches!(slot, Slot::Creative(_) | Slot::Trash) {
            return false;
        }
        let Some(carried) = self.menu.carried else { return false };
        if !self.menu.may_place(slot, carried.def) {
            return false;
        }
        // 原版：除克隆模式外，经过的槽位数不能超过手持物数量（每格至少 1 个）。
        if let Some(drag) = &self.drag {
            if drag.kind != DragKind::Clone && carried.count <= drag.slots.len() as u16 {
                return false;
            }
        }
        let existing = self.menu.inventory.stack(slot);
        match existing {
            Some(stack) => stack.def == carried.def,
            None => true,
        }
    }

    pub(super) fn recalculate_drag_remaining(&mut self) {
        let Some(carried) = self.menu.carried else { return };
        let Some(drag) = &self.drag else { return };
        let mut remainder = if drag.kind == DragKind::Clone {
            ItemStack::max_stack(carried.def) as i32
        } else {
            let mut remainder = carried.count as i32;
            let place = quick_craft_place_count(drag.slots.len(), drag.kind, carried) as i32;
            for slot in &drag.slots {
                let carry = self.menu.inventory.stack(*slot).map(|stack| stack.count as i32).unwrap_or(0);
                let max_size = ItemStack::max_stack(carried.def).min(self.menu.slot_max(*slot, carried.def)) as i32;
                let new_count = (place + carry).min(max_size);
                remainder -= new_count - carry;
            }
            remainder
        };
        if drag.kind == DragKind::Clone {
            remainder = remainder.max(0);
        }
        if let Some(drag) = &mut self.drag {
            drag.remainder = remainder;
        }
    }

    pub fn drag_preview(&self, slot: Slot) -> Option<(ItemStack, bool)> {
        let drag = self.drag.as_ref()?;
        let carried = self.menu.carried?;
        if drag.slots.len() <= 1 || !drag.slots.contains(&slot) {
            return None;
        }
        if !self.menu.may_place(slot, carried.def) {
            return None;
        }
        if let Some(existing) = self.menu.inventory.stack(slot) {
            if existing.def != carried.def {
                return None;
            }
        }
        let carry = self.menu.inventory.stack(slot).map(|stack| stack.count).unwrap_or(0);
        let max_size = ItemStack::max_stack(carried.def).min(self.menu.slot_max(slot, carried.def));
        let place = quick_craft_place_count(drag.slots.len(), drag.kind, carried);
        let count = place.saturating_add(carry).min(max_size);
        Some((ItemStack { def: carried.def, count }, place.saturating_add(carry) > max_size))
    }

    pub fn drag_hides_slot(&self, slot: Slot) -> bool {
        let Some(drag) = &self.drag else { return false };
        self.menu.carried.is_some() && drag.slots.len() == 1 && drag.slots[0] == slot
    }

    /// 拖拽时手持物应显示的数量；`None` 表示剩余数量为 0、原版不绘制手持物。
    pub fn carried_count(&self) -> Option<u16> {
        let Some(drag) = &self.drag else { return self.menu.carried.map(|stack| stack.count) };
        if self.menu.carried.is_none() || drag.slots.len() <= 1 {
            return self.menu.carried.map(|stack| stack.count);
        }
        (drag.remainder > 0).then_some(drag.remainder as u16)
    }

    pub(super) fn drag_scroll(&mut self, layout: &Layout, y: f32) {
        let track = layout.scroller_track();
        let top = track.y + layout.unit() * 7.5;
        let height = track.h - layout.unit() * 15.0;
        if height <= 0.0 {
            return;
        }
        self.scroll = ((y - top) / height).clamp(0.0, 1.0);
        self.redraw = true;
    }

}
