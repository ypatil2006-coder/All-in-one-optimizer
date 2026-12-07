use crate::guidance::RiskLevel;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Pos2, Rect, Response, RichText, Sense, Shape, Stroke, TextStyle, Vec2,
};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

// -----------------------------------------------------------------------------
// Obsidian Command Deck Color System (L0 Canvas -> L3 Elevated Surface)
// Warm Esports Amber Accent + Restrained Semantic States
// -----------------------------------------------------------------------------
pub const BG_CANVAS: Color32 = Color32::from_rgb(9, 10, 13);
pub const BG_RAIL: Color32 = Color32::from_rgb(14, 16, 21);
pub const BG_CARD: Color32 = Color32::from_rgb(20, 23, 31);
pub const BG_CARD_ALT: Color32 = Color32::from_rgb(27, 31, 42);
pub const BG_HOVER: Color32 = Color32::from_rgb(35, 40, 54);
pub const BG_CONSOLE: Color32 = Color32::from_rgb(11, 13, 17);

pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(31, 36, 48);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(47, 55, 74);

pub const ACCENT_GOLD: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_GOLD_BRIGHT: Color32 = Color32::from_rgb(251, 191, 36);
pub const ACCENT_GOLD_BG: Color32 = Color32::from_rgb(38, 30, 17);
pub const ACCENT_GOLD_BORDER: Color32 = Color32::from_rgb(110, 74, 22);

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_CYAN_BG: Color32 = Color32::from_rgb(16, 35, 50);

pub const GREEN_OK: Color32 = Color32::from_rgb(34, 197, 94);
pub const GREEN_BG: Color32 = Color32::from_rgb(16, 42, 30);
pub const GREEN_BORDER: Color32 = Color32::from_rgb(32, 86, 56);

pub const AMBER_WARN: Color32 = Color32::from_rgb(245, 158, 11);
pub const AMBER_BG: Color32 = Color32::from_rgb(43, 31, 14);
pub const AMBER_BORDER: Color32 = Color32::from_rgb(92, 62, 24);

pub const RED_DANGER: Color32 = Color32::from_rgb(239, 68, 68);
pub const RED_BG: Color32 = Color32::from_rgb(44, 18, 21);
pub const RED_BORDER: Color32 = Color32::from_rgb(106, 36, 42);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 244, 246);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(161, 168, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(107, 114, 128);

// -----------------------------------------------------------------------------
// Typography & Global Visuals
// -----------------------------------------------------------------------------
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Load native crisp Windows UI & telemetry fonts (available on Win 7/10/11).
    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let font_dir = std::path::Path::new(&win_dir).join("Fonts");

    if let Ok(bytes) = std::fs::read(font_dir.join("segoeui.ttf")) {
        fonts
            .font_data
            .insert("segoe_ui".into(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".into());
    }

    if let Ok(bytes) = std::fs::read(font_dir.join("consola.ttf")) {
        let mut data = FontData::from_owned(bytes);
        data.tweak.scale = 0.94;
        fonts
            .font_data
            .insert("consolas".into(), Arc::new(data));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".into());
    }

    ctx.set_fonts(fonts);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        style.spacing.window_margin = Margin::same(18);
        style.spacing.interact_size = Vec2::new(40.0, 26.0);
        style.spacing.scroll.bar_width = 7.0;
        style.spacing.scroll.bar_inner_margin = 3.0;
        style.animation_time = 0.16;

        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(20.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
    });
}

pub fn apply_theme(ctx: &egui::Context) {
    setup_fonts(ctx);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_CONSOLE;
    visuals.faint_bg_color = BG_CARD_ALT;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_HAIRLINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_CARD_ALT;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD_ALT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_HAIRLINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 51, 68);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(44, 51, 68);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_GOLD);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(245, 158, 11, 70);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_GOLD);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    ctx.set_visuals(visuals);
}

