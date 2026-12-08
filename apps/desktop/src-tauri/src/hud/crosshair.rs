//! 准星与攻击指示器：原生分层窗口，居中绘制，鼠标穿透。

use std::cell::RefCell;
use std::rc::Rc;

use serde::Deserialize;

use crate::hud::config::Metrics;
use crate::hud::host::{Event, Host, Options};
use crate::hud::sprite::{self, Frame, Sprite};

/// 准星与攻击指示器的 GUI 像素尺寸，对应 26.3 `Hud.extractCrosshair`
const CROSSHAIR_SIZE: i32 = 15;
const ATTACK_SIZE: i32 = 16;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CrosshairCfg {
    pub visible: bool,
    pub crosshair_visible: bool,
    pub top_most: bool,
    pub attack_visible: bool,
    pub attack_data_mapping: bool,
    pub attack_mapping: String,
    pub attack_custom: bool,
    pub attack_value: f32,
}

struct CrosshairWindow {
    host: Host,
    config: Option<CrosshairCfg>,
    metrics: Metrics,
    frame: Option<Frame>,
    shown: bool,
    /// 当前窗口所在层，置顶切换时需要重建窗口
    topmost: Option<bool>,
    /// 窗口矩形，坐标全部换算到窗口客户区
    origin: (i32, i32),
}

fn ignore(_: Event) {}

thread_local! {
    static WINDOW: RefCell<Option<CrosshairWindow>> = const { RefCell::new(None) };
}

fn with_window<T>(f: impl FnOnce(&mut CrosshairWindow) -> T) -> Option<T> {
    WINDOW.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let options = Options { click_through: true, desktop: true, panel: false };
            let Some(host) =
                Host::create("CraftSharpCrosshair", "CraftSharp Crosshair", options, ignore)
            else {
                return None;
            };
            *slot = Some(CrosshairWindow {
                host,
                config: None,
                metrics: Metrics::default(),
                frame: None,
                shown: false,
                topmost: Some(false),
                origin: (0, 0),
            });
        }
        Some(f(slot.as_mut()?))
    })
}

pub fn apply(config: CrosshairCfg) {
    with_window(|window| {
        window.config = Some(config);
        let topmost = window.config.as_ref().map(|config| config.top_most).unwrap_or(false);
        // 桌面层与置顶层在 X11 上是两种窗口，切换时重建
        if window.topmost != Some(topmost) {
            let options = Options { click_through: true, desktop: !topmost, panel: false };
            let Some(host) =
                Host::create("CraftSharpCrosshair", "CraftSharp Crosshair", options, ignore)
            else {
                return;
            };
            window.host = host;
            window.topmost = Some(topmost);
            window.shown = false;
        }
        window.host.set_layer(!topmost);
        render(window);
    });
}

/// 置顶时提到置顶层，桌面层时置底。
fn raise_layer(window: &CrosshairWindow) {
    if window.config.as_ref().map(|config| config.top_most).unwrap_or(false) {
        window.host.raise();
    } else {
        window.host.park();
    }
}

/// 前台回到应用时重新置底；开启窗口置顶时保持置顶。
pub fn repark_desktop() {
    WINDOW.with(|cell| {
        if let Some(window) = cell.borrow_mut().as_mut() {
            let topmost = window.config.as_ref().map(|config| config.top_most).unwrap_or(false);
            if window.shown && !topmost {
                window.host.park();
            }
        }
    });
}

pub fn set_metrics(metrics: Metrics) {
    // 指标每秒都到，没有窗口或窗口隐藏时不重绘
    WINDOW.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(window) = slot.as_mut() else { return };
        window.metrics = metrics;
        if window.config.as_ref().map(|config| config.visible).unwrap_or(false) {
            render(window);
        }
    });
}

fn percent(window: &CrosshairWindow) -> f32 {
    let Some(config) = &window.config else { return 1.0 };
    if config.attack_custom {
        return (config.attack_value / 100.0).clamp(0.0, 1.0);
    }
    if config.attack_data_mapping {
        let value = match config.attack_mapping.as_str() {
            "memory" => window.metrics.memory,
            "cpu" => window.metrics.cpu,
            "gpu" => window.metrics.gpu,
            _ => window.metrics.battery,
        };
        return (value as f32).clamp(0.0, 1.0);
    }
    1.0
}

struct Textures {
    crosshair: Option<Rc<Sprite>>,
    background: Option<Rc<Sprite>>,
    progress: Option<Rc<Sprite>>,
    full: Option<Rc<Sprite>>,
}

