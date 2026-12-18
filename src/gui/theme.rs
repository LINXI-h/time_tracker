//! 视觉系统：调色板、样式与通用组件（卡片 / 按钮 / 标签 / 环形进度 / 导航项）。
//!
//! 所有组件都从 `egui` 的临时数据里取当前调色板（`install` 时写入），
//! 因此页面代码不用到处传颜色。

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Margin, Pos2, Rect, Response,
    RichText, Shape, Stroke, TextStyle, Vec2,
};
use eframe::egui::style::{WidgetVisuals, Widgets};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "深色",
            ThemeMode::Light => "浅色",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("light") {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// 窗口底色
    pub bg: Color32,
    /// 卡片底色
    pub surface: Color32,
    /// 次级底色（按钮、输入框、表头）
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// 选中态的淡强调色
    pub accent_soft: Color32,
    /// 强调色上的文字
    pub on_accent: Color32,
    pub success: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

pub fn palette(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Dark => Palette {
            bg: Color32::from_rgb(0x12, 0x14, 0x1A),
            surface: Color32::from_rgb(0x1A, 0x1D, 0x25),
            surface_alt: Color32::from_rgb(0x24, 0x28, 0x33),
            border: Color32::from_rgb(0x2C, 0x31, 0x3D),
            text: Color32::from_rgb(0xEA, 0xED, 0xF3),
            muted: Color32::from_rgb(0x94, 0x9E, 0xB2),
            accent: Color32::from_rgb(0x5B, 0x8C, 0xFF),
            accent_soft: Color32::from_rgba_unmultiplied(0x5B, 0x8C, 0xFF, 44),
            on_accent: Color32::WHITE,
            success: Color32::from_rgb(0x3D, 0xDC, 0x97),
            warn: Color32::from_rgb(0xF5, 0xB8, 0x4B),
            danger: Color32::from_rgb(0xFF, 0x6B, 0x6B),
        },
        ThemeMode::Light => Palette {
            bg: Color32::from_rgb(0xF3, 0xF5, 0xF9),
            surface: Color32::WHITE,
            surface_alt: Color32::from_rgb(0xEC, 0xEF, 0xF5),
            border: Color32::from_rgb(0xDC, 0xE1, 0xEA),
            text: Color32::from_rgb(0x1A, 0x1F, 0x2E),
            muted: Color32::from_rgb(0x6A, 0x74, 0x8A),
            accent: Color32::from_rgb(0x3B, 0x6F, 0xE8),
            accent_soft: Color32::from_rgba_unmultiplied(0x3B, 0x6F, 0xE8, 34),
            on_accent: Color32::WHITE,
            success: Color32::from_rgb(0x17, 0xA6, 0x73),
            warn: Color32::from_rgb(0xC4, 0x86, 0x0E),
            danger: Color32::from_rgb(0xD6, 0x45, 0x3D),
        },
    }
}

const PAL_KEY: &str = "timetracker_palette";

/// 安装主题：样式 + 调色板。
pub fn install(ctx: &egui::Context, mode: ThemeMode) {
    let pal = palette(mode);
    let mut style = (*ctx.global_style()).clone();

    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(22.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(15.0, FontFamily::Proportional),
        ),
        (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
        (
            TextStyle::Monospace,
            FontId::new(15.0, FontFamily::Monospace),
        ),
    ]
    .into();

    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size = Vec2::new(40.0, 34.0);
    style.spacing.window_margin = Margin::same(14);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.indent = 16.0;
    style.spacing.slider_width = 220.0;
    style.spacing.combo_width = 220.0;
    style.spacing.extra_text_line_spacing = 2.0;

    let mut v = match mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };
    v.panel_fill = pal.bg;
    v.window_fill = pal.surface;
    v.window_stroke = Stroke::new(1.0, pal.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = pal.surface_alt;
    v.faint_bg_color = pal.surface_alt;
    v.override_text_color = Some(pal.text);
    v.weak_text_color = Some(pal.muted);
    v.hyperlink_color = pal.accent;
    v.selection.bg_fill = pal.accent_soft;
    v.selection.stroke = Stroke::new(1.0, pal.accent);
    v.warn_fg_color = pal.warn;
    v.error_fg_color = pal.danger;
    v.widgets = Widgets {
        noninteractive: wv(pal.surface, pal.border, pal.text, 8),
        inactive: wv(pal.surface_alt, pal.border, pal.text, 8),
        hovered: wv(mix(pal.surface_alt, pal.text, 0.06), pal.accent, pal.text, 8),
        active: wv(pal.accent_soft, pal.accent, pal.text, 8),
        open: wv(pal.surface_alt, pal.accent, pal.text, 8),
    };
    style.visuals = v;

    ctx.set_global_style(style);
    ctx.data_mut(|d| d.insert_temp(Id::unique(PAL_KEY), pal));
}

