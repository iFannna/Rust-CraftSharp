//! 应用装配：启动参数、协议、窗口初始化与生命周期。

use tauri::AppHandle;

/// 拖入悬停：快捷栏在原生层直接画，其余窗口交给前端画蒙版。
fn install_drag_hover(app: &AppHandle) {
    use tauri::Emitter;

    let handle = app.clone();
    crate::dragdrop::set_hover_handler(move |label, zone| match label {
        "hud" => crate::hud::set_drop_hover(zone),
        "inventory" => crate::hud::inventory::set_drop_hover(zone),
        _ => {
            let _ = handle.emit_to(label, "drag-hover", zone.map(str::to_string));
        }
    });
}

/// Linux 关闭设置只隐藏，保留原生 HUD 所需的事件循环
fn keep_alive(window: &tauri::Window, event: &tauri::WindowEvent) {
    #[cfg(target_os = "linux")]
    if window.label() == "settings" {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window.hide();
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (window, event);
}

/// 登录自启默认只拉起 HUD，勾了默认打开面板才显示设置
#[cfg(target_os = "linux")]
fn launched_hidden() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    args.iter().any(|arg| arg == "--autostart") && !args.iter().any(|arg| arg == "--open")
}

/// 当前是否运行在 Wayland 会话。
#[cfg(target_os = "linux")]
pub(crate) fn wayland_session() -> bool {
    std::env::var("XDG_SESSION_TYPE")
        .map(|kind| kind == "wayland")
        .unwrap_or(false)
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// Wayland 无法让客户端自行定位或压到桌面层，统一用 XWayland 承载全部窗口。
#[cfg(target_os = "linux")]
fn pin_xwayland_backend() {
    if wayland_session()
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("GDK_BACKEND").is_none()
    {
        std::env::set_var("GDK_BACKEND", "x11");
    }
}

/// X11 后端没有 DRI3 时 WebKit 的 DMA-BUF 合成会白屏，Wayland 原生后端保持默认
#[cfg(target_os = "linux")]
fn tune_linux_webkit() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some() {
        return;
    }
    let x11 = std::env::var_os("GDK_BACKEND")
        .map(|value| value == "x11")
        .unwrap_or(false);
    if x11 || !wayland_session() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

pub fn run() {
    #[cfg(target_os = "linux")]
    pin_xwayland_backend();

    #[cfg(target_os = "linux")]
    tune_linux_webkit();

    #[cfg(windows)]
    crate::webview::keep_hidden_webviews_active();

    crate::appicon::run_helper_if_requested();

    // 第二个实例只负责唤醒已有实例打开设置，不再初始化任何窗口
    // 卸载器在删除文件前调用，先把系统光标还原成默认方案
    if std::env::args().any(|arg| arg == "--restore-cursors") {
        let _ = crate::cursor::cursor_restore_default();
        return;
    }

    if !crate::singleinstance::acquire() {
        return;
    }

    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("wpimg", |context, request, responder| {
            let app = context.app_handle().clone();
            let path = request.uri().path().to_string();
            std::thread::spawn(move || {
                responder.respond(crate::wallpaper::image_response(&app, &path));
            });
        })
        .register_uri_scheme_protocol("craftsharp-asset", |_, request| {
            crate::assets::response(request.uri().path())
        })
        .setup(|app| {
            #[cfg(windows)]
            use tauri::Manager;

            #[cfg(windows)]
            crate::tray::create_tray(app.handle())?;
            // Linux 托盘依赖桌面扩展，创建失败不影响主流程
            #[cfg(target_os = "linux")]
            let _ = crate::tray::create_tray(app.handle());

            crate::paths::init(app.handle());
            crate::assets::init(app.handle());

            let slots_path = crate::paths::state(app.handle()).join("slots.json");
            crate::slots::init(app.handle(), slots_path);

            // 原生状态栏先于 WebView 建好，启动就能按上次的参数出画面
            crate::hud::init(app.handle());
            crate::hud::inventory::init(app.handle());
            crate::hud::creative::init(app.handle());
            crate::hud::creative::set_animation_fps(
                crate::settings::animation_fps(app.handle()).as_deref(),
            );
            // 蒙版提前映射为透明窗口，首次打开物品栏时只换像素，不带窗口动画
            crate::hud::overlay::prewarm();
            crate::hud::cache::restore(app.handle());
            crate::slots::on_changed(crate::hud::inventory::slots_changed);
            crate::slots::on_changed(crate::hud::slots_changed);

            // 配置里的窗口全部延迟到这里创建，顺序即初始化顺序；
            // 各类弹窗由页面按需创建
            let init = crate::settings::init_script(app.handle());
            for config in app.config().app.windows.iter() {
                #[allow(unused_mut)]
                let mut config = config.clone();
                // Linux 没有 DWM 的圆角与描边，设置面板透明后由页面画外壳
                #[cfg(target_os = "linux")]
                if config.label == "settings" {
                    config.transparent = true;
                }
                let builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                    .initialization_script(&init);
                builder.build()?;
            }

            // Linux 没有常驻 WebView 窗口时事件循环会结束，启动直接给设置入口；
            // 登录自启且未勾默认打开面板时保持隐藏，只跑 HUD
            #[cfg(target_os = "linux")]
            if !launched_hidden() {
                crate::tray::show_settings(app.handle());
            }

            // 窗口都建好后再监听第二个实例，收到唤醒就能直接显示设置
            crate::singleinstance::watch(app.handle().clone());

            #[cfg(windows)]
            crate::webview::harden_webviews(app.handle());

            crate::appicon::startup(app.handle());
            crate::wallpaper::init(app.handle());
            install_drag_hover(app.handle());
            // HUD 控制页直接显隐；其余窗口保留系统过渡动画
            #[cfg(windows)]
            for window in app.webview_windows().values() {
                if let Ok(hwnd) = window.hwnd() {
                    let instant = window.label() == "hud";
                    if instant {
                        crate::platform::disable_transitions(hwnd.0 as isize);
                    } else {
                        crate::platform::enable_transitions(hwnd.0 as isize);
                    }
                }
            }
            crate::dragdrop::install_all(app.handle());
            Ok(())
        })
        .on_window_event(keep_alive)
        .invoke_handler(tauri::generate_handler![
            crate::commands::slot_icon,
            crate::commands::open_path,
            crate::commands::reveal_path,
            crate::commands::run_path_as_admin,
            crate::commands::path_exists,
            crate::commands::copy_to_clipboard,
            crate::commands::read_clipboard_paths,
            crate::commands::rename_path,
            crate::commands::register_hotkeys,
            crate::commands::hotkey_failures,
            crate::commands::system_metrics,
            crate::commands::set_hit_mask,
            crate::commands::drag_window,
            crate::commands::toggle_desktop_icons,
            crate::commands::hud_apply,
            crate::commands::animation_fps_apply,
            crate::commands::hud_visible,
            crate::commands::hud_cache_write,
            crate::commands::settings_write,
            crate::commands::inventory_apply,
            crate::commands::inventory_visible,
            crate::commands::creative_toggle,
            crate::commands::crosshair_apply,
            crate::commands::bossbar_apply,
            crate::commands::tooltip_show,
            crate::commands::tooltip_hide,
            crate::commands::set_drop_zones,
            crate::commands::begin_file_drag,
            crate::commands::slots_snapshot,
            crate::commands::slots_import_legacy,
            crate::commands::slots_register_scope,
            crate::commands::slots_set,
            crate::commands::slots_clear,
            crate::commands::slots_swap,
            crate::commands::slots_move,
            crate::commands::slots_clear_by_path,
            crate::commands::slots_replace_path,
            crate::commands::read_skin_data_url,
            crate::skins::list_skins,
            crate::skins::import_skin,
            crate::skins::rename_skin,
            crate::skins::remove_skin,
            crate::commands::set_app_icon,
            crate::commands::sync_window_icon,
            crate::commands::set_autostart,
            crate::tray::tray_state,
            crate::commands::exit_app,
            crate::commands::clear_app_data,
            crate::commands::reload_app_windows,
            crate::commands::raise_window,
            crate::commands::activate_window,
            crate::commands::prepare_dialog_window,
            crate::commands::prepare_menu_window,
            crate::commands::restack_window,
            crate::commands::wallpaper_list,
            crate::commands::wallpaper_monitors,
            crate::commands::wallpaper_apply_layout,
            crate::commands::wallpaper_pick_path,
            crate::commands::wallpaper_export,
            crate::commands::wallpaper_session,
            crate::commands::wallpaper_storage,
            crate::commands::wallpaper_migrate_storage,
            crate::commands::wallpaper_pick_folder,
            crate::commands::wallpaper_reset_storage,
            crate::commands::wallpaper_open_storage,
            crate::commands::wallpaper_watch_login,
            crate::commands::wallpaper_logout,
            crate::cursor::catalog::cursor_catalog,
            crate::cursor::catalog::cursor_state,
            crate::cursor::catalog::cursor_defaults,
            crate::cursor::import::cursor_import_zip,
            crate::cursor::import::cursor_import_files,
            crate::cursor::import::cursor_import_file,
            crate::cursor::import::cursor_delete_source,
            crate::cursor::apply::cursor_apply,
            crate::cursor::apply::cursor_restore_default,
            crate::cursor::apply::cursor_custom_load,
            crate::cursor::storage::cursor_storage,
            crate::cursor::storage::cursor_migrate_storage,
            crate::cursor::storage::cursor_reset_storage,
            crate::cursor::storage::cursor_open_storage,
            crate::cursor::preview::cursor_custom_render,
            crate::cursor::preview::cursor_custom_sprite,
            crate::cursor::preview::cursor_custom_save,
            crate::cursor::preview::cursor_custom_export,
            crate::commands::install_caption_hook,
            crate::webview::set_dev_mode,
            crate::webview::dev_mode_state,
            crate::webview::open_devtools
        ])
        .run(tauri::generate_context!())
        .expect("error while running CraftSharp");
}
