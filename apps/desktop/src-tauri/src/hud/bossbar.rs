//! BOSS 血条：原生分层窗口，贴主屏顶部水平居中，纯展示。

use std::cell::RefCell;
use std::rc::Rc;

use serde::Deserialize;

use crate::hud::config::Metrics;
use crate::hud::host::{Event, Host, Options};
use crate::hud::sprite::{self, Frame, Sprite};
use crate::hud::text;

/// 26.3 `BossHealthOverlay`：条 182×5，名字行顶 y=3，条顶 y=12，每条下移 19
const BAR_WIDTH: i32 = 182;
const BAR_HEIGHT: i32 = 5;
const BAR_TOP: i32 = 12;
const BAR_PITCH: i32 = 19;
const NAME_TOP: i32 = BAR_TOP - 9;
const NAME_FONT: f32 = 8.0;
const CHAR_SPACING: f32 = 1.0;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BossBarCfg {
    pub id: String,
    pub name: String,
    pub color: String,
    pub notch: Option<String>,
    pub enabled: bool,
    pub data_mapping: bool,
    pub mapping: String,
    pub custom: bool,
    pub value: f32,
}

struct BossBarWindow {
    host: Host,
    bars: Vec<BossBarCfg>,
    metrics: Metrics,
    frame: Option<Frame>,
    shown: bool,
}

fn ignore(_: Event) {}

thread_local! {
    static WINDOW: RefCell<Option<BossBarWindow>> = const { RefCell::new(None) };
}

fn with_window<T>(f: impl FnOnce(&mut BossBarWindow) -> T) -> Option<T> {
    WINDOW.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            // BOSS 条和状态栏一样属于桌面层，整窗鼠标穿透
            let options = Options { click_through: true, desktop: true, panel: false };
            let Some(host) =
                Host::create("CraftSharpBossBar", "CraftSharp Boss Bar", options, ignore)
            else {
                return None;
            };
            *slot = Some(BossBarWindow {
                host,
                bars: Vec::new(),
                metrics: Metrics::default(),
                frame: None,
                shown: false,
            });
        }
        Some(f(slot.as_mut()?))
    })
}

pub fn apply(bars: Vec<BossBarCfg>) {
    with_window(|window| {
        window.bars = bars.into_iter().filter(|bar| bar.enabled).collect();
        render(window);
    });
}

/// 前台回到应用时重新置底。
pub fn repark_desktop() {
    WINDOW.with(|cell| {
        if let Some(window) = cell.borrow_mut().as_mut() {
            if window.shown {
                window.host.park();
            }
        }
    });
}

pub fn set_metrics(metrics: Metrics) {
    // 指标每秒都到，没有窗口或没有血条时不重绘
    WINDOW.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(window) = slot.as_mut() else { return };
        window.metrics = metrics;
        if !window.bars.is_empty() {
            render(window);
        }
    });
}

fn percent(window: &BossBarWindow, bar: &BossBarCfg) -> f32 {
    if bar.custom {
        return (bar.value / 100.0).clamp(0.0, 1.0);
    }
    if bar.data_mapping {
        let value = match bar.mapping.as_str() {
            "memory" => window.metrics.memory,
            "cpu" => window.metrics.cpu,
            "gpu" => window.metrics.gpu,
            _ => window.metrics.battery,
        };
        return (value as f32).clamp(0.0, 1.0);
    }
    1.0
}

fn texture_pair(color: &str) -> (Option<Rc<Sprite>>, Option<Rc<Sprite>>) {
    let color = match color {
        "green" | "pink" | "purple" | "red" | "white" | "yellow" | "blue" => color,
        _ => "blue",
    };
    (
        sprite::load(&format!("gui/sprites/hud/boss_bar/{color}_background.png")),
        sprite::load(&format!("gui/sprites/hud/boss_bar/{color}_progress.png")),
    )
}

