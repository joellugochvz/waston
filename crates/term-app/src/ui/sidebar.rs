use crate::theme::{
    draw_agent_icon, draw_archive_icon, draw_search_icon, draw_spinner_arc, status_color,
    ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_CHROME, BG_HOVER, BORDER_STRONG, BORDER_SUBTLE,
    DELTA_NEG_TEXT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::BTreeMap;
use std::time::Duration;
use term_core::{AgentKind, SessionId, SessionManager, SessionStatus, SessionSummary, ShellKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarFilter {
    #[default]
    All,
    Waiting,
    Working,
}

pub enum SidebarAction {
    NewShellSession,
    NewAntigravitySession,
    NewGeminiSession,
    SetDefaultShell(ShellKind),
    FocusSession(SessionId),
    ArchiveSession(SessionId),
    ReopenArchived(SessionId),
    DeleteArchived(SessionId),
    ClearArchived,
    OpenUsageOverlay,
    OpenCommandsPanel,
}

#[derive(Default)]
pub struct SidebarState {
    pub search_query: String,
    pub filter: SidebarFilter,
    pub show_archived: bool,
    pub focus_search: bool,
}

pub fn render_sidebar(
    ctx: &egui::Context,
    sessions: &SessionManager,
    default_shell: ShellKind,
    state: &mut SidebarState,
) -> Option<SidebarAction> {
    let mut action = None;
    let summaries = sessions.active_summaries();
    let active_id = sessions.active_session_id();
    let archived_count = sessions.archived_count();
    let time_secs = ctx.input(|i| i.time);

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
        .exact_width(262.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHROME)
                .inner_margin(egui::Margin::symmetric(10, 10))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // 1. Botón principal "Nueva sesión" + botón rápido Antigravity CLI (agy)
            ui.horizontal(|ui| {
                let btn_w = ui.available_width() - 34.0;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 30.0), Sense::click());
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
                resp.on_hover_text(format!(
                    "Abrir nueva consola {} (Ctrl+T)",
                    if default_shell.is_cmd() {
                        "CMD"
                    } else {
                        "PowerShell"
                    }
                ));

                // Lanzar Antigravity CLI (`agy`) directo
                let (a_rect, a_resp) =
                    ui.allocate_exact_size(Vec2::new(28.0, 30.0), Sense::click());
                ui.painter().rect_filled(
                    a_rect,
                    CornerRadius::same(7),
                    if a_resp.hovered() { BG_ACTIVE } else { BG_CARD },
                );
                ui.painter().rect_stroke(
                    a_rect,
                    CornerRadius::same(7),
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                draw_agent_icon(ui.painter(), a_rect.center(), 5.8, AgentKind::Antigravity);
                if a_resp.clicked() {
                    action = Some(SidebarAction::NewAntigravitySession);
                }
                a_resp.on_hover_text("Nueva sesión con Antigravity CLI (agy)");
            });

            ui.add_space(6.0);

            // 2. Selector rápido PowerShell ↔ CMD para nuevas sesiones
            ui.horizontal(|ui| {
                let half_w = (ui.available_width() - 6.0) / 2.0;
                let is_cmd = default_shell.is_cmd();
                draw_shell_switch_pill(ui, half_w, "PowerShell", !is_cmd, || {
                    action = Some(SidebarAction::SetDefaultShell(ShellKind::PowerShell7));
                });
                draw_shell_switch_pill(ui, half_w, "CMD", is_cmd, || {
                    action = Some(SidebarAction::SetDefaultShell(ShellKind::Cmd));
                });
            });

            ui.add_space(6.0);

            // 3. Buscador
            egui::Frame::NONE
                .fill(BG_CARD)
                .corner_radius(CornerRadius::same(7))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_r, _) =
                            ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                        draw_search_icon(ui.painter(), icon_r.center(), TEXT_MUTED);
                        let hint = if state.show_archived {
                            "Buscar en archivadas"
                        } else {
                            "Buscar agentes"
                        };
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text(egui::RichText::new(hint).color(TEXT_MUTED))
                                .frame(false)
                                .desired_width(ui.available_width() - 38.0),
                        );
                        if state.focus_search {
                            edit.request_focus();
                            state.focus_search = false;
                        }
                        if state.search_query.is_empty() {
                            ui.label(egui::RichText::new("Ctrl+K").size(9.5).color(TEXT_MUTED));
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

            // 4. Cabecera contextual: filtros de sesiones activas O barra de Archivadas
            if state.show_archived {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("< Activas")
                                    .size(11.0)
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        state.show_archived = false;
                    }

                    ui.label(
                        egui::RichText::new(format!("Archivadas ({archived_count})"))
                            .size(11.2)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );

                    if archived_count > 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let clear_resp = ui.add(
                                egui::Button::new(
                                    egui::RichText::new("Limpiar")
                                        .size(10.5)
                                        .color(DELTA_NEG_TEXT),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                            );
                            if clear_resp.clicked() {
                                action = Some(SidebarAction::ClearArchived);
                            }
                            clear_resp.on_hover_text("Vaciar todas las sesiones archivadas");
                        });
                    }
                });
            } else {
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
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // 5. Cuerpo scrollable: vista de Archivadas (tarjetas útiles) o Activas agrupadas
            let footer_height = 72.0;
            let scroll_height = (ui.available_height() - footer_height).max(80.0);
            let query = state.search_query.trim().to_lowercase();

            egui::ScrollArea::vertical()
                .max_height(scroll_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if state.show_archived {
                        render_archived_cards(ui, sessions, &query, &mut action);
                    } else {
                        render_active_sessions(
                            ui,
                            &summaries,
                            active_id,
                            state.filter,
                            &query,
                            time_secs,
                            &mut action,
                        );
                    }
                });

            // 6. Pie fijo del sidebar: accesos rápidos + botón Archivadas
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                let (arch_row, arch_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 28.0),
                    Sense::click(),
                );
                if state.show_archived {
                    ui.painter()
                        .rect_filled(arch_row, CornerRadius::same(6), BG_ACTIVE);
                    ui.painter().rect_stroke(
                        arch_row,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, BORDER_SUBTLE),
                        egui::StrokeKind::Inside,
                    );
                } else if arch_resp.hovered() {
                    ui.painter()
                        .rect_filled(arch_row, CornerRadius::same(6), BG_HOVER);
                }
                draw_archive_icon(
                    ui.painter(),
                    Pos2::new(arch_row.min.x + 14.0, arch_row.center().y),
                    if state.show_archived {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    },
                );
                ui.painter().text(
                    Pos2::new(arch_row.min.x + 28.0, arch_row.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Archivadas",
                    egui::FontId::proportional(12.0),
                    if state.show_archived {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    },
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

                // Accesos rápidos inferiores
                ui.horizontal(|ui| {
                    if quick_icon_button(ui, "Lanzar Antigravity CLI (agy)", |p, c| {
                        draw_agent_icon(p, c, 5.5, AgentKind::Antigravity);
                    }) {
                        action = Some(SidebarAction::NewAntigravitySession);
                    }
                    if quick_icon_button(ui, "Lanzar Gemini CLI", |p, c| {
                        draw_agent_icon(p, c, 5.5, AgentKind::GeminiCli);
                    }) {
                        action = Some(SidebarAction::NewGeminiSession);
                    }
                    if quick_icon_button(ui, "Nueva consola (PowerShell / CMD)", |p, c| {
                        draw_agent_icon(p, c, 5.5, AgentKind::Shell);
                    }) {
                        action = Some(SidebarAction::NewShellSession);
                    }
                    if quick_icon_button(ui, "Abrir Uso de agentes (Ctrl+Shift+U)", |p, c| {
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

fn render_active_sessions(
    ui: &mut egui::Ui,
    summaries: &[SessionSummary],
    active_id: Option<SessionId>,
    filter: SidebarFilter,
    query: &str,
    time_secs: f64,
    action: &mut Option<SidebarAction>,
) {
    let mut grouped: BTreeMap<String, Vec<&SessionSummary>> = BTreeMap::new();

    for s in summaries {
        let status_match = match filter {
            SidebarFilter::All => true,
            SidebarFilter::Waiting => s.status == SessionStatus::Waiting,
            SidebarFilter::Working => s.status == SessionStatus::Working,
        };
        if !status_match {
            continue;
        }
        if !query.is_empty()
            && !s.title.to_lowercase().contains(query)
            && !s.project_name.to_lowercase().contains(query)
            && !s.status_snippet.to_lowercase().contains(query)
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
        return;
    }

    for (project, items) in grouped {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(project).size(11.0).color(TEXT_MUTED));
        ui.add_space(2.0);

        for item in items {
            let is_active = Some(item.id) == active_id;
            let (row_rect, row_resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());

            let fill = if is_active {
                BG_ACTIVE
            } else if row_resp.hovered() {
                BG_HOVER
            } else {
                Color32::TRANSPARENT
            };
            ui.painter()
                .rect_filled(row_rect, CornerRadius::same(7), fill);

            // Ícono o spinner animado si está ejecutando un comando
            let icon_center = Pos2::new(row_rect.min.x + 15.0, row_rect.min.y + 16.0);
            if item.status == SessionStatus::Working {
                draw_spinner_arc(
                    ui.painter(),
                    icon_center,
                    5.5,
                    time_secs,
                    status_color(item.status),
                );
            } else {
                draw_agent_icon(ui.painter(), icon_center, 5.5, item.agent_kind);
                ui.painter().circle_filled(
                    Pos2::new(icon_center.x + 5.5, icon_center.y + 5.5),
                    2.8,
                    status_color(item.status),
                );
            }

            // Tiempo transcurrido a la derecha (o tiempo del comando activo)
            let elapsed_str = item
                .busy_elapsed
                .map(format_elapsed)
                .unwrap_or_else(|| format_elapsed(item.elapsed));
            ui.painter().text(
                Pos2::new(row_rect.max.x - 8.0, row_rect.min.y + 14.0),
                egui::Align2::RIGHT_CENTER,
                elapsed_str,
                egui::FontId::proportional(10.5),
                if item.status == SessionStatus::Working {
                    status_color(SessionStatus::Working)
                } else {
                    TEXT_MUTED
                },
            );

            // Título + etiqueta CMD si aplica
            let title_display = if item.shell_kind.is_cmd() {
                format!("{} · CMD", item.title)
            } else {
                item.title.clone()
            };
            let title_clipped: String = title_display.chars().take(21).collect();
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
                SessionStatus::Working => TEXT_SECONDARY,
            };
            let snippet_clipped: String = item.status_snippet.chars().take(28).collect();
            ui.painter().text(
                Pos2::new(row_rect.min.x + 30.0, row_rect.min.y + 31.0),
                egui::Align2::LEFT_CENTER,
                snippet_clipped,
                egui::FontId::proportional(11.0),
                snippet_color,
            );

            // Botón archivar al pasar el cursor
            let arch_rect = Rect::from_center_size(
                Pos2::new(row_rect.max.x - 14.0, row_rect.min.y + 31.0),
                Vec2::splat(16.0),
            );
            let arch_resp =
                ui.interact(arch_rect, ui.id().with(("arch", item.id)), Sense::click());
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
                *action = Some(SidebarAction::ArchiveSession(item.id));
            } else if row_resp.clicked() {
                *action = Some(SidebarAction::FocusSession(item.id));
            }
        }
    }
}

fn render_archived_cards(
    ui: &mut egui::Ui,
    sessions: &SessionManager,
    query: &str,
    action: &mut Option<SidebarAction>,
) {
    let archived: Vec<SessionSummary> = sessions
        .archived_summaries()
        .into_iter()
        .rev()
        .filter(|s| {
            query.is_empty()
                || s.title.to_lowercase().contains(query)
                || s.project_name.to_lowercase().contains(query)
                || s.archived_preview.to_lowercase().contains(query)
        })
        .collect();

    if archived.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(if query.is_empty() {
                    "No hay sesiones archivadas"
                } else {
                    "Sin coincidencias en archivadas"
                })
                .size(12.0)
                .color(TEXT_MUTED),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Al cerrar pestañas aparecerán aquí para reabrirlas.")
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
        });
        return;
    }

    for item in archived {
        egui::Frame::NONE
            .fill(BG_CARD)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .inner_margin(egui::Margin::symmetric(9, 8))
            .show(ui, |ui| {
                // Fila superior: ícono + título + badge shell + hace Xm
                ui.horizontal(|ui| {
                    let (ic_r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                    draw_agent_icon(ui.painter(), ic_r.center(), 5.0, item.agent_kind);

                    let title_clipped: String = item.title.chars().take(16).collect();
                    ui.label(
                        egui::RichText::new(title_clipped)
                            .size(12.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ago = item
                            .archived_elapsed
                            .map(|d| format!("hace {}", format_elapsed(d)))
                            .unwrap_or_else(|| format_elapsed(item.elapsed));
                        ui.label(egui::RichText::new(ago).size(10.0).color(TEXT_MUTED));

                        egui::Frame::NONE
                            .fill(BG_ACTIVE)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(4, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(item.shell_kind.short_badge())
                                        .size(9.5)
                                        .color(TEXT_SECONDARY),
                                );
                            });
                    });
                });

                ui.add_space(3.0);

                // Vista previa de la última actividad o comando antes de archivar
                let preview_clipped: String = item.archived_preview.chars().take(34).collect();
                ui.label(
                    egui::RichText::new(preview_clipped)
                        .size(10.8)
                        .color(TEXT_SECONDARY),
                );

                ui.add_space(6.0);

                // Acciones reales: Reabrir en la misma carpeta + Eliminar
                ui.horizontal(|ui| {
                    let reopen_resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new("Reabrir")
                                .size(10.8)
                                .color(ACCENT_BLUE),
                        )
                        .fill(Color32::from_rgba_premultiplied(20, 42, 72, 200))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 74, 122)))
                        .corner_radius(CornerRadius::same(5)),
                    );
                    if reopen_resp.clicked() {
                        *action = Some(SidebarAction::ReopenArchived(item.id));
                    }
                    reopen_resp.on_hover_text(format!(
                        "Reabrir sesión en {}",
                        item.cwd.to_string_lossy()
                    ));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let del_resp = ui.add(
                            egui::Button::new(
                                egui::RichText::new("Eliminar")
                                    .size(10.5)
                                    .color(TEXT_MUTED),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        );
                        if del_resp.clicked() {
                            *action = Some(SidebarAction::DeleteArchived(item.id));
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }
}

fn draw_shell_switch_pill(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    active: bool,
    on_click: impl FnOnce(),
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 23.0), Sense::click());
    let fill = if active {
        BG_ACTIVE
    } else if resp.hovered() {
        BG_HOVER
    } else {
        BG_CARD
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, if active { BORDER_STRONG } else { BORDER_SUBTLE }),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(10.8),
        if active { TEXT_PRIMARY } else { TEXT_MUTED },
    );
    if resp.clicked() {
        on_click();
    }
    resp.on_hover_text(format!("Usar {label} al crear nuevas sesiones"));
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
