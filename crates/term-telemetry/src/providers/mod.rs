pub mod antigravity;
pub mod gemini_cli;

use crate::provider::AgentProvider;

pub fn default_providers() -> Vec<Box<dyn AgentProvider>> {
    vec![
        Box::new(gemini_cli::GeminiCliProvider::new()),
        Box::new(antigravity::AntigravityProvider::new()),
    ]
}