// -----------------------------------------------------------------------------
// Monochrome Crisp Vector Icons (Painter Geometry - Zero System Emojis)
// -----------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Roadmap,
    Presets,
    Sliders,
    Terminal,
    Shield,
    Refresh,
    Download,
    RotateCcw,
    Zap,
    Check,
    Alert,
    Search,
    ChevronRight,
    ChevronDown,
    Lock,
}

pub fn draw_icon(painter: &egui::Painter, center: Pos2, size: f32, kind: IconKind, color: Color32) {
    let s = size * 0.42;
    let stroke = Stroke::new(1.55_f32, color);
    let p = |dx: f32, dy: f32| Pos2::new(center.x + dx * s, center.y + dy * s);

    match kind {
        IconKind::Home => {
            painter.add(Shape::line(
                vec![p(-1.0, -0.1), p(0.0, -1.0), p(1.0, -0.1)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(-0.72, 0.15), p(-0.72, 0.95), p(0.72, 0.95), p(0.72, 0.15)],
                stroke,
            ));
        }
        IconKind::Roadmap => {
            painter.circle_stroke(p(-0.65, 0.65), s * 0.25, stroke);
            painter.circle_stroke(p(0.65, -0.65), s * 0.25, stroke);
            painter.add(Shape::line(
                vec![p(-0.4, 0.48), p(0.0, 0.0), p(0.4, -0.48)],
                stroke,
            ));
        }
        IconKind::Presets => {
            painter.add(Shape::line(
                vec![p(0.0, -0.95), p(-0.95, -0.35), p(0.0, 0.25), p(0.95, -0.35), p(0.0, -0.95)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(-0.95, 0.2), p(0.0, 0.8), p(0.95, 0.2)],
                stroke,
            ));
        }
        IconKind::Sliders => {
            for row in [-0.6_f32, 0.0, 0.6] {
                painter.line_segment([p(-0.95, row), p(0.95, row)], stroke);
            }
            painter.circle_filled(p(-0.35, -0.6), s * 0.22, color);
            painter.circle_filled(p(0.4, 0.0), s * 0.22, color);
            painter.circle_filled(p(-0.1, 0.6), s * 0.22, color);
        }
        IconKind::Terminal => {
            painter.rect_stroke(
                Rect::from_center_size(center, Vec2::splat(size * 0.86)),
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.add(Shape::line(
                vec![p(-0.48, -0.25), p(-0.12, 0.05), p(-0.48, 0.35)],
                stroke,
            ));
            painter.line_segment([p(0.05, 0.35), p(0.52, 0.35)], stroke);
        }
        IconKind::Shield => {
            painter.add(Shape::closed_line(
                vec![
                    p(0.0, -0.98),
                    p(0.85, -0.58),
                    p(0.82, 0.18),
                    p(0.0, 1.0),
                    p(-0.82, 0.18),
                    p(-0.85, -0.58),
                ],
                stroke,
            ));
        }
        IconKind::Refresh => {
            let r = s * 0.85;
            let mut pts = Vec::new();
            let start = -0.35_f32;
            let end = TAU * 0.78;
            for i in 0..=18 {
                let a = start + (end - start) * (i as f32 / 18.0);
                pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
            }
            painter.add(Shape::line(pts, stroke));
            // Arrow head
            let tip = Pos2::new(center.x + r * start.cos(), center.y + r * start.sin());
            painter.add(Shape::line(
                vec![
                    Pos2::new(tip.x - s * 0.42, tip.y - s * 0.08),
                    tip,
                    Pos2::new(tip.x + s * 0.05, tip.y - s * 0.45),
                ],
                stroke,
            ));
        }
        IconKind::Download => {
            painter.line_segment([p(0.0, -0.85), p(0.0, 0.38)], stroke);
            painter.add(Shape::line(
                vec![p(-0.45, -0.05), p(0.0, 0.42), p(0.45, -0.05)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(-0.85, 0.55), p(-0.85, 0.85), p(0.85, 0.85), p(0.85, 0.55)],
                stroke,
            ));
        }
        IconKind::RotateCcw => {
            let r = s * 0.82;
            let mut pts = Vec::new();
            for i in 0..=16 {
                let a = PI * 0.25 + (TAU * 0.72) * (i as f32 / 16.0);
                pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
            }
            painter.add(Shape::line(pts, stroke));
            painter.add(Shape::line(
                vec![p(-0.95, -0.55), p(-0.62, -0.2), p(-0.2, -0.45)],
                stroke,
            ));
        }
        IconKind::Zap => {
            painter.add(Shape::line(
                vec![
                    p(0.15, -0.98),
                    p(-0.55, 0.08),
                    p(0.08, 0.08),
                    p(-0.15, 0.98),
                    p(0.6, -0.08),
                    p(-0.04, -0.08),
                    p(0.15, -0.98),
                ],
                stroke,
            ));
        }
        IconKind::Check => {
            painter.add(Shape::line(
                vec![p(-0.75, 0.05), p(-0.18, 0.62), p(0.8, -0.55)],
                Stroke::new(1.8_f32, color),
            ));
        }
        IconKind::Alert => {
            painter.add(Shape::closed_line(
                vec![p(0.0, -0.92), p(0.95, 0.82), p(-0.95, 0.82)],
                stroke,
            ));
            painter.line_segment([p(0.0, -0.32), p(0.0, 0.22)], stroke);
            painter.circle_filled(p(0.0, 0.52), 1.2, color);
        }
        IconKind::Search => {
            painter.circle_stroke(p(-0.18, -0.18), s * 0.62, stroke);
            painter.line_segment([p(0.28, 0.28), p(0.88, 0.88)], stroke);
        }
        IconKind::ChevronRight => {
            painter.add(Shape::line(
                vec![p(-0.32, -0.62), p(0.35, 0.0), p(-0.32, 0.62)],
                stroke,
            ));
        }
        IconKind::ChevronDown => {
            painter.add(Shape::line(
                vec![p(-0.6, -0.28), p(0.0, 0.36), p(0.6, -0.28)],
                stroke,
            ));
        }
        IconKind::Lock => {
            painter.rect_stroke(
                Rect::from_min_max(p(-0.68, -0.05), p(0.68, 0.88)),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            let r = s * 0.42;
            let mut arc = Vec::new();
            for i in 0..=12 {
                let a = PI + PI * (i as f32 / 12.0);
                arc.push(Pos2::new(center.x + r * a.cos(), center.y - s * 0.05 + r * a.sin()));
            }
            painter.add(Shape::line(arc, stroke));
        }
    }
}

// -----------------------------------------------------------------------------
// Layout & Surface Helpers
// -----------------------------------------------------------------------------
pub fn card_frame(border: Color32) -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
}

pub fn inset_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD_ALT)
        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(22.0).strong().color(TEXT_PRIMARY));
    ui.add_space(3.0);
    ui.add(egui::Label::new(RichText::new(subtitle).size(13.0).color(TEXT_SECONDARY)).wrap());
    ui.add_space(16.0);
}

