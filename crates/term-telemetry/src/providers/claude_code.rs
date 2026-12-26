use crate::models::{infer_vendor, UsageEvent};
use crate::provider::{AgentProvider, ParseBatch};
use crate::providers::gemini_cli::{extract_timestamp, find_str};
use anyhow::Result;
use chrono::Utc;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct ClaudeCodeProvider;

impl ClaudeCodeProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ClaudeCodeProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentProvider for ClaudeCodeProvider {
    fn id(&self) -> &'static str {
        "claude_code"
    }

    fn display_name(&self) -> &'static str {
        "Claude Code"
    }

    fn default_watch_roots(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join(".claude").join("projects"));
        }
        roots
    }

    fn can_parse(&self, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if ext != "jsonl" {
            return false;
        }
        let path_str = path.to_string_lossy().to_lowercase();
        path_str.contains(".claude") || path_str.contains("claude-code") || path_str.contains("claude_code")
    }

    fn parse_file(&self, path: &Path, from_offset: u64) -> Result<ParseBatch> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let start_offset = if from_offset <= len { from_offset } else { 0 };
        file.seek(SeekFrom::Start(start_offset))?;

        let mut reader = BufReader::new(file);
        let mut offset = start_offset;
        let mut line = String::new();
        let mut events = Vec::new();
        let source_file = path.to_string_lossy().to_string();
        let default_session = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("claude-session")
            .to_string();

        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            let line_offset = offset;
            offset += n as u64;

            let trimmed = line.trim();
            if trimmed.starts_with('{') {
                if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                    if let Some((input, cached, output)) = extract_claude_usage(&val) {
                        if input > 0 || output > 0 {
                            let model = val
                                .get("message")
                                .and_then(|m| find_str(m, &["model"]))
                                .or_else(|| find_str(&val, &["model"]))
                                .unwrap_or("claude-sonnet-4")
                                .to_string();
                            let ts = extract_timestamp(&val).unwrap_or_else(Utc::now);
                            let task_id = find_str(&val, &["sessionId", "session_id"])
                                .unwrap_or(&default_session)
                                .to_string();
                            let project_dir = find_str(&val, &["cwd", "projectDir"])
                                .map(ToString::to_string);

                            events.push(UsageEvent {
                                id: format!("claude:{source_file}:{line_offset}"),
                                source_file: source_file.clone(),
                                provider: "claude_code".to_string(),
                                agent_name: "Claude Code".to_string(),
                                vendor: infer_vendor(&model),
                                model,
                                project_dir,
                                ts_utc: ts,
                                input_tokens: input,
                                cached_tokens: cached.min(input),
                                output_tokens: output,
                                task_id,
                                turns: 1,
                                duration_ms: 14_000,
                            });
                        }
                    }
                }
            }
            line.clear();
        }

        Ok(ParseBatch {
            events,
            next_offset: offset,
        })
    }
}

fn extract_claude_usage(val: &Value) -> Option<(u64, u64, u64)> {
    let usage = val
        .get("message")
        .and_then(|m| m.get("usage"))
        .or_else(|| val.get("usage"))?;

    let raw_input = usage.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
    let cache_read = usage
        .get("cache_read_input_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cache_create = usage
        .get("cache_creation_input_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let output = usage
        .get("output_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let total_input = raw_input + cache_read + cache_create;
    if total_input == 0 && output == 0 {
        return None;
    }
    Some((total_input, cache_read, output))
}
