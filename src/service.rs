//! 对外门面：前端只与 [`TimeTracker`] 交互。
//!
//! 线程模型：内部 Mutex 保证线程安全；`start_loop` 启动后台线程每 0.5 秒 tick。
//! 事件回调可能在后台线程触发，前端需自行 marshal 到 UI 线程。

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::clock::{Clock, SystemClock};
use crate::engine::Engine;
use crate::events::{Event, EventKind};
use crate::models::{Mode, Project, RecordStatus, SessionState, Settings, TimeRecord};
use crate::stats::{self, Overview, ProjectStats};
use crate::storage::Storage;
use crate::Result;

/// 当前会话状态快照（供界面刷新）。
#[derive(Debug, Clone)]
pub struct SessionStatus {
    pub state: SessionState,
    pub project_id: Option<i64>,
    pub mode: Mode,
    pub seg_elapsed: f64,
    pub total_elapsed: f64,
    pub remaining: f64,
    pub deadline: f64,
}

pub struct TimeTracker {
    storage: Storage,
    engine: Mutex<Engine>,
    clock: Arc<dyn Clock>,
    emit: Arc<dyn Fn(Event) + Send + Sync>,
    stop_flag: Arc<AtomicBool>,
    loop_handle: Mutex<Option<JoinHandle<()>>>,
}

impl TimeTracker {
    /// 创建核心实例；自动执行崩溃恢复。
    /// `emit` 为事件回调，前端在其中实现响铃 / 弹窗 / 托盘等。
    pub fn new(
        db_path: &Path,
        clock: Arc<dyn Clock>,
        emit: Box<dyn Fn(Event) + Send + Sync>,
    ) -> Result<Self> {
        let storage = Storage::open(db_path)?;
        let settings = storage.load_settings()?;
        let mut engine = Engine::new();
        engine.confirm_timeout = settings.confirm_timeout;
        engine.suspend_gap = settings.suspend_gap;
        let emit: Arc<dyn Fn(Event) + Send + Sync> = Arc::from(emit);
        {
            let mut cb = |ev: Event| emit(ev);
            engine.recover(&storage, &mut cb, clock.wall())?;
        }
        Ok(Self {
            storage,
            engine: Mutex::new(engine),
            clock,
            emit,
            stop_flag: Arc::new(AtomicBool::new(false)),
            loop_handle: Mutex::new(None),
        })
    }

    /// 便捷构造：系统时钟 + 空回调（无界面运行 / 冒烟测试）。
    pub fn with_defaults(db_path: &Path) -> Result<Self> {
        Self::new(db_path, Arc::new(SystemClock::new()), Box::new(|_| {}))
    }

