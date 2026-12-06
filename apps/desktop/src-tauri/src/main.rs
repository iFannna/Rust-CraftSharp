#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod appdata;
mod appicon;
mod assets;
mod autostart;
mod base64;
mod commands;
mod cursor;
mod desktop;
mod dragdrop;
mod hotkeys;
mod hud;
mod icons;
mod metrics;
mod paths;
mod platform;
mod settings;
mod singleinstance;
mod skins;
mod slots;
mod tray;
mod wallpaper;
mod webview;
mod windowdrag;

#[cfg(windows)]
mod hitmask;

fn main() {
    app::run();
}
