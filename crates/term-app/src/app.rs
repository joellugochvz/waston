use crate::theme::{
    apply_waston_theme, ACCENT_BLUE, BG_ROOT, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::commands::{render_commands_panel, CommandsPanelAction, CommandsPanelState};
use crate::ui::settings_overlay::{
    render_settings_overlay, SettingsOverlayAction, SettingsOverlayState,
};
use crate::ui::sidebar::{render_sidebar, SidebarAction, SidebarState};
use crate::ui::terminal_view::{render_terminal_view, TerminalViewAction, TerminalViewState};
use crate::ui::titlebar::{render_titlebar, TitlebarAction};
use crate::ui::usage_overlay::{render_usage_overlay, UsageOverlayAction};
use eframe::egui::{self, Key, Pos2, Rect, ResizeDirection, Sense, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::sync::Arc;
use term_core::{
    resolve_shell_option, AgentKind, PaneNode, SessionId, SessionManager, SessionStatus,
    WastonConfig,
};
use term_telemetry::{
    spawn_telemetry_engine, DashboardStats, TelemetryCommand, TelemetryHandle, TelemetryUpdate,
    TimeRange,
};

pub struct WastonApp {
    config: WastonConfig,
    sessions: SessionManager,
    sidebar_state: SidebarState,
    commands_state: CommandsPanelState,
    settings_state: SettingsOverlayState,
    view_states: HashMap<SessionId, TerminalViewState>,
    telemetry: TelemetryHandle,
    dashboard: Option<DashboardStats>,
    usage_open: bool,
    settings_open: bool,
    commands_open: bool,
    usage_range: TimeRange,
    selected_agent: Option<String>,
    use_demo_override: Option<bool>,
    startup_error: Option<String>,
    last_viewport_grid: (u16, u16),
}

impl WastonApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        force_demo: bool,
        cli_cwd: Option<std::path::PathBuf>,
    ) -> Self {
        apply_waston_theme(&cc.egui_ctx);

        let config = WastonConfig::load();
        let wake_ctx = cc.egui_ctx.clone();
        let wake_ui: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            wake_ctx.request_repaint();
        });

        // Estimar el tamaño inicial del viewport (1360x820 menos titlebar y sidebar) para minimizar resizes en el arranque de ConPTY
        let init_cols = if config.sidebar_visible { 128 } else { 158 };
        let init_rows = 41;

        let mut sessions = SessionManager::new(Arc::clone(&wake_ui), config.notifications_enabled);
        let mut startup_error = None;

        // Restaurar pestañas guardadas al iniciar si está activado y no se pasó --cwd explícito
        let mut restored_any = false;
        if cli_cwd.is_none() && config.restore_sessions_on_startup && !config.saved_tabs.is_empty()
        {
            for saved in config.saved_tabs.iter().take(12) {
                let shell = resolve_shell_option(saved.shell_kind);
                let cwd = if saved.cwd.is_dir() {
                    Some(saved.cwd.clone())
                } else {
                    config.default_cwd.clone().filter(|p| p.is_dir())
                };
                if sessions
                    .spawn_new_tab_with_size(
                        Some(shell),
                        cwd,
                        None,
                        AgentKind::Shell,
                        init_cols,
                        init_rows,
                    )
                    .is_ok()
                {
                    restored_any = true;
                }
            }
            if restored_any {
                sessions.set_active_tab(0);
            }
        }

        if !restored_any {
            let initial_shell = resolve_shell_option(config.default_shell);
            let initial_cwd = cli_cwd
                .filter(|p| p.is_dir())
                .or_else(|| config.default_cwd.clone().filter(|p| p.is_dir()));
            startup_error = sessions
                .spawn_new_tab_with_size(
                    Some(initial_shell),
                    initial_cwd,
                    None,
                    AgentKind::Shell,
                    init_cols,
                    init_rows,
                )
                .err()
                .map(|e| e.to_string());
        }

        let tel_ctx = cc.egui_ctx.clone();
        let telemetry = spawn_telemetry_engine(
            WastonConfig::db_path(),
            config.extra_log_paths.clone(),
            force_demo,
            Box::new(move || tel_ctx.request_repaint()),
        );

        Self {
            config,
            sessions,
            sidebar_state: SidebarState::default(),
            commands_state: CommandsPanelState::default(),
            settings_state: SettingsOverlayState::default(),
            view_states: HashMap::new(),
            telemetry,
            dashboard: None,
            usage_open: false,
            settings_open: false,
            commands_open: false,
            usage_range: TimeRange::Days30,
            selected_agent: None,
            use_demo_override: if force_demo { Some(true) } else { None },
            startup_error,
            last_viewport_grid: (init_cols, init_rows),
        }
    }

    fn persist_open_tabs(&mut self) {
        if self.config.restore_sessions_on_startup {
            self.config.saved_tabs = self.sessions.export_saved_tabs();
            self.config.save();
        }
    }

    fn resolved_default_cwd(&self) -> Option<std::path::PathBuf> {
        self.config.default_cwd.clone().filter(|p| p.is_dir())
    }

    fn request_dashboard_query(&self) {
        let _ = self.telemetry.tx.send(TelemetryCommand::Query {
            range: self.usage_range,
            selected_agent: self.selected_agent.clone(),
            use_demo: self.use_demo_override,
        });
    }

    fn toggle_commands_panel(&mut self) {
        let sync_shell = |sessions: &SessionManager, state: &mut CommandsPanelState| {
            let (is_cmd, cwd) = sessions
                .active_session()
                .map(|s| (s.shell_kind.is_cmd(), s.cwd.clone()))
                .unwrap_or_else(|| (false, term_core::BaseFolderPreset::Home.resolve_path()));
            state.shell_filter = if is_cmd {
                term_core::CommandShellFilter::Cmd
            } else {
                term_core::CommandShellFilter::PowerShell
            };
            state.force_refresh_subfolders(&cwd);
        };

        if self.usage_open {
            self.usage_open = false;
            self.commands_open = true;
            sync_shell(&self.sessions, &mut self.commands_state);
            self.commands_state.focus_search = true;
        } else {
            self.commands_open = !self.commands_open;
            if self.commands_open {
                sync_shell(&self.sessions, &mut self.commands_state);
                self.commands_state.focus_search = true;
            }
        }
    }

    fn spawn_shell_tab(&mut self) {
        self.spawn_shell_tab_with_kind(self.config.default_shell);
    }

    fn spawn_shell_tab_with_kind(&mut self, kind: term_core::ShellKind) {
        if self.config.default_shell != kind {
            self.config.default_shell = kind;
            self.config.save();
        }
        let shell = resolve_shell_option(kind);
        let (cols, rows) = self.last_viewport_grid;
        let cwd = self.resolved_default_cwd();
        if let Err(err) = self.sessions.spawn_new_tab_with_size(
            Some(shell),
            cwd,
            None,
            AgentKind::Shell,
            cols,
            rows,
        ) {
            self.startup_error = Some(err.to_string());
        } else {
            self.usage_open = false;
            self.sidebar_state.show_archived = false;
        }
    }

    fn spawn_antigravity_tab(&mut self) {
        let shell = resolve_shell_option(self.config.default_shell);
        let (cols, rows) = self.last_viewport_grid;
        let cwd = self.resolved_default_cwd();
        if let Err(err) = self.sessions.spawn_new_tab_with_size(
            Some(shell),
            cwd,
            Some("agy"),
            AgentKind::Antigravity,
            cols,
            rows,
        ) {
            self.startup_error = Some(err.to_string());
        } else {
            self.usage_open = false;
            self.sidebar_state.show_archived = false;
        }
    }

    fn spawn_gemini_tab(&mut self) {
        let shell = resolve_shell_option(self.config.default_shell);
        let (cols, rows) = self.last_viewport_grid;
        let cwd = self.resolved_default_cwd();
        if let Err(err) = self.sessions.spawn_new_tab_with_size(
            Some(shell),
            cwd,
            Some("gemini"),
            AgentKind::GeminiCli,
            cols,
            rows,
        ) {
            self.startup_error = Some(err.to_string());
        } else {
            self.usage_open = false;
            self.sidebar_state.show_archived = false;
        }
    }

    fn split_current_pane(&mut self, horizontal: bool) {
        let (cols, rows) = self.last_viewport_grid;
        let split_cols = if horizontal { (cols / 2).max(24) } else { cols };
        let split_rows = if horizontal { rows } else { (rows / 2).max(8) };
        if let Err(err) = self
            .sessions
            .split_active_pane(horizontal, split_cols, split_rows)
        {
            self.startup_error = Some(err.to_string());
        } else {
            self.usage_open = false;
            self.settings_open = false;
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let (
            esc,
            toggle_usage,
            toggle_settings,
            toggle_commands,
            new_tab,
            close_tab,
            toggle_sidebar,
            focus_search,
            find_in_term,
            split_right,
            split_down,
            next_tab,
            prev_tab,
            zoom_in,
            zoom_out,
        ) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl;
            let shift = i.modifiers.shift;
            (
                i.key_pressed(Key::Escape),
                ctrl && shift && i.key_pressed(Key::U),
                ctrl && !shift && i.key_pressed(Key::Comma),
                (ctrl && shift && i.key_pressed(Key::K)) || i.key_pressed(Key::F1),
                ctrl && !shift && i.key_pressed(Key::T),
                ctrl && !shift && i.key_pressed(Key::W),
                ctrl && !shift && i.key_pressed(Key::B),
                ctrl && !shift && i.key_pressed(Key::K),
                ctrl && !shift && i.key_pressed(Key::F),
                ctrl && shift && i.key_pressed(Key::D),
                ctrl && shift && i.key_pressed(Key::E),
                ctrl && !shift && i.key_pressed(Key::Tab),
                ctrl && shift && i.key_pressed(Key::Tab),
                ctrl && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                ctrl && i.key_pressed(Key::Minus),
            )
        });

        if esc {
            let closed_term_search = self
                .sessions
                .active_session_id()
                .and_then(|id| self.view_states.get_mut(&id))
                .is_some_and(|vs| {
                    if vs.search_open {
                        vs.search_open = false;
                        vs.search_matches.clear();
                        true
                    } else {
                        false
                    }
                });
            if !closed_term_search {
                if self.settings_open {
                    self.settings_open = false;
                } else if self.usage_open {
                    self.usage_open = false;
                } else if self.commands_open {
                    self.commands_open = false;
                }
            }
        }
        if toggle_usage {
            self.usage_open = !self.usage_open;
            if self.usage_open {
                self.settings_open = false;
                self.request_dashboard_query();
            }
        }
        if toggle_settings {
            self.settings_open = !self.settings_open;
            if self.settings_open {
                self.usage_open = false;
            }
        }
        if toggle_commands {
            self.settings_open = false;
            self.toggle_commands_panel();
        }
        if new_tab {
            self.spawn_shell_tab();
            self.persist_open_tabs();
        }
        if close_tab {
            if let Some(id) = self.sessions.active_session_id() {
                self.sessions.close_pane(id);
                self.view_states.remove(&id);
                self.persist_open_tabs();
            }
        }
        if toggle_sidebar {
            self.config.sidebar_visible = !self.config.sidebar_visible;
            self.config.save();
        }
        if focus_search && self.config.sidebar_visible && !self.usage_open && !self.settings_open {
            self.sidebar_state.focus_search = true;
        }
        if find_in_term && !self.usage_open && !self.settings_open {
            if let Some(active_id) = self.sessions.active_session_id() {
                let vs = self.view_states.entry(active_id).or_default();
                vs.search_open = true;
                vs.search_focus_requested = true;
            }
        }
        if split_right && !self.usage_open && !self.settings_open {
            self.split_current_pane(true);
        }
        if split_down && !self.usage_open && !self.settings_open {
            self.split_current_pane(false);
        }
        if next_tab {
            self.sessions.cycle_tab(true);
            self.usage_open = false;
            self.settings_open = false;
        }
        if prev_tab {
            self.sessions.cycle_tab(false);
            self.usage_open = false;
            self.settings_open = false;
        }
        if zoom_in {
            self.config.font_size = (self.config.font_size + 1.0).clamp(10.0, 24.0);
            self.config.save();
        }
        if zoom_out {
            self.config.font_size = (self.config.font_size - 1.0).clamp(10.0, 24.0);
            self.config.save();
        }
    }

    fn drain_telemetry_updates(&mut self) {
        while let Ok(msg) = self.telemetry.rx.try_recv() {
            match msg {
                TelemetryUpdate::Dashboard(stats) => {
                    self.dashboard = Some(*stats);
                }
                TelemetryUpdate::Indexed { new_events } => {
                    tracing::debug!("indexados {new_events} nuevos eventos de telemetría");
                }
            }
        }
    }
}

