use super::*;

impl Screen {
    pub(super) fn tab_at(&self, layout: &Layout, x: f32, y: f32) -> Option<usize> {
        for (index, tab) in data::get().tabs.iter().enumerate() {
            if layout.tab(tab).contains(x, y) {
                return Some(index);
            }
        }
        None
    }

    pub(super) fn creative_cell_at(&self, layout: &Layout, x: f32, y: f32) -> Option<Slot> {
        if !layout.grid_region().contains(x, y) {
            return None;
        }
        let unit = layout.unit();
        let gx = (x / unit) - layout::GRID_X;
        let gy = (y / unit) - layout::PANEL_Y - layout::GRID_Y;
        if gx < 0.0 || gy < 0.0 {
            return None;
        }
        let col = gx as u8 / 18;
        let row = gy as u8 / 18;
        if col >= GRID_COLS || row >= GRID_ROWS {
            return None;
        }
        let cell = row * GRID_COLS + col;
        layout
            .slot(row, col)
            .contains(x, y)
            .then_some(Slot::Creative(cell))
    }

    pub(super) fn slot_at(&self, layout: &Layout, x: f32, y: f32) -> Option<Slot> {
        let kind = self.kind();
        if kind == Kind::Inventory {
            for index in 0..4 {
                if layout.armor_slot(index).contains(x, y) {
                    return Some(Slot::Armor(index));
                }
            }
            if layout.offhand_slot().contains(x, y) {
                return Some(Slot::Offhand);
            }
            for index in 0..27 {
                if layout.main_slot(index).contains(x, y) {
                    return Some(Slot::Main(index));
                }
            }
        } else if let Some(slot) = self.creative_cell_at(layout, x, y) {
            return Some(slot);
        }
        for index in 0..9 {
            if layout.hotbar_slot(index).contains(x, y) {
                return Some(Slot::Hotbar(index));
            }
        }
        if kind == Kind::Inventory && layout.trash_slot().contains(x, y) {
            return Some(Slot::Trash);
        }
        None
    }

    pub(super) fn scrollbar_at(&self, layout: &Layout, x: f32, y: f32) -> bool {
        !self.is_inventory() && self.tab().scroll && layout.scroller_hit().contains(x, y)
    }

    pub(super) fn is_inventory(&self) -> bool {
        self.kind() == Kind::Inventory
    }

    pub(super) fn clicked_outside(&self, layout: &Layout, x: f32, y: f32) -> bool {
        !layout.panel().contains(x, y) && self.tab_at(layout, x, y) != Some(self.selected)
    }

    /// 该点是否落在界面自己的可交互区域；空白面板交给窗口层拖动
    pub fn interactive_at(&self, layout: &Layout, x: f32, y: f32) -> bool {
        self.tab_at(layout, x, y).is_some()
            || self.slot_at(layout, x, y).is_some()
            || self.scrollbar_at(layout, x, y)
            || (self.kind() == Kind::Search && layout.search_box().contains(x, y))
    }

    pub(super) fn on_down(
        &mut self,
        layout: &Layout,
        x: f32,
        y: f32,
        button: u8,
        shift: bool,
        ctrl: bool,
    ) {
        let _ = ctrl;
        let now = self.now_ms;
        let slot = self.slot_at(layout, x, y);
        let double = self
            .last_press
            .map(|(last_slot, at, last_button)| {
                last_slot == slot
                    && last_button == button
                    && now.saturating_sub(at) < DOUBLE_CLICK_MS
            })
            .unwrap_or(false);
        self.double_click = double;
        self.last_press = Some((slot, now, button));

        if self.tab_at(layout, x, y).is_some() {
            return;
        }
        if button == 0 && self.scrollbar_at(layout, x, y) {
            if self.can_scroll() {
                self.scroll_drag = true;
                self.drag_scroll(layout, y);
            }
            return;
        }
        if self.kind() == Kind::Search && self.search.focused && layout.search_box().contains(x, y)
        {
            if button == 0 {
                self.click_search_box(layout, x, shift);
            }
            return;
        }

        if let Some(carried) = self.menu.carried.as_ref() {
            let kind = match button {
                0 => DragKind::Even,
                1 => DragKind::Odd,
                _ => DragKind::Clone,
            };
            let remainder = match carried {
                crate::hud::item::menu::Content::Item(stack) => {
                    if kind == DragKind::Clone {
                        ItemStack::max_stack(stack.def) as i32
                    } else {
                        stack.count as i32
                    }
                }
                crate::hud::item::menu::Content::File(_) => 1,
            };
            self.drag = Some(Drag {
                button,
                kind,
                slots: Vec::new(),
                remainder,
            });
            self.skip_release = false;
            self.redraw = true;
            return;
        }

        self.skip_release = true;
        let Some(slot) = slot else { return };
        if button == 2 {
            self.click_slot(slot, Click::Clone);
        } else if shift {
            self.last_quick_moved = self.slot_stack(slot);
            self.click_slot(slot, Click::QuickMove);
        } else {
            self.click_slot(
                slot,
                Click::Pickup {
                    secondary: button == 1,
                },
            );
        }
    }

