//! timetracker-bridge —— 给 Electron 前端用的无界面桥接进程。
//!
//! 协议：stdin 逐行收「制表符分隔」的命令（`id\tcmd\targ1\targ2...`），
//! stdout 逐行输出 JSON：
//! - `{"type":"response","id":N,"ok":true,"data":...}` / `{"type":"response","id":N,"ok":false,"error":"..."}`
//! - `{"type":"event","event":{...}}`   核心事件（确认请求、倒计时结束、停止、恢复等）
//! - `{"type":"status","status":{...}}` 每 250ms 推送一次的会话状态快照
//!
//! 用法：timetracker-bridge [--db <路径>]

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use timetracker::{
    Clock, Event, EventKind, Mode, Project, RecordStatus, SessionStatus, Settings, SystemClock,
    TimeRecord, TimeTracker,
};

type Out = Arc<Mutex<std::io::BufWriter<std::io::Stdout>>>;

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn js(s: &str) -> String {
    format!("\"{}\"", esc(s))
}

fn num(v: f64) -> String {
    if v.is_finite() {
        let s = format!("{:.3}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        if s.is_empty() || s == "-0" { "0".into() } else { s }
    } else {
        "0".into()
    }
}

fn opt_num(v: Option<f64>) -> String {
    v.map(num).unwrap_or_else(|| "null".into())
}

fn opt_i64(v: Option<i64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "null".into())
}

fn opt_str(v: &Option<String>) -> String {
    v.as_deref().map(js).unwrap_or_else(|| "null".into())
}

fn project_json(p: &Project) -> String {
    format!(
        "{{\"id\":{},\"name\":{},\"note\":{},\"color\":{},\"created_at\":{},\"deleted\":{}}}",
        p.id,
        js(&p.name),
        js(&p.note),
        js(&p.color),
        num(p.created_at),
        p.deleted
    )
}

fn record_json(r: &TimeRecord) -> String {
    format!(
        "{{\"id\":{},\"project_id\":{},\"mode\":{},\"start_time\":{},\"end_time\":{},\"duration\":{},\"status\":{},\"source\":{},\"created_at\":{},\"confirmed_at\":{}}}",
        r.id,
        r.project_id,
        js(r.mode.as_str()),
        num(r.start_time),
        num(r.end_time),
        num(r.duration),
        js(r.status.as_str()),
        js(&r.source),
        num(r.created_at),
        opt_num(r.confirmed_at)
    )
}

fn settings_json(s: &Settings) -> String {
    format!(
        "{{\"confirm_interval\":{},\"confirm_timeout\":{},\"suspend_gap\":{},\"sound_enabled\":{},\"sound_file\":{},\"volume\":{},\"auto_start\":{},\"minimize_to_tray\":{}}}",
        num(s.confirm_interval),
        num(s.confirm_timeout),
        num(s.suspend_gap),
        s.sound_enabled,
        js(&s.sound_file),
        s.volume,
        s.auto_start,
        s.minimize_to_tray
    )
}

fn status_json(st: &SessionStatus) -> String {
    format!(
        "{{\"state\":{},\"project_id\":{},\"mode\":{},\"seg_elapsed\":{},\"total_elapsed\":{},\"remaining\":{},\"deadline\":{}}}",
        js(st.state.as_str()),
        opt_i64(st.project_id),
        js(st.mode.as_str()),
        num(st.seg_elapsed),
        num(st.total_elapsed),
        num(st.remaining),
        num(st.deadline)
    )
}

