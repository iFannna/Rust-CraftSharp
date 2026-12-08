//! 附魔台档位交互：悬停提示、扣除青金石与等级、附魔后重掷。

use super::icons::refresh_icons;
use super::surface::{render, render_rows};
use super::tips::hide_tooltip;
use super::*;

use crate::hud::creative::Run;
use crate::hud::inventory::enchant::{self as core, names, seed};

const NAME: u32 = 0xAAAAAA;
const SUFFIX: u32 = 0xFFFFFF;

fn scope(state: &State) -> slots::Scope {
    state.config.scope()
}

/// 输入格的物品与“档位是否有成本”，即原版书本的开合目标
fn input(state: &State) -> (Option<SlotItem>, bool) {
    let scope = scope(state);
    let item = slots::get(&scope, "enchanting_item");
    let open = core::roll::offers(
        seed::current(),
        core::roll::candidate(item.as_ref()),
        state.config.bookshelf_count,
    )
    .iter()
    .any(|offer| offer.cost != 0);
    (item, open)
}

pub(super) fn sync_timer(state: &mut State) {
    let wanted = if state.visible && state.creative.is_none() && !state.layout.rows.is_empty() {
        let (item, open) = input(state);
        state.book.needs_tick(item.as_ref(), open)
    } else {
        false
    };
    if wanted == state.book_timer {
        return;
    }
    state.book_timer = wanted;
    // SAFETY: 只设置/停止自身窗口定时器
    unsafe {
        if wanted {
            state.book.restart(w::ticks());
            w::SetTimer(state.hwnd, TIMER_BOOK, 16, 0);
        } else {
            w::KillTimer(state.hwnd, TIMER_BOOK);
        }
    }
}

pub(super) fn on_tick(state: &mut State) {
    if !state.visible || state.creative.is_some() || state.layout.rows.is_empty() {
        sync_timer(state);
        return;
    }
    let (item, open) = input(state);
    state.book.tick(item.as_ref(), open, w::ticks());
    super::surface::render_book(state);
    sync_timer(state);
}

pub(super) fn row_at(
    layout: &crate::hud::inventory::layout::Layout,
    x: f32,
    y: f32,
) -> Option<usize> {
    core::row_at(layout, x, y)
}

fn view(state: &State) -> core::View {
    let scope = scope(state);
    let item_slot = layout::slot_index(&state.layout, "enchanting_item");
    let item = match item_slot {
        Some(index) if state.drag_source == Some(index) => None,
        _ => slots::get(&scope, "enchanting_item"),
    };
    let lapis = match slots::get(&scope, "enchanting_lapis") {
        Some(SlotItem::Item { item, count, .. }) if item == "minecraft:lapis_lazuli" => count,
        _ => 0,
    };
    core::view(
        seed::current(),
        item.as_ref(),
        state.config.bookshelf_count,
        lapis,
        state.enchant_hover,
    )
}

pub(super) fn hover(state: &mut State, row: Option<usize>) {
    let changed = state.enchant_hover != row;
    state.enchant_hover = row;
    match row {
        Some(index) => {
            state.hover = None;
            state.tooltip_slot = None;
            hide_tooltip(state);
            if changed {
                render_rows(state);
            }
            show_tooltip(state, index);
        }
        None => {
            tooltip::hide();
            if changed {
                render_rows(state);
            }
        }
    }
}

fn show_tooltip(state: &State, row: usize) {
    let view = view(state);
    let Some(clue) = view.offers[row].clue else {
        return;
    };
    let cost = row as i32 + 1;
    let mut lines: Vec<Vec<Run>> = Vec::new();
    lines.push(vec![
        Run {
            text: names::fullname(clue.index, clue.level, state.lang),
            color: NAME,
            flags: 0,
        },
        Run {
            text: " . . . ?".into(),
            color: SUFFIX,
            flags: 0,
        },
    ]);
    let mut extras = Vec::new();
    if view.lapis > 0 {
        extras.push(Run {
            text: names::lapis_line(cost, state.lang),
            color: NAME,
            flags: 0,
        });
    }
    if crate::settings::custom_exp_level().is_some() {
        extras.push(Run {
            text: names::level_line(cost, state.lang),
            color: NAME,
            flags: 0,
        });
    }
    if !extras.is_empty() {
        lines.push(Vec::new());
        lines.extend(extras.into_iter().map(|run| vec![run]));
    }
    let work = w::work_area(state.hwnd);
    let work = tooltip::RectF {
        left: work.left as f32,
        right: work.right as f32,
        bottom: work.bottom as f32,
    };
    let cursor = w::cursor_pos();
    tooltip::show_runs(
        &lines,
        state.unit,
        (cursor.x as f32, cursor.y as f32),
        &work,
    );
}

pub(super) fn click(state: &mut State, row: usize) {
    let view = view(state);
    if !view.enabled(row) || view.offers[row].list.is_empty() {
        return;
    }
    let scope = scope(state);
    let Some(item) = slots::get(&scope, "enchanting_item") else {
        return;
    };
    let Some(enchanted) = core::enchant(&item, &view.offers[row].list) else {
        return;
    };
    let cost = row as u16 + 1;
    let mut sets = Vec::new();
    let mut clears = Vec::new();
    match &item {
        // 输入格上限 1：旧数据里残留的整组只附魔一件，其余挪回背包
        SlotItem::Item {
            item: id,
            count,
            variant,
            enchantments,
            damage,
            name,
            repair_cost,
            components,
        } if *count > 1 => {
            let Some(free) = items::free_inventory_slot(state) else {
                return;
            };
            let one = match enchanted {
                SlotItem::Item {
                    item,
                    variant,
                    enchantments,
                    damage,
                    name,
                    repair_cost,
                    components,
                    ..
                } => SlotItem::Item {
                    item,
                    count: 1,
                    variant,
                    enchantments,
                    damage,
                    name,
                    repair_cost,
                    components,
                },
                other => other,
            };
            sets.push((
                free,
                SlotItem::Item {
                    item: id.clone(),
                    count: count - 1,
                    variant: *variant,
                    enchantments: enchantments.clone(),
                    damage: *damage,
                    name: name.clone(),
                    repair_cost: *repair_cost,
                    components: components.clone(),
                },
            ));
            sets.push(("enchanting_item".to_string(), one));
        }
        _ => sets.push(("enchanting_item".to_string(), enchanted)),
    }
    // 青金石不再是门槛：有就按成本扣减，不足时扣光
    if let Some(SlotItem::Item {
        item,
        count,
        variant,
        ..
    }) = slots::get(&scope, "enchanting_lapis")
    {
        if item == "minecraft:lapis_lazuli" {
            let take = cost.min(count);
            if count > take {
                sets.push((
                    "enchanting_lapis".to_string(),
                    SlotItem::Item {
                        item,
                        count: count - take,
                        variant,
                        enchantments: Vec::new(),
                        damage: 0,
                        name: None,
                        repair_cost: 0,
                        components: None,
                    },
                ));
            } else {
                clears.push("enchanting_lapis".to_string());
            }
        }
    }
    slots::update_many(&scope, sets, clears);
    super::items::sync_from_slots(state);
    refresh_icons(state);
    if let Some(level) = crate::settings::custom_exp_level() {
        let next = (level - (cost as i32)).max(0) as i64;
        let _ = crate::settings::set_custom_exp_level(&state.app, next);
    }
    seed::reroll(&state.app);
    if state.config.enchant_sound {
        crate::hud::sound::enchant(state.config.enchant_volume);
    }
    state.enchant_hover = None;
    tooltip::hide();
    render(state);
}
