//! 原版配方：合成、烹饪、切石、锻造、酿造及特殊合成，数据由 tools/minecraft/recipes.mjs 导出

mod special;

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::hud::creative::data;
use crate::hud::item::menu::ItemStack;
use crate::slots::Components;

static DATA: OnceLock<Data> = OnceLock::new();

pub fn get() -> &'static Data {
    DATA.get_or_init(|| Data::parse(include_str!("../data/recipes.json")))
}

/// 合成入口：特殊配方优先，其次数据配方
pub fn craft(cells: &[Option<&ItemStack>], width: usize) -> Option<Crafted> {
    Data::craft(cells, width)
}

/// 一次合成的结果与消耗的格子掩码
pub struct Crafted {
    pub result: ItemStack,
    pub used: u16,
}

/// 合成格视图
pub(super) struct Grid<'a> {
    pub cells: &'a [Option<&'a ItemStack>],
    pub width: usize,
}

impl Grid<'_> {
    pub fn height(&self) -> usize {
        self.cells.len() / self.width.max(1)
    }

    pub fn cell(&self, x: usize, y: usize) -> Option<&ItemStack> {
        self.cells.get(x + y * self.width).copied().flatten()
    }

    pub fn filled(&self) -> Vec<(usize, &ItemStack)> {
        self.cells
            .iter()
            .enumerate()
            .filter_map(|(index, cell)| cell.map(|stack| (index, stack)))
            .collect()
    }
}

pub struct Data {
    ingredients: Vec<Vec<u16>>,
    recipes: Vec<Recipe>,
    defaults: HashMap<&'static str, u16>,
    /// 每种物品的默认堆叠，合成书的页签与幽灵配方显示用
    item_stacks: Vec<Option<u16>>,
    pub cooking: Vec<Cooking>,
    pub cutting: Vec<Cutting>,
    pub transforms: Vec<Transform>,
    pub trims: Vec<TrimRecipe>,
    pub brewing: Vec<Brewing>,
    pub map_cloning: Option<(u16, u16)>,
    pub dye: Vec<DyeRecipe>,
    pub imbue: Vec<ImbueRecipe>,
    pub decorated: Option<u16>,
    pub dyes: Vec<DyeColor>,
    dye_names: HashMap<String, usize>,
    potion_defs: HashMap<String, Vec<u16>>,
    potion_of_def: HashMap<u16, (String, usize)>,
    fuels: HashMap<String, u16>,
    banners: HashMap<String, Vec<String>>,
    base_patterns: Vec<String>,
}

pub struct Recipe {
    pub result: u16,
    pub count: u16,
    pub components: Option<Components>,
    /// 合成书页签：0 建筑、1 装备、2 杂项、3 红石
    pub category: u8,
    /// 合成书分组键，空表示单独成组
    pub group: String,
    kind: Kind,
}

/// 合成书展示用的配方形状
pub enum Shape<'a> {
    Shaped {
        width: usize,
        height: usize,
        cells: &'a [Option<u16>],
        symmetrical: bool,
    },
    Shapeless(&'a [u16]),
}

pub struct Cooking {
    pub kind: u8,
    pub ingredient: u16,
    pub result: u16,
    pub count: u16,
    pub time: u16,
}

pub struct Cutting {
    pub ingredient: u16,
    pub result: u16,
    pub count: u16,
}

pub struct Transform {
    pub template: u16,
    pub base: u16,
    pub addition: u16,
    pub result: u16,
}

pub struct TrimRecipe {
    pub template: u16,
    pub base: u16,
    pub addition: u16,
    pub pattern: String,
}

pub struct Brewing {
    pub input: u16,
    pub input_potion: usize,
    pub reagent: u16,
    pub output: String,
    pub output_potion: usize,
}

pub struct DyeRecipe {
    pub target: u16,
    pub dye: u16,
    pub result: u16,
}

pub struct ImbueRecipe {
    pub source: u16,
    pub material: u16,
    pub result: u16,
    pub count: u16,
}

pub struct DyeColor {
    pub name: String,
    pub firework: u32,
    pub diffuse: u32,
}

enum Kind {
    Shaped {
        width: usize,
        height: usize,
        cells: Vec<Option<u16>>,
        symmetrical: bool,
    },
    Shapeless(Vec<u16>),
    Transmute {
        input: u16,
        material: u16,
    },
}

