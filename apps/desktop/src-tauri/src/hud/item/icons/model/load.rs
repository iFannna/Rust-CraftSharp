use super::*;

pub(crate) fn load_model(id: &str) -> Option<Rc<Model>> {
    let id = strip_ns(id).to_string();
    if let Some(model) = MODELS.with(|cache| cache.borrow().get(&id).cloned()) {
        return Some(model);
    }
    let json = asset_json(&format!("minecraft/models/{id}.json"))?;
    let parent = json
        .get("parent")
        .and_then(Json::as_str)
        .map(strip_ns)
        .map(str::to_string);
    let parent_model = parent.as_deref().and_then(|parent| {
        if parent == "builtin/generated" {
            None
        } else {
            load_model(parent)
        }
    });
    let generated = parent.as_deref() == Some("builtin/generated")
        || parent_model
            .as_ref()
            .map(|model| model.generated)
            .unwrap_or(false);

    let mut textures = parent_model
        .as_ref()
        .map(|model| model.textures.clone())
        .unwrap_or_default();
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
    let mut displays = parent_model
        .as_ref()
        .map(|model| model.displays.clone())
        .unwrap_or_default();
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
        None => parent_model
            .as_ref()
            .map(|model| model.gui_light_front)
            .unwrap_or(false),
    };

    let elements = match json.get("elements").and_then(Json::as_array) {
        Some(list) => list.iter().filter_map(parse_element).collect(),
        None => parent_model
            .as_ref()
            .map(|model| clone_elements(&model.elements))
            .unwrap_or_default(),
    };

    let model = Rc::new(Model {
        elements,
        textures,
        display_gui,
        displays,
        gui_light_front,
        generated,
    });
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
    Some(DisplayTransform {
        rotation,
        translation,
        scale,
    })
}

fn clone_elements(elements: &[Element]) -> Vec<Element> {
    elements
        .iter()
        .map(|element| Element {
            from: element.from,
            to: element.to,
            rotation: element.rotation.as_ref().map(|(value, origin, rescale)| {
                (
                    match value {
                        ElementRotation::Axis { axis, angle } => ElementRotation::Axis {
                            axis: *axis,
                            angle: *angle,
                        },
                        ElementRotation::Euler { x, y, z } => ElementRotation::Euler {
                            x: *x,
                            y: *y,
                            z: *z,
                        },
                    },
                    *origin,
                    *rescale,
                )
            }),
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
        let rescale = rotation
            .get("rescale")
            .and_then(Json::as_bool)
            .unwrap_or(false);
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
            let Some(texture) = face.get("texture").and_then(Json::as_str) else {
                continue;
            };
            let uv = face.get("uv").and_then(Json::as_array).and_then(|uv| {
                Some([
                    uv.first()?.as_f64()? as f32,
                    uv.get(1)?.as_f64()? as f32,
                    uv.get(2)?.as_f64()? as f32,
                    uv.get(3)?.as_f64()? as f32,
                ])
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

pub(super) fn vec3(value: &Json) -> Option<[f32; 3]> {
    let list = value.as_array()?;
    Some([
        list.first()?.as_f64()? as f32,
        list.get(1)?.as_f64()? as f32,
        list.get(2)?.as_f64()? as f32,
    ])
}

pub(super) fn resolve_texture(model: &Model, reference: &str) -> Option<String> {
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
