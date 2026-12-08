//! 原版特殊合成：修复、染料、药箭、烟花、旗帜、地图与陶罐

use super::{get, Crafted, Grid};
use crate::hud::inventory::enchant::data;
use crate::hud::item::max_damage;
use crate::hud::item::menu::ItemStack;
use crate::slots::{Components, Enchantment, Explosion, Firework, PotData};

pub(super) fn craft(grid: &Grid) -> Option<Crafted> {
    repair(grid)
        .or_else(|| dye(grid))
        .or_else(|| imbue(grid))
        .or_else(|| decorated_pot(grid))
        .or_else(|| banner_duplicate(grid))
        .or_else(|| shield(grid))
        .or_else(|| map_extend(grid))
        .or_else(|| map_clone(grid))
        .or_else(|| book_clone(grid))
        .or_else(|| firework_star(grid))
        .or_else(|| firework_fade(grid))
        .or_else(|| firework_rocket(grid))
}

fn mask(cells: impl IntoIterator<Item = usize>) -> u16 {
    cells.into_iter().fold(0, |mask, index| mask | (1 << index))
}

fn id_of(def: u16) -> &'static str {
    super::Data::id_of(def)
}

fn is_banner(def: u16) -> bool {
    id_of(def).ends_with("_banner")
}

fn is_skull(def: u16) -> bool {
    let id = id_of(def);
    id.ends_with("_head") || id.ends_with("_skull")
}

/// 两个同类受损物品合成，修复耐久并只保留诅咒
fn repair(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() != 2 {
        return None;
    }
    let (first_index, first) = filled[0];
    let (second_index, second) = filled[1];
    if first.def != second.def
        || first.count != 1
        || second.count != 1
        || first.damage == 0
        || second.damage == 0
    {
        return None;
    }
    let max = max_damage(first.def)?;
    let remaining = max.saturating_sub(first.damage) as u64
        + max.saturating_sub(second.damage) as u64
        + (max as u64) * 5 / 100;
    let damage = (max as u64).saturating_sub(remaining) as u32;
    let mut enchantments: Vec<Enchantment> = Vec::new();
    for entry in first.enchantments.iter().chain(second.enchantments.iter()) {
        if !is_curse(&entry.id) {
            continue;
        }
        match enchantments.iter_mut().find(|other| other.id == entry.id) {
            Some(other) => other.level = other.level.max(entry.level),
            None => enchantments.push(entry.clone()),
        }
    }
    Some(Crafted {
        result: ItemStack {
            def: first.def,
            count: 1,
            enchantments,
            damage,
            name: None,
            repair_cost: 0,
            components: None,
        },
        used: mask([first_index, second_index]),
    })
}

fn is_curse(id: &str) -> bool {
    data::get()
        .index(id)
        .and_then(|index| data::get().enchantment(index))
        .map(|info| info.curse)
        .unwrap_or(false)
}

/// 皮革护甲与染料：混合颜色并保留原有组件
fn dye(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() < 2 {
        return None;
    }
    let recipes = get();
    for recipe in &recipes.dye {
        let targets: Vec<_> = filled
            .iter()
            .filter(|(_, stack)| recipes.accepts_item(recipe.target, stack.def))
            .collect();
        if targets.len() != 1 {
            continue;
        }
        let mut colors = Vec::new();
        let mut valid = true;
        for (_, stack) in &filled {
            if recipes.accepts_item(recipe.target, stack.def) {
                continue;
            }
            let Some(color) = recipes.dye_item(id_of(stack.def)) else {
                valid = false;
                break;
            };
            if !recipes.accepts_item(recipe.dye, stack.def) {
                valid = false;
                break;
            }
            colors.push(color.diffuse);
        }
        if !valid || colors.is_empty() {
            continue;
        }
        let target = targets[0].1;
        let mut components = target.components.as_deref().cloned().unwrap_or_default();
        components.color = Some(apply_dyes(components.color, &colors));
        return Some(Crafted {
            result: ItemStack {
                def: recipe.result,
                count: 1,
                components: Some(Box::new(components)),
                ..target.clone()
            },
            used: mask(filled.iter().map(|(index, _)| *index)),
        });
    }
    None
}

