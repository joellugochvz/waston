pub mod demo;
pub mod indexer;
pub mod models;
pub mod provider;
pub mod providers;
pub mod store;

pub use indexer::{spawn_telemetry_engine, TelemetryCommand, TelemetryHandle, TelemetryUpdate};
pub use models::{
    format_count, format_date_short_es, format_delta, format_duration_ms, format_tokens,
    infer_vendor, weekday_letter_es, weekday_short_es, AgentRow, DailyTokens, DashboardStats,
    KpiCard, ModelRow, TimeRange, UsageEvent, VendorShare,
};
pub use provider::AgentProvider;
pub use store::TelemetryStore;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::generate_demo_events;
    use crate::indexer::scan_all_roots;
    use crate::providers::default_providers;
    use chrono::Utc;
    use tempfile::tempdir;

    #[test]
    fn parses_gemini_cli_session_json_and_aggregates() {
        let dir = tempdir().unwrap();
        let chats_dir = dir.path().join("tmp").join("proj").join("chats");
        std::fs::create_dir_all(&chats_dir).unwrap();
        let session_file = chats_dir.join("session-2026-11-28.json");

        let now = Utc::now();
        let user_ts = (now - chrono::Duration::seconds(30)).to_rfc3339();
        let model_ts = now.to_rfc3339();

        let payload = serde_json::json!({
            "sessionId": "sess-123",
            "projectDir": "C:\\dev\\waston",
            "messages": [
                { "id": "m1", "type": "user", "timestamp": user_ts, "content": "hola" },
                {
                    "id": "m2",
                    "type": "gemini",
                    "timestamp": model_ts,
                    "model": "gemini-2.5-pro",
                    "tokens": { "input": 100000, "cached": 85000, "output": 4500, "thoughts": 500 }
                }
            ]
        });
        std::fs::write(&session_file, serde_json::to_string_pretty(&payload).unwrap()).unwrap();

        let mut store = TelemetryStore::open_in_memory().unwrap();
        let providers = default_providers();
        let added = scan_all_roots(&mut store, &providers, &[dir.path().to_path_buf()]).unwrap();
        assert_eq!(added, 1);

        // Re-scanning unchanged file is a no-op
        let added_again =
            scan_all_roots(&mut store, &providers, &[dir.path().to_path_buf()]).unwrap();
        assert_eq!(added_again, 0);

        let stats = store
            .query_dashboard(TimeRange::Days30, None, Utc::now(), false, true)
            .unwrap();
        assert_eq!(stats.input_kpi.total, 100_000);
        assert_eq!(stats.output_kpi.total, 5_000);
        assert!((stats.cache_pct - 85.0).abs() < 0.1);
        assert_eq!(stats.tasks_kpi.total, 1);
        assert_eq!(stats.agents.len(), 1);
        assert_eq!(stats.agents[0].agent_name, "Gemini CLI");
    }

    #[test]
    fn parses_antigravity_jsonl_incrementally() {
        let dir = tempdir().unwrap();
        let ag_dir = dir.path().join("antigravity");
        std::fs::create_dir_all(&ag_dir).unwrap();
        let log_file = ag_dir.join("transcript_usage.jsonl");

        let ts = Utc::now().to_rfc3339();
        let line1 = format!(
            r#"{{"conversationId":"conv-1","timestamp":"{ts}","model":"gemini-2.5-flash","usageMetadata":{{"promptTokenCount":50000,"cachedContentTokenCount":40000,"candidatesTokenCount":1200}}}}"#
        );
        std::fs::write(&log_file, format!("{line1}\n")).unwrap();

        let mut store = TelemetryStore::open_in_memory().unwrap();
        let providers = default_providers();
        assert_eq!(
            scan_all_roots(&mut store, &providers, &[dir.path().to_path_buf()]).unwrap(),
            1
        );

        let line2 = format!(
            r#"{{"conversationId":"conv-1","timestamp":"{ts}","model":"gemini-2.5-flash","usageMetadata":{{"promptTokenCount":25000,"cachedContentTokenCount":20000,"candidatesTokenCount":800}}}}"#
        );
        std::fs::write(&log_file, format!("{line1}\n{line2}\n")).unwrap();
        assert_eq!(
            scan_all_roots(&mut store, &providers, &[dir.path().to_path_buf()]).unwrap(),
            1
        );

        let stats = store
            .query_dashboard(TimeRange::Days7, Some("Antigravity"), Utc::now(), false, true)
            .unwrap();
        assert_eq!(stats.input_kpi.total, 75_000);
        assert_eq!(stats.output_kpi.total, 2_000);
        assert_eq!(stats.total_turns, 2);
        assert_eq!(stats.tasks_kpi.total, 1);
    }

    #[test]
    fn demo_dataset_populates_all_dashboard_sections() {
        let now = Utc::now();
        let events = generate_demo_events(now);
        assert!(!events.is_empty());

        let mut store = TelemetryStore::open_in_memory().unwrap();
        store.upsert_events(&events).unwrap();

        let stats = store
            .query_dashboard(TimeRange::Days30, None, now, true, false)
            .unwrap();
        assert!(stats.input_kpi.total > 0);
        assert!(stats.output_kpi.total > 0);
        assert!(stats.tasks_kpi.total > 0);
        assert_eq!(stats.daily.len(), 30);
        assert!(stats.agents.len() >= 2);
        assert!(!stats.models.is_empty());
        assert!(!stats.vendor_shares.is_empty());
        assert!(stats.heatmap_max > 0);

        // Agent filter isolates only Gemini CLI while keeping full agent list visible
        let filtered = store
            .query_dashboard(TimeRange::Days30, Some("Gemini CLI"), now, true, false)
            .unwrap();
        assert!(filtered.input_kpi.total < stats.input_kpi.total);
        assert_eq!(filtered.agents.len(), stats.agents.len());
    }

    #[test]
    fn formats_tokens_and_durations_cleanly() {
        assert_eq!(format_tokens(0), "—");
        assert_eq!(format_tokens(11_600_000_000), "11.6B");
        assert_eq!(format_tokens(61_300_000), "61.3M");
        assert_eq!(format_tokens(22_900), "22.9K");
        assert_eq!(format_duration_ms(347 * 3600 * 1000), "347 h");
        assert_eq!(format_duration_ms(92 * 360 * 1000), "9.2 h");
        assert_eq!(format_duration_ms(23 * 60 * 1000), "23 min");
        assert_eq!(format_delta(Some(1542.0)), Some("+999%".to_string()));
    }

    #[test]
    fn parses_claude_code_and_codex_cli_logs() {
        let dir = tempdir().unwrap();
        let claude_dir = dir.path().join(".claude").join("projects").join("demo");
        let codex_dir = dir.path().join(".codex").join("sessions");
        std::fs::create_dir_all(&claude_dir).unwrap();
        std::fs::create_dir_all(&codex_dir).unwrap();

        let ts = Utc::now().to_rfc3339();
        let claude_file = claude_dir.join("sess-1.jsonl");
        std::fs::write(
            &claude_file,
            format!(
                r#"{{"sessionId":"cl-1","timestamp":"{ts}","message":{{"model":"claude-sonnet-4","usage":{{"input_tokens":12000,"cache_read_input_tokens":8000,"output_tokens":950}}}}}}"#
            ),
        )
        .unwrap();

        let codex_file = codex_dir.join("rollout-1.jsonl");
        std::fs::write(
            &codex_file,
            format!(
                r#"{{"session_id":"cx-1","timestamp":"{ts}","payload":{{"model":"gpt-5-codex","info":{{"last_token_usage":{{"input_tokens":15000,"cached_input_tokens":5000,"output_tokens":700}}}}}}}}"#
            ),
        )
        .unwrap();

        let mut store = TelemetryStore::open_in_memory().unwrap();
        let providers = default_providers();
        let indexed = scan_all_roots(&mut store, &providers, &[dir.path().to_path_buf()]).unwrap();
        assert_eq!(indexed, 2);

        let claude_stats = store
            .query_dashboard(TimeRange::Days7, Some("Claude Code"), Utc::now(), false, true)
            .unwrap();
        assert_eq!(claude_stats.input_kpi.total, 20_000);
        assert_eq!(claude_stats.output_kpi.total, 950);

        let codex_stats = store
            .query_dashboard(TimeRange::Days7, Some("Codex CLI"), Utc::now(), false, true)
            .unwrap();
        assert_eq!(codex_stats.input_kpi.total, 15_000);
        assert_eq!(codex_stats.output_kpi.total, 700);
    }
}
