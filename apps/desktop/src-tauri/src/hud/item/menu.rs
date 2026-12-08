//! 物品栏菜单：槽位内容的拾取、交换、分发与写回。

mod drag;
mod types;

pub use types::*;

pub struct Menu {
    pub inventory: Inventory,
    /// 手持内容：原版物品或桌面文件，两种内容的交互语义完全一致
    pub carried: Option<Content>,
    saved: [[Option<ItemStack>; 9]; 9],
    /// 容器额外格子的每格上限；`u16::MAX` 表示只受物品自身限制
    extra_max: Vec<u16>,
    /// 只出不进的结果格
    results: Vec<Slot>,
    /// 额外格内容限制：1 只收可损坏或有附魔的物品
    extra_filter: Vec<u8>,
    /// 只有玩家背包窗口有护甲与副手，容器界面不参与快捷移动
    equip: bool,
}

impl Menu {
    pub fn new() -> Menu {
        Menu {
            inventory: Inventory::default(),
            carried: None,
            saved: std::array::from_fn(|_| std::array::from_fn(|_| None)),
            extra_max: Vec::new(),
            results: Vec::new(),
            extra_filter: Vec::new(),
            equip: true,
        }
    }

    pub fn set_equip(&mut self, equip: bool) {
        self.equip = equip;
    }

    /// 设置只出不进的结果格
    pub fn set_result_slots(&mut self, slots: Vec<Slot>) {
        self.results = slots;
    }

    pub fn is_result(&self, slot: Slot) -> bool {
        self.results.contains(&slot)
    }

    pub fn set_extra_filter(&mut self, filter: Vec<u8>) {
        self.extra_filter = filter;
    }

    /// 砂轮输入格只接受可损坏或有附魔的物品
    pub(crate) fn accepts(&self, slot: Slot, content: &Content) -> bool {
        let Slot::Extra(index) = slot else {
            return true;
        };
        if self.extra_filter.get(index as usize) != Some(&1) {
            return true;
        }
        match content {
            Content::Item(stack) => {
                crate::hud::item::max_damage(stack.def).is_some() || !stack.enchantments.is_empty()
            }
            Content::File(file) => !file.enchantments.is_empty(),
        }
    }

    /// 手持的原版物品；手持文件或空手时为 None
    pub fn carried_item(&self) -> Option<ItemStack> {
        self.carried.as_ref().and_then(Content::item)
    }

    pub fn set_carried_item(&mut self, stack: Option<ItemStack>) {
        self.carried = stack.map(Content::Item);
    }

    /// 该格是否被桌面文件占用
    pub fn has_file(&self, slot: Slot) -> bool {
        self.inventory.content(slot).is_some_and(Content::is_file)
    }

    pub fn file(&self, slot: Slot) -> Option<&FileRef> {
        match self.inventory.content(slot) {
            Some(Content::File(file)) => Some(file),
            _ => None,
        }
    }

    pub fn resize_extra(&mut self, len: usize) {
        self.inventory.extra.resize(len, None);
    }

    /// 设置额外格的每格上限，如附魔输入格最多 1 件
    pub fn set_extra_max(&mut self, max: Vec<u16>) {
        self.extra_max = max;
    }

    /// 槽位对某物品的堆叠上限：护甲槽固定 1，其余取物品上限与额外格上限
    pub fn slot_max(&self, slot: Slot, def: u16) -> u16 {
        match slot {
            Slot::Armor(_) => 1,
            Slot::Creative(_) | Slot::Trash => 0,
            Slot::Extra(index) => self
                .extra_max
                .get(index as usize)
                .copied()
                .unwrap_or(u16::MAX)
                .min(ItemStack::max_stack(def)),
            _ => ItemStack::max_stack(def),
        }
    }

    /// 该内容在槽位里的上限：文件为 1，其余取槽位与物品上限的较小值
    pub fn content_max(&self, slot: Slot, content: &Content) -> u16 {
        match content {
            Content::File(_) => 1,
            Content::Item(stack) => self
                .slot_max(slot, stack.def)
                .min(ItemStack::max_stack(stack.def)),
        }
    }

    pub fn may_place(&self, slot: Slot, def: u16) -> bool {
        if self.is_result(slot) {
            return false;
        }
        match slot {
            Slot::Armor(index) => !self.has_file(slot) && ItemStack::equip_slot(def) == Some(index),
            Slot::Hotbar(_) | Slot::Main(_) | Slot::Offhand | Slot::Extra(_) => true,
            Slot::Creative(_) | Slot::Trash => false,
        }
    }

