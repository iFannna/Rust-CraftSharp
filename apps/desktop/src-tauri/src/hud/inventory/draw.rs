//! 容器绘制：背景、格子图标、悬停蒙版与玩家预览。

use crate::hud::sprite::{Clip, Frame, Sprite};

use super::layout::{Layout, SlotIcon};

/// 与 Canvas 一致的半透明蒙版色，已预乘 alpha
const HOVER_WHITE: u32 = 0x8080_8080;
const HOVER_GREEN: u32 = 0x7021_7025;

pub struct Model<'a> {
    pub layout: &'a Layout,
    pub background: &'a Sprite,
    pub icons: &'a [Option<SlotIcon>],
    pub hover: Option<usize>,
    pub hover_green: bool,
    /// 原生光栅化的玩家预览，尺寸与 `layout.player` 一致
    pub player: Option<&'a Sprite>,
    pub drag_source: Option<usize>,
    pub dimmed: Option<usize>,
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

    if let Some(index) = model.hover {
        if let Some(slot) = model.layout.slots.get(index) {
            let color = if model.hover_green {
                HOVER_GREEN
            } else {
                HOVER_WHITE
            };
            frame.fill(slot.left, slot.top, slot.width, slot.height, color);
        }
    }

    if let Some(player) = model.layout.player.as_ref() {
        if let Some(preview) = model.player {
            frame.draw(preview, player.left, player.top, player.width, player.height);
        }
    }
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
