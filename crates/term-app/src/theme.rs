use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use term_core::{AgentKind, SessionStatus};

pub const BG_ROOT: Color32 = Color32::from_rgb(6, 6, 8);
pub const BG_TERMINAL: Color32 = Color32::from_rgb(8, 8, 10);
pub const BG_CHROME: Color32 = Color32::from_rgb(12, 12, 15);
pub const BG_CARD: Color32 = Color32::from_rgb(15, 15, 18);
pub const BG_HOVER: Color32 = Color32::from_rgb(24, 24, 30);
pub const BG_ACTIVE: Color32 = Color32::from_rgb(32, 32, 40);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(30, 30, 37);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(52, 52, 64);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 242, 247);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(144, 144, 158);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(92, 92, 106);

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(77, 166, 255);
pub const BAR_INPUT_GRAY: Color32 = Color32::from_rgb(104, 104, 116);
pub const SPARK_BAR: Color32 = Color32::from_rgb(96, 96, 108);

pub const DELTA_POS_TEXT: Color32 = Color32::from_rgb(74, 222, 128);
pub const DELTA_POS_BG: Color32 = Color32::from_rgba_premultiplied(20, 52, 34, 220);
pub const DELTA_NEG_TEXT: Color32 = Color32::from_rgb(248, 113, 113);
pub const DELTA_NEG_BG: Color32 = Color32::from_rgba_premultiplied(58, 22, 24, 220);

pub const STATUS_WORKING: Color32 = Color32::from_rgb(245, 158, 11);
pub const STATUS_WAITING: Color32 = Color32::from_rgb(56, 189, 248);
pub const STATUS_DONE: Color32 = Color32::from_rgb(74, 222, 128);

pub fn apply_waston_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG_ROOT;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_TERMINAL;
    visuals.faint_bg_color = BG_CHROME;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(56, 120, 210, 120);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BLUE);

    visuals.widgets.noninteractive.bg_fill = BG_CHROME;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CHROME;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = BG_ACTIVE;
    visuals.widgets.active.weak_bg_fill = BG_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(0);
    ctx.set_style(style);
}

pub fn vendor_color(vendor: &str) -> Color32 {
    match vendor.to_lowercase().as_str() {
        "google" => Color32::from_rgb(79, 140, 255),
        "anthropic" => Color32::from_rgb(217, 119, 87),
        "openai" => Color32::from_rgb(16, 163, 127),
        "xai" => Color32::from_rgb(155, 135, 245),
        _ => Color32::from_rgb(130, 130, 148),
    }
}

pub fn status_color(status: SessionStatus) -> Color32 {
    match status {
        SessionStatus::Working => STATUS_WORKING,
        SessionStatus::Waiting => STATUS_WAITING,
        SessionStatus::Done => STATUS_DONE,
    }
}

/// Dibuja un ícono vectorial nítido para cada agente/proveedor sin depender de PNGs externos.
pub fn draw_agent_icon(painter: &egui::Painter, center: Pos2, radius: f32, kind: AgentKind) {
    match kind {
        AgentKind::GeminiCli => draw_sparkle_icon(painter, center, radius, vendor_color("google")),
        AgentKind::Antigravity => {
            let color = Color32::from_rgb(96, 165, 250);
            let top = Pos2::new(center.x, center.y - radius);
            let bl = Pos2::new(center.x - radius * 0.85, center.y + radius * 0.85);
            let br = Pos2::new(center.x + radius * 0.85, center.y + radius * 0.85);
            let mid = Pos2::new(center.x, center.y + radius * 0.25);
            painter.line_segment([bl, top], Stroke::new(1.8_f32, color));
            painter.line_segment([top, br], Stroke::new(1.8_f32, color));
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.42, mid.y),
                    Pos2::new(center.x + radius * 0.42, mid.y),
                ],
                Stroke::new(1.4_f32, Color32::from_rgb(147, 197, 253)),
            );
        }
        AgentKind::Shell => {
            let rect = Rect::from_center_size(center, Vec2::splat(radius * 1.9));
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.2_f32, TEXT_SECONDARY),
                egui::StrokeKind::Inside,
            );
            let p1 = Pos2::new(center.x - radius * 0.45, center.y - radius * 0.35);
            let p2 = Pos2::new(center.x - radius * 0.05, center.y);
            let p3 = Pos2::new(center.x - radius * 0.45, center.y + radius * 0.35);
            painter.line_segment([p1, p2], Stroke::new(1.3_f32, TEXT_PRIMARY));
            painter.line_segment([p2, p3], Stroke::new(1.3_f32, TEXT_PRIMARY));
            painter.line_segment(
                [
                    Pos2::new(center.x + radius * 0.08, center.y + radius * 0.32),
                    Pos2::new(center.x + radius * 0.52, center.y + radius * 0.32),
                ],
                Stroke::new(1.3_f32, ACCENT_BLUE),
            );
        }
    }
}

