use super::load::vec3;
use super::*;

pub(crate) struct Plan {
    pub(crate) model: String,
    pub(crate) local: Mat4,
    pub(crate) tints: Vec<u32>,
}

pub fn node_transform(node: &Json) -> Mat4 {
    // Transformation: T · R(left_rotation) · S · R(right_rotation)
    let Some(value) = node.get("transformation") else {
        return identity();
    };
    if let Some(array) = value.as_array() {
        if array.len() == 16 {
            let mut m = [[0.0f32; 4]; 4];
            for row in 0..4 {
                for col in 0..4 {
                    m[row][col] = array[row * 4 + col].as_f64().unwrap_or(0.0) as f32;
                }
            }
            return m;
        }
    }
    let translation_vec = vec3(value.get("translation").unwrap_or(&Json::Null)).unwrap_or([0.0; 3]);
    let scale = vec3(value.get("scale").unwrap_or(&Json::Null)).unwrap_or([1.0; 3]);
    let left = quaternion(value.get("left_rotation"));
    let right = quaternion(value.get("right_rotation"));
    let mut m = translation(translation_vec[0], translation_vec[1], translation_vec[2]);
    m = mul(&m, &quaternion_matrix(left));
    m = mul(&m, &scaling(scale[0], scale[1], scale[2]));
    mul(&m, &quaternion_matrix(right))
}

fn quaternion(value: Option<&Json>) -> Option<[f32; 4]> {
    let list = value?.as_array()?;
    Some([
        list.first()?.as_f64()? as f32,
        list.get(1)?.as_f64()? as f32,
        list.get(2)?.as_f64()? as f32,
        list.get(3)?.as_f64()? as f32,
    ])
}

fn quaternion_matrix(q: Option<[f32; 4]>) -> Mat4 {
    let Some([x, y, z, w]) = q else {
        return identity();
    };
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        [1.0 - (yy + zz), xy - wz, xz + wy, 0.0],
        [xy + wz, 1.0 - (xx + zz), yz - wx, 0.0],
        [xz - wy, yz + wx, 1.0 - (xx + yy), 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub(crate) fn resolve_node(
    node: &Json,
    inherited: Mat4,
    stack: &Stack,
    out: &mut Vec<Plan>,
    depth: u32,
    context: &str,
) {
    if depth > 12 {
        return;
    }
    let local = mul(&inherited, &node_transform(node));
    let kind = node.get("type").and_then(Json::as_str).unwrap_or("");
    match kind {
        "minecraft:model" => {
            if let Some(model) = node.get("model").and_then(Json::as_str) {
                out.push(Plan {
                    model: model.to_string(),
                    local,
                    tints: tint_colors(node, stack),
                });
            }
        }
        "minecraft:empty" => {}
        "minecraft:composite" => {
            if let Some(models) = node.get("models").and_then(Json::as_array) {
                for child in models {
                    resolve_node(child, local, stack, out, depth + 1, context);
                }
            }
        }
        "minecraft:select" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            let value = select_value(property, node, stack, context);
            let mut chosen = None;
            if let Some(value) = &value {
                if let Some(cases) = node.get("cases").and_then(Json::as_array) {
                    for case in cases {
                        if case_matches(case.get("when"), value) {
                            chosen = case.get("model");
                            break;
                        }
                    }
                }
            }
            let chosen = chosen.or_else(|| node.get("fallback"));
            if let Some(model) = chosen {
                resolve_node(model, local, stack, out, depth + 1, context);
            }
        }
        "minecraft:condition" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            let value = condition_value(property, node, stack);
            let branch = if value { "on_true" } else { "on_false" };
            if let Some(model) = node.get(branch) {
                resolve_node(model, local, stack, out, depth + 1, context);
            }
        }
        "minecraft:range_dispatch" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            if property == "minecraft:time" {
                RENDER_LIVE.with(|cell| cell.set(true));
            }
            let scale = node.get("scale").and_then(Json::as_f64).unwrap_or(1.0) as f32;
            let value = range_value(property, node, stack) * scale;
            let mut chosen = None;
            if !value.is_nan() {
                if let Some(entries) = node.get("entries").and_then(Json::as_array) {
                    let mut best: Option<(f64, &Json)> = None;
                    for entry in entries {
                        let threshold =
                            entry.get("threshold").and_then(Json::as_f64).unwrap_or(0.0);
                        if (threshold as f32) <= value
                            && best.map(|(best, _)| threshold >= best).unwrap_or(true)
                        {
                            best = Some((threshold, entry));
                        }
                    }
                    chosen = best.and_then(|(_, entry)| entry.get("model"));
                }
            }
            let chosen = chosen.or_else(|| node.get("fallback"));
            if let Some(model) = chosen {
                resolve_node(model, local, stack, out, depth + 1, context);
            }
        }
        "minecraft:special" => {
            // 兜底：用 base 平面模型代替 special 渲染器。
            if let Some(base) = node.get("base").and_then(Json::as_str) {
                out.push(Plan {
                    model: base.to_string(),
                    local,
                    tints: Vec::new(),
                });
            }
        }
        _ => {}
    }
}

