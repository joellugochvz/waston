use crate::theme::{
    draw_chevron_icon, draw_search_icon, ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_HOVER, BG_TERMINAL,
    BORDER_STRONG, BORDER_SUBTLE, DELTA_POS_TEXT, STATUS_WORKING, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Stroke, Vec2};
use term_core::{
    filter_quick_commands, CommandCategory, CommandShell, CommandShellFilter,
};

use super::{draw_shell_badge, CommandsPanelAction, CommandsPanelState};

pub(super) fn render_reference_commands(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut CommandsPanelState,
    action: &mut Option<CommandsPanelAction>,
) {
            // 4. Buscador instantáneo (Referencia)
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
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text(
                                    egui::RichText::new(
                                        "Buscar: dir, instalar, carpeta, borrar, git…",
                                    )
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

            ui.add_space(7.0);

            // 5. Píldoras de categoría
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                for cat in CommandCategory::ALL_FILTERS {
                    let active = state.category == cat;
                    let resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new(cat.label_es())
                                .size(10.8)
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

            ui.add_space(7.0);
            ui.separator();
            ui.add_space(5.0);

            // 6. Lista de comandos filtrados con ejemplos de uso prácticos
            let filtered =
                filter_quick_commands(state.shell_filter, state.category, &state.search_query);
            let footer_h = if state.show_shortcuts { 172.0 } else { 36.0 };
            let list_h = (ui.available_height() - footer_h).max(120.0);

            egui::ScrollArea::vertical()
                .id_salt("ref_commands_scroll")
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
                                // Título + insignias coloridas de shell (PS / CMD) + categoría
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(cmd.title)
                                            .size(12.4)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.label(
                                                egui::RichText::new(cmd.category.label_es())
                                                    .size(10.0)
                                                    .color(TEXT_MUTED),
                                            );
                                            match cmd.shell {
                                                CommandShell::PowerShell => {
                                                    draw_shell_badge(
                                                        ui,
                                                        "PS",
                                                        Color32::from_rgb(20, 32, 52),
                                                        ACCENT_BLUE,
                                                    );
                                                }
                                                CommandShell::Cmd => {
                                                    draw_shell_badge(
                                                        ui,
                                                        "CMD",
                                                        Color32::from_rgb(46, 34, 18),
                                                        STATUS_WORKING,
                                                    );
                                                }
                                                CommandShell::Both => {
                                                    draw_shell_badge(
                                                        ui,
                                                        "CMD",
                                                        Color32::from_rgb(46, 34, 18),
                                                        STATUS_WORKING,
                                                    );
                                                    draw_shell_badge(
                                                        ui,
                                                        "PS",
                                                        Color32::from_rgb(20, 32, 52),
                                                        ACCENT_BLUE,
                                                    );
                                                }
                                            }
                                        },
                                    );
                                });

                                ui.label(
                                    egui::RichText::new(cmd.description)
                                        .size(11.0)
                                        .color(TEXT_SECONDARY),
                                );

                                ui.add_space(5.0);

                                // Caja monoespaciada: comando + ejemplo de uso concreto
                                egui::Frame::NONE
                                    .fill(BG_TERMINAL)
                                    .corner_radius(CornerRadius::same(5))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 24, 30)))
                                    .inner_margin(egui::Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            egui::RichText::new(cmd.command.trim())
                                                .font(FontId::monospace(11.6))
                                                .color(ACCENT_BLUE),
                                        );

                                        if cmd.example != cmd.command.trim() {
                                            ui.add_space(3.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                                                ui.label(
                                                    egui::RichText::new("Ej:")
                                                        .size(10.0)
                                                        .strong()
                                                        .color(TEXT_MUTED),
                                                );
                                                ui.label(
                                                    egui::RichText::new(cmd.example)
                                                        .font(FontId::monospace(10.8))
                                                        .color(DELTA_POS_TEXT),
                                                );
                                            });
                                        }

                                        ui.add_space(2.0);
                                        ui.label(
                                            egui::RichText::new(cmd.usage_note)
                                                .size(10.3)
                                                .color(TEXT_SECONDARY),
                                        );
                                    });

                                ui.add_space(6.0);

                                // Botones de acción: Insertar / Ejecutar (si es seguro) / Copiar ej.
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
                                        *action = Some(CommandsPanelAction::InsertCommand(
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
                                            *action = Some(CommandsPanelAction::RunCommand(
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
                                                if is_copied { "Copiado" } else { "Copiar ej." };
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
                                            copy_resp.on_hover_text(
                                                "Copia el ejemplo completo al portapapeles",
                                            );
                                        },
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }
                });

            // 7. Pie fijo colapsable: trucos de teclado (adaptado a PowerShell o CMD)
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
}