impl Recipe {
    pub fn shape(&self) -> Option<Shape<'_>> {
        match &self.kind {
            Kind::Shaped {
                width,
                height,
                cells,
                symmetrical,
            } => Some(Shape::Shaped {
                width: *width,
                height: *height,
                cells,
                symmetrical: *symmetrical,
            }),
            Kind::Shapeless(items) => Some(Shape::Shapeless(items)),
            Kind::Transmute { .. } => None,
        }
    }
}

impl Data {
    pub fn accepts(&self, ingredient: u16, stack: &ItemStack) -> bool {
        let item = data::get().stacks[stack.def as usize].item;
        self.ingredients[ingredient as usize].contains(&item)
    }

    pub fn accepts_item(&self, ingredient: u16, def: u16) -> bool {
        self.accepts(ingredient, &ItemStack::new(def, 1))
    }

    /// 先试特殊合成，再匹配数据配方
    pub fn craft(cells: &[Option<&ItemStack>], width: usize) -> Option<Crafted> {
        if cells.is_empty() || width == 0 {
            return None;
        }
        let grid = Grid { cells, width };
        if let Some(found) = special::craft(&grid) {
            return Some(found);
        }
        let (recipe, used) = get().find_recipe(cells, width)?;
        Some(Crafted {
            result: ItemStack {
                components: recipe.components.clone().map(Box::new),
                ..ItemStack::new(recipe.result, recipe.count)
            },
            used,
        })
    }

