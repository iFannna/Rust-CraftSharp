//! 容器快捷移动的物品集合：燃料、熔炼/切割/锻造输入、酿造与相关标签，由 26.3 数据生成。

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct Data {
    fuel: HashSet<String>,
    smelting: HashSet<String>,
    blasting: HashSet<String>,
    smoking: HashSet<String>,
    stonecutting: HashSet<String>,
    smithing_template: HashSet<String>,
    smithing_base: HashSet<String>,
    smithing_addition: HashSet<String>,
    brewing_fuel: HashSet<String>,
    brewing_reagent: HashSet<String>,
    beacon_payment: HashSet<String>,
    banners: HashSet<String>,
    loom_dyes: HashSet<String>,
    loom_patterns: HashSet<String>,
    potion_inputs: HashSet<String>,
}

#[derive(Clone, Copy)]
pub enum Cooking {
    Smelting,
    Blasting,
    Smoking,
}

static DATA: OnceLock<Data> = OnceLock::new();

fn data() -> &'static Data {
    DATA.get_or_init(|| serde_json::from_str(include_str!("data/containers.json")).unwrap())
}

fn has(set: &HashSet<String>, def: u16) -> bool {
    set.contains(super::item_ref(def).0)
}

pub fn can_smelt(def: u16, kind: Cooking) -> bool {
    match kind {
        Cooking::Smelting => has(&data().smelting, def),
        Cooking::Blasting => has(&data().blasting, def),
        Cooking::Smoking => has(&data().smoking, def),
    }
}

pub fn is_fuel(def: u16) -> bool {
    has(&data().fuel, def)
}

pub fn is_stonecutter_input(def: u16) -> bool {
    has(&data().stonecutting, def)
}

pub fn is_smithing_template(def: u16) -> bool {
    has(&data().smithing_template, def)
}

pub fn is_smithing_base(def: u16) -> bool {
    has(&data().smithing_base, def)
}

pub fn is_smithing_addition(def: u16) -> bool {
    has(&data().smithing_addition, def)
}

pub fn is_brewing_fuel(def: u16) -> bool {
    has(&data().brewing_fuel, def)
}

pub fn is_brewing_reagent(def: u16) -> bool {
    has(&data().brewing_reagent, def)
}

pub fn is_potion_input(def: u16) -> bool {
    has(&data().potion_inputs, def)
}

pub fn is_beacon_payment(def: u16) -> bool {
    has(&data().beacon_payment, def)
}

pub fn is_banner(def: u16) -> bool {
    has(&data().banners, def)
}

pub fn is_loom_dye(def: u16) -> bool {
    has(&data().loom_dyes, def)
}

pub fn is_loom_pattern(def: u16) -> bool {
    has(&data().loom_patterns, def)
}
