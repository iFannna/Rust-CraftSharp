use super::*;

/// 把格子文件拖到窗口外，向系统发起拖放，只复制文件本身。
/// OLE 拖放会接管鼠标直到松手，必须在有消息循环的线程上调用，期间会被阻塞。
/// 返回落点信息，调用方据此决定清空格子、还原图标还是原地不动。
pub fn begin_file_drag(path: String, size: u32, source: Option<(String, String)>) -> DragResult {
    // 发起侧在主线程，这里的按键状态可靠，用来判断是不是真的按着拖
    let pressed = button_down();
    *drag_source()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = source;
    *last_drop()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;

    // SAFETY: 调用线程已初始化 OLE，拖放结束后自行释放
    let dropped = unsafe { drag_out(&path, size, pressed) };
    let report = {
        let mut drop = last_drop()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        drop.take()
    };
    *drag_source()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;

    match report {
        Some((window, zone, same_source, handled)) => DragResult {
            dropped,
            window: Some(window),
            zone: Some(zone),
            same_source,
            handled,
        },
        None => DragResult {
            dropped,
            window: None,
            zone: None,
            same_source: false,
            handled: false,
        },
    }
}

fn button_down() -> bool {
    // SAFETY: 只读全局键态
    unsafe {
        GetAsyncKeyState(VK_LBUTTON) & 0x8000u16 as i16 != 0
            || GetAsyncKeyState(VK_RBUTTON) & 0x8000u16 as i16 != 0
    }
}

/// 以父文件夹加子项的方式创建拖放数据对象，文件项才会提供 CF_HDROP。
unsafe fn create_data_object(path: &str) -> Option<*mut c_void> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut full: *mut c_void = ptr::null_mut();
    if SHParseDisplayName(
        wide.as_ptr(),
        ptr::null_mut(),
        &mut full,
        0,
        ptr::null_mut(),
    ) < 0
    {
        return None;
    }

    // 子项 PIDL 指向完整 PIDL 内部，必须等数据对象创建完再释放
    let mut folder: *mut c_void = ptr::null_mut();
    let mut child: *mut c_void = ptr::null_mut();
    let mut folder_pidl: *mut c_void = ptr::null_mut();
    let mut data: *mut c_void = ptr::null_mut();

    let bound = SHBindToParent(full, &IID_SHELL_FOLDER, &mut folder, &mut child);
    if bound >= 0 && !folder.is_null() && !child.is_null() {
        let listed = SHGetIDListFromObject(folder, &mut folder_pidl);
        if listed >= 0 && !folder_pidl.is_null() {
            SHCreateDataObject(
                folder_pidl,
                1,
                &child,
                ptr::null_mut(),
                &IID_DATA_OBJECT,
                &mut data,
            );
        }
    }

    if !folder.is_null() {
        let folder_vtbl = *(folder as *const *const DataObjectVtbl);
        ((*folder_vtbl).release)(folder);
    }
    if !folder_pidl.is_null() {
        CoTaskMemFree(folder_pidl);
    }
    CoTaskMemFree(full);

    if data.is_null() {
        None
    } else {
        Some(data)
    }
}

pub(super) struct DragSession {
    pub(super) data: *mut c_void,
    pub(super) source: *mut c_void,
    pub(super) helper: Option<isize>,
    pub(super) bitmap: Option<isize>,
}

/// 组装系统拖放数据和拖拽图像，调用方负责 DoDragDrop 后收尾。
pub(super) unsafe fn prepare(path: &str, size: u32, pressed: bool) -> Option<DragSession> {
    let data = create_data_object(path)?;

    let helper = create_source_helper();
    let image = make_drag_image(path, size);
    if let (Some(helper), Some((bitmap, width, height))) = (helper, &image) {
        let picture = ShDragImage {
            size: Size {
                cx: *width as i32,
                cy: *height as i32,
            },
            offset: PointL {
                x: *width as i32 / 2,
                y: *height as i32 / 2,
            },
            image: *bitmap,
            color_key: 0xFFFF_FFFF,
        };
        let vtbl = *(helper as *const *const DragSourceHelperVtbl);
        ((*vtbl).initialize_from_bitmap)(helper as *mut c_void, &picture, data);
    }

    let source = Box::into_raw(Box::new(DropSource {
        vtbl: &DROP_SOURCE_VTBL,
        refs: AtomicU32::new(1),
        armed: AtomicBool::new(pressed),
    })) as *mut c_void;

    Some(DragSession {
        data,
        source,
        helper,
        bitmap: image.map(|(bitmap, _, _)| bitmap),
    })
}

