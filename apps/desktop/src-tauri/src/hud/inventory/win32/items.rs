//! 容器样式里的原版物品：界面模型、与格子数据的双向同步、手持物与鼠标键盘交互。

use super::icons::{icon_size, refresh_icons};
use super::surface::render;
use super::tips::hide_tooltip;
use super::*;
use crate::hud::creative;
use crate::hud::item;
use crate::hud::item::menu::{Content, DragKind, FileRef, ItemStack, Menu, Slot};
use crate::hud::item::Held;

mod hand;
mod input;
mod quick;

use crate::slots::SlotItem;
pub(super) use hand::*;
pub(super) use input::*;
pub(super) use quick::shift as quick_shift;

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
    pub(super) kind: DragKind,
    pub(super) slots: Vec<Slot>,
    /// 经过格在布局里的下标，绘制预览用
    pub(super) indices: Vec<usize>,
}

pub(super) struct ItemModel {
    pub menu: Menu,
    /// 布局格子下标到物品槽位的映射；`None` 表示文件专用区域（坐骑预览等）
    pub map: Vec<Option<Slot>>,
    press: Option<ItemPress>,
    pub(super) drag: Option<ItemDrag>,
    last_press: Option<(Option<Slot>, u64, u8)>,
    /// 丢弃与互动的挥臂时钟，3D 预览用
    pub swing: crate::hud::player::Swing,
}

impl ItemModel {
    pub(super) fn new() -> ItemModel {
        ItemModel {
            menu: Menu::new(),
            map: Vec::new(),
            press: None,
            drag: None,
            last_press: None,
            swing: crate::hud::player::Swing::default(),
        }
    }
}

/// 手持内容缓存键：物品按外观与光效，文件按路径与缩放
#[derive(Clone, PartialEq, Eq)]
pub(super) enum CarryKey {
    Item(u16, u16, u32, String, u64, u32),
    File(u32, String, u64),
}

pub(super) struct CarriedWindow {
    pub hwnd: w::Hwnd,
    frame: Option<Frame>,
    dib: Option<Dib>,
    size: (u32, u32),
    shown: bool,
    origin: Option<(i32, i32)>,
    key: Option<CarryKey>,
}

pub(super) fn create_carried(owner: w::Hwnd) -> CarriedWindow {
    let hwnd = w::create_named_window(
        "CraftSharpInventoryCarried",
        "物品栏手持物",
        carried_proc,
        w::WS_EX_TRANSPARENT,
    );
    // 手持浮层必须在容器窗口之上，绑定所有者让系统维持该层级
    w::set_owner(hwnd, owner);
    CarriedWindow {
        hwnd,
        frame: None,
        dib: None,
        size: (0, 0),
        shown: false,
        origin: None,
        key: None,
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
    let mut caps = Vec::new();
    let mut filters = Vec::new();
    let mut results = Vec::new();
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
                _ => {
                    let index = extra;
                    extra += 1;
                    // 附魔台、砂轮与信标支付格上限均为 1
                    let capped = matches!(
                        id,
                        "enchanting_item" | "target_item" | "sacrificial_item" | "beacon_payment"
                    );
                    caps.push(if capped { 1 } else { u16::MAX });
                    filters.push(if matches!(id, "target_item" | "sacrificial_item") {
                        1
                    } else {
                        0
                    });
                    let mapped = Slot::Extra(index);
                    let result = match id {
                        "anvil_result"
                        | "grindstone_result"
                        | "smithing_result"
                        | "loom_result"
                        | "stonecutter_result"
                        | "smelting_result"
                        | "blast_furnace_result"
                        | "smoker_result" => true,
                        "craft_result" => matches!(
                            state.style.file,
                            "crafting_table.png" | "inventory.png" | "crafter.png"
                        ),
                        _ => false,
                    };
                    if result {
                        results.push(mapped);
                    }
                    Some(mapped)
                }
            }
        };
        map.push(mapped);
    }
    state.items.menu.resize_extra(extra as usize);
    state.items.menu.set_extra_max(caps);
    state.items.menu.set_extra_filter(filters);
    state.items.menu.set_result_slots(results);
    // 容器界面没有护甲与副手槽，快捷移动只在玩家背包窗口尝试装备
    state
        .items
        .menu
        .set_equip(state.style.file == "inventory.png");
    state.items.map = map;
}

