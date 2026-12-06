//! 容器样式里的原版物品：界面模型、与格子数据的双向同步、手持物与鼠标键盘交互。

use super::icons::refresh_icons;
use super::surface::render;
use super::tips::hide_tooltip;
use super::*;
use crate::hud::creative::menu::{DragKind, ItemStack, Menu, Slot};
use crate::hud::creative::{self, Held};
use crate::slots::SlotItem;

/// 手持物跟随光标的定时器
pub(super) const TIMER_CARRY: usize = 5;
const DOUBLE_CLICK_MS: u64 = 500;

pub(super) struct ItemPress {
    x: f32,
    y: f32,
    at: u64,
    button: u8,
}

pub(super) struct ItemDrag {
    kind: DragKind,
    slots: Vec<Slot>,
}

pub(super) struct ItemModel {
    pub menu: Menu,
    /// 布局格子下标到物品槽位的映射；`None` 表示文件专用区域（坐骑预览等）
    pub map: Vec<Option<Slot>>,
    press: Option<ItemPress>,
    pub(super) drag: Option<ItemDrag>,
    last_press: Option<(Option<Slot>, u64, u8)>,
    /// 主手挥臂起始时刻，3D 预览用
    pub swing_start: Option<u64>,
}

impl ItemModel {
    pub(super) fn new() -> ItemModel {
        ItemModel {
            menu: Menu::new(),
            map: Vec::new(),
            press: None,
            drag: None,
            last_press: None,
            swing_start: None,
        }
    }
}

pub(super) struct CarriedWindow {
    pub hwnd: w::Hwnd,
    frame: Option<Frame>,
    dib: Option<Dib>,
    size: (u32, u32),
    shown: bool,
    origin: Option<(i32, i32)>,
    key: (u16, u16, u32, u64),
}

pub(super) fn create_carried() -> CarriedWindow {
    let hwnd = w::create_named_window(
        "CraftSharpInventoryCarried",
        "物品栏手持物",
        carried_proc,
        w::WS_EX_TRANSPARENT,
    );
    CarriedWindow {
        hwnd,
        frame: None,
        dib: None,
        size: (0, 0),
        shown: false,
        origin: None,
        key: (0, 0, 0, 0),
    }
}

unsafe extern "system" fn carried_proc(
    hwnd: w::Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        w::WM_ERASEBKGND => 1,
        w::WM_MOUSEACTIVATE => w::MA_NOACTIVATE,
        w::WM_PAINT => {
            w::validate(hwnd);
            0
        }
        _ => w::DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

/// 布局变化后重建槽位映射；样式或共享开关切换时调用方负责先清空模型。
pub(super) fn rebuild_map(state: &mut State) {
    let mut extra = 0u8;
    let mut map = Vec::with_capacity(state.layout.slots.len());
    for slot in &state.layout.slots {
        let id = slot.id.as_str();
        let mapped = if let Some(index) = id
            .strip_prefix("hotbar_")
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|index| *index < 9)
        {
            Some(Slot::Hotbar(index))
        } else if let Some(index) = id
            .strip_prefix("inventory_")
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|index| *index < 27)
        {
            Some(Slot::Main(index))
        } else {
            match id {
                "helmet" => Some(Slot::Armor(0)),
                "chestplate" => Some(Slot::Armor(1)),
                "leggings" => Some(Slot::Armor(2)),
                "boots" => Some(Slot::Armor(3)),
                "offhand" => Some(Slot::Offhand),
                // 坐骑与鹦鹉螺是整体放置区，只承载文件
                "horse" | "nautilus" => None,
                _ => {
                    let index = extra;
                    extra += 1;
                    Some(Slot::Extra(index))
                }
            }
        };
        map.push(mapped);
    }
    state.items.menu.resize_extra(extra as usize);
    state.items.map = map;
}

pub(super) fn reset(state: &mut State) {
    state.items.menu = Menu::new();
    state.items.press = None;
    state.items.drag = None;
    state.items.last_press = None;
    state.items.swing_start = None;
    rebuild_map(state);
    sync_from_slots(state);
    hide_carried(state);
}

