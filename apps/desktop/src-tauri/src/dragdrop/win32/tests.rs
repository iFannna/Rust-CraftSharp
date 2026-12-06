use super::source::{prepare, release};
use super::target::read_paths;
use super::*;

/// OLE 是单线程模型，测试串行执行，避免并行初始化互相干扰
fn ole_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// 组装拖放源的全部 COM 组件，并确认数据对象能读回文件路径。
#[test]
fn prepare_drag_session_round_trip() {
    let _guard = ole_lock();
    let path = std::env::temp_dir().join("craftsharp-drag-test.txt");
    std::fs::write(&path, b"test").unwrap();
    let path = path.to_string_lossy().to_string();

    unsafe {
        assert!(OleInitialize(ptr::null_mut()) >= 0);

        let session = prepare(&path, 32, true).expect("拖放数据准备失败");
        // 拖拽图像和缩略图助手缺一不可，否则拖出时没有跟随图标
        assert!(session.bitmap.is_some(), "拖拽图像生成失败");
        assert!(session.helper.is_some(), "拖拽图像助手创建失败");
        let vtbl = *(session.data as *const *const DataObjectVtbl);
        let format = FormatEtc {
            cf_format: CF_HDROP,
            ptd: ptr::null_mut(),
            dw_aspect: DVASPECT_CONTENT,
            lindex: -1,
            tymed: TYMED_HGLOBAL,
        };
        assert_eq!(((*vtbl).query_get_data)(session.data, &format), S_OK);
        let paths = read_paths(session.data).expect("数据对象读取失败");
        assert_eq!(paths.first().map(String::as_str), Some(path.as_str()));

        release(session);
        OleUninitialize();
    }
}

/// 落回原格子只认同一个窗口里的同一个 zone，其他窗口同 id 不算。
#[test]
fn detects_drop_back_to_source() {
    *drag_source()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) =
        Some(("hud".to_string(), "hotbar_3".to_string()));
    assert!(is_drag_source("hud", "hotbar_3"));
    assert!(!is_drag_source("hud", "hotbar_4"));
    assert!(!is_drag_source("inventory", "hotbar_3"));
    *drag_source()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
    assert!(!is_drag_source("hud", "hotbar_3"));
}

/// 缩略图助手按 shobjidl.h 的顺序调用：DragEnter 建图，DragOver 跟随，DragLeave 收尾。
#[test]
fn drop_target_helper_shows_drag_image() {
    let _guard = ole_lock();
    let path = std::env::temp_dir().join("craftsharp-thumb-test.txt");
    std::fs::write(&path, b"test").unwrap();

    unsafe {
        assert!(OleInitialize(ptr::null_mut()) >= 0);

        let session = prepare(&path.to_string_lossy(), 32, true).expect("拖放数据准备失败");
        let mut helper: *mut c_void = ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_DRAG_DROP_HELPER,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_DROP_TARGET_HELPER,
            &mut helper,
        );
        assert!(hr >= 0 && !helper.is_null());

        let vtbl = *(helper as *const *const DropTargetHelperVtbl);
        let mut point = PointL { x: 100, y: 100 };
        assert!(
            ((*vtbl).drag_enter)(helper, 0, session.data, &point, DROPEFFECT_COPY) >= 0,
            "DragEnter 失败"
        );
        point = PointL { x: 120, y: 120 };
        assert!(
            ((*vtbl).drag_over)(helper, &point, DROPEFFECT_COPY) >= 0,
            "DragOver 失败"
        );
        point = PointL { x: 130, y: 130 };
        assert!(
            ((*vtbl).drag_over)(helper, &point, DROPEFFECT_COPY) >= 0,
            "DragOver 第二次失败"
        );
        assert!(((*vtbl).drag_leave)(helper) >= 0, "DragLeave 失败");
        ((*vtbl).release)(helper);

        release(session);
        OleUninitialize();
    }
}
