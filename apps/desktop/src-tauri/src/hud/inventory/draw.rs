//! 容器绘制：背景、格子图标、悬停蒙版与玩家预览。

use crate::hud::sprite::{Clip, Frame, Sprite};

use super::enchant;
use super::layout::{Decor, Layout, SlotIcon};

/// 与 Canvas 一致的半透明蒙版色，已预乘 alpha
const HOVER_WHITE: u32 = 0x8080_8080;
/// 循环图标的轮换周期与前 4 tick 的交叉淡入，对应原版 30/4 tick
const CYCLE_PERIOD_MS: u64 = 1500;
const CYCLE_FADE_MS: u64 = 200;

pub struct Model<'a> {
    pub layout: &'a Layout,
    pub background: &'a Sprite,
    pub icons: &'a [Option<SlotIcon>],
    pub hover: Option<usize>,
    /// 原生光栅化的玩家预览，尺寸与 `layout.player` 一致
    pub player: Option<&'a Sprite>,
    pub drag_source: Option<usize>,
    /// 拖拽经过的布局格，显示放置预览
    pub drag_indices: &'a [usize],
    pub drag_icon: Option<&'a Sprite>,
    pub drag_count: Option<u16>,
    pub dimmed: Option<usize>,
    /// 当前毫秒时钟，循环图标按它取相位
    pub now: u64,
    /// 本轮循环的起始时刻
    pub cycle_at: u64,
    /// 附魔台右侧档位
    pub enchant: Option<&'a enchant::View>,
    /// 附魔台悬浮书的一帧
    pub book: Option<&'a Sprite>,
    /// 界面语言：0 英文、1 中文
    pub lang: usize,
    /// 铁砧名称框与费用
    pub anvil: Option<AnvilView>,
    /// 熔炉类与酿造台的进度
    pub progress: Option<ProgressView>,
    /// 织布机图案列表
    pub loom: Option<LoomView>,
    /// 切石机配方列表
    pub stone: Option<StoneView>,
    /// 合成书幽灵配方
    pub ghosts: &'a [GhostView],
    pub ghost_big: bool,
}

pub struct GhostView {
    pub index: usize,
    pub def: u16,
    pub result: bool,
    pub count: u16,
}

pub struct LoomView {
    pub patterns: Vec<String>,
    pub selected: Option<usize>,
    pub scroll: usize,
    pub overflow: bool,
}

pub struct StoneView {
    pub recipes: Vec<(u16, u16)>,
    pub selected: Option<usize>,
    pub scroll: usize,
}

/// 采集到的进度比例：0 熔炉、1 高炉、2 烟熏炉、3 酿造
pub struct ProgressView {
    pub kind: u8,
    pub cook: f32,
    pub burn: f32,
    pub brew: f32,
    pub uses: f32,
}

pub struct AnvilView {
    pub name: String,
    pub cursor: usize,
    pub selection: Option<(usize, usize)>,
    pub editable: bool,
    pub error: bool,
    pub preedit: String,
    pub cost: i32,
}

