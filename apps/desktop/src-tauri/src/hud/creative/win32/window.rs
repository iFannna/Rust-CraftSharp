use super::carried::hide_carried;
use super::frame::{hotbar_modifier, modifiers, start_frames, stop_frames, tick};
use super::input::{client_point_at, handle_ime, process_input};
use super::present::{compute_layout, mask_proc, present, show_overlay};
use super::tooltip::{refresh_tooltip, tip_proc};
use super::*;

pub fn init(app: AppHandle) {
    if WINDOW.with(|cell| cell.borrow().is_some()) {
        return;
    }
    // SAFETY: 固定类名与消息处理函数，窗口创建后由本线程持有。
    let hwnd = w::create_named_window("CraftSharpCreative", "创造物品栏", wndproc, 0);
    if hwnd == 0 {
        return;
    }
    let tooltip = TooltipWindow {
        hwnd: w::create_named_window(
            "CraftSharpCreativeTip",
            "创造物品栏提示",
            tip_proc,
            w::WS_EX_TRANSPARENT,
        ),
        frame: None,
        dib: None,
        shown: false,
        size: (0, 0),
    };
    let overlay = OverlayWindow {
        hwnd: w::create_named_window(
            "CraftSharpCreativeMask",
            "创造物品栏遮罩",
            mask_proc,
            w::WS_EX_TRANSPARENT,
        ),
        pixels: Vec::new(),
        dib: None,
        size: (0, 0),
        shown: false,
    };
    let carried = CarriedWindow {
        hwnd: w::create_named_window(
            "CraftSharpCreativeCarried",
            "创造物品栏手持物",
            tip_proc,
            w::WS_EX_TRANSPARENT,
        ),
        frame: None,
        dib: None,
        size: (0, 0),
        shown: false,
        origin: None,
        key: (0, 0, 0, 0, 0),
    };
    let state = CreativeWindow {
        app,
        hwnd,
        screen: Screen::new(1),
        layout: Layout::new(4.0),
        frame: Frame::new(1, 1),
        dib: None,
        rect: (0, 0, 1, 1),
        shown: false,
        prev_foreground: 0,
        tooltip,
        overlay,
        carried,
        carried_capture: false,
        tooltip_key: 0,
        tooltip_cache: None,
        dirty: false,
        last_hover: None,
        last_drag: Vec::new(),
        last_cursor: (0.0, 0.0),
        tooltip_origin: None,
        frame_stop: Arc::new(AtomicBool::new(false)),
    };
    WINDOW.with(|cell| *cell.borrow_mut() = Some(state));
}

pub(super) fn with_window<T>(f: impl FnOnce(&mut CreativeWindow) -> T) -> Option<T> {
    WINDOW.with(|cell| {
        // 重入保护：绘制/更新分层窗口时系统可能同步派发消息，此时直接忽略该消息。
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return None;
        };
        slot.as_mut().map(f)
    })
}

pub fn toggle(app: &AppHandle) {
    init(app.clone());
    with_window(|window| {
        if window.shown {
            close_inner(window);
        } else {
            open_inner(window);
        }
    });
}

pub(super) fn open_inner(window: &mut CreativeWindow) {
    let _ = data::get();
    font::load();
    window
        .screen
        .set_language(super::super::language_index(&window.app));
    window.screen.on_open();
    window.screen.open = true;
    compute_layout(window);
    window.prev_foreground = unsafe { w::GetForegroundWindow() };
    show_overlay(window);
    present(window, Damage::full());
    window.dirty = false;
    window.tooltip_origin = None;
    window.tooltip_cache = None;
    // SAFETY: 只显示窗口并抢焦点，用于接收键盘输入。
    unsafe {
        w::ShowWindow(window.hwnd, w::SW_SHOWNOACTIVATE);
        w::SetForegroundWindow(window.hwnd);
    }
    w::focus_window(window.hwnd);
    window.shown = true;
    start_frames(window);

    refresh_tooltip(window);
}

pub(super) fn close_inner(window: &mut CreativeWindow) {
    if !window.shown {
        return;
    }
    window.shown = false;
    window.screen.open = false;
    stop_frames(window);
    // SAFETY: 只隐藏自己创建的窗口。
    unsafe {
        w::ShowWindow(window.hwnd, w::SW_HIDE);
        w::ShowWindow(window.tooltip.hwnd, w::SW_HIDE);
        w::ShowWindow(window.overlay.hwnd, w::SW_HIDE);
    }
    window.tooltip.shown = false;
    window.tooltip_origin = None;
    window.tooltip_cache = None;
    hide_carried(window);
    if window.carried_capture {
        window.carried_capture = false;
        // SAFETY: 只释放本窗口的鼠标捕获。
        unsafe {
            w::ReleaseCapture();
        }
    }
    window.overlay.shown = false;
    window.dirty = false;
    if window.prev_foreground != 0 && window.prev_foreground != window.hwnd {
        // SAFETY: 只把前台还给打开前的窗口。
        unsafe {
            w::SetForegroundWindow(window.prev_foreground);
        }
    }
}

