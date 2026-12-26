use crate::models::{infer_vendor, UsageEvent};
use crate::provider::{AgentProvider, ParseBatch};
use crate::providers::gemini_cli::{extract_timestamp, extract_token_counts, find_str};
use anyhow::Result;
use chrono::Utc;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct CodexCliProvider;

impl CodexCliProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CodexCliProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentProvider for CodexCliProvider {
    fn id(&self) -> &'static str {
        "codex_cli"
    }

    fn display_name(&self) -> &'static str {
        "Codex CLI"
    }

    fn default_watch_roots(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join(".codex").join("sessions"));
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
        path_str.contains(".codex") || path_str.contains("codex")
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
            .unwrap_or("codex-session")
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
                    let counts = val
                        .get("payload")
                        .and_then(|p| p.get("info"))
                        .and_then(|i| i.get("last_token_usage"))
                        .and_then(extract_token_counts)
                        .or_else(|| val.get("payload").and_then(extract_token_counts))
                        .or_else(|| extract_token_counts(&val));

                    if let Some((input, cached, output)) = counts {
                        if input > 0 || output > 0 {
                            let model = val
                                .get("payload")
                                .and_then(|p| find_str(p, &["model", "model_name"]))
                                .or_else(|| find_str(&val, &["model", "model_name"]))
                                .unwrap_or("gpt-5-codex")
                                .to_string();
                            let ts = extract_timestamp(&val).unwrap_or_else(Utc::now);
                            let task_id = find_str(&val, &["session_id", "id"])
                                .unwrap_or(&default_session)
                                .to_string();

                            events.push(UsageEvent {
                                id: format!("codex:{source_file}:{line_offset}"),
                                source_file: source_file.clone(),
                                provider: "codex_cli".to_string(),
                                agent_name: "Codex CLI".to_string(),
                                vendor: infer_vendor(&model),
                                model,
                                project_dir: find_str(&val, &["cwd"]).map(ToString::to_string),
                                ts_utc: ts,
                                input_tokens: input,
                                cached_tokens: cached.min(input),
                                output_tokens: output,
                                task_id,
                                turns: 1,
                                duration_ms: 15_000,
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
