//! 合成书材料判定与放置：复刻 StackedContents 选择与 ServerPlaceRecipe 摆放

use std::collections::HashMap;

use super::State;
use crate::hud::item::menu::ItemStack;
use crate::hud::item::recipe::{self, Shape};
use crate::slots::{self, SlotItem};

/// 背包与合成格里的可用物品数量，键为创造物品索引
pub(super) struct Available {
    counts: HashMap<u16, u32>,
}

const GRID_PREFIX: &str = "craft_";
const INVENTORY: [&str; 5] = ["helmet", "chestplate", "leggings", "boots", "offhand"];

fn usable(slot: &SlotItem) -> Option<(u16, u32)> {
    let SlotItem::Item {
        count,
        damage,
        enchantments,
        name,
        ..
    } = slot
    else {
        return None;
    };
    if *damage > 0 || !enchantments.is_empty() || name.is_some() || *count == 0 {
        return None;
    }
    let (def, _) = crate::hud::items::stack(slot)?;
    Some((recipe::Data::item_of(def), *count as u32))
}

/// 合成书可用的物品：快捷栏、主背包、护甲、副手与合成格
pub(super) fn available(state: &State) -> Available {
    let scope = state.config.scope();
    let mut counts = HashMap::new();
    for slot in &state.layout.slots {
        let id = slot.id.as_str();
        let use_slot = id.starts_with("hotbar_")
            || id.starts_with("inventory_")
            || id.starts_with(GRID_PREFIX)
            || INVENTORY.contains(&id);
        if !use_slot {
            continue;
        }
        if let Some((item, count)) = slots::get(&scope, id).as_ref().and_then(usable) {
            *counts.entry(item).or_insert(0) += count;
        }
    }
    Available { counts }
}

/// 配方需要的原料索引与出现次数
fn needs(recipe: &recipe::Recipe) -> Vec<(u16, u32)> {
    let mut list: Vec<(u16, u32)> = Vec::new();
    let mut push = |ingredient: u16| match list.iter_mut().find(|entry| entry.0 == ingredient) {
        Some(entry) => entry.1 += 1,
        None => list.push((ingredient, 1)),
    };
    match recipe.shape() {
        Some(Shape::Shaped { cells, .. }) => {
            for cell in cells.iter().flatten() {
                push(*cell);
            }
        }
        Some(Shape::Shapeless(items)) => {
            for item in items {
                push(*item);
            }
        }
        None => {}
    }
    list
}

fn pick(
    needs: &[(u16, u32)],
    next: usize,
    amount: u32,
    counts: &mut HashMap<u16, u32>,
    chosen: &mut Vec<(u16, u16)>,
) -> bool {
    if next == needs.len() {
        return true;
    }
    let (ingredient, occurrences) = needs[next];
    let want = amount.saturating_mul(occurrences);
    if want == 0 {
        return false;
    }
    let items = recipe::get().ingredient_items(ingredient);
    for item in items {
        let Some(available) = counts.get(item).copied() else {
            continue;
        };
        if available < want {
            continue;
        }
        counts.insert(*item, available - want);
        chosen.push((ingredient, *item));
        if pick(needs, next + 1, amount, counts, chosen) {
            return true;
        }
        chosen.pop();
        counts.insert(*item, available);
    }
    false
}

fn choose(needs: &[(u16, u32)], amount: u32, available: &Available) -> Option<HashMap<u16, u16>> {
    if amount == 0 {
        return None;
    }
    let mut counts = available.counts.clone();
    let mut chosen = Vec::new();
    if !pick(needs, 0, amount, &mut counts, &mut chosen) {
        return None;
    }
    Some(chosen.into_iter().collect())
}

pub(super) fn can_craft(recipe: &recipe::Recipe, available: &Available) -> bool {
    choose(&needs(recipe), 1, available).is_some()
}