/// 布局格 id 对应的物品槽位
pub(super) fn slot_of(state: &State, id: &str) -> Option<Slot> {
    let index = layout::slot_index(&state.layout, id)?;
    state.items.map.get(index).copied().flatten()
}

/// 界面内容转回格子数据，用于派生结果格的图标与提示
pub(super) fn to_slot_item(content: &Content) -> Option<SlotItem> {
    match content {
        Content::Item(stack) => {
            let (id, variant) = item::item_ref(stack.def);
            Some(SlotItem::Item {
                item: id.to_string(),
                count: stack.count,
                variant,
                enchantments: stack.enchantments.clone(),
                damage: stack.damage,
                name: stack.name.clone(),
                repair_cost: stack.repair_cost,
                components: stack.components.as_deref().cloned(),
            })
        }
        Content::File(file) => Some(SlotItem::File {
            path: file.path.clone(),
            display_name: file.display.clone(),
            enchantments: file.enchantments.clone(),
        }),
    }
}

pub(super) fn reset(state: &mut State) {
    state.items.menu = Menu::new();
    state.items.press = None;
    state.items.drag = None;
    state.items.last_press = None;
    state.items.swing.clear();
    state.anvil = Default::default();
    state.recipe_book.ghost.clear();
    state.recipe_book.overlay = None;
    state.cook_input = None;
    state.cook_progress = 0;
    state.cook_time = 0;
    state.burn = 0;
    state.burn_total = 0;
    state.brew_progress = 0;
    state.brew_uses = 0;
    state.loom_item = None;
    state.loom_pattern = None;
    state.loom_scroll = 0;
    state.stone_input = None;
    state.stone_index = None;
    state.stone_scroll = 0;
    rebuild_map(state);
    sync_from_slots(state);
    hide_carried(state);
}

/// 格子数据到界面内容的转换
pub(super) fn content_of(scope: &crate::slots::Scope, id: &str) -> Option<Content> {
    match slots::get(scope, id) {
        Some(SlotItem::File {
            path,
            display_name,
            enchantments,
        }) => Some(Content::File(FileRef {
            path,
            display: display_name,
            enchantments,
        })),
        Some(SlotItem::Item {
            item,
            count,
            variant,
            enchantments,
            damage,
            name,
            repair_cost,
            components,
        }) => item::find_item(&item, variant).map(|def| {
            Content::Item(ItemStack {
                def,
                count,
                enchantments,
                damage,
                name,
                repair_cost,
                components: components.map(Box::new),
            })
        }),
        None => None,
    }
}

/// 外部数据变化（文件拖入、其他窗口操作）同步到界面模型，文件格标记为占用。
pub(super) fn sync_from_slots(state: &mut State) {
    let scope = state.config.scope();
    for (index, layout_slot) in state.layout.slots.iter().enumerate() {
        let Some(target) = state.items.map.get(index).copied().flatten() else {
            continue;
        };
        if state.items.menu.is_result(target) {
            // 旧版本允许在结果格存物品：升级后先挪回背包，避免内容被派生结果覆盖
            if let Some(stored) = slots::get(&scope, &layout_slot.id) {
                if let Some(free) = free_inventory_slot(state) {
                    slots::update_many(&scope, vec![(free, stored)], vec![layout_slot.id.clone()]);
                }
            }
            continue;
        }
        let content = content_of(&scope, &layout_slot.id);
        state.items.menu.inventory.set_content(target, content);
    }
    super::recipe::refresh(state);
    super::recipe_book::refresh(state);
}

/// 单个格子变化：只同步对应的物品槽位。
pub(super) fn sync_slot(state: &mut State, index: usize) {
    let Some(target) = state.items.map.get(index).copied().flatten() else {
        return;
    };
    let Some(layout_slot) = state.layout.slots.get(index) else {
        return;
    };
    if state.items.menu.is_result(target) {
        let scope = state.config.scope();
        if let Some(stored) = slots::get(&scope, &layout_slot.id) {
            if let Some(free) = free_inventory_slot(state) {
                slots::update_many(&scope, vec![(free, stored)], vec![layout_slot.id.clone()]);
            }
        }
        super::recipe::refresh(state);
        return;
    }
    let content = content_of(&state.config.scope(), &layout_slot.id);
    state.items.menu.inventory.set_content(target, content);
    super::recipe::refresh(state);
    super::recipe_book::refresh(state);
}

