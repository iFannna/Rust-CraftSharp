use super::*;

static MF_READY: std::sync::Once = std::sync::Once::new();

pub(super) fn ensure_mf() {
    MF_READY.call_once(|| {
        // SAFETY: 媒体运行时每进程只启动一次
        unsafe {
            let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
        }
    });
}

pub(super) unsafe fn create_host(bounds: Bounds) -> Result<HWND, String> {
    let progman =
        FindWindowW(w!("Progman"), PCWSTR::null()).map_err(|_| "桌面窗口不可用".to_string())?;
    // 只在桌面层缺失时唤醒一次；反复广播会触发桌面重绘并闪出静态壁纸
    let worker = match FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()) {
        Ok(worker) => worker,
        Err(_) => {
            nudge_worker(progman.0 as isize);
            FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()).unwrap_or(progman)
        }
    };

    let mut parent = RECT::default();
    GetWindowRect(worker, &mut parent).map_err(|_| "桌面层不可用".to_string())?;

    let module = GetModuleHandleW(None).map_err(|_| "模块句柄不可用".to_string())?;
    let hwnd = CreateWindowExW(
        WS_EX_NOACTIVATE,
        w!("Static"),
        PCWSTR::null(),
        WS_CHILD | WS_CLIPSIBLINGS,
        bounds.left - parent.left,
        bounds.top - parent.top,
        bounds.width().max(1),
        bounds.height().max(1),
        Some(worker),
        None,
        Some(HINSTANCE(module.0)),
        None,
    )
    .map_err(|error| format!("壁纸窗口创建失败：{error}"))?;
    // SAFETY: 新实例排在旧实例之上，揭示时旧画面保持可见
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_TOP),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    Ok(hwnd)
}

#[link(name = "user32")]
extern "system" {
    fn SendMessageTimeoutW(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
}

fn nudge_worker(progman: isize) {
    // SAFETY: 仅向 Progman 广播系统消息，确保 WorkerW 存在
    unsafe {
        SendMessageTimeoutW(progman, 0x052C, 0, 0, 0, 3000, std::ptr::null_mut());
    }
}
