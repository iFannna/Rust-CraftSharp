//! 系统光标角色：注册表值名、OCR 常量与 Windows 默认文件。

#[derive(Clone, Copy)]
pub struct Role {
    pub id: &'static str,
    /// HKCU\Control Panel\Cursors 下的值名
    pub value: &'static str,
    /// Windows 默认方案的文件名，空串表示使用系统内置光标
    pub default_file: &'static str,
}

/// 顺序与 Windows 鼠标属性一致，前端按此顺序展示
pub const ROLES: &[Role] = &[
    Role { id: "arrow", value: "Arrow", default_file: "aero_arrow.cur" },
    Role { id: "help", value: "Help", default_file: "aero_helpsel.cur" },
    Role { id: "appStarting", value: "AppStarting", default_file: "aero_working.ani" },
    Role { id: "wait", value: "Wait", default_file: "aero_busy.ani" },
    Role { id: "crosshair", value: "Crosshair", default_file: "" },
    Role { id: "ibeam", value: "IBeam", default_file: "" },
    Role { id: "nwpen", value: "NWPen", default_file: "aero_pen.cur" },
    Role { id: "no", value: "No", default_file: "aero_unavail.cur" },
    Role { id: "sizeNS", value: "SizeNS", default_file: "aero_ns.cur" },
    Role { id: "sizeWE", value: "SizeWE", default_file: "aero_ew.cur" },
    Role { id: "sizeNWSE", value: "SizeNWSE", default_file: "aero_nwse.cur" },
    Role { id: "sizeNESW", value: "SizeNESW", default_file: "aero_nesw.cur" },
    Role { id: "sizeAll", value: "SizeAll", default_file: "aero_move.cur" },
    Role { id: "upArrow", value: "UpArrow", default_file: "aero_up.cur" },
    Role { id: "hand", value: "Hand", default_file: "aero_link.cur" },
    Role { id: "pin", value: "Pin", default_file: "" },
    Role { id: "person", value: "Person", default_file: "" },
];

/// 恢复默认时写入的方案名，与 Windows 自己的命名保持一致
pub const DEFAULT_SCHEME: &str = "Windows Default";
/// 应用自定义光标时写入的方案名
pub const APPLIED_SCHEME: &str = "CraftSharp";

pub fn by_id(id: &str) -> Option<&'static Role> {
    ROLES.iter().find(|role| role.id.eq_ignore_ascii_case(id))
}

pub fn by_value(value: &str) -> Option<&'static Role> {
    ROLES.iter().find(|role| role.value.eq_ignore_ascii_case(value))
}

/// Windows 默认方案某个角色的值，空串表示系统内置光标
pub fn default_value(role: &Role) -> String {
    if role.default_file.is_empty() {
        return String::new();
    }
    format!(r"{}\cursors\{}", system_root(), role.default_file)
}

fn system_root() -> String {
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned())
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
    fn default_value_uses_system_root() {
        let arrow = by_id("arrow").unwrap();
        let value = default_value(arrow);
        assert!(value.ends_with(r"cursors\aero_arrow.cur"));
        assert!(default_value(by_id("crosshair").unwrap()).is_empty());
    }
}
