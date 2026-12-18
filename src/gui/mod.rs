//! 原生 GUI（eframe / egui）：四个菜单页 + 置顶确认弹窗 + 托盘 + 铃声。
//!
//! 线程模型：核心库在后台线程 tick，事件通过 `mpsc` 送到 UI 线程；
//! 窗口隐藏时 eframe 仍会跑 `logic`，所以响铃 / 弹窗 / 托盘不依赖窗口可见。

mod autostart;
mod icons;
mod overview_page;
mod projects_page;
mod settings_page;
mod sound;
mod theme;
mod timer_page;
mod tray;
mod util;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{Context, ViewportBuilder, ViewportCommand, ViewportId};
use timetracker::{
    Event, EventKind, Mode, Overview, Project, ProjectStats, RecordStatus, SessionState,
    SessionStatus, Settings, SystemClock, TimeRecord, TimeTracker,
};

use theme::{NavIcon, ThemeMode};
use tray::{TrayAction, TrayKind, TrayState};

/// 送回 UI 线程的消息。
pub enum UiMsg {
    Core(Event),
    Tray(TrayAction),
    ShotDone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Timer,
    Projects,
    Overview,
    Settings,
}

/// 设置页草稿（以分钟 / 秒为单位，便于编辑）。
pub struct SettingsDraft {
    pub interval_min: f64,
    pub timeout_s: f64,
    pub suspend_gap_s: f64,
    pub sound_enabled: bool,
    pub sound_file: String,
    pub volume: f32,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
}

impl SettingsDraft {
    fn from_settings(s: &Settings) -> Self {
        Self {
            interval_min: (s.confirm_interval / 60.0).max(1.0),
            timeout_s: s.confirm_timeout,
            suspend_gap_s: s.suspend_gap,
            sound_enabled: s.sound_enabled,
            sound_file: s.sound_file.clone(),
            volume: s.volume as f32,
            auto_start: s.auto_start,
            minimize_to_tray: s.minimize_to_tray,
        }
    }
}

/// 确认弹窗内容。
struct ConfirmInfo {
    title: String,
    lines: Vec<String>,
    accept: String,
    decline: String,
    remaining: f64,
    timeout: f64,
}

/// 自检截图步骤（`--shot`）。
#[derive(Clone, Copy)]
enum ShotStep {
    Page(Page),
    Popup,
    Decline,
    Countdown,
}

impl ShotStep {
    fn name(self) -> &'static str {
        match self {
            ShotStep::Page(Page::Timer) => "timer",
            ShotStep::Page(Page::Projects) => "projects",
            ShotStep::Page(Page::Overview) => "overview",
            ShotStep::Page(Page::Settings) => "settings",
            ShotStep::Popup => "popup",
            ShotStep::Decline => "decline",
            ShotStep::Countdown => "countdown",
        }
    }
}

struct ShotPlan {
    dir: PathBuf,
    steps: Vec<ShotStep>,
    idx: usize,
    since: Option<Instant>,
    waiting: bool,
}

pub struct GuiApp {
    tracker: Arc<TimeTracker>,
    ringer: sound::Ringer,
    tray: Option<tray::Tray>,
    rx: Receiver<UiMsg>,
    tx: Sender<UiMsg>,
    data_dir: PathBuf,
    db_path: PathBuf,

    page: Page,
    last_page: Page,
    projects: Vec<Project>,
    names: HashMap<i64, String>,
    stats: HashMap<i64, ProjectStats>,
    unconfirmed: Vec<TimeRecord>,
    recent: Vec<TimeRecord>,
    overview: Overview,
    settings: Settings,
    draft: SettingsDraft,

    // 计时页
    sel_project: Option<i64>,
    mode: Mode,
    interval_min: f64,
    cd_h: u32,
    cd_m: u32,
    cd_s: u32,
    active_interval: f64,
    active_duration: f64,

    // 项目页
    new_name: String,
    new_note: String,
    new_color: String,
    rename_id: Option<i64>,
    rename_text: String,
    delete_id: Option<i64>,

    // 运行状态
    status: SessionStatus,
    ringing: bool,
    popup_open: bool,
    popup_focus: bool,
    countdown_notice: Option<(String, Instant)>,
    recovered_note: Option<String>,
    info: Option<(String, Instant)>,
    error: Option<String>,
    hidden: bool,
    prev_minimized: bool,
    quitting: bool,
    last_title: String,

    // 外观
    theme_mode: ThemeMode,
    theme_dirty: bool,

    shot: Option<ShotPlan>,
}

