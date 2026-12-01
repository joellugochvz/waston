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
            AgentKind::Shell => "Consola",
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
    pub fn inspect_descendants(
        &self,
        root_pid: Option<u32>,
    ) -> (bool, Option<AgentKind>, Option<String>) {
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
                if name == "agy"
                    || name == "agy.exe"
                    || name.contains("antigravity")
                    || name.contains("jetski")
                {
                    detected_agent = Some(AgentKind::Antigravity);
                    notable_name = Some("agy".to_string());
                    break;
                }
                if name.contains("gemini") {
                    detected_agent = Some(AgentKind::GeminiCli);
                    notable_name = Some("gemini".to_string());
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

/// Detecta si la última línea visible corresponde a un prompt vacío de PowerShell, CMD o bash.
pub fn is_idle_shell_prompt(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    // PowerShell: "PS C:\Users\...>" o "PS /home/...>"
    if t.starts_with("PS ") && t.ends_with('>') {
        return true;
    }
    // CMD: "C:\Users\...>" o "D:\dev>"
    if t.len() >= 3 {
        let bytes = t.as_bytes();
        if bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' && t.ends_with('>') {
            return true;
        }
    }
    // Unix bash/zsh: "user@host:~/dir$"
    t.contains('@') && (t.ends_with('$') || t.ends_with('#'))
}

/// Extrae la ruta de trabajo actual desde una línea de prompt de PowerShell, CMD o bash/zsh.
pub fn extract_cwd_from_prompt(line: &str) -> Option<std::path::PathBuf> {
    let t = line.trim();
    if t.is_empty() {
        return None;
    }

    // PowerShell: "PS D:\Users\JOEL LUGO\Documents>" o "PS /home/user>"
    if let Some(rest) = t.strip_prefix("PS ") {
        if let Some(gt) = rest.find('>') {
            let candidate = rest[..gt].trim();
            if is_plausible_path(candidate) {
                return Some(expand_tilde_path(candidate));
            }
        }
    }

    // CMD: "D:\Users\JOEL LUGO\Documents>" o "C:\>"
    if t.len() >= 3 {
        let bytes = t.as_bytes();
        if bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
            if let Some(gt) = t.find('>') {
                let candidate = t[..gt].trim();
                if is_plausible_path(candidate) {
                    return Some(std::path::PathBuf::from(candidate));
                }
            }
        }
    }

    // Unix bash/zsh: "user@host:~/waston$" o "user@host:/tmp#"
    if let Some(at_idx) = t.find('@') {
        let after_at = &t[at_idx + 1..];
        if let Some(colon_idx) = after_at.find(':') {
            let after_colon = &after_at[colon_idx + 1..];
            if let Some(delim) = after_colon.find(['$', '#']) {
                let candidate = after_colon[..delim].trim();
                if candidate.starts_with('~') || candidate.starts_with('/') {
                    return Some(expand_tilde_path(candidate));
                }
            }
        }
    }

    None
}

fn is_plausible_path(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let bytes = s.as_bytes();
    let win_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let unc = s.starts_with("\\\\");
    let unix = s.starts_with('/') || s == "~" || s.starts_with("~/");
    win_drive || unc || unix
}

fn expand_tilde_path(s: &str) -> std::path::PathBuf {
    if s == "~" {
        return dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from(s));
    }
    if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    std::path::PathBuf::from(s)
}

/// Evalúa el estado de una sesión combinando actividad PTY, procesos hijos,
/// comandos silenciosos en curso (como `irm ... | iex`), título OSC y heurística de prompts.
pub fn infer_session_status(
    has_child_process: bool,
    command_pending: bool,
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
    let last_line = recent_lines.last().map(String::as_str).unwrap_or("");
    let at_idle_prompt = is_idle_shell_prompt(last_line);

    // Solo marcar "Trabajando" si realmente hay un subproceso o un comando enviado en curso
    // (evita falsos positivos al escribir teclas o al redimensionar ConPTY).
    if (has_child_process || command_pending)
        && last_output_age < Duration::from_millis(2400)
        && !at_idle_prompt
    {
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
                    "Ejecutando proceso".to_string()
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

    // Comando silencioso en ejecución dentro de PowerShell (ej. `irm ... | iex`):
    // el usuario pulsó Enter y el prompt vacío todavía no regresa.
    if command_pending && !at_idle_prompt {
        if waiting_prompt {
            return (
                SessionStatus::Waiting,
                if tail_snippet.is_empty() {
                    "Esperando confirmación".to_string()
                } else {
                    tail_snippet
                },
            );
        }
        return (
            SessionStatus::Working,
            if tail_snippet.is_empty() {
                "Ejecutando comando…".to_string()
            } else {
                tail_snippet
            },
        );
    }

    // Sin subproceso activo y en prompt vacío: Listo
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

pub fn extract_clean_snippet(lines: &[String]) -> String {
    for line in lines.iter().rev().take(6) {
        let trimmed = line.trim();
        if trimmed.len() < 3 {
            continue;
        }
        if is_idle_shell_prompt(trimmed) {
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
