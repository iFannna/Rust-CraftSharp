//! Linux 光标主题：把 .cur/.ani 转成 Xcursor 主题，并切换桌面光标设置。
//!
//! 主题装在 `~/.local/share/icons/CraftSharp`，缺失的角色由 `Inherits`
//! 回落到应用前的主题；GNOME 走 gsettings，KDE/Xfce 走各自的命令。

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::decode;
use super::roles::{self, Role};
use super::xcursor;

pub const THEME: &str = "CraftSharp";
const FALLBACK_THEMES: &[&str] = &["Yaru", "Adwaita", "hicolor"];
const PREVIOUS: &str = "previous-theme";

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn data_home() -> PathBuf {
    match env::var_os("XDG_DATA_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => home().join(".local/share"),
    }
}

fn config_home() -> PathBuf {
    match env::var_os("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => home().join(".config"),
    }
}

/// Xcursor 默认只搜索 ~/.icons，XDG 目录仅作图标主题的兼容入口
pub fn theme_dir() -> PathBuf {
    home().join(".icons").join(THEME)
}

fn data_theme_dir() -> PathBuf {
    data_home().join("icons").join(THEME)
}

fn icon_roots() -> Vec<PathBuf> {
    let mut roots = vec![home().join(".icons"), data_home().join("icons")];
    let dirs = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for dir in dirs.split(':').filter(|dir| !dir.is_empty()) {
        let path = PathBuf::from(dir).join("icons");
        if !roots.contains(&path) {
            roots.push(path);
        }
    }
    let system = PathBuf::from("/usr/share/icons");
    if !roots.contains(&system) {
        roots.push(system);
    }
    roots
}

fn find_command(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    env::split_paths(&paths).map(|dir| dir.join(name)).find(|path| path.is_file())
}

fn theme_index(theme: &str) -> Option<PathBuf> {
    icon_roots().into_iter().map(|root| root.join(theme).join("index.theme")).find(|path| path.is_file())
}

fn index_inherits(theme: &str) -> Vec<String> {
    let Some(path) = theme_index(theme) else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "Inherits" {
            return value
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect();
        }
    }
    Vec::new()
}

/// 主题自身加 Inherits 链，按顺序查找光标文件
fn theme_chain(theme: &str) -> Vec<String> {
    let mut chain = vec![theme.to_string()];
    let mut seen: HashSet<String> = chain.iter().cloned().collect();
    let mut index = 0;
    while index < chain.len() && chain.len() < 8 {
        let current = chain[index].clone();
        for parent in index_inherits(&current) {
            if seen.insert(parent.clone()) {
                chain.push(parent);
            }
        }
        index += 1;
    }
    chain
}

