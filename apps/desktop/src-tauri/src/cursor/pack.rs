//! 光标包：内置素材清单、manifest 与文件名映射、导入库索引。

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::design::CustomPack;
use super::roles;

#[derive(Default, Deserialize)]
struct Manifest {
    name: Option<String>,
    /// 角色 id 或注册表值名到包内相对路径
    roles: Option<BTreeMap<String, String>>,
}

pub struct BuiltinPack {
    pub id: String,
    pub name: String,
    /// 角色 id 到包内相对路径
    pub roles: BTreeMap<String, String>,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// 内置光标包：assets/cursors 下每个顶层目录一个包，运行期从资源目录读取
pub fn builtin_packs() -> &'static [BuiltinPack] {
    static PACKS: OnceLock<Vec<BuiltinPack>> = OnceLock::new();
    PACKS.get_or_init(load_builtin_packs)
}

fn load_builtin_packs() -> Vec<BuiltinPack> {
    let mut grouped: BTreeMap<String, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
    for (path, bytes) in crate::assets::list_files("cursors") {
        let Some((pack, rest)) = path.split_once('/') else {
            continue;
        };
        grouped
            .entry(pack.to_string())
            .or_default()
            .insert(rest.to_string(), bytes);
    }

    grouped
        .into_iter()
        .filter_map(|(id, files)| {
            let manifest = files
                .get("manifest.json")
                .and_then(|bytes| serde_json::from_slice::<Manifest>(bytes).ok())
                .unwrap_or_default();
            let mut roles_map = BTreeMap::new();
            if let Some(entries) = &manifest.roles {
                for (key, value) in entries {
                    let Some(role) = roles::by_id(key).or_else(|| roles::by_value(key)) else {
                        continue;
                    };
                    let file = normalize_rel(value);
                    if files.contains_key(file.as_str()) {
                        roles_map.insert(role.id.to_string(), file);
                    }
                }
            }
            if roles_map.is_empty() {
                for name in files.keys() {
                    if !is_cursor_file(name) {
                        continue;
                    }
                    if let Some(role) = role_from_name(name) {
                        roles_map.entry(role.to_string()).or_insert_with(|| name.to_string());
                    }
                }
            }
            if roles_map.is_empty() {
                return None;
            }
            Some(BuiltinPack {
                name: manifest.name.unwrap_or_else(|| id.clone()),
                id,
                roles: roles_map,
                files,
            })
        })
        .collect()
}

fn normalize_rel(value: &str) -> String {
    let trimmed = value.trim().trim_matches('"').replace('\\', "/");
    trimmed.trim_start_matches("./").to_string()
}

pub fn is_cursor_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".cur") || lower.ends_with(".ani")
}

/// 按文件名猜测角色，兼容 Windows 经典命名与常见光标包命名
pub fn role_from_name(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    let stem = lower.rsplit_once('.').map_or(lower.as_str(), |(stem, _)| stem);
    let joined: String = stem.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let tokens: HashSet<&str> = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();

    let has = |needles: &[&str]| needles.iter().any(|needle| joined.contains(needle));
    let token = |names: &[&str]| names.iter().any(|name| tokens.contains(name));

    if has(&["nwse", "dgn1", "diag1", "diagonal1", "diagresize1", "diagonalresize1"]) {
        return Some("sizeNWSE");
    }
    if has(&["nesw", "dgn2", "diag2", "diagonal2", "diagresize2", "diagonalresize2"]) {
        return Some("sizeNESW");
    }
    if has(&["sizens", "vertical", "vertsize", "resizens"]) {
        return Some("sizeNS");
    }
    if has(&["sizewe", "horizontal", "horiz", "horsize", "resizewe"]) {
        return Some("sizeWE");
    }
    if has(&["sizeall", "fleur", "allscroll", "move"]) {
        return Some("sizeAll");
    }
    if has(&["appstarting", "working", "progress", "background"]) {
        return Some("appStarting");
    }
    if has(&["wait", "busy", "hourglass"]) || token(&["wait", "busy"]) {
        return Some("wait");
    }
    if has(&["help", "question"]) {
        return Some("help");
    }
    if has(&["crosshair", "precision"]) || token(&["cross"]) {
        return Some("crosshair");
    }
    if has(&["ibeam", "textselect"]) || token(&["text", "ibeam"]) {
        return Some("ibeam");
    }
    if has(&["nwpen", "handwriting"]) || token(&["pen"]) {
        return Some("nwpen");
    }
    if has(&["unavail", "notallowed", "forbidden", "nodrop"]) || token(&["no"]) {
        return Some("no");
    }
    if has(&["uparrow", "alternate"]) || token(&["up"]) {
        return Some("upArrow");
    }
    if has(&["openhand", "link"]) || token(&["hand"]) {
        return Some("hand");
    }
    if token(&["pin"]) {
        return Some("pin");
    }
    if has(&["person", "people"]) {
        return Some("person");
    }
    if has(&["arrow", "normal", "default", "pointer"]) || token(&["select"]) {
        return Some("arrow");
    }
    None
}

