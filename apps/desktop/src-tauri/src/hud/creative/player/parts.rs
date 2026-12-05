//! 玩家身体各部件与头部的几何

use super::super::geom::{euler, Mat3, Vec3};
use super::held::item_id;
use super::raster::{Cube, Part};
use super::{Animation, Equipment};

pub(super) struct Pose {
    pub(super) head: Mat3,
    pub(super) body: Mat3,
    pub(super) right_arm: Mat3,
    pub(super) right_arm_pivot: Vec3,
    pub(super) left_arm: Mat3,
    pub(super) left_arm_pivot: Vec3,
    pub(super) right_leg: Mat3,
    pub(super) left_leg: Mat3,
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

pub(super) fn build_pose(head_rot: Mat3, head_y_rot: f32, head_x_rot: f32, equipment: &Equipment, animation: &Animation) -> Pose {
    let mut right = [0.0f32; 3];
    let mut left = [0.0f32; 3];
    let mut right_pivot = Vec3::new(-5.0, 2.0, 0.0);
    let mut left_pivot = Vec3::new(5.0, 2.0, 0.0);
    let mut body_y = 0.0f32;
    let main_spear = equipment.main_hand.map(is_spear).unwrap_or(false);
    let off_spear = equipment.offhand.map(is_spear).unwrap_or(false);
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
    // 挥臂：原版丢弃固定 `SwingAnimation.DEFAULT`（主手 WHACK，6 刻），与手持物类型无关
    // 矛的 STAB 只由攻击动作携带，物品栏窗口不会触发
    if let Some(swing) = animation.swing {
        body_y = (swing.sqrt() * std::f32::consts::TAU).sin() * 0.2;
        right_pivot = Vec3::new(-body_y.cos() * 5.0, 2.0, body_y.sin() * 5.0);
        left_pivot = Vec3::new(body_y.cos() * 5.0, 2.0, -body_y.sin() * 5.0);
        right[1] += body_y;
        left[1] += body_y;
        left[0] += body_y;
        // SwingAnimation.WHACK
        let aa = ((1.0 - (1.0 - swing).powi(4)) * std::f32::consts::PI).sin();
        let bb = (swing * std::f32::consts::PI).sin() * -(head_x_rot - 0.7) * 0.75;
        right[0] -= aa * 1.2 + bb;
        right[1] += body_y * 2.0;
        right[2] += (swing * std::f32::consts::PI).sin() * -0.4;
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

pub(super) fn build_skin_parts(pose: &Pose) -> Vec<Part> {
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

pub(super) fn build_armor_parts(head_rot: Mat3, slot: u8) -> Vec<Part> {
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
pub(super) fn apply_armor_pose(parts: &mut [Part], slot: u8, pose: &Pose) {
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

pub(super) fn build_elytra_parts() -> Vec<Part> {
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
pub(super) fn part_transform(parts: &[Part], index: usize) -> (Mat3, Vec3, f32) {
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

pub(super) fn statue_parts(pose: &str) -> Option<Vec<Part>> {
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
