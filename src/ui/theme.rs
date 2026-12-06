use crate::guidance::RiskLevel;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Stroke, Vec2};

pub const BG_CANVAS: Color32 = Color32::from_rgb(11, 14, 20);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(15, 19, 28);
pub const BG_CARD: Color32 = Color32::from_rgb(19, 24, 35);
pub const BG_CARD_ALT: Color32 = Color32::from_rgb(24, 30, 44);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(36, 45, 64);

pub const ACCENT_ORANGE: Color32 = Color32::from_rgb(249, 115, 22);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_INDIGO: Color32 = Color32::from_rgb(59, 130, 246);
pub const GREEN_OK: Color32 = Color32::from_rgb(34, 197, 94);
pub const AMBER_WARN: Color32 = Color32::from_rgb(245, 158, 11);
pub const RED_DANGER: Color32 = Color32::from_rgb(239, 68, 68);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(190, 200, 216);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(132, 146, 168);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(8, 10, 15);
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 35, 50);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(40, 50, 72);
    visuals.widgets.active.bg_fill = ACCENT_ORANGE;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(249, 115, 22, 180);
    visuals.window_corner_radius = CornerRadius::same(10);
    ctx.set_visuals(visuals);
}

pub fn card_frame(border: Color32) -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(fg));
        });
}

pub fn risk_badge(ui: &mut egui::Ui, risk: RiskLevel) {
    let (bg, fg) = match risk {
        RiskLevel::Safe => (Color32::from_rgb(20, 83, 45), Color32::from_rgb(134, 239, 172)),
        RiskLevel::TradeOff => (Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 211, 130)),
        RiskLevel::Caution => (Color32::from_rgb(124, 45, 18), Color32::from_rgb(253, 186, 116)),
        RiskLevel::HighRisk => (Color32::from_rgb(127, 29, 29), Color32::from_rgb(252, 165, 165)),
    };
    pill_badge(ui, risk.label(), bg, fg);
}

pub fn toggle_switch(ui: &mut egui::Ui, on: bool, enabled: bool, active_color: Color32) -> Response {
    let desired_size = Vec2::new(46.0, 24.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(desired_size, sense);

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, on);
        let bg = if !enabled {
            Color32::from_rgb(45, 52, 66)
        } else if on {
            active_color
        } else if response.hovered() {
            Color32::from_rgb(64, 75, 98)
        } else {
            Color32::from_rgb(46, 55, 74)
        };
        let radius = rect.height() * 0.5;
        ui.painter().rect_filled(rect, radius, bg);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, Color32::from_rgb(65, 78, 102)),
            egui::StrokeKind::Inside,
        );

        let knob_r = radius - 3.5;
        let left_x = rect.left() + radius;
        let right_x = rect.right() - radius;
        let knob_x = left_x + (right_x - left_x) * how_on;
        let knob_center = Pos2::new(knob_x, rect.center().y);
        let knob_color = if enabled {
            Color32::WHITE
        } else {
            Color32::from_rgb(160, 170, 185)
        };
        ui.painter().circle_filled(knob_center, knob_r, knob_color);
    }

    response
}

pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, fill_color: Color32, height: f32) {
    let width = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let r = height * 0.5;
        ui.painter().rect_filled(rect, r, Color32::from_rgb(28, 35, 50));
        let frac = fraction.clamp(0.0, 1.0);
        if frac > 0.01 {
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new((rect.width() * frac).max(height), height));
            ui.painter().rect_filled(fill_rect, r, fill_color);
        }
    }
}
