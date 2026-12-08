//! 创造物品栏图标：把物品模型光栅化为 16*guiScale 的位图。
//! 物品模型按 `items/*.json` 与 `models/**` 解析；`special` 模型用导出的烘焙数据渲染。

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::Value as Json;

use crate::hud::creative::data::{self, Stack};
use crate::hud::geom::{dot, identity, mul, normal_of, transform_point, translation, Mat4};
use crate::hud::resource::{json as asset_json, strip_ns};
use crate::hud::sprite::{self, Sprite};

mod atlas;
mod clock;
mod compass;
mod glint;
mod held;
mod model;

mod texture;

pub use compass::icon_angled;
pub use glint::{glint, glint_file, glint_frame, glint_item};
pub use held::{display_matrix, special_held_model, SpecialHeld};

use clock::{clock_frame, clock_rotation};
use texture::load_texture;

use model::{
    bake, case_matches, condition_value, load_model, node_transform, resolve_node, select_value,
    sprite_translucent, Model, Quad,
};
pub use model::{display_icon, display_quads};

const LIGHT_3D_0: [f32; 3] = [-0.9334393, -0.26269475, -0.24430019];
const LIGHT_3D_1: [f32; 3] = [-0.10357138, -0.9766069, 0.18844645];
const LIGHT_FLAT_0: [f32; 3] = [-0.22251903, -0.17149864, 0.9597258];
const LIGHT_FLAT_1: [f32; 3] = [-0.21501216, -0.97182536, 0.09656782];
const GRASS_COLOR: u32 = 0x91BD59;
/// 基础图标缓存上限（每项 16*unit 见方），超过后整批释放。
const ICON_CACHE_LIMIT: usize = 800;
const GLINT_STEP_MS: u64 = 16;
const ANIMATION_STEP_MS: u64 = 50;
const GLINT_ALPHA: u32 = (0.75 * 255.0) as u32;
/// 图集 stitching 的 padding（mipLevel=0 → 1px）：精灵像素从 (x+1, y+1) 开始。
const ITEM_ATLAS_PADDING: f64 = 1.0;
const ITEM_SPRITE: f64 = 16.0;

type IconMap = HashMap<(u16, u32, u32), Option<Rc<Sprite>>>;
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
    static CLOCK: RefCell<ClockState> = const { RefCell::new(ClockState::new()) };
    static GLINT_TEXTURE: RefCell<Option<Rc<Sprite>>> = const { RefCell::new(None) };
    /// (unit, 动画帧, 精灵图集 x, y) -> 加色叠加层；同一贴图的所有附魔物品共用。
    static GLINT_OVERLAYS: RefCell<HashMap<GlintOverlayKey, Rc<GlintOverlay>>> = RefCell::new(HashMap::new());
    /// (基础图标指针, unit, 精灵图集 x, y) -> (缓存代次, 动画帧, 合成结果)。
    static GLINT_ICONS: RefCell<HashMap<GlintIconKey, GlintIconValue>> = RefCell::new(HashMap::new());
    static COMPASS_ICONS: RefCell<HashMap<(u16, u32, u8), Option<Rc<Sprite>>>> = RefCell::new(HashMap::new());
}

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

struct ClockState {
    rotation: f32,
    delta: f32,
    last_tick: i64,
}

impl ClockState {
    const fn new() -> ClockState {
        ClockState {
            rotation: 0.0,
            delta: 0.0,
            last_tick: i64::MIN,
        }
    }
}

pub fn icon(def: u16, unit: u32) -> Option<Rc<Sprite>> {
    icon_look(def, unit, 0)
}

