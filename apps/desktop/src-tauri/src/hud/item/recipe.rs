//! 原版合成配方：有序、无序与转化，数据由 tools/minecraft/recipes.mjs 导出

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::hud::creative::data;
use crate::hud::item::menu::ItemStack;

static DATA: OnceLock<Data> = OnceLock::new();

pub fn get() -> &'static Data {
    DATA.get_or_init(|| Data::parse(include_str!("data/recipes.json")))
}

pub struct Data {
    ingredients: Vec<Vec<u16>>,
    recipes: Vec<Recipe>,
}

pub struct Recipe {
    pub result: u16,
    pub count: u16,
    kind: Kind,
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

/// 命中的配方与消耗的格子掩码
pub struct Found {
    pub recipe: &'static Recipe,
    pub used: u16,
}

impl Data {
    fn accepts(&self, ingredient: u16, stack: &ItemStack) -> bool {
        let item = data::get().stacks[stack.def as usize].item;
        self.ingredients[ingredient as usize].contains(&item)
    }

    /// 在 `width` 列的网格里找第一条命中的配方；空格用 None
    pub fn find(&'static self, grid: &[Option<&ItemStack>], width: usize) -> Option<Found> {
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
            return Some(Found { recipe, used });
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
                kind: Kind::Transmute {
                    input: transmute.i,
                    material: transmute.m,
                },
            });
        }
        Data {
            ingredients,
            recipes,
        }
    }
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
}

#[derive(Deserialize)]
struct RawShaped {
    p: Vec<String>,
    k: HashMap<String, u16>,
    r: u16,
    #[serde(default = "one")]
    c: u16,
}

#[derive(Deserialize)]
struct RawShapeless {
    g: Vec<u16>,
    r: u16,
    #[serde(default = "one")]
    c: u16,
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
