use crate::detector::{
    extract_clean_snippet, infer_session_status, is_idle_shell_prompt, AgentKind, ProcessInspector,
    SessionStatus,
};
use crate::emulator::{RenderSnapshot, TerminalEmulator};
use crate::notify_os::notify_agent_event;
use crate::pty::{
    detect_default_shell, detect_project_name, resolve_shell_option, ShellKind, ShellOption,
};
use anyhow::{Context, Result};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(pub Uuid);

/// Árbol de paneles divididos dentro de una pestaña.
#[derive(Debug, Clone)]
pub enum PaneNode {
    Leaf(SessionId),
    Split {
        /// `true` = izquierda / derecha, `false` = arriba / abajo.
        horizontal: bool,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

impl PaneNode {
    pub fn primary_session(&self) -> SessionId {
        match self {
            PaneNode::Leaf(id) => *id,
            PaneNode::Split { first, .. } => first.primary_session(),
        }
    }

    pub fn collect_sessions(&self, out: &mut Vec<SessionId>) {
        match self {
            PaneNode::Leaf(id) => out.push(*id),
            PaneNode::Split { first, second, .. } => {
                first.collect_sessions(out);
                second.collect_sessions(out);
            }
        }
    }

    pub fn contains(&self, target: SessionId) -> bool {
        match self {
            PaneNode::Leaf(id) => *id == target,
            PaneNode::Split { first, second, .. } => {
                first.contains(target) || second.contains(target)
            }
        }
    }

    pub fn pane_count(&self) -> usize {
        match self {
            PaneNode::Leaf(_) => 1,
            PaneNode::Split { first, second, .. } => first.pane_count() + second.pane_count(),
        }
    }

    pub fn split_leaf(&mut self, target: SessionId, new_id: SessionId, horizontal: bool) -> bool {
        match self {
            PaneNode::Leaf(id) if *id == target => {
                let existing = *id;
                *self = PaneNode::Split {
                    horizontal,
                    ratio: 0.5,
                    first: Box::new(PaneNode::Leaf(existing)),
                    second: Box::new(PaneNode::Leaf(new_id)),
                };
                true
            }
            PaneNode::Leaf(_) => false,
            PaneNode::Split { first, second, .. } => {
                first.split_leaf(target, new_id, horizontal)
                    || second.split_leaf(target, new_id, horizontal)
            }
        }
    }

    pub fn remove_leaf(self, target: SessionId) -> Option<PaneNode> {
        match self {
            PaneNode::Leaf(id) => {
                if id == target {
                    None
                } else {
                    Some(PaneNode::Leaf(id))
                }
            }
            PaneNode::Split {
                horizontal,
                ratio,
                first,
                second,
            } => {
                let left = first.remove_leaf(target);
                let right = second.remove_leaf(target);
                match (left, right) {
                    (Some(l), Some(r)) => Some(PaneNode::Split {
                        horizontal,
                        ratio,
                        first: Box::new(l),
                        second: Box::new(r),
                    }),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct TabItem {
    pub id: Uuid,
    pub root: PaneNode,
    pub active_pane: SessionId,
}

#[derive(Debug, Clone)]
pub struct SessionSummary {
    pub id: SessionId,
    pub title: String,
    pub project_name: String,
    pub cwd: PathBuf,
    pub shell_kind: ShellKind,
    pub agent_kind: AgentKind,
    pub status: SessionStatus,
    pub status_snippet: String,
    pub elapsed: Duration,
    pub busy_elapsed: Option<Duration>,
    pub archived: bool,
    pub archived_elapsed: Option<Duration>,
    pub archived_preview: String,
    pub exited: bool,
}

struct LiveRuntime {
    emulator: Arc<Mutex<TerminalEmulator>>,
    last_output: Arc<Mutex<Instant>>,
    exited: Arc<Mutex<bool>>,
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Box<dyn Child + Send + Sync>,
    shell_pid: Option<u32>,
}

pub struct TerminalSession {
    pub id: SessionId,
    pub title: String,
    pub project_name: String,
    pub cwd: PathBuf,
    pub shell_kind: ShellKind,
    pub agent_kind: AgentKind,
    pub status: SessionStatus,
    pub status_snippet: String,
    pub created_at: Instant,
    pub last_status_change: Instant,
    pub command_started_at: Option<Instant>,
    pub working_started_at: Option<Instant>,
    pub user_initiated_work: bool,
    pub notified_current_task: bool,
    pub archived: bool,
    pub archived_at: Option<Instant>,
    pub archived_preview: String,
    runtime: Option<LiveRuntime>,
}

impl TerminalSession {
    pub fn spawn(
        shell: ShellOption,
        cwd: PathBuf,
        initial_command: Option<&str>,
        initial_agent: AgentKind,
        cols: u16,
        rows: u16,
        wake_ui: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(10),
                cols: cols.max(30),
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("error abriendo ConPTY/PTY")?;

        let mut cmd = CommandBuilder::new(&shell.program);
        for arg in &shell.args {
            cmd.arg(arg);
        }
        cmd.cwd(&cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair
            .slave
            .spawn_command(cmd)
            .with_context(|| format!("no se pudo iniciar {:?}", shell.program))?;
        let shell_pid = child.process_id();
        // Liberar el extremo slave de inmediato para evitar bloqueos de EOF en ConPTY/Unix PTY
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader()?;
        let writer = Arc::new(Mutex::new(pair.master.take_writer()?));

        if let Some(init_cmd) = initial_command {
            let line = format!("{init_cmd}\r\n");
            if let Ok(mut w) = writer.lock() {
                let _ = w.write_all(line.as_bytes());
                let _ = w.flush();
            }
        }

        let emulator = Arc::new(Mutex::new(TerminalEmulator::new(
            cols as usize,
            rows as usize,
        )));
        let last_output = Arc::new(Mutex::new(Instant::now()));
        let exited = Arc::new(Mutex::new(false));

        let emu_bg = Arc::clone(&emulator);
        let out_bg = Arc::clone(&last_output);
        let exit_bg = Arc::clone(&exited);
        let writer_bg = Arc::clone(&writer);

        thread::Builder::new()
            .name("waston-pty-reader".to_string())
            .spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let pty_replies = if let Ok(mut emu) = emu_bg.lock() {
                                emu.feed_bytes(&buf[..n]);
                                emu.take_pty_writes()
                            } else {
                                Vec::new()
                            };
                            if !pty_replies.is_empty() {
                                if let Ok(mut w) = writer_bg.lock() {
                                    for reply in pty_replies {
                                        let _ = w.write_all(reply.as_bytes());
                                    }
                                    let _ = w.flush();
                                }
                            }
                            if let Ok(mut ts) = out_bg.lock() {
                                *ts = Instant::now();
                            }
                            wake_ui();
                        }
                        Err(_) => break,
                    }
                }
                if let Ok(mut ex) = exit_bg.lock() {
                    *ex = true;
                }
                wake_ui();
            })?;

        let project_name = detect_project_name(&cwd);
        let title = if initial_agent != AgentKind::Shell {
            initial_agent.display_name().to_string()
        } else {
            project_name.clone()
        };

        let now = Instant::now();
        Ok(Self {
            id: SessionId(Uuid::new_v4()),
            title,
            project_name,
            cwd,
            shell_kind: shell.kind,
            agent_kind: initial_agent,
            status: SessionStatus::Done,
            status_snippet: "Listo".to_string(),
            created_at: now,
            last_status_change: now,
            command_started_at: initial_command.map(|_| now),
            working_started_at: None,
            user_initiated_work: initial_command.is_some(),
            notified_current_task: false,
            archived: false,
            archived_at: None,
            archived_preview: String::new(),
            runtime: Some(LiveRuntime {
                emulator,
                last_output,
                exited,
                master: pair.master,
                writer,
                child,
                shell_pid,
            }),
        })
    }

    pub fn write_input(&mut self, bytes: &[u8]) {
        if bytes.contains(&b'\r') || bytes.contains(&b'\n') {
            if self.command_started_at.is_none() {
                self.command_started_at = Some(Instant::now());
            }
            self.user_initiated_work = true;
            self.notified_current_task = false;
        } else if bytes.contains(&0x03) {
            // Ctrl+C cancela el comando en curso
            self.command_started_at = None;
            self.working_started_at = None;
            self.user_initiated_work = false;
            self.notified_current_task = true;
        }

        if let Some(rt) = &mut self.runtime {
            if let Ok(mut w) = rt.writer.lock() {
                let _ = w.write_all(bytes);
                let _ = w.flush();
            }
            if let Ok(mut emu) = rt.emulator.lock() {
                emu.scroll_to_bottom();
            }
        }
    }

    pub fn busy_elapsed(&self) -> Option<Duration> {
        if self.status == SessionStatus::Working {
            Some(
                self.command_started_at
                    .map(|t| t.elapsed())
                    .unwrap_or_else(|| self.last_status_change.elapsed()),
            )
        } else {
            None
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(20);
        let rows = rows.max(5);
        if let Some(rt) = &mut self.runtime {
            // Redimensionar primero el emulador para que esté sincronizado cuando ConPTY reenvíe el viewport
            if let Ok(mut emu) = rt.emulator.lock() {
                emu.resize(cols as usize, rows as usize);
            }
            let _ = rt.master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
    }

    pub fn scroll_display(&mut self, delta_lines: i32) {
        if let Some(rt) = &self.runtime {
            if let Ok(mut emu) = rt.emulator.lock() {
                emu.scroll_display(delta_lines);
            }
        }
    }

    pub fn scroll_to_bottom(&mut self) {
        if let Some(rt) = &self.runtime {
            if let Ok(mut emu) = rt.emulator.lock() {
                emu.scroll_to_bottom();
            }
        }
    }

    pub fn scroll_to_abs_line(&mut self, abs_line: i32) {
        if let Some(rt) = &self.runtime {
            if let Ok(mut emu) = rt.emulator.lock() {
                emu.scroll_to_abs_line(abs_line);
            }
        }
    }

    pub fn search_text(&self, query: &str) -> Vec<crate::emulator::SearchMatch> {
        self.runtime
            .as_ref()
            .and_then(|rt| rt.emulator.lock().ok())
            .map(|emu| emu.search_text(query))
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> Option<RenderSnapshot> {
        let rt = self.runtime.as_ref()?;
        let emu = rt.emulator.lock().ok()?;
        Some(emu.snapshot())
    }

    pub fn extract_selection(&self, start: (usize, usize), end: (usize, usize)) -> String {
        self.runtime
            .as_ref()
            .and_then(|rt| rt.emulator.lock().ok())
            .map(|emu| emu.extract_text_rect(start, end))
            .unwrap_or_default()
    }

    pub fn is_exited(&self) -> bool {
        self.runtime
            .as_ref()
            .and_then(|rt| rt.exited.lock().ok().map(|g| *g))
            .unwrap_or(true)
    }

    pub fn archive(&mut self) {
        // Capturar la última actividad útil antes de cerrar el PTY
        let preview = self
            .snapshot()
            .map(|snap| extract_clean_snippet(&snap.recent_lines))
            .unwrap_or_default();
        self.archived_preview = if !preview.is_empty() {
            preview
        } else if !self.status_snippet.is_empty() && self.status_snippet != "Listo" {
            self.status_snippet.clone()
        } else {
            self.cwd
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| format!("Carpeta: {n}"))
                .unwrap_or_else(|| "Sesión cerrada".to_string())
        };
        self.archived = true;
        self.archived_at = Some(Instant::now());
        self.command_started_at = None;
        if let Some(mut rt) = self.runtime.take() {
            let _ = rt.child.kill();
        }
        self.status = SessionStatus::Done;
        self.status_snippet = "Archivada".to_string();
    }

    pub fn summary(&self) -> SessionSummary {
        SessionSummary {
            id: self.id,
            title: self.title.clone(),
            project_name: self.project_name.clone(),
            cwd: self.cwd.clone(),
            shell_kind: self.shell_kind,
            agent_kind: self.agent_kind,
            status: self.status,
            status_snippet: self.status_snippet.clone(),
            elapsed: self.created_at.elapsed(),
            busy_elapsed: self.busy_elapsed(),
            archived: self.archived,
            archived_elapsed: self.archived_at.map(|t| t.elapsed()),
            archived_preview: self.archived_preview.clone(),
            exited: self.is_exited(),
        }
    }
}

pub struct SessionManager {
    sessions: Vec<TerminalSession>,
    tabs: Vec<TabItem>,
    active_tab: usize,
    inspector: ProcessInspector,
    last_poll: Instant,
    wake_ui: Arc<dyn Fn() + Send + Sync>,
    notifications_enabled: bool,
}

impl SessionManager {
    pub fn new(wake_ui: Arc<dyn Fn() + Send + Sync>, notifications_enabled: bool) -> Self {
        Self {
            sessions: Vec::new(),
            tabs: Vec::new(),
            active_tab: 0,
            inspector: ProcessInspector::new(),
            last_poll: Instant::now() - Duration::from_secs(5),
            wake_ui,
            notifications_enabled,
        }
    }

    pub fn set_notifications_enabled(&mut self, enabled: bool) {
        self.notifications_enabled = enabled;
    }

    pub fn spawn_new_tab(
        &mut self,
        shell: Option<ShellOption>,
        cwd: Option<PathBuf>,
        initial_command: Option<&str>,
        initial_agent: AgentKind,
    ) -> Result<SessionId> {
        self.spawn_new_tab_with_size(shell, cwd, initial_command, initial_agent, 120, 34)
    }

    pub fn spawn_new_tab_with_size(
        &mut self,
        shell: Option<ShellOption>,
        cwd: Option<PathBuf>,
        initial_command: Option<&str>,
        initial_agent: AgentKind,
        cols: u16,
        rows: u16,
    ) -> Result<SessionId> {
        let shell = shell.unwrap_or_else(detect_default_shell);
        let cwd = cwd.unwrap_or_else(|| {
            std::env::current_dir()
                .ok()
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from("."))
        });

        let session = TerminalSession::spawn(
            shell,
            cwd,
            initial_command,
            initial_agent,
            cols.max(24),
            rows.max(8),
            Arc::clone(&self.wake_ui),
        )?;
        let id = session.id;
        self.sessions.push(session);
        self.tabs.push(TabItem {
            id: Uuid::new_v4(),
            root: PaneNode::Leaf(id),
            active_pane: id,
        });
        self.active_tab = self.tabs.len().saturating_sub(1);
        Ok(id)
    }

    pub fn tabs(&self) -> &[TabItem] {
        &self.tabs
    }

    pub fn active_tab_index(&self) -> usize {
        self.active_tab
    }

    pub fn set_active_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active_tab = index;
        }
    }

    pub fn active_tab_root(&self) -> Option<&PaneNode> {
        self.tabs.get(self.active_tab).map(|t| &t.root)
    }

    pub fn set_active_tab_root(&mut self, root: PaneNode) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.root = root;
        }
    }