/// 当前调色板（未安装时回退到深色）。
pub fn pal(ui: &egui::Ui) -> Palette {
    ui.ctx()
        .data(|d| d.get_temp::<Palette>(Id::unique(PAL_KEY)))
        .unwrap_or(palette(ThemeMode::Dark))
}

fn wv(bg: Color32, stroke: Color32, fg: Color32, radius: u8) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: CornerRadius::same(radius),
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    }
}

/// 两种颜色按比例混合。
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

// ---------- 容器 ----------

/// 让容器内容撑满可用宽度（Frame 默认会随内容收缩）。
fn fill_width(ui: &mut egui::Ui) {
    let w = ui.available_width();
    ui.set_min_width(w);
}

/// 卡片容器。
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            fill_width(ui);
            add(ui)
        })
        .inner
}

/// 带强调色描边的卡片（待确认、警告等）。
pub fn card_outlined<R>(
    ui: &mut egui::Ui,
    outline: Color32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.5, outline))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            fill_width(ui);
            add(ui)
        })
        .inner
}

/// 次级底色的行容器。
pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.surface_alt)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            fill_width(ui);
            add(ui)
        })
        .inner
}

/// 表头行：与 [`row`] 相同的内边距，但不带底色（保证列对齐）。
pub fn header_row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            fill_width(ui);
            add(ui)
        })
        .inner
}

/// 居中分组：把一组控件整体水平居中（需放在 `vertical_centered` 里）。
pub fn centered_group<R>(
    ui: &mut egui::Ui,
    w: f32,
    h: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(w, h),
        egui::Layout::left_to_right(egui::Align::Center),
        add,
    )
    .inner
}

/// 页面标题 + 副标题。
pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let p = pal(ui);
    ui.label(RichText::new(title).size(24.0).strong().color(p.text));
    ui.label(RichText::new(subtitle).size(13.0).color(p.muted));
    ui.add_space(4.0);
}

/// 分组小标题。
pub fn section_title(ui: &mut egui::Ui, title: &str) {
    let p = pal(ui);
    ui.label(RichText::new(title).size(16.0).strong().color(p.text));
}

/// 提示条（可关闭）。
pub fn banner(ui: &mut egui::Ui, text: &str, color: Color32, on_dismiss: impl FnOnce()) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(mix(p.surface, color, 0.12))
        .stroke(Stroke::new(1.0, mix(p.border, color, 0.5)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin {
            left: 14,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(color, text);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("知道了").clicked() {
                        on_dismiss();
                    }
                });
            });
        });
}

// ---------- 布局辅助 ----------

/// 固定宽度列（内容左对齐、垂直居中）。
pub fn col<R>(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(w, 26.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            // 让父布局按整列宽度推进（否则只会推进到内容宽度）
            ui.set_min_width(w);
            add(ui)
        },
    )
    .inner
}

/// 定宽、右对齐的列（行内操作区）。
pub fn col_right<R>(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(w, 30.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.set_min_width(w);
            add(ui)
        },
    )
    .inner
}

/// 细进度条。
pub fn bar(ui: &mut egui::Ui, frac: f32, color: Color32, w: f32) {
    let p = pal(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 8.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), mix(p.surface_alt, p.text, 0.14));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let filled = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.min.x + rect.width() * f, rect.max.y),
        );
        painter.rect_filled(filled, CornerRadius::same(4), color);
    }
}

/// 设置行：左侧标题 + 说明，右侧控件。
pub fn setting_row(ui: &mut egui::Ui, label: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(label).strong());
            ui.label(RichText::new(desc).size(12.5).color(p.muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            control(ui);
        });
    });
    ui.add_space(4.0);
}

// ---------- 按钮 ----------

