//! 创造物品栏图标：按 26.3 GUI 物品图集规则把物品模型光栅化为 16*guiScale 的位图。
//! 物品模型按 `items/*.json` 与 `models/**` 解析；`special` 模型用导出的烘焙数据渲染。

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::Value as Json;

use super::data::{self, Stack};
use crate::hud::sprite::{self, Sprite};

pub type Mat4 = [[f32; 4]; 4];

const LIGHT_3D_0: [f32; 3] = [-0.9334393, -0.26269475, -0.24430019];
const LIGHT_3D_1: [f32; 3] = [-0.10357138, -0.9766069, 0.18844645];
const LIGHT_FLAT_0: [f32; 3] = [-0.22251903, -0.17149864, 0.9597258];
const LIGHT_FLAT_1: [f32; 3] = [-0.21501216, -0.97182536, 0.09656782];
const GRASS_COLOR: u32 = 0x91BD59;
/// 基础图标缓存上限（每项 16*unit 见方），超过后整批释放。
const ICON_CACHE_LIMIT: usize = 800;
/// 附魔光效动画步进；原版每帧按 Util.getMillis()*glintSpeed*8 推进纹理矩阵。
const GLINT_STEP_MS: u64 = 16;
/// 物品动画贴图的帧推进间隔（原版 20 tps）。
const ANIMATION_STEP_MS: u64 = 50;
/// 原版 glintStrength 默认 0.75，对应 alpha 0.75。
const GLINT_ALPHA: u32 = (0.75 * 255.0) as u32;
/// 26.3 `textures/atlas/items.png` 的尺寸（实际运行期导出为 1024x512）。
const ITEM_ATLAS_W: f64 = 1024.0;
const ITEM_ATLAS_H: f64 = 512.0;
/// 图集 stitching 的 padding（mipLevel=0 → 1px）：精灵像素从 (x+1, y+1) 开始。
const ITEM_ATLAS_PADDING: f64 = 1.0;
const ITEM_SPRITE: f64 = 16.0;

type IconMap = HashMap<(u16, u32), Option<Rc<Sprite>>>;
type AnimatedIcons = HashMap<(u16, u32), (u64, Option<Rc<Sprite>>)>;
type GlintOverlayKey = (u32, u64, u32, u32);
type GlintIconKey = (usize, u32, u32, u32);
type GlintIconValue = (u64, u64, Rc<Sprite>);
type AnimationEntry = Option<Rc<Animation>>;
type AnimationMap = HashMap<String, AnimationEntry>;
type FrameMap = HashMap<(String, u32), Rc<Sprite>>;

thread_local! {
    static ICONS: RefCell<IconMap> = RefCell::new(HashMap::new());
    /// 内容去重：同一贴图/模型渲染出的图标（如 128 本附魔书）共用一个 Sprite。
    static ICON_CONTENT: RefCell<HashMap<u64, Rc<Sprite>>> = RefCell::new(HashMap::new());
    /// 图标缓存代次；清空缓存后失效的指针不再命中附魔光效缓存。
    static ICON_GENERATION: Cell<u64> = const { Cell::new(0) };
    static MODELS: RefCell<HashMap<String, Rc<Model>>> = RefCell::new(HashMap::new());
    /// 原始贴图（动画贴图保留整条竖帧，静态贴图即单帧）。
    static TEXTURES: RefCell<HashMap<String, Option<Rc<Sprite>>>> = RefCell::new(HashMap::new());
    /// 贴图动画元数据；`None` 表示静态贴图（缓存以避免重复读 mcmeta）。
    static ANIMATIONS: RefCell<AnimationMap> = RefCell::new(HashMap::new());
    /// 动画贴图裁剪出的单帧。
    static FRAMES: RefCell<FrameMap> = RefCell::new(HashMap::new());
    /// 本轮图标渲染使用的动画 tick（20fps）。
    static RENDER_TICK: Cell<u64> = const { Cell::new(0) };
    /// 本轮图标渲染里用到的动画贴图；用于判断该物品是否需要按帧刷新。
    static RENDER_ANIMATED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    /// 图标随帧变化的物品定义（动画贴图、时钟等）。
    static DYNAMIC_DEFS: RefCell<HashSet<u16>> = RefCell::new(HashSet::new());
    /// 图标依赖世界时间（时钟）的物品定义。
    static LIVE_DEFS: RefCell<HashSet<u16>> = RefCell::new(HashSet::new());
    /// 本轮图标渲染是否用到 `minecraft:time` 属性。
    static RENDER_LIVE: Cell<bool> = const { Cell::new(false) };
    /// 随帧变化物品（动画贴图/时钟）的图标缓存：(def, unit) -> (状态 token, 图标)。
    static DYNAMIC_ICONS: RefCell<AnimatedIcons> = RefCell::new(HashMap::new());
    /// 时钟指针状态（原版 `NeedleDirectionHelper.standardWobbler(0.9)`）。
    static CLOCK: RefCell<ClockState> = const { RefCell::new(ClockState::new()) };
    static GLINT_TEXTURE: RefCell<Option<Rc<Sprite>>> = const { RefCell::new(None) };
    /// (unit, 动画帧, 精灵图集 x, y) -> 加色叠加层；同一贴图的所有附魔物品共用。
    static GLINT_OVERLAYS: RefCell<HashMap<GlintOverlayKey, Rc<GlintOverlay>>> = RefCell::new(HashMap::new());
    /// (基础图标指针, unit, 精灵图集 x, y) -> (缓存代次, 动画帧, 合成结果)。
    static GLINT_ICONS: RefCell<HashMap<GlintIconKey, GlintIconValue>> = RefCell::new(HashMap::new());
    static COMPASS_ICONS: RefCell<HashMap<(u16, u32, u8), Option<Rc<Sprite>>>> = RefCell::new(HashMap::new());
}

/// 附魔光效叠加层：每个像素的 RGB 加色（已经按原版公式平方并乘 GlintAlpha）。
struct GlintOverlay {
    adds: Vec<u32>,
}

/// 动画贴图元数据（对应原版 `AnimationMetadataSection`）。
struct Animation {
    frame_width: u32,
    frame_height: u32,
    /// (帧序号, 持续 tick 数)
    frames: Vec<(u32, u32)>,
    interpolate: bool,
    start_tick: u64,
}

/// 原版 `NeedleDirectionHelper` 的阻尼指针状态。
struct ClockState {
    rotation: f32,
    delta: f32,
    last_tick: i64,
}

impl ClockState {
    const fn new() -> ClockState {
        ClockState { rotation: 0.0, delta: 0.0, last_tick: i64::MIN }
    }
}

pub fn icon(def: u16, unit: u32) -> Option<Rc<Sprite>> {
    let key = (def, unit);
    if let Some(token) = dynamic_token(def) {
        if let Some((cached_token, sprite)) = DYNAMIC_ICONS.with(|cache| cache.borrow().get(&key).cloned()) {
            if cached_token == token {
                return sprite;
            }
        }
        let rendered = render_icon(def, unit, animation_tick()).map(Rc::new);
        DYNAMIC_ICONS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() > 64 {
                cache.clear();
            }
            cache.insert(key, (token, rendered.clone()));
        });
        return rendered;
    }
    if let Some(cached) = ICONS.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    // 超限时先整批释放再渲染，保证刚插入的去重/光效缓存条目不会被同一次调用的清空带走。
    let over_limit = ICONS.with(|cache| cache.borrow().len() > ICON_CACHE_LIMIT);
    if over_limit {
        ICONS.with(|cache| cache.borrow_mut().clear());
        ICON_CONTENT.with(|content| content.borrow_mut().clear());
        GLINT_ICONS.with(|sprites| sprites.borrow_mut().clear());
        ICON_GENERATION.with(|generation| generation.set(generation.get() + 1));
    }
    let rendered = render_icon(def, unit, 0).map(intern);
    ICONS.with(|cache| cache.borrow_mut().insert(key, rendered.clone()));
    rendered
}

/// 渲染一个物品图标；`tick` 为动画贴图使用的帧时间。
fn render_icon(def: u16, unit: u32, tick: u64) -> Option<Sprite> {
    RENDER_TICK.with(|cell| cell.set(tick));
    RENDER_ANIMATED.with(|cell| *cell.borrow_mut() = Some(Vec::new()));
    RENDER_LIVE.with(|cell| cell.set(false));
    let rendered = {
        let data = data::get();
        let stack = &data.stacks[def as usize];
        let item_id = &data.items[stack.item as usize];
        match super::special::variants(item_id) {
            Some(variants) => render_special(variants, stack, unit),
            None => render(def, unit),
        }
    };
    let animated = RENDER_ANIMATED.with(|cell| cell.borrow_mut().take()).unwrap_or_default();
    let live = RENDER_LIVE.with(Cell::get);
    if !animated.is_empty() || live {
        DYNAMIC_DEFS.with(|defs| defs.borrow_mut().insert(def));
    }
    if live {
        LIVE_DEFS.with(|defs| defs.borrow_mut().insert(def));
    }
    rendered
}

