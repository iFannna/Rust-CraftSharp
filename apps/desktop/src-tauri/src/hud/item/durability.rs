//! 物品最大耐久与修复材料：由 26.3 材料表与物品标签生成。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    max_damage: u32,
    #[serde(default)]
    repair: Vec<String>,
}

static DATA: OnceLock<HashMap<String, Entry>> = OnceLock::new();

fn data() -> &'static HashMap<String, Entry> {
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("data/durability.json")).unwrap_or_default()
    })
}

pub fn max_damage(def: u16) -> Option<u32> {
    data()
        .get(super::item_ref(def).0)
        .map(|entry| entry.max_damage)
}

pub fn is_repair_item(def: u16, material: u16) -> bool {
    let Some(entry) = data().get(super::item_ref(def).0) else {
        return false;
    };
    let material = super::item_ref(material).0;
    entry.repair.iter().any(|id| id == material)
}