    fn may_pickup(&self, slot: Slot) -> bool {
        !matches!(slot, Slot::Creative(_) | Slot::Trash)
    }

    /// 内容能否放进该格；文件允许进护甲与副手，这是文件的内容规则
    fn may_place_content(&self, slot: Slot, content: &Content) -> bool {
        if self.is_result(slot) || !self.accepts(slot, content) {
            return false;
        }
        match content {
            Content::File(_) => !matches!(slot, Slot::Creative(_) | Slot::Trash),
            Content::Item(stack) => self.may_place(slot, stack.def),
        }
    }

    fn insert(&mut self, slot: Slot, mut stack: ItemStack, amount: u16) {
        if !self.may_place(slot, stack.def) || !self.accepts(slot, &Content::Item(stack.clone())) {
            return;
        }
        let max = self.slot_max(slot, stack.def);
        let existing = self.inventory.stack(slot);
        if let Some(base) = &existing {
            if !base.same(&stack) {
                return;
            }
        }
        let current = existing.as_ref().map(|stack| stack.count).unwrap_or(0);
        let transfer = amount.min(stack.count).min(max.saturating_sub(current));
        if transfer == 0 {
            return;
        }
        let mut placed = existing.unwrap_or_else(|| stack.clone());
        placed.count = current + transfer;
        self.inventory.set(slot, Some(placed));
        stack.count -= transfer;
        self.set_carried_item((stack.count > 0).then_some(stack));
    }

    pub fn pickup(&mut self, slot: Slot, secondary: bool) {
        if matches!(slot, Slot::Creative(_) | Slot::Trash) {
            return;
        }
        let carried = self.carried.take();
        let existing = self.inventory.content(slot).cloned();
        match (carried, existing) {
            (None, None) => {}
            (None, Some(Content::Item(stack))) => {
                let amount = if secondary {
                    stack.count.div_ceil(2)
                } else {
                    stack.count
                };
                let taken = amount.min(stack.count);
                self.inventory.set(
                    slot,
                    (stack.count > taken).then_some(ItemStack {
                        count: stack.count - taken,
                        ..stack.clone()
                    }),
                );
                self.carried = Some(Content::Item(ItemStack {
                    count: taken,
                    ..stack
                }));
            }
            (None, Some(content @ Content::File(_))) => {
                // 空手点击文件格走文件交互，物品拾取不处理
                self.inventory.set_content(slot, Some(content));
            }
            (Some(Content::Item(current)), None) => {
                let amount = if secondary { 1 } else { current.count };
                self.insert(slot, current, amount);
            }
            (Some(Content::File(file)), None) => {
                self.inventory.set_content(slot, Some(Content::File(file)));
            }
            (Some(Content::Item(current)), Some(Content::Item(stack))) => {
                if self.may_place(slot, current.def) {
                    if stack.same(&current) {
                        let amount = if secondary { 1 } else { current.count };
                        self.insert(slot, current, amount);
                    } else if current.count <= self.slot_max(slot, current.def)
                        && self.accepts(slot, &Content::Item(current.clone()))
                    {
                        self.inventory.set(slot, Some(current));
                        self.carried = Some(Content::Item(stack));
                    } else {
                        self.carried = Some(Content::Item(current));
                    }
                } else if stack.same(&current) {
                    let space = ItemStack::max_stack(current.def).saturating_sub(current.count);
                    let taken = space.min(stack.count);
                    if taken > 0 {
                        self.inventory.set(
                            slot,
                            (stack.count > taken).then_some(ItemStack {
                                count: stack.count - taken,
                                ..stack.clone()
                            }),
                        );
                        self.carried = Some(Content::Item(ItemStack {
                            count: current.count + taken,
                            ..current
                        }));
                    } else {
                        self.carried = Some(Content::Item(current));
                    }
                } else {
                    self.carried = Some(Content::Item(current));
                }
            }
            (Some(content), Some(target)) => {
                if self.may_place_content(slot, &content)
                    && content.count() <= self.content_max(slot, &content)
                {
                    self.inventory.set_content(slot, Some(content));
                    self.carried = Some(target);
                } else {
                    self.carried = Some(content);
                }
            }
        }
    }