/// 外部数据变化（文件拖入、其他窗口操作）同步到界面模型，文件格标记为占用。
pub(super) fn sync_from_slots(state: &mut State) {
    let scope = state.config.scope();
    for (index, layout_slot) in state.layout.slots.iter().enumerate() {
        let Some(target) = state.items.map.get(index).copied().flatten() else {
            continue;
        };
        match slots::get(&scope, &layout_slot.id) {
            Some(SlotItem::File { .. }) => {
                state.items.menu.set_blocked(target, true);
                state.items.menu.inventory.set(target, None);
            }
            Some(SlotItem::Item {
                item,
                count,
                variant,
            }) => {
                state.items.menu.set_blocked(target, false);
                let stack =
                    creative::find_item(&item, variant).map(|def| ItemStack { def, count });
                state.items.menu.inventory.set(target, stack);
            }
            None => {
                state.items.menu.set_blocked(target, false);
                state.items.menu.inventory.set(target, None);
            }
        }
    }
}

/// 界面模型变化写回格子数据；被文件占用的格子跳过。
pub(super) fn sync_to_slots(state: &mut State) {
    let scope = state.config.scope();
    for (index, layout_slot) in state.layout.slots.iter().enumerate() {
        let Some(target) = state.items.map.get(index).copied().flatten() else {
            continue;
        };
        if state.items.menu.is_blocked(target) {
            continue;
        }
        let current = state.items.menu.inventory.stack(target);
        let stored = slots::get(&scope, &layout_slot.id);
        match current {
            Some(stack) => {
                let (id, variant) = creative::item_ref(stack.def);
                let item = SlotItem::item(id, stack.count, variant);
                if stored.as_ref() != Some(&item) {
                    slots::set(&scope, &layout_slot.id, item);
                }
            }
            None => {
                if matches!(stored, Some(SlotItem::Item { .. })) {
                    slots::clear(&scope, &layout_slot.id);
                }
            }
        }
    }
}

pub(super) fn content_at(state: &State, index: usize) -> Option<SlotItem> {
    let layout_slot = state.layout.slots.get(index)?;
    slots::get(&state.config.scope(), &layout_slot.id)
}

pub(super) fn is_file_at(state: &State, index: usize) -> bool {
    matches!(content_at(state, index), Some(SlotItem::File { .. }))
}

pub(super) fn map_slot(state: &State, index: usize) -> Option<Slot> {
    state.items.map.get(index).copied().flatten()
}

pub(super) fn layout_index(state: &State, id: &str) -> Option<usize> {
    layout::slot_index(&state.layout, id)
}

fn swing(state: &mut State) {
    state.items.swing_start = Some(w::ticks());
}

fn after_change(state: &mut State) {
    sync_to_slots(state);
    refresh_icons(state);
    sync_carried(state);
    render(state);
}

/// 左键按下：手持物品时开始分配拖拽；物品格与空格进入物品点击，文件格交给文件逻辑。
pub(super) fn on_left_down(state: &mut State, x: f32, y: f32, shift: bool) -> bool {
    if state.items.menu.carried.is_some() {
        state.items.press = None;
        state.items.drag = Some(ItemDrag {
            kind: DragKind::Even,
            slots: Vec::new(),
        });
        hide_tooltip(state);
        return true;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return false;
    };
    if is_file_at(state, index) {
        return false;
    }
    let Some(target) = map_slot(state, index) else {
        return false;
    };
    if shift {
        state.items.menu.quick_move(target);
        after_change(state);
        return true;
    }
    state.items.press = Some(ItemPress {
        x,
        y,
        at: w::ticks(),
        button: 0,
    });
    hide_tooltip(state);
    true
}

