use super::*;
use super::source::{decode_uri, pack, send};

struct TargetState {
    types_ok: bool,
    hovered: Option<String>,
    /// 落点区域与源窗口，等选区数据返回后一次写入。
    pending: Option<(String, Window)>,
    stamp: u32,
}

pub fn install(app: &AppHandle, label: &str, win: Window, conn: Arc<RustConnection>, root: Window) {
    let Some(atoms) = atoms(&conn) else { return };
    let _ = conn.change_property(
        PropMode::REPLACE,
        win,
        atoms.aware,
        AtomEnum::ATOM,
        32,
        1,
        &VERSION.to_ne_bytes(),
    );
    let _ = conn.flush();
    targets()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(win, label.to_string());

    let app = app.clone();
    let label = label.to_string();
    std::thread::spawn(move || {
        let mut state = TargetState { types_ok: false, hovered: None, pending: None, stamp: 0 };
        loop {
            let mut busy = false;
            loop {
                match conn.poll_for_event() {
                    Ok(Some(XEvent::ClientMessage(event))) if event.window == win => {
                        busy = true;
                        handle_message(&app, &label, win, root, &conn, atoms, &mut state, event);
                    }
                    Ok(Some(XEvent::SelectionNotify(event))) if event.requestor == win => {
                        busy = true;
                        handle_notify(&app, &label, win, &conn, atoms, &mut state, event);
                    }
                    Ok(Some(_)) => busy = true,
                    Ok(None) => break,
                    Err(_) => return,
                }
            }
            std::thread::sleep(Duration::from_millis(if busy { 2 } else { 12 }));
        }
    });
}

fn handle_message(
    app: &AppHandle,
    label: &str,
    win: Window,
    root: Window,
    conn: &RustConnection,
    atoms: &Atoms,
    state: &mut TargetState,
    event: ClientMessageEvent,
) {
    let data = event.data.as_data32();
    if event.type_ == atoms.enter {
        state.types_ok = accepts_uri(conn, atoms, data[0], &data);
        state.stamp = 0;
    } else if event.type_ == atoms.position {
        let x = (data[2] >> 16) as u16 as i16 as i32;
        let y = (data[2] & 0xFFFF) as u16 as i16 as i32;
        state.stamp = data[3];
        let zone = hit_zone(label, win, root, conn, x, y);
        if state.hovered != zone {
            set_hover(app, label, &mut state.hovered, zone.clone());
        }
        send_status(conn, atoms, win, root, data[0], state.types_ok && zone.is_some());
    } else if event.type_ == atoms.leave {
        state.types_ok = false;
        state.pending = None;
        set_hover(app, label, &mut state.hovered, None);
    } else if event.type_ == atoms.drop {
        state.types_ok = false;
        let zone = state.hovered.clone();
        set_hover(app, label, &mut state.hovered, None);
        match zone {
            Some(zone) => {
                state.pending = Some((zone, data[0]));
                let time = if data[2] != 0 { data[2] } else { state.stamp };
                let _ = conn.convert_selection(win, atoms.selection, atoms.uri_list, atoms.data, time);
                let _ = conn.flush();
            }
            None => send_finished(conn, atoms, win, data[0], false),
        }
    }
}

/// 指针位置换成客户区坐标后查区域。
pub(super) fn hit_zone(label: &str, win: Window, root: Window, conn: &RustConnection, x: i32, y: i32) -> Option<String> {
    let origin = conn.translate_coordinates(root, win, x as i16, y as i16).ok()?.reply().ok()?;
    let point = (origin.dst_x as f64, origin.dst_y as f64);
    let slot = zone_slot(label);
    let list = slot.lock().ok()?;
    list.iter().find(|zone| zone.hit(point.0, point.1)).map(|zone| zone.id.clone())
}

fn set_hover(app: &AppHandle, label: &str, hovered: &mut Option<String>, next: Option<String>) {
    if *hovered == next {
        return;
    }
    *hovered = next.clone();
    let label = label.to_string();
    let _ = app.run_on_main_thread(move || report_hover(&label, next.as_deref()));
}

fn send_status(conn: &RustConnection, atoms: &Atoms, win: Window, root: Window, source: Window, accept: bool) {
    let (x, y, width, height) = window_rect(conn, win, root).unwrap_or((0, 0, 1, 1));
    let flags = if accept { 1u32 | 2 } else { 2 };
    let data = [win, flags, pack(x, y), pack(width as i32, height as i32), atoms.copy];
    send(conn, source, atoms.status, data);
}

fn send_finished(conn: &RustConnection, atoms: &Atoms, win: Window, source: Window, accepted: bool) {
    let data = [win, accepted as u32, atoms.copy, 0, 0];
    send(conn, source, atoms.finished, data);
}

fn handle_notify(
    app: &AppHandle,
    label: &str,
    win: Window,
    conn: &RustConnection,
    atoms: &Atoms,
    state: &mut TargetState,
    event: SelectionNotifyEvent,
) {
    if event.selection != atoms.selection {
        return;
    }
    let Some((zone, source)) = state.pending.take() else { return };
    if let Some(path) = read_uri(conn, win, event.property) {
        let label = label.to_string();
        let _ = app.run_on_main_thread(move || crate::slots::drop_paths(&label, &zone, &path));
        send_finished(conn, atoms, win, source, true);
    } else {
        send_finished(conn, atoms, win, source, false);
    }
    set_hover(app, label, &mut state.hovered, None);
}

fn read_uri(conn: &RustConnection, win: Window, property: u32) -> Option<String> {
    if property == 0 {
        return None;
    }
    let reply = conn
        .get_property(true, win, property, AtomEnum::ANY, 0, 8192)
        .ok()?
        .reply()
        .ok()?;
    decode_uri(&reply.value)
}

fn window_rect(conn: &RustConnection, win: Window, root: Window) -> Option<(i32, i32, u32, u32)> {
    let origin = conn.translate_coordinates(win, root, 0, 0).ok()?.reply().ok()?;
    let geometry = conn.get_geometry(win).ok()?.reply().ok()?;
    Some((origin.dst_x as i32, origin.dst_y as i32, geometry.width as u32, geometry.height as u32))
}

/// 源窗口是否提供 URI 列表；类型超过三个时读 XdndTypeList。
fn accepts_uri(conn: &RustConnection, atoms: &Atoms, source: Window, data: &[u32; 5]) -> bool {
    if data[1] & 1 != 0 {
        let list = conn
            .get_property(false, source, atoms.type_list, AtomEnum::ATOM, 0, 256)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(|values| values.collect::<Vec<_>>()))
            .unwrap_or_default();
        if list.contains(&atoms.uri_list) {
            return true;
        }
    }
    data[2..5].contains(&atoms.uri_list)
}
