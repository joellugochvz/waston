use crate::theme::{
    draw_agent_icon, draw_vendor_icon, vendor_color, ACCENT_BLUE, BAR_INPUT_GRAY, BG_ACTIVE,
    BG_CARD, BG_HOVER, BG_ROOT, BORDER_STRONG, BORDER_SUBTLE, DELTA_NEG_BG, DELTA_NEG_TEXT,
    DELTA_POS_BG, DELTA_POS_TEXT, SPARK_BAR, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use term_core::AgentKind;
use term_telemetry::{
    format_count, format_date_short_es, format_delta, format_duration_ms, format_tokens,
    weekday_letter_es, weekday_short_es, DashboardStats, TimeRange,
};

pub enum UsageOverlayAction {
    Close,
    SetRange(TimeRange),
    ToggleAgentFilter(String),
    ClearAgentFilter,
    ToggleDemoMode(bool),
    RescanNow,
}

/// Panel overlay 'Uso de agentes' fiel al 100% a la primera captura (sin USD, en español).
pub fn render_usage_overlay(
    ui: &mut egui::Ui,
    stats: Option<&DashboardStats>,
    current_range: TimeRange,
) -> Option<UsageOverlayAction> {
    let mut action = None;

    // Fondo negro profundo a pantalla completa
    let full_rect = ui.max_rect();
    ui.painter().rect_filled(full_rect, CornerRadius::ZERO, BG_ROOT);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(28, 20))
                .show(ui, |ui| {
                    // 1. CABECERA
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Uso de agentes")
                                        .size(19.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                if let Some(st) = stats {
                                    if st.is_demo {
                                        let label = if st.has_real_data {
                                            "Demo · Ver reales"
                                        } else {
                                            "Datos de ejemplo"
                                        };
                                        let resp = ui.add(
                                            egui::Button::new(
                                                egui::RichText::new(label)
                                                    .size(10.5)
                                                    .color(ACCENT_BLUE),
                                            )
                                            .fill(Color32::from_rgba_premultiplied(20, 42, 72, 210))
                                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 78, 128)))
                                            .corner_radius(CornerRadius::same(10)),
                                        );
                                        if resp.clicked() && st.has_real_data {
                                            action = Some(UsageOverlayAction::ToggleDemoMode(false));
                                        }
                                        resp.on_hover_text(if st.has_real_data {
                                            "Cambiar a tus logs locales reales"
                                        } else {
                                            "Aún no se detectaron logs en ~/.gemini; mostrando vista de ejemplo"
                                        });
                                    } else {
                                        let resp = ui.add(
                                            egui::Button::new(
                                                egui::RichText::new("Demo")
                                                    .size(10.5)
                                                    .color(TEXT_MUTED),
                                            )
                                            .fill(BG_CARD)
                                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                            .corner_radius(CornerRadius::same(10)),
                                        );
                                        if resp.clicked() {
                                            action = Some(UsageOverlayAction::ToggleDemoMode(true));
                                        }
                                    }

                                    if let Some(ref agent) = st.selected_agent {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(format!("{agent}  ×"))
                                                        .size(11.0)
                                                        .color(TEXT_PRIMARY),
                                                )
                                                .fill(BG_ACTIVE)
                                                .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                                .corner_radius(CornerRadius::same(10)),
                                            )
                                            .clicked()
                                        {
                                            action = Some(UsageOverlayAction::ClearAgentFilter);
                                        }
                                    }
                                }
                            });

                            let date_sub = stats
                                .map(|st| format!("{} – hoy", format_date_short_es(st.start_date)))
                                .unwrap_or_else(|| "Cargando telemetría…".to_string());
                            ui.label(
                                egui::RichText::new(date_sub)
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // Badge 'esc'
                            let (esc_rect, esc_resp) =
                                ui.allocate_exact_size(Vec2::new(38.0, 26.0), Sense::click());
                            ui.painter().rect_filled(
                                esc_rect,
                                CornerRadius::same(6),
                                if esc_resp.hovered() { BG_ACTIVE } else { BG_CARD },
                            );
                            ui.painter().rect_stroke(
                                esc_rect,
                                CornerRadius::same(6),
                                Stroke::new(1.0_f32, BORDER_SUBTLE),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                esc_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "esc",
                                FontId::monospace(11.0),
                                TEXT_SECONDARY,
                            );
                            if esc_resp.clicked() {
                                action = Some(UsageOverlayAction::Close);
                            }

                            ui.add_space(6.0);

                            // Botón refrescar logs
                            let (ref_rect, ref_resp) =
                                ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                            if ref_resp.hovered() {
                                ui.painter()
                                    .rect_filled(ref_rect, CornerRadius::same(6), BG_HOVER);
                            }
                            ui.painter().text(
                                ref_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "↻",
                                FontId::proportional(14.0),
                                if ref_resp.hovered() { TEXT_PRIMARY } else { TEXT_MUTED },
                            );
                            if ref_resp.clicked() {
                                action = Some(UsageOverlayAction::RescanNow);
                            }
                            ref_resp.on_hover_text("Re-escanear logs locales ahora");

                            ui.add_space(8.0);

                            // Selector segmentado: 7 días | 30 días | 90 días | Todo
                            egui::Frame::NONE
                                .fill(BG_CARD)
                                .corner_radius(CornerRadius::same(7))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .inner_margin(egui::Margin::same(3))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        for r in TimeRange::ALL_VARIANTS.into_iter().rev() {
                                            let active = r == current_range;
                                            let resp = ui.add(
                                                egui::Button::new(
                                                    egui::RichText::new(r.label_es())
                                                        .size(12.0)
                                                        .color(if active {
                                                            TEXT_PRIMARY
                                                        } else {
                                                            TEXT_SECONDARY
                                                        }),
                                                )
                                                .fill(if active {
                                                    BG_ACTIVE
                                                } else {
                                                    Color32::TRANSPARENT
                                                })
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(5)),
                                            );
                                            if resp.clicked() && !active {
                                                action = Some(UsageOverlayAction::SetRange(r));
                                            }
                                        }
                                    });
                                });
                        });
                    });

                    ui.add_space(18.0);

                    let Some(st) = stats else {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                egui::RichText::new("Indexando historial de agentes…")
                                    .size(14.0)
                                    .color(TEXT_SECONDARY),
                            );
                        });
                        return;
                    };

                    // 2. FILA DE 4 TARJETAS KPI
                    let total_w = ui.available_width();
                    let gap = 12.0;
                    let card_w = ((total_w - gap * 3.0) / 4.0).max(160.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        draw_kpi_card(
                            ui,
                            card_w,
                            "TOKENS DE ENTRADA",
                            &format_tokens(st.input_kpi.total),
                            st.input_kpi.delta_pct,
                            &format!("{:.0}% desde caché", st.cache_pct),
                            &st.input_kpi.sparkline,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            "TOKENS DE SALIDA",
                            &format_tokens(st.output_kpi.total),
                            st.output_kpi.delta_pct,
                            &format!("{} por turno", format_tokens(st.output_per_turn.round() as u64)),
                            &st.output_kpi.sparkline,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            "TAREAS",
                            &format_count(st.tasks_kpi.total),
                            st.tasks_kpi.delta_pct,
                            &format!("{} turnos", format_count(st.total_turns)),
                            &st.tasks_kpi.sparkline,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            "TIEMPO DE AGENTE",
                            &format_duration_ms(st.time_kpi.total),
                            st.time_kpi.delta_pct,
                            &format!("hasta {} a la vez", st.max_concurrent.max(1)),
                            &st.time_kpi.sparkline,
                        );
                    });

                    ui.add_space(24.0);

                    // 3. FILA CENTRAL: TOKENS POR DÍA (izquierda) + CUÁNDO TRABAJAN (derecha)
                    let mid_gap = 28.0;
                    let left_w = ((total_w - mid_gap) * 0.55).max(260.0);
                    let right_w = ((total_w - mid_gap) - left_w).max(240.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = mid_gap;

                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 195.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                draw_tokens_by_day_section(ui, st, left_w);
                            },
                        );

                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 195.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                draw_heatmap_section(ui, st, right_w);
                            },
                        );
                    });

                    ui.add_space(26.0);

                    // 4. FILA INFERIOR: MODELOS (izquierda) + AGENTES (derecha)
                    let bot_gap = 32.0;
                    let col_w = ((total_w - bot_gap) * 0.5).max(260.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = bot_gap;

                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 260.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                draw_models_section(ui, st, col_w);
                            },
                        );

                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 260.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                if let Some(clicked_agent) = draw_agents_section(ui, st, col_w) {
                                    action =
                                        Some(UsageOverlayAction::ToggleAgentFilter(clicked_agent));
                                }
                            },
                        );
                    });
                });
        });

    action
}