/// 当前物品图标动画帧（20fps）。
pub fn animation_tick() -> u64 {
    now_millis() / ANIMATION_STEP_MS
}

/// 图标随帧变化物品的状态 token：变化时界面需要重绘；`None` 表示静态图标。
pub fn dynamic_token(def: u16) -> Option<u64> {
    if LIVE_DEFS.with(|defs| defs.borrow().contains(&def)) {
        return Some(clock_frame());
    }
    if DYNAMIC_DEFS.with(|defs| defs.borrow().contains(&def)) {
        return Some(animation_tick());
    }
    None
}

/// 时钟当前指针帧（0..64），对应原版 `minecraft:time` 属性 + 64 段 range_dispatch。
fn clock_frame() -> u64 {
    (clock_rotation() * 64.0 + 0.5).floor() as u64 % 64
}

/// 指定世界时刻的时钟帧（测试用）。
#[cfg(test)]
fn clock_frame_at(day_time: f32) -> u64 {
    let fraction = (day_time - 6000.0).rem_euclid(24000.0) / 24000.0;
    ((1.0 - ease_cubic_bezier(fraction, 0.362, 0.241)) * 64.0 + 0.5).floor() as u64 % 64
}

/// 原版 `Time` 属性：`sunAngle / 360`，指针带阻尼跟随。
fn clock_rotation() -> f32 {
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
    let day_time = super::local_day_ticks();
    let fraction = (day_time - 6000.0).rem_euclid(24000.0) / 24000.0;
    1.0 - ease_cubic_bezier(fraction, 0.362, 0.241)
}

/// 原版 `EasingType.CubicBezier`：牛顿迭代 4 次，失败后二分。
fn ease_cubic_bezier(x: f32, x1: f32, y1: f32) -> f32 {
    let x2 = 1.0 - x1;
    let y2 = 1.0 - y1;
    let curve = |v1: f32, v2: f32| (3.0 * v1 - 3.0 * v2 + 1.0, -6.0 * v1 + 3.0 * v2, 3.0 * v1);
    let sample = |curve: (f32, f32, f32), t: f32| ((curve.0 * t + curve.1) * t + curve.2) * t;
    let gradient = |curve: (f32, f32, f32), t: f32| (3.0 * curve.0 * t + 2.0 * curve.1) * t + curve.2;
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

/// 把内容完全相同的图标合并成同一个 `Rc`，附魔光效与绘制都能直接复用。
fn intern(sprite: Sprite) -> Rc<Sprite> {
    let hash = sprite_hash(&sprite.pixels);
    if let Some(existing) = ICON_CONTENT.with(|cache| cache.borrow().get(&hash).cloned()) {
        if existing.width == sprite.width && existing.height == sprite.height && existing.pixels == sprite.pixels {
            return existing;
        }
    }
    let sprite = Rc::new(sprite);
    ICON_CONTENT.with(|cache| cache.borrow_mut().insert(hash, sprite.clone()));
    sprite
}

fn sprite_hash(pixels: &[u32]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for pixel in pixels {
        hash ^= *pixel as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn now_millis() -> u64 {
    // 原版 `Util.getMillis()` 默认是 `System.nanoTime()/1e6`（Windows 上由 QPC 换算），
    // 附魔光效的平移相位依赖这个时间基准，用墙钟会与原版错开。
    #[cfg(windows)]
    {
        if let Some(millis) = crate::hud::win32::performance_millis() {
            return millis;
        }
    }
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// 当前附魔光效动画帧（16ms 一步，时间轴连续不循环）。
pub fn glint_frame() -> u64 {
    now_millis() / GLINT_STEP_MS
}

/// 附魔物品贴图在 26.3 items 图集里的精灵坐标（未含 padding）。
/// 原版附魔光效按顶点 UV0（图集坐标）采样，所以位置必须与图集一致，不能只用贴图局部 UV。
fn glint_sprite(def: u16) -> Option<(u32, u32)> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    let (x, y) = match data.items[stack.item as usize].as_str() {
        "minecraft:enchanted_book" => (436, 162),
        "minecraft:end_crystal" => (436, 180),
        "minecraft:experience_bottle" => (454, 54),
        "minecraft:enchanted_golden_apple" => (54, 256),
        "minecraft:nether_star" => (306, 364),
        "minecraft:debug_stick" => (306, 490),
        _ => return None,
    };
    Some((x, y))
}

/// 原版附魔光效：在基础图标上叠加随时间平移的 glint 纹理。
pub fn glint(def: u16, unit: u32, base: &Rc<Sprite>) -> Option<Rc<Sprite>> {
    if !data::get().stacks[def as usize].glint {
        return None;
    }
    let (sprite_x, sprite_y) = glint_sprite(def)?;
    let frame = glint_frame();
    let generation = ICON_GENERATION.with(Cell::get);
    let key = (Rc::as_ptr(base) as usize, unit, sprite_x, sprite_y);
    if let Some((cached_generation, cached_frame, sprite)) = GLINT_ICONS.with(|cache| cache.borrow().get(&key).cloned()) {
        if cached_generation == generation && cached_frame == frame {
            return Some(sprite);
        }
    }
    let overlay = glint_overlay(unit, frame, sprite_x, sprite_y)?;
    let sprite = Rc::new(compose_glint(base, &overlay));
    GLINT_ICONS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(key, (generation, frame, sprite.clone()));
    });
    Some(sprite)
}

/// 生成指定精灵当前动画帧的加色叠加层。
fn glint_overlay(unit: u32, frame: u64, sprite_x: u32, sprite_y: u32) -> Option<Rc<GlintOverlay>> {
    let key = (unit, frame, sprite_x, sprite_y);
    if let Some(cached) = GLINT_OVERLAYS.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(cached);
    }
    let texture = GLINT_TEXTURE.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            *cell = sprite::load("misc/enchanted_glint_item.png");
        }
        cell.clone()
    })?;
    let size = 16 * unit;
    // setupGlintTexturing：millis = Util.getMillis() * glintSpeed * 8，默认 glintSpeed 0.5。
    let millis = (frame * GLINT_STEP_MS) as f64 * 4.0;
    let offset0 = (millis % 110000.0) / 110000.0;
    let offset1 = (millis % 30000.0) / 30000.0;
    let angle = 10.0_f64.to_radians();
    let (sin, cos) = angle.sin_cos();
    let width = texture.width as f64;
    let height = texture.height as f64;
    let u0 = (sprite_x as f64 + ITEM_ATLAS_PADDING) / ITEM_ATLAS_W;
    let v0 = (sprite_y as f64 + ITEM_ATLAS_PADDING) / ITEM_ATLAS_H;
    let span_u = ITEM_SPRITE / ITEM_ATLAS_W;
    let span_v = ITEM_SPRITE / ITEM_ATLAS_H;
    let mut adds = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        let local_v = (py as f64 + 0.5) / size as f64;
        for px in 0..size {
            let local_u = (px as f64 + 0.5) / size as f64;
            // 顶点 UV0 是图集坐标，TextureMat = T(-offset0, offset1) · Rz(10°) · S(8)。
            let atlas_u = u0 + span_u * local_u;
            let atlas_v = v0 + span_v * local_v;
            let glint_u = 8.0 * (atlas_u * cos - atlas_v * sin) - offset0;
            let glint_v = 8.0 * (atlas_u * sin + atlas_v * cos) + offset1;
            // GL_REPEAT + LINEAR：换算到纹素中心后做双线性采样。
            let texel_x = glint_u * width - 0.5;
            let texel_y = glint_v * height - 0.5;
            let base_x = texel_x.floor();
            let base_y = texel_y.floor();
            let fx = (texel_x - base_x) as f32;
            let fy = (texel_y - base_y) as f32;
            let sample = |ix: i64, iy: i64| -> [f32; 3] {
                let xi = ix.rem_euclid(texture.width as i64) as u32;
                let yi = iy.rem_euclid(texture.height as i64) as u32;
                let texel = texture.pixels[(yi * texture.width + xi) as usize];
                [
                    (texel >> 16 & 0xff) as f32 / 255.0,
                    (texel >> 8 & 0xff) as f32 / 255.0,
                    (texel & 0xff) as f32 / 255.0,
                ]
            };
            let base_x = base_x as i64;
            let base_y = base_y as i64;
            let s00 = sample(base_x, base_y);
            let s10 = sample(base_x + 1, base_y);
            let s01 = sample(base_x, base_y + 1);
            let s11 = sample(base_x + 1, base_y + 1);
            let mut add = 0u32;
            for (channel, shift) in [(0usize, 16u32), (1, 8), (2, 0)] {
                let top = s00[channel] * (1.0 - fx) + s10[channel] * fx;
                let bottom = s01[channel] * (1.0 - fx) + s11[channel] * fx;
                let value = (top * (1.0 - fy) + bottom * fy) * 0.75;
                let squared = (value * value * 255.0).round().clamp(0.0, 255.0) as u32;
                add |= squared << shift;
            }
            adds.push(add);
        }
    }
    let overlay = Rc::new(GlintOverlay { adds });
    GLINT_OVERLAYS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 32 {
            cache.clear();
        }
        cache.insert(key, overlay.clone());
    });
    Some(overlay)
}

