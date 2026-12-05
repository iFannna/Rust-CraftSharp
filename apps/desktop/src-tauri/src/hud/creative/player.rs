//! 生存物品栏页的玩家预览：按 26.3 `InventoryScreen.extractEntityInInventoryFollowsMouse`
//! 的矩阵链与 `AvatarRenderer` 的图层顺序渲染。
//! 皮肤为默认 slim Alex；护甲、鞘翅、手持物、头部物品取自窗口内的物品栏状态。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value as Json;

use super::data;
use super::icons;
use crate::hud::sprite::{self, Sprite};

const SKIN: &str = "entity/player/slim/alex";
/// 与 `PlayerModel.createMesh` / `HumanoidModel.createMesh` 一致（模型像素，1/16 格）。
const MODEL_SCALE: f32 = 0.9375;
const PIP_SCALE_PER_BLOCK: f32 = 20.0;
const EYE_TRANSLATION_Y: f32 = 1.8 * 0.5 + 0.0625;
/// 实体 UI 光照（`light.glsl` 的 ENTITY_IN_UI 两盏方向光）。
const LIGHT_0: Vec3 = Vec3::new(0.2, -1.0, 1.0);
const LIGHT_1: Vec3 = Vec3::new(-0.2, -1.0, 0.0);
/// `CustomHeadLayer` 的骷髅缩放。
const SKULL_SCALE: f32 = 1.1875;
/// 护甲模型纹理尺寸（`LayerDefinition.create(..., 64, 32)`）。
const ARMOR_TEXTURE: (f32, f32) = (64.0, 32.0);

thread_local! {
    static PREVIEW: RefCell<Option<(u32, Key, Rc<Sprite>)>> = const { RefCell::new(None) };
}

/// 预览所依赖的物品栏装备状态（护甲按头/胸/腿/脚顺序）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Equipment {
    pub armor: [Option<u16>; 4],
    pub main_hand: Option<u16>,
    pub offhand: Option<u16>,
}

/// 玩家预览的动画输入：`age` 为 20tps 的游戏刻年龄，`swing` 为挥臂进度 0..1。
#[derive(Clone, Copy, Default)]
pub struct Animation {
    pub age: f32,
    pub swing: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    dx: i32,
    dy: i32,
    body: i32,
    age: i32,
    swing: i32,
    equipment: Equipment,
}

#[derive(Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);

    const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    fn scale(self, factor: f32) -> Vec3 {
        Vec3::new(self.x * factor, self.y * factor, self.z * factor)
    }
}

#[derive(Clone, Copy)]
struct Mat3 {
    m: [f32; 9],
}

impl Mat3 {
    const fn identity() -> Mat3 {
        Mat3 { m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }
    }

    fn mul(self, other: Mat3) -> Mat3 {
        let a = self.m;
        let b = other.m;
        let mut m = [0.0f32; 9];
        for row in 0..3 {
            for column in 0..3 {
                m[row * 3 + column] = a[row * 3] * b[column]
                    + a[row * 3 + 1] * b[3 + column]
                    + a[row * 3 + 2] * b[6 + column];
            }
        }
        Mat3 { m }
    }

    fn apply(self, point: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0] * point.x + self.m[1] * point.y + self.m[2] * point.z,
            self.m[3] * point.x + self.m[4] * point.y + self.m[5] * point.z,
            self.m[6] * point.x + self.m[7] * point.y + self.m[8] * point.z,
        )
    }

    fn rotate_x(radians: f32) -> Mat3 {
        let (s, c) = radians.sin_cos();
        Mat3 { m: [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c] }
    }

    fn rotate_y(radians: f32) -> Mat3 {
        let (s, c) = radians.sin_cos();
        Mat3 { m: [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c] }
    }

    fn rotate_z(radians: f32) -> Mat3 {
        let (s, c) = radians.sin_cos();
        Mat3 { m: [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0] }
    }

    fn scale(factor: f32) -> Mat3 {
        Mat3 { m: [factor, 0.0, 0.0, 0.0, factor, 0.0, 0.0, 0.0, factor] }
    }

    fn scale_xyz(x: f32, y: f32, z: f32) -> Mat3 {
        Mat3 { m: [x, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, z] }
    }

    fn flip_xy() -> Mat3 {
        Mat3 { m: [-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0] }
    }
}

/// 一个待光栅化的四边形；`positions` 已是屏幕坐标。
struct Quad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    shade: f32,
    tint: u32,
    texture: Rc<Sprite>,
    translucent: bool,
    /// 是否按屏幕空间环绕方向做背面剔除（原版物品/实体渲染类型默认剔除背面）。
    cull: bool,
}

struct Cube {
    min: Vec3,
    size: Vec3,
    uv: (f32, f32),
    inflate: f32,
    mirror: bool,
    /// 可见面掩码（按 `cube_faces` 的 push 顺序：bit0 down、1 up、2 west、3 north、4 east、5 south；默认 0x3F）。
    visible: u8,
}

impl Cube {
    const fn new(min: Vec3, size: Vec3, uv: (f32, f32), inflate: f32, mirror: bool) -> Cube {
        Cube { min, size, uv, inflate, mirror, visible: 0x3F }
    }

    /// 只保留指定面（原版 `CubeListBuilder.addBox(..., visibleFaces)`）。
    const fn only(mut self, faces: u8) -> Cube {
        self.visible = faces;
        self
    }
}

struct Part {
    pivot: Vec3,
    rotation: Mat3,
    parent: Option<usize>,
    cubes: Vec<Cube>,
    /// `ModelPart` 的缩放（26.3 `PartPose` 支持每部件缩放，如龙首 0.75）。
    scale: f32,
}

impl Part {
    const fn new(pivot: Vec3, rotation: Mat3, parent: Option<usize>, cubes: Vec<Cube>) -> Part {
        Part { pivot, rotation, parent, cubes, scale: 1.0 }
    }
}


pub fn preview(unit: u32, mouse_gui: (f32, f32), equipment: &Equipment, animation: &Animation) -> Option<Rc<Sprite>> {
    // 原版 InventoryScreen.extractEntityInInventoryFollowsMouse
    let center = (89.0f32, 55.5f32);
    let x_angle = ((center.0 - mouse_gui.0) / 40.0).atan();
    let body_rot = 180.0 + x_angle * 20.0;
    // 预览只在鼠标/角度变化足够明显时重渲染：量化到 2px / 2°，避免每 1px 移动都光栅化。
    let key = Key {
        dx: ((center.0 - mouse_gui.0) / 2.0).round() as i32,
        dy: ((center.1 - mouse_gui.1) / 2.0).round() as i32,
        body: (body_rot / 2.0).round() as i32,
        age: animation.age.round() as i32,
        swing: animation.swing.map(|swing| (swing * 128.0).round() as i32).unwrap_or(-1),
        equipment: *equipment,
    };
    if let Some((cached_unit, cached_key, cached)) = PREVIEW.with(|cell| cell.borrow().clone()) {
        if cached_unit == unit && cached_key == key {
            return Some(cached);
        }
    }
    let sprite = render_preview(unit, mouse_gui, equipment, animation, SKIN)?;
    PREVIEW.with(|cell| *cell.borrow_mut() = Some((unit, key, sprite.clone())));
    Some(sprite)
}

/// 渲染预览帧；`skin_path` 便于测试时替换为与原版截图一致的皮肤做逐像素比对。
fn render_preview(
    unit: u32,
    mouse_gui: (f32, f32),
    equipment: &Equipment,
    animation: &Animation,
    skin_path: &str,
) -> Option<Rc<Sprite>> {
    // 原版 InventoryScreen.extractEntityInInventoryFollowsMouse
    let center = (89.0f32, 55.5f32);
    let x_angle = ((center.0 - mouse_gui.0) / 40.0).atan();
    let y_angle = ((center.1 - mouse_gui.1) / 40.0).atan();
    let head_y_rot = x_angle * 20.0;
    let head_x_rot = -y_angle * 20.0;
    let skin = sprite::load(&format!("{skin_path}.png"))?;

    let width = 32 * unit;
    let height = 43 * unit;
    let center_x = width as f32 * 0.5;
    let center_y = height as f32 * 0.5;
    let scale = unit as f32 * PIP_SCALE_PER_BLOCK;

    // 渲染器根变换（块坐标）：T(0, bboxH/2+0.0625) · Rz(π)·Rx(yAngle*20)
    //   · Ry(-xAngle*20) · F · S(0.9375) · T(0,-1.501)
    let outer = Mat3::rotate_z(std::f32::consts::PI).mul(Mat3::rotate_x(y_angle * 20.0 * std::f32::consts::PI / 180.0));
    let root = outer
        .mul(Mat3::rotate_y(-x_angle * 20.0 * std::f32::consts::PI / 180.0))
        .mul(Mat3::flip_xy())
        .mul(Mat3::scale(MODEL_SCALE));
    let head_rot = Mat3::rotate_y(head_y_rot * std::f32::consts::PI / 180.0)
        .mul(Mat3::rotate_x(head_x_rot * std::f32::consts::PI / 180.0));
    let pose = build_pose(
        head_rot,
        head_y_rot * std::f32::consts::PI / 180.0,
        head_x_rot * std::f32::consts::PI / 180.0,
        equipment,
        animation,
    );
    let frame = Frame {
        root,
        center: (center_x, center_y),
        scale,
    };

    let mut quads: Vec<Quad> = Vec::new();
    // 1. 皮肤（含 hat/jacket/sleeve/pants 外层）。
    let skin_parts = build_skin_parts(&pose);
    push_layer(&mut quads, &frame, &skin_parts, &skin, (64.0, 64.0), 0xFFFFFF, true, 1.0, Vec3::ZERO);
    // 2. 护甲（按原版 HumanoidArmorLayer 顺序：胸、腿、脚、头）。
    for slot in [1u8, 2, 3, 0] {
        push_armor(&mut quads, &frame, &pose, equipment.armor[slot as usize], slot);
    }
    // 3. 手持物（主手 = 右手；副手 = 左手）。
    if let Some(def) = equipment.main_hand {
        push_held_item(&mut quads, &frame, &skin_parts, def, false);
    }
    if let Some(def) = equipment.offhand {
        push_held_item(&mut quads, &frame, &skin_parts, def, true);
    }
    // 4. 头部物品（骷髅/南瓜等）。
    if let Some(def) = equipment.armor[0] {
        push_head_item(&mut quads, &frame, head_rot, def);
    }
    // 5. 鞘翅（WingsLayer）。
    if let Some(def) = equipment.armor[1] {
        push_elytra(&mut quads, &frame, def);
    }

    let mut pixels = vec![0u32; (width * height) as usize];
    let mut depth = vec![f32::NEG_INFINITY; (width * height) as usize];
    for quad in &quads {
        rasterize(quad, &mut pixels, &mut depth, width, height);
    }

    Some(Rc::new(Sprite { width, height, pixels }))
}

