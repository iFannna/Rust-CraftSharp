//! 原版附魔文本：银河字母词组、截断、真实词条名与提示文案。

use std::sync::OnceLock;

use crate::hud::random::JavaRandom;
use crate::hud::sprite::{self, Frame};

use super::data;

const WORDS: [&str; 62] = [
    "the", "elder", "scrolls", "klaatu", "berata", "niktu", "xyzzy", "bless", "curse", "light",
    "darkness", "fire", "air", "earth", "water", "hot", "dry", "cold", "wet", "ignite", "snuff",
    "embiggen", "twist", "shorten", "stretch", "fiddle", "destroy", "imbue", "galvanize",
    "enchant", "free", "limited", "range", "of", "towards", "inside", "sphere", "cube", "self",
    "other", "ball", "mental", "physical", "grow", "shrink", "demon", "elemental", "spirit",
    "animal", "creature", "beast", "humanoid", "undead", "fresh", "stale", "phnglui", "mglwnafh",
    "cthulhu", "rlyeh", "wgahnagl", "fhtagn", "baguette",
];

const SGA: &str = "font/ascii_sga.png";

fn advances() -> &'static [u8; 128] {
    static TABLE: OnceLock<[u8; 128]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [1u8; 128];
        let Some(sprite) = sprite::load(SGA) else { return table };
        for cp in 0..128usize {
            if cp == b' ' as usize {
                table[cp] = crate::hud::creative::font::width(" ", 0).max(1.0) as u8;
                continue;
            }
            let cell_x = (cp % 16) as u32 * 8;
            let cell_y = (cp / 16) as u32 * 8;
            if cell_x + 8 > sprite.width || cell_y + 8 > sprite.height {
                continue;
            }
            let mut ink = 0u32;
            for x in (0..8).rev() {
                let mut filled = false;
                for y in 0..8 {
                    let index = ((cell_y + y) as usize) * sprite.width as usize + (cell_x + x) as usize;
                    if sprite.pixels[index] >> 24 != 0 {
                        filled = true;
                        break;
                    }
                }
                if filled {
                    ink = x + 1;
                    break;
                }
            }
            table[cp] = (ink + 1) as u8;
        }
        table
    })
}

pub fn truncate(text: &str, max: f32) -> &str {
    let table = advances();
    let mut pen = 0.0;
    let mut end = 0;
    for (offset, ch) in text.char_indices() {
        let cp = ch as usize;
        let advance = if cp < 128 { table[cp] as f32 } else { 8.0 };
        if pen + advance > max {
            break;
        }
        pen += advance;
        end = offset + ch.len_utf8();
    }
    &text[..end]
}

pub fn draw(frame: &mut Frame, x: f32, y: f32, text: &str, unit: f32, color: u32) {
    let Some(sprite) = sprite::load(SGA) else { return };
    let table = advances();
    let mut pen = x;
    for ch in text.chars() {
        let cp = ch as usize;
        if cp < 128 && cp != b' ' as usize {
            let cell_x = (cp % 16) as u32 * 8;
            let cell_y = (cp / 16) as u32 * 8;
            if cell_x + 8 > sprite.width || cell_y + 8 > sprite.height {
                pen += table[cp] as f32;
                continue;
            }
            for gy in 0..8 {
                for gx in 0..8 {
                    let index = ((cell_y + gy) as usize) * sprite.width as usize + (cell_x + gx) as usize;
                    if sprite.pixels[index] >> 24 != 0 {
                        frame.fill(
                            (pen + gx as f32) * unit,
                            (y + gy as f32) * unit,
                            unit,
                            unit,
                            0xff00_0000 | (color & 0x00ff_ffff),
                        );
                    }
                }
            }
        }
        let advance = if cp < 128 { table[cp] as f32 } else { 8.0 };
        pen += advance;
    }
}

/// 与原版 EnchantmentNames 一致：每个成本大于 0 的行依次取 3 或 4 个词。
pub fn row_texts(seed: i32, costs: [i32; 3]) -> [String; 3] {
    let mut rng = JavaRandom::new(seed as i64);
    std::array::from_fn(|index| {
        if costs[index] <= 0 {
            return String::new();
        }
        let count = rng.next_int_bound(2) + 3;
        let mut text = String::new();
        for word in 0..count {
            if word > 0 {
                text.push(' ');
            }
            let pick = rng.next_int_bound(WORDS.len() as i32) as usize;
            text.push_str(WORDS[pick]);
        }
        text
    })
}

pub fn roman(level: i32) -> String {
    const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    match (1..=10).contains(&level) {
        true => ROMAN[(level - 1) as usize].to_string(),
        false => level.to_string(),
    }
}

pub fn fullname(index: usize, level: i32, lang: usize) -> String {
    let data = data::get();
    let Some(info) = data.enchantment(index) else {
        return String::new();
    };
    let mut name = data.name(index, lang).to_string();
    if level != 1 || info.max_level != 1 {
        name.push(' ');
        name.push_str(&roman(level));
    }
    name
}

pub fn lapis_line(count: i32, lang: usize) -> String {
    match (lang, count) {
        (1, 1) => "1 个青金石".into(),
        (1, n) => format!("{n} 个青金石"),
        (_, 1) => "1 Lapis Lazuli".into(),
        (_, n) => format!("{n} Lapis Lazuli"),
    }
}

pub fn level_line(count: i32, lang: usize) -> String {
    match (lang, count) {
        (1, 1) => "1 个附魔等级".into(),
        (1, n) => format!("{n} 个附魔等级"),
        (_, 1) => "1 Enchantment Level".into(),
        (_, n) => format!("{n} Enchantment Levels"),
    }
}