    /// 在 `width` 列的网格里找第一条命中的配方；空格用 None
    fn find_recipe(
        &'static self,
        grid: &[Option<&ItemStack>],
        width: usize,
    ) -> Option<(&'static Recipe, u16)> {
        if width == 0 {
            return None;
        }
        let filled: Vec<usize> = grid
            .iter()
            .enumerate()
            .filter_map(|(index, cell)| cell.map(|_| index))
            .collect();
        if filled.is_empty() {
            return None;
        }
        let left = filled.iter().map(|index| index % width).min()?;
        let top = filled.iter().map(|index| index / width).min()?;
        let used_width = filled.iter().map(|index| index % width).max()? - left + 1;
        let used_height = filled.iter().map(|index| index / width).max()? - top + 1;
        for recipe in &self.recipes {
            let used = match &recipe.kind {
                Kind::Shaped {
                    width: pattern_width,
                    height,
                    cells,
                    symmetrical,
                } => {
                    if *pattern_width != used_width || *height != used_height {
                        continue;
                    }
                    let direct = self.shape(
                        grid,
                        width,
                        left,
                        top,
                        *pattern_width,
                        *height,
                        cells,
                        false,
                    );
                    let mirror = (!symmetrical)
                        .then(|| {
                            self.shape(grid, width, left, top, *pattern_width, *height, cells, true)
                        })
                        .flatten();
                    match direct.or(mirror) {
                        Some(mask) => mask,
                        None => continue,
                    }
                }
                Kind::Shapeless(ingredients) => {
                    if ingredients.len() != filled.len() {
                        continue;
                    }
                    match self.separate(grid, ingredients, 0, 0) {
                        Some(mask) => mask,
                        None => continue,
                    }
                }
                Kind::Transmute { input, material } => {
                    if filled.len() != 2 {
                        continue;
                    }
                    let first = grid[filled[0]].expect("filled");
                    let second = grid[filled[1]].expect("filled");
                    let direct = self.accepts(*input, first) && self.accepts(*material, second);
                    let swapped = self.accepts(*input, second) && self.accepts(*material, first);
                    if !direct && !swapped {
                        continue;
                    }
                    (1 << filled[0]) | (1 << filled[1])
                }
            };
            return Some((recipe, used));
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn shape(
        &self,
        grid: &[Option<&ItemStack>],
        grid_width: usize,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        cells: &[Option<u16>],
        mirror: bool,
    ) -> Option<u16> {
        let mut used = 0;
        for row in 0..height {
            for col in 0..width {
                let cell = &cells[row * width + if mirror { width - col - 1 } else { col }];
                let index = (top + row) * grid_width + left + col;
                match (cell, grid[index]) {
                    (None, None) => {}
                    (Some(ingredient), Some(stack)) if self.accepts(*ingredient, stack) => {
                        used |= 1 << index;
                    }
                    _ => return None,
                }
            }
        }
        Some(used)
    }

    fn separate(
        &self,
        grid: &[Option<&ItemStack>],
        ingredients: &[u16],
        next: usize,
        used: u16,
    ) -> Option<u16> {
        if next == ingredients.len() {
            return Some(used);
        }
        for (slot, cell) in grid.iter().enumerate() {
            if used & (1 << slot) != 0 {
                continue;
            }
            let Some(stack) = cell else { continue };
            if !self.accepts(ingredients[next], stack) {
                continue;
            }
            if let Some(mask) = self.separate(grid, ingredients, next + 1, used | (1 << slot)) {
                return Some(mask);
            }
        }
        None
    }
}

impl Data {
    pub fn item_of(def: u16) -> u16 {
        data::get().stacks[def as usize].item
    }

    pub fn id_of(def: u16) -> &'static str {
        let creative = data::get();
        creative.items[creative.stacks[def as usize].item as usize].as_str()
    }

    pub fn default_stack(&self, id: &str) -> Option<u16> {
        self.defaults.get(id).copied()
    }

    pub fn recipes(&self) -> &[Recipe] {
        &self.recipes
    }

    pub fn ingredient_items(&self, index: u16) -> &[u16] {
        self.ingredients
            .get(index as usize)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn stack_of_item(&self, item: u16) -> Option<u16> {
        self.item_stacks.get(item as usize).copied().flatten()
    }

    pub fn dye_item(&self, id: &str) -> Option<&DyeColor> {
        let name = id.strip_prefix("minecraft:")?.strip_suffix("_dye")?;
        self.dye_name(name)
    }

    pub fn dye_name(&self, name: &str) -> Option<&DyeColor> {
        self.dye_names.get(name).map(|index| &self.dyes[*index])
    }

    pub fn fuel(&self, def: u16) -> Option<u16> {
        self.fuels.get(Self::id_of(def)).copied()
    }

    /// 药水槽物品对应的药水 id 序号与基础物品 id
    pub fn potion(&self, def: u16) -> Option<(usize, &str)> {
        self.potion_of_def
            .get(&def)
            .map(|(base, index)| (*index, base.as_str()))
    }

    pub fn potion_def(&self, base: &str, index: usize) -> Option<u16> {
        self.potion_defs.get(base)?.get(index).copied()
    }

    pub fn patterns(&self, def: u16) -> Option<&[String]> {
        self.banners.get(Self::id_of(def)).map(Vec::as_slice)
    }

    pub fn base_patterns(&self) -> &[String] {
        &self.base_patterns
    }

    pub fn brew_for(&self, input: u16, reagent: u16) -> Option<&Brewing> {
        let (potion, _) = self.potion(input)?;
        self.brewing.iter().find(|recipe| {
            recipe.input_potion == potion
                && Self::item_of(input) == recipe.input
                && self.accepts_item(recipe.reagent, reagent)
        })
    }

    pub fn cooking_at(&self, kind: u8, def: u16) -> Option<&Cooking> {
        self.cooking
            .iter()
            .find(|recipe| recipe.kind == kind && self.accepts_item(recipe.ingredient, def))
    }

    pub fn cutting_for(&self, def: u16) -> Vec<&Cutting> {
        self.cutting
            .iter()
            .filter(|recipe| self.accepts_item(recipe.ingredient, def))
            .collect()
    }

    pub fn transform_for(&self, template: u16, base: u16, addition: u16) -> Option<&Transform> {
        self.transforms.iter().find(|recipe| {
            self.accepts_item(recipe.template, template)
                && self.accepts_item(recipe.base, base)
                && self.accepts_item(recipe.addition, addition)
        })
    }

    pub fn trim_for(&self, template: u16, base: u16, addition: u16) -> Option<&TrimRecipe> {
        self.trims.iter().find(|recipe| {
            self.accepts_item(recipe.template, template)
                && self.accepts_item(recipe.base, base)
                && self.accepts_item(recipe.addition, addition)
        })
    }
}

impl Data {
    fn parse(raw: &str) -> Data {
        let raw: Raw = serde_json::from_str(raw).expect("recipe data");
        let creative = data::get();
        let mut registry = HashMap::new();
        for (index, id) in creative.items.iter().enumerate() {
            registry.insert(id.as_str(), index as u16);
        }
        let mut defaults: HashMap<&str, u16> = HashMap::new();
        for (def, stack) in creative.stacks.iter().enumerate() {
            let id = creative.items[stack.item as usize].as_str();
            match defaults.entry(id) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(def as u16);
                }
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    if plain(stack) && !plain(&creative.stacks[*entry.get() as usize]) {
                        entry.insert(def as u16);
                    }
                }
            }
        }
        let mut item_stacks: Vec<Option<u16>> = vec![None; creative.items.len()];
        for (def, stack) in creative.stacks.iter().enumerate() {
            let item = stack.item as usize;
            if item_stacks[item].is_none()
                || plain(stack) && !plain(&creative.stacks[item_stacks[item].unwrap() as usize])
            {
                item_stacks[item] = Some(def as u16);
            }
        }