struct Frame {
    root: Mat3,
    center: (f32, f32),
    scale: f32,
}

impl Frame {
    fn project(&self, world: Vec3) -> [f32; 3] {
        let world = Vec3::new(world.x, world.y - 1.501, world.z);
        let ready = self.root.apply(world);
        [
            self.center.0 + self.scale * ready.x,
            self.center.1 + self.scale * (ready.y + EYE_TRANSLATION_Y),
            -ready.z,
        ]
    }

    fn shade(&self, world_normal: Vec3) -> f32 {
        let normal = self.root.apply(world_normal);
        let view = Vec3::new(normal.x, normal.y, -normal.z);
        let d0 = dot(view, LIGHT_0) / LIGHT_0.length();
        let d1 = dot(view, LIGHT_1) / LIGHT_1.length();
        ((d0.max(0.0) + d1.max(0.0)) * 0.6 + 0.4).min(1.0)
    }
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

impl Vec3 {
    fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

/// 渲染一个由 `Part` 组成的图层。
#[allow(clippy::too_many_arguments)]
fn push_layer(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    parts: &[Part],
    texture: &Rc<Sprite>,
    tex_size: (f32, f32),
    tint: u32,
    translucent: bool,
    extra_scale: f32,
    extra_offset: Vec3,
) {
    let matrices: Vec<(Mat3, Vec3, f32)> = (0..parts.len()).map(|index| part_transform(parts, index)).collect();
    for (part, (rotation, translation, scale)) in parts.iter().zip(matrices.iter()) {
        for cube in &part.cubes {
            for face in cube_faces(cube, tex_size) {
                let mut positions = [[0.0f32; 3]; 4];
                for index in 0..4 {
                    let local = Vec3::new(
                        face.positions[index].x / 16.0,
                        face.positions[index].y / 16.0,
                        face.positions[index].z / 16.0,
                    );
                    let world = rotation.apply(local.scale(*scale)).add(*translation);
                    let world = world.scale(extra_scale).add(extra_offset);
                    positions[index] = frame.project(world);
                }
                let normal = rotation.apply(face.normal);
                quads.push(Quad {
                    positions,
                    uvs: face.uvs,
                    shade: frame.shade(normal),
                    tint,
                    texture: texture.clone(),
                    translucent,
                    cull: false,
                });
            }
        }
    }
}

/// 一帧的骨骼姿势（对应原版 `HumanoidModel.setupAnim` 的站立/持物/挥臂/待机状态）。
struct Pose {
    head: Mat3,
    body: Mat3,
    right_arm: Mat3,
    right_arm_pivot: Vec3,
    left_arm: Mat3,
    left_arm_pivot: Vec3,
    right_leg: Mat3,
    left_leg: Mat3,
}

/// `ModelPart` 的欧拉角顺序：先 Rz、再 Ry、最后 Rx。
fn euler(x: f32, y: f32, z: f32) -> Mat3 {
    Mat3::rotate_z(z).mul(Mat3::rotate_y(y)).mul(Mat3::rotate_x(x))
}

/// 26.3 `ItemTags.SPEARS`：矛使用专用手臂姿势与 STAB 挥击动画。
fn is_spear(def: u16) -> bool {
    matches!(
        item_id(def),
        "minecraft:wooden_spear"
            | "minecraft:stone_spear"
            | "minecraft:copper_spear"
            | "minecraft:iron_spear"
            | "minecraft:golden_spear"
            | "minecraft:diamond_spear"
            | "minecraft:netherite_spear"
    )
}

/// 原版 `Mth.inverseLerp` + clamp（`SpearAnimations.progress`）。
fn progress(time: f32, start: f32, end: f32) -> f32 {
    if end == start {
        return if time < start { 0.0 } else { 1.0 };
    }
    ((time - start) / (end - start)).clamp(0.0, 1.0)
}

/// 原版 `Ease.inOutSine`。
fn ease_in_out_sine(t: f32) -> f32 {
    -(std::f32::consts::PI * t).cos() * 0.5 + 0.5
}

/// 原版 `Ease.inQuad`。
fn ease_in_quad(t: f32) -> f32 {
    t * t
}

/// 原版 `Ease.inOutExpo`。
fn ease_in_out_expo(t: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else if t < 0.5 {
        (2.0f32).powf(20.0 * t - 10.0) * 0.5
    } else {
        (2.0 - (2.0f32).powf(-20.0 * t + 10.0)) * 0.5
    }
}

/// 复刻 26.3 `HumanoidModel.setupAnim`：站立、持物（`ArmPose.ITEM` / 矛的 `ArmPose.SPEAR`）、
/// 挥臂（`SwingAnimationType.WHACK` / 矛的 `STAB`）、待机 bob。
fn build_pose(head_rot: Mat3, head_y_rot: f32, head_x_rot: f32, equipment: &Equipment, animation: &Animation) -> Pose {
    let mut right = [0.0f32; 3];
    let mut left = [0.0f32; 3];
    let mut right_pivot = Vec3::new(-5.0, 2.0, 0.0);
    let mut left_pivot = Vec3::new(5.0, 2.0, 0.0);
    let mut body_y = 0.0f32;
    let main_spear = equipment.main_hand.map(is_spear).unwrap_or(false);
    let off_spear = equipment.offhand.map(is_spear).unwrap_or(false);
    // 持物姿势：HumanoidModel.poseRightArm/poseLeftArm
    //   ITEM: arm.xRot = arm.xRot * 0.5 - π/10
    //   SPEAR: SpearAnimations.thirdPersonHandUse（yRot = ∓0.1 + head.yRot, xRot = -π/2 + head.xRot + 0.8）
    if main_spear {
        right[1] = -0.1 + head_y_rot;
        right[0] = -std::f32::consts::FRAC_PI_2 + head_x_rot + 0.8;
        right[1] = right[1].clamp((-60.0f32).to_radians(), 60.0f32.to_radians());
        right[0] = right[0].clamp((-120.0f32).to_radians(), 30.0f32.to_radians());
    } else if equipment.main_hand.is_some() {
        right[0] = -std::f32::consts::PI / 10.0;
    }
    if off_spear {
        left[1] = 0.1 + head_y_rot;
        left[0] = -std::f32::consts::FRAC_PI_2 + head_x_rot + 0.8;
        left[1] = left[1].clamp((-60.0f32).to_radians(), 60.0f32.to_radians());
        left[0] = left[0].clamp((-120.0f32).to_radians(), 30.0f32.to_radians());
    } else if equipment.offhand.is_some() {
        left[0] = -std::f32::consts::PI / 10.0;
    }
    // 挥臂（创造模式丢弃物品时 MultiPlayerGameMode 会 swing 主手）
    if let Some(swing) = animation.swing {
        body_y = (swing.sqrt() * std::f32::consts::TAU).sin() * 0.2;
        // 原版直接改写手臂部件的 x/z 位置（不是叠加）：rightArm.x = -cos(bodyYRot)*5。
        right_pivot = Vec3::new(-body_y.cos() * 5.0, 2.0, body_y.sin() * 5.0);
        left_pivot = Vec3::new(body_y.cos() * 5.0, 2.0, -body_y.sin() * 5.0);
        right[1] += body_y;
        left[1] += body_y;
        left[0] += body_y;
        if main_spear {
            // 矛是 STAB：SpearAnimations.thirdPersonAttackHand 会先抵消上面的 body.yRot 叠加，
            // 再按 90*prepare - 120*attack + 30*retract 给攻击臂加 xRot。
            right[1] -= body_y;
            left[1] -= body_y;
            left[0] -= body_y;
            let prepare = ease_in_out_sine(progress(swing, 0.0, 0.05));
            let attack = ease_in_quad(progress(swing, 0.05, 0.2));
            let retract = ease_in_out_expo(progress(swing, 0.4, 1.0));
            right[0] += (90.0 * prepare - 120.0 * attack + 30.0 * retract).to_radians();
        } else {
            // 默认 SwingAnimation WHACK（剑/工具等物品的挥砍）
            let aa = ((1.0 - (1.0 - swing).powi(4)) * std::f32::consts::PI).sin();
            let bb = (swing * std::f32::consts::PI).sin() * -(head_x_rot - 0.7) * 0.75;
            right[0] -= aa * 1.2 + bb;
            right[1] += body_y * 2.0;
            right[2] += (swing * std::f32::consts::PI).sin() * -0.4;
        }
    }
    // 待机呼吸：AnimationUtils.bobModelPart（右臂 scale=1，左臂 scale=-1）
    let bob_z = (animation.age * 0.09).cos() * 0.05 + 0.05;
    let bob_x = (animation.age * 0.067).sin() * 0.05;
    right[2] += bob_z;
    right[0] += bob_x;
    left[2] -= bob_z;
    left[0] -= bob_x;
    Pose {
        head: head_rot,
        body: Mat3::rotate_y(body_y),
        right_arm: euler(right[0], right[1], right[2]),
        right_arm_pivot: right_pivot,
        left_arm: euler(left[0], left[1], left[2]),
        left_arm_pivot: left_pivot,
        right_leg: Mat3::rotate_z(0.005).mul(Mat3::rotate_y(0.005)),
        left_leg: Mat3::rotate_z(-0.005).mul(Mat3::rotate_y(-0.005)),
    }
}

fn build_skin_parts(pose: &Pose) -> Vec<Part> {
    // 索引：0 head, 1 hat, 2 body, 3 jacket, 4 right_arm, 5 right_sleeve,
    //       6 left_arm, 7 left_sleeve, 8 right_leg, 9 right_pants, 10 left_leg, 11 left_pants
    let right_arm_pivot = pose.right_arm_pivot;
    let left_arm_pivot = pose.left_arm_pivot;
    vec![
        Part::new(Vec3::ZERO, pose.head, None, vec![Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), 0.0, false)]),
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            Some(0),
            vec![Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (32.0, 0.0), 0.5, false)],
        ),
        Part::new(
            Vec3::ZERO,
            pose.body,
            None,
            vec![Cube::new(Vec3::new(-4.0, 0.0, -2.0), Vec3::new(8.0, 12.0, 4.0), (16.0, 16.0), 0.0, false)],
        ),
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            Some(2),
            vec![Cube::new(Vec3::new(-4.0, 0.0, -2.0), Vec3::new(8.0, 12.0, 4.0), (16.0, 32.0), 0.25, false)],
        ),
        // 右臂（slim：3 宽）
        Part::new(
            right_arm_pivot,
            pose.right_arm,
            None,
            vec![Cube::new(Vec3::new(-2.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (40.0, 16.0), 0.0, false)],
        ),
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            Some(4),
            vec![Cube::new(Vec3::new(-2.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (40.0, 32.0), 0.25, false)],
        ),
        // 左臂（slim：3 宽）
        Part::new(
            left_arm_pivot,
            pose.left_arm,
            None,
            vec![Cube::new(Vec3::new(-1.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (32.0, 48.0), 0.0, false)],
        ),
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            Some(6),
            vec![Cube::new(Vec3::new(-1.0, -2.0, -2.0), Vec3::new(3.0, 12.0, 4.0), (48.0, 48.0), 0.25, false)],
        ),
        // 右腿（PlayerModel：uv 0,16）
        Part::new(
            Vec3::new(-1.9, 12.0, 0.0),
            pose.right_leg,
            None,
            vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 16.0), 0.0, false)],
        ),
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            Some(8),
            vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 32.0), 0.25, false)],
        ),
        // 左腿（PlayerModel：uv 16,48）
        Part::new(
            Vec3::new(1.9, 12.0, 0.0),
            pose.left_leg,
            None,
            vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (16.0, 48.0), 0.0, false)],
        ),
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            Some(10),
            vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 48.0), 0.25, false)],
        ),
    ]
}