/// 原版 `getBiggestCraftableStack`：按每种原料可接受的总数取上界再二分
fn biggest(recipe: &recipe::Recipe, available: &Available) -> u32 {
    let needs = needs(recipe);
    let mut upper = u32::MAX;
    for (ingredient, occurrences) in &needs {
        let total: u32 = recipe::get()
            .ingredient_items(*ingredient)
            .iter()
            .map(|item| available.counts.get(item).copied().unwrap_or(0))
            .sum();
        upper = upper.min(total / (*occurrences).max(1));
    }
    if upper == u32::MAX {
        return 0;
    }
    let (mut low, mut high) = (0, upper);
    while low < high {
        let middle = (low + high + 1) / 2;
        if choose(&needs, middle, available).is_some() {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

fn grid(state: &State) -> Option<(Vec<String>, usize)> {
    super::super::recipe::crafting::grid_slots(state)
}

fn contents(
    state: &State,
    ids: impl IntoIterator<Item = String>,
) -> Vec<(String, Option<SlotItem>)> {
    let scope = state.config.scope();
    ids.into_iter()
        .map(|id| {
            let item = slots::get(&scope, &id);
            (id, item)
        })
        .collect()
}

fn sources(state: &State) -> Vec<String> {
    state
        .layout
        .slots
        .iter()
        .filter(|slot| {
            let id = slot.id.as_str();
            id.starts_with("hotbar_") || id.starts_with("inventory_") || INVENTORY.contains(&id)
        })
        .map(|slot| slot.id.clone())
        .collect()
}

fn accepts(ingredient: u16, content: &SlotItem) -> bool {
    let SlotItem::Item { .. } = content else {
        return false;
    };
    let Some((def, _)) = crate::hud::items::stack(content) else {
        return false;
    };
    recipe::get().accepts_item(ingredient, def)
}

/// 网格当前是否已经摆好这条配方（忽略位置与镜像，与原版 matches 一致）
fn matches(recipe: &recipe::Recipe, grid: &[Option<SlotItem>], width: usize) -> bool {
    let Some(shape) = recipe.shape() else {
        return false;
    };
    let filled: Vec<usize> = grid
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| cell.as_ref().map(|_| index))
        .collect();
    match shape {
        Shape::Shaped {
            cells,
            width: rw,
            height: rh,
            symmetrical,
        } => {
            if filled.is_empty() || rw > width || rh > grid.len() / width.max(1) {
                return false;
            }
            let left = filled.iter().map(|index| index % width).min().unwrap();
            let top = filled.iter().map(|index| index / width).min().unwrap();
            let used_w = filled.iter().map(|index| index % width).max().unwrap() - left + 1;
            let used_h = filled.iter().map(|index| index / width).max().unwrap() - top + 1;
            if used_w != rw || used_h != rh {
                return false;
            }
            let check = |flip: bool| {
                (0..rh).all(|y| {
                    (0..rw).all(|x| {
                        let cell = cells[y * rw + if flip { rw - x - 1 } else { x }];
                        let index = (top + y) * width + left + x;
                        let target = grid.get(index).and_then(Option::as_ref);
                        match (cell, target) {
                            (None, None) => true,
                            (Some(ingredient), Some(item)) => accepts(ingredient, item),
                            _ => false,
                        }
                    })
                })
            };
            check(false) || (!symmetrical && check(true))
        }
        Shape::Shapeless(items) => {
            if items.len() != filled.len() {
                return false;
            }
            let mut used = vec![false; filled.len()];
            fn separate(
                items: &[u16],
                contents: &[&SlotItem],
                next: usize,
                used: &mut [bool],
            ) -> bool {
                if next == items.len() {
                    return true;
                }
                for (index, item) in contents.iter().enumerate() {
                    if used[index] || !accepts(items[next], item) {
                        continue;
                    }
                    used[index] = true;
                    if separate(items, contents, next + 1, used) {
                        return true;
                    }
                    used[index] = false;
                }
                false
            }
            let refs: Vec<&SlotItem> = filled
                .iter()
                .filter_map(|index| grid[*index].as_ref())
                .collect();
            separate(items, &refs, 0, &mut used)
        }
    }
}

/// 原版 PlaceRecipeHelper：小图案在网格里居中
pub(crate) fn placements(recipe: &recipe::Recipe, width: usize, height: usize) -> Vec<Option<u16>> {
    let mut out = vec![None; width * height];
    match recipe.shape() {
        Some(Shape::Shaped {
            width: rw,
            height: rh,
            cells,
            ..
        }) => place_shaped(&mut out, width, height, rw, rh, cells),
        Some(Shape::Shapeless(items)) => {
            for (index, ingredient) in items.iter().enumerate().take(out.len()) {
                out[index] = Some(*ingredient);
            }
        }
        None => {}
    }
    out
}

fn place_shaped(
    out: &mut [Option<u16>],
    width: usize,
    height: usize,
    rw: usize,
    rh: usize,
    cells: &[Option<u16>],
) {
    let mut at = 0usize;
    let mut index = 0usize;
    let mut y = 0usize;
    while y < height {
        let centered = (rh as f32) < height as f32 / 2.0;
        let start = (height as f32 / 2.0 - rh as f32 / 2.0).floor() as usize;
        if centered && start > y {
            index += width;
            y += 2;
            continue;
        }
        let mut x = 0usize;
        while x < width {
            if at >= cells.len() {
                return;
            }
            let centered_x = (rw as f32) < width as f32 / 2.0;
            let start_x = (width as f32 / 2.0 - rw as f32 / 2.0).floor() as usize;
            let mut total = rw;
            let mut add = x < rw;
            if centered_x {
                total = start_x + rw;
                add = start_x <= x && x < start_x + rw;
            }
            if add {
                out[index] = cells[at];
                at += 1;
            } else if total == x {
                index += width - x;
                break;
            }
            index += 1;
            x += 1;
        }
        y += 1;
    }
}

struct Sim {
    slots: Vec<(String, Option<SlotItem>)>,
}

impl Sim {
    fn max_stack(content: &SlotItem) -> u16 {
        match content {
            SlotItem::Item { .. } => crate::hud::items::stack(content)
                .map(|(def, _)| ItemStack::max_stack(def))
                .unwrap_or(1),
            SlotItem::File { .. } => 1,
        }
    }

    fn same(a: &SlotItem, b: &SlotItem) -> bool {
        match (a, b) {
            (
                SlotItem::File { .. },
                SlotItem::File {
                    path: x,
                    display_name: dx,
                    enchantments: ex,
                },
            ) => {
                let SlotItem::File {
                    path: y,
                    display_name: dy,
                    enchantments: ey,
                } = b
                else {
                    return false;
                };
                x == y && dx == dy && ex == ey
            }
            _ => {
                let mut left = a.clone();
                let mut right = b.clone();
                if let SlotItem::Item { count, .. } = &mut left {
                    *count = 0;
                }
                if let SlotItem::Item { count, .. } = &mut right {
                    *count = 0;
                }
                left == right
            }
        }
    }

    /// 把内容并进背包；没有空间时返回 false
    fn store(&mut self, content: SlotItem) -> bool {
        let count = match &content {
            SlotItem::Item { count, .. } => *count,
            SlotItem::File { .. } => 1,
        };
        let max = Self::max_stack(&content);
        let mut left = count;
        for (_, slot) in self.slots.iter_mut() {
            let Some(current) = slot.as_mut() else {
                continue;
            };
            if !Self::same(current, &content) {
                continue;
            }
            let SlotItem::Item { count, .. } = current else {
                continue;
            };
            if *count >= max {
                continue;
            }
            let move_count = left.min(max - *count);
            *count += move_count;
            left -= move_count;
            if left == 0 {
                return true;
            }
        }
        if left < count {
            // 部分并入后剩下的数量
            let mut rest = content.clone();
            if let SlotItem::Item { count, .. } = &mut rest {
                *count = left;
            }
            for (_, slot) in self.slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(rest);
                    return true;
                }
            }
            return false;
        }
        for (_, slot) in self.slots.iter_mut() {
            if slot.is_none() {
                *slot = Some(content);
                return true;
            }
        }
        false
    }

    fn take(&mut self, item: u16, want: u32) -> Option<()> {
        let mut left = want;
        for (_, slot) in self.slots.iter_mut() {
            let Some(current) = slot.as_ref() else {
                continue;
            };
            let Some((code, _)) = usable(current) else {
                continue;
            };
            if code != item {
                continue;
            }
            let SlotItem::Item { count, .. } = slot.as_mut()? else {
                continue;
            };
            let move_count = left.min(*count as u32) as u16;
            *count -= move_count;
            left -= move_count as u32;
            if *count == 0 {
                *slot = None;
            }
            if left == 0 {
                return Some(());
            }
        }
        None
    }
}

