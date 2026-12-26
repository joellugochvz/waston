use crate::theme::{
    draw_chevron_icon, draw_star_icon, ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_HOVER, BG_TERMINAL,
    BORDER_SUBTLE, DELTA_POS_TEXT, STATUS_WAITING, STATUS_WORKING, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Key, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};
use term_core::{build_cd_command, resolve_target_dir, BaseFolderPreset};

use super::{
    folder_short_name, paths_equal_ci, truncate_end, truncate_middle, CommandsPanelAction,
    CommandsPanelState,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_folder_navigation(
    ui: &mut egui::Ui,
    state: &mut CommandsPanelState,
    active_cwd: &Path,
    pinned_default_cwd: Option<&Path>,
    favorite_folders: &[String; 4],
    cd_uses_cmd: bool,
    action: &mut Option<CommandsPanelAction>,
) {
            // 1. Sección superior: Navegación de carpetas
            ui.label(
                egui::RichText::new("Navegación de carpetas")
                    .size(15.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(
                egui::RichText::new("Explora y cambia de directorio sin escribir Users\\…")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );

            ui.add_space(8.0);

            // 2. Tarjeta "Ir rápido a carpeta" sincronizada en vivo con la carpeta actual de la terminal
            let sub_filter = state.subpath_input.trim().to_lowercase();
            let total_folders = state.cached_subfolders.len();
            let matching_subs: Vec<String> = state
                .cached_subfolders
                .iter()
                .filter(|name| {
                    sub_filter.is_empty() || name.to_lowercase().contains(&sub_filter)
                })
                .cloned()
                .collect();

            egui::Frame::NONE
                .fill(BG_CARD)
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::symmetric(10, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    // Cabecera colapsable de la tarjeta + contador en vivo
                    let (hdr_r, hdr_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 20.0),
                        Sense::click(),
                    );
                    draw_chevron_icon(
                        ui.painter(),
                        egui::Pos2::new(hdr_r.min.x + 6.0, hdr_r.center().y),
                        state.show_quick_jump,
                        TEXT_SECONDARY,
                    );
                    ui.painter().text(
                        egui::Pos2::new(hdr_r.min.x + 17.0, hdr_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Ir rápido a carpeta",
                        FontId::proportional(12.0),
                        TEXT_PRIMARY,
                    );
                    let count_text = if !sub_filter.is_empty() {
                        format!("{} / {} carpetas", matching_subs.len(), total_folders)
                    } else if total_folders == 1 {
                        "1 carpeta".to_string()
                    } else {
                        format!("{total_folders} carpetas")
                    };
                    ui.painter().text(
                        egui::Pos2::new(hdr_r.max.x, hdr_r.center().y),
                        egui::Align2::RIGHT_CENTER,
                        count_text,
                        FontId::proportional(10.2),
                        TEXT_MUTED,
                    );
                    if hdr_resp.clicked() {
                        state.show_quick_jump = !state.show_quick_jump;
                    }

                    if state.show_quick_jump {
                        ui.add_space(6.0);

                        // 4 accesos directos de carpetas del usuario
                        ui.horizontal(|ui| {
                            let btn_w = ((ui.available_width() - 18.0) / 4.0).max(68.0);
                            for preset in BaseFolderPreset::ALL {
                                let preset_path = preset.resolve_path();
                                let active = paths_equal_ci(active_cwd, &preset_path);
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::new(btn_w, 24.0), Sense::click());
                                let fill = if active {
                                    BG_ACTIVE
                                } else if resp.hovered() {
                                    BG_HOVER
                                } else {
                                    BG_TERMINAL
                                };
                                ui.painter().rect_filled(r, CornerRadius::same(5), fill);
                                ui.painter().rect_stroke(
                                    r,
                                    CornerRadius::same(5),
                                    Stroke::new(
                                        1.0_f32,
                                        if active { ACCENT_BLUE } else { BORDER_SUBTLE },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    preset.label_es(),
                                    FontId::proportional(10.6),
                                    if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                );
                                if resp.clicked() {
                                    let cmd = build_cd_command(&preset_path, "", cd_uses_cmd);
                                    state.subpath_input.clear();
                                    *action = Some(CommandsPanelAction::NavigateTo {
                                        command: cmd,
                                        target_dir: preset_path.clone(),
                                    });
                                }
                                resp.on_hover_text(format!(
                                    "Ir directo a {} ({})",
                                    preset.label_es(),
                                    preset_path.display()
                                ));
                            }
                        });

                        ui.add_space(5.0);

                        // 4 carpetas favoritas personalizadas con estrellita a la izquierda del nombre
                        ui.horizontal(|ui| {
                            let btn_w = ((ui.available_width() - 18.0) / 4.0).max(68.0);
                            for (slot, raw_path) in favorite_folders.iter().enumerate() {
                                let trimmed = raw_path.trim();
                                let saved_path = if trimmed.is_empty() {
                                    None
                                } else {
                                    Some(PathBuf::from(trimmed))
                                };
                                let is_active = saved_path
                                    .as_deref()
                                    .is_some_and(|p| paths_equal_ci(active_cwd, p));
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::new(btn_w, 24.0), Sense::click());
                                let fill = if is_active {
                                    BG_ACTIVE
                                } else if resp.hovered() {
                                    BG_HOVER
                                } else {
                                    BG_TERMINAL
                                };
                                let border = if is_active {
                                    ACCENT_BLUE
                                } else if saved_path.is_some() {
                                    Color32::from_rgb(56, 48, 28)
                                } else {
                                    BORDER_SUBTLE
                                };
                                ui.painter().rect_filled(r, CornerRadius::same(5), fill);
                                ui.painter().rect_stroke(
                                    r,
                                    CornerRadius::same(5),
                                    Stroke::new(1.0_f32, border),
                                    egui::StrokeKind::Inside,
                                );

                                // Estrellita a la izquierda del nombre
                                let star_center = egui::Pos2::new(r.min.x + 10.5, r.center().y);
                                let star_color = if saved_path.is_some() {
                                    STATUS_WORKING
                                } else if resp.hovered() {
                                    TEXT_SECONDARY
                                } else {
                                    TEXT_MUTED
                                };
                                draw_star_icon(
                                    ui.painter(),
                                    star_center,
                                    4.4,
                                    saved_path.is_some(),
                                    star_color,
                                );

                                let label = if let Some(ref p) = saved_path {
                                    let name = folder_short_name(p);
                                    truncate_end(&name, 8)
                                } else {
                                    format!("Fav {}", slot + 1)
                                };
                                let text_color = if is_active || saved_path.is_some() {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                };
                                ui.painter().text(
                                    egui::Pos2::new(r.min.x + 19.0, r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    label,
                                    FontId::proportional(10.3),
                                    text_color,
                                );

                                if resp.clicked() {
                                    if let Some(ref target) = saved_path {
                                        let cmd = build_cd_command(target, "", cd_uses_cmd);
                                        state.subpath_input.clear();
                                        *action = Some(CommandsPanelAction::NavigateTo {
                                            command: cmd,
                                            target_dir: target.clone(),
                                        });
                                    } else {
                                        *action = Some(CommandsPanelAction::SetFavoriteFolder {
                                            slot,
                                            path: Some(active_cwd.to_path_buf()),
                                        });
                                    }
                                } else if resp.secondary_clicked() && saved_path.is_some() {
                                    *action = Some(CommandsPanelAction::SetFavoriteFolder {
                                        slot,
                                        path: None,
                                    });
                                }

                                let tooltip = if let Some(ref p) = saved_path {
                                    format!(
                                        "{}\nClic: ir a esta carpeta · Clic derecho: quitar favorito",
                                        p.display()
                                    )
                                } else {
                                    format!(
                                        "Clic para guardar la carpeta actual ({}) en Favorito {}",
                                        active_cwd.display(),
                                        slot + 1
                                    )
                                };
                                resp.on_hover_text(tooltip);
                            }
                        });

                        ui.add_space(6.0);

                        // Buscador de subcarpeta + botones "Ir" y "↑ Subir"
                        let mut trigger_go = false;
                        ui.horizontal(|ui| {
                            let has_parent = active_cwd.parent().is_some();
                            egui::Frame::NONE
                                .fill(BG_TERMINAL)
                                .corner_radius(CornerRadius::same(5))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .inner_margin(egui::Margin::symmetric(7, 4))
                                .show(ui, |ui| {
                                    let input_w = (ui.available_width() - 96.0).max(120.0);
                                    let edit = ui.add(
                                        egui::TextEdit::singleline(&mut state.subpath_input)
                                            .hint_text(
                                                egui::RichText::new(
                                                    "Filtrar o escribir subcarpeta…",
                                                )
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                            )
                                            .frame(false)
                                            .desired_width(input_w),
                                    );
                                    if edit.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        trigger_go = true;
                                    }
                                });

                            let go_resp = ui.add(
                                egui::Button::new(
                                    egui::RichText::new("Ir")
                                        .size(11.0)
                                        .strong()
                                        .color(DELTA_POS_TEXT),
                                )
                                .fill(Color32::from_rgba_premultiplied(20, 46, 32, 220))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 86, 56)))
                                .corner_radius(CornerRadius::same(5)),
                            );
                            if go_resp.clicked() {
                                trigger_go = true;
                            }
                            go_resp.on_hover_text(
                                "Entrar a la subcarpeta escrita (sin escribir la ruta base)",
                            );

                            let up_resp = ui.add_enabled(
                                has_parent,
                                egui::Button::new(
                                    egui::RichText::new(".. Subir")
                                        .size(10.6)
                                        .color(if has_parent {
                                            TEXT_PRIMARY
                                        } else {
                                            TEXT_MUTED
                                        }),
                                )
                                .fill(BG_HOVER)
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(5)),
                            );
                            if up_resp.clicked() {
                                if let Some(parent) = active_cwd.parent() {
                                    let parent_buf = parent.to_path_buf();
                                    let cmd = build_cd_command(&parent_buf, "", cd_uses_cmd);
                                    state.subpath_input.clear();
                                    *action = Some(CommandsPanelAction::NavigateTo {
                                        command: cmd,
                                        target_dir: parent_buf,
                                    });
                                }
                            }
                            up_resp.on_hover_text("Subir a la carpeta padre (cd ..)");
                        });

                        if trigger_go && !state.subpath_input.trim().is_empty() {
                            // Si el usuario escribió un filtro parcial que coincide exactamente con 1 carpeta, entrar a esa
                            let target_sub = if matching_subs.len() == 1
                                && !state.subpath_input.contains(['\\', '/', ':'])
                            {
                                matching_subs[0].as_str()
                            } else {
                                state.subpath_input.as_str()
                            };
                            let target_dir = resolve_target_dir(active_cwd, target_sub);
                            let cmd = build_cd_command(active_cwd, target_sub, cd_uses_cmd);
                            state.subpath_input.clear();
                            *action = Some(CommandsPanelAction::NavigateTo {
                                command: cmd,
                                target_dir,
                            });
                        }

                        ui.add_space(6.0);

                        // Listado completo y desplazable (scroll) con todas las subcarpetas de la ubicación actual
                        egui::Frame::NONE
                            .fill(BG_TERMINAL)
                            .corner_radius(CornerRadius::same(6))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 26, 34)))
                            .inner_margin(egui::Margin::symmetric(7, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let scroll_h = if matching_subs.is_empty() { 34.0 } else { 150.0 };
                                egui::ScrollArea::vertical()
                                    .id_salt("quick_jump_folders_scroll")
                                    .max_height(scroll_h)
                                    .min_scrolled_height(scroll_h.min(110.0))
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        if matching_subs.is_empty() {
                                            ui.vertical_centered(|ui| {
                                                ui.add_space(6.0);
                                                let msg = if total_folders == 0 {
                                                    "No hay subcarpetas en esta ubicación"
                                                } else {
                                                    "Ninguna carpeta coincide con el filtro"
                                                };
                                                ui.label(
                                                    egui::RichText::new(msg)
                                                        .size(10.8)
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                        } else {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                                for folder_name in &matching_subs {
                                                    let chip_label =
                                                        truncate_middle(folder_name, 26);
                                                    let chip_resp = ui.add(
                                                        egui::Button::new(
                                                            egui::RichText::new(chip_label)
                                                                .font(FontId::monospace(10.2))
                                                                .color(STATUS_WAITING),
                                                        )
                                                        .fill(Color32::from_rgb(16, 22, 30))
                                                        .stroke(Stroke::new(
                                                            1.0_f32,
                                                            Color32::from_rgb(30, 46, 66),
                                                        ))
                                                        .corner_radius(CornerRadius::same(4)),
                                                    );
                                                    if chip_resp.clicked() {
                                                        let target_dir =
                                                            active_cwd.join(folder_name);
                                                        let cmd = build_cd_command(
                                                            active_cwd,
                                                            folder_name,
                                                            cd_uses_cmd,
                                                        );
                                                        state.subpath_input.clear();
                                                        *action = Some(
                                                            CommandsPanelAction::NavigateTo {
                                                                command: cmd,
                                                                target_dir,
                                                            },
                                                        );
                                                    }
                                                    chip_resp.on_hover_text(format!(
                                                        "Entrar a {}",
                                                        active_cwd.join(folder_name).display()
                                                    ));
                                                }
                                            });
                                        }
                                    });
                            });

                        ui.add_space(6.0);

                        // Pie de la tarjeta: ruta real actual de la terminal + opción de fijar predeterminado
                        ui.horizontal(|ui| {
                            let cwd_display =
                                truncate_middle(&active_cwd.to_string_lossy(), 24);
                            let cwd_lbl = ui.label(
                                egui::RichText::new(format!("Actual: {cwd_display}"))
                                    .font(FontId::monospace(9.5))
                                    .color(TEXT_MUTED),
                            );
                            cwd_lbl.on_hover_text(active_cwd.to_string_lossy().to_string());

                            let is_pinned = pinned_default_cwd
                                .is_some_and(|p| paths_equal_ci(p, active_cwd));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let pin_label = if is_pinned {
                                        "Predeterminado"
                                    } else {
                                        "Fijar como predeterminado"
                                    };
                                    let pin_resp = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new(pin_label)
                                                .size(9.8)
                                                .color(if is_pinned {
                                                    DELTA_POS_TEXT
                                                } else {
                                                    TEXT_SECONDARY
                                                }),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    );
                                    if pin_resp.clicked() {
                                        if is_pinned {
                                            *action = Some(CommandsPanelAction::SetDefaultCwd(None));
                                        } else {
                                            *action = Some(CommandsPanelAction::SetDefaultCwd(
                                                Some(active_cwd.to_path_buf()),
                                            ));
                                        }
                                    }
                                    pin_resp.on_hover_text(if is_pinned {
                                        "Quitar carpeta predeterminada al abrir nuevas pestañas"
                                    } else {
                                        "Abrir automáticamente futuras pestañas en esta carpeta"
                                    });
                                },
                            );
                        });
                    }
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
}
