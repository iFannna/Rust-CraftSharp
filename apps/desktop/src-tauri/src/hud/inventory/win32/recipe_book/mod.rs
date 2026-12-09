//! 原版合成书：按钮、面板、页签、搜索、筛选、分页、幽灵配方与材料放置

mod data;
mod draw;
mod input;
mod place;

pub(super) use input::{
    on_char, on_ime, on_key, on_left_down, on_left_up, on_move, on_preedit, on_right_down, slot,
};
pub(super) use place::place;

use crate::hud::item::recipe;
use crate::hud::win32 as w;
use data::Collection;

use super::{items, State};

pub(super) use data::TABS;
pub(super) use draw::View;

/// 面板贴图的有效区域
pub(super) const PANEL_WIDTH: f32 = 147.0;
pub(super) const PANEL_HEIGHT: f32 = 166.0;
/// 容器在展开窗口里的横向原点，窗口向左扩出 180
pub(super) const OFFSET: f32 = 180.0;
/// 打开时容器在桌面上右移 77
pub(super) const SHIFT: f32 = 77.0;
pub(super) const PANEL_LEFT: f32 = OFFSET - 148.0;
/// 未选中页签的横坐标，选中时再左移 2
pub(super) const TAB_LEFT: f32 = OFFSET - 178.0;
/// 每次翻页展示的配方组数
pub(super) const PER_PAGE: usize = 20;
/// 结果图标与幽灵材料的轮换周期（50ms tick）
pub(super) const CYCLE_TICKS: u64 = 30;

pub(super) const TIMER_BOOK_UI: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hover {
    None,
    Search,
    Filter,
    Tab(usize),
    Page(bool),
    Recipe(usize),
}

pub(super) struct OverlayButton {
    pub recipe: usize,
    pub craftable: bool,
}

pub(super) struct Overlay {
    pub buttons: Vec<OverlayButton>,
    pub x: f32,
    pub y: f32,
    pub columns: usize,
    pub hover: Option<usize>,
}

pub(super) struct Ghost {
    pub index: usize,
    pub items: Vec<u16>,
    pub result: bool,
    pub count: u16,
}

pub(super) struct Book {
    pub open: bool,
    /// 关闭状态下容器的窗口左上角，展开时作为桌面锚点
    pub anchor: Option<(i32, i32)>,
    pub search: crate::hud::creative::screen::SearchBox,
    pub focused: bool,
    pub focus_at: u64,
    pub tab: usize,
    pub filter: bool,
    pub page: usize,
    pub hover: Hover,
    pub overlay: Option<Overlay>,
    pub ghost: Vec<Ghost>,
    pub last_recipe: Option<usize>,
    pub search_drag: bool,
    pub tooltip: bool,
    /// 小绿书按钮悬浮态
    pub button_hover: bool,
    /// 面板轮换时钟，按 50ms tick 累计
    pub ticks: u64,
    pub timer: bool,
    selected: Vec<bool>,
    craftable: Vec<bool>,
    visible: Vec<usize>,
    collections: &'static [Collection],
}

impl Book {
    pub fn new() -> Book {
        Book {
            open: false,
            anchor: None,
            search: Default::default(),
            focused: false,
            focus_at: 0,
            tab: 0,
            filter: false,
            page: 0,
            hover: Hover::None,
            overlay: None,
            ghost: Vec::new(),
            last_recipe: None,
            search_drag: false,
            tooltip: false,
            button_hover: false,
            ticks: 0,
            timer: false,
            selected: Vec::new(),
            craftable: Vec::new(),
            visible: Vec::new(),
            collections: data::collections(),
        }
    }

    pub fn index(&self) -> usize {
        (self.ticks / CYCLE_TICKS) as usize
    }

    pub fn visible(&self) -> &[usize] {
        &self.visible
    }

    pub fn craftable(&self, recipe: usize) -> bool {
        self.craftable.get(recipe).copied().unwrap_or(false)
    }

    pub fn selected(&self, recipe: usize) -> bool {
        self.selected.get(recipe).copied().unwrap_or(false)
    }

