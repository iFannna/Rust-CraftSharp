//! 状态栏绘制。

use std::rc::Rc;

use crate::hud::config::{Element, HudConfig};
use crate::hud::layout::{self, Layout};
use crate::hud::random::JavaRandom;
use crate::hud::sprite::{self, Frame, Sprite};

pub struct SlotIcon {
    pub sprite: Rc<Sprite>,
    /// 原版物品堆叠数量；文件图标为 1
    pub count: u16,
}

pub struct Overlay<'a> {
    pub hover_slot: i32,
    /// 外部文件拖入时命中的格子
    pub drop_hover_slot: i32,
    pub selected_slot: i32,
    pub dimmed_slot: i32,
    pub drag: Option<&'a SlotIcon>,
    pub drag_source: i32,
    pub drag_target: i32,
    /// 当前 tick，20 tick/s
    pub tick: u32,
    /// 向上取整后的生命值，单位半心
    pub health_current: i32,
    /// 显示用生命值，受伤后延迟追平
    pub health_display: i32,
    /// 生命容器与白闪是否处于闪烁相位
    pub health_blink: bool,
    /// 生命、食物、空气的动画开关
    pub health_regen: bool,
    pub food_regen: bool,
    pub air_regen: bool,
    /// 空气破裂的泡泡区间 [from, to)
    pub air_burst: Option<(i32, i32)>,
}

impl Default for Overlay<'_> {
    fn default() -> Self {
        Overlay {
            hover_slot: -1,
            drop_hover_slot: -1,
            selected_slot: -1,
            dimmed_slot: -1,
            drag: None,
            drag_source: -1,
            drag_target: -1,
            tick: 0,
            health_current: 0,
            health_display: 0,
            health_blink: false,
            health_regen: true,
            food_regen: true,
            air_regen: true,
            air_burst: None,
        }
    }
}

struct RowSprites {
    background: Rc<Sprite>,
    full: Rc<Sprite>,
    half: Rc<Sprite>,
    background_flash: Rc<Sprite>,
    full_flash: Rc<Sprite>,
    half_flash: Rc<Sprite>,
}

fn sprite_or(name: &str, fallback: &str) -> Rc<Sprite> {
    sprite::load(name)
        .or_else(|| sprite::load(fallback))
        .unwrap_or_else(|| Rc::new(Sprite { width: 0, height: 0, pixels: Vec::new() }))
}

fn health_row(style: &str) -> RowSprites {
    let prefix = if style.is_empty() { String::new() } else { format!("{style}_") };
    let container = if style.contains("hardcore") {
        "hud/heart/container_hardcore.png".to_string()
    } else if style == "vehicle" {
        "hud/heart/container_vehicle.png".to_string()
    } else {
        "hud/heart/container.png".to_string()
    };
    let container_flash = if style.contains("hardcore") {
        "hud/heart/container_hardcore_blinking.png"
    } else {
        "hud/heart/container_blinking.png"
    };
    RowSprites {
        background: sprite_or(&container, "hud/heart/container.png"),
        full: sprite_or(&format!("hud/heart/{prefix}full.png"), "hud/heart/full.png"),
        half: sprite_or(&format!("hud/heart/{prefix}half.png"), "hud/heart/half.png"),
        background_flash: sprite_or(container_flash, "hud/heart/container_blinking.png"),
        full_flash: sprite_or(&format!("hud/heart/{prefix}full_blinking.png"), "hud/heart/full_blinking.png"),
        half_flash: sprite_or(&format!("hud/heart/{prefix}half_blinking.png"), "hud/heart/half_blinking.png"),
    }
}

fn food_row(style: &str) -> RowSprites {
    let suffix = if style == "hunger" { "_hunger" } else { "" };
    RowSprites {
        background: sprite_or(&format!("hud/food/food_empty{suffix}.png"), "hud/food/food_empty.png"),
        full: sprite_or(&format!("hud/food/food_full{suffix}.png"), "hud/food/food_full.png"),
        half: sprite_or(&format!("hud/food/food_half{suffix}.png"), "hud/food/food_half.png"),
        background_flash: sprite_or(&format!("hud/food/food_empty{suffix}.png"), "hud/food/food_empty.png"),
        full_flash: sprite_or(&format!("hud/food/food_full{suffix}.png"), "hud/food/food_full.png"),
        half_flash: sprite_or(&format!("hud/food/food_half{suffix}.png"), "hud/food/food_half.png"),
    }
}

