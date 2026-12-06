use super::*;

pub(super) fn translate(event: XEvent, keys: &std::collections::HashMap<u8, u32>) -> Option<Event> {
    match event {
        XEvent::MotionNotify(event) => {
            Some(Event::Move(event.event_x as f32, event.event_y as f32))
        }
        XEvent::LeaveNotify(_) => Some(Event::Leave),
        XEvent::ButtonPress(event) => {
            LAST_INPUT.store(event.time, Ordering::Relaxed);
            match event.detail {
                1 => Some(Event::Down(event.event_x as f32, event.event_y as f32)),
                4 => Some(Event::Wheel(120)),
                5 => Some(Event::Wheel(-120)),
                _ => None,
            }
        }
        XEvent::ButtonRelease(event) => {
            LAST_INPUT.store(event.time, Ordering::Relaxed);
            match event.detail {
                1 => Some(Event::Up(event.event_x as f32, event.event_y as f32)),
                3 => Some(Event::Menu(event.event_x as f32, event.event_y as f32)),
                _ => None,
            }
        }
        XEvent::KeyPress(event) => keys.get(&event.detail).map(|key| Event::KeyDown(*key)),
        XEvent::KeyRelease(event) => keys.get(&event.detail).map(|key| Event::KeyUp(*key)),
        _ => None,
    }
}

pub(super) fn intern(conn: &RustConnection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|reply| reply.atom)
}

/// 映射后追加置顶状态；属性写在映射前会被 mutter 的状态同步覆盖
pub(super) fn set_state(conn: &RustConnection, root: Window, win: Window, above: bool) {
    let Some(prop) = intern(conn, "_NET_WM_STATE") else {
        return;
    };
    let name = if above {
        "_NET_WM_STATE_ABOVE"
    } else {
        "_NET_WM_STATE_BELOW"
    };
    let Some(atom) = intern(conn, name) else {
        return;
    };
    let event = ClientMessageEvent::new(32, win, prop, [1, atom, 0, 2, 0]);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    );
    let _ = conn.flush();
}

/// 分页器身份的 EWMH 重排；普通 ConfigureRequest 会被 mutter 丢弃
pub fn restack(conn: &RustConnection, root: Window, win: Window, detail: u32) {
    let Some(atom) = intern(conn, "_NET_RESTACK_WINDOW") else {
        return;
    };
    let event = ClientMessageEvent::new(32, win, atom, [2, 0, detail, 0, 0]);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    );
    let _ = conn.flush();
}

/// 把任意受管窗口提到同类窗口最上层，菜单等独立弹窗使用
pub fn restack_top(xid: u32) {
    let Ok((conn, screen)) = x11rb::connect(None) else {
        return;
    };
    let root = conn.setup().roots[screen].root;
    restack(&conn, root, xid, 0);
}

/// EWMH 置底：Wayland 下桌面窗不能带 BELOW 状态，用分页器请求压到普通层最下面
pub(super) fn lower(conn: &RustConnection, root: Window, win: Window) {
    let Some(atom) = intern(conn, "_NET_RESTACK_WINDOW") else {
        return;
    };
    // data.l[1] 为 detail（Below），data.l[2] 为 sibling（None）
    let event = ClientMessageEvent::new(32, win, atom, [2, 1, 0, 0, 0]);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    );
    let _ = conn.flush();
}

