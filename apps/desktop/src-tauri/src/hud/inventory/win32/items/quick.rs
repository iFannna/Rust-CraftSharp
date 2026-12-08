//! 快捷移动：按原版各菜单的 quickMoveStack 规则把物品移入容器槽位。

use super::*;
use crate::hud::item::Cooking;

const LAPIS: &str = "minecraft:lapis_lazuli";

/// 目标格的接收规则
#[derive(Clone, Copy)]
enum Pred {
    Any,
    Smelt(Cooking),
    Fuel,
    BrewFuel,
    Reagent,
    Potion,
    Beacon,
    Banner,
    Dye,
    Pattern,
    Map,
    MapMaterial,
    SmithTemplate,
    SmithBase,
    SmithAddition,
    Saddle,
    HorseArmor,
    NautilusArmor,
    Stonecutter,
}

fn allows(pred: Pred, content: &Content) -> bool {
    let Content::Item(stack) = content else {
        return matches!(pred, Pred::Any);
    };
    let id = crate::hud::item::item_ref(stack.def).0;
    match pred {
        Pred::Any => true,
        Pred::Smelt(kind) => crate::hud::item::can_smelt(stack.def, kind),
        Pred::Fuel => crate::hud::item::is_fuel(stack.def),
        Pred::BrewFuel => crate::hud::item::is_brewing_fuel(stack.def),
        Pred::Reagent => crate::hud::item::is_brewing_reagent(stack.def),
        Pred::Potion => crate::hud::item::is_potion_input(stack.def),
        Pred::Beacon => crate::hud::item::is_beacon_payment(stack.def),
        Pred::Banner => crate::hud::item::is_banner(stack.def),
        Pred::Dye => crate::hud::item::is_loom_dye(stack.def),
        Pred::Pattern => crate::hud::item::is_loom_pattern(stack.def),
        Pred::Map => id == "minecraft:filled_map",
        Pred::MapMaterial => matches!(
            id,
            "minecraft:paper" | "minecraft:map" | "minecraft:glass_pane"
        ),
        Pred::SmithTemplate => crate::hud::item::is_smithing_template(stack.def),
        Pred::SmithBase => crate::hud::item::is_smithing_base(stack.def),
        Pred::SmithAddition => crate::hud::item::is_smithing_addition(stack.def),
        Pred::Saddle => id == "minecraft:saddle",
        Pred::HorseArmor => id.ends_with("_horse_armor"),
        Pred::NautilusArmor => id.ends_with("_nautilus_armor"),
        Pred::Stonecutter => crate::hud::item::is_stonecutter_input(stack.def),
    }
}

/// 附魔台与容器的快捷移动入口
pub(in crate::hud::inventory::win32) fn shift(state: &mut State, from: Slot) -> bool {
    if state.creative.is_some() {
        return false;
    }
    let (Some(input), Some(lapis)) = (
        menu_slot(state, "enchanting_item"),
        menu_slot(state, "enchanting_lapis"),
    ) else {
        if !matches!(from, Slot::Hotbar(_) | Slot::Main(_)) {
            // 容器格与结果格按原版方向移回背包（快捷栏优先）
            if out_backward(state.style.file) || is_take_only(state, from) {
                if let Some(content) = state.items.menu.inventory.content(from).cloned() {
                    fill(state, from, &content, &backpack_backward());
                }
                return true;
            }
            return false;
        }
        return quick_fill(state, from);
    };
    if from == input || from == lapis {
        if let Some(content) = state.items.menu.inventory.content(from).cloned() {
            fill(state, from, &content, &backpack_backward());
        }
        return true;
    }
    let Some(content) = state.items.menu.inventory.content(from).cloned() else {
        return true;
    };
    match content.clone() {
        Content::Item(stack) if crate::hud::item::item_ref(stack.def).0 == LAPIS => {
            move_lapis(state, from, stack, lapis);
        }
        Content::Item(stack) => move_one(state, from, stack, input),
        Content::File(file) => move_file(state, from, file, input),
    }
    true
}

/// 容器界面把槽内物品移回背包时使用反向顺序的样式
fn out_backward(file: &str) -> bool {
    matches!(
        file,
        "generic_54.png"
            | "shulker_box.png"
            | "dispenser.png"
            | "hopper.png"
            | "crafter.png"
            | "brewing_stand.png"
            | "beacon.png"
            | "horse.png"
            | "nautilus.png"
    )
}

/// 未参与派生结果的结果格：取走时同样快捷栏优先
fn is_take_only(state: &State, slot: Slot) -> bool {
    let Some(id) = layout_id(state, slot) else {
        return false;
    };
    id.ends_with("_result") || (state.style.file == "cartography_table.png" && id == "map")
}

