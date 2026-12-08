use chrono::{DateTime, Datelike, Duration as ChronoDuration, Local, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn default_five_hour_limit() -> u64 {
    1_000_000
}

fn default_daily_limit() -> u64 {
    2_000_000
}

fn default_monthly_limit() -> u64 {
    50_000_000
}

fn default_context_window() -> u64 {
    1_000_000
}

fn default_refresh_interval_sec() -> u64 {
    60
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenQuotaConfig {
    #[serde(default = "default_five_hour_limit")]
    pub five_hour_token_limit: u64,
    #[serde(default = "default_daily_limit")]
    pub daily_token_limit: u64,
    #[serde(default = "default_monthly_limit")]
    pub monthly_token_limit: u64,
    #[serde(default = "default_context_window")]
    pub context_window_limit: u64,
    #[serde(default = "default_refresh_interval_sec")]
    pub refresh_interval_sec: u64,
    /// 可選：直接對齊 Antigravity Settings「Five Hour Limit Remaining」的校準剩餘百分比 (0..=100)
    #[serde(default)]
    pub calibrated_remaining_percent: Option<f64>,
    /// 校準當下的 RFC3339 時間戳
    #[serde(default)]
    pub calibrated_at: Option<String>,
    /// 校準時指定的 5 小時重置時間（RFC3339）
    #[serde(default)]
    pub calibrated_reset_at: Option<String>,
}

impl Default for TokenQuotaConfig {
    fn default() -> Self {
        Self {
            five_hour_token_limit: default_five_hour_limit(),
            daily_token_limit: default_daily_limit(),
            monthly_token_limit: default_monthly_limit(),
            context_window_limit: default_context_window(),
            refresh_interval_sec: default_refresh_interval_sec(),
            calibrated_remaining_percent: None,
            calibrated_at: None,
            calibrated_reset_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsageBucket {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_tokens: u64,
    pub billed_tokens: u64,
    pub request_count: usize,
}

impl TokenUsageBucket {
    fn add(&mut self, input: u64, output: u64, cache_read: u64) {
        self.input_tokens = self.input_tokens.saturating_add(input);
        self.output_tokens = self.output_tokens.saturating_add(output);
        self.cache_read_tokens = self.cache_read_tokens.saturating_add(cache_read);
        self.total_tokens = self
            .total_tokens
            .saturating_add(input.saturating_add(output).saturating_add(cache_read));
        self.billed_tokens = self
            .billed_tokens
            .saturating_add(input.saturating_add(output));
        self.request_count += 1;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTokenSummary {
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_tokens: u64,
    pub request_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiTokenQuotaResponse {
    pub updated_at: String,
    pub refresh_interval_sec: u64,
    pub next_five_hour_reset_at: String,
    pub five_hour_window_active: bool,
    pub next_daily_reset_at: String,
    pub next_monthly_reset_at: String,
    pub scanned_sessions: usize,
    pub config: TokenQuotaConfig,
    pub five_hour: TokenUsageBucket,
    pub today: TokenUsageBucket,
    pub month: TokenUsageBucket,
    pub all_time: TokenUsageBucket,
    pub five_hour_remaining_tokens: u64,
    pub five_hour_remaining_percent: f64,
    pub daily_remaining_tokens: u64,
    pub daily_remaining_percent: f64,
    pub monthly_remaining_tokens: u64,
    pub monthly_remaining_percent: f64,
    pub cache_hit_rate_percent: f64,
    /// "healthy" | "warning" | "critical"
    pub status: String,
    pub by_model: Vec<ModelTokenSummary>,
    /// "antigravity_live" | "local_estimate"
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub live_groups: Vec<crate::mcp::AgyQuotaGroup>,
}

pub fn token_quota_config_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("token_quota.json")
}

pub fn load_quota_config(repo_root: &Path) -> TokenQuotaConfig {
    let path = token_quota_config_path(repo_root);
    if !path.is_file() {
        return TokenQuotaConfig::default();
    }
    let mut cfg = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<TokenQuotaConfig>(&raw).ok())
        .unwrap_or_default();
    if cfg.five_hour_token_limit == 0 {
        cfg.five_hour_token_limit = default_five_hour_limit();
    }
    if cfg.daily_token_limit == 0 {
        cfg.daily_token_limit = default_daily_limit();
    }
    if cfg.monthly_token_limit == 0 {
        cfg.monthly_token_limit = default_monthly_limit();
    }
    if cfg.context_window_limit == 0 {
        cfg.context_window_limit = default_context_window();
    }
    if cfg.refresh_interval_sec < 10 {
        cfg.refresh_interval_sec = default_refresh_interval_sec();
    }
    cfg
}

pub fn save_quota_config(
    repo_root: &Path,
    mut cfg: TokenQuotaConfig,
) -> Result<TokenQuotaConfig, String> {
    if cfg.five_hour_token_limit < 10_000 {
        cfg.five_hour_token_limit = default_five_hour_limit();
    }
    if cfg.daily_token_limit < 10_000 {
        return Err("每日 Token 額度上限至少需為 10,000".to_string());
    }
    if cfg.monthly_token_limit < cfg.daily_token_limit {
        cfg.monthly_token_limit = cfg.daily_token_limit;
    }
    if cfg.context_window_limit < 32_000 {
        cfg.context_window_limit = default_context_window();
    }
    if cfg.refresh_interval_sec < 10 {
        cfg.refresh_interval_sec = default_refresh_interval_sec();
    }
    if let Some(p) = cfg.calibrated_remaining_percent {
        cfg.calibrated_remaining_percent = Some(p.clamp(0.0, 100.0));
    }
    let path = token_quota_config_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("寫入失敗：{e}"))?;
    Ok(cfg)
}

fn round1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

/// 掃描 `<ANTIGRAVITY_HOME>/brain/*/.system_generated/logs/transcript.jsonl` 彙整 5 小時滾動額度（對齊 Antigravity Settings）與今日／本月統計
pub fn compute_gemini_token_quota(
    repo_root: &Path,
    antigravity_home: Option<&Path>,
) -> GeminiTokenQuotaResponse {
    let config = load_quota_config(repo_root);
    let now_utc = Utc::now();
    let five_hour_cutoff = now_utc - ChronoDuration::hours(5);
    let today_prefix = Local::now().format("%Y-%m-%d").to_string();
    let utc_today_prefix = now_utc.format("%Y-%m-%d").to_string();
    let month_prefix = Local::now().format("%Y-%m").to_string();

    let calibrated_at_dt = config
        .calibrated_at
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let calibrated_reset_dt = config
        .calibrated_reset_at
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    let mut five_hour = TokenUsageBucket::default();
    let mut delta_since_calibration: u64 = 0;
    let mut earliest_in_five_hour: Option<DateTime<Utc>> = None;
    let mut today = TokenUsageBucket::default();
    let mut month = TokenUsageBucket::default();
    let mut all_time = TokenUsageBucket::default();
    let mut model_map: BTreeMap<String, TokenUsageBucket> = BTreeMap::new();
    let mut scanned_sessions = 0usize;

    if let Some(agy) = antigravity_home {
        let brain_dir = agy.join("brain");
        if let Ok(entries) = fs::read_dir(&brain_dir) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                let transcript = dir.join(".system_generated/logs/transcript.jsonl");
                if !transcript.is_file() {
                    continue;
                }
                scanned_sessions += 1;
                let Ok(raw) = fs::read_to_string(&transcript) else {
                    continue;
                };
                for line in raw.lines() {
                    if !line.contains("input_tokens") && !line.contains("output_tokens") {
                        continue;
                    }
                    let Ok(val) = serde_json::from_str::<Value>(line) else {
                        continue;
                    };
                    let input = val
                        .get("input_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let output = val
                        .get("output_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let cache_read = val
                        .get("cache_read_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    if input == 0 && output == 0 && cache_read == 0 {
                        continue;
                    }

                    all_time.add(input, output, cache_read);

                    let created_at = val
                        .get("created_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if let Ok(parsed_dt) = DateTime::parse_from_rfc3339(created_at) {
                        let utc_dt = parsed_dt.with_timezone(&Utc);
                        if utc_dt >= five_hour_cutoff && utc_dt <= now_utc + ChronoDuration::minutes(5) {
                            five_hour.add(input, output, cache_read);
                            earliest_in_five_hour = Some(match earliest_in_five_hour {
                                Some(prev) if prev <= utc_dt => prev,
                                _ => utc_dt,
                            });
                        }
                        if let Some(cal_dt) = calibrated_at_dt {
                            if utc_dt > cal_dt && utc_dt <= now_utc + ChronoDuration::minutes(5) {
                                delta_since_calibration = delta_since_calibration
                                    .saturating_add(input.saturating_add(output));
                            }
                        }
                    }

                    if created_at.starts_with(&today_prefix)
                        || created_at.starts_with(&utc_today_prefix)
                    {
                        today.add(input, output, cache_read);
                    }
                    if created_at.starts_with(&month_prefix) {
                        month.add(input, output, cache_read);
                    }

                    let model = val
                        .get("model")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("gemini")
                        .to_string();
                    model_map
                        .entry(model)
                        .or_default()
                        .add(input, output, cache_read);
                }
            }
        }
    }

    // 計算 5 小時滾動額度（對齊 Antigravity Settings 的 Five Hour Limit Remaining）
    let five_hour_limit = config.five_hour_token_limit.max(1);
    let active_cal_window = calibrated_reset_dt
        .map(|rt| rt > now_utc)
        .unwrap_or(false)
        || calibrated_at_dt
            .map(|ct| now_utc - ct < ChronoDuration::hours(5))
            .unwrap_or(false);

    let (five_hour_remaining_percent, five_hour_remaining_tokens, next_five_hour_reset_at, five_hour_window_active) =
        if let (Some(cal_pct), true) = (config.calibrated_remaining_percent, active_cal_window) {
            let delta_pct = (delta_since_calibration as f64 / five_hour_limit as f64) * 100.0;
            let pct = round1((cal_pct - delta_pct).clamp(0.0, 100.0));
            let rem_tokens = ((pct / 100.0) * five_hour_limit as f64).round() as u64;
            let reset_dt = calibrated_reset_dt
                .filter(|rt| *rt > now_utc)
                .or_else(|| earliest_in_five_hour.map(|dt| dt + ChronoDuration::hours(5)))
                .or_else(|| calibrated_at_dt.map(|dt| dt + ChronoDuration::hours(5)))
                .unwrap_or_else(|| now_utc + ChronoDuration::hours(5));
            (pct, rem_tokens, reset_dt.to_rfc3339(), true)
        } else {
            let used_5h = five_hour.billed_tokens;
            let rem_tokens = five_hour_limit.saturating_sub(used_5h);
            let pct = round1((rem_tokens as f64 / five_hour_limit as f64) * 100.0);
            let (reset_dt, active) = match earliest_in_five_hour {
                Some(dt) => (dt + ChronoDuration::hours(5), true),
                None => (now_utc + ChronoDuration::hours(5), false),
            };
            (pct, rem_tokens, reset_dt.to_rfc3339(), active)
        };

    let daily_used = today.billed_tokens;
    let monthly_used = month.billed_tokens;

    let daily_remaining_tokens = config.daily_token_limit.saturating_sub(daily_used);
    let daily_remaining_percent = round1(
        (daily_remaining_tokens as f64 / config.daily_token_limit.max(1) as f64) * 100.0,
    );

    let monthly_remaining_tokens = config.monthly_token_limit.saturating_sub(monthly_used);
    let monthly_remaining_percent = round1(
        (monthly_remaining_tokens as f64 / config.monthly_token_limit.max(1) as f64) * 100.0,
    );

    let cache_denom = all_time.input_tokens.saturating_add(all_time.cache_read_tokens);
    let cache_hit_rate_percent = if cache_denom > 0 {
        round1((all_time.cache_read_tokens as f64 / cache_denom as f64) * 100.0)
    } else {
        0.0
    };

    let status = if five_hour_remaining_percent < 15.0 {
        "critical".to_string()
    } else if five_hour_remaining_percent < 40.0 {
        "warning".to_string()
    } else {
        "healthy".to_string()
    };

    let mut by_model: Vec<ModelTokenSummary> = model_map
        .into_iter()
        .map(|(model, b)| ModelTokenSummary {
            model,
            input_tokens: b.input_tokens,
            output_tokens: b.output_tokens,
            cache_read_tokens: b.cache_read_tokens,
            total_tokens: b.total_tokens,
            request_count: b.request_count,
        })
        .collect();
    by_model.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));

    let now_local = Local::now();
    let tomorrow_naive = now_local
        .date_naive()
        .succ_opt()
        .unwrap_or_else(|| now_local.date_naive());
    let next_daily_reset_at = tomorrow_naive
        .and_hms_opt(0, 0, 0)
        .and_then(|ndt| Local.from_local_datetime(&ndt).earliest())
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    let (ny, nm) = if now_local.month() == 12 {
        (now_local.year() + 1, 1)
    } else {
        (now_local.year(), now_local.month() + 1)
    };
    let next_monthly_reset_at = NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .and_then(|ndt| Local.from_local_datetime(&ndt).earliest())
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| next_daily_reset_at.clone());

    let refresh_interval_sec = config.refresh_interval_sec.max(10);

    GeminiTokenQuotaResponse {
        updated_at: Utc::now().to_rfc3339(),
        refresh_interval_sec,
        next_five_hour_reset_at,
        five_hour_window_active,
        next_daily_reset_at,
        next_monthly_reset_at,
        scanned_sessions,
        config,
        five_hour,
        today,
        month,
        all_time,
        five_hour_remaining_tokens,
        five_hour_remaining_percent,
        daily_remaining_tokens,
        daily_remaining_percent,
        monthly_remaining_tokens,
        monthly_remaining_percent,
        cache_hit_rate_percent,
        status,
        by_model,
        source: "local_estimate".to_string(),
        live_groups: Vec::new(),
    }
}

/// 以 Antigravity CLI (`agy usage --json`) 回傳的官方即時配額覆寫 5 小時剩餘比例與重置時間
pub fn apply_live_agy_quota(
    resp: &mut GeminiTokenQuotaResponse,
    groups: &[crate::mcp::AgyQuotaGroup],
) {
    if groups.is_empty() {
        return;
    }
    resp.source = "antigravity_live".to_string();
    resp.live_groups = groups.to_vec();

    let gemini_5h = groups
        .iter()
        .flat_map(|g| g.buckets.iter().map(move |b| (g, b)))
        .find(|(_, b)| b.id == "gemini-5h")
        .or_else(|| {
            groups
                .iter()
                .flat_map(|g| g.buckets.iter().map(move |b| (g, b)))
                .find(|(g, b)| g.name.to_ascii_lowercase().contains("gemini") && b.window == "5h")
        })
        .or_else(|| {
            groups
                .iter()
                .flat_map(|g| g.buckets.iter().map(move |b| (g, b)))
                .find(|(_, b)| b.window == "5h")
        })
        .map(|(_, b)| b);

    if let Some(bucket) = gemini_5h {
        let pct = round1(bucket.remaining_percent.clamp(0.0, 100.0));
        resp.five_hour_remaining_percent = pct;
        resp.five_hour_remaining_tokens =
            ((pct / 100.0) * resp.config.five_hour_token_limit.max(1) as f64).round() as u64;
        if let Some(ref rt) = bucket.reset_time {
            resp.next_five_hour_reset_at = rt.clone();
            resp.five_hour_window_active = true;
        }
        resp.status = if pct < 15.0 {
            "critical".to_string()
        } else if pct < 40.0 {
            "warning".to_string()
        } else {
            "healthy".to_string()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn token_quota_aggregates_transcripts_and_computes_surplus() {
        let dir = tempdir().unwrap();
        let agy = dir.path().join("antigravity");
        let log_dir = agy.join("brain/conv-1/.system_generated/logs");
        fs::create_dir_all(&log_dir).unwrap();

        let ts1 = (Utc::now() - ChronoDuration::minutes(30)).to_rfc3339();
        let ts2 = (Utc::now() - ChronoDuration::minutes(10)).to_rfc3339();
        let lines = format!(
            "{{\"created_at\":\"{ts1}\",\"model\":\"gemini-2.5-pro\",\"input_tokens\":10000,\"cache_read_tokens\":5000,\"output_tokens\":2000}}\n\
             {{\"created_at\":\"{ts2}\",\"model\":\"gemini-2.5-flash\",\"input_tokens\":3000,\"cache_read_tokens\":1000,\"output_tokens\":500}}\n"
        );
        fs::write(log_dir.join("transcript.jsonl"), lines).unwrap();

        save_quota_config(
            dir.path(),
            TokenQuotaConfig {
                five_hour_token_limit: 100_000,
                daily_token_limit: 100_000,
                monthly_token_limit: 1_000_000,
                context_window_limit: 1_000_000,
                refresh_interval_sec: 60,
                calibrated_remaining_percent: None,
                calibrated_at: None,
                calibrated_reset_at: None,
            },
        )
        .unwrap();

        let res = compute_gemini_token_quota(dir.path(), Some(&agy));
        assert_eq!(res.scanned_sessions, 1);
        assert_eq!(res.five_hour.billed_tokens, 15_500);
        assert_eq!(res.five_hour_remaining_percent, 84.5);
        assert!(res.five_hour_window_active);
        assert_eq!(res.today.billed_tokens, 15_500);
        assert_eq!(res.daily_remaining_tokens, 84_500);
        assert_eq!(res.daily_remaining_percent, 84.5);
        assert_eq!(res.refresh_interval_sec, 60);
        assert!(!res.next_five_hour_reset_at.is_empty());
        assert!(!res.next_daily_reset_at.is_empty());
        assert!(!res.next_monthly_reset_at.is_empty());
        assert_eq!(res.by_model.len(), 2);
        assert_eq!(res.status, "healthy");
    }

    #[test]
    fn apply_live_agy_quota_overrides_five_hour_and_status() {
        let dir = tempdir().unwrap();
        let mut resp = compute_gemini_token_quota(dir.path(), None);
        assert_eq!(resp.source, "local_estimate");

        let groups = vec![crate::mcp::AgyQuotaGroup {
            name: "Gemini Models".to_string(),
            description: "Gemini 4".to_string(),
            buckets: vec![
                crate::mcp::AgyQuotaBucket {
                    id: "gemini-weekly".to_string(),
                    name: "Weekly Limit Remaining".to_string(),
                    window: "weekly".to_string(),
                    description: String::new(),
                    remaining_fraction: 0.85,
                    remaining_percent: 85.0,
                    reset_time: Some("2026-12-14T02:41:49Z".to_string()),
                },
                crate::mcp::AgyQuotaBucket {
                    id: "gemini-5h".to_string(),
                    name: "Five Hour Limit Remaining".to_string(),
                    window: "5h".to_string(),
                    description: String::new(),
                    remaining_fraction: 0.12,
                    remaining_percent: 12.0,
                    reset_time: Some("2026-12-07T12:41:49Z".to_string()),
                },
            ],
        }];

        apply_live_agy_quota(&mut resp, &groups);
        assert_eq!(resp.source, "antigravity_live");
        assert_eq!(resp.five_hour_remaining_percent, 12.0);
        assert_eq!(resp.next_five_hour_reset_at, "2026-12-07T12:41:49Z");
        assert!(resp.five_hour_window_active);
        assert_eq!(resp.status, "critical");
        assert_eq!(resp.live_groups.len(), 1);
    }
}
