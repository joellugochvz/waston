use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ShellKind {
    #[default]
    PowerShell7,
    WindowsPowerShell,
    Cmd,
    SystemDefault,
}

impl ShellKind {
    pub fn label(self) -> &'static str {
        match self {
            ShellKind::PowerShell7 => "PowerShell 7",
            ShellKind::WindowsPowerShell => "Windows PowerShell",
            ShellKind::Cmd => "CMD",
            ShellKind::SystemDefault => "Shell del sistema",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            ShellKind::PowerShell7 | ShellKind::WindowsPowerShell => "PS",
            ShellKind::Cmd => "CMD",
            ShellKind::SystemDefault => "SH",
        }
    }

    pub fn is_cmd(self) -> bool {
        matches!(self, ShellKind::Cmd)
    }
}

#[derive(Debug, Clone)]
pub struct ShellOption {
    pub kind: ShellKind,
    pub label: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

pub fn detect_default_shell() -> ShellOption {
    let all = available_shells();
    all.into_iter().next().unwrap_or_else(|| ShellOption {
        kind: ShellKind::SystemDefault,
        label: "Shell".to_string(),
        program: PathBuf::from(if cfg!(windows) {
            "powershell.exe"
        } else {
            "/bin/bash"
        }),
        args: Vec::new(),
    })
}

/// Resuelve el `ShellOption` correspondiente al tipo solicitado (PowerShell o CMD),
/// cayendo al shell por defecto disponible si no aplica en la plataforma actual.
pub fn resolve_shell_option(preferred: ShellKind) -> ShellOption {
    let shells = available_shells();

    if preferred == ShellKind::Cmd {
        if let Some(cmd) = shells.iter().find(|s| s.kind == ShellKind::Cmd) {
            return cmd.clone();
        }
    }

    if matches!(
        preferred,
        ShellKind::PowerShell7 | ShellKind::WindowsPowerShell
    ) {
        if let Some(ps) = shells
            .iter()
            .find(|s| s.kind == ShellKind::PowerShell7)
            .or_else(|| shells.iter().find(|s| s.kind == ShellKind::WindowsPowerShell))
        {
            return ps.clone();
        }
    }

    detect_default_shell()
}

pub fn available_shells() -> Vec<ShellOption> {
    let mut shells = Vec::new();

    #[cfg(windows)]
    {
        if let Some(pwsh) = find_pwsh_windows() {
            shells.push(ShellOption {
                kind: ShellKind::PowerShell7,
                label: "PowerShell 7 (pwsh)".to_string(),
                program: pwsh,
                args: vec!["-NoLogo".to_string()],
            });
        }
        shells.push(ShellOption {
            kind: ShellKind::WindowsPowerShell,
            label: "Windows PowerShell".to_string(),
            program: PathBuf::from("powershell.exe"),
            args: vec!["-NoLogo".to_string()],
        });
        shells.push(ShellOption {
            kind: ShellKind::Cmd,
            label: "CMD (Símbolo del sistema)".to_string(),
            program: PathBuf::from("cmd.exe"),
            args: vec!["/K".to_string()],
        });
    }

    #[cfg(not(windows))]
    {
        let shell_path = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        shells.push(ShellOption {
            kind: ShellKind::SystemDefault,
            label: format!(
                "Shell ({})",
                Path::new(&shell_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("sh")
            ),
            program: PathBuf::from(shell_path),
            args: Vec::new(),
        });
    }

    shells
}

#[cfg(windows)]
fn find_pwsh_windows() -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("pwsh.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let standard = PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe");
    if standard.is_file() {
        return Some(standard);
    }
    None
}

/// Detecta el nombre del proyecto/repositorio Git más cercano desde `cwd`.
pub fn detect_project_name(cwd: &Path) -> String {
    let mut cur = Some(cwd);
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            if let Some(name) = dir.file_name().and_then(|s| s.to_str()) {
                return name.to_string();
            }
        }
        cur = dir.parent();
    }
    cwd.file_name()
        .and_then(|s| s.to_str())
        .map(ToString::to_string)
        .unwrap_or_else(|| cwd.to_string_lossy().to_string())
}