pub(super) fn on_left_up(state: &mut State, x: f32, y: f32) -> bool {
    let index = layout::slot_at(&state.layout, x, y);
    let target = index.and_then(|index| map_slot(state, index));
    let now = w::ticks();

    if let Some(drag) = state.items.drag.take() {
        if drag.slots.is_empty() {
            if click_carried(state, target, false, now) {
                state.items.last_press = Some((target, now, 0));
                return true;
            }
        } else {
            state.items.menu.drag_place(&drag.slots, drag.kind);
            after_change(state);
            state.items.last_press = Some((target, now, 0));
            return true;
        }
        state.items.last_press = Some((target, now, 0));
        return true;
    }

    let Some(press) = state.items.press.take() else {
        return false;
    };
    if press.button != 0 {
        return true;
    }
    let double = state
        .items
        .last_press
        .map(|(slot, at, button)| slot == target && button == 0 && now.saturating_sub(at) < DOUBLE_CLICK_MS)
        .unwrap_or(false);
    state.items.last_press = Some((target, now, 0));
    let Some(target) = target else {
        return true;
    };
    let _ = (press.x, press.y, press.at);
    if double && state.items.menu.carried.is_some() {
        let order: Vec<Slot> = state.items.menu.inventory.slots().collect();
        state.items.menu.pickup_all(&order, false);
        after_change(state);
        return true;
    }
    state.items.menu.pickup(target, false);
    after_change(state);
    true
}

/// 手持物品时的一次点击：放下、合并，或双击收拢；点击界面外丢弃。
fn click_carried(
    state: &mut State,
    target: Option<Slot>,
    secondary: bool,
    now: u64,
) -> bool {
    let Some(target) = target else {
        if state.items.menu.carried.is_some() {
            drop_carried(state, secondary);
            return true;
        }
        return false;
    };
    let double = state
        .items
        .last_press
        .map(|(slot, at, button)| slot == Some(target) && button == 0 && now.saturating_sub(at) < DOUBLE_CLICK_MS)
        .unwrap_or(false);
    if double && !secondary {
        let order: Vec<Slot> = state.items.menu.inventory.slots().collect();
        state.items.menu.pickup_all(&order, false);
    } else {
        state.items.menu.pickup(target, secondary);
    }
    after_change(state);
    true
}

fn drop_carried(state: &mut State, secondary: bool) {
    let Some(mut stack) = state.items.menu.carried else {
        return;
    };
    if secondary {
        stack.count = stack.count.saturating_sub(1);
        state.items.menu.carried = (stack.count > 0).then_some(stack);
    } else {
        state.items.menu.carried = None;
    }
    swing(state);
    after_change(state);
}

pub(super) fn on_right_down(state: &mut State, x: f32, y: f32) -> bool {
    if state.items.menu.carried.is_some() {
        state.items.press = None;
        state.items.drag = Some(ItemDrag {
            kind: DragKind::Odd,
            slots: Vec::new(),
        });
        hide_tooltip(state);
        return true;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return false;
    };
    if is_file_at(state, index) {
        return false;
    }
    if map_slot(state, index).is_none() {
        return false;
    }
    state.items.press = Some(ItemPress {
        x,
        y,
        at: w::ticks(),
        button: 1,
    });
    hide_tooltip(state);
    true
}

pub(super) fn on_right_up(state: &mut State, x: f32, y: f32) -> bool {
    let index = layout::slot_at(&state.layout, x, y);
    let target = index.and_then(|index| map_slot(state, index));
    let now = w::ticks();
    if let Some(drag) = state.items.drag.take() {
        if drag.slots.is_empty() {
            click_carried(state, target, true, now);
        } else {
            state.items.menu.drag_place(&drag.slots, drag.kind);
            after_change(state);
        }
        return true;
    }
    let Some(press) = state.items.press.take() else {
        return false;
    };
    let _ = press;
    if let Some(target) = target {
        state.items.menu.pickup(target, true);
        after_change(state);
    }
    true
}

pub(super) fn on_middle_down(state: &mut State, x: f32, y: f32) -> bool {
    if state.items.menu.carried.is_some() {
        state.items.drag = Some(ItemDrag {
            kind: DragKind::Clone,
            slots: Vec::new(),
        });
        return true;
    }
    let Some(index) = layout::slot_at(&state.layout, x, y) else {
        return false;
    };
    if is_file_at(state, index) {
        return false;
    }
    let Some(target) = map_slot(state, index) else {
        return false;
    };
    state.items.menu.clone_stack(target);
    after_change(state);
    true
}

pub(super) fn on_move(state: &mut State, x: f32, y: f32) -> bool {
    let index = layout::slot_at(&state.layout, x, y);
    if state.items.drag.is_some() {
        let target = index.and_then(|index| map_slot(state, index));
        if let Some(target) = target {
            if let Some(drag) = &mut state.items.drag {
                if !drag.slots.contains(&target) {
                    drag.slots.push(target);
                }
            }
        }
        state.hover = index;
        hide_tooltip(state);
        return true;
    }
    false
}

