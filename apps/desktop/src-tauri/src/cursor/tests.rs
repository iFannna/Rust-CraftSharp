use super::apply::{resolve_candidate, Planned};
use super::catalog::build_catalog;
use super::*;
use design::Source;

fn temp_root() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("craftsharp-catalog-{stamp}"));
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn png_base64() -> String {
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([60, 160, 90, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    crate::base64::encode(&bytes)
}

#[test]
#[cfg(windows)]
fn catalog_lists_custom_pack_and_resolves_apply() {
    let root = temp_root();
    let mut library = pack::Library::default();
    let mut roles = BTreeMap::new();
    roles.insert(
        "arrow".to_string(),
        Design {
            source: Source::Texture {
                path: "item/test.png".into(),
            },
            sizes: vec![32],
            ..Design::default()
        },
    );
    let mut sources = BTreeMap::new();
    sources.insert("item/test.png".to_string(), png_base64());
    let id = custom::save(
        &root,
        &mut library,
        custom::SaveRequest {
            id: None,
            name: "测试方案".into(),
            roles,
            sources,
        },
    )
    .unwrap();

    let catalog = build_catalog(&root).unwrap();
    let pack = catalog
        .packs
        .iter()
        .find(|entry| entry.source == "custom" && entry.id == id)
        .expect("custom pack should be listed");
    let key = pack
        .roles
        .get("arrow")
        .expect("arrow candidate")
        .key
        .clone();
    assert_eq!(key, format!("custom:{id}/arrow"));
    assert!(pack.preview.first().is_some());

    let planned = resolve_candidate(&root, &library, "arrow", &key).unwrap();
    assert!(matches!(planned, Planned::Bytes(..)));
    let _ = std::fs::remove_dir_all(root);
}
