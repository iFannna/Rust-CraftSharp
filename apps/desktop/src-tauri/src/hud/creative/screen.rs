//! 创造物品栏交互状态机：标签页、滚动、搜索、物品栏、快捷栏与容器点击规则。
//! 规则按 26.3 `CreativeModeInventoryScreen` / `AbstractContainerMenu` 对齐。

use super::data::{self, Kind, Run};
use super::font;
use super::layout::{self, Layout, GRID_COLS, GRID_ROWS};

const COLOR_BLUE: u32 = 0x5555FF;
const COLOR_DARK_PURPLE: u32 = 0xAA00AA;
pub const CURSOR_BLINK_MS: u64 = 300;
/// 窗口定时器间隔；16ms 对应 60Hz，用于平滑跟随全局光标。
pub const TICK_MS: u32 = 16;
/// 附魔光效动画步进：与定时器同频，光效纹理平移在 60Hz 下才足够平滑。
const GLINT_FRAME_MS: u64 = 16;
const SEARCH_MAX: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Creative(u8),
    Hotbar(u8),
    Main(u8),
    Armor(u8),
    Offhand,
    Trash,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ItemStack {
    pub def: u16,
    pub count: u16,
}

impl ItemStack {
    pub fn one(def: u16) -> ItemStack {
        ItemStack { def, count: 1 }
    }
}

#[derive(Default)]
pub struct Inventory {
    pub hotbar: [Option<ItemStack>; 9],
    pub main: [Option<ItemStack>; 27],
    pub armor: [Option<ItemStack>; 4],
    pub offhand: Option<ItemStack>,
}

#[derive(Default)]
pub struct SearchBox {
    pub chars: Vec<char>,
    /// 光标与选区锚点，单位为字符下标。
    pub cursor: usize,
    pub anchor: usize,
    pub focused: bool,
    pub preedit: String,
}

impl Screen {
    /// 每次重新打开窗口时回到原版新建界面的状态：默认标签、空搜索、无手持物。
    pub fn on_open(&mut self) {
        self.select_tab(0, true);
        self.search.clear();
        self.search.preedit.clear();
        self.search.focused = false;
        self.carried = None;
        self.hover = None;
        self.hover_tab = None;
        self.scroll = 0.0;
        self.press_slot = None;
        self.tab_press = None;
        self.scroll_drag = false;
        self.suppress_text = false;
        // 上次关闭时 ESC/E 会把 close 置 true；若不复位，重新打开后下一帧会立刻再次关闭。
        self.close = false;
        self.pending_clipboard = None;
        self.last_click = None;
        self.redraw = true;
    }
}

impl SearchBox {
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn clear(&mut self) {
        self.chars.clear();
        self.cursor = 0;
        self.anchor = 0;
        self.preedit.clear();
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        if self.cursor == self.anchor {
            None
        } else if self.cursor < self.anchor {
            Some((self.cursor, self.anchor))
        } else {
            Some((self.anchor, self.cursor))
        }
    }

    fn move_to(&mut self, cursor: usize, extend: bool) {
        self.cursor = cursor.min(self.chars.len());
        if !extend {
            self.anchor = self.cursor;
        }
    }

    fn insert(&mut self, text: &str) {
        self.delete_selection();
        for ch in text.chars() {
            if self.chars.len() >= SEARCH_MAX {
                break;
            }
            self.chars.insert(self.cursor, ch);
            self.cursor += 1;
        }
        self.anchor = self.cursor;
    }

    fn delete_selection(&mut self) -> bool {
        if let Some((start, end)) = self.selection() {
            self.chars.drain(start..end);
            self.cursor = start;
            self.anchor = start;
            true
        } else {
            false
        }
    }

    pub fn backspace(&mut self) {
        if !self.delete_selection() && self.cursor > 0 {
            self.chars.remove(self.cursor - 1);
            self.cursor -= 1;
            self.anchor = self.cursor;
        }
    }

    fn delete(&mut self) {
        if !self.delete_selection() && self.cursor < self.chars.len() {
            self.chars.remove(self.cursor);
        }
    }

    pub fn select_all(&mut self) {
        self.cursor = self.chars.len();
        self.anchor = 0;
    }