/// 界面模型变化写回格子数据；被文件占用的格子跳过。一次提交完成。
pub(super) fn sync_to_slots(state: &mut State) {
    let scope = state.config.scope();
    let mut sets = Vec::new();
    let mut clears = Vec::new();
    for (index, layout_slot) in state.layout.slots.iter().enumerate() {
        let Some(target) = state.items.map.get(index).copied().flatten() else {
            continue;
        };
        if state.items.menu.is_result(target) {
            continue;
        }
        let current = state.items.menu.inventory.content(target).cloned();
        let stored = slots::get(&scope, &layout_slot.id);
        match current {
            Some(Content::Item(stack)) => {
                let (id, variant) = item::item_ref(stack.def);
                let item = SlotItem::Item {
                    item: id.to_string(),
                    count: stack.count,
                    variant,
                    enchantments: stack.enchantments,
                    damage: stack.damage,
                    name: stack.name,
                    repair_cost: stack.repair_cost,
                    components: stack.components.map(|components| *components),
                };
                if stored.as_ref() != Some(&item) {
                    sets.push((layout_slot.id.clone(), item));
                }
            }
            Some(Content::File(file)) => {
                let item = SlotItem::File {
                    path: file.path,
                    display_name: file.display,
                    enchantments: file.enchantments,
                };
                if stored.as_ref() != Some(&item) {
                    sets.push((layout_slot.id.clone(), item));
                }
            }
            None => {
                if stored.is_some() {
                    clears.push(layout_slot.id.clone());
                }
            }
        }
    }
    slots::update_many(&scope, sets, clears);
}

pub(super) fn is_file_at(state: &State, index: usize) -> bool {
    state
        .items
        .map
        .get(index)
        .copied()
        .flatten()
        .is_some_and(|slot| state.items.menu.has_file(slot))
}

pub(super) fn map_slot(state: &State, index: usize) -> Option<Slot> {
    state.items.map.get(index).copied().flatten()
}

/// 第一个空物品格（快捷栏或主背包），交换溢出时使用
pub(super) fn free_inventory_slot(state: &State) -> Option<String> {
    let scope = state.config.scope();
    state
        .layout
        .slots
        .iter()
        .find(|slot| {
            (slot.id.starts_with("hotbar_") || slot.id.starts_with("inventory_"))
                && slots::get(&scope, &slot.id).is_none()
        })
        .map(|slot| slot.id.clone())
}

pub(super) fn layout_index(state: &State, id: &str) -> Option<usize> {
    layout::slot_index(&state.layout, id)
}

fn swing(state: &mut State) {
    state.items.swing.trigger(w::ticks());
}

pub(super) fn after_change(state: &mut State) {
    super::recipe::refresh(state);
    sync_to_slots(state);
    refresh_icons(state);
    sync_carried(state);
    super::recipe_book::refresh(state);
    super::tips::refresh_tooltip(state);
    render(state);
}

/// 左键按下：手持物品时开始分配拖拽；物品格与空格进入物品点击，文件格交给文件逻辑。
/// 3D 预览的装备：护甲来自模型，主手跟随 HUD 选中格（仅共享数据模式），副手取副手格。
/// 窗口失去鼠标捕获：只取消未结算的按下与分配，手持物品保留。
pub(super) fn cancel_input(state: &mut State) {
    state.items.press = None;
    state.items.drag = None;
}

pub(super) fn equipment(state: &State) -> crate::hud::item::Equipment {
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
    crate::hud::item::Equipment::new(
        [
            inventory.stack(Slot::Armor(0)).map(|stack| stack.def),
            inventory.stack(Slot::Armor(1)).map(|stack| stack.def),
            inventory.stack(Slot::Armor(2)).map(|stack| stack.def),
            inventory.stack(Slot::Armor(3)).map(|stack| stack.def),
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
