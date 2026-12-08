//! 创造物品栏数据：外部导出后经 tools/minecraft 放入数据目录并内嵌。

use serde::Deserialize;
use std::sync::OnceLock;

use crate::slots::Enchantment;

static DATA: OnceLock<Data> = OnceLock::new();

pub fn get() -> &'static Data {
    DATA.get_or_init(|| Data::parse(include_str!("data/creative.json")))
}

/// 物品定义中除 id 外的可变组件（染色、药水、烟花、方块状态）合成为一个稳定哈希，
/// 格子数据只存 id + 该哈希，数据更新后仍能找回同一种物品。
fn variant_hash(stack: &Stack) -> u64 {
    fn mix(hash: &mut u64, value: u64) {
        *hash ^= value;
        *hash = hash.wrapping_mul(0x100000001b3);
    }
    let mut hash = 0xcbf29ce484222325u64;
    for value in [stack.dyed, stack.potion, stack.firework] {
        match value {
            Some(value) => {
                mix(&mut hash, 1);
                mix(&mut hash, value as u32 as u64);
            }
            None => mix(&mut hash, 0),
        }
    }
    for (key, value) in &stack.block_state {
        mix(&mut hash, key.len() as u64);
        for byte in key.bytes() {
            mix(&mut hash, byte as u64);
        }
        mix(&mut hash, value.len() as u64);
        for byte in value.bytes() {
            mix(&mut hash, byte as u64);
        }
    }
    hash
}

/// 物品的稳定标识与组件哈希，用于写入格子数据。
pub fn stack_ref(def: u16) -> (&'static str, u64) {
    let data = get();
    let stack = &data.stacks[def as usize];
    (data.items[stack.item as usize].as_str(), variant_hash(stack))
}

fn lookup() -> &'static std::collections::HashMap<(&'static str, u64), u16> {
    static LOOKUP: OnceLock<std::collections::HashMap<(&'static str, u64), u16>> = OnceLock::new();
    LOOKUP.get_or_init(|| {
        let data = get();
        let mut map = std::collections::HashMap::new();
        for (index, stack) in data.stacks.iter().enumerate() {
            let id = data.items[stack.item as usize].as_str();
            map.entry((id, variant_hash(stack))).or_insert(index as u16);
        }
        map
    })
}

/// 由格子数据里的 id 与组件哈希找回物品定义；数据里已经不存在时返回 None。
pub fn find_stack(id: &str, variant: u64) -> Option<u16> {
    lookup().get(&(id, variant)).copied()
}

/// 创造格物品自带的词条；目前只有附魔书需要在取出时带上具体词条。
pub fn stack_enchantments(def: u16) -> &'static [Enchantment] {
    &get().stacks[def as usize].enchantments
}

/// 物品名字与其原版颜色（第一行的第一个色块）。
pub fn stack_label(def: u16, lang: usize) -> (String, u32) {
    let lines = &get().stacks[def as usize].tooltip[lang.min(1)];
    let Some(line) = lines.first() else {
        return (String::new(), 0xFFFFFF);
    };
    let text = line.iter().map(|run| run.text.as_str()).collect();
    let color = line.first().map(|run| run.color).unwrap_or(0xFFFFFF);
    (text, color)
}

#[derive(Clone)]
pub struct Stack {
    pub item: u16,
    pub max_stack: u16,
    pub glint: bool,
    pub dyed: Option<i32>,
    pub potion: Option<i32>,
    pub firework: Option<i32>,
    /// 附魔书的词条：创造数据只烘焙了提示文本，加载时按名称还原
    pub enchantments: Vec<Enchantment>,
    pub block_state: Vec<(String, String)>,
    /// `Equippable` 组件声明的装备槽位：0 头、1 胸、2 腿、3 脚、4 副手、5 身体。
    pub equip: Option<u8>,
    /// `Equippable` 的装备资源 id（如 `minecraft:iron`），用于护甲/鞘翅纹理。
    pub equip_asset: Option<String>,
    /// 悬停提示（属性行另存，悬停时追加在末尾）。
    pub tooltip: [Vec<TooltipLine>; 2],
    pub attributes: [Vec<TooltipLine>; 2],
    /// 高级提示（F3+H）追加的行：物品 id、组件数量、耐久等。
    pub advanced: [Vec<TooltipLine>; 2],
    pub search: [Vec<String>; 2],
    pub tags: Vec<u16>,
}

