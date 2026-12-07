//! 丢弃/互动的挥臂时钟：固定 6 刻主手 WHACK，末帧停留一刻，期间再触发排队一次。

const SWING_MS: u64 = 300;
const HOLD_MS: u64 = 50;

#[derive(Clone, Copy, Default)]
pub struct Swing {
    start: Option<u64>,
    queued: bool,
}

impl Swing {
    /// 起手；动作未播完时只排队一次，不打断当前进度
    pub fn trigger(&mut self, now: u64) {
        if self
            .start
            .is_some_and(|start| now.saturating_sub(start) < SWING_MS)
        {
            self.queued = true;
        } else {
            self.start = Some(now);
            self.queued = false;
        }
    }

    /// 清理已经播完的时钟，由窗口定时器调用
    pub fn advance(&mut self, now: u64) {
        let Some(start) = self.start else {
            return;
        };
        if now.saturating_sub(start) >= self.total() {
            self.clear();
        }
    }

    /// 当前进度 0..1；`None` 表示静止
    pub fn progress(&self, now: u64) -> Option<f32> {
        let since = now.saturating_sub(self.start?);
        if since >= self.total() {
            return None;
        }
        if since >= SWING_MS {
            if !self.queued {
                return Some(1.0);
            }
            return Some(((since - SWING_MS) as f32 / SWING_MS as f32).min(1.0));
        }
        Some(since as f32 / SWING_MS as f32)
    }

    pub fn clear(&mut self) {
        self.start = None;
        self.queued = false;
    }

    fn total(&self) -> u64 {
        if self.queued {
            SWING_MS * 2 + HOLD_MS
        } else {
            SWING_MS + HOLD_MS
        }
    }
}
