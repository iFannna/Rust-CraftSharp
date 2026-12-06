use super::*;

/// 时钟当前指针帧（0..64），对应原版 `minecraft:time` 属性 + 64 段 range_dispatch。
pub(super) fn clock_frame() -> u64 {
    (clock_rotation() * 64.0 + 0.5).floor() as u64 % 64
}

/// 指定世界时刻的时钟帧（测试用）。
#[cfg(test)]
pub(super) fn clock_frame_at(day_time: f32) -> u64 {
    let fraction = (day_time - 6000.0).rem_euclid(24000.0) / 24000.0;
    ((1.0 - ease_cubic_bezier(fraction, 0.362, 0.241)) * 64.0 + 0.5).floor() as u64 % 64
}

pub(super) fn clock_rotation() -> f32 {
    let tick = (now_millis() / ANIMATION_STEP_MS) as i64;
    CLOCK.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.last_tick != tick {
            state.last_tick = tick;
            let target = sun_angle_fraction();
            let temp = positive_modulo(target - state.rotation + 0.5, 1.0) - 0.5;
            state.delta += temp * 0.1;
            state.delta *= 0.9;
            state.rotation = positive_modulo(state.rotation + state.delta, 1.0);
        }
        state.rotation
    })
}

/// 按用户本地时间换算出的 `SUN_ANGLE / 360`（26.3 `Timelines.OVERWORLD_DAY` 轨道）。
fn sun_angle_fraction() -> f32 {
    let day_time = super::super::local_day_ticks();
    let fraction = (day_time - 6000.0).rem_euclid(24000.0) / 24000.0;
    1.0 - ease_cubic_bezier(fraction, 0.362, 0.241)
}

fn ease_cubic_bezier(x: f32, x1: f32, y1: f32) -> f32 {
    let x2 = 1.0 - x1;
    let y2 = 1.0 - y1;
    let curve = |v1: f32, v2: f32| (3.0 * v1 - 3.0 * v2 + 1.0, -6.0 * v1 + 3.0 * v2, 3.0 * v1);
    let sample = |curve: (f32, f32, f32), t: f32| ((curve.0 * t + curve.1) * t + curve.2) * t;
    let gradient =
        |curve: (f32, f32, f32), t: f32| (3.0 * curve.0 * t + 2.0 * curve.1) * t + curve.2;
    let x_curve = curve(x1, x2);
    let y_curve = curve(y1, y2);
    let mut t = x;
    for _ in 0..4 {
        let error = sample(x_curve, t) - x;
        if error.abs() < 1.0e-5 {
            return sample(y_curve, t);
        }
        let slope = gradient(x_curve, t);
        if slope < 1.0e-5 {
            break;
        }
        t -= (error / slope).clamp(-0.25, 0.25);
    }
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..32 {
        if low >= high {
            break;
        }
        let error = sample(x_curve, t) - x;
        if error.abs() < 1.0e-5 {
            break;
        }
        if error < 0.0 {
            low = t;
        } else {
            high = t;
        }
        t = (low + high) * 0.5;
    }
    sample(y_curve, t)
}

fn positive_modulo(value: f32, modulus: f32) -> f32 {
    (value % modulus + modulus) % modulus
}
