//! 创造样式的呈现：脏区计算、窗口提交与各层绘制。

use super::super::surface::present_drag;
use super::super::*;
use super::held::{main_hand, off_hand, refresh_tooltip};
use super::sync::saved_id;
use super::{pending_icons, slot_id, CreativeState, TIMER_CREATIVE};
use crate::hud::creative;
use crate::hud::creative::layout as cl;
use crate::hud::item::menu::Slot;
use crate::hud::creative::screen::{Input, Screen};
use crate::hud::creative::Kind;
use crate::hud::inventory::layout::SlotIcon;
use crate::slots::SlotItem;

/// 只重绘文件格所在区域，供文件悬停、拖动等局部更新使用。
pub(crate) fn render_slots(state: &mut State, slots: &[usize]) {
    let Some((x, y, _, _)) = state.rect else {
        return;
    };
    for index in slots {
        let Some(slot) = state.layout.slots.get(*index) else {
            continue;
        };
        let clip = crate::hud::sprite::Clip {
            left: slot.left.floor() as i32,
            top: slot.top.floor() as i32,
            right: (slot.left + slot.width).ceil() as i32,
            bottom: (slot.top + slot.height).ceil() as i32,
        };
        draw_creative(state, Some(clip));
        if let (Some(dib), Some(frame)) = (&state.dib, &state.frame) {
            w::present_rect(state.hwnd, frame, dib, x, y, clip);
        }
    }
}

/// 创造样式需要持续刷新物品动画与 3D 预览。
pub(crate) fn sync_timer(state: &mut State) {
    let wanted = state.visible && state.creative.is_some();
    if wanted == state.creative_timer {
        return;
    }
    state.creative_timer = wanted;
    // SAFETY: 只设置/停止自身窗口定时器
    unsafe {
        if wanted {
            w::SetTimer(state.hwnd, TIMER_CREATIVE, 16, 0);
        } else {
            w::KillTimer(state.hwnd, TIMER_CREATIVE);
        }
    }
}

pub(crate) fn render_now(state: &mut State) {
    if state.creative.is_none() {
        return;
    }
    present_creative(
        state,
        Damage {
            full: true,
            regions: Vec::new(),
        },
    );
}

pub(crate) fn sync_overlays(state: &mut State) {
    refresh_tooltip(state);
    let Some(view) = state.creative.as_ref() else {
        return;
    };
    let content = view.screen.menu.carried.clone();
    let cursor = view.screen.cursor;
    items::show_carried_content(state, content, cursor);
}

#[derive(Default)]
struct Damage {
    full: bool,
    regions: Vec<crate::hud::sprite::Clip>,
}

impl Damage {
    fn add(&mut self, clip: crate::hud::sprite::Clip) {
        if self.full {
            return;
        }
        for region in &mut self.regions {
            if overlaps(*region, clip) {
                *region = union(*region, clip);
                return;
            }
        }
        if self.regions.len() < 8 {
            self.regions.push(clip);
        } else {
            let merged = self
                .regions
                .iter()
                .fold(clip, |acc, region| union(acc, *region));
            self.regions.clear();
            self.regions.push(merged);
        }
    }
}

fn overlaps(a: crate::hud::sprite::Clip, b: crate::hud::sprite::Clip) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

