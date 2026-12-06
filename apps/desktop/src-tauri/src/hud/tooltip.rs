//! Tooltip 原生窗口：原版九宫格底图、Unifont 换行文本、自动定位。
//! 九宫格参数取自 `tooltip/background.png.mcmeta` 与 `frame.png.mcmeta`。

use std::cell::RefCell;
use std::hash::{Hash, Hasher};

use serde::Deserialize;

use crate::hud::host::{Event, Host, Options};
use crate::hud::sprite::{self, Frame};
use crate::hud::text;

const DECLARED_SIZE: u32 = 100;
const BACKGROUND_BORDER: u32 = 9;
const FRAME_BORDER: u32 = 10;
const PADDING_PIXELS: f32 = 12.0;
const FONT_PIXELS: f32 = 8.0;
const LINE_HEIGHT_PIXELS: f32 = 10.0;
const FIRST_LINE_GAP_PIXELS: f32 = 12.0;
const SHADOW_OFFSET_PIXELS: f32 = 0.53;
const MAX_WIDTH_PIXELS: f32 = 150.0;
const SIDE_OFFSET_PIXELS: f32 = 2.0;
const SCREEN_MARGIN_PIXELS: f32 = 5.0;
/// `DefaultTooltipPositioner` 的光标锚点偏移
const CURSOR_OFFSET_PIXELS: f32 = 12.0;

#[derive(Clone, Debug, Deserialize)]
pub struct TooltipLineCfg {
    pub text: String,
    pub color: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct TooltipAnchor {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct TooltipWork {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// 原生窗口直接使用的提示行，颜色已解析。
pub struct TooltipLine {
    pub text: String,
    pub color: u32,
}

pub fn parse_lines(lines: Vec<TooltipLineCfg>) -> Vec<TooltipLine> {
    lines
        .into_iter()
        .map(|line| TooltipLine { text: line.text, color: text::parse_color(&line.color) })
        .collect()
}

#[derive(Clone, Copy)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

struct TooltipWindow {
    host: Host,
    frame: Option<Frame>,
    /// 内容指纹，光标移动时直接复用已排版好的帧
    key: u64,
    origin: Option<(i32, i32)>,
    shown: bool,
}

fn ignore(_: Event) {}

thread_local! {
    static WINDOW: RefCell<Option<TooltipWindow>> = const { RefCell::new(None) };
}

fn with_window<T>(f: impl FnOnce(&mut TooltipWindow) -> T) -> Option<T> {
    WINDOW.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let options = Options { click_through: true, desktop: false, panel: false };
            let Some(host) =
                Host::create("CraftSharpTooltip", "CraftSharp Tooltip", options, ignore)
            else {
                return None;
            };
            *slot = Some(TooltipWindow {
                host,
                frame: None,
                key: 0,
                origin: None,
                shown: false,
            });
        }
        Some(f(slot.as_mut()?))
    })
}

pub fn hide() {
    // 只收已经创建过的窗口，不在关闭时顺手创建
    WINDOW.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(window) = slot.as_mut() else { return };
        if window.shown {
            window.shown = false;
            window.origin = None;
            window.host.hide();
        }
    });
}

/// 显示在元素旁边的提示框。`unit` 是物品栏一个 MC 像素对应的物理像素，
/// 锚点与工作区都是屏幕物理像素。
pub fn show(lines: &[TooltipLine], unit: f32, anchor: &RectF, work: &RectF) {
    if lines.is_empty() {
        hide();
        return;
    }
    with_window(|window| {
        let changed = ensure_frame(window, lines, unit);
        let Some(frame) = &window.frame else { return };
        let (width, height) = (frame.width as f32, frame.height as f32);
        let margin = SCREEN_MARGIN_PIXELS * unit;
        let mut x = anchor.right + SIDE_OFFSET_PIXELS * unit;
        if x + width > work.right {
            x = anchor.left - width - SIDE_OFFSET_PIXELS * unit;
        }
        x = x.max(work.left);
        let mut y = anchor.top + (anchor.bottom - anchor.top - height) / 2.0;
        if y + height > work.bottom {
            y = work.bottom - height - margin;
        }
        if y < work.top {
            y = work.top + margin;
        }
        present(window, changed, x.round() as i32, y.round() as i32);
    });
}