/// 窗口参数。
pub fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("时间统计")
            .with_inner_size([1060.0, 700.0])
            .with_min_inner_size([920.0, 600.0])
            .with_icon(icons::window_icon()),
        centered: true,
        ..Default::default()
    }
}

impl GuiApp {
    /// 在 eframe 的 app creator 里创建（主线程，事件循环已启动）。
    pub fn create(
        cc: &eframe::CreationContext<'_>,
        db_path: PathBuf,
        shot_dir: Option<PathBuf>,
        demo: bool,
    ) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
        let ctx = cc.egui_ctx.clone();
        let data_dir = db_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let theme_mode = load_theme(&data_dir);
        theme::install(&ctx, theme_mode);

        let (tx, rx) = mpsc::channel::<UiMsg>();
        let tx_core = tx.clone();
        let ctx_core = ctx.clone();
        let tracker = TimeTracker::new(
            &db_path,
            Arc::new(SystemClock::new()),
            Box::new(move |ev| {
                let _ = tx_core.send(UiMsg::Core(ev));
                ctx_core.request_repaint();
            }),
        )?;
        let tracker = Arc::new(tracker);
        tracker.start_loop();

        let settings = tracker.settings().unwrap_or_default();
        let tray = tray::Tray::new(tx.clone(), ctx.clone());
        if tray.is_none() {
            eprintln!("[托盘] 创建失败：以无托盘模式运行（关闭窗口将直接退出）");
        }

        let mut app = Self {
            tracker,
            ringer: sound::Ringer::new(),
            tray,
            rx,
            tx,
            data_dir,
            db_path,
            page: Page::Timer,
            last_page: Page::Timer,
            projects: Vec::new(),
            names: HashMap::new(),
            stats: HashMap::new(),
            unconfirmed: Vec::new(),
            recent: Vec::new(),
            overview: Overview::default(),
            draft: SettingsDraft::from_settings(&settings),
            settings,
            sel_project: None,
            mode: Mode::CountUp,
            interval_min: 40.0,
            cd_h: 0,
            cd_m: 25,
            cd_s: 0,
            active_interval: 2400.0,
            active_duration: 1500.0,
            new_name: String::new(),
            new_note: String::new(),
            new_color: util::PALETTE[0].to_string(),
            rename_id: None,
            rename_text: String::new(),
            delete_id: None,
            status: SessionStatus {
                state: SessionState::Idle,
                project_id: None,
                mode: Mode::CountUp,
                seg_elapsed: 0.0,
                total_elapsed: 0.0,
                remaining: 0.0,
                deadline: 0.0,
            },
            ringing: false,
            popup_open: false,
            popup_focus: false,
            countdown_notice: None,
            recovered_note: None,
            info: None,
            error: None,
            hidden: false,
            prev_minimized: false,
            quitting: false,
            last_title: String::new(),
            theme_mode,
            theme_dirty: false,
            shot: None,
        };
        app.interval_min = app.draft.interval_min;
        app.active_interval = app.settings.confirm_interval;
        app.refresh();