pub fn draw_vendor_icon(painter: &egui::Painter, center: Pos2, radius: f32, vendor: &str) {
    let color = vendor_color(vendor);
    match vendor.to_lowercase().as_str() {
        "google" => draw_sparkle_icon(painter, center, radius, color),
        "anthropic" => {
            // Estrella radial de 6 puntas
            for i in 0..3 {
                let angle = (i as f32) * std::f32::consts::PI / 3.0;
                let dx = angle.cos() * radius;
                let dy = angle.sin() * radius;
                painter.line_segment(
                    [
                        Pos2::new(center.x - dx, center.y - dy),
                        Pos2::new(center.x + dx, center.y + dy),
                    ],
                    Stroke::new(1.5_f32, color),
                );
            }
        }
        _ => {
            painter.circle_filled(center, radius * 0.55, color);
        }
    }
}

fn draw_sparkle_icon(painter: &egui::Painter, center: Pos2, r: f32, color: Color32) {
    let inner = r * 0.28;
    let pts = vec![
        Pos2::new(center.x, center.y - r),
        Pos2::new(center.x + inner, center.y - inner),
        Pos2::new(center.x + r, center.y),
        Pos2::new(center.x + inner, center.y + inner),
        Pos2::new(center.x, center.y + r),
        Pos2::new(center.x - inner, center.y + inner),
        Pos2::new(center.x - r, center.y),
        Pos2::new(center.x - inner, center.y - inner),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn draw_search_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let c = Pos2::new(center.x - 1.2, center.y - 1.2);
    painter.circle_stroke(c, 3.8, Stroke::new(1.3_f32, color));
    painter.line_segment(
        [
            Pos2::new(c.x + 2.8, c.y + 2.8),
            Pos2::new(center.x + 4.8, center.y + 4.8),
        ],
        Stroke::new(1.4_f32, color),
    );
}

pub fn draw_archive_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let lid = Rect::from_center_size(Pos2::new(center.x, center.y - 3.2), Vec2::new(11.0, 2.8));
    let body = Rect::from_center_size(Pos2::new(center.x, center.y + 1.8), Vec2::new(9.6, 6.8));
    painter.rect_stroke(
        lid,
        CornerRadius::same(1),
        Stroke::new(1.1_f32, color),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        body,
        CornerRadius::same(1),
        Stroke::new(1.1_f32, color),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - 2.0, center.y + 1.4),
            Pos2::new(center.x + 2.0, center.y + 1.4),
        ],
        Stroke::new(1.1_f32, color),
    );
}

pub fn draw_chevron_icon(painter: &egui::Painter, center: Pos2, expanded: bool, color: Color32) {
    let pts = if expanded {
        [
            Pos2::new(center.x - 3.5, center.y - 1.5),
            Pos2::new(center.x, center.y + 2.2),
            Pos2::new(center.x + 3.5, center.y - 1.5),
        ]
    } else {
        [
            Pos2::new(center.x - 1.5, center.y - 3.5),
            Pos2::new(center.x + 2.2, center.y),
            Pos2::new(center.x - 1.5, center.y + 3.5),
        ]
    };
    painter.line_segment([pts[0], pts[1]], Stroke::new(1.3_f32, color));
    painter.line_segment([pts[1], pts[2]], Stroke::new(1.3_f32, color));
}

/// Dibuja el ícono vectorial de caja de herramientas (basado en el SVG 24×24 de caja + engranaje + herramienta).
pub fn draw_tools_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let s = 15.5_f32 / 24.0_f32;
    let pt = |x: f32, y: f32| Pos2::new(center.x + (x - 12.0) * s, center.y + (y - 12.0) * s);
    let stroke = Stroke::new(1.25_f32, color);

    // 1. Herramienta inclinada saliendo por la parte superior derecha
    let right_tool = [
        pt(14.5, 4.06),
        pt(15.2, 2.55),
        pt(16.4, 2.07),
        pt(21.37, 4.07),
        pt(21.93, 5.37),
        pt(19.60, 11.20),
    ];
    for pair in right_tool.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }

    // 2. Engranaje / herramienta asomando por la parte superior izquierda
    let left_gear = [
        pt(15.55, 11.0),
        pt(14.28, 8.90),
        pt(15.59, 7.25),
        pt(15.05, 4.75),
        pt(13.48, 4.08),
        pt(11.45, 4.65),
        pt(10.28, 2.89),
        pt(7.70, 3.05),
        pt(6.61, 3.92),
        pt(6.53, 6.03),
        pt(4.50, 6.60),
        pt(4.35, 9.60),
        pt(6.00, 10.95),
    ];
    for pair in left_gear.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }

    // 3. Cuerpo principal relleno de la caja de herramientas (4..20, 11..21)
    let box_rect = Rect::from_min_max(pt(4.0, 11.0), pt(20.0, 21.0));
    painter.rect_filled(box_rect, CornerRadius::same(2), color);

    // 4. Ranura / broche horizontal central calado (M10 15h4)
    painter.line_segment([pt(9.8, 15.0), pt(14.2, 15.0)], Stroke::new(1.6_f32, BG_CHROME));
}

