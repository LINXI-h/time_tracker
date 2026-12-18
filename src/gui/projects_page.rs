//! 菜单第 2 项：所有项目集合 + 未确认记录的补确认 / 丢弃。

use eframe::egui::{self, RichText, Vec2};
use timetracker::RecordStatus;

use super::{theme, util, GuiApp, Page};

pub fn show(app: &mut GuiApp, ui: &mut egui::Ui) {
    let p = theme::pal(ui);
    theme::page_header(
        ui,
        "项目",
        "管理所有项目；未确认的记录集中在这里补确认或丢弃。",
    );

    // ---------- 新增项目 ----------
    theme::card(ui, |ui| {
        theme::section_title(ui, "新增项目");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.new_name)
                    .hint_text("项目名称")
                    .desired_width(200.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut app.new_note)
                    .hint_text("备注（可选）")
                    .desired_width(220.0),
            );
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("颜色").size(12.5).color(p.muted));
            for c in util::PALETTE {
                let selected = app.new_color == c;
                let btn = egui::Button::new("  ")
                    .fill(util::parse_color(c))
                    .min_size(Vec2::new(22.0, 22.0))
                    .corner_radius(6.0)
                    .stroke(if selected {
                        egui::Stroke::new(2.0, p.text)
                    } else {
                        egui::Stroke::NONE
                    });
                if ui.add(btn).clicked() {
                    app.new_color = c.to_string();
                }
            }
            ui.add_space(8.0);
            if theme::primary_button(ui, "添加项目").clicked() {
                app.add_project();
            }
        });
    });
    ui.add_space(10.0);

    // ---------- 项目列表 ----------
    let projects = app.projects.clone();
    theme::card(ui, |ui| {
        theme::section_title(ui, "全部项目");
        ui.add_space(6.0);
        if projects.is_empty() {
            ui.label(RichText::new("还没有项目。").color(p.muted));
            return;
        }
        // 列宽：名称列自适应，其余定宽
        let (w_today, w_week, w_total, w_unconf, w_ops) = (58.0, 58.0, 72.0, 64.0, 204.0);
        let name_w = (ui.available_width()
            - 24.0
            - w_today
            - w_week
            - w_total
            - w_unconf
            - w_ops
            - 50.0)
            .max(110.0);

        theme::header_row(ui, |ui| {
            ui.horizontal(|ui| {
                theme::col(ui, name_w, |ui| {
                    ui.label(RichText::new("项目").size(12.5).color(p.muted));
                });
                theme::col(ui, w_today, |ui| {
                    ui.label(RichText::new("今日").size(12.5).color(p.muted));
                });
                theme::col(ui, w_week, |ui| {
                    ui.label(RichText::new("本周").size(12.5).color(p.muted));
                });
                theme::col(ui, w_total, |ui| {
                    ui.label(RichText::new("累计").size(12.5).color(p.muted));
                });
                theme::col(ui, w_unconf, |ui| {
                    ui.label(RichText::new("未确认").size(12.5).color(p.muted));
                });
                theme::col_right(ui, w_ops, |ui| {
                    ui.label(RichText::new("操作").size(12.5).color(p.muted));
                });
            });
        });
        ui.add_space(4.0);
        for pr in &projects {
            theme::row(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::col(ui, name_w, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(10.0, 10.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().circle_filled(
                                rect.center(),
                                5.0,
                                util::parse_color(&pr.color),
                            );
                            if app.rename_id == Some(pr.id) {
                                ui.add(
                                    egui::TextEdit::singleline(&mut app.rename_text)
                                        .desired_width(name_w - 30.0),
                                );
                            } else {
                                ui.label(RichText::new(&pr.name).strong());
                                if !pr.note.is_empty() {
                                    ui.label(
                                        RichText::new(&pr.note).size(12.5).color(p.muted),
                                    );
                                }
                            }
                        });
                    });
                    let s = app.stats_of(pr.id);
                    theme::col(ui, w_today, |ui| {
                        ui.label(util::fmt_dur(s.today));
                    });
                    theme::col(ui, w_week, |ui| {
                        ui.label(util::fmt_dur(s.week));
                    });
                    theme::col(ui, w_total, |ui| {
                        ui.label(RichText::new(util::fmt_dur(s.total)).strong());
                    });
                    theme::col(ui, w_unconf, |ui| {
                        if s.unconfirmed_count > 0 {
                            theme::chip(
                                ui,
                                &format!("{} 条", s.unconfirmed_count),
                                p.warn,
                                theme::mix(p.surface, p.warn, 0.18),
                            );
                        } else {
                            ui.label(RichText::new("—").color(p.muted));
                        }
                    });
                    theme::col_right(ui, w_ops, |ui| {
                        if app.rename_id == Some(pr.id) {
                            if theme::mini_primary(ui, "保存").clicked() {
                                app.rename_project(pr.id);
                            }
                            if theme::mini_button(ui, "取消").clicked() {
                                app.rename_id = None;
                            }
                        } else {
                            if theme::mini_button(ui, "删除").clicked() {
                                app.delete_id = Some(pr.id);
                            }
                            if theme::mini_button(ui, "重命名").clicked() {
                                app.rename_id = Some(pr.id);
                                app.rename_text = pr.name.clone();
                            }
                            if theme::mini_primary(ui, "去计时").clicked() {
                                app.sel_project = Some(pr.id);
                                app.page = Page::Timer;
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    });
    ui.add_space(10.0);

    // ---------- 待确认 ----------
    let pending = app.unconfirmed.clone();
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            theme::section_title(ui, "待确认");
            theme::chip(
                ui,
                &format!("{} 条", pending.len()),
                if pending.is_empty() { p.muted } else { p.warn },
                if pending.is_empty() {
                    p.surface_alt
                } else {
                    theme::mix(p.surface, p.warn, 0.18)
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !pending.is_empty() {
                    if theme::mini_button(ui, "全部丢弃").clicked() {
                        app.discard_all();
                    }
                    if theme::mini_primary(ui, "全部计入统计").clicked() {
                        app.confirm_all();
                    }
                }
            });
        });
        ui.label(
            RichText::new("未确认的时间不计入统计；确认后才归入统计，也可以直接丢弃。")
                .size(12.5)
                .color(p.muted),
        );
        ui.add_space(6.0);
        if pending.is_empty() {
            ui.label(RichText::new("没有待确认的记录。").color(p.muted));
        }
        let (w_time, w_dur, w_src, w_ops) = (176.0, 70.0, 96.0, 176.0);
        let name_w =
            (ui.available_width() - 24.0 - w_time - w_dur - w_src - w_ops - 40.0).max(110.0);
        for r in &pending {
            theme::row(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::col(ui, name_w, |ui| {
                        ui.label(RichText::new(app.project_name(r.project_id)).strong());
                    });
                    theme::col(ui, w_time, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} → {}",
                                util::fmt_time(r.start_time),
                                util::fmt_time(r.end_time)
                            ))
                            .color(p.muted),
                        );
                    });
                    theme::col(ui, w_dur, |ui| {
                        ui.label(util::fmt_dur(r.duration));
                    });
                    theme::col(ui, w_src, |ui| {
                        theme::chip(ui, util::source_text(&r.source), p.muted, p.surface);
                    });
                    theme::col_right(ui, w_ops, |ui| {
                        if theme::mini_danger(ui, "丢弃").clicked() {
                            app.discard_record(r.id);
                        }
                        if theme::mini_primary(ui, "计入统计").clicked() {
                            app.confirm_record(r.id);
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    });
    ui.add_space(10.0);

    // ---------- 最近记录 ----------
    let rows: Vec<_> = app.recent.iter().take(30).cloned().collect();
    theme::card(ui, |ui| {
        theme::section_title(ui, "最近记录");
        ui.add_space(6.0);
        if rows.is_empty() {
            ui.label(RichText::new("还没有记录。").color(p.muted));
            return;
        }
        let (w_time, w_dur, w_status, w_src) = (176.0, 70.0, 92.0, 96.0);
        let name_w = (ui.available_width() - 24.0 - w_time - w_dur - w_status - w_src - 40.0)
            .max(110.0);
        theme::header_row(ui, |ui| {
            ui.horizontal(|ui| {
                theme::col(ui, name_w, |ui| {
                    ui.label(RichText::new("项目").size(12.5).color(p.muted));
                });
                theme::col(ui, w_time, |ui| {
                    ui.label(RichText::new("时间段").size(12.5).color(p.muted));
                });
                theme::col(ui, w_dur, |ui| {
                    ui.label(RichText::new("时长").size(12.5).color(p.muted));
                });
                theme::col(ui, w_status, |ui| {
                    ui.label(RichText::new("状态").size(12.5).color(p.muted));
                });
                theme::col(ui, w_src, |ui| {
                    ui.label(RichText::new("来源").size(12.5).color(p.muted));
                });
            });
        });
        ui.add_space(4.0);
        for r in &rows {
            theme::row(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::col(ui, name_w, |ui| {
                        ui.label(RichText::new(app.project_name(r.project_id)).strong());
                    });
                    theme::col(ui, w_time, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} → {}",
                                util::fmt_time(r.start_time),
                                util::fmt_time(r.end_time)
                            ))
                            .color(p.muted),
                        );
                    });
                    theme::col(ui, w_dur, |ui| {
                        ui.label(util::fmt_dur(r.duration));
                    });
                    theme::col(ui, w_status, |ui| {
                        if r.status == RecordStatus::Confirmed {
                            theme::chip(
                                ui,
                                "已确认",
                                p.success,
                                theme::mix(p.surface, p.success, 0.18),
                            );
                        } else {
                            theme::chip(
                                ui,
                                "未确认",
                                p.warn,
                                theme::mix(p.surface, p.warn, 0.18),
                            );
                        }
                    });
                    theme::col(ui, w_src, |ui| {
                        ui.label(RichText::new(util::source_text(&r.source)).color(p.muted));
                    });
                });
            });
            ui.add_space(6.0);
        }
    });

    // ---------- 删除确认 ----------
    if let Some(id) = app.delete_id {
        let name = app.project_name(id);
        egui::Window::new("删除项目")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(format!("确定删除「{name}」吗？"));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, "保留历史记录").clicked() {
                        app.delete_project(id, true);
                    }
                    if theme::danger_button(ui, "连同记录删除").clicked() {
                        app.delete_project(id, false);
                    }
                    if theme::secondary_button(ui, "取消").clicked() {
                        app.delete_id = None;
                    }
                });
            });
    }
}
