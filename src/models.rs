//! 数据模型与枚举。

/// 计时模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 正计时：每满一个间隔请求确认。
    CountUp,
    /// 倒计时：归零响铃并自动计入。
    CountDown,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::CountUp => "count_up",
            Mode::CountDown => "count_down",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "count_up" => Some(Mode::CountUp),
            "count_down" => Some(Mode::CountDown),
            _ => None,
        }
    }
}

/// 记录状态：只有 Confirmed 计入统计。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordStatus {
    Confirmed,
    Unconfirmed,
}

impl RecordStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RecordStatus::Confirmed => "confirmed",
            RecordStatus::Unconfirmed => "unconfirmed",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "confirmed" => Some(RecordStatus::Confirmed),
            "unconfirmed" => Some(RecordStatus::Unconfirmed),
            _ => None,
        }
    }
}

/// 会话状态机状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    /// 空闲，无计时。
    Idle,
    /// 正在计时。
    Running,
    /// 手动暂停（不累计，周期同步暂停）。
    Paused,
    /// 正计时到点，等待"是否继续"确认。
    AwaitingInterval,
    /// 倒计时中途停止，等待"是否计入"确认。
    AwaitingStop,
    /// 休眠唤醒，等待"是否计入并继续"确认。
    AwaitingResume,
    /// 系统已休眠，等待唤醒。
    Suspended,
}

impl SessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            SessionState::Idle => "idle",
            SessionState::Running => "running",
            SessionState::Paused => "paused",
            SessionState::AwaitingInterval => "awaiting_interval",
            SessionState::AwaitingStop => "awaiting_stop",
            SessionState::AwaitingResume => "awaiting_resume",
            SessionState::Suspended => "suspended",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "idle" => Some(SessionState::Idle),
            "running" => Some(SessionState::Running),
            "paused" => Some(SessionState::Paused),
            "awaiting_interval" => Some(SessionState::AwaitingInterval),
            "awaiting_stop" => Some(SessionState::AwaitingStop),
            "awaiting_resume" => Some(SessionState::AwaitingResume),
            "suspended" => Some(SessionState::Suspended),
            _ => None,
        }
    }
}

/// 项目。
#[derive(Debug, Clone)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub note: String,
    pub color: String,
    pub created_at: f64,
    pub deleted: bool,
}

/// 一条计时记录（一个确认周期 / 一段被结算的时间）。
#[derive(Debug, Clone)]
pub struct TimeRecord {
    pub id: i64,
    pub project_id: i64,
    pub mode: Mode,
    /// 段开始（墙钟 Unix 秒）。
    pub start_time: f64,
    /// 段结束（墙钟 Unix 秒）。
    pub end_time: f64,
    /// 有效秒数（不含暂停 / 休眠）。
    pub duration: f64,
    pub status: RecordStatus,
    /// 来源：interval / manual_stop / countdown_finish / stop_confirm / sleep / recovery。
    pub source: String,
    pub created_at: f64,
    pub confirmed_at: Option<f64>,
}

/// 设置。声音 / 托盘 / 自启等由前端消费，核心只负责保存。
#[derive(Debug, Clone)]
pub struct Settings {
    /// 正计时确认间隔（秒），默认 2400（40 分钟）。
    pub confirm_interval: f64,
    /// 弹窗确认超时（秒），默认 60（1 分钟），超时直接停止并标未确认。
    pub confirm_timeout: f64,
    /// 休眠判定阈值（秒）：tick 间隔超过该值视为系统曾休眠。
    pub suspend_gap: f64,
    pub sound_enabled: bool,
    pub sound_file: String,
    pub volume: u32,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            confirm_interval: 2400.0,
            confirm_timeout: 60.0,
            suspend_gap: 5.0,
            sound_enabled: true,
            sound_file: String::new(),
            volume: 80,
            auto_start: false,
            minimize_to_tray: true,
        }
    }
}

/// 活动会话快照，持久化用于崩溃 / 关闭恢复。
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub project_id: i64,
    pub mode: Mode,
    pub state: SessionState,
    pub session_start: f64,
    pub segment_start: f64,
    pub seg_elapsed: f64,
    pub total_elapsed: f64,
    pub countdown_duration: f64,
    pub interval: f64,
    pub last_wall: f64,
}