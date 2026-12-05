//! 创造物品栏的容器逻辑：与 26.3 `AbstractContainerMenu` / `InventoryMenu` / `Slot` 对齐。
//! 只负责槽位内容与点击语义，界面状态（标签页、搜索、光标）留在 `screen`。

use super::data;

/// 界面上的一个槽位。创造格的内容由 `Screen` 提供，其余槽位内容在本模块。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Creative(u8),
    Hotbar(u8),
    Main(u8),
    Armor(u8),
    Offhand,
    Trash,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemStack {
    pub def: u16,
    pub count: u16,
}

impl ItemStack {
    pub fn one(def: u16) -> ItemStack {
        ItemStack { def, count: 1 }
    }

    /// 物品的最大堆叠数（26.3 导出数据）。
    pub fn max_stack(def: u16) -> u16 {
        data::get().stacks[def as usize].max_stack.max(1)
    }

    /// 装备槽位（0 头、1 胸、2 腿、3 脚、4 副手、5 身体）。
    pub fn equip_slot(def: u16) -> Option<u8> {
        data::get().stacks[def as usize].equip
    }
}

#[derive(Clone, Default)]
pub struct Inventory {
    pub hotbar: [Option<ItemStack>; 9],
    pub main: [Option<ItemStack>; 27],
    pub armor: [Option<ItemStack>; 4],
    pub offhand: Option<ItemStack>,
}

impl Inventory {
    pub fn stack(&self, slot: Slot) -> Option<ItemStack> {
        match slot {
            Slot::Hotbar(index) => self.hotbar[index as usize],
            Slot::Main(index) => self.main[index as usize],
            Slot::Armor(index) => self.armor[index as usize],
            Slot::Offhand => self.offhand,
            Slot::Creative(_) | Slot::Trash => None,
        }
    }

    pub fn set(&mut self, slot: Slot, stack: Option<ItemStack>) {
        match slot {
            Slot::Hotbar(index) => self.hotbar[index as usize] = stack,
            Slot::Main(index) => self.main[index as usize] = stack,
            Slot::Armor(index) => self.armor[index as usize] = stack,
            Slot::Offhand => self.offhand = stack,
            Slot::Creative(_) | Slot::Trash => {}
        }
    }

    pub fn clear(&mut self) {
        *self = Inventory::default();
    }

    /// 物品栏槽位（原版 menu 顺序：护甲、主背包、快捷栏、副手）。
    pub fn slots(&self) -> impl Iterator<Item = Slot> {
        (0..4)
            .map(Slot::Armor)
            .chain((0..27).map(Slot::Main))
            .chain((0..9).map(Slot::Hotbar))
            .chain(std::iter::once(Slot::Offhand))
    }
}

/// 一次拖拽分配的类型（对应原版 quickCraftType 0/1/2）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragKind {
    /// 左键拖拽：把整组平均分到经过的槽位。
    Even,
    /// 右键拖拽：每个槽位放 1 个。
    Odd,
    /// 中键拖拽：每个槽位放一整组（仅创造模式）。
    Clone,
}

/// 数字键 / F 键交换的源槽位。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SwapSource {
    Hotbar(u8),
    Offhand,
}

impl SwapSource {
    fn slot(self) -> Slot {
        match self {
            SwapSource::Hotbar(index) => Slot::Hotbar(index),
            SwapSource::Offhand => Slot::Offhand,
        }
    }
}

pub struct Menu {
    pub inventory: Inventory,
    pub carried: Option<ItemStack>,
    saved: [[Option<ItemStack>; 9]; 9],
}

impl Menu {
    pub fn new() -> Menu {
        Menu {
            inventory: Inventory::default(),
            carried: None,
            saved: [[None; 9]; 9],
        }
    }

    /// 槽位对某物品的堆叠上限：护甲槽固定 1，其余取物品上限。
    pub fn slot_max(&self, slot: Slot, def: u16) -> u16 {
        match slot {
            Slot::Armor(_) => 1,
            Slot::Creative(_) | Slot::Trash => 0,
            _ => ItemStack::max_stack(def),
        }
    }