pub(crate) fn case_matches(when: Option<&Json>, value: &str) -> bool {
    match when {
        Some(Json::String(text)) => text == value,
        Some(Json::Array(list)) => list.iter().any(|item| item.as_str() == Some(value)),
        _ => false,
    }
}

pub(crate) fn select_value(
    property: &str,
    node: &Json,
    stack: &Stack,
    context: &str,
) -> Option<String> {
    match property {
        // 26.3 的矛/三叉戟等按显示上下文切换模型（手持用 *_in_hand），不能写死 gui。
        "minecraft:display_context" => Some(context.to_string()),
        "minecraft:context_dimension" => Some("minecraft:overworld".to_string()),
        "minecraft:block_state" => {
            let key = node.get("block_state_property").and_then(Json::as_str)?;
            stack
                .block_state
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        }
        "minecraft:charge_type" => Some("none".to_string()),
        "minecraft:local_time" => local_time(node),
        "minecraft:main_hand" => None,
        "minecraft:trim_material" | "minecraft:component" | "minecraft:custom_model_data" => None,
        _ => None,
    }
}

fn local_time(node: &Json) -> Option<String> {
    let pattern = node.get("pattern").and_then(Json::as_str).unwrap_or("");
    if pattern != "MM-dd" {
        return None;
    }
    let (_, month, day) = crate::hud::creative::local_date();
    Some(format!("{month:02}-{day:02}"))
}

pub(crate) fn condition_value(property: &str, _node: &Json, stack: &Stack) -> bool {
    match property {
        "minecraft:has_component" => {
            // 26.3 创造物品里真正影响图标的只有 dyed_color 与 lodestone_tracker。
            // 这里保守返回 false，wolf_armor 的染色模型由 dye 兜底。
            false
        }
        "minecraft:damaged" | "minecraft:broken" => false,
        "minecraft:using_item" | "minecraft:fishing_rod/cast" => false,
        "minecraft:bundle/has_selected_item" => false,
        "minecraft:selected" | "minecraft:carried" | "minecraft:view_entity" => false,
        "minecraft:extended_view" => false,
        "minecraft:keybind_down" => false,
        "minecraft:custom_model_data" => false,
        _ => {
            let _ = stack;
            false
        }
    }
}

pub(crate) fn range_value(property: &str, _node: &Json, stack: &Stack) -> f32 {
    match property {
        "minecraft:count" => stack.max_stack.max(1) as f32,
        "minecraft:time" => clock_rotation(),
        _ => 0.0,
    }
}

pub(super) fn tint_colors(node: &Json, stack: &Stack) -> Vec<u32> {
    let Some(list) = node.get("tints").and_then(Json::as_array) else {
        return Vec::new();
    };
    list.iter()
        .map(|tint| {
            let kind = tint.get("type").and_then(Json::as_str).unwrap_or("");
            let default = tint
                .get("default")
                .and_then(Json::as_i64)
                .unwrap_or(0xFFFFFF) as u32
                & 0xFFFFFF;
            match kind {
                "minecraft:constant" => {
                    tint.get("value").and_then(Json::as_i64).unwrap_or(0xFFFFFF) as u32 & 0xFFFFFF
                }
                "minecraft:dye" => stack
                    .dyed
                    .map(|color| color as u32 & 0xFFFFFF)
                    .unwrap_or(default),
                "minecraft:potion" => stack
                    .potion
                    .map(|color| color as u32 & 0xFFFFFF)
                    .unwrap_or(default),
                "minecraft:firework" => stack
                    .firework
                    .map(|color| color as u32 & 0xFFFFFF)
                    .unwrap_or(default),
                "minecraft:grass" => GRASS_COLOR,
                _ => default,
            }
        })
        .collect()
}
