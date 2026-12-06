use super::animation::schedule_anim;
use super::icons::refresh_icons;
use super::labels::label_alpha;
use super::placement::{apply_metrics, build_overlay, initial_position, update_drop_zones};
use super::*;

pub fn render(state: &mut State) {
    let Some(config) = state.config.clone() else {
        return;
    };

    let scale = state.host.gui_scale();
    let icons_stale = state.icon_scale != scale;
    if icons_stale {
        state.icon_scale = scale;
    }
    let layout = layout::compute(
        scale,
        config.offhand(),
        config.visibility(),
        config.elements.absorbing.max_i(),
        state.label.is_some(),
    );
    update_drop_zones(state, &layout);

    let Some(style) = &state.style else { return };
    let width = layout.width.ceil().max(1.0) as u32;
    let height = layout.height.ceil().max(1.0) as u32;

    let (mut x, mut y) = match &state.rect {
        Some(rect) => (
            rect.x + (rect.core_left - layout.core_left).round() as i32,
            rect.y + rect.height as i32 - height as i32,
        ),
        None => initial_position(state, &config, width, height, layout.content_top),
    };
    if let Some(moving) = &state.moving {
        let cursor = state.host.cursor();
        x = moving.origin.0 + cursor.x - moving.cursor.x;
        y = moving.origin.1 + cursor.y - moving.cursor.y;
    }
    let work = state.host.work_area();
    x = x.clamp(work.left, (work.right - width as i32).max(work.left));
    y = y.clamp(work.top, (work.bottom - height as i32).max(work.top));

    let mut model = config.clone();
    apply_metrics(&mut model, &state.metrics);

    let needs_frame = state
        .frame
        .as_ref()
        .map(|f| f.width != width || f.height != height)
        .unwrap_or(true);
    if needs_frame {
        state.frame = Some(Frame::new(width, height));
    }
    let overlay = build_overlay(
        &model,
        &state.icons,
        state.hover,
        state.drop_hover,
        state.selected,
        state.drag.as_ref(),
        state.heart_flash,
        state.air_burst,
    );

    let Some(frame) = &mut state.frame else {
        return;
    };

    draw::draw(frame, &layout, style, &model, &state.icons, &overlay);
    if let Some(label) = &state.label {
        let alpha = label_alpha(label, host::ticks());
        if alpha > 0.0 {
            text::draw_label(
                frame,
                &layout,
                &label.text,
                label.color,
                (alpha * 255.0) as u8,
            );
        }
    }

    state.host.set_band(layout.content_top);
    state.host.present(frame, x, y);

    let previous = state.rect.take();
    let resized = previous
        .as_ref()
        .map(|rect| rect.height != height || (rect.core_left - layout.core_left).abs() > 0.5)
        .unwrap_or(false);
    state.layout = Some(layout);
    state.rect = Some(Rect {
        x,
        y,
        height,
        core_left: layout.core_left,
    });
    if resized && state.moving.is_none() {
        persist_position(state);
    }
    update_drag_icon(state);

    if state.visible {
        if !state.shown {
            state.shown = true;
            state.host.show();
            state.host.park();
        }
    } else if state.shown {
        state.shown = false;
        state.host.hide();
        dragicon::hide("hud");
    }
    schedule_anim(state);
    // 跨分辨率显示器后按新尺寸重解码图标；refresh_icons 会再触发一次绘制
    if icons_stale {
        refresh_icons(state);
    }
}

/// 拖动浮层用独立窗口跟随光标，不画进状态栏帧里。
pub(super) fn update_drag_icon(state: &State) {
    let Some(rect) = &state.rect else { return };
    let icon = state
        .drag
        .as_ref()
        .and_then(|drag| state.icons.get(drag.source as usize))
        .and_then(|icon| icon.as_ref());

    match (state.drag.as_ref(), icon) {
        (Some(drag), Some(icon)) => dragicon::show(
            "hud",
            &icon.sprite,
            rect.x + drag.x.round() as i32,
            rect.y + drag.y.round() as i32,
        ),
        _ => dragicon::hide("hud"),
    }
}
