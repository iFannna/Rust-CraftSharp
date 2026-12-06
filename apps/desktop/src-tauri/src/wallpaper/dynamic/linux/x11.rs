use super::*;

pub(super) fn fullscreen_cover(conn: &RustConnection, root: XWindow) -> Option<Bounds> {
    let active = read32(conn, root, "_NET_ACTIVE_WINDOW")?;
    if active == 0 || active == u32::MAX {
        return None;
    }
    let property = intern(conn, "_NET_WM_STATE")?;
    let fullscreen = intern(conn, "_NET_WM_STATE_FULLSCREEN")?;
    let states: Vec<u32> = conn
        .get_property(false, active, property, AtomEnum::ATOM, 0, 64)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .collect();
    if !states.contains(&fullscreen) {
        return None;
    }
    let size = conn.get_geometry(active).ok()?.reply().ok()?;
    let origin = conn
        .translate_coordinates(active, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    let left = origin.dst_x as i32;
    let top = origin.dst_y as i32;
    Some(Bounds {
        left,
        top,
        right: left + size.width as i32,
        bottom: top + size.height as i32,
    })
}

/// 桌面层的其它窗口（例如桌面图标）压在视频下方时，把视频重新沉底
pub(super) fn icons_below(conn: &RustConnection, root: XWindow, xids: &[u32]) -> bool {
    window::read_stack(conn, root)
        .and_then(|stack| stack.iter().position(|win| xids.contains(win)))
        .is_some_and(|lowest| lowest > 0)
}

pub(super) fn read32(conn: &RustConnection, win: XWindow, name: &str) -> Option<u32> {
    let atom = intern(conn, name)?;
    // _NET_ACTIVE_WINDOW 的类型是 WINDOW，按具体类型取会拿不到数据
    conn.get_property(false, win, atom, AtomEnum::ANY, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .next()
}

pub(super) fn intern(conn: &RustConnection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|reply| reply.atom)
}

pub(super) fn covers(window: Bounds, screen: Bounds) -> bool {
    window.left <= screen.left + 2
        && window.top <= screen.top + 2
        && window.right >= screen.right - 2
        && window.bottom >= screen.bottom - 2
}

pub(super) fn bounds_of(monitor: &desktop::MonitorInfo) -> Bounds {
    Bounds {
        left: monitor.left,
        top: monitor.top,
        right: monitor.right,
        bottom: monitor.bottom,
    }
}

pub(super) fn virtual_bounds(monitors: &[desktop::MonitorInfo]) -> Option<Bounds> {
    Some(Bounds {
        left: monitors.iter().map(|monitor| monitor.left).min()?,
        top: monitors.iter().map(|monitor| monitor.top).min()?,
        right: monitors.iter().map(|monitor| monitor.right).max()?,
        bottom: monitors.iter().map(|monitor| monitor.bottom).max()?,
    })
}
