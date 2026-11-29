use crate::models::{infer_vendor, UsageEvent};
use crate::provider::{AgentProvider, ParseBatch};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct GeminiCliProvider {
    extra_roots: Vec<PathBuf>,
}

impl GeminiCliProvider {
    pub fn new() -> Self {
        Self {
            extra_roots: Vec::new(),
        }
    }

    pub fn with_extra_roots(extra_roots: Vec<PathBuf>) -> Self {
        Self { extra_roots }
    }
}

impl Default for GeminiCliProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentProvider for GeminiCliProvider {
    fn id(&self) -> &'static str {
        "gemini-cli"
    }

    fn display_name(&self) -> &'static str {
        "Gemini CLI"
    }

    fn default_watch_roots(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(home) = dirs::home_dir() {
            let gemini_dir = home.join(".gemini");
            roots.push(gemini_dir.join("tmp"));
            roots.push(gemini_dir.join("telemetry"));
            roots.push(gemini_dir.join("logs"));
        }
        roots.extend(self.extra_roots.clone());
        roots
    }

    fn can_parse(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy().to_lowercase();
        if path_str.contains("antigravity") || path_str.contains("jetski") {
            return false;
        }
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

        match ext.as_str() {
            "json" => {
                file_name.starts_with("session-")
                    || path_str.contains("chats")
                    || file_name.contains("telemetry")
            }
            "jsonl" | "log" => file_name.contains("telemetry") || file_name.contains("gemini"),
            _ => false,
        }
    }

    fn parse_file(&self, path: &Path, from_offset: u64) -> Result<ParseBatch> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if ext == "json" {
            parse_gemini_session_json(path)
        } else {
            parse_gemini_jsonl(path, from_offset)
        }
    }
}