/// 原版 `PlayerModel.createArmorMeshSet` 的部件子集（slim）。
fn build_armor_parts(head_rot: Mat3, slot: u8) -> Vec<Part> {
    let leg_right = Mat3::rotate_z(0.005).mul(Mat3::rotate_y(0.005));
    let leg_left = Mat3::rotate_z(-0.005).mul(Mat3::rotate_y(-0.005));
    let (inner, outer) = (0.5, 1.0);
    let mut parts = Vec::new();
    let head = Part::new(
        Vec3::ZERO,
        head_rot,
        None,
        vec![Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), outer, false)],
    );
    let body = |inflate: f32| {
        Part::new(
            Vec3::ZERO,
            Mat3::identity(),
            None,
            vec![Cube::new(Vec3::new(-4.0, 0.0, -2.0), Vec3::new(8.0, 12.0, 4.0), (16.0, 16.0), inflate, false)],
        )
    };
    let right_arm = |inflate: f32| {
        Part::new(
            Vec3::new(-5.0, 2.0, 0.0),
            Mat3::identity(),
            None,
            vec![Cube::new(Vec3::new(-3.0, -2.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (40.0, 16.0), inflate, false)],
        )
    };
    let left_arm = |inflate: f32| {
        Part::new(
            Vec3::new(5.0, 2.0, 0.0),
            Mat3::identity(),
            None,
            vec![Cube::new(Vec3::new(-1.0, -2.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (40.0, 16.0), inflate, true)],
        )
    };
    let right_leg = |inflate: f32| {
        Part::new(
            Vec3::new(-1.9, 12.0, 0.0),
            leg_right,
            None,
            vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 16.0), inflate, false)],
        )
    };
    let left_leg = |inflate: f32| {
        Part::new(
            Vec3::new(1.9, 12.0, 0.0),
            leg_left,
            None,
            vec![Cube::new(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(4.0, 12.0, 4.0), (0.0, 16.0), inflate, true)],
        )
    };
    match slot {
        0 => parts.push(head),
        1 => {
            parts.push(body(outer));
            parts.push(right_arm(outer));
            parts.push(left_arm(outer));
        }
        2 => {
            parts.push(body(inner));
            parts.push(right_leg(inner - 0.1));
            parts.push(left_leg(inner - 0.1));
        }
        3 => {
            parts.push(right_leg(outer - 0.1));
            parts.push(left_leg(outer - 0.1));
        }
        _ => {}
    }
    parts
}

/// 把同一帧姿势套到护甲部件上（护甲模型与皮肤共用骨骼变换）。
fn apply_armor_pose(parts: &mut [Part], slot: u8, pose: &Pose) {
    match slot {
        1 if parts.len() >= 3 => {
            parts[0].rotation = pose.body;
            parts[1].rotation = pose.right_arm;
            parts[1].pivot = pose.right_arm_pivot;
            parts[2].rotation = pose.left_arm;
            parts[2].pivot = pose.left_arm_pivot;
        }
        2 if parts.len() >= 3 => {
            parts[0].rotation = pose.body;
            parts[1].rotation = pose.right_leg;
            parts[2].rotation = pose.left_leg;
        }
        3 if parts.len() >= 2 => {
            parts[0].rotation = pose.right_leg;
            parts[1].rotation = pose.left_leg;
        }
        _ => {}
    }
}

/// 原版 `ElytraModel.createLayer` 的两片翅膀。
fn build_elytra_parts() -> Vec<Part> {
    let wing = std::f32::consts::PI / 12.0;
    vec![
        Part::new(
            Vec3::new(5.0, 0.0, 0.0),
            Mat3::rotate_x(wing).mul(Mat3::rotate_z(-wing)),
            None,
            vec![Cube::new(Vec3::new(-10.0, 0.0, 0.0), Vec3::new(10.0, 20.0, 2.0), (22.0, 0.0), 1.0, false)],
        ),
        Part::new(
            Vec3::new(-5.0, 0.0, 0.0),
            Mat3::rotate_x(wing).mul(Mat3::rotate_z(wing)),
            None,
            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 20.0, 2.0), (22.0, 0.0), 1.0, true)],
        ),
    ]
}

/// 返回 (旋转, 平移, 累计缩放)：把模型像素坐标变换到“实体渲染器坐标系（块）”。
fn part_transform(parts: &[Part], index: usize) -> (Mat3, Vec3, f32) {
    let part = &parts[index];
    let pivot = Vec3::new(part.pivot.x / 16.0, part.pivot.y / 16.0, part.pivot.z / 16.0);
    match part.parent {
        Some(parent) => {
            let (rotation, translation, scale) = part_transform(parts, parent);
            (
                rotation.mul(part.rotation),
                translation.add(rotation.apply(pivot.scale(scale))),
                scale * part.scale,
            )
        }
        None => (part.rotation, pivot, part.scale),
    }
}

struct FaceGeom {
    positions: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    normal: Vec3,
}

fn cube_faces(cube: &Cube, tex_size: (f32, f32)) -> Vec<FaceGeom> {
    // 完全按 26.3 ModelPart.Cube / Polygon 的顶点与 UV 排布。
    let grow = cube.inflate;
    let mut min = Vec3::new(cube.min.x - grow, cube.min.y - grow, cube.min.z - grow);
    let mut max = Vec3::new(
        cube.min.x + cube.size.x + grow,
        cube.min.y + cube.size.y + grow,
        cube.min.z + cube.size.z + grow,
    );
    if cube.mirror {
        std::mem::swap(&mut min.x, &mut max.x);
    }
    let (x0, y0, z0) = (min.x, min.y, min.z);
    let (x1, y1, z1) = (max.x, max.y, max.z);
    let t0 = Vec3::new(x0, y0, z0);
    let t1 = Vec3::new(x1, y0, z0);
    let t2 = Vec3::new(x1, y1, z0);
    let t3 = Vec3::new(x0, y1, z0);
    let l0 = Vec3::new(x0, y0, z1);
    let l1 = Vec3::new(x1, y0, z1);
    let l2 = Vec3::new(x1, y1, z1);
    let l3 = Vec3::new(x0, y1, z1);
    let (u, v) = cube.uv;
    let (w, h, d) = (cube.size.x, cube.size.y, cube.size.z);
    let u0 = u;
    let u1 = u + d;
    let u2 = u + d + w;
    let u22 = u + d + w + w;
    let u3 = u + d + w + d;
    let u4 = u + d + w + d + w;
    let v0 = v;
    let v1 = v + d;
    let v2 = v + d + h;
    let (tw, th) = tex_size;
    let mut faces = Vec::new();
    let mut push = |vertices: [Vec3; 4], ua: f32, va: f32, ub: f32, vb: f32, normal: Vec3, mirror: bool| {
        // 原版 Polygon 对镜像方块的 X 轴面翻转法线（mirrorFacing）。
        let normal = if mirror && normal.x != 0.0 { Vec3::new(-normal.x, normal.y, normal.z) } else { normal };
        let mut positions = vertices;
        let mut uvs = [[ub / tw, va / th], [ua / tw, va / th], [ua / tw, vb / th], [ub / tw, vb / th]];
        if mirror {
            positions.swap(0, 3);
            positions.swap(1, 2);
            uvs.swap(0, 3);
            uvs.swap(1, 2);
        }
        faces.push(FaceGeom { positions, uvs, normal });
    };
    if cube.visible & 1 != 0 {
        push([l1, l0, t0, t1], u1, v0, u2, v1, Vec3::new(0.0, -1.0, 0.0), cube.mirror);
    }
    if cube.visible & 2 != 0 {
        push([t2, t3, l3, l2], u2, v1, u22, v0, Vec3::new(0.0, 1.0, 0.0), cube.mirror);
    }
    if cube.visible & 4 != 0 {
        push([t0, l0, l3, t3], u0, v1, u1, v2, Vec3::new(-1.0, 0.0, 0.0), cube.mirror);
    }
    if cube.visible & 8 != 0 {
        push([t1, t0, t3, t2], u1, v1, u2, v2, Vec3::new(0.0, 0.0, -1.0), cube.mirror);
    }
    if cube.visible & 16 != 0 {
        push([l1, t1, t2, l2], u2, v1, u3, v2, Vec3::new(1.0, 0.0, 0.0), cube.mirror);
    }
    if cube.visible & 32 != 0 {
        push([l0, l1, l2, l3], u3, v1, u4, v2, Vec3::new(0.0, 0.0, 1.0), cube.mirror);
    }
    faces
}