/// 与 item.fsh 的 GLINT 分支一致：color.a = max(color.a, GlintAlpha)，color.rgb += glint.rgb²。
fn compose_glint(base: &Sprite, overlay: &GlintOverlay) -> Sprite {
    let mut pixels = base.pixels.clone();
    for (pixel, add) in pixels.iter_mut().zip(overlay.adds.iter()) {
        let color = *pixel;
        let alpha = color >> 24;
        if alpha < 26 {
            continue;
        }
        let (r, g, b) = if alpha == 255 {
            (color >> 16 & 0xff, color >> 8 & 0xff, color & 0xff)
        } else {
            // 预乘像素还原成直通色后再叠加。
            let inverse = 255.0 / alpha as f32;
            (
                (((color >> 16 & 0xff) as f32 * inverse).round() as u32).min(255),
                (((color >> 8 & 0xff) as f32 * inverse).round() as u32).min(255),
                (((color & 0xff) as f32 * inverse).round() as u32).min(255),
            )
        };
        let out_alpha = alpha.max(GLINT_ALPHA);
        let premultiply = |value: u32| -> u32 { (value.min(255) * out_alpha / 255).min(255) };
        let out_r = premultiply(r + (add >> 16 & 0xff));
        let out_g = premultiply(g + (add >> 8 & 0xff));
        let out_b = premultiply(b + (add & 0xff));
        *pixel = (out_alpha << 24) | (out_r << 16) | (out_g << 8) | out_b;
    }
    Sprite {
        width: base.width,
        height: base.height,
        pixels,
    }
}

/// 指南针 32 帧的红针指向（贴图像素坐标，y 向下，单位为度）。
/// 数据来自逐帧对红针像素做加权质心测量；用于“针指向光标”的取帧。
const COMPASS_ANGLES: [f32; 32] = [
    38.4, 94.3, 117.0, 155.9, 166.9, 176.8, 180.8, 194.8, 194.0, 194.8, 214.3, 221.1, 230.2, 237.1, 260.0,
    270.0, 288.4, 303.7, 307.4, 322.3, 328.8, 332.5, 337.8, 348.7, 348.7, 348.7, 356.4, 2.4, 2.4, 7.6, 26.6, 25.8,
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
    let rendered = render_single_model(&format!("minecraft:item/compass_{frame:02}"), unit).map(Rc::new);
    COMPASS_ICONS.with(|cache| cache.borrow_mut().insert(key, rendered.clone()));
    rendered
}