    /// 页面上按格子顺序展示的配方组
    pub fn page(&self) -> impl Iterator<Item = usize> + '_ {
        let start = self.page * PER_PAGE;
        self.visible.iter().skip(start).take(PER_PAGE).copied()
    }

    pub fn pages(&self) -> usize {
        self.visible.len().div_ceil(PER_PAGE)
    }

    /// 组内参与展示的配方：当前网格放得下，筛选时还要求可合成
    pub fn entries(&self, collection: usize) -> Vec<usize> {
        self.collections[collection]
            .entries
            .iter()
            .copied()
            .filter(|recipe| self.selected(*recipe) && (!self.filter || self.craftable(*recipe)))
            .collect()
    }

    pub fn has_craftable(&self, collection: usize) -> bool {
        self.collections[collection]
            .entries
            .iter()
            .any(|recipe| self.craftable(*recipe))
    }

    /// 页签是否还有放得下的配方，搜索页始终可见
    pub fn tab_visible(&self, tab: usize) -> bool {
        let category = TABS[tab].category;
        if category.is_none() {
            return true;
        }
        self.collections
            .iter()
            .filter(|collection| Some(collection.category) == category)
            .any(|collection| {
                collection
                    .entries
                    .iter()
                    .any(|recipe| self.selected(*recipe))
            })
    }

    fn reset_view(&mut self) {
        self.search.clear();
        self.focused = false;
        self.tab = 0;
        self.page = 0;
        self.hover = Hover::None;
        self.overlay = None;
        self.ghost.clear();
        self.last_recipe = None;
        self.search_drag = false;
        self.tooltip = false;
        self.ticks = 0;
    }
}

impl Default for Book {
    fn default() -> Self {
        Book::new()
    }
}

/// 样式是否带合成书按钮
pub(super) fn supports(file: &str) -> bool {
    matches!(file, "inventory.png" | "crafting_table.png")
}

pub(super) fn enabled(state: &State) -> bool {
    supports(state.style.file) && state.config.recipe_book_enabled(state.style.file)
}

/// 按钮在容器图像里的坐标，工作台与生存物品栏位置不同
pub(super) fn button_at(file: &str) -> Option<(f32, f32)> {
    match file {
        "crafting_table.png" => Some((5.0, 34.0)),
        "inventory.png" => Some((104.0, 61.0)),
        _ => None,
    }
}

/// 按钮在客户区里的 GUI 坐标
pub(super) fn button_rect(state: &State) -> Option<(f32, f32, f32, f32)> {
    if !enabled(state) {
        return None;
    }
    let (x, y) = button_at(state.style.file)?;
    Some((state.layout.origin / state.unit + x, y, 20.0, 18.0))
}

/// 当前样式下能打开的合成书
pub(super) fn available(state: &State) -> bool {
    state.creative.is_none() && enabled(state)
}

pub(super) fn toggle(state: &mut State) {
    if state.recipe_book.open {
        close(state);
    } else {
        open(state);
    }
}

pub(super) fn open(state: &mut State) {
    if state.recipe_book.open || !available(state) {
        return;
    }
    let Some((x, y, _, _)) = state.rect else {
        return;
    };
    crate::hud::tooltip::hide();
    state.recipe_book.tooltip = false;
    state.recipe_book.open = true;
    state.recipe_book.anchor = Some((x, y));
    state.recipe_book.reset_view();
    refresh(state);
    super::lifecycle::rebuild_layout(state, false);
    super::surface::render(state);
    sync_timer(state);
}

pub(super) fn close(state: &mut State) {
    if !state.recipe_book.open {
        return;
    }
    crate::hud::tooltip::hide();
    state.recipe_book.tooltip = false;
    state.recipe_book.open = false;
    state.recipe_book.focused = false;
    state.recipe_book.search.preedit.clear();
    state.recipe_book.overlay = None;
    state.recipe_book.ghost.clear();
    state.recipe_book.hover = Hover::None;
    super::lifecycle::rebuild_layout(state, false);
    super::surface::render(state);
    super::tips::refresh_tooltip(state);
    sync_timer(state);
}

/// 样式或开关变化后收起不再可用的合成书，几何由布局重建处理
pub(super) fn enforce(state: &mut State) {
    if state.recipe_book.open && !available(state) {
        crate::hud::tooltip::hide();
        state.recipe_book.tooltip = false;
        state.recipe_book.open = false;
        state.recipe_book.focused = false;
        state.recipe_book.overlay = None;
        state.recipe_book.ghost.clear();
    }
}

