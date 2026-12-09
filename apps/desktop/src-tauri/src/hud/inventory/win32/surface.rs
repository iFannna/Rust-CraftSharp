use super::hooks::live_hover;
use super::*;
use crate::hud::inventory::enchant::book;
use crate::hud::sprite::Clip;

pub(super) fn render(state: &mut State) {
    if state.creative.is_some() {
        cycle::sync_timer(state);
        enchant::sync_timer(state);
        recipe::sync_timer(state);
        super::recipe_book::sync_timer(state);
        creative::render_now(state);
        return;
    }
    ensure_surface(state);
    paint(state, None);
    present(state);
    cycle::sync_timer(state);
    enchant::sync_timer(state);
    recipe::sync_timer(state);
    super::recipe_book::sync_timer(state);
}

/// 只重绘给定格子所在区域，悬停与扫格不再整窗合成
pub(super) fn render_slots(state: &mut State, slots: &[usize]) {
    if state.creative.is_some() {
        creative::render_slots(state, slots);
        return;
    }
    ensure_surface(state);
    let mut clips: Vec<Clip> = Vec::with_capacity(slots.len());
    for index in slots {
        let Some(slot) = state.layout.slots.get(*index) else {
            continue;
        };
        let clip = Clip {
            left: slot.left.floor() as i32,
            top: slot.top.floor() as i32,
            right: (slot.left + slot.width).ceil() as i32,
            bottom: (slot.top + slot.height).ceil() as i32,
        };
        if !clips.contains(&clip) {
            clips.push(clip);
        }
    }
    for clip in clips {
        paint(state, Some(clip));
        present_clip(state, clip);
    }
}

/// 只重绘附魔台右侧三档位区域。
pub(super) fn render_rows(state: &mut State) {
    if state.creative.is_some() || state.layout.rows.is_empty() {
        return;
    }
    ensure_surface(state);
    let rows = &state.layout.rows;
    let clip = Clip {
        left: rows
            .iter()
            .map(|row| row.left)
            .fold(f32::MAX, f32::min)
            .floor() as i32,
        top: rows
            .iter()
            .map(|row| row.top)
            .fold(f32::MAX, f32::min)
            .floor() as i32,
        right: rows
            .iter()
            .map(|row| row.left + row.width)
            .fold(f32::MIN, f32::max)
            .ceil() as i32,
        bottom: rows
            .iter()
            .map(|row| row.top + row.height)
            .fold(f32::MIN, f32::max)
            .ceil() as i32,
    };
    paint(state, Some(clip));
    present_clip(state, clip);
}

/// 只重绘附魔台悬浮书区域。
pub(super) fn render_book(state: &mut State) {
    if state.creative.is_some() || state.layout.rows.is_empty() {
        return;
    }
    ensure_surface(state);
    let unit = state.unit;
    let clip = Clip {
        left: (book::LEFT * unit).floor() as i32,
        top: (book::TOP * unit).floor() as i32,
        right: ((book::LEFT + book::WIDTH) * unit).ceil() as i32,
        bottom: ((book::TOP + book::HEIGHT) * unit).ceil() as i32,
    };
    paint(state, Some(clip));
    present_clip(state, clip);
}

/// 合成书轮换时钟只重绘整窗，内容变化集中且频率低
pub(super) fn render_panel(state: &mut State) {
    render(state);
}

fn ensure_surface(state: &mut State) {
    let width = state.layout.width.ceil().max(1.0) as u32;
    let height = state.layout.height.ceil().max(1.0) as u32;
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
}

fn progress(state: &State) -> Option<draw::ProgressView> {
    let ratio = |value: u16, total: u16| {
        if total == 0 {
            0.0
        } else {
            value as f32 / total as f32
        }
    };
    let cook = |kind: u8| {
        Some(draw::ProgressView {
            kind,
            cook: ratio(state.cook_progress, state.cook_time),
            burn: ratio(state.burn, state.burn_total),
            brew: 0.0,
            uses: 0.0,
        })
    };
    match state.style.file {
        "furnace.png" => cook(0),
        "blast_furnace.png" => cook(1),
        "smoker.png" => cook(2),
        "brewing_stand.png" => Some(draw::ProgressView {
            kind: 3,
            cook: 0.0,
            burn: 0.0,
            brew: ratio(state.brew_progress, 400),
            uses: ratio(state.brew_uses, 20),
        }),
        _ => None,
    }
}

