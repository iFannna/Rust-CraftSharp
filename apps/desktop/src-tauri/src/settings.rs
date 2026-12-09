//! settings.json：配置的唯一真源。前端只提交字段补丁，Rust 合并、落盘并广播快照。

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter};

pub const CHANGED_EVENT: &str = "settings-changed";

/// 与设置面板的分区顺序一致
const ORDER: &[&str] = &[
    "system",
    "tray",
    "appearance",
    "wallpaper",
    "player",
    "statusBar",
    "hotbar",
    "hudElements",
    "bossBars",
    "inventory",
    "hotkeys",
];

const SYSTEM: &[&str] = &[
    "language",
    "autoStart",
    "defaultOpenSettings",
    "rememberWindowPosition",
    "rememberWindowSize",
    "rememberCardStates",
    "rememberNavSelection",
    "distinguishModifiers",
    "animationFps",
    "cardExpandedStates",
    "windowPosition",
    "windowSize",
    "windowMaximized",
    "lastSection",
];
const APPEARANCE: &[&str] = &["appIcon", "theme", "font", "fontSize"];
const STATUS_BAR: &[&str] = &[
    "visible",
    "locked",
    "rememberPosition",
    "position",
    "positionHeight",
];
const HOTBAR: &[&str] = &[
    "visible",
    "hoverEffect",
    "showFileName",
    "fileNameColor",
    "fileNameItalic",
    "clickMode",
    "leftOffhand",
    "rightOffhand",
    "showTargetIcon",
];
const INVENTORY: &[&str] = &[
    "style",
    "clickMode",
    "visible",
    "locked",
    "rememberPosition",
    "position",
    "sharedData",
    "hoverEffect",
    "grayOverlay",
    "grayOverlayOpacity",
    "hideStatusBar",
    "fileNameColor",
    "showTooltip",
    "tooltipShowFileName",
    "tooltipShowOriginalName",
    "tooltipShowFilePath",
    "tooltipShowFileType",
    "showModel",
    "bookshelfCount",
    "recipeBookSurvival",
    "recipeBookCrafting",
    "enchantSound",
    "enchantVolume",
    "anvilSound",
    "anvilVolume",
    "anvilOpenSound",
    "grindstoneSound",
    "grindstoneVolume",
];
const HUD: &[&str] = &[
    "elements",
    "crosshairVisible",
    "crosshairTopMost",
    "attackIndicatorVisible",
    "attackIndicator",
];
const ELEMENTS: &[&str] = &["expBar", "health", "food", "air", "absorbing", "armor"];
const ELEMENT: &[&str] = &[
    "iconStyle",
    "visible",
    "regenAnimation",
    "dataMappingEnabled",
    "dataMappingType",
    "customValueEnabled",
    "currentValue",
    "maxValue",
    "saturationValue",
    "inventoryHurtAnimation",
    "levelMappingEnabled",
    "levelMappingType",
    "levelCustomValueEnabled",
    "levelCurrentValue",
];
const ATTACK: &[&str] = &[
    "dataMappingEnabled",
    "dataMappingType",
    "customValueEnabled",
    "currentValue",
];
const BOSS: &[&str] = &[
    "id",
    "color",
    "notch",
    "name",
    "enabled",
    "dataMappingEnabled",
    "dataMappingType",
    "customValueEnabled",
    "currentValue",
];
const HOTKEYS: &[&str] = &[
    "settings",
    "statusBar",
    "inventory",
    "crosshair",
    "desktopIcons",
    "dropItem",
    "openInventory",
];
const TRAY: &[&str] = &["clicks", "menu"];
const CLICKS: &[&str] = &["single", "double", "middle", "right"];
const MENU: &[&str] = &["id", "visible"];
const PLAYER: &[&str] = &["skinPath", "skinType", "skinName"];
const WALLPAPER: &[&str] = &[
    "mode",
    "currentId",
    "title",
    "type",
    "localPath",
    "monitors",
    "span",
    "transforms",
];
const ENTRY: &[&str] = &["id", "title", "type", "localPath", "previewPath"];
const TRANSFORM: &[&str] = &["zoom", "offsetX", "offsetY"];
const POSITION: &[&str] = &["x", "y"];
const SIZE: &[&str] = &["width", "height"];

/// 设置面板里卡片的展开顺序
const CARDS: &[&str] = &[
    "System_TrayMenu",
    "HudElement_StatusBar",
    "HudElement_Hotbar",
    "HudElement_ExpBar",
    "HudElement_Health",
    "HudElement_Food",
    "HudElement_Air",
    "HudElement_Absorbing",
    "HudElement_Armor",
    "HudElement_Crosshair",
    "HudElement_AttackIndicator",
    "HudElement_BossBar",
    "InventoryTitle",
    "TooltipTitle",
    "SurvivalInventoryTitle",
    "CreativeInventoryTitle",
    "ChestTitle",
    "LargeChestTitle",
    "CraftingTableTitle",
    "EnchantmentTableTitle",
    "BeaconTitle",
    "AnvilTitle",
    "GrindstoneTitle",
    "CartographyTableTitle",
    "StonecutterTitle",
    "LoomTitle",
    "SmithingTableTitle",
    "VillagerTitle",
    "HorseTitle",
    "DonkeyTitle",
    "CamelTitle",
    "LlamaTitle",
    "NautilusTitle",
];