fn apply_dyes(current: Option<u32>, colors: &[u32]) -> u32 {
    let mut red = 0u32;
    let mut green = 0u32;
    let mut blue = 0u32;
    let mut intensity = 0u32;
    let mut count = 0u32;
    let mut add = |color: u32| {
        let r = color >> 16 & 0xff;
        let g = color >> 8 & 0xff;
        let b = color & 0xff;
        red += r;
        green += g;
        blue += b;
        intensity += r.max(g).max(b);
        count += 1;
    };
    if let Some(color) = current {
        add(color);
    }
    colors.iter().copied().for_each(&mut add);
    if count == 0 {
        return 0xFFFFFF;
    }
    let red = red / count;
    let green = green / count;
    let blue = blue / count;
    let average = intensity as f32 / count as f32;
    let result = red.max(green).max(blue).max(1) as f32;
    let scale = average / result;
    let r = (red as f32 * scale) as u32;
    let g = (green as f32 * scale) as u32;
    let b = (blue as f32 * scale) as u32;
    (r << 16) | (g << 8) | b
}

/// 药箭：中心滞留药水，周围八支箭
fn imbue(grid: &Grid) -> Option<Crafted> {
    let recipes = get();
    let recipe = recipes.imbue.first()?;
    if grid.width != 3 || grid.height() != 3 || grid.filled().len() != 9 {
        return None;
    }
    let center = grid.cell(1, 1)?;
    if !recipes.accepts_item(recipe.source, center.def) {
        return None;
    }
    for y in 0..3 {
        for x in 0..3 {
            if (x, y) == (1, 1) {
                continue;
            }
            let stack = grid.cell(x, y)?;
            if !recipes.accepts_item(recipe.material, stack.def) {
                return None;
            }
        }
    }
    let (index, _) = recipes.potion(center.def)?;
    let def = recipes
        .potion_def("minecraft:tipped_arrow", index)
        .unwrap_or(recipe.result);
    Some(Crafted {
        result: ItemStack::new(def, recipe.count),
        used: mask(0..9),
    })
}

/// 陶罐纹样：四面的砖或陶片
fn decorated_pot(grid: &Grid) -> Option<Crafted> {
    let recipes = get();
    let ingredient = recipes.decorated?;
    if grid.width != 3 || grid.height() != 3 || grid.filled().len() != 4 {
        return None;
    }
    let cells = [(1, 0), (0, 1), (2, 1), (1, 2)];
    let mut sherds = [None, None, None, None];
    for (index, (x, y)) in cells.into_iter().enumerate() {
        let stack = grid.cell(x, y)?;
        if !recipes.accepts_item(ingredient, stack.def) {
            return None;
        }
        sherds[index] = Some(id_of(stack.def).to_string());
    }
    let def = recipes.default_stack("minecraft:decorated_pot")?;
    Some(Crafted {
        result: ItemStack {
            def,
            count: 1,
            components: Some(Box::new(Components {
                pot: Some(PotData { sherds }),
                ..Components::default()
            })),
            ..ItemStack::new(def, 1)
        },
        used: mask(cells.into_iter().map(|(x, y)| x + y * grid.width)),
    })
}

/// 旗帜复制：一张带图案的旗帜复制到同色空白旗帜上
fn banner_duplicate(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() != 2 {
        return None;
    }
    let (first_index, first) = filled[0];
    let (second_index, second) = filled[1];
    if first.def != second.def || !is_banner(first.def) {
        return None;
    }
    let layers = |stack: &ItemStack| {
        stack
            .components
            .as_deref()
            .map(|components| components.banner.clone())
            .unwrap_or_default()
    };
    let (source, target, target_index) = if !layers(first).is_empty() {
        (first, second, second_index)
    } else if !layers(second).is_empty() {
        (second, first, first_index)
    } else {
        return None;
    };
    if layers(source).len() > 6 || !layers(target).is_empty() {
        return None;
    }
    Some(Crafted {
        result: ItemStack {
            count: 1,
            ..source.clone()
        },
        used: mask([target_index]),
    })
}

