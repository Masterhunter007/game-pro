use eframe::egui::{self, Color32, Rounding, Stroke, Vec2};

pub fn apply_ios_style(ctx: &egui::Context, theme_idx: u8, accent: Color32, bg_fill: Color32) {
    let mut visuals = if theme_idx == 1 {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = bg_fill;

    // Forma de cápsula completa estilo iOS
    let ios_round = Rounding::same(20.0);

    let (inactive_bg, hover_bg, active_bg, border_idle, border_hover, text_idle) = match theme_idx {
        1 => (
            // Tema Blanco (estilo iOS Light)
            Color32::from_rgba_unmultiplied(120, 120, 128, 30),
            Color32::from_rgba_unmultiplied(120, 120, 128, 50),
            accent,
            Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            accent,
            Color32::from_rgb(20, 20, 24),
        ),
        2 => (
            // Tema Gris (estilo iOS Dark Glass)
            Color32::from_rgba_unmultiplied(255, 255, 255, 36),
            Color32::from_rgba_unmultiplied(255, 255, 255, 58),
            accent,
            Color32::from_rgba_unmultiplied(255, 255, 255, 52),
            accent,
            Color32::WHITE,
        ),
        _ => (
            // Tema Negro (estilo iOS Control Center / Glass)
            Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            Color32::from_rgba_unmultiplied(255, 255, 255, 48),
            accent,
            Color32::from_rgba_unmultiplied(255, 255, 255, 42),
            Color32::from_rgba_unmultiplied(255, 255, 255, 110),
            Color32::from_rgb(245, 245, 250),
        ),
    };

    // Botón normal (cápsula translúcida estilo iOS)
    visuals.widgets.inactive.rounding = ios_round;
    visuals.widgets.inactive.bg_fill = inactive_bg;
    visuals.widgets.inactive.weak_bg_fill = inactive_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border_idle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_idle);
    visuals.widgets.inactive.expansion = 0.0;

    // Botón al pasar el cursor (hover suave con halo)
    visuals.widgets.hovered.rounding = ios_round;
    visuals.widgets.hovered.bg_fill = hover_bg;
    visuals.widgets.hovered.weak_bg_fill = hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    visuals.widgets.hovered.expansion = 1.5;

    // Botón presionado (toque táctil estilo iOS)
    visuals.widgets.active.rounding = ios_round;
    visuals.widgets.active.bg_fill = active_bg;
    visuals.widgets.active.weak_bg_fill = active_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 90));
    visuals.widgets.active.fg_stroke = Stroke::new(1.4_f32, Color32::BLACK);
    visuals.widgets.active.expansion = 0.0;

    // Botones seleccionados (tabs, presets, 720p/1080p, 30/60 FPS, temas)
    visuals.selection.bg_fill = accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(20, 14, 10));

    // Campos de texto redondeados también estilo iOS
    visuals.widgets.noninteractive.rounding = Rounding::same(14.0);
    visuals.widgets.open.rounding = ios_round;

    // Espaciado y tamaño táctil de iOS
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(16.0, 8.0);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.interact_size = Vec2::new(40.0, 30.0);
    style.visuals = visuals;
    ctx.set_style(style);
}
