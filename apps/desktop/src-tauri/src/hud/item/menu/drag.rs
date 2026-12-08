use super::*;

impl Menu {
    /// 拖拽经过某格时是否接受当前手持内容。
    /// 文件按上限 1 的物品参与数量判断，左/右键只会命中最先经过的一格。
    pub fn drag_accepts(&self, slot: Slot, slots: &[Slot], kind: DragKind) -> bool {
        let Some(carried) = self.carried.as_ref() else {
            return false;
        };
        if matches!(slot, Slot::Creative(_) | Slot::Trash) || !self.may_place_content(slot, carried)
        {
            return false;
        }
        if kind != DragKind::Clone && carried.count() <= slots.len() as u16 {
            return false;
        }
        match (self.inventory.content(slot), carried) {
            (None, _) => true,
            (Some(Content::Item(existing)), Content::Item(stack)) => existing.def == stack.def,
            _ => false,
        }
    }

    /// 多格放置预览：物品按分配数量显示，文件按 1 个显示
    pub fn drag_preview(
        &self,
        slot: Slot,
        slots: &[Slot],
        kind: DragKind,
    ) -> Option<(Content, bool)> {
        if slots.len() <= 1 || !slots.contains(&slot) || !self.drag_accepts(slot, slots, kind) {
            return None;
        }
        match self.carried.as_ref()? {
            Content::Item(stack) => {
                let carry = self.inventory.stack(slot).map(|stack| stack.count).unwrap_or(0);
                let max = self.content_max(slot, &Content::Item(stack.clone()));
                let place = Self::drag_place_count(slots.len(), kind, stack.clone());
                let count = place.saturating_add(carry).min(max);
                Some((
                    Content::Item(ItemStack {
                        def: stack.def,
                        count,
                        enchantments: stack.enchantments.clone(),
                    }),
                    place.saturating_add(carry) > max,
                ))
            }
            Content::File(file) => Some((Content::File(file.clone()), false)),
        }
    }

    /// 经过格高亮：物品和文件一致
    pub fn drag_highlight(&self, slot: Slot, slots: &[Slot], kind: DragKind) -> bool {
        self.carried.is_some()
            && slots.len() > 1
            && slots.contains(&slot)
            && self.drag_accepts(slot, slots, kind)
    }

    /// 单格拖动时隐藏源格，两种内容一致
    pub fn drag_hides(&self, slot: Slot, slots: &[Slot]) -> bool {
        self.carried.is_some() && slots.len() == 1 && slots[0] == slot
    }

    pub fn drag_place_count(slots: usize, kind: DragKind, stack: ItemStack) -> u16 {
        match kind {
            DragKind::Even => (stack.count as usize / slots.max(1)) as u16,
            DragKind::Odd => 1,
            DragKind::Clone => ItemStack::max_stack(stack.def),
        }
    }

    /// 拖拽时手持物剩余数量；`None` 表示不绘制手持物
    pub fn drag_remaining(&self, slots: &[Slot], kind: DragKind) -> Option<u16> {
        let carried = self.carried.as_ref()?;
        if slots.len() <= 1 {
            return Some(carried.count());
        }
        if kind == DragKind::Clone {
            return Some(carried.max_stack());
        }
        let stack = carried.item()?;
        let mut remainder = stack.count as i32;
        let place = Self::drag_place_count(slots.len(), kind, stack.clone()) as i32;
        for slot in slots {
            let carry = self.inventory.stack(*slot).map(|stack| stack.count as i32).unwrap_or(0);
            let max = self.content_max(*slot, &Content::Item(stack.clone())) as i32;
            let count = (place + carry).min(max);
            remainder -= count - carry;
        }
        Some(remainder.max(0) as u16)
    }

    pub fn drag_place(&mut self, slots: &[Slot], kind: DragKind) {
        if slots.is_empty() {
            return;
        }
        if kind == DragKind::Clone {
            // 原版把只覆盖一格的克隆拖拽当作普通点击，不复制
            if slots.len() >= 2 {
                self.clone_into(slots);
            }
        } else if slots.len() == 1 {
            self.pickup(slots[0], kind == DragKind::Odd);
        } else {
            self.distribute(slots, kind);
        }
    }

    /// 中键复制：物品每格一整组，文件每格一份，来源保留；松开提交后手持清空
    fn clone_into(&mut self, slots: &[Slot]) {
        let Some(source) = self.carried.take() else {
            return;
        };
        match source {
            Content::Item(stack) => {
                let full = ItemStack {
                    def: stack.def,
                    count: ItemStack::max_stack(stack.def),
                    enchantments: stack.enchantments,
                };
                for slot in slots {
                    if self.may_place(*slot, full.def) && self.shares_item(*slot, full.def) {
                        let count = full
                            .count
                            .min(self.content_max(*slot, &Content::Item(full.clone())));
                        self.inventory.set(
                            *slot,
                            Some(ItemStack {
                                def: full.def,
                                count,
                                enchantments: full.enchantments.clone(),
                            }),
                        );
                    }
                }
            }
            Content::File(file) => {
                for slot in slots {
                    if self.may_place_content(*slot, &Content::File(file.clone()))
                        && self.inventory.content(*slot).is_none()
                    {
                        self.inventory
                            .set_content(*slot, Some(Content::File(file.clone())));
                    }
                }
            }
        }
    }

    /// 左/右键多格分发：只有可堆叠物品会走到这里，文件上限 1 已被 `drag_accepts` 挡住
    fn distribute(&mut self, slots: &[Slot], kind: DragKind) {
        match self.carried.clone() {
            Some(Content::Item(stack)) => {
                let place = match kind {
                    DragKind::Even => stack.count / slots.len() as u16,
                    _ => 1,
                };
                let mut remaining = stack.count;
                for slot in slots {
                    if !self.may_place(*slot, stack.def) || !self.shares_item(*slot, stack.def) {
                        continue;
                    }
                    let carry = self
                        .inventory
                        .stack(*slot)
                        .map(|stack| stack.count)
                        .unwrap_or(0);
                    let max = self.content_max(*slot, &Content::Item(stack.clone()));
                    let count = place.saturating_add(carry).min(max);
                    if count > carry {
                        self.inventory.set(
                            *slot,
                            Some(ItemStack {
                                def: stack.def,
                                count,
                                enchantments: stack.enchantments.clone(),
                            }),
                        );
                        remaining = remaining.saturating_sub(count - carry);
                    }
                }
                self.carried = (remaining > 0).then_some(Content::Item(ItemStack {
                    def: stack.def,
                    count: remaining,
                    enchantments: stack.enchantments,
                }));
            }
            Some(Content::File(file)) => {
                for slot in slots {
                    if self.may_place_content(*slot, &Content::File(file.clone()))
                        && self.inventory.content(*slot).is_none()
                    {
                        self.inventory.set_content(*slot, Some(Content::File(file)));
                        self.carried = None;
                        return;
                    }
                }
            }
            None => {}
        }
    }

    fn shares_item(&self, slot: Slot, def: u16) -> bool {
        match self.inventory.content(slot) {
            None => true,
            Some(Content::Item(existing)) => existing.def == def,
            Some(Content::File(_)) => false,
        }
    }
}