fn event_json(ev: &Event) -> String {
    let kind = match ev.kind {
        EventKind::SessionStarted => "session_started",
        EventKind::Tick => "tick",
        EventKind::Paused => "paused",
        EventKind::Resumed => "resumed",
        EventKind::ConfirmationRequired => "confirmation_required",
        EventKind::StopConfirmationRequired => "stop_confirmation_required",
        EventKind::ResumeConfirmationRequired => "resume_confirmation_required",
        EventKind::CountdownFinished => "countdown_finished",
        EventKind::SessionStopped => "session_stopped",
        EventKind::RecordChanged => "record_changed",
        EventKind::Recovered => "recovered",
    };
    format!(
        "{{\"kind\":{},\"project_id\":{},\"seg_elapsed\":{},\"total_elapsed\":{},\"remaining\":{},\"deadline\":{},\"record_id\":{},\"reason\":{},\"pending_count\":{}}}",
        js(kind),
        opt_i64(ev.project_id),
        num(ev.seg_elapsed),
        num(ev.total_elapsed),
        num(ev.remaining),
        num(ev.deadline),
        opt_i64(ev.record_id),
        js(&ev.reason),
        ev.pending_count
    )
}

fn emit_line(out: &Out, line: &str) {
    if let Ok(mut w) = out.lock() {
        let _ = writeln!(w, "{line}");
        let _ = w.flush();
    }
}

fn default_db_path() -> PathBuf {
    if let Ok(p) = std::env::var("TIMETRACKER_DB") {
        return PathBuf::from(p);
    }
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("TimeTracker").join("timetracker.db")
}