fn union(a: crate::hud::sprite::Clip, b: crate::hud::sprite::Clip) -> crate::hud::sprite::Clip {
    crate::hud::sprite::Clip {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

fn region_of(rect: cl::Rect) -> crate::hud::sprite::Clip {
    crate::hud::sprite::Clip {
        left: rect.x.floor() as i32 - 1,
        top: rect.y.floor() as i32 - 1,
        right: (rect.x + rect.w).ceil() as i32 + 1,
        bottom: (rect.y + rect.h).ceil() as i32 + 1,
    }
}

pub(crate) fn tick(state: &mut State) {
    let now = w::ticks();
    let point = w::to_client(state.hwnd, w::cursor_pos());
    let mut damage = Damage::default();
    let content;
    let cursor;

    {
        let Some(view) = state.creative.as_mut() else {
            return;
        };
        view.screen.set_cursor((point.x as f32, point.y as f32));
        let update = view
            .screen
            .handle(Input::Tick { now_ms: now }, &view.layout);
        if view.dirty || update.redraw {
            damage.full = true;
        }
        view.dirty = false;

        if update.animated {
            for rect in creative::draw::animated_regions(&view.screen, &view.layout) {
                damage.add(region_of(rect));
            }
        }
        if view.screen.cursor != view.last_cursor {
            for rect in creative::draw::cursor_regions(&view.screen, &view.layout) {
                damage.add(region_of(rect));
            }
            view.last_cursor = view.screen.cursor;
        }
        if view.screen.hover != view.last_hover {
            let previous = view.last_hover;
            let hovered = view.screen.hover;
            for slot in previous.into_iter().chain(hovered) {
                if let Some(rect) = creative::draw::hover_region(&view.layout, &view.screen, slot) {
                    damage.add(region_of(rect));
                }
            }
            view.last_hover = view.screen.hover;
        }
        let drag: Vec<Slot> = view.screen.drag_slots().to_vec();
        if drag.len() != view.last_drag.len() {
            damage.full = true;
            view.last_drag = drag;
        }
        if view.screen.kind() == Kind::Inventory {
            damage.add(region_of(view.layout.player_preview()));
        }

        content = view.screen.menu.carried.clone();
        cursor = view.screen.cursor;
    }

    present_creative(state, damage);
    items::show_carried_content(state, content, cursor);
    refresh_tooltip(state);
}

fn present_creative(state: &mut State, damage: Damage) {
    let Some((x, y, width, height)) = state.rect else {
        return;
    };
    if state
        .frame
        .as_ref()
        .map(|frame| frame.width != width || frame.height != height)
        .unwrap_or(true)
    {
        state.frame = Some(Frame::new(width, height));
    }
    if state
        .dib
        .as_ref()
        .map(|dib| dib.width != width || dib.height != height)
        .unwrap_or(true)
    {
        state.dib = Dib::new(width, height);
    }
    if damage.full {
        draw_creative(state, None);
        if let (Some(dib), Some(frame)) = (&state.dib, &state.frame) {
            w::present(state.hwnd, frame, dib, x, y);
        }
    } else {
        for clip in &damage.regions {
            draw_creative(state, Some(*clip));
            if let (Some(dib), Some(frame)) = (&state.dib, &state.frame) {
                w::present_rect(state.hwnd, frame, dib, x, y, *clip);
            }
        }
    }
    if state.visible && !state.shown {
        state.shown = true;
        // SAFETY: 只显示窗口
        unsafe {
            w::ShowWindow(state.hwnd, w::SW_SHOWNOACTIVATE);
        }
    }
    // 拖拽浮层是独立分层窗口，创造样式也必须在这里同步显示/收回
    present_drag(state);
}

fn draw_creative(state: &mut State, clip: Option<crate::hud::sprite::Clip>) {
    crate::hud::item::set_main_hand(main_hand(state));
    crate::hud::item::set_offhand(off_hand(state));
    let Some(view) = state.creative.as_ref() else {
        crate::hud::item::clear_main_hand();
        crate::hud::item::clear_offhand();
        return;
    };
    let unit = view.layout.unit();
    let show_model = state.config.show_model;
    let Some(frame) = state.frame.as_mut() else {
        crate::hud::item::clear_main_hand();
        crate::hud::item::clear_offhand();
        return;
    };
    frame.set_clip(clip);
    let blocked = |slot: Slot| view.screen.menu.has_file(slot);
    creative::draw::render_with(
        frame,
        &view.layout,
        &view.screen,
        &blocked,
        state.file_carry_icon.as_ref(),
        state.config.hover_effect,
    );
    // 关闭 3D 模型时用面板底图盖住预览区域
    if !show_model && view.screen.kind() == Kind::Inventory {
        if let Some(background) = sprite::load("gui/container/creative_inventory/tab_inventory.png")
        {
            let area = view.layout.player_preview();
            let panel = view.layout.panel();
            let sx = ((area.x - panel.x) / unit).round().max(0.0) as u32;
            let sy = ((area.y - panel.y) / unit).round().max(0.0) as u32;
            let sw = (area.w / unit).round().max(1.0) as u32;
            let sh = (area.h / unit).round().max(1.0) as u32;
            frame.draw_source(&background, sx, sy, sw, sh, area.x, area.y, area.w, area.h);
        }
    }
    let dragged = state
        .drag
        .as_ref()
        .and_then(|drag| state.layout.slots.get(drag.source))
        .map(|slot| slot.id.as_str());
    draw_files(
        frame,
        &view.layout,
        &view.screen,
        &state.layout,
        &state.icons,
        dragged,
        unit,
    );
    if view.screen.kind() == Kind::Hotbar {
        let scope = state.config.scope();
        draw_saved(frame, view, &scope, &state.app, unit);
    }
    // 外部文件拖入时抬高命中的文件格
    if let Some(index) = state.drop_hover {
        if let Some(slot) = state.layout.slots.get(index) {
            frame.fill(slot.left, slot.top, slot.width, slot.height, 0x8080_8080);
        }
    }
    frame.set_clip(None);
    crate::hud::item::clear_main_hand();
    crate::hud::item::clear_offhand();
}

/// 快捷栏页：在保存行上覆盖文件图标。
fn draw_saved(
    frame: &mut Frame,
    view: &CreativeState,
    scope: &slots::Scope,
    app: &AppHandle,
    unit: f32,
) {
    let size = (16.0 * unit).round().max(1.0) as u32;
    let start = view.screen.row_index();
    for local in 0..cl::GRID_ROWS as usize {
        for col in 0..cl::GRID_COLS as usize {
            let global = start + local;
            let Some(SlotItem::File { path, .. }) = slots::get(scope, &saved_id(global, col))
            else {
                continue;
            };
            let key = format!("{size}|{path}");
            let Some(icon) = view.saved_icons.get(&key).and_then(Option::as_ref) else {
                spawn_saved_icon(app, &key, &path, size);
                continue;
            };
            let rect = view.layout.slot(local as u8, col as u8);
            frame.draw(icon, rect.x, rect.y, 16.0 * unit, 16.0 * unit);
        }
    }
}

fn spawn_saved_icon(app: &AppHandle, key: &str, path: &str, size: u32) {
    let key = key.to_string();
    let path = path.to_string();
    {
        let Ok(mut pending) = pending_icons().lock() else {
            return;
        };
        if !pending.insert(key.clone()) {
            return;
        }
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let decoded = crate::icons::decoded(&path, false, size);
        let _ = app.run_on_main_thread(move || {
            if let Ok(mut pending) = pending_icons().lock() {
                pending.remove(&key);
            }
            let sprite = decoded.map(|decoded| {
                std::rc::Rc::new(sprite::from_rgba(
                    decoded.size,
                    decoded.size,
                    &decoded.pixels,
                ))
            });
            super::super::with_state(|state| {
                if let Some(view) = state.creative.as_mut() {
                    view.saved_icons.insert(key, sprite);
                    view.dirty = true;
                }
                surface::render(state);
            });
        });
    });
}

/// 文件图标覆盖在被占用的格子上。
fn draw_files(
    frame: &mut Frame,
    layout: &cl::Layout,
    screen: &Screen,
    file_layout: &Layout,
    icons: &[Option<SlotIcon>],
    dragged: Option<&str>,
    unit: f32,
) {
    for slot in screen.menu.inventory.slots() {
        if !screen.menu.has_file(slot) {
            continue;
        }
        let Some(id) = slot_id(slot) else { continue };
        if dragged == Some(id.as_str()) {
            continue;
        }
        let Some(rect) = creative::draw::slot_rect(layout, screen, slot) else {
            continue;
        };
        let index = layout::slot_index(file_layout, &id);
        let Some(icon) = index
            .and_then(|index| icons.get(index))
            .and_then(Option::as_ref)
        else {
            continue;
        };
        frame.draw(&icon.sprite, rect.x, rect.y, 16.0 * unit, 16.0 * unit);
    }
}