pub fn pill_badge_outlined(
    ui: &mut egui::Ui,
    text: &str,
    bg: Color32,
    border: Color32,
    fg: Color32,
) {
    egui::Frame::NONE
        .fill(bg)
        .stroke(if border == Color32::TRANSPARENT {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, border)
        })
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

pub fn risk_badge(ui: &mut egui::Ui, risk: RiskLevel) {
    let (bg, border, fg) = match risk {
        RiskLevel::Safe => (GREEN_BG, GREEN_BORDER, Color32::from_rgb(134, 239, 172)),
        RiskLevel::TradeOff => (AMBER_BG, AMBER_BORDER, Color32::from_rgb(252, 211, 77)),
        RiskLevel::Caution => (
            Color32::from_rgb(52, 28, 14),
            Color32::from_rgb(124, 58, 22),
            Color32::from_rgb(253, 186, 116),
        ),
        RiskLevel::HighRisk => (RED_BG, RED_BORDER, Color32::from_rgb(252, 165, 165)),
    };
    pill_badge_outlined(ui, risk.label(), bg, border, fg);
}

// -----------------------------------------------------------------------------
// Unified Button & Filter Vocabulary
// -----------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Success,
    Danger,
}

pub fn action_button(
    ui: &mut egui::Ui,
    icon: Option<IconKind>,
    label: &str,
    variant: ButtonVariant,
    enabled: bool,
) -> Response {
    let text_galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(13.0, FontFamily::Proportional),
        TEXT_PRIMARY,
    );
    let icon_space = if icon.is_some() { 20.0 } else { 0.0 };
    let width = (text_galley.size().x + icon_space + 28.0).max(88.0);
    let height = 34.0;

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);

    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let (bg, border, fg) = if !enabled {
            (
                Color32::from_rgb(22, 25, 33),
                BORDER_HAIRLINE,
                TEXT_MUTED,
            )
        } else {
            match variant {
                ButtonVariant::Primary => (
                    if hovered { ACCENT_GOLD_BRIGHT } else { ACCENT_GOLD },
                    if hovered { ACCENT_GOLD_BRIGHT } else { ACCENT_GOLD },
                    Color32::from_rgb(12, 14, 18),
                ),
                ButtonVariant::Secondary => (
                    if hovered { BG_HOVER } else { BG_CARD_ALT },
                    if hovered { BORDER_STRONG } else { BORDER_HAIRLINE },
                    TEXT_PRIMARY,
                ),
                ButtonVariant::Success => (
                    if hovered { Color32::from_rgb(22, 60, 41) } else { GREEN_BG },
                    GREEN_BORDER,
                    Color32::from_rgb(134, 239, 172),
                ),
                ButtonVariant::Danger => (
                    if hovered { Color32::from_rgb(66, 24, 28) } else { RED_BG },
                    RED_BORDER,
                    Color32::from_rgb(252, 165, 165),
                ),
            }
        };

        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
        if border != Color32::TRANSPARENT {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
        }

        let content_width = text_galley.size().x + icon_space;
        let start_x = rect.center().x - content_width * 0.5;
        let text_x = start_x + icon_space;

        if let Some(ic) = icon {
            draw_icon(
                ui.painter(),
                Pos2::new(start_x + 6.0, rect.center().y),
                13.5,
                ic,
                fg,
            );
        }

        ui.painter().text(
            Pos2::new(text_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(13.0, FontFamily::Proportional),
            fg,
        );
    }

    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    response
}