pub type TooltipLine = Vec<Run>;

#[derive(Clone)]
pub struct Run {
    pub text: String,
    /// 0xRRGGBB
    pub color: u32,
    pub flags: u8,
}

impl Run {
    pub const UNDERLINE: u8 = 4;
    pub const STRIKE: u8 = 8;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Top,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Category,
    Search,
    Hotbar,
    Inventory,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Background {
    Items,
    Search,
    Inventory,
}

pub struct Tab {
    pub title: [String; 2],
    pub row: Row,
    pub col: u8,
    pub right: bool,
    pub kind: Kind,
    pub scroll: bool,
    pub title_visible: bool,
    pub background: Background,
    pub icon: u16,
    pub items: Vec<u16>,
}

pub struct Data {
    pub stacks: Vec<Stack>,
    pub tabs: Vec<Tab>,
    pub search: Vec<u16>,
    /// 空白已保存快捷栏的 9 个锁定纸占位。
    pub hotbar: Vec<u16>,
    pub items: Vec<String>,
    pub tags: Vec<String>,
    pub bin_slot: [String; 2],
    search_keys: [Vec<Vec<String>>; 2],
    /// 每个物品栈所属的分类标签（不含搜索/快捷栏/背包页）。
    pub tabs_of_stack: Vec<Vec<u8>>,
}

impl Data {
    fn parse(raw: &str) -> Data {
        let raw: RawData = serde_json::from_str(raw).expect("creative data");
        let mut enchanted: Vec<Vec<Enchantment>> = raw
            .stacks
            .iter()
            .map(|stack| book_enchantments(&raw.items[stack.i as usize], &stack.te))
            .collect();
        let mut data = Data {
            stacks: raw
                .stacks
                .into_iter()
                .enumerate()
                .map(|(index, stack)| Stack {
                    item: stack.i,
                    max_stack: stack.m as u16,
                    glint: stack.g,
                    dyed: stack.dy,
                    potion: stack.po,
                    firework: stack.fw,
                    enchantments: std::mem::take(&mut enchanted[index]),
                    block_state: stack
                        .bs
                        .map(|values| values.into_iter().collect())
                        .unwrap_or_default(),
                    equip: stack.eq.as_deref().and_then(equip_slot),
                    equip_asset: stack.eqa,
                    tooltip: [runs(stack.te), runs(stack.tz)],
                    attributes: [
                        stack.ae.map(runs).unwrap_or_default(),
                        stack.az.map(runs).unwrap_or_default(),
                    ],
                    advanced: [
                        stack.axe.map(runs).unwrap_or_default(),
                        stack.axz.map(runs).unwrap_or_default(),
                    ],
                    search: [stack.se, stack.sz],
                    tags: stack.k.unwrap_or_default(),
                })
                .collect(),
            tabs: raw
                .tabs
                .into_iter()
                .map(|tab| Tab {
                    title: [tab.title.en, tab.title.zh],
                    row: if tab.row == "top" { Row::Top } else { Row::Bottom },
                    col: tab.col,
                    right: tab.right,
                    kind: match tab.kind.as_str() {
                        "search" => Kind::Search,
                        "hotbar" => Kind::Hotbar,
                        "inventory" => Kind::Inventory,
                        _ => Kind::Category,
                    },
                    scroll: tab.scroll,
                    title_visible: tab.title_visible,
                    background: match tab.background.as_str() {
                        "search" => Background::Search,
                        "inventory" => Background::Inventory,
                        _ => Background::Items,
                    },
                    icon: tab.icon,
                    items: tab.items,
                })
                .collect(),
            search: raw.search,
            hotbar: raw.hotbar,
            items: raw.items,
            tags: raw.tags,
            bin_slot: [raw.strings.bin_slot.en, raw.strings.bin_slot.zh],
            search_keys: [Vec::new(), Vec::new()],
            tabs_of_stack: Vec::new(),
        };
        data.build_index();
        data
    }

