//! 与原版 LegacyRandomSource 等价的线性同余随机

const MULTIPLIER: u64 = 0x5DEECE66D;
const MASK: u64 = (1 << 48) - 1;

pub struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    /// 48 位种子，传入值先与乘数异或再截断
    pub fn new(seed: i64) -> Self {
        JavaRandom {
            seed: (seed as u64 ^ MULTIPLIER) & MASK,
        }
    }

    /// 取高 bits 位，最多 32 位
    pub fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        (self.seed >> (48 - bits)) as i32
    }

    /// 无偏拒绝法取 [0, bound)，bound 必须为正
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        debug_assert!(bound > 0, "next_int_bound 需要正上界");
        if bound <= 0 {
            return 0;
        }
        if bound & -bound == bound {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        let mut bits;
        let mut value;
        loop {
            bits = self.next(31);
            value = bits % bound;
            // 拒绝偏差区间，保证均匀
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                break;
            }
        }
        value
    }

    /// 原版 nextFloat：取 24 位再乘 2^-24
    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 * 5.960_464_5e-8
    }
}
