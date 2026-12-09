//! 合成书静态数据：按页签与分组整理的配方集合，以及页签图标

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::hud::item::recipe;

pub(crate) struct Collection {
    pub category: u8,
    pub entries: Vec<usize>,
}

pub(crate) struct Tab {
    /// None 表示搜索页，聚合全部页签
    pub category: Option<u8>,
    pub icons: [Option<&'static str>; 2],
}

pub(crate) const TABS: [Tab; 5] = [
    Tab {
        category: None,
        icons: [Some("minecraft:compass"), None],
    },
    Tab {
        category: Some(1),
        icons: [Some("minecraft:iron_axe"), Some("minecraft:golden_sword")],
    },
    Tab {
        category: Some(0),
        icons: [Some("minecraft:bricks"), None],
    },
    Tab {
        category: Some(2),
        icons: [Some("minecraft:lava_bucket"), Some("minecraft:apple")],
    },
    Tab {
        category: Some(3),
        icons: [Some("minecraft:redstone"), None],
    },
];

static COLLECTIONS: OnceLock<Vec<Collection>> = OnceLock::new();

pub(super) fn collections() -> &'static [Collection] {
    COLLECTIONS.get_or_init(|| {
        let mut groups: HashMap<(u8, String), usize> = HashMap::new();
        let mut out: Vec<Collection> = Vec::new();
        for (index, recipe) in recipe::get().recipes().iter().enumerate() {
            if recipe.shape().is_none() {
                continue;
            }
            if recipe.group.is_empty() {
                out.push(Collection {
                    category: recipe.category,
                    entries: vec![index],
                });
                continue;
            }
            let key = (recipe.category, recipe.group.clone());
            match groups.get(&key) {
                Some(collection) => out[*collection].entries.push(index),
                None => {
                    groups.insert(key, out.len());
                    out.push(Collection {
                        category: recipe.category,
                        entries: vec![index],
                    });
                }
            }
        }
        out
    })
}

pub(super) fn get() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let creative = crate::hud::creative::data::get();
        let mut search: Vec<[Vec<String>; 2]> = Vec::with_capacity(creative.stacks.len());
        for stack in &creative.stacks {
            search.push([
                stack.search[0]
                    .iter()
                    .map(|name| name.to_lowercase())
                    .collect(),
                stack.search[1]
                    .iter()
                    .map(|name| name.to_lowercase())
                    .collect(),
            ]);
        }
        Data { search }
    })
}

pub(super) struct Data {
    search: Vec<[Vec<String>; 2]>,
}

impl Data {
    /// 原版按结果物品的提示行做子串搜索，这里用物品名与 id 路径
    pub fn matches(&self, collection: &Collection, query: &str, lang: usize) -> bool {
        let recipes = recipe::get().recipes();
        let lang = lang.min(1);
        collection.entries.iter().any(|index| {
            let def = recipes[*index].result;
            self.search
                .get(def as usize)
                .map(|names| names[lang].iter().any(|name| name.contains(query)))
                .unwrap_or(false)
                || recipe::Data::id_of(def).contains(query)
        })
    }
}
