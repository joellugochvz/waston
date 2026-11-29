use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use term_core::{AgentKind, SessionManager};

#[test]
fn e2e_live_pty_executes_command_resizes_and_archives() {
    let wake_hits = Arc::new(AtomicUsize::new(0));
    let wake_clone = Arc::clone(&wake_hits);
    let wake_ui: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        wake_clone.fetch_add(1, Ordering::Relaxed);
    });

    let mut manager = SessionManager::new(wake_ui, false);
    let sid = manager
        .spawn_new_tab(None, None, None, AgentKind::Shell)
        .expect("debería abrir sesión PTY real");

    assert_eq!(manager.tabs().len(), 1);
    assert_eq!(manager.active_session_id(), Some(sid));

    // Esperar a que el shell (PowerShell/ConPTY en Windows o bash en Linux) pinte su prompt inicial
    let boot_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < boot_deadline {
        if let Some(snap) = manager.active_session().and_then(|s| s.snapshot()) {
            if !snap.recent_lines.is_empty() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(350));

    if let Some(sess) = manager.active_session_mut() {
        sess.resize(100, 30);
        sess.write_input(b"echo WASTON_LIVE_PTY_OK\r");
    }

    let deadline = Instant::now() + Duration::from_secs(12);
    let mut resent = false;
    let mut found = false;
    let mut last_lines = Vec::new();
    while Instant::now() < deadline {
        if let Some(snap) = manager.active_session().and_then(|s| s.snapshot()) {
            assert_eq!(snap.cols, 100);
            assert_eq!(snap.rows, 30);
            last_lines = snap.recent_lines.clone();
            if snap
                .recent_lines
                .iter()
                .any(|line| line.contains("WASTON_LIVE_PTY_OK"))
            {
                found = true;
                break;
            }
        }
        if !resent && deadline.saturating_duration_since(Instant::now()) < Duration::from_secs(7) {
            resent = true;
            if let Some(sess) = manager.active_session_mut() {
                sess.write_input(b"echo WASTON_LIVE_PTY_OK\r");
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    assert!(
        found,
        "el PTY real no devolvió la salida esperada; líneas visibles: {:?}",
        last_lines
    );
    assert!(wake_hits.load(Ordering::Relaxed) > 0);

    // Verificar extracción de texto, vista previa al archivar y reapertura limpia
    manager.poll_statuses(true);
    manager.archive_session(sid);
    assert_eq!(manager.tabs().len(), 0);
    assert_eq!(manager.archived_count(), 1);
    let archived = manager.archived_summaries();
    assert!(!archived[0].archived_preview.is_empty());

    let reopened_id = manager
        .reopen_archived_session(sid)
        .expect("debe poder reabrir sesión archivada");
    assert_eq!(manager.tabs().len(), 1);
    assert_eq!(manager.archived_count(), 0);

    manager.archive_session(reopened_id);
    assert_eq!(manager.archived_count(), 1);
    manager.clear_archived();
    assert_eq!(manager.archived_count(), 0);
}