fn paint(state: &mut State, clip: Option<Clip>) {
    let dimmed = state
        .config
        .cut_slot
        .as_deref()
        .and_then(|id| layout::slot_index(&state.layout, id));
    let hover_slot = if state.shift_sweeping && state.left_down {
        live_hover(state)
    } else {
        state.hover
    };
    let hover = if state.config.hover_effect || state.drop_hover.is_some() {
        state.drop_hover.or(hover_slot)
    } else {
        None
    };

    let drag_icon = match state.items.drag.as_ref() {
        Some(_) => match state.items.menu.carried.as_ref() {
            Some(crate::hud::item::menu::Content::Item(stack)) => crate::hud::item::item_icon_look(
                stack.def,
                state.unit.round() as u32,
                crate::hud::items::tint_look(stack.components.as_deref()),
            ),
            Some(crate::hud::item::menu::Content::File(_)) => state.file_carry_icon.clone(),
            None => None,
        },
        None => None,
    };
    let drag_indices: &[usize] = state
        .items
        .drag
        .as_ref()
        .map(|drag| drag.indices.as_slice())
        .unwrap_or(&[]);
    let drag_count = match (state.items.drag.as_ref(), state.items.menu.carried_item()) {
        (Some(drag), Some(stack)) => {
            let count =
                crate::hud::item::menu::Menu::drag_place_count(drag.slots.len(), drag.kind, stack);
            (count > 1).then_some(count)
        }
        _ => None,
    };
    let enchant = if state.layout.rows.is_empty() {
        None
    } else {
        let scope = state.config.scope();
        let item_slot = layout::slot_index(&state.layout, "enchanting_item");
        let item = match item_slot {
            Some(index) if state.drag_source == Some(index) => None,
            _ => slots::get(&scope, "enchanting_item"),
        };
        let lapis = match slots::get(&scope, "enchanting_lapis") {
            Some(SlotItem::Item { item, count, .. }) if item == "minecraft:lapis_lazuli" => count,
            _ => 0,
        };
        Some(crate::hud::inventory::enchant::view(
            crate::hud::inventory::enchant::seed::current(),
            item.as_ref(),
            state.config.bookshelf_count,
            lapis,
            state.enchant_hover,
        ))
    };
    let now = w::ticks();
    let book_sprite = enchant.as_ref().and_then(|_| {
        let (open, flip) = state.book.frame(now);
        book::render(state.unit, open, flip)
    });
    let ghosts = super::recipe_book::ghosts(state);
    let anvil = if recipe::anvil_active(state) {
        let text = &state.anvil.text;
        Some(draw::AnvilView {
            name: text.text(),
            cursor: text.cursor,
            selection: text.selection(),
            editable: state.anvil.input.is_some(),
            error: state.anvil.error,
            preedit: text.preedit.clone(),
            cost: state.anvil.cost,
        })
    } else {
        None
    };
    let model = draw::Model {
        layout: &state.layout,
        background: &state.background,
        icons: &state.icons,
        hover,
        player: state.preview.as_deref(),
        drag_source: state
            .drag
            .as_ref()
            .map(|drag| drag.source)
            .or(state.drag_source),
        drag_indices,
        drag_icon: drag_icon.as_deref(),
        drag_count,
        dimmed,
        now: w::ticks(),
        cycle_at: state.cycle_at,
        enchant: enchant.as_ref(),
        book: book_sprite.as_deref(),
        lang: state.lang,
        anvil,
        progress: progress(state),
        loom: recipe::loom_view(state),
        stone: recipe::stone_view(state),
        ghosts: &ghosts,
        ghost_big: state.style.file == "crafting_table.png",
    };

    let mut frame = state.frame.take();
    if let Some(frame) = frame.as_mut() {
        frame.set_clip(clip);
        draw::draw(frame, &model);
        super::recipe_book::paint(state, frame);
        frame.set_clip(None);
    }
    state.frame = frame;
}

/// 只重绘玩家区域，动画与光标跟随不触碰其他像素。
pub(super) fn render_preview(state: &mut State) {
    if state.creative.is_some() {
        return;
    }
    let width = state.layout.width.ceil().max(1.0) as u32;
    let height = state.layout.height.ceil().max(1.0) as u32;
    let sized = state
        .frame
        .as_ref()
        .map(|frame| frame.width == width && frame.height == height)
        .unwrap_or(false);
    if !sized {
        render(state);
        return;
    }
    let Some(clip) = draw::player_clip(&state.layout) else {
        return;
    };
    let preview = state.preview.clone();
    if let Some(frame) = state.frame.as_mut() {
        draw::draw_player(frame, &state.layout, &state.background, preview.as_deref());
    }
    present_clip(state, clip);
}

fn present_clip(state: &mut State, clip: Clip) {
    if let (Some(dib), Some((x, y, _, _)), Some(frame)) = (&state.dib, state.rect, &state.frame) {
        w::present_rect(state.hwnd, frame, dib, x, y, clip);
    }
}

pub(super) fn present(state: &mut State) {
    present_drag(state);

    if let (Some(dib), Some((x, y, _, _)), Some(frame)) = (&state.dib, state.rect, &state.frame) {
        w::present(state.hwnd, frame, dib, x, y);
    }

    if state.visible && !state.shown {
        state.shown = true;
        // SAFETY: 只显示窗口
        unsafe {
            w::ShowWindow(state.hwnd, w::SW_SHOWNOACTIVATE);
        }
    }
}

/// 拖动或分发时浮层只跟随光标移动，不触发整窗重绘
pub(super) fn present_drag(state: &State) {
    if let (Some(drag), Some(origin)) = (&state.drag, state.rect) {
        if let Some(Some(icon)) = state.icons.get(drag.source) {
            dragicon::show(
                "inventory",
                &icon.sprite,
                origin.0 + drag.x.round() as i32,
                origin.1 + drag.y.round() as i32,
            );
        }
    } else if state.drag_source.is_none() {
        dragicon::hide("inventory");
    }
}