    /// 暴露存储层，供前端做自定义查询 / 导出。
    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    fn with_engine<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut Engine, &Storage, &dyn Clock, &mut dyn FnMut(Event)) -> Result<()>,
    {
        let mut eng = self.engine.lock().map_err(|e| e.to_string())?;
        let emit = self.emit.clone();
        let mut cb = move |ev: Event| emit(ev);
        f(&mut eng, &self.storage, self.clock.as_ref(), &mut cb)
    }

    // ---------- 项目管理 ----------

    pub fn add_project(&self, name: &str, note: &str, color: &str) -> Result<Project> {
        self.storage.add_project(name, note, color, self.clock.wall())
    }

    pub fn rename_project(&self, id: i64, new_name: &str) -> Result<()> {
        self.storage.rename_project(id, new_name)
    }

    /// keep_records=true 仅归档保留历史记录（不再计入任何统计）；false 连同记录一起彻底删除。
    pub fn delete_project(&self, id: i64, keep_records: bool) -> Result<()> {
        {
            let eng = self.engine.lock().map_err(|e| e.to_string())?;
            if eng.project_id == Some(id) && eng.state != SessionState::Idle {
                return Err("该项目正在计时，请先停止".into());
            }
        }
        self.storage.delete_project(id, keep_records)
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        self.storage.list_projects(false)
    }

    pub fn get_project(&self, id: i64) -> Result<Option<Project>> {
        self.storage.get_project(id)
    }

    // ---------- 计时控制 ----------

    /// 正计时。interval_override 为本次临时间隔（秒），None 用设置默认值。
    pub fn start_countup(&self, project_id: i64, interval_override: Option<f64>) -> Result<()> {
        let interval = match interval_override {
            Some(v) => v,
            None => self.storage.load_settings()?.confirm_interval,
        };
        self.with_engine(|e, st, c, emit| e.start_countup(st, c, emit, project_id, interval))
    }

    /// 倒计时，duration 为秒。
    pub fn start_countdown(&self, project_id: i64, duration: f64) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.start_countdown(st, c, emit, project_id, duration))
    }

    pub fn pause(&self) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.pause(st, c, emit))
    }

    pub fn resume(&self) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.resume(st, c, emit))
    }

    pub fn stop(&self) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.stop(st, c, emit))
    }

    /// 回答确认弹窗：true 计入统计（正计时 / 休眠场景继续计时），false 标未确认。
    pub fn confirm(&self, accept: bool) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.confirm(st, c, emit, accept))
    }

    /// 系统休眠 / 唤醒通知（前端监听电源事件后调用；不调用也能由 tick 自动检测）。
    pub fn notify_suspend(&self) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.notify_suspend(st, c, emit))
    }

    pub fn notify_resume(&self) -> Result<()> {
        self.with_engine(|e, st, c, emit| e.notify_resume(st, c, emit))
    }

    /// 驱动一次状态机（生产由后台线程调用；测试手动调用）。
    pub fn tick(&self) {
        let _ = self.with_engine(|e, st, c, emit| e.tick(st, c, emit));
    }

    pub fn status(&self) -> Result<SessionStatus> {
        let eng = self.engine.lock().map_err(|e| e.to_string())?;
        Ok(SessionStatus {
            state: eng.state,
            project_id: eng.project_id,
            mode: eng.mode,
            seg_elapsed: eng.seg_elapsed,
            total_elapsed: eng.total_elapsed,
            remaining: eng.remaining(),
            deadline: eng.deadline,
        })
    }

    // ---------- 记录与补确认 ----------

    pub fn list_records(
        &self,
        project_id: Option<i64>,
        status: Option<RecordStatus>,
    ) -> Result<Vec<TimeRecord>> {
        self.storage.list_records(project_id, status)
    }

    /// 待确认记录。不指定项目时，排除已删除项目归档的遗留记录（它们已不参与任何统计与提醒）。
    pub fn list_unconfirmed(&self, project_id: Option<i64>) -> Result<Vec<TimeRecord>> {
        let mut list = self
            .storage
            .list_records(project_id, Some(RecordStatus::Unconfirmed))?;
        if project_id.is_none() {
            let deleted: Vec<i64> = self
                .storage
                .list_projects(true)?
                .into_iter()
                .filter(|p| p.deleted)
                .map(|p| p.id)
                .collect();
            if !deleted.is_empty() {
                list.retain(|r| !deleted.contains(&r.project_id));
            }
        }
        Ok(list)
    }

    /// 未确认记录总数（托盘角标 / 积压提醒）。
    pub fn pending_count(&self) -> Result<usize> {
        Ok(self.list_unconfirmed(None)?.len())
    }

    /// 事后补确认：并入统计。
    pub fn confirm_record(&self, record_id: i64) -> Result<()> {
        self.storage.confirm_record(record_id, self.clock.wall())?;
        let mut ev = Event::new(EventKind::RecordChanged);
        ev.record_id = Some(record_id);
        ev.pending_count = self.pending_count()?;
        (self.emit)(ev);
        Ok(())
    }

    /// 丢弃未确认记录。
    pub fn discard_record(&self, record_id: i64) -> Result<()> {
        self.storage.delete_record(record_id)?;
        let mut ev = Event::new(EventKind::RecordChanged);
        ev.record_id = Some(record_id);
        ev.pending_count = self.pending_count()?;
        (self.emit)(ev);
        Ok(())
    }

    // ---------- 统计 ----------

    pub fn project_stats(&self, project_id: i64) -> Result<ProjectStats> {
        stats::project_stats(&self.storage, project_id, self.clock.wall())
    }

    pub fn overview(&self) -> Result<Overview> {
        stats::overview(&self.storage, self.clock.wall())
    }

    // ---------- 设置 ----------

    pub fn settings(&self) -> Result<Settings> {
        self.storage.load_settings()
    }

    pub fn update_settings(&self, s: &Settings) -> Result<()> {
        if s.confirm_interval <= 0.0 {
            return Err("确认间隔必须大于 0".into());
        }
        if s.confirm_timeout <= 0.0 {
            return Err("确认超时时间必须大于 0".into());
        }
        if s.suspend_gap <= 0.0 {
            return Err("休眠判定阈值必须大于 0".into());
        }
        self.storage.save_settings(s)?;
        let mut eng = self.engine.lock().map_err(|e| e.to_string())?;
        eng.confirm_timeout = s.confirm_timeout;
        eng.suspend_gap = s.suspend_gap;
        Ok(())
    }

    // ---------- 后台循环 ----------

    /// 启动后台计时线程（每 0.5 秒 tick 一次）。需要 Arc 包裹的实例。
    pub fn start_loop(self: &Arc<Self>) {
        let mut handle = self.loop_handle.lock().unwrap();
        if handle.is_some() {
            return;
        }
        self.stop_flag.store(false, Ordering::SeqCst);
        let this = Arc::clone(self);
        *handle = Some(std::thread::spawn(move || {
            while !this.stop_flag.load(Ordering::SeqCst) {
                this.tick();
                std::thread::sleep(Duration::from_millis(500));
            }
        }));
    }

    /// 停止后台线程并保存活动会话（下次启动时按未确认恢复）。
    pub fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(h) = self.loop_handle.lock().unwrap().take() {
            let _ = h.join();
        }
        let _ = self.with_engine(|e, st, c, _| e.save_now(st, c));
    }
}