use crate::theme::{
    draw_search_icon, ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_HOVER, BG_TERMINAL, BORDER_STRONG,
    BORDER_SUBTLE, DELTA_NEG_TEXT, DELTA_POS_TEXT, STATUS_WORKING, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Stroke, Vec2};
use std::collections::BTreeSet;
use term_core::{CustomCommand, CustomCommandShell, CUSTOM_CATEGORY_PRESETS};

use super::{draw_shell_badge, CommandsPanelAction, CommandsPanelState};

pub(super) fn render_my_commands(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut CommandsPanelState,
    active_is_cmd: bool,
    custom_commands: &[CustomCommand],
    action: &mut Option<CommandsPanelAction>,
) {
                // Apartado "Mis comandos": botón/formulario para guardar + clasificación + listado
                let form_open = state.show_add_form || custom_commands.is_empty();
                if !form_open {
                    let add_resp = ui.add_sized(
                        Vec2::new(ui.available_width(), 26.0),
                        egui::Button::new(
                            egui::RichText::new("+ Guardar nuevo comando")
                                .size(11.3)
                                .strong()
                                .color(DELTA_POS_TEXT),
                        )
                        .fill(Color32::from_rgba_premultiplied(20, 46, 32, 220))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 86, 56)))
                        .corner_radius(CornerRadius::same(6)),
                    );
                    if add_resp.clicked() {
                        state.show_add_form = true;
                        state.draft_shell = if active_is_cmd {
                            CustomCommandShell::Cmd
                        } else {
                            CustomCommandShell::Both
                        };
                    }
                    ui.add_space(7.0);
                } else {
                    egui::Frame::NONE
                        .fill(BG_CARD)
                        .corner_radius(CornerRadius::same(8))
                        .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                        .inner_margin(egui::Margin::symmetric(10, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("Guardar comando frecuente")
                                    .size(11.8)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(5.0);

                            // Campo: comando
                            egui::Frame::NONE
                                .fill(BG_TERMINAL)
                                .corner_radius(CornerRadius::same(5))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .inner_margin(egui::Margin::symmetric(7, 4))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut state.draft_command)
                                            .font(FontId::monospace(11.2))
                                            .hint_text(
                                                egui::RichText::new("Comando (ej: npm run dev)")
                                                    .color(TEXT_MUTED),
                                            )
                                            .frame(false)
                                            .desired_width(ui.available_width()),
                                    );
                                });
                            ui.add_space(5.0);

                            // Campo: para qué lo uso
                            egui::Frame::NONE
                                .fill(BG_TERMINAL)
                                .corner_radius(CornerRadius::same(5))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .inner_margin(egui::Margin::symmetric(7, 4))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut state.draft_purpose)
                                            .hint_text(
                                                egui::RichText::new(
                                                    "¿Para qué lo uso? (ej: Iniciar servidor local)",
                                                )
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                            )
                                            .frame(false)
                                            .desired_width(ui.available_width()),
                                    );
                                });
                            ui.add_space(6.0);

                            // Clasificación: chips rápidos + categoría editable propia
                            ui.label(
                                egui::RichText::new("Clasificación")
                                    .size(10.2)
                                    .color(TEXT_MUTED),
                            );
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                for preset in CUSTOM_CATEGORY_PRESETS {
                                    let selected =
                                        state.draft_category.eq_ignore_ascii_case(preset);
                                    let resp = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new(*preset).size(10.0).color(
                                                if selected {
                                                    TEXT_PRIMARY
                                                } else {
                                                    TEXT_SECONDARY
                                                },
                                            ),
                                        )
                                        .fill(if selected { BG_ACTIVE } else { BG_TERMINAL })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if selected { ACCENT_BLUE } else { BORDER_SUBTLE },
                                        ))
                                        .corner_radius(CornerRadius::same(10)),
                                    );
                                    if resp.clicked() {
                                        state.draft_category = (*preset).to_string();
                                    }
                                }
                            });
                            ui.add_space(4.0);
                            egui::Frame::NONE
                                .fill(BG_TERMINAL)
                                .corner_radius(CornerRadius::same(5))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .inner_margin(egui::Margin::symmetric(7, 3))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut state.draft_category)
                                            .hint_text(
                                                egui::RichText::new(
                                                    "O escribe tu propia categoría…",
                                                )
                                                .size(10.5)
                                                .color(TEXT_MUTED),
                                            )
                                            .frame(false)
                                            .desired_width(ui.available_width()),
                                    );
                                });
                            ui.add_space(6.0);

                            // Consola compatible + botón Guardar / Cancelar
                            ui.horizontal(|ui| {
                                for sh in CustomCommandShell::ALL {
                                    let active = state.draft_shell == sh;
                                    let resp = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new(sh.label_es()).size(10.0).color(
                                                if active { TEXT_PRIMARY } else { TEXT_MUTED },
                                            ),
                                        )
                                        .fill(if active { BG_ACTIVE } else { BG_TERMINAL })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if active { BORDER_STRONG } else { BORDER_SUBTLE },
                                        ))
                                        .corner_radius(CornerRadius::same(5)),
                                    );
                                    if resp.clicked() {
                                        state.draft_shell = sh;
                                    }
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let can_save = !state.draft_command.trim().is_empty();
                                        let save_resp = ui.add_enabled(
                                            can_save,
                                            egui::Button::new(
                                                egui::RichText::new("Guardar")
                                                    .size(11.0)
                                                    .strong()
                                                    .color(if can_save {
                                                        DELTA_POS_TEXT
                                                    } else {
                                                        TEXT_MUTED
                                                    }),
                                            )
                                            .fill(Color32::from_rgba_premultiplied(20, 46, 32, 220))
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgb(38, 86, 56),
                                            ))
                                            .corner_radius(CornerRadius::same(5)),
                                        );
                                        if save_resp.clicked() {
                                            *action = Some(CommandsPanelAction::AddCustomCommand {
                                                command: state.draft_command.trim().to_string(),
                                                purpose: state.draft_purpose.trim().to_string(),
                                                category: state.draft_category.trim().to_string(),
                                                shell: state.draft_shell,
                                            });
                                            state.draft_command.clear();
                                            state.draft_purpose.clear();
                                            state.show_add_form = false;
                                        }

                                        if !custom_commands.is_empty()
                                            && ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new("Cancelar")
                                                            .size(10.5)
                                                            .color(TEXT_MUTED),
                                                    )
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE),
                                                )
                                                .clicked()
                                        {
                                            state.show_add_form = false;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(7.0);
                }

                // Buscador en Mis comandos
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
                            ui.add(
                                egui::TextEdit::singleline(&mut state.search_query)
                                    .hint_text(
                                        egui::RichText::new("Buscar en mis comandos…")
                                            .color(TEXT_MUTED),
                                    )
                                    .frame(false)
                                    .desired_width(ui.available_width() - 20.0),
                            );
                            if !state.search_query.is_empty()
                                && ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("×")
                                                .size(12.0)
                                                .color(TEXT_SECONDARY),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                            {
                                state.search_query.clear();
                            }
                        });
                    });

                // Píldoras dinámicas de clasificación basadas en los comandos guardados
                let used_categories: BTreeSet<String> = custom_commands
                    .iter()
                    .map(|c| c.category.clone())
                    .collect();
                if !used_categories.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                        let all_active = state.my_category_filter.is_empty();
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Todos").size(10.6).color(if all_active {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    }),
                                )
                                .fill(if all_active { BG_ACTIVE } else { BG_CARD })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if all_active {
                                        BORDER_STRONG
                                    } else {
                                        BORDER_SUBTLE
                                    },
                                ))
                                .corner_radius(CornerRadius::same(12)),
                            )
                            .clicked()
                        {
                            state.my_category_filter.clear();
                        }

                        for cat in &used_categories {
                            let active = state.my_category_filter.eq_ignore_ascii_case(cat);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(cat).size(10.6).color(if active {
                                            TEXT_PRIMARY
                                        } else {
                                            TEXT_SECONDARY
                                        }),
                                    )
                                    .fill(if active { BG_ACTIVE } else { BG_CARD })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if active { BORDER_STRONG } else { BORDER_SUBTLE },
                                    ))
                                    .corner_radius(CornerRadius::same(12)),
                                )
                                .clicked()
                            {
                                state.my_category_filter = cat.clone();
                            }
                        }
                    });
                }

                ui.add_space(7.0);
                ui.separator();
                ui.add_space(5.0);

                // Listado filtrado de Mis comandos
                let q = state.search_query.trim().to_lowercase();
                let my_filtered: Vec<&CustomCommand> = custom_commands
                    .iter()
                    .filter(|c| c.shell.matches_filter(state.shell_filter))
                    .filter(|c| {
                        state.my_category_filter.is_empty()
                            || c.category.eq_ignore_ascii_case(&state.my_category_filter)
                    })
                    .filter(|c| {
                        q.is_empty()
                            || c.command.to_lowercase().contains(&q)
                            || c.purpose.to_lowercase().contains(&q)
                            || c.category.to_lowercase().contains(&q)
                    })
                    .collect();

                let footer_h = if state.show_shortcuts { 172.0 } else { 36.0 };
                let list_h = (ui.available_height() - footer_h).max(110.0);

                egui::ScrollArea::vertical()
                    .id_salt("my_commands_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if my_filtered.is_empty() {
                            ui.add_space(16.0);
                            ui.vertical_centered(|ui| {
                                let msg = if custom_commands.is_empty() {
                                    "Aún no has guardado comandos personales."
                                } else {
                                    "No hay comandos que coincidan con el filtro."
                                };
                                ui.label(egui::RichText::new(msg).size(11.8).color(TEXT_MUTED));
                            });
                        }

                        for cmd in my_filtered {
                            egui::Frame::NONE
                                .fill(BG_CARD)
                                .corner_radius(CornerRadius::same(8))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .inner_margin(egui::Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    // Propósito ("¿Para qué lo uso?") + badges de shell + categoría
                                    ui.horizontal(|ui| {
                                        let heading = if cmd.purpose.is_empty() {
                                            "Comando guardado"
                                        } else {
                                            cmd.purpose.as_str()
                                        };
                                        ui.label(
                                            egui::RichText::new(heading)
                                                .size(12.2)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                ui.label(
                                                    egui::RichText::new(&cmd.category)
                                                        .size(10.0)
                                                        .color(TEXT_MUTED),
                                                );
                                                match cmd.shell {
                                                    CustomCommandShell::PowerShell => {
                                                        draw_shell_badge(
                                                            ui,
                                                            "PS",
                                                            Color32::from_rgb(20, 32, 52),
                                                            ACCENT_BLUE,
                                                        );
                                                    }
                                                    CustomCommandShell::Cmd => {
                                                        draw_shell_badge(
                                                            ui,
                                                            "CMD",
                                                            Color32::from_rgb(46, 34, 18),
                                                            STATUS_WORKING,
                                                        );
                                                    }
                                                    CustomCommandShell::Both => {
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

                                    ui.add_space(4.0);

                                    // Caja monoespaciada con el comando guardado
                                    egui::Frame::NONE
                                        .fill(BG_TERMINAL)
                                        .corner_radius(CornerRadius::same(5))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgb(24, 24, 30),
                                        ))
                                        .inner_margin(egui::Margin::symmetric(8, 5))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                egui::RichText::new(&cmd.command)
                                                    .font(FontId::monospace(11.4))
                                                    .color(ACCENT_BLUE),
                                            );
                                        });

                                    ui.add_space(6.0);

                                    // Acciones: Insertar / Ejecutar / Copiar / Eliminar
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Insertar")
                                                        .size(11.0)
                                                        .color(TEXT_PRIMARY),
                                                )
                                                .fill(BG_HOVER)
                                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                .corner_radius(CornerRadius::same(5)),
                                            )
                                            .clicked()
                                        {
                                            *action = Some(CommandsPanelAction::InsertCommand(
                                                cmd.command.clone(),
                                            ));
                                        }

                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Ejecutar")
                                                        .size(11.0)
                                                        .color(DELTA_POS_TEXT),
                                                )
                                                .fill(Color32::from_rgba_premultiplied(
                                                    20, 46, 32, 220,
                                                ))
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    Color32::from_rgb(38, 86, 56),
                                                ))
                                                .corner_radius(CornerRadius::same(5)),
                                            )
                                            .clicked()
                                        {
                                            *action = Some(CommandsPanelAction::RunCommand(
                                                cmd.command.clone(),
                                            ));
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            egui::RichText::new("Eliminar")
                                                                .size(10.6)
                                                                .color(DELTA_NEG_TEXT),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE),
                                                    )
                                                    .clicked()
                                                {
                                                    *action = Some(
                                                        CommandsPanelAction::DeleteCustomCommand(
                                                            cmd.id.clone(),
                                                        ),
                                                    );
                                                }

                                                let is_copied = state
                                                    .copied_feedback
                                                    .as_ref()
                                                    .is_some_and(|(t, _)| t == &cmd.command);
                                                let copy_label = if is_copied {
                                                    "Copiado"
                                                } else {
                                                    "Copiar"
                                                };
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            egui::RichText::new(copy_label)
                                                                .size(10.6)
                                                                .color(if is_copied {
                                                                    DELTA_POS_TEXT
                                                                } else {
                                                                    TEXT_MUTED
                                                                }),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE),
                                                    )
                                                    .clicked()
                                                {
                                                    ctx.copy_text(cmd.command.clone());
                                                    state.copied_feedback = Some((
                                                        cmd.command.clone(),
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
}
