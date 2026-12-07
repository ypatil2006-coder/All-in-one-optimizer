use crate::guidance::RiskLevel;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Pos2, Rect, Response, RichText, Sense, Shape, Stroke, TextStyle, Vec2,
};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

// -----------------------------------------------------------------------------
// Obsidian Command Deck Palette (L0 Canvas -> L3 Elevated Surface)
// -----------------------------------------------------------------------------
pub const BG_CANVAS: Color32 = Color32::from_rgb(8, 9, 12);
pub const BG_RAIL: Color32 = Color32::from_rgb(13, 15, 20);
pub const BG_CARD: Color32 = Color32::from_rgb(19, 22, 30);
pub const BG_CARD_ALT: Color32 = Color32::from_rgb(26, 30, 41);
pub const BG_HOVER: Color32 = Color32::from_rgb(35, 41, 56);
pub const BG_CONSOLE: Color32 = Color32::from_rgb(10, 12, 16);

pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(32, 37, 50);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(52, 61, 82);
pub const TOP_SHEEN: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 14);

pub const ACCENT_GOLD: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_GOLD_BRIGHT: Color32 = Color32::from_rgb(251, 191, 36);
pub const ACCENT_GOLD_BG: Color32 = Color32::from_rgb(38, 29, 15);
pub const ACCENT_GOLD_BORDER: Color32 = Color32::from_rgb(122, 82, 24);

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_CYAN_BG: Color32 = Color32::from_rgb(15, 34, 48);

pub const GREEN_OK: Color32 = Color32::from_rgb(34, 197, 94);
pub const GREEN_BG: Color32 = Color32::from_rgb(15, 41, 29);
pub const GREEN_BORDER: Color32 = Color32::from_rgb(33, 92, 59);

pub const AMBER_WARN: Color32 = Color32::from_rgb(245, 158, 11);
pub const AMBER_BG: Color32 = Color32::from_rgb(43, 30, 13);
pub const AMBER_BORDER: Color32 = Color32::from_rgb(98, 66, 24);

pub const RED_DANGER: Color32 = Color32::from_rgb(239, 68, 68);
pub const RED_BG: Color32 = Color32::from_rgb(44, 18, 21);
pub const RED_BORDER: Color32 = Color32::from_rgb(112, 38, 44);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 244, 246);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(164, 171, 187);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(108, 116, 132);

// -----------------------------------------------------------------------------
// Animation & Color Interpolation Helpers
// -----------------------------------------------------------------------------
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

pub fn ease_out_expo(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * t)
    }
}

pub fn display_family() -> FontFamily {
    FontFamily::Name("display".into())
}

// -----------------------------------------------------------------------------
// Typography & Global Visuals
// -----------------------------------------------------------------------------
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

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

    // Crisp geometric display font for headlines & numerals (Bahnschrift -> Segoe UI Bold fallback)
    if let Ok(bytes) = std::fs::read(font_dir.join("bahnschrift.ttf"))
        .or_else(|_| std::fs::read(font_dir.join("segoeuib.ttf")))
    {
        fonts
            .font_data
            .insert("display_font".into(), Arc::new(FontData::from_owned(bytes)));
        let list = fonts.families.entry(display_family()).or_default();
        list.insert(0, "display_font".into());
        if fonts.font_data.contains_key("segoe_ui") {
            list.push("segoe_ui".into());
        }
    } else if fonts.font_data.contains_key("segoe_ui") {
        fonts
            .families
            .entry(display_family())
            .or_default()
            .insert(0, "segoe_ui".into());
    }

    if let Ok(bytes) = std::fs::read(font_dir.join("consola.ttf")) {
        let mut data = FontData::from_owned(bytes);
        data.tweak.scale = 0.94;
        fonts.font_data.insert("consolas".into(), Arc::new(data));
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
        style.spacing.interact_size = Vec2::new(40.0, 28.0);
        style.spacing.scroll.bar_width = 7.0;
        style.spacing.scroll.bar_inner_margin = 3.0;
        style.animation_time = 0.16;

        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(22.0, display_family()),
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

    visuals.widgets.inactive.bg_fill = BG_CONSOLE;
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
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(150),
    };
    ctx.set_visuals(visuals);
}