/// F 与副手交换、数字键与快捷栏交换，按格子数据整体搬运，文件与物品一视同仁。
pub(super) fn on_key(state: &mut State, key: u32, _ctrl: bool) -> bool {
    let Some(index) = state.hover else {
        return false;
    };
    let Some(layout_slot) = state.layout.slots.get(index) else {
        return false;
    };
    let source = layout_slot.id.clone();
    let target = if key == 0x46 {
        "offhand".to_string()
    } else if (0x31..=0x39).contains(&key) {
        format!("hotbar_{}", key - 0x31)
    } else {
        return false;
    };
    if source == target || layout::slot_index(&state.layout, &target).is_none() {
        return true;
    }
    let scope = state.config.scope();
    slots::swap(&scope, &source, &target);
    hide_tooltip(state);
    sync_from_slots(state);
    refresh_icons(state);
    sync_carried(state);
    render(state);
    true
}

/// Q 丢弃悬停的物品；持有物品时不处理。
pub(super) fn drop_hovered(state: &mut State, ctrl: bool) -> bool {
    if state.items.menu.carried.is_some() {
        return false;
    }
    let Some(index) = state.hover else {
        return false;
    };
    let Some(target) = map_slot(state, index) else {
        return false;
    };
    if state.items.menu.inventory.stack(target).is_none() {
        return false;
    }
    if !state.items.menu.throw(target, ctrl) {
        return false;
    }
    swing(state);
    after_change(state);
    true
}

pub(super) fn on_tick(state: &mut State) {
    if state.items.menu.carried.is_some() {
        sync_carried(state);
    }
    if let Some(start) = state.items.swing_start {
        if w::ticks().saturating_sub(start) > 400 {
            state.items.swing_start = None;
        }
    }
}

pub(super) fn animation_swing(state: &State) -> Option<f32> {
    let start = state.items.swing_start?;
    let since = w::ticks().saturating_sub(start);
    (since < 300).then_some(since as f32 / 300.0)
}

pub(super) fn on_middle_up(state: &mut State, _x: f32, _y: f32) -> bool {
    let Some(drag) = state.items.drag.take() else {
        return false;
    };
    if !drag.slots.is_empty() {
        state.items.menu.drag_place(&drag.slots, drag.kind);
        after_change(state);
    }
    true
}

pub(super) fn sync_carried(state: &mut State) {
    let stack = state
        .items
        .menu
        .carried
        .map(|stack| (stack.def, stack.count));
    let cursor = w::to_client(state.hwnd, w::cursor_pos());
    show_carried_stack(state, stack, (cursor.x as f32, cursor.y as f32));
    // 手持物品期间保持鼠标捕获，点击窗口外也能结算为丢弃
    let hwnd = state.hwnd;
    let wanted = state.items.menu.carried.is_some();
    if wanted != state.item_capture {
        state.item_capture = wanted;
        // SAFETY: 只捕获/释放本窗口的鼠标
        unsafe {
            if wanted {
                w::SetCapture(hwnd);
            } else {
                w::ReleaseCapture();
            }
        }
    }
}

/// 任意界面共享的手持物浮层；`cursor` 是窗口客户区坐标，用于指南针朝向。
pub(super) fn show_carried_stack(
    state: &mut State,
    stack: Option<(u16, u16)>,
    cursor: (f32, f32),
) {
    if stack.is_some() {
        hide_tooltip(state);
        update_carried(state, stack, cursor);
    } else {
        hide_carried(state);
    }
    let wanted = state.visible && stack.is_some();
    if wanted != state.carry_timer {
        // SAFETY: 只设置/停止自身窗口定时器
        unsafe {
            if wanted {
                w::SetTimer(state.hwnd, TIMER_CARRY, 16, 0);
            } else {
                w::KillTimer(state.hwnd, TIMER_CARRY);
            }
        }
        state.carry_timer = wanted;
    }
}

