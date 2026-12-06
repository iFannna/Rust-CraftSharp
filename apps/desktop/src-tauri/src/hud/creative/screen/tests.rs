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
    let index = data::get()
        .tabs
        .iter()
        .position(|tab| tab.kind == Kind::Inventory)
        .unwrap();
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
    assert!(
        screen.animation().swing.is_some(),
        "界面外丢弃应触发主手挥臂"
    );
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
    assert_eq!(
        screen.animation().swing,
        Some(288.0f32 / 300.0),
        "重复丢弃不应打断当前挥臂"
    );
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
    assert!(
        screen.menu.inventory.armor[0].is_none(),
        "装备槽 Shift 点击应移入物品栏"
    );
    assert!(
        screen.menu.inventory.slots().any(|slot| screen
            .menu
            .inventory
            .stack(slot)
            .map(|stack| stack.def)
            == Some(helmet)),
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
    assert_eq!(
        screen.menu.inventory.main[0].map(|stack| stack.count),
        Some(16)
    );
    assert_eq!(
        screen.menu.inventory.hotbar[8].map(|stack| stack.count),
        Some(64)
    );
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
    assert!(
        screen.menu.inventory.hotbar[0].is_none(),
        "手持物品时数字键不应交换"
    );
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
    assert_eq!(
        screen.menu.carried,
        stack(planks, ItemStack::max_stack(planks))
    );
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
    assert_eq!(
        screen.drag_preview(Slot::Main(0)),
        Some((
            ItemStack {
                def: planks,
                count: 3
            },
            false
        ))
    );
    assert_eq!(
        screen.drag_preview(Slot::Main(1)),
        Some((
            ItemStack {
                def: planks,
                count: 3
            },
            false
        ))
    );
    assert_eq!(
        screen.carried_count(),
        None,
        "剩余数量为 0 时原版不绘制手持物"
    );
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
    assert!(
        screen.drag_hides_slot(Slot::Main(0)),
        "单槽拖拽时该槽位不画原物品"
    );
    assert_eq!(screen.carried_count(), Some(9));
    assert_eq!(
        screen.drag_preview(Slot::Main(0)),
        None,
        "单槽拖拽不显示预览"
    );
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
    let search = data::get()
        .tabs
        .iter()
        .position(|tab| tab.kind == Kind::Search)
        .unwrap();
    screen.select_tab(search, true);
    screen.debug_set_search("剑");
    let cell = center(layout.slot(0, 0));
    hover(&mut screen, &layout, cell);
    let planks = def("minecraft:oak_planks");
    screen.menu.inventory.hotbar[0] = stack(planks, 4);
    key(&mut screen, &layout, 0x51, false, HotbarModifier::None);
    assert_eq!(
        screen.menu.inventory.hotbar[0],
        stack(planks, 4),
        "搜索页 Q 不应丢弃物品"
    );
    key(&mut screen, &layout, 0x31, false, HotbarModifier::None);
    assert_eq!(
        screen.menu.inventory.hotbar[0].map(|stack| stack.count),
        Some(ItemStack::max_stack(
            screen.menu.inventory.hotbar[0].unwrap().def
        )),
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
        advanced.iter().any(|line| line
            .first()
            .map(|run| run.text.starts_with("minecraft:"))
            .unwrap_or(false)),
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
    let hotbar_tab = data::get()
        .tabs
        .iter()
        .position(|tab| tab.kind == Kind::Hotbar)
        .unwrap();
    screen.select_tab(hotbar_tab, true);
    assert_eq!(
        screen.items[0],
        stack(planks, 12),
        "快捷栏页应显示已保存的快捷栏"
    );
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
    assert!(
        screen.menu.inventory.hotbar[0].is_none(),
        "创造页快捷栏 Shift 点击应清空"
    );
}

#[test]
fn hotbar_placeholder_is_locked() {
    let (mut screen, layout) = open();
    let hotbar_tab = data::get()
        .tabs
        .iter()
        .position(|tab| tab.kind == Kind::Hotbar)
        .unwrap();
    screen.select_tab(hotbar_tab, true);
    let locked = screen.items[0].expect("空行应有锁定占位");
    assert!(screen.locked(locked.def));
    click(&mut screen, &layout, creative_cell(0, 0), 0, false);
    assert!(screen.menu.carried.is_none(), "锁定占位不可拾取");
}

#[test]
fn dropping_item_on_file_slot_swaps_file_to_source() {
    let (mut screen, _) = open_inventory();
    let source = Slot::Main(0);
    screen.menu.inventory.main[0] = Some(ItemStack::one(0));
    screen.pickup_tracked(source, false);
    assert_eq!(screen.carried_from, Some(source));

    let file = Slot::Hotbar(1);
    screen.menu.set_blocked(file, true);
    screen.pickup_tracked(file, false);

    assert_eq!(screen.menu.inventory.hotbar[1], Some(ItemStack::one(0)));
    assert!(screen.menu.carried.is_none());
    assert!(!screen.menu.is_blocked(file));
    assert!(screen.menu.is_blocked(source));
    assert_eq!(screen.pending_file_swap, Some((file, source)));
}