// -----------------------------------------------------------------------------
// Monochrome Crisp Vector Icons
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
                vec![
                    p(0.0, -0.95),
                    p(-0.95, -0.35),
                    p(0.0, 0.25),
                    p(0.95, -0.35),
                    p(0.0, -0.95),
                ],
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
                arc.push(Pos2::new(
                    center.x + r * a.cos(),
                    center.y - s * 0.05 + r * a.sin(),
                ));
            }
            painter.add(Shape::line(arc, stroke));
        }
    }
}

// -----------------------------------------------------------------------------
// Elevated Cards, Sheen, & Typography
// -----------------------------------------------------------------------------
pub fn card_frame(border: Color32) -> egui::Frame {
    card_frame_tinted(BG_CARD, border, 18)
}

pub fn card_frame_tinted(fill: Color32, border: Color32, margin: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .shadow(egui::epaint::Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(75),
        })
        .inner_margin(Margin::same(margin))
}

/// Interactive hover-reactive card container that smoothly brightens its border
/// and top anodized sheen on hover without causing layout shift.
pub fn show_luminous_card(
    ui: &mut egui::Ui,
    id: egui::Id,
    fill: Color32,
    rest_border: Color32,
    hover_border: Color32,
    top_accent: Option<Color32>,
    margin: i8,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let mut prepared = egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, rest_border))
        .corner_radius(CornerRadius::same(12))
        .shadow(egui::epaint::Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(75),
        })
        .inner_margin(Margin::same(margin))
        .begin(ui);

    add_contents(&mut prepared.content_ui);
    let rect = prepared.frame.fill_rect(prepared.content_ui.min_rect());
    let hovered = ui.rect_contains_pointer(rect);
    let hover_t = ui.ctx().animate_bool_with_time(id, hovered, 0.14);
    prepared.frame.stroke = Stroke::new(1.0_f32, lerp_color(rest_border, hover_border, hover_t));
    prepared.end(ui);

    if ui.is_rect_visible(rect) {
        let edge_color = if let Some(accent) = top_accent {
            lerp_color(accent, Color32::WHITE, 0.25 * hover_t)
        } else {
            lerp_color(TOP_SHEEN, Color32::from_rgba_unmultiplied(255, 255, 255, 34), hover_t)
        };
        let inset = 12.0;
        if rect.width() > inset * 2.0 {
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left() + inset, rect.top() + 1.0),
                    Pos2::new(rect.right() - inset, rect.top() + 1.0),
                ],
                Stroke::new(if top_accent.is_some() { 1.8_f32 } else { 1.0_f32 }, edge_color),
            );
        }
    }
}

