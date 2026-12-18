//! 小工具：时长 / 时间格式化、颜色解析。

use chrono::{Local, TimeZone};
use eframe::egui::Color32;

/// 项目可选颜色。
pub const PALETTE: [&str; 8] = [
    "#4C8DF6", "#F2994A", "#27AE60", "#EB5757", "#9B51E0", "#2D9CDB", "#F2C94C", "#56CCF2",
];

/// 秒 → `HH:MM:SS`。
pub fn fmt_hms(secs: f64) -> String {
    let s = secs.max(0.0).round() as i64;
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

/// 秒 → 人类可读（`1小时05分` / `5分03秒` / `12秒`）。
pub fn fmt_dur(secs: f64) -> String {
    let s = secs.max(0.0).round() as i64;
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}小时{m:02}分")
    } else if m > 0 {
        format!("{m}分{sec:02}秒")
    } else {
        format!("{sec}秒")
    }
}

/// Unix 秒 → `MM-DD HH:MM`。
pub fn fmt_time(ts: f64) -> String {
    Local
        .timestamp_opt(ts as i64, 0)
        .single()
        .map(|d| d.format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "-".to_string())
}

/// Unix 秒 → `YYYY-MM-DD HH:MM:SS`。
pub fn fmt_time_full(ts: f64) -> String {
    Local
        .timestamp_opt(ts as i64, 0)
        .single()
        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "-".to_string())
}

/// Unix 秒 → `YYYYMMDD_HHMMSS`（文件名用）。
pub fn fmt_stamp(ts: f64) -> String {
    Local
        .timestamp_opt(ts as i64, 0)
        .single()
        .map(|d| d.format("%Y%m%d_%H%M%S").to_string())
        .unwrap_or_else(|| "export".to_string())
}

/// `#RRGGBB` → [`Color32`]，解析失败返回灰色。
pub fn parse_color(hex: &str) -> Color32 {
    let h = hex.trim_start_matches('#');
    if h.len() == 6 {
        let r = u8::from_str_radix(&h[0..2], 16);
        let g = u8::from_str_radix(&h[2..4], 16);
        let b = u8::from_str_radix(&h[4..6], 16);
        if let (Ok(r), Ok(g), Ok(b)) = (r, g, b) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_gray(140)
}

/// 当前墙钟（Unix 秒）。
pub fn now_wall() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// 记录来源 → 中文说明。
pub fn source_text(src: &str) -> &'static str {
    match src {
        "interval" => "周期确认",
        "manual_stop" => "手动停止",
        "countdown_finish" => "倒计时完成",
        "stop_confirm" => "中途停止确认",
        "sleep" => "休眠恢复",
        "recovery" => "异常退出恢复",
        "timeout" => "确认超时",
        "declined" => "未确认停止",
        _ => "其他",
    }
}