/// 按容器锚点摆放展开或收起的窗口；由布局重建末尾调用
pub(super) fn position(state: &mut State) {
    if state.recipe_book.open {
        let Some((ax, ay)) = state.recipe_book.anchor else {
            return;
        };
        let unit = state.unit;
        let width = state.layout.width.ceil().max(1.0) as u32;
        let height = state.layout.height.ceil().max(1.0) as u32;
        let x = ax - ((OFFSET - SHIFT) * unit).round() as i32;
        let work = w::work_area(state.hwnd);
        let (x, y) = super::lifecycle::clamp_to_work(x, ay, width, height, work);
        // SAFETY: 只调整自身窗口矩形，不激活
        unsafe {
            w::SetWindowPos(
                state.hwnd,
                w::HWND_TOPMOST,
                x,
                y,
                width as i32,
                height as i32,
                w::SWP_NOACTIVATE,
            );
        }
        state.rect = Some((x, y, width, height));
        state.recipe_book.anchor = Some((x + ((OFFSET - SHIFT) * unit).round() as i32, y));
    } else if let Some((ax, ay)) = state.recipe_book.anchor.take() {
        let width = state.layout.width.ceil().max(1.0) as u32;
        let height = state.layout.height.ceil().max(1.0) as u32;
        let work = w::work_area(state.hwnd);
        let (x, y) = super::lifecycle::clamp_to_work(ax, ay, width, height, work);
        // SAFETY: 只调整自身窗口矩形，不激活
        unsafe {
            w::SetWindowPos(
                state.hwnd,
                w::HWND_TOPMOST,
                x,
                y,
                width as i32,
                height as i32,
                w::SWP_NOACTIVATE,
            );
        }
        state.rect = Some((x, y, width, height));
    }
}

/// 关闭状态下的容器窗口位置，位置持久化与拖拽共用
pub(super) fn closed_anchor(state: &State) -> Option<(i32, i32)> {
    if state.recipe_book.open {
        state.recipe_book.anchor
    } else {
        state.rect.map(|(x, y, _, _)| (x, y))
    }
}

/// 打开时窗口拖动结束，把窗口坐标换算回容器锚点
pub(super) fn after_move(state: &mut State) {
    if state.recipe_book.open {
        let unit = state.unit;
        if let Some((x, y, _, _)) = state.rect {
            let shift = ((OFFSET - SHIFT) * unit).round() as i32;
            state.recipe_book.anchor = Some((x + shift, y));
        }
    }
}

pub(super) fn panel_contains(state: &State, x: f32, y: f32) -> bool {
    if !state.recipe_book.open {
        return false;
    }
    let unit = state.unit;
    let left = (TAB_LEFT - 2.0).max(0.0) * unit;
    let right = (PANEL_LEFT + PANEL_WIDTH) * unit;
    x >= left && x < right && y >= 0.0 && y < PANEL_HEIGHT * unit
}

/// 配方是否能在当前网格里摆放
fn fits(recipe: &recipe::Recipe, width: usize, height: usize) -> bool {
    match recipe.shape() {
        Some(recipe::Shape::Shaped {
            width: w,
            height: h,
            ..
        }) => width >= w && height >= h,
        Some(recipe::Shape::Shapeless(items)) => width * height >= items.len(),
        None => false,
    }
}

/// 背包与合成格变化后重算哪些配方可合成、哪些页面可见
pub(super) fn refresh(state: &mut State) {
    if state.creative.is_some() || !state.recipe_book.open {
        return;
    }
    let data = recipe::get();
    let recipes = data.recipes();
    let grid = super::recipe::crafting::grid_dims(state);
    let available = place::available(state);
    {
        let book = &mut state.recipe_book;
        if book.selected.len() != recipes.len() {
            book.selected.resize(recipes.len(), false);
            book.craftable.resize(recipes.len(), false);
        }
        let Some(grid) = grid else {
            book.visible.clear();
            return;
        };
        for (index, recipe) in recipes.iter().enumerate() {
            let selected = fits(recipe, grid.0, grid.1);
            book.selected[index] = selected;
            book.craftable[index] = selected && place::can_craft(recipe, &available);
        }
    }
    recompute_visible(state);
}

fn recompute_visible(state: &mut State) {
    let query = state.recipe_book.search.text().to_lowercase();
    let category = TABS[state.recipe_book.tab].category;
    let filter = state.recipe_book.filter;
    let data = data::get();
    let mut visible = Vec::new();
    for (index, collection) in state.recipe_book.collections.iter().enumerate() {
        if let Some(category) = category {
            if collection.category != category {
                continue;
            }
        }
        let entries: Vec<usize> = collection
            .entries
            .iter()
            .copied()
            .filter(|recipe| {
                state.recipe_book.selected(*recipe)
                    && (!filter || state.recipe_book.craftable(*recipe))
            })
            .collect();
        if entries.is_empty() {
            continue;
        }
        if !query.is_empty() && !data.matches(collection, &query, state.lang) {
            continue;
        }
        visible.push(index);
    }
    state.recipe_book.visible = visible;
    let pages = state.recipe_book.pages();
    if pages == 0 || state.recipe_book.page >= pages {
        state.recipe_book.page = 0;
    }
}