fn absorbing_row(style: &str) -> RowSprites {
    let hardcore = style == "hardcore";
    let prefix = if hardcore { "absorbing_hardcore" } else { "absorbing" };
    let container = if hardcore { "hud/heart/container_hardcore.png" } else { "hud/heart/container.png" };
    let container_flash = if hardcore {
        "hud/heart/container_hardcore_blinking.png"
    } else {
        "hud/heart/container_blinking.png"
    };
    RowSprites {
        background: sprite_or(container, "hud/heart/container.png"),
        full: sprite_or(&format!("hud/heart/{prefix}_full.png"), "hud/heart/absorbing_full.png"),
        half: sprite_or(&format!("hud/heart/{prefix}_half.png"), "hud/heart/absorbing_half.png"),
        background_flash: sprite_or(container_flash, "hud/heart/container_blinking.png"),
        full_flash: sprite_or(&format!("hud/heart/{prefix}_full_blinking.png"), "hud/heart/absorbing_full_blinking.png"),
        half_flash: sprite_or(&format!("hud/heart/{prefix}_half_blinking.png"), "hud/heart/absorbing_half_blinking.png"),
    }
}

pub struct FrameStyle {
    health: RowSprites,
    food: RowSprites,
    absorbing: RowSprites,
    exp_background: Rc<Sprite>,
    exp_progress: Rc<Sprite>,
    hotbar: Rc<Sprite>,
    hotbar_offhand: Rc<Sprite>,
    hotbar_selection: Rc<Sprite>,
    saturation_full: Rc<Sprite>,
    saturation_half: Rc<Sprite>,
    air: Rc<Sprite>,
    air_empty: Rc<Sprite>,
    air_bursting: Rc<Sprite>,
    armor_empty: Rc<Sprite>,
    armor_full: Rc<Sprite>,
    armor_half: Rc<Sprite>,
}

impl FrameStyle {
    pub fn load(config: &HudConfig) -> Self {
        let elements = &config.elements;
        let exp_prefix = if elements.exp_bar.style == "jump" { "jump_bar" } else { "experience_bar" };
        FrameStyle {
            health: health_row(&elements.health.style),
            food: food_row(&elements.food.style),
            absorbing: absorbing_row(&elements.absorbing.style),
            exp_background: sprite_or(&format!("hud/experience_bar/{exp_prefix}_background.png"), "hud/experience_bar/experience_bar_background.png"),
            exp_progress: sprite_or(&format!("hud/experience_bar/{exp_prefix}_progress.png"), "hud/experience_bar/experience_bar_progress.png"),
            hotbar: sprite_or("hud/hotbar/hotbar.png", "hud/hotbar/hotbar.png"),
            hotbar_offhand: sprite_or("hud/hotbar/hotbar_offhand.png", "hud/hotbar/hotbar_offhand.png"),
            hotbar_selection: sprite_or("hud/hotbar/hotbar_selection.png", "hud/hotbar/hotbar_selection.png"),
            saturation_full: sprite_or("hud/food/saturation_full.png", "hud/food/saturation_full.png"),
            saturation_half: sprite_or("hud/food/saturation_half.png", "hud/food/saturation_half.png"),
            air: sprite_or("hud/air/air.png", "hud/air/air.png"),
            air_empty: sprite_or("hud/air/air_empty.png", "hud/air/air_empty.png"),
            air_bursting: sprite_or("hud/air/air_bursting.png", "hud/air/air_bursting.png"),
            armor_empty: sprite_or("hud/armor/armor_empty.png", "hud/armor/armor_empty.png"),
            armor_full: sprite_or("hud/armor/armor_full.png", "hud/armor/armor_full.png"),
            armor_half: sprite_or("hud/armor/armor_half.png", "hud/armor/armor_half.png"),
        }
    }
}