/// `look` 非零时按 (look-1) 的 RGB 覆盖染料与烟花颜色，用于染色护甲等派生组件
pub fn icon_look(def: u16, unit: u32, look: u32) -> Option<Rc<Sprite>> {
    let key = (def, unit, look);
    if look == 0 {
        if let Some(token) = dynamic_token(def) {
            let dynamic_key = (def, unit);
            if let Some((cached_token, sprite)) =
                DYNAMIC_ICONS.with(|cache| cache.borrow().get(&dynamic_key).cloned())
            {
                if cached_token == token {
                    return sprite;
                }
            }
            let rendered = render_icon(def, unit, animation_tick(), 0).map(Rc::new);
            DYNAMIC_ICONS.with(|cache| {
                let mut cache = cache.borrow_mut();
                if cache.len() > 64 {
                    cache.clear();
                }
                cache.insert(dynamic_key, (token, rendered.clone()));
            });
            return rendered;
        }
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
    let rendered = render_icon(def, unit, 0, look).map(intern);
    ICONS.with(|cache| cache.borrow_mut().insert(key, rendered.clone()));
    rendered
}

/// 渲染一个物品图标；`tick` 为动画贴图使用的帧时间。
fn render_icon(def: u16, unit: u32, tick: u64, look: u32) -> Option<Sprite> {
    RENDER_TICK.with(|cell| cell.set(tick));
    RENDER_ANIMATED.with(|cell| *cell.borrow_mut() = Some(Vec::new()));
    RENDER_LIVE.with(|cell| cell.set(false));
    let rendered = {
        let data = data::get();
        let mut stack = data.stacks[def as usize].clone();
        if look != 0 {
            let color = (look - 1) as i32;
            stack.dyed = Some(color);
            stack.firework = Some(color);
        }
        let item_id = data.items[stack.item as usize].as_str();
        match crate::hud::creative::special::variants(item_id) {
            Some(variants) => render_special(variants, &stack, unit),
            None => render(unit, &stack),
        }
    };
    let animated = RENDER_ANIMATED
        .with(|cell| cell.borrow_mut().take())
        .unwrap_or_default();
    let live = RENDER_LIVE.with(Cell::get);
    if !animated.is_empty() || live {
        DYNAMIC_DEFS.with(|defs| defs.borrow_mut().insert(def));
    }
    if live {
        LIVE_DEFS.with(|defs| defs.borrow_mut().insert(def));
    }
    rendered
}

/// 图标随时间变化的物品：附魔光效、动态贴图、时钟
pub fn animated(def: u16) -> bool {
    let stack = &data::get().stacks[def as usize];
    stack.glint || dynamic_token(def).is_some()
}

/// 图标随光标方向变化的物品：指南针
pub fn follows_cursor(def: u16) -> bool {
    let data = data::get();
    let stack = &data.stacks[def as usize];
    data.items[stack.item as usize] == "minecraft:compass"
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

/// 把内容完全相同的图标合并成同一个 `Rc`，附魔光效与绘制都能直接复用。
fn intern(sprite: Sprite) -> Rc<Sprite> {
    let hash = sprite_hash(&sprite.pixels);
    if let Some(existing) = ICON_CONTENT.with(|cache| cache.borrow().get(&hash).cloned()) {
        if existing.width == sprite.width
            && existing.height == sprite.height
            && existing.pixels == sprite.pixels
        {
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

fn render(unit: u32, stack: &Stack) -> Option<Sprite> {
    let data = data::get();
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
        load_model(&first.model)
            .map(|model| !model.gui_light_front)
            .unwrap_or(false)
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
        let display = model
            .display_gui
            .unwrap_or_else(|| translation(-0.5, -0.5, -0.5));
        let matrix = mul(&display, &plan.local);
        let baked = bake(&model, plan.tints.as_slice());
        for mut quad in baked {
            // 顶点：0..1 模型坐标 -> 槽位像素坐标
            let mut screen = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let p = transform_point(&matrix, quad.positions[index]);
                screen[index] = [
                    16.0 * unit as f32 * (0.5 + p[0]),
                    16.0 * unit as f32 * (0.5 - p[1]),
                    16.0 * unit as f32 * p[2],
                ];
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
    let mut depth = vec![f32::NEG_INFINITY; size * size];

    let mut solid: Vec<&Quad> = quads.iter().filter(|quad| quad.solid).collect();
    let mut translucent: Vec<&Quad> = quads.iter().filter(|quad| !quad.solid).collect();
    // 半透明按深度远到近（z 从小到大），同深度保持原始顺序。
    translucent.sort_by(|a, b| {
        let az = a.positions.iter().map(|p| p[2]).sum::<f32>();
        let bz = b.positions.iter().map(|p| p[2]).sum::<f32>();
        az.partial_cmp(&bz)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.order.cmp(&b.order))
    });
    solid.sort_by_key(|quad| quad.order);
    for quad in solid.into_iter().chain(translucent) {
        rasterize(quad, &mut pixels, &mut depth, size, !quad.solid);
    }
    Some(Sprite {
        width: size as u32,
        height: size as u32,
        pixels,
    })
}

fn render_special(
    variants: &[crate::hud::creative::special::Variant],
    stack: &Stack,
    unit: u32,
) -> Option<Sprite> {
    let variant = crate::hud::creative::special::select(variants, stack)?;
    let (light0, light1) = if variant.lighting {
        (LIGHT_3D_0, LIGHT_3D_1)
    } else {
        (LIGHT_FLAT_0, LIGHT_FLAT_1)
    };
    let scale = unit as f32;
    let mut quads: Vec<Quad> = Vec::new();
    let mut order = 0u32;
    for layer in &variant.layers {
        let Some(texture) = load_texture(&layer.texture) else {
            continue;
        };
        let translucent = sprite_translucent(&texture);
        for source in &layer.quads {
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let point = transform_point(&variant.matrix, source.positions[index]);
                positions[index] = [point[0] * scale, point[1] * scale, point[2] * scale];
            }
            // guiMatrix 已经包含外层 scale(16,-16,16)，等价于完整 modelview，直接取逆转置法线。
            let normal = normal_of(&variant.matrix, source.normal);
            let shade = ((dot(light0, normal).max(0.0) + dot(light1, normal).max(0.0)) * 0.6 + 0.4)
                .min(1.0);
            let tint = if layer.tint == 0 {
                0xFFFFFF
            } else {
                layer.tint
            };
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
                wall: false,
            });
            order += 1;
        }
    }
    finish_quads(quads, unit)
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
                let u = w0 * quad.uvs[triangle[0]][0]
                    + w1 * quad.uvs[triangle[1]][0]
                    + w2 * quad.uvs[triangle[2]][0];
                let v = w0 * quad.uvs[triangle[0]][1]
                    + w1 * quad.uvs[triangle[1]][1]
                    + w2 * quad.uvs[triangle[2]][1];
                let sprite = &quad.texture;
                let tex_x =
                    ((u * sprite.width as f32) as i32).clamp(0, sprite.width as i32 - 1) as u32;
                let tex_y =
                    ((v * sprite.height as f32) as i32).clamp(0, sprite.height as i32 - 1) as u32;
                let texel = sprite.pixels[(tex_y * sprite.width + tex_x) as usize];
                let alpha = texel >> 24;
                if alpha < 26 {
                    continue;
                }
                if quad.solid && alpha < 255 && !blend {
                    // cutout 管线保留原 alpha，但最终 blit 用 premultiplied；这里统一预乘。
                }
                let inv = 255.0 / alpha as f32;
                let sr = ((texel >> 16 & 0xff) as f32 * inv * (quad.tint >> 16 & 0xff) as f32
                    / 255.0)
                    .min(255.0) as u32;
                let sg = ((texel >> 8 & 0xff) as f32 * inv * (quad.tint >> 8 & 0xff) as f32 / 255.0)
                    .min(255.0) as u32;
                let sb = ((texel & 0xff) as f32 * inv * (quad.tint & 0xff) as f32 / 255.0)
                    .min(255.0) as u32;
                let src = (alpha << 24)
                    | (sr * alpha / 255) << 16
                    | (sg * alpha / 255) << 8
                    | (sb * alpha / 255);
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