fn draw_kpi_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    big_value: &str,
    delta: Option<f64>,
    subtitle: &str,
    sparkline: &[u64],
) {
    let height = 128.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, CornerRadius::same(10), BG_CARD);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    let pad = 14.0;
    // Etiqueta superior
    painter.text(
        Pos2::new(rect.min.x + pad, rect.min.y + pad + 4.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::proportional(10.5),
        TEXT_MUTED,
    );

    // Badge de variación porcentual (+999% verde / -12% rojo)
    if let Some(delta_text) = format_delta(delta) {
        let is_pos = delta.unwrap_or(0.0) >= 0.0;
        let badge_w = (delta_text.len() as f32 * 6.5 + 12.0).max(40.0);
        let badge_rect = Rect::from_min_size(
            Pos2::new(rect.max.x - pad - badge_w, rect.min.y + pad - 5.0),
            Vec2::new(badge_w, 19.0),
        );
        painter.rect_filled(
            badge_rect,
            CornerRadius::same(9),
            if is_pos { DELTA_POS_BG } else { DELTA_NEG_BG },
        );
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            delta_text,
            FontId::proportional(10.5),
            if is_pos { DELTA_POS_TEXT } else { DELTA_NEG_TEXT },
        );
    }

    // Valor principal grande
    painter.text(
        Pos2::new(rect.min.x + pad, rect.min.y + 49.0),
        egui::Align2::LEFT_CENTER,
        big_value,
        FontId::proportional(28.0),
        TEXT_PRIMARY,
    );

    // Subtítulo
    painter.text(
        Pos2::new(rect.min.x + pad, rect.min.y + 74.0),
        egui::Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.5),
        TEXT_MUTED,
    );

    // Mini sparkline de barras en el fondo de la tarjeta
    let spark_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + pad, rect.max.y - 34.0),
        Pos2::new(rect.max.x - pad, rect.max.y - 10.0),
    );
    if !sparkline.is_empty() {
        let max_v = sparkline.iter().copied().max().unwrap_or(1).max(1) as f32;
        let n = sparkline.len();
        let slot_w = spark_rect.width() / n as f32;
        let bar_w = (slot_w * 0.62).clamp(2.0, 8.0);
        for (i, &val) in sparkline.iter().enumerate() {
            let ratio = val as f32 / max_v;
            let bar_h = if val == 0 {
                1.5
            } else {
                (ratio * spark_rect.height()).max(2.5)
            };
            let x = spark_rect.min.x + i as f32 * slot_w + (slot_w - bar_w) * 0.5;
            let r = Rect::from_min_max(
                Pos2::new(x, spark_rect.max.y - bar_h),
                Pos2::new(x + bar_w, spark_rect.max.y),
            );
            let col = if val == 0 {
                Color32::from_rgb(36, 36, 44)
            } else {
                SPARK_BAR
            };
            painter.rect_filled(r, CornerRadius::same(1), col);
        }
    }
}

