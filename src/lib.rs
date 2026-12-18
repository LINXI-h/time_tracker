//! timetracker —— 多项目计时统计工具的核心库（不含任何界面）。
//!
//! 核心原则：**只有经使用者确认的时间才计入统计**。
//!
//! 前端（WinUI / 其他）通过 [`TimeTracker`] 的公开方法操作，
//! 通过构造时传入的事件回调接收通知，自行实现响铃、置顶弹窗、托盘角标等。
//!
//! 模块划分：
//! - [`models`]：数据模型与枚举
//! - [`clock`]：时钟抽象（系统时钟 / 测试假时钟）
//! - [`events`]：核心向外发送的事件
//! - [`storage`]：SQLite 持久化
//! - [`engine`]：计时状态机（周期确认、倒计时、暂停、休眠、崩溃恢复）
//! - [`stats`]：统计聚合
//! - [`service`]：对外门面 [`TimeTracker`]

pub mod clock;
pub mod engine;
pub mod events;
pub mod models;
pub mod service;
pub mod stats;
pub mod storage;

pub use clock::{Clock, FakeClock, SystemClock};
pub use events::{Event, EventKind};
pub use models::{Mode, Project, RecordStatus, SessionState, Settings, TimeRecord};
pub use service::{SessionStatus, TimeTracker};
pub use stats::{Overview, ProjectStats};
pub use storage::Storage;

/// 统一错误类型：面向使用者的中文错误信息。
pub type Result<T> = std::result::Result<T, String>;