//! 创造物品栏交互状态机：标签页、滚动、搜索、容器点击与快捷栏页。
//! 点击语义对齐 26.3 `CreativeModeInventoryScreen` / `AbstractContainerScreen` / `AbstractContainerMenu`。

use super::data::{self, Kind, Run};
use super::font;
use super::icons;
use super::layout::{self, Layout, GRID_COLS, GRID_ROWS};
use super::menu::{DragKind, ItemStack, Menu, Slot, SwapSource};

mod drag;
mod input;
mod menu;

const COLOR_BLUE: u32 = 0x5555FF;
const COLOR_DARK_PURPLE: u32 = 0xAA00AA;
pub const CURSOR_BLINK_MS: u64 = 300;
const SWING_TICKS: u32 = 6;
/// 游戏刻间隔（20tps）；挥臂关键姿势按刻推进，中间帧按时间插值
const GAME_TICK_MS: u64 = 50;
/// 挥臂从 0 到 1 的时长，之后停留一刻再结束
const SWING_MS: u64 = SWING_TICKS as u64 * GAME_TICK_MS;
const DOUBLE_CLICK_MS: u64 = 250;
const SEARCH_MAX: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HotbarModifier {
    None,
    Save,
    Load,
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

    fn word_position(&self, dir: i32, from: usize) -> usize {
        let length = self.chars.len();
        let mut result = from.min(length);
        if dir > 0 {
            for _ in 0..dir {
                match self.chars[result..].iter().position(|ch| *ch == ' ') {
                    Some(offset) => {
                        result += offset;
                        while result < length && self.chars[result] == ' ' {
                            result += 1;
                        }
                    }
                    None => result = length,
                }
            }
        } else {
            for _ in 0..-dir {
                while result > 0 && self.chars[result - 1] == ' ' {
                    result -= 1;
                }
                while result > 0 && self.chars[result - 1] != ' ' {
                    result -= 1;
                }
            }
        }
        result
    }

    pub fn backspace(&mut self, whole_word: bool) {
        if self.delete_selection() {
            return;
        }
        if whole_word {
            self.delete_to(self.word_position(-1, self.cursor));
        } else if self.cursor > 0 {
            self.chars.remove(self.cursor - 1);
            self.cursor -= 1;
            self.anchor = self.cursor;
        }
    }

    pub fn delete(&mut self, whole_word: bool) {
        if self.delete_selection() {
            return;
        }
        if whole_word {
            self.delete_to(self.word_position(1, self.cursor));
        } else if self.cursor < self.chars.len() {
            self.chars.remove(self.cursor);
        }
    }

    fn delete_to(&mut self, target: usize) {
        let (start, end) = (self.cursor.min(target), self.cursor.max(target));
        if start != end {
            self.chars.drain(start..end);
            self.cursor = start;
            self.anchor = start;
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

    pub fn delete_selected(&mut self) {
        self.delete_selection();
    }

    fn select_word(&mut self, position: usize) {
        let start = self.word_position(-1, position);
        let end = self.word_position(1, position);
        self.move_to(start, false);
        self.move_to(end, true);
    }
}

#[derive(Clone, Debug)]
pub enum Input {
    Move { x: f32, y: f32 },
    Down { x: f32, y: f32, button: u8, shift: bool, ctrl: bool },
    Up { x: f32, y: f32, button: u8, shift: bool },
    Leave,
    Wheel { delta: f32 },
    KeyDown { vk: u32, shift: bool, ctrl: bool, alt: bool, hotbar: HotbarModifier },
    KeyUp,
    Text(String),
    Preedit(Option<String>),
    Tick { now_ms: u64 },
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
    /// 只有会随帧变化的格子需要重绘，由窗口按脏区处理
    pub animated: bool,
    pub close: bool,
    pub clipboard: Option<ClipboardAction>,
}

/// 按下后尚未结算的拖拽分配。
struct Drag {
    button: u8,
    kind: DragKind,
    slots: Vec<Slot>,
    remainder: i32,
}

fn quick_craft_place_count(slots: usize, kind: DragKind, carried: ItemStack) -> u16 {
    match kind {
        DragKind::Even => (carried.count as usize / slots.max(1)) as u16,
        DragKind::Odd => 1,
        DragKind::Clone => ItemStack::max_stack(carried.def),
    }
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
    pub menu: Menu,
    pub hover: Option<Slot>,
    pub hover_tab: Option<usize>,
    pub mouse: (f32, f32),
    pub results: Vec<u16>,
    pub visible_tags: Vec<u16>,
    /// 当前标签页可见的创造格物品（快捷栏页含已保存的快捷栏）。
    pub items: Vec<Option<ItemStack>>,
    /// 单调毫秒时钟；动画与输入计时都以它为准
    now_ms: u64,
    /// 打开窗口时的时钟原点，待机 bob 用相对时间避免大数精度损失
    origin_ms: Option<u64>,
    pub open: bool,
    /// 界面内容代次：tooltip 内容缓存用它判断是否需要重算。
    pub revision: u64,
    /// 高级提示（F3+H）。
    pub advanced: bool,
    last_blink: bool,
    last_glint_frame: u64,
    last_dynamic: u64,
    swing_start: Option<u64>,
    /// 挥臂期间又发生丢弃时排一次待播，当前动作结束后立刻接着播
    swing_queued: bool,
    scroll_drag: bool,
    search_drag: bool,
    drag: Option<Drag>,
    skip_release: bool,
    double_click: bool,
    last_press: Option<(Option<Slot>, u64, u8)>,
    last_quick_moved: Option<ItemStack>,
    redraw: bool,
    /// 随帧变化的格子需要局部重绘
    animated: bool,
    /// 只影响个别格子的改动，由窗口按格子重绘
    damage_slots: Vec<Slot>,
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
            menu: Menu::new(),
            hover: None,
            hover_tab: None,
            mouse: (0.0, 0.0),
            results: Vec::new(),
            visible_tags: Vec::new(),
            items: Vec::new(),
            now_ms: 0,
            origin_ms: None,
            open: false,
            revision: 0,
            advanced: false,
            last_blink: true,
            last_glint_frame: 0,
            last_dynamic: 0,
            swing_start: None,
            swing_queued: false,
            scroll_drag: false,
            search_drag: false,
            drag: None,
            skip_release: false,
            double_click: false,
            last_press: None,
            last_quick_moved: None,
            redraw: true,
            animated: false,
            damage_slots: Vec::new(),
            close: false,
            pending_clipboard: None,
        };
        screen.select_tab(0, true);
        screen
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn on_open(&mut self) {
        self.select_tab(0, true);
        self.search.clear();
        self.search.focused = false;
        self.menu.carried = None;
        self.hover = None;
        self.hover_tab = None;
        self.scroll = 0.0;
        self.drag = None;
        self.skip_release = false;
        self.double_click = false;
        self.last_press = None;
        self.scroll_drag = false;
        self.search_drag = false;
        self.suppress_text = false;
        self.swing_start = None;
        self.swing_queued = false;
        self.origin_ms = None;
        // 上次关闭时 ESC/E 会把 close 置 true；若不复位，重新打开后下一帧会立刻再次关闭。
        self.close = false;
        self.pending_clipboard = None;
        self.redraw = true;
        self.touch();
    }

    pub fn set_language(&mut self, lang: usize) {
        if self.lang != lang {
            self.lang = lang;
            self.redraw = true;
            self.touch();
        }
    }

    pub fn toggle_advanced(&mut self) {
        self.advanced = !self.advanced;
        self.redraw = true;
        self.touch();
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

    fn row_count(&self) -> usize {
        let rows = self.items.len().div_ceil(self.columns());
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

    #[cfg(debug_assertions)]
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
        self.drag = None;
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
        self.touch();
    }

    fn rebuild_items(&mut self) {
        let data = data::get();
        let kind = data.tabs[self.selected].kind;
        self.items = if kind == Kind::Hotbar {
            let mut items: Vec<Option<ItemStack>> = vec![None; 81];
            for row in 0..9 {
                match self.menu.saved_hotbar(row) {
                    Some(saved) => {
                        for (column, stack) in saved.iter().enumerate() {
                            items[row * 9 + column] = *stack;
                        }
                    }
                    None => {
                        if let Some(def) = data.hotbar.get(row) {
                            items[row * 9 + row] = Some(ItemStack::one(*def));
                        }
                    }
                }
            }
            items
        } else {
            data.tab_items(self.selected)
                .into_iter()
                .map(|def| def.map(ItemStack::one))
                .collect()
        };
    }

    #[cfg(debug_assertions)]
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

    #[cfg(debug_assertions)]
    pub fn debug_set_row(&mut self, row: usize) {
        self.scroll = self.scroll_for_row(row);
    }

    pub(super) fn refresh_search(&mut self) {
        let query = self.search.text();
        let (results, tags) = data::get().search_items(&query, self.lang);
        self.results = results;
        self.visible_tags = tags;
        self.items = self.results.iter().map(|index| Some(ItemStack::one(*index))).collect();
        self.scroll = 0.0;
        self.redraw = true;
        self.touch();
    }

    /// 当前屏幕第 `cell` 格（从滚动位置起）的物品。
    fn cell_stack(&self, cell: u8) -> Option<ItemStack> {
        let index = self.row_index() * self.columns() + cell as usize;
        self.items.get(index).copied().flatten()
    }

    fn slot_stack(&self, slot: Slot) -> Option<ItemStack> {
        match slot {
            Slot::Creative(cell) => self.cell_stack(cell),
            Slot::Trash => None,
            _ => self.menu.inventory.stack(slot),
        }
    }

    /// 快捷栏页的锁定纸占位不可拾取。
    fn locked(&self, def: u16) -> bool {
        data::get().hotbar.contains(&def)
    }

    pub fn handle(&mut self, input: Input, layout: &Layout) -> Update {
        let position = match &input {
            Input::Move { x, y } | Input::Down { x, y, .. } | Input::Up { x, y, .. } => Some((*x, *y)),
            _ => None,
        };
        match input {
            Input::Move { x, y } => self.on_move(layout, x, y),
            Input::Down { x, y, button, shift, ctrl } => self.on_down(layout, x, y, button, shift, ctrl),
            Input::Up { x, y, button, shift } => self.on_up(layout, x, y, button, shift),
            Input::Leave => {
                self.hover = None;
                self.hover_tab = None;
                self.redraw = true;
            }
            Input::Wheel { delta } => self.scroll_by(delta),
            Input::KeyDown { vk, shift, ctrl, alt, hotbar } => self.on_key(vk, shift, ctrl, alt, hotbar),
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
            Input::Tick { now_ms } => self.on_tick(now_ms),
            Input::Focus(focused) => {
                if !focused {
                    self.reset_press();
                }
            }
            Input::CaptureLost => self.reset_press(),
        }
        if let Some(position) = position {
            self.mouse = position;
        }
        let update = Update {
            redraw: self.redraw,
            animated: std::mem::take(&mut self.animated),
            close: self.close,
            clipboard: self.pending_clipboard.take(),
        };
        self.redraw = false;
        update
    }

    fn reset_press(&mut self) {
        self.scroll_drag = false;
        self.search_drag = false;
        self.drag = None;
        self.skip_release = false;
    }

    /// 玩家预览动画：`age` 为 20tps 游戏刻年龄，`swing` 为挥臂进度 0..1
    /// 关键姿势按 20tps 分布，挡位只决定中间帧密度，动作时长和轨迹不变
    pub fn animation(&self) -> super::player::Animation {
        let elapsed = self.elapsed_ms();
        let swing = self.swing_start.and_then(|start| {
            let since = self.now_ms.saturating_sub(start);
            if since >= SWING_MS {
                // 已到 1.0：排了下一遍就先按下一遍的起手姿势显示，否则停在最后一帧
                if self.swing_queued {
                    return Some(0.0);
                }
                return (since < SWING_MS + GAME_TICK_MS).then_some(1.0);
            }
            Some(since as f32 / SWING_MS as f32)
        });
        super::player::Animation { age: elapsed as f32 / GAME_TICK_MS as f32, swing }
    }

    /// 输入事件先同步时钟，丢弃与双击等计时不落后于最近的帧
    pub fn set_now(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
    }

    fn elapsed_ms(&self) -> u64 {
        self.now_ms.saturating_sub(self.origin_ms.unwrap_or(self.now_ms))
    }

    /// 触发一次主手挥臂；进度未到 1.0 时只排队一次，到 1.0 即可重新起手
    pub(super) fn start_swing(&mut self) {
        let now = self.now_ms;
        if let Some(start) = self.swing_start {
            if now.saturating_sub(start) < SWING_MS {
                self.swing_queued = true;
                return;
            }
        }
        self.swing_start = Some(now);
        self.swing_queued = false;
    }

    pub fn set_cursor(&mut self, position: (f32, f32)) {
        self.cursor = position;
    }

    /// 当前正在拖拽分配的格子，按进入顺序
    pub fn drag_slots(&self) -> &[Slot] {
        self.drag.as_ref().map(|drag| drag.slots.as_slice()).unwrap_or(&[])
    }

    /// 取出只影响个别格子的待重绘请求
    pub fn take_damage_slots(&mut self) -> Vec<Slot> {
        std::mem::take(&mut self.damage_slots)
    }

    fn on_tick(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
        if self.origin_ms.is_none() {
            self.origin_ms = Some(now_ms);
        }
        let blink = self.cursor_blink();
        if self.search.focused && blink != self.last_blink {
            self.redraw = true;
        }
        self.last_blink = blink;
        if self.any_glint() {
            let frame = icons::glint_frame();
            if frame != self.last_glint_frame {
                self.animated = true;
            }
            self.last_glint_frame = frame;
        }
        let dynamic = self.dynamic_signature();
        if dynamic != self.last_dynamic {
            self.animated = true;
            self.last_dynamic = dynamic;
        }
        if let Some(start) = self.swing_start {
            let since = now_ms.saturating_sub(start);
            if since >= SWING_MS && self.swing_queued {
                self.swing_start = Some(now_ms);
                self.swing_queued = false;
            } else if since >= SWING_MS + GAME_TICK_MS {
                self.swing_start = None;
            }
        }
    }

    fn any_glint(&self) -> bool {
        self.visible_stacks().any(|stack| data::get().stacks[stack.def as usize].glint)
    }

    /// 可见物品中所有随帧变化图标的状态签名；变化时重绘。
    fn dynamic_signature(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        for stack in self.visible_stacks() {
            if let Some(token) = icons::dynamic_token(stack.def) {
                hash ^= ((stack.def as u64) << 32) | (token & 0xffff_ffff);
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        hash
    }

    /// 当前屏幕上所有会绘制的物品：标签图标、可见创造格、物品栏页物品、手持物。
    fn visible_stacks(&self) -> impl Iterator<Item = ItemStack> + '_ {
        let tabs = data::get().tabs.iter().map(|tab| ItemStack::one(tab.icon));
        let start = if self.is_inventory() { 0 } else { self.row_index() * self.columns() };
        let cells = self
            .items
            .iter()
            .skip(start)
            .take(GRID_ROWS as usize * self.columns())
            .flatten()
            .copied();
        let inventory: Vec<ItemStack> = if self.is_inventory() {
            self.menu
                .inventory
                .slots()
                .filter_map(|slot| self.menu.inventory.stack(slot))
                .collect()
        } else {
            Vec::new()
        };
        tabs.chain(cells).chain(inventory).chain(self.menu.carried)
    }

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
        if self.menu.carried.is_some() {
            return None;
        }
        let stack = self.slot_stack(slot)?;
        let data = data::get();
        let mut lines = data.hover_tooltip(stack.def as usize, self.lang, self.advanced);
        if lines.is_empty() {
            return None;
        }
        let creative_slot = matches!(slot, Slot::Creative(_));
        if !(self.kind() == Kind::Category && creative_slot) {
            if self.kind() == Kind::Search && creative_slot {
                for tag in &self.visible_tags {
                    if data.stacks[stack.def as usize].tags.contains(tag) {
                        let name = format!("#{}", data.tags[*tag as usize]);
                        lines.insert(1, vec![Run { text: name, color: COLOR_DARK_PURPLE, flags: 0 }]);
                    }
                }
            }
            for (at, tab_index) in (1usize..).zip(data.tabs_of_stack[stack.def as usize].iter()) {
                let title = data.tabs[*tab_index as usize].title[self.lang].clone();
                lines.insert(at, vec![Run { text: title, color: COLOR_BLUE, flags: 0 }]);
            }
        }
        Some(lines)
    }

    pub fn cursor_blink(&self) -> bool {
        self.now_ms / CURSOR_BLINK_MS % 2 == 0
    }
}

/// 一次点击动作（对应原版 ContainerInput 的子集）。
#[derive(Clone, Copy)]
enum Click {
    Pickup { secondary: bool },
    QuickMove,
    Clone,
    PickupAll,
    Swap(SwapSource),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new(6.0)
    }

    fn open() -> (Screen, Layout) {
        let mut screen = Screen::new(1);
        screen.on_open();
        (screen, layout())
    }

    /// 生存物品栏页才有主背包/护甲/副手/垃圾桶槽位。
    fn open_inventory() -> (Screen, Layout) {
        let mut screen = Screen::new(1);
        screen.on_open();
        let index = data::get().tabs.iter().position(|tab| tab.kind == Kind::Inventory).unwrap();
        screen.select_tab(index, true);
        (screen, layout())
    }

    fn center(rect: layout::Rect) -> (f32, f32) {
        (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    fn press(screen: &mut Screen, layout: &Layout, at: (f32, f32), button: u8, shift: bool) {
        screen.handle(
            Input::Down {
                x: at.0,
                y: at.1,
                button,
                shift,
                ctrl: false,
            },
            layout,
        );
    }

    fn release(screen: &mut Screen, layout: &Layout, at: (f32, f32), button: u8, shift: bool) {
        screen.handle(
            Input::Up {
                x: at.0,
                y: at.1,
                button,
                shift,
            },
            layout,
        );
    }

    fn click(screen: &mut Screen, layout: &Layout, at: (f32, f32), button: u8, shift: bool) {
        press(screen, layout, at, button, shift);
        release(screen, layout, at, button, shift);
    }

    fn key(screen: &mut Screen, layout: &Layout, vk: u32, ctrl: bool, hotbar: HotbarModifier) {
        screen.handle(
            Input::KeyDown {
                vk,
                shift: false,
                ctrl,
                alt: false,
                hotbar,
            },
            layout,
        );
    }

    fn hover(screen: &mut Screen, layout: &Layout, at: (f32, f32)) {
        screen.handle(Input::Move { x: at.0, y: at.1 }, layout);
    }

    fn def(item: &str) -> u16 {
        let data = data::get();
        let item = data.items.iter().position(|id| id == item).expect("item");
        data.stacks
            .iter()
            .position(|stack| stack.item as usize == item)
            .expect("stack") as u16
    }

    fn stack(def: u16, count: u16) -> Option<ItemStack> {
        Some(ItemStack { def, count })
    }

    fn creative_cell(row: u8, col: u8) -> (f32, f32) {
        center(layout().slot(row, col))
    }

    #[test]
    fn drop_triggers_swing_animation() {
        let (mut screen, layout) = open_inventory();
        screen.menu.inventory.main[0] = stack(def("minecraft:oak_planks"), 4);
        let at = center(layout.main_slot(0));
        hover(&mut screen, &layout, at);
        key(&mut screen, &layout, 0x51, false, HotbarModifier::None);
        assert!(screen.animation().swing.is_some(), "Q 丢弃应触发主手挥臂");

        // 界面外丢弃手持物同样挥臂
        let (mut screen, layout) = open();
        screen.menu.carried = stack(def("minecraft:oak_planks"), 4);
        let outside = (-40.0, 300.0);
        press(&mut screen, &layout, outside, 0, false);
        release(&mut screen, &layout, outside, 0, false);
        assert!(screen.menu.carried.is_none());
        assert!(screen.animation().swing.is_some(), "界面外丢弃应触发主手挥臂");
    }

    fn tick_times(screen: &mut Screen, layout: &Layout, count: u32) {
        for _ in 0..count {
            let now_ms = screen.now_ms + 16;
            screen.handle(Input::Tick { now_ms }, layout);
        }
    }

    #[test]
    fn swing_progress_interpolates_between_ticks() {
        let (mut screen, layout) = open_inventory();
        screen.menu.inventory.main[0] = stack(def("minecraft:oak_planks"), 4);
        hover(&mut screen, &layout, center(layout.main_slot(0)));
        key(&mut screen, &layout, 0x51, false, HotbarModifier::None);

        // 关键姿势仍在 20tps 节点上，帧率挡位只决定节点之间的插值密度
        assert_eq!(screen.animation().swing, Some(0.0));
        tick_times(&mut screen, &layout, 3); // 48ms
        assert_eq!(screen.animation().swing, Some(48.0f32 / 300.0));
        tick_times(&mut screen, &layout, 1); // 64ms
        assert_eq!(screen.animation().swing, Some(64.0f32 / 300.0));
        tick_times(&mut screen, &layout, 15); // 304ms，已到 1.0
        assert_eq!(screen.animation().swing, Some(1.0));
        tick_times(&mut screen, &layout, 3); // 352ms，结束
        assert_eq!(screen.animation().swing, None);
    }

    #[test]
    fn swing_queues_retrigger_until_progress_complete() {
        let (mut screen, layout) = open_inventory();
        screen.menu.inventory.main[0] = stack(def("minecraft:oak_planks"), 4);
        hover(&mut screen, &layout, center(layout.main_slot(0)));
        key(&mut screen, &layout, 0x51, false, HotbarModifier::None);
        tick_times(&mut screen, &layout, 6); // 96ms
        let before = screen.animation().swing.expect("swing");

        // 进度未到 1.0 时再次丢弃：排队一次，当前动作不重置
        screen.menu.carried = stack(def("minecraft:oak_planks"), 2);
        let outside = (-40.0, 300.0);
        press(&mut screen, &layout, outside, 0, false);
        release(&mut screen, &layout, outside, 0, false);
        assert_eq!(screen.animation().swing, Some(before));

        tick_times(&mut screen, &layout, 12); // 288ms，仍是同一遍动作
        assert_eq!(screen.animation().swing, Some(288.0f32 / 300.0));
        tick_times(&mut screen, &layout, 1); // 304ms，到 1.0 后立刻接着下一遍
        assert_eq!(screen.animation().swing, Some(0.0));
    }

    #[test]
    fn held_drop_plays_full_swing_cycles() {
        let (mut screen, layout) = open_inventory();
        screen.menu.inventory.main[0] = stack(def("minecraft:oak_planks"), 4);
        hover(&mut screen, &layout, center(layout.main_slot(0)));
        key(&mut screen, &layout, 0x51, false, HotbarModifier::None);

        // 模拟长按：每 32ms 重复丢弃一次
        let outside = (-40.0, 300.0);
        for _ in 0..9 {
            tick_times(&mut screen, &layout, 1);
            screen.menu.carried = stack(def("minecraft:oak_planks"), 2);
            press(&mut screen, &layout, outside, 0, false);
            release(&mut screen, &layout, outside, 0, false);
            tick_times(&mut screen, &layout, 1);
        }
        assert_eq!(screen.animation().swing, Some(288.0f32 / 300.0), "重复丢弃不应打断当前挥臂");
        tick_times(&mut screen, &layout, 1); // 304ms
        assert_eq!(screen.animation().swing, Some(0.0), "到 1.0 后接着下一遍");
    }

    #[test]
    fn idle_animation_ticks() {
        let (mut screen, layout) = open_inventory();
        tick_times(&mut screen, &layout, 25);
        assert!(screen.animation().age > 0.0, "待机动画年龄应随时间增长");
    }

    #[test]
    fn creative_click_picks_one_and_other_clears() {
        let (mut screen, layout) = open();
        click(&mut screen, &layout, creative_cell(0, 0), 0, false);
        let carried = screen.menu.carried.expect("左键创造格应拿起物品");
        assert_eq!(carried.def, def("minecraft:oak_log"));
        assert_eq!(carried.count, 1);
        click(&mut screen, &layout, creative_cell(0, 1), 0, false);
        assert!(screen.menu.carried.is_none(), "点其它创造格应清空手持物");
    }

    #[test]
    fn creative_right_click_other_shrinks() {
        let (mut screen, layout) = open();
        click(&mut screen, &layout, creative_cell(0, 0), 0, false);
        click(&mut screen, &layout, creative_cell(0, 0), 0, false);
        assert_eq!(screen.menu.carried.map(|stack| stack.count), Some(2));
        click(&mut screen, &layout, creative_cell(0, 1), 1, false);
        assert_eq!(screen.menu.carried.map(|stack| stack.count), Some(1));
        click(&mut screen, &layout, creative_cell(0, 1), 1, false);
        assert!(screen.menu.carried.is_none());
    }

    #[test]
    fn creative_shift_click_takes_full_stack() {
        let (mut screen, layout) = open();
        click(&mut screen, &layout, creative_cell(0, 0), 0, true);
        let carried = screen.menu.carried.expect("Shift 点击应拿整组");
        assert_eq!(carried.count, ItemStack::max_stack(carried.def));
    }

    #[test]
    fn armor_quick_move_goes_to_inventory() {
        let (mut screen, layout) = open_inventory();
        let helmet = def("minecraft:iron_helmet");
        screen.menu.inventory.armor[0] = stack(helmet, 1);
        let at = center(layout.armor_slot(0));
        click(&mut screen, &layout, at, 0, true);
        assert!(screen.menu.inventory.armor[0].is_none(), "装备槽 Shift 点击应移入物品栏");
        assert!(
            screen.menu.inventory.slots().any(|slot| screen.menu.inventory.stack(slot).map(|stack| stack.def) == Some(helmet)),
            "物品应出现在物品栏"
        );
    }

    #[test]
    fn quick_move_partial_move_keeps_remainder() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        let stone = def("minecraft:oak_wood");
        screen.menu.inventory.main[0] = stack(planks, 20);
        for index in 1..27 {
            screen.menu.inventory.main[index] = stack(stone, 64);
        }
        for index in 0..9 {
            screen.menu.inventory.hotbar[index] = stack(stone, 64);
        }
        screen.menu.inventory.hotbar[8] = stack(planks, 60);
        let at = center(layout.main_slot(0));
        click(&mut screen, &layout, at, 0, true);
        assert_eq!(screen.menu.inventory.main[0].map(|stack| stack.count), Some(16));
        assert_eq!(screen.menu.inventory.hotbar[8].map(|stack| stack.count), Some(64));
        let total: u32 = screen
            .menu
            .inventory
            .slots()
            .filter_map(|slot| screen.menu.inventory.stack(slot))
            .filter(|stack| stack.def == planks)
            .map(|stack| stack.count as u32)
            .sum();
        assert_eq!(total, 80, "部分移动不应复制物品");
    }

    #[test]
    fn number_key_swaps_hotbar() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        let stone = def("minecraft:oak_wood");
        screen.menu.inventory.main[0] = stack(planks, 3);
        screen.menu.inventory.hotbar[2] = stack(stone, 7);
        hover(&mut screen, &layout, center(layout.main_slot(0)));
        key(&mut screen, &layout, 0x33, false, HotbarModifier::None);
        assert_eq!(screen.menu.inventory.main[0], stack(stone, 7));
        assert_eq!(screen.menu.inventory.hotbar[2], stack(planks, 3));
    }

    #[test]
    fn swap_requires_empty_hand() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        screen.menu.inventory.main[0] = stack(planks, 3);
        screen.menu.carried = stack(planks, 1);
        hover(&mut screen, &layout, center(layout.main_slot(0)));
        key(&mut screen, &layout, 0x31, false, HotbarModifier::None);
        assert!(screen.menu.inventory.hotbar[0].is_none(), "手持物品时数字键不应交换");
    }

    #[test]
    fn f_key_swaps_offhand() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        let stone = def("minecraft:oak_wood");
        screen.menu.inventory.main[0] = stack(planks, 3);
        screen.menu.inventory.offhand = stack(stone, 5);
        hover(&mut screen, &layout, center(layout.main_slot(0)));
        key(&mut screen, &layout, 0x46, false, HotbarModifier::None);
        assert_eq!(screen.menu.inventory.main[0], stack(stone, 5));
        assert_eq!(screen.menu.inventory.offhand, stack(planks, 3));
    }

    #[test]
    fn middle_click_clones_full_stack() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        screen.menu.inventory.main[0] = stack(planks, 5);
        let at = center(layout.main_slot(0));
        click(&mut screen, &layout, at, 2, false);
        assert_eq!(screen.menu.carried, stack(planks, ItemStack::max_stack(planks)));
    }

    #[test]
    fn double_click_collects_matching_items() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        screen.menu.inventory.main[0] = stack(planks, 5);
        screen.menu.inventory.main[1] = stack(planks, 3);
        let at = center(layout.main_slot(0));
        click(&mut screen, &layout, at, 0, false);
        click(&mut screen, &layout, at, 0, false);
        assert_eq!(screen.menu.carried, stack(planks, 8));
        assert!(screen.menu.inventory.main[1].is_none());
    }

    #[test]
    fn drag_distributes_evenly() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        screen.menu.carried = stack(planks, 9);
        let first = center(layout.main_slot(0));
        let second = center(layout.main_slot(1));
        let third = center(layout.main_slot(2));
        press(&mut screen, &layout, first, 0, false);
        hover(&mut screen, &layout, first);
        hover(&mut screen, &layout, second);
        hover(&mut screen, &layout, third);
        assert_eq!(screen.drag_preview(Slot::Main(0)), Some((ItemStack { def: planks, count: 3 }, false)));
        assert_eq!(screen.drag_preview(Slot::Main(1)), Some((ItemStack { def: planks, count: 3 }, false)));
        assert_eq!(screen.carried_count(), None, "剩余数量为 0 时原版不绘制手持物");
        release(&mut screen, &layout, third, 0, false);
        assert_eq!(screen.menu.inventory.main[0], stack(planks, 3));
        assert_eq!(screen.menu.inventory.main[1], stack(planks, 3));
        assert_eq!(screen.menu.inventory.main[2], stack(planks, 3));
        assert!(screen.menu.carried.is_none());
    }

    #[test]
    fn drag_single_slot_hides_slot_and_keeps_carried() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        screen.menu.carried = stack(planks, 9);
        let first = center(layout.main_slot(0));
        press(&mut screen, &layout, first, 0, false);
        hover(&mut screen, &layout, first);
        assert!(screen.drag_hides_slot(Slot::Main(0)), "单槽拖拽时该槽位不画原物品");
        assert_eq!(screen.carried_count(), Some(9));
        assert_eq!(screen.drag_preview(Slot::Main(0)), None, "单槽拖拽不显示预览");
        release(&mut screen, &layout, first, 0, false);
        assert_eq!(screen.menu.inventory.main[0], stack(planks, 9));
    }

    #[test]
    fn click_outside_drops_carried() {
        let (mut screen, layout) = open();
        screen.menu.carried = stack(def("minecraft:oak_planks"), 4);
        let outside = (820.0, 10.0);
        press(&mut screen, &layout, outside, 0, false);
        release(&mut screen, &layout, outside, 0, false);
        assert!(screen.menu.carried.is_none(), "界面外左键应丢弃整组");
    }

    #[test]
    fn search_tab_swallows_q_and_digits() {
        let (mut screen, layout) = open();
        let search = data::get().tabs.iter().position(|tab| tab.kind == Kind::Search).unwrap();
        screen.select_tab(search, true);
        screen.debug_set_search("剑");
        let cell = center(layout.slot(0, 0));
        hover(&mut screen, &layout, cell);
        let planks = def("minecraft:oak_planks");
        screen.menu.inventory.hotbar[0] = stack(planks, 4);
        key(&mut screen, &layout, 0x51, false, HotbarModifier::None);
        assert_eq!(screen.menu.inventory.hotbar[0], stack(planks, 4), "搜索页 Q 不应丢弃物品");
        key(&mut screen, &layout, 0x31, false, HotbarModifier::None);
        assert_eq!(
            screen.menu.inventory.hotbar[0].map(|stack| stack.count),
            Some(ItemStack::max_stack(screen.menu.inventory.hotbar[0].unwrap().def)),
            "悬停搜索结果时数字键应换入整组"
        );
        let text = screen.search.text();
        screen.handle(Input::Text("1".to_string()), &layout);
        assert_eq!(screen.search.text(), text, "换槽后不应把数字打进搜索框");
    }

    #[test]
    fn tag_search_matches_namespace() {
        let (hits, tags) = data::get().search_items("#minecraft:logs", 1);
        assert!(!tags.is_empty());
        assert!(!hits.is_empty());
    }

    #[test]
    fn tooltip_hidden_while_carrying() {
        let (mut screen, layout) = open();
        hover(&mut screen, &layout, creative_cell(0, 0));
        assert!(screen.tooltip().is_some());
        screen.menu.carried = stack(def("minecraft:oak_planks"), 1);
        assert!(screen.tooltip().is_none(), "手持物品时不显示悬停提示");
    }

    #[test]
    fn advanced_tooltip_adds_item_id() {
        let (mut screen, layout) = open();
        hover(&mut screen, &layout, creative_cell(0, 0));
        let normal = screen.tooltip().unwrap();
        screen.toggle_advanced();
        let advanced = screen.tooltip().unwrap();
        assert!(advanced.len() > normal.len());
        assert!(
            advanced.iter().any(|line| line.first().map(|run| run.text.starts_with("minecraft:")).unwrap_or(false)),
            "高级提示应包含物品 id"
        );
    }

    #[test]
    fn hotbar_save_and_load() {
        let (mut screen, layout) = open();
        let planks = def("minecraft:oak_planks");
        screen.menu.inventory.hotbar[0] = stack(planks, 12);
        key(&mut screen, &layout, 0x31, false, HotbarModifier::Save);
        screen.menu.inventory.hotbar = [None; 9];
        let hotbar_tab = data::get().tabs.iter().position(|tab| tab.kind == Kind::Hotbar).unwrap();
        screen.select_tab(hotbar_tab, true);
        assert_eq!(screen.items[0], stack(planks, 12), "快捷栏页应显示已保存的快捷栏");
        key(&mut screen, &layout, 0x31, false, HotbarModifier::Load);
        assert_eq!(screen.menu.inventory.hotbar[0], stack(planks, 12));
    }

    #[test]
    fn search_word_navigation() {
        let mut boxed = SearchBox::default();
        boxed.chars = "abc def".chars().collect();
        boxed.cursor = boxed.chars.len();
        boxed.anchor = boxed.cursor;
        assert_eq!(boxed.word_position(-1, boxed.cursor), 4);
        assert_eq!(boxed.word_position(-2, boxed.cursor), 0);
        assert_eq!(boxed.word_position(1, 0), 4);
        boxed.backspace(true);
        assert_eq!(boxed.text(), "abc ");
    }

    #[test]
    fn release_click_with_carried_places_item() {
        let (mut screen, layout) = open_inventory();
        let planks = def("minecraft:oak_planks");
        screen.menu.carried = stack(planks, 5);
        let at = center(layout.main_slot(0));
        click(&mut screen, &layout, at, 0, false);
        assert_eq!(screen.menu.inventory.main[0], stack(planks, 5));
        assert!(screen.menu.carried.is_none());
    }

    #[test]
    fn double_click_on_creative_cell_adds_one() {
        let (mut screen, layout) = open();
        let at = creative_cell(0, 0);
        click(&mut screen, &layout, at, 0, false);
        click(&mut screen, &layout, at, 0, false);
        assert_eq!(screen.menu.carried.map(|stack| stack.count), Some(2));
    }

    #[test]
    fn outside_right_click_drops_one() {
        let (mut screen, layout) = open();
        screen.menu.carried = stack(def("minecraft:oak_planks"), 4);
        let outside = (820.0, 10.0);
        press(&mut screen, &layout, outside, 1, false);
        release(&mut screen, &layout, outside, 1, false);
        assert_eq!(screen.menu.carried.map(|stack| stack.count), Some(3));
    }

    #[test]
    fn creative_tab_hotbar_shift_click_clears() {
        let (mut screen, layout) = open();
        let planks = def("minecraft:oak_planks");
        screen.menu.inventory.hotbar[0] = stack(planks, 9);
        let at = center(layout.hotbar_slot(0));
        click(&mut screen, &layout, at, 0, true);
        assert!(screen.menu.inventory.hotbar[0].is_none(), "创造页快捷栏 Shift 点击应清空");
    }

    #[test]
    fn hotbar_placeholder_is_locked() {
        let (mut screen, layout) = open();
        let hotbar_tab = data::get().tabs.iter().position(|tab| tab.kind == Kind::Hotbar).unwrap();
        screen.select_tab(hotbar_tab, true);
        let locked = screen.items[0].expect("空行应有锁定占位");
        assert!(screen.locked(locked.def));
        click(&mut screen, &layout, creative_cell(0, 0), 0, false);
        assert!(screen.menu.carried.is_none(), "锁定占位不可拾取");
    }
}