pub fn draw(frame: &mut Frame, model: &Model) {
    frame.clear();
    let unit = model.layout.unit;
    frame.draw(
        model.background,
        model.layout.origin,
        0.0,
        model.layout.image.0 as f32 * unit,
        model.layout.image.1 as f32 * unit,
    );
    if let Some(view) = model.progress.as_ref() {
        draw_progress(frame, model, view);
    }
    if let Some(view) = model.loom.as_ref() {
        draw_loom(frame, model, view);
    }
    if let Some(view) = model.stone.as_ref() {
        draw_stone(frame, model, view);
    }
    if let Some(book) = model.book {
        let unit = model.layout.unit;
        frame.draw(
            book,
            enchant::book::LEFT * unit,
            enchant::book::TOP * unit,
            enchant::book::WIDTH * unit,
            enchant::book::HEIGHT * unit,
        );
    }
    if let Some((en, zh)) = model.layout.title {
        let unit = model.layout.unit;
        let color = 0x404040;
        let title = if model.lang == 0 { en } else { zh };
        let label = if model.lang == 0 {
            "Inventory"
        } else {
            "物品栏"
        };
        crate::hud::creative::font::draw_at(
            frame,
            model.layout.title_x,
            6.0,
            title,
            unit,
            color,
            false,
        );
        crate::hud::creative::font::draw_at(
            frame,
            8.0 + model.layout.origin / unit,
            model.layout.label_y,
            label,
            unit,
            color,
            false,
        );
    }
    if let Some(view) = model.enchant {
        enchant::draw::draw(frame, model.layout, view);
    }
    if let Some(anvil) = model.anvil.as_ref() {
        draw_anvil(frame, model, anvil);
    }
    draw_frames(frame, model);

    if let Some(index) = model.hover {
        draw_highlight(
            frame,
            model,
            index,
            "gui/sprites/container/slot_highlight_back.png",
        );
    }

    draw_ghosts(frame, model);

    for (index, slot) in model.layout.slots.iter().enumerate() {
        let Some(Some(icon)) = model.icons.get(index) else {
            continue;
        };
        if model.drag_source == Some(index) {
            continue;
        }
        if model.dimmed == Some(index) {
            frame.draw_alpha(
                &icon.sprite,
                slot.left,
                slot.top,
                slot.width,
                slot.height,
                128,
            );
            continue;
        }
        frame.draw(&icon.sprite, slot.left, slot.top, slot.width, slot.height);
        if let Some((damage, max)) = icon.damage {
            if max > 0 {
                draw_durability(frame, slot, damage, max);
            }
        }
        if icon.count > 1 {
            let unit = (slot.width / 16.0).max(1.0);
            let text = icon.count.to_string();
            let width = crate::hud::creative::font::width(&text, 0);
            let x = (slot.left + slot.width) / unit - width - 1.0;
            let y = slot.top / unit + 9.0;
            crate::hud::creative::font::draw_at(frame, x, y, &text, unit, 0xFFFFFF, true);
        }
    }

    draw_recipe_ghosts(frame, model);

    for &index in model.drag_indices {
        let Some(slot) = model.layout.slots.get(index) else {
            continue;
        };
        frame.fill(slot.left, slot.top, slot.width, slot.height, HOVER_WHITE);
        if let Some(icon) = model.drag_icon {
            frame.draw(icon, slot.left, slot.top, slot.width, slot.height);
        }
        if let Some(count) = model.drag_count {
            let unit = (slot.width / 16.0).max(1.0);
            let text = count.to_string();
            let width = crate::hud::creative::font::width(&text, 0);
            let x = (slot.left + slot.width) / unit - width - 1.0;
            let y = slot.top / unit + 9.0;
            crate::hud::creative::font::draw_at(frame, x, y, &text, unit, 0xFFFFFF, true);
        }
    }

    if let Some(index) = model.hover {
        draw_highlight(
            frame,
            model,
            index,
            "gui/sprites/container/slot_highlight_front.png",
        );
    }

    if let Some(player) = model.layout.player.as_ref() {
        if let Some(preview) = model.player {
            frame.draw(
                preview,
                player.left,
                player.top,
                player.width,
                player.height,
            );
        }
    }
}