pub(super) unsafe extern "system" fn wndproc(
    hwnd: w::Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        w::WM_MOUSEACTIVATE => return w::MA_ACTIVATE,
        w::WM_ERASEBKGND => return 1,
        w::WM_PAINT => {
            w::validate(hwnd);
            return 0;
        }
        w::WM_NCHITTEST => {
            let alpha = with_window(|window| {
                let mut point = w::Point {
                    x: (lparam & 0xffff) as u16 as i16 as i32,
                    y: ((lparam >> 16) & 0xffff) as u16 as i16 as i32,
                };
                // SAFETY: 只做坐标换算。
                unsafe {
                    w::ScreenToClient(hwnd, &mut point);
                }
                let (x, y) = (point.x, point.y);
                if x < 0
                    || y < 0
                    || x >= window.frame.width as i32
                    || y >= window.frame.height as i32
                {
                    return 0u32;
                }
                window.frame.pixels[(y as u32 * window.frame.width + x as u32) as usize] >> 24
            });
            return if alpha.unwrap_or(0) == 0 {
                w::HTTRANSPARENT
            } else {
                w::HTCLIENT
            };
        }
        WM_FRAME => {
            FRAME_PENDING.store(false, Ordering::Release);
            with_window(|window| {
                if window.shown {
                    tick(window);
                }
            });
            return 0;
        }
        w::WM_MOUSEMOVE => {
            let point = client_point_at(hwnd, lparam);

            with_window(|window| {
                w::track_leave(hwnd);
                process_input(
                    window,
                    Input::Move {
                        x: point.0,
                        y: point.1,
                    },
                );
            });
            return 0;
        }
        w::WM_MOUSELEAVE => {
            with_window(|window| process_input(window, Input::Leave));
            return 0;
        }
        w::WM_LBUTTONDOWN | WM_RBUTTONDOWN | w::WM_MBUTTONDOWN => {
            let (x, y) = client_point_at(hwnd, lparam);

            let button = match message {
                w::WM_LBUTTONDOWN => 0,
                WM_RBUTTONDOWN => 1,
                _ => 2,
            };
            let (async_shift, async_ctrl, _) = modifiers();
            let shift = async_shift || wparam & 0x0004 != 0;
            let ctrl = async_ctrl || wparam & 0x0008 != 0;
            // SAFETY: 捕获鼠标以便在窗口外也能收到松开。
            unsafe {
                w::SetCapture(hwnd);
            }
            with_window(|window| {
                process_input(
                    window,
                    Input::Down {
                        x,
                        y,
                        button,
                        shift,
                        ctrl,
                    },
                )
            });
            return 0;
        }
        w::WM_LBUTTONUP | w::WM_RBUTTONUP | WM_MBUTTONUP => {
            let (x, y) = client_point_at(hwnd, lparam);
            let button = match message {
                w::WM_LBUTTONUP => 0,
                w::WM_RBUTTONUP => 1,
                _ => 2,
            };
            let (async_shift, _, _) = modifiers();
            let shift = async_shift || wparam & 0x0004 != 0;
            // 先结算松开事件再释放捕获：ReleaseCapture 会同步触发 WM_CAPTURECHANGED，
            // 其中的 reset_press 会清掉 skip_release/拖拽状态，顺序反了会把一次点击结算两次。
            with_window(|window| {
                process_input(
                    window,
                    Input::Up {
                        x,
                        y,
                        button,
                        shift,
                    },
                )
            });
            // 手持物品期间保持捕获，这样窗口外的点击/松开也能收到（用于丢弃）。
            let keep_capture = with_window(|window| window.carried_capture).unwrap_or(false);
            if !keep_capture {
                // SAFETY: 释放本次按下捕获的鼠标。
                unsafe {
                    w::ReleaseCapture();
                }
            }
            return 0;
        }
        w::WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xffff) as u16 as i16 as f32 / 120.0;
            with_window(|window| process_input(window, Input::Wheel { delta }));
            return 0;
        }
        w::WM_KEYDOWN => {
            let vk = wparam as u32;
            let (shift, ctrl, alt) = modifiers();
            if vk == VK_H as u32 && unsafe { w::GetAsyncKeyState(VK_F3) as u16 & 0x8000 != 0 } {
                with_window(|window| {
                    window.screen.toggle_advanced();
                    present(window, Damage::full());
                    refresh_tooltip(window);
                });
                return 0;
            }
            with_window(|window| {
                process_input(
                    window,
                    Input::KeyDown {
                        vk,
                        shift,
                        ctrl,
                        alt,
                        hotbar: hotbar_modifier(),
                    },
                )
            });
            return 0;
        }
        w::WM_SYSKEYDOWN => return w::DefWindowProcW(hwnd, message, wparam, lparam),
        w::WM_KEYUP | w::WM_SYSKEYUP => {
            with_window(|window| process_input(window, Input::KeyUp));
            return 0;
        }
        WM_CHAR => {
            let ch = wparam as u32;
            if ch >= 0x20 && ch != 0x7f {
                if let Some(ch) = char::from_u32(ch) {
                    with_window(|window| process_input(window, Input::Text(ch.to_string())));
                }
            }
            return 0;
        }
        WM_IME_STARTCOMPOSITION => return 0,
        WM_IME_ENDCOMPOSITION => {
            with_window(|window| process_input(window, Input::Preedit(None)));
            return 0;
        }
        WM_IME_COMPOSITION => {
            handle_ime(hwnd, lparam);
            return 0;
        }
        w::WM_CAPTURECHANGED => {
            with_window(|window| {
                // 捕获被外部抢走时清掉标记，下次事件会重新 SetCapture。
                window.carried_capture = false;
                process_input(window, Input::CaptureLost);
            });
            return 0;
        }
        WM_SETFOCUS => return 0,
        WM_KILLFOCUS => {
            with_window(|window| process_input(window, Input::Focus(false)));
            return 0;
        }
        WM_CLOSE => {
            with_window(close_inner);
            return 0;
        }
        w::WM_DPICHANGED => {
            with_window(|window| {
                compute_layout(window);
                if window.shown {
                    present(window, Damage::full());
                }
            });
            return 0;
        }
        _ => {}
    }
    w::DefWindowProcW(hwnd, message, wparam, lparam)
}
