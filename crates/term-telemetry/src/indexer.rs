use crate::demo::generate_demo_events;
use crate::models::{DashboardStats, TimeRange};
use crate::provider::AgentProvider;
use crate::providers::default_providers;
use crate::store::TelemetryStore;
use anyhow::Result;
use chrono::Utc;
use crossbeam_channel::{unbounded, Receiver, Sender};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub enum TelemetryCommand {
    Query {
        range: TimeRange,
        selected_agent: Option<String>,
        use_demo: Option<bool>,
    },
    ForceRescan,
    UpdateWatchPaths(Vec<PathBuf>),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum TelemetryUpdate {
    Dashboard(Box<DashboardStats>),
    Indexed { new_events: usize },
}

pub struct TelemetryHandle {
    pub tx: Sender<TelemetryCommand>,
    pub rx: Receiver<TelemetryUpdate>,
}

pub fn spawn_telemetry_engine(
    db_path: PathBuf,
    extra_watch_paths: Vec<PathBuf>,
    force_demo_default: bool,
    on_update: Box<dyn Fn() + Send + Sync>,
) -> TelemetryHandle {
    let (cmd_tx, cmd_rx) = unbounded::<TelemetryCommand>();
    let (upd_tx, upd_rx) = unbounded::<TelemetryUpdate>();

    thread::Builder::new()
        .name("waston-telemetry".to_string())
        .spawn(move || {
            run_engine(
                db_path,
                extra_watch_paths,
                force_demo_default,
                cmd_rx,
                upd_tx,
                on_update,
            );
        })
        .expect("no se pudo iniciar el hilo de telemetría");

    TelemetryHandle {
        tx: cmd_tx,
        rx: upd_rx,
    }
}

fn run_engine(
    db_path: PathBuf,
    extra_watch_paths: Vec<PathBuf>,
    force_demo_default: bool,
    cmd_rx: Receiver<TelemetryCommand>,
    upd_tx: Sender<TelemetryUpdate>,
    on_update: Box<dyn Fn() + Send + Sync>,
) {
    let mut store = match TelemetryStore::open(&db_path) {
        Ok(s) => s,
        Err(err) => {
            tracing::error!("error abriendo SQLite en {:?}: {err}", db_path);
            TelemetryStore::open_in_memory().expect("SQLite in-memory fallback")
        }
    };

    let mut demo_store = TelemetryStore::open_in_memory().expect("SQLite demo store");
    let demo_events = generate_demo_events(Utc::now());
    let _ = demo_store.upsert_events(&demo_events);

    let providers = default_providers();
    let mut watch_roots: Vec<PathBuf> = providers
        .iter()
        .flat_map(|p| p.default_watch_roots())
        .collect();
    watch_roots.extend(extra_watch_paths);
    watch_roots.sort();
    watch_roots.dedup();

    let (fs_tx, fs_rx) = unbounded::<()>();
    let mut _watcher = setup_watcher(&watch_roots, fs_tx.clone());

    // Escaneo inicial en segundo plano
    let initial_indexed = scan_all_roots(&mut store, &providers, &watch_roots).unwrap_or(0);
    if initial_indexed > 0 {
        let _ = upd_tx.send(TelemetryUpdate::Indexed {
            new_events: initial_indexed,
        });
    }

    let mut current_range = TimeRange::Days30;
    let mut current_agent: Option<String> = None;
    let mut demo_override: Option<bool> = if force_demo_default { Some(true) } else { None };
    let mut last_scan = Instant::now();
    let mut dirty_fs = false;

    emit_dashboard(
        &store,
        &demo_store,
        current_range,
        current_agent.as_deref(),
        demo_override,
        &upd_tx,
        &on_update,
    );

    loop {
        while fs_rx.try_recv().is_ok() {
            dirty_fs = true;
        }

        if dirty_fs && last_scan.elapsed() >= Duration::from_secs(2) {
            dirty_fs = false;
            last_scan = Instant::now();
            if let Ok(added) = scan_all_roots(&mut store, &providers, &watch_roots) {
                if added > 0 {
                    let _ = upd_tx.send(TelemetryUpdate::Indexed { new_events: added });
                    emit_dashboard(
                        &store,
                        &demo_store,
                        current_range,
                        current_agent.as_deref(),
                        demo_override,
                        &upd_tx,
                        &on_update,
                    );
                }
            }
        }

        match cmd_rx.recv_timeout(Duration::from_millis(250)) {
            Ok(TelemetryCommand::Query {
                range,
                selected_agent,
                use_demo,
            }) => {
                current_range = range;
                current_agent = selected_agent;
                if let Some(d) = use_demo {
                    demo_override = Some(d);
                }
                emit_dashboard(
                    &store,
                    &demo_store,
                    current_range,
                    current_agent.as_deref(),
                    demo_override,
                    &upd_tx,
                    &on_update,
                );
            }
            Ok(TelemetryCommand::ForceRescan) => {
                last_scan = Instant::now();
                let added = scan_all_roots(&mut store, &providers, &watch_roots).unwrap_or(0);
                let _ = upd_tx.send(TelemetryUpdate::Indexed { new_events: added });
                emit_dashboard(
                    &store,
                    &demo_store,
                    current_range,
                    current_agent.as_deref(),
                    demo_override,
                    &upd_tx,
                    &on_update,
                );
            }
            Ok(TelemetryCommand::UpdateWatchPaths(extra_paths)) => {
                watch_roots = providers
                    .iter()
                    .flat_map(|p| p.default_watch_roots())
                    .collect();
                watch_roots.extend(extra_paths);
                watch_roots.sort();
                watch_roots.dedup();
                _watcher = setup_watcher(&watch_roots, fs_tx.clone());
                last_scan = Instant::now();
                let added = scan_all_roots(&mut store, &providers, &watch_roots).unwrap_or(0);
                let _ = upd_tx.send(TelemetryUpdate::Indexed { new_events: added });
                emit_dashboard(
                    &store,
                    &demo_store,
                    current_range,
                    current_agent.as_deref(),
                    demo_override,
                    &upd_tx,
                    &on_update,
                );
            }
            Ok(TelemetryCommand::Shutdown) => break,
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn emit_dashboard(
    real_store: &TelemetryStore,
    demo_store: &TelemetryStore,
    range: TimeRange,
    agent: Option<&str>,
    demo_override: Option<bool>,
    upd_tx: &Sender<TelemetryUpdate>,
    on_update: &dyn Fn(),
) {
    let real_count = real_store.total_events().unwrap_or(0);
    let has_real_data = real_count > 0;
    let is_demo = match demo_override {
        Some(v) => v,
        None => !has_real_data,
    };

    let active_store = if is_demo { demo_store } else { real_store };
    if let Ok(stats) = active_store.query_dashboard(range, agent, Utc::now(), is_demo, has_real_data)
    {
        let _ = upd_tx.send(TelemetryUpdate::Dashboard(Box::new(stats)));
        on_update();
    }
}

fn setup_watcher(roots: &[PathBuf], fs_tx: Sender<()>) -> Option<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if res.is_ok() {
            let _ = fs_tx.send(());
        }
    })
    .ok()?;

    for root in roots {
        if root.exists() {
            let _ = watcher.watch(root, RecursiveMode::Recursive);
        }
    }
    Some(watcher)
}

pub fn scan_all_roots(
    store: &mut TelemetryStore,
    providers: &[Box<dyn AgentProvider>],
    roots: &[PathBuf],
) -> Result<usize> {
    let mut total_added = 0usize;

    for root in roots {
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root)
            .max_depth(8)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            for provider in providers {
                if provider.can_parse(path) {
                    if let Ok(n) = index_single_file(store, provider.as_ref(), path) {
                        total_added += n;
                    }
                    break;
                }
            }
        }
    }

    Ok(total_added)
}

fn index_single_file(
    store: &mut TelemetryStore,
    provider: &dyn AgentProvider,
    path: &Path,
) -> Result<usize> {
    let meta = std::fs::metadata(path)?;
    let file_size = meta.len();
    let mtime_unix = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let key = path.to_string_lossy().to_string();
    let mut from_offset = 0u64;
    if let Some(prev) = store.get_indexed_file(&key)? {
        if prev.mtime_unix == mtime_unix && prev.file_size == file_size {
            return Ok(0);
        }
        if file_size >= prev.file_size {
            from_offset = prev.byte_offset;
        }
    }

    let batch = provider.parse_file(path, from_offset)?;
    let count = store.upsert_events(&batch.events)?;
    store.set_indexed_file(&key, provider.id(), mtime_unix, file_size, batch.next_offset)?;
    Ok(count)
}
