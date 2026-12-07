use super::texture::render_single_model;
use super::*;

/// 指南针 32 帧的红针指向（贴图像素坐标，y 向下，单位为度）。
/// 数据来自逐帧对红针像素做加权质心测量；用于“针指向光标”的取帧。
const COMPASS_ANGLES: [f32; 32] = [
    38.4, 94.3, 117.0, 155.9, 166.9, 176.8, 180.8, 194.8, 194.0, 194.8, 214.3, 221.1, 230.2, 237.1,
    260.0, 270.0, 288.4, 303.7, 307.4, 322.3, 328.8, 332.5, 337.8, 348.7, 348.7, 348.7, 356.4, 2.4,
    2.4, 7.6, 26.6, 25.8,
];

fn compass_frame(angle: f32) -> u8 {
    let angle = angle.rem_euclid(360.0);
    let mut best = 27u8;
    let mut best_distance = f32::MAX;
    for (index, value) in COMPASS_ANGLES.iter().enumerate() {
        let mut distance = (value - angle).abs() % 360.0;
        if distance > 180.0 {
            distance = 360.0 - distance;
        }
        if distance < best_distance {
            best_distance = distance;
            best = index as u8;
        }
    }
    best
}

/// 绘制格子物品时使用；指南针的针朝 `angle`（屏幕角度，0=右，90=下）指向。
pub fn icon_angled(def: u16, unit: u32, angle: Option<f32>) -> Option<Rc<Sprite>> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    let item = data.items[stack.item as usize].as_str();
    if item != "minecraft:compass" {
        return icon(def, unit);
    }
    let frame = compass_frame(angle.unwrap_or(270.0));

    let key = (def, unit, frame);
    if let Some(cached) = COMPASS_ICONS.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let rendered =
        render_single_model(&format!("minecraft:item/compass_{frame:02}"), unit).map(Rc::new);
    COMPASS_ICONS.with(|cache| cache.borrow_mut().insert(key, rendered.clone()));
    rendered
}