    fn build_index(&mut self) {
        for lang in 0..2 {
            let mut keys = Vec::with_capacity(self.stacks.len());
            for stack in &self.stacks {
                keys.push(
                    stack.search[lang]
                        .iter()
                        .map(|line| line.to_lowercase())
                        .collect(),
                );
            }
            self.search_keys[lang] = keys;
        }

        self.tabs_of_stack = vec![Vec::new(); self.stacks.len()];
        for (index, tab) in self.tabs.iter().enumerate() {
            if tab.kind != Kind::Category {
                continue;
            }
            for stack in &tab.items {
                let entry = &mut self.tabs_of_stack[*stack as usize];
                if !entry.contains(&(index as u8)) {
                    entry.push(index as u8);
                }
            }
        }
    }

    /// 标签页可见物品：分类/搜索页直接用导出列表（快捷栏页由 Screen 按已保存行拼出）。
    pub fn tab_items(&self, tab: usize) -> Vec<Option<u16>> {
        self.tabs[tab].items.iter().map(|index| Some(*index)).collect()
    }

    /// 搜索：空串返回搜索页完整列表；`#` 为标签搜索；其余按 tooltip 文本/物品 id 搜索。
    /// 返回命中的栈索引与（标签搜索时）命中的标签。
    pub fn search_items(&self, query: &str, lang: usize) -> (Vec<u16>, Vec<u16>) {
        if let Some(query) = query.strip_prefix('#') {
            return self.search_tags(query);
        }
        let query = query.to_lowercase();
        if query.is_empty() {
            return (self.search.clone(), Vec::new());
        }
        let mut hits = Vec::new();
        if let Some((namespace, path)) = query.split_once(':') {
            let namespace = namespace.trim();
            let path = path.trim();
            for &index in &self.search {
                let stack = &self.stacks[index as usize];
                let id = self.items[stack.item as usize]
                    .strip_prefix("minecraft:")
                    .unwrap_or(&self.items[stack.item as usize]);
                let ns = "minecraft";
                let path_matches = id.contains(path)
                    || self.search_keys[lang][index as usize]
                        .iter()
                        .any(|line| line.contains(path));
                if ns.contains(namespace) && path_matches {
                    hits.push(index);
                }
            }
        } else {
            for &index in &self.search {
                if self.search_keys[lang][index as usize]
                    .iter()
                    .any(|line| line.contains(&query))
                {
                    hits.push(index);
                }
            }
        }
        (hits, Vec::new())
    }

    fn search_tags(&self, query: &str) -> (Vec<u16>, Vec<u16>) {
        let query = query.to_lowercase();
        let (namespace, path) = match query.split_once(':') {
            Some((namespace, path)) => (namespace.trim(), path.trim()),
            None => ("", query.trim()),
        };
        let mut matched = Vec::new();
        for (index, tag) in self.tags.iter().enumerate() {
            let (tag_namespace, tag_path) = match tag.split_once(':') {
                Some((namespace, path)) => (namespace, path),
                None => ("minecraft", tag.as_str()),
            };
            let hit = if query.contains(':') {
                tag_namespace.contains(namespace) && tag_path.contains(path)
            } else {
                tag_path.contains(path)
            };
            if hit {
                matched.push(index as u16);
            }
        }
        let mut hits = Vec::new();
        for &index in &self.search {
            let stack = &self.stacks[index as usize];
            if stack.tags.iter().any(|tag| matched.contains(tag)) {
                hits.push(index);
            }
        }
        (hits, matched)
    }