    pub fn quick_move(&mut self, slot: Slot) {
        if let Some(content @ Content::File(_)) = self.inventory.content(slot).cloned() {
            self.move_file(slot, content);
            return;
        }
        let Some(mut stack) = self.inventory.stack(slot) else {
            return;
        };
        let equip = self
            .equip
            .then(|| ItemStack::equip_slot(stack.def))
            .flatten();
        let armor_slot = equip.filter(|index| *index < 4).map(Slot::Armor);
        let offhand_free = equip == Some(4) && self.inventory.offhand.is_none();
        match slot {
            Slot::Armor(_) | Slot::Offhand => self.move_into(&mut stack, &inventory_range()),
            Slot::Hotbar(_) => {
                if let Some(target) =
                    armor_slot.filter(|target| self.inventory.stack(*target).is_none())
                {
                    self.move_into(&mut stack, &[target]);
                } else if offhand_free {
                    self.move_into(&mut stack, &[Slot::Offhand]);
                } else {
                    self.move_into(&mut stack, &main_range());
                }
            }
            Slot::Main(_) => {
                if let Some(target) =
                    armor_slot.filter(|target| self.inventory.stack(*target).is_none())
                {
                    self.move_into(&mut stack, &[target]);
                } else if offhand_free {
                    self.move_into(&mut stack, &[Slot::Offhand]);
                } else {
                    self.move_into(&mut stack, &hotbar_range());
                }
            }
            Slot::Extra(_) => self.move_into(&mut stack, &inventory_range()),
            Slot::Creative(_) | Slot::Trash => return,
        }
        if stack.count == 0 {
            self.inventory.set(slot, None);
        } else if self.inventory.stack(slot).map(|old| old.count) != Some(stack.count) {
            self.inventory.set(slot, Some(stack));
        }
    }

    /// 文件快捷移动：只进普通槽，不自动进护甲或副手
    fn move_file(&mut self, slot: Slot, content: Content) {
        let targets: Vec<Slot> = match slot {
            Slot::Armor(_) | Slot::Offhand => inventory_range(),
            Slot::Hotbar(_) => main_range(),
            Slot::Main(_) => hotbar_range(),
            Slot::Extra(_) => inventory_range(),
            Slot::Creative(_) | Slot::Trash => return,
        };
        for target in targets {
            if self.inventory.content(target).is_none() && self.may_place_content(target, &content)
            {
                self.inventory.set_content(target, Some(content));
                self.inventory.set_content(slot, None);
                return;
            }
        }
    }

    fn move_into(&mut self, stack: &mut ItemStack, targets: &[Slot]) {
        for target in targets {
            if stack.count == 0 {
                return;
            }
            let Some(existing) = self.inventory.stack(*target) else {
                continue;
            };
            if !existing.same(stack) {
                continue;
            }
            let max = self
                .slot_max(*target, stack.def)
                .min(ItemStack::max_stack(stack.def));
            let space = max.saturating_sub(existing.count);
            if space == 0 {
                continue;
            }
            let moved = space.min(stack.count);
            self.inventory.set(
                *target,
                Some(ItemStack {
                    count: existing.count + moved,
                    ..existing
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
                    count: moved,
                    ..stack.clone()
                }),
            );
            stack.count -= moved;
        }
    }

    pub fn swap(&mut self, slot: Slot, source: SwapSource) {
        let source_slot = source.slot();
        if slot == source_slot || matches!(slot, Slot::Creative(_) | Slot::Trash) {
            return;
        }
        let source = self.inventory.content(source_slot).cloned();
        let target = self.inventory.content(slot).cloned();
        match (source, target) {
            (None, Some(content)) => {
                if self.may_place_content(source_slot, &content) {
                    self.inventory.set_content(source_slot, Some(content));
                    self.inventory.set_content(slot, None);
                }
            }
            (Some(content), None) => {
                if self.may_place_content(slot, &content) {
                    self.inventory.set_content(slot, Some(content));
                    self.inventory.set_content(source_slot, None);
                }
            }
            (Some(content), Some(target)) => {
                if self.may_place_content(slot, &content) {
                    self.inventory.set_content(slot, Some(content));
                    self.inventory.set_content(source_slot, Some(target));
                }
            }
            (None, None) => {}
        }
    }

