use super::*;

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
            loop {
                if !SHIFT_SAMPLING.load(Ordering::Relaxed) {
                    let _ = sleep.recv_timeout(Duration::from_millis(50));
                    continue;
                }
                std::thread::sleep(Duration::from_millis(SHIFT_SAMPLE_MS));
                if !SHIFT_SAMPLING.load(Ordering::Relaxed) {
                    continue;
                }
                // 左键已松开就不再补发，避免松手后的移动被算进扫格
                if !w::key_down(0x01) {
                    continue;
                }
                let cursor = w::cursor_pos();
                if cursor.x == last.x && cursor.y == last.y {
                    continue;
                }
                last = cursor;
                let hwnd = SHIFT_HWND.load(Ordering::Relaxed);
                if hwnd == 0 {
                    continue;
                }
                let point = w::to_client(hwnd, cursor);
                // 与鼠标消息使用同样的坐标打包方式
                let packed =
                    ((point.x as u32 & 0xffff) | ((point.y as u32 & 0xffff) << 16)) as isize;
                w::post_message(hwnd, WM_SHIFT_SAMPLE, 0, packed);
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
        if let Some(wake) = SHIFT_WAKE.get() {
            let _ = wake.send(());
        }
    }
}

pub(super) fn stop_shift_sampler() {
    if SHIFT_SAMPLING.swap(false, Ordering::Relaxed) {
        // SAFETY: 与 timeBeginPeriod 成对恢复
        unsafe {
            w::timeEndPeriod(1);
        }
        if let Some(wake) = SHIFT_WAKE.get() {
            let _ = wake.send(());
        }
    }
}
