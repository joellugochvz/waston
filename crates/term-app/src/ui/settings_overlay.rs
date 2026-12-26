use crate::theme::{
    ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_HOVER, BG_TERMINAL, BORDER_STRONG, BORDER_SUBTLE,
    DELTA_NEG_TEXT, DELTA_POS_TEXT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Key, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};
use term_core::{ShellKind, WastonConfig};

#[derive(Default)]
pub struct SettingsOverlayState {
    pub new_log_path: String,
    pub copied_config_path_at: Option<std::time::Instant>,
}

pub enum SettingsOverlayAction {
    Close,
    SetFontSize(f32),
    SetDefaultShell(ShellKind),
    SetNotifications(bool),
    SetRestoreSessions(bool),
    SetDefaultCwd(Option<PathBuf>),
    AddExtraLogPath(PathBuf),
    RemoveExtraLogPath(usize),
    RescanTelemetry,
}

pub fn render_settings_overlay(
    ui: &mut egui::Ui,
    config: &WastonConfig,
    active_cwd: &Path,
    state: &mut SettingsOverlayState,
) -> Option<SettingsOverlayAction> {
    let mut action = None;

    if let Some(ts) = state.copied_config_path_at {
        if ts.elapsed().as_secs_f32() > 1.8 {
            state.copied_config_path_at = None;
        }
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let max_w = 780.0_f32.min(ui.available_width() - 48.0).max(360.0);
            let side_margin = ((ui.available_width() - max_w) * 0.5).max(20.0);

            egui::Frame::NONE
                .inner_margin(egui::Margin {
                    left: side_margin as i8,
                    right: side_margin as i8,
                    top: 24,
                    bottom: 32,
                })
                .show(ui, |ui| {
                    ui.set_max_width(max_w);

                    // Cabecera
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("Ajustes")
                                    .size(21.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Preferencias de Waston v{} · guardadas automáticamente",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .size(12.0)
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let close_btn = ui.add(
                                egui::Button::new(
                                    egui::RichText::new("Volver a terminal (Esc)")
                                        .size(12.0)
                                        .color(TEXT_PRIMARY),
                                )
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                .corner_radius(CornerRadius::same(7)),
                            );
                            if close_btn.clicked() {
                                action = Some(SettingsOverlayAction::Close);
                            }
                        });
                    });

                    ui.add_space(18.0);

                    // 1. Terminal y apariencia
                    section_card(ui, "Terminal y apariencia", |ui| {
                        // Tamaño de fuente
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("Tamaño de fuente")
                                        .size(13.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.label(
                                    egui::RichText::new("También puedes ajustarlo con Ctrl+ y Ctrl-")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let mut size = config.font_size;
                                    if ui
                                        .add_sized(
                                            Vec2::new(28.0, 24.0),
                                            egui::Button::new(
                                                egui::RichText::new("+")
                                                    .size(13.0)
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .fill(BG_TERMINAL)
                                            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                            .corner_radius(CornerRadius::same(5)),
                                        )
                                        .clicked()
                                    {
                                        action = Some(SettingsOverlayAction::SetFontSize(
                                            (size + 0.5).clamp(10.0, 24.0),
                                        ));
                                    }
                                    ui.label(
                                        egui::RichText::new(format!("{:.1} px", size))
                                            .font(FontId::monospace(12.0))
                                            .color(ACCENT_BLUE),
                                    );
                                    if ui
                                        .add_sized(
                                            Vec2::new(28.0, 24.0),
                                            egui::Button::new(
                                                egui::RichText::new("-")
                                                    .size(13.0)
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .fill(BG_TERMINAL)
                                            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                            .corner_radius(CornerRadius::same(5)),
                                        )
                                        .clicked()
                                    {
                                        action = Some(SettingsOverlayAction::SetFontSize(
                                            (size - 0.5).clamp(10.0, 24.0),
                                        ));
                                    }
                                    let slider = ui.add(
                                        egui::Slider::new(&mut size, 10.0..=24.0)
                                            .step_by(0.5)
                                            .show_value(false),
                                    );
                                    if slider.changed() {
                                        action = Some(SettingsOverlayAction::SetFontSize(size));
                                    }
                                },
                            );
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // Shell predeterminado
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("Consola predeterminada")
                                        .size(13.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "Se usa al abrir nuevas pestañas con Ctrl+T o al iniciar Waston",
                                    )
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let is_cmd = config.default_shell.is_cmd();
                                    let cmd_btn = ui.add_sized(
                                        Vec2::new(92.0, 26.0),
                                        egui::Button::new(
                                            egui::RichText::new("CMD").size(12.0).color(if is_cmd {
                                                ACCENT_BLUE
                                            } else {
                                                TEXT_SECONDARY
                                            }),
                                        )
                                        .fill(if is_cmd { BG_ACTIVE } else { BG_TERMINAL })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if is_cmd { ACCENT_BLUE } else { BORDER_SUBTLE },
                                        ))
                                        .corner_radius(CornerRadius::same(6)),
                                    );
                                    if cmd_btn.clicked() && !is_cmd {
                                        action = Some(SettingsOverlayAction::SetDefaultShell(
                                            ShellKind::Cmd,
                                        ));
                                    }

                                    let ps_btn = ui.add_sized(
                                        Vec2::new(108.0, 26.0),
                                        egui::Button::new(
                                            egui::RichText::new("PowerShell").size(12.0).color(
                                                if !is_cmd {
                                                    ACCENT_BLUE
                                                } else {
                                                    TEXT_SECONDARY
                                                },
                                            ),
                                        )
                                        .fill(if !is_cmd { BG_ACTIVE } else { BG_TERMINAL })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if !is_cmd { ACCENT_BLUE } else { BORDER_SUBTLE },
                                        ))
                                        .corner_radius(CornerRadius::same(6)),
                                    );
                                    if ps_btn.clicked() && is_cmd {
                                        action = Some(SettingsOverlayAction::SetDefaultShell(
                                            ShellKind::PowerShell7,
                                        ));
                                    }
                                },
                            );
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // Carpeta inicial predeterminada
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("Carpeta inicial predeterminada")
                                        .size(13.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                let cwd_label = config
                                    .default_cwd
                                    .as_ref()
                                    .map(|p| p.to_string_lossy().to_string())
                                    .unwrap_or_else(|| "Automática (carpeta del sistema)".to_string());
                                ui.label(
                                    egui::RichText::new(cwd_label)
                                        .font(FontId::monospace(11.0))
                                        .color(TEXT_SECONDARY),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if config.default_cwd.is_some()
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Restablecer")
                                                        .size(11.5)
                                                        .color(DELTA_NEG_TEXT),
                                                )
                                                .fill(BG_TERMINAL)
                                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                .corner_radius(CornerRadius::same(6)),
                                            )
                                            .clicked()
                                    {
                                        action = Some(SettingsOverlayAction::SetDefaultCwd(None));
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Usar carpeta actual")
                                                    .size(11.5)
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .fill(BG_TERMINAL)
                                            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        action = Some(SettingsOverlayAction::SetDefaultCwd(Some(
                                            active_cwd.to_path_buf(),
                                        )));
                                    }
                                },
                            );
                        });
                    });

                    ui.add_space(14.0);

                    // 2. Sesiones y notificaciones
                    section_card(ui, "Sesiones y notificaciones", |ui| {
                        if let Some(new_val) = toggle_row(
                            ui,
                            "Restaurar pestañas al iniciar",
                            "Vuelve a abrir las carpetas y consolas que dejaste abiertas al cerrar Waston",
                            config.restore_sessions_on_startup,
                        ) {
                            action = Some(SettingsOverlayAction::SetRestoreSessions(new_val));
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        if let Some(new_val) = toggle_row(
                            ui,
                            "Notificaciones de Windows",
                            "Avisa con Toast cuando un comando largo o agente termina en segundo plano",
                            config.notifications_enabled,
                        ) {
                            action = Some(SettingsOverlayAction::SetNotifications(new_val));
                        }
                    });

                    ui.add_space(14.0);

                    // 3. Telemetría de agentes IA
                    section_card(ui, "Telemetría de agentes IA", |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(
                                        "Proveedores activos: Antigravity · Gemini CLI · Claude Code · Codex CLI",
                                    )
                                    .size(12.0)
                                    .color(TEXT_SECONDARY),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "Añade carpetas adicionales si guardas logs o transcripciones en otra ruta",
                                    )
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Reescanear ahora")
                                                    .size(11.5)
                                                    .color(ACCENT_BLUE),
                                            )
                                            .fill(BG_TERMINAL)
                                            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        action = Some(SettingsOverlayAction::RescanTelemetry);
                                    }
                                },
                            );
                        });

                        ui.add_space(10.0);

                        if config.extra_log_paths.is_empty() {
                            ui.label(
                                egui::RichText::new("Sin carpetas adicionales configuradas.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            for (idx, path) in config.extra_log_paths.iter().enumerate() {
                                egui::Frame::NONE
                                    .fill(BG_TERMINAL)
                                    .corner_radius(CornerRadius::same(6))
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(path.to_string_lossy())
                                                    .font(FontId::monospace(11.3))
                                                    .color(TEXT_PRIMARY),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new("Quitar")
                                                                    .size(11.0)
                                                                    .color(DELTA_NEG_TEXT),
                                                            )
                                                            .fill(Color32::TRANSPARENT)
                                                            .stroke(Stroke::NONE),
                                                        )
                                                        .clicked()
                                                    {
                                                        action = Some(
                                                            SettingsOverlayAction::RemoveExtraLogPath(
                                                                idx,
                                                            ),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let input_w = (ui.available_width() - 110.0).max(160.0);
                            let resp = ui.add_sized(
                                Vec2::new(input_w, 26.0),
                                egui::TextEdit::singleline(&mut state.new_log_path)
                                    .hint_text("Ej: C:\\Users\\TuUsuario\\.claude\\projects")
                                    .font(FontId::monospace(11.5)),
                            );
                            let enter =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            let add_clicked = ui
                                .add_sized(
                                    Vec2::new(100.0, 26.0),
                                    egui::Button::new(
                                        egui::RichText::new("+ Añadir ruta")
                                            .size(11.5)
                                            .strong()
                                            .color(DELTA_POS_TEXT),
                                    )
                                    .fill(Color32::from_rgba_premultiplied(20, 46, 32, 220))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 86, 56)))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked();
                            if (add_clicked || enter) && !state.new_log_path.trim().is_empty() {
                                let p = PathBuf::from(state.new_log_path.trim());
                                state.new_log_path.clear();
                                action = Some(SettingsOverlayAction::AddExtraLogPath(p));
                            }
                        });
                    });

                    ui.add_space(14.0);

                    // 4. Atajos útiles y archivo de configuración
                    section_card(ui, "Atajos y configuración local", |ui| {
                        let shortcuts = [
                            ("Ctrl+Shift+D", "Dividir panel a la derecha"),
                            ("Ctrl+Shift+E", "Dividir panel abajo"),
                            ("Ctrl+F", "Buscar texto en la terminal activa"),
                            ("Ctrl+Clic", "Abrir enlace URL en el navegador"),
                            ("Ctrl+,", "Abrir o cerrar Ajustes"),
                            ("Ctrl+Shift+K / F1", "Abrir Herramientas y comandos rápidos"),
                            ("Ctrl+Shift+U", "Abrir panel de Uso de agentes"),
                        ];
                        for (k, desc) in shortcuts {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    Vec2::new(138.0, 18.0),
                                    egui::Label::new(
                                        egui::RichText::new(k)
                                            .font(FontId::monospace(11.2))
                                            .color(ACCENT_BLUE),
                                    ),
                                );
                                ui.label(
                                    egui::RichText::new(desc).size(11.5).color(TEXT_SECONDARY),
                                );
                            });
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        let cfg_path = WastonConfig::config_path().to_string_lossy().to_string();
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("config.toml:")
                                    .size(11.2)
                                    .color(TEXT_MUTED),
                            );
                            ui.label(
                                egui::RichText::new(&cfg_path)
                                    .font(FontId::monospace(11.0))
                                    .color(TEXT_SECONDARY),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let copied = state.copied_config_path_at.is_some();
                                    let btn = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new(if copied {
                                                "Copiado"
                                            } else {
                                                "Copiar ruta"
                                            })
                                            .size(11.0)
                                            .color(if copied {
                                                DELTA_POS_TEXT
                                            } else {
                                                TEXT_PRIMARY
                                            }),
                                        )
                                        .fill(BG_TERMINAL)
                                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                        .corner_radius(CornerRadius::same(5)),
                                    );
                                    if btn.clicked() {
                                        ui.ctx().copy_text(cfg_path);
                                        state.copied_config_path_at =
                                            Some(std::time::Instant::now());
                                    }
                                },
                            );
                        });
                    });
                });
        });

    action
}

fn section_card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(BG_CARD)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(10.0);
            body(ui);
        });
}

fn toggle_row(ui: &mut egui::Ui, title: &str, subtitle: &str, enabled: bool) -> Option<bool> {
    let mut toggled = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(13.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(egui::RichText::new(subtitle).size(11.0).color(TEXT_MUTED));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 22.0), Sense::click());
            let bg = if enabled {
                ACCENT_BLUE
            } else if resp.hovered() {
                BG_HOVER
            } else {
                BG_TERMINAL
            };
            ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(11),
                Stroke::new(1.0_f32, if enabled { ACCENT_BLUE } else { BORDER_STRONG }),
                egui::StrokeKind::Inside,
            );
            let knob_x = if enabled {
                rect.max.x - 11.0
            } else {
                rect.min.x + 11.0
            };
            ui.painter().circle_filled(
                egui::Pos2::new(knob_x, rect.center().y),
                7.5,
                Color32::from_rgb(245, 245, 250),
            );
            if resp.clicked() {
                toggled = Some(!enabled);
            }
        });
    });
    toggled
}