fn edge(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}


fn rasterize(quad: &Quad, pixels: &mut [u32], depth: &mut [f32], width: u32, height: u32) {
    let tint = quad.tint;
    let shade = quad.shade;
    let tr = (tint >> 16 & 0xff) as f32 / 255.0;
    let tg = (tint >> 8 & 0xff) as f32 / 255.0;
    let tb = (tint & 0xff) as f32 / 255.0;
    let tex_w = quad.texture.width as f32;
    let tex_h = quad.texture.height as f32;
    let tex_w_max = quad.texture.width as i32 - 1;
    let tex_h_max = quad.texture.height as i32 - 1;
    let translucent = quad.translucent;
    for triangle in [[0usize, 1, 2], [0, 2, 3]] {
        let a = quad.positions[triangle[0]];
        let b = quad.positions[triangle[1]];
        let c = quad.positions[triangle[2]];
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            continue;
        }
        // 原版物品渲染类型剔除背面。屏幕坐标 y 向下（与视图空间 y 相反），
        // 面向镜头的正面投影后环绕方向为 area < 0，背面为 area > 0；
        // 若保留背面，物品会显示成低 1/16 的“凹面”。
        if quad.cull && area > 0.0 {
            continue;
        }
        let inv = 1.0 / area;
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as u32;
        let max_x = ((a[0].max(b[0]).max(c[0]).ceil() as i32).max(0) as u32).min(width);
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as u32;
        let max_y = ((a[1].max(b[1]).max(c[1]).ceil() as i32).max(0) as u32).min(height);
        if min_x >= max_x || min_y >= max_y {
            continue;
        }
        // 边函数在像素中心处的值与增量（避免逐像素除法与重复点积）。
        let [u0, v0] = quad.uvs[triangle[0]];
        let [u1, v1] = quad.uvs[triangle[1]];
        let [u2, v2] = quad.uvs[triangle[2]];
        let (z0, z1, z2) = (a[2], b[2], c[2]);
        let step = |p: [f32; 3], q: [f32; 3]| (-(q[1] - p[1]) * inv, (q[0] - p[0]) * inv);
        let (d0x, d0y) = step(b, c);
        let (d1x, d1y) = step(c, a);
        let (d2x, d2y) = step(a, b);
        let start_x = min_x as f32 + 0.5;
        let start_y = min_y as f32 + 0.5;
        let base0 = edge(b, c, [start_x, start_y, 0.0]) * inv;
        let base1 = edge(c, a, [start_x, start_y, 0.0]) * inv;
        let base2 = edge(a, b, [start_x, start_y, 0.0]) * inv;
        let mut row0 = base0;
        let mut row1 = base1;
        let mut row2 = base2;
        for y in min_y..max_y {
            let mut w0 = row0;
            let mut w1 = row1;
            let mut w2 = row2;
            let mut u = w0 * u0 + w1 * u1 + w2 * u2;
            let mut v = w0 * v0 + w1 * v1 + w2 * v2;
            let mut z = w0 * z0 + w1 * z1 + w2 * z2;
            let du = d0x * u0 + d1x * u1 + d2x * u2;
            let dv = d0x * v0 + d1x * v1 + d2x * v2;
            let dz = d0x * z0 + d1x * z1 + d2x * z2;
            let mut index = (y * width + min_x) as usize;
            for _x in min_x..max_x {
                if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 && z >= depth[index] {
                    let tex_x = ((u * tex_w) as i32).clamp(0, tex_w_max) as u32;
                    let tex_y = ((v * tex_h) as i32).clamp(0, tex_h_max) as u32;
                    let texel = quad.texture.pixels[(tex_y * quad.texture.width + tex_x) as usize];
                    let alpha = texel >> 24;
                    if alpha >= 26 {
                        let sr = ((texel >> 16 & 0xff) as f32 * tr * shade) as u32;
                        let sg = ((texel >> 8 & 0xff) as f32 * tg * shade) as u32;
                        let sb = ((texel & 0xff) as f32 * tb * shade) as u32;
                        let src = (alpha << 24) | (sr * alpha / 255) << 16 | (sg * alpha / 255) << 8 | (sb * alpha / 255);
                        if !translucent || alpha >= 255 {
                            pixels[index] = src;
                        } else {
                            // entityTranslucent / 半透明物品：预乘 alpha 的 source-over 混合。
                            let dst = pixels[index];
                            let inv_a = 255 - alpha;
                            let da = dst >> 24;
                            let dr = (dst >> 16 & 0xff) * inv_a / 255;
                            let dg = (dst >> 8 & 0xff) * inv_a / 255;
                            let db = (dst & 0xff) * inv_a / 255;
                            let out_a = alpha + da * inv_a / 255;
                            pixels[index] = (out_a << 24)
                                | ((sr * alpha / 255 + dr).min(255) << 16)
                                | ((sg * alpha / 255 + dg).min(255) << 8)
                                | ((sb * alpha / 255 + db).min(255));
                        }
                        depth[index] = z;
                    }
                }
                w0 += d0x;
                w1 += d1x;
                w2 += d2x;
                u += du;
                v += dv;
                z += dz;
                index += 1;
            }
            row0 += d0y;
            row1 += d1y;
            row2 += d2y;
        }
    }
}

// ---------- 图层数据 ----------

fn stack_def(def: u16) -> &'static data::Stack {
    &data::get().stacks[def as usize]
}

fn item_id(def: u16) -> &'static str {
    let data = data::get();
    data.items[stack_def(def).item as usize].as_str()
}

fn asset_json(rel: &str) -> Option<Json> {
    let bytes = crate::assets::read(rel)?;
    serde_json::from_slice(&bytes).ok()
}

fn strip_ns(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// 读取装备资源的某个图层（`humanoid` / `humanoid_leggings` / `wings`）。
fn equipment_layers(asset: &str, layer_type: &str, def: u16) -> Vec<(Rc<Sprite>, u32)> {
    let Some(json) = asset_json(&format!("minecraft/equipment/{}.json", strip_ns(asset))) else { return Vec::new() };
    let Some(layers) = json.pointer(&format!("/layers/{layer_type}")).and_then(Json::as_array) else { return Vec::new() };
    let dyed = stack_def(def).dyed.unwrap_or(0) as u32 & 0xFFFFFF;
    let mut out = Vec::new();
    for layer in layers {
        let Some(texture) = layer.get("texture").and_then(Json::as_str) else { continue };
        let path = format!("entity/equipment/{layer_type}/{}.png", strip_ns(texture));
        let Some(sprite) = sprite::load(&path) else { continue };
        let undyed = layer
            .pointer("/dyeable/color_when_undyed")
            .and_then(Json::as_i64)
            .map(|color| color as u32 & 0xFFFFFF);
        let tint = match undyed {
            Some(_) if dyed != 0 => dyed,
            Some(undyed) => undyed,
            None => 0xFFFFFF,
        };
        out.push((sprite, tint));
    }
    out
}

fn push_armor(quads: &mut Vec<Quad>, frame: &Frame, pose: &Pose, def: Option<u16>, slot: u8) {
    let Some(def) = def else { return };
    let stack = stack_def(def);
    if stack.equip != Some(slot) {
        return;
    }
    let Some(asset) = &stack.equip_asset else { return };
    let layer_type = if slot == 2 { "humanoid_leggings" } else { "humanoid" };
    let mut parts = build_armor_parts(pose.head, slot);
    apply_armor_pose(&mut parts, slot, pose);
    for (texture, tint) in equipment_layers(asset, layer_type, def) {
        push_layer(quads, frame, &parts, &texture, ARMOR_TEXTURE, tint, false, 1.0, Vec3::ZERO);
    }
}

fn push_elytra(quads: &mut Vec<Quad>, frame: &Frame, def: u16) {
    let stack = stack_def(def);
    let Some(asset) = &stack.equip_asset else { return };
    let parts = build_elytra_parts();
    for (texture, tint) in equipment_layers(asset, "wings", def) {
        // 原版 WingsLayer：`poseStack.translate(0, 0, 0.125)`。
        push_layer(quads, frame, &parts, &texture, ARMOR_TEXTURE, tint, false, 1.0, Vec3::new(0.0, 0.0, 0.125));
    }
}

/// 头部装备：骷髅/头颅用骷髅模型，护甲用护甲层，其余用 `HEAD` 显示上下文的物品模型。
fn push_head_item(quads: &mut Vec<Quad>, frame: &Frame, head_rot: Mat3, def: u16) {
    let stack = stack_def(def);
    if stack.equip != Some(0) {
        return;
    }
    let id = item_id(def);
    if let Some((texture, tex_size, translucent, parts)) = skull_layer(id) {
        // translateToHead 已把玩家头部旋转应用到骷髅模型上，再按 1.1875 缩放。
        let matrices: Vec<(Mat3, Vec3, f32)> = (0..parts.len()).map(|index| part_transform(&parts, index)).collect();
        for (part, (rotation, translation, scale)) in parts.iter().zip(matrices.iter()) {
            for cube in &part.cubes {
                for face in cube_faces(cube, tex_size) {
                    let mut positions = [[0.0f32; 3]; 4];
                    for index in 0..4 {
                        let local = Vec3::new(
                            face.positions[index].x / 16.0,
                            face.positions[index].y / 16.0,
                            face.positions[index].z / 16.0,
                        );
                        let world = head_rot.apply(rotation.apply(local.scale(*scale)).add(*translation));
                        positions[index] = frame.project(world.scale(SKULL_SCALE));
                    }
                    quads.push(Quad {
                        positions,
                        uvs: face.uvs,
                        shade: frame.shade(head_rot.apply(rotation.apply(face.normal))),
                        tint: 0xFFFFFF,
                        texture: texture.clone(),
                        translucent,
                        cull: false,
                    });
                }
            }
        }
        return;
    }
    if stack.equip_asset.is_some() {
        return;
    }
    let Some(item_quads) = icons::display_quads(def, "head", false) else { return };
    // CustomHeadLayer.translateToHead：T(0,-0.25,0) · Ry(180) · S(0.625,-0.625,-0.625)。
    let to_head = Mat3::rotate_y(std::f32::consts::PI).mul(Mat3::scale_xyz(0.625, -0.625, -0.625));
    let offset = Vec3::new(0.0, -0.25, 0.0);
    for quad in item_quads {
        let mut positions = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let point = to_head.apply(to_vec(quad.positions[index])).add(offset);
            let world = head_rot.apply(point);
            positions[index] = frame.project(world);
        }
        let normal = head_rot.apply(to_head.apply(to_vec(quad.normal)));
        quads.push(Quad {
            positions,
            uvs: quad.uvs,
            shade: frame.shade(normal),
            tint: quad.tint,
            texture: quad.texture,
            translucent: quad.translucent,
            // `CustomHeadLayer` 的负缩放使环绕方向与手持物相反，这里交给深度测试取近面。
            cull: false,
        });
    }
}