    /// 中键复制：物品复制整组，文件复制一份，原格都保留
    pub fn clone_slot(&mut self, slot: Slot) {
        if self.carried.is_some() {
            return;
        }
        self.carried = match self.inventory.content(slot).cloned() {
            Some(Content::Item(stack)) => Some(Content::Item(ItemStack {
                count: ItemStack::max_stack(stack.def),
                ..stack
            })),
            Some(Content::File(file)) => Some(Content::File(file)),
            None => None,
        };
    }

    /// 界面外丢弃：左键丢整组、右键丢 1 个；文件整体丢弃
    pub fn drop_carried(&mut self, secondary: bool) -> bool {
        let Some(content) = self.carried.take() else {
            return false;
        };
        if let (Content::Item(mut stack), true) = (content, secondary) {
            stack.count = stack.count.saturating_sub(1);
            self.set_carried_item((stack.count > 0).then_some(stack));
        }
        true
    }

    pub fn pickup_all(&mut self, order: &[Slot], secondary: bool) {
        let Some(Content::Item(mut carried)) = self.carried.clone() else {
            return;
        };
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
                if self.is_result(*target) {
                    continue;
                }
                let Some(stack) = self.inventory.stack(*target) else {
                    continue;
                };
                if !stack.same(&carried) || !self.may_pickup(*target) {
                    continue;
                }
                let target_max = self
                    .slot_max(*target, stack.def)
                    .min(ItemStack::max_stack(stack.def));
                if pass == 0 && stack.count == target_max {
                    continue;
                }
                let taken = stack.count.min(max - carried.count);
                self.inventory.set(
                    *target,
                    (stack.count > taken).then_some(ItemStack {
                        count: stack.count - taken,
                        ..stack
                    }),
                );
                carried.count += taken;
            }
        }
        self.carried = Some(Content::Item(carried));
    }

    pub fn clear_inventory(&mut self) {
        self.inventory.clear();
    }

    /// 结果交给背包：整组都能放下才算成功，供 Shift 取结果使用
    pub fn quick_store(&mut self, content: Content) -> bool {
        match content {
            Content::Item(mut stack) => {
                if !self.quick_fits(&stack) {
                    return false;
                }
                self.move_into(&mut stack, &result_range());
                stack.count == 0
            }
            Content::File(file) => {
                for target in result_range() {
                    if self.inventory.content(target).is_none()
                        && self.may_place_content(target, &Content::File(file.clone()))
                    {
                        self.inventory
                            .set_content(target, Some(Content::File(file)));
                        return true;
                    }
                }
                false
            }
        }
    }

    /// 背包能否整组接下结果；放不下时不落袋，避免只转移一部分
    fn quick_fits(&self, stack: &ItemStack) -> bool {
        let max = ItemStack::max_stack(stack.def);
        let mut space = 0u32;
        for target in result_range() {
            let capacity = self.slot_max(target, stack.def).min(max);
            match self.inventory.stack(target) {
                Some(existing) if existing.same(stack) => {
                    space += capacity.saturating_sub(existing.count) as u32;
                }
                None if self.may_place(target, stack.def) => space += capacity as u32,
                _ => {}
            }
        }
        space >= stack.count as u32
    }

    /// 快捷栏页：保存当前快捷栏的物品到第 `row` 行。
    pub fn save_hotbar(&mut self, row: usize) {
        self.saved[row] = std::array::from_fn(|index| {
            self.inventory.hotbar[index]
                .as_ref()
                .and_then(Content::item)
        });
    }

    /// 快捷栏页：把第 `row` 行读回快捷栏。
    pub fn load_hotbar(&mut self, row: usize) {
        for (index, stack) in self.saved[row].iter().enumerate() {
            self.inventory.hotbar[index] = stack.clone().map(Content::Item);
        }
    }

    /// 第 `row` 行已保存的快捷栏；空行返回 `None`（显示锁定纸占位）。
    pub fn saved_hotbar(&self, row: usize) -> Option<[Option<ItemStack>; 9]> {
        self.saved[row]
            .iter()
            .any(Option::is_some)
            .then_some(self.saved[row].clone())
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

/// 原版取走结果的移动方向：快捷栏末尾到开头，再主背包末尾到开头
fn result_range() -> Vec<Slot> {
    let mut order: Vec<Slot> = (0..9).rev().map(Slot::Hotbar).collect();
    order.extend((0..27).rev().map(Slot::Main));
    order
}