#[derive(Clone, Serialize)]
pub struct Snapshot {
    /// None 表示首次启动还没有配置文件
    pub config: Option<Value>,
    pub gen: u64,
}

struct State {
    config: Value,
    gen: u64,
    loaded: bool,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> MutexGuard<'static, State> {
    STATE
        .get_or_init(|| {
            Mutex::new(State {
                config: Value::Object(Map::new()),
                gen: 0,
                loaded: false,
            })
        })
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

fn path(app: &AppHandle) -> PathBuf {
    crate::paths::settings(app)
}

fn parse(text: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if !value.is_object() {
        return Err("设置必须是 JSON 对象".into());
    }
    Ok(value)
}

fn keep_known(config: &mut Value) {
    if let Some(object) = config.as_object_mut() {
        object.retain(|key, _| ORDER.contains(&key.as_str()));
    }
}

/// 启动时读入配置；只调用一次
pub fn init(app: &AppHandle) {
    let Ok(text) = fs::read_to_string(path(app)) else {
        return;
    };
    let Ok(mut config) = parse(&text) else {
        return;
    };
    keep_known(&mut config);
    let mut state = state();
    state.config = config;
    state.loaded = true;
    let _ = write_file(app, &state.config);
}

pub fn snapshot() -> Snapshot {
    let state = state();
    Snapshot {
        config: state.loaded.then(|| state.config.clone()),
        gen: state.gen,
    }
}

/// 原生层读取配置，如动画帧率与界面语言
pub fn value() -> Value {
    state().config.clone()
}

pub fn animation_fps() -> Option<String> {
    value()
        .get("system")?
        .get("animationFps")?
        .as_str()
        .map(str::to_owned)
}

fn exp_bar(config: &Value) -> Option<&Value> {
    config.get("hudElements")?.get("elements")?.get("expBar")
}

/// 自定义经验等级：仅在开启等级数字自定义值时返回，供附魔扣除使用
pub fn custom_exp_level() -> Option<i32> {
    let config = value();
    let exp = exp_bar(&config)?;
    // 与前端默认值一致：缺省视为开启、等级为 0
    if !exp
        .get("levelCustomValueEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        return None;
    }
    let level = exp
        .get("levelCurrentValue")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    Some(level.clamp(0, i32::MAX as i64) as i32)
}

/// 写入自定义经验等级：只改 expBar.levelCurrentValue，其余字段原样保留
pub fn set_custom_exp_level(app: &AppHandle, value: i64) -> Result<(), String> {
    let mut state = state();
    {
        let mut current = state.config.clone();
        let hud = current
            .as_object_mut()
            .ok_or_else(|| "设置必须是 JSON 对象".to_string())?;
        let hud = hud
            .entry("hudElements")
            .or_insert_with(|| Value::Object(Map::new()));
        if !hud.is_object() {
            *hud = Value::Object(Map::new());
        }
        let elements = hud
            .as_object_mut()
            .unwrap()
            .entry("elements")
            .or_insert_with(|| Value::Object(Map::new()));
        if !elements.is_object() {
            *elements = Value::Object(Map::new());
        }
        let exp = elements
            .as_object_mut()
            .unwrap()
            .entry("expBar")
            .or_insert_with(|| Value::Object(Map::new()));
        if !exp.is_object() {
            *exp = Value::Object(Map::new());
        }
        let exp = exp.as_object_mut().unwrap();
        exp.entry("levelCustomValueEnabled")
            .or_insert(Value::Bool(true));
        exp.insert("levelCurrentValue".into(), Value::from(value));
        state.config = current;
    }
    if let Err(error) = write_file(app, &state.config) {
        drop(state);
        emit(app, &snapshot());
        return Err(error);
    }
    state.loaded = true;
    let snapshot = Snapshot {
        config: Some(state.config.clone()),
        gen: state.gen,
    };
    drop(state);
    emit(app, &snapshot);
    Ok(())
}

fn key_order(path: &str) -> Option<&'static [&'static str]> {
    match path {
        "" => Some(ORDER),
        "system" => Some(SYSTEM),
        "system.cardExpandedStates" => Some(CARDS),
        "system.windowPosition" | "statusBar.position" | "inventory.position" => Some(POSITION),
        "system.windowSize" => Some(SIZE),
        "appearance" => Some(APPEARANCE),
        "statusBar" => Some(STATUS_BAR),
        "hotbar" => Some(HOTBAR),
        "inventory" => Some(INVENTORY),
        "hudElements" => Some(HUD),
        "hudElements.elements" => Some(ELEMENTS),
        "hudElements.attackIndicator" => Some(ATTACK),
        "bossBars[]" => Some(BOSS),
        "hotkeys" => Some(HOTKEYS),
        "tray" => Some(TRAY),
        "tray.clicks" => Some(CLICKS),
        "tray.menu[]" => Some(MENU),
        "player" => Some(PLAYER),
        "wallpaper" => Some(WALLPAPER),
        "wallpaper.span" => Some(ENTRY),
        _ if path.starts_with("hudElements.elements.") => Some(ELEMENT),
        _ if path.starts_with("wallpaper.monitors.") => Some(ENTRY),
        _ if path.starts_with("wallpaper.transforms.") => Some(TRANSFORM),
        _ => None,
    }
}