        if demo {
            app.seed_demo();
        }
        if let Some(dir) = shot_dir {
            let steps = if demo {
                vec![
                    ShotStep::Page(Page::Timer),
                    ShotStep::Popup,
                    ShotStep::Decline,
                    ShotStep::Page(Page::Projects),
                    ShotStep::Page(Page::Overview),
                    ShotStep::Page(Page::Settings),
                    ShotStep::Countdown,
                ]
            } else {
                vec![
                    ShotStep::Page(Page::Timer),
                    ShotStep::Page(Page::Projects),
                    ShotStep::Page(Page::Overview),
                    ShotStep::Page(Page::Settings),
                ]
            };
            let _ = std::fs::create_dir_all(&dir);
            app.shot = Some(ShotPlan {
                dir,
                steps,
                idx: 0,
                since: None,
                waiting: false,
            });
        }
        Ok(Box::new(app))
    }

    /// 自检 / 演示：缩短间隔并启动一次正计时，便于验证弹窗与未确认流程。
    fn seed_demo(&mut self) {
        let mut s = self.settings.clone();
        s.confirm_interval = 3.0;
        s.confirm_timeout = 60.0;
        s.sound_enabled = false;
        let _ = self.tracker.update_settings(&s);
        if self.projects.is_empty() {
            let _ = self.tracker.add_project("演示项目", "自检用", util::PALETTE[0]);
        }
        self.refresh();
        if let Some(p) = self.projects.first() {
            self.sel_project = Some(p.id);
            self.mode = Mode::CountUp;
            self.active_interval = 3.0;
            let _ = self.tracker.start_countup(p.id, Some(3.0));
        }
    }

    // ---------- 数据 ----------

    fn refresh(&mut self) {
        self.projects = self.tracker.list_projects().unwrap_or_default();
        self.unconfirmed = self.tracker.list_unconfirmed(None).unwrap_or_default();
        self.recent = self.tracker.list_records(None, None).unwrap_or_default();
        self.recent.truncate(200);
        self.overview = self.tracker.overview().unwrap_or_default();
        self.stats.clear();
        for ps in &self.overview.projects {
            self.stats.insert(ps.project_id, ps.clone());
        }
        self.names.clear();
        if let Ok(all) = self.tracker.storage().list_projects(true) {
            for p in all {
                self.names.insert(p.id, p.name);
            }
        }
        if let Ok(s) = self.tracker.settings() {
            self.settings = s;
        }
        let valid = self
            .sel_project
            .is_some_and(|id| self.projects.iter().any(|p| p.id == id));
        if !valid {
            self.sel_project = self.projects.first().map(|p| p.id);
        }
    }

    fn project_name(&self, id: i64) -> String {
        self.names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("项目#{id}"))
    }

    fn stats_of(&self, id: i64) -> ProjectStats {
        self.stats.get(&id).cloned().unwrap_or_default()
    }

    fn state_text(&self) -> String {
        let name = self
            .status
            .project_id
            .map(|id| self.project_name(id))
            .unwrap_or_default();
        match self.status.state {
            SessionState::Idle => "空闲".to_string(),
            SessionState::Running => format!("计时中 · {name}"),
            SessionState::Paused => format!("已暂停 · {name}"),
            SessionState::AwaitingInterval => format!("待确认：是否继续计时 · {name}"),
            SessionState::AwaitingStop => format!("待确认：是否计入统计 · {name}"),
            SessionState::AwaitingResume => format!("待确认：休眠恢复是否计入 · {name}"),
            SessionState::Suspended => format!("系统休眠中（已暂停）· {name}"),
        }
    }

    fn set_info(&mut self, text: &str) {
        self.info = Some((text.to_string(), Instant::now() + Duration::from_secs(6)));
    }

    /// 自检模式的进度日志（仅 `--shot` 时输出）。
    fn dbg(&self, msg: &str) {
        if self.shot.is_some() {
            eprintln!("[selfcheck] {msg}");
        }
    }

    fn report(&mut self, res: Result<(), String>) {
        match res {
            Ok(()) => self.error = None,
            Err(e) => self.error = Some(e),
        }
    }

    // ---------- 外观 ----------

    fn set_theme(&mut self, mode: ThemeMode) {
        if self.theme_mode == mode {
            return;
        }
        self.theme_mode = mode;
        self.theme_dirty = true;
        save_theme(&self.data_dir, mode);
    }

    fn db_path_display(&self) -> String {
        self.db_path.display().to_string()
    }

    // ---------- 计时操作 ----------

    fn start(&mut self) {
        let Some(pid) = self.sel_project else {
            self.error = Some("请先添加并选择一个项目".to_string());
            return;
        };
        let res = match self.mode {
            Mode::CountUp => {
                let secs = (self.interval_min * 60.0).max(1.0);
                self.active_interval = secs;
                self.tracker.start_countup(pid, Some(secs))
            }
            Mode::CountDown => {
                let secs =
                    self.cd_h as f64 * 3600.0 + self.cd_m as f64 * 60.0 + self.cd_s as f64;
                if secs <= 0.0 {
                    self.error = Some("请设置倒计时时长".to_string());
                    return;
                }
                self.active_duration = secs;
                self.tracker.start_countdown(pid, secs)
            }
        };
        self.report(res);
    }

    fn pause(&mut self) {
        let r = self.tracker.pause();
        self.report(r);
    }

    fn resume(&mut self) {
        let r = self.tracker.resume();
        self.report(r);
    }

    fn stop(&mut self) {
        let r = self.tracker.stop();
        self.report(r);
    }

    fn answer(&mut self, accept: bool) {
        let r = self.tracker.confirm(accept);
        self.report(r);
    }

    // ---------- 项目 / 记录 ----------

    fn add_project(&mut self) {
        let name = self.new_name.trim().to_string();
        if name.is_empty() {
            self.error = Some("项目名称不能为空".to_string());
            return;
        }
        match self
            .tracker
            .add_project(&name, self.new_note.trim(), &self.new_color)
        {
            Ok(p) => {
                self.new_name.clear();
                self.new_note.clear();
                self.sel_project = Some(p.id);
                self.refresh();
                self.set_info("项目已添加");
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn rename_project(&mut self, id: i64) {
        let name = self.rename_text.trim().to_string();
        if name.is_empty() {
            self.error = Some("项目名称不能为空".to_string());
            return;
        }
        let r = self.tracker.rename_project(id, &name);
        self.report(r);
        self.rename_id = None;
        self.refresh();
    }

    fn delete_project(&mut self, id: i64, keep_records: bool) {
        let r = self.tracker.delete_project(id, keep_records);
        self.report(r);
        self.delete_id = None;
        self.refresh();
    }

    fn confirm_record(&mut self, id: i64) {
        let r = self.tracker.confirm_record(id);
        self.report(r);
        self.refresh();
    }

    fn discard_record(&mut self, id: i64) {
        let r = self.tracker.discard_record(id);
        self.report(r);
        self.refresh();
    }

    fn confirm_all(&mut self) {
        for r in self.unconfirmed.clone() {
            let _ = self.tracker.confirm_record(r.id);
        }
        self.refresh();
        self.set_info("已全部计入统计");
    }

    fn discard_all(&mut self) {
        for r in self.unconfirmed.clone() {
            let _ = self.tracker.discard_record(r.id);
        }
        self.refresh();
        self.set_info("已丢弃全部未确认记录");
    }

    // ---------- 设置 / 导出 ----------

    fn save_settings(&mut self) {
        let mut s = self.settings.clone();
        s.confirm_interval = (self.draft.interval_min * 60.0).max(1.0);
        s.confirm_timeout = self.draft.timeout_s.max(1.0);
        s.suspend_gap = self.draft.suspend_gap_s.max(0.5);
        s.sound_enabled = self.draft.sound_enabled;
        s.sound_file = self.draft.sound_file.trim().to_string();
        s.volume = self.draft.volume.round().clamp(0.0, 100.0) as u32;
        s.auto_start = self.draft.auto_start;
        s.minimize_to_tray = self.draft.minimize_to_tray;

        let res = self
            .tracker
            .update_settings(&s)
            .and_then(|()| autostart::set_enabled(s.auto_start));
        match res {
            Ok(()) => {
                self.settings = s;
                if self.status.state == SessionState::Idle {
                    self.interval_min = self.draft.interval_min;
                    self.active_interval = self.settings.confirm_interval;
                }
                self.error = None;
                self.set_info("设置已保存");
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn reset_draft(&mut self) {
        self.draft = SettingsDraft::from_settings(&self.settings);
        self.error = None;
        self.set_info("已放弃未保存的修改");
    }

    fn export_csv(&mut self) {
        match self.write_csv() {
            Ok(path) => self.set_info(&format!("已导出：{}", path.display())),
            Err(e) => self.error = Some(e),
        }
    }

    fn write_csv(&self) -> Result<PathBuf, String> {
        let records = self.tracker.list_records(None, None)?;
        let mut out = String::from("\u{feff}项目,模式,开始,结束,有效秒数,状态,来源\n");
        for r in &records {
            out.push_str(&format!(
                "{},{},{},{},{:.1},{},{}\n",
                csv_escape(&self.project_name(r.project_id)),
                if r.mode == Mode::CountUp { "正计时" } else { "倒计时" },
                util::fmt_time_full(r.start_time),
                util::fmt_time_full(r.end_time),
                r.duration,
                if r.status == RecordStatus::Confirmed {
                    "已确认"
                } else {
                    "未确认"
                },
                util::source_text(&r.source),
            ));
        }
        let path = self.data_dir.join(format!(
            "timetracker_export_{}.csv",
            util::fmt_stamp(util::now_wall())
        ));
        std::fs::write(&path, out).map_err(|e| e.to_string())?;
        Ok(path)
    }

    // ---------- 事件 ----------

    fn on_msg(&mut self, msg: UiMsg, ctx: &Context) {
        match msg {
            UiMsg::Core(ev) => self.on_core(ev, ctx),
            UiMsg::Tray(action) => self.on_tray(action, ctx),
            UiMsg::ShotDone => {
                self.dbg("截图完成");
                if let Some(plan) = self.shot.as_mut() {
                    plan.idx += 1;
                    plan.since = None;
                    plan.waiting = false;
                }
            }
        }
    }

    fn on_core(&mut self, ev: Event, ctx: &Context) {
        match ev.kind {
            EventKind::Tick | EventKind::SessionStarted | EventKind::Paused | EventKind::Resumed => {}
            EventKind::ConfirmationRequired
            | EventKind::StopConfirmationRequired
            | EventKind::ResumeConfirmationRequired => {
                self.refresh();
            }
            EventKind::CountdownFinished => {
                let name = ev
                    .project_id
                    .map(|id| self.project_name(id))
                    .unwrap_or_default();
                self.countdown_notice = Some((
                    format!(
                        "「{name}」倒计时结束，已计时 {}，已自动计入统计。",
                        util::fmt_dur(ev.total_elapsed)
                    ),
                    Instant::now() + Duration::from_secs(60),
                ));
                self.show_window(ctx);
                self.refresh();
            }
            EventKind::SessionStopped => {
                match ev.reason.as_str() {
                    "timeout" => self.error = Some(
                        "确认超时：已停止计时，这段时间标为未确认，可在「项目」页补确认".to_string(),
                    ),
                    "declined" => self.set_info("已停止，这段时间标为未确认"),
                    "manual_stop" => {
                        self.set_info("已停止；未确认的时间可在「项目」页补确认")
                    }
                    _ => {}
                }
                self.refresh();
            }
            EventKind::RecordChanged => self.refresh(),
            EventKind::Recovered => {
                self.recovered_note = Some(format!(
                    "上次退出或崩溃时仍在计时：已转为未确认记录（{}），可在「项目」页补确认。",
                    util::fmt_dur(ev.seg_elapsed)
                ));
                self.refresh();
            }
        }
    }

    fn on_tray(&mut self, action: TrayAction, ctx: &Context) {
        match action {
            TrayAction::Show => self.show_window(ctx),
            TrayAction::PauseResume => match self.status.state {
                SessionState::Running => self.pause(),
                SessionState::Paused => self.resume(),
                _ => {}
            },
            TrayAction::Stop => self.stop(),
            TrayAction::Accept => self.answer(true),
            TrayAction::Decline => self.answer(false),
            TrayAction::OpenPending => {
                self.page = Page::Projects;
                self.show_window(ctx);
            }
            TrayAction::Quit => {
                self.quitting = true;
                self.tracker.shutdown();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn show_window(&mut self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.hidden = false;
    }

    fn handle_window_events(&mut self, ctx: &Context) {
        let (close_req, minimized) = ctx.input(|i| {
            (
                i.viewport().close_requested(),
                i.viewport().minimized.unwrap_or(false),
            )
        });
        let to_tray = self.settings.minimize_to_tray && self.tray.is_some();
        if close_req && !self.quitting {
            if to_tray {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                self.hidden = true;
            } else {
                self.quitting = true;
            }
        }
        if minimized && !self.prev_minimized && to_tray && !self.quitting {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.hidden = true;
        }
        self.prev_minimized = minimized;
    }

    fn sync_tray_and_title(&mut self, ctx: &Context) {
        let kind = match self.status.state {
            SessionState::Idle => TrayKind::Idle,
            SessionState::Running | SessionState::Suspended => TrayKind::Running,
            SessionState::Paused => TrayKind::Paused,
            _ => TrayKind::Awaiting,
        };
        let pending = self.unconfirmed.len();
        let mut title = self.state_text();
        if pending > 0 {
            title.push_str(&format!(" · 待确认 {pending} 条"));
        }
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
        }
        if let Some(t) = &self.tray {
            t.update(TrayState { kind, pending }, &title);
        }
    }

    // ---------- 自检截图 ----------

    fn drive_shot(&mut self, ctx: &Context) {
        if self.shot.is_none() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
        if self.shot.as_ref().is_some_and(|p| p.waiting) {
            return;
        }
        let Some(step) = self.shot.as_ref().and_then(|p| p.steps.get(p.idx).copied()) else {
            self.dbg("全部截图完成，退出");
            self.shot = None;
            self.quitting = true;
            self.tracker.shutdown();
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        match step {
            ShotStep::Page(p) => self.page = p,
            ShotStep::Decline => {
                self.dbg("弹窗：选择「不计入」");
                self.answer(false);
                if let Some(plan) = self.shot.as_mut() {
                    plan.idx += 1;
                    plan.since = None;
                }
                return;
            }
            ShotStep::Countdown => {
                if self.shot.as_ref().is_some_and(|p| p.since.is_none()) {
                    self.dbg("启动 2 秒倒计时");
                    if let Some(pid) = self.sel_project {
                        self.mode = Mode::CountDown;
                        self.active_duration = 2.0;
                        let _ = self.tracker.start_countdown(pid, 2.0);
                    }
                }
            }
            ShotStep::Popup => {}
        }
        let ready = match step {
            ShotStep::Popup => matches!(
                self.status.state,
                SessionState::AwaitingInterval
                    | SessionState::AwaitingStop
                    | SessionState::AwaitingResume
            ),
            ShotStep::Countdown => self.countdown_notice.is_some(),
            _ => true,
        };
        let Some(plan) = self.shot.as_mut() else { return };
        let since = *plan.since.get_or_insert_with(Instant::now);
        // 弹窗一步多停留几秒，便于外部抓取桌面截图（eframe 的立即视口不支持自身截图）
        let hold = match step {
            ShotStep::Popup | ShotStep::Countdown => Duration::from_secs(5),
            _ => Duration::from_millis(800),
        };
        if !ready || since.elapsed() < hold {
            return;
        }
        let path = plan.dir.join(format!("{:02}_{}.png", plan.idx, step.name()));
        plan.waiting = true;
        self.dbg(&format!("请求截图 {}", path.display()));
        let tx = self.tx.clone();
        ctx.request_screenshot(move |img| {
            save_png(&path, &img);
            let _ = tx.send(UiMsg::ShotDone);
        });
    }

    // ---------- 界面 ----------

    fn side_nav(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{CornerRadius, RichText, Sense, Stroke, Vec2};
        let p = theme::pal(ui);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::hover());
            let c = rect.center();
            ui.painter()
                .rect_filled(rect, CornerRadius::same(9), p.accent);
            let stroke = Stroke::new(2.0, p.on_accent);
            ui.painter().circle_stroke(c, 8.0, stroke);
            ui.painter()
                .line_segment([c, c + Vec2::new(0.0, -5.0)], stroke);
            ui.painter()
                .line_segment([c, c + Vec2::new(4.0, 2.5)], stroke);
            ui.add_space(4.0);
            ui.label(RichText::new("时间统计").size(16.5).strong().color(p.text));
        });
        ui.add_space(16.0);

        let pending = self.unconfirmed.len();
        for (page, icon, label) in [
            (Page::Timer, NavIcon::Timer, "计时"),
            (Page::Projects, NavIcon::Projects, "项目"),
            (Page::Overview, NavIcon::Overview, "总统计"),
            (Page::Settings, NavIcon::Settings, "设置"),
        ] {
            let selected = self.page == page;
            let badge = if page == Page::Projects && pending > 0 {
                Some(pending)
            } else {
                None
            };
            if theme::nav_item(ui, selected, icon, label, badge).clicked() {
                self.page = page;
            }
            ui.add_space(4.0);
        }

        ui.add_space(14.0);
        let (state_label, state_color) = match self.status.state {
            SessionState::Idle => ("空闲", p.muted),
            SessionState::Running => ("计时中", p.success),
            SessionState::Paused => ("已暂停", p.warn),
            SessionState::Suspended => ("休眠已暂停", p.warn),
            _ => ("待确认", p.warn),
        };
        let project_name = self
            .status
            .project_id
            .map(|id| self.project_name(id))
            .unwrap_or_default();
        theme::card(ui, |ui| {
            ui.label(RichText::new("当前状态").size(12.5).color(p.muted));
            ui.add_space(2.0);
            theme::chip(
                ui,
                state_label,
                state_color,
                theme::mix(p.surface, state_color, 0.18),
            );
            if !project_name.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new(project_name).strong());
            }
            if pending > 0 {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("待确认 {pending} 条"))
                        .size(12.5)
                        .color(p.warn),
                );
            }
        });
        ui.add_space(10.0);
        ui.label(
            RichText::new("同一时刻只计一个项目。\n只有确认过的时间才计入统计。")
                .size(12.0)
                .color(p.muted),
        );
    }

    fn notices(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Align, Layout, RichText};
        let p = theme::pal(ui);
        let pending = self.unconfirmed.len();
        if pending > 0 && self.page != Page::Projects {
            theme::card_outlined(ui, p.warn, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("有 {pending} 条未确认记录，尚未计入统计"))
                            .color(p.warn),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::mini_primary(ui, "去确认").clicked() {
                            self.page = Page::Projects;
                        }
                    });
                });
            });
            ui.add_space(8.0);
        }
        if let Some(text) = self.info.as_ref().map(|(t, _)| t.clone()) {
            theme::banner(ui, &text, p.success, || self.info = None);
            ui.add_space(6.0);
        }
        if let Some(note) = self.recovered_note.clone() {
            theme::banner(ui, &note, p.warn, || self.recovered_note = None);
            ui.add_space(6.0);
        }
        if let Some(err) = self.error.clone() {
            theme::banner(ui, &err, p.danger, || self.error = None);
            ui.add_space(6.0);
        }
    }

    fn confirm_info(&self) -> ConfirmInfo {
        let st = &self.status;
        let name = st
            .project_id
            .map(|id| self.project_name(id))
            .unwrap_or_default();
        let seg = util::fmt_dur(st.seg_elapsed);
        let (title, lines, accept, decline) = match st.state {
            SessionState::AwaitingStop => (
                "倒计时中途停止".to_string(),
                vec![
                    format!("项目：{name}"),
                    format!("已计时 {seg}，是否计入统计？"),
                ],
                "计入统计".to_string(),
                "不计入".to_string(),
            ),
            SessionState::AwaitingResume => (
                "系统休眠后恢复".to_string(),
                vec![
                    format!("项目：{name}"),
                    format!("休眠前已计时 {seg}（休眠期间不累计），是否计入并继续？"),
                ],
                "计入并继续".to_string(),
                "不计入".to_string(),
            ),
            _ => (
                "已到确认时间".to_string(),
                vec![
                    format!("项目：{name}"),
                    format!("本段已计时 {seg}，是否继续计时？"),
                ],
                "继续计时".to_string(),
                "停止计时".to_string(),
            ),
        };
        ConfirmInfo {
            title,
            lines,
            accept,
            decline,
            remaining: (st.deadline - util::now_wall()).max(0.0),
            timeout: self.settings.confirm_timeout.max(1.0),
        }
    }

    fn confirm_popup(&mut self, ctx: &Context) {
        if !self.popup_open {
            return;
        }
        let info = self.confirm_info();
        let focus = self.popup_focus;
        let mode = self.theme_mode;
        let (cw, ch) = (500.0, 340.0);
        let builder = ViewportBuilder::default()
            .with_title("需要确认")
            .with_inner_size([cw, ch])
            .with_resizable(false)
            .with_close_button(false)
            .with_always_on_top();
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("timetracker_confirm"),
            builder,
            |ui, _class| {
                use eframe::egui::{Align2, FontId, Margin, RichText, Sense, Vec2};
                let c = ui.ctx().clone();
                theme::install(&c, mode);
                if c.input(|i| i.viewport().close_requested()) {
                    c.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                if focus {
                    c.send_viewport_cmd(ViewportCommand::Focus);
                    c.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                        eframe::egui::UserAttentionType::Critical,
                    ));
                }
                let p = theme::pal(ui);
                eframe::egui::CentralPanel::default()
                    .frame(
                        eframe::egui::Frame::new()
                            .fill(p.bg)
                            .inner_margin(Margin::same(20)),
                    )
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon, _) =
                                ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::hover());
                            ui.painter().circle_filled(
                                icon.center(),
                                17.0,
                                theme::mix(p.surface, p.warn, 0.25),
                            );
                            ui.painter().text(
                                icon.center(),
                                Align2::CENTER_CENTER,
                                "!",
                                FontId::proportional(20.0),
                                p.warn,
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new(&info.title).size(20.0).strong());
                        });
                        ui.add_space(12.0);
                        theme::card(ui, |ui| {
                            for line in &info.lines {
                                ui.label(RichText::new(line).size(15.0));
                            }
                        });
                        ui.add_space(14.0);
                        let frac = (info.remaining / info.timeout).clamp(0.0, 1.0) as f32;
                        let bar_color = if frac > 0.3 { p.accent } else { p.danger };
                        let w = ui.available_width();
                        theme::bar(ui, frac, bar_color, w);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "剩余 {} 秒；超时未确认将停止计时并标为未确认",
                                info.remaining.ceil() as i64
                            ))
                            .size(12.5)
                            .color(p.muted),
                        );
                        ui.add_space(16.0);
                        let bw = (ui.available_width() - 10.0) / 2.0;
                        ui.horizontal(|ui| {
                            if theme::primary_button_w(ui, &info.accept, bw).clicked() {
                                self.answer(true);
                            }
                            if theme::secondary_button_w(ui, &info.decline, bw).clicked() {
                                self.answer(false);
                            }
                        });
                    });
                self.popup_focus = false;
            },
        );
    }

    fn countdown_popup(&mut self, ctx: &Context) {
        let Some((text, _)) = self.countdown_notice.clone() else {
            return;
        };
        let mode = self.theme_mode;
        let (cw, ch) = (460.0, 270.0);
        let builder = ViewportBuilder::default()
            .with_title("倒计时结束")
            .with_inner_size([cw, ch])
            .with_resizable(false)
            .with_close_button(false)
            .with_always_on_top();
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("timetracker_countdown"),
            builder,
            |ui, _class| {
                use eframe::egui::{Align2, FontId, Margin, RichText, Sense, Vec2};
                let c = ui.ctx().clone();
                theme::install(&c, mode);
                if c.input(|i| i.viewport().close_requested()) {
                    c.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                let p = theme::pal(ui);
                eframe::egui::CentralPanel::default()
                    .frame(
                        eframe::egui::Frame::new()
                            .fill(p.bg)
                            .inner_margin(Margin::same(20)),
                    )
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon, _) =
                                ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::hover());
                            ui.painter().circle_filled(
                                icon.center(),
                                17.0,
                                theme::mix(p.surface, p.success, 0.25),
                            );
                            ui.painter().text(
                                icon.center(),
                                Align2::CENTER_CENTER,
                                "✓",
                                FontId::proportional(18.0),
                                p.success,
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new("倒计时结束").size(20.0).strong());
                        });
                        ui.add_space(12.0);
                        theme::card(ui, |ui| {
                            ui.label(RichText::new(&text).size(15.0));
                        });
                        ui.add_space(16.0);
                        let bw = ui.available_width();
                        if theme::primary_button_w(ui, "知道了", bw).clicked() {
                            self.countdown_notice = None;
                        }
                    });
            },
        );
    }
}

