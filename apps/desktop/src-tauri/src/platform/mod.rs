//! 平台能力入口。当前只实现 Windows，其余平台返回不支持。

#[cfg(windows)]
mod windows_api;
#[cfg(not(windows))]
mod windows_api {
    use std::path::Path;
    use std::process::Command;

    fn launch(target: &Path) -> Result<(), String> {
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    pub fn open(path: &str) -> Result<(), String> {
        launch(Path::new(path))
    }

    /// 在文件管理器里打开所在目录
    pub fn reveal(path: &str) -> Result<(), String> {
        let target = Path::new(path);
        launch(target.parent().unwrap_or(target))
    }

    pub fn run_as_admin(_path: &str) -> Result<(), String> {
        Err("当前平台未实现".into())
    }

    pub fn exists(path: &str) -> bool {
        Path::new(path).exists()
    }

    pub fn rename(from: &str, to: &str) -> Result<(), String> {
        std::fs::rename(from, to).map_err(|error| error.to_string())
    }

    pub fn copy_text(_text: &str) -> Result<(), String> {
        Err("当前平台未实现".into())
    }

    pub fn read_file_paths() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(windows)]
mod window_fx;
#[cfg(not(windows))]
mod window_fx {
    pub fn disable_transitions(_hwnd: isize) {}
    pub fn enable_transitions(_hwnd: isize) {}
    pub fn animate_window(_hwnd: isize, _visible: bool) -> bool {
        false
    }
    pub fn install_caption_hook(_hwnd: isize, _app: tauri::AppHandle, _label: String) {}
}

#[cfg(target_os = "linux")]
mod window_x11;
#[cfg(target_os = "linux")]
pub use window_x11::raise;
#[cfg(not(target_os = "linux"))]
pub fn raise(_: &tauri::WebviewWindow) {}

/// 独立弹窗叠在同层浮层之上，菜单等窗口显示后调用
#[cfg(target_os = "linux")]
pub fn restack_top(window: &tauri::WebviewWindow) {
    use gtk::glib::Cast;
    use gtk::prelude::*;

    let Some(gtk_window) = window.gtk_window().ok() else {
        return;
    };
    // 与物品栏同为菜单类窗口，才能落在同一个弹层层里再按顺序重排
    gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Menu);
    let Some(gdk_window) = gtk_window.window() else {
        return;
    };
    if let Ok(x11) = gdk_window.downcast::<gdkx11::X11Window>() {
        crate::hud::host::x11::restack_top(x11.xid() as u32);
    }
}
#[cfg(not(target_os = "linux"))]
pub fn restack_top(_: &tauri::WebviewWindow) {}

/// 菜单窗必须在映射前定好类型与父窗口，映射后再改窗口管理器不会重新分层
#[cfg(target_os = "linux")]
pub fn prepare_menu(window: &tauri::WebviewWindow) {
    use gtk::glib::Cast;
    use gtk::prelude::*;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};

    let Ok(gtk_window) = window.gtk_window() else {
        return;
    };
    gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Menu);
    // 挂到被点击的原生窗口下，窗口管理器才会把它保持在父窗口之上
    gtk_window.realize();
    let Some(gdk_window) = gtk_window.window() else {
        return;
    };
    let Ok(x11) = gdk_window.downcast::<gdkx11::X11Window>() else {
        return;
    };
    let Ok((conn, screen)) = x11rb::connect(None) else {
        return;
    };
    let root = conn.setup().roots[screen].root;
    let Some(parent) = pointer_host(&conn, root) else {
        return;
    };
    let _ = conn.change_property(
        PropMode::REPLACE,
        x11.xid() as u32,
        AtomEnum::WM_TRANSIENT_FOR,
        AtomEnum::WINDOW,
        32,
        1,
        &parent.to_ne_bytes(),
    );
    let _ = conn.flush();
}
#[cfg(not(target_os = "linux"))]
pub fn prepare_menu(_: &tauri::WebviewWindow) {}

/// 指针所在的原生浮层窗口，只认物品栏与 HUD
#[cfg(target_os = "linux")]
fn pointer_host(conn: &x11rb::rust_connection::RustConnection, root: u32) -> Option<u32> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

    let child = conn.query_pointer(root).ok()?.reply().ok()?.child;
    if child == 0 {
        return None;
    }
    let reply = conn
        .get_property(false, child, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
        .ok()?
        .reply()
        .ok()?;
    let class = String::from_utf8_lossy(&reply.value).to_ascii_lowercase();
    if class.contains("craftsharpinventory") || class.contains("craftsharphud") {
        Some(child)
    } else {
        None
    }
}