fn textures() -> Textures {
    Textures {
        crosshair: sprite::load("gui/sprites/hud/crosshair/crosshair.png"),
        background: sprite::load("gui/sprites/hud/crosshair/crosshair_attack_indicator_background.png"),
        progress: sprite::load("gui/sprites/hud/crosshair/crosshair_attack_indicator_progress.png"),
        full: sprite::load("gui/sprites/hud/crosshair/crosshair_attack_indicator_full.png"),
    }
}

fn render(window: &mut CrosshairWindow) {
    let Some(config) = window.config.clone() else { return };

    let monitor = window.host.primary_area();
    let screen_w = monitor.right - monitor.left;
    let screen_h = monitor.bottom - monitor.top;
    let unit = crate::hud::gui::scale(screen_w, screen_h) as f32;
    let (gui_w, gui_h) = crate::hud::gui::screen_size(screen_w, screen_h);

    let textures = textures();
    let Some(crosshair) = &textures.crosshair else {
        hide(window);
        return;
    };

    // 原版位置全部落在 GUI 网格上，再按缩放换算成物理像素
    let crosshair_gui_x = (gui_w - CROSSHAIR_SIZE) / 2;
    let crosshair_gui_y = (gui_h - CROSSHAIR_SIZE) / 2;
    let attack_gui_x = gui_w / 2 - 8;
    let attack_gui_y = gui_h / 2 - 7 + 16;

    let crosshair_left = crosshair_gui_x as f32 * unit;
    let crosshair_top = crosshair_gui_y as f32 * unit;
    let crosshair_w = CROSSHAIR_SIZE as f32 * unit;
    let crosshair_h = CROSSHAIR_SIZE as f32 * unit;

    let attack_left = attack_gui_x as f32 * unit;
    let attack_top = attack_gui_y as f32 * unit;
    let attack_w = ATTACK_SIZE as f32 * unit;
    let full_h = textures.full.as_ref().map(|s| s.height as f32 * unit).unwrap_or(attack_w);
    let bar_h = textures.background.as_ref().map(|s| s.height as f32 * unit).unwrap_or(4.0 * unit);

    let attack_ready = textures.background.is_some() || textures.full.is_some();
    let show_attack = config.attack_visible && attack_ready;

    let mut left = crosshair_left;
    let top = crosshair_top;
    let mut right = crosshair_left + crosshair_w;
    let mut bottom = crosshair_top + crosshair_h;
    if show_attack {
        left = left.min(attack_left);
        right = right.max(attack_left + attack_w);
        bottom = bottom.max(attack_top + bar_h.max(full_h));
    }

    let width = (right - left).max(1.0) as u32;
    let height = (bottom - top).max(1.0) as u32;

    if window.frame.as_ref().map(|frame| frame.width != width || frame.height != height).unwrap_or(true) {
        window.frame = Some(Frame::new(width, height));
    }
    let ratio = percent(window);
    let Some(frame) = &mut window.frame else { return };
    frame.clear();

    if config.crosshair_visible {
        frame.draw(crosshair, crosshair_left - left, crosshair_top - top, crosshair_w, crosshair_h);
    }

    if show_attack {
        let x = attack_left - left;
        let y = attack_top - top;
        if ratio >= 1.0 {
            if let Some(full) = &textures.full {
                frame.draw(full, x, y, attack_w, full_h);
            }
        } else {
            if let Some(background) = &textures.background {
                frame.draw(background, x, y, attack_w, bar_h);
            }
            // 原版进度宽为 (int)(attackStrength * 17)，仅 <1 时绘制
            let progress = (ratio * 17.0) as i32;
            if progress > 0 {
                if let Some(sprite) = &textures.progress {
                    let clip = progress.min(ATTACK_SIZE) as f32 * unit;
                    frame.draw_column_clipped(sprite, x, y, attack_w, bar_h, clip);
                }
            }
        }
    }

    let origin = (
        monitor.left + left.round() as i32,
        monitor.top + top.round() as i32,
    );
    window.origin = origin;
    if let Some(frame) = &window.frame {
        window.host.present(frame, window.origin.0, window.origin.1);
    }

    if config.visible {
        if !window.shown {
            window.shown = true;
            window.host.show();
            raise_layer(window);
        }
    } else {
        hide(window);
    }
}

fn hide(window: &mut CrosshairWindow) {
    if window.shown {
        window.shown = false;
        window.host.hide();
    }
}