/// 解析 .inf 光标方案：值名与注册表一致，值里取文件名
pub fn parse_inf(bytes: &[u8]) -> BTreeMap<String, String> {
    let text = decode_text(bytes);
    let mut roles_map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(role) = roles::by_value(key.trim()) else {
            continue;
        };
        let file = normalize_rel(value);
        let file = file.rsplit('/').next().unwrap_or_default().to_lowercase();
        if file.is_empty() {
            continue;
        }
        roles_map.insert(role.id.to_string(), file);
    }
    roles_map
}

fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub packs: Vec<LibraryPack>,
    pub files: Vec<LibraryFile>,
    /// 制作器保存的方案，旧版本索引里没有这个字段
    #[serde(default)]
    pub customs: Vec<CustomPack>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPack {
    pub id: String,
    pub name: String,
    /// 角色 id 到包目录内的文件名
    pub roles: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile {
    pub id: String,
    pub role: String,
    pub name: String,
    /// files 目录内的文件名
    pub file: String,
}

const LIBRARY_FILE: &str = "library.json";

pub fn load_library(root: &Path) -> Library {
    std::fs::read(root.join(LIBRARY_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_library(root: &Path, library: &Library) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|error| format!("无法创建光标目录：{error}"))?;
    let bytes = serde_json::to_vec_pretty(library).map_err(|error| error.to_string())?;
    std::fs::write(root.join(LIBRARY_FILE), bytes).map_err(|error| format!("无法写入光标索引：{error}"))
}

/// 从一组导入文件里为每个角色挑一个光标文件
pub fn select_roles(entries: &[(String, Vec<u8>)]) -> BTreeMap<String, String> {
    let mut by_name: BTreeMap<String, &str> = BTreeMap::new();
    let mut inf: Option<BTreeMap<String, String>> = None;
    for (name, bytes) in entries {
        let lower = name.to_lowercase();
        let base = lower.rsplit('/').next().unwrap_or(&lower).to_string();
        if lower.ends_with(".inf") && inf.is_none() {
            inf = Some(parse_inf(bytes));
        }
        by_name.entry(base).or_insert(name.as_str());
    }

    let mut chosen: BTreeMap<String, String> = BTreeMap::new();
    if let Some(inf) = inf {
        for (role, file) in inf {
            if let Some(original) = by_name.get(&file) {
                chosen.insert(role, (*original).to_string());
            }
        }
    }

    // .inf 没有覆盖到的角色按文件名补齐，每个文件只认一次
    let mut used: HashSet<String> = chosen.values().cloned().collect();
    for (name, _) in entries {
        if !is_cursor_file(name) {
            continue;
        }
        let Some(role) = role_from_name(name) else {
            continue;
        };
        if chosen.contains_key(role) || used.contains(name) {
            continue;
        }
        used.insert(name.clone());
        chosen.insert(role.to_string(), name.clone());
    }
    chosen
}


/// 方案 id：保留小写字母数字，其余折叠为短横线
pub fn slug(raw: &str) -> String {
    let mut out = String::new();
    for character in raw.chars().take(40) {
        let lower = character.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "cursor".into()
    } else {
        trimmed.to_string()
    }
}

/// 在已占用的 id 后追加序号
pub fn unique_id(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    for index in 2.. {
        let candidate = format!("{base}-{index}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_packs_load_from_assets() {
        crate::assets::init_dev_for_tests();
        let packs = builtin_packs();
        assert!(!packs.is_empty());
        assert!(packs.iter().all(|pack| !pack.roles.is_empty()));
        let pack = packs.iter().find(|pack| pack.id == "scheme-1").expect("缺少 scheme-1");
        for rel in pack.roles.values() {
            assert!(pack.files.contains_key(rel), "缺少文件 {rel}");
        }
    }

    #[test]
    fn maps_classic_names() {
        assert_eq!(role_from_name("Normal Select.cur"), Some("arrow"));
        assert_eq!(role_from_name("Working in Background.ani"), Some("appStarting"));
        assert_eq!(role_from_name("Link Select.cur"), Some("hand"));
        assert_eq!(role_from_name("Diagonal Resize 1.cur"), Some("sizeNWSE"));
        assert_eq!(role_from_name("Handwriting.cur"), Some("nwpen"));
        assert_eq!(role_from_name("Person Select.cur"), Some("person"));
        assert_eq!(role_from_name("Busy.ani"), Some("wait"));
    }

    #[test]
    fn parses_inf_scheme() {
        let text = "[Scheme.Custom]\r\nArrow=.\\pointer.cur\r\nHand=.\\hand.cur\r\nNo=\r\n";
        let map = parse_inf(text.as_bytes());
        assert_eq!(map.get("arrow").map(String::as_str), Some("pointer.cur"));
        assert_eq!(map.get("hand").map(String::as_str), Some("hand.cur"));
        assert!(!map.contains_key("no"));
    }

    #[test]
    fn inf_wins_over_heuristics() {
        let entries = vec![
            ("scheme.inf".to_string(), b"[Scheme.X]\r\nArrow=a.cur\r\nHand=b.cur\r\n".to_vec()),
            ("a.cur".to_string(), vec![0]),
            ("b.cur".to_string(), vec![0]),
        ];
        let chosen = select_roles(&entries);
        assert_eq!(chosen.get("arrow").map(String::as_str), Some("a.cur"));
        assert_eq!(chosen.get("hand").map(String::as_str), Some("b.cur"));
    }
}
