use super::present::present;
use super::tooltip::refresh_tooltip;
use super::window::{close_inner, open_inner, with_window};
use super::*;

/// 开发对照：把 PNG 帧写入磁盘
#[cfg(debug_assertions)]
pub(super) fn write_frame(frame: &Frame, path: &str) {
    let mut rgba = Vec::with_capacity((frame.width * frame.height * 4) as usize);
    for pixel in &frame.pixels {
        let alpha = pixel >> 24;
        let r = if alpha > 0 {
            ((pixel >> 16 & 0xff) * 255 / alpha).min(255)
        } else {
            0
        };
        let g = if alpha > 0 {
            ((pixel >> 8 & 0xff) * 255 / alpha).min(255)
        } else {
            0
        };
        let b = if alpha > 0 {
            ((pixel & 0xff) * 255 / alpha).min(255)
        } else {
            0
        };
        rgba.extend_from_slice(&[r as u8, g as u8, b as u8, alpha as u8]);
    }
    let _ = image::save_buffer_with_format(
        path,
        &rgba,
        frame.width,
        frame.height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    );
}

/// 开发对照：命令驱动界面状态并截图（仅在 CRAFTSHARP_CREATIVE_DRIVER 启用时使用）
#[cfg(debug_assertions)]
pub fn debug_command(command: &str) {
    with_window(|window| {
        let (name, value) = command.split_once(':').unwrap_or((command, ""));
        match name {
            "open" => {
                if !window.shown {
                    open_inner(window);
                }
            }
            "close" => close_inner(window),
            "tab" => {
                if let Ok(index) = value.parse::<usize>() {
                    window.screen.select_tab(index, true);
                    present(window, Damage::full());
                }
            }
            "search" => {
                window.screen.debug_set_search(value);
                present(window, Damage::full());
                refresh_tooltip(window);
            }
            "row" => {
                if let Ok(row) = value.parse::<usize>() {
                    window.screen.debug_set_row(row);
                    present(window, Damage::full());
                }
            }
            "hover" => {
                if let Some((x, y)) = value.split_once(',') {
                    if let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>()) {
                        let layout = Layout::new(window.layout.unit());
                        window.screen.handle(Input::Move { x, y }, &layout);
                        present(window, Damage::full());
                        refresh_tooltip(window);
                    }
                }
            }
            "icon" => {
                if let Some((def, path)) = value.split_once(',') {
                    if let Ok(def) = def.parse::<u16>() {
                        if let Some(sprite) =
                            super::super::icons::icon(def, window.layout.unit() as u32)
                        {
                            let frame = Frame::from_pixels(
                                sprite.width,
                                sprite.height,
                                sprite.pixels.clone(),
                            );
                            write_frame(&frame, path);
                        }
                    }
                }
            }
            "allicons" => {
                let unit = window.layout.unit() as u32;
                let dir = std::path::PathBuf::from(value);
                let _ = std::fs::create_dir_all(&dir);
                let data = data::get();
                for def in 0..data.stacks.len() as u16 {
                    if let Some(sprite) = super::super::icons::icon(def, unit) {
                        let frame =
                            Frame::from_pixels(sprite.width, sprite.height, sprite.pixels.clone());
                        write_frame(
                            &frame,
                            dir.join(format!("{def}.png")).to_string_lossy().as_ref(),
                        );
                    }
                }
            }

            "dump" => {
                present(window, Damage::full());
                write_frame(&window.frame, value);
                if let Some(tooltip) = &window.tooltip.frame {
                    write_frame(tooltip, &format!("{value}.tooltip.png"));
                }
            }
            _ => {}
        }
    });
}