/// 输入变化后重建可见集合
pub(super) fn search_changed(state: &mut State) {
    recompute_visible(state);
}

pub(super) fn filter_changed(state: &mut State) {
    state.recipe_book.filter = !state.recipe_book.filter;
    recompute_visible(state);
}

pub(super) fn tab_changed(state: &mut State, tab: usize) {
    state.recipe_book.tab = tab;
    state.recipe_book.page = 0;
    recompute_visible(state);
}

pub(super) fn sync_timer(state: &mut State) {
    let wanted = state.visible && state.recipe_book.open && state.creative.is_none();
    if wanted != state.recipe_book.timer {
        state.recipe_book.timer = wanted;
        // SAFETY: 只设置/停止自身窗口定时器
        unsafe {
            if wanted {
                w::SetTimer(state.hwnd, TIMER_BOOK_UI, 50, 0);
            } else {
                w::KillTimer(state.hwnd, TIMER_BOOK_UI);
            }
        }
    }
}

pub(super) fn on_tick(state: &mut State) {
    if !state.visible || !state.recipe_book.open || state.creative.is_some() {
        return;
    }
    // 按住 Ctrl 时原版冻结轮换时钟
    if w::key_down(0x11) {
        return;
    }
    let before = state.recipe_book.index();
    state.recipe_book.ticks += 1;
    if state.recipe_book.index() != before {
        super::surface::render_panel(state);
    }
}

pub(super) fn search_focused(state: &State) -> bool {
    state.recipe_book.open && state.creative.is_none() && state.recipe_book.focused
}

/// 悬停的幽灵材料，供提示框使用
pub(super) fn ghost_item(state: &State, index: usize) -> Option<crate::slots::SlotItem> {
    let ghost = state
        .recipe_book
        .ghost
        .iter()
        .find(|ghost| ghost.index == index)?;
    if ghost.items.is_empty() {
        return None;
    }
    let def = ghost.items[state.recipe_book.index() % ghost.items.len()];
    let (item, variant) = crate::hud::item::item_ref(def);
    Some(crate::slots::SlotItem::Item {
        item: item.to_string(),
        count: 1,
        variant,
        enchantments: Vec::new(),
        damage: 0,
        name: None,
        repair_cost: 0,
        components: None,
    })
}

/// 合成书轮换时钟只重绘整窗，内容变化集中且频率低
pub(super) fn paint(state: &State, frame: &mut crate::hud::sprite::Frame) {
    if state.recipe_book.open && state.creative.is_none() {
        let view = view(state);
        draw::draw(frame, state.unit, &view);
    }
    if enabled(state) {
        if let Some((x, y)) = button_at(state.style.file) {
            draw::draw_button(frame, &state.layout, x, y, state.recipe_book.button_hover);
        }
    }
}

/// 页签的可见顺序与纵坐标
pub(super) fn tab_rows(state: &State) -> Vec<(usize, f32)> {
    let mut rows = Vec::new();
    let mut row = 0usize;
    for tab in 0..TABS.len() {
        if tab != 0 && !state.recipe_book.tab_visible(tab) {
            continue;
        }
        rows.push((tab, 3.0 + 27.0 * row as f32));
        row += 1;
    }
    rows
}

fn tab_icons(tab: usize) -> [Option<u16>; 2] {
    let data = recipe::get();
    [
        TABS[tab].icons[0].and_then(|id| data.default_stack(id)),
        TABS[tab].icons[1].and_then(|id| data.default_stack(id)),
    ]
}