    /// 原版 `Slot.mayPlace`：护甲槽要求 `Equippable` 槽位匹配。
    pub fn may_place(&self, slot: Slot, def: u16) -> bool {
        match slot {
            Slot::Armor(index) => ItemStack::equip_slot(def) == Some(index),
            Slot::Hotbar(_) | Slot::Main(_) | Slot::Offhand => true,
            Slot::Creative(_) | Slot::Trash => false,
        }
    }

    fn may_pickup(&self, slot: Slot) -> bool {
        !matches!(slot, Slot::Creative(_) | Slot::Trash)
    }

    /// 原版 `Slot.safeInsert`：把 `amount` 个物品放进槽位，剩余的留在手持物里。
    fn insert(&mut self, slot: Slot, mut stack: ItemStack, amount: u16) {
        if !self.may_place(slot, stack.def) {
            return;
        }
        let max = self.slot_max(slot, stack.def);
        let current = self.inventory.stack(slot).map(|stack| stack.count).unwrap_or(0);
        let transfer = amount.min(stack.count).min(max.saturating_sub(current));
        if transfer == 0 {
            return;
        }
        self.inventory.set(
            slot,
            Some(ItemStack {
                def: stack.def,
                count: current + transfer,
            }),
        );
        stack.count -= transfer;
        self.carried = (stack.count > 0).then_some(stack);
    }

    /// 原版 PICKUP：`secondary` 为右键（取半 / 放 1）。
    pub fn pickup(&mut self, slot: Slot, secondary: bool) {
        let carried = self.carried;
        let existing = self.inventory.stack(slot);
        match (carried, existing) {
            (None, None) => {}
            (None, Some(stack)) => {
                let amount = if secondary { stack.count.div_ceil(2) } else { stack.count };
                let taken = amount.min(stack.count);
                self.inventory.set(
                    slot,
                    (stack.count > taken).then_some(ItemStack {
                        def: stack.def,
                        count: stack.count - taken,
                    }),
                );
                self.carried = Some(ItemStack { def: stack.def, count: taken });
            }
            (Some(current), None) => {
                self.insert(slot, current, if secondary { 1 } else { current.count });
            }
            (Some(current), Some(stack)) => {
                if self.may_place(slot, current.def) {
                    if stack.def == current.def {
                        self.insert(slot, current, if secondary { 1 } else { current.count });
                    } else if current.count <= self.slot_max(slot, current.def) {
                        self.inventory.set(slot, Some(current));
                        self.carried = Some(stack);
                    }
                } else if stack.def == current.def {
                    // 不能放入但同物品：把槽位里的物品并到手持物上。
                    let space = ItemStack::max_stack(current.def).saturating_sub(current.count);
                    let taken = space.min(stack.count);
                    if taken > 0 {
                        self.inventory.set(
                            slot,
                            (stack.count > taken).then_some(ItemStack {
                                def: stack.def,
                                count: stack.count - taken,
                            }),
                        );
                        self.carried = Some(ItemStack {
                            def: current.def,
                            count: current.count + taken,
                        });
                    }
                }
            }
        }
    }

    /// 原版 QUICK_MOVE（Shift 点击）：按 `InventoryMenu.quickMoveStack` 的目标区域移动。
    pub fn quick_move(&mut self, slot: Slot) {
        let Some(mut stack) = self.inventory.stack(slot) else { return };
        let equip = ItemStack::equip_slot(stack.def);
        let armor_slot = equip.filter(|index| *index < 4).map(Slot::Armor);
        let offhand_free = equip == Some(4) && self.inventory.offhand.is_none();
        match slot {
            Slot::Armor(_) | Slot::Offhand => self.move_into(&mut stack, &inventory_range()),
            Slot::Hotbar(_) => {
                if let Some(target) = armor_slot.filter(|target| self.inventory.stack(*target).is_none()) {
                    self.move_into(&mut stack, &[target]);
                } else if offhand_free {
                    self.move_into(&mut stack, &[Slot::Offhand]);
                } else {
                    self.move_into(&mut stack, &main_range());
                }
            }
            Slot::Main(_) => {
                if let Some(target) = armor_slot.filter(|target| self.inventory.stack(*target).is_none()) {
                    self.move_into(&mut stack, &[target]);
                } else if offhand_free {
                    self.move_into(&mut stack, &[Slot::Offhand]);
                } else {
                    self.move_into(&mut stack, &hotbar_range());
                }
            }
            Slot::Creative(_) | Slot::Trash => return,
        }
        if stack.count == 0 {
            self.inventory.set(slot, None);
        } else if self.inventory.stack(slot).map(|old| old.count) != Some(stack.count) {
            self.inventory.set(slot, Some(stack));
        }
    }