/// 跟随屏幕光标的提示框，定位与 `DefaultTooltipPositioner` 一致。
/// 光标与工作区都是屏幕物理像素。
pub fn show_cursor(lines: &[TooltipLine], unit: f32, cursor: (f32, f32), work: &RectF) {
    if lines.is_empty() {
        hide();
        return;
    }
    with_window(|window| {
        let changed = ensure_frame(window, lines, unit);
        present_cursor(window, unit, cursor, work, changed);
    });
}

/// 原版物品提示：内容由创造数据生成，与文件提示共用同一个窗口和定位。
pub fn show_item(
    def: u16,
    lang: usize,
    advanced: bool,
    unit: f32,
    cursor: (f32, f32),
    work: &RectF,
) {
    let lines = crate::hud::creative::item_tooltip(def, lang, advanced);
    if lines.is_empty() {
        hide();
        return;
    }
    with_window(|window| {
        let changed = ensure_runs(window, &lines, unit);
        present_cursor(window, unit, cursor, work, changed);
    });
}

/// 已排好的原版提示行（创造界面的标签、物品、丢弃格等）。
/// 空行时不动窗口，交给文件提示自行隐藏。
pub fn show_runs(
    lines: &[Vec<crate::hud::creative::Run>],
    unit: f32,
    cursor: (f32, f32),
    work: &RectF,
) {
    if lines.is_empty() {
        return;
    }
    with_window(|window| {
        let changed = ensure_runs(window, lines, unit);
        present_cursor(window, unit, cursor, work, changed);
    });
}

fn present_cursor(
    window: &mut TooltipWindow,
    unit: f32,
    cursor: (f32, f32),
    work: &RectF,
    changed: bool,
) {
    let Some(frame) = &window.frame else { return };
    let (width, height) = (frame.width as f32, frame.height as f32);
    let text_width = width / unit - PADDING_PIXELS * 2.0;
    let text_height = height / unit - PADDING_PIXELS * 2.0;
    let mouse_x = cursor.0 / unit;
    let mouse_y = cursor.1 / unit;
    let mut anchor_x = mouse_x + CURSOR_OFFSET_PIXELS;
    let mut anchor_y = mouse_y - CURSOR_OFFSET_PIXELS;
    if anchor_x + text_width > work.right / unit {
        anchor_x = (mouse_x - CURSOR_OFFSET_PIXELS - text_width).max(work.left / unit + 4.0);
    }
    if anchor_y + text_height + 3.0 > work.bottom / unit {
        anchor_y = work.bottom / unit - (text_height + 3.0);
    }
    let x = ((anchor_x - CURSOR_OFFSET_PIXELS) * unit).round() as i32;
    let y = ((anchor_y - CURSOR_OFFSET_PIXELS) * unit).round() as i32;
    present(window, changed, x, y);
}