fn update_carried(state: &mut State, stack: Option<(u16, u16)>, cursor: (f32, f32)) {
    if state.carried.hwnd == 0 {
        return;
    }
    let Some((def, count)) = stack else {
        hide_carried(state);
        return;
    };
    let unit = state.unit.max(1.0);
    let key = (
        def,
        count,
        unit.round() as u32,
        creative::glint_frame(),
    );
    let mut content_changed = false;
    if state.carried.frame.is_none() || state.carried.key != key {
        let angle = (
            cursor.0.max(1.0),
            cursor.1.max(1.0),
        );
        let Some(frame) = creative::carried_frame_for(def, count, angle, unit) else {
            hide_carried(state);
            return;
        };
        state.carried.size = (frame.width, frame.height);
        state.carried.frame = Some(frame);
        state.carried.dib = None;
        state.carried.key = key;
        content_changed = true;
    }
    let (width, height) = state.carried.size;
    if width == 0 || height == 0 {
        return;
    }
    if state.carried.dib.is_none() {
        state.carried.dib = Dib::new(width, height);
    }
    if content_changed {
        if let (Some(frame), Some(dib)) = (&state.carried.frame, &state.carried.dib) {
            // SAFETY: 尺寸一致
            unsafe {
                std::ptr::copy_nonoverlapping(
                    frame.pixels.as_ptr(),
                    dib.bits,
                    (width * height) as usize,
                );
            }
        }
    }
    let cursor = w::cursor_pos();
    let x = cursor.x - (8.0 * unit).round() as i32;
    let y = cursor.y - (8.0 * unit).round() as i32;
    let moved = state.carried.origin != Some((x, y));
    if content_changed {
        if let Some(dib) = &state.carried.dib {
            w::update_layered(state.carried.hwnd, dib, x, y);
        }
        state.carried.origin = Some((x, y));
    } else if moved {
        // SAFETY: 只移动本窗口
        unsafe {
            w::SetWindowPos(
                state.carried.hwnd,
                w::HWND_TOPMOST,
                x,
                y,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        state.carried.origin = Some((x, y));
    }
    if !state.carried.shown {
        // SAFETY: 只显示本窗口并置顶
        unsafe {
            w::ShowWindow(state.carried.hwnd, w::SW_SHOWNOACTIVATE);
            w::SetWindowPos(
                state.carried.hwnd,
                w::HWND_TOPMOST,
                0,
                0,
                0,
                0,
                w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE,
            );
        }
        state.carried.shown = true;
    }
}

pub(super) fn hide_carried(state: &mut State) {
    if state.carried.hwnd != 0 && state.carried.shown {
        state.carried.shown = false;
        state.carried.origin = None;
        // SAFETY: 只隐藏本窗口
        unsafe {
            w::ShowWindow(state.carried.hwnd, w::SW_HIDE);
        }
    }
}

/// 3D 预览的装备：护甲来自模型，主手跟随 HUD 选中格（仅共享数据模式），副手取副手格。
/// 窗口失去鼠标捕获：只取消未结算的按下与分配，手持物品保留。
pub(super) fn cancel_input(state: &mut State) {
    state.items.press = None;
    state.items.drag = None;
}

pub(super) fn equipment(state: &State) -> creative::Equipment {
    let inventory = &state.items.menu.inventory;
    let hand = |slot: Slot| hand_of(state, slot);
    let main = if state.config.shared_data {
        let selected = crate::hud::selection::get();
        (0..9)
            .contains(&selected)
            .then(|| hand(Slot::Hotbar(selected as u8)))
            .flatten()
    } else {
        None
    };
    creative::Equipment::new(
        [
            inventory.armor[0].map(|stack| stack.def),
            inventory.armor[1].map(|stack| stack.def),
            inventory.armor[2].map(|stack| stack.def),
            inventory.armor[3].map(|stack| stack.def),
        ],
        main,
        hand(Slot::Offhand),
    )
}

fn hand_of(state: &State, slot: Slot) -> Option<Held> {
    if let Some(stack) = state.items.menu.inventory.stack(slot) {
        return Some(Held::Item(stack.def));
    }
    let id = match slot {
        Slot::Hotbar(index) => format!("hotbar_{index}"),
        Slot::Offhand => "offhand".to_string(),
        _ => return None,
    };
    let index = layout_index(state, &id)?;
    let icon = state.icons.get(index).and_then(|icon| icon.as_ref())?;
    Some(Held::File(icon.sprite.clone()))
}