    /// 原版 `AbstractContainerMenu.moveItemStackTo`：先合并同类，再填空槽。
    fn move_into(&mut self, stack: &mut ItemStack, targets: &[Slot]) {
        for target in targets {
            if stack.count == 0 {
                return;
            }
            let Some(existing) = self.inventory.stack(*target) else { continue };
            if existing.def != stack.def {
                continue;
            }
            let max = self.slot_max(*target, stack.def).min(ItemStack::max_stack(stack.def));
            let space = max.saturating_sub(existing.count);
            if space == 0 {
                continue;
            }
            let moved = space.min(stack.count);
            self.inventory.set(
                *target,
                Some(ItemStack {
                    def: stack.def,
                    count: existing.count + moved,
                }),
            );
            stack.count -= moved;
        }
        for target in targets {
            if stack.count == 0 {
                return;
            }
            if self.inventory.stack(*target).is_some() || !self.may_place(*target, stack.def) {
                continue;
            }
            let max = self.slot_max(*target, stack.def);
            let moved = max.min(stack.count);
            self.inventory.set(
                *target,
                Some(ItemStack {
                    def: stack.def,
                    count: moved,
                }),
            );
            stack.count -= moved;
        }
    }

    /// 原版 SWAP（数字键 / F 键）：把悬停槽位与快捷栏或副手交换。
    pub fn swap(&mut self, slot: Slot, source: SwapSource) {
        if matches!(slot, Slot::Creative(_) | Slot::Trash) {
            return;
        }
        let source_slot = source.slot();
        if slot == source_slot {
            return;
        }
        let source_stack = self.inventory.stack(source_slot);
        let target_stack = self.inventory.stack(slot);
        if source_stack.is_none() && target_stack.is_none() {
            return;
        }
        if source_stack.is_none() {
            if self.may_pickup(slot) {
                self.inventory.set(source_slot, target_stack);
                self.inventory.set(slot, None);
            }
            return;
        }
        let mut source_stack = source_stack.unwrap();
        if target_stack.is_none() {
            if !self.may_place(slot, source_stack.def) {
                return;
            }
            let max = self.slot_max(slot, source_stack.def);
            if source_stack.count > max {
                let mut placed = source_stack;
                placed.count = max;
                source_stack.count -= max;
                self.inventory.set(slot, Some(placed));
                self.inventory.set(source_slot, Some(source_stack));
            } else {
                self.inventory.set(source_slot, None);
                self.inventory.set(slot, Some(source_stack));
            }
            return;
        }
        let target_stack = target_stack.unwrap();
        if !self.may_pickup(slot) || !self.may_place(slot, source_stack.def) {
            return;
        }
        let max = self.slot_max(slot, source_stack.def);
        if source_stack.count > max {
            let mut placed = source_stack;
            placed.count = max;
            source_stack.count -= max;
            self.inventory.set(slot, Some(placed));
            self.inventory.set(source_slot, Some(source_stack));
            self.add_to_inventory(target_stack);
        } else {
            self.inventory.set(source_slot, Some(target_stack));
            self.inventory.set(slot, Some(source_stack));
        }
    }

    /// 原版 CLONE（中键）：手持为空时复制一整组到光标。
    pub fn clone_stack(&mut self, slot: Slot) {
        if self.carried.is_some() {
            return;
        }
        if let Some(stack) = self.inventory.stack(slot) {
            self.carried = Some(ItemStack {
                def: stack.def,
                count: ItemStack::max_stack(stack.def),
            });
        }
    }

    /// 原版 THROW（Q）：丢弃 1 个或整组（无世界，直接从槽位移除）。返回是否真的丢出了物品。
    pub fn throw(&mut self, slot: Slot, all: bool) -> bool {
        if self.carried.is_some() {
            return false;
        }
        let Some(stack) = self.inventory.stack(slot) else { return false };
        let amount = if all { stack.count } else { 1 };
        self.inventory.set(
            slot,
            (stack.count > amount).then_some(ItemStack {
                def: stack.def,
                count: stack.count - amount,
            }),
        );
        true
    }

