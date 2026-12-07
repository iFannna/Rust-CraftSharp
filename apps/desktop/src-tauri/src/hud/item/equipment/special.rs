use std::rc::Rc;

use serde_json::Value as Json;

use crate::hud::item::icons;
use super::held::{skull_layer, to_vec};
use crate::hud::geom::{self, euler, Mat3, Vec3};
use crate::hud::player::{cube_faces, part_transform, statue_parts, Cube, Frame, Part, Quad};
use crate::hud::sprite::{self, Sprite};

pub(super) struct SpecialLayer {
    texture: Rc<Sprite>,
    tint: u32,
    /// 该层贴图尺寸；None 用 spec 的 tex_size。
    tex_size: Option<(f32, f32)>,
    parts: Vec<Part>,
}

/// 一个 special 3D 模型的渲染数据。
pub(crate) struct SpecialSpec {
    tex_size: (f32, f32),
    translucent: bool,
    layers: Vec<SpecialLayer>,
}

pub(super) fn push_special_item(
    quads: &mut Vec<Quad>,
    frame: &Frame,
    hand_rotation: Mat3,
    hand_translation: Vec3,
    def: u16,
    context: &str,
    left_hand: bool,
) -> bool {
    let Some(special) = icons::special_held_model(def, context) else {
        return false;
    };
    let Some(spec) = special_model_spec(&special) else {
        return false;
    };
    let Some(display) = icons::display_matrix(&special.base, context, left_hand) else {
        return false;
    };
    let matrix = geom::mul(&display, &special.local);
    for layer in &spec.layers {
        let tex_size = layer.tex_size.unwrap_or(spec.tex_size);
        let matrices: Vec<(Mat3, Vec3, f32)> = (0..layer.parts.len())
            .map(|index| part_transform(&layer.parts, index))
            .collect();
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
                        let world = geom::transform_point(&matrix, [world.x, world.y, world.z]);
                        let world = hand_rotation.apply(to_vec(world)).add(hand_translation);
                        positions[index] = frame.project(world);
                    }
                    let normal = rotation.apply(face.normal);
                    let normal = geom::normal_of(&matrix, [normal.x, normal.y, normal.z]);
                    let normal = hand_rotation.apply(to_vec(normal));
                    quads.push(Quad {
                        positions,
                        uvs: face.uvs,
                        shade: frame.shade(normal),
                        tint: layer.tint,
                        texture: layer.texture.clone(),
                        translucent: spec.translucent,
                        cull: true,
                        conservative: false,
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
pub(crate) fn special_model_spec(special: &icons::SpecialHeld) -> Option<SpecialSpec> {
    let params = &special.params;
    let id = |key: &str| {
        params
            .get(key)
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string()
    };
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
                        Cube::new(
                            Vec3::new(-0.5, 2.0, -0.5),
                            Vec3::new(1.0, 25.0, 1.0),
                            (0.0, 6.0),
                            0.0,
                            false,
                        ),
                        Cube::new(
                            Vec3::new(-1.5, 0.0, -0.5),
                            Vec3::new(3.0, 2.0, 1.0),
                            (4.0, 0.0),
                            0.0,
                            false,
                        ),
                        Cube::new(
                            Vec3::new(-2.5, -3.0, -0.5),
                            Vec3::new(1.0, 4.0, 1.0),
                            (4.0, 3.0),
                            0.0,
                            false,
                        ),
                        Cube::new(
                            Vec3::new(-0.5, -4.0, -0.5),
                            Vec3::new(1.0, 4.0, 1.0),
                            (0.0, 0.0),
                            0.0,
                            false,
                        ),
                        Cube::new(
                            Vec3::new(1.5, -3.0, -0.5),
                            Vec3::new(1.0, 4.0, 1.0),
                            (4.0, 3.0),
                            0.0,
                            true,
                        ),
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
            Some(SpecialSpec {
                tex_size,
                translucent,
                layers: vec![SpecialLayer {
                    texture,
                    tint: 0xFFFFFF,
                    tex_size: None,
                    parts,
                }],
            })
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
                            Cube::new(
                                Vec3::new(1.0, 0.0, 1.0),
                                Vec3::new(14.0, 10.0, 14.0),
                                (0.0, 19.0),
                                0.0,
                                false,
                            ),
                            Cube::new(
                                Vec3::new(1.0, 9.0, 1.0),
                                Vec3::new(14.0, 5.0, 14.0),
                                (0.0, 0.0),
                                0.0,
                                false,
                            ),
                            Cube::new(
                                Vec3::new(7.0, 7.0, 15.0),
                                Vec3::new(2.0, 4.0, 1.0),
                                (0.0, 0.0),
                                0.0,
                                false,
                            ),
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
                            Cube::new(
                                Vec3::new(-8.0, 8.0, -8.0),
                                Vec3::new(16.0, 12.0, 16.0),
                                (0.0, 0.0),
                                0.0,
                                false,
                            ),
                            Cube::new(
                                Vec3::new(-8.0, 16.0, -8.0),
                                Vec3::new(16.0, 8.0, 16.0),
                                (0.0, 28.0),
                                0.0,
                                false,
                            ),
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
                    vec![Cube::new(
                        Vec3::new(-3.0, -3.0, -3.0),
                        Vec3::new(6.0, 6.0, 6.0),
                        (0.0, 0.0),
                        0.0,
                        false,
                    )],
                )],
            }],
        }),
        "minecraft:banner" => {
            let pole = Part::new(
                Vec3::ZERO,
                Mat3::identity(),
                None,
                vec![Cube::new(
                    Vec3::new(-1.0, -42.0, -1.0),
                    Vec3::new(2.0, 42.0, 2.0),
                    (44.0, 0.0),
                    0.0,
                    false,
                )],
            );
            let bar = Part::new(
                Vec3::ZERO,
                Mat3::identity(),
                None,
                vec![Cube::new(
                    Vec3::new(-10.0, -44.0, -1.0),
                    Vec3::new(20.0, 2.0, 2.0),
                    (0.0, 42.0),
                    0.0,
                    false,
                )],
            );
            let flag = |rotation: Mat3| {
                Part::new(
                    Vec3::new(0.0, -44.0, 0.0),
                    rotation,
                    None,
                    vec![Cube::new(
                        Vec3::new(-10.0, 0.0, -2.0),
                        Vec3::new(20.0, 40.0, 1.0),
                        (0.0, 0.0),
                        0.0,
                        false,
                    )],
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
                                Cube::new(
                                    Vec3::new(4.0, 17.0, 4.0),
                                    Vec3::new(8.0, 3.0, 8.0),
                                    (0.0, 0.0),
                                    -0.1,
                                    false,
                                ),
                                Cube::new(
                                    Vec3::new(5.0, 20.0, 5.0),
                                    Vec3::new(6.0, 1.0, 6.0),
                                    (0.0, 5.0),
                                    0.2,
                                    false,
                                ),
                            ],
                        ),
                        Part::new(
                            Vec3::new(1.0, 16.0, 1.0),
                            Mat3::identity(),
                            None,
                            vec![Cube::new(
                                Vec3::new(0.0, 0.0, 0.0),
                                Vec3::new(14.0, 0.0, 14.0),
                                (-14.0, 13.0),
                                0.0,
                                false,
                            )],
                        ),
                        Part::new(
                            Vec3::new(1.0, 0.0, 1.0),
                            Mat3::identity(),
                            None,
                            vec![Cube::new(
                                Vec3::new(0.0, 0.0, 0.0),
                                Vec3::new(14.0, 0.0, 14.0),
                                (-14.0, 13.0),
                                0.0,
                                false,
                            )],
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
                            vec![Cube::new(
                                Vec3::new(0.0, 0.0, 0.0),
                                Vec3::new(14.0, 16.0, 0.0),
                                (1.0, 0.0),
                                0.0,
                                false,
                            )
                            .only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(15.0, 16.0, 1.0),
                            euler(0.0, 0.0, std::f32::consts::PI),
                            None,
                            vec![Cube::new(
                                Vec3::new(0.0, 0.0, 0.0),
                                Vec3::new(14.0, 16.0, 0.0),
                                (1.0, 0.0),
                                0.0,
                                false,
                            )
                            .only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(1.0, 16.0, 1.0),
                            euler(0.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                            None,
                            vec![Cube::new(
                                Vec3::new(0.0, 0.0, 0.0),
                                Vec3::new(14.0, 16.0, 0.0),
                                (1.0, 0.0),
                                0.0,
                                false,
                            )
                            .only(0x08)],
                        ),
                        Part::new(
                            Vec3::new(15.0, 16.0, 15.0),
                            euler(0.0, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                            None,
                            vec![Cube::new(
                                Vec3::new(0.0, 0.0, 0.0),
                                Vec3::new(14.0, 16.0, 0.0),
                                (1.0, 0.0),
                                0.0,
                                false,
                            )
                            .only(0x08)],
                        ),
                    ],
                },
            ],
        }),
        _ => None,
    }
}
