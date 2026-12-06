use super::target::DROP_TARGET_VTBL;
use super::*;

/// 把窗口及其子窗口交给自定义拖放目标，先撤掉已有的（wry 注册的）。
/// WebView2 的拖放落点挂在子窗口上，只注册顶层窗口收不到任何事件。
pub fn install(app: &AppHandle, label: &str, hwnd: isize) {
    if hwnd == 0 {
        return;
    }

    // SAFETY: 顶层窗口在本线程创建，OLE 也在这里初始化
    unsafe {
        OleInitialize(ptr::null_mut());
    }

    let context = InstallContext {
        app: app.clone(),
        label: label.to_string(),
        window: hwnd,
        zones: zone_slot(label),
    };

    register(&context, hwnd);
    // SAFETY: 回调只读取栈上的 context，枚举期间一直有效
    unsafe {
        EnumChildWindows(
            hwnd,
            Some(register_child),
            &context as *const InstallContext as isize,
        );
    }
}

struct InstallContext {
    app: AppHandle,
    label: String,
    window: isize,
    zones: Arc<Mutex<Vec<Zone>>>,
}

unsafe extern "system" fn register_child(child: isize, context: isize) -> i32 {
    // SAFETY: 由 install 传入，枚举期间有效
    let context = &*(context as *const InstallContext);
    register(context, child);
    1
}

fn register(context: &InstallContext, hwnd: isize) {
    let mut helper = ptr::null_mut();

    // SAFETY: 撤掉已有目标后接管该窗口的拖放
    unsafe {
        RevokeDragDrop(hwnd);
        CoCreateInstance(
            &CLSID_DRAG_DROP_HELPER,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_DROP_TARGET_HELPER,
            &mut helper,
        );
    }

    let target = Box::into_raw(Box::new(DropTarget {
        vtbl: &DROP_TARGET_VTBL,
        refs: AtomicU32::new(1),
        app: context.app.clone(),
        label: context.label.clone(),
        window: context.window,
        zones: context.zones.clone(),
        entered: AtomicBool::new(false),
        hover: Mutex::new(None),
        helper: Mutex::new(if helper.is_null() {
            None
        } else {
            Some(helper as isize)
        }),
    })) as *mut c_void;

    // SAFETY: 目标对象随窗口存活，注册失败时归还自己持有的引用
    let registered = unsafe { RegisterDragDrop(hwnd, target) } >= 0;
    if !registered {
        unsafe {
            ((*(target as *const DropTarget))
                .vtbl
                .as_ref()
                .unwrap()
                .release)(target)
        };
    }
}

/// 把所有应用窗口接上拖放目标，落点为空即只显示缩略图。
pub fn install_all(app: &AppHandle) {
    #[cfg(windows)]
    {
        use tauri::Manager;

        for (label, window) in app.webview_windows() {
            if matches!(label.as_str(), "hud" | "tooltip" | "overlay") {
                continue;
            }
            if let Ok(hwnd) = window.hwnd() {
                install(app, &label, hwnd.0 as isize);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = app;
}