/// 盾牌染色：把旗帜图案复制到未装饰的盾牌
fn shield(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() != 2 {
        return None;
    }
    let mut shield = None;
    let mut banner = None;
    for (index, stack) in &filled {
        if id_of(stack.def) == "minecraft:shield" {
            if shield.is_some() {
                return None;
            }
            shield = Some((*index, stack));
        } else if is_banner(stack.def) {
            if banner.is_some() {
                return None;
            }
            banner = Some((*index, stack));
        } else {
            return None;
        }
    }
    let (shield_index, shield_stack) = shield?;
    let (banner_index, banner_stack) = banner?;
    let clean = shield_stack
        .components
        .as_deref()
        .map(|components| components.banner.is_empty())
        .unwrap_or(true);
    if !clean {
        return None;
    }
    let layers = banner_stack
        .components
        .as_deref()
        .map(|components| components.banner.clone())
        .unwrap_or_default();
    let mut components = shield_stack
        .components
        .as_deref()
        .cloned()
        .unwrap_or_default();
    components.banner = layers;
    Some(Crafted {
        result: ItemStack {
            count: 1,
            components: Some(Box::new(components)),
            ..(*shield_stack).clone()
        },
        used: mask([shield_index, banner_index]),
    })
}

/// 地图扩展：八张纸围住地图，比例尺加一
fn map_extend(grid: &Grid) -> Option<Crafted> {
    if grid.width != 3 || grid.height() != 3 || grid.filled().len() != 9 {
        return None;
    }
    let map = grid.cell(1, 1)?;
    let mut components = map.components.as_deref().cloned()?;
    let info = components.map.as_mut()?;
    if info.scale >= 4 {
        return None;
    }
    for y in 0..3 {
        for x in 0..3 {
            if (x, y) == (1, 1) {
                continue;
            }
            if id_of(grid.cell(x, y)?.def) != "minecraft:paper" {
                return None;
            }
        }
    }
    info.scale += 1;
    Some(Crafted {
        result: ItemStack {
            count: 1,
            components: Some(Box::new(components)),
            ..map.clone()
        },
        used: mask(0..9),
    })
}

/// 地图复制：一张地图与若干空地图
fn map_clone(grid: &Grid) -> Option<Crafted> {
    let recipes = get();
    let (input, material) = recipes.map_cloning?;
    let filled = grid.filled();
    if filled.len() < 2 || filled.len() > 9 {
        return None;
    }
    let inputs: Vec<_> = filled
        .iter()
        .filter(|(_, stack)| recipes.accepts_item(input, stack.def))
        .collect();
    if inputs.len() != 1 {
        return None;
    }
    let materials = filled.len() - 1;
    for (_, stack) in &filled {
        if recipes.accepts_item(input, stack.def) {
            continue;
        }
        if !recipes.accepts_item(material, stack.def) {
            return None;
        }
    }
    let source = inputs[0].1;
    Some(Crafted {
        result: ItemStack {
            count: (materials + 1) as u16,
            ..(*source).clone()
        },
        used: mask(filled.iter().map(|(index, _)| *index)),
    })
}

/// 成书复制：一本成书与若干书与笔
fn book_clone(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() < 2 || filled.len() > 9 {
        return None;
    }
    let mut source = None;
    let mut materials = 0usize;
    for (index, stack) in &filled {
        if id_of(stack.def) == "minecraft:written_book" {
            if source.is_some() {
                return None;
            }
            source = Some((*index, stack));
        } else if id_of(stack.def) == "minecraft:writable_book" {
            materials += 1;
        } else {
            return None;
        }
    }
    let (_source_index, source) = source?;
    if materials == 0 {
        return None;
    }
    let mut components = source.components.as_deref().cloned()?;
    let book = components.book.as_mut()?;
    if book.generation > 1 {
        return None;
    }
    book.generation += 1;
    Some(Crafted {
        result: ItemStack {
            count: materials as u16,
            components: Some(Box::new(components)),
            ..(*source).clone()
        },
        used: mask(
            filled
                .iter()
                .filter(|(_, stack)| id_of(stack.def) == "minecraft:writable_book")
                .map(|(index, _)| *index),
        ),
    })
}