        let mut ingredients = Vec::with_capacity(raw.ingredients.len());
        let mut valid = Vec::with_capacity(raw.ingredients.len());
        for list in &raw.ingredients {
            let resolved: Vec<u16> = list
                .iter()
                .filter_map(|index| raw.items.get(*index as usize))
                .filter_map(|id| registry.get(id.as_str()).copied())
                .collect();
            valid.push(resolved.len() == list.len());
            ingredients.push(resolved);
        }

        let mut recipes = Vec::new();
        for shaped in raw.shaped {
            let Some(result) = result_of(&raw.items, &defaults, shaped.r) else {
                continue;
            };
            let Some(width) = shaped.p.first().map(|row| row.chars().count()) else {
                continue;
            };
            if shaped.p.iter().any(|row| row.chars().count() != width) {
                continue;
            }
            let height = shaped.p.len();
            let key: HashMap<char, u16> = shaped
                .k
                .iter()
                .filter_map(|(symbol, index)| Some((symbol.chars().next()?, *index)))
                .collect();
            let mut cells = Vec::with_capacity(width * height);
            for row in &shaped.p {
                for symbol in row.chars() {
                    if symbol == ' ' {
                        cells.push(None);
                        continue;
                    }
                    let Some(index) = key.get(&symbol).copied() else {
                        cells.clear();
                        break;
                    };
                    if valid.get(index as usize) != Some(&true) {
                        cells.clear();
                        break;
                    }
                    cells.push(Some(index));
                }
                if cells.is_empty() {
                    break;
                }
            }
            if cells.is_empty() {
                continue;
            }
            let symmetrical = (0..width).all(|col| {
                (0..height)
                    .all(|row| cells[row * width + col] == cells[row * width + width - col - 1])
            });
            recipes.push(Recipe {
                result,
                count: shaped.c.max(1),
                components: components_of(shaped.x),
                category: shaped.t.min(3),
                group: shaped.q,
                kind: Kind::Shaped {
                    width,
                    height,
                    cells,
                    symmetrical,
                },
            });
        }
        for shapeless in raw.shapeless {
            let Some(result) = result_of(&raw.items, &defaults, shapeless.r) else {
                continue;
            };
            if shapeless.g.is_empty()
                || shapeless
                    .g
                    .iter()
                    .any(|index| valid.get(*index as usize) != Some(&true))
            {
                continue;
            }
            recipes.push(Recipe {
                result,
                count: shapeless.c.max(1),
                components: components_of(shapeless.x),
                category: shapeless.t.min(3),
                group: shapeless.q,
                kind: Kind::Shapeless(shapeless.g),
            });
        }
        for transmute in raw.transmute {
            let Some(result) = result_of(&raw.items, &defaults, transmute.r) else {
                continue;
            };
            if valid.get(transmute.i as usize) != Some(&true)
                || valid.get(transmute.m as usize) != Some(&true)
            {
                continue;
            }
            recipes.push(Recipe {
                result,
                count: 1,
                components: None,
                category: 2,
                group: String::new(),
                kind: Kind::Transmute {
                    input: transmute.i,
                    material: transmute.m,
                },
            });
        }
        let def_of = |index: u16| -> Option<u16> {
            raw.items
                .get(index as usize)
                .and_then(|id| defaults.get(id.as_str()).copied())
        };

