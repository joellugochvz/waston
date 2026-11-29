use chrono::Utc;
use std::time::{Duration, Instant};
use tempfile::tempdir;
use term_telemetry::{spawn_telemetry_engine, TelemetryCommand, TelemetryUpdate, TimeRange};

#[test]
fn e2e_telemetry_engine_indexes_dropped_logs_and_serves_dashboard() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("telemetry.db");
    let watch_root = dir.path().join("gemini_logs");
    let chats_dir = watch_root.join("tmp").join("repo1").join("chats");
    std::fs::create_dir_all(&chats_dir).unwrap();

    let handle = spawn_telemetry_engine(
        db_path,
        vec![watch_root.clone()],
        false,
        Box::new(|| {}),
    );

    // Esperar el primer snapshot (debe iniciar en modo demo porque no hay logs reales aún)
    let first = handle
        .rx
        .recv_timeout(Duration::from_secs(5))
        .expect("debe emitir dashboard inicial");
    match first {
        TelemetryUpdate::Dashboard(stats) => {
            assert!(stats.is_demo);
            assert!(!stats.has_real_data);
        }
        other => panic!("se esperaba Dashboard inicial, llegó {:?}", other),
    }

    // Escribir un log real de Gemini CLI mientras el motor está vivo
    let now = Utc::now().to_rfc3339();
    let session_json = serde_json::json!({
        "sessionId": "e2e-sess-1",
        "messages": [
            {
                "id": "turn-1",
                "type": "gemini",
                "timestamp": now,
                "model": "gemini-2.5-pro",
                "tokens": { "input": 250000, "cached": 200000, "output": 8500 }
            }
        ]
    });
    std::fs::write(
        chats_dir.join("session-e2e.json"),
        serde_json::to_string(&session_json).unwrap(),
    )
    .unwrap();

    let _ = handle.tx.send(TelemetryCommand::ForceRescan);
    let _ = handle.tx.send(TelemetryCommand::Query {
        range: TimeRange::Days30,
        selected_agent: None,
        use_demo: Some(false),
    });

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut verified_real = false;
    while Instant::now() < deadline {
        if let Ok(TelemetryUpdate::Dashboard(stats)) =
            handle.rx.recv_timeout(Duration::from_millis(250))
        {
            if !stats.is_demo && stats.has_real_data && stats.input_kpi.total == 250_000 {
                assert_eq!(stats.output_kpi.total, 8_500);
                assert!((stats.cache_pct - 80.0).abs() < 0.2);
                assert_eq!(stats.agents[0].agent_name, "Gemini CLI");
                verified_real = true;
                break;
            }
        }
    }

    let _ = handle.tx.send(TelemetryCommand::Shutdown);
    assert!(verified_real, "no se recibieron métricas reales indexadas");
}
