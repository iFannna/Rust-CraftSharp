use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    tauri_build::build();

    // 内置光标素材按目录整体嵌入，新增包只需往 assets/cursors 放文件
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.join("../../../assets/cursors");
    println!("cargo:rerun-if-changed={}", root.display());

    let mut files = Vec::new();
    collect(&root, &root, &mut files);
    files.sort();

    let mut code = String::from(
        "// build.rs 生成：assets/cursors 下的内置光标素材\npub(crate) static BUILTIN_CURSORS: &[(&str, &[u8])] = &[\n",
    );
    for rel in files {
        let abs = root.join(&rel).to_string_lossy().replace('\\', "/");
        code.push_str(&format!("    ({:?}, include_bytes!({:?})),\n", rel, abs));
    }
    code.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("cursor_builtin.rs"),
        code,
    )
    .unwrap();
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let lower = rel.to_lowercase();
        let embed = lower.ends_with(".json")
            || lower.ends_with(".cur")
            || lower.ends_with(".ani")
            || lower.ends_with(".inf");
        if embed {
            out.push(rel);
        }
    }
}