fn draw_progress(frame: &mut Frame, model: &Model, view: &ProgressView) {
    let unit = model.layout.unit;
    let load = |name: &str| crate::hud::sprite::load(&format!("gui/sprites/container/{name}"));
    match view.kind {
        0..=2 => {
            let folder = ["furnace", "blast_furnace", "smoker"][view.kind as usize];
            if view.burn > 0.0 {
                if let Some(bar) = load(&format!("{folder}/lit_progress.png")) {
                    let height = ((view.burn * 13.0).ceil() as u32 + 1).min(14);
                    frame.draw_part(
                        &bar,
                        (0, 14 - height, 14, height),
                        56.0 * unit,
                        (50.0 - height as f32) * unit,
                        14.0 * unit,
                        height as f32 * unit,
                    );
                }
            }
            if view.cook > 0.0 {
                if let Some(bar) = load(&format!("{folder}/burn_progress.png")) {
                    let width = (view.cook * 24.0).ceil().clamp(0.0, 24.0) as u32;
                    if width > 0 {
                        frame.draw_part(
                            &bar,
                            (0, 0, width, 16),
                            79.0 * unit,
                            34.0 * unit,
                            width as f32 * unit,
                            16.0 * unit,
                        );
                    }
                }
            }
        }
        3 => {
            if view.uses > 0.0 {
                if let Some(bar) = load("brewing_stand/fuel_length.png") {
                    let width = (view.uses * 18.0).ceil().clamp(0.0, 18.0) as u32;
                    if width > 0 {
                        frame.draw_part(
                            &bar,
                            (0, 0, width, 4),
                            60.0 * unit,
                            44.0 * unit,
                            width as f32 * unit,
                            4.0 * unit,
                        );
                    }
                }
            }
            if view.brew > 0.0 {
                if let Some(bar) = load("brewing_stand/brew_progress.png") {
                    let height = (view.brew * 28.0).ceil().clamp(0.0, 28.0) as u32;
                    if height > 0 {
                        frame.draw_part(
                            &bar,
                            (0, 0, 9, height),
                            97.0 * unit,
                            16.0 * unit,
                            9.0 * unit,
                            height as f32 * unit,
                        );
                    }
                }
                if let Some(bar) = load("brewing_stand/bubbles.png") {
                    const LENGTHS: [u32; 7] = [29, 24, 20, 16, 11, 6, 0];
                    let height = LENGTHS[(model.now / 100) as usize % 7];
                    if height > 0 {
                        frame.draw_part(
                            &bar,
                            (0, 29 - height, 12, height),
                            63.0 * unit,
                            (14.0 + 29.0 - height as f32) * unit,
                            12.0 * unit,
                            height as f32 * unit,
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

fn draw_loom(frame: &mut Frame, model: &Model, view: &LoomView) {
    let unit = model.layout.unit;
    let load = |name: &str| crate::hud::sprite::load(name);
    for row in 0..4 {
        for column in 0..4 {
            let index = view.scroll * 4 + row * 4 + column;
            let Some(pattern) = view.patterns.get(index) else {
                continue;
            };
            let x = 60.0 + column as f32 * 14.0;
            let y = 13.0 + row as f32 * 14.0;
            let button = if view.selected == Some(index) {
                "gui/sprites/container/loom/pattern_selected.png"
            } else {
                "gui/sprites/container/loom/pattern.png"
            };
            if let Some(sprite) = load(button) {
                frame.draw(&sprite, x * unit, y * unit, 14.0 * unit, 14.0 * unit);
            }
            let name = pattern.strip_prefix("minecraft:").unwrap_or(pattern);
            if let Some(sprite) = load(&format!("entity/banner/{name}.png")) {
                frame.draw(&sprite, x * unit, y * unit, 14.0 * unit, 14.0 * unit);
            }
        }
    }
    let rows = view.patterns.len().div_ceil(4);
    let max = rows.saturating_sub(4);
    let name = if max > 0 {
        "gui/sprites/container/loom/scroller.png"
    } else {
        "gui/sprites/container/loom/scroller_disabled.png"
    };
    if let Some(sprite) = load(name) {
        let offset = if max > 0 { view.scroll * 41 / max } else { 0 };
        frame.draw(
            &sprite,
            119.0 * unit,
            (13.0 + offset as f32) * unit,
            12.0 * unit,
            15.0 * unit,
        );
    }
    if view.overflow {
        if let Some(sprite) = load("gui/sprites/container/loom/error.png") {
            frame.draw(&sprite, 138.0 * unit, 52.0 * unit, 26.0 * unit, 26.0 * unit);
        }
    }
}

fn draw_stone(frame: &mut Frame, model: &Model, view: &StoneView) {
    let unit = model.layout.unit;
    let load = |name: &str| crate::hud::sprite::load(name);
    for row in 0..3 {
        for column in 0..4 {
            let index = view.scroll * 4 + row * 4 + column;
            let Some((def, _)) = view.recipes.get(index).copied() else {
                continue;
            };
            let x = 52.0 + column as f32 * 16.0;
            let y = 16.0 + row as f32 * 18.0;
            let button = if view.selected == Some(index) {
                "gui/sprites/container/stonecutter/recipe_selected.png"
            } else {
                "gui/sprites/container/stonecutter/recipe.png"
            };
            if let Some(sprite) = load(button) {
                frame.draw(
                    &sprite,
                    x * unit,
                    (y - 1.0) * unit,
                    16.0 * unit,
                    18.0 * unit,
                );
            }
            if let Some(icon) = crate::hud::item::item_icon(def, unit.round().max(1.0) as u32) {
                frame.draw(&icon, x * unit, y * unit, 16.0 * unit, 16.0 * unit);
            }
        }
    }
    let rows = view.recipes.len().div_ceil(4);
    let max = rows.saturating_sub(3);
    let name = if max > 0 {
        "gui/sprites/container/stonecutter/scroller.png"
    } else {
        "gui/sprites/container/stonecutter/scroller_disabled.png"
    };
    if let Some(sprite) = load(name) {
        let offset = if max > 0 { view.scroll * 41 / max } else { 0 };
        frame.draw(
            &sprite,
            119.0 * unit,
            (15.0 + offset as f32) * unit,
            12.0 * unit,
            15.0 * unit,
        );
    }
}

fn draw_frames(frame: &mut Frame, model: &Model) {
    for decor in &model.layout.decor {
        if decor.slot.is_none() {
            draw_decor(frame, decor);
        }
    }
}

/// 原版耐久条：13x2 黑底，按剩余耐久从绿到红渐变
fn draw_durability(frame: &mut Frame, slot: &super::layout::SlotBox, damage: u32, max: u32) {
    let unit = (slot.width / 16.0).max(1.0);
    let x = slot.left + 2.0 * unit;
    let y = slot.top + 13.0 * unit;
    frame.fill(x, y, 13.0 * unit, 2.0 * unit, 0xFF00_0000);
    let ratio = (1.0 - damage as f32 / max as f32).clamp(0.0, 1.0);
    let width = (ratio * 13.0).round();
    if width > 0.0 {
        frame.fill(x, y, width * unit, unit, durability_color(ratio));
    }
}

fn durability_color(ratio: f32) -> u32 {
    let hue = ratio / 3.0 * 6.0;
    let index = hue.floor() as i32;
    let fraction = hue - index as f32;
    let (red, green) = match index {
        0 => (1.0, fraction),
        1 => (1.0 - fraction, 1.0),
        _ => (0.0, 1.0),
    };
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0) as u32;
    0xFF00_0000 | channel(red) << 16 | channel(green) << 8
}

fn draw_anvil(frame: &mut Frame, model: &Model, anvil: &AnvilView) {
    let unit = model.layout.unit;
    let sprite = if anvil.editable {
        "container/anvil/text_field.png"
    } else {
        "container/anvil/text_field_disabled.png"
    };
    if let Some(field) = crate::hud::sprite::load(sprite) {
        frame.draw(&field, 59.0 * unit, 20.0 * unit, 110.0 * unit, 16.0 * unit);
    }
    if anvil.error {
        if let Some(icon) = crate::hud::sprite::load("container/anvil/error.png") {
            frame.draw(&icon, 99.0 * unit, 45.0 * unit, 28.0 * unit, 21.0 * unit);
        }
    }
    let left = 62.0;
    let top = 24.0;
    let max_width = 103.0;
    let color = 0xFFFF_FFFF;
    let chars: Vec<char> = anvil.name.chars().collect();
    let widths: Vec<f32> = chars
        .iter()
        .map(|ch| crate::hud::creative::font::width(&ch.to_string(), 0))
        .collect();
    let cursor = anvil.cursor.min(chars.len());
    let cursor_px: f32 = widths[..cursor].iter().sum();
    let offset = (cursor_px - max_width + 4.0).max(0.0);
    let mut start = 0;
    let mut skipped = 0.0;
    while start < chars.len() && skipped + widths[start] <= offset {
        skipped += widths[start];
        start += 1;
    }
    let mut text = String::new();
    let mut pen = 0.0;
    for index in start..chars.len() {
        if pen + widths[index] > max_width {
            break;
        }
        text.push(chars[index]);
        pen += widths[index];
    }
    let caret = left + (cursor_px - skipped).clamp(0.0, max_width - 1.0);
    if let Some((first, last)) = anvil.selection {
        if last > first {
            let from: f32 = widths[..first.min(chars.len())].iter().sum();
            let to: f32 = widths[..last.min(chars.len())].iter().sum();
            let x = left + (from - skipped).max(0.0);
            let right = left + (to - skipped).min(max_width);
            if right > x {
                frame.fill(
                    x * unit,
                    (top - 1.0) * unit,
                    (right - x) * unit,
                    11.0 * unit,
                    0x6600_0066,
                );
            }
        }
    }
    crate::hud::creative::font::draw_at(frame, left, top, &text, unit, color, false);
    if !anvil.preedit.is_empty() {
        crate::hud::creative::font::draw_at(
            frame,
            caret,
            top,
            &anvil.preedit,
            unit,
            0xFFFF_FFFF,
            true,
        );
    }
    if anvil.editable && (model.now / 300) % 2 == 0 {
        frame.fill(caret * unit, top * unit, unit, 10.0 * unit, 0xFFFF_FFFF);
    }
    if anvil.cost > 0 {
        let text = if model.lang == 0 {
            format!("Enchantment Cost: {}", anvil.cost)
        } else {
            format!("附魔花费：{}", anvil.cost)
        };
        let width = crate::hud::creative::font::width(&text, 0);
        let x = 176.0 - 8.0 - width - 2.0;
        frame.fill(
            (x - 2.0) * unit,
            67.0 * unit,
            (width + 4.0) * unit,
            12.0 * unit,
            0x4F00_0000,
        );
        crate::hud::creative::font::draw_at(frame, x, 69.0, &text, unit, 0x80FF20, false);
    }
}

fn draw_recipe_ghosts(frame: &mut Frame, model: &Model) {
    if model.ghosts.is_empty() {
        return;
    }
    let unit = model.layout.unit;
    for ghost in model.ghosts {
        let Some(slot) = model.layout.slots.get(ghost.index) else {
            continue;
        };
        if ghost.result && model.ghost_big {
            frame.fill(
                slot.left - 4.0 * unit,
                slot.top - 4.0 * unit,
                slot.width + 8.0 * unit,
                slot.height + 8.0 * unit,
                0x30300000,
            );
        } else {
            frame.fill(slot.left, slot.top, slot.width, slot.height, 0x30300000);
        }
        if let Some(icon) = crate::hud::item::item_icon_look(ghost.def, unit.round() as u32, 0) {
            frame.draw(&icon, slot.left, slot.top, slot.width, slot.height);
        }
        frame.fill(slot.left, slot.top, slot.width, slot.height, 0x30303030);
        if ghost.result && ghost.count > 1 {
            let text = ghost.count.to_string();
            let width = crate::hud::creative::font::width(&text, 0);
            crate::hud::creative::font::draw_at(
                frame,
                slot.left / unit + 16.0 - width - 1.0,
                slot.top / unit + 9.0,
                &text,
                unit,
                0xFFFFFF,
                true,
            );
        }
    }
}

fn draw_ghosts(frame: &mut Frame, model: &Model) {
    for decor in &model.layout.decor {
        let Some(index) = decor.slot else {
            continue;
        };
        // 原版只在槽为空且没有被拖动预览覆盖时绘制占位图标
        let empty = model.icons.get(index).map_or(true, |icon| icon.is_none());
        if !empty || model.drag_indices.contains(&index) {
            continue;
        }
        match decor.cycle {
            Some(sprites) => draw_cycle(frame, decor, sprites, model.now, model.cycle_at),
            None => draw_decor(frame, decor),
        }
    }
}

/// 原版 CyclingSlotBackground：每 30 tick 换图，前 4 tick 与上一张交叉淡入
fn draw_cycle(frame: &mut Frame, decor: &Decor, sprites: &[&'static str], now: u64, origin: u64) {
    let elapsed = now.saturating_sub(origin);
    let step = elapsed / CYCLE_PERIOD_MS;
    let phase = elapsed % CYCLE_PERIOD_MS;
    let current = (step % sprites.len() as u64) as usize;
    if step > 0 && phase < CYCLE_FADE_MS {
        let progress = phase as f32 / CYCLE_FADE_MS as f32;
        let previous = (current + sprites.len() - 1) % sprites.len();
        draw_sprite(
            frame,
            sprites[previous],
            decor,
            ((1.0 - progress) * 255.0) as u32,
        );
        draw_sprite(frame, sprites[current], decor, (progress * 255.0) as u32);
    } else {
        draw_sprite(frame, sprites[current], decor, 255);
    }
}

fn draw_decor(frame: &mut Frame, decor: &Decor) {
    draw_sprite(frame, decor.sprite, decor, 255);
}

fn draw_sprite(frame: &mut Frame, name: &str, decor: &Decor, alpha: u32) {
    let Some(sprite) = crate::hud::sprite::load(name) else {
        return;
    };
    if alpha >= 255 {
        frame.draw(&sprite, decor.left, decor.top, decor.width, decor.height);
    } else {
        frame.draw_alpha(
            &sprite,
            decor.left,
            decor.top,
            decor.width,
            decor.height,
            alpha,
        );
    }
}

fn draw_highlight(frame: &mut Frame, model: &Model, index: usize, name: &str) {
    let Some(slot) = model.layout.slots.get(index) else {
        return;
    };
    let Some(sprite) = crate::hud::sprite::load(name) else {
        return;
    };
    let unit = (slot.width / 16.0).max(1.0);
    frame.draw(
        &sprite,
        slot.left - 4.0 * unit,
        slot.top - 4.0 * unit,
        24.0 * unit,
        24.0 * unit,
    );
}

/// 只重绘玩家区域，供动画与光标跟随的局部呈现使用；`None` 时恢复背景。
pub fn draw_player(
    frame: &mut Frame,
    layout: &Layout,
    background: &Sprite,
    preview: Option<&Sprite>,
) {
    let Some(clip) = player_clip(layout) else {
        return;
    };
    let Some(player) = layout.player.as_ref() else {
        return;
    };
    frame.set_clip(Some(clip));
    frame.clear();
    let unit = layout.unit;
    frame.draw(
        background,
        layout.origin,
        0.0,
        layout.image.0 as f32 * unit,
        layout.image.1 as f32 * unit,
    );
    if let Some(preview) = preview {
        frame.draw(
            preview,
            player.left,
            player.top,
            player.width,
            player.height,
        );
    }
    frame.set_clip(None);
}

pub fn player_clip(layout: &Layout) -> Option<Clip> {
    let player = layout.player.as_ref()?;
    Some(Clip {
        left: player.left.floor() as i32,
        top: player.top.floor() as i32,
        right: (player.left + player.width).ceil() as i32,
        bottom: (player.top + player.height).ceil() as i32,
    })
}