    pub fn selected_text(&self) -> String {
        match self.selection() {
            Some((start, end)) => self.chars[start..end].iter().collect(),
            None => String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Input {
    Move { x: f32, y: f32 },
    Down { x: f32, y: f32, button: u8, shift: bool, ctrl: bool },
    Up { x: f32, y: f32, button: u8, shift: bool },
    Leave,
    Wheel { delta: f32 },
    KeyDown { vk: u32, shift: bool, ctrl: bool, alt: bool },
    KeyUp,
    Text(String),
    Preedit(Option<String>),
    Tick,
    Focus(bool),
    CaptureLost,
}

#[derive(Clone, Copy)]
pub enum ClipboardAction {
    Copy,
    Cut,
    Paste,
}

#[derive(Default)]
pub struct Update {
    pub redraw: bool,
    pub close: bool,
    pub clipboard: Option<ClipboardAction>,
}

pub struct Screen {
    /// T 键打开搜索页时会额外收到 WM_CHAR('t')，需要吞掉这一次字符输入。
    suppress_text: bool,
    /// 全局光标位置（窗口客户区坐标），指南针图标用它指向真实光标。
    pub cursor: (f32, f32),
    pub lang: usize,
    pub selected: usize,
    pub scroll: f32,
    pub search: SearchBox,
    pub carried: Option<ItemStack>,
    pub inventory: Inventory,
    pub hover: Option<Slot>,
    pub hover_tab: Option<usize>,
    pub mouse: (f32, f32),
    pub results: Vec<u16>,
    pub visible_tags: Vec<u16>,
    pub items: Vec<Option<u16>>,
    pub tick: u64,
    pub open: bool,
    last_blink: bool,
    last_glint_bucket: u64,

    tab_press: Option<usize>,
    scroll_drag: bool,
    press_slot: Option<Slot>,
    last_click: Option<(Slot, u64)>,
    redraw: bool,
    close: bool,
    pending_clipboard: Option<ClipboardAction>,
}

impl Screen {
    pub fn new(lang: usize) -> Screen {
        let mut screen = Screen {
            suppress_text: false,
            cursor: (0.0, 0.0),
            lang,
            selected: 0,
            scroll: 0.0,
            search: SearchBox::default(),
            carried: None,
            inventory: Inventory::default(),
            hover: None,
            hover_tab: None,
            mouse: (0.0, 0.0),
            results: Vec::new(),
            visible_tags: Vec::new(),
            items: Vec::new(),
            tick: 0,
            open: false,
            last_blink: true,
            last_glint_bucket: 0,
            tab_press: None,
            scroll_drag: false,
            press_slot: None,
            last_click: None,
            redraw: true,
            close: false,
            pending_clipboard: None,
        };
        screen.select_tab(0, true);
        screen
    }

    pub fn set_language(&mut self, lang: usize) {
        if self.lang != lang {
            self.lang = lang;
            self.redraw = true;
        }
    }

    pub fn kind(&self) -> Kind {
        data::get().tabs[self.selected].kind
    }

    fn tab(&self) -> &data::Tab {
        &data::get().tabs[self.selected]
    }

    fn columns(&self) -> usize {
        GRID_COLS as usize
    }

    /// 当前标签页可滚动行数（原版 calculateRowCount）。
    fn row_count(&self) -> usize {
        let rows = (self.items.len() + self.columns() - 1) / self.columns();
        rows.saturating_sub(GRID_ROWS as usize)
    }

    pub fn can_scroll(&self) -> bool {
        self.tab().scroll && self.row_count() > 0 && self.kind() != Kind::Inventory
    }

    pub fn row_index(&self) -> usize {
        let count = self.row_count();
        if count == 0 {
            0
        } else {
            ((self.scroll * count as f32) + 0.5) as usize
        }
    }

    fn scroll_for_row(&self, row: usize) -> f32 {
        let count = self.row_count();
        if count == 0 {
            0.0
        } else {
            (row as f32 / count as f32).clamp(0.0, 1.0)
        }
    }

    fn scroll_by(&mut self, delta: f32) {
        if !self.can_scroll() {
            return;
        }
        let count = self.row_count() as f32;
        self.scroll = (self.scroll - delta / count).clamp(0.0, 1.0);
        self.redraw = true;
    }

    pub fn select_tab(&mut self, index: usize, force: bool) {
        if !force && index == self.selected {
            return;
        }
        self.selected = index;
        self.scroll = 0.0;
        self.hover = None;
        self.hover_tab = None;
        let kind = self.tab().kind;
        if kind == Kind::Search {
            self.search.focused = true;
            self.refresh_search();
        } else {
            self.search.focused = false;
            self.search.clear();
            self.results.clear();
            self.visible_tags.clear();
            self.rebuild_items();
        }
        self.redraw = true;
    }

    fn rebuild_items(&mut self) {
        let data = data::get();
        let kind = data.tabs[self.selected].kind;
        if kind == Kind::Hotbar {
            // 空白的“已保存的快捷栏”页：每行对角一个锁定纸占位，其余为空。
            let mut items: Vec<Option<u16>> = vec![None; 81];
            for row in 0..9 {
                if let Some(def) = data.hotbar.get(row) {
                    items[row * 9 + row] = Some(*def);
                }
            }
            self.items = items;
        } else {
            self.items = data.tab_items(self.selected);
        }
    }

    /// 调试用：直接设置搜索文本（对照原版截图）。
    pub fn debug_set_search(&mut self, text: &str) {
        if self.kind() != Kind::Search {
            if let Some(index) = data::get().tabs.iter().position(|tab| tab.kind == Kind::Search) {
                self.select_tab(index, true);
            }
        }
        self.search.focused = true;
        self.search.chars = text.chars().collect();
        self.search.cursor = self.search.chars.len();
        self.search.anchor = self.search.cursor;
        self.search.preedit.clear();
        self.refresh_search();
    }

    /// 调试用：直接滚到指定行（对照原版截图）。
    pub fn debug_set_row(&mut self, row: usize) {
        self.scroll = self.scroll_for_row(row);
    }

    pub fn refresh_search(&mut self) {
        let query = self.search.text();
        let (results, tags) = data::get().search_items(&query, self.lang);

        self.results = results;
        self.visible_tags = tags;
        self.items = self.results.iter().map(|index| Some(*index)).collect();

        self.scroll = 0.0;
        self.redraw = true;
    }

    /// 当前屏幕第 row 行（从滚动位置起）第 col 列对应的可见格。
    fn cell_stack(&self, cell: u8) -> Option<ItemStack> {
        let index = self.row_index() * self.columns() + cell as usize;
        self.items.get(index).copied().flatten().map(ItemStack::one)
    }

    fn max_stack(&self, def: u16) -> u16 {
        data::get().stacks[def as usize].max_stack.max(1)
    }

    fn slot_stack(&self, slot: Slot) -> Option<ItemStack> {
        match slot {
            Slot::Creative(cell) => self.cell_stack(cell),
            Slot::Hotbar(index) => self.inventory.hotbar[index as usize],
            Slot::Main(index) => self.inventory.main[index as usize],
            Slot::Armor(index) => self.inventory.armor[index as usize],
            Slot::Offhand => self.inventory.offhand,
            Slot::Trash => None,
        }
    }

    fn set_slot(&mut self, slot: Slot, stack: Option<ItemStack>) {
        match slot {
            Slot::Creative(_) | Slot::Trash => {}
            Slot::Hotbar(index) => self.inventory.hotbar[index as usize] = stack,
            Slot::Main(index) => self.inventory.main[index as usize] = stack,
            Slot::Armor(index) => self.inventory.armor[index as usize] = stack,
            Slot::Offhand => self.inventory.offhand = stack,
        }
    }

    fn accepts(&self, def: u16, slot: Slot) -> bool {
        let item = data::get().items[data::get().stacks[def as usize].item as usize].as_str();
        match slot {
            Slot::Armor(index) => match index {
                0 => item.ends_with("_helmet") || item.ends_with("_skull") || item.ends_with("turtle_helmet"),
                1 => item.ends_with("_chestplate") || item.ends_with("_elytra"),
                2 => item.ends_with("_leggings"),
                _ => item.ends_with("_boots"),
            },
            _ => true,
        }
    }

    // ---- 命中测试 ----

    fn tab_at(&self, layout: &Layout, x: f32, y: f32) -> Option<usize> {
        for (index, tab) in data::get().tabs.iter().enumerate() {
            if layout.tab(tab).contains(x, y) {
                return Some(index);
            }
        }
        None
    }

    fn creative_cell_at(&self, layout: &Layout, x: f32, y: f32) -> Option<Slot> {
        if !layout.grid_region().contains(x, y) {
            return None;
        }
        let unit = layout.unit();
        let gx = (x / unit) - layout::GRID_X;
        let gy = (y / unit) - layout::PANEL_Y - layout::GRID_Y;
        if gx < 0.0 || gy < 0.0 {
            return None;
        }
        let col = gx as u8 / 18;
        let row = gy as u8 / 18;
        if col >= GRID_COLS || row >= GRID_ROWS {
            return None;
        }
        let cell = row * GRID_COLS + col;
        // 16x16 的槽位命中，格间距不响应。
        let rect = layout.slot(row, col);
        rect.contains(x, y).then_some(Slot::Creative(cell))
    }

    fn slot_at(&self, layout: &Layout, x: f32, y: f32) -> Option<Slot> {
        let kind = self.kind();
        if kind == Kind::Inventory {
            for index in 0..4 {
                if layout.armor_slot(index).contains(x, y) {
                    return Some(Slot::Armor(index));
                }
            }
            if layout.offhand_slot().contains(x, y) {
                return Some(Slot::Offhand);
            }
            for index in 0..27 {
                if layout.main_slot(index).contains(x, y) {
                    return Some(Slot::Main(index));
                }
            }
        } else if let Some(slot) = self.creative_cell_at(layout, x, y) {
            return Some(slot);
        }
        for index in 0..9 {
            if layout.hotbar_slot(index).contains(x, y) {
                return Some(Slot::Hotbar(index));
            }
        }
        if kind == Kind::Inventory && layout.trash_slot().contains(x, y) {
            return Some(Slot::Trash);
        }
        None
    }

    fn scrollbar_at(&self, layout: &Layout, x: f32, y: f32) -> bool {
        !self.is_inventory() && layout.scroller_track().contains(x, y)
    }

    fn is_inventory(&self) -> bool {
        self.kind() == Kind::Inventory
    }

    // ---- 事件 ----

    pub fn handle(&mut self, input: Input, layout: &Layout) -> Update {
        let position = match &input {
            Input::Move { x, y } | Input::Down { x, y, .. } | Input::Up { x, y, .. } => Some((*x, *y)),
            _ => None,
        };
        match input {
            Input::Move { x, y } => self.on_move(layout, x, y),
            Input::Down { x, y, button, shift, ctrl } => {
                self.on_down(layout, x, y, button, shift, ctrl)
            }
            Input::Up { x, y, button, shift, .. } => self.on_up(layout, x, y, button, shift),
            Input::Leave => {
                self.hover = None;
                self.hover_tab = None;
                self.redraw = true;
            }
            Input::Wheel { delta } => {
                self.scroll_by(delta);
            }
            Input::KeyDown { vk, shift, ctrl, alt } => self.on_key(vk, shift, ctrl, alt),
            Input::KeyUp => {}
            Input::Text(text) => {
                if self.suppress_text {
                    self.suppress_text = false;
                } else if self.search.focused && self.kind() == Kind::Search {
                    self.search.insert(&text);
                    self.search.preedit.clear();
                    self.refresh_search();
                }
            }
            Input::Preedit(text) => {
                if self.search.focused {
                    self.search.preedit = text.unwrap_or_default();
                    self.redraw = true;
                }
            }
            Input::Tick => self.on_tick(),
            Input::Focus(focused) => {
                if !focused {
                    self.scroll_drag = false;
                    self.press_slot = None;
                }
            }
            Input::CaptureLost => {
                self.scroll_drag = false;
                self.press_slot = None;
            }
        }
        if let Some(position) = position {
            self.mouse = position;
        }
        let update = Update {
            redraw: self.redraw,
            close: self.close,
            clipboard: self.pending_clipboard.take(),
        };
        self.redraw = false;
        update
    }

    pub fn set_cursor(&mut self, position: (f32, f32)) {
        if self.cursor != position {
            self.cursor = position;
            self.redraw = true;
        }
    }

    fn on_move(&mut self, layout: &Layout, x: f32, y: f32) {
        if self.scroll_drag {
            self.drag_scroll(layout, y);
            return;
        }
        let moved = self.mouse != (x, y);
        let hover = self.slot_at(layout, x, y);
        let hover_tab = self.tab_at(layout, x, y);
        let ver = (hover != self.hover) || (hover_tab != self.hover_tab);
        self.hover = hover;
        self.hover_tab = hover_tab;
        // 手持物、指南针图标、玩家预览都依赖光标位置，必须每次移动都重绘。
        if ver || moved {
            self.redraw = true;
        }
    }

    fn drag_scroll(&mut self, layout: &Layout, y: f32) {
        let track = layout.scroller_track();
        let top = track.y + layout.unit() * 7.5;
        let height = track.h - layout.unit() * 15.0;
        if height <= 0.0 {
            return;
        }
        self.scroll = ((y - top) / height).clamp(0.0, 1.0);
        self.redraw = true;
    }

    fn on_down(&mut self, layout: &Layout, x: f32, y: f32, button: u8, shift: bool, ctrl: bool) {
        let _ = ctrl;
        if let Some(tab) = self.tab_at(layout, x, y) {
            self.tab_press = Some(tab);
            return;
        }
        if button == 0 && self.scrollbar_at(layout, x, y) {
            if self.can_scroll() {
                self.scroll_drag = true;
                self.drag_scroll(layout, y);
            }
            return;
        }
        if self.kind() == Kind::Search && self.search.focused && layout.search_box().contains(x, y) {
            self.click_search_box(layout, x);
            return;
        }
        if let Some(slot) = self.slot_at(layout, x, y) {

            self.press_slot = Some(slot);
            let now = self.tick;
            let double = matches!(self.last_click, Some((last, at)) if last == slot && now.saturating_sub(at) < 500);
            self.last_click = Some((slot, now));
            self.click_slot(layout, slot, button, shift, double);
            self.redraw = true;
        }
    }

    fn on_up(&mut self, layout: &Layout, x: f32, y: f32, button: u8, _shift: bool) {
        if button == 0 {
            if let Some(tab) = self.tab_press.take() {
                if self.tab_at(layout, x, y) == Some(tab) {
                    self.select_tab(tab, false);
                }
            }
        }
        self.scroll_drag = false;
        self.press_slot = None;
    }

    fn click_search_box(&mut self, layout: &Layout, x: f32) {
        let rect = layout.search_box();
        let unit = layout.unit();
        let relative = (x - rect.x) / unit;
        let mut cursor = self.search.chars.len();
        let mut best = f32::MAX;
        for index in 0..=self.search.chars.len() {
            let prefix: String = self.search.chars[..index].iter().collect();
            let width = font::width(&prefix, self.lang);
            let distance = (width - relative).abs();
            if distance < best {
                best = distance;
                cursor = index;
            }
        }
        self.search.move_to(cursor, false);
        self.redraw = true;
    }

    fn on_key(&mut self, vk: u32, shift: bool, ctrl: bool, alt: bool) {
        if alt {
            return;
        }
        let searching = self.search.focused && self.kind() == Kind::Search;
        if searching && self.search_key(vk, shift, ctrl) {
            self.redraw = true;
            return;
        }
        match vk {
            0x1B => self.close = true,          // Escape
            0x45 if !searching => self.close = true, // E 打开/关闭物品栏
            0x54 => {                            // T 打开搜索页
                if self.kind() != Kind::Search {
                    let search = data::get().tabs.iter().position(|tab| tab.kind == Kind::Search);
                    if let Some(index) = search {
                        self.search.chars.clear();
                        self.select_tab(index, false);
                        self.suppress_text = true;
                    }
                }
            }
            0x51 => self.drop_hovered(ctrl),     // Q 丢弃
            0x31..=0x39 => {
                let index = (vk - 0x31) as u8;
                self.swap_hotbar(index);
            }
            _ => {}
        }
    }

    fn search_key(&mut self, vk: u32, shift: bool, ctrl: bool) -> bool {
        match vk {
            0x08 => {
                self.search.backspace();
                self.refresh_search();
                true
            }
            0x2E => {
                self.search.delete();
                self.refresh_search();
                true
            }
            0x25 => {
                let cursor = self.search.cursor.saturating_sub(1);
                self.search.move_to(cursor, shift);
                true
            }
            0x27 => {
                let cursor = (self.search.cursor + 1).min(self.search.chars.len());
                self.search.move_to(cursor, shift);
                true
            }
            0x24 => {
                self.search.move_to(0, shift);
                true
            }
            0x23 => {
                self.search.move_to(self.search.chars.len(), shift);
                true
            }
            0x41 if ctrl => {
                self.search.select_all();
                true
            }
            0x43 if ctrl => {
                // 交给窗口层写剪贴板
                self.pending_clipboard = Some(ClipboardAction::Copy);
                true
            }
            0x58 if ctrl => {
                self.pending_clipboard = Some(ClipboardAction::Cut);
                true
            }
            0x56 if ctrl => {
                self.pending_clipboard = Some(ClipboardAction::Paste);
                true
            }
            _ => false,
        }
    }

    fn on_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let blink = self.cursor_blink();
        if self.search.focused && blink != self.last_blink {
            self.redraw = true;
        }
        self.last_blink = blink;
        if self.any_glint() {
            let millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_millis() as u64)
                .unwrap_or(0);
            let bucket = millis / GLINT_FRAME_MS;
            if bucket != self.last_glint_bucket {
                self.redraw = true;
            }
            self.last_glint_bucket = bucket;
        }
    }

    fn any_glint(&self) -> bool {
        if let Some(stack) = self.carried {
            if data::get().stacks[stack.def as usize].glint {
                return true;
            }
        }
        (0..GRID_ROWS * GRID_COLS).any(|cell| {
            self.cell_stack(cell)
                .map(|stack| data::get().stacks[stack.def as usize].glint)
                .unwrap_or(false)
        })
    }

    // ---- 点击规则 ----

    fn click_slot(&mut self, layout: &Layout, slot: Slot, button: u8, shift: bool, _double: bool) {
        match slot {
            Slot::Creative(cell) => self.click_creative(layout, cell, button, shift),
            Slot::Trash => {
                if shift {
                    self.inventory = Inventory::default();
                    self.redraw = true;
                } else if self.carried.is_some() {
                    self.carried = None;
                    self.redraw = true;
                }
            }
            _ => {
                if shift {
                    self.quick_move(slot);
                } else {
                    self.click_container(slot, button);
                }
            }
        }
    }

    fn click_creative(&mut self, _layout: &Layout, cell: u8, button: u8, shift: bool) {
        let clicked = self.cell_stack(cell);
        let carried = self.carried;
        // “已保存的快捷栏”的锁定纸占位不可拾取/放置。
        if self.kind() == Kind::Hotbar {
            if let Some(stack) = clicked {
                if data::get().hotbar.contains(&stack.def) {
                    return;
                }
            }
        }
        // 原版：点击创造格会把搜索框光标移到末尾并清空选区。
        self.search.move_to(self.search.chars.len(), false);
        if button == 2 {
            // 中键克隆：手持为空时复制整组。
            if carried.is_none() {
                if let Some(stack) = clicked {
                    let max = self.max_stack(stack.def);
                    self.carried = Some(ItemStack { def: stack.def, count: max });
                }
            }
            return;
        }
        match (carried, clicked) {
            (Some(mut current), Some(stack)) if current.def == stack.def => {
                let max = self.max_stack(current.def);
                if button == 0 {
                    if shift {
                        current.count = max;
                    } else if current.count < max {
                        current.count += 1;
                    }
                    self.carried = Some(current);
                } else {
                    current.count = current.count.saturating_sub(1);
                    self.carried = (current.count > 0).then_some(current);
                }
            }
            (None, Some(stack)) => {
                self.carried = Some(ItemStack {
                    def: stack.def,
                    count: if shift { self.max_stack(stack.def) } else { 1 },
                });
            }
            (Some(_), _) if button == 0 => {
                // 原版：手里已有物品时左键点其它创造格/空格，直接丢弃手持物。
                self.carried = None;
            }
            (Some(mut current), _) => {
                // 右键：手持物减一，减到 0 清空。
                current.count = current.count.saturating_sub(1);
                self.carried = (current.count > 0).then_some(current);
            }
            _ => {}
        }
    }

    fn click_container(&mut self, slot: Slot, button: u8) {
        let existing = self.slot_stack(slot);
        let carried = self.carried;
        match (carried, existing) {
            (None, Some(stack)) => {
                let take = if button == 0 {
                    stack.count
                } else {
                    (stack.count + 1) / 2
                };
                let remaining = stack.count.saturating_sub(take);
                self.set_slot(slot, (remaining > 0).then_some(ItemStack { def: stack.def, count: remaining }));
                self.carried = Some(ItemStack { def: stack.def, count: take });
            }
            (Some(mut current), None) => {
                if !self.accepts(current.def, slot) {
                    return;
                }
                let max = self.max_stack(current.def);
                let place = if button == 0 { current.count.min(max) } else { 1 };
                self.set_slot(slot, Some(ItemStack { def: current.def, count: place }));
                current.count = current.count.saturating_sub(place);
                self.carried = (current.count > 0).then_some(current);
            }
            (Some(mut current), Some(stack)) => {
                let max = self.max_stack(current.def);
                if current.def == stack.def && stack.count < max {
                    let space = max - stack.count;
                    let move_count = if button == 0 { space.min(current.count) } else { 1.min(space).min(current.count) };
                    if move_count > 0 {
                        self.set_slot(slot, Some(ItemStack { def: stack.def, count: stack.count + move_count }));
                        current.count -= move_count;
                        self.carried = (current.count > 0).then_some(current);
                    }
                } else if button == 0 {
                    if self.accepts(current.def, slot) {
                        self.set_slot(slot, Some(current));
                        self.carried = Some(stack);
                    }
                }
            }
            _ => {}
        }
    }

    fn quick_move(&mut self, slot: Slot) {
        let Some(stack) = self.slot_stack(slot) else { return };
        if self.kind() != Kind::Inventory {
            // 分类/搜索/快捷栏页里 Shift 点击快捷栏槽位：清空该槽（原版 ItemPickerMenu）。
            if let Slot::Hotbar(_) = slot {
                self.set_slot(slot, None);
            }
            return;
        }
        self.set_slot(slot, None);
        if !self.deposit(stack) {
            self.set_slot(slot, Some(stack));
        }
    }

    /// 把一组物品放进物品栏：优先合并，其次空槽。
    fn deposit(&mut self, stack: ItemStack) -> bool {
        let max = self.max_stack(stack.def);
        let mut count = stack.count;
        let mut order: Vec<Slot> = Vec::new();
        let armor = match data::get().items[data::get().stacks[stack.def as usize].item as usize].as_str() {
            item if item.ends_with("_helmet") || item.ends_with("turtle_helmet") || item.ends_with("_skull") => Some(0),
            item if item.ends_with("_chestplate") || item.ends_with("_elytra") => Some(1),
            item if item.ends_with("_leggings") => Some(2),
            item if item.ends_with("_boots") => Some(3),
            _ => None,
        };
        if let Some(index) = armor {
            order.push(Slot::Armor(index));
        }
        order.extend((0..27).map(|index| Slot::Main(index as u8)));
        order.extend((0..9).map(|index| Slot::Hotbar(index as u8)));
        for target in &order {
            if count == 0 {
                break;
            }
            if let Slot::Armor(index) = target {
                if self.inventory.armor[*index as usize].is_none() && self.accepts(stack.def, *target) {
                    self.set_slot(*target, Some(ItemStack { def: stack.def, count }));
                    count = 0;
                }
                continue;
            }
            let existing = self.slot_stack(*target);
            match existing {
                Some(mut current) if current.def == stack.def && current.count < max => {
                    let space = max - current.count;
                    let moved = space.min(count);
                    current.count += moved;
                    count -= moved;
                    self.set_slot(*target, Some(current));
                }
                None => {
                    let placed = count.min(max);
                    self.set_slot(*target, Some(ItemStack { def: stack.def, count: placed }));
                    count -= placed;
                }
                _ => {}
            }
        }
        count == 0
    }

    fn drop_hovered(&mut self, ctrl: bool) {
        let Some(slot) = self.hover else { return };
        match slot {
            Slot::Creative(_) => {}
            Slot::Trash => {}
            _ => {
                let Some(stack) = self.slot_stack(slot) else { return };
                let drop = if ctrl { stack.count } else { 1 };
                let remaining = stack.count.saturating_sub(drop);
                self.set_slot(slot, (remaining > 0).then_some(ItemStack { def: stack.def, count: remaining }));
                self.redraw = true;
            }
        }
    }

    fn swap_hotbar(&mut self, index: u8) {
        // 原版：创造物品格上按数字键，直接把该物品的整组放进对应快捷栏槽位。
        if let Some(Slot::Creative(cell)) = self.hover {
            if let Some(stack) = self.cell_stack(cell) {
                if self.kind() == Kind::Hotbar && data::get().hotbar.contains(&stack.def) {
                    return;
                }
                let max = self.max_stack(stack.def);
                self.inventory.hotbar[index as usize] = Some(ItemStack { def: stack.def, count: max });
                self.redraw = true;
                return;
            }
        }
        if let Some(slot) = self.hover {
            if let Slot::Creative(cell) = slot {
                if let Some(stack) = self.cell_stack(cell) {
                    let max = self.max_stack(stack.def);
                    self.inventory.hotbar[index as usize] = Some(ItemStack { def: stack.def, count: max });
                }
                self.redraw = true;
                return;
            }
            if slot == Slot::Trash {
                return;
            }
            let other = self.inventory.hotbar[index as usize];
            let current = self.slot_stack(slot);
            if let Slot::Hotbar(source) = slot {
                if source == index {
                    return;
                }
                self.inventory.hotbar[source as usize] = other;
                self.inventory.hotbar[index as usize] = current;
            } else {
                self.set_slot(slot, other);
                self.inventory.hotbar[index as usize] = current;
            }
            self.redraw = true;
            return;
        }
        if self.carried.is_some() {
            let other = self.inventory.hotbar[index as usize];
            self.inventory.hotbar[index as usize] = self.carried;
            self.carried = other;
            self.redraw = true;
        }
    }

    // ---- tooltip ----

    /// 当前悬停物应显示的 tooltip 行；`None` 表示隐藏。
    pub fn tooltip(&self) -> Option<Vec<Vec<Run>>> {
        if let Some(tab) = self.hover_tab {
            let title = data::get().tabs[tab].title[self.lang].clone();
            return Some(vec![vec![Run { text: title, color: 0xFFFFFF, flags: 0 }]]);
        }
        let slot = self.hover?;
        if slot == Slot::Trash {
            let text = data::get().bin_slot[self.lang].clone();
            return Some(vec![vec![Run { text, color: 0xFFFFFF, flags: 0 }]]);
        }
        let stack = self.slot_stack(slot)?;
        let data = data::get();
        let mut lines = data.hover_tooltip(stack.def as usize, self.lang);
        if lines.is_empty() {
            return None;
        }
        let creative_slot = matches!(slot, Slot::Creative(_));
        if !(self.kind() == Kind::Category && creative_slot) {
            // 原版顺序：先把命中的 tag 逐个插到索引 1（视觉上反序），再把分类名从索引 1 开始顺序插入。
            if self.kind() == Kind::Search && creative_slot {
                for tag in &self.visible_tags {
                    if data.stacks[stack.def as usize].tags.contains(tag) {
                        let name = format!("#{}", data.tags[*tag as usize]);
                        lines.insert(1, vec![Run { text: name, color: COLOR_DARK_PURPLE, flags: 0 }]);
                    }
                }
            }
            let mut at = 1usize;
            for tab_index in &data.tabs_of_stack[stack.def as usize] {
                let title = data.tabs[*tab_index as usize].title[self.lang].clone();
                lines.insert(at, vec![Run { text: title, color: COLOR_BLUE, flags: 0 }]);
                at += 1;
            }
        }
        Some(lines)
    }

    pub fn cursor_blink(&self) -> bool {
        self.tick * TICK_MS as u64 / CURSOR_BLINK_MS % 2 == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new(6.0)
    }

    fn open() -> Screen {
        let mut screen = Screen::new(1);
        screen.on_open();
        screen
    }

    /// 创造格 row/col 在窗口客户区里的中心（unit=6）。
    fn cell_center(row: u8, col: u8) -> (f32, f32) {
        let unit = 6.0;
        let x = (9.0 + col as f32 * 18.0) * unit + 8.0 * unit;
        let y = (28.0 + 18.0 + row as f32 * 18.0) * unit + 8.0 * unit;
        (x, y)
    }

    fn click(screen: &mut Screen, layout: &Layout, x: f32, y: f32, button: u8, shift: bool) {
        screen.handle(Input::Down { x, y, button, shift, ctrl: false }, layout);
        screen.handle(Input::Up { x, y, button, shift }, layout);
    }

    fn tab0_def(index: usize) -> u16 {
        data::get().tabs[0].items[index]
    }

    #[test]
    fn creative_click_picks_one_item() {
        let layout = layout();
        let mut screen = open();
        let (x, y) = cell_center(0, 0);
        click(&mut screen, &layout, x, y, 0, false);
        let carried = screen.carried.expect("左键点创造格应拿起物品");
        assert_eq!(carried.def, tab0_def(0));
        assert_eq!(carried.count, 1);
    }

    #[test]
    fn creative_click_other_item_clears_carried() {
        let layout = layout();
        let mut screen = open();
        let (x0, y0) = cell_center(0, 0);
        let (x1, y1) = cell_center(0, 1);
        click(&mut screen, &layout, x0, y0, 0, false);
        assert!(screen.carried.is_some());
        // 26.3 slotClicked：手持物品时左键点另一个创造格 → 清空手持物（不会换成新物品）。
        click(&mut screen, &layout, x1, y1, 0, false);
        assert!(screen.carried.is_none(), "左键点其它创造格应清空手持物");
    }

    #[test]
    fn creative_right_click_other_item_shrinks_carried() {
        let layout = layout();
        let mut screen = open();
        let (x0, y0) = cell_center(0, 0);
        let (x1, y1) = cell_center(0, 1);
        click(&mut screen, &layout, x0, y0, 0, false);
        click(&mut screen, &layout, x0, y0, 0, false);
        assert_eq!(screen.carried.map(|stack| stack.count), Some(2));
        click(&mut screen, &layout, x1, y1, 1, false);
        assert_eq!(screen.carried.map(|stack| stack.count), Some(1), "右键点其它格减一");
        click(&mut screen, &layout, x1, y1, 1, false);
        assert!(screen.carried.is_none(), "减到 0 后清空");
    }

    #[test]
    fn creative_same_item_clicks_grow() {
        let layout = layout();
        let mut screen = open();
        let (x, y) = cell_center(0, 0);
        click(&mut screen, &layout, x, y, 0, false);
        click(&mut screen, &layout, x, y, 0, false);
        assert_eq!(screen.carried.map(|stack| stack.count), Some(2));
    }

    #[test]
    fn creative_shift_click_takes_full_stack() {
        let layout = layout();
        let mut screen = open();
        let (x, y) = cell_center(0, 0);
        click(&mut screen, &layout, x, y, 0, true);
        let carried = screen.carried.expect("Shift 点击应拿起整组");
        assert_eq!(carried.count, screen.max_stack(carried.def));
    }

    #[test]
    fn creative_middle_click_clones_full_stack() {
        let layout = layout();
        let mut screen = open();
        let (x, y) = cell_center(0, 0);
        click(&mut screen, &layout, x, y, 2, false);
        let carried = screen.carried.expect("中键应克隆整组");
        assert_eq!(carried.count, screen.max_stack(carried.def));
    }

    /// 属性等值行（攻击伤害/攻速）在原版带一个前导空格缩进。
    #[test]
    fn attribute_tooltip_lines_are_indented() {
        let layout = layout();
        let mut screen = open();
        screen.select_tab(8, true);
        let (x, y) = cell_center(0, 3); // 战斗页铁剑
        screen.handle(Input::Move { x, y }, &layout);
        let lines = screen.tooltip().expect("铁剑应有悬停提示");
        let line = lines
            .iter()
            .find(|line| line.iter().any(|run| run.text.contains("攻击伤害")))
            .expect("应包含攻击伤害行");
        assert_eq!(line.first().map(|run| run.text.as_str()), Some(" "));
    }

    /// 0 值属性在原版不输出（例如铁靴的盔甲韧性 0 不应显示成 "-0"）。
    #[test]
    fn attribute_tooltip_skips_zero_value() {
        let data = data::get();
        let boots = data
            .items
            .iter()
            .position(|id| id == "minecraft:iron_boots")
            .expect("铁靴物品");
        let stack = data
            .stacks
            .iter()
            .position(|stack| stack.item as usize == boots)
            .expect("铁靴物品栈");
        let lines = data.hover_tooltip(stack, 1);
        assert!(!lines.iter().any(|line| line.iter().any(|run| run.text.contains("-0"))));
    }
}



















