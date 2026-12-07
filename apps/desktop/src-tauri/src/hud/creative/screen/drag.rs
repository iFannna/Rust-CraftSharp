use super::*;
use crate::hud::item::menu::Content;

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
            let (slots, kind) = match &self.drag {
                Some(drag) => (drag.slots.clone(), drag.kind),
                None => (Vec::new(), DragKind::Even),
            };
            if !slots.contains(&slot) && self.menu.drag_accepts(slot, &slots, kind) {
                if let Some(drag) = &mut self.drag {
                    drag.slots.push(slot);
                }
                self.recalculate_drag_remaining();
            }
        }
        self.hover = hover;
        self.hover_tab = hover_tab;
    }


    pub(super) fn recalculate_drag_remaining(&mut self) {
        let Some(remaining) = self
            .drag
            .as_ref()
            .and_then(|drag| self.menu.drag_remaining(&drag.slots, drag.kind))
        else {
            return;
        };
        if let Some(drag) = &mut self.drag {
            drag.remainder = remaining as i32;
        }
    }

    /// 多格放置预览：物品与文件都返回内容，绘制层据此画图标
    pub fn drag_preview(&self, slot: Slot) -> Option<(Content, bool)> {
        let drag = self.drag.as_ref()?;
        self.menu.drag_preview(slot, &drag.slots, drag.kind)
    }

    pub fn drag_highlight(&self, slot: Slot) -> bool {
        self.drag
            .as_ref()
            .map(|drag| self.menu.drag_highlight(slot, &drag.slots, drag.kind))
            .unwrap_or(false)
    }

    pub fn drag_hides_slot(&self, slot: Slot) -> bool {
        self.drag
            .as_ref()
            .map(|drag| self.menu.drag_hides(slot, &drag.slots))
            .unwrap_or(false)
    }

    /// 拖拽时手持物应显示的数量；`None` 表示不绘制手持物
    pub fn carried_count(&self) -> Option<u16> {
        let Some(drag) = &self.drag else {
            return self.menu.carried_item().map(|stack| stack.count);
        };
        if drag.slots.len() <= 1 {
            return self.menu.carried_item().map(|stack| stack.count);
        }
        self.menu
            .drag_remaining(&drag.slots, drag.kind)
            .filter(|count| *count > 0)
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
