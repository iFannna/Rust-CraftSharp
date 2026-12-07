//! HUD、物品栏与创造物品栏命令。

use tauri::AppHandle;

/// 前端推送状态栏配置，Rust 侧重绘并同步窗口几何。
#[tauri::command]
pub fn hud_apply(app: AppHandle, config: crate::hud::HudConfig) {
    crate::hud::apply(&app, config);
}

/// 显示或隐藏原生状态栏窗口。
#[tauri::command]
pub fn hud_visible(visible: bool) {
    crate::hud::set_visible(visible);
}

/// 控制页推送最终参数，写入磁盘供下次启动原生层直接恢复。
#[tauri::command]
pub fn hud_cache_write(app: AppHandle, payload: String) {
    let _ = crate::hud::cache::save(&app, &payload);
}

/// 前端提交字段补丁；Rust 合并、落盘并广播完整快照
#[tauri::command]
pub fn settings_patch(app: AppHandle, patch: serde_json::Value, gen: u64) -> Result<(), String> {
    crate::settings::patch(&app, patch, gen)
}

/// 当前配置快照；动态创建的窗口用它补齐启动注入
#[tauri::command]
pub fn settings_snapshot() -> crate::settings::Snapshot {
    crate::settings::snapshot()
}

/// 前端推送物品栏配置，原生窗口重建布局并按需显隐。
#[tauri::command]
pub fn inventory_apply(config: crate::hud::inventory::InventoryCfg) {
    crate::hud::inventory::apply(config);
}

#[tauri::command]
pub fn inventory_visible(visible: bool) {
    crate::hud::inventory::set_visible(visible);
}

/// 调试页：打开/关闭创造物品栏（原生分层窗口）。
#[tauri::command]
pub fn creative_toggle(app: AppHandle) {
    crate::hud::creative::toggle(&app);
}

/// 全局设置：3D 模型动画渲染帧率
#[tauri::command]
pub fn animation_fps_apply(fps: String) {
    crate::hud::creative::set_animation_fps(Some(&fps));
}

/// 前端推送准星与攻击指示器配置。
#[tauri::command]
pub fn crosshair_apply(config: crate::hud::crosshair::CrosshairCfg) {
    crate::hud::crosshair::apply(config);
}

/// 前端推送 BOSS 血条配置。
#[tauri::command]
pub fn bossbar_apply(bars: Vec<crate::hud::bossbar::BossBarCfg>) {
    crate::hud::bossbar::apply(bars);
}

/// Tooltip 内容、锚点与工作区，坐标均为屏幕物理像素。
#[tauri::command]
pub fn tooltip_show(
    lines: Vec<crate::hud::tooltip::TooltipLineCfg>,
    unit: f32,
    anchor: crate::hud::tooltip::TooltipAnchor,
    work: crate::hud::tooltip::TooltipWork,
) {
    let lines = crate::hud::tooltip::parse_lines(lines);
    let anchor = crate::hud::tooltip::RectF {
        left: anchor.x,
        top: anchor.y,
        right: anchor.x + anchor.width,
        bottom: anchor.y + anchor.height,
    };
    let work = crate::hud::tooltip::RectF {
        left: work.left,
        top: work.top,
        right: work.right,
        bottom: work.bottom,
    };
    crate::hud::tooltip::show(&lines, unit, &anchor, &work);
}

#[tauri::command]
pub fn tooltip_hide() {
    crate::hud::tooltip::hide();
}

/// 前端下发窗口的拖放接受区域，坐标为客户区物理像素。
#[tauri::command]
pub fn set_drop_zones(label: String, zones: Vec<crate::dragdrop::Zone>) {
    crate::dragdrop::set_zones(&label, zones);
}

/// 把格子文件拖出窗口，交给系统拖放；返回落点，落回原格视为取消。
#[tauri::command]
pub fn begin_file_drag(
    path: String,
    size: Option<u32>,
    source_window: Option<String>,
    source_zone: Option<String>,
) -> crate::dragdrop::DragResult {
    crate::dragdrop::begin_file_drag(path, size.unwrap_or(32), source_window.zip(source_zone))
}