pub fn draw(frame: &mut Frame, layout: &Layout, style: &FrameStyle, config: &HudConfig, icons: &[Option<SlotIcon>], overlay: &Overlay) {
    frame.clear();
    let visible = layout.visible;
    let core_left = layout.core_left;
    let core_right = core_left + layout.core_width;
    let icon = layout.icon_size;
    let gap = layout.gap;

    if visible.hotbar && layout.offhand.left {
        let rect = layout.offhand_box_rect(0);
        frame.draw(&style.hotbar_offhand, rect.left, rect.top, rect.width, rect.height);
    }
    if visible.hotbar && layout.offhand.right {
        let rect = layout.offhand_box_rect(1);
        frame.draw_mirrored(&style.hotbar_offhand, rect.left, rect.top, rect.width, rect.height);
    }

    // 随机偏移按原版抽取顺序生成：吸收心、生命心、食物、空气
    let mut rng = JavaRandom::new(overlay.tick as i64 * 312871);
    let current = overlay.health_current;
    let overlap_blink = overlay.health_regen && overlay.health_blink;
    // 只有吸收元素可见时才计入吸收量，和原版 currentHealth + absorption 对齐
    let absorption = if visible.absorbing {
        config.elements.absorbing.value.ceil() as i32
    } else {
        0
    };
    let low_health = overlay.health_regen && current + absorption <= 4;

    if visible.absorbing {
        draw_absorbing(
            frame,
            &style.absorbing,
            core_left,
            layout,
            &config.elements.absorbing,
            overlap_blink,
            low_health,
            &mut rng,
        );
    }
    if visible.health {
        let element = &config.elements.health;
        let display = if overlay.health_regen {
            overlay.health_display
        } else {
            current
        };
        let blink = overlay.health_regen && overlay.health_blink;
        draw_heart_row(
            frame,
            &style.health,
            core_left,
            layout.health_top,
            icon,
            gap,
            layout.health_pitch,
            element.max_i(),
            current,
            display,
            blink,
            low_health,
            &mut rng,
        );
    }
    if visible.armor {
        draw_row(frame, &style.armor_empty, &style.armor_full, &style.armor_half, core_left, core_right, layout.armor_top, icon, gap, &config.elements.armor, false);
    }
    if visible.food {
        let food = &config.elements.food;
        draw_food(frame, &style.food, core_right, layout.food_top, icon, gap, food, overlay.food_regen, overlay.tick, &mut rng);
        draw_saturation(frame, &style.saturation_full, &style.saturation_half, core_right, layout.food_top, icon, gap, food.saturation, food.max);
    }
    if visible.air {
        draw_air(frame, &style.air_empty, &style.air, &style.air_bursting, core_right, layout.air_top, icon, gap, &config.elements.air, overlay, &mut rng);
    }
    if visible.exp_bar {
        let element = &config.elements.exp_bar;
        frame.draw(&style.exp_background, core_left, layout.exp_top, layout.core_width, layout.exp_height);
        // 进度按 183 GUI 像素换算，贴图按该宽度裁切右侧
        let progress = ((element.value / 100.0 * 183.0).floor() as i32).clamp(0, 183);
        if progress > 0 {
            frame.draw_source(
                &style.exp_progress,
                0,
                0,
                (progress as u32).min(style.exp_progress.width),
                style.exp_progress.height,
                core_left,
                layout.exp_top,
                progress as f32 * layout.scale,
                layout.exp_height,
            );
        }
        draw_level(frame, layout, element);
    }
    if visible.hotbar {
        frame.draw(&style.hotbar, core_left, layout.hotbar_top, layout.core_width, layout.hotbar_height);
    }

    if visible.hotbar {
        for index in 0..9 {
            let rect = layout.slot_icon_rect(index);
            draw_slot_icon(frame, icons, overlay, index + 2, rect.left, rect.top, layout.slot_size);
        }
        if layout.offhand.left {
            let rect = layout.offhand_icon_rect(0);
            draw_slot_icon(frame, icons, overlay, 0, rect.left, rect.top, rect.width);
        }
        if layout.offhand.right {
            let rect = layout.offhand_icon_rect(1);
            draw_slot_icon(frame, icons, overlay, 1, rect.left, rect.top, rect.width);
        }
    }

    let selection = if overlay.drag.is_some() {
        overlay.drag_target
    } else if overlay.drop_hover_slot >= 2 {
        // 外部文件拖入时优先显示落点，不受当前选中影响
        overlay.drop_hover_slot
    } else if overlay.selected_slot >= 2 {
        overlay.selected_slot
    } else {
        overlay.hover_slot
    };
    if visible.hotbar && (2..=10).contains(&selection) {
        let rect = layout.selection_rect(selection - 2);
        frame.draw(&style.hotbar_selection, rect.left, rect.top, rect.width, rect.height);
    }

}

