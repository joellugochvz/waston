mod folder_nav;
mod my_commands;
mod ref_commands;

use crate::theme::{
    ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_CHROME, BG_HOVER, BORDER_STRONG, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};
use term_core::{
    list_subfolders, CommandCategory, CommandShellFilter, CustomCommand, CustomCommandShell,
    SessionId,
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
            folder_nav::render_folder_navigation(
                ui,
                state,
                active_cwd,
                pinned_default_cwd,
                favorite_folders,
                cd_uses_cmd,
                &mut action,
            );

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
                my_commands::render_my_commands(
                    ctx,
                    ui,
                    state,
                    active_is_cmd,
                    custom_commands,
                    &mut action,
                );
            } else {
                ref_commands::render_reference_commands(ctx, ui, state, &mut action);
            }
        });

    action
}

pub(super) fn draw_shell_badge(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32) {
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

pub(super) fn paths_equal_ci(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let sa = a.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    let sb = b.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    sa == sb
}

pub(super) fn folder_short_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

pub(super) fn truncate_end(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 3 {
        return text.to_string();
    }
    let mut out: String = chars[..max_chars - 1].iter().collect();
    out.push('…');
    out
}

pub(super) fn truncate_middle(text: &str, max_chars: usize) -> String {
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
