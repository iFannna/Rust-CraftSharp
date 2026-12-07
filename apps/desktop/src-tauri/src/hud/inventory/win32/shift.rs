use super::*;

/// 正在按住采样的丢弃键虚拟码；0 表示未在采样
static DROP_VK: AtomicU32 = AtomicU32::new(0);

fn wake() {
    if let Some(wake) = SHIFT_WAKE.get() {
        let _ = wake.send(());
    }
}

pub(super) fn install_shift_sampler(hwnd: w::Hwnd) {
    static ONCE: Once = Once::new();
    SHIFT_HWND.store(hwnd, Ordering::Relaxed);
    ONCE.call_once(|| {
        let (wake, sleep) = mpsc::channel::<()>();
        let _ = SHIFT_WAKE.set(wake);
        std::thread::spawn(move || {
            let mut last = w::Point {
                x: i32::MIN,
                y: i32::MIN,
            };
            let mut last_drop = last;
            loop {
                if !SHIFT_SAMPLING.load(Ordering::Relaxed) && DROP_VK.load(Ordering::Relaxed) == 0 {
                    let _ = sleep.recv_timeout(Duration::from_millis(50));
                    continue;
                }
                std::thread::sleep(Duration::from_millis(SHIFT_SAMPLE_MS));
                let hwnd = SHIFT_HWND.load(Ordering::Relaxed);
                if SHIFT_SAMPLING.load(Ordering::Relaxed) && hwnd != 0 && w::key_down(0x01) {
                    let cursor = w::cursor_pos();
                    if cursor.x != last.x || cursor.y != last.y {
                        last = cursor;
                        let point = w::to_client(hwnd, cursor);
                        // 与鼠标消息使用同样的坐标打包方式
                        let packed =
                            ((point.x as u32 & 0xffff) | ((point.y as u32 & 0xffff) << 16)) as isize;
                        w::post_message(hwnd, WM_SHIFT_SAMPLE, 0, packed);
                    }
                }
                let vk = DROP_VK.load(Ordering::Relaxed);
                if vk != 0 {
                    if hwnd == 0 || !w::key_down(vk as i32) {
                        // 按键已松开：采样立即停，残留的键盘重复由按键状态校验丢掉
                        DROP_VK.store(0, Ordering::Relaxed);
                    } else {
                        let cursor = w::cursor_pos();
                        if cursor.x != last_drop.x || cursor.y != last_drop.y {
                            last_drop = cursor;
                            let point = w::to_client(hwnd, cursor);
                            let packed = ((point.x as u32 & 0xffff)
                                | ((point.y as u32 & 0xffff) << 16))
                                as isize;
                            w::post_message(hwnd, WM_DROP_SAMPLE, 0, packed);
                        }
                    }
                }
            }
        });
    });
}

pub(super) fn start_shift_sampler() {
    if !SHIFT_SAMPLING.swap(true, Ordering::Relaxed) {
        // SAFETY: 只提升本进程的定时器精度，扫格结束会恢复
        unsafe {
            w::timeBeginPeriod(1);
        }
        wake();
    }
}

pub(super) fn stop_shift_sampler() {
    if SHIFT_SAMPLING.swap(false, Ordering::Relaxed) {
        // SAFETY: 与 timeBeginPeriod 成对恢复
        unsafe {
            w::timeEndPeriod(1);
        }
        wake();
    }
}

/// 丢弃键按住期间按光标位置采样，松开立即停止
pub(super) fn start_drop_sampler(vk: u32) {
    if vk == 0 {
        return;
    }
    if DROP_VK.swap(vk, Ordering::Relaxed) == 0 {
        // SAFETY: 只提升本进程的定时器精度，松开后恢复
        unsafe {
            w::timeBeginPeriod(1);
        }
        wake();
    }
}

pub(super) fn stop_drop_sampler() {
    if DROP_VK.swap(0, Ordering::Relaxed) != 0 {
        // SAFETY: 与 timeBeginPeriod 成对恢复
        unsafe {
            w::timeEndPeriod(1);
        }
        wake();
    }
}