fn apply(state: &mut State, sets: Vec<(String, SlotItem)>, clears: Vec<String>) {
    let scope = state.config.scope();
    slots::update_many(&scope, sets, clears);
}

fn settle(state: &mut State) {
    super::super::items::sync_from_slots(state);
    super::super::icons::refresh_icons(state);
    super::refresh(state);
    super::super::surface::render(state);
    super::super::tips::refresh_tooltip(state);
}

fn def_content(def: u16, count: u16) -> SlotItem {
    let (item, variant) = crate::hud::item::item_ref(def);
    SlotItem::Item {
        item: item.to_string(),
        count,
        variant,
        enchantments: Vec::new(),
        damage: 0,
        name: None,
        repair_cost: 0,
        components: None,
    }
}

/// 点击配方：能合成时摆放材料，缺料时清空网格并显示幽灵
pub(crate) fn place(state: &mut State, index: usize, use_max: bool) -> bool {
    let data = recipe::get();
    let Some(recipe) = data.recipes().get(index) else {
        return false;
    };
    let Some((grid_ids, width)) = grid(state) else {
        return false;
    };
    let height = grid_ids.len() / width.max(1);
    let grid = contents(state, grid_ids.iter().cloned());
    let original_grid: Vec<Option<SlotItem>> = grid.iter().map(|(_, item)| item.clone()).collect();
    let mut inventory = Sim {
        slots: contents(state, sources(state)),
    };
    let mut counts = HashMap::new();
    for (_, slot) in &inventory.slots {
        if let Some(slot) = slot {
            if let Some((item, count)) = usable(slot) {
                *counts.entry(item).or_insert(0) += count;
            }
        }
    }
    for slot in original_grid.iter().flatten() {
        if let Some((item, count)) = usable(slot) {
            *counts.entry(item).or_insert(0) += count;
        }
    }
    let available = Available { counts };
    let craftable = choose(&needs(recipe), 1, &available);
    if craftable.is_none() && state.recipe_book.last_recipe == Some(index) {
        return false;
    }
    state.recipe_book.ghost.clear();
    let Some(chosen) = craftable else {
        let Some(clears) = clear_plan(&mut inventory, &grid) else {
            return false;
        };
        apply(state, inventory_sets(inventory.slots), clears);
        super::set_ghost(state, index);
        state.recipe_book.last_recipe = Some(index);
        settle(state);
        return true;
    };
    if chosen
        .values()
        .any(|item| data.stack_of_item(*item).is_none())
    {
        return false;
    }
    let matched = matches(recipe, &original_grid, width);
    let mut amount = if use_max {
        biggest(recipe, &available)
    } else if matched {
        original_grid
            .iter()
            .flatten()
            .filter_map(|slot| match slot {
                SlotItem::Item { count, .. } => Some(*count as u32),
                _ => None,
            })
            .min()
            .unwrap_or(0)
            + 1
    } else {
        1
    };
    for ingredient in chosen.values() {
        if let Some(def) = data.stack_of_item(*ingredient) {
            amount = amount.min(ItemStack::max_stack(def) as u32);
        }
    }
    if matched {
        let existing = original_grid
            .iter()
            .flatten()
            .filter_map(|slot| match slot {
                SlotItem::Item { count, .. } => Some(*count as u32),
                _ => None,
            })
            .min()
            .unwrap_or(0);
        if amount <= existing {
            return false;
        }
    }
    let Some(chosen) = choose(&needs(recipe), amount, &available) else {
        let Some(clears) = clear_plan(&mut inventory, &grid) else {
            return false;
        };
        apply(state, inventory_sets(inventory.slots), clears);
        super::set_ghost(state, index);
        state.recipe_book.last_recipe = Some(index);
        settle(state);
        return true;
    };
    if chosen
        .values()
        .any(|item| data.stack_of_item(*item).is_none())
    {
        return false;
    }
    let Some(grid_clears) = clear_plan(&mut inventory, &grid) else {
        return false;
    };
    for (ingredient, item) in &chosen {
        let occurrences = needs(recipe)
            .iter()
            .find(|(value, _)| value == ingredient)
            .map(|(_, count)| *count)
            .unwrap_or(1);
        if inventory.take(*item, amount * occurrences).is_none() {
            return false;
        }
    }
    let cells = placements(recipe, width, height);
    let mut sets = Vec::new();
    for (position, ingredient) in cells.iter().enumerate() {
        let Some(ingredient) = ingredient else {
            continue;
        };
        let Some(item) = chosen.get(ingredient) else {
            continue;
        };
        let Some(def) = data.stack_of_item(*item) else {
            continue;
        };
        sets.push((grid_ids[position].clone(), def_content(def, amount as u16)));
    }
    let set_ids: std::collections::HashSet<&String> = sets.iter().map(|(id, _)| id).collect();
    let mut clears: Vec<String> = grid_clears
        .into_iter()
        .filter(|id| !set_ids.contains(id))
        .collect();
    let mut inventory_sets = Vec::new();
    for (id, slot) in inventory.slots {
        match slot {
            Some(content) => inventory_sets.push((id, content)),
            None => clears.push(id),
        }
    }
    sets.extend(inventory_sets);
    apply(state, sets, clears);
    state.recipe_book.ghost.clear();
    state.recipe_book.last_recipe = Some(index);
    settle(state);
    true
}

fn inventory_sets(slots: Vec<(String, Option<SlotItem>)>) -> Vec<(String, SlotItem)> {
    slots
        .into_iter()
        .filter_map(|(id, slot)| slot.map(|content| (id, content)))
        .collect()
}

/// 把合成格内容退回背包；空间不足时返回 None，不做任何改动
fn clear_plan(inventory: &mut Sim, grid: &[(String, Option<SlotItem>)]) -> Option<Vec<String>> {
    let mut sim = Sim {
        slots: inventory.slots.clone(),
    };
    let mut clears = Vec::new();
    for (id, item) in grid {
        let Some(item) = item else {
            continue;
        };
        if !sim.store(item.clone()) {
            return None;
        }
        clears.push(id.clone());
    }
    inventory.slots = sim.slots;
    Some(clears)
}