pub(super) fn set_atoms(
    conn: &RustConnection,
    win: Window,
    class: &str,
    title: &str,
    desktop: bool,
    panel: bool,
    managed: bool,
    interactive: bool,
) {
    let utf8 = intern(conn, "UTF8_STRING").unwrap_or(AtomEnum::STRING.into());
    if let Some(atom) = intern(conn, "_NET_WM_NAME") {
        let _ = conn.change_property(
            PropMode::REPLACE,
            win,
            atom,
            utf8,
            8,
            title.len() as u32,
            title.as_bytes(),
        );
    }
    if let Some(atom) = intern(conn, "WM_CLASS") {
        let value = format!("{class}\0{class}\0");
        let _ = conn.change_property(
            PropMode::REPLACE,
            win,
            atom,
            AtomEnum::STRING,
            8,
            value.len() as u32,
            value.as_bytes(),
        );
    }
    let kind = if desktop {
        if interactive && crate::app::wayland_session() {
            // mutter 不向 XWayland 的 DESKTOP 窗口转发指针，换成置底的普通窗口
            "_NET_WM_WINDOW_TYPE_NORMAL"
        } else {
            "_NET_WM_WINDOW_TYPE_DESKTOP"
        }
    } else if panel {
        // 菜单类窗口 mutter 不播开窗动画，浮层直接出现
        "_NET_WM_WINDOW_TYPE_MENU"
    } else {
        "_NET_WM_WINDOW_TYPE_UTILITY"
    };
    if let (Some(prop), Some(atom)) = (intern(conn, "_NET_WM_WINDOW_TYPE"), intern(conn, kind)) {
        let _ = conn.change_property(
            PropMode::REPLACE,
            win,
            prop,
            AtomEnum::ATOM,
            32,
            1,
            &atom.to_ne_bytes(),
        );
    }
    if managed {
        if desktop {
            let mut states = vec![
                "_NET_WM_STATE_STICKY",
                "_NET_WM_STATE_SKIP_TASKBAR",
                "_NET_WM_STATE_SKIP_PAGER",
            ];
            // mutter 不向 BELOW 的 XWayland 窗口转发指针，可交互桌面窗停在普通层由 park 置底
            if !(interactive && crate::app::wayland_session()) {
                states.insert(0, "_NET_WM_STATE_BELOW");
            }
            set_states(conn, win, &states);
            if let Some(prop) = intern(conn, "_NET_WM_DESKTOP") {
                let _ = conn.change_property(
                    PropMode::REPLACE,
                    win,
                    prop,
                    AtomEnum::CARDINAL,
                    32,
                    1,
                    &u32::MAX.to_ne_bytes(),
                );
            }
        } else {
            set_states(
                conn,
                win,
                &[
                    "_NET_WM_STATE_ABOVE",
                    "_NET_WM_STATE_SKIP_TASKBAR",
                    "_NET_WM_STATE_SKIP_PAGER",
                ],
            );
        }
        if let Some(prop) = intern(conn, "_NET_WM_PID") {
            let _ = conn.change_property(
                PropMode::REPLACE,
                win,
                prop,
                AtomEnum::CARDINAL,
                32,
                1,
                &std::process::id().to_ne_bytes(),
            );
        }
        if let Some(prop) = intern(conn, "_MOTIF_WM_HINTS") {
            let mut data = Vec::with_capacity(20);
            for value in [2u32, 0, 0, 0, 0] {
                data.extend_from_slice(&value.to_ne_bytes());
            }
            let _ = conn.change_property(PropMode::REPLACE, win, prop, prop, 32, 5, &data);
        }
    }
}

pub(super) fn set_states(conn: &RustConnection, win: Window, names: &[&str]) {
    let Some(prop) = intern(conn, "_NET_WM_STATE") else {
        return;
    };
    let atoms: Vec<u32> = names.iter().filter_map(|name| intern(conn, name)).collect();
    let mut data = Vec::with_capacity(atoms.len() * 4);
    for atom in &atoms {
        data.extend_from_slice(&atom.to_ne_bytes());
    }
    let _ = conn.change_property(
        PropMode::REPLACE,
        win,
        prop,
        AtomEnum::ATOM,
        32,
        atoms.len() as u32,
        &data,
    );
}

pub(super) fn set_below(conn: &RustConnection, win: Window, below: bool) {
    let Some(prop) = intern(conn, "_NET_WM_STATE") else {
        return;
    };
    let Some(atom) = intern(
        conn,
        if below {
            "_NET_WM_STATE_BELOW"
        } else {
            "_NET_WM_STATE_ABOVE"
        },
    ) else {
        return;
    };
    let _ = conn.change_property(
        PropMode::REPLACE,
        win,
        prop,
        AtomEnum::ATOM,
        32,
        1,
        &atom.to_ne_bytes(),
    );
}

pub(super) fn net_workarea(conn: &RustConnection, root: Window) -> Option<(i32, i32, u32, u32)> {
    let atom = intern(conn, "_NET_WORKAREA")?;
    let reply = conn
        .get_property(false, root, atom, AtomEnum::CARDINAL, 0, 4)
        .ok()?
        .reply()
        .ok()?;
    let values: Vec<u32> = reply.value32()?.collect();
    if values.len() < 4 {
        return None;
    }
    Some((values[0] as i32, values[1] as i32, values[2], values[3]))
}

pub(super) fn xft_dpi(conn: &RustConnection, root: Window) -> Option<f32> {
    let screen = &conn.setup().roots[0];
    let atom = intern(conn, "RESOURCE_MANAGER")?;
    let reply = conn
        .get_property(false, root, atom, AtomEnum::STRING, 0, 4096)
        .ok()?
        .reply()
        .ok()?;
    let text = String::from_utf8_lossy(&reply.value);
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("Xft.dpi:") {
            if let Ok(dpi) = value.trim().parse::<f32>() {
                return Some(dpi / 96.0);
            }
        }
    }
    let mm = screen.width_in_millimeters.max(1) as f32;
    Some(screen.width_in_pixels as f32 / mm * 25.4 / 96.0)
}
