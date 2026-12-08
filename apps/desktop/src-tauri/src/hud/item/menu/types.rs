//! 物品栏槽位与内容类型。

use crate::hud::creative::data;
use crate::slots::{Components, Enchantment};

/// 界面上的一个槽位。创造格的内容由 `Screen` 提供，其余槽位内容在本模块。
/// `Extra` 是容器样式里除标准背包块以外的格子（合成格、燃料格等）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Slot {
    Creative(u8),
    Hotbar(u8),
    Main(u8),
    Armor(u8),
    Offhand,
    Trash,
    Extra(u8),
}

#[derive(Clone, PartialEq, Debug)]
pub struct ItemStack {
    pub def: u16,
    pub count: u16,
    pub enchantments: Vec<Enchantment>,
    /// 损伤值，0 表示完好
    pub damage: u32,
    /// 自定义名称，参与堆叠与合并判断
    pub name: Option<String>,
    /// 先前工作惩罚，铁砧花费使用
    pub repair_cost: u32,
    /// 合成与工作站产生的组件；与基础定义共同决定物品身份
    pub components: Option<Box<Components>>,
}

impl ItemStack {
    pub fn new(def: u16, count: u16) -> ItemStack {
        ItemStack {
            def,
            count,
            enchantments: Vec::new(),
            damage: 0,
            name: None,
            repair_cost: 0,
            components: None,
        }
    }

    pub fn one(def: u16) -> ItemStack {
        ItemStack::new(def, 1)
    }

    /// 原版同物品同组件判定：损坏、改名、附魔或工作惩罚不同的物品不能合并
    pub fn same(&self, other: &ItemStack) -> bool {
        self.def == other.def
            && self.damage == other.damage
            && self.name == other.name
            && self.repair_cost == other.repair_cost
            && self.enchantments == other.enchantments
            && self.components == other.components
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

/// 桌面文件快捷方式
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileRef {
    pub path: String,
    pub display: Option<String>,
    pub enchantments: Vec<Enchantment>,
}

/// 槽位内容：文件与原版物品互斥
#[derive(Clone, PartialEq, Debug)]
pub enum Content {
    Item(ItemStack),
    File(FileRef),
}

impl Content {
    pub fn item(&self) -> Option<ItemStack> {
        match self {
            Content::Item(stack) => Some(stack.clone()),
            Content::File(_) => None,
        }
    }

    pub fn is_file(&self) -> bool {
        matches!(self, Content::File(_))
    }

    /// 手持数量：文件固定为 1，即不可堆叠物品
    pub fn count(&self) -> u16 {
        match self {
            Content::Item(stack) => stack.count,
            Content::File(_) => 1,
        }
    }

    pub fn max_stack(&self) -> u16 {
        match self {
            Content::Item(stack) => ItemStack::max_stack(stack.def),
            Content::File(_) => 1,
        }
    }
}

#[derive(Clone, Default)]
pub struct Inventory {
    pub hotbar: [Option<Content>; 9],
    pub main: [Option<Content>; 27],
    pub armor: [Option<Content>; 4],
    pub offhand: Option<Content>,
    /// 容器样式里的额外格子，按下标对应
    pub extra: Vec<Option<Content>>,
}

impl Inventory {
    pub fn content(&self, slot: Slot) -> Option<&Content> {
        match slot {
            Slot::Hotbar(index) => self.hotbar[index as usize].as_ref(),
            Slot::Main(index) => self.main[index as usize].as_ref(),
            Slot::Armor(index) => self.armor[index as usize].as_ref(),
            Slot::Offhand => self.offhand.as_ref(),
            Slot::Extra(index) => self.extra.get(index as usize).and_then(Option::as_ref),
            Slot::Creative(_) | Slot::Trash => None,
        }
    }

    pub fn stack(&self, slot: Slot) -> Option<ItemStack> {
        self.content(slot).and_then(Content::item)
    }

    pub fn set(&mut self, slot: Slot, stack: Option<ItemStack>) {
        self.set_content(slot, stack.map(Content::Item));
    }

    pub fn set_content(&mut self, slot: Slot, content: Option<Content>) {
        match slot {
            Slot::Hotbar(index) => self.hotbar[index as usize] = content,
            Slot::Main(index) => self.main[index as usize] = content,
            Slot::Armor(index) => self.armor[index as usize] = content,
            Slot::Offhand => self.offhand = content,
            Slot::Extra(index) => {
                if let Some(cell) = self.extra.get_mut(index as usize) {
                    *cell = content;
                }
            }
            Slot::Creative(_) | Slot::Trash => {}
        }
    }

    pub fn clear(&mut self) {
        *self = Inventory::default();
    }

    pub fn clear_hotbar(&mut self) {
        self.hotbar = Default::default();
    }

    pub fn slots(&self) -> impl Iterator<Item = Slot> {
        (0..4)
            .map(Slot::Armor)
            .chain((0..27).map(Slot::Main))
            .chain((0..9).map(Slot::Hotbar))
            .chain(std::iter::once(Slot::Offhand))
            .chain((0..self.extra.len() as u8).map(Slot::Extra))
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
    pub(super) fn slot(self) -> Slot {
        match self {
            SwapSource::Hotbar(index) => Slot::Hotbar(index),
            SwapSource::Offhand => Slot::Offhand,
        }
    }
}