pub fn filter_chip(ui: &mut egui::Ui, active: bool, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(12.0, FontFamily::Proportional),
        TEXT_PRIMARY,
    );
    let desired = Vec2::new(galley.size().x + 22.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let anim = ui.ctx().animate_bool_responsive(response.id, active);
        let hovered = response.hovered();
        let bg = if active {
            ACCENT_GOLD_BG
        } else if hovered {
            BG_HOVER
        } else {
            BG_CARD_ALT
        };
        let border = if active {
            ACCENT_GOLD_BORDER
        } else if hovered {
            BORDER_STRONG
        } else {
            BORDER_HAIRLINE
        };
        let fg = if active {
            ACCENT_GOLD_BRIGHT
        } else if hovered {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        let _ = anim;

        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::new(12.0, FontFamily::Proportional),
            fg,
        );
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    response
}

pub fn toggle_switch(
    ui: &mut egui::Ui,
    on: bool,
    enabled: bool,
    active_color: Color32,
) -> Response {
    let desired_size = Vec2::new(42.0, 22.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(desired_size, sense);

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, on);
        let bg = if !enabled {
            Color32::from_rgb(30, 34, 44)
        } else if on {
            active_color
        } else if response.hovered() {
            Color32::from_rgb(52, 60, 80)
        } else {
            Color32::from_rgb(38, 44, 58)
        };
        let border = if !enabled {
            BORDER_HAIRLINE
        } else if on {
            active_color
        } else {
            BORDER_STRONG
        };
        let radius = rect.height() * 0.5;
        ui.painter().rect_filled(rect, radius, bg);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );

        let knob_r = radius - 3.5;
        let left_x = rect.left() + radius;
        let right_x = rect.right() - radius;
        let knob_x = left_x + (right_x - left_x) * how_on;
        let knob_center = Pos2::new(knob_x, rect.center().y);
        let knob_color = if !enabled {
            Color32::from_rgb(107, 114, 128)
        } else if on {
            Color32::from_rgb(12, 14, 18)
        } else {
            Color32::from_rgb(220, 224, 232)
        };
        ui.painter().circle_filled(knob_center, knob_r, knob_color);
    }

    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    response
}

pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, fill_color: Color32, height: f32) {
    let width = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let r = height * 0.5;
        ui.painter().rect_filled(rect, r, BG_CARD_ALT);
        let frac = fraction.clamp(0.0, 1.0);
        if frac > 0.01 {
            let fill_rect = Rect::from_min_size(
                rect.min,
                Vec2::new((rect.width() * frac).max(height), height),
            );
            ui.painter().rect_filled(fill_rect, r, fill_color);
        }
    }
}

pub fn health_ring(ui: &mut egui::Ui, score: u32, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let center = rect.center();
        let radius = size * 0.42;
        let track_stroke = Stroke::new(7.5_f32, BG_CARD_ALT);
        ui.painter().circle_stroke(center, radius, track_stroke);

        let frac = (score as f32 / 100.0).clamp(0.02, 1.0);
        let segments = 48;
        let active_segs = ((segments as f32) * frac).ceil() as usize;
        let mut pts = Vec::with_capacity(active_segs + 1);
        let start = -PI * 0.5;
        for i in 0..=active_segs {
            let t = (i as f32 / segments as f32).min(frac);
            let angle = start + TAU * t;
            pts.push(Pos2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ));
        }
        if pts.len() >= 2 {
            ui.painter().add(Shape::line(pts, Stroke::new(7.5_f32, color)));
        }

        ui.painter().text(
            Pos2::new(center.x, center.y - 4.0),
            egui::Align2::CENTER_CENTER,
            format!("{score}"),
            FontId::new(22.0, FontFamily::Monospace),
            TEXT_PRIMARY,
        );
        ui.painter().text(
            Pos2::new(center.x, center.y + 13.0),
            egui::Align2::CENTER_CENTER,
            "/ 100",
            FontId::new(10.5, FontFamily::Monospace),
            TEXT_MUTED,
        );
    }
}

pub fn icon_button_compact(ui: &mut egui::Ui, icon: IconKind, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(12.0, FontFamily::Proportional),
        TEXT_SECONDARY,
    );
    let desired = Vec2::new(galley.size().x + 34.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let hov = response.hovered();
        let bg = if hov { BG_HOVER } else { Color32::TRANSPARENT };
        let fg = if hov { TEXT_PRIMARY } else { TEXT_SECONDARY };
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        if hov {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, BORDER_HAIRLINE),
                egui::StrokeKind::Inside,
            );
        }
        draw_icon(
            ui.painter(),
            Pos2::new(rect.left() + 12.0, rect.center().y),
            12.0,
            icon,
            fg,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 23.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(12.0, FontFamily::Proportional),
            fg,
        );
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn section_overline(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(10.5)
            .strong()
            .color(TEXT_MUTED),
    );
}

