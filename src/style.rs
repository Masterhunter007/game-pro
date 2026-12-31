use eframe::egui::{self, Color32, Rounding, Stroke, Vec2};

pub fn apply_ios_style(ctx: &egui::Context, theme_idx: u8, accent: Color32, bg_fill: Color32) {
    let mut visuals = if theme_idx == 1 {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = bg_fill;

    let btn_round = Rounding::same(16.0);
    let (ios_inactive_bg, ios_hover_bg, ios_active_bg, ios_stroke) = match theme_idx {
        1 => (
            // Tema Blanco
            Color32::from_rgba_unmultiplied(0, 0, 0, 14),
            Color32::from_rgba_unmultiplied(0, 0, 0, 26),
            accent,
            Color32::from_rgba_unmultiplied(0, 0, 0, 22),
        ),
        2 => (
            // Tema Gris
            Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            Color32::from_rgba_unmultiplied(255, 255, 255, 56),
            accent,
            Color32::from_rgba_unmultiplied(255, 255, 255, 48),
        ),
        _ => (
            // Tema Negro
            Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            Color32::from_rgba_unmultiplied(255, 255, 255, 48),
            accent,
            Color32::from_rgba_unmultiplied(255, 255, 255, 40),
        ),
    };

    visuals.widgets.inactive.rounding = btn_round;
    visuals.widgets.inactive.bg_fill = ios_inactive_bg;
    visuals.widgets.inactive.weak_bg_fill = ios_inactive_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, ios_stroke);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.rounding = btn_round;
    visuals.widgets.hovered.bg_fill = ios_hover_bg;
    visuals.widgets.hovered.weak_bg_fill = ios_hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, accent);
    visuals.widgets.hovered.expansion = 1.5;

    visuals.widgets.active.rounding = btn_round;
    visuals.widgets.active.bg_fill = ios_active_bg;
    visuals.widgets.active.weak_bg_fill = ios_active_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, accent);
    visuals.widgets.active.expansion = 0.5;

    visuals.selection.bg_fill = accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.visuals = visuals;
    ctx.set_style(style);
}