fn parse_gemini_session_json(path: &Path) -> Result<ParseBatch> {
    let raw = std::fs::read_to_string(path)?;
    let file_len = raw.len() as u64;
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Ok(ParseBatch {
            events: Vec::new(),
            next_offset: file_len,
        });
    };

    let source_file = path.to_string_lossy().to_string();
    let session_id = val
        .get("sessionId")
        .or_else(|| val.get("id"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("gemini-session")
                .to_string()
        });

    let project_dir = val
        .get("projectDir")
        .or_else(|| val.get("projectHash"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let mut events = Vec::new();
    let mut last_user_ts: Option<DateTime<Utc>> = None;

    if let Some(messages) = val.get("messages").and_then(Value::as_array) {
        for (idx, msg) in messages.iter().enumerate() {
            let msg_type = msg.get("type").and_then(Value::as_str).unwrap_or("");
            let ts = extract_timestamp(msg).unwrap_or_else(Utc::now);

            if msg_type == "user" {
                last_user_ts = Some(ts);
                continue;
            }

            let Some((input, cached, output)) = extract_token_counts(msg) else {
                continue;
            };
            if input == 0 && output == 0 && cached == 0 {
                continue;
            }

            let model = msg
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("gemini-2.5-pro")
                .to_string();

            let msg_id = msg
                .get("id")
                .and_then(Value::as_str)
                .map(|s| format!("gemini-cli:{session_id}:{s}"))
                .unwrap_or_else(|| format!("gemini-cli:{session_id}:msg-{idx}"));

            let duration_ms = last_user_ts
                .and_then(|u| {
                    let diff = (ts - u).num_milliseconds();
                    if diff > 0 {
                        Some((diff as u64).clamp(1_000, 900_000))
                    } else {
                        None
                    }
                })
                .unwrap_or(15_000);
            last_user_ts = None;

            events.push(UsageEvent {
                id: msg_id,
                source_file: source_file.clone(),
                provider: "gemini-cli".to_string(),
                agent_name: "Gemini CLI".to_string(),
                vendor: infer_vendor(&model),
                model,
                project_dir: project_dir.clone(),
                ts_utc: ts,
                input_tokens: input,
                cached_tokens: cached.min(input),
                output_tokens: output,
                task_id: session_id.clone(),
                turns: 1,
                duration_ms,
            });
        }
    } else if let Some((input, cached, output)) = extract_token_counts(&val) {
        if input > 0 || output > 0 {
            let model = val
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("gemini-2.5-pro")
                .to_string();
            let ts = extract_timestamp(&val).unwrap_or_else(Utc::now);
            events.push(UsageEvent {
                id: format!("gemini-cli:{session_id}:root"),
                source_file,
                provider: "gemini-cli".to_string(),
                agent_name: "Gemini CLI".to_string(),
                vendor: infer_vendor(&model),
                model,
                project_dir,
                ts_utc: ts,
                input_tokens: input,
                cached_tokens: cached.min(input),
                output_tokens: output,
                task_id: session_id,
                turns: 1,
                duration_ms: 15_000,
            });
        }
    }

    Ok(ParseBatch {
        events,
        next_offset: file_len,
    })
}

fn parse_gemini_jsonl(path: &Path, from_offset: u64) -> Result<ParseBatch> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let start_offset = if from_offset <= len { from_offset } else { 0 };
    file.seek(SeekFrom::Start(start_offset))?;

    let mut reader = BufReader::new(file);
    let mut offset = start_offset;
    let mut line = String::new();
    let mut events = Vec::new();
    let source_file = path.to_string_lossy().to_string();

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
                        let model = find_str(&val, &["model", "modelName", "model_name"])
                            .unwrap_or("gemini-2.5-pro")
                            .to_string();
                        let ts = extract_timestamp(&val).unwrap_or_else(Utc::now);
                        let task_id = find_str(&val, &["sessionId", "session_id", "taskId"])
                            .unwrap_or(&source_file)
                            .to_string();
                        let duration_ms = val
                            .get("durationMs")
                            .or_else(|| val.get("duration_ms"))
                            .and_then(Value::as_u64)
                            .unwrap_or(12_000)
                            .clamp(1_000, 900_000);

                        events.push(UsageEvent {
                            id: format!("gemini-cli:{source_file}:{line_offset}"),
                            source_file: source_file.clone(),
                            provider: "gemini-cli".to_string(),
                            agent_name: "Gemini CLI".to_string(),
                            vendor: infer_vendor(&model),
                            model,
                            project_dir: find_str(&val, &["projectDir", "cwd"])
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

pub(crate) fn extract_token_counts(val: &Value) -> Option<(u64, u64, u64)> {
    let container = val
        .get("tokens")
        .or_else(|| val.get("usageMetadata"))
        .or_else(|| val.get("usage_metadata"))
        .or_else(|| val.get("tokenUsage"))
        .or_else(|| val.get("usage"))
        .or_else(|| val.get("attributes"))
        .unwrap_or(val);

    let input = get_u64(
        container,
        &[
            "input",
            "inputTokens",
            "input_tokens",
            "promptTokenCount",
            "prompt_tokens",
            "input_token_count",
        ],
    );
    let cached = get_u64(
        container,
        &[
            "cached",
            "cachedTokens",
            "cached_tokens",
            "cachedContentTokenCount",
            "cache_read_input_tokens",
        ],
    )
    .unwrap_or(0);
    let output_base = get_u64(
        container,
        &[
            "output",
            "outputTokens",
            "output_tokens",
            "candidatesTokenCount",
            "completion_tokens",
            "output_token_count",
        ],
    );
    let thoughts = get_u64(container, &["thoughts", "thoughtsTokenCount", "thought_tokens"]).unwrap_or(0);

    if input.is_none() && output_base.is_none() {
        return None;
    }

    let in_tok = input.unwrap_or(0);
    let out_tok = output_base.unwrap_or(0).saturating_add(thoughts);
    Some((in_tok, cached, out_tok))
}

pub(crate) fn extract_timestamp(val: &Value) -> Option<DateTime<Utc>> {
    for key in ["timestamp", "createdAt", "created_at", "ts", "time"] {
        if let Some(v) = val.get(key) {
            if let Some(s) = v.as_str() {
                if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
                    return Some(dt.with_timezone(&Utc));
                }
            } else if let Some(ms) = v.as_i64() {
                if ms > 10_000_000_000 {
                    if let Some(dt) = DateTime::from_timestamp_millis(ms) {
                        return Some(dt);
                    }
                } else if let Some(dt) = DateTime::from_timestamp(ms, 0) {
                    return Some(dt);
                }
            }
        }
    }
    None
}

pub(crate) fn find_str<'a>(val: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(s) = val.get(*key).and_then(Value::as_str) {
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    if let Some(attrs) = val.get("attributes") {
        for key in keys {
            if let Some(s) = attrs.get(*key).and_then(Value::as_str) {
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    None
}

fn get_u64(val: &Value, keys: &[&str]) -> Option<u64> {
    for key in keys {
        if let Some(n) = val.get(*key).and_then(Value::as_u64) {
            return Some(n);
        }
    }
    None
}
