use super::*;
use crate::hud::item::menu::Content;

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
        let Some(reference) = self.last_quick_moved.clone() else {
            return;
        };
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
        if !self.menu.drop_carried(secondary) {
            return;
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
                    self.pending_clear = true;
                    self.redraw = true;
                }
                Click::Pickup { .. } if self.menu.carried.is_some() => {
                    self.menu.carried = None;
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
                    Click::Clone => self.menu.clone_slot(slot),
                    Click::PickupAll => {
                        let order = self.pickup_all_order();
                        self.menu.pickup_all(&order, false);
                    }
                    Click::Swap(source) => self.menu.swap(slot, source),
                }
            }
        }
        self.redraw = true;
        self.touch();
    }

    /// 点击拾取/放下；交换与来源追踪在菜单内完成。
    pub(super) fn pickup_tracked(&mut self, slot: Slot, secondary: bool) {
        self.menu.pickup(slot, secondary);
    }

    pub(super) fn click_creative(&mut self, cell: u8, click: Click) {
        if matches!(self.menu.carried, Some(Content::File(_))) {
            return;
        }
        let clicked = self.cell_stack(cell);
        if let Some(stack) = clicked.as_ref() {
            if self.locked(stack.def) {
                return;
            }
        }
        self.search.move_to(self.search.chars.len(), false);
        let carried = self.menu.carried_item();
        match click {
            Click::Clone => {
                if carried.is_none() {
                    if let Some(stack) = clicked {
                        self.menu.set_carried_item(Some(ItemStack {
                            def: stack.def,
                            count: ItemStack::max_stack(stack.def),
                            enchantments: stack.enchantments,
                        }));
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
                            self.menu.set_carried_item(Some(ItemStack {
                                def: current.def,
                                count: max,
                                enchantments: current.enchantments.clone(),
                            }));
                        } else if secondary {
                            let count = current.count.saturating_sub(1);
                            self.menu.set_carried_item((count > 0).then_some(ItemStack {
                                def: current.def,
                                count,
                                enchantments: current.enchantments.clone(),
                            }));
                        } else if current.count < max {
                            self.menu.set_carried_item(Some(ItemStack {
                                def: current.def,
                                count: current.count + 1,
                                enchantments: current.enchantments.clone(),
                            }));
                        }
                    }
                    (None, Some(stack)) => {
                        self.menu.set_carried_item(Some(ItemStack {
                            def: stack.def,
                            count: if quick {
                                ItemStack::max_stack(stack.def)
                            } else {
                                1
                            },
                            enchantments: stack.enchantments,
                        }));
                    }
                    (Some(current), _) => {
                        if secondary {
                            let count = current.count.saturating_sub(1);
                            self.menu.set_carried_item((count > 0).then_some(ItemStack {
                                def: current.def,
                                count,
                                enchantments: current.enchantments,
                            }));
                        } else {
                            self.menu.set_carried_item(None);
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
                        enchantments: stack.enchantments,
                    };
                    match source {
                        SwapSource::Hotbar(index) => {
                            self.menu.inventory.set(Slot::Hotbar(index), Some(full))
                        }
                        SwapSource::Offhand => self.menu.inventory.set(Slot::Offhand, Some(full)),
                    }
                }
            }
            Click::PickupAll => {}
        }
    }

}