fn layout_id(state: &State, slot: Slot) -> Option<&str> {
    state.layout.slots.iter().enumerate().find_map(|(index, entry)| {
        (state.items.map.get(index).copied().flatten() == Some(slot))
            .then_some(entry.id.as_str())
    })
}

/// 背包物品的 Shift 快捷放入
pub(in crate::hud::inventory::win32) fn quick_fill(state: &mut State, from: Slot) -> bool {
    if state.creative.is_some() {
        return false;
    }
    if !matches!(from, Slot::Hotbar(_) | Slot::Main(_)) {
        return false;
    }
    let Some(content) = state.items.menu.inventory.content(from).cloned() else {
        return false;
    };
    match state.style.file {
        "anvil.png" => {
            if let Some(targets) = slots_of(state, &["anvil_input", "anvil_additional"]) {
                let targets: Vec<(Slot, Pred)> =
                    targets.into_iter().map(|slot| (slot, Pred::Any)).collect();
                fill(state, from, &content, &targets);
            }
            // 铁砧放不下时原版不做任何后备操作
            true
        }
        "grindstone.png" => {
            let Some(targets) = slots_of(state, &["target_item", "sacrificial_item"]) else {
                return true;
            };
            let full = targets
                .iter()
                .all(|slot| state.items.menu.inventory.content(*slot).is_some());
            // 两格都占用时原版在快捷栏与主背包之间对调
            if full {
                return false;
            }
            let targets: Vec<(Slot, Pred)> =
                targets.into_iter().map(|slot| (slot, Pred::Any)).collect();
            fill(state, from, &content, &targets);
            true
        }
        "crafting_table.png" => {
            let targets = craft_targets(state);
            if targets.is_empty() {
                return false;
            }
            // 合成格放不下时回退到快捷栏与主背包对调
            fill(state, from, &content, &targets)
        }
        "inventory.png" => false,
        "smithing.png" => {
            let targets = [
                ("smithing_template", Pred::SmithTemplate),
                ("armor", Pred::SmithBase),
                ("smithing_materials", Pred::SmithAddition),
            ];
            let targets: Vec<(Slot, Pred)> = targets
                .iter()
                .filter_map(|(id, pred)| menu_slot(state, id).map(|slot| (slot, *pred)))
                .collect();
            fill(state, from, &content, &targets);
            true
        }
        "furnace.png" => furnace(
            state,
            from,
            &content,
            Cooking::Smelting,
            "smelting_materials",
            "fuel",
        ),
        "blast_furnace.png" => furnace(
            state,
            from,
            &content,
            Cooking::Blasting,
            "blast_furnace_input",
            "blast_furnace_fuel",
        ),
        "smoker.png" => furnace(
            state,
            from,
            &content,
            Cooking::Smoking,
            "smoker_input",
            "smoker_fuel",
        ),
        "brewing_stand.png" => brewing(state, from, &content),
        "beacon.png" => beacon(state, from, &content),
        "cartography_table.png" => cartography(state, from, &content),
        "loom.png" => loom(state, from, &content),
        "stonecutter.png" => {
            if !allows(Pred::Stonecutter, &content) {
                return false;
            }
            if let Some(slot) = menu_slot(state, "stonecutter_input") {
                fill(state, from, &content, &[(slot, Pred::Stonecutter)]);
            }
            true
        }
        "horse.png" => mount(state, from, &content, Pred::HorseArmor, "horse_armor"),
        "nautilus.png" => {
            mount(state, from, &content, Pred::NautilusArmor, "nautilus_armor")
        }
        "generic_54.png" | "shulker_box.png" => container(state, from, &content, "box_", &[]),
        "dispenser.png" => container(state, from, &content, "dispenser_item_", &[]),
        "hopper.png" => container(state, from, &content, "hopper_item_", &[]),
        "crafter.png" => container(state, from, &content, "craft_", &["craft_result"]),
        _ => false,
    }
}

fn furnace(
    state: &mut State,
    from: Slot,
    content: &Content,
    kind: Cooking,
    input: &str,
    fuel: &str,
) -> bool {
    if allows(Pred::Smelt(kind), content) {
        if let Some(slot) = menu_slot(state, input) {
            fill(state, from, content, &[(slot, Pred::Smelt(kind))]);
        }
        return true;
    }
    if allows(Pred::Fuel, content) {
        if let Some(slot) = menu_slot(state, fuel) {
            fill(state, from, content, &[(slot, Pred::Fuel)]);
        }
        return true;
    }
    false
}

