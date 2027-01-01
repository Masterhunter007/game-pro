use eframe::egui::{self, Color32, Pos2, Rect};

/// Dibuja un fondo animado con orbes difuminados estilo aurora / glassmorphism
/// usando los mismos colores de Game Pro (morado, violeta, azul y naranja).
pub fn draw_animated_bg(ctx: &egui::Context, time: f64, theme_idx: u8) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());

    // Color base según el tema (0=Negro, 1=Blanco, 2=Gris)
    let base = match theme_idx {
        1 => Color32::from_rgb(240, 242, 248),
        2 => Color32::from_rgb(38, 40, 50),
        _ => Color32::from_rgb(12, 8, 22),
    };
    painter.rect_filled(rect, 0.0, base);

    // Orbes con movimiento suave (seno/coseno desfasados)
    let t = time as f32;
    let w = rect.width();
    let h = rect.height();

    // Lista de orbes: (x_frac, y_frac, radio_base, color RGB, alpha_base)
    let orbs: [(f32, f32, f32, (u8, u8, u8), u8); 4] = match theme_idx {
        1 => [
            (0.25 + 0.14 * (t * 0.35).sin(), 0.25 + 0.12 * (t * 0.28).cos(), w * 0.34, (168, 85, 247), 45),
            (0.75 + 0.12 * (t * 0.27).cos(), 0.30 + 0.15 * (t * 0.32).sin(), w * 0.32, (249, 136, 42), 40),
            (0.50 + 0.16 * (t * 0.22).sin(), 0.78 + 0.10 * (t * 0.30).cos(), w * 0.36, (99, 102, 241), 40),
            (0.18 + 0.10 * (t * 0.40).cos(), 0.72 + 0.12 * (t * 0.25).sin(), w * 0.26, (236, 72, 153), 35),
        ],
        2 => [
            (0.22 + 0.14 * (t * 0.35).sin(), 0.28 + 0.12 * (t * 0.28).cos(), w * 0.35, (126, 34, 206), 65),
            (0.78 + 0.12 * (t * 0.27).cos(), 0.26 + 0.14 * (t * 0.32).sin(), w * 0.32, (249, 136, 42), 50),
            (0.52 + 0.15 * (t * 0.22).sin(), 0.76 + 0.10 * (t * 0.30).cos(), w * 0.38, (59, 130, 246), 50),
            (0.15 + 0.10 * (t * 0.40).cos(), 0.75 + 0.12 * (t * 0.25).sin(), w * 0.28, (192, 132, 252), 45),
        ],
        _ => [
            // Tema Negro (idéntico a tus capturas)
            (0.25 + 0.14 * (t * 0.35).sin(), 0.22 + 0.12 * (t * 0.28).cos(), w * 0.36, (126, 34, 206), 75), // Violeta
            (0.76 + 0.12 * (t * 0.27).cos(), 0.25 + 0.14 * (t * 0.32).sin(), w * 0.32, (249, 136, 42), 52), // Naranja Game Pro
            (0.50 + 0.16 * (t * 0.22).sin(), 0.80 + 0.10 * (t * 0.30).cos(), w * 0.40, (88, 28, 135), 85),  // Morado profundo
            (0.15 + 0.10 * (t * 0.40).cos(), 0.72 + 0.12 * (t * 0.25).sin(), w * 0.28, (192, 38, 211), 58), // Magenta
        ],
    };

    // Dibujamos capas concéntricas muy suaves para simular desenfoque (blur) real
    let layers = 10;
    for (fx, fy, radius, (r, g, b), max_alpha) in orbs {
        let center = Pos2::new(rect.left() + fx * w, rect.top() + fy * h);
        for i in 0..layers {
            let frac = 1.0 - (i as f32 / layers as f32);
            let cur_r = radius * (0.35 + 0.65 * frac);
            let a = ((max_alpha as f32) * (1.0 - frac * 0.72) / (layers as f32 * 0.55)) as u8;
            painter.circle_filled(center, cur_r, Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }

    // Viñeta sutil para dar profundidad en las esquinas
    let vignette_rect = Rect::from_min_max(rect.min, rect.max);
    let vignette_color = if theme_idx == 1 {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    } else {
        Color32::from_rgba_unmultiplied(6, 4, 14, 65)
    };
    painter.rect_filled(vignette_rect, 0.0, vignette_color);

    // Pedimos repintado fluido para el movimiento continuo
    ctx.request_repaint();
}
