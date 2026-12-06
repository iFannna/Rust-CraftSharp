use std::path::Path;
use std::process::Command;

use tauri::AppHandle;

use super::MonitorInfo;

#[derive(Clone, Copy, PartialEq)]
enum Desktop {
    Gnome,
    Kde,
    Other,
}

fn desktop() -> Desktop {
    let current = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_uppercase();
    if current.contains("GNOME") || current.contains("UNITY") {
        Desktop::Gnome
    } else if current.contains("KDE") {
        Desktop::Kde
    } else {
        Desktop::Other
    }
}

/// 显示器来自 Tauri 后端：X11 是 XRandR，Wayland 是合成器，两边都能枚举
pub fn monitors(app: &AppHandle) -> Vec<MonitorInfo> {
    let list = app.available_monitors().unwrap_or_default();
    let connectors = x11_connectors();
    let mut result = Vec::new();
    for (index, monitor) in list.iter().enumerate() {
        let position = monitor.position();
        let size = monitor.size();
        let left = position.x;
        let top = position.y;
        let right = left + size.width as i32;
        let bottom = top + size.height as i32;
        if right <= left || bottom <= top {
            continue;
        }
        let primary = left <= 0 && top <= 0 && right > 0 && bottom > 0;
        // Tauri 在 Linux 返回的是显示器型号，双胞胎屏会重名；X11 下换回连接器名
        let mut name = monitor
            .name()
            .cloned()
            .unwrap_or_else(|| format!("monitor-{index}"));
        if let Some((connector, ..)) = connectors.iter().find(|(_, x, y, w, h)| {
            *x == left && *y == top && *w == size.width as i32 && *h == size.height as i32
        }) {
            name = connector.clone();
        }
        result.push(MonitorInfo {
            device_path: name,
            left,
            top,
            right,
            bottom,
            primary,
            scale_factor: monitor.scale_factor().max(0.5),
        });
    }
    if !result.iter().any(|monitor| monitor.primary) {
        if let Some(first) = result.first_mut() {
            first.primary = true;
        }
    }
    result.sort_by_key(|monitor| (monitor.left, monitor.top));
    result
}

/// XRandR 的显示器名称与物理矩形；Wayland 会话下为空，退回 Tauri 名称
fn x11_connectors() -> Vec<(String, i32, i32, i32, i32)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::ConnectionExt as _;

    let Ok((conn, screen)) = x11rb::connect(None) else {
        return Vec::new();
    };
    let root = conn.setup().roots[screen].root;
    let Ok(cookie) = conn.randr_get_monitors(root, true) else {
        return Vec::new();
    };
    let Ok(reply) = cookie.reply() else {
        return Vec::new();
    };
    reply
        .monitors
        .iter()
        .filter_map(|monitor| {
            let name = conn.get_atom_name(monitor.name).ok()?.reply().ok()?;
            Some((
                String::from_utf8_lossy(&name.name).into_owned(),
                monitor.x as i32,
                monitor.y as i32,
                monitor.width as i32,
                monitor.height as i32,
            ))
        })
        .collect()
}

fn file_uri(path: &Path) -> String {
    let text = path.to_string_lossy();
    let mut uri = String::from("file://");
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(*byte as char)
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

fn gsettings(key: &str, value: &str) -> Result<(), String> {
    let status = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.background", key, value])
        .status()
        .map_err(|error| format!("无法调用 gsettings：{error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("写入 GNOME 壁纸设置失败".into())
    }
}

/// GNOME 只提供整屏设置；zoom 对应填充，spanned 对应拼接
fn gnome_set(path: &Path, options: &str) -> Result<(), String> {
    let uri = file_uri(path);
    // 文件刚重新下载时，同一 URI 仍对应 GNOME 里旧的加载失败结果，先清空强制重载
    let fresh = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age < std::time::Duration::from_secs(10));
    if fresh {
        let _ = gsettings("picture-uri", "");
        let _ = gsettings("picture-uri-dark", "");
    }
    gsettings("picture-uri", &uri)?;
    let _ = gsettings("picture-uri-dark", &uri);
    let _ = gsettings("picture-options", options);
    Ok(())
}

fn command_ok(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|error| format!("无法调用 {program}：{error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} 执行失败"))
    }
}

fn xwallpaper(program: &str, args: &[&str]) -> Result<(), String> {
    command_ok(program, args)
}

pub fn apply(path: &Path) -> Result<(), String> {
    let file = path.to_string_lossy().into_owned();
    match desktop() {
        Desktop::Gnome => gnome_set(path, "zoom"),
        Desktop::Kde => command_ok("plasma-apply-wallpaperimage", &[&file]),
        Desktop::Other => xwallpaper("xwallpaper", &["--zoom", &file])
            .or_else(|_| command_ok("feh", &["--bg-fill", &file])),
    }
}

pub fn set_for(device: &str, path: &Path) -> Result<(), String> {
    match desktop() {
        Desktop::Gnome | Desktop::Kde => Err("当前桌面不支持每屏独立壁纸".into()),
        Desktop::Other => {
            let file = path.to_string_lossy().into_owned();
            xwallpaper("xwallpaper", &["--output", device, "--zoom", &file])
        }
    }
}

pub fn apply_span(source: &Path) -> Result<(), String> {
    match desktop() {
        Desktop::Gnome => gnome_set(source, "spanned"),
        _ => Err("当前桌面不支持跨屏拼接壁纸".into()),
    }
}

pub fn per_monitor() -> bool {
    desktop() == Desktop::Other && command_exists("xwallpaper")
}

fn command_exists(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}
