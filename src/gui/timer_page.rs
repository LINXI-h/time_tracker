//! 菜单第 1 项：单纯的时钟计时（当前项目）。

use eframe::egui::{self, Align2, FontFamily, FontId, RichText, Sense, Vec2};
use timetracker::{Mode, SessionState};

use super::{theme, util, GuiApp, Page};

pub fn show(app: &mut GuiApp, ui: &mut egui::Ui) {
    let p = theme::pal(ui);
    let st = app.status.clone();
    let idle = st.state == SessionState::Idle;
    let running = st.state == SessionState::Running;
    let paused = st.state == SessionState::Paused;
    let awaiting = matches!(
        st.state,
        SessionState::AwaitingInterval
            | SessionState::AwaitingStop
            | SessionState::AwaitingResume
    );
    let mode = if idle { app.mode } else { st.mode };

    theme::page_header(
        ui,
        "计时",
        "选择项目开始正计时或倒计时；只有经你确认的时间才计入统计。",
    );

    if app.projects.is_empty() {
        theme::card(ui, |ui| {
            ui.label("还没有项目，先添加一个吧。");
            ui.add_space(6.0);
            if theme::primary_button(ui, "去添加项目").clicked() {
                app.page = Page::Projects;
            }
        });
        return;
    }

    theme::card(ui, |ui| {
        // 项目 + 模式 + 状态
        ui.horizontal(|ui| {
            ui.label(RichText::new("项目").color(p.muted));
            let cur = app
                .sel_project
                .map(|id| app.project_name(id))
                .unwrap_or_default();
            let projects = app.projects.clone();
            ui.add_enabled_ui(idle, |ui| {
                egui::ComboBox::from_id_salt("timer_project")
                    .selected_text(cur)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for pr in &projects {
                            ui.selectable_value(&mut app.sel_project, Some(pr.id), &pr.name);
                        }
                    });
            });
            ui.add_space(10.0);
            ui.label(RichText::new("模式").color(p.muted));
            ui.add_enabled_ui(idle, |ui| {
                for (m, label) in [(Mode::CountUp, "正计时"), (Mode::CountDown, "倒计时")] {
                    let resp = if app.mode == m {
                        theme::primary_button(ui, label)
                    } else {
                        theme::secondary_button(ui, label)
                    };
                    if resp.clicked() {
                        app.mode = m;
                    }
                }
            });
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let (label, color) = match st.state {
                        SessionState::Idle => ("空闲", p.muted),
                        SessionState::Running => ("计时中", p.success),
                        SessionState::Paused => ("已暂停", p.muted),
                        SessionState::Suspended => ("系统休眠中", p.warn),
                        _ => ("待确认", p.warn),
                    };
                    theme::chip(ui, label, color, theme::mix(p.surface, color, 0.18));
                },
            );
        });

        // 间隔 / 倒计时时长
        ui.horizontal(|ui| {
            if mode == Mode::CountDown {
                ui.label(RichText::new("倒计时时长").color(p.muted));
                ui.add_enabled_ui(idle, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut app.cd_h)
                            .range(0..=99)
                            .suffix(" 时"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut app.cd_m)
                            .range(0..=59)
                            .suffix(" 分"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut app.cd_s)
                            .range(0..=59)
                            .suffix(" 秒"),
                    );
                });
                ui.label(
                    RichText::new("归零后响铃并自动计入统计")
                        .size(12.5)
                        .color(p.muted),
                );
            } else {
                ui.label(RichText::new("确认间隔").color(p.muted));
                ui.add_enabled_ui(idle, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut app.interval_min)
                            .range(1.0..=600.0)
                            .speed(1.0)
                            .suffix(" 分钟"),
                    );
                });
                ui.label(
                    RichText::new("到点响铃并弹窗确认；默认值可在「设置」里改")
                        .size(12.5)
                        .color(p.muted),
                );
            }
        });

        // 环形进度 + 大时钟
        ui.add_space(10.0);
        let (big, caption, frac) = if mode == Mode::CountDown {
            let total = app.active_duration.max(1.0);
            (
                util::fmt_hms(st.remaining),
                format!(
                    "已用 {} / 总 {}",
                    util::fmt_hms(st.total_elapsed),
                    util::fmt_hms(total)
                ),
                (st.total_elapsed / total).clamp(0.0, 1.0),
            )
        } else {
            let interval = app.active_interval.max(1.0);
            (
                util::fmt_hms(st.total_elapsed),
                format!(
                    "本段 {} / 间隔 {}",
                    util::fmt_hms(st.seg_elapsed),
                    util::fmt_hms(interval)
                ),
                (st.seg_elapsed / interval).clamp(0.0, 1.0),
            )
        };
        let ring_color = if awaiting {
            p.warn
        } else if paused {
            p.muted
        } else {
            p.accent
        };
        ui.vertical_centered(|ui| {
            let size = 208.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
            let c = rect.center();
            theme::ring_progress(
                ui,
                c,
                size / 2.0 - 12.0,
                frac as f32,
                p.surface_alt,
                ring_color,
                9.0,
            );
            ui.painter().text(
                c + Vec2::new(0.0, -8.0),
                Align2::CENTER_CENTER,
                &big,
                FontId::new(34.0, FontFamily::Monospace),
                p.text,
            );
            ui.painter().text(
                c + Vec2::new(0.0, 26.0),
                Align2::CENTER_CENTER,
                &caption,
                FontId::proportional(12.5),
                p.muted,
            );
        });

        // 操作按钮（整体居中、等宽）
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            let bw = 136.0;
            let n = if idle { 1.0 } else { 2.0 };
            let total = n * bw + (n - 1.0) * 10.0;
            theme::centered_group(ui, total, 40.0, |ui| {
                if idle {
                    if theme::primary_button_w(ui, "开始计时", bw).clicked() {
                        app.start();
                    }
                } else if running {
                    if theme::secondary_button_w(ui, "暂停", bw).clicked() {
                        app.pause();
                    }
                    if theme::danger_button_w(ui, "停止", bw).clicked() {
                        app.stop();
                    }
                } else if paused {
                    if theme::primary_button_w(ui, "继续", bw).clicked() {
                        app.resume();
                    }
                    if theme::danger_button_w(ui, "停止", bw).clicked() {
                        app.stop();
                    }
                }
            });
        });
    });

    // 错过弹窗时的主窗口确认面板
    if awaiting {
        ui.add_space(10.0);
        let remaining = (st.deadline - util::now_wall()).max(0.0);
        theme::card_outlined(ui, p.warn, |ui| {
            ui.horizontal(|ui| {
                ui.strong("待确认");
                theme::chip(
                    ui,
                    &format!("剩余 {} 秒", remaining.ceil() as i64),
                    p.warn,
                    theme::mix(p.surface, p.warn, 0.16),
                );
            });
            ui.add_space(2.0);
            ui.label(match st.state {
                SessionState::AwaitingStop => format!(
                    "倒计时中途停止，已计时 {}，是否计入统计？",
                    util::fmt_dur(st.seg_elapsed)
                ),
                SessionState::AwaitingResume => format!(
                    "休眠前已计时 {}（休眠期间不累计），是否计入并继续？",
                    util::fmt_dur(st.seg_elapsed)
                ),
                _ => format!("本段已计时 {}，是否继续计时？", util::fmt_dur(st.seg_elapsed)),
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "继续 / 计入").clicked() {
                    app.answer(true);
                }
                if theme::danger_button(ui, "停止 / 不计入").clicked() {
                    app.answer(false);
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("弹窗未确认超过时限会自动停止，并标为未确认。")
                    .size(12.5)
                    .color(p.muted),
            );
        });
    }

    ui.add_space(10.0);
    ui.label(
        RichText::new(
            "同一时刻只能计一个项目；暂停与休眠期间不累计。未确认的时间可在「项目」页补确认或丢弃。",
        )
        .size(12.5)
        .color(p.muted),
    );
}