impl eframe::App for GuiApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.rx.try_recv() {
            self.on_msg(msg, ctx);
        }
        if let Ok(st) = self.tracker.status() {
            self.status = st;
        }
        let state = self.status.state;
        let awaiting = matches!(
            state,
            SessionState::AwaitingInterval
                | SessionState::AwaitingStop
                | SessionState::AwaitingResume
        );

        if awaiting && !self.popup_open {
            self.popup_open = true;
            self.popup_focus = true;
            self.dbg("确认弹窗打开");
            self.show_window(ctx);
        } else if !awaiting && self.popup_open {
            self.popup_open = false;
        }
        if awaiting && self.hidden {
            self.show_window(ctx);
        }

        let notice_expired = self
            .countdown_notice
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until);
        if notice_expired {
            self.countdown_notice = None;
        }
        let info_expired = self
            .info
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until);
        if info_expired {
            self.info = None;
        }

        let want_ring =
            (awaiting || self.countdown_notice.is_some()) && self.settings.sound_enabled;
        if want_ring && !self.ringing {
            self.ringer
                .start_loop(&self.settings.sound_file, self.settings.volume as f32 / 100.0);
            self.ringing = true;
        } else if !want_ring && self.ringing {
            self.ringer.stop();
            self.ringing = false;
        }

        self.sync_tray_and_title(ctx);
        self.handle_window_events(ctx);
        self.drive_shot(ctx);

        if state != SessionState::Idle || self.countdown_notice.is_some() || self.shot.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        use eframe::egui::{Frame, Margin};
        let ctx = ui.ctx().clone();
        if self.theme_dirty {
            self.theme_dirty = false;
            theme::install(&ctx, self.theme_mode);
        }
        if self.page != self.last_page {
            if self.page == Page::Settings {
                self.draft = SettingsDraft::from_settings(&self.settings);
            }
            self.last_page = self.page;
        }

        let p = theme::pal(ui);
        eframe::egui::Panel::left("nav")
            .resizable(false)
            .exact_size(214.0)
            .frame(Frame::new().fill(p.surface).inner_margin(Margin {
                left: 12,
                right: 12,
                top: 14,
                bottom: 12,
            }))
            .show(ui, |ui| self.side_nav(ui));
        eframe::egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 22,
                right: 22,
                top: 18,
                bottom: 12,
            }))
            .show(ui, |ui| {
                eframe::egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.notices(ui);
                        match self.page {
                            Page::Timer => timer_page::show(self, ui),
                            Page::Projects => projects_page::show(self, ui),
                            Page::Overview => overview_page::show(self, ui),
                            Page::Settings => settings_page::show(self, ui),
                        }
                        ui.add_space(16.0);
                    });
            });

        self.confirm_popup(&ctx);
        self.countdown_popup(&ctx);
    }
}

impl Drop for GuiApp {
    fn drop(&mut self) {
        self.ringer.stop();
        self.tracker.shutdown();
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn prefs_path(data_dir: &Path) -> PathBuf {
    data_dir.join("ui_prefs.txt")
}

fn load_theme(data_dir: &Path) -> ThemeMode {
    std::fs::read_to_string(prefs_path(data_dir))
        .ok()
        .map(|s| ThemeMode::parse(s.trim()))
        .unwrap_or(ThemeMode::Dark)
}

fn save_theme(data_dir: &Path, mode: ThemeMode) {
    let _ = std::fs::write(prefs_path(data_dir), mode.as_str());
}

fn save_png(path: &Path, img: &eframe::egui::ColorImage) {
    let [w, h] = img.resolution();
    let Ok(file) = std::fs::File::create(path) else {
        return;
    };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    if let Ok(mut writer) = enc.write_header() {
        let _ = writer.write_image_data(img.as_raw());
    }
}
