//! 统计聚合：只统计已确认时间；未确认单独列出。
//! 时间桶按本地时区计算，周以周一为起点。

use chrono::{DateTime, Datelike, Local, TimeZone};

use crate::models::RecordStatus;
use crate::storage::Storage;
use crate::Result;

#[derive(Debug, Clone, Default)]
pub struct ProjectStats {
    pub project_id: i64,
    pub today: f64,
    pub week: f64,
    pub month: f64,
    pub total: f64,
    pub unconfirmed_seconds: f64,
    pub unconfirmed_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Overview {
    pub projects: Vec<ProjectStats>,
    pub today: f64,
    pub week: f64,
    pub month: f64,
    pub total: f64,
    pub unconfirmed_seconds: f64,
    pub unconfirmed_count: usize,
}

fn local_ts(now_w: f64) -> DateTime<Local> {
    Local
        .timestamp_opt(now_w as i64, 0)
        .single()
        .unwrap_or_else(Local::now)
}

/// 本地当日 00:00 的 Unix 秒。
pub fn day_start(now: DateTime<Local>) -> f64 {
    now.date_naive()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .earliest()
        .map(|d| d.timestamp() as f64)
        .unwrap_or(now.timestamp() as f64)
}

/// 本周周一 00:00 的 Unix 秒。
pub fn week_start(now: DateTime<Local>) -> f64 {
    let days = now.weekday().num_days_from_monday() as i64;
    day_start(now - chrono::Duration::days(days))
}

/// 本月 1 日 00:00 的 Unix 秒。
pub fn month_start(now: DateTime<Local>) -> f64 {
    now.date_naive()
        .with_day(1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .earliest()
        .map(|d| d.timestamp() as f64)
        .unwrap_or(now.timestamp() as f64)
}

pub fn project_stats(st: &Storage, project_id: i64, now_w: f64) -> Result<ProjectStats> {
    let now = local_ts(now_w);
    let (d, w, m) = (day_start(now), week_start(now), month_start(now));
    let confirmed = st.list_records(Some(project_id), Some(RecordStatus::Confirmed))?;
    let unconfirmed = st.list_records(Some(project_id), Some(RecordStatus::Unconfirmed))?;
    let mut s = ProjectStats { project_id, ..Default::default() };
    for r in &confirmed {
        s.total += r.duration;
        if r.start_time >= d {
            s.today += r.duration;
        }
        if r.start_time >= w {
            s.week += r.duration;
        }
        if r.start_time >= m {
            s.month += r.duration;
        }
    }
    for r in &unconfirmed {
        s.unconfirmed_seconds += r.duration;
    }
    s.unconfirmed_count = unconfirmed.len();
    Ok(s)
}

/// 总统计：只统计未删除的项目。已删除项目（即使归档保留了历史记录）不再计入任何统计。
pub fn overview(st: &Storage, now_w: f64) -> Result<Overview> {
    let projects = st.list_projects(false)?;
    let mut ov = Overview::default();
    for p in projects {
        let ps = project_stats(st, p.id, now_w)?;
        ov.today += ps.today;
        ov.week += ps.week;
        ov.month += ps.month;
        ov.total += ps.total;
        ov.unconfirmed_seconds += ps.unconfirmed_seconds;
        ov.unconfirmed_count += ps.unconfirmed_count;
        ov.projects.push(ps);
    }
    Ok(ov)
}