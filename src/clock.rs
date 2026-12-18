//! 时钟抽象：生产用系统时钟，测试用可手动推进的假时钟。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub trait Clock: Send + Sync {
    /// 单调时钟（秒），用于累计有效时长。
    fn monotonic(&self) -> f64;
    /// 墙钟（Unix 秒），用于记录时间与确认截止。
    fn wall(&self) -> f64;
}

/// 系统时钟。
pub struct SystemClock {
    base: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self { base: Instant::now() }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn monotonic(&self) -> f64 {
        self.base.elapsed().as_secs_f64()
    }
    fn wall(&self) -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    }
}

/// 测试时钟：手动 advance，单调钟与墙钟同步推进。
pub struct FakeClock {
    mono: AtomicU64,
    wall: AtomicU64,
}

impl FakeClock {
    pub fn new(mono: f64, wall: f64) -> Self {
        Self {
            mono: AtomicU64::new(mono.to_bits()),
            wall: AtomicU64::new(wall.to_bits()),
        }
    }
    pub fn advance(&self, secs: f64) {
        let m = f64::from_bits(self.mono.load(Ordering::Relaxed)) + secs;
        let w = f64::from_bits(self.wall.load(Ordering::Relaxed)) + secs;
        self.mono.store(m.to_bits(), Ordering::Relaxed);
        self.wall.store(w.to_bits(), Ordering::Relaxed);
    }
}

impl Clock for FakeClock {
    fn monotonic(&self) -> f64 {
        f64::from_bits(self.mono.load(Ordering::Relaxed))
    }
    fn wall(&self) -> f64 {
        f64::from_bits(self.wall.load(Ordering::Relaxed))
    }
}