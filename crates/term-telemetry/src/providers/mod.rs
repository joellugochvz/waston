pub mod antigravity;
pub mod claude_code;
pub mod codex_cli;
pub mod gemini_cli;

use crate::provider::AgentProvider;

pub fn default_providers() -> Vec<Box<dyn AgentProvider>> {
    vec![
        Box::new(gemini_cli::GeminiCliProvider::new()),
        Box::new(antigravity::AntigravityProvider::new()),
        Box::new(claude_code::ClaudeCodeProvider::new()),
        Box::new(codex_cli::CodexCliProvider::new()),
    ]
}
