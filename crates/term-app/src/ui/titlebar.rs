use crate::theme::{
    self, draw_agent_icon, status_color, ACCENT_BLUE, BG_ACTIVE, BG_CHROME, BG_HOVER,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand};
use term_core::{AgentKind, SessionId, SessionManager};

pub enum TitlebarAction {
    ToggleSidebar,
    SelectTab(usize),
    CloseTab(SessionId),
    NewTab,
    ToggleCommandsPanel,
    ToggleUsageOverlay,
    ToggleSettings,
    ToggleNotifications,
}

#[allow(clippy::too_many_arguments)]
pub fn render_titlebar(
    ctx: &egui::Context,
    sessions: &SessionManager,
    sidebar_visible: bool,
    usage_open: bool,
    settings_open: bool,
    commands_open: bool,
    notifications_enabled: bool,
) -> Option<TitlebarAction> {
    let mut action = None;

    egui::TopBottomPanel::top("waston_titlebar")
        .exact_height(38.0)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHROME)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            let full_rect = ui.max_rect();
            let controls_width = 138.0; // min + max + close
            let tools_width = 144.0; // commands + stats + settings + bell
            let left_width = if sidebar_visible { 44.0 } else { 112.0 };

            let left_rect = Rect::from_min_size(full_rect.min, Vec2::new(left_width, full_rect.height()));
            let right_controls_rect = Rect::from_min_size(
                Pos2::new(full_rect.max.x - controls_width, full_rect.min.y),
                Vec2::new(controls_width, full_rect.height()),
            );
            let tools_rect = Rect::from_min_size(
                Pos2::new(right_controls_rect.min.x - tools_width, full_rect.min.y),
                Vec2::new(tools_width, full_rect.height()),
            );
            let tabs_rect = Rect::from_min_max(
                Pos2::new(left_rect.max.x, full_rect.min.y),
                Pos2::new(tools_rect.min.x, full_rect.max.y),
            );

            // Zona izquierda: botón colapsar sidebar + nombre Waston si sidebar oculto
            let toggle_rect = Rect::from_center_size(
                Pos2::new(left_rect.min.x + 22.0, left_rect.center().y),
                Vec2::new(28.0, 26.0),
            );
            let toggle_resp = ui.interact(toggle_rect, ui.id().with("sidebar_toggle"), Sense::click());
            if toggle_resp.hovered() {
                ui.painter()
                    .rect_filled(toggle_rect, CornerRadius::same(6), BG_HOVER);
            }
            draw_sidebar_toggle_icon(
                ui.painter(),
                toggle_rect.center(),
                if sidebar_visible { TEXT_PRIMARY } else { TEXT_SECONDARY },
            );
            if toggle_resp.clicked() {
                action = Some(TitlebarAction::ToggleSidebar);
            }
            toggle_resp.on_hover_text("Mostrar u ocultar barra lateral (Ctrl+B)");

            if !sidebar_visible {
                ui.painter().text(
                    Pos2::new(toggle_rect.max.x + 8.0, left_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Waston",
                    egui::FontId::proportional(13.0),
                    TEXT_PRIMARY,
                );
            }

            // Zona central: pestañas + botón '+' + área arrastrable para mover ventana
            let tabs = sessions.tabs();
            let active_idx = sessions.active_tab_index();
            let mut cursor_x = tabs_rect.min.x + 4.0;
            let max_tabs_x = (tabs_rect.max.x - 40.0).max(cursor_x);
            let tab_w = if tabs.is_empty() {
                160.0
            } else {
                ((max_tabs_x - cursor_x) / (tabs.len() as f32)).clamp(100.0, 195.0)
            };

            for (idx, tab) in tabs.iter().enumerate() {
                if cursor_x + 70.0 > max_tabs_x {
                    break;
                }
                let sid = tab.active_pane;
                let pane_count = tab.root.pane_count();
                let (title, agent_kind, status, is_cmd) = sessions
                    .session(sid)
                    .map(|s| (s.title.clone(), s.agent_kind, s.status, s.shell_kind.is_cmd()))
                    .unwrap_or_else(|| {
                        (
                            "Sesión".to_string(),
                            AgentKind::Shell,
                            term_core::SessionStatus::Done,
                            false,
                        )
                    });

                let rect = Rect::from_min_size(
                    Pos2::new(cursor_x, tabs_rect.min.y + 5.0),
                    Vec2::new((tab_w - 4.0).min(max_tabs_x - cursor_x), tabs_rect.height() - 10.0),
                );
                let is_active = idx == active_idx && !usage_open && !settings_open;
                let resp = ui.interact(rect, ui.id().with(("tab", tab.id)), Sense::click());

                let fill = if is_active {
                    BG_ACTIVE
                } else if resp.hovered() {
                    BG_HOVER
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                if is_active {
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, BORDER_SUBTLE),
                        egui::StrokeKind::Inside,
                    );
                }

                // Ícono del agente + spinner animado si está trabajando o punto de estado
                let icon_center = Pos2::new(rect.min.x + 15.0, rect.center().y);
                if status == term_core::SessionStatus::Working {
                    let t = ctx.input(|i| i.time);
                    theme::draw_spinner_arc(
                        ui.painter(),
                        icon_center,
                        5.2,
                        t,
                        status_color(status),
                    );
                } else {
                    draw_agent_icon(ui.painter(), icon_center, 5.2, agent_kind);
                    ui.painter().circle_filled(
                        Pos2::new(icon_center.x + 5.0, icon_center.y + 5.0),
                        2.6,
                        status_color(status),
                    );
                }

                // Botón cerrar pestaña (visible en hover o activa)
                let close_rect = Rect::from_center_size(
                    Pos2::new(rect.max.x - 13.0, rect.center().y),
                    Vec2::splat(16.0),
                );
                let close_resp = ui.interact(
                    close_rect,
                    ui.id().with(("tab_close", tab.id)),
                    Sense::click(),
                );

                let mut display_title = if is_cmd {
                    format!("{title} · CMD")
                } else {
                    title
                };
                if pane_count > 1 {
                    display_title.push_str(&format!(" ({pane_count})"));
                }
                let text_max_x = close_rect.min.x - 4.0;
                let max_chars = ((text_max_x - (rect.min.x + 28.0)) / 7.2).max(4.0) as usize;
                let clipped_title = truncate_chars(&display_title, max_chars);
                ui.painter().text(
                    Pos2::new(rect.min.x + 28.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    clipped_title,
                    egui::FontId::proportional(12.2),
                    if is_active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                );

                if resp.hovered() || close_resp.hovered() || is_active {
                    if close_resp.hovered() {
                        ui.painter().rect_filled(
                            close_rect,
                            CornerRadius::same(4),
                            Color32::from_rgb(48, 48, 58),
                        );
                    }
                    let c = close_rect.center();
                    let s = 3.2;
                    let col = if close_resp.hovered() { TEXT_PRIMARY } else { TEXT_MUTED };
                    ui.painter().line_segment(
                        [Pos2::new(c.x - s, c.y - s), Pos2::new(c.x + s, c.y + s)],
                        Stroke::new(1.2_f32, col),
                    );
                    ui.painter().line_segment(
                        [Pos2::new(c.x + s, c.y - s), Pos2::new(c.x - s, c.y + s)],
                        Stroke::new(1.2_f32, col),
                    );
                }

                if close_resp.clicked() {
                    action = Some(TitlebarAction::CloseTab(sid));
                } else if resp.clicked() {
                    action = Some(TitlebarAction::SelectTab(idx));
                }

                cursor_x += tab_w;
            }

            // Botón '+' nueva pestaña
            let plus_rect = Rect::from_center_size(
                Pos2::new(cursor_x + 14.0, tabs_rect.center().y),
                Vec2::new(26.0, 26.0),
            );
            if plus_rect.max.x <= tabs_rect.max.x {
                let plus_resp = ui.interact(plus_rect, ui.id().with("new_tab_btn"), Sense::click());
                if plus_resp.hovered() {
                    ui.painter()
                        .rect_filled(plus_rect, CornerRadius::same(6), BG_HOVER);
                }
                let c = plus_rect.center();
                let col = if plus_resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY };
                ui.painter().line_segment(
                    [Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 5.0, c.y)],
                    Stroke::new(1.4_f32, col),
                );
                ui.painter().line_segment(
                    [Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x, c.y + 5.0)],
                    Stroke::new(1.4_f32, col),
                );
                if plus_resp.clicked() {
                    action = Some(TitlebarAction::NewTab);
                }
                plus_resp.on_hover_text("Nueva sesión (Ctrl+T)");
            }

            // Espacio vacío de la barra de pestañas: arrastrar ventana / doble clic maximizar
            let drag_start_x = (plus_rect.max.x + 6.0).min(tabs_rect.max.x);
            if tabs_rect.max.x - drag_start_x > 8.0 {
                let drag_rect = Rect::from_min_max(
                    Pos2::new(drag_start_x, tabs_rect.min.y),
                    tabs_rect.max,
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    ui.id().with("titlebar_drag"),
                    Sense::click_and_drag(),
                );
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                }
            }

            // Herramientas derecha: Comandos rápidos + Uso de agentes + Ajustes + notificaciones
            let cmd_rect = Rect::from_center_size(
                Pos2::new(tools_rect.min.x + 20.0, tools_rect.center().y),
                Vec2::new(30.0, 26.0),
            );
            let cmd_resp = ui.interact(cmd_rect, ui.id().with("commands_btn"), Sense::click());
            if commands_open && !usage_open && !settings_open {
                ui.painter().rect_filled(
                    cmd_rect,
                    CornerRadius::same(6),
                    Color32::from_rgba_premultiplied(30, 58, 96, 220),
                );
            } else if cmd_resp.hovered() {
                ui.painter()
                    .rect_filled(cmd_rect, CornerRadius::same(6), BG_HOVER);
            }
            theme::draw_tools_icon(
                ui.painter(),
                cmd_rect.center(),
                if commands_open && !usage_open && !settings_open {
                    ACCENT_BLUE
                } else {
                    TEXT_SECONDARY
                },
            );
            if cmd_resp.clicked() {
                action = Some(TitlebarAction::ToggleCommandsPanel);
            }
            cmd_resp.on_hover_text(
                "Herramientas: navegación de carpetas y comandos rápidos (Ctrl+Shift+K / F1)",
            );

            let stats_rect = Rect::from_center_size(
                Pos2::new(tools_rect.min.x + 54.0, tools_rect.center().y),
                Vec2::new(30.0, 26.0),
            );
            let stats_resp = ui.interact(stats_rect, ui.id().with("usage_btn"), Sense::click());
            if usage_open {
                ui.painter().rect_filled(
                    stats_rect,
                    CornerRadius::same(6),
                    Color32::from_rgba_premultiplied(30, 58, 96, 220),
                );
            } else if stats_resp.hovered() {
                ui.painter()
                    .rect_filled(stats_rect, CornerRadius::same(6), BG_HOVER);
            }
            draw_bars_chart_icon(
                ui.painter(),
                stats_rect.center(),
                if usage_open { ACCENT_BLUE } else { TEXT_SECONDARY },
            );
            if stats_resp.clicked() {
                action = Some(TitlebarAction::ToggleUsageOverlay);
            }
            stats_resp.on_hover_text("Uso de agentes y tokens (Ctrl+Shift+U)");

            let settings_rect = Rect::from_center_size(
                Pos2::new(tools_rect.min.x + 88.0, tools_rect.center().y),
                Vec2::new(30.0, 26.0),
            );
            let settings_resp =
                ui.interact(settings_rect, ui.id().with("settings_btn"), Sense::click());
            if settings_open {
                ui.painter().rect_filled(
                    settings_rect,
                    CornerRadius::same(6),
                    Color32::from_rgba_premultiplied(30, 58, 96, 220),
                );
            } else if settings_resp.hovered() {
                ui.painter()
                    .rect_filled(settings_rect, CornerRadius::same(6), BG_HOVER);
            }
            theme::draw_settings_icon(
                ui.painter(),
                settings_rect.center(),
                if settings_open {
                    ACCENT_BLUE
                } else {
                    TEXT_SECONDARY
                },
            );
            if settings_resp.clicked() {
                action = Some(TitlebarAction::ToggleSettings);
            }
            settings_resp.on_hover_text("Ajustes de Waston (Ctrl+,)");

            let bell_rect = Rect::from_center_size(
                Pos2::new(tools_rect.min.x + 122.0, tools_rect.center().y),
                Vec2::new(28.0, 26.0),
            );
            let bell_resp = ui.interact(bell_rect, ui.id().with("bell_btn"), Sense::click());
            if bell_resp.hovered() {
                ui.painter()
                    .rect_filled(bell_rect, CornerRadius::same(6), BG_HOVER);
            }
            draw_bell_icon(
                ui.painter(),
                bell_rect.center(),
                if notifications_enabled {
                    TEXT_PRIMARY
                } else {
                    TEXT_MUTED
                },
                notifications_enabled,
            );
            if bell_resp.clicked() {
                action = Some(TitlebarAction::ToggleNotifications);
            }
            bell_resp.on_hover_text(if notifications_enabled {
                "Notificaciones de Windows activadas (clic para silenciar)"
            } else {
                "Notificaciones silenciadas (clic para activar)"
            });

            // Controles de ventana estilo Windows 11 oscuro (Minimizar, Maximizar, Cerrar)
            let btn_w = controls_width / 3.0;
            let min_rect = Rect::from_min_size(right_controls_rect.min, Vec2::new(btn_w, full_rect.height()));
            let max_rect = Rect::from_min_size(
                Pos2::new(min_rect.max.x, full_rect.min.y),
                Vec2::new(btn_w, full_rect.height()),
            );
            let close_rect = Rect::from_min_size(
                Pos2::new(max_rect.max.x, full_rect.min.y),
                Vec2::new(btn_w, full_rect.height()),
            );

            // Minimizar
            let min_resp = ui.interact(min_rect, ui.id().with("win_min"), Sense::click());
            if min_resp.hovered() {
                ui.painter().rect_filled(min_rect, CornerRadius::ZERO, BG_HOVER);
            }
            ui.painter().line_segment(
                [
                    Pos2::new(min_rect.center().x - 5.0, min_rect.center().y),
                    Pos2::new(min_rect.center().x + 5.0, min_rect.center().y),
                ],
                Stroke::new(1.2_f32, TEXT_SECONDARY),
            );
            if min_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }

            // Maximizar / Restaurar
            let max_resp = ui.interact(max_rect, ui.id().with("win_max"), Sense::click());
            if max_resp.hovered() {
                ui.painter().rect_filled(max_rect, CornerRadius::ZERO, BG_HOVER);
            }
            let sq = Rect::from_center_size(max_rect.center(), Vec2::splat(9.0));
            ui.painter().rect_stroke(
                sq,
                CornerRadius::ZERO,
                Stroke::new(1.2_f32, TEXT_SECONDARY),
                egui::StrokeKind::Inside,
            );
            if max_resp.clicked() {
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }

            // Cerrar
            let close_resp = ui.interact(close_rect, ui.id().with("win_close"), Sense::click());
            if close_resp.hovered() {
                ui.painter().rect_filled(
                    close_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgb(212, 36, 48),
                );
            }
            let c = close_rect.center();
            let col = if close_resp.hovered() {
                Color32::WHITE
            } else {
                TEXT_SECONDARY
            };
            ui.painter().line_segment(
                [Pos2::new(c.x - 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 4.5)],
                Stroke::new(1.25_f32, col),
            );
            ui.painter().line_segment(
                [Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x - 4.5, c.y + 4.5)],
                Stroke::new(1.25_f32, col),
            );
            if close_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });

    action
}

