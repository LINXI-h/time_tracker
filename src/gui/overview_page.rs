//! 菜单第 3 项：总统计（只统计已确认时间）。

use eframe::egui::{self, Color32, RichText};

use super::{theme, util, GuiApp};

pub fn show(app: &mut GuiApp, ui: &mut egui::Ui) {
    let p = theme::pal(ui);
    theme::page_header(
        ui,
        "总统计",
        "只有经你确认的时间才计入统计；未确认时间单独列出。",
    );

    let ov = app.overview.clone();
    let gap = 10.0;
    let card_w = ((ui.available_width() - gap * 4.0) / 5.0).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        theme::stat_card(ui, card_w, "今日", &util::fmt_dur(ov.today), p.success);
        theme::stat_card(ui, card_w, "本周", &util::fmt_dur(ov.week), p.accent);
        theme::stat_card(
            ui,
            card_w,
            "本月",
            &util::fmt_dur(ov.month),
            Color32::from_rgb(0xB4, 0x8C, 0xFF),
        );
        theme::stat_card(ui, card_w, "累计", &util::fmt_dur(ov.total), p.text);
        theme::stat_card(
            ui,
            card_w,
            &format!("未确认 {} 条", ov.unconfirmed_count),
            &util::fmt_dur(ov.unconfirmed_seconds),
            p.warn,
        );
    });

    ui.add_space(12.0);
    let rows = ov.projects.clone();
    let max_total = rows.iter().map(|s| s.total).fold(0.0f64, f64::max).max(1.0);

    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            theme::section_title(ui, "按项目");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::mini_button(ui, "导出 CSV").clicked() {
                    app.export_csv();
                }
            });
        });
        ui.add_space(6.0);
        if rows.is_empty() {
            ui.label(RichText::new("还没有数据。").color(p.muted));
            return;
        }
        let (w_day, w_week, w_month, w_total, w_bar, w_unconf) =
            (58.0, 58.0, 58.0, 72.0, 150.0, 124.0);
        let name_w = (ui.available_width()
            - 24.0
            - w_day
            - w_week
            - w_month
            - w_total
            - w_bar
            - w_unconf
            - 60.0)
            .max(110.0);
        theme::header_row(ui, |ui| {
            ui.horizontal(|ui| {
                theme::col(ui, name_w, |ui| {
                    ui.label(RichText::new("项目").size(12.5).color(p.muted));
                });
                theme::col(ui, w_day, |ui| {
                    ui.label(RichText::new("今日").size(12.5).color(p.muted));
                });
                theme::col(ui, w_week, |ui| {
                    ui.label(RichText::new("本周").size(12.5).color(p.muted));
                });
                theme::col(ui, w_month, |ui| {
                    ui.label(RichText::new("本月").size(12.5).color(p.muted));
                });
                theme::col(ui, w_total, |ui| {
                    ui.label(RichText::new("累计").size(12.5).color(p.muted));
                });
                theme::col(ui, w_bar, |ui| {
                    ui.label(RichText::new("累计占比").size(12.5).color(p.muted));
                });
                theme::col(ui, w_unconf, |ui| {
                    ui.label(RichText::new("未确认").size(12.5).color(p.muted));
                });
            });
        });
        ui.add_space(4.0);
        for s in &rows {
            theme::row(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::col(ui, name_w, |ui| {
                        ui.label(RichText::new(app.project_name(s.project_id)).strong());
                    });
                    theme::col(ui, w_day, |ui| {
                        ui.label(util::fmt_dur(s.today));
                    });
                    theme::col(ui, w_week, |ui| {
                        ui.label(util::fmt_dur(s.week));
                    });
                    theme::col(ui, w_month, |ui| {
                        ui.label(util::fmt_dur(s.month));
                    });
                    theme::col(ui, w_total, |ui| {
                        ui.label(RichText::new(util::fmt_dur(s.total)).strong());
                    });
                    theme::col(ui, w_bar, |ui| {
                        theme::bar(ui, (s.total / max_total) as f32, p.accent, 140.0);
                    });
                    theme::col(ui, w_unconf, |ui| {
                        if s.unconfirmed_count > 0 {
                            theme::chip(
                                ui,
                                &format!(
                                    "{} 条 / {}",
                                    s.unconfirmed_count,
                                    util::fmt_dur(s.unconfirmed_seconds)
                                ),
                                p.warn,
                                theme::mix(p.surface, p.warn, 0.18),
                            );
                        } else {
                            ui.label(RichText::new("—").color(p.muted));
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    });
}