/// 等级数字：四向描边后画正文，行顶比经验条顶高 LEVEL_LINE_LIFT；0 级不显示
fn draw_level(frame: &mut Frame, layout: &Layout, element: &Element) {
    let level = element.level_value.round() as i32;
    if level <= 0 {
        return;
    }
    let text = level.to_string();
    let unit = layout.scale;
    let width = (crate::hud::creative::font::width(&text, 0) * unit).round();
    let x = (layout.core_left + (layout.core_width - width) / 2.0) / unit;
    let y = layout.exp_top / unit - layout::LEVEL_LINE_LIFT;
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        crate::hud::creative::font::draw_at(frame, x + dx, y + dy, &text, unit, 0x000000, false);
    }
    crate::hud::creative::font::draw_at(frame, x, y, &text, unit, 0x80FF20, false);
}

fn draw_slot_icon(frame: &mut Frame, icons: &[Option<SlotIcon>], overlay: &Overlay, index: i32, left: f32, top: f32, size: f32) {
    let Some(Some(icon)) = icons.get(index as usize) else {
        return;
    };
    if overlay.drag.is_some() && overlay.drag_source == index {
        return;
    }
    if overlay.dimmed_slot == index {
        frame.draw_alpha(&icon.sprite, left, top, size, size, 128);
        return;
    }
    frame.draw(&icon.sprite, left, top, size, size);
    if icon.count > 1 {
        let unit = size / 16.0;
        let text = icon.count.to_string();
        let width = crate::hud::creative::font::width(&text, 0);
        let x = left / unit + 16.0 - width - 1.0;
        let y = top / unit + 9.0;
        crate::hud::creative::font::draw_at(frame, x, y, &text, unit, 0xFFFFFF, true);
    }
}

fn draw_row(frame: &mut Frame, background: &Rc<Sprite>, full: &Rc<Sprite>, half: &Rc<Sprite>, left: f32, right: f32, top: f32, icon: f32, gap: f32, element: &Element, right_aligned: bool) {
    let slots = (element.max_i() / 2).max(0);
    let full_count = (element.value / 2.0).floor() as i32;
    let has_half = (element.value as i32) % 2 == 1;
    let step = icon + gap;

    for index in 0..slots {
        let x = if right_aligned {
            right - (index + 1) as f32 * step + gap
        } else {
            left + index as f32 * step
        };
        frame.draw(background, x, top, icon, icon);
        if index < full_count {
            frame.draw(full, x, top, icon, icon);
        } else if index == full_count && has_half {
            frame.draw(half, x, top, icon, icon);
        }
    }
}

/// 生命心：容器数 ceil(max/2)，每行 10 格向上生长，半边按 ceil 后的生命值比较
#[allow(clippy::too_many_arguments)]
fn draw_heart_row(
    frame: &mut Frame,
    row: &RowSprites,
    left: f32,
    top: f32,
    icon: f32,
    gap: f32,
    pitch: f32,
    max: i32,
    current: i32,
    display: i32,
    blink: bool,
    low_health: bool,
    rng: &mut JavaRandom,
) {
    let slots = (max as f32 / 2.0).ceil() as i32;
    let step = icon + gap;

    for index in (0..slots).rev() {
        let line = index / 10;
        let column = index % 10;
        let x = left + column as f32 * step;
        let mut y = top - line as f32 * pitch;
        if low_health {
            y += rng.next_int_bound(2) as f32;
        }
        frame.draw(if blink { &row.background_flash } else { &row.background }, x, y, icon, icon);
        let halves = index * 2;
        if blink && halves < display {
            let sprite = if halves + 1 == display { &row.half_flash } else { &row.full_flash };
            frame.draw(sprite, x, y, icon, icon);
        }
        if halves < current {
            let sprite = if halves + 1 == current { &row.half } else { &row.full };
            frame.draw(sprite, x, y, icon, icon);
        }
    }
}