pub(super) unsafe fn release(session: DragSession) {
    let source_vtbl = *(session.source as *const *const DropSourceVtbl);
    ((*source_vtbl).release)(session.source);

    let data_vtbl = *(session.data as *const *const DataObjectVtbl);
    ((*data_vtbl).release)(session.data);

    if let Some(bitmap) = session.bitmap {
        DeleteObject(bitmap);
    }
    if let Some(helper) = session.helper {
        let vtbl = *(helper as *const *const DragSourceHelperVtbl);
        ((*vtbl).release)(helper as *mut c_void);
    }
}

/// 发起系统拖放，返回文件是否已经被放到别处。取消时返回 false。
/// 只提供复制，原路径文件不动；落点为复制时调用方清空格子。
unsafe fn drag_out(path: &str, size: u32, pressed: bool) -> bool {
    if OleInitialize(ptr::null_mut()) < 0 {
        return false;
    }

    let mut dropped = false;
    if let Some(session) = prepare(path, size, pressed) {
        let mut effect = DROPEFFECT_COPY;
        DoDragDrop(session.data, session.source, DROPEFFECT_COPY, &mut effect);
        dropped = effect & DROPEFFECT_COPY != 0;
        release(session);
    }

    OleUninitialize();
    dropped
}

unsafe fn create_source_helper() -> Option<isize> {
    let mut helper: *mut c_void = ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_DRAG_DROP_HELPER,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_DRAG_SOURCE_HELPER,
        &mut helper,
    );
    if hr < 0 || helper.is_null() {
        None
    } else {
        Some(helper as isize)
    }
}

/// 用格子图标生成拖拽图像，返回位图与尺寸。
unsafe fn make_drag_image(path: &str, size: u32) -> Option<(isize, u32, u32)> {
    let side = size.clamp(1, 128);
    let decoded = crate::icons::decoded(path, false, side)?;

    let mut pixels = Vec::with_capacity((side * side) as usize);
    for pixel in decoded.pixels.chunks_exact(4) {
        let alpha = pixel[3] as u32;
        let red = pixel[0] as u32 * alpha / 255;
        let green = pixel[1] as u32 * alpha / 255;
        let blue = pixel[2] as u32 * alpha / 255;
        pixels.push((alpha << 24) | (red << 16) | (green << 8) | blue);
    }

    let info = BitmapInfo {
        header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width: side as i32,
            height: -(side as i32),
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: (side * side * 4) as u32,
            x_ppm: 0,
            y_ppm: 0,
            clr_used: 0,
            clr_important: 0,
        },
        colors: [0],
    };

    let mut bits: *mut c_void = ptr::null_mut();
    let bitmap = CreateDIBSection(0, &info, 0, &mut bits, 0, 0);
    if bitmap == 0 || bits.is_null() {
        return None;
    }
    ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());

    Some((bitmap, side, side))
}

static DROP_SOURCE_VTBL: DropSourceVtbl = DropSourceVtbl {
    query_interface: source_query_interface,
    add_ref: source_add_ref,
    release: source_release,
    query_continue_drag: source_query_continue_drag,
    give_feedback: source_give_feedback,
};

unsafe extern "system" fn source_query_interface(
    this: *mut c_void,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    if iid.is_null() || out.is_null() {
        return -1;
    }
    if *iid == IID_UNKNOWN || *iid == IID_DROP_SOURCE {
        *out = this;
        source_add_ref(this);
        S_OK
    } else {
        *out = ptr::null_mut();
        -1
    }
}

unsafe extern "system" fn source_add_ref(this: *mut c_void) -> u32 {
    let source = &*(this as *const DropSource);
    source.refs.fetch_add(1, Ordering::SeqCst) + 1
}

unsafe extern "system" fn source_release(this: *mut c_void) -> u32 {
    let source = &*(this as *const DropSource);
    let left = source.refs.fetch_sub(1, Ordering::SeqCst) - 1;
    if left == 0 {
        drop(Box::from_raw(this as *mut DropSource));
    }
    left
}

unsafe extern "system" fn source_query_continue_drag(
    this: *mut c_void,
    escape: i32,
    keys: u32,
) -> i32 {
    if escape != 0 {
        return DRAGDROP_S_CANCEL;
    }

    let source = &*(this as *const DropSource);
    // 两个来源任意一个显示还按着就继续，避免某个线程读到过期键态导致拖拽一开始就中断
    let held = keys & (MK_LBUTTON | MK_RBUTTON) != 0 || button_down();
    if !held {
        // 发起时就没按着，说明是误触发，取消而不是落点
        return if source.armed.load(Ordering::SeqCst) {
            DRAGDROP_S_DROP
        } else {
            DRAGDROP_S_CANCEL
        };
    }
    source.armed.store(true, Ordering::SeqCst);
    S_OK
}

unsafe extern "system" fn source_give_feedback(_this: *mut c_void, _effect: u32) -> i32 {
    DRAGDROP_S_USEDEFAULTCURSORS
}