fn draw_tokens_by_day_section(ui: &mut egui::Ui, st: &DashboardStats, width: f32) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("TOKENS POR DÍA")
                .size(11.0)
                .color(TEXT_MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} de {} días con agentes · {}/día",
                    st.active_days,
                    st.total_days,
                    format_tokens(st.avg_tokens_per_day)
                ))
                .size(11.5)
                .color(TEXT_MUTED),
            );
        });
    });

    ui.add_space(8.0);

    let chart_h = 152.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, chart_h), Sense::hover());
    let painter = ui.painter();

    let axis_w = 54.0;
    let plot = Rect::from_min_max(
        Pos2::new(rect.min.x + axis_w, rect.min.y + 4.0),
        Pos2::new(rect.max.x, rect.max.y - 22.0),
    );
    let mid_y = plot.min.y + plot.height() * 0.62;
    let up_h = (mid_y - plot.min.y - 2.0).max(10.0);
    let down_h = (plot.max.y - mid_y - 2.0).max(10.0);

    // Etiquetas eje izquierdo (máximo entrada gris / máximo salida azul)
    painter.text(
        Pos2::new(rect.min.x, plot.min.y + 6.0),
        egui::Align2::LEFT_CENTER,
        format_tokens(st.max_daily_input),
        FontId::proportional(11.0),
        TEXT_SECONDARY,
    );
    painter.text(
        Pos2::new(rect.min.x, plot.min.y + 20.0),
        egui::Align2::LEFT_CENTER,
        "entrada",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );

    painter.text(
        Pos2::new(rect.min.x, plot.max.y - 18.0),
        egui::Align2::LEFT_CENTER,
        format_tokens(st.max_daily_output),
        FontId::proportional(11.0),
        TEXT_SECONDARY,
    );
    painter.text(
        Pos2::new(rect.min.x, plot.max.y - 4.0),
        egui::Align2::LEFT_CENTER,
        "salida",
        FontId::proportional(10.5),
        ACCENT_BLUE,
    );

    // Línea base horizontal
    painter.line_segment(
        [Pos2::new(plot.min.x, mid_y), Pos2::new(plot.max.x, mid_y)],
        Stroke::new(1.0_f32, BORDER_SUBTLE),
    );

    let max_in = st.max_daily_input.max(1) as f32;
    let max_out = st.max_daily_output.max(1) as f32;
    let n = st.daily.len().max(1);
    let slot_w = plot.width() / n as f32;
    let bar_w = (slot_w * 0.66).clamp(2.5, 16.0);

    let hover_pos = resp.hover_pos();
    let mut hovered_idx = None;

    for (i, day) in st.daily.iter().enumerate() {
        let x0 = plot.min.x + i as f32 * slot_w;
        let bx = x0 + (slot_w - bar_w) * 0.5;
        let is_hovered = hover_pos.is_some_and(|p| p.x >= x0 && p.x < x0 + slot_w && plot.contains(p));
        if is_hovered {
            hovered_idx = Some(i);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(x0, plot.min.y), Pos2::new(x0 + slot_w, plot.max.y)),
                CornerRadius::same(3),
                Color32::from_rgba_premultiplied(255, 255, 255, 12),
            );
        }

        if day.input_tokens > 0 {
            let h = ((day.input_tokens as f32 / max_in) * up_h).max(2.0);
            let r = Rect::from_min_max(
                Pos2::new(bx, mid_y - h - 1.0),
                Pos2::new(bx + bar_w, mid_y - 1.0),
            );
            let col = if is_hovered {
                Color32::from_rgb(168, 168, 184)
            } else {
                BAR_INPUT_GRAY
            };
            painter.rect_filled(r, CornerRadius::same(2), col);
        }

        if day.output_tokens > 0 {
            let h = ((day.output_tokens as f32 / max_out) * down_h).max(2.0);
            let r = Rect::from_min_max(
                Pos2::new(bx, mid_y + 1.5),
                Pos2::new(bx + bar_w, mid_y + 1.5 + h),
            );
            let col = if is_hovered {
                Color32::from_rgb(115, 190, 255)
            } else {
                ACCENT_BLUE
            };
            painter.rect_filled(r, CornerRadius::same(2), col);
        }
    }

    // Fechas en el eje inferior (inicio, centro, hoy)
    if let Some(first) = st.daily.first() {
        painter.text(
            Pos2::new(plot.min.x, rect.max.y - 6.0),
            egui::Align2::LEFT_CENTER,
            format_date_short_es(first.date),
            FontId::proportional(10.5),
            TEXT_MUTED,
        );
    }
    if st.daily.len() >= 3 {
        let mid = &st.daily[st.daily.len() / 2];
        painter.text(
            Pos2::new(plot.center().x, rect.max.y - 6.0),
            egui::Align2::CENTER_CENTER,
            format_date_short_es(mid.date),
            FontId::proportional(10.5),
            TEXT_MUTED,
        );
    }
    painter.text(
        Pos2::new(plot.max.x, rect.max.y - 6.0),
        egui::Align2::RIGHT_CENTER,
        "hoy",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );

    if let Some(idx) = hovered_idx {
        let d = &st.daily[idx];
        resp.on_hover_ui_at_pointer(|ui| {
            ui.label(
                egui::RichText::new(format_date_short_es(d.date))
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(format!("Entrada: {}", format_tokens(d.input_tokens)));
            ui.label(
                egui::RichText::new(format!("Salida: {}", format_tokens(d.output_tokens)))
                    .color(ACCENT_BLUE),
            );
            ui.label(format!("Tareas: {}", d.tasks));
        });
    }
}

