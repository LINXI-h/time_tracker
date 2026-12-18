//! 核心逻辑集成测试：用假时钟确定性驱动状态机，覆盖全部业务规则。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use timetracker::{Event, EventKind, FakeClock, Mode, RecordStatus, SessionState, TimeTracker};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TestEnv {
    t: Arc<TimeTracker>,
    clock: Arc<FakeClock>,
    events: Arc<Mutex<Vec<Event>>>,
    db: PathBuf,
}

impl TestEnv {
    fn new() -> Self {
        Self::with_wall(1_700_000_000.0)
    }

    fn with_wall(wall: f64) -> Self {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let db = std::env::temp_dir().join(format!("tt_test_{}_{}.db", std::process::id(), n));
        let _ = std::fs::remove_file(&db);
        let clock = Arc::new(FakeClock::new(0.0, wall));
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let t = Arc::new(
            TimeTracker::new(&db, clock.clone(), Box::new(move |e| sink.lock().unwrap().push(e)))
                .unwrap(),
        );
        Self { t, clock, events, db }
    }

    /// 以 0.5 秒步长推进时钟并 tick，模拟真实运行。
    fn run(&self, secs: f64) {
        let steps = (secs / 0.5).round() as usize;
        for _ in 0..steps {
            self.clock.advance(0.5);
            self.t.tick();
        }
    }

    fn kinds(&self) -> Vec<EventKind> {
        self.events.lock().unwrap().iter().map(|e| e.kind).collect()
    }

    fn cleanup(&self) {
        remove_db(&self.db);
    }
}

fn remove_db(db: &PathBuf) {
    let _ = std::fs::remove_file(db);
    let _ = std::fs::remove_file(db.with_extension("db-wal"));
    let _ = std::fs::remove_file(db.with_extension("db-shm"));
}

#[test]
fn project_crud() {
    let env = TestEnv::new();
    let a = env.t.add_project("写代码", "", "").unwrap();
    assert!(env.t.add_project("写代码", "", "").is_err()); // 重名
    assert!(env.t.add_project("  ", "", "").is_err()); // 空名
    env.t.rename_project(a.id, "开发").unwrap();
    assert_eq!(env.t.get_project(a.id).unwrap().unwrap().name, "开发");
    let b = env.t.add_project("阅读", "", "").unwrap();
    env.t.delete_project(b.id, true).unwrap();
    assert_eq!(env.t.list_projects().unwrap().len(), 1);
    env.t.delete_project(a.id, false).unwrap();
    assert_eq!(env.t.list_projects().unwrap().len(), 0);
    env.cleanup();
}

#[test]
fn countup_interval_confirm_then_manual_stop() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(2400.0); // 满 40 分钟
    assert!(env.kinds().contains(&EventKind::ConfirmationRequired));
    assert_eq!(env.t.status().unwrap().state, SessionState::AwaitingInterval);
    env.t.confirm(true).unwrap(); // 确认继续：该段计入
    let conf = env.t.list_records(Some(p.id), Some(RecordStatus::Confirmed)).unwrap();
    assert_eq!(conf.len(), 1);
    assert!((conf[0].duration - 2400.0).abs() < 1.0);
    env.run(100.0);
    env.t.stop().unwrap(); // 手动停止：零头标未确认
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    assert_eq!(un.len(), 1);
    assert!((un[0].duration - 100.0).abs() < 1.0);
    assert_eq!(env.t.project_stats(p.id).unwrap().total, 2400.0);
    env.t.confirm_record(un[0].id).unwrap(); // 补确认后并入统计
    let s = env.t.project_stats(p.id).unwrap();
    assert!((s.total - 2500.0).abs() < 1.0);
    assert_eq!(s.unconfirmed_count, 0);
    env.cleanup();
}

