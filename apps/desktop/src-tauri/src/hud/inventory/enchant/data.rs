//! 附魔台数据：可附魔定义、诅咒与物品的候选位集。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

static DATA: OnceLock<Data> = OnceLock::new();

#[derive(Deserialize)]
pub struct Data {
    enchantments: Vec<Info>,
    items: HashMap<String, Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub id: String,
    pub en: String,
    pub zh: String,
    pub weight: i32,
    pub max_level: i32,
    /// [基础值, 每级增量] 的最小成本
    pub min: [i32; 2],
    /// [基础值, 每级增量] 的最大成本
    pub max: [i32; 2],
    /// 铁砧每条附魔的费用
    pub anvil_cost: i32,
    pub curse: bool,
    /// 互斥附魔在列表中的位集
    pub exclusive: u64,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Item {
    pub ench: u8,
    pub book: bool,
    /// 附魔台可出现的位集
    pub mask: u64,
}

impl Info {
    pub fn min_cost(&self, level: i32) -> i32 {
        self.min[0] + self.min[1] * (level - 1)
    }

    pub fn max_cost(&self, level: i32) -> i32 {
        self.max[0] + self.max[1] * (level - 1)
    }
}

impl Data {
    pub fn item(&self, id: &str) -> Option<Item> {
        self.items.get(id).copied()
    }

    pub fn enchantment(&self, index: usize) -> Option<&Info> {
        self.enchantments.get(index)
    }

    pub fn enchantments(&self) -> &[Info] {
        &self.enchantments
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.enchantments.iter().position(|info| info.id == id)
    }

    /// 两个附魔是否互斥：任一位集包含对方即不可共存
    pub fn incompatible(&self, a: usize, b: usize) -> bool {
        let (Some(first), Some(second)) = (self.enchantment(a), self.enchantment(b)) else {
            return false;
        };
        first.exclusive >> b & 1 != 0 || second.exclusive >> a & 1 != 0
    }

    pub fn name(&self, index: usize, lang: usize) -> &str {
        let info = &self.enchantments[index];
        if lang == 1 { &info.zh } else { &info.en }
    }
}

pub fn get() -> &'static Data {
    DATA.get_or_init(|| serde_json::from_str(include_str!("data/enchant.json")).expect("enchant.json"))
}