/// 菜单是窗口管理器不给焦点的类型，只设 X 焦点不会更新活动窗口；
/// 先请求激活，菜单才会提到当前窗口之上，失焦关闭也才生效
#[cfg(target_os = "linux")]
pub fn focus(window: &tauri::WebviewWindow) {
    use gtk::glib::translate::ToGlibPtr;
    use gtk::glib::Cast;
    use gtk::prelude::*;

    let Some(gtk_window) = window.gtk_window().ok() else {
        return;
    };
    let Some(gdk_window) = gtk_window.window() else {
        return;
    };
    let Ok(x11) = gdk_window.downcast::<gdkx11::X11Window>() else {
        return;
    };
    let xid = x11.xid() as u32;
    // 新取一个服务器时间，超过点击时间，不会被焦点抢占策略判为过期请求
    let server_time = unsafe { gdkx11::ffi::gdk_x11_get_server_time(x11.to_glib_none().0) };
    let time = if server_time > 0 {
        server_time
    } else {
        crate::hud::host::x11::last_input_time()
    };

    // 未托管完成的窗口会被拒绝激活，等映射完成再请求，别卡住命令线程
    std::thread::spawn(move || {
        use std::time::{Duration, Instant};
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{
            ClientMessageEvent, ConnectionExt as _, EventMask, InputFocus, MapState,
        };

        let Ok((conn, screen)) = x11rb::connect(None) else {
            return;
        };
        let root = conn.setup().roots[screen].root;
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let mapped = conn
                .get_window_attributes(xid)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| reply.map_state == MapState::VIEWABLE)
                .unwrap_or(false);
            if mapped || Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }

        let active = conn
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.atom);
        if let Some(atom) = active {
            // 带上真实点击时间，否则会被焦点抢占策略拒绝
            let event = ClientMessageEvent::new(32, xid, atom, [2, time, 0, 0, 0]);
            let _ = conn.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            );
        }
        let _ = conn.set_input_focus(InputFocus::PARENT, xid, 0u32);
        let _ = conn.flush();
    });
}
#[cfg(not(target_os = "linux"))]
pub fn focus(_: &tauri::WebviewWindow) {}

/// 菜单是窗口管理器特殊对待的类型，指针移入移出就可能换焦点，失焦不能作为关闭依据；
/// 监听全局原始输入，真实点击菜单外或按下 Esc 才关闭
#[cfg(target_os = "linux")]
pub fn watch_menu_close(app: &tauri::AppHandle, label: &str) {
    use gtk::glib::Cast;
    use gtk::prelude::*;
    use tauri::Manager;

    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let Some(gtk_window) = window.gtk_window().ok() else {
        return;
    };
    let Some(gdk_window) = gtk_window.window() else {
        return;
    };
    let Ok(x11) = gdk_window.downcast::<gdkx11::X11Window>() else {
        return;
    };
    let xid = x11.xid() as u32;
    let app = app.clone();
    let label = label.to_string();

    std::thread::spawn(move || {
        use x11rb::connection::Connection;
        use x11rb::protocol::xinput::{ConnectionExt as _, EventMask, XIEventMask};
        use x11rb::protocol::xproto::{
            ChangeWindowAttributesAux, ConnectionExt as _, EventMask as XEventMask,
        };

        let Ok((conn, screen)) = x11rb::connect(None) else {
            return;
        };
        let root = conn.setup().roots[screen].root;
        let supported = conn
            .xinput_xi_query_version(2, 2)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some();
        if !supported {
            return;
        }
        // XIAllMasterDevices 只取主设备，物理键不会按从设备重复上报
        let mask = EventMask {
            deviceid: 1,
            mask: vec![XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_KEY_PRESS],
        };
        let _ = conn.xinput_xi_select_events(root, &[mask]);
        // 窗口销毁即退出，线程不常驻
        let _ = conn.change_window_attributes(
            xid,
            &ChangeWindowAttributesAux::new().event_mask(XEventMask::STRUCTURE_NOTIFY),
        );
        let _ = conn.flush();
        let keys = crate::hotkeys::keys::key_map(&conn);

        loop {
            let Ok(event) = conn.wait_for_event() else {
                return;
            };
            let dismiss = match &event {
                x11rb::protocol::Event::XinputRawButtonPress(_) => !inside(&conn, root, xid),
                x11rb::protocol::Event::XinputRawKeyPress(event) => {
                    keys.get(&(event.detail as u8)) == Some(&0x1b)
                }
                x11rb::protocol::Event::DestroyNotify(event) if event.window == xid => return,
                _ => false,
            };
            if !dismiss {
                continue;
            }
            if let Some(window) = app.get_webview_window(&label) {
                let _ = window.close();
            }
            return;
        }
    });
}

/// 指针是否落在菜单窗口内
#[cfg(target_os = "linux")]
fn inside(conn: &x11rb::rust_connection::RustConnection, root: u32, window: u32) -> bool {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt as _;

    let Some(pointer) = conn
        .query_pointer(root)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
    else {
        return false;
    };
    let Some(point) = conn
        .translate_coordinates(root, window, pointer.root_x, pointer.root_y)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
    else {
        return false;
    };
    let Some(size) = conn
        .get_geometry(window)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
    else {
        return false;
    };
    point.dst_x >= 0
        && point.dst_y >= 0
        && u32::from(point.dst_x as u16) < u32::from(size.width)
        && u32::from(point.dst_y as u16) < u32::from(size.height)
}
#[cfg(not(target_os = "linux"))]
pub fn watch_menu_close(_: &tauri::AppHandle, _: &str) {}

pub use window_fx::*;
pub use windows_api::*;