fn brewing(state: &mut State, from: Slot, content: &Content) -> bool {
    let potions: Vec<(Slot, Pred)> = ["potion_0", "potion_1", "potion_2"]
        .iter()
        .filter_map(|id| menu_slot(state, id).map(|slot| (slot, Pred::Potion)))
        .collect();
    let reagent = menu_slot(state, "materials");
    let fuel = menu_slot(state, "blaze_powder");
    if allows(Pred::BrewFuel, content) {
        let moved = fuel
            .map(|slot| fill(state, from, content, &[(slot, Pred::BrewFuel)]))
            .unwrap_or(false);
        if !moved && allows(Pred::Reagent, content) {
            if let Some(slot) = reagent {
                fill(state, from, content, &[(slot, Pred::Reagent)]);
            }
        }
        return true;
    }
    if allows(Pred::Reagent, content) {
        if let Some(slot) = reagent {
            fill(state, from, content, &[(slot, Pred::Reagent)]);
        }
        return true;
    }
    if allows(Pred::Potion, content) {
        fill(state, from, content, &potions);
        return true;
    }
    false
}

fn beacon(state: &mut State, from: Slot, content: &Content) -> bool {
    let Some(slot) = menu_slot(state, "beacon_payment") else {
        return false;
    };
    if content.count() == 1
        && state.items.menu.inventory.content(slot).is_none()
        && allows(Pred::Beacon, content)
    {
        fill(state, from, content, &[(slot, Pred::Beacon)]);
        return true;
    }
    false
}

fn cartography(state: &mut State, from: Slot, content: &Content) -> bool {
    if allows(Pred::Map, content) {
        if let Some(slot) = menu_slot(state, "paper") {
            fill(state, from, content, &[(slot, Pred::Map)]);
        }
        return true;
    }
    if allows(Pred::MapMaterial, content) {
        if let Some(slot) = menu_slot(state, "compass") {
            fill(state, from, content, &[(slot, Pred::MapMaterial)]);
        }
        return true;
    }
    false
}

fn loom(state: &mut State, from: Slot, content: &Content) -> bool {
    let targets = [
        ("loom_banner", Pred::Banner),
        ("loom_dye", Pred::Dye),
        ("loom_pattern", Pred::Pattern),
    ];
    for (id, pred) in targets {
        if !allows(pred, content) {
            continue;
        }
        if let Some(slot) = menu_slot(state, id) {
            fill(state, from, content, &[(slot, pred)]);
        }
        return true;
    }
    false
}

fn mount(state: &mut State, from: Slot, content: &Content, armor: Pred, armor_id: &str) -> bool {
    if allows(armor, content) {
        if let Some(slot) = menu_slot(state, armor_id) {
            if state.items.menu.inventory.content(slot).is_none() {
                fill(state, from, content, &[(slot, armor)]);
                return true;
            }
        }
    }
    if allows(Pred::Saddle, content) {
        if let Some(slot) = menu_slot(state, "saddle") {
            if state.items.menu.inventory.content(slot).is_none() {
                fill(state, from, content, &[(slot, Pred::Saddle)]);
                return true;
            }
        }
    }
    false
}

fn container(
    state: &mut State,
    from: Slot,
    content: &Content,
    prefix: &str,
    skip: &[&str],
) -> bool {
    let targets: Vec<(Slot, Pred)> = state
        .layout
        .slots
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.id.starts_with(prefix) && !skip.contains(&entry.id.as_str()))
        .filter_map(|(index, _)| {
            state
                .items
                .map
                .get(index)
                .copied()
                .flatten()
                .map(|slot| (slot, Pred::Any))
        })
        .collect();
    if targets.is_empty() {
        return false;
    }
    fill(state, from, content, &targets);
    true
}

