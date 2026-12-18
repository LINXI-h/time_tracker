//! 核心向外发送的事件。
//!
//! 前端订阅事件回调后自行实现：
//! - `ConfirmationRequired` / `StopConfirmationRequired` / `ResumeConfirmationRequired`
//!   → 循环响铃 + 置顶弹窗（继续 / 停止），`deadline` 为确认截止墙钟时间。
//! - `CountdownFinished` → 响铃通知。
//! - `Tick` → 刷新时钟盘显示。
//! - `RecordChanged` / `Recovered` → 刷新未确认列表与托盘角标（`pending_count`）。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// 计时开始。
    SessionStarted,
    /// 周期 tick，携带当前段 / 总有效时长与倒计时剩余。
    Tick,
    /// 已暂停（reason 可能为 system_suspend）。
    Paused,
    /// 已恢复 / 确认后继续。
    Resumed,
    /// 正计时满一个间隔，需要确认是否继续（1 分钟内未确认即停止）。
    ConfirmationRequired,
    /// 倒计时中途停止，需要确认已计时间是否计入。
    StopConfirmationRequired,
    /// 休眠唤醒，需要确认休眠前的时间是否计入并继续。
    ResumeConfirmationRequired,
    /// 倒计时归零，已自动计入。
    CountdownFinished,
    /// 会话停止（reason：manual_stop / timeout / declined / stopped 等）。
    SessionStopped,
    /// 记录变化（新增 / 补确认 / 丢弃），携带未确认总数。
    RecordChanged,
    /// 启动时发现上次残留会话，已转为未确认记录。
    Recovered,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub kind: EventKind,
    pub project_id: Option<i64>,
    /// 当前段有效秒数。
    pub seg_elapsed: f64,
    /// 本次会话累计有效秒数。
    pub total_elapsed: f64,
    /// 倒计时剩余秒数（正计时为 0）。
    pub remaining: f64,
    /// 确认截止墙钟时间（仅各类确认事件有效）。
    pub deadline: f64,
    pub record_id: Option<i64>,
    pub reason: String,
    /// 当前未确认记录总数（用于托盘角标 / 积压提醒）。
    pub pending_count: usize,
}

impl Event {
    pub fn new(kind: EventKind) -> Self {
        Self {
            kind,
            project_id: None,
            seg_elapsed: 0.0,
            total_elapsed: 0.0,
            remaining: 0.0,
            deadline: 0.0,
            record_id: None,
            reason: String::new(),
            pending_count: 0,
        }
    }
}