fn theme_file(theme: &str, role: &Role) -> Option<PathBuf> {
    for name in theme_chain(theme) {
        for root in icon_roots() {
            for cursor in role.xcursor {
                let path = root.join(&name).join("cursors").join(cursor);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn gsettings_value() -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "cursor-theme"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let name = text.trim().trim_matches(&['\'', '"'][..]).trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn gtk_cursor_theme() -> Option<String> {
    for version in ["gtk-4.0", "gtk-3.0"] {
        let path = config_home().join(version).join("settings.ini");
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() == "gtk-cursor-theme-name" {
                let name = value.trim();
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
    }
    None
}

fn system_default_theme() -> String {
    if let Some(name) = index_inherits("default").into_iter().next() {
        return name;
    }
    for theme in FALLBACK_THEMES {
        if icon_roots().iter().any(|root| root.join(theme).join("cursors").is_dir()) {
            return (*theme).to_string();
        }
    }
    "Adwaita".into()
}

pub fn active_theme() -> String {
    gsettings_value()
        .or_else(gtk_cursor_theme)
        .unwrap_or_else(system_default_theme)
}

/// 「系统默认」预览与应用前的继承主题；本应用已生效时读 index.theme 的 Inherits
pub fn default_theme() -> String {
    let active = active_theme();
    if active != THEME {
        return active;
    }
    index_inherits(THEME)
        .into_iter()
        .next()
        .unwrap_or_else(system_default_theme)
}

pub fn current_paths() -> BTreeMap<&'static str, PathBuf> {
    let theme = active_theme();
    let mut paths = BTreeMap::new();
    for role in roles::ROLES {
        if let Some(path) = theme_file(&theme, role) {
            paths.insert(role.id, path);
        }
    }
    paths
}

pub fn default_paths() -> BTreeMap<&'static str, PathBuf> {
    let theme = default_theme();
    let mut paths = BTreeMap::new();
    for role in roles::ROLES {
        let found = theme_file(&theme, role).or_else(|| {
            FALLBACK_THEMES
                .iter()
                .find_map(|fallback| theme_file(fallback, role))
        });
        if let Some(path) = found {
            paths.insert(role.id, path);
        }
    }
    paths
}

fn write_theme(values: &[(&'static Role, Option<Vec<u8>>)]) -> Result<(), String> {
    let mut encoded: Vec<(&'static Role, Vec<u8>)> = Vec::new();
    for (role, bytes) in values {
        let Some(bytes) = bytes else {
            continue;
        };
        let frames = decode::all_frames(bytes)
            .ok_or_else(|| format!("无法解析 {} 光标", role.id))?;
        let data = xcursor::encode(&frames);
        if data.is_empty() {
            return Err(format!("{} 光标没有可用帧", role.id));
        }
        // 落盘前先自校验，避免把坏文件写成系统主题
        if xcursor::read(&data).is_none() {
            return Err(format!("{} 光标编码失败", role.id));
        }
        encoded.push((*role, data));
    }
    if encoded.is_empty() {
        return Err("没有可应用的光标".into());
    }

    let dir = theme_dir();
    let cursors = dir.join("cursors");
    if cursors.exists() {
        fs::remove_dir_all(&cursors).map_err(|error| format!("无法清理旧主题：{error}"))?;
    }
    fs::create_dir_all(&cursors).map_err(|error| format!("无法创建主题目录：{error}"))?;

    for (role, data) in &encoded {
        let primary = role.xcursor[0];
        fs::write(cursors.join(primary), data).map_err(|error| format!("无法写入 {primary}：{error}"))?;
        for alias in &role.xcursor[1..] {
            let link = cursors.join(alias);
            #[cfg(unix)]
            std::os::unix::fs::symlink(primary, &link)
                .map_err(|error| format!("无法创建别名 {alias}：{error}"))?;
        }
    }

    let inherit = default_theme();
    let index = format!(
        "[Icon Theme]\nName=CraftSharp\nComment=CraftSharp cursors\nInherits={inherit}\n"
    );
    fs::write(dir.join("index.theme"), index).map_err(|error| format!("无法写入 index.theme：{error}"))?;
    if inherit != THEME {
        fs::write(dir.join(PREVIOUS), &inherit)
            .map_err(|error| format!("无法记录原光标主题：{error}"))?;
    }

    // 图标主题规范走 XDG 目录，链接到 Xcursor 的默认路径
    let xdg = data_theme_dir();
    if let Some(parent) = xdg.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建图标目录：{error}"))?;
    }
    if fs::symlink_metadata(&xdg).is_ok() {
        if xdg.is_dir() && !xdg.is_symlink() {
            let _ = fs::remove_dir_all(&xdg);
        } else {
            let _ = fs::remove_file(&xdg);
        }
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&dir, &xdg)
        .map_err(|error| format!("无法链接图标主题：{error}"))?;
    Ok(())
}

fn set_theme(name: &str) -> Result<(), String> {
    if let Some(gsettings) = find_command("gsettings") {
        let status = Command::new(gsettings)
            .args(["set", "org.gnome.desktop.interface", "cursor-theme", name])
            .status();
        if matches!(status, Ok(status) if status.success()) && gsettings_value().as_deref() == Some(name) {
            return Ok(());
        }
    }
    if let Some(plasma) = find_command("plasma-apply-cursortheme") {
        if matches!(Command::new(plasma).arg(name).status(), Ok(status) if status.success()) {
            return Ok(());
        }
    }
    if let Some(xfconf) = find_command("xfconf-query") {
        let status = Command::new(xfconf)
            .args(["-c", "xsettings", "-p", "/Gtk/CursorThemeName", "-s", name])
            .status();
        if matches!(status, Ok(status) if status.success()) {
            return Ok(());
        }
    }
    Err("无法写入桌面光标主题，请在桌面会话中重试".into())
}

fn reset_theme() -> Result<(), String> {
    if let Some(gsettings) = find_command("gsettings") {
        let status = Command::new(gsettings)
            .args(["reset", "org.gnome.desktop.interface", "cursor-theme"])
            .status();
        if matches!(status, Ok(status) if status.success()) {
            if gsettings_value().as_deref() != Some(THEME) {
                return Ok(());
            }
        }
    }
    set_theme(&system_default_theme())
}

/// 让 X11 与 XWayland 下新启动的应用也读取主题
fn xcursor_resources(name: &str) {
    if env::var_os("DISPLAY").is_none() || find_command("xrdb").is_none() {
        return;
    }
    let Ok(mut child) = Command::new("xrdb").arg("-merge").stdin(Stdio::piped()).spawn() else {
        return;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "Xcursor.theme: {name}");
    }
    let _ = child.wait();
}

pub fn apply(values: &[(&'static Role, Option<Vec<u8>>)]) -> Result<(), String> {
    write_theme(values)?;
    verify()?;
    set_theme(THEME)?;
    xcursor_resources(THEME);
    Ok(())
}

pub fn restore() -> Result<(), String> {
    // 系统当前不是本方案时不改桌面设置，只清理残留目录
    if active_theme() != THEME {
        for dir in [theme_dir(), data_theme_dir()] {
            if fs::symlink_metadata(&dir).is_err() {
                continue;
            }
            if dir.is_dir() && !dir.is_symlink() {
                let _ = fs::remove_dir_all(&dir);
            } else {
                let _ = fs::remove_file(&dir);
            }
        }
        return Ok(());
    }
    // 优先回到应用前的主题，避免把发行版默认的 Yaru 重置成 Adwaita
    let previous = fs::read_to_string(theme_dir().join(PREVIOUS))
        .ok()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty() && name != THEME);
    if let Some(name) = &previous {
        set_theme(name)?;
    } else {
        reset_theme()?;
    }
    xcursor_resources(previous.as_deref().unwrap_or(&system_default_theme()));
    for dir in [theme_dir(), data_theme_dir()] {
        if fs::symlink_metadata(&dir).is_err() {
            continue;
        }
        if dir.is_dir() && !dir.is_symlink() {
            fs::remove_dir_all(&dir).map_err(|error| format!("无法删除主题目录：{error}"))?;
        } else {
            fs::remove_file(&dir).map_err(|error| format!("无法删除主题链接：{error}"))?;
        }
    }
    Ok(())
}

/// 应用后读回的校验：主题目录里的每个主名都必须是可解析的 Xcursor
pub fn verify() -> Result<(), String> {
    let dir = theme_dir().join("cursors");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Err("主题目录不存在".into());
    };
    let mut count = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some() || !path.is_file() {
            continue;
        }
        let bytes = fs::read(&path).map_err(|error| format!("无法读取 {}：{error}", path.display()))?;
        if xcursor::read(&bytes).is_none() {
            return Err(format!("{} 不是有效的 Xcursor", path.display()));
        }
        count += 1;
    }
    if count == 0 {
        return Err("主题里没有光标文件".into());
    }
    Ok(())
}