/// Dibuja una estrellita vectorial nítida de 5 puntas (rellena o contorno) para carpetas favoritas.
pub fn draw_star_icon(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    filled: bool,
    color: Color32,
) {
    let inner_r = radius * 0.44;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
        let r = if i % 2 == 0 { radius } else { inner_r };
        pts.push(Pos2::new(
            center.x + angle.cos() * r,
            center.y + angle.sin() * r,
        ));
    }
    if filled {
        // Dibujar los 5 triángulos desde el centro para evitar artefactos de polígonos cóncavos
        for i in 0..10 {
            let p1 = pts[i];
            let p2 = pts[(i + 1) % 10];
            painter.add(egui::Shape::convex_polygon(
                vec![center, p1, p2],
                color,
                Stroke::NONE,
            ));
        }
    } else {
        for i in 0..10 {
            painter.line_segment([pts[i], pts[(i + 1) % 10]], Stroke::new(1.0_f32, color));
        }
    }
}

/// Dibuja un spinner vectorial animado (arco de ~250°) sin depender de fuentes Unicode.
pub fn draw_spinner_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    time_secs: f64,
    color: Color32,
) {
    let start_angle = (time_secs as f32 * 5.2) % std::f32::consts::TAU;
    let segments = 10usize;
    let sweep = std::f32::consts::PI * 1.45;
    let mut prev = Pos2::new(
        center.x + start_angle.cos() * radius,
        center.y + start_angle.sin() * radius,
    );
    for i in 1..=segments {
        let a = start_angle + sweep * (i as f32 / segments as f32);
        let next = Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius);
        painter.line_segment([prev, next], Stroke::new(1.6_f32, color));
        prev = next;
    }
}

/// Genera un ícono vectorial 32×32 limpio para la barra de tareas y Alt+Tab de Windows.
pub fn waston_app_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let fx = x as f32 - 15.5;
            let fy = y as f32 - 15.5;
            // Fondo cuadrado redondeado oscuro
            let r = 6.0f32;
            let dx = (fx.abs() - (14.5 - r)).max(0.0);
            let dy = (fy.abs() - (14.5 - r)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= r {
                let border = dist > r - 1.2;
                let (cr, cg, cb) = if border { (42, 42, 54) } else { (12, 12, 16) };
                rgba[idx] = cr;
                rgba[idx + 1] = cg;
                rgba[idx + 2] = cb;
                rgba[idx + 3] = 255;

                // Símbolo estilizado ">_" + chispa azul
                let in_chevron = (7..=14).contains(&x)
                    && (10..=22).contains(&y)
                    && ((y as isize - 16).abs() - (13 - x as isize)).abs() <= 1;
                let in_underscore = (16..=24).contains(&x) && (20..=22).contains(&y);
                let in_spark = ((x as isize - 22).abs() + (y as isize - 10).abs()) <= 2;

                if in_chevron {
                    rgba[idx] = 240;
                    rgba[idx + 1] = 240;
                    rgba[idx + 2] = 247;
                } else if in_underscore || in_spark {
                    rgba[idx] = 77;
                    rgba[idx + 1] = 166;
                    rgba[idx + 2] = 255;
                }
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

/// Dibuja un ícono vectorial de engranaje (Ajustes) nítido sin glifos Unicode.
pub fn draw_settings_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let outer_r = 6.0_f32;
    let inner_r = 4.2_f32;
    let teeth = 8;
    for i in 0..teeth {
        let angle = (i as f32) * std::f32::consts::TAU / (teeth as f32);
        let p0 = Pos2::new(
            center.x + angle.cos() * inner_r,
            center.y + angle.sin() * inner_r,
        );
        let p1 = Pos2::new(
            center.x + angle.cos() * outer_r,
            center.y + angle.sin() * outer_r,
        );
        painter.line_segment([p0, p1], Stroke::new(1.8_f32, color));
    }
    painter.circle_stroke(center, inner_r, Stroke::new(1.3_f32, color));
    painter.circle_stroke(center, 1.8_f32, Stroke::new(1.2_f32, color));
}