/// 分段刻度有两层：背景层整条铺满，进度层与进度条一起裁切
fn notch_textures(notch: &Option<String>) -> (Option<Rc<Sprite>>, Option<Rc<Sprite>>) {
    match notch.as_deref() {
        Some(name @ ("notched_6" | "notched_10" | "notched_12" | "notched_20")) => (
            sprite::load(&format!("gui/sprites/hud/boss_bar/{name}_background.png")),
            sprite::load(&format!("gui/sprites/hud/boss_bar/{name}_progress.png")),
        ),
        _ => (None, None),
    }
}

fn render(window: &mut BossBarWindow) {
    let monitor = window.host.primary_area();
    let screen_w = monitor.right - monitor.left;
    let screen_h = monitor.bottom - monitor.top;
    let unit = crate::hud::gui::scale(screen_w, screen_h) as f32;
    let (gui_w, gui_h) = crate::hud::gui::screen_size(screen_w, screen_h);

    if window.bars.is_empty() {
        hide(window);
        return;
    }

    // 原版每画完一条就把 yOffset 加 19，越过 guiHeight/3 立即停止
    let cap = gui_h / 3;
    let mut count = 0usize;
    let mut next_top = BAR_TOP;
    for _ in 0..window.bars.len() {
        count += 1;
        next_top += BAR_PITCH;
        if next_top >= cap {
            break;
        }
    }

    let bar_width = BAR_WIDTH as f32 * unit;
    let bar_height = BAR_HEIGHT as f32 * unit;
    let width = bar_width.ceil();
    let height = ((BAR_TOP + (count as i32 - 1) * BAR_PITCH + BAR_HEIGHT) as f32 * unit).ceil();

    if window
        .frame
        .as_ref()
        .map(|frame| frame.width != width as u32 || frame.height != height as u32)
        .unwrap_or(true)
    {
        window.frame = Some(Frame::new(width as u32, height as u32));
    }
    let bars = window.bars[..count].to_vec();
    let percents: Vec<f32> = bars.iter().map(|bar| percent(window, bar)).collect();

    let Some(frame) = &mut window.frame else { return };
    frame.clear();

    let font_px = NAME_FONT * unit;
    let spacing = CHAR_SPACING * unit;

    for (index, bar) in bars.iter().enumerate() {
        let (background, progress) = texture_pair(&bar.color);
        let (notch_background, notch_progress) = notch_textures(&bar.notch);

        if !bar.name.is_empty() {
            let name_top = (NAME_TOP + index as i32 * BAR_PITCH) as f32 * unit;
            text::draw_centered(frame, width / 2.0, name_top, &bar.name, font_px, 0xffff_ffff, spacing, unit, 255);
        }

        let bar_top = (BAR_TOP + index as i32 * BAR_PITCH) as f32 * unit;
        if let Some(background) = &background {
            frame.draw(background, 0.0, bar_top, bar_width, bar_height);
        }
        if let Some(notch) = &notch_background {
            frame.draw(notch, 0.0, bar_top, bar_width, bar_height);
        }
        // 原版 Mth.lerpDiscrete(progress, 0, 182)
        let ratio = percents.get(index).copied().unwrap_or(1.0);
        let filled = if ratio > 0.0 { (ratio * 181.0).floor() + 1.0 } else { 0.0 };
        if filled > 0.0 {
            let clip = filled * unit;
            if let Some(progress) = &progress {
                frame.draw_column_clipped(progress, 0.0, bar_top, bar_width, bar_height, clip);
            }
            if let Some(notch) = &notch_progress {
                frame.draw_column_clipped(notch, 0.0, bar_top, bar_width, bar_height, clip);
            }
        }
    }

    let x = monitor.left + ((gui_w / 2 - BAR_WIDTH / 2) as f32 * unit) as i32;
    // 顶栏占用屏幕顶部时，整条窗口按工作区顶部下移，避免名字被顶栏盖住
    let y = window.host.work_area().top.max(monitor.top);
    if let Some(frame) = &window.frame {
        window.host.present(frame, x, y);
    }

    if !window.shown {
        window.shown = true;
        window.host.show();
        window.host.park();
    }
}

fn hide(window: &mut BossBarWindow) {
    if window.shown {
        window.shown = false;
        window.host.hide();
    }
}