    pub(super) fn on_up(&mut self, layout: &Layout, x: f32, y: f32, button: u8, shift: bool) {
        if button == 0 {
            if let Some(tab) = self.tab_at(layout, x, y) {
                self.select_tab(tab, false);
                self.reset_press();
                return;
            }
        }
        self.search_drag = false;
        self.scroll_drag = false;
        let slot = self.slot_at(layout, x, y);
        let outside = self.clicked_outside(layout, x, y);

        if self.double_click
            && button == 0
            && slot.map(|slot| self.can_pickup_all(slot)).unwrap_or(false)
        {
            let slot = slot.unwrap();
            if shift {
                self.quick_move_matching(slot);
            } else {
                self.click_slot(slot, Click::PickupAll);
            }
            self.double_click = false;
            self.reset_press();
            self.redraw = true;
            return;
        }
        self.double_click = false;

        if self
            .drag
            .as_ref()
            .map(|drag| drag.button != button)
            .unwrap_or(false)
        {
            self.reset_press();
            self.redraw = true;
            return;
        }
        if self.skip_release {
            self.skip_release = false;
            self.drag = None;
            return;
        }
        if let Some(drag) = self.drag.take() {
            if !drag.slots.is_empty() {
                if drag.slots.len() == 1 && drag.kind != DragKind::Clone {
                    self.pickup_tracked(drag.slots[0], drag.kind == DragKind::Odd);
                } else {
                    self.menu.drag_place(&drag.slots, drag.kind);
                }
                self.redraw = true;
                self.touch();
                return;
            }
        }
        if self.menu.carried.is_none() || button == 2 {
            return;
        }
        match slot {
            Some(slot) => {
                if shift {
                    self.last_quick_moved = self.slot_stack(slot);
                    self.click_slot(slot, Click::QuickMove);
                } else {
                    self.click_slot(
                        slot,
                        Click::Pickup {
                            secondary: button == 1,
                        },
                    );
                }
            }
            None if outside => self.drop_carried(button == 1),
            None => {}
        }
        self.redraw = true;
    }

    pub(super) fn on_key(
        &mut self,
        vk: u32,
        shift: bool,
        ctrl: bool,
        alt: bool,
        hotbar: HotbarModifier,
    ) {
        if vk == 0x1B {
            self.close = true;
            return;
        }
        if alt {
            return;
        }
        let searching = self.search.focused && self.kind() == Kind::Search;
        if searching {
            if self.search_key(vk, shift, ctrl) {
                self.redraw = true;
                return;
            }
            if let 0x31..=0x39 = vk {
                if self.menu.carried.is_none() && self.hover_is_pickable() {
                    self.swap_hotbar((vk - 0x31) as u8);
                    self.suppress_text = true;
                }
            }
            return;
        }
        match vk {
            0x45 => self.close = true, // E
            0x54 => {
                if self.kind() != Kind::Search {
                    if let Some(index) = data::get()
                        .tabs
                        .iter()
                        .position(|tab| tab.kind == Kind::Search)
                    {
                        self.search.clear();
                        self.select_tab(index, false);
                        self.suppress_text = true;
                    }
                }
            }
            0x51 => {
                // Q 丢弃悬停物
                if self.menu.carried.is_none() {
                    if let Some(slot) = self.hover {
                        if matches!(slot, Slot::Creative(_) | Slot::Trash) {
                            return;
                        }
                        if self.menu.throw(slot, ctrl) {
                            self.start_swing();
                            self.damage_slots.push(slot);
                            self.touch();
                        }
                    }
                }
            }
            0x46 => {
                // F 与副手交换
                if self.menu.carried.is_none() {
                    if let Some(slot) = self.hover {
                        self.swap_hotbar_slot(slot, SwapSource::Offhand);
                    }
                }
            }
            0x31..=0x39 => {
                let index = (vk - 0x31) as u8;
                match hotbar {
                    HotbarModifier::Save => self.save_hotbar(index as usize),
                    HotbarModifier::Load => self.load_hotbar(index as usize),
                    HotbarModifier::None => self.swap_hotbar(index),
                }
            }
            _ => {}
        }
    }

