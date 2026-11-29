use crate::models::UsageEvent;
use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct ParseBatch {
    pub events: Vec<UsageEvent>,
    pub next_offset: u64,
}

/// Interfaz modular para recolectores de telemetría de agentes IA.
/// Implementar este trait permite añadir soporte a Claude Code, Codex, OpenCode, etc.
/// sin modificar SQLite ni la interfaz de usuario.
pub trait AgentProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn default_watch_roots(&self) -> Vec<PathBuf>;
    fn can_parse(&self, path: &Path) -> bool;
    fn parse_file(&self, path: &Path, from_offset: u64) -> Result<ParseBatch>;
}