/// 烟花之星：火药、染料与可选形状
fn firework_star(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() < 2 {
        return None;
    }
    let mut fuel = false;
    let mut shape = None;
    let mut trail = false;
    let mut flicker = false;
    let mut colors = Vec::new();
    for (_, stack) in &filled {
        let id = id_of(stack.def);
        if let Some(dye) = get().dye_item(id) {
            colors.push(dye.firework);
            continue;
        }
        match id {
            "minecraft:gunpowder" => {
                if fuel {
                    return None;
                }
                fuel = true;
            }
            "minecraft:diamond" => {
                if trail {
                    return None;
                }
                trail = true;
            }
            "minecraft:glowstone_dust" => {
                if flicker {
                    return None;
                }
                flicker = true;
            }
            "minecraft:fire_charge" | "minecraft:feather" | "minecraft:gold_nugget" => {
                if shape.is_some() {
                    return None;
                }
                shape = Some(match id {
                    "minecraft:fire_charge" => "large_ball",
                    "minecraft:feather" => "burst",
                    _ => "star",
                });
            }
            _ if is_skull(stack.def) => {
                if shape.is_some() {
                    return None;
                }
                shape = Some("creeper");
            }
            _ => return None,
        }
    }
    if !fuel || colors.is_empty() {
        return None;
    }
    let def = get().default_stack("minecraft:firework_star")?;
    Some(Crafted {
        result: ItemStack {
            def,
            count: 1,
            components: Some(Box::new(Components {
                explosion: Some(Explosion {
                    shape: shape.unwrap_or("small_ball").to_string(),
                    colors,
                    fade: Vec::new(),
                    trail,
                    flicker,
                }),
                ..Components::default()
            })),
            ..ItemStack::new(def, 1)
        },
        used: mask(filled.iter().map(|(index, _)| *index)),
    })
}

/// 烟花之星褪色：给已有的星附加褪色
fn firework_fade(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() < 2 {
        return None;
    }
    let mut target = None;
    let mut colors = Vec::new();
    for (_, stack) in &filled {
        if id_of(stack.def) == "minecraft:firework_star" {
            if target.is_some() {
                return None;
            }
            target = Some(stack);
        } else if let Some(dye) = get().dye_item(id_of(stack.def)) {
            colors.push(dye.firework);
        } else {
            return None;
        }
    }
    let target = target?;
    if colors.is_empty() {
        return None;
    }
    let mut components = target.components.as_deref().cloned().unwrap_or_default();
    let explosion = components.explosion.get_or_insert_with(|| Explosion {
        shape: "small_ball".to_string(),
        ..Explosion::default()
    });
    explosion.fade = colors;
    Some(Crafted {
        result: ItemStack {
            count: 1,
            components: Some(Box::new(components)),
            ..(*target).clone()
        },
        used: mask(filled.iter().map(|(index, _)| *index)),
    })
}

/// 烟花火箭：纸、一到三份火药与若干烟花之星
fn firework_rocket(grid: &Grid) -> Option<Crafted> {
    let filled = grid.filled();
    if filled.len() < 2 {
        return None;
    }
    let mut shell = false;
    let mut fuel = 0u8;
    let mut explosions = Vec::new();
    for (_, stack) in &filled {
        match id_of(stack.def) {
            "minecraft:paper" => {
                if shell {
                    return None;
                }
                shell = true;
            }
            "minecraft:gunpowder" => {
                fuel += 1;
                if fuel > 3 {
                    return None;
                }
            }
            "minecraft:firework_star" => {
                if let Some(explosion) = stack
                    .components
                    .as_deref()
                    .and_then(|components| components.explosion.clone())
                {
                    explosions.push(explosion);
                }
            }
            _ => return None,
        }
    }
    if !shell || fuel == 0 {
        return None;
    }
    let def = get().default_stack("minecraft:firework_rocket")?;
    Some(Crafted {
        result: ItemStack {
            def,
            count: 3,
            components: Some(Box::new(Components {
                firework: Some(Firework {
                    flight: fuel,
                    explosions,
                }),
                ..Components::default()
            })),
            ..ItemStack::new(def, 3)
        },
        used: mask(filled.iter().map(|(index, _)| *index)),
    })
}
