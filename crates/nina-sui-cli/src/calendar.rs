use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn default_true() -> bool {
    true
}

fn default_priority() -> String {
    "medium".to_string()
}

fn default_gemini_model() -> String {
    "gemini-2.5-flash".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoodItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub calories: Option<u32>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MealEntry {
    #[serde(default)]
    pub items: Vec<FoodItem>,
    #[serde(default)]
    pub time: Option<String>,
    /// 向後相容舊版單欄食物字串（載入與儲存時自動轉換至 `items`）
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content: String,
    /// 向後相容舊版單欄熱量（載入與儲存時自動轉換至 `items`）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calories: Option<u32>,
}

impl MealEntry {
    pub fn normalize(&mut self, meal_prefix: &str) {
        self.time = self
            .time
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        // 若舊格式有填 content/calories 但 items 為空，自動無痛升級為 FoodItem object
        if self.items.is_empty() && (!self.content.trim().is_empty() || self.calories.is_some()) {
            let trimmed = self.content.trim().to_string();
            let name = if trimmed.is_empty() {
                "餐點紀錄".to_string()
            } else {
                trimmed
            };
            self.items.push(FoodItem {
                id: format!("{meal_prefix}-1"),
                name,
                calories: self.calories,
                note: None,
            });
        }

        let mut cleaned = Vec::with_capacity(self.items.len());
        for (idx, mut item) in self.items.drain(..).enumerate() {
            item.name = item.name.trim().to_string();
            item.note = item
                .note
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            if item.name.is_empty() && item.calories.is_none() {
                continue;
            }
            if item.name.is_empty() {
                item.name = "未命名食物".to_string();
            }
            if item.id.trim().is_empty() {
                item.id = format!("{meal_prefix}-{}", idx + 1);
            } else {
                item.id = item.id.trim().to_string();
            }
            cleaned.push(item);
        }
        self.items = cleaned;
        // 清理舊欄位避免雙重來源混淆
        self.content.clear();
        self.calories = None;
    }

    pub fn total_calories(&self) -> u32 {
        if !self.items.is_empty() {
            self.items.iter().filter_map(|i| i.calories).sum()
        } else {
            self.calories.unwrap_or(0)
        }
    }

    pub fn is_filled(&self) -> bool {
        !self.items.is_empty() || !self.content.trim().is_empty() || self.calories.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineTemplate {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineTaskItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub template_id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkSubtask {
    #[serde(default)]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GrillMessage {
    pub role: String, // "user" | "gemini"
    pub content: String,
    #[serde(default)]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkTaskItem {
    #[serde(default)]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default = "default_priority")]
    pub priority: String, // "high" | "medium" | "low"
    #[serde(default)]
    pub estimated_minutes: Option<u32>,
    #[serde(default)]
    pub definition_of_done: String,
    #[serde(default)]
    pub subtasks: Vec<WorkSubtask>,
    #[serde(default)]
    pub grill_summary: Option<String>,
    #[serde(default)]
    pub grill_transcript: Vec<GrillMessage>,
    #[serde(default)]
    pub jira_key: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyRecord {
    pub date: String,
    #[serde(default)]
    pub breakfast: MealEntry,
    #[serde(default)]
    pub lunch: MealEntry,
    #[serde(default)]
    pub dinner: MealEntry,
    #[serde(default)]
    pub snack: Option<String>,
    #[serde(default)]
    pub weight_kg: Option<f64>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub routine_tasks: Vec<RoutineTaskItem>,
    #[serde(default)]
    pub work_tasks: Vec<WorkTaskItem>,
    #[serde(default)]
    pub updated_at: String,
}

/// 向後相容型別別名
pub type DailyHealthRecord = DailyRecord;

impl DailyRecord {
    pub fn normalize(&mut self) {
        self.breakfast.normalize("b");
        self.lunch.normalize("l");
        self.dinner.normalize("d");
        self.snack = self
            .snack
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        self.note = self.note.trim().to_string();

        let mut cleaned_routines = Vec::with_capacity(self.routine_tasks.len());
        for (idx, mut item) in self.routine_tasks.drain(..).enumerate() {
            item.title = item.title.trim().to_string();
            if item.title.is_empty() {
                continue;
            }
            if item.id.trim().is_empty() {
                item.id = format!("rt-{}", idx + 1);
            }
            item.category = item
                .category
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            cleaned_routines.push(item);
        }
        self.routine_tasks = cleaned_routines;

        let mut cleaned_works = Vec::with_capacity(self.work_tasks.len());
        for (idx, mut item) in self.work_tasks.drain(..).enumerate() {
            item.title = item.title.trim().to_string();
            if item.title.is_empty() {
                continue;
            }
            if item.id.trim().is_empty() {
                item.id = format!("wk-{}", idx + 1);
            }
            item.priority = match item.priority.trim().to_lowercase().as_str() {
                "high" | "p0" | "p1" => "high".to_string(),
                "low" | "p3" => "low".to_string(),
                _ => "medium".to_string(),
            };
            item.definition_of_done = item.definition_of_done.trim().to_string();
            item.grill_summary = item
                .grill_summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            item.jira_key = item
                .jira_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_uppercase());
            if item.created_at.trim().is_empty() {
                item.created_at = Utc::now().to_rfc3339();
            }

            let mut cleaned_sub = Vec::with_capacity(item.subtasks.len());
            for (sidx, mut sub) in item.subtasks.drain(..).enumerate() {
                sub.title = sub.title.trim().to_string();
                if sub.title.is_empty() {
                    continue;
                }
                if sub.id.trim().is_empty() {
                    sub.id = format!("{}-s{}", item.id, sidx + 1);
                }
                cleaned_sub.push(sub);
            }
            item.subtasks = cleaned_sub;
            cleaned_works.push(item);
        }
        self.work_tasks = cleaned_works;
    }

    pub fn total_calories(&self) -> u32 {
        self.breakfast.total_calories()
            + self.lunch.total_calories()
            + self.dinner.total_calories()
    }
}

pub fn default_routine_templates() -> Vec<RoutineTemplate> {
    vec![
        RoutineTemplate {
            id: "routine-water".to_string(),
            title: "喝水達標（2000 ml）".to_string(),
            category: Some("健康".to_string()),
            enabled: true,
        },
        RoutineTemplate {
            id: "routine-exercise".to_string(),
            title: "運動或伸展 20 分鐘".to_string(),
            category: Some("健康".to_string()),
            enabled: true,
        },
        RoutineTemplate {
            id: "routine-learning".to_string(),
            title: "專注閱讀／學習 30 分鐘".to_string(),
            category: Some("成長".to_string()),
            enabled: true,
        },
        RoutineTemplate {
            id: "routine-review".to_string(),
            title: "日終回顧與整理明日待辦".to_string(),
            category: Some("效率".to_string()),
            enabled: true,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CalendarStoreData {
    #[serde(default)]
    records: BTreeMap<String, DailyRecord>,
    #[serde(default)]
    routine_templates: Vec<RoutineTemplate>,
    #[serde(default)]
    routine_templates_initialized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GeminiLocalConfig {
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default = "default_gemini_model")]
    model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiConfigPublic {
    pub configured: bool,
    pub source: String, // "local_config" | "env" | "none"
    pub model: String,
    pub masked_key: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGeminiConfigRequest {
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightPoint {
    pub date: String,
    pub weight_kg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthHealthSummary {
    pub recorded_days: usize,
    pub weight_days: usize,
    pub complete_meal_days: usize,
    pub avg_weight_kg: Option<f64>,
    pub min_weight_kg: Option<f64>,
    pub max_weight_kg: Option<f64>,
    pub latest_weight_kg: Option<f64>,
    pub weight_delta_kg: Option<f64>,
    pub routine_completed: usize,
    pub routine_total: usize,
    pub routine_completion_rate: Option<f64>,
    pub work_completed: usize,
    pub work_total: usize,
    pub work_completion_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarMonthResponse {
    pub month: String,
    pub records: BTreeMap<String, DailyRecord>,
    pub summary: MonthHealthSummary,
    pub weight_series: Vec<WeightPoint>,
    pub latest_overall_weight: Option<WeightPoint>,
    pub routine_templates: Vec<RoutineTemplate>,
    pub gemini_configured: bool,
    pub gemini_model: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpsertDayRecordRequest {
    #[serde(default)]
    pub breakfast: MealEntry,
    #[serde(default)]
    pub lunch: MealEntry,
    #[serde(default)]
    pub dinner: MealEntry,
    #[serde(default)]
    pub snack: Option<String>,
    #[serde(default)]
    pub weight_kg: Option<f64>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub routine_tasks: Vec<RoutineTaskItem>,
    #[serde(default)]
    pub work_tasks: Vec<WorkTaskItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoutinesRequest {
    pub templates: Vec<RoutineTemplate>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrillWorkTaskRequest {
    pub date: String,
    #[serde(default)]
    pub existing_work_titles: Vec<String>,
    #[serde(default)]
    pub messages: Vec<GrillMessage>,
    #[serde(default)]
    pub force_finalize: bool,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedWorkTask {
    pub title: String,
    pub priority: String,
    pub estimated_minutes: Option<u32>,
    pub definition_of_done: String,
    pub subtasks: Vec<String>,
    pub grill_summary: String,
    #[serde(default)]
    pub jira_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrillWorkTaskResponse {
    pub mode: String, // "gemini_api" | "guided_local"
    pub model: String,
    pub reply: String,
    pub ready_to_add: bool,
    pub question_round: usize,
    pub suggested_task: Option<SuggestedWorkTask>,
    pub antigravity_prompt: String,
    pub warning: Option<String>,
}

pub fn calendar_store_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("calendar.json")
}

fn gemini_config_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("gemini_config.json")
}

fn load_store(repo_root: &Path) -> CalendarStoreData {
    let path = calendar_store_path(repo_root);
    let mut store = if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<CalendarStoreData>(&raw).ok())
            .unwrap_or_default()
    } else {
        CalendarStoreData::default()
    };

    if !store.routine_templates_initialized && store.routine_templates.is_empty() {
        store.routine_templates = default_routine_templates();
        store.routine_templates_initialized = true;
    }

    for rec in store.records.values_mut() {
        rec.normalize();
    }

    store
}

fn save_store(repo_root: &Path, data: &CalendarStoreData) -> std::io::Result<()> {
    let path = calendar_store_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(data).map_err(std::io::Error::other)?;
    fs::write(path, json)
}

fn load_gemini_config(repo_root: &Path) -> GeminiLocalConfig {
    let path = gemini_config_path(repo_root);
    if !path.is_file() {
        return GeminiLocalConfig {
            api_key: None,
            model: default_gemini_model(),
        };
    }
    let mut cfg = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<GeminiLocalConfig>(&raw).ok())
        .unwrap_or_default();
    if cfg.model.trim().is_empty() {
        cfg.model = default_gemini_model();
    }
    cfg.api_key = cfg
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    cfg
}

fn resolve_gemini_credentials(
    repo_root: &Path,
    override_key: Option<&str>,
    override_model: Option<&str>,
) -> (Option<String>, String, String) {
    let cfg = load_gemini_config(repo_root);
    let model = override_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| cfg.model.clone());

    if let Some(k) = override_key.map(str::trim).filter(|s| !s.is_empty()) {
        return (Some(k.to_string()), model, "request".to_string());
    }
    if let Some(k) = cfg.api_key {
        return (Some(k), model, "local_config".to_string());
    }
    if let Ok(env_k) = std::env::var("GEMINI_API_KEY") {
        let trimmed = env_k.trim();
        if !trimmed.is_empty() {
            return (Some(trimmed.to_string()), model, "env".to_string());
        }
    }
    (None, model, "none".to_string())
}

fn mask_secret(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}••••{suffix}")
}

pub fn get_gemini_config_public(repo_root: &Path) -> GeminiConfigPublic {
    let (key, model, source) = resolve_gemini_credentials(repo_root, None, None);
    GeminiConfigPublic {
        configured: key.is_some(),
        source,
        model,
        masked_key: key.as_deref().map(mask_secret),
    }
}

pub fn update_gemini_config(
    repo_root: &Path,
    req: UpdateGeminiConfigRequest,
) -> Result<GeminiConfigPublic, String> {
    let mut cfg = load_gemini_config(repo_root);
    if req.clear_api_key {
        cfg.api_key = None;
    } else if let Some(k) = req.api_key {
        let trimmed = k.trim();
        if !trimmed.is_empty() {
            cfg.api_key = Some(trimmed.to_string());
        }
    }
    if let Some(m) = req.model {
        let trimmed = m.trim();
        if !trimmed.is_empty() {
            cfg.model = trimmed.to_string();
        }
    }
    let path = gemini_config_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立設定目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化設定失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("儲存 Gemini 設定失敗：{e}"))?;
    Ok(get_gemini_config_public(repo_root))
}

pub fn validate_date_key(date: &str) -> Result<String, String> {
    let trimmed = date.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map(|d| d.format("%Y-%m-%d").to_string())
        .map_err(|_| format!("日期格式錯誤（需為 YYYY-MM-DD）：{date}"))
}

pub fn normalize_month_key(month: Option<&str>) -> Result<String, String> {
    let raw = match month {
        Some(m) if !m.trim().is_empty() => m.trim().to_string(),
        _ => Utc::now().format("%Y-%m").to_string(),
    };
    let probe = format!("{raw}-01");
    NaiveDate::parse_from_str(&probe, "%Y-%m-%d")
        .map(|d| d.format("%Y-%m").to_string())
        .map_err(|_| format!("月份格式錯誤（需為 YYYY-MM）：{raw}"))
}

fn round1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

pub fn get_month_records(
    repo_root: &Path,
    month: Option<&str>,
) -> Result<CalendarMonthResponse, String> {
    let month_key = normalize_month_key(month)?;
    let store = load_store(repo_root);
    let prefix = format!("{month_key}-");

    let mut records = BTreeMap::new();
    let mut weight_series = Vec::new();
    let mut complete_meal_days = 0usize;
    let mut routine_completed = 0usize;
    let mut routine_total = 0usize;
    let mut work_completed = 0usize;
    let mut work_total = 0usize;

    for (k, rec) in &store.records {
        if k.starts_with(&prefix) {
            if rec.breakfast.is_filled() && rec.lunch.is_filled() && rec.dinner.is_filled() {
                complete_meal_days += 1;
            }
            if let Some(w) = rec.weight_kg {
                if w.is_finite() && w > 0.0 {
                    weight_series.push(WeightPoint {
                        date: k.clone(),
                        weight_kg: round1(w),
                    });
                }
            }
            routine_total += rec.routine_tasks.len();
            routine_completed += rec.routine_tasks.iter().filter(|t| t.done).count();
            work_total += rec.work_tasks.len();
            work_completed += rec.work_tasks.iter().filter(|t| t.done).count();
            records.insert(k.clone(), rec.clone());
        }
    }

    let weight_days = weight_series.len();
    let avg_weight_kg = if weight_days > 0 {
        let sum: f64 = weight_series.iter().map(|p| p.weight_kg).sum();
        Some(round1(sum / weight_days as f64))
    } else {
        None
    };
    let min_weight_kg = weight_series
        .iter()
        .map(|p| p.weight_kg)
        .reduce(f64::min)
        .map(round1);
    let max_weight_kg = weight_series
        .iter()
        .map(|p| p.weight_kg)
        .reduce(f64::max)
        .map(round1);
    let latest_weight_kg = weight_series.last().map(|p| p.weight_kg);
    let weight_delta_kg = if weight_series.len() >= 2 {
        Some(round1(
            weight_series.last().unwrap().weight_kg - weight_series.first().unwrap().weight_kg,
        ))
    } else {
        None
    };

    let routine_completion_rate = if routine_total > 0 {
        Some(round1((routine_completed as f64 / routine_total as f64) * 100.0))
    } else {
        None
    };

    let work_completion_rate = if work_total > 0 {
        Some(round1((work_completed as f64 / work_total as f64) * 100.0))
    } else {
        None
    };

    let latest_overall_weight = store.records.iter().rev().find_map(|(d, r)| {
        r.weight_kg
            .filter(|w| w.is_finite() && *w > 0.0)
            .map(|w| WeightPoint {
                date: d.clone(),
                weight_kg: round1(w),
            })
    });

    let gemini_pub = get_gemini_config_public(repo_root);

    Ok(CalendarMonthResponse {
        month: month_key,
        summary: MonthHealthSummary {
            recorded_days: records.len(),
            weight_days,
            complete_meal_days,
            avg_weight_kg,
            min_weight_kg,
            max_weight_kg,
            latest_weight_kg,
            weight_delta_kg,
            routine_completed,
            routine_total,
            routine_completion_rate,
            work_completed,
            work_total,
            work_completion_rate,
        },
        records,
        weight_series,
        latest_overall_weight,
        routine_templates: store.routine_templates,
        gemini_configured: gemini_pub.configured,
        gemini_model: gemini_pub.model,
    })
}

pub fn upsert_day_record(
    repo_root: &Path,
    date: &str,
    req: UpsertDayRecordRequest,
) -> Result<DailyRecord, String> {
    let date_key = validate_date_key(date)?;
    if let Some(w) = req.weight_kg {
        if !w.is_finite() || w <= 0.0 || w > 500.0 {
            return Err("體重數值需介於 0.1 至 500 kg 之間".to_string());
        }
    }

    let mut store = load_store(repo_root);

    let mut record = DailyRecord {
        date: date_key.clone(),
        breakfast: req.breakfast,
        lunch: req.lunch,
        dinner: req.dinner,
        snack: req.snack,
        weight_kg: req.weight_kg.map(round1),
        note: req.note,
        routine_tasks: req.routine_tasks,
        work_tasks: req.work_tasks,
        updated_at: Utc::now().to_rfc3339(),
    };
    record.normalize();

    store.records.insert(date_key, record.clone());
    save_store(repo_root, &store).map_err(|e| format!("儲存月曆紀錄失敗：{e}"))?;
    Ok(record)
}

pub fn update_routine_templates(
    repo_root: &Path,
    templates: Vec<RoutineTemplate>,
) -> Result<Vec<RoutineTemplate>, String> {
    let mut store = load_store(repo_root);
    let mut cleaned = Vec::with_capacity(templates.len());
    for (idx, mut tpl) in templates.into_iter().enumerate() {
        tpl.title = tpl.title.trim().to_string();
        if tpl.title.is_empty() {
            continue;
        }
        if tpl.id.trim().is_empty() {
            tpl.id = format!("routine-custom-{}", idx + 1);
        } else {
            tpl.id = tpl.id.trim().to_string();
        }
        tpl.category = tpl
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        cleaned.push(tpl);
    }
    store.routine_templates = cleaned.clone();
    store.routine_templates_initialized = true;
    save_store(repo_root, &store).map_err(|e| format!("儲存固定任務清單失敗：{e}"))?;
    Ok(cleaned)
}

pub fn delete_day_record(repo_root: &Path, date: &str) -> Result<bool, String> {
    let date_key = validate_date_key(date)?;
    let mut store = load_store(repo_root);
    let existed = store.records.remove(&date_key).is_some();
    if existed {
        save_store(repo_root, &store).map_err(|e| format!("刪除月曆紀錄失敗：{e}"))?;
    }
    Ok(existed)
}

fn build_antigravity_grill_prompt(req: &GrillWorkTaskRequest) -> String {
    let existing = if req.existing_work_titles.is_empty() {
        "（目前尚未建立當日工作項目）".to_string()
    } else {
        req.existing_work_titles
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{}. {}", i + 1, t))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let draft_lines = if req.messages.is_empty() {
        "（尚未輸入任務草稿）".to_string()
    } else {
        req.messages
            .iter()
            .map(|m| {
                let speaker = if m.role == "user" { "我" } else { "Gemini" };
                format!("- {speaker}：{}", m.content.trim())
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    format!(
        "/grill-me 請針對我預計加入「{date}」個人每日工作清單的新任務，扮演嚴格但務實的資深技術主管，逐一追問我直到目標、驗收標準 (DoD)、風險/依賴、優先級與具體子步驟都完全明確。\n\n【當日既有工作清單】\n{existing}\n\n【目前草稿／討論紀錄】\n{draft_lines}\n\n請一次問 1~2 個最關鍵的問題；討論收斂後，請給我結構化的最終工作卡片（標題、優先級 high/medium/low、預估分鐘數、驗收標準 DoD、3~5 個可執行子步驟）。",
        date = req.date
    )
}

fn extract_jira_key(text: &str) -> Option<String> {
    for token in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let parts: Vec<&str> = token.split('-').collect();
        if parts.len() == 2
            && parts[0].len() >= 2
            && parts[0].len() <= 10
            && parts[0].chars().all(|c| c.is_ascii_uppercase())
            && !parts[1].is_empty()
            && parts[1].chars().all(|c| c.is_ascii_digit())
        {
            return Some(token.to_string());
        }
    }
    None
}

fn extract_estimated_minutes(text: &str) -> Option<u32> {
    let lower = text.to_lowercase();
    for (idx, _) in lower.match_indices("小時").chain(lower.match_indices("hr")) {
        let prefix = lower[..idx].trim_end();
        let num_str: String = prefix
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(h) = num_str.parse::<f64>() {
            if h > 0.0 && h <= 16.0 {
                return Some((h * 60.0).round() as u32);
            }
        }
    }
    for (idx, _) in lower.match_indices("分鐘").chain(lower.match_indices("min")) {
        let prefix = lower[..idx].trim_end();
        let num_str: String = prefix
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(m) = num_str.parse::<u32>() {
            if m > 0 && m <= 600 {
                return Some(m);
            }
        }
    }
    None
}

fn guided_local_grill(
    req: &GrillWorkTaskRequest,
    antigravity_prompt: String,
    warning: Option<String>,
) -> GrillWorkTaskResponse {
    let user_msgs: Vec<&str> = req
        .messages
        .iter()
        .filter(|m| m.role == "user")
        .map(|m| m.content.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let round = user_msgs.len();
    let combined_text = user_msgs.join("\n");
    let first_topic = user_msgs.first().copied().unwrap_or("今日核心工作任務");
    let jira_key = extract_jira_key(&combined_text);
    let est_min = extract_estimated_minutes(&combined_text).or(Some(60));
    let priority = if combined_text.contains("緊急")
        || combined_text.contains("P0")
        || combined_text.contains("高優先")
        || combined_text.contains("今天一定要")
        || combined_text.contains("urgent")
    {
        "high"
    } else if combined_text.contains("低優先") || combined_text.contains("有空") {
        "low"
    } else {
        "medium"
    };

    if round == 0 {
        return GrillWorkTaskResponse {
            mode: "guided_local".to_string(),
            model: "grill-me-guided".to_string(),
            reply: "嗨！在把新工作加入清單之前，先讓我用 Grill-Me 模式幫你把關一下。\n\n請先告訴我：**你今天想完成的這項工作是什麼？**（可順便附上相關背景或 Jira 單號）".to_string(),
            ready_to_add: false,
            question_round: 0,
            suggested_task: None,
            antigravity_prompt,
            warning,
        };
    }

    if !req.force_finalize && round == 1 {
        return GrillWorkTaskResponse {
            mode: "guided_local".to_string(),
            model: "grill-me-guided".to_string(),
            reply: format!(
                "收到「{first_topic}」。先進入 **第 1 輪詰問（驗收標準與目標）**：\n\n1. 這件事做到什麼程度才算真正「完成（Definition of Done）」？有沒有具體可驗證的產出（例如 PR、文件、測試結果或回報留言）？\n2. 如果今天時間不夠，**哪一個最小核心成果**是絕對不能省略的？"
            ),
            ready_to_add: false,
            question_round: 1,
            suggested_task: None,
            antigravity_prompt,
            warning,
        };
    }

    if !req.force_finalize && round == 2 {
        return GrillWorkTaskResponse {
            mode: "guided_local".to_string(),
            model: "grill-me-guided".to_string(),
            reply: "很好，目標明確很多了。接著是 **第 2 輪詰問（風險、依賴與盲點）**：\n\n1. 這項任務有沒有外部依賴（例如等同事回覆、權限、環境、資料來源）或潛在卡關點？\n2. 你預估需要花多少時間（例如 45 分鐘 / 2 小時）？優先級屬於高、中還是低？".to_string(),
            ready_to_add: false,
            question_round: 2,
            suggested_task: None,
            antigravity_prompt,
            warning,
        };
    }

    if !req.force_finalize && round == 3 {
        return GrillWorkTaskResponse {
            mode: "guided_local".to_string(),
            model: "grill-me-guided".to_string(),
            reply: "最後一輪 **第 3 輪詰問（拆解與第一步）**：\n\n請幫我列出這項任務最關鍵的 **2~4 個具體執行步驟**（特別是開始後前 10 分鐘要做的第一步），回覆後我就幫你整理成結構化的每日工作卡片！".to_string(),
            ready_to_add: false,
            question_round: 3,
            suggested_task: None,
            antigravity_prompt,
            warning,
        };
    }

    // 收斂產出結構化工作卡片
    let clean_title: String = first_topic
        .lines()
        .next()
        .unwrap_or(first_topic)
        .chars()
        .take(64)
        .collect();
    let dod = user_msgs
        .get(1)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("完成「{clean_title}」並確認產出可驗收"));
    let risk_note = user_msgs
        .get(2)
        .map(|s| s.to_string())
        .unwrap_or_else(|| "依預估時間盒推進，遇阻立即記錄並切分".to_string());

    let mut subtasks: Vec<String> = Vec::new();
    if let Some(last_step_msg) = user_msgs.get(3) {
        for line in last_step_msg.lines() {
            let trimmed = line
                .trim()
                .trim_start_matches(|c: char| {
                    c.is_ascii_digit() || c == '.' || c == '-' || c == '*' || c == '•' || c == '、'
                })
                .trim();
            if !trimmed.is_empty() {
                subtasks.push(trimmed.to_string());
            }
        }
    }
    if subtasks.is_empty() {
        subtasks = vec![
            format!("確認「{clean_title}」的需求範圍與前置條件"),
            "執行核心實作／整理產出".to_string(),
            format!("依 DoD 自檢驗收並回報進度（{}）", req.date),
        ];
    }

    let summary = format!(
        "經過 {round} 輪 Grill-Me 討論收斂：目標為「{clean_title}」，驗收條件為「{dod}」，風險與工時考量：「{risk_note}」。"
    );

    GrillWorkTaskResponse {
        mode: "guided_local".to_string(),
        model: "grill-me-guided".to_string(),
        reply: format!(
            "太棒了！經過 {round} 輪 Grill-Me 討論，我已經幫你收斂出結構化工作卡片（可於下方微調後一鍵加入「{}」工作清單）。",
            req.date
        ),
        ready_to_add: true,
        question_round: round,
        suggested_task: Some(SuggestedWorkTask {
            title: clean_title,
            priority: priority.to_string(),
            estimated_minutes: est_min,
            definition_of_done: dod,
            subtasks,
            grill_summary: summary,
            jira_key,
        }),
        antigravity_prompt,
        warning,
    }
}

pub async fn run_gemini_grill(
    repo_root: &Path,
    req: GrillWorkTaskRequest,
) -> GrillWorkTaskResponse {
    let antigravity_prompt = build_antigravity_grill_prompt(&req);
    let (maybe_key, model, _source) =
        resolve_gemini_credentials(repo_root, req.api_key.as_deref(), req.model.as_deref());

    let Some(api_key) = maybe_key else {
        return guided_local_grill(&req, antigravity_prompt, None);
    };

    let user_round = req.messages.iter().filter(|m| m.role == "user").count();
    let existing_list = if req.existing_work_titles.is_empty() {
        "目前無其他工作項目".to_string()
    } else {
        req.existing_work_titles.join("、")
    };

    let system_prompt = format!(
        "你是 nina-sui 內建的 Gemini Grill-Me 教練（風格嚴謹、敏銳、務實、使用繁體中文）。\
使用者正準備將一項新工作加入 {date} 的個人每日工作清單（當日既有清單：{existing_list}）。\
你的任務是透過「Grill Me」訪談法挑戰模糊假設：\
1. 檢查目標是否具體、有沒有可驗證的完成定義 (Definition of Done)。\
2. 追問潛在依賴、盲點、風險與過度膨脹的範圍。\
3. 確認合理的優先級 (high/medium/low)、時間估計（分鐘）與 2~5 個具體可執行子步驟。\
規則：\
- 若尚未充分釐清且 force_finalize=false 且對話輪數 < 3，請一次問 1~2 個最尖銳關鍵的問題（將 readyToAdd 設為 false，suggestedTask 設為 null）。\
- 若使用者已答覆足夠細節，或 force_finalize=true，請立即收斂，將 readyToAdd 設為 true 並完整填寫 suggestedTask。\
請嚴格只回傳 JSON 物件，格式如下：\
{{\"reply\": \"給使用者的繁體中文回應或問題\", \"readyToAdd\": boolean, \"suggestedTask\": null | {{\"title\": \"簡潔明確標題\", \"priority\": \"high\"|\"medium\"|\"low\", \"estimatedMinutes\": 60, \"definitionOfDone\": \"具體驗收標準\", \"subtasks\": [\"步驟1\", \"步驟2\"], \"grillSummary\": \"一句話總結討論重點\", \"jiraKey\": null | \"PROJ-123\"}}}}",
        date = req.date
    );

    let mut contents: Vec<Value> = req
        .messages
        .iter()
        .filter(|m| !m.content.trim().is_empty())
        .map(|m| {
            let role = if m.role == "user" { "user" } else { "model" };
            json!({
                "role": role,
                "parts": [{ "text": m.content.trim() }]
            })
        })
        .collect();

    if contents.is_empty() {
        contents.push(json!({
            "role": "user",
            "parts": [{ "text": "我想新增一個今日工作任務，請開始對我進行 Grill-Me 訪談。" }]
        }));
    } else if req.force_finalize {
        contents.push(json!({
            "role": "user",
            "parts": [{ "text": "請根據以上所有討論內容，立即收斂並產出最終的 suggestedTask（readyToAdd=true）。" }]
        }));
    }

    let endpoint = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );

    let body = json!({
        "systemInstruction": {
            "parts": [{ "text": system_prompt }]
        },
        "contents": contents,
        "generationConfig": {
            "temperature": 0.4,
            "responseMimeType": "application/json"
        }
    });

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return guided_local_grill(
                &req,
                antigravity_prompt,
                Some(format!("建立 HTTP 用戶端失敗，已切換為本機引導模式：{e}")),
            );
        }
    };

    let resp = match client
        .post(&endpoint)
        .header("x-goog-api-key", api_key)
        .json(&body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return guided_local_grill(
                &req,
                antigravity_prompt,
                Some(format!("連線 Gemini API 失敗，已自動切換為本機引導模式：{e}")),
            );
        }
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        let short_err: String = err_txt.chars().take(180).collect();
        return guided_local_grill(
            &req,
            antigravity_prompt,
            Some(format!(
                "Gemini API 回傳 HTTP {status}，已自動切換為本機引導模式：{short_err}"
            )),
        );
    }

    let Ok(payload) = resp.json::<Value>().await else {
        return guided_local_grill(
            &req,
            antigravity_prompt,
            Some("無法解析 Gemini API 回應，已切換為本機引導模式".to_string()),
        );
    };

    let raw_text = payload
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    if raw_text.is_empty() {
        return guided_local_grill(
            &req,
            antigravity_prompt,
            Some("Gemini 回傳空內容，已切換為本機引導模式".to_string()),
        );
    }

    // 嘗試解析 JSON（若模型外層有 ```json 則先剝除）
    let cleaned_json = raw_text
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GeminiGrillJson {
        reply: String,
        #[serde(default)]
        ready_to_add: bool,
        #[serde(default)]
        suggested_task: Option<SuggestedWorkTask>,
    }

    match serde_json::from_str::<GeminiGrillJson>(cleaned_json) {
        Ok(parsed) => GrillWorkTaskResponse {
            mode: "gemini_api".to_string(),
            model,
            reply: parsed.reply,
            ready_to_add: parsed.ready_to_add || parsed.suggested_task.is_some(),
            question_round: user_round,
            suggested_task: parsed.suggested_task,
            antigravity_prompt,
            warning: None,
        },
        Err(_) => GrillWorkTaskResponse {
            mode: "gemini_api".to_string(),
            model,
            reply: raw_text.to_string(),
            ready_to_add: false,
            question_round: user_round,
            suggested_task: None,
            antigravity_prompt,
            warning: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn calendar_upsert_food_objects_routines_work_and_legacy_compat() {
        let dir = tempdir().unwrap();

        // 1. 測試新版食物物件陣列 + 固定任務 + 工作清單
        let r1 = upsert_day_record(
            dir.path(),
            "2026-12-01",
            UpsertDayRecordRequest {
                breakfast: MealEntry {
                    items: vec![
                        FoodItem {
                            id: "f1".to_string(),
                            name: "燕麥片".to_string(),
                            calories: Some(180),
                            note: Some("無糖".to_string()),
                        },
                        FoodItem {
                            id: "f2".to_string(),
                            name: "無糖豆漿".to_string(),
                            calories: Some(140),
                            note: None,
                        },
                    ],
                    time: Some("08:15".to_string()),
                    ..Default::default()
                },
                lunch: MealEntry {
                    items: vec![FoodItem {
                        id: "f3".to_string(),
                        name: "雞胸肉沙拉".to_string(),
                        calories: Some(540),
                        note: None,
                    }],
                    time: Some("12:30".to_string()),
                    ..Default::default()
                },
                dinner: MealEntry {
                    items: vec![FoodItem {
                        id: "f4".to_string(),
                        name: "鮭魚便當".to_string(),
                        calories: Some(610),
                        note: None,
                    }],
                    time: Some("19:00".to_string()),
                    ..Default::default()
                },
                snack: Some("黑咖啡".to_string()),
                weight_kg: Some(65.4),
                note: "精神不錯".to_string(),
                routine_tasks: vec![
                    RoutineTaskItem {
                        id: "rt-1".to_string(),
                        template_id: Some("routine-water".to_string()),
                        title: "喝水達標".to_string(),
                        category: Some("健康".to_string()),
                        done: true,
                    },
                    RoutineTaskItem {
                        id: "rt-2".to_string(),
                        template_id: Some("routine-exercise".to_string()),
                        title: "運動 20 分鐘".to_string(),
                        category: Some("健康".to_string()),
                        done: false,
                    },
                ],
                work_tasks: vec![WorkTaskItem {
                    id: "wk-1".to_string(),
                    title: "重構月曆 API".to_string(),
                    done: true,
                    priority: "high".to_string(),
                    estimated_minutes: Some(90),
                    definition_of_done: "單元測試全綠".to_string(),
                    subtasks: vec![WorkSubtask {
                        id: "s1".to_string(),
                        title: "撰寫 FoodItem 結構".to_string(),
                        done: true,
                    }],
                    grill_summary: Some("已確認向後相容與 kcal 加總".to_string()),
                    grill_transcript: vec![],
                    jira_key: Some("NINA-101".to_string()),
                    created_at: String::new(),
                }],
            },
        )
        .unwrap();
        assert_eq!(r1.weight_kg, Some(65.4));
        assert_eq!(r1.breakfast.items.len(), 2);
        assert_eq!(r1.breakfast.total_calories(), 320);
        assert_eq!(r1.total_calories(), 1470);

        // 2. 測試舊版 content/calories 格式自動轉換成 FoodItem object
        let r2 = upsert_day_record(
            dir.path(),
            "2026-12-05",
            UpsertDayRecordRequest {
                breakfast: MealEntry {
                    content: "全麥吐司".to_string(),
                    calories: Some(250),
                    time: None,
                    items: vec![],
                },
                weight_kg: Some(64.8),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r2.breakfast.items.len(), 1);
        assert_eq!(r2.breakfast.items[0].name, "全麥吐司");
        assert_eq!(r2.breakfast.items[0].calories, Some(250));

        let month = get_month_records(dir.path(), Some("2026-12")).unwrap();
        assert_eq!(month.summary.recorded_days, 2);
        assert_eq!(month.summary.weight_days, 2);
        assert_eq!(month.summary.complete_meal_days, 1);
        assert_eq!(month.summary.avg_weight_kg, Some(65.1));
        assert_eq!(month.summary.weight_delta_kg, Some(-0.6));
        assert_eq!(month.summary.routine_completed, 1);
        assert_eq!(month.summary.routine_total, 2);
        assert_eq!(month.summary.routine_completion_rate, Some(50.0));
        assert_eq!(month.summary.work_completed, 1);
        assert_eq!(month.summary.work_total, 1);
        assert_eq!(month.summary.work_completion_rate, Some(100.0));
        assert_eq!(month.weight_series.len(), 2);
        assert!(!month.routine_templates.is_empty());

        // 3. 測試固定任務模板更新
        let updated_tpls = update_routine_templates(
            dir.path(),
            vec![RoutineTemplate {
                id: "r-custom".to_string(),
                title: "每日英文閱讀".to_string(),
                category: Some("學習".to_string()),
                enabled: true,
            }],
        )
        .unwrap();
        assert_eq!(updated_tpls.len(), 1);

        assert!(delete_day_record(dir.path(), "2026-12-05").unwrap());
        let after = get_month_records(dir.path(), Some("2026-12")).unwrap();
        assert_eq!(after.summary.recorded_days, 1);
    }

    #[tokio::test]
    async fn guided_local_grill_produces_structured_task() {
        let dir = tempdir().unwrap();
        let req = GrillWorkTaskRequest {
            date: "2026-12-02".to_string(),
            existing_work_titles: vec!["完成日報".to_string()],
            messages: vec![
                GrillMessage {
                    role: "user".to_string(),
                    content: "整理 PROJ-42 的 API 規格文件".to_string(),
                    timestamp: None,
                },
                GrillMessage {
                    role: "user".to_string(),
                    content: "完成 Markdown 規格並提交 PR 給後端團隊 review".to_string(),
                    timestamp: None,
                },
                GrillMessage {
                    role: "user".to_string(),
                    content: "緊急，大約 2 小時，需要確認認證欄位".to_string(),
                    timestamp: None,
                },
                GrillMessage {
                    role: "user".to_string(),
                    content: "1. 盤點既有 API\n2. 補齊錯誤碼範例\n3. 發 PR".to_string(),
                    timestamp: None,
                },
            ],
            force_finalize: false,
            api_key: None,
            model: None,
        };
        let resp = run_gemini_grill(dir.path(), req).await;
        assert!(resp.ready_to_add);
        let task = resp.suggested_task.unwrap();
        assert_eq!(task.priority, "high");
        assert_eq!(task.estimated_minutes, Some(120));
        assert_eq!(task.jira_key.as_deref(), Some("PROJ-42"));
        assert_eq!(task.subtasks.len(), 3);
    }
}