pub fn inset_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CONSOLE)
        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(FontId::new(23.5, display_family()))
            .strong()
            .color(TEXT_PRIMARY),
    );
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
// Animated Buttons, Chips, Switches, Sparkline, & Health Gauge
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

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hov"), enabled && response.hovered(), 0.13);
        let press_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("prs"), enabled && response.is_pointer_button_down_on(), 0.08);

        let (base_bg, hov_bg, base_border, hov_border, fg) = if !enabled {
            (
                Color32::from_rgb(20, 23, 30),
                Color32::from_rgb(20, 23, 30),
                BORDER_HAIRLINE,
                BORDER_HAIRLINE,
                TEXT_MUTED,
            )
        } else {
            match variant {
                ButtonVariant::Primary => (
                    ACCENT_GOLD,
                    ACCENT_GOLD_BRIGHT,
                    ACCENT_GOLD,
                    Color32::from_rgb(253, 224, 130),
                    Color32::from_rgb(12, 14, 18),
                ),
                ButtonVariant::Secondary => (
                    BG_CARD_ALT,
                    BG_HOVER,
                    BORDER_HAIRLINE,
                    BORDER_STRONG,
                    TEXT_PRIMARY,
                ),
                ButtonVariant::Success => (
                    GREEN_BG,
                    Color32::from_rgb(22, 62, 42),
                    GREEN_BORDER,
                    GREEN_OK,
                    Color32::from_rgb(134, 239, 172),
                ),
                ButtonVariant::Danger => (
                    RED_BG,
                    Color32::from_rgb(66, 24, 28),
                    RED_BORDER,
                    RED_DANGER,
                    Color32::from_rgb(252, 165, 165),
                ),
            }
        };

        let bg = lerp_color(base_bg, hov_bg, hover_t);
        let border = lerp_color(base_border, hov_border, hover_t);
        let draw_rect = rect.shrink(press_t * 0.8);

        ui.painter().rect_filled(draw_rect, CornerRadius::same(8), bg);
        ui.painter().rect_stroke(
            draw_rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );

        // Crisp top specular highlight on primary & enabled buttons
        if enabled && matches!(variant, ButtonVariant::Primary) {
            ui.painter().line_segment(
                [
                    Pos2::new(draw_rect.left() + 8.0, draw_rect.top() + 1.2),
                    Pos2::new(draw_rect.right() - 8.0, draw_rect.top() + 1.2),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 95)),
            );
        }

        let content_width = text_galley.size().x + icon_space;
        let start_x = draw_rect.center().x - content_width * 0.5;
        let text_x = start_x + icon_space;

        if let Some(ic) = icon {
            draw_icon(
                ui.painter(),
                Pos2::new(start_x + 6.0, draw_rect.center().y),
                13.5,
                ic,
                fg,
            );
        }

        ui.painter().text(
            Pos2::new(text_x, draw_rect.center().y),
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
        let act_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("act"), active, 0.14);
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hov"), response.hovered(), 0.12);

        let rest_bg = lerp_color(BG_CARD_ALT, BG_HOVER, hov_t);
        let bg = lerp_color(rest_bg, ACCENT_GOLD_BG, act_t);
        let rest_border = lerp_color(BORDER_HAIRLINE, BORDER_STRONG, hov_t);
        let border = lerp_color(rest_border, ACCENT_GOLD_BORDER, act_t);
        let rest_fg = lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov_t);
        let fg = lerp_color(rest_fg, ACCENT_GOLD_BRIGHT, act_t);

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
        let how_on = ui.ctx().animate_bool_with_time(response.id, on, 0.15);
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hov"), enabled && response.hovered(), 0.12);

        let off_bg = lerp_color(Color32::from_rgb(36, 42, 56), Color32::from_rgb(52, 61, 82), hov_t);
        let bg = if !enabled {
            Color32::from_rgb(28, 32, 42)
        } else {
            lerp_color(off_bg, active_color, how_on)
        };
        let border = if !enabled {
            BORDER_HAIRLINE
        } else {
            lerp_color(BORDER_STRONG, active_color, how_on)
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
        } else {
            lerp_color(Color32::from_rgb(220, 224, 232), Color32::from_rgb(12, 14, 18), how_on)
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
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let smooth_frac = ui
            .ctx()
            .animate_value_with_time(response.id, fraction.clamp(0.0, 1.0), 0.35);
        let r = height * 0.5;
        ui.painter().rect_filled(rect, r, BG_CONSOLE);
        if smooth_frac > 0.01 {
            let fill_w = (rect.width() * smooth_frac).max(height);
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, height));
            ui.painter().rect_filled(fill_rect, r, fill_color);
            // Soft highlight bead at bar tip
            let tip_x = (fill_rect.right() - r).max(fill_rect.left() + r);
            ui.painter().circle_filled(
                Pos2::new(tip_x, fill_rect.center().y),
                r * 0.65,
                lerp_color(fill_color, Color32::WHITE, 0.45),
            );
        }
    }
}

/// Animated high-precision instrumentation radial gauge with tick notches & halo.
pub fn health_ring(ui: &mut egui::Ui, score: u32, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let animated_score = ui
            .ctx()
            .animate_value_with_time(egui::Id::new("health_ring_anim"), score as f32, 0.55);
        let center = rect.center();
        let radius = size * 0.40;

        // Outer subtle calibrated tick ring
        let tick_r_in = radius + 7.5;
        let tick_r_out = radius + 10.0;
        for i in 0..24 {
            let angle = -PI * 0.5 + TAU * (i as f32 / 24.0);
            let a_cos = angle.cos();
            let a_sin = angle.sin();
            let active_tick = (i as f32 / 24.0) <= (animated_score / 100.0);
            let t_color = if active_tick {
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 145)
            } else {
                BORDER_HAIRLINE
            };
            ui.painter().line_segment(
                [
                    Pos2::new(center.x + tick_r_in * a_cos, center.y + tick_r_in * a_sin),
                    Pos2::new(center.x + tick_r_out * a_cos, center.y + tick_r_out * a_sin),
                ],
                Stroke::new(1.2_f32, t_color),
            );
        }

        // Base recessed track
        ui.painter()
            .circle_stroke(center, radius, Stroke::new(7.5_f32, BG_CONSOLE));

        // Ambient soft halo + foreground sweep
        let frac = (animated_score / 100.0).clamp(0.02, 1.0);
        let segments = 72;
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
            let glow_c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
            ui.painter().add(Shape::line(pts.clone(), Stroke::new(13.0_f32, glow_c)));
            ui.painter().add(Shape::line(pts.clone(), Stroke::new(7.5_f32, color)));
            if let Some(&tip) = pts.last() {
                ui.painter().circle_filled(
                    tip,
                    3.8,
                    lerp_color(color, Color32::WHITE, 0.5),
                );
            }
        }

        ui.painter().text(
            Pos2::new(center.x, center.y - 4.0),
            egui::Align2::CENTER_CENTER,
            format!("{}", animated_score.round() as u32),
            FontId::new(23.0, display_family()),
            TEXT_PRIMARY,
        );
        ui.painter().text(
            Pos2::new(center.x, center.y + 14.0),
            egui::Align2::CENTER_CENTER,
            "/ 100",
            FontId::new(10.0, FontFamily::Monospace),
            TEXT_MUTED,
        );
    }
}

