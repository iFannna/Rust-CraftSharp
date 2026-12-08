//! 附魔推导：成本、候选列表、加权选择与互斥过滤，调用顺序与 26.3 一致。

use crate::hud::random::JavaRandom;
use crate::slots::{Enchantment, SlotItem};

use super::data;

#[derive(Clone, Copy)]
pub struct Candidate {
    pub ench: u8,
    pub book: bool,
    pub mask: u64,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub index: usize,
    pub level: i32,
}

pub struct Offer {
    pub cost: i32,
    pub list: Vec<Entry>,
    pub clue: Option<Entry>,
}

impl Offer {
    pub fn empty() -> Offer {
        Offer {
            cost: 0,
            list: Vec::new(),
            clue: None,
        }
    }
}

pub fn candidate(item: Option<&SlotItem>) -> Option<Candidate> {
    let item = item?;
    if !item.enchantments().is_empty() {
        return None;
    }
    match item {
        SlotItem::File { .. } => Some(Candidate {
            ench: 1,
            book: true,
            mask: table_mask(),
        }),
        SlotItem::Item { item, .. } => {
            let info = data::get().item(item)?;
            Some(Candidate {
                ench: info.ench,
                book: info.book,
                mask: info.mask,
            })
        }
    }
}

/// 附魔台可出现的位集：排除诅咒
fn table_mask() -> u64 {
    data::get()
        .enchantments()
        .iter()
        .enumerate()
        .filter(|(_, info)| !info.curse)
        .fold(0u64, |mask, (index, _)| mask | 1 << index)
}

pub fn offers(seed: i32, candidate: Option<Candidate>, bookcases: u8) -> [Offer; 3] {
    let Some(candidate) = candidate else {
        return std::array::from_fn(|_| Offer::empty());
    };
    let bookcases = bookcases.min(15) as i32;
    let mut rng = JavaRandom::new(seed as i64);
    let mut costs = [0; 3];
    for (slot, cost) in costs.iter_mut().enumerate() {
        let value = get_cost(&mut rng, slot, bookcases);
        *cost = if value < slot as i32 + 1 { 0 } else { value };
    }
    std::array::from_fn(|slot| {
        let cost = costs[slot];
        if cost <= 0 {
            return Offer::empty();
        }
        let mut rng = JavaRandom::new(seed.wrapping_add(slot as i32) as i64);
        let mut list = select(&mut rng, cost, candidate);
        if candidate.book && list.len() > 1 {
            let index = rng.next_int_bound(list.len() as i32) as usize;
            list.remove(index);
        }
        let clue = if list.is_empty() {
            None
        } else {
            Some(list[rng.next_int_bound(list.len() as i32) as usize])
        };
        Offer { cost, list, clue }
    })
}

fn get_cost(rng: &mut JavaRandom, slot: usize, bookcases: i32) -> i32 {
    let selected = rng.next_int_bound(8) + 1 + (bookcases >> 1) + rng.next_int_bound(bookcases + 1);
    match slot {
        0 => (selected / 3).max(1),
        1 => selected * 2 / 3 + 1,
        _ => selected.max(bookcases * 2),
    }
}

fn select(rng: &mut JavaRandom, cost: i32, candidate: Candidate) -> Vec<Entry> {
    let mut cost = cost;
    let ench = (candidate.ench as i32).max(1);
    cost += 1 + rng.next_int_bound(ench / 4 + 1) + rng.next_int_bound(ench / 4 + 1);
    let span = (rng.next_float() + rng.next_float() - 1.0) * 0.15;
    let value = cost as f32 + cost as f32 * span;
    cost = ((value + 0.5).floor() as i32).clamp(1, i32::MAX);
    let mut list = available(cost, candidate.mask);
    let mut results = Vec::new();
    if !list.is_empty() {
        if let Some(entry) = weighted(rng, &list) {
            results.push(entry);
        }
        while rng.next_int_bound(50) <= cost {
            if let Some(last) = results.last() {
                list.retain(|entry| compatible(*last, *entry));
            }
            if list.is_empty() {
                break;
            }
            if let Some(entry) = weighted(rng, &list) {
                results.push(entry);
            }
            cost /= 2;
        }
    }
    results
}

fn available(value: i32, mask: u64) -> Vec<Entry> {
    let data = data::get();
    let mut out = Vec::new();
    for (index, info) in data.enchantments().iter().enumerate() {
        if mask & (1u64 << index) == 0 {
            continue;
        }
        for level in (1..=info.max_level).rev() {
            if value >= info.min_cost(level) && value <= info.max_cost(level) {
                out.push(Entry { index, level });
                break;
            }
        }
    }
    out
}

fn weighted(rng: &mut JavaRandom, list: &[Entry]) -> Option<Entry> {
    let data = data::get();
    let total: i32 = list
        .iter()
        .map(|entry| data.enchantment(entry.index).map_or(0, |info| info.weight))
        .sum();
    if total <= 0 {
        return None;
    }
    let mut roll = rng.next_int_bound(total);
    for entry in list {
        roll -= data.enchantment(entry.index).map_or(0, |info| info.weight);
        if roll < 0 {
            return Some(*entry);
        }
    }
    None
}

fn compatible(a: Entry, b: Entry) -> bool {
    if a.index == b.index {
        return false;
    }
    let data = data::get();
    let left = data.enchantment(a.index).map_or(0, |info| info.exclusive);
    let right = data.enchantment(b.index).map_or(0, |info| info.exclusive);
    left & (1u64 << b.index) == 0 && right & (1u64 << a.index) == 0
}

/// 把本次结果合并进已有词条，同 id 取较高等级。
pub fn merge(existing: &[Enchantment], list: &[Entry]) -> Vec<Enchantment> {
    let data = data::get();
    let mut out = existing.to_vec();
    for entry in list {
        let Some(info) = data.enchantment(entry.index) else { continue };
        let level = entry.level.clamp(1, 255) as u16;
        match out.iter_mut().find(|current| current.id == info.id) {
            Some(current) => current.level = current.level.max(level),
            None => out.push(Enchantment {
                id: info.id.clone(),
                level,
            }),
        }
    }
    out
}
