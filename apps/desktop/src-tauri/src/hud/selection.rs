//! HUD 快捷栏的选中格：0-8 为快捷栏，-1 表示没有选中。
//! 3D 预览用它决定手上物品，因此放在窗口状态之外共享。

use std::sync::atomic::{AtomicI32, Ordering};

static SELECTED: AtomicI32 = AtomicI32::new(-1);

pub fn set(index: i32) {
    let value = if (0..9).contains(&index) { index } else { -1 };
    SELECTED.store(value, Ordering::Relaxed);
}

pub fn get() -> i32 {
    SELECTED.load(Ordering::Relaxed)
}
