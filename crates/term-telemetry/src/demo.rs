use crate::models::{infer_vendor, UsageEvent};
use chrono::{DateTime, Duration, Utc};

/// Genera un conjunto determinista y realista de eventos de ejemplo para
/// Gemini CLI y Antigravity (45 días) cuando el usuario aún no tiene logs
/// o activa el modo Demo en el overlay Uso de agentes.
pub fn generate_demo_events(now: DateTime<Utc>) -> Vec<UsageEvent> {
    let mut events = Vec::new();
    let mut seed: u64 = 0x5741_5354_4F4E; // "WASTON"

    let mut next_u64 = || -> u64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        seed >> 16
    };

    let models_gemini = [
        ("gemini-2.5-pro", 55u64),
        ("gemini-2.5-flash", 28u64),
        ("gemini-2.5-pro-preview", 12u64),
        ("gemini-2.0-flash-thinking", 5u64),
    ];

    let models_ag = [
        ("gemini-2.5-pro", 60u64),
        ("claude-sonnet-4", 25u64),
        ("gemini-2.5-flash", 15u64),
    ];

    let projects = [
        "C:\\dev\\waston",
        "C:\\dev\\api-gateway",
        "C:\\dev\\frontend-next",
        "C:\\dev\\rust-cli-tools",
    ];

    // 60 días de historial (30 previos con menor actividad para mostrar variación positiva realista)
    for day_offset in (0..60).rev() {
        let base_day = now - Duration::days(day_offset);
        let is_recent = day_offset < 30;
        // Dejar 1 día de descanso en los últimos 30 días para realismo (29 de 30 días)
        if day_offset == 17 {
            continue;
        }

        let sessions_today = if is_recent {
            4 + (next_u64() % 11) as usize
        } else {
            1 + (next_u64() % 4) as usize
        };

        for s in 0..sessions_today {
            let is_gemini_cli = (next_u64() % 100) < 72;
            let (provider, agent_name, model) = if is_gemini_cli {
                let roll = next_u64() % 100;
                let mut acc = 0;
                let mut chosen = models_gemini[0].0;
                for &(m, w) in &models_gemini {
                    acc += w;
                    if roll < acc {
                        chosen = m;
                        break;
                    }
                }
                ("gemini-cli", "Gemini CLI", chosen)
            } else {
                let roll = next_u64() % 100;
                let mut acc = 0;
                let mut chosen = models_ag[0].0;
                for &(m, w) in &models_ag {
                    acc += w;
                    if roll < acc {
                        chosen = m;
                        break;
                    }
                }
                ("antigravity", "Antigravity", chosen)
            };

            // Distribución horaria realista con pico por la tarde/noche (10..23h)
            let hour = match next_u64() % 100 {
                0..=8 => (next_u64() % 6) as i64,
                9..=35 => 9 + (next_u64() % 6) as i64,
                _ => 15 + (next_u64() % 9) as i64,
            };
            let minute = (next_u64() % 60) as i64;
            let session_ts = base_day
                .date_naive()
                .and_hms_opt(hour as u32, minute as u32, 0)
                .map(|ndt| DateTime::<Utc>::from_naive_utc_and_offset(ndt, Utc))
                .unwrap_or(base_day)
                .min(now);

            let turns = 2 + (next_u64() % 7) as u32;
            let project = projects[(next_u64() as usize) % projects.len()];
            let task_id = format!("demo-{day_offset}-{s}-{provider}");

            for t in 0..turns {
                let ts = (session_ts + Duration::seconds((t as i64) * 95)).min(now);
                let scale = if is_gemini_cli { 3 } else { 2 };
                let input_tokens = (180_000 + (next_u64() % 2_400_000)) * scale;
                let cache_ratio = 82 + (next_u64() % 16); // 82%..97% caché
                let cached_tokens = (input_tokens * cache_ratio) / 100;
                let output_tokens = 3_500 + (next_u64() % 42_000);
                let duration_ms = 25_000 + (next_u64() % 140_000);

                events.push(UsageEvent {
                    id: format!("demo:{task_id}:{t}"),
                    source_file: "demo://synthetic".to_string(),
                    provider: provider.to_string(),
                    agent_name: agent_name.to_string(),
                    vendor: infer_vendor(model),
                    model: model.to_string(),
                    project_dir: Some(project.to_string()),
                    ts_utc: ts,
                    input_tokens,
                    cached_tokens,
                    output_tokens,
                    task_id: task_id.clone(),
                    turns: 1,
                    duration_ms,
                });
            }
        }
    }

    events
}
