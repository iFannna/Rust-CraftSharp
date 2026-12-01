//! 系统光标角色：注册表值名、OCR 常量与 Windows 默认文件。

use std::path::PathBuf;

#[derive(Clone, Copy)]
pub struct Role {
    pub id: &'static str,
    /// HKCU\Control Panel\Cursors 下的值名
    pub value: &'static str,
    /// Windows 默认方案的文件名，空串表示使用系统内置光标
    #[cfg_attr(not(windows), allow(dead_code))]
    pub default_file: &'static str,
    /// Linux 主题里的 Xcursor 名称，首项为主名，其余写别名
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    pub xcursor: &'static [&'static str],
}

/// 展示顺序：常用指针在前，系统状态与特殊指针在后
pub const ROLES: &[Role] = &[
    Role { id: "arrow", value: "Arrow", default_file: "aero_arrow.cur",
        xcursor: &["left_ptr", "default", "top_left_arrow", "arrow", "left-arrow"] },
    Role { id: "ibeam", value: "IBeam", default_file: "",
        xcursor: &["xterm", "text", "ibeam"] },
    Role { id: "hand", value: "Hand", default_file: "aero_link.cur",
        xcursor: &["hand2", "hand", "pointer", "pointing_hand"] },
    Role { id: "wait", value: "Wait", default_file: "aero_busy.ani",
        xcursor: &["watch", "wait"] },
    Role { id: "sizeNS", value: "SizeNS", default_file: "aero_ns.cur",
        xcursor: &["sb_v_double_arrow", "ns-resize", "v_double_arrow", "size_ver", "row-resize", "n-resize", "s-resize", "split_v"] },
    Role { id: "sizeWE", value: "SizeWE", default_file: "aero_ew.cur",
        xcursor: &["sb_h_double_arrow", "ew-resize", "h_double_arrow", "size_hor", "col-resize", "e-resize", "w-resize", "split_h"] },
    Role { id: "sizeNWSE", value: "SizeNWSE", default_file: "aero_nwse.cur",
        xcursor: &["fd_double_arrow", "nwse-resize", "size_fdiag", "nw-resize", "se-resize"] },
    Role { id: "sizeNESW", value: "SizeNESW", default_file: "aero_nesw.cur",
        xcursor: &["bd_double_arrow", "nesw-resize", "size_bdiag", "ne-resize", "sw-resize"] },
    Role { id: "sizeAll", value: "SizeAll", default_file: "aero_move.cur",
        xcursor: &["fleur", "move", "size_all", "all-scroll", "grabbing"] },
    Role { id: "help", value: "Help", default_file: "aero_helpsel.cur",
        xcursor: &["question_arrow", "help", "whats_this", "left_ptr_help"] },
    Role { id: "no", value: "No", default_file: "aero_unavail.cur",
        xcursor: &["crossed_circle", "not-allowed", "no-drop", "forbidden"] },
    Role { id: "appStarting", value: "AppStarting", default_file: "aero_working.ani",
        xcursor: &["left_ptr_watch", "progress", "half-busy"] },
    Role { id: "upArrow", value: "UpArrow", default_file: "aero_up.cur",
        xcursor: &["up-arrow", "up_arrow", "center_ptr"] },
    Role { id: "crosshair", value: "Crosshair", default_file: "",
        xcursor: &["crosshair", "cross"] },
    Role { id: "nwpen", value: "NWPen", default_file: "aero_pen.cur",
        xcursor: &["pencil", "pen"] },
    Role { id: "pin", value: "Pin", default_file: "",
        xcursor: &["pin"] },
    Role { id: "person", value: "Person", default_file: "",
        xcursor: &["person"] },
];

/// 恢复默认时写入的方案名，与 Windows 自己的命名保持一致
#[cfg_attr(not(windows), allow(dead_code))]
pub const DEFAULT_SCHEME: &str = "Windows Default";
/// 应用自定义光标时写入的方案名
#[cfg_attr(not(windows), allow(dead_code))]
pub const APPLIED_SCHEME: &str = "CraftSharp";

pub fn by_id(id: &str) -> Option<&'static Role> {
    ROLES.iter().find(|role| role.id.eq_ignore_ascii_case(id))
}

pub fn by_value(value: &str) -> Option<&'static Role> {
    ROLES.iter().find(|role| role.value.eq_ignore_ascii_case(value))
}

/// Windows 默认方案某个角色的值，空串表示系统内置光标
#[cfg_attr(not(windows), allow(dead_code))]
pub fn default_value(role: &Role) -> String {
    if role.default_file.is_empty() {
        return String::new();
    }
    format!(r"{}\cursors\{}", system_root(), role.default_file)
}

fn system_root() -> String {
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned())
}

/// 预览用文件：注册表值为空的角色使用系统内置光标，从系统目录取同款文件
#[cfg_attr(not(windows), allow(dead_code))]
pub fn preview_file(role: &Role) -> Option<PathBuf> {
    let file = if role.default_file.is_empty() {
        match role.id {
            "crosshair" => "cross_r.cur",
            "ibeam" => "beam_r.cur",
            "pin" => "aero_pin.cur",
            "person" => "aero_person.cur",
            _ => return None,
        }
    } else {
        role.default_file
    };
    Some(PathBuf::from(system_root()).join("cursors").join(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_ids_and_values_are_unique() {
        let mut ids = std::collections::HashSet::new();
        let mut values = std::collections::HashSet::new();
        for role in ROLES {
            assert!(ids.insert(role.id));
            assert!(values.insert(role.value));
        }
    }

    #[test]
    fn xcursor_names_are_unique() {
        let mut names = std::collections::HashSet::new();
        for role in ROLES {
            assert!(!role.xcursor.is_empty());
            for name in role.xcursor {
                assert!(names.insert(*name), "重复的 Xcursor 名称：{name}");
            }
        }
    }

    #[test]
    fn default_value_uses_system_root() {
        let arrow = by_id("arrow").unwrap();
        let value = default_value(arrow);
        assert!(value.ends_with(r"cursors\aero_arrow.cur"));
        assert!(default_value(by_id("crosshair").unwrap()).is_empty());
    }
}
