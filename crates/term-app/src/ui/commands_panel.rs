use crate::theme::{
    draw_chevron_icon, draw_search_icon, ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_CHROME, BG_HOVER,
    BG_TERMINAL, BORDER_STRONG, BORDER_SUBTLE, DELTA_POS_TEXT, STATUS_WORKING, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Stroke, Vec2};
use term_core::{filter_quick_commands, CommandCategory, CommandShell, CommandShellFilter};

pub enum CommandsPanelAction {
    Close,
    /// Escribe el comando en la terminal SIN Enter para editarlo antes de correr.
    InsertCommand(String),
    /// Escribe el comando y pulsa Enter (solo comandos seguros sin placeholders).
    RunCommand(String),
}

pub struct CommandsPanelState {
    pub search_query: String,
    pub shell_filter: CommandShellFilter,
    pub category: CommandCategory,
    pub focus_search: bool,
    pub show_shortcuts: bool,
    pub copied_feedback: Option<(String, std::time::Instant)>,
}

impl Default for CommandsPanelState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            shell_filter: CommandShellFilter::PowerShell,
            category: CommandCategory::All,
            focus_search: false,
            show_shortcuts: false,
            copied_feedback: None,
        }
    }
}

pub fn render_commands_panel(
    ctx: &egui::Context,
    state: &mut CommandsPanelState,
) -> Option<CommandsPanelAction> {
    let mut action = None;

    if let Some((_, ts)) = &state.copied_feedback {
        if ts.elapsed().as_secs_f32() > 1.8 {
            state.copied_feedback = None;
        }
    }

    egui::SidePanel::right("waston_commands_panel")
        .exact_width(362.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHROME)
                .inner_margin(egui::Margin::symmetric(14, 12))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Cabecera del panel
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Comandos rápidos")
                            .size(15.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new("Referencia PowerShell y CMD · clic para insertar")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (esc_rect, esc_resp) =
                        ui.allocate_exact_size(Vec2::new(36.0, 24.0), Sense::click());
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
                        FontId::monospace(10.5),
                        TEXT_SECONDARY,
                    );
                    if esc_resp.clicked() {
                        action = Some(CommandsPanelAction::Close);
                    }
                });
            });

            ui.add_space(9.0);

            // Selector de consola: PowerShell | CMD | Todos
            ui.horizontal(|ui| {
                let pill_w = ((ui.available_width() - 12.0) / 3.0).max(70.0);
                for shell_f in CommandShellFilter::ALL_FILTERS {
                    let active = state.shell_filter == shell_f;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(pill_w, 25.0), Sense::click());
                    let fill = if active {
                        BG_ACTIVE
                    } else if resp.hovered() {
                        BG_HOVER
                    } else {
                        BG_CARD
                    };
                    let stroke = if active {
                        match shell_f {
                            CommandShellFilter::Cmd => Color32::from_rgb(120, 86, 36),
                            _ => BORDER_STRONG,
                        }
                    } else {
                        BORDER_SUBTLE
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, stroke),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        shell_f.label_es(),
                        FontId::proportional(11.3),
                        if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                    );
                    if resp.clicked() {
                        state.shell_filter = shell_f;
                    }
                }
            });

            ui.add_space(8.0);

            // Buscador instantáneo
            egui::Frame::NONE
                .fill(BG_CARD)
                .corner_radius(CornerRadius::same(7))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_r, _) =
                            ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                        draw_search_icon(ui.painter(), icon_r.center(), TEXT_MUTED);
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text(
                                    egui::RichText::new("Buscar: dir, instalar, carpeta, borrar, git…")
                                        .color(TEXT_MUTED),
                                )
                                .frame(false)
                                .desired_width(ui.available_width() - 20.0),
                        );
                        if state.focus_search {
                            edit.request_focus();
                            state.focus_search = false;
                        }
                        if !state.search_query.is_empty()
                            && ui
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

            ui.add_space(8.0);

            // Píldoras de categoría
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                for cat in CommandCategory::ALL_FILTERS {
                    let active = state.category == cat;
                    let resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new(cat.label_es())
                                .size(11.0)
                                .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_CARD })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if active { BORDER_STRONG } else { BORDER_SUBTLE },
                        ))
                        .corner_radius(CornerRadius::same(12)),
                    );
                    if resp.clicked() {
                        state.category = cat;
                    }
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            // Lista de comandos filtrados
            let filtered =
                filter_quick_commands(state.shell_filter, state.category, &state.search_query);
            let footer_h = if state.show_shortcuts { 172.0 } else { 36.0 };
            let list_h = (ui.available_height() - footer_h).max(120.0);

            egui::ScrollArea::vertical()
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("No se encontraron comandos")
                                    .size(12.5)
                                    .color(TEXT_MUTED),
                            );
                        });
                    }

                    for cmd in filtered {
                        egui::Frame::NONE
                            .fill(BG_CARD)
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                // Título + insignia de shell (PS / CMD / PS·CMD) + categoría
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(cmd.title)
                                            .size(12.5)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new(cmd.category.label_es())
                                                    .size(10.0)
                                                    .color(TEXT_MUTED),
                                            );
                                            let (badge_bg, badge_fg) = match cmd.shell {
                                                CommandShell::PowerShell => (
                                                    Color32::from_rgb(20, 32, 52),
                                                    ACCENT_BLUE,
                                                ),
                                                CommandShell::Cmd => (
                                                    Color32::from_rgb(46, 34, 18),
                                                    STATUS_WORKING,
                                                ),
                                                CommandShell::Both => {
                                                    (Color32::from_rgb(24, 24, 32), TEXT_SECONDARY)
                                                }
                                            };
                                            egui::Frame::NONE
                                                .fill(badge_bg)
                                                .corner_radius(CornerRadius::same(4))
                                                .inner_margin(egui::Margin::symmetric(5, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(cmd.shell.badge())
                                                            .font(FontId::monospace(9.2))
                                                            .color(badge_fg),
                                                    );
                                                });
                                        },
                                    );
                                });

                                ui.label(
                                    egui::RichText::new(cmd.description)
                                        .size(11.2)
                                        .color(TEXT_SECONDARY),
                                );

                                ui.add_space(5.0);

                                // Caja de ejemplo monoespaciada
                                egui::Frame::NONE
                                    .fill(BG_TERMINAL)
                                    .corner_radius(CornerRadius::same(5))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 24, 30)))
                                    .inner_margin(egui::Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            egui::RichText::new(cmd.example)
                                                .font(FontId::monospace(11.5))
                                                .color(ACCENT_BLUE),
                                        );
                                    });

                                ui.add_space(6.0);

                                // Botones de acción: Insertar / Ejecutar (si es seguro) / Copiar
                                ui.horizontal(|ui| {
                                    let ins_resp = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new("Insertar")
                                                .size(11.0)
                                                .color(TEXT_PRIMARY),
                                        )
                                        .fill(BG_HOVER)
                                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                        .corner_radius(CornerRadius::same(5)),
                                    );
                                    if ins_resp.clicked() {
                                        action = Some(CommandsPanelAction::InsertCommand(
                                            cmd.command.to_string(),
                                        ));
                                    }
                                    ins_resp.on_hover_text(
                                        "Escribe el comando en la terminal sin ejecutarlo todavía",
                                    );

                                    if cmd.safe_to_run {
                                        let run_resp = ui.add(
                                            egui::Button::new(
                                                egui::RichText::new("Ejecutar")
                                                    .size(11.0)
                                                    .color(DELTA_POS_TEXT),
                                            )
                                            .fill(Color32::from_rgba_premultiplied(20, 46, 32, 220))
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgb(38, 86, 56),
                                            ))
                                            .corner_radius(CornerRadius::same(5)),
                                        );
                                        if run_resp.clicked() {
                                            action = Some(CommandsPanelAction::RunCommand(
                                                cmd.command.to_string(),
                                            ));
                                        }
                                        run_resp.on_hover_text(
                                            "Ejecuta este comando seguro inmediatamente",
                                        );
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let is_copied = state
                                                .copied_feedback
                                                .as_ref()
                                                .is_some_and(|(t, _)| t == cmd.example);
                                            let copy_label =
                                                if is_copied { "Copiado" } else { "Copiar" };
                                            let copy_resp = ui.add(
                                                egui::Button::new(
                                                    egui::RichText::new(copy_label)
                                                        .size(11.0)
                                                        .color(if is_copied {
                                                            DELTA_POS_TEXT
                                                        } else {
                                                            TEXT_MUTED
                                                        }),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            );
                                            if copy_resp.clicked() {
                                                ctx.copy_text(cmd.example.to_string());
                                                state.copied_feedback = Some((
                                                    cmd.example.to_string(),
                                                    std::time::Instant::now(),
                                                ));
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }
                });

            // Pie fijo colapsable: trucos de teclado (adaptado a PowerShell o CMD)
            let is_cmd_view = state.shell_filter == CommandShellFilter::Cmd;
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);

            let (row_r, row_resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
            if row_resp.hovered() {
                ui.painter()
                    .rect_filled(row_r, CornerRadius::same(5), BG_HOVER);
            }
            draw_chevron_icon(
                ui.painter(),
                egui::Pos2::new(row_r.min.x + 10.0, row_r.center().y),
                state.show_shortcuts,
                TEXT_SECONDARY,
            );
            let footer_label = if is_cmd_view {
                "Trucos de teclado CMD"
            } else {
                "Trucos de teclado PowerShell"
            };
            ui.painter().text(
                egui::Pos2::new(row_r.min.x + 22.0, row_r.center().y),
                egui::Align2::LEFT_CENTER,
                footer_label,
                FontId::proportional(11.5),
                if row_resp.hovered() {
                    TEXT_PRIMARY
                } else {
                    TEXT_SECONDARY
                },
            );
            if row_resp.clicked() {
                state.show_shortcuts = !state.show_shortcuts;
            }

            if state.show_shortcuts {
                ui.add_space(4.0);
                egui::Frame::NONE
                    .fill(BG_CARD)
                    .corner_radius(CornerRadius::same(7))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let shortcuts: [(&str, &str); 5] = if is_cmd_view {
                            [
                                ("Tab", "Autocompleta archivos y carpetas"),
                                ("↑ / ↓", "Recorre tu historial de comandos"),
                                ("F7", "Abre historial visual de comandos CMD"),
                                ("Ctrl+C", "Detiene un comando en curso"),
                                ("Ctrl+Shift+U", "Abrir panel Uso de agentes"),
                            ]
                        } else {
                            [
                                ("Tab", "Autocompleta carpetas y comandos"),
                                ("↑ / ↓", "Recorre tu historial de comandos"),
                                ("Ctrl+R", "Busca en comandos anteriores"),
                                ("Ctrl+C", "Detiene un comando en curso"),
                                ("Ctrl+Shift+U", "Abrir panel Uso de agentes"),
                            ]
                        };
                        for (key, desc) in shortcuts {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(key)
                                        .font(FontId::monospace(10.5))
                                        .color(ACCENT_BLUE),
                                );
                                ui.label(
                                    egui::RichText::new(desc).size(10.8).color(TEXT_SECONDARY),
                                );
                            });
                        }
                    });
            }
        });

    action
}