fn runs_key(lines: &[Vec<crate::hud::creative::Run>], unit: f32) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    unit.to_bits().hash(&mut hasher);
    for line in lines {
        for run in line {
            run.text.hash(&mut hasher);
            run.color.hash(&mut hasher);
            run.flags.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// 返回内容是否重画，未重画时只需要移动窗口
fn ensure_runs(
    window: &mut TooltipWindow,
    lines: &[Vec<crate::hud::creative::Run>],
    unit: f32,
) -> bool {
    let key = runs_key(lines, unit);
    if window.key == key && window.frame.is_some() {
        return false;
    }
    window.key = key;
    let (text_width, text_height) = crate::hud::creative::tooltip_size(lines);
    let width = ((text_width + PADDING_PIXELS * 2.0) * unit).ceil().max(1.0) as u32;
    let height = ((text_height + PADDING_PIXELS * 2.0) * unit).ceil().max(1.0) as u32;
    let mut frame = Frame::new(width, height);
    crate::hud::creative::draw_tooltip(&mut frame, lines, unit);
    window.frame = Some(frame);
    window.origin = None;
    true
}

fn content_key(lines: &[TooltipLine], unit: f32) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    unit.to_bits().hash(&mut hasher);
    for line in lines {
        line.text.hash(&mut hasher);
        line.color.hash(&mut hasher);
    }
    hasher.finish()
}

/// 返回内容是否重画，未重画时只需要移动窗口
fn ensure_frame(window: &mut TooltipWindow, lines: &[TooltipLine], unit: f32) -> bool {
    let key = content_key(lines, unit);
    if window.key == key && window.frame.is_some() {
        return false;
    }
    window.key = key;
    window.frame = layout(lines, unit).map(|tip| draw(&tip.rows, tip.width, tip.height, unit));
    window.origin = None;
    true
}

fn present(window: &mut TooltipWindow, changed: bool, x: i32, y: i32) {
    let Some(frame) = &window.frame else { return };
    if changed || !window.shown {
        window.host.present(frame, x, y);
        window.origin = Some((x, y));
    } else if window.origin != Some((x, y)) {
        window.host.move_to(x, y);
        window.origin = Some((x, y));
    }
    if !window.shown {
        window.shown = true;
        window.host.show();
        window.host.raise();
    }
}

struct Tip {
    rows: Vec<(String, u32)>,
    width: u32,
    height: u32,
}

fn layout(lines: &[TooltipLine], unit: f32) -> Option<Tip> {
    if lines.is_empty() {
        return None;
    }
    let padding = PADDING_PIXELS * unit;
    let font_px = FONT_PIXELS * unit;
    let max_width = MAX_WIDTH_PIXELS * unit;
    let content_max = (max_width - padding * 2.0).max(1.0);

    let mut rows: Vec<(String, u32)> = Vec::new();
    for line in lines {
        for text in wrap(&line.text, font_px, content_max) {
            rows.push((text, line.color));
        }
    }
    let mut natural = 0.0f32;
    for (text, _) in &rows {
        natural = natural.max(text::spaced_width(text, font_px, 0.0));
    }
    // 高度按原版行距：单行 8，多行 10 一行；外加 12 的上下留白
    let text_height = if rows.len() <= 1 {
        FONT_PIXELS
    } else {
        LINE_HEIGHT_PIXELS * rows.len() as f32
    };
    let width = (max_width
        .min(natural.ceil() + padding * 2.0)
        .max(BACKGROUND_BORDER as f32 * unit * 2.0))
    .ceil()
    .max(1.0) as u32;
    let height = (((text_height + PADDING_PIXELS * 2.0) * unit)
        .max(BACKGROUND_BORDER as f32 * unit * 2.0))
    .ceil()
    .max(1.0) as u32;
    Some(Tip {
        rows,
        width,
        height,
    })
}

fn wrap(text: &str, font_px: f32, max_width: f32) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    if text::spaced_width(text, font_px, 0.0) <= max_width {
        return vec![text.to_string()];
    }

    let mut rows = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if current.is_empty() {
            current.push(ch);
            continue;
        }
        let mut candidate = current.clone();
        candidate.push(ch);
        if text::spaced_width(&candidate, font_px, 0.0) <= max_width {
            current = candidate;
            continue;
        }

        // 从空格处回退，避免切断英文单词；没有断点就硬切
        let split = current.rfind(' ').filter(|index| *index > 0 && *index + 1 < current.len());
        match split {
            Some(index) => {
                rows.push(current[..index].to_string());
                let mut rest = current[index + 1..].to_string();
                rest.push(ch);
                current = rest;
            }
            None => {
                rows.push(current);
                current = ch.to_string();
            }
        }
    }
    if !current.is_empty() {
        rows.push(current);
    }
    rows
}

fn draw(rows: &[(String, u32)], width: u32, height: u32, unit: f32) -> Frame {
    let mut frame = Frame::new(width, height);
    let w = width as f32;
    let h = height as f32;
    if let Some(background) = sprite::load("gui/sprites/tooltip/background.png") {
        sprite::draw_nine_slice_gui(
            &mut frame,
            &background,
            DECLARED_SIZE,
            DECLARED_SIZE,
            BACKGROUND_BORDER,
            0.0,
            0.0,
            w,
            h,
            unit,
            false,
        );
    }
    if let Some(border) = sprite::load("gui/sprites/tooltip/frame.png") {
        sprite::draw_nine_slice_gui(
            &mut frame,
            &border,
            DECLARED_SIZE,
            DECLARED_SIZE,
            FRAME_BORDER,
            0.0,
            0.0,
            w,
            h,
            unit,
            true,
        );
    }

    let padding = PADDING_PIXELS * unit;
    let font_px = FONT_PIXELS * unit;
    let shadow = (SHADOW_OFFSET_PIXELS * unit).round();
    let mut top = padding;
    for (index, (text, color)) in rows.iter().enumerate() {
        if shadow > 0.0 {
            text::draw_line(&mut frame, padding + shadow, top + shadow, text, font_px, text::darken(*color), 255);
        }
        text::draw_line(&mut frame, padding, top, text, font_px, *color, 255);
        top += if index == 0 && rows.len() > 1 {
            FIRST_LINE_GAP_PIXELS
        } else {
            LINE_HEIGHT_PIXELS
        } * unit;
    }
    frame
}