fn render_single_model(model_id: &str, unit: u32) -> Option<Sprite> {
    let model = load_model(model_id)?;
    let matrix = model.display_gui.unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
    let mut quads = bake(&model, &[]);
    for (order, quad) in quads.iter_mut().enumerate() {
        let mut screen = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let point = transform_point(&matrix, quad.positions[index]);
            screen[index] = [
                16.0 * unit as f32 * (0.5 + point[0]),
                16.0 * unit as f32 * (0.5 - point[1]),
                16.0 * unit as f32 * point[2],
            ];
        }
        let transformed = normal_of(&matrix, quad.normal);
        let normal = [transformed[0], -transformed[1], transformed[2]];
        let shade = ((dot(LIGHT_FLAT_0, normal).max(0.0) + dot(LIGHT_FLAT_1, normal).max(0.0)) * 0.6 + 0.4).min(1.0);
        let tint = quad.tint & 0xFFFFFF;
        let r = ((tint >> 16 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
        let g = ((tint >> 8 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
        let b = ((tint & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
        quad.tint = (r << 16) | (g << 8) | b;
        quad.positions = screen;
        quad.order = order as u32;
    }
    finish_quads(quads, unit)
}

/// 玩家预览里的手持物/头部物品四边形：坐标已是原版 `ItemTransform` 之后的物品空间（单位：格）。
pub struct ItemQuad {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub normal: [f32; 3],
    pub texture: Rc<Sprite>,
    pub tint: u32,
    pub translucent: bool,
    /// 原版该四边形是否剔除背面；玩家预览里统一交给深度测试取近面，故此处仅保留信息。
    #[allow(dead_code)]
    pub cull: bool,
}

/// 取物品在指定显示上下文（如 `thirdperson_righthand`、`head`）下的模型四边形。
pub fn display_quads(def: u16, context: &str, left_hand: bool) -> Option<Vec<ItemQuad>> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    let item_id = &data.items[stack.item as usize];
    let item_json = asset_json(&format!("minecraft/items/{}.json", strip_ns(item_id)))?;
    let root = item_json.get("model")?;
    let mut plans = Vec::new();
    resolve_node(root, identity(), stack, &mut plans, 0, context);
    if plans.is_empty() {
        return None;
    }
    let fallback_context = context.strip_suffix("_lefthand").map(|_| "thirdperson_righthand");
    let left_fix = left_hand && context.ends_with("lefthand");
    let mut quads = Vec::new();
    for plan in &plans {
        let Some(model) = load_model(&plan.model) else { continue };
        let display = model
            .displays
            .get(context)
            .or_else(|| fallback_context.and_then(|name| model.displays.get(name)))
            .copied()
            .map(|display| display.matrix(left_fix))
            .unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
        let matrix = mul(&display, &plan.local);
        let mut baked = bake(&model, plan.tints.as_slice());
        if model.generated {
            // 原版 ItemModelGenerator.bakeSideFaces：沿不透明像素边缘挤出 1/16 厚的侧面，
            // 手持时才有厚度（正对镜头也能看到物品轮廓）。
            baked.extend(generated_side_quads(&model, plan.tints.as_slice()));
        }
        for quad in baked {
            // 26.3 物品模型空间与方块模型一致：y 向上（0=底部，16=顶部），
            // 原版 `ItemModelGenerator` 与 `FaceBakery` 都不翻转 y，这里直接套显示变换。
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                positions[index] = transform_point(&matrix, quad.positions[index]);
            }
            let normal = normal_of(&matrix, quad.normal);
            quads.push(ItemQuad {
                positions,
                uvs: quad.uvs,
                normal,
                texture: quad.texture,
                tint: quad.tint,
                translucent: !quad.solid,
                // generated 模型是 1/16 薄片，剔除方向容易判错，交给深度测试；方块模型按原版剔除。
                cull: quad.cull && !model.generated,
            });
        }
    }
    if quads.is_empty() {
        None
    } else {
        Some(quads)
    }
}

// ---------- 矩阵 ----------

fn identity() -> Mat4 {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for row in 0..4 {
        for col in 0..4 {
            out[row][col] = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

fn translation(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

fn scaling(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

fn rotation_xyz(deg_x: f32, deg_y: f32, deg_z: f32) -> Mat4 {
    // 与 JOML Quaternionf.rotationXYZ 一致：Rx * Ry * Rz。
    let (x, y, z) = (deg_x.to_radians(), deg_y.to_radians(), deg_z.to_radians());
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    let rx = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cx, -sx, 0.0],
        [0.0, sx, cx, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let ry = [
        [cy, 0.0, sy, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sy, 0.0, cy, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let rz = [
        [cz, -sz, 0.0, 0.0],
        [sz, cz, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    mul(&mul(&rx, &ry), &rz)
}

fn axis_rotation(axis: [f32; 3], degrees: f32) -> Mat4 {
    let angle = degrees.to_radians();
    let (s, c) = (angle.sin(), angle.cos());
    let [x, y, z] = axis;
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y, 0.0],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x, 0.0],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

pub fn normal_of(m: &Mat4, n: [f32; 3]) -> [f32; 3] {
    // 逆转置 3x3（含外层 Y 翻转由调用方并入：这里先 flip 法线再变换）。

    let r00 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let r01 = m[1][0] * m[2][2] - m[1][2] * m[2][0];
    let r02 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * r00 - m[0][1] * r01 + m[0][2] * r02;
    if det.abs() < 1e-12 {
        return normalize([0.0, 1.0, 0.0]);
    }
    let inv = 1.0 / det;
    let i00 = r00 * inv;
    let i01 = -(m[0][1] * m[2][2] - m[0][2] * m[2][1]) * inv;
    let i02 = (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv;
    let i10 = -r01 * inv;
    let i11 = (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv;
    let i12 = -(m[0][0] * m[1][2] - m[0][2] * m[1][0]) * inv;
    let i20 = r02 * inv;
    let i21 = -(m[0][0] * m[2][1] - m[0][1] * m[2][0]) * inv;
    let i22 = (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv;
    // 逆转置：N = (M^-1)^T * n
    normalize([
        i00 * n[0] + i10 * n[1] + i20 * n[2],
        i01 * n[0] + i11 * n[1] + i21 * n[2],
        i02 * n[0] + i12 * n[1] + i22 * n[2],
    ])
}

fn normalize(mut v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-9 {
        v[0] /= len;
        v[1] /= len;
        v[2] /= len;
    }
    v
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// ---------- 模型 ----------

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Face {
    fn normal(self) -> [f32; 3] {
        match self {
            Face::Down => [0.0, -1.0, 0.0],
            Face::Up => [0.0, 1.0, 0.0],
            Face::North => [0.0, 0.0, -1.0],
            Face::South => [0.0, 0.0, 1.0],
            Face::West => [-1.0, 0.0, 0.0],
            Face::East => [1.0, 0.0, 0.0],
        }
    }
}

struct ElementFace {
    face: Face,
    texture: String,
    uv: Option<[f32; 4]>,
    rotation: u8,
    tint: i32,
}

enum ElementRotation {
    Axis { axis: [f32; 3], angle: f32 },
    Euler { x: f32, y: f32, z: f32 },
}

struct Element {
    from: [f32; 3],
    to: [f32; 3],
    rotation: Option<(ElementRotation, [f32; 3], bool)>,
    faces: Vec<ElementFace>,
    /// 26.3 `shade_direction_override`：该元素所有面用这个方向做光照法线。
    shade_override: Option<[f32; 3]>,
}

struct Model {
    elements: Vec<Element>,
    textures: HashMap<String, String>,
    display_gui: Option<Mat4>,
    /// 各显示上下文的原始变换（第三人称手持、头盔等），按 26.3 `ItemTransform` 规则应用。
    displays: HashMap<String, DisplayTransform>,
    gui_light_front: bool,
    generated: bool,
}

/// 原版 `ItemTransform`：先平移（1/16 格）、再旋转、再缩放，最后居中。
#[derive(Clone, Copy)]
struct DisplayTransform {
    rotation: [f32; 3],
    translation: [f32; 3],
    scale: [f32; 3],
}

impl DisplayTransform {
    fn matrix(self, left_hand: bool) -> Mat4 {
        // 原版 applyLeftHandFix：左手把 x 平移与 y/z 旋转取反。
        let (tx, ty, tz) = if left_hand {
            (-self.translation[0], self.translation[1], self.translation[2])
        } else {
            (self.translation[0], self.translation[1], self.translation[2])
        };
        let (rx, ry, rz) = if left_hand {
            (self.rotation[0], -self.rotation[1], -self.rotation[2])
        } else {
            (self.rotation[0], self.rotation[1], self.rotation[2])
        };
        let mut m = translation(tx, ty, tz);
        m = mul(&m, &rotation_xyz(rx, ry, rz));
        m = mul(&m, &scaling(self.scale[0], self.scale[1], self.scale[2]));
        mul(&m, &translation(-0.5, -0.5, -0.5))
    }
}

fn asset_json(rel: &str) -> Option<Json> {
    let bytes = crate::assets::read(rel)?;
    serde_json::from_slice(&bytes).ok()
}

fn strip_ns(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn load_model(id: &str) -> Option<Rc<Model>> {
    let id = strip_ns(id).to_string();
    if let Some(model) = MODELS.with(|cache| cache.borrow().get(&id).cloned()) {
        return Some(model);
    }
    let json = asset_json(&format!("minecraft/models/{id}.json"))?;
    let parent = json.get("parent").and_then(Json::as_str).map(strip_ns).map(str::to_string);
    let parent_model = parent.as_deref().and_then(|parent| {
        if parent == "builtin/generated" {
            None
        } else {
            load_model(parent)
        }
    });
    let generated = parent.as_deref() == Some("builtin/generated")
        || parent_model.as_ref().map(|model| model.generated).unwrap_or(false);

    let mut textures = parent_model.as_ref().map(|model| model.textures.clone()).unwrap_or_default();
    if let Some(map) = json.get("textures").and_then(Json::as_object) {
        for (key, value) in map {
            let resolved = match value {
                Json::String(text) => text.clone(),
                other => other
                    .get("sprite")
                    .and_then(Json::as_str)
                    .map(str::to_string)
                    .unwrap_or_default(),
            };
            if !resolved.is_empty() {
                textures.insert(key.clone(), resolved);
            }
        }
    }

    let display_gui = json
        .pointer("/display/gui")
        .and_then(parse_transform)
        .or_else(|| parent_model.as_ref().and_then(|model| model.display_gui));
    let mut displays = parent_model.as_ref().map(|model| model.displays.clone()).unwrap_or_default();
    if let Some(map) = json.get("display").and_then(Json::as_object) {
        for (context, value) in map {
            if let Some(display) = parse_display(value) {
                displays.insert(context.clone(), display);
            }
        }
    }
    let gui_light_front = match json.get("gui_light").and_then(Json::as_str) {
        Some("front") => true,
        Some(_) => false,
        None => parent_model.as_ref().map(|model| model.gui_light_front).unwrap_or(false),
    };

    let elements = match json.get("elements").and_then(Json::as_array) {
        Some(list) => list.iter().filter_map(parse_element).collect(),
        None => parent_model.as_ref().map(|model| clone_elements(&model.elements)).unwrap_or_default(),
    };

    let model = Rc::new(Model { elements, textures, display_gui, displays, gui_light_front, generated });
    MODELS.with(|cache| cache.borrow_mut().insert(id, model.clone()));
    Some(model)
}

fn parse_display(value: &Json) -> Option<DisplayTransform> {
    let rotation = value
        .get("rotation")
        .and_then(Json::as_array)
        .map(|list| {
            [
                list.first().and_then(Json::as_f64).unwrap_or(0.0) as f32,
                list.get(1).and_then(Json::as_f64).unwrap_or(0.0) as f32,
                list.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32,
            ]
        })
        .unwrap_or([0.0; 3]);
    let translation = value
        .get("translation")
        .and_then(Json::as_array)
        .map(|list| {
            [
                (list.first().and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0).clamp(-5.0, 5.0),
                (list.get(1).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0).clamp(-5.0, 5.0),
                (list.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0).clamp(-5.0, 5.0),
            ]
        })
        .unwrap_or([0.0; 3]);
    let scale = value
        .get("scale")
        .and_then(Json::as_array)
        .map(|list| {
            [
                (list.first().and_then(Json::as_f64).unwrap_or(1.0) as f32).clamp(-4.0, 4.0),
                (list.get(1).and_then(Json::as_f64).unwrap_or(1.0) as f32).clamp(-4.0, 4.0),
                (list.get(2).and_then(Json::as_f64).unwrap_or(1.0) as f32).clamp(-4.0, 4.0),
            ]
        })
        .unwrap_or([1.0; 3]);
    Some(DisplayTransform { rotation, translation, scale })
}

fn clone_elements(elements: &[Element]) -> Vec<Element> {
    elements
        .iter()
        .map(|element| Element {
            from: element.from,
            to: element.to,
            rotation: element.rotation.as_ref().map(|(value, origin, rescale)| (match value {
                ElementRotation::Axis { axis, angle } => ElementRotation::Axis { axis: *axis, angle: *angle },
                ElementRotation::Euler { x, y, z } => ElementRotation::Euler { x: *x, y: *y, z: *z },
            }, *origin, *rescale)),
            faces: element
                .faces
                .iter()
                .map(|face| ElementFace {
                    face: face.face,
                    texture: face.texture.clone(),
                    uv: face.uv,
                    rotation: face.rotation,
                    tint: face.tint,
                })
                .collect(),
            shade_override: element.shade_override,
        })
        .collect()
}

fn parse_transform(value: &Json) -> Option<Mat4> {
    let rotation = value.get("rotation").and_then(Json::as_array)?;
    let rotation = [
        rotation.first()?.as_f64()? as f32,
        rotation.get(1)?.as_f64()? as f32,
        rotation.get(2)?.as_f64()? as f32,
    ];
    let translation_vec = value
        .get("translation")
        .and_then(Json::as_array)
        .map(|list| {
            [
                list.first().and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0,
                list.get(1).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0,
                list.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32 / 16.0,
            ]
        })
        .unwrap_or([0.0; 3]);
    let translation_vec = translation_vec.map(|value| value.clamp(-5.0, 5.0));
    let scale = value
        .get("scale")
        .and_then(Json::as_array)
        .map(|list| {
            [
                list.first().and_then(Json::as_f64).unwrap_or(1.0) as f32,
                list.get(1).and_then(Json::as_f64).unwrap_or(1.0) as f32,
                list.get(2).and_then(Json::as_f64).unwrap_or(1.0) as f32,
            ]
        })
        .unwrap_or([1.0; 3]);
    let scale = scale.map(|value| value.clamp(-4.0, 4.0));
    let mut m = translation(translation_vec[0], translation_vec[1], translation_vec[2]);
    m = mul(&m, &rotation_xyz(rotation[0], rotation[1], rotation[2]));
    m = mul(&m, &scaling(scale[0], scale[1], scale[2]));
    Some(mul(&m, &translation(-0.5, -0.5, -0.5)))
}

fn parse_element(value: &Json) -> Option<Element> {
    let from = vec3(value.get("from")?)?;
    let to = vec3(value.get("to")?)?;
    let rotation = value.get("rotation").and_then(|rotation| {
        let origin = vec3(rotation.get("origin")?)?;
        let origin = [origin[0] / 16.0, origin[1] / 16.0, origin[2] / 16.0];
        let rescale = rotation.get("rescale").and_then(Json::as_bool).unwrap_or(false);
        if rotation.get("axis").is_some() {
            let angle = rotation.get("angle").and_then(Json::as_f64)? as f32;
            let axis = match rotation.get("axis").and_then(Json::as_str).unwrap_or("y") {
                "x" => [1.0, 0.0, 0.0],
                "z" => [0.0, 0.0, 1.0],
                _ => [0.0, 1.0, 0.0],
            };
            Some((ElementRotation::Axis { axis, angle }, origin, rescale))
        } else {
            let x = rotation.get("x").and_then(Json::as_f64).unwrap_or(0.0) as f32;
            let y = rotation.get("y").and_then(Json::as_f64).unwrap_or(0.0) as f32;
            let z = rotation.get("z").and_then(Json::as_f64).unwrap_or(0.0) as f32;
            Some((ElementRotation::Euler { x, y, z }, origin, rescale))
        }
    });
    let mut faces = Vec::new();
    if let Some(map) = value.get("faces").and_then(Json::as_object) {
        for (name, face) in map {
            let face_kind = match name.as_str() {
                "down" => Face::Down,
                "up" => Face::Up,
                "north" => Face::North,
                "south" => Face::South,
                "west" => Face::West,
                "east" => Face::East,
                _ => continue,
            };
            let Some(texture) = face.get("texture").and_then(Json::as_str) else { continue };
            let uv = face.get("uv").and_then(Json::as_array).and_then(|uv| {
                Some([uv.first()?.as_f64()? as f32, uv.get(1)?.as_f64()? as f32, uv.get(2)?.as_f64()? as f32, uv.get(3)?.as_f64()? as f32])
            });
            faces.push(ElementFace {
                face: face_kind,
                texture: texture.to_string(),
                uv,
                rotation: face.get("rotation").and_then(Json::as_f64).unwrap_or(0.0) as u8,
                tint: face.get("tintindex").and_then(Json::as_i64).unwrap_or(-1) as i32,
            });
        }
    }
    let shade_override = value
        .get("shade_direction_override")
        .and_then(Json::as_str)
        .and_then(|name| match name {
            "down" => Some([0.0, -1.0, 0.0]),
            "up" => Some([0.0, 1.0, 0.0]),
            "north" => Some([0.0, 0.0, -1.0]),
            "south" => Some([0.0, 0.0, 1.0]),
            "west" => Some([-1.0, 0.0, 0.0]),
            "east" => Some([1.0, 0.0, 0.0]),
            _ => None,
        });
    Some(Element {
        from: [from[0] / 16.0, from[1] / 16.0, from[2] / 16.0],
        to: [to[0] / 16.0, to[1] / 16.0, to[2] / 16.0],
        rotation,
        faces,
        shade_override,
    })
}

fn vec3(value: &Json) -> Option<[f32; 3]> {
    let list = value.as_array()?;
    Some([
        list.first()?.as_f64()? as f32,
        list.get(1)?.as_f64()? as f32,
        list.get(2)?.as_f64()? as f32,
    ])
}

fn resolve_texture(model: &Model, reference: &str) -> Option<String> {
    let mut current = reference;
    for _ in 0..8 {
        // 26.3 允许不带 `#` 的贴图槽引用（如 heavy_core / bamboo_large_leaves）。
        let key = current.strip_prefix('#').unwrap_or(current);
        let value = model.textures.get(key)?;
        if value.starts_with('#') || model.textures.contains_key(value.as_str()) {
            current = value;
            continue;
        }
        return Some(strip_ns(value).to_string());
    }
    None
}

/// 取贴图的当前帧：动画贴图按 20fps 取帧（`interpolate` 时线性混合两帧），静态贴图原样返回。
fn load_texture(path: &str) -> Option<Rc<Sprite>> {
    if let Some(animation) = animation(path) {
        RENDER_ANIMATED.with(|cell| {
            if let Some(list) = cell.borrow_mut().as_mut() {
                if !list.iter().any(|item| item == path) {
                    list.push(path.to_string());
                }
            }
        });
        return animation_frame(path, &animation, RENDER_TICK.with(Cell::get));
    }
    texture(path)
}

/// 原始贴图（动画贴图为整条竖帧）。
fn texture(path: &str) -> Option<Rc<Sprite>> {
    let key = path.to_string();
    if let Some(cached) = TEXTURES.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let sprite = sprite::load(&format!("{path}.png"));
    TEXTURES.with(|cache| cache.borrow_mut().insert(key, sprite.clone()));
    sprite
}

fn animation(path: &str) -> Option<Rc<Animation>> {
    if let Some(cached) = ANIMATIONS.with(|cache| cache.borrow().get(path).cloned()) {
        return cached;
    }
    let parsed = parse_animation(path);
    ANIMATIONS.with(|cache| cache.borrow_mut().insert(path.to_string(), parsed.clone()));
    parsed
}

fn parse_animation(path: &str) -> Option<Rc<Animation>> {
    let bytes = crate::assets::read(&format!("minecraft/textures/{path}.png.mcmeta"))?;
    let json: Json = serde_json::from_slice(&bytes).ok()?;
    let animation = json.get("animation")?;
    let sprite = texture(path)?;
    let frame_width = animation.get("width").and_then(Json::as_u64).map(|value| value as u32).unwrap_or(sprite.width);
    let frame_height = animation
        .get("height")
        .and_then(Json::as_u64)
        .map(|value| value as u32)
        .unwrap_or_else(|| sprite.width.min(sprite.height));
    let frame_width = frame_width.min(sprite.width).max(1);
    let frame_height = frame_height.min(sprite.height).max(1);
    let frame_count = (sprite.height / frame_height).max(1);
    let frametime = animation.get("frametime").and_then(Json::as_u64).unwrap_or(1).max(1) as u32;
    let interpolate = animation.get("interpolate").and_then(Json::as_bool).unwrap_or(false);
    let frames: Vec<(u32, u32)> = match animation.get("frames").and_then(Json::as_array) {
        Some(list) => list
            .iter()
            .filter_map(|entry| match entry {
                Json::Number(number) => Some((number.as_u64()? as u32 % frame_count, frametime)),
                Json::Object(_) => Some((
                    entry.get("index").and_then(Json::as_u64)? as u32 % frame_count,
                    entry.get("time").and_then(Json::as_u64).unwrap_or(frametime as u64).max(1) as u32,
                )),
                _ => None,
            })
            .collect(),
        None => (0..frame_count).map(|index| (index, frametime)).collect(),
    };
    if frames.is_empty() {
        return None;
    }
    Some(Rc::new(Animation {
        frame_width,
        frame_height,
        frames,
        interpolate,
        start_tick: animation_tick(),
    }))
}

/// 按原版 `AnimationState` 的规则取当前帧；插值时线性混合相邻两帧。
fn animation_frame(path: &str, animation: &Animation, tick: u64) -> Option<Rc<Sprite>> {
    let total: u32 = animation.frames.iter().map(|(_, time)| *time).sum();
    if total == 0 {
        return frame_sprite(path, animation, animation.frames[0].0);
    }
    let mut position = (tick.saturating_sub(animation.start_tick) % total as u64) as u32;
    let mut index = 0usize;
    while index + 1 < animation.frames.len() && position >= animation.frames[index].1 {
        position -= animation.frames[index].1;
        index += 1;
    }
    let (frame, time) = animation.frames[index];
    if !animation.interpolate {
        return frame_sprite(path, animation, frame);
    }
    let next = animation.frames[(index + 1) % animation.frames.len()].0;
    let blend = position as f32 / time.max(1) as f32;
    let first = frame_sprite(path, animation, frame)?;
    let second = frame_sprite(path, animation, next)?;
    Some(Rc::new(blend_sprites(&first, &second, blend)))
}

fn frame_sprite(path: &str, animation: &Animation, frame: u32) -> Option<Rc<Sprite>> {
    let key = (path.to_string(), frame);
    if let Some(cached) = FRAMES.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(cached);
    }
    let sprite = texture(path)?;
    let (width, height) = (animation.frame_width, animation.frame_height);
    let rows = (sprite.height / height).max(1);
    let frame = frame.min(rows - 1);
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for row in 0..height {
        let start = ((frame * height + row) * sprite.width) as usize;
        pixels.extend_from_slice(&sprite.pixels[start..start + width as usize]);
    }
    let sprite = Rc::new(Sprite { width, height, pixels });
    FRAMES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 1024 {
            cache.clear();
        }
        cache.insert(key, sprite.clone());
    });
    Some(sprite)
}

/// 两帧线性混合（原版 `animate_sprite_interpolate` 的 CPU 等价实现）。
fn blend_sprites(first: &Sprite, second: &Sprite, blend: f32) -> Sprite {
    let blend = blend.clamp(0.0, 1.0);
    let mut pixels = Vec::with_capacity(first.pixels.len());
    for (a, b) in first.pixels.iter().zip(second.pixels.iter()) {
        let mix = |shift: u32| -> u32 {
            let a = ((a >> shift) & 0xff) as f32;
            let b = ((b >> shift) & 0xff) as f32;
            ((a + (b - a) * blend).round() as u32).min(255)
        };
        pixels.push((mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | mix(0));
    }
    Sprite {
        width: first.width,
        height: first.height,
        pixels,
    }
}

// ---------- 物品定义解析 ----------

struct Plan {
    model: String,
    local: Mat4,
    tints: Vec<u32>,
}

pub fn node_transform(node: &Json) -> Mat4 {
    // Transformation: T · R(left_rotation) · S · R(right_rotation)
    let Some(value) = node.get("transformation") else { return identity() };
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
    let Some([x, y, z, w]) = q else { return identity() };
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

fn resolve_node(node: &Json, inherited: Mat4, stack: &Stack, out: &mut Vec<Plan>, depth: u32, context: &str) {
    if depth > 12 {
        return;
    }
    let local = mul(&inherited, &node_transform(node));
    let kind = node.get("type").and_then(Json::as_str).unwrap_or("");
    match kind {
        "minecraft:model" => {
            if let Some(model) = node.get("model").and_then(Json::as_str) {
                out.push(Plan { model: model.to_string(), local, tints: tint_colors(node, stack) });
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
                        let threshold = entry.get("threshold").and_then(Json::as_f64).unwrap_or(0.0);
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
                out.push(Plan { model: base.to_string(), local, tints: Vec::new() });
            }
        }
        _ => {}
    }
}

fn case_matches(when: Option<&Json>, value: &str) -> bool {
    match when {
        Some(Json::String(text)) => text == value,
        Some(Json::Array(list)) => list.iter().any(|item| item.as_str() == Some(value)),
        _ => false,
    }
}

fn select_value(property: &str, node: &Json, stack: &Stack, context: &str) -> Option<String> {
    match property {
        // 26.3 的矛/三叉戟等按显示上下文切换模型（手持用 *_in_hand），不能写死 gui。
        "minecraft:display_context" => Some(context.to_string()),
        // 独立窗口按原版主世界处理：时钟等模型取 overworld 分支。
        "minecraft:context_dimension" => Some("minecraft:overworld".to_string()),
        "minecraft:block_state" => {
            let key = node.get("block_state_property").and_then(Json::as_str)?;
            stack.block_state.iter().find(|(name, _)| name == key).map(|(_, value)| value.clone())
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
    let (_, month, day) = super::local_date();
    Some(format!("{month:02}-{day:02}"))
}

fn condition_value(property: &str, _node: &Json, stack: &Stack) -> bool {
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

fn range_value(property: &str, _node: &Json, stack: &Stack) -> f32 {
    match property {
        "minecraft:count" => stack.max_stack.max(1) as f32,
        // 原版 `Time` 属性：跟随世界时间（独立窗口用用户本地时间换算）。
        "minecraft:time" => clock_rotation(),
        _ => 0.0,
    }
}

fn tint_colors(node: &Json, stack: &Stack) -> Vec<u32> {
    let Some(list) = node.get("tints").and_then(Json::as_array) else { return Vec::new() };
    list.iter()
        .map(|tint| {
            let kind = tint.get("type").and_then(Json::as_str).unwrap_or("");
            let default = tint.get("default").and_then(Json::as_i64).unwrap_or(0xFFFFFF) as u32 & 0xFFFFFF;
            match kind {
                "minecraft:constant" => tint.get("value").and_then(Json::as_i64).unwrap_or(0xFFFFFF) as u32 & 0xFFFFFF,
                "minecraft:dye" => stack.dyed.map(|color| color as u32 & 0xFFFFFF).unwrap_or(default),
                "minecraft:potion" => stack.potion.map(|color| color as u32 & 0xFFFFFF).unwrap_or(default),
                "minecraft:firework" => stack.firework.map(|color| color as u32 & 0xFFFFFF).unwrap_or(default),
                "minecraft:grass" => GRASS_COLOR,
                _ => default,
            }
        })
        .collect()
}

// ---------- 光栅化 ----------

struct Quad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    normal: [f32; 3],
    texture: Rc<Sprite>,
    tint: u32,
    solid: bool,
    order: u32,
    /// 原版 `addUnculledFace`（挤出侧面）不剔除背面。
    cull: bool,
}

fn render(def: u16, unit: u32) -> Option<Sprite> {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    let item_id = &data.items[stack.item as usize];
    let item_json = match asset_json(&format!("minecraft/items/{}.json", strip_ns(item_id))) {
        Some(json) => json,
        None => {
    
            return None;
        }
    };
    let root = item_json.get("model")?;
    let mut plans = Vec::new();
    resolve_node(root, identity(), stack, &mut plans, 0, "gui");
    if plans.is_empty() {

        return None;
    }

    // 首层的 gui_light 决定整件物品的光照。
    let uses_block_light = {
        let first = &plans[0];
        load_model(&first.model).map(|model| !model.gui_light_front).unwrap_or(false)
    };
    let (light0, light1) = if uses_block_light {
        (LIGHT_3D_0, LIGHT_3D_1)
    } else {
        (LIGHT_FLAT_0, LIGHT_FLAT_1)
    };

    let mut quads: Vec<Quad> = Vec::new();
    let mut order = 0u32;
    for plan in &plans {
        let Some(model) = load_model(&plan.model) else {

            continue;
        };
        let display = model.display_gui.unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
        let matrix = mul(&display, &plan.local);
        let baked = bake(&model, plan.tints.as_slice());
        for mut quad in baked {
            // 顶点：0..1 模型坐标 -> 槽位像素坐标
            let mut screen = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let p = transform_point(&matrix, quad.positions[index]);
                screen[index] = [16.0 * unit as f32 * (0.5 + p[0]), 16.0 * unit as f32 * (0.5 - p[1]), 16.0 * unit as f32 * p[2]];
            }
            // 法线：先按模型/显示变换得到法线，再由图集外层 scale(S,-S,S) 翻转 Y（顺序不能反）。
            let transformed = normal_of(&matrix, quad.normal);
            let n = [transformed[0], -transformed[1], transformed[2]];
            let shade = ((dot(light0, n).max(0.0) + dot(light1, n).max(0.0)) * 0.6 + 0.4).min(1.0);
            let tint = quad.tint & 0xFFFFFF;
            let r = ((tint >> 16 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
            let g = ((tint >> 8 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
            let b = ((tint & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
            quad.tint = (r << 16) | (g << 8) | b;
            quad.positions = screen;
            quad.order = order;
            order += 1;
            quads.push(quad);
        }
    }
    finish_quads(quads, unit)
}

fn finish_quads(quads: Vec<Quad>, unit: u32) -> Option<Sprite> {
    if quads.is_empty() {
        return None;
    }
    let size = (16 * unit) as usize;
    let mut pixels = vec![0u32; size * size];
    // 原版深度缓冲清 0，但正交投影把 z_view 映射为 (z/1000+1)/2，因此等价于初始 -∞。
    let mut depth = vec![f32::NEG_INFINITY; size * size];

    let mut solid: Vec<&Quad> = quads.iter().filter(|quad| quad.solid).collect();
    let mut translucent: Vec<&Quad> = quads.iter().filter(|quad| !quad.solid).collect();
    // 半透明按深度远到近（z 从小到大），同深度保持原始顺序。
    translucent.sort_by(|a, b| {
        let az = a.positions.iter().map(|p| p[2]).sum::<f32>();
        let bz = b.positions.iter().map(|p| p[2]).sum::<f32>();
        az.partial_cmp(&bz).unwrap_or(std::cmp::Ordering::Equal).then(a.order.cmp(&b.order))
    });
    solid.sort_by_key(|quad| quad.order);
    for quad in solid.into_iter().chain(translucent) {
        rasterize(quad, &mut pixels, &mut depth, size, !quad.solid);
    }
    Some(Sprite { width: size as u32, height: size as u32, pixels })
}

fn render_special(variants: &[super::special::Variant], stack: &Stack, unit: u32) -> Option<Sprite> {
    let variant = super::special::select(variants, stack)?;
    let (light0, light1) = if variant.lighting {
        (LIGHT_3D_0, LIGHT_3D_1)
    } else {
        (LIGHT_FLAT_0, LIGHT_FLAT_1)
    };
    let scale = unit as f32;
    let mut quads: Vec<Quad> = Vec::new();
    let mut order = 0u32;
    for layer in &variant.layers {
        let Some(texture) = load_texture(&layer.texture) else { continue };
        let translucent = sprite_translucent(&texture);
        for source in &layer.quads {
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let point = transform_point(&variant.matrix, source.positions[index]);
                positions[index] = [point[0] * scale, point[1] * scale, point[2] * scale];
            }
            // guiMatrix 已经包含外层 scale(16,-16,16)，等价于完整 modelview，直接取逆转置法线。
            let normal = normal_of(&variant.matrix, source.normal);
            let shade = ((dot(light0, normal).max(0.0) + dot(light1, normal).max(0.0)) * 0.6 + 0.4).min(1.0);
            let tint = if layer.tint == 0 { 0xFFFFFF } else { layer.tint };
            let r = ((tint >> 16 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
            let g = ((tint >> 8 & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
            let b = ((tint & 0xff) as f32 / 255.0 * shade * 255.0).round() as u32;
            quads.push(Quad {
                positions,
                uvs: source.uvs,
                normal,
                texture: texture.clone(),
                tint: (r << 16) | (g << 8) | b,
                solid: !translucent,
                order,
                cull: true,
            });
            order += 1;
        }
    }
    finish_quads(quads, unit)
}


fn bake(model: &Model, tints: &[u32]) -> Vec<Quad> {
    if model.generated {
        return bake_generated(model, tints);
    }
    bake_elements(model, tints)
}

fn tint_of(tints: &[u32], index: i32) -> u32 {
    if index >= 0 {
        tints.get(index as usize).copied().unwrap_or(0xFFFFFF)
    } else {
        0xFFFFFF
    }
}

fn bake_generated(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    for layer in 0..8 {
        let key = format!("layer{layer}");
        let Some(texture) = model.textures.get(&key) else { break };
        let Some(sprite) = load_texture(strip_ns(texture)) else { continue };
        let translucent = sprite_translucent(&sprite);
        let tint = tint_of(tints, layer as i32);
        // 正面（SOUTH）
        quads.push(Quad {
            positions: [[0.0, 1.0, 0.53125], [0.0, 0.0, 0.53125], [1.0, 0.0, 0.53125], [1.0, 1.0, 0.53125]],
            uvs: [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            normal: [0.0, 0.0, 1.0],
            texture: sprite.clone(),
            tint,
            solid: !translucent,
            order: 0,
            cull: true,
        });
        // 背面（NORTH）
        quads.push(Quad {
            positions: [[1.0, 1.0, 0.46875], [1.0, 0.0, 0.46875], [0.0, 0.0, 0.46875], [0.0, 1.0, 0.46875]],
            uvs: [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
            normal: [0.0, 0.0, -1.0],
            texture: sprite,
            tint,
            solid: !translucent,
            order: 0,
            cull: true,
        });
    }
    quads
}

/// 原版 `ItemModelGenerator.bakeSideFaces`：给 generated 物品沿不透明像素边界挤出侧面。
fn generated_side_quads(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    let (z0, z1) = (7.5 / 16.0, 8.5 / 16.0);
    for layer in 0..8 {
        let key = format!("layer{layer}");
        let Some(texture) = model.textures.get(&key) else { break };
        let Some(sprite) = load_texture(strip_ns(texture)) else { continue };
        let translucent = sprite_translucent(&sprite);
        let tint = tint_of(tints, layer as i32);
        let (width, height) = (sprite.width, sprite.height);
        if width == 0 || height == 0 {
            continue;
        }
        let opaque = |x: i32, y: i32| -> bool {
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                return false;
            }
            sprite.pixels[(y as u32 * width + x as u32) as usize] >> 24 >= 26
        };
        let (wf, hf) = (width as f32, height as f32);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if !opaque(x, y) {
                    continue;
                }
                let px0 = x as f32 / wf;
                let px1 = (x as f32 + 1.0) / wf;
                let py_top = 1.0 - y as f32 / hf;
                let py_bot = 1.0 - (y as f32 + 1.0) / hf;
                let u0 = (x as f32 + 0.1) / wf;
                let u1 = (x as f32 + 0.9) / wf;
                let v0h = (y as f32 + 0.1) / hf;
                let v1h = (y as f32 + 0.9) / hf;
                let v0v = (y as f32 + 0.9) / hf;
                let v1v = (y as f32 + 0.1) / hf;
                let mut push = |positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], normal: [f32; 3]| {
                    quads.push(Quad {
                        positions,
                        uvs,
                        normal,
                        texture: sprite.clone(),
                        tint,
                        solid: !translucent,
                        order: 0,
                        cull: false,
                    });
                };
                if !opaque(x, y - 1) {
                    push(
                        [[px0, py_top, z0], [px1, py_top, z0], [px1, py_top, z1], [px0, py_top, z1]],
                        [[u0, v0h], [u1, v0h], [u1, v1h], [u0, v1h]],
                        [0.0, 1.0, 0.0],
                    );
                }
                if !opaque(x, y + 1) {
                    push(
                        [[px0, py_bot, z0], [px1, py_bot, z0], [px1, py_bot, z1], [px0, py_bot, z1]],
                        [[u0, v0h], [u1, v0h], [u1, v1h], [u0, v1h]],
                        [0.0, -1.0, 0.0],
                    );
                }
                if !opaque(x - 1, y) {
                    push(
                        [[px0, py_bot, z0], [px0, py_bot, z1], [px0, py_top, z1], [px0, py_top, z0]],
                        [[u0, v0v], [u1, v0v], [u1, v1v], [u0, v1v]],
                        [-1.0, 0.0, 0.0],
                    );
                }
                if !opaque(x + 1, y) {
                    push(
                        [[px1, py_bot, z0], [px1, py_bot, z1], [px1, py_top, z1], [px1, py_top, z0]],
                        [[u0, v0v], [u1, v0v], [u1, v1v], [u0, v1v]],
                        [1.0, 0.0, 0.0],
                    );
                }
            }
        }
    }
    quads
}

fn bake_elements(model: &Model, tints: &[u32]) -> Vec<Quad> {
    let mut quads = Vec::new();
    for element in &model.elements {
        let rotation = element.rotation.as_ref().map(element_rotation_matrix);
        for face in &element.faces {
            let Some(texture_name) = resolve_texture(model, &face.texture) else { continue };
            let Some(sprite) = load_texture(&texture_name) else { continue };
            let mut vertices = face_vertices(face.face, element.from, element.to);
            let mut normal = face.face.normal();
            if let Some(matrix) = &rotation {
                for vertex in &mut vertices {
                    *vertex = transform_point(matrix, *vertex);
                }
                normal = normal_of(matrix, normal);
            }
            if let Some(override_dir) = element.shade_override {
                // 原版 shade_direction_override：光照法线用指定方向（不随元素旋转）。
                normal = override_dir;
            }
            let uv = face.uv.unwrap_or_else(|| default_uv(face.face, element.from, element.to));
            let shift = (face.rotation as usize / 90) % 4;
            let mut uvs = [[0.0f32; 2]; 4];
            for index in 0..4 {
                let rotated = (index + shift) % 4;
                let u = if rotated == 0 || rotated == 1 { uv[0] } else { uv[2] };
                let v = if rotated == 0 || rotated == 3 { uv[1] } else { uv[3] };
                uvs[index] = [u / 16.0, v / 16.0];
            }
            let translucent = sprite_translucent(&sprite);
            quads.push(Quad {
                positions: vertices,
                uvs,
                normal,
                texture: sprite,
                tint: tint_of(tints, face.tint),
                solid: !translucent,
                order: 0,
                cull: true,
            });
        }
    }
    quads
}

fn element_rotation_matrix(rotation: &(ElementRotation, [f32; 3], bool)) -> Mat4 {
    let (value, origin, rescale) = rotation;
    let mut r = match value {
        ElementRotation::Axis { axis, angle } => axis_rotation(*axis, *angle),
        ElementRotation::Euler { x, y, z } => {
            // CuboidRotation.EulerXYZRotation -> Matrix4f.rotationZYX(z, y, x) = Rz * Ry * Rx
            let rz = rotation_xyz(0.0, 0.0, *z);
            let ry = rotation_xyz(0.0, *y, 0.0);
            let rx = rotation_xyz(*x, 0.0, 0.0);
            mul(&mul(&rz, &ry), &rx)
        }
    };
    if *rescale {
        // 按原版 CuboidRotation.computeRescale：对每个坐标轴单位向量求 1/max(分量)，缩放矩阵列。
        let mut factors = [1.0f32; 3];
        for (axis_index, unit) in [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].iter().enumerate() {
            let transformed = [
                r[0][0] * unit[0] + r[0][1] * unit[1] + r[0][2] * unit[2],
                r[1][0] * unit[0] + r[1][1] * unit[1] + r[1][2] * unit[2],
                r[2][0] * unit[0] + r[2][1] * unit[1] + r[2][2] * unit[2],
            ];
            let max = transformed[0].abs().max(transformed[1].abs()).max(transformed[2].abs()).max(1e-6);
            factors[axis_index] = 1.0 / max;
        }
        for row in 0..3 {
            for column in 0..3 {
                r[row][column] *= factors[column];
            }
        }
    }
    let back = translation(origin[0], origin[1], origin[2]);
    let forth = translation(-origin[0], -origin[1], -origin[2]);
    mul(&mul(&back, &r), &forth)
}

fn face_vertices(face: Face, from: [f32; 3], to: [f32; 3]) -> [[f32; 3]; 4] {
    let [x1, y1, z1] = from;
    let [x2, y2, z2] = to;
    match face {
        Face::Down => [[x1, y1, z2], [x1, y1, z1], [x2, y1, z1], [x2, y1, z2]],
        Face::Up => [[x1, y2, z1], [x1, y2, z2], [x2, y2, z2], [x2, y2, z1]],
        Face::North => [[x2, y2, z1], [x2, y1, z1], [x1, y1, z1], [x1, y2, z1]],
        Face::South => [[x1, y2, z2], [x1, y1, z2], [x2, y1, z2], [x2, y2, z2]],
        Face::West => [[x1, y2, z1], [x1, y1, z1], [x1, y1, z2], [x1, y2, z2]],
        Face::East => [[x2, y2, z2], [x2, y1, z2], [x2, y1, z1], [x2, y2, z1]],
    }
}

fn default_uv(face: Face, from: [f32; 3], to: [f32; 3]) -> [f32; 4] {
    let [x1, y1, z1] = [from[0] * 16.0, from[1] * 16.0, from[2] * 16.0];
    let [x2, y2, z2] = [to[0] * 16.0, to[1] * 16.0, to[2] * 16.0];
    match face {
        Face::Down => [x1, 16.0 - z2, x2, 16.0 - z1],
        Face::Up => [x1, z1, x2, z2],
        Face::North => [16.0 - x2, 16.0 - y2, 16.0 - x1, 16.0 - y1],
        Face::South => [x1, 16.0 - y2, x2, 16.0 - y1],
        Face::West => [z1, 16.0 - y2, z2, 16.0 - y1],
        Face::East => [16.0 - z2, 16.0 - y2, 16.0 - z1, 16.0 - y1],
    }
}

fn sprite_translucent(sprite: &Sprite) -> bool {
    // 半透明判定：物品纹理基本是二值 alpha，只有玻璃等少量纹理存在中间 alpha。
    sprite.pixels.iter().any(|pixel| {
        let alpha = pixel >> 24;
        alpha > 0 && alpha < 255
    })
}

fn rasterize(quad: &Quad, pixels: &mut [u32], depth: &mut [f32], size: usize, blend: bool) {
    let triangles = [[0usize, 1, 2], [0, 2, 3]];
    for triangle in triangles {
        let a = quad.positions[triangle[0]];
        let b = quad.positions[triangle[1]];
        let c = quad.positions[triangle[2]];
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let max_x = (a[0].max(b[0]).max(c[0]).ceil() as usize).min(size);
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let max_y = (a[1].max(b[1]).max(c[1]).ceil() as usize).min(size);
        if min_x >= max_x || min_y >= max_y {
            continue;
        }
        let area = edge(a, b, c);
        // 背面剔除：原版四边形自外侧看为逆时针，屏幕 Y 向下时正面面积为负。
        if area >= -1e-4 {
            continue;
        }
        for y in min_y..max_y {
            for x in min_x..max_x {
                let point = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
                let w0 = edge(b, c, point) / area;
                let w1 = edge(c, a, point) / area;
                let w2 = edge(a, b, point) / area;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                let index = y * size + x;
                if z < depth[index] {
                    continue;
                }
                let u = w0 * quad.uvs[triangle[0]][0] + w1 * quad.uvs[triangle[1]][0] + w2 * quad.uvs[triangle[2]][0];
                let v = w0 * quad.uvs[triangle[0]][1] + w1 * quad.uvs[triangle[1]][1] + w2 * quad.uvs[triangle[2]][1];
                let sprite = &quad.texture;
                let tex_x = ((u * sprite.width as f32) as i32).clamp(0, sprite.width as i32 - 1) as u32;
                let tex_y = ((v * sprite.height as f32) as i32).clamp(0, sprite.height as i32 - 1) as u32;
                let texel = sprite.pixels[(tex_y * sprite.width + tex_x) as usize];
                let alpha = texel >> 24;
                if alpha < 26 {
                    continue;
                }
                if quad.solid && alpha < 255 && !blend {
                    // cutout 管线保留原 alpha，但最终 blit 用 premultiplied；这里统一预乘。
                }
                let inv = 255.0 / alpha as f32;
                let sr = ((texel >> 16 & 0xff) as f32 * inv * (quad.tint >> 16 & 0xff) as f32 / 255.0).min(255.0) as u32;
                let sg = ((texel >> 8 & 0xff) as f32 * inv * (quad.tint >> 8 & 0xff) as f32 / 255.0).min(255.0) as u32;
                let sb = ((texel & 0xff) as f32 * inv * (quad.tint & 0xff) as f32 / 255.0).min(255.0) as u32;
                let src = (alpha << 24) | (sr * alpha / 255) << 16 | (sg * alpha / 255) << 8 | (sb * alpha / 255);
                if blend {
                    let dst = pixels[index];
                    let inv_a = 255 - alpha;
                    let dr = (dst >> 16 & 0xff) * inv_a / 255;
                    let dg = (dst >> 8 & 0xff) * inv_a / 255;
                    let db = (dst & 0xff) * inv_a / 255;
                    let da = (dst >> 24) * inv_a / 255;
                    pixels[index] = ((alpha + da).min(255) << 24)
                        | (((src >> 16 & 0xff) + dr).min(255) << 16)
                        | (((src >> 8 & 0xff) + dg).min(255) << 8)
                        | (((src & 0xff) + db).min(255));
                } else {
                    pixels[index] = src;
                }
                depth[index] = z;
            }
        }
    }
}

fn edge(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}






























// ---------- special 3D 模型（手持渲染用） ----------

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

fn resolve_special_node(node: &Json, context: &str, stack: &Stack, inherited: Mat4, depth: u32) -> Option<SpecialHeld> {
    if depth > 12 {
        return None;
    }
    let local = mul(&inherited, &node_transform(node));
    match node.get("type").and_then(Json::as_str).unwrap_or("") {
        "minecraft:special" => {
            let base = node.get("base").and_then(Json::as_str)?.to_string();
            let kind = node.pointer("/model/type").and_then(Json::as_str).unwrap_or("").to_string();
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
                .and_then(|cases| cases.iter().find(|case| case_matches(case.get("when"), &value)))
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
    let fallback_context = context.strip_suffix("_lefthand").map(|_| "thirdperson_righthand");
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

#[cfg(test)]
mod tests {
    use super::*;

    fn def(item: &str) -> u16 {
        crate::assets::init_dev_for_tests();
        let data = data::get();
        let item = data.items.iter().position(|id| id == item).expect("item");
        data.stacks.iter().position(|stack| stack.item as usize == item).expect("stack") as u16
    }

    #[test]
    fn clock_frames_follow_day_time() {
        // 原版 0 刻 = 06:00、6000 刻 = 正午、18000 刻 = 午夜。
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
        assert_eq!(select_value("minecraft:context_dimension", &node, stack, "gui").as_deref(), Some("minecraft:overworld"));
        let value = range_value("minecraft:time", &node, stack);
        assert!((0.0..1.0).contains(&value), "time 属性应在 [0,1) 内：{value}");
    }

    #[test]
    fn generated_items_have_extruded_sides() {
        let sword = def("minecraft:diamond_sword");
        let quads = display_quads(sword, "thirdperson_righthand", false).expect("sword quads");
        // 正反面 + 沿不透明像素边界挤出的侧面（原版 ItemModelGenerator.bakeSideFaces）。
        assert!(quads.len() > 2, "generated 物品应有挤出侧面，实际 {} 个四边形", quads.len());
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
}