fn button(ui: &mut egui::Ui, text: &str, base: Color32, fg: Color32, min: Vec2) -> Response {
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        w.inactive.bg_fill = base;
        w.inactive.weak_bg_fill = base;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, fg);
        w.inactive.corner_radius = CornerRadius::same(8);
        w.hovered.bg_fill = mix(base, Color32::WHITE, 0.10);
        w.hovered.weak_bg_fill = mix(base, Color32::WHITE, 0.10);
        w.hovered.bg_stroke = Stroke::NONE;
        w.hovered.fg_stroke = Stroke::new(1.0, fg);
        w.hovered.corner_radius = CornerRadius::same(8);
        w.active.bg_fill = mix(base, Color32::BLACK, 0.12);
        w.active.weak_bg_fill = mix(base, Color32::BLACK, 0.12);
        w.active.bg_stroke = Stroke::NONE;
        w.active.fg_stroke = Stroke::new(1.0, fg);
        w.active.corner_radius = CornerRadius::same(8);
        ui.add(egui::Button::new(RichText::new(text).color(fg)).min_size(min))
    })
    .inner
}

/// 主操作按钮（强调色）。
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let p = pal(ui);
    button(ui, text, p.accent, p.on_accent, Vec2::new(0.0, 38.0))
}

/// 次要按钮。
pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let p = pal(ui);
    button(ui, text, p.surface_alt, p.text, Vec2::new(0.0, 38.0))
}

/// 危险操作按钮。
pub fn danger_button(ui: &mut egui::Ui, text: &str) -> Response {
    let p = pal(ui);
    button(ui, text, p.danger, Color32::WHITE, Vec2::new(0.0, 38.0))
}

/// 定宽主按钮（用于居中按钮组）。
pub fn primary_button_w(ui: &mut egui::Ui, text: &str, w: f32) -> Response {
    let p = pal(ui);
    button(ui, text, p.accent, p.on_accent, Vec2::new(w, 40.0))
}

/// 定宽次要按钮。
pub fn secondary_button_w(ui: &mut egui::Ui, text: &str, w: f32) -> Response {
    let p = pal(ui);
    button(ui, text, p.surface_alt, p.text, Vec2::new(w, 40.0))
}

/// 定宽危险按钮。
pub fn danger_button_w(ui: &mut egui::Ui, text: &str, w: f32) -> Response {
    let p = pal(ui);
    button(ui, text, p.danger, Color32::WHITE, Vec2::new(w, 40.0))
}

/// 小号次要按钮（表格行内操作）。
pub fn mini_button(ui: &mut egui::Ui, text: &str) -> Response {
    let p = pal(ui);
    button(ui, text, p.surface_alt, p.text, Vec2::new(0.0, 28.0))
}

/// 小号主按钮。
pub fn mini_primary(ui: &mut egui::Ui, text: &str) -> Response {
    let p = pal(ui);
    button(ui, text, p.accent, p.on_accent, Vec2::new(0.0, 28.0))
}

/// 小号危险按钮。
pub fn mini_danger(ui: &mut egui::Ui, text: &str) -> Response {
    let p = pal(ui);
    button(
        ui,
        text,
        mix(p.surface_alt, p.danger, 0.22),
        p.danger,
        Vec2::new(0.0, 28.0),
    )
}

// ---------- 小部件 ----------

/// 胶囊标签。
pub fn chip(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 3,
            bottom: 3,
        })
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.5).color(fg));
        });
}

/// 统计卡片：左侧色条 + 标签 + 数值（定宽，便于等分一行）。
pub fn stat_card(ui: &mut egui::Ui, w: f32, label: &str, value: &str, color: Color32) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin {
            left: 14,
            right: 12,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_min_width((w - 26.0).max(60.0));
            ui.horizontal(|ui| {
                let (r, _) =
                    ui.allocate_exact_size(Vec2::new(4.0, 40.0), egui::Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(2), color);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(label).size(12.5).color(p.muted));
                    ui.label(RichText::new(value).size(22.0).strong().color(p.text));
                });
            });
        });
}