/// 骷髅/头颅模型；返回 (纹理, 纹理尺寸, 是否半透明, 部件)。
fn skull_layer(id: &str) -> Option<(Rc<Sprite>, (f32, f32), bool, Vec<Part>)> {
    let head = |cubes: Vec<Cube>| vec![Part::new(Vec3::ZERO, Mat3::identity(), None, cubes)];
    match id {
        "minecraft:player_head" => {
            let texture = sprite::load(&format!("{SKIN}.png"))?;
            let parts = head(vec![
                Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), 0.0, false),
                Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (32.0, 0.0), 0.25, false),
            ]);
            Some((texture, (64.0, 64.0), true, parts))
        }
        "minecraft:skeleton_skull" => {
            let texture = sprite::load("entity/skeleton/skeleton.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:wither_skeleton_skull" => {
            let texture = sprite::load("entity/skeleton/wither_skeleton.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:zombie_head" => {
            let texture = sprite::load("entity/zombie/zombie.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:creeper_head" => {
            let texture = sprite::load("entity/creeper/creeper.png")?;
            Some((texture, (64.0, 32.0), false, head(vec![head_cube()])))
        }
        "minecraft:piglin_head" => {
            let texture = sprite::load("entity/piglin/piglin.png")?;
            Some((texture, (64.0, 64.0), false, piglin_head_parts()))
        }
        "minecraft:dragon_head" => {
            let texture = sprite::load("entity/enderdragon/dragon.png")?;
            Some((texture, (256.0, 256.0), false, dragon_head_parts()))
        }
        _ => None,
    }
}

fn head_cube() -> Cube {
    Cube::new(Vec3::new(-4.0, -8.0, -4.0), Vec3::new(8.0, 8.0, 8.0), (0.0, 0.0), 0.0, false)
}

/// 原版 `AbstractPiglinModel.addHead`（耳朵按 `PiglinHeadModel.setupAnim(animationPos=0)` 的角度）。
fn piglin_head_parts() -> Vec<Part> {
    let head = Part::new(
        Vec3::ZERO,
        Mat3::identity(),
        None,
        vec![
            Cube::new(Vec3::new(-5.0, -8.0, -4.0), Vec3::new(10.0, 8.0, 8.0), (0.0, 0.0), 0.0, false),
            Cube::new(Vec3::new(-2.0, -4.0, -5.0), Vec3::new(4.0, 4.0, 1.0), (31.0, 1.0), 0.0, false),
            Cube::new(Vec3::new(2.0, -2.0, -5.0), Vec3::new(1.0, 2.0, 1.0), (2.0, 4.0), 0.0, false),
            Cube::new(Vec3::new(-3.0, -2.0, -5.0), Vec3::new(1.0, 2.0, 1.0), (2.0, 0.0), 0.0, false),
        ],
    );
    vec![
        head,
        Part::new(
            Vec3::new(4.5, -6.0, 0.0),
            Mat3::rotate_z(-0.7),
            Some(0),
            vec![Cube::new(Vec3::new(0.0, 0.0, -2.0), Vec3::new(1.0, 5.0, 4.0), (51.0, 6.0), 0.0, false)],
        ),
        Part::new(
            Vec3::new(-4.5, -6.0, 0.0),
            Mat3::rotate_z(0.7),
            Some(0),
            vec![Cube::new(Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 5.0, 4.0), (39.0, 6.0), 0.0, false)],
        ),
    ]
}

/// 原版 `DragonHeadModel.createHeadLayer`；头部缩放 0.75，下巴静止角 0.2 弧度。
fn dragon_head_parts() -> Vec<Part> {
    // 原版 PartPose.offset(...).scaled(0.75)：位移与缩放都会被乘 0.75。
    let mut head = Part::new(
        Vec3::new(0.0, -7.986666 * 0.75, 0.0),
        Mat3::identity(),
        None,
        vec![
            Cube::new(Vec3::new(-6.0, -1.0, -24.0), Vec3::new(12.0, 5.0, 16.0), (176.0, 44.0), 0.0, false),
            Cube::new(Vec3::new(-8.0, -8.0, -10.0), Vec3::new(16.0, 16.0, 16.0), (112.0, 30.0), 0.0, false),
            Cube::new(Vec3::new(-5.0, -12.0, -4.0), Vec3::new(2.0, 4.0, 6.0), (0.0, 0.0), 0.0, true),
            Cube::new(Vec3::new(-5.0, -3.0, -22.0), Vec3::new(2.0, 2.0, 4.0), (112.0, 0.0), 0.0, true),
            Cube::new(Vec3::new(3.0, -12.0, -4.0), Vec3::new(2.0, 4.0, 6.0), (0.0, 0.0), 0.0, false),
            Cube::new(Vec3::new(3.0, -3.0, -22.0), Vec3::new(2.0, 2.0, 4.0), (112.0, 0.0), 0.0, false),
        ],
    );
    head.scale = 0.75;
    let jaw = Part::new(
        Vec3::new(0.0, 4.0, -8.0),
        Mat3::rotate_x(0.2),
        Some(0),
        vec![Cube::new(Vec3::new(-6.0, 0.0, -16.0), Vec3::new(12.0, 4.0, 16.0), (176.0, 65.0), 0.0, false)],
    );
    vec![head, jaw]
}

/// 手持物：`ItemInHandLayer` 的手部变换 + 物品的第三人称显示变换。
fn push_held_item(quads: &mut Vec<Quad>, frame: &Frame, skin_parts: &[Part], def: u16, left_hand: bool) {
    let (rotation, translation) = hand_transform(skin_parts, left_hand);
    let context = if left_hand { "thirdperson_lefthand" } else { "thirdperson_righthand" };
    // 26.3 的 special 3D 模型（三叉戟/头颅/箱子/潜影盒/旗帜/雕像/潮涌核心/陶罐）。
    if push_special_item(quads, frame, rotation, translation, def, context, left_hand) {
        return;
    }
    if item_id(def) == "minecraft:shield" {
        push_shield(quads, frame, rotation, translation, left_hand);
        return;
    }
    let Some(item_quads) = icons::display_quads(def, context, left_hand) else { return };
    for quad in item_quads {
        let mut positions = [[0.0f32; 3]; 4];
        for index in 0..4 {
            let world = rotation.apply(to_vec(quad.positions[index])).add(translation);
            positions[index] = frame.project(world);
        }
        let normal = rotation.apply(to_vec(quad.normal));
        quads.push(Quad {
            positions,
            uvs: quad.uvs,
            shade: frame.shade(normal),
            tint: quad.tint,
            texture: quad.texture,
            translucent: quad.translucent,
            // generated 薄片（cull=false）交给深度测试；方块模型按原版剔除，避免零厚度面双面重叠。
            cull: quad.cull,
        });
    }
}

/// `translateToHand` + `ItemInHandLayer` 的固定旋转与偏移。
fn hand_transform(skin_parts: &[Part], left_hand: bool) -> (Mat3, Vec3) {
    // slim 手臂在 x 上偏移 0.5 像素。
    let arm_index = if left_hand { 6 } else { 4 };
    let (arm_rotation, arm_translation, _) = part_transform(skin_parts, arm_index);
    let offset = if left_hand { -0.5 } else { 0.5 } / 16.0;
    let arm_translation = arm_translation.add(Vec3::new(offset, 0.0, 0.0));
    // 原版：Rx(-90°) → Ry(180°) → T(±1/16, 2/16, -10/16)。
    let turn = Mat3::rotate_x(-std::f32::consts::FRAC_PI_2).mul(Mat3::rotate_y(std::f32::consts::PI));
    let hand_offset = Vec3::new(if left_hand { -1.0 } else { 1.0 } / 16.0, 2.0 / 16.0, -10.0 / 16.0);
    let rotation = arm_rotation.mul(turn);
    let translation = arm_translation.add(arm_rotation.apply(turn.apply(hand_offset)));
    (rotation, translation)
}

/// 原版 `ShieldSpecialRenderer`：`ShieldModel` 几何 + special 节点的 S(1,-1,-1)。
fn push_shield(quads: &mut Vec<Quad>, frame: &Frame, hand_rotation: Mat3, hand_translation: Vec3, left_hand: bool) {
    let Some(texture) = sprite::load("entity/shield/shield_base_nopattern.png") else { return };
    // 物品模型 display 的第三人称变换（左手按原版 applyLeftHandFix 取反）。
    let (display_rotation, display_translation) = if left_hand {
        (Mat3::rotate_y(-std::f32::consts::FRAC_PI_2), Vec3::new(-10.0, 6.0, 12.0).scale(1.0 / 16.0))
    } else {
        (Mat3::rotate_y(std::f32::consts::FRAC_PI_2), Vec3::new(10.0, 6.0, -4.0).scale(1.0 / 16.0))
    };
    let special = Mat3::scale_xyz(1.0, -1.0, -1.0);
    let cubes = [
        Cube::new(Vec3::new(-6.0, -11.0, -2.0), Vec3::new(12.0, 22.0, 1.0), (0.0, 0.0), 0.0, false),
        Cube::new(Vec3::new(-1.0, -3.0, -1.0), Vec3::new(2.0, 6.0, 6.0), (26.0, 0.0), 0.0, false),
    ];
    for cube in &cubes {
        for face in cube_faces(cube, (64.0, 64.0)) {
            let mut positions = [[0.0f32; 3]; 4];
            for index in 0..4 {
                let local = Vec3::new(
                    face.positions[index].x / 16.0,
                    face.positions[index].y / 16.0,
                    face.positions[index].z / 16.0,
                );
                // 原版：S(1,-1,-1) → display（含居中）→ 物品空间转实体模型空间 → 手部变换。
                let local = special.apply(local);
                let local = display_rotation.apply(local.sub(Vec3::new(0.5, 0.5, 0.5))).add(display_translation);
                let world = hand_rotation.apply(local).add(hand_translation);
                positions[index] = frame.project(world);
            }
            let normal = hand_rotation.apply(display_rotation.apply(special.apply(face.normal)));
            quads.push(Quad {
                positions,
                uvs: face.uvs,
                shade: frame.shade(normal),
                tint: 0xFFFFFF,
                texture: texture.clone(),
                translucent: false,
                cull: false,
            });
        }
    }
}
fn to_vec(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}

/// special 模型的一层（原版 special 渲染器可能分多层绘制，如旗帜的底图 + 染色旗面）。
struct SpecialLayer {
    texture: Rc<Sprite>,
    tint: u32,
    /// 该层贴图尺寸；None 用 spec 的 tex_size。
    tex_size: Option<(f32, f32)>,
    parts: Vec<Part>,
}

/// 一个 special 3D 模型的渲染数据。
struct SpecialSpec {
    tex_size: (f32, f32),
    translucent: bool,
    layers: Vec<SpecialLayer>,
}

/// 原版 special 模型：先套 `ItemTransform` 显示变换，再套节点链上的 `Transformation`，
/// 最后走手部变换（与 `ItemInHandLayer` 一致）。
fn push_special_item(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    hand_rotation: Mat3,
    hand_translation: Vec3,
    def: u16,
    context: &str,
    left_hand: bool,
) -> bool {
    let Some(special) = icons::special_held_model(def, context) else { return false };
    let Some(spec) = special_model_spec(&special) else { return false };
    let Some(display) = icons::display_matrix(&special.base, context, left_hand) else { return false };
    let matrix = icons::mul(&display, &special.local);
    for layer in &spec.layers {
        let tex_size = layer.tex_size.unwrap_or(spec.tex_size);
        let matrices: Vec<(Mat3, Vec3, f32)> = (0..layer.parts.len()).map(|index| part_transform(&layer.parts, index)).collect();
        for (part, (rotation, translation, scale)) in layer.parts.iter().zip(matrices.iter()) {
            for cube in &part.cubes {
                for face in cube_faces(cube, tex_size) {
                    let mut positions = [[0.0f32; 3]; 4];
                    for index in 0..4 {
                        let local = Vec3::new(
                            face.positions[index].x / 16.0,
                            face.positions[index].y / 16.0,
                            face.positions[index].z / 16.0,
                        );
                        let world = rotation.apply(local.scale(*scale)).add(*translation);
                        let world = icons::transform_point(&matrix, [world.x, world.y, world.z]);
                        let world = hand_rotation.apply(to_vec(world)).add(hand_translation);
                        positions[index] = frame.project(world);
                    }
                    let normal = rotation.apply(face.normal);
                    let normal = icons::normal_of(&matrix, [normal.x, normal.y, normal.z]);
                    let normal = hand_rotation.apply(to_vec(normal));
                    quads.push(Quad {
                        positions,
                        uvs: face.uvs,
                        shade: frame.shade(normal),
                        tint: layer.tint,
                        texture: layer.texture.clone(),
                        translucent: spec.translucent,
                        // 原版物品管线剔除背面：陶罐顶/底是零厚度平面，上下两面共面，
                        // 不剔除会深度相同互相覆盖，明暗每帧抖动（阴影闪烁）。
                        cull: true,
                    });
                }
            }
        }
    }
    true
}

/// 26.3 `DyeColor` 的 diffuse 颜色（旗帜旗面 tint 用）。
fn dye_color(name: &str) -> u32 {
    match name {
        "orange" => 0xF9801D,
        "magenta" => 0xC74EBD,
        "light_blue" => 0x3AB3DA,
        "yellow" => 0xFED83D,
        "lime" => 0x80C71F,
        "pink" => 0xF38BAA,
        "gray" => 0x474F52,
        "light_gray" => 0x9D9D97,
        "cyan" => 0x169C9C,
        "purple" => 0x8932B8,
        "blue" => 0x3C44AA,
        "brown" => 0x835432,
        "green" => 0x5E7C16,
        "red" => 0xB02E26,
        "black" => 0x1D1D21,
        _ => 0xF9FFFE,
    }
}

/// 按 special 模型类型构建几何与贴图。
fn special_model_spec(special: &icons::SpecialHeld) -> Option<SpecialSpec> {
    let params = &special.params;
    let id = |key: &str| params.get(key).and_then(Json::as_str).unwrap_or("").to_string();
    match special.kind.as_str() {
        "minecraft:trident" => Some(SpecialSpec {
            tex_size: (32.0, 32.0),
            translucent: false,
            layers: vec![SpecialLayer {
                texture: sprite::load("entity/trident/trident.png")?,
                tint: 0xFFFFFF,
                tex_size: None,
                parts: vec![Part::new(
                    Vec3::ZERO,
                    Mat3::identity(),
                    None,
                    vec![
                        Cube::new(Vec3::new(-0.5, 2.0, -0.5), Vec3::new(1.0, 25.0, 1.0), (0.0, 6.0), 0.0, false),
                        Cube::new(Vec3::new(-1.5, 0.0, -0.5), Vec3::new(3.0, 2.0, 1.0), (4.0, 0.0), 0.0, false),
                        Cube::new(Vec3::new(-2.5, -3.0, -0.5), Vec3::new(1.0, 4.0, 1.0), (4.0, 3.0), 0.0, false),
                        Cube::new(Vec3::new(-0.5, -4.0, -0.5), Vec3::new(1.0, 4.0, 1.0), (0.0, 0.0), 0.0, false),
                        Cube::new(Vec3::new(1.5, -3.0, -0.5), Vec3::new(1.0, 4.0, 1.0), (4.0, 3.0), 0.0, true),
                    ],
                )],
            }],
        }),
        "minecraft:head" | "minecraft:player_head" => {
            let skull_id = if special.kind == "minecraft:player_head" {
                "minecraft:player_head"
            } else {
                match id("kind").as_str() {
                    "skeleton" => "minecraft:skeleton_skull",
                    "wither_skeleton" => "minecraft:wither_skeleton_skull",
                    "zombie" => "minecraft:zombie_head",
                    "creeper" => "minecraft:creeper_head",
                    "piglin" => "minecraft:piglin_head",
                    "dragon" => "minecraft:dragon_head",
                    _ => return None,
                }
            };
            let (texture, tex_size, translucent, parts) = skull_layer(skull_id)?;
            Some(SpecialSpec { tex_size, translucent, layers: vec![SpecialLayer { texture, tint: 0xFFFFFF, tex_size: None, parts }] })
        }
        "minecraft:chest" => {
            let texture = id("texture");
            let name = texture.strip_prefix("minecraft:").unwrap_or(&texture);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![SpecialLayer {
                    texture: sprite::load(&format!("entity/chest/{name}.png"))?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: vec![Part::new(
                        Vec3::ZERO,
                        Mat3::identity(),
                        None,
                        vec![
                            Cube::new(Vec3::new(1.0, 0.0, 1.0), Vec3::new(14.0, 10.0, 14.0), (0.0, 19.0), 0.0, false),
                            Cube::new(Vec3::new(1.0, 9.0, 1.0), Vec3::new(14.0, 5.0, 14.0), (0.0, 0.0), 0.0, false),
                            Cube::new(Vec3::new(7.0, 7.0, 15.0), Vec3::new(2.0, 4.0, 1.0), (0.0, 0.0), 0.0, false),
                        ],
                    )],
                }],
            })
        }
        "minecraft:shulker_box" => {
            let texture = id("texture");
            let name = texture.strip_prefix("minecraft:").unwrap_or(&texture);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![SpecialLayer {
                    texture: sprite::load(&format!("entity/shulker/{name}.png"))?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: vec![Part::new(
                        Vec3::ZERO,
                        Mat3::identity(),
                        None,
                        vec![
                            Cube::new(Vec3::new(-8.0, 8.0, -8.0), Vec3::new(16.0, 12.0, 16.0), (0.0, 0.0), 0.0, false),
                            Cube::new(Vec3::new(-8.0, 16.0, -8.0), Vec3::new(16.0, 8.0, 16.0), (0.0, 28.0), 0.0, false),
                        ],
                    )],
                }],
            })
        }
        "minecraft:conduit" => Some(SpecialSpec {
            tex_size: (32.0, 16.0),
            translucent: false,
            layers: vec![SpecialLayer {
                texture: sprite::load("entity/conduit/base.png")?,
                tint: 0xFFFFFF,
                tex_size: None,
                parts: vec![Part::new(
                    Vec3::ZERO,
                    Mat3::identity(),
                    None,
                    vec![Cube::new(Vec3::new(-3.0, -3.0, -3.0), Vec3::new(6.0, 6.0, 6.0), (0.0, 0.0), 0.0, false)],
                )],
            }],
        }),
        "minecraft:banner" => {
            let pole = Part::new(
                Vec3::ZERO,
                Mat3::identity(),
                None,
                vec![Cube::new(Vec3::new(-1.0, -42.0, -1.0), Vec3::new(2.0, 42.0, 2.0), (44.0, 0.0), 0.0, false)],
            );
            let bar = Part::new(
                Vec3::ZERO,
                Mat3::identity(),
                None,
                vec![Cube::new(Vec3::new(-10.0, -44.0, -1.0), Vec3::new(20.0, 2.0, 2.0), (0.0, 42.0), 0.0, false)],
            );
            let flag = |rotation: Mat3| {
                Part::new(
                    Vec3::new(0.0, -44.0, 0.0),
                    rotation,
                    None,
                    vec![Cube::new(Vec3::new(-10.0, 0.0, -2.0), Vec3::new(20.0, 40.0, 1.0), (0.0, 0.0), 0.0, false)],
                )
            };
            let tilt = Mat3::rotate_x(-0.0025 * std::f32::consts::PI);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![
                    SpecialLayer {
                        texture: sprite::load("entity/banner/banner_base.png")?,
                        tint: 0xFFFFFF,
                        tex_size: None,
                        parts: vec![pole, bar, flag(tilt)],
                    },
                    SpecialLayer {
                        texture: sprite::load("entity/banner/base.png")?,
                        tint: dye_color(&id("color")),
                        tex_size: None,
                        parts: vec![flag(tilt)],
                    },
                ],
            })
        }
        "minecraft:copper_golem_statue" => {
            let texture = id("texture");
            let name = texture
                .strip_prefix("minecraft:")
                .unwrap_or(&texture)
                .strip_prefix("textures/")
                .unwrap_or(&texture);
            Some(SpecialSpec {
                tex_size: (64.0, 64.0),
                translucent: false,
                layers: vec![SpecialLayer {
                    texture: sprite::load(name)?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: statue_parts(&id("pose"))?,
                }],
            })
        }
        "minecraft:decorated_pot" => Some(SpecialSpec {
            tex_size: (32.0, 32.0),
            translucent: false,
            layers: vec![
                SpecialLayer {
                    texture: sprite::load("entity/decorated_pot/decorated_pot_base.png")?,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts: vec![
                        Part::new(
                            Vec3::new(0.0, 37.0, 16.0),
                            euler(std::f32::consts::PI, 0.0, 0.0),
                            None,
                            vec![
                                Cube::new(Vec3::new(4.0, 17.0, 4.0), Vec3::new(8.0, 3.0, 8.0), (0.0, 0.0), -0.1, false),
                                Cube::new(Vec3::new(5.0, 20.0, 5.0), Vec3::new(6.0, 1.0, 6.0), (0.0, 5.0), 0.2, false),
                            ],
                        ),
                        Part::new(
                            Vec3::new(1.0, 16.0, 1.0),
                            Mat3::identity(),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 0.0, 14.0), (-14.0, 13.0), 0.0, false)],
                        ),
                        Part::new(
                            Vec3::new(1.0, 0.0, 1.0),
                            Mat3::identity(),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 0.0, 14.0), (-14.0, 13.0), 0.0, false)],
                        ),
                    ],
                },
                SpecialLayer {
                    texture: sprite::load("entity/decorated_pot/decorated_pot_side.png")?,
                    tint: 0xFFFFFF,
                    tex_size: Some((16.0, 16.0)),
                    parts: vec![
                        Part::new(
                            Vec3::new(1.0, 16.0, 15.0),
                            euler(std::f32::consts::PI, 0.0, 0.0),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(15.0, 16.0, 1.0),
                            euler(0.0, 0.0, std::f32::consts::PI),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(1.0, 16.0, 1.0),
                            euler(0.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(15.0, 16.0, 15.0),
                            euler(0.0, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                            None,
                            vec![Cube::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(14.0, 16.0, 0.0), (1.0, 0.0), 0.0, false).only(0x08)],
                        ),
                    ],
                },
            ],
        }),
        _ => None,
    }
}


