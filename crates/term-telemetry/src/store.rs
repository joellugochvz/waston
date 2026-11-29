use crate::models::{
    AgentRow, DailyTokens, DashboardStats, KpiCard, ModelRow, TimeRange, UsageEvent, VendorShare,
};
use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Timelike, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub struct TelemetryStore {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct IndexedFileState {
    pub mtime_unix: i64,
    pub file_size: u64,
    pub byte_offset: u64,
}

impl TelemetryStore {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS indexed_files (
                path TEXT PRIMARY KEY,
                provider TEXT NOT NULL,
                mtime_unix INTEGER NOT NULL,
                file_size INTEGER NOT NULL,
                byte_offset INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS usage_events (
                id TEXT PRIMARY KEY,
                source_file TEXT NOT NULL,
                provider TEXT NOT NULL,
                agent_name TEXT NOT NULL,
                model TEXT NOT NULL,
                vendor TEXT NOT NULL,
                project_dir TEXT,
                ts_utc INTEGER NOT NULL,
                input_tokens INTEGER NOT NULL,
                cached_tokens INTEGER NOT NULL,
                output_tokens INTEGER NOT NULL,
                task_id TEXT NOT NULL,
                turns INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_usage_ts ON usage_events(ts_utc);
            CREATE INDEX IF NOT EXISTS idx_usage_agent_ts ON usage_events(agent_name, ts_utc);
            ",
        )?;
        Ok(())
    }

    pub fn get_indexed_file(&self, path: &str) -> Result<Option<IndexedFileState>> {
        let row = self
            .conn
            .query_row(
                "SELECT mtime_unix, file_size, byte_offset FROM indexed_files WHERE path = ?1",
                params![path],
                |r| {
                    Ok(IndexedFileState {
                        mtime_unix: r.get(0)?,
                        file_size: r.get::<_, i64>(1)? as u64,
                        byte_offset: r.get::<_, i64>(2)? as u64,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn set_indexed_file(
        &self,
        path: &str,
        provider: &str,
        mtime_unix: i64,
        file_size: u64,
        byte_offset: u64,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO indexed_files (path, provider, mtime_unix, file_size, byte_offset)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(path) DO UPDATE SET
                provider = excluded.provider,
                mtime_unix = excluded.mtime_unix,
                file_size = excluded.file_size,
                byte_offset = excluded.byte_offset",
            params![path, provider, mtime_unix, file_size as i64, byte_offset as i64],
        )?;
        Ok(())
    }

    pub fn upsert_events(&mut self, events: &[UsageEvent]) -> Result<usize> {
        if events.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO usage_events (
                    id, source_file, provider, agent_name, model, vendor, project_dir,
                    ts_utc, input_tokens, cached_tokens, output_tokens, task_id, turns, duration_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                    input_tokens = excluded.input_tokens,
                    cached_tokens = excluded.cached_tokens,
                    output_tokens = excluded.output_tokens,
                    turns = excluded.turns,
                    duration_ms = excluded.duration_ms,
                    model = excluded.model,
                    vendor = excluded.vendor",
            )?;

            for ev in events {
                stmt.execute(params![
                    ev.id,
                    ev.source_file,
                    ev.provider,
                    ev.agent_name,
                    ev.model,
                    ev.vendor,
                    ev.project_dir,
                    ev.ts_utc.timestamp(),
                    ev.input_tokens as i64,
                    ev.cached_tokens as i64,
                    ev.output_tokens as i64,
                    ev.task_id,
                    ev.turns as i64,
                    ev.duration_ms as i64,
                ])?;
            }
        }
        tx.commit()?;
        Ok(events.len())
    }

    pub fn total_events(&self) -> Result<u64> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM usage_events", [], |r| r.get(0))?;
        Ok(count.max(0) as u64)
    }

    pub fn query_dashboard(
        &self,
        range: TimeRange,
        selected_agent: Option<&str>,
        now: DateTime<Utc>,
        is_demo: bool,
        has_real_data: bool,
    ) -> Result<DashboardStats> {
        let end_date = now.with_timezone(&Local).date_naive();
        let (window_start_ts, prev_start_ts, start_date_hint) = match range.days() {
            Some(days) => {
                let start = now - Duration::days(days);
                let prev = now - Duration::days(days * 2);
                let start_d = end_date - Duration::days(days - 1);
                (Some(start.timestamp()), Some(prev.timestamp()), Some(start_d))
            }
            None => (None, None, None),
        };

        let fetch_from = prev_start_ts.unwrap_or(i64::MIN);
        let mut stmt = self.conn.prepare(
            "SELECT provider, agent_name, model, vendor, ts_utc, input_tokens, cached_tokens,
                    output_tokens, task_id, turns, duration_ms
             FROM usage_events
             WHERE ts_utc >= ?1 AND ts_utc <= ?2
             ORDER BY ts_utc ASC",
        )?;

        struct RowData {
            provider: String,
            agent_name: String,
            model: String,
            vendor: String,
            ts_utc: DateTime<Utc>,
            input_tokens: u64,
            cached_tokens: u64,
            output_tokens: u64,
            task_id: String,
            turns: u64,
            duration_ms: u64,
        }

        let rows: Vec<RowData> = stmt
            .query_map(params![fetch_from, now.timestamp()], |r| {
                let ts_secs: i64 = r.get(4)?;
                let ts = DateTime::from_timestamp(ts_secs, 0).unwrap_or(now);
                Ok(RowData {
                    provider: r.get(0)?,
                    agent_name: r.get(1)?,
                    model: r.get(2)?,
                    vendor: r.get(3)?,
                    ts_utc: ts,
                    input_tokens: r.get::<_, i64>(5)?.max(0) as u64,
                    cached_tokens: r.get::<_, i64>(6)?.max(0) as u64,
                    output_tokens: r.get::<_, i64>(7)?.max(0) as u64,
                    task_id: r.get(8)?,
                    turns: r.get::<_, i64>(9)?.max(0) as u64,
                    duration_ms: r.get::<_, i64>(10)?.max(0) as u64,
                })
            })?
            .filter_map(std::result::Result::ok)
            .collect();

        // Agent list is always computed over the active time window WITHOUT agent filter
        // so the user can click any agent to filter or switch.
        let mut agent_map: HashMap<String, AgentRow> = HashMap::new();
        let cur_cutoff = window_start_ts.unwrap_or(i64::MIN);

        for r in &rows {
            if r.ts_utc.timestamp() < cur_cutoff {
                continue;
            }
            let entry = agent_map
                .entry(r.agent_name.clone())
                .or_insert_with(|| AgentRow {
                    agent_name: r.agent_name.clone(),
                    provider_id: r.provider.clone(),
                    input_tokens: 0,
                    output_tokens: 0,
                    duration_ms: 0,
                });
            entry.input_tokens += r.input_tokens;
            entry.output_tokens += r.output_tokens;
            entry.duration_ms += r.duration_ms;
        }
        let mut agents: Vec<AgentRow> = agent_map.into_values().collect();
        agents.sort_by(|a, b| {
            (b.input_tokens + b.output_tokens).cmp(&(a.input_tokens + a.output_tokens))
        });

        // Current & previous period aggregates (respecting selected_agent)
        let mut cur_input = 0u64;
        let mut cur_cached = 0u64;
        let mut cur_output = 0u64;
        let mut cur_turns = 0u64;
        let mut cur_duration = 0u64;
        let mut cur_tasks: HashSet<String> = HashSet::new();

        let mut prev_input = 0u64;
        let mut prev_output = 0u64;
        let mut prev_duration = 0u64;
        let mut prev_tasks: HashSet<String> = HashSet::new();

        let mut daily_map: BTreeMap<NaiveDate, (u64, u64, HashSet<String>, u64)> = BTreeMap::new();
        let mut heatmap = [[0u64; 24]; 7];
        let mut vendor_totals: HashMap<String, u64> = HashMap::new();
        let mut model_map: HashMap<String, (String, u64, u64, HashSet<String>)> = HashMap::new();
        let mut concurrency_buckets: HashMap<i64, HashSet<String>> = HashMap::new();
        let mut earliest_date: Option<NaiveDate> = None;

        for r in &rows {
            if let Some(filter) = selected_agent {
                if r.agent_name != filter {
                    continue;
                }
            }

            let ts_sec = r.ts_utc.timestamp();
            if ts_sec < cur_cutoff {
                prev_input += r.input_tokens;
                prev_output += r.output_tokens;
                prev_duration += r.duration_ms;
                prev_tasks.insert(r.task_id.clone());
                continue;
            }

            cur_input += r.input_tokens;
            cur_cached += r.cached_tokens;
            cur_output += r.output_tokens;
            cur_turns += r.turns;
            cur_duration += r.duration_ms;
            cur_tasks.insert(r.task_id.clone());

            let local_dt = r.ts_utc.with_timezone(&Local);
            let date = local_dt.date_naive();
            earliest_date = Some(match earliest_date {
                Some(prev) => prev.min(date),
                None => date,
            });

            let d_entry = daily_map
                .entry(date)
                .or_insert_with(|| (0, 0, HashSet::new(), 0));
            d_entry.0 += r.input_tokens;
            d_entry.1 += r.output_tokens;
            d_entry.2.insert(r.task_id.clone());
            d_entry.3 += r.duration_ms;

            let dow = local_dt.weekday().num_days_from_monday() as usize;
            let hour = local_dt.hour() as usize;
            heatmap[dow][hour] += r.input_tokens + r.output_tokens;

            *vendor_totals.entry(r.vendor.clone()).or_insert(0) += r.input_tokens + r.output_tokens;

            let m_entry = model_map
                .entry(r.model.clone())
                .or_insert_with(|| (r.vendor.clone(), 0, 0, HashSet::new()));
            m_entry.1 += r.input_tokens;
            m_entry.2 += r.output_tokens;
            m_entry.3.insert(r.task_id.clone());

            let bucket_15m = ts_sec / 900;
            concurrency_buckets
                .entry(bucket_15m)
                .or_default()
                .insert(r.task_id.clone());
        }

        let start_date = start_date_hint
            .or(earliest_date)
            .unwrap_or_else(|| end_date - Duration::days(29));

        let mut daily = Vec::new();
        let mut cursor = start_date;
        let mut active_days = 0usize;
        let mut max_daily_input = 0u64;
        let mut max_daily_output = 0u64;

        while cursor <= end_date {
            let (in_tok, out_tok, tasks_set, dur_ms) = daily_map
                .remove(&cursor)
                .unwrap_or((0, 0, HashSet::new(), 0));
            let tasks_count = tasks_set.len() as u64;
            if in_tok > 0 || out_tok > 0 || tasks_count > 0 {
                active_days += 1;
            }
            max_daily_input = max_daily_input.max(in_tok);
            max_daily_output = max_daily_output.max(out_tok);

            daily.push(DailyTokens {
                date: cursor,
                input_tokens: in_tok,
                output_tokens: out_tok,
                tasks: tasks_count,
                duration_ms: dur_ms,
            });
            cursor += Duration::days(1);
        }

        let total_days = daily.len().max(1);
        let avg_tokens_per_day = (cur_input + cur_output) / total_days as u64;

        let input_spark: Vec<u64> = daily.iter().map(|d| d.input_tokens).collect();
        let output_spark: Vec<u64> = daily.iter().map(|d| d.output_tokens).collect();
        let tasks_spark: Vec<u64> = daily.iter().map(|d| d.tasks).collect();
        let time_spark: Vec<u64> = daily.iter().map(|d| d.duration_ms).collect();

        let (input_delta, output_delta, tasks_delta, time_delta) = if range.days().is_some() {
            (
                calc_delta(cur_input, prev_input),
                calc_delta(cur_output, prev_output),
                calc_delta(cur_tasks.len() as u64, prev_tasks.len() as u64),
                calc_delta(cur_duration, prev_duration),
            )
        } else {
            (None, None, None, None)
        };

        let mut heatmap_max = 0u64;
        let mut most_active_day = 0usize;
        let mut most_active_hour = 0usize;
        for (d, row) in heatmap.iter().enumerate() {
            for (h, &v) in row.iter().enumerate() {
                if v > heatmap_max {
                    heatmap_max = v;
                    most_active_day = d;
                    most_active_hour = h;
                }
            }
        }

        let grand_total_tokens = (cur_input + cur_output).max(1) as f32;
        let mut vendor_shares: Vec<VendorShare> = vendor_totals
            .into_iter()
            .map(|(vendor, total_tokens)| VendorShare {
                vendor,
                total_tokens,
                percentage: (total_tokens as f32 / grand_total_tokens) * 100.0,
            })
            .collect();
        vendor_shares.sort_by_key(|a| std::cmp::Reverse(a.total_tokens));

        let mut models: Vec<ModelRow> = model_map
            .into_iter()
            .map(|(model, (vendor, input_tokens, output_tokens, tasks))| ModelRow {
                model,
                vendor,
                input_tokens,
                output_tokens,
                tasks: tasks.len() as u64,
            })
            .collect();
        models.sort_by(|a, b| {
            (b.input_tokens + b.output_tokens).cmp(&(a.input_tokens + a.output_tokens))
        });
        let total_model_count = models.len();

        let cache_pct = if cur_input > 0 {
            ((cur_cached as f64 / cur_input as f64) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };
        let output_per_turn = if cur_turns > 0 {
            cur_output as f64 / cur_turns as f64
        } else {
            0.0
        };
        let max_concurrent = concurrency_buckets
            .values()
            .map(|s| s.len() as u32)
            .max()
            .unwrap_or(0);

        Ok(DashboardStats {
            range,
            selected_agent: selected_agent.map(ToString::to_string),
            is_demo,
            has_real_data,
            start_date,
            end_date,
            input_kpi: KpiCard {
                total: cur_input,
                delta_pct: input_delta,
                sparkline: downsample_sparkline(&input_spark, 30),
            },
            cache_pct,
            output_kpi: KpiCard {
                total: cur_output,
                delta_pct: output_delta,
                sparkline: downsample_sparkline(&output_spark, 30),
            },
            output_per_turn,
            tasks_kpi: KpiCard {
                total: cur_tasks.len() as u64,
                delta_pct: tasks_delta,
                sparkline: downsample_sparkline(&tasks_spark, 30),
            },
            total_turns: cur_turns,
            time_kpi: KpiCard {
                total: cur_duration,
                delta_pct: time_delta,
                sparkline: downsample_sparkline(&time_spark, 30),
            },
            max_concurrent,
            daily,
            active_days,
            total_days,
            avg_tokens_per_day,
            max_daily_input,
            max_daily_output,
            heatmap,
            heatmap_max,
            most_active_day,
            most_active_hour,
            vendor_shares,
            models,
            total_model_count,
            agents,
        })
    }
}

fn calc_delta(current: u64, previous: u64) -> Option<f64> {
    if previous == 0 {
        if current > 0 {
            Some(999.0)
        } else {
            None
        }
    } else {
        Some(((current as f64 - previous as f64) / previous as f64) * 100.0)
    }
}

fn downsample_sparkline(data: &[u64], max_bars: usize) -> Vec<u64> {
    if data.len() <= max_bars || max_bars == 0 {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(max_bars);
    let step = data.len() as f64 / max_bars as f64;
    for i in 0..max_bars {
        let start = (i as f64 * step).floor() as usize;
        let end = (((i + 1) as f64 * step).ceil() as usize).min(data.len());
        let sum: u64 = data[start..end].iter().copied().sum();
        out.push(sum);
    }
    out
}
