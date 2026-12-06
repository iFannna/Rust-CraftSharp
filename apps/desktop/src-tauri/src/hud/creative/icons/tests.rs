use super::clock::clock_frame_at;
use super::model::range_value;
use super::*;

fn def(item: &str) -> u16 {
    crate::assets::init_dev_for_tests();
    let data = data::get();
    let item = data.items.iter().position(|id| id == item).expect("item");
    data.stacks
        .iter()
        .position(|stack| stack.item as usize == item)
        .expect("stack") as u16
}

#[test]
fn clock_frames_follow_day_time() {
    assert_eq!(clock_frame_at(6000.0), 0, "正午应显示 clock_00");
    assert_eq!(clock_frame_at(18000.0), 32, "午夜应显示 clock_32");
    assert_ne!(clock_frame_at(0.0), clock_frame_at(12000.0));
}

#[test]
fn clock_icon_is_dynamic() {
    let clock = def("minecraft:clock");
    assert!(icon(clock, 6).is_some(), "时钟图标应能渲染");
    assert!(dynamic_token(clock).is_some(), "时钟需要随本地时间刷新");
}

#[test]
fn clock_model_uses_overworld_time() {
    let clock = def("minecraft:clock");
    let stack = &data::get().stacks[clock as usize];
    let node = Json::Null;
    assert_eq!(
        select_value("minecraft:context_dimension", &node, stack, "gui").as_deref(),
        Some("minecraft:overworld")
    );
    let value = range_value("minecraft:time", &node, stack);
    assert!(
        (0.0..1.0).contains(&value),
        "time 属性应在 [0,1) 内：{value}"
    );
}

#[test]
fn generated_items_have_extruded_sides() {
    let sword = def("minecraft:diamond_sword");
    let quads = display_quads(sword, "thirdperson_righthand", false).expect("sword quads");
    assert!(
        quads.len() > 2,
        "generated 物品应有挤出侧面，实际 {} 个四边形",
        quads.len()
    );
    assert!(quads.iter().any(|quad| !quad.cull), "侧面不应剔除背面");
}

#[test]
fn all_icons_render() {
    let data = data::get();
    let mut missing = Vec::new();
    for def in 0..data.stacks.len() as u16 {
        if icon(def, 6).is_none() {
            missing.push(data.items[data.stacks[def as usize].item as usize].clone());
        }
    }
    assert!(missing.is_empty(), "以下物品缺少图标：{missing:?}");
}
