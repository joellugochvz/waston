use crate::commands::CommandShellFilter;
use crate::pty::ShellKind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CustomCommandShell {
    #[default]
    Both,
    PowerShell,
    Cmd,
}

impl CustomCommandShell {
    pub const ALL: [CustomCommandShell; 3] = [
        CustomCommandShell::Both,
        CustomCommandShell::PowerShell,
        CustomCommandShell::Cmd,
    ];

    pub fn label_es(self) -> &'static str {
        match self {
            CustomCommandShell::Both => "PS + CMD",
            CustomCommandShell::PowerShell => "PowerShell",
            CustomCommandShell::Cmd => "CMD",
        }
    }

    pub fn matches_filter(self, filter: CommandShellFilter) -> bool {
        match filter {
            CommandShellFilter::All => true,
            CommandShellFilter::PowerShell => {
                matches!(self, CustomCommandShell::PowerShell | CustomCommandShell::Both)
            }
            CommandShellFilter::Cmd => {
                matches!(self, CustomCommandShell::Cmd | CustomCommandShell::Both)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomCommand {
    pub id: String,
    pub command: String,
    pub purpose: String,
    pub category: String,
    #[serde(default)]
    pub shell: CustomCommandShell,
}

pub const CUSTOM_CATEGORY_PRESETS: &[&str] = &[
    "General",
    "Proyectos",
    "Git",
    "Instalar",
    "Carpetas",
    "Archivos",
    "Sistema",
    "IA / Agentes",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTab {
    pub cwd: PathBuf,
    #[serde(default)]
    pub shell_kind: ShellKind,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WastonConfig {
    pub font_size: f32,
    pub notifications_enabled: bool,
    pub sidebar_visible: bool,
    #[serde(default = "default_true")]
    pub restore_sessions_on_startup: bool,
    #[serde(default)]
    pub default_shell: ShellKind,
    #[serde(default)]
    pub default_cwd: Option<PathBuf>,
    #[serde(default)]
    pub favorite_folders: [String; 4],
    #[serde(default)]
    pub custom_commands: Vec<CustomCommand>,
    #[serde(default)]
    pub saved_tabs: Vec<SavedTab>,
    pub extra_log_paths: Vec<PathBuf>,
}

impl Default for WastonConfig {
    fn default() -> Self {
        Self {
            font_size: 13.5,
            notifications_enabled: true,
            sidebar_visible: true,
            restore_sessions_on_startup: true,
            default_shell: ShellKind::PowerShell7,
            default_cwd: None,
            favorite_folders: Default::default(),
            custom_commands: Vec::new(),
            saved_tabs: Vec::new(),
            extra_log_paths: Vec::new(),
        }
    }
}

impl WastonConfig {
    pub fn favorite_folder(&self, slot: usize) -> Option<PathBuf> {
        let raw = self.favorite_folders.get(slot)?.trim();
        if raw.is_empty() {
            None
        } else {
            Some(PathBuf::from(raw))
        }
    }

    pub fn set_favorite_folder(&mut self, slot: usize, path: Option<PathBuf>) {
        if let Some(entry) = self.favorite_folders.get_mut(slot) {
            *entry = path
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
        }
    }

    pub fn add_custom_command(
        &mut self,
        command: String,
        purpose: String,
        category: String,
        shell: CustomCommandShell,
    ) -> bool {
        let cmd = command.trim().to_string();
        if cmd.is_empty() {
            return false;
        }
        let purpose = purpose.trim().to_string();
        let cat = category.trim();
        let category = if cat.is_empty() {
            "General".to_string()
        } else {
            cat.to_string()
        };
        self.custom_commands.insert(
            0,
            CustomCommand {
                id: Uuid::new_v4().to_string(),
                command: cmd,
                purpose,
                category,
                shell,
            },
        );
        true
    }

    pub fn remove_custom_command(&mut self, id: &str) {
        self.custom_commands.retain(|c| c.id != id);
    }

    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Waston")
            .join("config.toml")
    }

    pub fn db_path() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Waston")
            .join("telemetry.db")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = toml::from_str::<Self>(&raw) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_toml() {
        let mut cfg = WastonConfig {
            font_size: 15.0,
            notifications_enabled: false,
            extra_log_paths: vec![PathBuf::from("C:\\logs\\gemini")],
            ..Default::default()
        };
        cfg.set_favorite_folder(0, Some(PathBuf::from("D:\\Proyectos\\waston")));
        cfg.set_favorite_folder(2, Some(PathBuf::from("D:\\Musica")));
        assert!(cfg.add_custom_command(
            "npm run dev".to_string(),
            "Iniciar servidor local de desarrollo".to_string(),
            "Proyectos".to_string(),
            CustomCommandShell::Both,
        ));
        assert!(!cfg.add_custom_command(
            "   ".to_string(),
            "vacío".to_string(),
            "".to_string(),
            CustomCommandShell::Cmd,
        ));

        cfg.saved_tabs.push(SavedTab {
            cwd: PathBuf::from("D:\\Proyectos\\waston"),
            shell_kind: ShellKind::Cmd,
        });
        cfg.restore_sessions_on_startup = false;

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let mut parsed: WastonConfig = toml::from_str(&serialized).unwrap();
        assert!((parsed.font_size - 15.0).abs() < f32::EPSILON);
        assert!(!parsed.notifications_enabled);
        assert!(!parsed.restore_sessions_on_startup);
        assert_eq!(parsed.saved_tabs.len(), 1);
        assert_eq!(parsed.saved_tabs[0].shell_kind, ShellKind::Cmd);
        assert_eq!(parsed.extra_log_paths.len(), 1);
        assert_eq!(
            parsed.favorite_folder(0),
            Some(PathBuf::from("D:\\Proyectos\\waston"))
        );
        assert_eq!(parsed.favorite_folder(1), None);
        assert_eq!(parsed.favorite_folder(2), Some(PathBuf::from("D:\\Musica")));
        assert_eq!(parsed.custom_commands.len(), 1);
        assert_eq!(parsed.custom_commands[0].command, "npm run dev");
        assert_eq!(parsed.custom_commands[0].category, "Proyectos");

        let id = parsed.custom_commands[0].id.clone();
        parsed.remove_custom_command(&id);
        assert!(parsed.custom_commands.is_empty());
    }
}