#[test]
fn countup_interval_timeout_stops_unconfirmed() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(2400.0);
    env.clock.advance(61.0); // 超过 1 分钟未确认
    env.t.tick();
    assert_eq!(env.t.status().unwrap().state, SessionState::Idle);
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    assert_eq!(un.len(), 1);
    assert!((un[0].duration - 2400.0).abs() < 1.0);
    assert_eq!(env.t.project_stats(p.id).unwrap().total, 0.0);
    env.cleanup();
}

#[test]
fn countdown_finish_auto_confirmed() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countdown(p.id, 600.0).unwrap();
    env.run(600.0);
    assert!(env.kinds().contains(&EventKind::CountdownFinished));
    assert_eq!(env.t.status().unwrap().state, SessionState::Idle);
    let conf = env.t.list_records(Some(p.id), Some(RecordStatus::Confirmed)).unwrap();
    assert_eq!(conf.len(), 1);
    assert!((conf[0].duration - 600.0).abs() < 1.0);
    env.cleanup();
}

#[test]
fn countdown_early_stop_accept() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countdown(p.id, 600.0).unwrap();
    env.run(300.0);
    env.t.stop().unwrap();
    assert_eq!(env.t.status().unwrap().state, SessionState::AwaitingStop);
    assert!(env.kinds().contains(&EventKind::StopConfirmationRequired));
    env.t.confirm(true).unwrap(); // 弹窗确认计入
    let conf = env.t.list_records(Some(p.id), Some(RecordStatus::Confirmed)).unwrap();
    assert_eq!(conf.len(), 1);
    assert!((conf[0].duration - 300.0).abs() < 1.0);
    assert_eq!(env.t.status().unwrap().state, SessionState::Idle);
    env.cleanup();
}

#[test]
fn countdown_early_stop_timeout_unconfirmed() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countdown(p.id, 600.0).unwrap();
    env.run(300.0);
    env.t.stop().unwrap();
    env.clock.advance(61.0); // 错过弹窗
    env.t.tick();
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    assert_eq!(un.len(), 1);
    assert!((un[0].duration - 300.0).abs() < 1.0);
    assert_eq!(env.t.status().unwrap().state, SessionState::Idle);
    // 之后在项目页补确认
    env.t.confirm_record(un[0].id).unwrap();
    assert!((env.t.project_stats(p.id).unwrap().total - 300.0).abs() < 1.0);
    env.cleanup();
}

#[test]
fn pause_excludes_time() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(100.0);
    env.t.pause().unwrap();
    env.run(100.0); // 暂停期间不累计
    env.t.resume().unwrap();
    env.run(100.0);
    env.t.stop().unwrap();
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    assert!((un[0].duration - 200.0).abs() < 1.0);
    env.cleanup();
}

#[test]
fn sleep_pauses_and_confirm_resumes() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(100.0);
    env.clock.advance(300.0); // 模拟系统休眠 300 秒
    env.t.tick();
    assert_eq!(env.t.status().unwrap().state, SessionState::AwaitingResume);
    assert!(env.kinds().contains(&EventKind::ResumeConfirmationRequired));
    assert!((env.t.status().unwrap().seg_elapsed - 100.0).abs() < 1.0);
    env.t.confirm(true).unwrap(); // 计入休眠前 100 秒并继续
    assert_eq!(env.t.status().unwrap().state, SessionState::Running);
    env.run(50.0);
    env.t.stop().unwrap();
    let conf = env.t.list_records(Some(p.id), Some(RecordStatus::Confirmed)).unwrap();
    assert!((conf[0].duration - 100.0).abs() < 1.0);
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    assert!((un[0].duration - 50.0).abs() < 1.0);
    // 休眠的 300 秒没有进入任何记录
    let total: f64 = env.t.list_records(Some(p.id), None).unwrap().iter().map(|r| r.duration).sum();
    assert!((total - 150.0).abs() < 2.0);
    env.cleanup();
}