impl Drop for WastonApp {
    fn drop(&mut self) {
        self.persist_open_tabs();
        let _ = self.telemetry.tx.send(TelemetryCommand::Shutdown);
    }
}

impl eframe::App for WastonApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_telemetry_updates();

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        self.sessions.poll_statuses(focused);

        self.handle_global_shortcuts(ctx);
        handle_frameless_resize(ctx);

        // Barra superior personalizada oscura integrada con pestañas
        if let Some(act) = render_titlebar(
            ctx,
            &self.sessions,
            self.config.sidebar_visible,
            self.usage_open,
            self.settings_open,
            self.commands_open,
            self.config.notifications_enabled,
        ) {
            match act {
                TitlebarAction::ToggleSidebar => {
                    self.config.sidebar_visible = !self.config.sidebar_visible;
                    self.config.save();
                }
                TitlebarAction::SelectTab(idx) => {
                    self.sessions.set_active_tab(idx);
                    self.usage_open = false;
                    self.settings_open = false;
                }
                TitlebarAction::CloseTab(id) => {
                    self.sessions.close_pane(id);
                    self.view_states.remove(&id);
                    self.persist_open_tabs();
                }
                TitlebarAction::NewTab => {
                    self.spawn_shell_tab();
                    self.persist_open_tabs();
                }
                TitlebarAction::ToggleCommandsPanel => {
                    self.settings_open = false;
                    self.toggle_commands_panel();
                }
                TitlebarAction::ToggleUsageOverlay => {
                    self.usage_open = !self.usage_open;
                    if self.usage_open {
                        self.settings_open = false;
                        self.request_dashboard_query();
                    }
                }
                TitlebarAction::ToggleSettings => {
                    self.settings_open = !self.settings_open;
                    if self.settings_open {
                        self.usage_open = false;
                    }
                }
                TitlebarAction::ToggleNotifications => {
                    self.config.notifications_enabled = !self.config.notifications_enabled;
                    self.sessions
                        .set_notifications_enabled(self.config.notifications_enabled);
                    self.config.save();
                }
            }
        }

        if self.settings_open {
            let active_cwd = self
                .sessions
                .active_session()
                .map(|s| s.cwd.clone())
                .unwrap_or_else(|| term_core::BaseFolderPreset::Home.resolve_path());
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG_ROOT))
                .show(ctx, |ui| {
                    if let Some(act) = render_settings_overlay(
                        ui,
                        &self.config,
                        &active_cwd,
                        &mut self.settings_state,
                    ) {
                        match act {
                            SettingsOverlayAction::Close => self.settings_open = false,
                            SettingsOverlayAction::SetFontSize(sz) => {
                                self.config.font_size = sz.clamp(10.0, 24.0);
                                self.config.save();
                            }
                            SettingsOverlayAction::SetDefaultShell(kind) => {
                                self.config.default_shell = kind;
                                self.config.save();
                            }
                            SettingsOverlayAction::SetNotifications(enabled) => {
                                self.config.notifications_enabled = enabled;
                                self.sessions.set_notifications_enabled(enabled);
                                self.config.save();
                            }
                            SettingsOverlayAction::SetRestoreSessions(enabled) => {
                                self.config.restore_sessions_on_startup = enabled;
                                if enabled {
                                    self.config.saved_tabs = self.sessions.export_saved_tabs();
                                } else {
                                    self.config.saved_tabs.clear();
                                }
                                self.config.save();
                            }
                            SettingsOverlayAction::SetDefaultCwd(cwd) => {
                                self.config.default_cwd = cwd;
                                self.config.save();
                            }
                            SettingsOverlayAction::AddExtraLogPath(path) => {
                                if !self.config.extra_log_paths.contains(&path) {
                                    self.config.extra_log_paths.push(path);
                                    self.config.save();
                                    let _ = self.telemetry.tx.send(
                                        TelemetryCommand::UpdateWatchPaths(
                                            self.config.extra_log_paths.clone(),
                                        ),
                                    );
                                }
                            }
                            SettingsOverlayAction::RemoveExtraLogPath(idx) => {
                                if idx < self.config.extra_log_paths.len() {
                                    self.config.extra_log_paths.remove(idx);
                                    self.config.save();
                                    let _ = self.telemetry.tx.send(
                                        TelemetryCommand::UpdateWatchPaths(
                                            self.config.extra_log_paths.clone(),
                                        ),
                                    );
                                }
                            }
                            SettingsOverlayAction::RescanTelemetry => {
                                let _ = self.telemetry.tx.send(TelemetryCommand::ForceRescan);
                            }
                        }
                    }
                });
        } else if self.usage_open {
            // Overlay a pantalla completa 'Uso de agentes'
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG_ROOT))
                .show(ctx, |ui| {
                    if let Some(act) =
                        render_usage_overlay(ui, self.dashboard.as_ref(), self.usage_range)
                    {
                        match act {
                            UsageOverlayAction::Close => self.usage_open = false,
                            UsageOverlayAction::SetRange(r) => {
                                self.usage_range = r;
                                self.request_dashboard_query();
                            }
                            UsageOverlayAction::ToggleAgentFilter(agent) => {
                                if self.selected_agent.as_deref() == Some(agent.as_str()) {
                                    self.selected_agent = None;
                                } else {
                                    self.selected_agent = Some(agent);
                                }
                                self.request_dashboard_query();
                            }
                            UsageOverlayAction::ClearAgentFilter => {
                                self.selected_agent = None;
                                self.request_dashboard_query();
                            }
                            UsageOverlayAction::ToggleDemoMode(demo) => {
                                self.use_demo_override = Some(demo);
                                self.request_dashboard_query();
                            }
                            UsageOverlayAction::RescanNow => {
                                let _ = self.telemetry.tx.send(TelemetryCommand::ForceRescan);
                            }
                        }
                    }
                });
        } else {
            // Barra lateral izquierda de sesiones y agentes
            if self.config.sidebar_visible {
                if let Some(act) = render_sidebar(
                    ctx,
                    &self.sessions,
                    self.config.default_shell,
                    &mut self.sidebar_state,
                ) {
                    match act {
                        SidebarAction::OpenShellSession(kind) => {
                            self.spawn_shell_tab_with_kind(kind);
                        }
                        SidebarAction::NewAntigravitySession => self.spawn_antigravity_tab(),
                        SidebarAction::NewGeminiSession => self.spawn_gemini_tab(),
                        SidebarAction::FocusSession(id) => self.sessions.focus_session(id),
                        SidebarAction::ArchiveSession(id) => {
                            self.sessions.archive_session(id);
                            self.view_states.remove(&id);
                        }
                        SidebarAction::ReopenArchived(id) => {
                            let (cols, rows) = self.last_viewport_grid;
                            if let Err(err) =
                                self.sessions.reopen_archived_session_with_size(id, cols, rows)
                            {
                                self.startup_error = Some(err.to_string());
                            } else {
                                self.sidebar_state.show_archived = false;
                                self.usage_open = false;
                            }
                        }
                        SidebarAction::DeleteArchived(id) => {
                            self.sessions.delete_archived_session(id);
                        }
                        SidebarAction::ClearArchived => {
                            self.sessions.clear_archived();
                        }
                        SidebarAction::OpenUsageOverlay => {
                            self.usage_open = true;
                            self.request_dashboard_query();
                        }
                        SidebarAction::OpenCommandsPanel => self.toggle_commands_panel(),
                    }
                }
            }

            // Panel lateral derecho: herramientas (navegación de carpetas + comandos rápidos)
            if self.commands_open {
                let active_session_id = self.sessions.active_session_id();
                let (active_is_cmd, active_cwd) = self
                    .sessions
                    .active_session()
                    .map(|s| (s.shell_kind.is_cmd(), s.cwd.clone()))
                    .unwrap_or_else(|| {
                        (
                            self.config.default_shell.is_cmd(),
                            term_core::BaseFolderPreset::Home.resolve_path(),
                        )
                    });
                if let Some(act) = render_commands_panel(
                    ctx,
                    &mut self.commands_state,
                    active_session_id,
                    active_is_cmd,
                    &active_cwd,
                    self.config.default_cwd.as_deref(),
                    &self.config.favorite_folders,
                    &self.config.custom_commands,
                ) {
                    match act {
                        CommandsPanelAction::InsertCommand(cmd) => {
                            if let Some(session) = self.sessions.active_session_mut() {
                                session.write_input(cmd.as_bytes());
                            }
                            if let Some(fid) = ctx.memory(|m| m.focused()) {
                                ctx.memory_mut(|m| m.surrender_focus(fid));
                            }
                        }
                        CommandsPanelAction::RunCommand(cmd) => {
                            if let Some(session) = self.sessions.active_session_mut() {
                                let line = format!("{cmd}\r");
                                session.write_input(line.as_bytes());
                            }
                            if let Some(fid) = ctx.memory(|m| m.focused()) {
                                ctx.memory_mut(|m| m.surrender_focus(fid));
                            }
                        }
                        CommandsPanelAction::NavigateTo {
                            command,
                            target_dir,
                        } => {
                            if let Some(session) = self.sessions.active_session_mut() {
                                let line = format!("{command}\r");
                                session.write_input(line.as_bytes());
                                if target_dir.is_dir() {
                                    let old_project = session.project_name.clone();
                                    session.cwd = target_dir.clone();
                                    session.project_name =
                                        term_core::detect_project_name(&session.cwd);
                                    if session.agent_kind == AgentKind::Shell
                                        && session.title == old_project
                                    {
                                        session.title = session.project_name.clone();
                                    }
                                    self.commands_state.force_refresh_subfolders(&target_dir);
                                }
                            }
                            if let Some(fid) = ctx.memory(|m| m.focused()) {
                                ctx.memory_mut(|m| m.surrender_focus(fid));
                            }
                        }
                        CommandsPanelAction::SetFavoriteFolder { slot, path } => {
                            self.config.set_favorite_folder(slot, path);
                            self.config.save();
                        }
                        CommandsPanelAction::AddCustomCommand {
                            command,
                            purpose,
                            category,
                            shell,
                        } => {
                            if self
                                .config
                                .add_custom_command(command, purpose, category, shell)
                            {
                                self.config.save();
                            }
                        }
                        CommandsPanelAction::DeleteCustomCommand(id) => {
                            self.config.remove_custom_command(&id);
                            self.config.save();
                        }
                        CommandsPanelAction::SetDefaultCwd(path) => {
                            self.config.default_cwd = path;
                            self.config.save();
                        }
                    }
                }
            }

            // Panel central de terminal (soporta paneles divididos horizontal/vertical)
            let mut deferred_pane_action: Option<TerminalViewAction> = None;
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG_ROOT))
                .show(ctx, |ui| {
                    if let (Some(active_id), Some(mut root)) = (
                        self.sessions.active_session_id(),
                        self.sessions.active_tab_root().cloned(),
                    ) {
                        let is_split = root.pane_count() > 1;
                        let full_rect = ui.available_rect_before_wrap();
                        let mut active_grid = None;
                        render_pane_tree(
                            ui,
                            &mut root,
                            full_rect,
                            active_id,
                            is_split,
                            self.config.font_size,
                            &mut self.sessions,
                            &mut self.view_states,
                            &mut active_grid,
                            &mut deferred_pane_action,
                            0,
                        );
                        self.sessions.set_active_tab_root(root);

                        let minimized =
                            ctx.input(|i| i.viewport().minimized.unwrap_or(false));
                        if !minimized {
                            if let Some(grid) = active_grid {
                                if !is_split && grid.0 >= 24 && grid.1 >= 8 {
                                    self.last_viewport_grid = grid;
                                }
                            }
                        }
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.add_space(ui.available_height() * 0.38);
                            ui.label(
                                egui::RichText::new("Waston")
                                    .size(22.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(6.0);
                            if let Some(ref err) = self.startup_error {
                                ui.label(
                                    egui::RichText::new(format!("No se pudo abrir la consola: {err}"))
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.add_space(8.0);
                            }
                            ui.horizontal(|ui| {
                                let total_w = 276.0;
                                let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
                                ui.add_space(pad);
                                if ui.button("+ PowerShell").clicked() {
                                    self.spawn_shell_tab_with_kind(term_core::ShellKind::PowerShell7);
                                }
                                if ui.button("+ CMD").clicked() {
                                    self.spawn_shell_tab_with_kind(term_core::ShellKind::Cmd);
                                }
                                if ui.button("Antigravity").clicked() {
                                    self.spawn_antigravity_tab();
                                }
                            });
                        });
                    }
                });

            if let Some(pane_act) = deferred_pane_action {
                match pane_act {
                    TerminalViewAction::FocusPane(id) => self.sessions.focus_pane(id),
                    TerminalViewAction::SplitRight => self.split_current_pane(true),
                    TerminalViewAction::SplitDown => self.split_current_pane(false),
                    TerminalViewAction::ClosePane(id) => {
                        self.sessions.close_pane(id);
                        self.view_states.remove(&id);
                        self.persist_open_tabs();
                    }
                }
            }
        }

        // Animación fluida mientras algún comando está trabajando; bajo consumo en reposo
        let any_working = self
            .sessions
            .active_summaries()
            .iter()
            .any(|s| s.status == SessionStatus::Working);
        let next_repaint = if any_working {
            std::time::Duration::from_millis(33)
        } else {
            std::time::Duration::from_millis(500)
        };
        ctx.request_repaint_after(next_repaint);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_pane_tree(
    ui: &mut egui::Ui,
    node: &mut PaneNode,
    rect: Rect,
    active_id: SessionId,
    is_split: bool,
    font_size: f32,
    sessions: &mut SessionManager,
    view_states: &mut HashMap<SessionId, TerminalViewState>,
    active_grid: &mut Option<(u16, u16)>,
    out_action: &mut Option<TerminalViewAction>,
    node_id: u64,
) {
    match node {
        PaneNode::Leaf(sid) => {
            let sid = *sid;
            let is_active = sid == active_id;
            let view_state = view_states.entry(sid).or_default();
            if let Some(session) = sessions.session_mut(sid) {
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |pane_ui| {
                    let (grid, act) = render_terminal_view(
                        pane_ui,
                        session,
                        view_state,
                        font_size,
                        is_active,
                        is_split,
                    );
                    if is_active {
                        *active_grid = Some(grid);
                    }
                    if act.is_some() {
                        *out_action = act;
                    }
                });
            }
        }
        PaneNode::Split {
            horizontal,
            ratio,
            first,
            second,
        } => {
            let sep = 4.0_f32;
            let r = ratio.clamp(0.15, 0.85);
            let (first_rect, sep_rect, second_rect) = if *horizontal {
                let split_x = rect.min.x + (rect.width() - sep).max(1.0) * r;
                (
                    Rect::from_min_max(rect.min, Pos2::new(split_x, rect.max.y)),
                    Rect::from_min_size(Pos2::new(split_x, rect.min.y), Vec2::new(sep, rect.height())),
                    Rect::from_min_max(Pos2::new(split_x + sep, rect.min.y), rect.max),
                )
            } else {
                let split_y = rect.min.y + (rect.height() - sep).max(1.0) * r;
                (
                    Rect::from_min_max(rect.min, Pos2::new(rect.max.x, split_y)),
                    Rect::from_min_size(Pos2::new(rect.min.x, split_y), Vec2::new(rect.width(), sep)),
                    Rect::from_min_max(Pos2::new(rect.min.x, split_y + sep), rect.max),
                )
            };

            let sep_resp = ui.interact(
                sep_rect,
                ui.id().with(("pane_splitter", node_id)),
                Sense::drag(),
            );
            if sep_resp.hovered() || sep_resp.dragged() {
                ui.ctx().set_cursor_icon(if *horizontal {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
            }
            if sep_resp.dragged() {
                let delta = sep_resp.drag_delta();
                if *horizontal && rect.width() > 40.0 {
                    *ratio = (*ratio + delta.x / rect.width()).clamp(0.15, 0.85);
                } else if !*horizontal && rect.height() > 40.0 {
                    *ratio = (*ratio + delta.y / rect.height()).clamp(0.15, 0.85);
                }
            }
            let sep_color = if sep_resp.hovered() || sep_resp.dragged() {
                ACCENT_BLUE
            } else {
                BORDER_SUBTLE
            };
            ui.painter()
                .rect_filled(sep_rect, egui::CornerRadius::ZERO, sep_color);

            render_pane_tree(
                ui,
                first,
                first_rect,
                active_id,
                true,
                font_size,
                sessions,
                view_states,
                active_grid,
                out_action,
                node_id.wrapping_mul(2).wrapping_add(1),
            );
            render_pane_tree(
                ui,
                second,
                second_rect,
                active_id,
                true,
                font_size,
                sessions,
                view_states,
                active_grid,
                out_action,
                node_id.wrapping_mul(2).wrapping_add(2),
            );
        }
    }
}

/// Permite redimensionar la ventana sin bordes desde cualquier esquina o borde en Windows.
fn handle_frameless_resize(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if maximized {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let border = 5.0;
    let left = pos.x <= screen.min.x + border;
    let right = pos.x >= screen.max.x - border;
    let top = pos.y <= screen.min.y + border;
    let bottom = pos.y >= screen.max.y - border;

    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (_, true, true, _) => Some(ResizeDirection::NorthEast),
        (true, _, _, true) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (true, _, _, _) => Some(ResizeDirection::West),
        (_, true, _, _) => Some(ResizeDirection::East),
        (_, _, true, _) => Some(ResizeDirection::North),
        (_, _, _, true) => Some(ResizeDirection::South),
        _ => None,
    };

    if let Some(d) = dir {
        let icon = match d {
            ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(icon);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
    }
}
