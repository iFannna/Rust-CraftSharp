use super::*;

pub(super) static DROP_TARGET_VTBL: DropTargetVtbl = DropTargetVtbl {
    query_interface: target_query_interface,
    add_ref: target_add_ref,
    release: target_release,
    drag_enter: target_drag_enter,
    drag_over: target_drag_over,
    drag_leave: target_drag_leave,
    drop: target_drop,
};

fn target_of<'a>(this: *mut c_void) -> &'a DropTarget {
    unsafe { &*(this as *const DropTarget) }
}

unsafe extern "system" fn target_query_interface(
    this: *mut c_void,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    if iid.is_null() || out.is_null() {
        return -1;
    }
    let iid = *iid;
    if iid == IID_UNKNOWN || iid == IID_DROP_TARGET {
        *out = this;
        target_add_ref(this);
        S_OK
    } else {
        *out = ptr::null_mut();
        -1
    }
}

unsafe extern "system" fn target_add_ref(this: *mut c_void) -> u32 {
    target_of(this).refs.fetch_add(1, Ordering::SeqCst) + 1
}

unsafe extern "system" fn target_release(this: *mut c_void) -> u32 {
    let target = target_of(this);
    let left = target.refs.fetch_sub(1, Ordering::SeqCst) - 1;
    if left == 0 {
        if let Some(helper) = *target
            .helper
            .lock()
            .unwrap_or_else(|error| error.into_inner())
        {
            drop_helper_release(helper);
        }
        drop(Box::from_raw(this as *mut DropTarget));
    }
    left
}

fn drop_helper_release(helper: isize) {
    unsafe {
        let vtbl = *(helper as *const *const DropTargetHelperVtbl);
        ((*vtbl).release)(helper as *mut c_void);
    }
}

fn helper_of(target: &DropTarget) -> Option<isize> {
    *target.helper.lock().unwrap()
}

fn hit_zone(target: &DropTarget, point: &PointL) -> Option<String> {
    let list = target.zones.lock().ok()?;
    let x = point.x as f64;
    let y = point.y as f64;
    list.iter()
        .find(|zone| zone.hit(x, y))
        .map(|zone| zone.id.clone())
}

/// 记录当前悬停区域，只在变化时通知，避免每次 DragOver 都重绘。
fn update_hover(target: &DropTarget, zone: Option<&str>) {
    let mut hover = target
        .hover
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if hover.as_deref() == zone {
        return;
    }
    *hover = zone.map(str::to_string);
    drop(hover);
    report_hover(&target.label, zone);
}

unsafe extern "system" fn target_drag_enter(
    this: *mut c_void,
    data: *mut c_void,
    _keys: u32,
    point: PointL,
    effect: *mut u32,
) -> i32 {
    let target = target_of(this);
    let mut client = point;
    ScreenToClient(target.window, &mut client);

    let has_files = !read_paths(data)
        .map(|paths| paths.is_empty())
        .unwrap_or(true);
    target.entered.store(has_files, Ordering::SeqCst);

    let zone = if has_files {
        hit_zone(target, &client)
    } else {
        None
    };
    update_hover(target, zone.as_deref());
    let drop_effect = if zone.is_some() {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    };
    if !effect.is_null() {
        *effect = drop_effect;
    }

    if let Some(helper) = helper_of(target) {
        let vtbl = *(helper as *const *const DropTargetHelperVtbl);
        ((*vtbl).drag_enter)(
            helper as *mut c_void,
            target.window,
            data,
            &point,
            drop_effect,
        );
    }
    S_OK
}

unsafe extern "system" fn target_drag_over(
    this: *mut c_void,
    _keys: u32,
    point: PointL,
    effect: *mut u32,
) -> i32 {
    let target = target_of(this);
    let mut client = point;
    ScreenToClient(target.window, &mut client);

    let zone = if target.entered.load(Ordering::SeqCst) {
        hit_zone(target, &client)
    } else {
        None
    };
    update_hover(target, zone.as_deref());
    let drop_effect = if zone.is_some() {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    };
    if !effect.is_null() {
        *effect = drop_effect;
    }

    if let Some(helper) = helper_of(target) {
        let vtbl = *(helper as *const *const DropTargetHelperVtbl);
        ((*vtbl).drag_over)(helper as *mut c_void, &point, drop_effect);
    }
    S_OK
}