        let mut cooking = Vec::new();
        for (kind, ingredient, result, count, time) in raw.cooking {
            if valid.get(ingredient as usize) != Some(&true) {
                continue;
            }
            let Some(result) = def_of(result) else {
                continue;
            };
            cooking.push(Cooking {
                kind,
                ingredient,
                result,
                count,
                time,
            });
        }

        let mut cutting = Vec::new();
        for (ingredient, result, count) in raw.cutting {
            if valid.get(ingredient as usize) != Some(&true) {
                continue;
            }
            let Some(result) = def_of(result) else {
                continue;
            };
            cutting.push(Cutting {
                ingredient,
                result,
                count,
            });
        }

        let mut transforms = Vec::new();
        for (template, base, addition, result) in raw.transform {
            if valid.get(template as usize) != Some(&true)
                || valid.get(base as usize) != Some(&true)
                || valid.get(addition as usize) != Some(&true)
            {
                continue;
            }
            let Some(result) = def_of(result) else {
                continue;
            };
            transforms.push(Transform {
                template,
                base,
                addition,
                result,
            });
        }

        let trims = raw
            .trim
            .into_iter()
            .filter(|(template, base, addition, _)| {
                valid.get(*template as usize) == Some(&true)
                    && valid.get(*base as usize) == Some(&true)
                    && valid.get(*addition as usize) == Some(&true)
            })
            .map(|(template, base, addition, pattern)| TrimRecipe {
                template,
                base,
                addition,
                pattern,
            })
            .collect();

        let potion_ids: HashMap<String, usize> = raw
            .potions
            .iter()
            .enumerate()
            .map(|(index, id)| (id.clone(), index))
            .collect();
        let mut potion_defs = HashMap::new();
        let mut potion_of_def = HashMap::new();
        for base in [
            "minecraft:potion",
            "minecraft:splash_potion",
            "minecraft:lingering_potion",
            "minecraft:tipped_arrow",
        ] {
            let list: Vec<u16> = creative
                .stacks
                .iter()
                .enumerate()
                .filter(|(_, stack)| creative.items[stack.item as usize] == base)
                .map(|(index, _)| index as u16)
                .collect();
            if list.is_empty() {
                continue;
            }
            for (index, def) in list.iter().enumerate() {
                if index < raw.potions.len() {
                    potion_of_def.insert(*def, (base.to_string(), index));
                }
            }
            potion_defs.insert(
                base.to_string(),
                list.iter().copied().take(raw.potions.len()).collect(),
            );
        }

        let mut brewing = Vec::new();
        for (input, input_potion, reagent, output, output_potion) in raw.brewing {
            let Some(input) = raw
                .items
                .get(input as usize)
                .and_then(|id| registry.get(id.as_str()))
            else {
                continue;
            };
            let Some(output) = raw.items.get(output as usize) else {
                continue;
            };
            let (Some(input_index), Some(output_index)) = (
                potion_ids.get(&input_potion),
                potion_ids.get(&output_potion),
            ) else {
                continue;
            };
            if valid.get(reagent as usize) != Some(&true) {
                continue;
            }
            brewing.push(Brewing {
                input: *input,
                input_potion: *input_index,
                reagent,
                output: output.clone(),
                output_potion: *output_index,
            });
        }

        let dye = raw
            .dye
            .into_iter()
            .filter(|(target, material, _)| {
                valid.get(*target as usize) == Some(&true)
                    && valid.get(*material as usize) == Some(&true)
            })
            .filter_map(|(target, material, result)| {
                Some(DyeRecipe {
                    target,
                    dye: material,
                    result: def_of(result)?,
                })
            })
            .collect();

        let imbue = raw
            .imbue
            .into_iter()
            .filter(|recipe| {
                valid.get(recipe.s as usize) == Some(&true)
                    && valid.get(recipe.m as usize) == Some(&true)
            })
            .filter_map(|recipe| {
                Some(ImbueRecipe {
                    source: recipe.s,
                    material: recipe.m,
                    result: def_of(recipe.r)?,
                    count: recipe.c.max(1),
                })
            })
            .collect();

        let decorated = raw
            .decorated
            .first()
            .copied()
            .filter(|ingredient| valid.get(*ingredient as usize) == Some(&true));
        let map_cloning = raw
            .map_cloning
            .first()
            .copied()
            .filter(|(input, material)| {
                valid.get(*input as usize) == Some(&true)
                    && valid.get(*material as usize) == Some(&true)
            });