fn indent(text: &mut String, depth: usize) {
    for _ in 0..depth {
        text.push_str("  ");
    }
}

fn object_keys<'a>(map: &'a Map<String, Value>, path: &str) -> Vec<&'a str> {
    let mut keys: Vec<&'a str> = Vec::new();
    if let Some(order) = key_order(path) {
        for key in order {
            if map.contains_key(*key) {
                keys.push(key);
            }
        }
    }
    for key in map.keys() {
        if !keys.contains(&key.as_str()) {
            keys.push(key);
        }
    }
    keys
}

fn write_value(value: &Value, path: &str, depth: usize, text: &mut String) {
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                text.push_str("{}");
                return;
            }
            text.push_str("{\n");
            let keys = object_keys(map, path);
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    text.push_str(",\n");
                }
                indent(text, depth + 1);
                text.push_str(&serde_json::to_string(key).unwrap_or_else(|_| "\"\"".into()));
                text.push_str(": ");
                let child = if path.is_empty() {
                    (*key).to_string()
                } else {
                    format!("{path}.{key}")
                };
                write_value(&map[*key], &child, depth + 1, text);
            }
            text.push('\n');
            indent(text, depth);
            text.push('}');
        }
        Value::Array(items) => {
            if items.is_empty() {
                text.push_str("[]");
                return;
            }
            text.push_str("[\n");
            let child = format!("{path}[]");
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push_str(",\n");
                }
                indent(text, depth + 1);
                write_value(item, &child, depth + 1, text);
            }
            text.push('\n');
            indent(text, depth);
            text.push(']');
        }
        _ => text.push_str(&value.to_string()),
    }
}

fn write_file(app: &AppHandle, config: &Value) -> Result<(), String> {
    let path = path(app);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }

    let mut text = String::new();
    write_value(config, "", 0, &mut text);
    text.push('\n');

    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|error| error.to_string())?;
    fs::rename(&temp, &path).map_err(|error| error.to_string())
}

/// 把内存中的配置写回文件；恢复出厂清理完成后调用
pub fn persist(app: &AppHandle) -> Result<(), String> {
    let state = state();
    write_file(app, &state.config)
}

fn emit(app: &AppHandle, snapshot: &Snapshot) {
    let _ = app.emit(CHANGED_EVENT, snapshot.clone());
}

/// 合并补丁：分区做一层合并，嵌套值与数组整体替换。
fn merge_section(config: &mut Value, patch: &Value) {
    let (Some(target), Some(incoming)) = (config.as_object_mut(), patch.as_object()) else {
        *config = patch.clone();
        return;
    };
    for (key, value) in incoming {
        match (target.get_mut(key), value) {
            (Some(Value::Object(section)), Value::Object(fields)) => {
                for (field, next) in fields {
                    section.insert(field.clone(), next.clone());
                }
            }
            _ => {
                target.insert(key.clone(), value.clone());
            }
        }
    }
}

/// 字段补丁；代数不匹配说明窗口还停在恢复出厂之前，直接回传当前快照。
pub fn patch(app: &AppHandle, patch: Value, gen: u64) -> Result<(), String> {
    if !patch.is_object() {
        return Err("设置补丁必须是 JSON 对象".into());
    }
    let mut state = state();
    if gen != state.gen {
        drop(state);
        emit(app, &snapshot());
        return Ok(());
    }
    let mut next = state.config.clone();
    merge_section(&mut next, &patch);
    if let Err(error) = write_file(app, &next) {
        drop(state);
        emit(app, &snapshot());
        return Err(error);
    }
    state.config = next;
    state.loaded = true;
    let snapshot = Snapshot {
        config: Some(state.config.clone()),
        gen: state.gen,
    };
    drop(state);
    emit(app, &snapshot);
    Ok(())
}

/// 恢复出厂：换默认配置并推进代数，旧窗口的未提交补丁随即失效
pub fn reset(app: &AppHandle, payload: &str) -> Result<(), String> {
    let next = parse(payload)?;
    let snapshot = {
        let mut state = state();
        state.gen = state.gen.wrapping_add(1);
        state.config = next;
        state.loaded = true;
        Snapshot {
            config: Some(state.config.clone()),
            gen: state.gen,
        }
    };
    emit(app, &snapshot);
    Ok(())
}

/// 页面脚本执行前注入快照，并写入供动态窗口同步读取的缓存
pub fn init_script() -> String {
    let snapshot = snapshot();
    let literal = serde_json::to_string(&snapshot).unwrap_or_else(|_| "null".into());
    format!(
        "window.__CRAFTSHARP_SNAPSHOT__={literal};\
         try{{localStorage.setItem(\"craftsharp.config.cache\",JSON.stringify(window.__CRAFTSHARP_SNAPSHOT__))}}catch(e){{}}"
    )
}
