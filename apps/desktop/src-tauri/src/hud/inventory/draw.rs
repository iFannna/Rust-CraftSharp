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
}

pub fn draw(frame: &mut Frame, model: &Model) {
    frame.clear();
    frame.draw(
        model.background,
        0.0,
        0.0,
        model.layout.width,
        model.layout.height,
    );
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
        crate::hud::creative::font::draw_at(frame, 8.0, 6.0, title, unit, color, false);
        crate::hud::creative::font::draw_at(
            frame,
            8.0,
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
    draw_frames(frame, model);

    if let Some(index) = model.hover {
        draw_highlight(frame, model, index, "gui/sprites/container/slot_highlight_back.png");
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
            frame.draw_alpha(&icon.sprite, slot.left, slot.top, slot.width, slot.height, 128);
            continue;
        }
        frame.draw(&icon.sprite, slot.left, slot.top, slot.width, slot.height);
        if icon.count > 1 {
            let unit = (slot.width / 16.0).max(1.0);
            let text = icon.count.to_string();
            let width = crate::hud::creative::font::width(&text, 0);
            let x = (slot.left + slot.width) / unit - width - 1.0;
            let y = slot.top / unit + 9.0;
            crate::hud::creative::font::draw_at(frame, x, y, &text, unit, 0xFFFFFF, true);
        }
    }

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
        draw_highlight(frame, model, index, "gui/sprites/container/slot_highlight_front.png");
    }

    if let Some(player) = model.layout.player.as_ref() {
        if let Some(preview) = model.player {
            frame.draw(preview, player.left, player.top, player.width, player.height);
        }
    }
}

fn draw_frames(frame: &mut Frame, model: &Model) {
    for decor in &model.layout.decor {
        if decor.slot.is_none() {
            draw_decor(frame, decor);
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
    frame.draw(background, 0.0, 0.0, layout.width, layout.height);
    if let Some(preview) = preview {
        frame.draw(preview, player.left, player.top, player.width, player.height);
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