unsafe extern "system" fn target_drag_leave(this: *mut c_void) -> i32 {
    let target = target_of(this);
    target.entered.store(false, Ordering::SeqCst);
    update_hover(target, None);

    if let Some(helper) = helper_of(target) {
        let vtbl = *(helper as *const *const DropTargetHelperVtbl);
        ((*vtbl).drag_leave)(helper as *mut c_void);
    }
    S_OK
}

unsafe extern "system" fn target_drop(
    this: *mut c_void,
    data: *mut c_void,
    _keys: u32,
    point: PointL,
    effect: *mut u32,
) -> i32 {
    let target = target_of(this);
    target.entered.store(false, Ordering::SeqCst);
    update_hover(target, None);

    let mut client = point;
    ScreenToClient(target.window, &mut client);
    let zone = hit_zone(target, &client);
    let paths = read_paths(data).unwrap_or_default();
    let same_source = zone
        .as_deref()
        .map(|zone| is_drag_source(&target.label, zone))
        .unwrap_or(false);

    let drop_effect = if zone.is_some() && !paths.is_empty() {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    };
    if !effect.is_null() {
        *effect = drop_effect;
    }

    if let Some(helper) = helper_of(target) {
        let vtbl = *(helper as *const *const DropTargetHelperVtbl);
        ((*vtbl).drop)(helper as *mut c_void, data, &point, drop_effect);
    }

    if let Some(zone) = zone {
        if !paths.is_empty() {
            let mut handled = false;
            // 落回发起拖出的原格子等价于取消，不写回也别覆盖原数据
            if !same_source {
                match drag_source_pair() {
                    // 跨窗口拖动：源格到目标格一次原子搬移，发起方不再二次清空
                    Some((source_window, source_zone)) => {
                        crate::slots::move_slot(
                            &source_window,
                            &source_zone,
                            &target.label,
                            &zone,
                            &paths[0],
                        );
                        handled = true;
                    }
                    // 资源管理器拖入：只写目标格
                    None => {
                        crate::slots::drop_paths(&target.label, &zone, &paths[0]);
                        handled = true;
                    }
                }
            }
            if let Ok(mut drop) = last_drop().lock() {
                *drop = Some((target.label.clone(), zone.clone(), same_source, handled));
            }
        }
    }
    if target.label == "inventory" {
        // 资源管理器拖入后前台仍停在源窗口，立刻与消息循环各尝试一次收回键盘
        crate::hud::inventory::focus_now(target.window);
        crate::hud::inventory::focus_after_drop(target.window);
    }
    S_OK
}

/// 读取 CF_HDROP 文件列表，非文件拖放返回 None。
pub(super) unsafe fn read_paths(data: *mut c_void) -> Option<Vec<String>> {
    if data.is_null() {
        return None;
    }

    let vtbl = *(data as *const *const DataObjectVtbl);
    let format = FormatEtc {
        cf_format: CF_HDROP,
        ptd: ptr::null_mut(),
        dw_aspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    };
    let mut medium = StgMedium::default();
    if ((*vtbl).get_data)(data, &format, &mut medium) < 0 {
        return None;
    }

    let drop = medium.data as isize;
    let count = DragQueryFileW(drop, u32::MAX, ptr::null_mut(), 0);
    let mut paths = Vec::new();
    for index in 0..count {
        let length = DragQueryFileW(drop, index, ptr::null_mut(), 0);
        if length == 0 {
            continue;
        }
        let mut buffer = vec![0u16; length as usize + 1];
        let written = DragQueryFileW(drop, index, buffer.as_mut_ptr(), buffer.len() as u32);
        if written > 0 {
            paths.push(String::from_utf16_lossy(&buffer[..written as usize]));
        }
    }

    ReleaseStgMedium(&mut medium);
    Some(paths)
}
