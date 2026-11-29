use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgentKind {
    GeminiCli,
    Antigravity,
    Shell,
}

impl AgentKind {
    pub fn display_name(self) -> &'static str {
        match self {
            AgentKind::GeminiCli => "Gemini CLI",
            AgentKind::Antigravity => "Antigravity",
            AgentKind::Shell => "PowerShell",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionStatus {
    Working,
    Waiting,
    Done,
}

impl SessionStatus {
    pub fn label_es(self) -> &'static str {
        match self {
            SessionStatus::Working => "Trabajando",
            SessionStatus::Waiting => "Esperando",
            SessionStatus::Done => "Listo",
        }
    }
}

pub struct ProcessInspector {
    sys: System,
    last_refresh: Instant,
}

impl ProcessInspector {
    pub fn new() -> Self {
        Self {
            sys: System::new(),
            last_refresh: Instant::now() - Duration::from_secs(10),
        }
    }

    pub fn refresh_if_needed(&mut self) {
        if self.last_refresh.elapsed() >= Duration::from_millis(1200) {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            self.last_refresh = Instant::now();
        }
    }

    /// Devuelve `(has_active_child, detected_agent_kind, child_name)`.
    pub fn inspect_descendants(&self, root_pid: Option<u32>) -> (bool, Option<AgentKind>, Option<String>) {
        let Some(root) = root_pid else {
            return (false, None, None);
        };
        let root_pid = Pid::from_u32(root);
        let mut frontier = vec![root_pid];
        let mut descendants = Vec::new();

        // BFS sobre el árbol de procesos hijos
        let mut depth = 0;
        while !frontier.is_empty() && depth < 5 {
            let mut next = Vec::new();
            for (pid, proc_) in self.sys.processes() {
                if let Some(parent) = proc_.parent() {
                    if frontier.contains(&parent) && !descendants.contains(pid) {
                        descendants.push(*pid);
                        next.push(*pid);
                    }
                }
            }
            frontier = next;
            depth += 1;
        }

        let mut detected_agent = None;
        let mut notable_name = None;

        for pid in &descendants {
            if let Some(proc_) = self.sys.process(*pid) {
                let name = proc_.name().to_string_lossy().to_lowercase();
                if name.contains("conhost") || name.contains("openconsole") {
                    continue;
                }
                if name.contains("gemini") {
                    detected_agent = Some(AgentKind::GeminiCli);
                    notable_name = Some("gemini".to_string());
                    break;
                }
                if name.contains("antigravity") || name.contains("jetski") {
                    detected_agent = Some(AgentKind::Antigravity);
                    notable_name = Some("antigravity".to_string());
                    break;
                }
                if notable_name.is_none() {
                    notable_name = Some(name);
                }
            }
        }

        let has_child = notable_name.is_some();
        (has_child, detected_agent, notable_name)
    }
}

impl Default for ProcessInspector {
    fn default() -> Self {
        Self::new()
    }
}

/// Evalúa el estado de una sesión combinando actividad PTY, procesos hijos,
/// título OSC y heurística sobre las últimas líneas visibles.
pub fn infer_session_status(
    has_child_process: bool,
    exited: bool,
    last_output_age: Duration,
    recent_lines: &[String],
    osc_title: Option<&str>,
) -> (SessionStatus, String) {
    if exited {
        return (SessionStatus::Done, "Sesión finalizada".to_string());
    }

    let tail_snippet = extract_clean_snippet(recent_lines);
    let title_lower = osc_title.unwrap_or("").to_lowercase();

    // Si hay salida muy reciente, está trabajando activamente
    if last_output_age < Duration::from_millis(2400) {
        let msg = if !tail_snippet.is_empty() {
            tail_snippet
        } else {
            "Trabajando".to_string()
        };
        return (SessionStatus::Working, msg);
    }

    // Revisar si las últimas líneas o el título indican que espera confirmación o input
    let tail_window: Vec<&str> = recent_lines
        .iter()
        .rev()
        .take(4)
        .map(String::as_str)
        .collect();

    let waiting_prompt = tail_window.iter().any(|l| looks_like_waiting_prompt(l))
        || title_lower.contains("waiting")
        || title_lower.contains("approval")
        || title_lower.contains("confirm");

    if has_child_process {
        if waiting_prompt {
            let msg = if !tail_snippet.is_empty() {
                tail_snippet
            } else {
                "Esperando aprobación".to_string()
            };
            return (SessionStatus::Waiting, msg);
        }
        if last_output_age < Duration::from_secs(12) {
            return (
                SessionStatus::Working,
                if tail_snippet.is_empty() {
                    "Ejecutando agente".to_string()
                } else {
                    tail_snippet
                },
            );
        }
        return (
            SessionStatus::Waiting,
            if tail_snippet.is_empty() {
                "Esperando entrada".to_string()
            } else {
                tail_snippet
            },
        );
    }

    // Sin subproceso activo: está en el prompt del shell (Listo)
    (SessionStatus::Done, "Listo".to_string())
}

pub fn looks_like_waiting_prompt(line: &str) -> bool {
    let l = line.trim();
    if l.is_empty() {
        return false;
    }
    let lower = l.to_lowercase();
    lower.contains("[y/n]")
        || lower.contains("(y/n)")
        || lower.contains("allow once")
        || lower.contains("allow always")
        || lower.contains("approve")
        || lower.contains("confirm")
        || lower.contains("waiting for")
        || lower.contains("esperando")
        || lower.contains("press enter")
        || lower.contains("do you want to")
        || lower.contains("select an option")
        || lower.starts_with("? ")
        || l.ends_with("? ")
}

fn extract_clean_snippet(lines: &[String]) -> String {
    for line in lines.iter().rev().take(6) {
        let trimmed = line.trim();
        if trimmed.len() < 3 {
            continue;
        }
        // Ignorar prompts típicos de PowerShell vacíos (PS C:\...>)
        if trimmed.starts_with("PS ") && trimmed.ends_with('>') {
            continue;
        }
        if trimmed.chars().all(|c| "─━═-_|╭╮╰╯│┌┐└┘ ".contains(c)) {
            continue;
        }
        let clipped: String = trimmed.chars().take(46).collect();
        return clipped;
    }
    String::new()
}
