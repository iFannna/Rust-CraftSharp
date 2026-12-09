use super::*;

/// 把浮层提到置顶窗口带的最前面。不带激活的显示会落在最底下，
/// 不重新排序就会被同样置顶的状态栏盖住。
pub fn raise_overlay(hwnd: Hwnd) {
    // SAFETY: 只调整层级，不改位置尺寸
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

unsafe fn register_class(
    class_name: &[u16],
    proc_: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    background: isize,
) {
    let instance = GetModuleHandleW(ptr::null());
    let cursor = LoadCursorW(0, 32512usize as *const u16);
    let class = WndClassW {
        style: 0,
        wnd_proc: Some(proc_),
        cls_extra: 0,
        wnd_extra: 0,
        instance,
        icon: 0,
        cursor,
        background,
        menu_name: ptr::null(),
        class_name: class_name.as_ptr(),
    };
    RegisterClassW(&class);
}

/// 通用分层窗口，类名区分窗口用途，样式按需组合。
pub fn create_named_window(
    class_name: &str,
    title: &str,
    proc_: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    ex_style: u32,
) -> Hwnd {
    let class: Vec<u16> = format!("{class_name}\0").encode_utf16().collect();
    let caption: Vec<u16> = format!("{title}\0").encode_utf16().collect();
    // SAFETY: 固定类名与样式，窗口创建后由调用方持有
    unsafe {
        register_class(&class, proc_, 0);
        let instance = GetModuleHandleW(ptr::null());
        CreateWindowExW(
            ex_style | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            caption.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            0,
            0,
            instance,
            ptr::null_mut(),
        )
    }
}

/// 绑定所有者：owned 窗口恒定位于所有者之上，不受提层顺序影响
pub fn set_owner(hwnd: Hwnd, owner: Hwnd) {
    if hwnd == 0 || owner == 0 {
        return;
    }
    // SAFETY: 只写本窗口的所有者句柄
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_HWNDPARENT, owner);
    }
}

/// 桌面窗口 Progman，用于判断桌面是否处于前台。
pub fn desktop_window() -> Hwnd {
    // SAFETY: 只读取 shell 主窗口句柄
    unsafe { GetShellWindow() }
}

/// 桌面层窗口样式：不置顶、点击不激活，避免被抬到应用窗口上面。
pub fn set_desktop_style(hwnd: Hwnd) {
    // SAFETY: 只调整扩展样式
    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ((ex_style & !WS_EX_TOPMOST) | WS_EX_NOACTIVATE) as i32,
        );
    }
}

/// 覆盖层样式：鼠标穿透到下层窗口，显示与移动都不抢焦点。
pub fn set_overlay_style(hwnd: Hwnd) {
    // SAFETY: 只调整扩展样式
    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let style = ex_style | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
    }
}

/// 前台锁生效时先附着前台线程再激活，外部拖放结束收回键盘焦点用。
pub fn focus_window(hwnd: Hwnd) {
    // SAFETY: 只调整输入队列与前台窗口
    unsafe {
        let foreground = GetForegroundWindow();
        let mut pid = 0;
        let foreground_thread = if foreground != 0 {
            GetWindowThreadProcessId(foreground, &mut pid)
        } else {
            0
        };
        let current = GetCurrentThreadId();
        let attached = foreground_thread != 0
            && foreground_thread != current
            && AttachThreadInput(current, foreground_thread, 1) != 0;
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        if GetForegroundWindow() != hwnd {
            SwitchToThisWindow(hwnd, 1);
        }
        if attached {
            AttachThreadInput(current, foreground_thread, 0);
        }
    }
}

/// 压到桌面之上、所有普通窗口之下。HWND_BOTTOM 正好落在 Progman 前一位。
pub fn park_desktop(hwnd: Hwnd) {
    // SAFETY: 只调整层级，不改位置尺寸
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// 把窗口所有者设为桌面 shell 窗口 Progman，窗口便随桌面一起显示：
/// 显示桌面（Win+D / 任务栏按钮）时不会被最小化或盖住，无需再切换层级，也就不会闪。
/// 所有者必须用顶层 Progman，不能用其子窗口 SHELLDLL_DefView：子窗口当所有者会让
/// Explorer 的显示桌面最小化逻辑在全屏窗口前台时卡死，挡掉全屏游戏的 Win+D。
pub fn set_desktop_owner(hwnd: Hwnd) {
    let desktop = desktop_window();
    if desktop == 0 {
        return;
    }
    // SAFETY: 只把所有者设为顶层 shell 窗口
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_HWNDPARENT, desktop);
    }
}

pub fn window_from_point(point: Point) -> Hwnd {
    // SAFETY: 只查询命中窗口
    unsafe { WindowFromPoint(point) }
}

pub fn dpi_of(hwnd: Hwnd) -> f32 {
    // SAFETY: 只查询当前窗口 DPI
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

pub fn work_area(hwnd: Hwnd) -> Rect {
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: Rect::default(),
        work: Rect::default(),
        flags: 0,
    };
    // SAFETY: 只读取当前显示器工作区
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
            return info.work;
        }
    }
    Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    }
}

/// 主显示器矩形，准星、BOSS 条、灰色蒙版都以它为准。
pub fn primary_rect() -> Rect {
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: Rect::default(),
        work: Rect::default(),
        flags: 0,
    };
    // SAFETY: 只读取主显示器矩形
    unsafe {
        let monitor = MonitorFromPoint(Point { x: 0, y: 0 }, MONITOR_DEFAULTTONEAREST);
        if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
            return info.monitor;
        }
    }
    Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    }
}

/// 窗口所在显示器的完整矩形，物品栏缩放按屏幕宽度计算。
pub fn monitor_rect(hwnd: Hwnd) -> Rect {
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: Rect::default(),
        work: Rect::default(),
        flags: 0,
    };
    // SAFETY: 只读取当前显示器矩形
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
            return info.monitor;
        }
    }
    Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    }
}

pub fn key_down(key: i32) -> bool {
    // SAFETY: 只读全局键态
    unsafe { GetAsyncKeyState(key) & 0x8000u16 as i16 != 0 }
}

pub fn cursor_pos() -> Point {
    let mut point = Point::default();
    // SAFETY: 只读取光标位置
    unsafe {
        GetCursorPos(&mut point);
    }
    point
}

pub fn to_screen(hwnd: Hwnd, mut point: Point) -> Point {
    // SAFETY: 只是坐标换算
    unsafe {
        ClientToScreen(hwnd, &mut point);
    }
    point
}

pub fn to_client(hwnd: Hwnd, mut point: Point) -> Point {
    // SAFETY: 只是坐标换算
    unsafe {
        ScreenToClient(hwnd, &mut point);
    }
    point
}

pub fn post_message(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) {
    // SAFETY: 只投递到本进程窗口，不等待处理
    unsafe {
        PostMessageW(hwnd, message, wparam, lparam);
    }
}

pub fn track_leave(hwnd: Hwnd) {
    let mut data = TrackMouseEventData {
        size: std::mem::size_of::<TrackMouseEventData>() as u32,
        flags: TME_LEAVE,
        hwnd,
        hover: 0,
    };
    // SAFETY: 结构体字段完整，仅注册离开通知
    unsafe {
        TrackMouseEvent(&mut data);
    }
}

pub fn validate(hwnd: Hwnd) {
    // SAFETY: 只是标记重绘区域
    unsafe {
        ValidateRect(hwnd, ptr::null());
    }
}

pub fn ticks() -> u64 {
    // SAFETY: 无副作用
    unsafe { GetTickCount64() }
}
