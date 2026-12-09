//! 物品栏窗口的创造样式：复用创造界面状态机，背包与快捷栏等格子与文件混存。

mod held;
mod ime;
mod input;
mod render;
mod sync;

pub(super) use ime::on_ime;
pub(super) use input::{
    on_capture_lost, on_char, on_focus, on_key, on_key_up, on_leave, on_left_down, on_left_up,
    on_middle_down, on_middle_up, on_move, on_preedit, on_right_down, on_right_up, on_wheel,
    remember_focus,
};
pub(super) use render::{render_now, render_slots, sync_timer, tick};
pub(super) use sync::{sync_from_slots, sync_slot, sync_to_slots};

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use crate::hud::creative;
use crate::hud::creative::layout::{self as cl, Layout as CreativeLayout};
use crate::hud::item::menu::Slot;
use crate::hud::creative::screen::Screen;
use crate::hud::creative::Kind;
use crate::hud::inventory::layout::{Layout, SlotBox};

pub(super) const TIMER_CREATIVE: usize = 6;
pub(super) const TRASH_ID: &str = "creative_trash";

pub(super) struct CreativeState {
    pub screen: Screen,
    pub layout: CreativeLayout,
    /// 文件相关逻辑使用：当前标签页可见的文件格与文件专用的丢弃格
    pub file_layout: Layout,
    pub(super) dirty: bool,
    last_hover: Option<Slot>,
    last_drag: Vec<Slot>,
    last_cursor: (f32, f32),
    /// 窗口获得焦点前的前台窗口，Esc 时归还
    prev_foreground: isize,
    /// 快捷栏保存行的文件图标缓存，键为「尺寸|路径」
    pub(super) saved_icons:
        std::collections::HashMap<String, Option<std::rc::Rc<crate::hud::sprite::Sprite>>>,
    /// 副手文件图标在当前标签页不在文件布局里时的缓存
    offhand_icon: Option<(String, std::rc::Rc<crate::hud::sprite::Sprite>)>,
    /// 手持物品期间是否由本窗口持有鼠标捕获
    pub(super) captured: bool,
}

impl CreativeState {
    pub(super) fn new(unit: f32, lang: usize) -> CreativeState {
        creative::font::load();
        let mut screen = Screen::new(lang);
        screen.on_open();
        let layout = CreativeLayout::new(unit);
        let mut view = CreativeState {
            screen,
            layout,
            file_layout: empty_layout(unit),
            dirty: true,
            last_hover: None,
            last_drag: Vec::new(),
            last_cursor: (0.0, 0.0),
            prev_foreground: 0,
            saved_icons: std::collections::HashMap::new(),
            offhand_icon: None,
            captured: false,
        };
        view.refresh_file_layout();
        view
    }

    pub(super) fn set_unit(&mut self, unit: f32) {
        self.layout = CreativeLayout::new(unit);
        self.refresh_file_layout();
        self.dirty = true;
    }

    fn refresh_file_layout(&mut self) {
        self.file_layout = build_file_layout(&self.layout, &self.screen);
    }
}

fn empty_layout(unit: f32) -> Layout {
    Layout {
        width: cl::WINDOW_W * unit,
        height: cl::WINDOW_H * unit,
        image: (cl::WINDOW_W as u32, cl::WINDOW_H as u32),
        origin: 0.0,
        unit,
        slot_size: 16.0 * unit,
        slots: Vec::new(),
        decor: Vec::new(),
        rows: Vec::new(),
        player: None,
        title: None,
        title_x: 8.0,
        label_y: 0.0,
        bounds: (0.0, 0.0, 0.0, 0.0),
    }
}

/// 创造格子的文件槽位 id；创造格与丢弃格没有持久化 id。
pub(super) fn slot_id(slot: Slot) -> Option<String> {
    match slot {
        Slot::Hotbar(index) => Some(format!("hotbar_{index}")),
        Slot::Main(index) => Some(format!("inventory_{index}")),
        Slot::Armor(index) => {
            Some(["helmet", "chestplate", "leggings", "boots"][index as usize].to_string())
        }
        Slot::Offhand => Some("offhand".to_string()),
        Slot::Creative(_) | Slot::Trash | Slot::Extra(_) => None,
    }
}

/// 持久化槽位 id 反查创造槽位
pub(super) fn slot_from_id(id: &str) -> Option<Slot> {
    match id {
        "helmet" => Some(Slot::Armor(0)),
        "chestplate" => Some(Slot::Armor(1)),
        "leggings" => Some(Slot::Armor(2)),
        "boots" => Some(Slot::Armor(3)),
        "offhand" => Some(Slot::Offhand),
        _ => {
            if let Some(rest) = id.strip_prefix("hotbar_") {
                rest.parse().ok().map(Slot::Hotbar)
            } else if let Some(rest) = id.strip_prefix("inventory_") {
                rest.parse().ok().map(Slot::Main)
            } else {
                None
            }
        }
    }
}

/// 所有可承载文件的创造槽位（不随标签页变化，用于同步数据）。
pub(super) fn persist_slots() -> impl Iterator<Item = Slot> {
    (0..9)
        .map(Slot::Hotbar)
        .chain((0..27).map(Slot::Main))
        .chain((0..4).map(Slot::Armor))
        .chain(std::iter::once(Slot::Offhand))
}

fn visible_file_slots(screen: &Screen) -> Vec<Slot> {
    let mut slots: Vec<Slot> = (0..9).map(Slot::Hotbar).collect();
    if screen.kind() == Kind::Inventory {
        slots.extend((0..27).map(Slot::Main));
        slots.extend((0..4).map(Slot::Armor));
        slots.push(Slot::Offhand);
    }
    slots
}

fn build_file_layout(layout: &CreativeLayout, screen: &Screen) -> Layout {
    let unit = layout.unit();
    let mut file = empty_layout(unit);
    for slot in visible_file_slots(screen) {
        let Some(id) = slot_id(slot) else { continue };
        let Some(rect) = creative::draw::slot_rect(layout, screen, slot) else {
            continue;
        };
        let width = 16.0 * unit;
        let box_ = SlotBox {
            id,
            left: rect.x,
            top: rect.y,
            width,
            height: width,
        };
        file.bounds.0 = file.bounds.0.min(box_.left);
        file.bounds.1 = file.bounds.1.min(box_.top);
        file.bounds.2 = file.bounds.2.max(box_.left + box_.width);
        file.bounds.3 = file.bounds.3.max(box_.top + box_.height);
        file.slots.push(box_);
    }
    if file.slots.is_empty() {
        file.bounds = (0.0, 0.0, 0.0, 0.0);
    }
    file
}

/// 后台解码中的文件图标键，保存行与副手共用。
pub(super) fn pending_icons() -> &'static Mutex<HashSet<String>> {
    static PENDING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(HashSet::new()))
}
