use super::*;

impl Screen {
    pub(super) fn can_pickup_all(&self, slot: Slot) -> bool {
        match slot {
            Slot::Creative(_) | Slot::Trash => false,
            Slot::Hotbar(_) => true,
            _ => self.is_inventory(),
        }
    }

    pub(super) fn pickup_all_order(&self) -> Vec<Slot> {
        if self.is_inventory() {
            self.menu.inventory.slots().collect()
        } else {
            (0..9).map(Slot::Hotbar).collect()
        }
    }

    pub(super) fn quick_move_matching(&mut self, slot: Slot) {
        let Some(reference) = self.last_quick_moved else { return };
        let targets: Vec<Slot> = if self.is_inventory() {
            self.menu.inventory.slots().collect()
        } else {
            (0..9).map(Slot::Hotbar).collect()
        };
        for target in targets {
            if let Some(stack) = self.menu.inventory.stack(target) {
                if stack.def == reference.def && target != slot {
                    self.menu.quick_move(target);
                }
            }
        }
        self.redraw = true;
    }

    /// 原版界面外丢弃：左键丢整组、右键丢 1 个
    pub(super) fn drop_carried(&mut self, secondary: bool) {
        let Some(mut stack) = self.menu.carried else { return };
        if !secondary {
            self.menu.carried = None;
            self.carried_from = None;
        } else {
            stack.count = stack.count.saturating_sub(1);
            self.menu.carried = (stack.count > 0).then_some(stack);
        }
        self.touch();
        self.start_swing();
    }

    pub(super) fn click_slot(&mut self, slot: Slot, click: Click) {
        match slot {
            Slot::Creative(cell) => self.click_creative(cell, click),
            Slot::Trash => match click {
                Click::QuickMove => {
                    self.menu.clear_inventory();
                    self.redraw = true;
                }
                Click::Pickup { .. } if self.menu.carried.is_some() => {
                    self.menu.carried = None;
                    self.carried_from = None;
                    self.redraw = true;
                }
                Click::Pickup { .. } => {}
                _ => {}
            },
            _ => {
                match click {
                    Click::Pickup { secondary } => self.pickup_tracked(slot, secondary),
                    Click::QuickMove => {
                        if self.is_inventory() {
                            self.menu.quick_move(slot);
                        } else if let Slot::Hotbar(_) = slot {
                            self.menu.inventory.set(slot, None);
                        }
                    }
                    Click::Clone => self.menu.clone_stack(slot),
                    Click::PickupAll => {
                        let order = self.pickup_all_order();
                        self.menu.pickup_all(&order, false);
                    }
                    Click::Swap(source) => self.menu.swap(slot, source),
                }
                if !matches!(click, Click::Pickup { .. }) {
                    self.carried_from = None;
                }
            }
        }
        self.redraw = true;
        self.touch();
    }

    /// 点击拾取/放下；放下到文件格时把文件换到手持物的来源格。
    pub(super) fn pickup_tracked(&mut self, slot: Slot, secondary: bool) {
        let before_carried = self.menu.carried;
        let before_slot = self.menu.inventory.stack(slot);
        let blocked = self.menu.is_blocked(slot);
        self.menu.pickup(slot, secondary);

        let placed = before_carried.is_some()
            && before_slot.is_none()
            && self.menu.inventory.stack(slot).is_some()
            && self.menu.carried.is_none();
        if blocked && placed && !matches!(slot, Slot::Armor(_)) {
            let origin = self.carried_from.filter(|origin| {
                *origin != slot
                    && !self.menu.is_blocked(*origin)
                    && self.menu.inventory.stack(*origin).is_none()
            });
            if let Some(origin) = origin {
                self.menu.set_blocked(slot, false);
                self.menu.set_blocked(origin, true);
                self.pending_file_swap = Some((slot, origin));
                self.carried_from = None;
                return;
            }
        }

        self.carried_from = match (before_carried, self.menu.carried) {
            (None, Some(_)) => Some(slot),
            (Some(_), None) => None,
            (Some(before), Some(after)) => {
                if before_slot == Some(after) && after != before {
                    // 与原槽物品交换后，手持物的来源变成该槽
                    Some(slot)
                } else {
                    self.carried_from
                }
            }
            (None, None) => self.carried_from,
        };
    }

    pub(super) fn click_creative(&mut self, cell: u8, click: Click) {
        self.carried_from = None;
        let clicked = self.cell_stack(cell);
        if let Some(stack) = clicked {
            if self.locked(stack.def) {
                return;
            }
        }
        self.search.move_to(self.search.chars.len(), false);
        let carried = self.menu.carried;
        match click {
            Click::Clone => {
                if carried.is_none() {
                    if let Some(stack) = clicked {
                        self.menu.carried = Some(ItemStack {
                            def: stack.def,
                            count: ItemStack::max_stack(stack.def),
                        });
                    }
                }
            }
            Click::QuickMove | Click::Pickup { .. } => {
                let quick = matches!(click, Click::QuickMove);
                let secondary = matches!(click, Click::Pickup { secondary: true });
                match (carried, clicked) {
                    (Some(current), Some(stack)) if current.def == stack.def => {
                        let max = ItemStack::max_stack(current.def);
                        if quick {
                            self.menu.carried = Some(ItemStack {
                                def: current.def,
                                count: max,
                            });
                        } else if secondary {
                            let count = current.count.saturating_sub(1);
                            self.menu.carried = (count > 0).then_some(ItemStack {
                                def: current.def,
                                count,
                            });
                        } else if current.count < max {
                            self.menu.carried = Some(ItemStack {
                                def: current.def,
                                count: current.count + 1,
                            });
                        }
                    }
                    (None, Some(stack)) => {
                        self.menu.carried = Some(ItemStack {
                            def: stack.def,
                            count: if quick { ItemStack::max_stack(stack.def) } else { 1 },
                        });
                    }
                    (Some(current), _) => {
                        if secondary {
                            let count = current.count.saturating_sub(1);
                            self.menu.carried = (count > 0).then_some(ItemStack {
                                def: current.def,
                                count,
                            });
                        } else {
                            self.menu.carried = None;
                        }
                    }
                    (None, None) => {}
                }
            }
            Click::Swap(source) => {
                if let Some(stack) = clicked {
                    let full = ItemStack {
                        def: stack.def,
                        count: ItemStack::max_stack(stack.def),
                    };
                    match source {
                        SwapSource::Hotbar(index) => self.menu.inventory.hotbar[index as usize] = Some(full),
                        SwapSource::Offhand => self.menu.inventory.offhand = Some(full),
                    }
                }
            }
            Click::PickupAll => {}
        }
    }

}
