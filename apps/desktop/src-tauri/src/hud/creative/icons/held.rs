use super::*;

/// special 物品模型的手持渲染数据：base 模型提供 display 变换，local 为节点链累积的变换。
pub struct SpecialHeld {
    /// 提供 display 变换与粒子的 base 模型 id（如 `minecraft:item/template_skull`）。
    pub base: String,
    /// 节点链上累积的 `Transformation` 矩阵（在 display 变换之前应用）。
    pub local: Mat4,
    /// special 模型类型（如 `minecraft:chest`、`minecraft:head`）。
    pub kind: String,
    /// special 节点 `model` 的原始 JSON（texture/color/kind/pose 等参数）。
    pub params: Json,
}

/// 解析物品模型树，找到指定显示上下文下的 special 模型节点。
pub fn special_held_model(def: u16, context: &str) -> Option<SpecialHeld> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    let item_id = &data.items[stack.item as usize];
    let item_json = asset_json(&format!("minecraft/items/{}.json", strip_ns(item_id)))?;
    let root = item_json.get("model")?;
    resolve_special_node(root, context, stack, identity(), 0)
}

fn resolve_special_node(
    node: &Json,
    context: &str,
    stack: &Stack,
    inherited: Mat4,
    depth: u32,
) -> Option<SpecialHeld> {
    if depth > 12 {
        return None;
    }
    let local = mul(&inherited, &node_transform(node));
    match node.get("type").and_then(Json::as_str).unwrap_or("") {
        "minecraft:special" => {
            let base = node.get("base").and_then(Json::as_str)?.to_string();
            let kind = node
                .pointer("/model/type")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            Some(SpecialHeld {
                base,
                local,
                kind,
                params: node.get("model").cloned().unwrap_or(Json::Null),
            })
        }
        "minecraft:select" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            let value = select_value(property, node, stack, context)?;
            let chosen = node
                .get("cases")
                .and_then(Json::as_array)
                .and_then(|cases| {
                    cases
                        .iter()
                        .find(|case| case_matches(case.get("when"), &value))
                })
                .and_then(|case| case.get("model"))
                .or_else(|| node.get("fallback"))?;
            resolve_special_node(chosen, context, stack, local, depth + 1)
        }
        "minecraft:condition" => {
            let property = node.get("property").and_then(Json::as_str).unwrap_or("");
            let value = condition_value(property, node, stack);
            let branch = if value { "on_true" } else { "on_false" };
            resolve_special_node(node.get(branch)?, context, stack, local, depth + 1)
        }
        _ => None,
    }
}

/// 取模型在指定显示上下文下的 `ItemTransform` 矩阵（含左手修正与居中）。
pub fn display_matrix(model_id: &str, context: &str, left_hand: bool) -> Option<Mat4> {
    let model = load_model(model_id)?;
    let fallback_context = context
        .strip_suffix("_lefthand")
        .map(|_| "thirdperson_righthand");
    let left_fix = left_hand && context.ends_with("lefthand");
    Some(
        model
            .displays
            .get(context)
            .or_else(|| fallback_context.and_then(|name| model.displays.get(name)))
            .copied()
            .map(|display| display.matrix(left_fix))
            .unwrap_or_else(|| translation(-0.5, -0.5, -0.5)),
    )
}
