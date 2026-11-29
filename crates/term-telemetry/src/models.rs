use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeRange {
    Days7,
    Days30,
    Days90,
    All,
}

impl TimeRange {
    pub const ALL_VARIANTS: [TimeRange; 4] = [
        TimeRange::Days7,
        TimeRange::Days30,
        TimeRange::Days90,
        TimeRange::All,
    ];

    pub fn label_es(self) -> &'static str {
        match self {
            TimeRange::Days7 => "7 días",
            TimeRange::Days30 => "30 días",
            TimeRange::Days90 => "90 días",
            TimeRange::All => "Todo",
        }
    }

    pub fn days(self) -> Option<i64> {
        match self {
            TimeRange::Days7 => Some(7),
            TimeRange::Days30 => Some(30),
            TimeRange::Days90 => Some(90),
            TimeRange::All => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageEvent {
    pub id: String,
    pub source_file: String,
    pub provider: String,
    pub agent_name: String,
    pub model: String,
    pub vendor: String,
    pub project_dir: Option<String>,
    pub ts_utc: DateTime<Utc>,
    pub input_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    pub task_id: String,
    pub turns: u32,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct KpiCard {
    pub total: u64,
    pub delta_pct: Option<f64>,
    pub sparkline: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct DailyTokens {
    pub date: NaiveDate,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub tasks: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct VendorShare {
    pub vendor: String,
    pub total_tokens: u64,
    pub percentage: f32,
}

#[derive(Debug, Clone)]
pub struct ModelRow {
    pub model: String,
    pub vendor: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub tasks: u64,
}

#[derive(Debug, Clone)]
pub struct AgentRow {
    pub agent_name: String,
    pub provider_id: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct DashboardStats {
    pub range: TimeRange,
    pub selected_agent: Option<String>,
    pub is_demo: bool,
    pub has_real_data: bool,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,

    pub input_kpi: KpiCard,
    pub cache_pct: f32,

    pub output_kpi: KpiCard,
    pub output_per_turn: f64,

    pub tasks_kpi: KpiCard,
    pub total_turns: u64,

    pub time_kpi: KpiCard,
    pub max_concurrent: u32,

    pub daily: Vec<DailyTokens>,
    pub active_days: usize,
    pub total_days: usize,
    pub avg_tokens_per_day: u64,
    pub max_daily_input: u64,
    pub max_daily_output: u64,

    /// [day_of_week 0=Lun..6=Dom][hour 0..23]
    pub heatmap: [[u64; 24]; 7],
    pub heatmap_max: u64,
    pub most_active_day: usize,
    pub most_active_hour: usize,

    pub vendor_shares: Vec<VendorShare>,
    pub models: Vec<ModelRow>,
    pub total_model_count: usize,
    pub agents: Vec<AgentRow>,
}

pub fn infer_vendor(model: &str) -> String {
    let m = model.to_lowercase();
    if m.contains("gemini") || m.contains("gemma") || m.contains("palm") {
        "Google".to_string()
    } else if m.contains("claude")
        || m.contains("opus")
        || m.contains("sonnet")
        || m.contains("haiku")
    {
        "Anthropic".to_string()
    } else if m.contains("gpt") || m.contains("o1") || m.contains("o3") || m.contains("o4") || m.contains("codex") {
        "OpenAI".to_string()
    } else if m.contains("grok") {
        "xAI".to_string()
    } else {
        "Otros".to_string()
    }
}

pub fn format_tokens(n: u64) -> String {
    if n == 0 {
        return "—".to_string();
    }
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        let v = n as f64 / 1_000_000.0;
        if v >= 100.0 {
            format!("{:.0}M", v)
        } else {
            format!("{:.1}M", v)
        }
    } else if n >= 1_000 {
        let v = n as f64 / 1_000.0;
        if v >= 100.0 {
            format!("{:.0}K", v)
        } else {
            format!("{:.1}K", v)
        }
    } else {
        n.to_string()
    }
}

pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub fn format_duration_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    if total_secs < 60 {
        if total_secs == 0 {
            return "0 min".to_string();
        }
        return format!("{} s", total_secs);
    }
    let total_mins = total_secs / 60;
    if total_mins < 60 {
        return format!("{} min", total_mins);
    }
    let hours = total_secs as f64 / 3600.0;
    if hours >= 10.0 {
        format!("{:.0} h", hours)
    } else {
        format!("{:.1} h", hours)
    }
}

pub fn format_delta(delta: Option<f64>) -> Option<String> {
    let d = delta?;
    if !d.is_finite() {
        return None;
    }
    let clamped = d.clamp(-999.0, 999.0);
    if clamped >= 0.0 {
        Some(format!("+{:.0}%", clamped))
    } else {
        Some(format!("{:.0}%", clamped))
    }
}

pub fn weekday_short_es(idx: usize) -> &'static str {
    match idx {
        0 => "Lun",
        1 => "Mar",
        2 => "Mié",
        3 => "Jue",
        4 => "Vie",
        5 => "Sáb",
        _ => "Dom",
    }
}

pub fn weekday_letter_es(idx: usize) -> &'static str {
    match idx {
        0 => "L",
        1 => "M",
        2 => "X",
        3 => "J",
        4 => "V",
        5 => "S",
        _ => "D",
    }
}

pub fn month_short_es(month: u32) -> &'static str {
    match month {
        1 => "ene",
        2 => "feb",
        3 => "mar",
        4 => "abr",
        5 => "may",
        6 => "jun",
        7 => "jul",
        8 => "ago",
        9 => "sep",
        10 => "oct",
        11 => "nov",
        _ => "dic",
    }
}

pub fn format_date_short_es(date: NaiveDate) -> String {
    use chrono::Datelike;
    format!("{} {}", date.day(), month_short_es(date.month()))
}