#[test]
fn sleep_timeout_marks_unconfirmed() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(100.0);
    env.clock.advance(300.0);
    env.t.tick();
    env.clock.advance(61.0); // 唤醒后 1 分钟未确认
    env.t.tick();
    assert_eq!(env.t.status().unwrap().state, SessionState::Idle);
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    assert!((un[0].duration - 100.0).abs() < 1.0);
    env.cleanup();
}

#[test]
fn countdown_sleep_resume_completes() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countdown(p.id, 600.0).unwrap();
    env.run(300.0);
    env.clock.advance(300.0); // 休眠
    env.t.tick();
    env.t.confirm(true).unwrap(); // 计入并继续倒计时
    env.run(300.0);
    assert!(env.kinds().contains(&EventKind::CountdownFinished));
    let conf = env.t.list_records(Some(p.id), Some(RecordStatus::Confirmed)).unwrap();
    let total: f64 = conf.iter().map(|r| r.duration).sum();
    assert!((total - 600.0).abs() < 2.0);
    env.cleanup();
}

#[test]
fn crash_recovery_marks_unconfirmed() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(100.0);
    let db = env.db.clone();
    drop(env.t); // 模拟崩溃：未调用 shutdown

    let clock = Arc::new(FakeClock::new(0.0, 1_700_000_000.0));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let t2 = Arc::new(
        TimeTracker::new(&db, clock, Box::new(move |e| sink.lock().unwrap().push(e))).unwrap(),
    );
    assert!(events.lock().unwrap().iter().any(|e| e.kind == EventKind::Recovered));
    let un = t2.list_unconfirmed(Some(p.id)).unwrap();
    assert_eq!(un.len(), 1);
    assert!(un[0].duration >= 98.0 && un[0].duration <= 100.0);
    let dur = un[0].duration;
    t2.confirm_record(un[0].id).unwrap();
    assert!((t2.project_stats(p.id).unwrap().total - dur).abs() < 0.001);
    remove_db(&db);
}

#[test]
fn only_one_active_session() {
    let env = TestEnv::new();
    let a = env.t.add_project("A", "", "").unwrap();
    let b = env.t.add_project("B", "", "").unwrap();
    env.t.start_countup(a.id, None).unwrap();
    assert!(env.t.start_countup(b.id, None).is_err());
    assert!(env.t.start_countdown(b.id, 60.0).is_err());
    env.t.stop().unwrap();
    env.t.start_countdown(b.id, 60.0).unwrap();
    env.cleanup();
}

#[test]
fn settings_default_and_override() {
    let env = TestEnv::new();
    let s = env.t.settings().unwrap();
    assert_eq!(s.confirm_interval, 2400.0);
    assert_eq!(s.confirm_timeout, 60.0);
    let p = env.t.add_project("A", "", "").unwrap();
    // 每次开始前临时改本次间隔
    env.t.start_countup(p.id, Some(300.0)).unwrap();
    env.run(300.0);
    assert!(env.kinds().contains(&EventKind::ConfirmationRequired));
    env.t.confirm(false).unwrap();
    // 修改默认间隔与超时
    let mut s2 = env.t.settings().unwrap();
    s2.confirm_interval = 1200.0;
    s2.confirm_timeout = 30.0;
    env.t.update_settings(&s2).unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(1200.0);
    assert_eq!(env.t.status().unwrap().state, SessionState::AwaitingInterval);
    env.clock.advance(31.0);
    env.t.tick();
    assert_eq!(env.t.status().unwrap().state, SessionState::Idle);
    env.cleanup();
}