/// 吸收心：每行 10 格，行号从下往上，容器参与白闪但心不闪
fn draw_absorbing(
    frame: &mut Frame,
    row: &RowSprites,
    left: f32,
    layout: &Layout,
    element: &Element,
    blink: bool,
    low_health: bool,
    rng: &mut JavaRandom,
) {
    let slots = (element.max / 2.0).ceil() as i32;
    let step = layout.icon_size + layout.gap;
    let halves = element.value.ceil() as i32;

    for index in (0..slots).rev() {
        let line = (index as f32 / layout::ABSORBING_PER_ROW).floor();
        let column = index as f32 % layout::ABSORBING_PER_ROW;
        let x = left + column * step;
        let mut y = layout.absorbing.top
            + (layout.absorbing.rows as f32 - 1.0 - line) * (layout.icon_size + layout.absorbing.row_gap);
        if low_health {
            y += rng.next_int_bound(2) as f32;
        }
        let container = if blink { &row.background_flash } else { &row.background };
        frame.draw(container, x, y, layout.icon_size, layout.icon_size);
        if index * 2 + 2 <= halves {
            frame.draw(&row.full, x, y, layout.icon_size, layout.icon_size);
        } else if index * 2 + 1 == halves {
            frame.draw(&row.half, x, y, layout.icon_size, layout.icon_size);
        }
    }
}

/// 食物：空底格常驻，满格与半格按半边叠画，饱和度耗尽时整行抖动
#[allow(clippy::too_many_arguments)]
fn draw_food(
    frame: &mut Frame,
    row: &RowSprites,
    right: f32,
    top: f32,
    icon: f32,
    gap: f32,
    element: &Element,
    regen: bool,
    tick: u32,
    rng: &mut JavaRandom,
) {
    let slots = 10;
    let step = icon + gap;
    let halves = element.value.round() as i32;
    let period = halves.max(0) as u32 * 3 + 1;
    let jiggle = regen && element.saturation <= 0.0 && tick % period == 0;

    for index in 0..slots {
        let x = right - (index + 1) as f32 * step + gap;
        let mut y = top;
        if jiggle {
            y += (rng.next_int_bound(3) - 1) as f32;
        }
        frame.draw(&row.background, x, y, icon, icon);
        if index * 2 + 2 <= halves {
            frame.draw(&row.full, x, y, icon, icon);
        } else if index * 2 + 1 == halves {
            frame.draw(&row.half, x, y, icon, icon);
        }
    }
}

/// 空气：按比例换算满泡与空泡的个数，泡泡索引 0 在最右
fn draw_air(frame: &mut Frame, empty: &Rc<Sprite>, full: &Rc<Sprite>, bursting: &Rc<Sprite>, right: f32, top: f32, icon: f32, gap: f32, element: &Element, overlay: &Overlay, rng: &mut JavaRandom) {
    let slots = 10;
    let step = icon + gap;
    let max = element.max.max(1.0);
    let ratio = (element.value / max).clamp(0.0, 1.0);
    let full_count = (((ratio - 2.0 / 300.0) * slots as f32).ceil() as i32).clamp(0, slots);
    let empty_count = slots - ((ratio * slots as f32).ceil() as i32).clamp(0, slots);
    let anim = overlay.air_regen;
    // 全空时每隔一 tick 抖动一次
    let bob = anim && empty_count >= slots && overlay.tick % 2 == 0;

    for index in 0..slots {
        let x = right - (index + 1) as f32 * step + gap;
        let mut y = top;
        if let (Some((from, to)), true) = (overlay.air_burst, anim) {
            if index >= from && index < to {
                frame.draw(bursting, x, y, icon, icon);
                continue;
            }
        }
        if bob {
            y += rng.next_int_bound(2) as f32;
        }
        let sprite = if index < full_count { full } else { empty };
        frame.draw(sprite, x, y, icon, icon);
    }
}

fn draw_saturation(frame: &mut Frame, full: &Rc<Sprite>, half: &Rc<Sprite>, right: f32, top: f32, icon: f32, gap: f32, value: f32, max: f32) {
    let slots = (max.round() as i32 / 2).max(0);
    let step = icon + gap;
    let full_count = (value / 2.0).floor() as i32;
    let has_half = (value as i32) % 2 == 1;

    for index in 0..slots {
        let x = right - (index + 1) as f32 * step + gap;
        if index < full_count {
            frame.draw(full, x, top, icon, icon);
        } else if index == full_count && has_half {
            frame.draw(half, x, top, icon, icon);
        }
    }
}
