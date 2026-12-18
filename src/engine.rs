//! 计时状态机：正计时周期确认、倒计时、暂停、休眠、崩溃恢复。
//!
//! 不含任何界面；所有通知通过事件回调发出。
//! 有效时长按单调时钟逐 tick 累计；tick 间隔异常（系统休眠 / 挂起）时
//! 不累计该段时间，并进入"唤醒确认"流程。

use crate::clock::Clock;
use crate::events::{Event, EventKind};
use crate::models::{ActiveSession, Mode, RecordStatus, SessionState};
use crate::storage::Storage;
use crate::Result;

pub struct Engine {
    pub state: SessionState,
    pub project_id: Option<i64>,
    pub mode: Mode,
    /// 正计时确认间隔（秒）。
    pub interval: f64,
    /// 倒计时总时长（秒）。
    pub countdown_duration: f64,
    pub session_start: f64,
    /// 当前段开始墙钟时间。
    pub segment_start: f64,
    /// 当前段有效秒数（上次确认以来）。
    pub seg_elapsed: f64,
    /// 本次会话累计有效秒数。
    pub total_elapsed: f64,
    /// 确认截止墙钟时间。
    pub deadline: f64,
    pub confirm_timeout: f64,
    pub suspend_gap: f64,
    last_mono: f64,
    last_wall: f64,
    last_save: f64,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            state: SessionState::Idle,
            project_id: None,
            mode: Mode::CountUp,
            interval: 2400.0,
            countdown_duration: 0.0,
            session_start: 0.0,
            segment_start: 0.0,
            seg_elapsed: 0.0,
            total_elapsed: 0.0,
            deadline: 0.0,
            confirm_timeout: 60.0,
            suspend_gap: 5.0,
            last_mono: 0.0,
            last_wall: 0.0,
            last_save: 0.0,
        }
    }

    /// 倒计时剩余秒数（正计时返回 0）。
    pub fn remaining(&self) -> f64 {
        if self.mode == Mode::CountDown {
            (self.countdown_duration - self.total_elapsed).max(0.0)
        } else {
            0.0
        }
    }

    // ---------- 启动 ----------

    pub fn start_countup(
        &mut self,
        st: &Storage,
        clock: &dyn Clock,
        emit: &mut dyn FnMut(Event),
        project_id: i64,
        interval: f64,
    ) -> Result<()> {
        self.check_idle(st, project_id)?;
        if interval <= 0.0 {
            return Err("确认间隔必须大于 0".into());
        }
        self.mode = Mode::CountUp;
        self.interval = interval;
        self.countdown_duration = 0.0;
        let now_w = clock.wall();
        self.begin(st, clock, emit, project_id, now_w)
    }

    pub fn start_countdown(
        &mut self,
        st: &Storage,
        clock: &dyn Clock,
        emit: &mut dyn FnMut(Event),
        project_id: i64,
        duration: f64,
    ) -> Result<()> {
        self.check_idle(st, project_id)?;
        if duration <= 0.0 {
            return Err("倒计时时长必须大于 0".into());
        }
        self.mode = Mode::CountDown;
        self.countdown_duration = duration;
        let now_w = clock.wall();
        self.begin(st, clock, emit, project_id, now_w)
    }

    fn check_idle(&self, st: &Storage, project_id: i64) -> Result<()> {
        if self.state != SessionState::Idle {
            return Err("已有进行中的计时，请先停止".into());
        }
        match st.get_project(project_id)? {
            Some(p) if !p.deleted => Ok(()),
            _ => Err("项目不存在或已删除".into()),
        }
    }

    fn begin(
        &mut self,
        st: &Storage,
        clock: &dyn Clock,
        emit: &mut dyn FnMut(Event),
        project_id: i64,
        now_w: f64,
    ) -> Result<()> {
        self.state = SessionState::Running;
        self.project_id = Some(project_id);
        self.session_start = now_w;
        self.segment_start = now_w;
        self.seg_elapsed = 0.0;
        self.total_elapsed = 0.0;
        self.deadline = 0.0;
        self.last_mono = clock.monotonic();
        self.last_wall = now_w;
        self.last_save = now_w;
        self.save(st, now_w)?;
        let mut ev = Event::new(EventKind::SessionStarted);
        ev.project_id = Some(project_id);
        emit(ev);
        Ok(())
    }

    // ---------- 暂停 / 恢复 ----------

    pub fn pause(&mut self, st: &Storage, clock: &dyn Clock, emit: &mut dyn FnMut(Event)) -> Result<()> {
        if self.state != SessionState::Running {
            return Err("当前没有在计时".into());
        }
        self.state = SessionState::Paused;
        self.save(st, clock.wall())?;
        emit(Event::new(EventKind::Paused));
        Ok(())
    }

    pub fn resume(&mut self, st: &Storage, clock: &dyn Clock, emit: &mut dyn FnMut(Event)) -> Result<()> {
        if self.state != SessionState::Paused {
            return Err("当前没有暂停的计时".into());
        }
        self.state = SessionState::Running;
        self.last_mono = clock.monotonic();
        self.last_wall = clock.wall();
        self.save(st, self.last_wall)?;
        emit(Event::new(EventKind::Resumed));
        Ok(())
    }

    // ---------- 停止 ----------

    pub fn stop(&mut self, st: &Storage, clock: &dyn Clock, emit: &mut dyn FnMut(Event)) -> Result<()> {
        let now_w = clock.wall();
        match self.state {
            SessionState::Running | SessionState::Paused => match self.mode {
                Mode::CountUp => {
                    // 正计时手动停止：零头一律标未确认。
                    self.close_segment(st, emit, RecordStatus::Unconfirmed, "manual_stop", now_w)?;
                    self.to_idle(st)?;
                    let mut ev = Event::new(EventKind::SessionStopped);
                    ev.reason = "manual_stop".into();
                    emit(ev);
                    Ok(())
                }
                Mode::CountDown => {
                    // 倒计时中途停止：弹窗询问是否计入；错过弹窗则按未确认保存。
                    self.enter_awaiting(SessionState::AwaitingStop, now_w, emit);
                    self.save(st, now_w)?;
                    Ok(())
                }
            },
            SessionState::AwaitingInterval
            | SessionState::AwaitingStop
            | SessionState::AwaitingResume => {
                // 在确认弹窗上点"停止"视为不确认。
                self.settle(st, clock, emit, false, "declined", now_w)
            }
            _ => Ok(()),
        }
    }

    // ---------- 确认 ----------

    /// 对当前确认弹窗作答。accept=true 计入统计；false 标未确认。
    pub fn confirm(
        &mut self,
        st: &Storage,
        clock: &dyn Clock,
        emit: &mut dyn FnMut(Event),
        accept: bool,
    ) -> Result<()> {
        let source = match self.state {
            SessionState::AwaitingInterval => "interval",
            SessionState::AwaitingStop => "stop_confirm",
            SessionState::AwaitingResume => "sleep",
            _ => return Err("当前没有待确认的提示".into()),
        };
        let now_w = clock.wall();
        self.settle(st, clock, emit, accept, source, now_w)
    }

    fn settle(
        &mut self,
        st: &Storage,
        clock: &dyn Clock,
        emit: &mut dyn FnMut(Event),
        accept: bool,
        source: &str,
        now_w: f64,
    ) -> Result<()> {
        let prev = self.state;
        let status = if accept { RecordStatus::Confirmed } else { RecordStatus::Unconfirmed };
        self.close_segment(st, emit, status, source, now_w)?;
        // 正计时到点确认 / 休眠确认：继续计时；倒计时中途停止：无论是否计入都结束。
        let continues =
            accept && matches!(prev, SessionState::AwaitingInterval | SessionState::AwaitingResume);
        if continues {
            self.segment_start = now_w;
            self.seg_elapsed = 0.0;
            self.state = SessionState::Running;
            self.deadline = 0.0;
            self.last_mono = clock.monotonic();
            self.last_wall = now_w;
            self.save(st, now_w)?;
            let mut ev = Event::new(EventKind::Resumed);
            ev.reason = source.into();
            emit(ev);
        } else {
            self.to_idle(st)?;
            let mut ev = Event::new(EventKind::SessionStopped);
            ev.reason = if accept { "stopped".into() } else { source.into() };
            emit(ev);
        }
        Ok(())
    }

    // ---------- 休眠 ----------

    /// 前端收到系统休眠通知时调用（可选；tick 间隔检测也能自动发现）。
    pub fn notify_suspend(&mut self, st: &Storage, clock: &dyn Clock, emit: &mut dyn FnMut(Event)) -> Result<()> {
        if self.state == SessionState::Running {
            self.state = SessionState::Suspended;
            self.save(st, clock.wall())?;
            let mut ev = Event::new(EventKind::Paused);
            ev.reason = "system_suspend".into();
            emit(ev);
        }
        Ok(())
    }

    /// 前端收到系统唤醒通知时调用。
    pub fn notify_resume(&mut self, st: &Storage, clock: &dyn Clock, emit: &mut dyn FnMut(Event)) -> Result<()> {
        if self.state == SessionState::Suspended {
            let now_w = clock.wall();
            self.enter_awaiting(SessionState::AwaitingResume, now_w, emit);
            self.save(st, now_w)?;
        }
        Ok(())
    }

    fn enter_awaiting(&mut self, state: SessionState, now_w: f64, emit: &mut dyn FnMut(Event)) {
        self.state = state;
        self.deadline = now_w + self.confirm_timeout;
        let kind = match state {
            SessionState::AwaitingInterval => EventKind::ConfirmationRequired,
            SessionState::AwaitingStop => EventKind::StopConfirmationRequired,
            _ => EventKind::ResumeConfirmationRequired,
        };
        let mut ev = Event::new(kind);
        ev.project_id = self.project_id;
        ev.seg_elapsed = self.seg_elapsed;
        ev.total_elapsed = self.total_elapsed;
        ev.remaining = self.remaining();
        ev.deadline = self.deadline;
        emit(ev);
    }

    // ---------- 主循环 ----------

    /// 驱动一次状态机。生产由后台线程每 0.5 秒调用；测试手动调用。
    pub fn tick(&mut self, st: &Storage, clock: &dyn Clock, emit: &mut dyn FnMut(Event)) -> Result<()> {
        let now_m = clock.monotonic();
        let now_w = clock.wall();
        match self.state {
            SessionState::Running => {
                let gap_m = now_m - self.last_mono;
                let gap_w = now_w - self.last_wall;
                if gap_m > self.suspend_gap || (gap_w - gap_m) > self.suspend_gap {
                    // 系统休眠 / 挂起：这段时间不累计，询问是否计入休眠前的时间。
                    self.enter_awaiting(SessionState::AwaitingResume, now_w, emit);
                    self.save(st, now_w)?;
                } else {
                    self.seg_elapsed += gap_m;
                    self.total_elapsed += gap_m;
                    if self.mode == Mode::CountUp && self.seg_elapsed >= self.interval {
                        self.seg_elapsed = self.interval;
                        self.enter_awaiting(SessionState::AwaitingInterval, now_w, emit);
                        self.save(st, now_w)?;
                    } else if self.mode == Mode::CountDown
                        && self.total_elapsed >= self.countdown_duration
                    {
                        let pid = self.project_id;
                        let total = self.total_elapsed;
                        let rid = self.close_segment(
                            st,
                            emit,
                            RecordStatus::Confirmed,
                            "countdown_finish",
                            now_w,
                        )?;
                        self.to_idle(st)?;
                        let mut ev = Event::new(EventKind::CountdownFinished);
                        ev.project_id = pid;
                        ev.total_elapsed = total;
                        ev.record_id = rid;
                        emit(ev);
                    } else {
                        let mut ev = Event::new(EventKind::Tick);
                        ev.project_id = self.project_id;
                        ev.seg_elapsed = self.seg_elapsed;
                        ev.total_elapsed = self.total_elapsed;
                        ev.remaining = self.remaining();
                        emit(ev);
                    }
                }
            }
            SessionState::AwaitingInterval
            | SessionState::AwaitingStop
            | SessionState::AwaitingResume => {
                if now_w >= self.deadline {
                    // 超时未确认：直接停止，该段标未确认。
                    self.settle(st, clock, emit, false, "timeout", now_w)?;
                }
            }
            SessionState::Suspended => {
                self.enter_awaiting(SessionState::AwaitingResume, now_w, emit);
                self.save(st, now_w)?;
            }
            _ => {}
        }
        self.last_mono = now_m;
        self.last_wall = now_w;
        // 节流自动保存（崩溃恢复用）。
        if self.state != SessionState::Idle && now_w - self.last_save >= 2.0 {
            self.save(st, now_w)?;
            self.last_save = now_w;
        }
        Ok(())
    }

    // ---------- 结算与持久化 ----------

    fn close_segment(
        &mut self,
        st: &Storage,
        emit: &mut dyn FnMut(Event),
        status: RecordStatus,
        source: &str,
        now_w: f64,
    ) -> Result<Option<i64>> {
        let pid = match self.project_id {
            Some(p) => p,
            None => return Ok(None),
        };
        if self.seg_elapsed <= 0.001 {
            return Ok(None);
        }
        let rec = st.insert_record(
            pid,
            self.mode,
            self.segment_start,
            now_w,
            self.seg_elapsed,
            status,
            source,
            now_w,
        )?;
        let mut ev = Event::new(EventKind::RecordChanged);
        ev.project_id = Some(pid);
        ev.record_id = Some(rec.id);
        ev.pending_count = st.list_records(None, Some(RecordStatus::Unconfirmed))?.len();
        emit(ev);
        Ok(Some(rec.id))
    }

    fn to_idle(&mut self, st: &Storage) -> Result<()> {
        self.state = SessionState::Idle;
        self.project_id = None;
        self.seg_elapsed = 0.0;
        self.total_elapsed = 0.0;
        self.deadline = 0.0;
        st.clear_active()
    }

    fn save(&self, st: &Storage, now_w: f64) -> Result<()> {
        if let Some(pid) = self.project_id {
            st.save_active(&ActiveSession {
                project_id: pid,
                mode: self.mode,
                state: self.state,
                session_start: self.session_start,
                segment_start: self.segment_start,
                seg_elapsed: self.seg_elapsed,
                total_elapsed: self.total_elapsed,
                countdown_duration: self.countdown_duration,
                interval: self.interval,
                last_wall: now_w,
            })
        } else {
            Ok(())
        }
    }

    pub fn save_now(&self, st: &Storage, clock: &dyn Clock) -> Result<()> {
        self.save(st, clock.wall())
    }

    /// 启动时调用：把上次残留的活动会话转为"未确认"记录（崩溃 / 关闭恢复）。
    pub fn recover(&mut self, st: &Storage, emit: &mut dyn FnMut(Event), now_w: f64) -> Result<()> {
        if let Some(a) = st.load_active()? {
            if a.seg_elapsed > 0.001 {
                let rec = st.insert_record(
                    a.project_id,
                    a.mode,
                    a.segment_start,
                    a.last_wall,
                    a.seg_elapsed,
                    RecordStatus::Unconfirmed,
                    "recovery",
                    now_w,
                )?;
                let mut ev = Event::new(EventKind::Recovered);
                ev.project_id = Some(a.project_id);
                ev.record_id = Some(rec.id);
                ev.seg_elapsed = a.seg_elapsed;
                ev.pending_count = st.list_records(None, Some(RecordStatus::Unconfirmed))?.len();
                emit(ev);
            }
            st.clear_active()?;
        }
        Ok(())
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}