    fn hover_is_pickable(&self) -> bool {
        match self.hover {
            Some(Slot::Creative(cell)) => self.cell_stack(cell).is_some(),
            Some(Slot::Trash) | None => false,
            Some(_) => true,
        }
    }

    fn search_key(&mut self, vk: u32, shift: bool, ctrl: bool) -> bool {
        match vk {
            0x08 => {
                self.search.backspace(ctrl);
                self.refresh_search();
                true
            }
            0x2E => {
                self.search.delete(ctrl);
                self.refresh_search();
                true
            }
            0x25 => {
                let cursor = if ctrl {
                    self.search.word_position(-1, self.search.cursor)
                } else {
                    self.search.cursor.saturating_sub(1)
                };
                self.search.move_to(cursor, shift);
                true
            }
            0x27 => {
                let cursor = if ctrl {
                    self.search.word_position(1, self.search.cursor)
                } else {
                    (self.search.cursor + 1).min(self.search.chars.len())
                };
                self.search.move_to(cursor, shift);
                true
            }
            0x24 => {
                self.search.move_to(0, shift);
                true
            }
            0x23 => {
                self.search.move_to(self.search.chars.len(), shift);
                true
            }
            0x41 if ctrl => {
                self.search.select_all();
                true
            }
            0x43 if ctrl => {
                self.pending_clipboard = Some(ClipboardAction::Copy);
                true
            }
            0x58 if ctrl => {
                self.pending_clipboard = Some(ClipboardAction::Cut);
                true
            }
            0x56 if ctrl => {
                self.pending_clipboard = Some(ClipboardAction::Paste);
                true
            }
            _ => false,
        }
    }

    fn swap_hotbar(&mut self, index: u8) {
        if self.menu.carried.is_some() {
            return;
        }
        let Some(slot) = self.hover else { return };
        self.swap_hotbar_slot(slot, SwapSource::Hotbar(index));
    }

    fn swap_hotbar_slot(&mut self, slot: Slot, source: SwapSource) {
        if matches!(slot, Slot::Creative(_) | Slot::Trash) {
            self.click_slot(slot, Click::Swap(source));
            return;
        }
        self.menu.swap(slot, source);
        self.redraw = true;
        self.touch();
    }

    fn save_hotbar(&mut self, row: usize) {
        self.menu.save_hotbar(row);
        if self.kind() == Kind::Hotbar {
            self.rebuild_items();
        }
        self.redraw = true;
        self.touch();
    }

    fn load_hotbar(&mut self, row: usize) {
        self.menu.load_hotbar(row);
        if self.kind() == Kind::Hotbar {
            self.rebuild_items();
        }
        self.redraw = true;
        self.touch();
    }

    pub(super) fn click_search_box(&mut self, layout: &Layout, x: f32, shift: bool) {
        if self.double_click {
            let position = self.search_position_at(layout, x);
            self.search.select_word(position);
        } else {
            let position = self.search_position_at(layout, x);
            self.search.move_to(position, shift);
        }
        self.search_drag = true;
        self.redraw = true;
    }

    pub(super) fn move_search_cursor(&mut self, layout: &Layout, x: f32, extend: bool) {
        let position = self.search_position_at(layout, x);
        self.search.move_to(position, extend);
        self.redraw = true;
    }

    pub(super) fn search_position_at(&self, layout: &Layout, x: f32) -> usize {
        let rect = layout.search_box();
        let relative = ((x - rect.x) / layout.unit()).max(0.0);
        let chars = &self.search.chars;
        let start = self.search_display_start();
        let mut width = 0.0;
        let mut position = start;
        for (index, ch) in chars.iter().enumerate().skip(start) {
            let advance = font::width(&ch.to_string(), self.lang);
            if width + advance > relative {
                break;
            }
            width += advance;
            position = index + 1;
        }
        position
    }

    pub fn search_display_start(&self) -> usize {
        const INNER_WIDTH: f32 = 80.0;
        let mut start = 0usize;
        let cursor = self.search.cursor.min(self.search.chars.len());
        while start < cursor {
            let piece: String = self.search.chars[start..cursor].iter().collect();
            if font::width(&piece, self.lang) <= INNER_WIDTH {
                break;
            }
            start += 1;
        }
        start
    }
}