fn draw_sidebar_toggle_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let rect = Rect::from_center_size(center, Vec2::new(14.0, 12.0));
    painter.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.2_f32, color),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x + 4.5, rect.min.y + 1.0),
            Pos2::new(rect.min.x + 4.5, rect.max.y - 1.0),
        ],
        Stroke::new(1.2_f32, color),
    );
}

fn draw_bars_chart_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let bars = [(-4.5f32, 6.0f32), (0.0, 11.0), (4.5, 8.0)];
    let base_y = center.y + 5.5;
    for (dx, h) in bars {
        let r = Rect::from_min_max(
            Pos2::new(center.x + dx - 1.5, base_y - h),
            Pos2::new(center.x + dx + 1.5, base_y),
        );
        painter.rect_filled(r, CornerRadius::same(1), color);
    }
}

fn draw_bell_icon(painter: &egui::Painter, center: Pos2, color: Color32, enabled: bool) {
    painter.circle_stroke(Pos2::new(center.x, center.y - 1.0), 4.5, Stroke::new(1.2_f32, color));
    painter.line_segment(
        [
            Pos2::new(center.x - 5.5, center.y + 3.5),
            Pos2::new(center.x + 5.5, center.y + 3.5),
        ],
        Stroke::new(1.2_f32, color),
    );
    if !enabled {
        painter.line_segment(
            [
                Pos2::new(center.x - 6.0, center.y - 5.5),
                Pos2::new(center.x + 6.0, center.y + 5.5),
            ],
            Stroke::new(1.3_f32, theme::DELTA_NEG_TEXT),
        );
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars <= 1 {
        "…".to_string()
    } else {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}