/// Live telemetry waveform sparkline with shaded area, grid hairlines & glowing live tip.
pub fn live_sparkline(
    ui: &mut egui::Ui,
    samples: &[f32],
    accent: Color32,
    height: f32,
    pulse: f32,
) {
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) || samples.len() < 2 {
        return;
    }

    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_CONSOLE);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, BORDER_HAIRLINE),
        egui::StrokeKind::Inside,
    );

    // Subtle horizontal reference grid
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * frac;
        ui.painter().line_segment(
            [Pos2::new(rect.left() + 4.0, y), Pos2::new(rect.right() - 4.0, y)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
        );
    }

    let pad_x = 6.0;
    let pad_y = 5.0;
    let inner_w = (rect.width() - pad_x * 2.0).max(10.0);
    let inner_h = (rect.height() - pad_y * 2.0).max(8.0);
    let n = samples.len();

    let mut line_pts = Vec::with_capacity(n);
    for (idx, &v) in samples.iter().enumerate() {
        let x = rect.left() + pad_x + inner_w * (idx as f32 / (n - 1) as f32);
        let pct = (v / 100.0).clamp(0.04, 0.98);
        let y = rect.bottom() - pad_y - inner_h * pct;
        line_pts.push(Pos2::new(x, y));
    }

    if line_pts.len() >= 2 {
        let mut poly = line_pts.clone();
        poly.push(Pos2::new(line_pts.last().unwrap().x, rect.bottom() - pad_y));
        poly.push(Pos2::new(line_pts.first().unwrap().x, rect.bottom() - pad_y));
        ui.painter().add(Shape::convex_polygon(
            poly,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
            Stroke::NONE,
        ));
        ui.painter()
            .add(Shape::line(line_pts.clone(), Stroke::new(1.8_f32, accent)));

        if let Some(&tip) = line_pts.last() {
            let halo_r = 4.2 + 2.2 * pulse;
            ui.painter().circle_filled(
                tip,
                halo_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55),
            );
            ui.painter().circle_filled(tip, 2.4, Color32::WHITE);
        }
    }
}

pub fn draw_pulse_dot(ui: &mut egui::Ui, color: Color32, pulse: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let c = rect.center();
        let halo_alpha = (25.0 + 55.0 * pulse) as u8;
        ui.painter().circle_filled(
            c,
            3.2 + 2.0 * pulse,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), halo_alpha),
        );
        ui.painter().circle_filled(c, 2.8, color);
    }
}

pub fn draw_spinner(ui: &mut egui::Ui, time_sec: f64, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let center = rect.center();
        let r = size * 0.36;
        let start = (time_sec * 5.2) as f32;
        let span = TAU * 0.65;
        let mut pts = Vec::with_capacity(17);
        for i in 0..=16 {
            let a = start + span * (i as f32 / 16.0);
            pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
        }
        ui.painter().add(Shape::line(pts, Stroke::new(2.0_f32, color)));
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
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hov"), response.hovered(), 0.12);
        let bg = lerp_color(Color32::TRANSPARENT, BG_HOVER, hov_t);
        let fg = lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov_t);
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        if hov_t > 0.05 {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(
                        BORDER_STRONG.r(),
                        BORDER_STRONG.g(),
                        BORDER_STRONG.b(),
                        (hov_t * 255.0) as u8,
                    ),
                ),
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

/// Responsive fixed-width card grid that scales columns cleanly within `available_width`.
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
