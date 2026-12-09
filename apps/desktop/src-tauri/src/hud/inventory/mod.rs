//! 物品栏：容器配置与平台实现分离。

use serde::Deserialize;

use crate::hud::config::Point;
use crate::hud::{text, tooltip};
use crate::slots::{self, Scope, SlotItem};

pub(crate) mod draw;
pub(crate) mod enchant;
pub(crate) mod layout;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerCfg {
    pub skin_name: String,
    pub skin_type: String,
    pub skin_path: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct InventoryCfg {
    pub visible: bool,
    pub locked: bool,
    pub remember_position: bool,
    pub position: Option<Point>,
    pub gray_overlay: bool,
    pub gray_overlay_opacity: f64,
    pub hide_status_bar: bool,
    pub click_mode: String,
    pub style: String,
    pub shared_data: bool,
    pub hover_effect: bool,
    pub show_model: bool,
    pub show_tooltip: bool,
    pub tooltip_show_file_name: bool,
    pub tooltip_show_original_name: bool,
    pub tooltip_show_file_path: bool,
    pub tooltip_show_file_type: bool,
    pub file_name_color: String,
    pub cut_slot: Option<String>,
    pub drop_key: String,
    pub open_inventory: String,
    /// 生存物品栏显示合成书按钮
    pub recipe_book_survival: bool,
    /// 工作台显示合成书按钮
    pub recipe_book_crafting: bool,
    /// 附魔台周围书架数量，影响附魔成本
    pub bookshelf_count: u8,
    /// 附魔成功音效
    pub enchant_sound: bool,
    /// 附魔音效音量，0-100
    pub enchant_volume: u8,
    /// 铁砧取结果音效
    pub anvil_sound: bool,
    /// 铁砧音效音量，0-100
    pub anvil_volume: u8,
    /// 打开铁砧界面时的放置音效
    pub anvil_open_sound: bool,
    /// 砂轮取结果音效
    pub grindstone_sound: bool,
    /// 砂轮音效音量，0-100
    pub grindstone_volume: u8,
    pub player: PlayerCfg,
}

impl Default for InventoryCfg {
    fn default() -> Self {
        InventoryCfg {
            visible: false,
            locked: false,
            remember_position: false,
            position: None,
            gray_overlay: true,
            gray_overlay_opacity: 75.0,
            hide_status_bar: false,
            click_mode: "single".into(),
            style: "inventory.png".into(),
            shared_data: true,
            hover_effect: true,
            show_model: true,
            show_tooltip: true,
            tooltip_show_file_name: true,
            tooltip_show_original_name: false,
            tooltip_show_file_path: false,
            tooltip_show_file_type: false,
            file_name_color: "#FFFFFF".into(),
            cut_slot: None,
            drop_key: "q".into(),
            open_inventory: "e".into(),
            recipe_book_survival: true,
            recipe_book_crafting: true,
            bookshelf_count: 15,
            enchant_sound: true,
            enchant_volume: 100,
            anvil_sound: true,
            anvil_volume: 100,
            anvil_open_sound: true,
            grindstone_sound: true,
            grindstone_volume: 100,
            player: PlayerCfg::default(),
        }
    }
}

impl InventoryCfg {
    pub fn scope(&self) -> Scope {
        Scope {
            style: self.style.clone(),
            shared: self.shared_data,
        }
    }

    pub fn recipe_book_enabled(&self, file: &str) -> bool {
        match file {
            "inventory.png" => self.recipe_book_survival,
            "crafting_table.png" => self.recipe_book_crafting,
            _ => false,
        }
    }
}

const COLOR_ORIGINAL_NAME: u32 = 0xffff_ff55;
const COLOR_FILE_PATH: u32 = 0xffaa_aaaa;
const COLOR_FILE_TYPE: u32 = 0xff55_55ff;
const COLOR_FILE_MISSING: u32 = 0xffff_5555;

fn file_stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) if index > 0 => &name[..index],
        _ => name,
    }
}

fn file_extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) if index > 0 => &name[index..],
        _ => "",
    }
}

/// 悬停提示内容：按配置裁剪文件名、原名、路径与后缀
pub fn tooltip_lines(config: &InventoryCfg, item: &SlotItem) -> Vec<tooltip::TooltipLine> {
    let SlotItem::File { path, .. } = item else {
        return Vec::new();
    };
    let name = slots::display_name(item);
    if slots::is_missing(path) {
        return vec![
            tooltip::TooltipLine {
                text: name,
                color: COLOR_ORIGINAL_NAME,
            },
            tooltip::TooltipLine {
                text: "文件已丢失".into(),
                color: COLOR_FILE_MISSING,
            },
        ];
    }

    let color = |setting: &str, stem: &str| {
        if setting == "auto" {
            text::auto_color(stem)
        } else {
            text::parse_color(setting)
        }
    };
    let stem = file_stem(&name);
    let mut lines = Vec::new();
    if config.tooltip_show_file_name {
        lines.push(tooltip::TooltipLine {
            text: stem.to_string(),
            color: color(&config.file_name_color, stem),
        });
    }
    if config.tooltip_show_original_name {
        lines.push(tooltip::TooltipLine {
            text: name.clone(),
            color: COLOR_ORIGINAL_NAME,
        });
    }
    if config.tooltip_show_file_path {
        lines.push(tooltip::TooltipLine {
            text: path.clone(),
            color: COLOR_FILE_PATH,
        });
    }
    if config.tooltip_show_file_type {
        let extension = file_extension(&name);
        lines.push(tooltip::TooltipLine {
            text: if extension.is_empty() {
                "(无后缀)".to_string()
            } else {
                extension.to_string()
            },
            color: COLOR_FILE_TYPE,
        });
    }
    if lines.is_empty() {
        lines.push(tooltip::TooltipLine {
            text: stem.to_string(),
            color: color(&config.file_name_color, stem),
        });
    }
    lines
}

#[cfg(windows)]
mod win32;
#[cfg(windows)]
pub use win32::*;

#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
pub use x11::*;

/// 血量下降时触发玩家预览红闪
#[cfg(windows)]
pub fn trigger_player_hurt() {
    win32::trigger_player_hurt();
}

/// 非 Windows 平台暂无红闪
#[cfg(not(windows))]
pub fn trigger_player_hurt() {}
