//! 资源查询：读取并解析 MC 资源 JSON

use serde_json::Value as Json;

pub fn json(rel: &str) -> Option<Json> {
    let bytes = crate::assets::read(rel)?;
    serde_json::from_slice(&bytes).ok()
}

pub fn strip_ns(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}
