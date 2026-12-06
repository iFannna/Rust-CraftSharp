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
mod search;
#[cfg(test)]
mod tests;
mod tick;

pub use search::SearchBox;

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

#[derive(Clone, Debug)]
pub enum Input {
    Move {
        x: f32,
        y: f32,
    },
    Down {
        x: f32,
        y: f32,
        button: u8,
        shift: bool,
        ctrl: bool,
    },
    Up {
        x: f32,
        y: f32,
        button: u8,
        shift: bool,
    },
    Leave,
    Wheel {
        delta: f32,
    },
    KeyDown {
        vk: u32,
        shift: bool,
        ctrl: bool,
        alt: bool,
        hotbar: HotbarModifier,
    },
    KeyUp,
    Text(String),
    Preedit(Option<String>),
    Tick {
        now_ms: u64,
    },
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
    /// 手持物放到文件格时，把该格文件移到手持物的来源格
    pub file_swap: Option<(Slot, Slot)>,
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
    /// 快捷栏页被文件占用的格子，不画默认预填充物品
    hidden_hotbar: Vec<(u8, u8)>,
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
    /// 手持物从哪个槽位拿起，用于放到文件格时互换
    carried_from: Option<Slot>,
    pending_file_swap: Option<(Slot, Slot)>,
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
            hidden_hotbar: Vec::new(),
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
            carried_from: None,
            pending_file_swap: None,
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
        self.carried_from = None;
        self.pending_file_swap = None;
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

    /// 快捷栏页：这些位置由调用方用文件图标接管，隐藏原来的默认预填充物品。
    pub fn set_hidden_hotbar(&mut self, cells: Vec<(u8, u8)>) {
        if self.hidden_hotbar == cells {
            return;
        }
        self.hidden_hotbar = cells;
        if self.kind() == Kind::Hotbar {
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
        if kind == Kind::Hotbar {
            for index in 0..self.hidden_hotbar.len() {
                let (row, column) = self.hidden_hotbar[index];
                let cell = row as usize * 9 + column as usize;
                if let Some(slot) = self.items.get_mut(cell) {
                    *slot = None;
                }
            }
        }
    }

    #[cfg(debug_assertions)]
    pub fn debug_set_search(&mut self, text: &str) {
        if self.kind() != Kind::Search {
            if let Some(index) = data::get()
                .tabs
                .iter()
                .position(|tab| tab.kind == Kind::Search)
            {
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

    /// 搜索框选中的文字，供剪贴板使用。
    pub fn search_selected(&self) -> String {
        self.search.selected_text()
    }

    /// 剪切选中文字并刷新结果；没有选中时返回空串。
    pub fn search_cut(&mut self) -> String {
        let text = self.search.selected_text();
        if !text.is_empty() {
            self.search.delete_selected();
            self.refresh_search();
        }
        text
    }

    /// 粘贴文字并刷新结果。
    pub fn search_paste(&mut self, text: &str) {
        self.search.insert(text);
        self.search.preedit.clear();
        self.refresh_search();
    }

    pub(super) fn refresh_search(&mut self) {
        let query = self.search.text();
        let (results, tags) = data::get().search_items(&query, self.lang);
        self.results = results;
        self.visible_tags = tags;
        self.items = self
            .results
            .iter()
            .map(|index| Some(ItemStack::one(*index)))
            .collect();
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
            Input::Move { x, y } | Input::Down { x, y, .. } | Input::Up { x, y, .. } => {
                Some((*x, *y))
            }
            _ => None,
        };
        match input {
            Input::Move { x, y } => self.on_move(layout, x, y),
            Input::Down {
                x,
                y,
                button,
                shift,
                ctrl,
            } => self.on_down(layout, x, y, button, shift, ctrl),
            Input::Up {
                x,
                y,
                button,
                shift,
            } => self.on_up(layout, x, y, button, shift),
            Input::Leave => {
                self.hover = None;
                self.hover_tab = None;
                self.redraw = true;
            }
            Input::Wheel { delta } => self.scroll_by(delta),
            Input::KeyDown {
                vk,
                shift,
                ctrl,
                alt,
                hotbar,
            } => self.on_key(vk, shift, ctrl, alt, hotbar),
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
            file_swap: self.pending_file_swap.take(),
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
