use super::*;
use super::target::hit_zone;

/// 把格子文件拖出窗口，只复制文件，原路径不动；阻塞到松手或落点确认。
pub fn begin_file_drag(path: String, size: u32, source: Option<(String, String)>) -> DragResult {
    *drag_source().lock().unwrap_or_else(|error| error.into_inner()) = source;
    *last_drop().lock().unwrap_or_else(|error| error.into_inner()) = None;

    let dropped = drag(&path, size.clamp(1, 128));
    let report = last_drop().lock().unwrap_or_else(|error| error.into_inner()).take();
    *drag_source().lock().unwrap_or_else(|error| error.into_inner()) = None;

    match report {
        Some((window, zone, same_source, handled)) => DragResult {
            dropped,
            window: Some(window),
            zone: Some(zone),
            same_source,
            handled,
        },
        None => DragResult { dropped, window: None, zone: None, same_source: false, handled: false },
    }
}

struct External {
    win: Window,
    version: u32,
    accepted: bool,
}

fn drag(path: &str, size: u32) -> bool {
    let Ok((conn, screen)) = x11rb::connect(None) else { return false };
    let root = conn.setup().roots[screen].root;
    let Some(atoms) = atoms(&conn) else { return false };
    let Some(pointer) = query(&conn, root) else { return false };
    if !pressed(pointer.mask) {
        return false;
    }

    let Ok(win) = conn.generate_id() else { return false };
    let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    let created = conn
        .create_window(0, win, root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, 0, &aux)
        .ok()
        .and_then(|cookie| cookie.check().ok());
    if created.is_none() {
        return false;
    }
    let _ = conn.flush();

    let mut stamp = fresh_time(&conn, win, atoms);
    let _ = conn.set_selection_owner(win, atoms.selection, stamp);
    let _ = conn.flush();

    let mut uri = encode_uri(path);
    uri.push_str("\r\n");
    let uri = uri.into_bytes();
    let sprite = crate::icons::decoded(path, false, size)
        .map(|decoded| sprite::from_rgba(decoded.size, decoded.size, &decoded.pixels));

    if let Some(sprite) = &sprite {
        show_icon(sprite, pointer.root_x as i32, pointer.root_y as i32);
    }

    let mut current: Option<External> = None;
    let mut hover: Option<(String, String)> = None;
    let mut icon_at = (pointer.root_x as i32, pointer.root_y as i32);
    let mut sent_at = Instant::now() - Duration::from_millis(100);
    let mut sent_position = (i32::MIN, i32::MIN);
    let mut stamp_at = Instant::now();
    let mut dropped = false;

    loop {
        drain(&conn, win, atoms, &uri, &mut stamp, &mut current);
        if stamp_at.elapsed() >= Duration::from_millis(200) {
            bump_time(&conn, win, atoms);
            stamp_at = Instant::now();
        }

        let Some(pointer) = query(&conn, root) else { break };
        let (x, y) = (pointer.root_x as i32, pointer.root_y as i32);
        if (x, y) != icon_at {
            icon_at = (x, y);
            if let Some(sprite) = &sprite {
                show_icon(sprite, x, y);
            }
        }

        let target = resolve(&conn, atoms, root, pointer.child);
        let local = target.and_then(local_label);
        if let Some(label) = local {
            if let Some(old) = current.take() {
                send_leave(&conn, atoms, win, old.win);
            }
            let zone = target.and_then(|target| hit_zone(&label, target, root, &conn, x, y));
            set_local_hover(&mut hover, label.clone(), zone.clone());

            if !pressed(pointer.mask) {
                if let Some(zone) = zone {
                    let same = is_drag_source(&label, &zone);
                    let mut handled = false;
                    if !same {
                        match drag_source_pair() {
                            Some((source_label, source_id)) => {
                                crate::slots::move_slot(&source_label, &source_id, &label, &zone, path);
                            }
                            // 没有登记来源（前端发起）时按外部文件写入
                            None => crate::slots::drop_paths(&label, &zone, path),
                        }
                        handled = true;
                    }
                    *last_drop().lock().unwrap_or_else(|error| error.into_inner()) =
                        Some((label.clone(), zone, same, handled));
                    dropped = true;
                }
                break;
            }
        } else {
            clear_local_hover(&mut hover);
            if let Some(target) = target {
                let version = aware_version(&conn, atoms, target).unwrap_or(0);
                let changed = current.as_ref().map(|external| external.win) != Some(target);
                if changed {
                    if let Some(old) = current.take() {
                        send_leave(&conn, atoms, win, old.win);
                    }
                    send_enter(&conn, atoms, win, target);
                    current = Some(External { win: target, version, accepted: false });
                    sent_position = (i32::MIN, i32::MIN);
                }
                if sent_position != (x, y) && sent_at.elapsed() >= Duration::from_millis(50) {
                    send_position(&conn, atoms, win, target, x, y, stamp);
                    sent_position = (x, y);
                    sent_at = Instant::now();
                }
                if !pressed(pointer.mask) {
                    let mut accepted = current.as_ref().map(|external| external.accepted).unwrap_or(false);
                    // 刚进入目标就松手时给 Status 留一点时间，避免误判为取消
                    if !accepted {
                        let deadline = Instant::now() + Duration::from_millis(250);
                        while !accepted && Instant::now() < deadline {
                            drain(&conn, win, atoms, &uri, &mut stamp, &mut current);
                            accepted = current.as_ref().map(|external| external.accepted).unwrap_or(false);
                            std::thread::sleep(Duration::from_millis(4));
                        }
                    }
                    if accepted {
                        // 最后一次位置必须送达，落点才会落在松手处
                        send_position(&conn, atoms, win, target, x, y, stamp);
                        send_drop(&conn, atoms, win, target, stamp);
                        let version = current.as_ref().map(|external| external.version).unwrap_or(0);
                        current = None;
                        dropped = if version >= 5 {
                            wait_finished(&conn, atoms, win, &uri, &mut stamp)
                        } else {
                            true
                        };
                    } else {
                        send_leave(&conn, atoms, win, target);
                    }
                    break;
                }
            } else {
                if let Some(old) = current.take() {
                    send_leave(&conn, atoms, win, old.win);
                }
                if !pressed(pointer.mask) {
                    break;
                }
            }
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    clear_local_hover(&mut hover);
    if let Some(old) = current.take() {
        send_leave(&conn, atoms, win, old.win);
    }
    hide_icon();
    let _ = conn.flush();
    dropped
}

fn set_local_hover(hover: &mut Option<(String, String)>, label: String, zone: Option<String>) {
    let next = zone.map(|zone| (label, zone));
    if *hover == next {
        return;
    }
    clear_local_hover(hover);
    if let Some((label, zone)) = &next {
        report_hover(label, Some(zone));
    }
    *hover = next;
}

fn clear_local_hover(hover: &mut Option<(String, String)>) {
    if let Some((label, _)) = hover.take() {
        report_hover(&label, None);
    }
}

fn drain(
    conn: &RustConnection,
    win: Window,
    atoms: &Atoms,
    uri: &[u8],
    stamp: &mut u32,
    current: &mut Option<External>,
) {
    while let Ok(Some(event)) = conn.poll_for_event() {
        match event {
            XEvent::SelectionRequest(request) => serve(conn, atoms, uri, request),
            XEvent::ClientMessage(message) if message.window == win => {
                let data = message.data.as_data32();
                if message.type_ == atoms.status {
                    if let Some(external) = current.as_mut() {
                        if external.win == data[0] {
                            external.accepted = data[1] & 1 != 0;
                        }
                    }
                }
            }
            XEvent::PropertyNotify(event) if event.window == win && event.atom == atoms.time => {
                *stamp = event.time;
            }
            _ => {}
        }
    }
}

/// 等待落点确认，期间继续提供选区数据。
fn wait_finished(conn: &RustConnection, atoms: &Atoms, win: Window, uri: &[u8], stamp: &mut u32) -> bool {
    let deadline = Instant::now() + Duration::from_millis(1500);
    loop {
        while let Ok(Some(event)) = conn.poll_for_event() {
            match event {
                XEvent::SelectionRequest(request) => serve(conn, atoms, uri, request),
                XEvent::ClientMessage(message) if message.window == win => {
                    if message.type_ == atoms.finished {
                        return message.data.as_data32()[1] & 1 != 0;
                    }
                }
                XEvent::PropertyNotify(event) if event.window == win && event.atom == atoms.time => {
                    *stamp = event.time;
                }
                _ => {}
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// 应答选区请求：TARGETS 与文本类型给数据，其余拒绝。
fn serve(conn: &RustConnection, atoms: &Atoms, uri: &[u8], request: SelectionRequestEvent) {
    if request.selection != atoms.selection {
        return;
    }
    let property = if request.property != 0 { request.property } else { request.target };
    let answered = if request.target == atoms.targets {
        let list = [atoms.targets, atoms.uri_list];
        let mut data = Vec::with_capacity(list.len() * 4);
        for atom in list {
            data.extend_from_slice(&atom.to_ne_bytes());
        }
        conn.change_property(
            PropMode::REPLACE,
            request.requestor,
            property,
            AtomEnum::ATOM,
            32,
            list.len() as u32,
            &data,
        )
        .is_ok()
    } else if request.target == atoms.uri_list {
        conn.change_property(
            PropMode::REPLACE,
            request.requestor,
            property,
            request.target,
            8,
            uri.len() as u32,
            uri,
        )
        .is_ok()
    } else {
        false
    };

    let notify = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: request.time,
        requestor: request.requestor,
        selection: request.selection,
        target: request.target,
        property: if answered { property } else { 0 },
    };
    let _ = conn.send_event(false, request.requestor, EventMask::NO_EVENT, notify);
    let _ = conn.flush();
}

fn send_enter(conn: &RustConnection, atoms: &Atoms, win: Window, target: Window) {
    let data = [win, VERSION << 24, atoms.uri_list, 0, 0];
    send(conn, target, atoms.enter, data);
}

fn send_position(
    conn: &RustConnection,
    atoms: &Atoms,
    win: Window,
    target: Window,
    x: i32,
    y: i32,
    stamp: u32,
) {
    let data = [win, 0, pack(x, y), stamp, atoms.copy];
    send(conn, target, atoms.position, data);
}

fn send_leave(conn: &RustConnection, atoms: &Atoms, win: Window, target: Window) {
    send(conn, target, atoms.leave, [win, 0, 0, 0, 0]);
}

fn send_drop(conn: &RustConnection, atoms: &Atoms, win: Window, target: Window, stamp: u32) {
    send(conn, target, atoms.drop, [win, 0, stamp, 0, 0]);
}

pub(super) fn send(conn: &RustConnection, target: Window, type_: u32, data: [u32; 5]) {
    let event = ClientMessageEvent::new(32, target, type_, data);
    let _ = conn.send_event(false, target, EventMask::NO_EVENT, event);
    let _ = conn.flush();
}

fn show_icon(sprite: &Sprite, x: i32, y: i32) {
    crate::hud::dragicon::show(DRAG_OWNER, sprite, x, y);
}

fn hide_icon() {
    crate::hud::dragicon::hide(DRAG_OWNER);
}

fn query(conn: &RustConnection, win: Window) -> Option<x11rb::protocol::xproto::QueryPointerReply> {
    conn.query_pointer(win).ok()?.reply().ok()
}

fn pressed(mask: KeyButMask) -> bool {
    mask.contains(KeyButMask::BUTTON1) || mask.contains(KeyButMask::BUTTON3)
}

/// 属性变化带回服务器时间，避免用 CurrentTime 抢选区。
fn fresh_time(conn: &RustConnection, win: Window, atoms: &Atoms) -> u32 {
    bump_time(conn, win, atoms);
    let _ = conn.flush();
    let deadline = Instant::now() + Duration::from_millis(250);
    while Instant::now() < deadline {
        match conn.poll_for_event() {
            Ok(Some(XEvent::PropertyNotify(event))) if event.window == win && event.atom == atoms.time => {
                return event.time;
            }
            Ok(Some(_)) => {}
            Ok(None) => std::thread::sleep(Duration::from_millis(2)),
            Err(_) => break,
        }
    }
    0
}

fn bump_time(conn: &RustConnection, win: Window, atoms: &Atoms) {
    static COUNTER: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let value = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ = conn.change_property(PropMode::REPLACE, win, atoms.time, AtomEnum::CARDINAL, 8, 1, &[value]);
    let _ = conn.flush();
}

fn aware_version(conn: &RustConnection, atoms: &Atoms, win: Window) -> Option<u32> {
    let reply = conn.get_property(false, win, atoms.aware, AtomEnum::ATOM, 0, 1).ok()?.reply().ok()?;
    let version = reply.value32()?.next();
    version
}

/// 指针下最深子窗口后向上找注册了 XdndAware 的窗口。
fn resolve(conn: &RustConnection, atoms: &Atoms, root: Window, start: Window) -> Option<Window> {
    if start == 0 || start == root {
        return None;
    }
    let mut win = start;
    for _ in 0..16 {
        let Some(reply) = query(conn, win) else { break };
        if reply.child == 0 {
            break;
        }
        win = reply.child;
    }
    let helpers = helpers().lock().unwrap_or_else(|error| error.into_inner());
    loop {
        if win == 0 || win == root {
            return None;
        }
        if !helpers.contains(&win) && aware_version(conn, atoms, win).is_some() {
            return Some(win);
        }
        let tree = conn.query_tree(win).ok()?.reply().ok()?;
        if tree.parent == 0 || tree.parent == root {
            return None;
        }
        win = tree.parent;
    }
}

pub(super) fn pack(x: i32, y: i32) -> u32 {
    ((x as u16 as u32) << 16) | (y as u16 as u32)
}

fn encode_uri(path: &str) -> String {
    let mut out = String::from("file://");
    for &byte in path.as_bytes() {
        let plain = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/' | b':');
        if plain {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// 取第一行有效 URI；支持 CRLF/LF 分隔与百分号编码，忽略非本地文件。
pub(super) fn decode_uri(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    for line in text.split(['\r', '\n']) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(path) = file_path(line) {
            return Some(path);
        }
    }
    None
}

fn file_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16)?;
            let low = (bytes[index + 2] as char).to_digit(16)?;
            out.push((high * 16 + low) as u8);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// 其余窗口不接受外部文件，保持与 Windows 之外的平台一致。
pub fn install_all(_: &AppHandle) {}