    /// 悬停提示 + 属性行 + （可选）高级提示附加行。
    pub fn hover_tooltip(&self, stack: usize, lang: usize, advanced: bool) -> Vec<TooltipLine> {
        let stack = &self.stacks[stack];
        let mut lines = stack.tooltip[lang].clone();
        lines.extend(stack.attributes[lang].iter().cloned());
        if advanced {
            lines.extend(stack.advanced[lang].iter().cloned());
        }
        lines
    }
}

fn equip_slot(name: &str) -> Option<u8> {
    match name {
        "head" => Some(0),
        "chest" => Some(1),
        "legs" => Some(2),
        "feet" => Some(3),
        "offhand" => Some(4),
        "body" => Some(5),
        _ => None,
    }
}

fn runs(lines: Vec<Vec<(String, i64, u8)>>) -> Vec<TooltipLine> {
    lines
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|(text, color, flags)| Run {
                    text,
                    color: color as u32 & 0xFFFFFF,
                    flags,
                })
                .collect()
        })
        .collect()
}

/// 附魔书的具体词条只烘焙在提示文本里：按英文词条名还原附魔 id 与等级
fn book_enchantments(item: &str, tooltip: &[Vec<(String, i64, u8)>]) -> Vec<Enchantment> {
    if item != "minecraft:enchanted_book" {
        return Vec::new();
    }
    let data = crate::hud::inventory::enchant::data::get();
    tooltip
        .iter()
        .skip(1)
        .filter_map(|line| {
            let text: String = line.iter().map(|run| run.0.as_str()).collect();
            let (name, level) = match text.rsplit_once(' ') {
                Some((name, suffix)) => match level_of(suffix) {
                    Some(level) => (name, level),
                    None => (text.as_str(), 1),
                },
                None => (text.as_str(), 1),
            };
            let index = data.enchantments().iter().position(|info| info.en == name)?;
            Some(Enchantment {
                id: data.enchantment(index)?.id.clone(),
                level,
            })
        })
        .collect()
}

fn level_of(text: &str) -> Option<u16> {
    const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    if let Some(index) = ROMAN.iter().position(|token| *token == text) {
        return Some(index as u16 + 1);
    }
    text.parse::<u16>().ok().filter(|level| *level >= 2)
}

#[derive(Deserialize)]
struct RawData {
    items: Vec<String>,
    tags: Vec<String>,
    stacks: Vec<RawStack>,
    tabs: Vec<RawTab>,
    search: Vec<u16>,
    hotbar: Vec<u16>,
    strings: RawStrings,
}

#[derive(Deserialize)]
struct Localized {
    en: String,
    zh: String,
}

#[derive(Deserialize)]
struct RawStack {
    i: u16,
    m: u8,
    g: bool,
    #[serde(default)]
    eq: Option<String>,
    #[serde(default)]
    eqa: Option<String>,
    #[serde(default)]
    dy: Option<i32>,
    #[serde(default)]
    po: Option<i32>,
    #[serde(default)]
    fw: Option<i32>,
    #[serde(default)]
    bs: Option<std::collections::BTreeMap<String, String>>,
    te: Vec<Vec<(String, i64, u8)>>,
    tz: Vec<Vec<(String, i64, u8)>>,
    #[serde(default)]
    ae: Option<Vec<Vec<(String, i64, u8)>>>,
    #[serde(default)]
    az: Option<Vec<Vec<(String, i64, u8)>>>,
    #[serde(default)]
    axe: Option<Vec<Vec<(String, i64, u8)>>>,
    #[serde(default)]
    axz: Option<Vec<Vec<(String, i64, u8)>>>,
    se: Vec<String>,
    sz: Vec<String>,
    #[serde(default)]
    k: Option<Vec<u16>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTab {
    title: Localized,
    row: String,
    col: u8,
    right: bool,
    kind: String,
    scroll: bool,
    title_visible: bool,
    background: String,
    icon: u16,
    items: Vec<u16>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStrings {
    bin_slot: Localized,
}


