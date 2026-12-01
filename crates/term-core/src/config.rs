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
    #[serde(default)]
    pub favorite_folders: [String; 4],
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
            favorite_folders: Default::default(),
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

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: WastonConfig = toml::from_str(&serialized).unwrap();
        assert!((parsed.font_size - 15.0).abs() < f32::EPSILON);
        assert!(!parsed.notifications_enabled);
        assert_eq!(parsed.extra_log_paths.len(), 1);
        assert_eq!(
            parsed.favorite_folder(0),
            Some(PathBuf::from("D:\\Proyectos\\waston"))
        );
        assert_eq!(parsed.favorite_folder(1), None);
        assert_eq!(parsed.favorite_folder(2), Some(PathBuf::from("D:\\Musica")));
    }
}
