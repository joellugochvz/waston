use crate::theme::{
    draw_agent_icon, draw_archive_icon, draw_search_icon, status_color, ACCENT_BLUE, BG_ACTIVE,
    BG_CARD, BG_CHROME, BG_HOVER, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::BTreeMap;
use std::time::Duration;
use term_core::{AgentKind, SessionId, SessionManager, SessionStatus, SessionSummary};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarFilter {
    All,
    Waiting,
    Working,
}

pub enum SidebarAction {
    NewShellSession,
    NewGeminiSession,
    FocusSession(SessionId),
    ArchiveSession(SessionId),
    OpenUsageOverlay,
    OpenCommandsPanel,
}

pub struct SidebarState {
    pub search_query: String,
    pub filter: SidebarFilter,
    pub show_archived: bool,
    pub focus_search: bool,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            filter: SidebarFilter::All,
            show_archived: false,
            focus_search: false,
        }
    }
}

pub fn render_sidebar(
    ctx: &egui::Context,
    sessions: &SessionManager,
    state: &mut SidebarState,
) -> Option<SidebarAction> {
    let mut action = None;
    let summaries = sessions.active_summaries();
    let active_id = sessions.active_session_id();

    let count_all = summaries.len();
    let count_waiting = summaries
        .iter()
        .filter(|s| s.status == SessionStatus::Waiting)
        .count();
    let count_working = summaries
        .iter()
        .filter(|s| s.status == SessionStatus::Working)
        .count();

    egui::SidePanel::left("waston_sidebar")
        .exact_width(258.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHROME)
                .inner_margin(egui::Margin::symmetric(10, 10))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Botón principal "Nueva sesión" + botón rápido Gemini CLI
            ui.horizontal(|ui| {
                let btn_w = ui.available_width() - 34.0;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(btn_w, 30.0), Sense::click());
                let fill = if resp.hovered() { BG_ACTIVE } else { BG_CARD };
                ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(7),
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(rect.min.x + 10.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "+  Nueva sesión",
                    egui::FontId::proportional(12.5),
                    TEXT_PRIMARY,
                );
                ui.painter().text(
                    Pos2::new(rect.max.x - 10.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "Ctrl+T",
                    egui::FontId::proportional(10.5),
                    TEXT_MUTED,
                );
                if resp.clicked() {
                    action = Some(SidebarAction::NewShellSession);
                }

                // Lanzar Gemini CLI directo
                let (g_rect, g_resp) = ui.allocate_exact_size(Vec2::new(28.0, 30.0), Sense::click());
                ui.painter().rect_filled(
                    g_rect,
                    CornerRadius::same(7),
                    if g_resp.hovered() { BG_ACTIVE } else { BG_CARD },
                );
                ui.painter().rect_stroke(
                    g_rect,
                    CornerRadius::same(7),
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                draw_agent_icon(ui.painter(), g_rect.center(), 6.0, AgentKind::GeminiCli);
                if g_resp.clicked() {
                    action = Some(SidebarAction::NewGeminiSession);
                }
                g_resp.on_hover_text("Nueva sesión con Gemini CLI");
            });

            ui.add_space(6.0);

            // Buscador "Buscar agentes"
            egui::Frame::NONE
                .fill(BG_CARD)
                .corner_radius(CornerRadius::same(7))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                        draw_search_icon(ui.painter(), icon_r.center(), TEXT_MUTED);
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text(
                                    egui::RichText::new("Buscar agentes").color(TEXT_MUTED),
                                )
                                .frame(false)
                                .desired_width(ui.available_width() - 38.0),
                        );
                        if state.focus_search {
                            edit.request_focus();
                            state.focus_search = false;
                        }
                        if state.search_query.is_empty() {
                            ui.label(
                                egui::RichText::new("Ctrl+K")
                                    .size(9.5)
                                    .color(TEXT_MUTED),
                            );
                        } else if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("×").size(12.0).color(TEXT_SECONDARY),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            state.search_query.clear();
                        }
                    });
                });

            ui.add_space(6.0);

            // Filtros: Todos | Esperando | Trabajando
            ui.horizontal(|ui| {
                let pill_w = (ui.available_width() - 8.0) / 3.0;
                let all_label = format!("Todos {count_all}");
                let waiting_label = if count_waiting > 0 {
                    format!("Esp. {count_waiting}")
                } else {
                    "Esperando".to_string()
                };
                let working_label = if count_working > 0 {
                    format!("Trab. {count_working}")
                } else {
                    "Trabajando".to_string()
                };

                draw_filter_pill(
                    ui,
                    pill_w,
                    &all_label,
                    state.filter == SidebarFilter::All,
                    None,
                    || state.filter = SidebarFilter::All,
                );
                draw_filter_pill(
                    ui,
                    pill_w,
                    &waiting_label,
                    state.filter == SidebarFilter::Waiting,
                    Some(status_color(SessionStatus::Waiting)),
                    || state.filter = SidebarFilter::Waiting,
                );
                draw_filter_pill(
                    ui,
                    pill_w,
                    &working_label,
                    state.filter == SidebarFilter::Working,
                    Some(status_color(SessionStatus::Working)),
                    || state.filter = SidebarFilter::Working,
                );
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // Lista de sesiones agrupadas por proyecto/repo
            let footer_height = 72.0;
            let scroll_height = (ui.available_height() - footer_height).max(80.0);

            egui::ScrollArea::vertical()
                .max_height(scroll_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let query = state.search_query.trim().to_lowercase();
                    let mut grouped: BTreeMap<String, Vec<&SessionSummary>> = BTreeMap::new();

                    for s in &summaries {
                        let status_match = match state.filter {
                            SidebarFilter::All => true,
                            SidebarFilter::Waiting => s.status == SessionStatus::Waiting,
                            SidebarFilter::Working => s.status == SessionStatus::Working,
                        };
                        if !status_match {
                            continue;
                        }
                        if !query.is_empty()
                            && !s.title.to_lowercase().contains(&query)
                            && !s.project_name.to_lowercase().contains(&query)
                            && !s.status_snippet.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        grouped.entry(s.project_name.clone()).or_default().push(s);
                    }

                    if grouped.is_empty() {
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("Sin sesiones en este filtro")
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
                        });
                    }

                    for (project, items) in grouped {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(project)
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(2.0);

                        for item in items {
                            let is_active = Some(item.id) == active_id;
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 44.0),
                                Sense::click(),
                            );

                            let fill = if is_active {
                                BG_ACTIVE
                            } else if row_resp.hovered() {
                                BG_HOVER
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter()
                                .rect_filled(row_rect, CornerRadius::same(7), fill);

                            // Ícono de agente + indicador de estado
                            let icon_center =
                                Pos2::new(row_rect.min.x + 15.0, row_rect.min.y + 16.0);
                            draw_agent_icon(ui.painter(), icon_center, 5.5, item.agent_kind);
                            ui.painter().circle_filled(
                                Pos2::new(icon_center.x + 5.5, icon_center.y + 5.5),
                                2.8,
                                status_color(item.status),
                            );

                            // Tiempo transcurrido a la derecha
                            let elapsed_str = format_elapsed(item.elapsed);
                            ui.painter().text(
                                Pos2::new(row_rect.max.x - 8.0, row_rect.min.y + 14.0),
                                egui::Align2::RIGHT_CENTER,
                                elapsed_str,
                                egui::FontId::proportional(10.5),
                                TEXT_MUTED,
                            );

                            // Título de sesión
                            let title_clipped: String = item.title.chars().take(21).collect();
                            ui.painter().text(
                                Pos2::new(row_rect.min.x + 30.0, row_rect.min.y + 14.0),
                                egui::Align2::LEFT_CENTER,
                                title_clipped,
                                egui::FontId::proportional(12.5),
                                if is_active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                            );

                            // Snippet de estado en segunda línea
                            let snippet_color = match item.status {
                                SessionStatus::Done => status_color(SessionStatus::Done),
                                SessionStatus::Waiting => status_color(SessionStatus::Waiting),
                                SessionStatus::Working => TEXT_MUTED,
                            };
                            let snippet_clipped: String =
                                item.status_snippet.chars().take(28).collect();
                            ui.painter().text(
                                Pos2::new(row_rect.min.x + 30.0, row_rect.min.y + 31.0),
                                egui::Align2::LEFT_CENTER,
                                snippet_clipped,
                                egui::FontId::proportional(11.0),
                                snippet_color,
                            );

                            // Acción rápida de archivar al pasar el cursor
                            let arch_rect = Rect::from_center_size(
                                Pos2::new(row_rect.max.x - 14.0, row_rect.min.y + 31.0),
                                Vec2::splat(16.0),
                            );
                            let arch_resp = ui.interact(
                                arch_rect,
                                ui.id().with(("arch", item.id)),
                                Sense::click(),
                            );
                            if row_resp.hovered() || arch_resp.hovered() {
                                ui.painter().text(
                                    arch_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "×",
                                    egui::FontId::proportional(12.0),
                                    if arch_resp.hovered() {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_MUTED
                                    },
                                );
                            }

                            if arch_resp.clicked() {
                                action = Some(SidebarAction::ArchiveSession(item.id));
                            } else if row_resp.clicked() {
                                action = Some(SidebarAction::FocusSession(item.id));
                            }
                        }
                    }

                    // Lista desplegable de sesiones archivadas si está abierta
                    if state.show_archived {
                        let archived = sessions.archived_summaries();
                        if !archived.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Sesiones archivadas")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            for arch in archived.iter().rev().take(12) {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "· {} ({})",
                                        arch.title, arch.project_name
                                    ))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            }
                        }
                    }
                });

            // Pie fijo del sidebar: accesos rápidos + contador de Archivadas
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                // Fila "Archivadas"
                let archived_count = sessions.archived_count();
                let (arch_row, arch_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 28.0),
                    Sense::click(),
                );
                if arch_resp.hovered() {
                    ui.painter()
                        .rect_filled(arch_row, CornerRadius::same(6), BG_HOVER);
                }
                draw_archive_icon(
                    ui.painter(),
                    Pos2::new(arch_row.min.x + 14.0, arch_row.center().y),
                    TEXT_SECONDARY,
                );
                ui.painter().text(
                    Pos2::new(arch_row.min.x + 28.0, arch_row.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Archivadas",
                    egui::FontId::proportional(12.0),
                    TEXT_SECONDARY,
                );
                ui.painter().text(
                    Pos2::new(arch_row.max.x - 8.0, arch_row.center().y),
                    egui::Align2::RIGHT_CENTER,
                    archived_count.to_string(),
                    egui::FontId::proportional(11.5),
                    TEXT_MUTED,
                );
                if arch_resp.clicked() {
                    state.show_archived = !state.show_archived;
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                // Barra compacta de accesos rápidos (como la fila inferior de íconos en la 2ª imagen)
                ui.horizontal(|ui| {
                    if quick_icon_button(ui, "gemini_quick", "Lanzar Gemini CLI", |p, c| {
                        draw_agent_icon(p, c, 5.5, AgentKind::GeminiCli);
                    }) {
                        action = Some(SidebarAction::NewGeminiSession);
                    }
                    if quick_icon_button(ui, "shell_quick", "Nueva consola PowerShell", |p, c| {
                        draw_agent_icon(p, c, 5.5, AgentKind::Shell);
                    }) {
                        action = Some(SidebarAction::NewShellSession);
                    }
                    if quick_icon_button(ui, "stats_quick", "Abrir Uso de agentes (Ctrl+Shift+U)", |p, c| {
                        let base_y = c.y + 5.0;
                        for (dx, h) in [(-4.0f32, 5.5f32), (0.0, 10.0), (4.0, 7.0)] {
                            p.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(c.x + dx - 1.3, base_y - h),
                                    Pos2::new(c.x + dx + 1.3, base_y),
                                ),
                                CornerRadius::same(1),
                                ACCENT_BLUE,
                            );
                        }
                    }) {
                        action = Some(SidebarAction::OpenUsageOverlay);
                    }
                    if quick_icon_button(
                        ui,
                        "commands_quick",
                        "Comandos rápidos PowerShell (Ctrl+Shift+K / F1)",
                        |p, c| {
                            p.text(
                                c,
                                egui::Align2::CENTER_CENTER,
                                "?",
                                egui::FontId::proportional(14.0),
                                TEXT_SECONDARY,
                            );
                        },
                    ) {
                        action = Some(SidebarAction::OpenCommandsPanel);
                    }
                });
            });
        });

    action
}

fn draw_filter_pill(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    active: bool,
    dot_color: Option<Color32>,
    on_click: impl FnOnce(),
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let fill = if active {
        BG_ACTIVE
    } else if resp.hovered() {
        BG_HOVER
    } else {
        BG_CARD
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    if active {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, BORDER_SUBTLE),
            egui::StrokeKind::Inside,
        );
    }

    let mut text_x = rect.center().x;
    if let Some(dot) = dot_color {
        ui.painter()
            .circle_filled(Pos2::new(rect.min.x + 6.5, rect.center().y), 2.4, dot);
        text_x += 4.5;
    }
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(10.5),
        if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );

    if resp.clicked() {
        on_click();
    }
}

fn quick_icon_button(
    ui: &mut egui::Ui,
    id: &str,
    tooltip: &str,
    draw: impl FnOnce(&egui::Painter, Pos2),
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), BG_HOVER);
    }
    draw(ui.painter(), rect.center());
    let clicked = resp.clicked();
    resp.on_hover_text(tooltip);
    let _ = id;
    clicked
}

fn format_elapsed(d: Duration) -> String {
    let secs = d.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else {
        format!("{}h", secs / 3600)
    }
}
