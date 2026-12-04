//! 原版创造物品栏的 GUI 几何常量与窗口像素换算。

use super::data::{Row, Tab};

/// GUI 像素常量，全部来自 26.3 `CreativeModeInventoryScreen` / `AbstractContainerScreen`。
pub const PANEL_W: f32 = 195.0;
pub const PANEL_H: f32 = 136.0;
/// 上排标签在面板上方 28px、下排标签在面板下方 28px，整体窗口因此是 195x192。
pub const PANEL_Y: f32 = 28.0;
pub const WINDOW_W: f32 = PANEL_W;
pub const WINDOW_H: f32 = PANEL_Y + PANEL_H + 28.0;
pub const TAB_W: f32 = 26.0;
pub const TAB_H: f32 = 32.0;
pub const TAB_SPACING: f32 = 27.0;
pub const GRID_X: f32 = 9.0;
pub const GRID_Y: f32 = 18.0;
pub const SLOT: f32 = 18.0;
pub const SLOT_INNER: f32 = 16.0;
pub const GRID_ROWS: u8 = 5;
pub const GRID_COLS: u8 = 9;
pub const HOTBAR_Y: f32 = 112.0;
pub const SCROLLER_X: f32 = 175.0;
pub const SCROLLER_Y: f32 = 18.0;
pub const SCROLLER_W: f32 = 12.0;
pub const SCROLLER_H: f32 = 15.0;
pub const SCROLLER_TRACK_H: f32 = 112.0;
pub const SEARCH_X: f32 = 82.0;
pub const SEARCH_Y: f32 = 6.0;
pub const SEARCH_W: f32 = 80.0;
pub const SEARCH_H: f32 = 9.0;
pub const TRASH_X: f32 = 173.0;
pub const TRASH_Y: f32 = 112.0;
pub const ARMOR_X: f32 = 54.0;
pub const ARMOR_Y: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
}

pub fn tab_column_x(tab: &Tab) -> f32 {
    if tab.right {
        PANEL_W - TAB_SPACING * (7.0 - tab.col as f32) + 1.0
    } else {
        TAB_SPACING * tab.col as f32
    }
}

pub fn tab_panel_y(tab: &Tab) -> f32 {
    match tab.row {
        Row::Top => -28.0,
        Row::Bottom => PANEL_H - 4.0,
    }
}

/// 一个 MC GUI 像素对应的物理像素数，取自原版 `Window.calculateScale(0, false)`。
pub fn gui_scale(width: i32, height: i32) -> f32 {
    let mut scale = 1;
    while scale < width
        && scale < height
        && width / (scale + 1) >= 320
        && height / (scale + 1) >= 240
    {
        scale += 1;
    }
    scale as f32
}

/// 与原版一致：按 GUI 尺寸算出面板左上角，再换算成“面板+上下标签”的窗口位置。
pub fn placement(monitor_width: i32, monitor_height: i32) -> (f32, i32, i32, u32, u32) {
    let unit = gui_scale(monitor_width, monitor_height);
    let gui_width = (monitor_width as f32 / unit).ceil() as i32;
    let gui_height = (monitor_height as f32 / unit).ceil() as i32;
    let panel_left = (gui_width - PANEL_W as i32) / 2;
    let panel_top = (gui_height - PANEL_H as i32) / 2;
    let x = (panel_left as f32 * unit).round() as i32;
    let y = ((panel_top as f32 - PANEL_Y) * unit).round() as i32;
    (unit, x, y, (WINDOW_W * unit).round() as u32, (WINDOW_H * unit).round() as u32)
}

#[derive(Clone, Copy)]
pub struct Layout {
    unit: f32,
}

impl Layout {
    pub fn new(unit: f32) -> Self {
        Layout { unit: unit.max(1.0) }
    }

    pub fn unit(&self) -> f32 {
        self.unit
    }

    pub fn window_width(&self) -> u32 {
        (WINDOW_W * self.unit).round() as u32
    }

    pub fn window_height(&self) -> u32 {
        (WINDOW_H * self.unit).round() as u32
    }

    /// 面板坐标（GUI 像素）换算到窗口物理像素。
    pub fn panel_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(x * self.unit, (y + PANEL_Y) * self.unit, w * self.unit, h * self.unit)
    }

    pub fn panel(&self) -> Rect {
        self.panel_rect(0.0, 0.0, PANEL_W, PANEL_H)
    }

    pub fn tab(&self, tab: &Tab) -> Rect {
        self.panel_rect(tab_column_x(tab), tab_panel_y(tab), TAB_W, TAB_H)
    }

    pub fn slot(&self, row: u8, col: u8) -> Rect {
        let x = GRID_X + col as f32 * SLOT;
        let y = GRID_Y + row as f32 * SLOT;
        self.panel_rect(x, y, SLOT_INNER, SLOT_INNER)
    }

    pub fn grid_region(&self) -> Rect {
        self.panel_rect(GRID_X, GRID_Y, GRID_COLS as f32 * SLOT, GRID_ROWS as f32 * SLOT)
    }

    pub fn hotbar_slot(&self, index: u8) -> Rect {
        self.panel_rect(GRID_X + index as f32 * SLOT, HOTBAR_Y, SLOT_INNER, SLOT_INNER)
    }

    pub fn armor_slot(&self, index: u8) -> Rect {
        let col = index / 2;
        let row = index % 2;
        self.panel_rect(ARMOR_X + col as f32 * 54.0, ARMOR_Y + row as f32 * 27.0, SLOT_INNER, SLOT_INNER)
    }

    pub fn offhand_slot(&self) -> Rect {
        self.panel_rect(35.0, 20.0, SLOT_INNER, SLOT_INNER)
    }

    pub fn main_slot(&self, index: u8) -> Rect {
        let col = index % 9;
        let row = index / 9;
        self.panel_rect(GRID_X + col as f32 * SLOT, 54.0 + row as f32 * SLOT, SLOT_INNER, SLOT_INNER)
    }

    pub fn trash_slot(&self) -> Rect {
        self.panel_rect(TRASH_X, TRASH_Y, SLOT_INNER, SLOT_INNER)
    }

    pub fn scroller(&self) -> Rect {
        self.panel_rect(SCROLLER_X, SCROLLER_Y, SCROLLER_W, SCROLLER_H)
    }

    pub fn scroller_track(&self) -> Rect {
        self.panel_rect(SCROLLER_X, SCROLLER_Y, SCROLLER_W, SCROLLER_TRACK_H)
    }

    pub fn search_box(&self) -> Rect {
        self.panel_rect(SEARCH_X, SEARCH_Y, SEARCH_W, SEARCH_H)
    }

    pub fn player_preview(&self) -> Rect {
        self.panel_rect(73.0, 6.0, 32.0, 43.0)
    }

    /// 快捷栏/物品栏格子在窗口中的矩形（包含 18px 间距的整格）。
    pub fn slot_outer(&self, x: f32, y: f32) -> Rect {
        self.panel_rect(x - 1.0, y - 1.0, SLOT, SLOT)
    }
}

