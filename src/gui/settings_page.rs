//! 菜单第 4 项：设置（间隔、确认时限、铃声、自启、托盘、外观）。

use eframe::egui::{self, RichText};

use super::{theme, GuiApp};

pub fn show(app: &mut GuiApp, ui: &mut egui::Ui) {
    let p = theme::pal(ui);
    theme::page_header(ui, "设置", "间隔、提醒、启动与外观。改完点「保存设置」生效。");

    // ---------- 计时与确认 ----------
    theme::card(ui, |ui| {
        theme::section_title(ui, "计时与确认");
        ui.add_space(4.0);
        theme::setting_row(
            ui,
            "确认间隔（正计时）",
            "每满这个时长响铃并弹窗确认；也可在计时页临时修改。",
            |ui| {
                ui.add(
                    egui::DragValue::new(&mut app.draft.interval_min)
                        .suffix(" 分钟")
                        .range(1.0..=720.0)
                        .speed(1.0),
                );
            },
        );
        theme::setting_row(
            ui,
            "弹窗确认时限",
            "超时未确认 → 直接停止计时并标为未确认。",
            |ui| {
                ui.add(
                    egui::DragValue::new(&mut app.draft.timeout_s)
                        .suffix(" 秒")
                        .range(5.0..=3600.0)
                        .speed(1.0),
                );
            },
        );
        theme::setting_row(
            ui,
            "休眠判定阈值",
            "计时线程间隔超过该值即视为系统休眠：立即暂停、不累计，唤醒后询问是否计入。",
            |ui| {
                ui.add(
                    egui::DragValue::new(&mut app.draft.suspend_gap_s)
                        .suffix(" 秒")
                        .range(2.0..=120.0)
                        .speed(0.5),
                );
            },
        );
    });
    ui.add_space(10.0);

    // ---------- 铃声 ----------
    theme::card(ui, |ui| {
        theme::section_title(ui, "铃声");
        ui.add_space(4.0);
        theme::setting_row(ui, "响铃提醒", "到点 / 倒计时归零时循环播放提示音。", |ui| {
            ui.checkbox(&mut app.draft.sound_enabled, "启用");
        });
        theme::setting_row(
            ui,
            "提示音文件",
            "留空则使用程序内置的提示音。",
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.draft.sound_file)
                        .hint_text("内置提示音")
                        .desired_width(240.0),
                );
            },
        );
        theme::setting_row(ui, "音量", "响铃音量。", |ui| {
            ui.add(
                egui::Slider::new(&mut app.draft.volume, 0.0..=100.0)
                    .suffix(" %")
                    .fixed_decimals(0),
            );
        });
    });
    ui.add_space(10.0);

    // ---------- 启动与托盘 ----------
    theme::card(ui, |ui| {
        theme::section_title(ui, "启动与托盘");
        ui.add_space(4.0);
        theme::setting_row(
            ui,
            "开机自动启动",
            "登录 Windows 后自动运行。",
            |ui| {
                ui.checkbox(&mut app.draft.auto_start, "启用");
            },
        );
        theme::setting_row(
            ui,
            "关闭 / 最小化到托盘",
            "关闭窗口或最小化时缩到托盘，而不是退出。",
            |ui| {
                ui.checkbox(&mut app.draft.minimize_to_tray, "启用");
            },
        );
    });
    ui.add_space(10.0);

    // ---------- 外观 ----------
    theme::card(ui, |ui| {
        theme::section_title(ui, "外观");
        ui.add_space(4.0);
        theme::setting_row(ui, "主题", "深色 / 浅色，立即生效并自动记住。", |ui| {
            for mode in [super::theme::ThemeMode::Light, super::theme::ThemeMode::Dark] {
                let is = app.theme_mode == mode;
                let text = mode.label();
                let resp = if is {
                    theme::primary_button(ui, text)
                } else {
                    theme::secondary_button(ui, text)
                };
                if resp.clicked() {
                    app.set_theme(mode);
                }
            }
        });
    });
    ui.add_space(12.0);

    // ---------- 保存 ----------
    ui.horizontal(|ui| {
        if theme::primary_button(ui, "保存设置").clicked() {
            app.save_settings();
        }
        if theme::secondary_button(ui, "放弃修改").clicked() {
            app.reset_draft();
        }
    });

    ui.add_space(10.0);
    ui.label(
        RichText::new(format!("数据文件：{}", app.db_path_display()))
            .size(12.5)
            .color(p.muted),
    );
}
