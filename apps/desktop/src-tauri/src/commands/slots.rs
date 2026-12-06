//! 快捷栏格子命令。

/// 前端读取一份格子数据快照，窗口只读。
#[tauri::command]
pub fn slots_snapshot() -> crate::slots::Snapshot {
    crate::slots::snapshot()
}

/// 旧 localStorage 数据一次性迁入，返回是否真的导入。
#[tauri::command]
pub fn slots_import_legacy(
    slots_json: Option<serde_json::Value>,
    styles_json: Option<serde_json::Value>,
) -> bool {
    let flat = slots_json
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let styles = styles_json
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    crate::slots::import(flat, styles)
}

/// 窗口注册自己的格子作用域，物品栏切换样式或共享开关时更新。
#[tauri::command]
pub fn slots_register_scope(label: String, style: String, shared: bool) {
    crate::slots::register_scope(&label, &style, shared);
}

#[tauri::command]
pub fn slots_set(slot_id: String, item: crate::slots::SlotItem, style: String, shared: bool) {
    crate::slots::set(&crate::slots::Scope::new(style, shared), &slot_id, item);
}

#[tauri::command]
pub fn slots_clear(slot_id: String, style: String, shared: bool) {
    crate::slots::clear(&crate::slots::Scope::new(style, shared), &slot_id);
}

#[tauri::command]
pub fn slots_swap(from: String, to: String, style: String, shared: bool) {
    crate::slots::swap(&crate::slots::Scope::new(style, shared), &from, &to);
}

#[tauri::command]
pub fn slots_move(
    from: String,
    to: String,
    item: crate::slots::SlotItem,
    from_style: String,
    from_shared: bool,
    style: String,
    shared: bool,
) {
    crate::slots::move_between(
        &crate::slots::Scope::new(from_style, from_shared),
        &from,
        &crate::slots::Scope::new(style, shared),
        &to,
        item,
    );
}

#[tauri::command]
pub fn slots_clear_by_path(path: String, style: String, shared: bool) {
    crate::slots::clear_by_path(&crate::slots::Scope::new(style, shared), &path);
}

#[tauri::command]
pub fn slots_replace_path(from: String, to: String, style: String, shared: bool) {
    crate::slots::replace_path(&crate::slots::Scope::new(style, shared), &from, &to);
}