pub(super) fn view(state: &State) -> View {
    let book = &state.recipe_book;
    let recipes = recipe::get().recipes();
    let tabs = tab_rows(state)
        .into_iter()
        .map(|(tab, y)| draw::TabView {
            x: TAB_LEFT,
            y,
            icons: tab_icons(tab),
            selected: book.tab == tab,
        })
        .collect();
    let buttons = book
        .page()
        .enumerate()
        .filter_map(|(slot, collection)| {
            let entries = book.entries(collection);
            if entries.is_empty() {
                return None;
            }
            let current = entries[book.index() % entries.len()];
            let same = entries
                .iter()
                .all(|entry| recipes[*entry].result == recipes[current].result);
            Some(draw::ButtonView {
                x: PANEL_LEFT + 11.0 + 25.0 * (slot % 5) as f32,
                y: 31.0 + 25.0 * (slot / 5) as f32,
                def: recipes[current].result,
                craftable: book.has_craftable(collection),
                multiple: entries.len() > 1,
                same,
            })
        })
        .collect();
    let pages = book.pages();
    let page = (pages > 1).then_some((book.page + 1, pages));
    let back = (book.page > 0).then_some(draw::NavView {
        x: PANEL_LEFT + 38.0,
        hovered: book.hover == Hover::Page(false),
    });
    let forward = (book.page + 1 < pages).then_some(draw::NavView {
        x: PANEL_LEFT + 93.0,
        hovered: book.hover == Hover::Page(true),
    });
    let overlay = book.overlay.as_ref().map(|overlay| {
        let data = recipe::get();
        let buttons = overlay
            .buttons
            .iter()
            .enumerate()
            .map(|(slot, button)| {
                let mut slots = Vec::new();
                if let Some(recipe) = recipes.get(button.recipe) {
                    for (position, ingredient) in
                        place::placements(recipe, 3, 3).into_iter().enumerate()
                    {
                        let Some(ingredient) = ingredient else {
                            continue;
                        };
                        let defs: Vec<u16> = data
                            .ingredient_items(ingredient)
                            .iter()
                            .filter_map(|item| data.stack_of_item(*item))
                            .collect();
                        slots.push((
                            (position % 3) as f32 * 7.0,
                            (position / 3) as f32 * 7.0,
                            defs,
                        ));
                    }
                }
                draw::OverlayButtonView {
                    x: overlay.x + 4.0 + 25.0 * (slot % overlay.columns) as f32,
                    y: overlay.y + 5.0 + 25.0 * (slot / overlay.columns) as f32,
                    craftable: button.craftable,
                    hovered: overlay.hover == Some(slot),
                    slots,
                }
            })
            .collect();
        draw::OverlayView {
            x: overlay.x,
            y: overlay.y,
            columns: overlay.columns,
            rows: overlay.buttons.len().div_ceil(overlay.columns.max(1)),
            buttons,
        }
    });
    let blink = w::ticks().saturating_sub(book.focus_at) / 300 % 2 == 0;
    View {
        lang: state.lang,
        tabs,
        search: draw::SearchView {
            chars: book.search.chars.clone(),
            cursor: book.search.cursor,
            selection: book.search.selection(),
            preedit: book.search.preedit.clone(),
            focused: book.focused,
            blink,
        },
        filter: book.filter,
        filter_hover: book.hover == Hover::Filter,
        buttons,
        back,
        forward,
        page,
        overlay,
        index: book.index(),
    }
}

/// 幽灵配方的格子与当前轮换到的物品
pub(super) fn ghosts(state: &State) -> Vec<crate::hud::inventory::draw::GhostView> {
    let index = state.recipe_book.index();
    state
        .recipe_book
        .ghost
        .iter()
        .filter_map(|ghost| {
            let def = *ghost.items.get(index % ghost.items.len().max(1))?;
            Some(crate::hud::inventory::draw::GhostView {
                index: ghost.index,
                def,
                result: ghost.result,
                count: ghost.count,
            })
        })
        .collect()
}

pub(super) fn set_ghost(state: &mut State, recipe_index: usize) {
    state.recipe_book.ghost.clear();
    let data = recipe::get();
    let Some(recipe) = data.recipes().get(recipe_index) else {
        return;
    };
    let Some((ids, width)) = super::recipe::crafting::grid_slots(state) else {
        return;
    };
    let height = ids.len() / width.max(1);
    let cells = place::placements(recipe, width, height);
    for (position, ingredient) in cells.into_iter().enumerate() {
        let Some(ingredient) = ingredient else {
            continue;
        };
        let defs: Vec<u16> = data
            .ingredient_items(ingredient)
            .iter()
            .filter_map(|item| data.stack_of_item(*item))
            .collect();
        if defs.is_empty() {
            continue;
        }
        let Some(index) = items::layout_index(state, &ids[position]) else {
            continue;
        };
        state.recipe_book.ghost.push(Ghost {
            index,
            items: defs,
            result: false,
            count: 0,
        });
    }
    if let Some(index) = items::layout_index(state, "craft_result") {
        state.recipe_book.ghost.push(Ghost {
            index,
            items: vec![recipe.result],
            result: true,
            count: recipe.count,
        });
    }
}

/// 点击合成格或结果格时，原版会清掉幽灵配方
pub(super) fn slot_clicked(state: &mut State, index: usize) {
    if !state.recipe_book.open || state.recipe_book.ghost.is_empty() {
        return;
    }
    let Some(slot) = state.layout.slots.get(index) else {
        return;
    };
    if slot.id.starts_with("craft_") || slot.id == "craft_result" {
        state.recipe_book.ghost.clear();
        super::surface::render(state);
    }
}