/// 原版 `CopperGolemStatueModel` 的 4 套 pose 几何（root 统一 zRot = π）。
fn statue_parts(pose: &str) -> Option<Vec<Part>> {
    let root = Part::new(Vec3::ZERO, Mat3::rotate_z(std::f32::consts::PI), None, Vec::new());
    let cube = |uv: (f32, f32), min: (f32, f32, f32), size: (f32, f32, f32), inflate: f32| {
        Cube::new(Vec3::new(min.0, min.1, min.2), Vec3::new(size.0, size.1, size.2), uv, inflate, false)
    };
    let head_cubes = |head: bool| {
        let mut cubes = Vec::new();
        if head {
            cubes.push(cube((0.0, 0.0), (-4.0, -5.0, -5.0), (8.0, 5.0, 10.0), 0.0));
            cubes.push(cube((56.0, 0.0), (-1.0, -2.0, -6.0), (2.0, 3.0, 2.0), 0.0));
            cubes.push(cube((37.0, 8.0), (-1.0, -9.0, -1.0), (2.0, 4.0, 2.0), -0.015));
            cubes.push(cube((37.0, 0.0), (-2.0, -13.0, -2.0), (4.0, 4.0, 4.0), -0.015));
        }
        cubes
    };
    let parts = match pose {
        "running" => vec![
            root,
            Part::new(Vec3::new(-1.064, -5.0, 0.0), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(1.1, 0.1, 0.7),
                euler(0.1204, -0.0064, -0.0779),
                Some(1),
                vec![cube((0.0, 15.0), (-4.02, -6.116, -3.5), (8.0, 6.0, 6.0), 0.0)],
            ),
            Part::new(
                Vec3::new(0.7, -5.6, -1.8),
                Mat3::identity(),
                Some(1),
                vec![
                    cube((0.0, 0.0), (-4.0, -5.1, -5.0), (8.0, 5.0, 10.0), 0.0),
                    cube((56.0, 0.0), (-1.02, -2.1, -6.0), (2.0, 3.0, 2.0), 0.0),
                    cube((37.0, 8.0), (-1.02, -9.1, -1.0), (2.0, 4.0, 2.0), -0.015),
                    cube((37.0, 0.0), (-2.0, -13.1, -2.0), (4.0, 4.0, 4.0), -0.015),
                ],
            ),
            Part::new(Vec3::new(-4.0, -6.0, 0.0), Mat3::identity(), Some(1), Vec::new()),
            Part::new(
                Vec3::new(0.7, -0.248, -1.62),
                euler(1.0036, 0.0, 0.0),
                Some(3),
                vec![cube((36.0, 16.0), (-3.052, -1.11, -2.036), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(4.0, -6.0, 0.0), Mat3::identity(), Some(1), Vec::new()),
            Part::new(
                Vec3::new(0.732, 0.0, 0.0),
                euler(-0.8715, -0.0535, -0.0449),
                Some(5),
                vec![cube((50.0, 16.0), (0.032, -1.1, -2.0), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(-3.064, -5.0, 0.0), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(1.048, 0.0, -0.9),
                euler(-0.8727, 0.0, 0.0),
                Some(7),
                vec![cube((0.0, 27.0), (-1.856, -0.1, -1.09), (4.0, 5.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(0.936, -5.0, 0.0), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(1.0, 0.0, 0.0),
                euler(0.7854, 0.0, 0.0),
                Some(9),
                vec![cube((16.0, 27.0), (-2.088, -0.1, -2.0), (4.0, 5.0, 4.0), 0.0)],
            ),
        ],
        "sitting" => vec![
            root,
            Part::new(
                Vec3::new(0.0, -3.0, 2.325),
                Mat3::identity(),
                Some(0),
                vec![
                    cube((3.0, 19.0), (-3.0, -4.0, -4.525), (6.0, 1.0, 6.0), 0.0),
                    cube((0.0, 15.0), (-4.0, -3.0, -3.525), (8.0, 6.0, 6.0), 0.0),
                ],
            ),
            Part::new(
                Vec3::new(0.0, -1.0, -4.325),
                euler(0.0, 0.0, -3.1416),
                Some(1),
                vec![cube((3.0, 18.0), (-4.0, -3.0, -2.2), (8.0, 6.0, 3.0), 0.0)],
            ),
            Part::new(
                Vec3::new(0.0, -6.0, -0.2),
                Mat3::identity(),
                Some(1),
                vec![
                    cube((37.0, 8.0), (-1.0, -7.0, -3.3), (2.0, 4.0, 2.0), -0.015),
                    cube((37.0, 0.0), (-2.0, -11.0, -4.3), (4.0, 4.0, 4.0), -0.015),
                    cube((0.0, 0.0), (-4.0, -3.0, -7.325), (8.0, 5.0, 10.0), 0.0),
                    cube((56.0, 0.0), (-1.0, 0.0, -8.325), (2.0, 3.0, 2.0), 0.0),
                ],
            ),
            Part::new(Vec3::new(-4.0, -5.6, -1.8), euler(0.4363, 0.0, 0.0), Some(1), Vec::new()),
            Part::new(
                Vec3::new(0.0, 0.0893, 0.1198),
                euler(-1.0472, 0.0, 0.0),
                Some(3),
                vec![cube((36.0, 16.0), (-3.075, -0.9733, -1.9966), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(4.0, -5.6, -1.7), euler(0.4363, 0.0, 0.0), Some(1), Vec::new()),
            Part::new(
                Vec3::new(0.0, -0.0015, -0.0808),
                euler(-1.0472, 0.0, 0.0),
                Some(5),
                vec![cube((50.0, 16.0), (0.075, -1.0443, -1.8997), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(-2.1, -2.1, -2.075), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(0.05, -1.9, 1.075),
                euler(-1.5708, 0.0, 0.0),
                Some(7),
                vec![cube((0.0, 27.0), (-2.0, 0.975, 0.0), (4.0, 5.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(2.0, -2.0, -2.075), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(0.05, -2.0, 1.075),
                euler(-1.5708, 0.0, 0.0),
                Some(9),
                vec![cube((16.0, 27.0), (-2.0, 0.975, 0.0), (4.0, 5.0, 4.0), 0.0)],
            ),
        ],
        "star" => vec![
            root,
            Part::new(
                Vec3::new(0.0, -5.0, 0.0),
                Mat3::identity(),
                Some(0),
                vec![cube((0.0, 15.0), (-4.0, -6.0, -3.0), (8.0, 6.0, 6.0), 0.0)],
            ),
            Part::new(Vec3::new(0.0, -6.0, 0.0), Mat3::identity(), Some(1), head_cubes(true)),
            Part::new(Vec3::new(-4.0, -6.0, 0.0), Mat3::identity(), Some(1), Vec::new()),
            Part::new(
                Vec3::new(1.0, 1.0, 0.0),
                euler(0.0, 0.0, 1.9199),
                Some(3),
                vec![cube((36.0, 16.0), (-1.5, -5.0, -2.0), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(-1.0, 7.4, -1.0), Mat3::identity(), Some(3), Vec::new()),
            Part::new(Vec3::new(4.0, -6.0, 0.0), Mat3::identity(), Some(1), Vec::new()),
            Part::new(
                Vec3::new(-1.0, 1.0, 0.0),
                euler(0.0, 0.0, -1.9199),
                Some(6),
                vec![cube((50.0, 16.0), (-1.5, -5.0, -2.0), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(-3.0, -5.0, 0.0), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(0.35, 2.0, 0.01),
                euler(0.0, 0.0, 0.2618),
                Some(8),
                vec![cube((0.0, 27.0), (-2.0, -2.5, -2.0), (4.0, 5.0, 4.0), 0.0)],
            ),
            Part::new(Vec3::new(1.0, -5.0, 0.0), Mat3::identity(), Some(0), Vec::new()),
            Part::new(
                Vec3::new(1.65, 2.0, 0.0),
                euler(0.0, 0.0, -0.2618),
                Some(10),
                vec![cube((16.0, 27.0), (-2.0, -2.5, -2.0), (4.0, 5.0, 4.0), 0.0)],
            ),
        ],
        _ => vec![
            root,
            Part::new(
                Vec3::new(0.0, -5.0, 0.0),
                Mat3::identity(),
                Some(0),
                vec![cube((0.0, 15.0), (-4.0, -6.0, -3.0), (8.0, 6.0, 6.0), 0.0)],
            ),
            Part::new(Vec3::new(0.0, -6.0, 0.0), Mat3::identity(), Some(1), head_cubes(true)),
            Part::new(
                Vec3::new(-4.0, -6.0, 0.0),
                Mat3::identity(),
                Some(1),
                vec![cube((36.0, 16.0), (-3.0, -1.0, -2.0), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(
                Vec3::new(4.0, -6.0, 0.0),
                Mat3::identity(),
                Some(1),
                vec![cube((50.0, 16.0), (0.0, -1.0, -2.0), (3.0, 10.0, 4.0), 0.0)],
            ),
            Part::new(
                Vec3::new(0.0, -5.0, 0.0),
                Mat3::identity(),
                Some(0),
                vec![cube((0.0, 27.0), (-4.0, 0.0, -2.0), (4.0, 5.0, 4.0), 0.0)],
            ),
            Part::new(
                Vec3::new(0.0, -5.0, 0.0),
                Mat3::identity(),
                Some(0),
                vec![cube((16.0, 27.0), (0.0, 0.0, -2.0), (4.0, 5.0, 4.0), 0.0)],
            ),
        ],
    };
    Some(parts)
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

    fn coverage(equipment: &Equipment) -> usize {
        crate::assets::init_dev_for_tests();
        let sprite = preview(6, (89.0, 55.5), equipment, &Animation::default()).expect("preview");
        sprite.pixels.iter().filter(|pixel| *pixel >> 24 > 0).count()
    }

    fn skin_only() -> Equipment {
        Equipment { armor: [None; 4], main_hand: None, offhand: None }
    }

    #[test]
    fn preview_renders_block_items() {
        let base = coverage(&skin_only());
        for item in [
            "minecraft:stone",
            "minecraft:grass_block",
            "minecraft:oak_stairs",
            "minecraft:torch",
            "minecraft:big_dripleaf",
            "minecraft:small_dripleaf",
        ] {
            let equipment = Equipment { armor: [None; 4], main_hand: Some(def(item)), offhand: None };
            assert!(coverage(&equipment) > base, "{item} 的手持方块模型应渲染");
        }
    }

    #[test]
    fn preview_renders_elytra() {
        let equipment = Equipment {
            armor: [None, Some(def("minecraft:elytra")), None, None],
            main_hand: None,
            offhand: None,
        };
        assert!(coverage(&equipment) > 0);
    }

    #[test]
    fn preview_renders_special_models() {
        let base = coverage(&skin_only());
        for item in [
            "minecraft:trident",
            "minecraft:chest",
            "minecraft:white_shulker_box",
            "minecraft:player_head",
            "minecraft:skeleton_skull",
            "minecraft:dragon_head",
            "minecraft:white_banner",
            "minecraft:copper_golem_statue",
            "minecraft:conduit",
            "minecraft:decorated_pot",
        ] {
            let equipment = Equipment { armor: [None; 4], main_hand: Some(def(item)), offhand: None };
            assert!(coverage(&equipment) > base, "{item} 的手持 3D 模型应渲染");
        }
    }

    #[test]
    fn preview_renders_skin() {
        assert!(coverage(&skin_only()) > 0, "默认皮肤应能渲染");
    }

    #[test]
    fn preview_renders_armor_and_held_items() {
        let full = Equipment {
            armor: [
                Some(def("minecraft:iron_helmet")),
                Some(def("minecraft:iron_chestplate")),
                Some(def("minecraft:iron_leggings")),
                Some(def("minecraft:iron_boots")),
            ],
            main_hand: Some(def("minecraft:diamond_sword")),
            offhand: Some(def("minecraft:shield")),
        };
        assert!(coverage(&full) > coverage(&skin_only()), "护甲与手持物应增加覆盖像素");
    }

    #[test]
    fn preview_renders_skulls_and_head_items() {
        let base = coverage(&skin_only());
        for item in [
            "minecraft:player_head",
            "minecraft:skeleton_skull",
            "minecraft:piglin_head",
            "minecraft:dragon_head",
            "minecraft:carved_pumpkin",
        ] {
            let equipment = Equipment { armor: [Some(def(item)), None, None, None], main_hand: None, offhand: None };
            assert!(coverage(&equipment) >= base, "{item} 应能渲染");
        }
    }

    #[test]
    fn preview_animates_idle_and_swing() {
        crate::assets::init_dev_for_tests();
        let equipment = Equipment {
            armor: [None; 4],
            main_hand: Some(def("minecraft:diamond_sword")),
            offhand: None,
        };
        let idle = preview(6, (89.0, 55.5), &equipment, &Animation { age: 0.0, swing: None }).expect("idle");
        let swinging = preview(6, (89.0, 55.5), &equipment, &Animation { age: 0.0, swing: Some(0.4) }).expect("swing");
        let diff = |a: &Rc<Sprite>, b: &Rc<Sprite>| a.pixels.iter().zip(b.pixels.iter()).filter(|(x, y)| x != y).count();
        assert!(diff(&idle, &swinging) > 0, "挥臂动画应改变画面");
        let bob = preview(6, (89.0, 55.5), &equipment, &Animation { age: 20.0, swing: None }).expect("bob");
        assert!(diff(&idle, &bob) > 0, "待机呼吸动画应改变画面");
    }

    #[test]
    fn held_sword_visible_from_front() {
        crate::assets::init_dev_for_tests();
        let base = coverage(&skin_only());
        let sword = Equipment {
            armor: [None; 4],
            main_hand: Some(def("minecraft:diamond_sword")),
            offhand: None,
        };
        // 正对镜头时剑面法线朝侧面，原版靠 1/16 挤出侧面显示轮廓，所以必须比裸皮肤多出像素。
        assert!(coverage(&sword) > base, "正对镜头时手持剑应可见（挤出侧面）");
    }


    #[test]
    fn preview_renders_trident() {
        let base = coverage(&skin_only());
        let trident = Equipment { armor: [None; 4], main_hand: Some(def("minecraft:trident")), offhand: None };
        assert!(coverage(&trident) > base, "手持三叉戟应渲染出 3D 模型");
    }

    /// 所有创造物品在手持上下文都必须有渲染来源（普通模型或已实现的 special 3D 模型）。
    #[test]
    fn all_creative_items_have_hand_models() {
        crate::assets::init_dev_for_tests();
        let data = data::get();
        let mut missing = Vec::new();
        for (index, stack) in data.stacks.iter().enumerate() {
            let def = index as u16;
            let id = &data.items[stack.item as usize];
            let special = icons::special_held_model(def, "thirdperson_righthand")
                .map(|special| special_model_spec(&special).is_some())
                .unwrap_or(false);
            if id == "minecraft:shield" || special {
                continue;
            }
            if icons::display_quads(def, "thirdperson_righthand", false).is_none() {
                missing.push(id.clone());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "以下物品手持无渲染: {missing:?}");
    }

}