pub fn key_value_row(ui: &mut egui::Ui, key: &str, value: &str, mono: bool, val_color: Color32) {
    let avail = ui.available_width().max(200.0);
    let key_w = (avail * 0.35).clamp(96.0, 145.0);
    let val_w = (avail - key_w - 8.0).max(90.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.allocate_ui_with_layout(
            Vec2::new(key_w, 0.0),
            egui::Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(key_w);
                ui.set_max_width(key_w);
                ui.add(egui::Label::new(RichText::new(key).size(12.0).color(TEXT_MUTED)).wrap());
            },
        );
        ui.allocate_ui_with_layout(
            Vec2::new(val_w, 0.0),
            egui::Layout::top_down(Align::Max),
            |ui| {
                ui.set_width(val_w);
                ui.set_max_width(val_w);
                let mut rt = RichText::new(value).size(12.0).color(val_color);
                if mono {
                    rt = rt.monospace();
                }
                ui.add(egui::Label::new(rt).wrap());
            },
        );
    });
}

/// Renders two side-by-side bounded columns when `available_width >= breakpoint`,
/// or cleanly stacks them vertically on smaller windows without ever overlapping.
pub fn two_col_responsive(
    ui: &mut egui::Ui,
    breakpoint: f32,
    gap: f32,
    mut left: impl FnMut(&mut egui::Ui),
    mut right: impl FnMut(&mut egui::Ui),
) {
    let avail = ui.available_width().max(240.0);
    if avail >= breakpoint {
        let col_w = ((avail - gap) * 0.5).floor().max(180.0);
        ui.horizontal_top(|row| {
            row.spacing_mut().item_spacing.x = gap;
            row.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                egui::Layout::top_down(Align::Min),
                |col| {
                    col.set_width(col_w);
                    col.set_max_width(col_w);
                    left(col);
                },
            );
            row.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                egui::Layout::top_down(Align::Min),
                |col| {
                    col.set_width(col_w);
                    col.set_max_width(col_w);
                    right(col);
                },
            );
        });
    } else {
        ui.allocate_ui_with_layout(
            Vec2::new(avail, 0.0),
            egui::Layout::top_down(Align::Min),
            |col| {
                col.set_width(avail);
                col.set_max_width(avail);
                left(col);
            },
        );
        ui.add_space(gap);
        ui.allocate_ui_with_layout(
            Vec2::new(avail, 0.0),
            egui::Layout::top_down(Align::Min),
            |col| {
                col.set_width(avail);
                col.set_max_width(avail);
                right(col);
            },
        );
    }
}

/// Responsive fixed-width card grid that automatically scales columns cleanly
/// within `available_width` and never widens parent ScrollAreas.
pub fn responsive_grid<T>(
    ui: &mut egui::Ui,
    items: &[T],
    min_card_width: f32,
    max_cols: usize,
    gap: f32,
    mut render_item: impl FnMut(&mut egui::Ui, usize, &T),
) {
    let avail = ui.available_width().max(240.0);
    let cols = (((avail + gap) / (min_card_width + gap)).floor() as usize).clamp(1, max_cols);
    let col_w = ((avail - gap * (cols.saturating_sub(1) as f32)) / cols as f32)
        .floor()
        .max(200.0);

    for (row_idx, chunk) in items.chunks(cols).enumerate() {
        if row_idx > 0 {
            ui.add_space(gap);
        }
        if cols == 1 {
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                egui::Layout::top_down(Align::Min),
                |cell| {
                    cell.set_width(col_w);
                    cell.set_max_width(col_w);
                    render_item(cell, row_idx, &chunk[0]);
                },
            );
        } else {
            ui.horizontal_top(|row| {
                row.spacing_mut().item_spacing.x = gap;
                for (c_idx, item) in chunk.iter().enumerate() {
                    let abs_idx = row_idx * cols + c_idx;
                    row.allocate_ui_with_layout(
                        Vec2::new(col_w, 0.0),
                        egui::Layout::top_down(Align::Min),
                        |cell| {
                            cell.set_width(col_w);
                            cell.set_max_width(col_w);
                            render_item(cell, abs_idx, item);
                        },
                    );
                }
            });
        }
    }
}