        let dyes: Vec<DyeColor> = raw
            .dyes
            .into_iter()
            .map(|(name, firework, diffuse)| DyeColor {
                name,
                firework,
                diffuse,
            })
            .collect();
        let dye_names = dyes
            .iter()
            .enumerate()
            .map(|(index, color)| (color.name.clone(), index))
            .collect();

        Data {
            ingredients,
            recipes,
            defaults,
            item_stacks,
            cooking,
            cutting,
            transforms,
            trims,
            brewing,
            map_cloning,
            dye,
            imbue,
            decorated,
            dyes,
            dye_names,
            potion_defs,
            potion_of_def,
            fuels: raw.fuels,
            banners: raw.banners,
            base_patterns: raw.base_patterns,
        }
    }
}

fn components_of(raw: Option<RawComponents>) -> Option<Components> {
    let raw = raw?;
    Some(Components {
        effects: raw
            .effects
            .into_iter()
            .map(|effect| crate::slots::Effect {
                id: effect.id,
                duration: effect.duration,
            })
            .collect(),
        ..Components::default()
    })
}

fn plain(stack: &data::Stack) -> bool {
    stack.dyed.is_none()
        && stack.potion.is_none()
        && stack.firework.is_none()
        && stack.block_state.is_empty()
}

fn result_of(items: &[String], defaults: &HashMap<&str, u16>, index: u16) -> Option<u16> {
    let id = items.get(index as usize)?;
    defaults.get(id.as_str()).copied()
}

#[derive(Deserialize)]
struct Raw {
    items: Vec<String>,
    ingredients: Vec<Vec<u16>>,
    #[serde(default)]
    shaped: Vec<RawShaped>,
    #[serde(default)]
    shapeless: Vec<RawShapeless>,
    #[serde(default)]
    transmute: Vec<RawTransmute>,
    #[serde(default)]
    dye: Vec<(u16, u16, u16)>,
    #[serde(default)]
    imbue: Vec<RawImbue>,
    #[serde(default)]
    decorated: Vec<u16>,
    #[serde(default)]
    cooking: Vec<(u8, u16, u16, u16, u16)>,
    #[serde(default)]
    cutting: Vec<(u16, u16, u16)>,
    #[serde(default)]
    transform: Vec<(u16, u16, u16, u16)>,
    #[serde(default)]
    trim: Vec<(u16, u16, u16, String)>,
    #[serde(default)]
    brewing: Vec<(u16, String, u16, u16, String)>,
    #[serde(default)]
    map_cloning: Vec<(u16, u16)>,
    #[serde(default)]
    dyes: Vec<(String, u32, u32)>,
    #[serde(default)]
    potions: Vec<String>,
    #[serde(default)]
    fuels: HashMap<String, u16>,
    #[serde(default)]
    banners: HashMap<String, Vec<String>>,
    #[serde(default)]
    base_patterns: Vec<String>,
}

#[derive(Deserialize)]
struct RawImbue {
    s: u16,
    m: u16,
    r: u16,
    #[serde(default = "one")]
    c: u16,
}

#[derive(Deserialize)]
struct RawComponents {
    #[serde(default)]
    effects: Vec<RawEffect>,
}

#[derive(Deserialize)]
struct RawEffect {
    id: String,
    duration: u32,
}

#[derive(Deserialize)]
struct RawShaped {
    p: Vec<String>,
    k: HashMap<String, u16>,
    r: u16,
    #[serde(default = "one")]
    c: u16,
    #[serde(default = "misc")]
    t: u8,
    #[serde(default)]
    q: String,
    #[serde(default)]
    x: Option<RawComponents>,
}

#[derive(Deserialize)]
struct RawShapeless {
    g: Vec<u16>,
    r: u16,
    #[serde(default = "one")]
    c: u16,
    #[serde(default = "misc")]
    t: u8,
    #[serde(default)]
    q: String,
    #[serde(default)]
    x: Option<RawComponents>,
}

#[derive(Deserialize)]
struct RawTransmute {
    i: u16,
    m: u16,
    r: u16,
}

fn one() -> u16 {
    1
}

fn misc() -> u8 {
    2
}