fn draw_heatmap_section(ui: &mut egui::Ui, st: &DashboardStats, width: f32) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("CUÁNDO TRABAJAN")
                .size(11.0)
                .color(TEXT_MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let peak = if st.heatmap_max > 0 {
                format!(
                    "más activo {} {} h",
                    weekday_short_es(st.most_active_day),
                    st.most_active_hour
                )
            } else {
                "sin actividad".to_string()
            };
            ui.label(egui::RichText::new(peak).size(11.5).color(TEXT_MUTED));
        });
    });

    ui.add_space(8.0);

    let map_h = 152.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, map_h), Sense::hover());
    let painter = ui.painter();

    let label_w = 18.0;
    let grid_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + label_w, rect.min.y + 2.0),
        Pos2::new(rect.max.x, rect.max.y - 36.0),
    );

    let cell_gap = 2.0;
    let cell_w = ((grid_rect.width() - cell_gap * 23.0) / 24.0).max(4.0);
    let cell_h = ((grid_rect.height() - cell_gap * 6.0) / 7.0).max(8.0);
    let max_v = st.heatmap_max.max(1) as f32;
    let hover_pos = resp.hover_pos();
    let mut hovered_cell = None;

    for (dow, row) in st.heatmap.iter().enumerate() {
        let y = grid_rect.min.y + dow as f32 * (cell_h + cell_gap);
        painter.text(
            Pos2::new(rect.min.x + 2.0, y + cell_h * 0.5),
            egui::Align2::LEFT_CENTER,
            weekday_letter_es(dow),
            FontId::proportional(10.0),
            TEXT_MUTED,
        );

        for (h, &val) in row.iter().enumerate() {
            let x = grid_rect.min.x + h as f32 * (cell_w + cell_gap);
            let cell_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cell_w, cell_h));
            let col = heatmap_color(val, max_v);
            painter.rect_filled(cell_rect, CornerRadius::same(2), col);

            if hover_pos.is_some_and(|p| cell_rect.contains(p)) {
                hovered_cell = Some((dow, h, val));
                painter.rect_stroke(
                    cell_rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0_f32, TEXT_PRIMARY),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    // Etiquetas de horas (0, 6, 12, 18)
    for h in [0usize, 6, 12, 18] {
        let x = grid_rect.min.x + h as f32 * (cell_w + cell_gap);
        painter.text(
            Pos2::new(x, grid_rect.max.y + 10.0),
            egui::Align2::LEFT_CENTER,
            h.to_string(),
            FontId::proportional(10.5),
            TEXT_MUTED,
        );
    }

    // Leyenda inferior derecha: menos ■■■■■ más
    let legend_y = rect.max.y - 8.0;
    let right_x = rect.max.x;
    painter.text(
        Pos2::new(right_x, legend_y),
        egui::Align2::RIGHT_CENTER,
        "más",
        FontId::proportional(10.0),
        TEXT_MUTED,
    );
    let levels = [0.0f32, 0.22, 0.48, 0.75, 1.0];
    let mut sx = right_x - 28.0;
    for &lvl in levels.iter().rev() {
        sx -= 10.0;
        let sr = Rect::from_center_size(Pos2::new(sx, legend_y), Vec2::splat(8.0));
        painter.rect_filled(sr, CornerRadius::same(1), heatmap_color_ratio(lvl));
    }
    painter.text(
        Pos2::new(sx - 10.0, legend_y),
        egui::Align2::RIGHT_CENTER,
        "menos",
        FontId::proportional(10.0),
        TEXT_MUTED,
    );

    if let Some((dow, h, val)) = hovered_cell {
        resp.on_hover_ui_at_pointer(|ui| {
            ui.label(
                egui::RichText::new(format!("{} · {:02}:00–{:02}:59", weekday_short_es(dow), h, h))
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(format!("Tokens totales: {}", format_tokens(val)));
        });
    }
}

fn heatmap_color(val: u64, max_v: f32) -> Color32 {
    if val == 0 {
        return Color32::from_rgb(20, 20, 24);
    }
    heatmap_color_ratio((val as f32 / max_v).sqrt())
}

fn heatmap_color_ratio(ratio: f32) -> Color32 {
    if ratio <= 0.01 {
        Color32::from_rgb(20, 20, 24)
    } else if ratio < 0.25 {
        Color32::from_rgb(48, 48, 56)
    } else if ratio < 0.52 {
        Color32::from_rgb(92, 92, 104)
    } else if ratio < 0.78 {
        Color32::from_rgb(156, 156, 168)
    } else {
        Color32::from_rgb(228, 228, 236)
    }
}

fn draw_models_section(ui: &mut egui::Ui, st: &DashboardStats, width: f32) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("MODELOS").size(11.0).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{} modelos", st.total_model_count))
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        });
    });

    ui.add_space(8.0);

    // Barra horizontal apilada por proveedor (Google, Anthropic, OpenAI...)
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(3), Color32::from_rgb(24, 24, 30));
    let mut x = bar_rect.min.x;
    for (idx, share) in st.vendor_shares.iter().enumerate() {
        let seg_w = (bar_rect.width() * (share.percentage / 100.0)).max(3.0);
        let seg_max_x = (x + seg_w - if idx + 1 < st.vendor_shares.len() { 2.0 } else { 0.0 })
            .min(bar_rect.max.x);
        if seg_max_x > x {
            ui.painter().rect_filled(
                Rect::from_min_max(Pos2::new(x, bar_rect.min.y), Pos2::new(seg_max_x, bar_rect.max.y)),
                CornerRadius::same(3),
                vendor_color(&share.vendor),
            );
        }
        x += seg_w;
    }

    ui.add_space(6.0);

    // Leyenda de proveedores
    ui.horizontal_wrapped(|ui| {
        for share in &st.vendor_shares {
            let (icon_r, _) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
            draw_vendor_icon(ui.painter(), icon_r.center(), 4.8, &share.vendor);
            ui.label(
                egui::RichText::new(format!("{} {:.0}%", share.vendor, share.percentage))
                    .size(11.5)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(6.0);
        }
    });

    ui.add_space(8.0);

    // Cabecera de columnas
    let col_tasks_w = 50.0;
    let col_out_w = 60.0;
    let col_in_w = 60.0;
    let name_w = 152.0f32.min(width * 0.36);
    let track_w = (width - name_w - col_in_w - col_out_w - col_tasks_w - 16.0).max(40.0);

    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
    let p = ui.painter();
    p.text(
        Pos2::new(hdr_rect.max.x - col_tasks_w - col_out_w - 4.0, hdr_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "entrada",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );
    p.text(
        Pos2::new(hdr_rect.max.x - col_tasks_w - 4.0, hdr_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "salida",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );
    p.text(
        Pos2::new(hdr_rect.max.x, hdr_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "tareas",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );

    if st.models.is_empty() {
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("Sin actividad de modelos en este rango.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        return;
    }

    let max_model_tokens = st
        .models
        .first()
        .map(|m| m.input_tokens + m.output_tokens)
        .unwrap_or(1)
        .max(1) as f32;

    let visible_limit = 6usize;
    for row in st.models.iter().take(visible_limit) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
        let p = ui.painter();
        draw_vendor_icon(p, Pos2::new(r.min.x + 8.0, r.center().y), 4.8, &row.vendor);
        let clipped_name: String = if row.model.chars().count() > 24 {
            let mut s: String = row.model.chars().take(23).collect();
            s.push('…');
            s
        } else {
            row.model.clone()
        };
        p.text(
            Pos2::new(r.min.x + 20.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            clipped_name,
            FontId::proportional(12.0),
            TEXT_PRIMARY,
        );

        let ratio = ((row.input_tokens + row.output_tokens) as f32 / max_model_tokens).clamp(0.02, 1.0);
        let bx = r.min.x + name_w + 8.0;
        let bw = (track_w * ratio).max(4.0);
        p.rect_filled(
            Rect::from_center_size(Pos2::new(bx + bw * 0.5, r.center().y), Vec2::new(bw, 5.0)),
            CornerRadius::same(2),
            vendor_color(&row.vendor),
        );

        p.text(
            Pos2::new(r.max.x - col_tasks_w - col_out_w - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_tokens(row.input_tokens),
            FontId::proportional(12.0),
            TEXT_PRIMARY,
        );
        p.text(
            Pos2::new(r.max.x - col_tasks_w - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_tokens(row.output_tokens),
            FontId::proportional(12.0),
            TEXT_SECONDARY,
        );
        p.text(
            Pos2::new(r.max.x, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_count(row.tasks),
            FontId::proportional(12.0),
            TEXT_MUTED,
        );
    }

    if st.models.len() > visible_limit {
        let rest = &st.models[visible_limit..];
        let rest_in: u64 = rest.iter().map(|m| m.input_tokens).sum();
        let rest_out: u64 = rest.iter().map(|m| m.output_tokens).sum();
        let rest_tasks: u64 = rest.iter().map(|m| m.tasks).sum();

        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
        let p = ui.painter();
        p.text(
            Pos2::new(r.min.x + 20.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{} más", rest.len()),
            FontId::proportional(11.5),
            TEXT_MUTED,
        );
        p.text(
            Pos2::new(r.max.x - col_tasks_w - col_out_w - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_tokens(rest_in),
            FontId::proportional(11.5),
            TEXT_MUTED,
        );
        p.text(
            Pos2::new(r.max.x - col_tasks_w - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_tokens(rest_out),
            FontId::proportional(11.5),
            TEXT_MUTED,
        );
        p.text(
            Pos2::new(r.max.x, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_count(rest_tasks),
            FontId::proportional(11.5),
            TEXT_MUTED,
        );
    }
}

fn draw_agents_section(ui: &mut egui::Ui, st: &DashboardStats, width: f32) -> Option<String> {
    let mut clicked_agent = None;

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("AGENTES").size(11.0).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new("haz clic en uno para ver solo su uso")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        });
    });

    ui.add_space(10.0);

    let col_time_w = 56.0;
    let col_out_w = 60.0;
    let col_in_w = 60.0;
    let name_w = 136.0f32.min(width * 0.34);
    let track_w = (width - name_w - col_in_w - col_out_w - col_time_w - 16.0).max(40.0);

    // Cabecera
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
    let p = ui.painter();
    p.text(
        Pos2::new(hdr_rect.max.x - col_time_w - col_out_w - 4.0, hdr_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "entrada",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );
    p.text(
        Pos2::new(hdr_rect.max.x - col_time_w - 4.0, hdr_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "salida",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );
    p.text(
        Pos2::new(hdr_rect.max.x, hdr_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "tiempo",
        FontId::proportional(10.5),
        TEXT_MUTED,
    );

    if st.agents.is_empty() {
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("Sin agentes registrados en este periodo.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        return None;
    }

    let max_agent_tokens = st
        .agents
        .first()
        .map(|a| a.input_tokens + a.output_tokens)
        .unwrap_or(1)
        .max(1) as f32;

    for row in &st.agents {
        let is_selected = st.selected_agent.as_deref() == Some(row.agent_name.as_str());
        let dimmed = st.selected_agent.is_some() && !is_selected;

        let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
        let p = ui.painter();

        if is_selected {
            p.rect_filled(r, CornerRadius::same(6), BG_ACTIVE);
            p.rect_stroke(
                r,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, BORDER_STRONG),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(6), BG_HOVER);
        }

        let icon_kind = match row.provider_id.as_str() {
            "gemini-cli" => AgentKind::GeminiCli,
            "antigravity" => AgentKind::Antigravity,
            _ => AgentKind::Shell,
        };
        draw_agent_icon(p, Pos2::new(r.min.x + 12.0, r.center().y), 5.2, icon_kind);

        let text_col = if dimmed { TEXT_MUTED } else { TEXT_PRIMARY };
        p.text(
            Pos2::new(r.min.x + 26.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            &row.agent_name,
            FontId::proportional(12.2),
            text_col,
        );

        let ratio = ((row.input_tokens + row.output_tokens) as f32 / max_agent_tokens).clamp(0.02, 1.0);
        let bx = r.min.x + name_w + 8.0;
        let bw = (track_w * ratio).max(4.0);
        let bar_col = if is_selected {
            ACCENT_BLUE
        } else if dimmed {
            Color32::from_rgb(56, 56, 66)
        } else {
            Color32::from_rgb(165, 165, 178)
        };
        p.rect_filled(
            Rect::from_center_size(Pos2::new(bx + bw * 0.5, r.center().y), Vec2::new(bw, 5.0)),
            CornerRadius::same(2),
            bar_col,
        );

        p.text(
            Pos2::new(r.max.x - col_time_w - col_out_w - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_tokens(row.input_tokens),
            FontId::proportional(12.0),
            text_col,
        );
        p.text(
            Pos2::new(r.max.x - col_time_w - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_tokens(row.output_tokens),
            FontId::proportional(12.0),
            if dimmed { TEXT_MUTED } else { TEXT_SECONDARY },
        );
        p.text(
            Pos2::new(r.max.x - 4.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            format_duration_ms(row.duration_ms),
            FontId::proportional(12.0),
            TEXT_MUTED,
        );

        if resp.clicked() {
            clicked_agent = Some(row.agent_name.clone());
        }
    }

    clicked_agent
}
