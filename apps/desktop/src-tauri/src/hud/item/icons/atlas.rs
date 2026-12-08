//! 运行时 items 图集坐标（由 tools/minecraft/atlas.mjs 生成），用于光效相位。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct Raw {
    width: f64,
    height: f64,
    items: HashMap<String, [f64; 2]>,
}

pub struct Atlas {
    pub width: f64,
    pub height: f64,
    items: HashMap<String, (u32, u32)>,
}

impl Atlas {
    pub fn position(&self, item: &str) -> Option<(u32, u32)> {
        self.items.get(item).copied()
    }
}

pub fn get() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let raw: Raw = serde_json::from_str(include_str!("data/atlas.json")).expect("atlas.json");
        Atlas {
            width: raw.width,
            height: raw.height,
            items: raw
                .items
                .into_iter()
                .map(|(id, position)| (id, (position[0] as u32, position[1] as u32)))
                .collect(),
        }
    })
}
