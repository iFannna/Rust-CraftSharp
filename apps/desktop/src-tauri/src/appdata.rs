//! 恢复出厂：清理应用自身产生的文件与引用，用户系统设置保持不动。
//! 应用图标属于应用本身，程序文件、快捷方式与窗口图标一起恢复默认。

use std::fs;
use std::path::Path;

use tauri::Manager;

use crate::{appicon, autostart};

fn clear_dir(dir: &Path, failures: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            failures.push(format!("{}：{error}", dir.display()));
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let result = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(error) = result {
            failures.push(format!("{}：{error}", path.display()));
        }
    }
}

/// 返回未能清除的条目；配置目录整体不可读时也按失败项返回，由前端提示。
pub fn clear(app: &tauri::AppHandle, settings: &str) -> Result<(), String> {
    let mut failures = Vec::new();

    // 先换配置真源并推进代数，旧窗口的未提交补丁随即失效
    if let Err(error) = crate::settings::reset(app, settings) {
        failures.push(format!("默认设置：{error}"));
    }

    // 系统当前方案不是本应用写入时保持不动
    if let Err(error) = crate::cursor::reset_if_applied() {
        failures.push(format!("系统光标：{error}"));
    }
    // 退出壁纸账户并停止动态壁纸，文件按默认路径清理
    crate::wallpaper::reset(app);
    if let Err(error) = autostart::set(false, false) {
        failures.push(format!("开机自启：{error}"));
    }
    // 应用图标属于应用本身：还原程序文件、快捷方式与窗口图标
    if let Err(error) = appicon::apply_reset(app) {
        failures.push(format!("应用图标：{error}"));
    }

    crate::slots::reset();
    clear_dir(&crate::paths::data_root(app), &mut failures);

    if let Ok(cache) = app.path().app_cache_dir() {
        clear_dir(&cache.join("wallpaper-images"), &mut failures);
    }

    if let Ok(config) = app.path().app_config_dir() {
        clear_dir(&config, &mut failures);
    }

    // 清理完成后把内存中的默认配置写回磁盘
    if let Err(error) = crate::settings::persist(app) {
        failures.push(format!("默认设置：{error}"));
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