/// 环形进度（从 12 点方向顺时针）。
pub fn ring_progress(
    ui: &mut egui::Ui,
    center: Pos2,
    radius: f32,
    frac: f32,
    track: Color32,
    fill: Color32,
    width: f32,
) {
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(width, track));
    let f = frac.clamp(0.0, 1.0);
    if f <= 0.0 {
        return;
    }
    let steps = ((96.0 * f).ceil() as usize).max(2);
    let start = -std::f32::consts::FRAC_PI_2;
    let sweep = std::f32::consts::TAU * f;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start + sweep * (i as f32 / steps as f32);
            center + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect();
    painter.add(Shape::line(pts, Stroke::new(width, fill)));
}

// ---------- 导航 ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavIcon {
    Timer,
    Projects,
    Overview,
    Settings,
}

/// 侧边导航项（选中时淡强调色底 + 左侧色条）。
pub fn nav_item(
    ui: &mut egui::Ui,
    selected: bool,
    icon: NavIcon,
    label: &str,
    badge: Option<usize>,
) -> Response {
    let p = pal(ui);
    let h = 42.0;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::click());
    let bg = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.surface_alt
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
    if selected {
        let bar = Rect::from_min_max(
            rect.min + Vec2::new(0.0, 9.0),
            Pos2::new(rect.min.x + 3.0, rect.max.y - 9.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), p.accent);
    }
    let fg = if selected { p.text } else { p.muted };
    let icon_rect = Rect::from_min_size(
        rect.min + Vec2::new(16.0, (h - 18.0) / 2.0),
        Vec2::splat(18.0),
    );
    draw_icon(ui, icon_rect, icon, if selected { p.accent } else { fg });
    ui.painter().text(
        Pos2::new(rect.min.x + 46.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(15.0),
        fg,
    );
    if let Some(n) = badge.filter(|n| *n > 0) {
        let text = n.to_string();
        let w = 26.0 + text.len() as f32 * 4.0;
        let chip_rect = Rect::from_min_size(
            Pos2::new(rect.max.x - w - 10.0, rect.center().y - 11.0),
            Vec2::new(w, 22.0),
        );
        ui.painter()
            .rect_filled(chip_rect, CornerRadius::same(11), p.danger);
        ui.painter().text(
            chip_rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(12.5),
            Color32::WHITE,
        );
    }
    resp
}

fn draw_icon(ui: &mut egui::Ui, r: Rect, kind: NavIcon, color: Color32) {
    let c = r.center();
    let s = r.width();
    let stroke = Stroke::new(1.7, color);
    let p = ui.painter();
    match kind {
        NavIcon::Timer => {
            p.circle_stroke(c, s * 0.42, stroke);
            p.line_segment([c, c + Vec2::new(0.0, -s * 0.26)], stroke);
            p.line_segment([c, c + Vec2::new(s * 0.18, s * 0.10)], stroke);
        }
        NavIcon::Projects => {
            let body = Rect::from_min_max(
                Pos2::new(r.min.x + s * 0.06, r.min.y + s * 0.26),
                Pos2::new(r.max.x - s * 0.06, r.max.y - s * 0.12),
            );
            p.rect_filled(body, CornerRadius::same(3), color);
            let tab = Rect::from_min_max(
                Pos2::new(r.min.x + s * 0.06, r.min.y + s * 0.12),
                Pos2::new(r.min.x + s * 0.46, r.min.y + s * 0.32),
            );
            p.rect_filled(tab, CornerRadius::same(2), color);
        }
        NavIcon::Overview => {
            for (i, h) in [0.42, 0.78, 0.58].iter().enumerate() {
                let x = r.min.x + s * 0.10 + i as f32 * s * 0.28;
                let bar = Rect::from_min_max(
                    Pos2::new(x, r.max.y - s * 0.10 - s * h),
                    Pos2::new(x + s * 0.18, r.max.y - s * 0.10),
                );
                p.rect_filled(bar, CornerRadius::same(2), color);
            }
        }
        NavIcon::Settings => {
            for (i, y) in [0.24, 0.50, 0.76].iter().enumerate() {
                let yy = r.min.y + s * y;
                p.line_segment(
                    [Pos2::new(r.min.x + s * 0.08, yy), Pos2::new(r.max.x - s * 0.08, yy)],
                    stroke,
                );
                let kx = r.min.x + s * (0.30 + 0.22 * i as f32);
                p.circle_filled(Pos2::new(kx, yy), s * 0.10, color);
            }
        }
    }
}
