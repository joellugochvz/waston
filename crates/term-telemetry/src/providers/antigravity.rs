use crate::models::{infer_vendor, UsageEvent};
use crate::provider::{AgentProvider, ParseBatch};
use crate::providers::gemini_cli::{extract_timestamp, extract_token_counts, find_str};
use anyhow::Result;
use chrono::Utc;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct AntigravityProvider {
    extra_roots: Vec<PathBuf>,
}

impl AntigravityProvider {
    pub fn new() -> Self {
        Self {
            extra_roots: Vec::new(),
        }
    }

    pub fn with_extra_roots(extra_roots: Vec<PathBuf>) -> Self {
        Self { extra_roots }
    }
}

impl Default for AntigravityProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentProvider for AntigravityProvider {
    fn id(&self) -> &'static str {
        "antigravity"
    }

    fn display_name(&self) -> &'static str {
        "Antigravity"
    }

    fn default_watch_roots(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(home) = dirs::home_dir() {
            let gemini_dir = home.join(".gemini");
            roots.push(gemini_dir.join("antigravity"));
            roots.push(gemini_dir.join("jetski"));
        }
        if let Some(data_local) = dirs::data_local_dir() {
            roots.push(data_local.join("Antigravity"));
        }
        roots.extend(self.extra_roots.clone());
        roots
    }

    fn can_parse(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy().to_lowercase();
        let is_ag_path = path_str.contains("antigravity") || path_str.contains("jetski");
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();

        if !is_ag_path && !file_name.contains("antigravity") {
            return false;
        }

        matches!(ext.as_str(), "jsonl" | "json")
            && (file_name.contains("transcript")
                || file_name.contains("usage")
                || file_name.contains("telemetry")
                || file_name.contains("session"))
    }

    fn parse_file(&self, path: &Path, from_offset: u64) -> Result<ParseBatch> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if ext == "jsonl" {
            parse_jsonl(path, from_offset)
        } else {
            parse_json(path)
        }
    }
}

fn parse_jsonl(path: &Path, from_offset: u64) -> Result<ParseBatch> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let start_offset = if from_offset <= len { from_offset } else { 0 };
    file.seek(SeekFrom::Start(start_offset))?;

    let mut reader = BufReader::new(file);
    let mut offset = start_offset;
    let mut line = String::new();
    let mut events = Vec::new();
    let source_file = path.to_string_lossy().to_string();
    let default_task = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("antigravity-task")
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
                if let Some((input, cached, output)) = extract_token_counts(&val) {
                    if input > 0 || output > 0 {
                        let model = find_str(&val, &["model", "modelName", "model_id"])
                            .unwrap_or("gemini-2.5-pro")
                            .to_string();
                        let ts = extract_timestamp(&val).unwrap_or_else(Utc::now);
                        let task_id = find_str(
                            &val,
                            &["conversationId", "conversation_id", "taskId", "sessionId"],
                        )
                        .unwrap_or(&default_task)
                        .to_string();
                        let duration_ms = val
                            .get("durationMs")
                            .or_else(|| val.get("duration_ms"))
                            .and_then(Value::as_u64)
                            .unwrap_or(18_000)
                            .clamp(1_000, 900_000);

                        events.push(UsageEvent {
                            id: format!("antigravity:{source_file}:{line_offset}"),
                            source_file: source_file.clone(),
                            provider: "antigravity".to_string(),
                            agent_name: "Antigravity".to_string(),
                            vendor: infer_vendor(&model),
                            model,
                            project_dir: find_str(&val, &["workspace", "projectDir", "cwd"])
                                .map(ToString::to_string),
                            ts_utc: ts,
                            input_tokens: input,
                            cached_tokens: cached.min(input),
                            output_tokens: output,
                            task_id,
                            turns: 1,
                            duration_ms,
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

fn parse_json(path: &Path) -> Result<ParseBatch> {
    let raw = std::fs::read_to_string(path)?;
    let len = raw.len() as u64;
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Ok(ParseBatch {
            events: Vec::new(),
            next_offset: len,
        });
    };

    let source_file = path.to_string_lossy().to_string();
    let task_id = find_str(&val, &["conversationId", "sessionId", "id"])
        .unwrap_or(&source_file)
        .to_string();
    let mut events = Vec::new();

    if let Some(items) = val
        .get("events")
        .or_else(|| val.get("turns"))
        .or_else(|| val.get("messages"))
        .and_then(Value::as_array)
    {
        for (idx, item) in items.iter().enumerate() {
            if let Some((input, cached, output)) = extract_token_counts(item) {
                if input > 0 || output > 0 {
                    let model = find_str(item, &["model", "modelName"])
                        .unwrap_or("gemini-2.5-pro")
                        .to_string();
                    let ts = extract_timestamp(item).unwrap_or_else(Utc::now);
                    events.push(UsageEvent {
                        id: format!("antigravity:{task_id}:{idx}"),
                        source_file: source_file.clone(),
                        provider: "antigravity".to_string(),
                        agent_name: "Antigravity".to_string(),
                        vendor: infer_vendor(&model),
                        model,
                        project_dir: find_str(item, &["workspace", "projectDir"])
                            .map(ToString::to_string),
                        ts_utc: ts,
                        input_tokens: input,
                        cached_tokens: cached.min(input),
                        output_tokens: output,
                        task_id: task_id.clone(),
                        turns: 1,
                        duration_ms: 18_000,
                    });
                }
            }
        }
    } else if let Some((input, cached, output)) = extract_token_counts(&val) {
        if input > 0 || output > 0 {
            let model = find_str(&val, &["model", "modelName"])
                .unwrap_or("gemini-2.5-pro")
                .to_string();
            let ts = extract_timestamp(&val).unwrap_or_else(Utc::now);
            events.push(UsageEvent {
                id: format!("antigravity:{task_id}:root"),
                source_file,
                provider: "antigravity".to_string(),
                agent_name: "Antigravity".to_string(),
                vendor: infer_vendor(&model),
                model,
                project_dir: find_str(&val, &["workspace", "projectDir"])
                    .map(ToString::to_string),
                ts_utc: ts,
                input_tokens: input,
                cached_tokens: cached.min(input),
                output_tokens: output,
                task_id,
                turns: 1,
                duration_ms: 18_000,
            });
        }
    }

    Ok(ParseBatch {
        events,
        next_offset: len,
    })
}