#[test]
fn stats_buckets_today_week_month() {
    use chrono::{Local, TimeZone};
    // 2026-12-16 是周三；本周周一为 12-14，本月起点为 12-01。
    let now = Local.with_ymd_and_hms(2026, 12, 16, 15, 0, 0).unwrap();
    let wall = now.timestamp() as f64;
    let env = TestEnv::with_wall(wall);
    let p = env.t.add_project("A", "", "").unwrap();
    let st = env.t.storage();
    let mk = |start: f64, dur: f64| {
        st.insert_record(p.id, Mode::CountUp, start, start + dur, dur, RecordStatus::Confirmed, "interval", wall)
            .unwrap();
    };
    let today = Local.with_ymd_and_hms(2026, 12, 16, 14, 0, 0).unwrap().timestamp() as f64;
    let this_week = Local.with_ymd_and_hms(2026, 12, 15, 10, 0, 0).unwrap().timestamp() as f64;
    let this_month = Local.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap().timestamp() as f64;
    let older = Local.with_ymd_and_hms(2026, 11, 20, 10, 0, 0).unwrap().timestamp() as f64;
    mk(today, 3600.0); // 今日 / 本周 / 本月
    mk(this_week, 1800.0); // 本周 / 本月，非今日
    mk(this_month, 900.0); // 仅本月
    mk(older, 600.0); // 更早
    let s = env.t.project_stats(p.id).unwrap();
    assert!((s.today - 3600.0).abs() < 0.001);
    assert!((s.week - 5400.0).abs() < 0.001);
    assert!((s.month - 6300.0).abs() < 0.001);
    assert!((s.total - 6900.0).abs() < 0.001);
    let ov = env.t.overview().unwrap();
    assert!((ov.total - 6900.0).abs() < 0.001);
    env.cleanup();
}

#[test]
fn discard_record_removes_pending() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(100.0);
    env.t.stop().unwrap();
    assert_eq!(env.t.pending_count().unwrap(), 1);
    let un = env.t.list_unconfirmed(None).unwrap();
    env.t.discard_record(un[0].id).unwrap();
    assert_eq!(env.t.pending_count().unwrap(), 0);
    assert!(env.t.list_records(Some(p.id), None).unwrap().is_empty());
    env.cleanup();
}

#[test]
fn delete_project_keeps_or_purges_history() {
    let env = TestEnv::new();
    let p = env.t.add_project("A", "", "").unwrap();
    env.t.start_countup(p.id, None).unwrap();
    env.run(100.0);
    env.t.stop().unwrap();
    let un = env.t.list_unconfirmed(Some(p.id)).unwrap();
    env.t.confirm_record(un[0].id).unwrap(); // 1 条已确认（100 秒）
    // 正在计时时禁止删除
    env.t.start_countup(p.id, None).unwrap();
    env.run(50.0);
    assert!(env.t.delete_project(p.id, true).is_err());
    env.t.stop().unwrap(); // 留下 1 条未确认（50 秒）
    env.t.delete_project(p.id, true).unwrap(); // 归档保留历史
    assert!(env.t.list_projects().unwrap().is_empty());
    // 已确认记录归档保留；未确认记录随软删除清理，不再出现在待确认里
    let kept = env.t.list_records(Some(p.id), None).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].status, RecordStatus::Confirmed);
    assert_eq!(env.t.pending_count().unwrap(), 0);
    // 已删除项目不再计入总统计（今日/本周/本月/累计都不包含它）
    let ov = env.t.overview().unwrap();
    assert_eq!(ov.total, 0.0);
    assert_eq!(ov.today, 0.0);
    assert!(ov.projects.is_empty());
    // 新建项目后总统计只包含新项目
    let q = env.t.add_project("B", "", "").unwrap();
    env.t.start_countup(q.id, None).unwrap();
    env.run(100.0);
    env.t.stop().unwrap();
    let ov = env.t.overview().unwrap();
    assert_eq!(ov.projects.len(), 1);
    assert_eq!(ov.projects[0].project_id, q.id);
    assert_eq!(ov.total, 0.0); // 未确认不计入
    env.t.delete_project(p.id, false).unwrap(); // 彻底删除归档
    assert!(env.t.list_records(Some(p.id), None).unwrap().is_empty());
    env.cleanup();
}