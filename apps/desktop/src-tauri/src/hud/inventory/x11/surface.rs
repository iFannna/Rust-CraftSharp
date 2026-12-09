use super::*;

pub(super) fn render(state: &mut State) {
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
    let dimmed = state
        .config
        .cut_slot
        .as_deref()
        .and_then(|id| layout::slot_index(&state.layout, id));
    let hover = state.drop_hover.or(state.hover);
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
    let book = enchant.as_ref().and_then(|view| {
        let open = view.offers.iter().any(|offer| offer.cost != 0);
        crate::hud::inventory::enchant::book::render(
            state.unit,
            if open { 1.0 } else { 0.0 },
            0.0,
        )
    });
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
        drag_indices: &[],
        drag_icon: None,
        drag_count: None,
        dimmed,
        now: host::ticks(),
        cycle_at: 0,
        enchant: enchant.as_ref(),
        book: book.as_deref(),
        lang: crate::hud::creative::language_index(),
        ghosts: &[],
        ghost_big: false,
    };
    let Some(frame) = &mut state.frame else {
        return;
    };
    draw::draw(frame, &model);
    present(state);
}

pub(super) fn present(state: &mut State) {
    // 先映射并提层，再写像素，避免被遮挡过的区域留下旧画面
    if state.visible && !state.shown {
        state.shown = true;
        state.host.show();
        state.host.focus();
        state.host.raise();
        // 映射完成前提交的帧会被 mutter 丢弃，映射后再补两帧
        state.redraws = 2;
        state.host.timer(TIMER_REDRAW, 120, true);
    }

    if let (Some(drag), Some(origin)) = (&state.drag, state.rect) {
        if let Some(Some(icon)) = state.icons.get(drag.source) {
            dragicon::show(
                "inventory",
                &icon.sprite,
                origin.0 + drag.x.round() as i32,
                origin.1 + drag.y.round() as i32,
            );
        }
    } else {
        dragicon::hide("inventory");
    }

    if let (Some((x, y, _, _)), Some(frame)) = (state.rect, state.frame.as_ref()) {
        state.host.present(frame, x, y);
    }
}
