//! HKCU\Control Panel\Cursors 方案读写与刷新。
//!
//! Windows 应用光标方案的标准路径：先把各角色文件写进注册表，
//! 再发 SPI_SETCURSORS 让系统按注册表重新加载，重启后依然有效。

use std::collections::BTreeMap;

use super::roles;

const SUBKEY: &str = "Control Panel\\Cursors";

pub fn read_all() -> Result<BTreeMap<String, String>, String> {
    let mut values = BTreeMap::new();
    for role in roles::ROLES {
        if let Some(value) = read_value(role.value)? {
            values.insert(role.id.to_string(), expand(&value));
        }
    }
    Ok(values)
}

/// 按角色写入整份方案；values 与角色一一对应，顺序即写入顺序
pub fn write_all(values: &[(&'static roles::Role, String)], scheme: &str) -> Result<(), String> {
    write_values(values, scheme)
}

pub fn refresh() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPIF_SENDCHANGE, SPI_SETCURSORS,
        };
        // SPI_SETCURSORS 不接受 SPIF_UPDATEINIFILE，带上会返回假失败
        // SAFETY: 无输入缓冲区的系统光标重载
        unsafe {
            SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("系统光标替换暂只支持 Windows".into())
    }
}

/// 展开注册表值里的 %SystemRoot% 一类环境变量
pub fn expand(path: &str) -> String {
    if !path.contains('%') {
        return path.to_owned();
    }
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            match std::env::var(name) {
                Ok(value) => out.push_str(&value),
                Err(_) => {
                    out.push('%');
                    out.push_str(name);
                    out.push('%');
                }
            }
            rest = &after[end + 1..];
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(windows)]
fn open_key(write: bool) -> Result<windows::Win32::System::Registry::HKEY, String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS,
    };

    let access: REG_SAM_FLAGS = if write { KEY_SET_VALUE } else { KEY_QUERY_VALUE };
    let mut key = HKEY::default();
    let sub = HSTRING::from(SUBKEY);
    // SAFETY: 只打开当前用户的固定子键
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &sub, None, access, &mut key) };
    status.ok().map_err(|error| error.to_string())?;
    Ok(key)
}

#[cfg(windows)]
fn read_value(name: &str) -> Result<Option<String>, String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, REG_VALUE_TYPE,
    };

    let sub = HSTRING::from(SUBKEY);
    let value = HSTRING::from(name);
    let mut buffer = vec![0u8; 4096];
    let mut size = buffer.len() as u32;
    let mut kind = REG_VALUE_TYPE::default();
    // SAFETY: 缓冲区大小与指针匹配，窗口只读
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &sub,
            &value,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            Some(&mut kind),
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return Ok(None);
    }
    if size as usize <= buffer.len() {
        buffer.truncate(size as usize);
        let units: Vec<u16> = buffer
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .take_while(|unit| *unit != 0)
            .collect();
        return Ok(Some(String::from_utf16_lossy(&units)));
    }
    Ok(None)
}

#[cfg(windows)]
fn write_values(values: &[(&'static roles::Role, String)], scheme: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegSetValueExW, REG_SZ};

    let key = open_key(true)?;
    let mut result = Ok(());

    let write = |name: &str, text: &str| -> Result<(), String> {
        let value_name = HSTRING::from(name);
        let mut data: Vec<u8> = text
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        data.extend_from_slice(&[0, 0]);
        // SAFETY: 数据缓冲区包含结尾的 UTF-16 NUL
        let status = unsafe {
            RegSetValueExW(key, &value_name, None, REG_SZ, Some(&data))
        };
        status.ok().map_err(|error| error.to_string())
    };

    for (role, path) in values {
        if let Err(error) = write(role.value, path) {
            result = Err(format!("{}：{error}", role.value));
            break;
        }
    }
    // 回读校验，写入被策略拦下时不能假装成功
    if result.is_ok() {
        for (role, path) in values {
            match read_value(role.value) {
                Ok(Some(actual)) if actual == *path => {}
                Ok(Some(actual)) => {
                    result = Err(format!("{} 写入未生效：{actual}", role.value));
                    break;
                }
                Ok(None) => {
                    result = Err(format!("{} 写入未生效", role.value));
                    break;
                }
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
    }
    if result.is_ok() {
        if let Err(error) = write("", scheme) {
            result = Err(error);
        }
    }
    // SAFETY: 关闭本次打开的子键
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

#[cfg(not(windows))]
fn read_value(_: &str) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(not(windows))]
fn write_values(_: &[(&'static roles::Role, String)], _: &str) -> Result<(), String> {
    Err("系统光标替换暂只支持 Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_environment_variables() {
        std::env::set_var("CRAFTSHARP_TEST_ROOT", r"X:\root");
        assert_eq!(expand(r"%CRAFTSHARP_TEST_ROOT%\cursors\a.cur"), r"X:\root\cursors\a.cur");
        assert_eq!(expand("plain"), "plain");
    }

    #[test]
    #[cfg(windows)]
    fn reads_current_cursor_scheme() {
        let values = read_all().expect("registry should be readable");
        let arrow = values.get("arrow").expect("arrow value should exist");
        assert!(arrow.to_lowercase().ends_with(".cur"));
    }
}
