use crate::theme::{
    draw_chevron_icon, draw_search_icon, draw_star_icon, ACCENT_BLUE, BG_ACTIVE, BG_CARD,
    BG_CHROME, BG_HOVER, BG_TERMINAL, BORDER_STRONG, BORDER_SUBTLE, DELTA_NEG_TEXT, DELTA_POS_TEXT,
    STATUS_WAITING, STATUS_WORKING, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Key, Sense, Stroke, Vec2};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use term_core::{
    build_cd_command, filter_quick_commands, list_subfolders, resolve_target_dir, BaseFolderPreset,
    CommandCategory, CommandShell, CommandShellFilter, CustomCommand, CustomCommandShell,
    SessionId, CUSTOM_CATEGORY_PRESETS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CommandsTab {
    #[default]
    Reference,
    MyCommands,
}

pub enum CommandsPanelAction {
    /// Escribe el comando en la terminal SIN Enter para editarlo antes de correr.
    InsertCommand(String),
    /// Escribe el comando y pulsa Enter (solo comandos seguros).
    RunCommand(String),
    /// Navega en la terminal al directorio destino y sincroniza al instante el listado de carpetas.
    NavigateTo {
        command: String,
        target_dir: PathBuf,
    },
    /// Guarda o limpia uno de los 4 accesos directos de carpetas favoritas del usuario.
    SetFavoriteFolder {
        slot: usize,
        path: Option<PathBuf>,
    },
    /// Guarda un nuevo comando personalizado en "Mis comandos".
    AddCustomCommand {
        command: String,
        purpose: String,
        category: String,
        shell: CustomCommandShell,
    },
    /// Elimina un comando personalizado por ID.
    DeleteCustomCommand(String),
    /// Guarda o limpia la carpeta base inicial para futuras pestañas.
    SetDefaultCwd(Option<PathBuf>),
}

pub struct CommandsPanelState {
    pub active_tab: CommandsTab,
    pub search_query: String,
    pub shell_filter: CommandShellFilter,
    pub last_synced_session: Option<(Option<SessionId>, bool)>,
    pub category: CommandCategory,
    pub my_category_filter: String,
    pub show_add_form: bool,
    pub draft_command: String,
    pub draft_purpose: String,
    pub draft_category: String,
    pub draft_shell: CustomCommandShell,
    pub focus_search: bool,
    pub show_quick_jump: bool,
    pub subpath_input: String,
    pub cached_cwd: Option<PathBuf>,
    pub cached_subfolders: Vec<String>,
    pub last_scan_at: Option<std::time::Instant>,
    pub show_shortcuts: bool,
    pub copied_feedback: Option<(String, std::time::Instant)>,
}

impl Default for CommandsPanelState {
    fn default() -> Self {
        Self {
            active_tab: CommandsTab::Reference,
            search_query: String::new(),
            shell_filter: CommandShellFilter::PowerShell,
            last_synced_session: None,
            category: CommandCategory::All,
            my_category_filter: String::new(),
            show_add_form: false,
            draft_command: String::new(),
            draft_purpose: String::new(),
            draft_category: "General".to_string(),
            draft_shell: CustomCommandShell::Both,
            focus_search: false,
            show_quick_jump: true,
            subpath_input: String::new(),
            cached_cwd: None,
            cached_subfolders: Vec::new(),
            last_scan_at: None,
            show_shortcuts: false,
            copied_feedback: None,
        }
    }
}

impl CommandsPanelState {
    pub fn force_refresh_subfolders(&mut self, dir: &Path) {
        self.cached_subfolders = list_subfolders(dir, 500);
        self.cached_cwd = Some(dir.to_path_buf());
        self.last_scan_at = Some(std::time::Instant::now());
    }

    fn sync_subfolders_for(&mut self, dir: &Path) {
        let dir_changed = self.cached_cwd.as_deref() != Some(dir);
        let stale = self
            .last_scan_at
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(2));
        if dir_changed {
            self.subpath_input.clear();
            self.force_refresh_subfolders(dir);
        } else if stale {
            self.force_refresh_subfolders(dir);
        }
    }

    fn sync_shell_for_session(&mut self, active_session_id: Option<SessionId>, active_is_cmd: bool) {
        let key = (active_session_id, active_is_cmd);
        if self.last_synced_session != Some(key) {
            self.shell_filter = if active_is_cmd {
                CommandShellFilter::Cmd
            } else {
                CommandShellFilter::PowerShell
            };
            self.last_synced_session = Some(key);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_commands_panel(
    ctx: &egui::Context,
    state: &mut CommandsPanelState,
    active_session_id: Option<SessionId>,
    active_is_cmd: bool,
    active_cwd: &Path,
    pinned_default_cwd: Option<&Path>,
    favorite_folders: &[String; 4],
    custom_commands: &[CustomCommand],
) -> Option<CommandsPanelAction> {
    let mut action = None;

    if let Some((_, ts)) = &state.copied_feedback {
        if ts.elapsed().as_secs_f32() > 1.8 {
            state.copied_feedback = None;
        }
    }

    // Sincronizar automáticamente PowerShell ↔ CMD cuando cambia la pestaña/consola activa
    let cd_uses_cmd = active_is_cmd;
    state.sync_shell_for_session(active_session_id, active_is_cmd);
    state.sync_subfolders_for(active_cwd);

    egui::SidePanel::right("waston_commands_panel")
        .exact_width(396.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHROME)
                .inner_margin(egui::Margin::symmetric(14, 12))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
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
                                    action = Some(CommandsPanelAction::NavigateTo {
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
                                        action = Some(CommandsPanelAction::NavigateTo {
                                            command: cmd,
                                            target_dir: target.clone(),
                                        });
                                    } else {
                                        action = Some(CommandsPanelAction::SetFavoriteFolder {
                                            slot,
                                            path: Some(active_cwd.to_path_buf()),
                                        });
                                    }
                                } else if resp.secondary_clicked() && saved_path.is_some() {
                                    action = Some(CommandsPanelAction::SetFavoriteFolder {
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
                                    action = Some(CommandsPanelAction::NavigateTo {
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
                            action = Some(CommandsPanelAction::NavigateTo {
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
                                                        action = Some(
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
                                            action = Some(CommandsPanelAction::SetDefaultCwd(None));
                                        } else {
                                            action = Some(CommandsPanelAction::SetDefaultCwd(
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

            // 3. Sección inferior: Comandos rápidos (Referencia | Mis comandos)
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Comandos rápidos")
                            .size(14.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new("PowerShell y CMD · referencia y tus comandos")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });
            });

            ui.add_space(7.0);

            // Pestañas: Referencia | Mis comandos (N)
            ui.horizontal(|ui| {
                let half_w = ((ui.available_width() - 6.0) / 2.0).max(90.0);
                let my_label = if custom_commands.is_empty() {
                    "Mis comandos".to_string()
                } else {
                    format!("Mis comandos ({})", custom_commands.len())
                };
                for (tab, label) in [
                    (CommandsTab::Reference, "Referencia".to_string()),
                    (CommandsTab::MyCommands, my_label),
                ] {
                    let active = state.active_tab == tab;
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(half_w, 25.0), Sense::click());
                    let fill = if active {
                        BG_ACTIVE
                    } else if resp.hovered() {
                        BG_HOVER
                    } else {
                        BG_CARD
                    };
                    ui.painter().rect_filled(r, CornerRadius::same(6), fill);
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(6),
                        Stroke::new(
                            1.0_f32,
                            if active { ACCENT_BLUE } else { BORDER_SUBTLE },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(11.3),
                        if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                    );
                    if resp.clicked() {
                        state.active_tab = tab;
                    }
                }
            });

            ui.add_space(7.0);

            // Selector de consola: PowerShell | CMD | Todos
            ui.horizontal(|ui| {
                let pill_w = ((ui.available_width() - 12.0) / 3.0).max(70.0);
                for shell_f in CommandShellFilter::ALL_FILTERS {
                    let active = state.shell_filter == shell_f;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::click());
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
                        FontId::proportional(11.2),
                        if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                    );
                    if resp.clicked() {
                        state.shell_filter = shell_f;
                    }
                }
            });

            ui.add_space(7.0);

            if state.active_tab == CommandsTab::MyCommands {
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
                                            action = Some(CommandsPanelAction::AddCustomCommand {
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
                                            action = Some(CommandsPanelAction::InsertCommand(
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
                                            action = Some(CommandsPanelAction::RunCommand(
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
                                                    action = Some(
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
            } else {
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
            }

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
        });

    action
}

fn draw_shell_badge(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .font(FontId::monospace(9.2))
                    .color(fg),
            );
        });
}

fn paths_equal_ci(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let sa = a.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    let sb = b.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    sa == sb
}

fn folder_short_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn truncate_end(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 3 {
        return text.to_string();
    }
    let mut out: String = chars[..max_chars - 1].iter().collect();
    out.push('…');
    out
}

fn truncate_middle(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return text.to_string();
    }
    let head = (max_chars - 1) / 2;
    let tail = max_chars - 1 - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}