/// 原版 moveItemStackTo：先补满同类栈，再放入第一个空且允许的格子
fn fill(state: &mut State, from: Slot, content: &Content, targets: &[(Slot, Pred)]) -> bool {
    match content {
        Content::Item(stack) => {
            let mut stack = stack.clone();
            let original = stack.count;
            let max_stack = ItemStack::max_stack(stack.def);
            for (target, _) in targets {
                let Some(existing) = state.items.menu.inventory.stack(*target) else {
                    continue;
                };
                if !existing.same(&stack) {
                    continue;
                }
                let max = state.items.menu.slot_max(*target, stack.def).min(max_stack);
                let space = max.saturating_sub(existing.count);
                if space == 0 {
                    continue;
                }
                let moved = space.min(stack.count);
                state.items.menu.inventory.set(
                    *target,
                    Some(ItemStack {
                        count: existing.count + moved,
                        ..existing
                    }),
                );
                stack.count -= moved;
                if stack.count == 0 {
                    break;
                }
            }
            if stack.count > 0 {
                for (target, pred) in targets {
                    if state.items.menu.inventory.content(*target).is_some() {
                        continue;
                    }
                    if !state.items.menu.accepts(*target, content) || !allows(*pred, content) {
                        continue;
                    }
                    let max = state.items.menu.slot_max(*target, stack.def).min(max_stack);
                    let moved = max.min(stack.count);
                    if moved == 0 {
                        continue;
                    }
                    state.items.menu.inventory.set(
                        *target,
                        Some(ItemStack {
                            count: moved,
                            ..stack.clone()
                        }),
                    );
                    stack.count -= moved;
                    break;
                }
            }
            if stack.count == original {
                return false;
            }
            state
                .items
                .menu
                .inventory
                .set(from, (stack.count > 0).then_some(stack));
            true
        }
        Content::File(file) => {
            for (target, pred) in targets {
                if state.items.menu.inventory.content(*target).is_some() {
                    continue;
                }
                if !state.items.menu.accepts(*target, content) || !allows(*pred, content) {
                    continue;
                }
                state
                    .items
                    .menu
                    .inventory
                    .set_content(*target, Some(Content::File(file.clone())));
                state.items.menu.inventory.set_content(from, None);
                return true;
            }
            false
        }
    }
}

fn slots_of(state: &State, ids: &[&str]) -> Option<Vec<Slot>> {
    ids.iter().map(|id| menu_slot(state, id)).collect()
}

fn craft_targets(state: &State) -> Vec<(Slot, Pred)> {
    state
        .layout
        .slots
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.id.starts_with("craft_") && entry.id != "craft_result")
        .filter_map(|(index, _)| state.items.map.get(index).copied().flatten())
        .map(|slot| (slot, Pred::Any))
        .collect()
}

/// 原版反向移动：快捷栏末尾到开头，再主背包末尾到开头
fn backpack_backward() -> Vec<(Slot, Pred)> {
    let mut order: Vec<(Slot, Pred)> = (0..9)
        .rev()
        .map(|index| (Slot::Hotbar(index), Pred::Any))
        .collect();
    order.extend((0..27).rev().map(|index| (Slot::Main(index), Pred::Any)));
    order
}

fn menu_slot(state: &State, id: &str) -> Option<Slot> {
    let index = layout::slot_index(&state.layout, id)?;
    state.items.map.get(index).copied().flatten()
}

fn move_lapis(state: &mut State, from: Slot, mut stack: ItemStack, target: Slot) {
    let inventory = &mut state.items.menu.inventory;
    match inventory.content(target).cloned() {
        None => {
            let max = ItemStack::max_stack(stack.def);
            let moved = max.min(stack.count);
            if moved > 0 {
                inventory.set(
                    target,
                    Some(ItemStack {
                        count: moved,
                        ..stack.clone()
                    }),
                );
                stack.count -= moved;
            }
        }
        Some(Content::Item(existing)) if existing.same(&stack) => {
            let max = ItemStack::max_stack(stack.def);
            let space = max.saturating_sub(existing.count);
            let moved = space.min(stack.count);
            if moved > 0 {
                inventory.set(
                    target,
                    Some(ItemStack {
                        count: existing.count + moved,
                        ..existing
                    }),
                );
                stack.count -= moved;
            }
        }
        _ => {}
    }
    if stack.count == 0 {
        inventory.set(from, None);
    } else {
        inventory.set(from, Some(stack));
    }
}

fn move_one(state: &mut State, from: Slot, stack: ItemStack, target: Slot) {
    let inventory = &mut state.items.menu.inventory;
    if inventory.content(target).is_some() {
        return;
    }
    let count = stack.count;
    inventory.set(
        target,
        Some(ItemStack {
            count: 1,
            ..stack.clone()
        }),
    );
    if count <= 1 {
        inventory.set(from, None);
    } else {
        inventory.set(
            from,
            Some(ItemStack {
                count: count - 1,
                ..stack
            }),
        );
    }
}

fn move_file(state: &mut State, from: Slot, file: crate::hud::item::menu::FileRef, target: Slot) {
    let inventory = &mut state.items.menu.inventory;
    if inventory.content(target).is_some() {
        return;
    }
    inventory.set_content(target, Some(Content::File(file)));
    inventory.set_content(from, None);
}
