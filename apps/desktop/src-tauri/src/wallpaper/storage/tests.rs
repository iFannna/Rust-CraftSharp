use super::*;

fn temp(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("craftsharp-storage-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn encapsulates_picked_folder() {
    let base = Path::new("game");
    let folder = base.join(FOLDER);
    let leaf = folder.join(LEAF);
    assert_eq!(target_for(base), leaf);
    assert_eq!(target_for(&folder), leaf);
    assert_eq!(target_for(&leaf), leaf);
}

#[test]
fn copies_tree_and_skips_temp_files() {
    let src = temp("copy-src");
    let dst = temp("copy-dst");
    fs::create_dir_all(src.join("videos")).unwrap();
    fs::write(src.join("wp_1-full.jpg"), b"image").unwrap();
    fs::write(src.join("videos/wp_1.mp4"), b"video").unwrap();
    fs::write(src.join("wp_2-full.jpg.tmp"), b"half").unwrap();
    fs::write(src.join(MARKER), b"mark").unwrap();

    copy_tree(&src, &dst).unwrap();

    assert_eq!(fs::read(dst.join("wp_1-full.jpg")).unwrap(), b"image");
    assert_eq!(fs::read(dst.join("videos/wp_1.mp4")).unwrap(), b"video");
    assert!(!dst.join("wp_2-full.jpg.tmp").exists());
    assert!(!dst.join(MARKER).exists());

    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dst);
}

#[test]
fn copies_into_nested_target() {
    let src = temp("nested-src");
    let dst = src.join(FOLDER).join(LEAF);
    fs::create_dir_all(&dst).unwrap();
    fs::write(src.join("wp_1-full.jpg"), b"image").unwrap();

    copy_tree(&src, &dst).unwrap();

    assert_eq!(fs::read(dst.join("wp_1-full.jpg")).unwrap(), b"image");
    assert!(!dst.join(FOLDER).exists());
    let _ = fs::remove_dir_all(src);
}

#[test]
fn copies_only_managed_cache() {
    let src = temp("cache-src");
    let dst = temp("cache-dst");
    fs::create_dir_all(src.join("videos")).unwrap();
    fs::create_dir_all(src.join("span").join("wp_3")).unwrap();
    fs::write(src.join("wp_1-full.jpg"), b"image").unwrap();
    fs::write(src.join("other.jpg"), b"other").unwrap();
    fs::write(src.join("notes.txt"), b"notes").unwrap();
    fs::write(src.join("videos/wp_2.mp4"), b"video").unwrap();
    fs::write(src.join("videos/keep.txt"), b"keep").unwrap();
    fs::write(src.join("span/wp_3/manifest"), b"topology").unwrap();
    fs::write(src.join("span/wp_3/monitor.jpg"), b"crop").unwrap();

    copy_cache(&src, &dst).unwrap();

    assert_eq!(fs::read(dst.join("wp_1-full.jpg")).unwrap(), b"image");
    assert_eq!(fs::read(dst.join("videos/wp_2.mp4")).unwrap(), b"video");
    assert_eq!(
        fs::read(dst.join("span/wp_3/manifest")).unwrap(),
        b"topology"
    );
    assert_eq!(
        fs::read(dst.join("span/wp_3/monitor.jpg")).unwrap(),
        b"crop"
    );
    assert!(!dst.join("other.jpg").exists());
    assert!(!dst.join("notes.txt").exists());
    assert!(!dst.join("videos/keep.txt").exists());

    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dst);
}

#[test]
fn prunes_only_managed_files() {
    let dir = temp("prune");
    fs::create_dir_all(dir.join("videos")).unwrap();
    fs::create_dir_all(dir.join("span").join("wp_3")).unwrap();
    fs::write(dir.join("wp_1-full.jpg"), b"image").unwrap();
    fs::write(dir.join("videos/wp_2.mp4"), b"video").unwrap();
    fs::write(dir.join("videos/keep.txt"), b"keep").unwrap();
    fs::write(dir.join("span/wp_3/monitor.jpg"), b"crop").unwrap();
    fs::write(dir.join("notes.txt"), b"mine").unwrap();

    assert!(prune_cache(&dir));

    assert!(!dir.join("wp_1-full.jpg").exists());
    assert!(!dir.join("videos/wp_2.mp4").exists());
    assert!(!dir.join("span/wp_3").exists());
    assert!(dir.join("videos/keep.txt").exists());
    assert!(dir.join("notes.txt").exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn removes_nested_tree() {
    let dir = temp("remove");
    fs::create_dir_all(dir.join("span").join("wp_1")).unwrap();
    fs::write(dir.join("span").join("wp_1").join("monitor.jpg"), b"x").unwrap();

    assert!(remove_tree(&dir));
    assert!(!dir.exists());
}

#[test]
fn strips_verbatim_prefix() {
    assert_eq!(
        plain(Path::new(r"\\?\D:\Wallpapers")),
        PathBuf::from(r"D:\Wallpapers")
    );
    assert_eq!(
        plain(Path::new(r"\\?\UNC\server\share")),
        PathBuf::from(r"\\server\share")
    );
}
