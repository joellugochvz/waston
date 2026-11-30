use crate::pty::ShellKind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WastonConfig {
    pub font_size: f32,
    pub notifications_enabled: bool,
    pub sidebar_visible: bool,
    #[serde(default)]
    pub default_shell: ShellKind,
    #[serde(default)]
    pub default_cwd: Option<PathBuf>,
    pub extra_log_paths: Vec<PathBuf>,
}

impl Default for WastonConfig {
    fn default() -> Self {
        Self {
            font_size: 13.5,
            notifications_enabled: true,
            sidebar_visible: true,
            default_shell: ShellKind::PowerShell7,
            default_cwd: None,
            extra_log_paths: Vec::new(),
        }
    }
}

impl WastonConfig {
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
        let cfg = WastonConfig {
            font_size: 15.0,
            notifications_enabled: false,
            extra_log_paths: vec![PathBuf::from("C:\\logs\\gemini")],
            ..Default::default()
        };

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: WastonConfig = toml::from_str(&serialized).unwrap();
        assert!((parsed.font_size - 15.0).abs() < f32::EPSILON);
        assert!(!parsed.notifications_enabled);
        assert_eq!(parsed.extra_log_paths.len(), 1);
    }
}