    pub fn active_tab_pane_count(&self) -> usize {
        self.tabs
            .get(self.active_tab)
            .map(|t| t.root.pane_count())
            .unwrap_or(0)
    }

    pub fn focus_session(&mut self, id: SessionId) {
        if let Some(pos) = self.tabs.iter().position(|t| t.root.contains(id)) {
            self.active_tab = pos;
            self.tabs[pos].active_pane = id;
        }
    }

    pub fn focus_pane(&mut self, id: SessionId) {
        self.focus_session(id);
    }

    pub fn split_active_pane(
        &mut self,
        horizontal: bool,
        cols: u16,
        rows: u16,
    ) -> Result<SessionId> {
        let Some(target_id) = self.active_session_id() else {
            return self.spawn_new_tab_with_size(None, None, None, AgentKind::Shell, cols, rows);
        };
        let (shell_kind, cwd) = self
            .session(target_id)
            .map(|s| (s.shell_kind, s.cwd.clone()))
            .unwrap_or_else(|| {
                (
                    detect_default_shell().kind,
                    dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")),
                )
            });
        let shell = resolve_shell_option(shell_kind);
        let session = TerminalSession::spawn(
            shell,
            cwd,
            None,
            AgentKind::Shell,
            cols.max(24),
            rows.max(8),
            Arc::clone(&self.wake_ui),
        )?;
        let new_id = session.id;
        self.sessions.push(session);
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.root.split_leaf(target_id, new_id, horizontal);
            tab.active_pane = new_id;
        }
        Ok(new_id)
    }

    pub fn cycle_tab(&mut self, forward: bool) {
        if self.tabs.is_empty() {
            return;
        }
        if forward {
            self.active_tab = (self.active_tab + 1) % self.tabs.len();
        } else {
            self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
        }
    }

    pub fn active_session_id(&self) -> Option<SessionId> {
        self.tabs.get(self.active_tab).map(|t| t.active_pane)
    }

    pub fn active_session(&self) -> Option<&TerminalSession> {
        let id = self.active_session_id()?;
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn active_session_mut(&mut self) -> Option<&mut TerminalSession> {
        let id = self.active_session_id()?;
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn session(&self, id: SessionId) -> Option<&TerminalSession> {
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn session_mut(&mut self, id: SessionId) -> Option<&mut TerminalSession> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn close_pane(&mut self, id: SessionId) {
        if let Some(sess) = self.sessions.iter_mut().find(|s| s.id == id) {
            sess.archive();
        }
        if let Some(pos) = self.tabs.iter().position(|t| t.root.contains(id)) {
            let root = self.tabs[pos].root.clone();
            match root.remove_leaf(id) {
                Some(new_root) => {
                    let next_active = if self.tabs[pos].active_pane == id {
                        new_root.primary_session()
                    } else {
                        self.tabs[pos].active_pane
                    };
                    self.tabs[pos].root = new_root;
                    self.tabs[pos].active_pane = next_active;
                }
                None => {
                    self.tabs.remove(pos);
                    if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                        self.active_tab = self.tabs.len() - 1;
                    }
                }
            }
        }
    }

    pub fn archive_session(&mut self, id: SessionId) {
        self.close_pane(id);
    }

    pub fn export_saved_tabs(&self) -> Vec<crate::config::SavedTab> {
        self.tabs
            .iter()
            .filter_map(|tab| {
                let sess = self.session(tab.active_pane)?;
                if sess.archived {
                    return None;
                }
                Some(crate::config::SavedTab {
                    cwd: sess.cwd.clone(),
                    shell_kind: sess.shell_kind,
                })
            })
            .collect()
    }

    /// Reabre una sesión archivada en su misma carpeta y shell, eliminándola de archivadas.
    pub fn reopen_archived_session(&mut self, id: SessionId) -> Result<SessionId> {
        self.reopen_archived_session_with_size(id, 120, 34)
    }

    pub fn reopen_archived_session_with_size(
        &mut self,
        id: SessionId,
        cols: u16,
        rows: u16,
    ) -> Result<SessionId> {
        let Some(pos) = self
            .sessions
            .iter()
            .position(|s| s.id == id && s.archived)
        else {
            anyhow::bail!("sesión archivada no encontrada");
        };
        let archived = self.sessions.remove(pos);
        let shell = resolve_shell_option(archived.shell_kind);
        let init_cmd = match archived.agent_kind {
            AgentKind::Antigravity => Some("agy"),
            AgentKind::GeminiCli => Some("gemini"),
            AgentKind::Shell => None,
        };
        self.spawn_new_tab_with_size(
            Some(shell),
            Some(archived.cwd),
            init_cmd,
            archived.agent_kind,
            cols,
            rows,
        )
    }

    pub fn delete_archived_session(&mut self, id: SessionId) {
        self.sessions.retain(|s| !(s.id == id && s.archived));
    }

    pub fn clear_archived(&mut self) {
        self.sessions.retain(|s| !s.archived);
    }

    pub fn active_summaries(&self) -> Vec<SessionSummary> {
        self.sessions
            .iter()
            .filter(|s| !s.archived)
            .map(TerminalSession::summary)
            .collect()
    }

    pub fn archived_count(&self) -> usize {
        self.sessions.iter().filter(|s| s.archived).count()
    }

    pub fn archived_summaries(&self) -> Vec<SessionSummary> {
        self.sessions
            .iter()
            .filter(|s| s.archived)
            .map(TerminalSession::summary)
            .collect()
    }

    /// Actualiza estado Trabajando/Esperando/Listo y envía Toast de Windows solo para tareas largas en segundo plano.
    pub fn poll_statuses(&mut self, window_focused: bool) {
        if self.last_poll.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.last_poll = Instant::now();
        self.inspector.refresh_if_needed();

        let active_id = self.active_session_id();

        for sess in &mut self.sessions {
            if sess.archived {
                continue;
            }
            let Some(rt) = &sess.runtime else {
                continue;
            };
            let exited = rt.exited.lock().map(|g| *g).unwrap_or(true);
            let last_output_age = rt
                .last_output
                .lock()
                .map(|t| t.elapsed())
                .unwrap_or_else(|_| Duration::from_secs(999));

            let (osc_title, recent_lines) = rt
                .emulator
                .lock()
                .map(|emu| {
                    let (t, _) = emu.events_snapshot();
                    let snap = emu.snapshot();
                    (t, snap.recent_lines)
                })
                .unwrap_or((None, Vec::new()));

            let (has_child, detected_agent, _) = self.inspector.inspect_descendants(rt.shell_pid);

            if let Some(agent) = detected_agent {
                sess.agent_kind = agent;
                if sess.title == sess.project_name || sess.title == "Consola" {
                    sess.title = agent.display_name().to_string();
                }
            } else if let Some(ref title) = osc_title {
                let trimmed = title.trim();
                let is_shell_prompt = trimmed.contains('@') && trimmed.contains(':');
                if !is_shell_prompt {
                    let lower = trimmed.to_lowercase();
                    if lower.contains("antigravity") || lower == "agy" {
                        sess.agent_kind = AgentKind::Antigravity;
                    } else if lower.contains("gemini") {
                        sess.agent_kind = AgentKind::GeminiCli;
                    }
                    if !trimmed.is_empty() && trimmed.len() <= 48 {
                        sess.title = trimmed.to_string();
                    }
                }
            }

            // Detectar cambios de carpeta en tiempo real desde el prompt (PowerShell, CMD o bash)
            for line in recent_lines.iter().rev().take(3) {
                if let Some(detected_cwd) = crate::detector::extract_cwd_from_prompt(line) {
                    if detected_cwd != sess.cwd && detected_cwd.is_dir() {
                        let old_project = sess.project_name.clone();
                        sess.cwd = detected_cwd;
                        sess.project_name = detect_project_name(&sess.cwd);
                        if sess.agent_kind == AgentKind::Shell && sess.title == old_project {
                            sess.title = sess.project_name.clone();
                        }
                    }
                    break;
                }
            }

            let last_line = recent_lines.last().map(String::as_str).unwrap_or("");
            let at_idle_prompt = is_idle_shell_prompt(last_line);
            if !has_child && at_idle_prompt {
                sess.command_started_at = None;
            }
            let command_pending = sess
                .command_started_at
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(350));

            let prev_status = sess.status;
            let (new_status, snippet) = infer_session_status(
                has_child,
                command_pending,
                exited,
                last_output_age,
                &recent_lines,
                osc_title.as_deref(),
            );

            sess.status = new_status;
            sess.status_snippet = snippet;

            let is_currently_viewed = window_focused && Some(sess.id) == active_id;

            if new_status == SessionStatus::Working {
                if sess.working_started_at.is_none() {
                    sess.working_started_at = Some(Instant::now());
                }
            } else if new_status != prev_status {
                let worked_duration = sess
                    .working_started_at
                    .take()
                    .map(|t| t.elapsed())
                    .unwrap_or(Duration::ZERO);
                sess.last_status_change = Instant::now();

                // Si el usuario ya está mirando esta sesión, marcarla vista sin notificar
                if is_currently_viewed {
                    sess.notified_current_task = true;
                    sess.user_initiated_work = false;
                } else if self.notifications_enabled
                    && sess.user_initiated_work
                    && !sess.notified_current_task
                    && prev_status == SessionStatus::Working
                {
                    // Solo notificar si realmente corrió una tarea larga (>=8s para Listo, >=2s para Esperando)
                    let meets_threshold = match new_status {
                        SessionStatus::Done => worked_duration >= Duration::from_secs(8),
                        SessionStatus::Waiting => {
                            has_child && worked_duration >= Duration::from_secs(2)
                        }
                        SessionStatus::Working => false,
                    };
                    if meets_threshold {
                        sess.notified_current_task = true;
                        sess.user_initiated_work = false;
                        let title = format!("Waston · {}", sess.project_name);
                        let body = match new_status {
                            SessionStatus::Waiting => {
                                format!("{} está esperando tu aprobación o respuesta.", sess.title)
                            }
                            SessionStatus::Done => format!("{} terminó su tarea.", sess.title),
                            SessionStatus::Working => String::new(),
                        };
                        notify_agent_event(&title, &body);
                    } else if new_status == SessionStatus::Done {
                        sess.user_initiated_work = false;
                    }
                }
            } else if is_currently_viewed && new_status == SessionStatus::Done {
                // El usuario está viendo la sesión ya terminada: evitar cualquier notificación posterior
                sess.working_started_at = None;
                sess.user_initiated_work = false;
                sess.notified_current_task = true;
            }
        }
    }
}