fn main() {
    let mut db: Option<PathBuf> = None;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if a == "--db" {
            db = it.next().map(PathBuf::from);
        }
    }
    let db = db.unwrap_or_else(default_db_path);
    if let Some(dir) = db.parent() {
        let _ = std::fs::create_dir_all(dir);
    }

    let out: Out = Arc::new(Mutex::new(std::io::BufWriter::new(std::io::stdout())));
    let emit_out = Arc::clone(&out);
    let emit = Box::new(move |ev: Event| {
        emit_line(
            &emit_out,
            &format!("{{\"type\":\"event\",\"event\":{}}}", event_json(&ev)),
        );
    });

    let tracker = match TimeTracker::new(&db, Arc::new(timetracker::SystemClock::new()), emit) {
        Ok(t) => Arc::new(t),
        Err(e) => {
            emit_line(
                &out,
                &format!("{{\"type\":\"fatal\",\"error\":{}}}", js(&e)),
            );
            std::process::exit(1);
        }
    };
    tracker.start_loop();

    // 状态推送线程：每 250ms 一条 status。
    {
        let tracker = Arc::clone(&tracker);
        let out = Arc::clone(&out);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(250));
            if let Ok(st) = tracker.status() {
                emit_line(
                    &out,
                    &format!("{{\"type\":\"status\",\"status\":{}}}", status_json(&st)),
                );
            }
        });
    }

    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let id = parts.first().copied().unwrap_or("0").to_string();
        let cmd = parts.get(1).copied().unwrap_or("");
        let args: Vec<&str> = parts.iter().skip(2).copied().collect();
        let arg = |i: usize| -> &str { args.get(i).copied().unwrap_or("") };

        let res: Result<String, String> = (|| match cmd {
            "status" => tracker.status().map(|s| status_json(&s)),
            "projects" => tracker
                .list_projects()
                .map(|v| format!("[{}]", v.iter().map(project_json).collect::<Vec<_>>().join(","))),
            "projects_all" => tracker
                .storage()
                .list_projects(true)
                .map(|v| format!("[{}]", v.iter().map(project_json).collect::<Vec<_>>().join(","))),
            "records" => {
                let pid = if arg(0).is_empty() || arg(0) == "all" {
                    None
                } else {
                    Some(arg(0).parse::<i64>().map_err(|e| e.to_string())?)
                };
                let status = match arg(1) {
                    "confirmed" => Some(RecordStatus::Confirmed),
                    "unconfirmed" => Some(RecordStatus::Unconfirmed),
                    _ => None,
                };
                tracker.list_records(pid, status).map(|v| {
                    format!("[{}]", v.iter().map(record_json).collect::<Vec<_>>().join(","))
                })
            }
            "add_project" => tracker
                .add_project(arg(0), arg(1), arg(2))
                .map(|p| project_json(&p)),
            "rename_project" => tracker
                .rename_project(arg(0).parse().map_err(|e: std::num::ParseIntError| e.to_string())?, arg(1))
                .map(|_| "null".into()),
            "delete_project" => tracker
                .delete_project(
                    arg(0).parse().map_err(|e: std::num::ParseIntError| e.to_string())?,
                    arg(1) == "1",
                )
                .map(|_| "null".into()),
            "start_countup" => {
                let pid = arg(0).parse::<i64>().map_err(|e| e.to_string())?;
                let interval = if arg(1).is_empty() {
                    None
                } else {
                    Some(arg(1).parse::<f64>().map_err(|e| e.to_string())?)
                };
                tracker.start_countup(pid, interval).map(|_| "null".into())
            }
            "start_countdown" => {
                let pid = arg(0).parse::<i64>().map_err(|e| e.to_string())?;
                let secs = arg(1).parse::<f64>().map_err(|e| e.to_string())?;
                tracker.start_countdown(pid, secs).map(|_| "null".into())
            }
            "pause" => tracker.pause().map(|_| "null".into()),
            "resume" => tracker.resume().map(|_| "null".into()),
            "stop" => tracker.stop().map(|_| "null".into()),
            "confirm" => tracker.confirm(arg(0) == "1").map(|_| "null".into()),
            "confirm_record" => {
                let rid = arg(0).parse::<i64>().map_err(|e| e.to_string())?;
                tracker.confirm_record(rid).map(|_| "null".into())
            }
            "discard_record" => {
                let rid = arg(0).parse::<i64>().map_err(|e| e.to_string())?;
                tracker.discard_record(rid).map(|_| "null".into())
            }
            "overview" => tracker.overview().map(|ov| {
                let ps: Vec<String> = ov
                    .projects
                    .iter()
                    .map(|s| {
                        format!(
                            "{{\"project_id\":{},\"today\":{},\"week\":{},\"month\":{},\"total\":{},\"unconfirmed_seconds\":{},\"unconfirmed_count\":{}}}",
                            s.project_id,
                            num(s.today),
                            num(s.week),
                            num(s.month),
                            num(s.total),
                            num(s.unconfirmed_seconds),
                            s.unconfirmed_count
                        )
                    })
                    .collect();
                format!(
                    "{{\"today\":{},\"week\":{},\"month\":{},\"total\":{},\"unconfirmed_seconds\":{},\"unconfirmed_count\":{},\"projects\":[{}]}}",
                    num(ov.today),
                    num(ov.week),
                    num(ov.month),
                    num(ov.total),
                    num(ov.unconfirmed_seconds),
                    ov.unconfirmed_count,
                    ps.join(",")
                )
            }),
            "settings" => tracker.settings().map(|s| settings_json(&s)),
            "update_settings" => (|| -> Result<String, String> {
                let bool_at = |i: usize| arg(i) == "1" || arg(i) == "true";
                let s = Settings {
                    confirm_interval: arg(0).parse::<f64>().map_err(|e| e.to_string())?,
                    confirm_timeout: arg(1).parse::<f64>().map_err(|e| e.to_string())?,
                    suspend_gap: arg(2).parse::<f64>().map_err(|e| e.to_string())?,
                    sound_enabled: bool_at(3),
                    sound_file: arg(4).to_string(),
                    volume: arg(5).parse::<u32>().map_err(|e| e.to_string())?,
                    auto_start: bool_at(6),
                    minimize_to_tray: bool_at(7),
                };
                tracker.update_settings(&s)?;
                Ok("null".into())
            })(),
            "info" => {
                let data_dir = db
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                Ok(format!(
                    "{{\"db_path\":{},\"data_dir\":{}}}",
                    js(&db.display().to_string()),
                    js(&data_dir)
                ))
            }
            // 仅用于演示 / 自检截图：库里没有任何记录时写入演示项目与记录。
            "seed_demo" => (|| -> Result<String, String> {
                let existing = tracker.list_records(None, None)?;
                if !existing.is_empty() {
                    return Ok("null".into());
                }
                let mut ps = tracker.list_projects()?;
                if ps.is_empty() {
                    ps = vec![
                        tracker.add_project("论文写作", "第三章 · 实验与结果", "#7c8cff")?,
                        tracker.add_project("英语学习", "精读 + 听力训练", "#5ad8ff")?,
                        tracker.add_project("健身训练", "力量训练 · 三分化", "#ff6ea9")?,
                    ];
                }
                let now = SystemClock::new().wall();
                let st = tracker.storage();
                let mut seed =
                    |pid: i64, mode: Mode, ago: f64, dur: f64, status: RecordStatus, source: &str| -> Result<(), String> {
                        let end = now - ago;
                        let start = end - dur;
                        st.insert_record(pid, mode, start, end, dur, status, source, now)?;
                        Ok(())
                    };
                let a = ps[0].id;
                let b = ps[1].id;
                let c = ps[2].id;
                // 今日
                seed(a, Mode::CountUp, 5400.0, 1500.0, RecordStatus::Confirmed, "interval")?;
                seed(a, Mode::CountUp, 3000.0, 1500.0, RecordStatus::Confirmed, "interval")?;
                seed(a, Mode::CountUp, 600.0, 900.0, RecordStatus::Confirmed, "interval")?;
                seed(b, Mode::CountUp, 4200.0, 1200.0, RecordStatus::Confirmed, "interval")?;
                seed(b, Mode::CountDown, 1800.0, 1200.0, RecordStatus::Confirmed, "countdown_finish")?;
                // 本周 / 本月 / 更早
                seed(a, Mode::CountUp, 90000.0, 1800.0, RecordStatus::Confirmed, "interval")?;
                seed(a, Mode::CountUp, 176400.0, 2400.0, RecordStatus::Confirmed, "manual_stop")?;
                seed(a, Mode::CountUp, 691200.0, 3600.0, RecordStatus::Confirmed, "interval")?;
                seed(a, Mode::CountUp, 864000.0, 2700.0, RecordStatus::Confirmed, "interval")?;
                seed(a, Mode::CountUp, 1728000.0, 5400.0, RecordStatus::Confirmed, "interval")?;
                seed(a, Mode::CountUp, 3888000.0, 3600.0, RecordStatus::Confirmed, "interval")?;
                seed(b, Mode::CountUp, 259200.0, 1800.0, RecordStatus::Confirmed, "interval")?;
                seed(b, Mode::CountUp, 345600.0, 1500.0, RecordStatus::Confirmed, "manual_stop")?;
                seed(b, Mode::CountUp, 1209600.0, 2100.0, RecordStatus::Confirmed, "interval")?;
                seed(c, Mode::CountUp, 172800.0, 2400.0, RecordStatus::Confirmed, "interval")?;
                seed(c, Mode::CountDown, 604800.0, 1500.0, RecordStatus::Confirmed, "countdown_finish")?;
                seed(c, Mode::CountUp, 1036800.0, 1800.0, RecordStatus::Confirmed, "manual_stop")?;
                // 未确认（显示在「项目」页待确认列表）
                seed(a, Mode::CountUp, 300.0, 300.0, RecordStatus::Unconfirmed, "interval")?;
                seed(b, Mode::CountUp, 5400.0, 420.0, RecordStatus::Unconfirmed, "timeout")?;
                Ok("null".into())
            })(),
            "shutdown" => {
                emit_line(
                    &out,
                    &format!("{{\"type\":\"response\",\"id\":{id},\"ok\":true,\"data\":null}}"),
                );
                tracker.shutdown();
                std::process::exit(0);
            }
            other => Err(format!("未知命令：{other}")),
        })();

        let resp = match res {
            Ok(data) => format!("{{\"type\":\"response\",\"id\":{id},\"ok\":true,\"data\":{data}}}"),
            Err(e) => format!(
                "{{\"type\":\"response\",\"id\":{id},\"ok\":false,\"error\":{}}}",
                js(&e)
            ),
        };
        emit_line(&out, &resp);
    }

    tracker.shutdown();
}