    /// 原版 PICKUP_ALL（双击）：把同类物品收集到光标上，`order` 为槽位遍历顺序。
    pub fn pickup_all(&mut self, order: &[Slot], secondary: bool) {
        let Some(mut carried) = self.carried else { return };
        let mut order = order.to_vec();
        if secondary {
            order.reverse();
        }
        let max = ItemStack::max_stack(carried.def);
        for pass in 0..2 {
            for target in &order {
                if carried.count >= max {
                    break;
                }
                let Some(stack) = self.inventory.stack(*target) else { continue };
                if stack.def != carried.def || !self.may_pickup(*target) {
                    continue;
                }
                let target_max = self.slot_max(*target, stack.def).min(ItemStack::max_stack(stack.def));
                if pass == 0 && stack.count == target_max {
                    continue;
                }
                let taken = stack.count.min(max - carried.count);
                self.inventory.set(
                    *target,
                    (stack.count > taken).then_some(ItemStack {
                        def: stack.def,
                        count: stack.count - taken,
                    }),
                );
                carried.count += taken;
            }
        }
        self.carried = Some(carried);
    }

    /// 原版 quickCraftToSlots：把拖拽经过的槽位按类型分配。
    pub fn drag_place(&mut self, slots: &[Slot], kind: DragKind) {
        if slots.is_empty() {
            return;
        }
        let Some(source) = self.carried else { return };
        if slots.len() == 1 {
            if kind != DragKind::Clone {
                self.pickup(slots[0], kind == DragKind::Odd);
            }
            return;
        }
        let place = match kind {
            DragKind::Even => source.count / slots.len() as u16,
            DragKind::Odd => 1,
            DragKind::Clone => ItemStack::max_stack(source.def),
        };
        let mut remaining = source.count;
        for slot in slots {
            if !self.may_place(*slot, source.def) {
                continue;
            }
            let carry = self.inventory.stack(*slot).map(|stack| stack.count).unwrap_or(0);
            let max = ItemStack::max_stack(source.def).min(self.slot_max(*slot, source.def));
            let count = (place + carry).min(max);
            if count > carry {
                self.inventory.set(
                    *slot,
                    Some(ItemStack {
                        def: source.def,
                        count,
                    }),
                );
                remaining = remaining.saturating_sub(count - carry);
            }
        }
        self.carried = (remaining > 0).then_some(ItemStack {
            def: source.def,
            count: remaining,
        });
    }

    /// 把物品放回物品栏（交换溢出时使用）：先合并同类，再找空槽。
    fn add_to_inventory(&mut self, stack: ItemStack) {
        let mut stack = stack;
        let slots: Vec<Slot> = (0..27)
            .map(Slot::Main)
            .chain((0..9).map(Slot::Hotbar))
            .chain(std::iter::once(Slot::Offhand))
            .collect();
        self.move_into(&mut stack, &slots);
    }

    pub fn clear_inventory(&mut self) {
        self.inventory.clear();
    }

    /// 快捷栏页：保存当前快捷栏到第 `row` 行。
    pub fn save_hotbar(&mut self, row: usize) {
        self.saved[row] = self.inventory.hotbar;
    }

    /// 快捷栏页：把第 `row` 行读回快捷栏。
    pub fn load_hotbar(&mut self, row: usize) {
        self.inventory.hotbar = self.saved[row];
    }

    /// 第 `row` 行已保存的快捷栏；空行返回 `None`（显示锁定纸占位）。
    pub fn saved_hotbar(&self, row: usize) -> Option<[Option<ItemStack>; 9]> {
        self.saved[row]
            .iter()
            .any(Option::is_some)
            .then_some(self.saved[row])
    }
}

fn main_range() -> Vec<Slot> {
    (0..27).map(Slot::Main).collect()
}

fn hotbar_range() -> Vec<Slot> {
    (0..9).map(Slot::Hotbar).collect()
}

fn inventory_range() -> Vec<Slot> {
    main_range().into_iter().chain(hotbar_range()).collect()
}
