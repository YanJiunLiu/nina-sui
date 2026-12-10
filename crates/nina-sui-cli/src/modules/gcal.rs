use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::calendar::{
    list_all_daily_records, mark_daily_records_gcal_synced, DailyRecord, MealEntry,
};

pub const CAT_NINA_BASIC: &str = "nina-basic";
pub const CAT_NINA_ROUTINE: &str = "nina-routine";
pub const CAT_NINA_WORK: &str = "nina-work";
pub const COLOR_NINA_ROUTINE: &str = "#2563eb";
pub const COLOR_NINA_WORK: &str = "#dc2626";

static GCAL_STORE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn gcal_lock() -> &'static Mutex<()> {
    GCAL_STORE_LOCK.get_or_init(|| Mutex::new(()))
}

fn default_true() -> bool {
    true
}

fn default_manual_source() -> String {
    "manual".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GCalCategory {
    pub id: String,
    pub summary: String,
    pub color: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub ics_url: Option<String>,
    #[serde(default)]
    pub remote_calendar_id: Option<String>,
    /// "basic" | "routine" | "work" | "general"
    #[serde(default = "default_general_role")]
    pub role: String,
}

fn default_general_role() -> String {
    "general".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GCalEvent {
    pub id: String,
    pub calendar_id: String,
    pub summary: String,
    /// YYYY-MM-DD
    pub date: String,
    #[serde(default)]
    pub end_date: Option<String>,
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub end_time: Option<String>,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// "manual" | "gcal_plugin" | "ics"
    #[serde(default = "default_manual_source")]
    pub source: String,
    #[serde(default)]
    pub html_link: Option<String>,
    #[serde(default)]
    pub remote_event_id: Option<String>,
    #[serde(default)]
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GCalStoreData {
    #[serde(default)]
    categories: Vec<GCalCategory>,
    #[serde(default)]
    categories_initialized: bool,
    #[serde(default)]
    deleted_category_ids: Vec<String>,
    #[serde(default)]
    events: Vec<GCalEvent>,
    #[serde(default)]
    last_synced_at: Option<String>,
    #[serde(default)]
    synced_account: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GCalPendingDaySync {
    pub date: String,
    pub target_calendar_name: String,
    pub category_id: String,
    pub summary: String,
    pub description: String,
    pub all_day: bool,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GCalPendingSyncBundle {
    pub month: String,
    pub pending_day_count: usize,
    pub pending_event_count: usize,
    pub categories: Vec<GCalCategory>,
    pub pending_daily_events: Vec<GCalPendingDaySync>,
    pub pending_custom_events: Vec<GCalEvent>,
    pub antigravity_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GCalMonthResponse {
    pub month: String,
    pub categories: Vec<GCalCategory>,
    pub events: Vec<GCalEvent>,
    pub last_synced_at: Option<String>,
    pub synced_account: Option<String>,
    pub pending_sync_count: usize,
    pub antigravity_prompt: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertGCalCategoryRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub summary: String,
    #[serde(default = "default_blue")]
    pub color: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub ics_url: Option<String>,
    #[serde(default)]
    pub remote_calendar_id: Option<String>,
}

fn default_blue() -> String {
    "#1a73e8".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGCalEventRequest {
    pub calendar_id: String,
    pub summary: String,
    pub date: String,
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub end_time: Option<String>,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRemoteGCalSyncRequest {
    #[serde(default)]
    pub month: Option<String>,
    #[serde(default)]
    pub synced_account: Option<String>,
    #[serde(default)]
    pub categories: Vec<GCalCategory>,
    #[serde(default)]
    pub events: Vec<GCalEvent>,
    #[serde(default)]
    pub synced_dates: Vec<String>,
    #[serde(default)]
    pub replace_remote_events_for_month: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRemoteGCalSyncResult {
    pub ok: bool,
    pub categories_count: usize,
    pub events_stored: usize,
    pub marked_dates: usize,
    pub last_synced_at: String,
}

pub fn gcal_store_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("gcal_store.json")
}

pub fn default_gcal_categories() -> Vec<GCalCategory> {
    vec![
        GCalCategory {
            id: "primary".to_string(),
            summary: "主要日曆".to_string(),
            color: "#1a73e8".to_string(),
            primary: true,
            visible: true,
            ics_url: None,
            remote_calendar_id: Some("primary".to_string()),
            role: "general".to_string(),
        },
        GCalCategory {
            id: CAT_NINA_ROUTINE.to_string(),
            summary: "nina-sui · 固定任務".to_string(),
            color: COLOR_NINA_ROUTINE.to_string(),
            primary: false,
            visible: true,
            ics_url: None,
            remote_calendar_id: None,
            role: "routine".to_string(),
        },
        GCalCategory {
            id: CAT_NINA_WORK.to_string(),
            summary: "nina-sui · 工作清單".to_string(),
            color: COLOR_NINA_WORK.to_string(),
            primary: false,
            visible: true,
            ics_url: None,
            remote_calendar_id: None,
            role: "work".to_string(),
        },
    ]
}

fn is_category_deleted(cat_id: &str, remote_id: Option<&str>, deleted_ids: &[String]) -> bool {
    if cat_id == "primary" {
        return false;
    }
    deleted_ids.iter().any(|d| {
        d == cat_id || remote_id.map(|rid| rid == d).unwrap_or(false)
    })
}

fn enforce_fixed_category_colors(cats: &mut [GCalCategory]) {
    for c in cats.iter_mut() {
        if c.id == CAT_NINA_ROUTINE || c.role == "routine" || c.summary == "nina-sui · 固定任務" {
            c.color = COLOR_NINA_ROUTINE.to_string();
            c.role = "routine".to_string();
        } else if c.id == CAT_NINA_WORK || c.role == "work" || c.summary == "nina-sui · 工作清單" {
            c.color = COLOR_NINA_WORK.to_string();
            c.role = "work".to_string();
        }
    }
}

/// 辨識是否為 nina-sui 自動建立的單日固定任務／工作清單事件，回傳 (role, date)
pub fn detect_nina_daily_role(ev: &GCalEvent) -> Option<(&'static str, String)> {
    let date = ev.date.trim();
    if date.len() != 10 {
        return None;
    }
    if ev.id == format!("nina-routine-{date}") {
        return Some(("routine", date.to_string()));
    }
    if ev.id == format!("nina-work-{date}") {
        return Some(("work", date.to_string()));
    }
    if let Some(desc) = ev.description.as_deref() {
        if desc.contains(&format!("[nina-sui:routine:{date}]")) || desc.contains("[nina-sui:routine:") {
            return Some(("routine", date.to_string()));
        }
        if desc.contains(&format!("[nina-sui:work:{date}]")) || desc.contains("[nina-sui:work:") {
            return Some(("work", date.to_string()));
        }
    }
    if ev.calendar_id == CAT_NINA_ROUTINE && ev.summary.trim().starts_with("固定任務") {
        return Some(("routine", date.to_string()));
    }
    if ev.calendar_id == CAT_NINA_WORK && ev.summary.trim().starts_with("工作清單") {
        return Some(("work", date.to_string()));
    }
    None
}

/// 嚴格去重同日期同類型的 `nina-sui · 固定任務` 與 `nina-sui · 工作清單` 事件，並修正固定標籤歸屬
pub fn dedupe_nina_daily_events(events: &mut Vec<GCalEvent>) {
    let mut seen: HashMap<(&'static str, String), usize> = HashMap::new();
    let mut out: Vec<GCalEvent> = Vec::with_capacity(events.len());
    for mut ev in events.drain(..) {
        if let Some((role, date)) = detect_nina_daily_role(&ev) {
            let canonical_id = format!("nina-{role}-{date}");
            let canonical_cat = if role == "routine" {
                CAT_NINA_ROUTINE
            } else {
                CAT_NINA_WORK
            };
            ev.id = canonical_id;
            ev.calendar_id = canonical_cat.to_string();
            let key = (role, date);
            if let Some(&pos) = seen.get(&key) {
                let target = &mut out[pos];
                // 優先保留已綁定的遠端 event id / html_link，並以較新內容覆蓋
                if target.remote_event_id.is_none() && ev.remote_event_id.is_some() {
                    target.remote_event_id = ev.remote_event_id.take();
                }
                if target.html_link.is_none() && ev.html_link.is_some() {
                    target.html_link = ev.html_link.take();
                }
                // 若後來這筆為 nina_auto（剛勾選更新），覆蓋 summary 與 description
                if ev.source == "nina_auto" || target.source != "nina_auto" {
                    target.summary = ev.summary;
                    target.description = ev.description;
                    target.synced = target.synced && ev.synced;
                }
            } else {
                seen.insert(key, out.len());
                out.push(ev);
            }
        } else {
            out.push(ev);
        }
    }
    *events = out;
}

fn ensure_dedicated_categories(cats: &mut Vec<GCalCategory>, deleted_ids: &[String]) {
    for def in default_gcal_categories() {
        if is_category_deleted(&def.id, def.remote_calendar_id.as_deref(), deleted_ids) {
            continue;
        }
        if !cats.iter().any(|c| c.id == def.id || c.summary == def.summary) {
            cats.push(def);
        }
    }
    enforce_fixed_category_colors(cats);
}

fn load_store(repo_root: &Path) -> GCalStoreData {
    let path = gcal_store_path(repo_root);
    let mut store = if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<GCalStoreData>(&raw).ok())
            .unwrap_or_default()
    } else {
        GCalStoreData::default()
    };

    if !store.categories_initialized && store.categories.is_empty() {
        store.categories = default_gcal_categories();
        store.categories_initialized = true;
    } else {
        // 清理歷史殘留中已被列入 deleted_category_ids 的分類與事件
        let deleted = store.deleted_category_ids.clone();
        if !deleted.is_empty() {
            store.categories.retain(|c| {
                !is_category_deleted(&c.id, c.remote_calendar_id.as_deref(), &deleted)
            });
            store
                .events
                .retain(|e| !is_category_deleted(&e.calendar_id, None, &deleted));
        }
        ensure_dedicated_categories(&mut store.categories, &store.deleted_category_ids);
    }
    dedupe_nina_daily_events(&mut store.events);
    store
}

fn save_store(repo_root: &Path, data: &GCalStoreData) -> Result<(), String> {
    let path = gcal_store_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(data).map_err(|e| format!("序列化失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("寫入失敗：{e}"))
}

fn normalize_month(month: Option<&str>) -> String {
    if let Some(m) = month.map(str::trim).filter(|s| !s.is_empty()) {
        if NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").is_ok() {
            return m.to_string();
        }
    }
    Utc::now().format("%Y-%m").to_string()
}

fn format_meal_summary(label: &str, meal: &MealEntry) -> Option<String> {
    if meal.items.is_empty() {
        return None;
    }
    let parts: Vec<String> = meal
        .items
        .iter()
        .map(|f| match f.calories {
            Some(c) => format!("{} ({c} kcal)", f.name),
            None => f.name.clone(),
        })
        .collect();
    Some(format!("{label}（{} kcal）：{}", meal.total_calories(), parts.join("、")))
}

/// 即時於本地月曆建立／更新單日的 `nina-sui · 固定任務` 與 `nina-sui · 工作清單` 兩筆事件（固定 ID 鎖定去重，不重複產生）
pub fn upsert_nina_daily_gcal_events(repo_root: &Path, rec: &DailyRecord) {
    let _guard = gcal_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_store(repo_root);
    let date = rec.date.trim().to_string();
    if date.len() != 10 {
        return;
    }

    let routine_id = format!("nina-routine-{date}");
    let work_id = format!("nina-work-{date}");

    // 1. nina-sui · 固定任務
    if !rec.routine_tasks.is_empty()
        && !is_category_deleted(CAT_NINA_ROUTINE, None, &store.deleted_category_ids)
    {
        let done = rec.routine_tasks.iter().filter(|t| t.done).count();
        let total = rec.routine_tasks.len();
        let pct = ((done as f64 / total as f64) * 100.0).round() as u32;
        let lines: Vec<String> = rec
            .routine_tasks
            .iter()
            .map(|t| format!("- [{}] {}", if t.done { "x" } else { " " }, t.title))
            .collect();
        let summary = format!("固定任務 {done}/{total} ({pct}%)");
        let description = Some(format!("[nina-sui:routine:{date}]\n{}", lines.join("\n")));

        let mut preserved_remote_id: Option<String> = None;
        let mut preserved_html_link: Option<String> = None;
        store.events.retain(|e| {
            if matches!(detect_nina_daily_role(e), Some(("routine", ref d)) if d == &date) {
                if preserved_remote_id.is_none() && e.remote_event_id.is_some() {
                    preserved_remote_id = e.remote_event_id.clone();
                }
                if preserved_html_link.is_none() && e.html_link.is_some() {
                    preserved_html_link = e.html_link.clone();
                }
                false
            } else {
                true
            }
        });
        store.events.push(GCalEvent {
            id: routine_id,
            calendar_id: CAT_NINA_ROUTINE.to_string(),
            summary,
            date: date.clone(),
            end_date: None,
            start_time: None,
            end_time: None,
            all_day: true,
            location: None,
            description,
            source: "nina_auto".to_string(),
            html_link: preserved_html_link,
            remote_event_id: preserved_remote_id,
            synced: false,
        });
    } else {
        store.events.retain(|e| {
            !matches!(detect_nina_daily_role(e), Some(("routine", ref d)) if d == &date)
        });
    }

    // 2. nina-sui · 工作清單
    if !rec.work_tasks.is_empty()
        && !is_category_deleted(CAT_NINA_WORK, None, &store.deleted_category_ids)
    {
        let done = rec.work_tasks.iter().filter(|w| w.done).count();
        let total = rec.work_tasks.len();
        let pct = ((done as f64 / total as f64) * 100.0).round() as u32;
        let lines: Vec<String> = rec
            .work_tasks
            .iter()
            .map(|w| {
                let st = w.jira_status.as_deref().unwrap_or(if w.done { "Done" } else { "In Progress" });
                format!("- [{}] {} ({st})", if w.done { "x" } else { " " }, w.title)
            })
            .collect();
        let summary = format!("工作清單 {done}/{total} ({pct}%)");
        let description = Some(format!("[nina-sui:work:{date}]\n{}", lines.join("\n")));

        let mut preserved_remote_id: Option<String> = None;
        let mut preserved_html_link: Option<String> = None;
        store.events.retain(|e| {
            if matches!(detect_nina_daily_role(e), Some(("work", ref d)) if d == &date) {
                if preserved_remote_id.is_none() && e.remote_event_id.is_some() {
                    preserved_remote_id = e.remote_event_id.clone();
                }
                if preserved_html_link.is_none() && e.html_link.is_some() {
                    preserved_html_link = e.html_link.clone();
                }
                false
            } else {
                true
            }
        });
        store.events.push(GCalEvent {
            id: work_id,
            calendar_id: CAT_NINA_WORK.to_string(),
            summary,
            date: date.clone(),
            end_date: None,
            start_time: None,
            end_time: None,
            all_day: true,
            location: None,
            description,
            source: "nina_auto".to_string(),
            html_link: preserved_html_link,
            remote_event_id: preserved_remote_id,
            synced: false,
        });
    } else {
        store.events.retain(|e| {
            !matches!(detect_nina_daily_role(e), Some(("work", ref d)) if d == &date)
        });
    }

    dedupe_nina_daily_events(&mut store.events);
    let _ = save_store(repo_root, &store);
}

fn daily_record_to_gcal_events(rec: &DailyRecord) -> Vec<GCalPendingDaySync> {
    let mut out = Vec::new();

    // 1. nina-sui · 基本資訊（體重 + 三餐物件與 kcal）
    let mut basic_lines = Vec::new();
    if let Some(w) = rec.weight_kg {
        basic_lines.push(format!("體重：{w:.1} kg"));
    }
    let total_kcal = rec.total_calories();
    if total_kcal > 0 {
        basic_lines.push(format!("三餐合計：{total_kcal} kcal"));
    }
    if let Some(b) = format_meal_summary("早餐", &rec.breakfast) {
        basic_lines.push(b);
    }
    if let Some(l) = format_meal_summary("午餐", &rec.lunch) {
        basic_lines.push(l);
    }
    if let Some(d) = format_meal_summary("晚餐", &rec.dinner) {
        basic_lines.push(d);
    }
    if !basic_lines.is_empty() {
        let mut title_parts = Vec::new();
        if let Some(w) = rec.weight_kg {
            title_parts.push(format!("{w:.1} kg"));
        }
        if total_kcal > 0 {
            title_parts.push(format!("{total_kcal} kcal"));
        }
        let summary = if title_parts.is_empty() {
            "每日基本資訊".to_string()
        } else {
            format!("飲食與體重：{}", title_parts.join(" · "))
        };
        out.push(GCalPendingDaySync {
            date: rec.date.clone(),
            target_calendar_name: "nina-sui · 基本資訊".to_string(),
            category_id: CAT_NINA_BASIC.to_string(),
            summary,
            description: format!("[nina-sui:basic:{}]\n{}", rec.date, basic_lines.join("\n")),
            all_day: true,
            start_time: None,
            end_time: None,
        });
    }

    // 2. nina-sui · 固定任務
    if !rec.routine_tasks.is_empty() {
        let done = rec.routine_tasks.iter().filter(|t| t.done).count();
        let total = rec.routine_tasks.len();
        let pct = ((done as f64 / total as f64) * 100.0).round() as u32;
        let lines: Vec<String> = rec
            .routine_tasks
            .iter()
            .map(|t| format!("- [{}] {}", if t.done { "x" } else { " " }, t.title))
            .collect();
        out.push(GCalPendingDaySync {
            date: rec.date.clone(),
            target_calendar_name: "nina-sui · 固定任務".to_string(),
            category_id: CAT_NINA_ROUTINE.to_string(),
            summary: format!("固定任務 {done}/{total} ({pct}%)"),
            description: format!("[nina-sui:routine:{}]\n{}", rec.date, lines.join("\n")),
            all_day: true,
            start_time: None,
            end_time: None,
        });
    }

    // 3. nina-sui · 工作清單
    if !rec.work_tasks.is_empty() {
        let done = rec.work_tasks.iter().filter(|w| w.done).count();
        let total = rec.work_tasks.len();
        let pct = ((done as f64 / total as f64) * 100.0).round() as u32;
        let lines: Vec<String> = rec
            .work_tasks
            .iter()
            .map(|w| {
                let jira = w
                    .jira_key
                    .as_deref()
                    .map(|k| format!("[{k}] "))
                    .unwrap_or_default();
                let dod = if w.definition_of_done.is_empty() {
                    String::new()
                } else {
                    format!("（DoD：{}）", w.definition_of_done)
                };
                format!(
                    "- [{}] {jira}{}{dod}",
                    if w.done { "x" } else { " " },
                    w.title
                )
            })
            .collect();
        out.push(GCalPendingDaySync {
            date: rec.date.clone(),
            target_calendar_name: "nina-sui · 工作清單".to_string(),
            category_id: CAT_NINA_WORK.to_string(),
            summary: format!("工作清單 {done}/{total} ({pct}%)"),
            description: format!("[nina-sui:work:{}]\n{}", rec.date, lines.join("\n")),
            all_day: true,
            start_time: None,
            end_time: None,
        });
    }

    out
}

pub fn build_pending_calendar_sync(
    repo_root: &Path,
    month: Option<&str>,
) -> GCalPendingSyncBundle {
    let month_key = normalize_month(month);
    let store = load_store(repo_root);
    let prefix = format!("{month_key}-");

    let all_records: BTreeMap<String, DailyRecord> = list_all_daily_records(repo_root);
    let mut pending_daily_events = Vec::new();
    let mut pending_days = 0usize;

    for (date, rec) in &all_records {
        if !date.starts_with(&prefix) {
            continue;
        }
        if rec.gcal_synced_at.is_none() {
            let mapped = daily_record_to_gcal_events(rec);
            if !mapped.is_empty() {
                pending_days += 1;
                pending_daily_events.extend(mapped);
            }
        }
    }

    let pending_custom_events: Vec<GCalEvent> = store
        .events
        .iter()
        .filter(|e| e.date.starts_with(&prefix) && !e.synced && e.source == "manual")
        .cloned()
        .collect();

    let pending_event_count = pending_daily_events.len() + pending_custom_events.len();
    let antigravity_prompt = format!(
        "請使用 nina-sui MCP 工具（nina_calendar_get_pending / nina_calendar_apply_remote）搭配官方 Google Calendar 外掛，雙向同步 {month_key} 的 Google 月曆分類與行程（含 nina-sui · 基本資訊、nina-sui · 固定任務、nina-sui · 工作清單，目前待同步 {pending_event_count} 筆）。"
    );

    GCalPendingSyncBundle {
        month: month_key,
        pending_day_count: pending_days,
        pending_event_count,
        categories: store.categories,
        pending_daily_events,
        pending_custom_events,
        antigravity_prompt,
    }
}

pub fn get_gcal_month(repo_root: &Path, month: Option<&str>) -> GCalMonthResponse {
    let month_key = normalize_month(month);
    let store = load_store(repo_root);
    let pending = build_pending_calendar_sync(repo_root, Some(&month_key));
    let prefix = format!("{month_key}-");

    let mut events: Vec<GCalEvent> = store
        .events
        .into_iter()
        .filter(|e| e.date.starts_with(&prefix))
        .collect();
    events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.start_time.cmp(&b.start_time))
            .then_with(|| a.summary.cmp(&b.summary))
    });

    GCalMonthResponse {
        month: month_key,
        categories: store.categories,
        events,
        last_synced_at: store.last_synced_at,
        synced_account: store.synced_account,
        pending_sync_count: pending.pending_event_count,
        antigravity_prompt: pending.antigravity_prompt,
    }
}

pub fn upsert_gcal_category(
    repo_root: &Path,
    req: UpsertGCalCategoryRequest,
) -> Result<Vec<GCalCategory>, String> {
    let summary = req.summary.trim().to_string();
    if summary.is_empty() {
        return Err("日曆分類名稱不可為空".to_string());
    }
    let mut store = load_store(repo_root);
    let ics_url = req
        .ics_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let remote_id = req
        .remote_calendar_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if let Some(id) = req.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(existing) = store.categories.iter_mut().find(|c| c.id == id) {
            existing.summary = summary;
            existing.color = req.color.trim().to_string();
            existing.visible = req.visible;
            existing.ics_url = ics_url;
            existing.remote_calendar_id = remote_id;
        } else {
            store.categories.push(GCalCategory {
                id: id.to_string(),
                summary,
                color: req.color.trim().to_string(),
                primary: false,
                visible: req.visible,
                ics_url,
                remote_calendar_id: remote_id,
                role: "general".to_string(),
            });
        }
    } else {
        let new_id = format!("gcal-cat-{}", Utc::now().timestamp_millis());
        store.categories.push(GCalCategory {
            id: new_id,
            summary,
            color: req.color.trim().to_string(),
            primary: false,
            visible: req.visible,
            ics_url,
            remote_calendar_id: remote_id,
            role: "general".to_string(),
        });
    }
    store.deleted_category_ids.retain(|d| {
        req.id
            .as_deref()
            .map(|id| id != d)
            .unwrap_or(true)
    });
    store.categories_initialized = true;
    save_store(repo_root, &store)?;
    Ok(store.categories)
}

pub fn delete_gcal_category(repo_root: &Path, cat_id: &str) -> Result<Vec<GCalCategory>, String> {
    let mut store = load_store(repo_root);
    if cat_id == "primary" {
        return Err("主要日曆（primary）不可刪除".to_string());
    }
    let remote_id_to_block = store
        .categories
        .iter()
        .find(|c| c.id == cat_id)
        .and_then(|c| c.remote_calendar_id.clone());

    store.categories.retain(|c| c.id != cat_id);
    store.events.retain(|e| {
        e.calendar_id != cat_id
            && remote_id_to_block
                .as_deref()
                .map(|rid| e.calendar_id != rid)
                .unwrap_or(true)
    });
    if !store.deleted_category_ids.iter().any(|d| d == cat_id) {
        store.deleted_category_ids.push(cat_id.to_string());
    }
    if let Some(rid) = remote_id_to_block {
        if !rid.is_empty() && !store.deleted_category_ids.iter().any(|d| d == &rid) {
            store.deleted_category_ids.push(rid);
        }
    }
    save_store(repo_root, &store)?;
    Ok(store.categories)
}

pub fn create_gcal_event(
    repo_root: &Path,
    req: CreateGCalEventRequest,
) -> Result<GCalEvent, String> {
    let summary = req.summary.trim().to_string();
    if summary.is_empty() {
        return Err("行程名稱不可為空".to_string());
    }
    NaiveDate::parse_from_str(req.date.trim(), "%Y-%m-%d")
        .map_err(|_| format!("日期格式錯誤：{}", req.date))?;

    let mut store = load_store(repo_root);
    let cat_exists = store.categories.iter().any(|c| c.id == req.calendar_id);
    let calendar_id = if cat_exists {
        req.calendar_id
    } else {
        "primary".to_string()
    };

    let event = GCalEvent {
        id: format!("gev-{}", Utc::now().timestamp_millis()),
        calendar_id,
        summary,
        date: req.date.trim().to_string(),
        end_date: None,
        start_time: req
            .start_time
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        end_time: req
            .end_time
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        all_day: req.all_day
            || req
                .start_time
                .as_deref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true),
        location: req
            .location
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        description: req
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        source: "manual".to_string(),
        html_link: None,
        remote_event_id: None,
        synced: false,
    };

    store.events.push(event.clone());
    save_store(repo_root, &store)?;
    Ok(event)
}

pub fn delete_gcal_event(repo_root: &Path, event_id: &str) -> Result<bool, String> {
    let mut store = load_store(repo_root);
    let before = store.events.len();
    store.events.retain(|e| e.id != event_id);
    let deleted = store.events.len() < before;
    if deleted {
        save_store(repo_root, &store)?;
    }
    Ok(deleted)
}

/// 供 Antigravity Gemini（透過 MCP Tool `nina_calendar_apply_remote`）將 Google Calendar 分類與行程寫回 nina-sui
pub fn apply_remote_calendar_sync(
    repo_root: &Path,
    req: ApplyRemoteGCalSyncRequest,
) -> Result<ApplyRemoteGCalSyncResult, String> {
    let _guard = gcal_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_store(repo_root);
    let month_key = normalize_month(req.month.as_deref());

    // 合併遠端 Google Calendar 分類清單（嚴格略過使用者已刪除的標籤）
    for incoming in req.categories {
        if is_category_deleted(
            &incoming.id,
            incoming.remote_calendar_id.as_deref(),
            &store.deleted_category_ids,
        ) {
            continue;
        }
        if let Some(ex) = store.categories.iter_mut().find(|c| {
            c.id == incoming.id
                || (incoming.remote_calendar_id.is_some()
                    && c.remote_calendar_id == incoming.remote_calendar_id)
                || c.summary == incoming.summary
        }) {
            ex.summary = incoming.summary;
            if !incoming.color.trim().is_empty() {
                ex.color = incoming.color;
            }
            if incoming.remote_calendar_id.is_some() {
                ex.remote_calendar_id = incoming.remote_calendar_id;
            }
            ex.primary = ex.primary || incoming.primary;
        } else {
            store.categories.push(incoming);
        }
    }
    ensure_dedicated_categories(&mut store.categories, &store.deleted_category_ids);

    // 若指定取代當月遠端事件，先移除舊的 gcal_plugin 紀錄
    if req.replace_remote_events_for_month {
        let prefix = format!("{month_key}-");
        store
            .events
            .retain(|e| !(e.source == "gcal_plugin" && e.date.starts_with(&prefix)));
    }

    // 合併事件（依 id、remote_event_id 或 [nina-sui:routine/work:date] 標記去重，避免本地自動事件與遠端重複）
    let mut existing_idx: HashMap<String, usize> = HashMap::new();
    for (idx, ev) in store.events.iter().enumerate() {
        existing_idx.insert(ev.id.clone(), idx);
        if let Some(ref rid) = ev.remote_event_id {
            existing_idx.insert(rid.clone(), idx);
        }
        if let Some(ref desc) = ev.description {
            for role in ["routine", "work"] {
                let tag = format!("[nina-sui:{role}:{}]", ev.date);
                if desc.contains(&tag) {
                    existing_idx.insert(tag, idx);
                }
            }
        }
    }

    let mut events_stored = 0usize;
    for mut ev in req.events {
        if is_category_deleted(&ev.calendar_id, None, &store.deleted_category_ids) {
            continue;
        }
        if ev.source.trim().is_empty() {
            ev.source = "gcal_plugin".to_string();
        }
        ev.synced = true;
        let nina_tag_key = ev.description.as_deref().and_then(|desc| {
            for role in ["routine", "work"] {
                let tag = format!("[nina-sui:{role}:{}]", ev.date);
                if desc.contains(&tag) {
                    return Some(tag);
                }
            }
            None
        });
        let match_pos = existing_idx
            .get(&ev.id)
            .copied()
            .or_else(|| {
                ev.remote_event_id
                    .as_ref()
                    .and_then(|rid| existing_idx.get(rid).copied())
            })
            .or_else(|| nina_tag_key.as_ref().and_then(|t| existing_idx.get(t).copied()));
        if let Some(pos) = match_pos {
            store.events[pos] = ev;
        } else {
            let new_idx = store.events.len();
            existing_idx.insert(ev.id.clone(), new_idx);
            if let Some(ref rid) = ev.remote_event_id {
                existing_idx.insert(rid.clone(), new_idx);
            }
            store.events.push(ev);
        }
        events_stored += 1;
    }

    // 標記對應日期的本地手動事件與每日紀錄為已同步
    let synced_date_set: std::collections::HashSet<&str> =
        req.synced_dates.iter().map(String::as_str).collect();
    for ev in &mut store.events {
        if synced_date_set.is_empty() || synced_date_set.contains(ev.date.as_str()) {
            if ev.date.starts_with(&month_key) {
                ev.synced = true;
            }
        }
    }

    // 最後再跑一次全域去重，確保同日固定任務／工作清單絕不重複並歸屬正確固定色標籤
    dedupe_nina_daily_events(&mut store.events);
    enforce_fixed_category_colors(&mut store.categories);

    let marked_dates = mark_daily_records_gcal_synced(repo_root, &req.synced_dates)?;

    let now = Utc::now().to_rfc3339();
    store.last_synced_at = Some(now.clone());
    if let Some(acc) = req
        .synced_account
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        store.synced_account = Some(acc.to_string());
    }
    save_store(repo_root, &store)?;

    Ok(ApplyRemoteGCalSyncResult {
        ok: true,
        categories_count: store.categories.len(),
        events_stored,
        marked_dates,
        last_synced_at: now,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{upsert_day_record, FoodItem, MealEntry, RoutineTaskItem, UpsertDayRecordRequest};
    use tempfile::tempdir;

    #[test]
    fn unified_gcal_dedicated_categories_and_remote_sync_roundtrip() {
        let dir = tempdir().unwrap();

        upsert_day_record(
            dir.path(),
            "2026-12-02",
            UpsertDayRecordRequest {
                breakfast: MealEntry {
                    items: vec![FoodItem {
                        id: "f1".to_string(),
                        name: "水煮蛋".to_string(),
                        calories: Some(140),
                        note: None,
                    }],
                    time: Some("08:00".to_string()),
                    ..Default::default()
                },
                weight_kg: Some(64.5),
                routine_tasks: vec![RoutineTaskItem {
                    id: "r1".to_string(),
                    template_id: None,
                    title: "喝水".to_string(),
                    category: None,
                    done: true,
                }],
                ..Default::default()
            },
        )
        .unwrap();

        let pending = build_pending_calendar_sync(dir.path(), Some("2026-12"));
        assert_eq!(pending.pending_day_count, 1);
        assert_eq!(pending.pending_daily_events.len(), 2); // basic + routine
        assert!(pending
            .categories
            .iter()
            .any(|c| c.summary == "nina-sui · 固定任務"));
        assert!(pending
            .categories
            .iter()
            .any(|c| c.summary == "nina-sui · 工作清單"));

        let applied = apply_remote_calendar_sync(
            dir.path(),
            ApplyRemoteGCalSyncRequest {
                month: Some("2026-12".to_string()),
                synced_account: Some("user@gmail.com".to_string()),
                categories: vec![],
                events: vec![GCalEvent {
                    id: "g-ev-1".to_string(),
                    calendar_id: "primary".to_string(),
                    summary: "團隊會議".to_string(),
                    date: "2026-12-02".to_string(),
                    end_date: None,
                    start_time: Some("14:00".to_string()),
                    end_time: Some("15:00".to_string()),
                    all_day: false,
                    location: Some("Meet".to_string()),
                    description: None,
                    source: "gcal_plugin".to_string(),
                    html_link: None,
                    remote_event_id: Some("remote-1".to_string()),
                    synced: true,
                }],
                synced_dates: vec!["2026-12-02".to_string()],
                replace_remote_events_for_month: true,
            },
        )
        .unwrap();
        assert_eq!(applied.marked_dates, 1);
        assert_eq!(applied.events_stored, 1);

        let after = build_pending_calendar_sync(dir.path(), Some("2026-12"));
        assert_eq!(after.pending_day_count, 0);
    }

    #[test]
    fn repeated_toggle_never_duplicates_and_enforces_fixed_blue_red_colors() {
        let dir = tempdir().unwrap();
        let date = "2026-12-10";

        // 模擬遠端先拉回 calendar_id="primary" 且帶有重複 tag 的事件
        apply_remote_calendar_sync(
            dir.path(),
            ApplyRemoteGCalSyncRequest {
                month: Some("2026-12".to_string()),
                synced_account: Some("test@gmail.com".to_string()),
                categories: vec![],
                events: vec![
                    GCalEvent {
                        id: "gcal-dup-1".to_string(),
                        calendar_id: "primary".to_string(),
                        summary: "固定任務 0/1 (0%)".to_string(),
                        date: date.to_string(),
                        end_date: None,
                        start_time: None,
                        end_time: None,
                        all_day: true,
                        location: None,
                        description: Some(format!("[nina-sui:routine:{date}]\n- [ ] 喝水")),
                        source: "gcal_plugin".to_string(),
                        html_link: None,
                        remote_event_id: Some("rem-r-1".to_string()),
                        synced: true,
                    },
                    GCalEvent {
                        id: "gcal-dup-2".to_string(),
                        calendar_id: "primary".to_string(),
                        summary: "固定任務 1/1 (100%)".to_string(),
                        date: date.to_string(),
                        end_date: None,
                        start_time: None,
                        end_time: None,
                        all_day: true,
                        location: None,
                        description: Some(format!("[nina-sui:routine:{date}]\n- [x] 喝水")),
                        source: "gcal_plugin".to_string(),
                        html_link: None,
                        remote_event_id: Some("rem-r-2".to_string()),
                        synced: true,
                    },
                ],
                synced_dates: vec![date.to_string()],
                replace_remote_events_for_month: false,
            },
        )
        .unwrap();

        // 在同一天反覆勾選固定任務與工作清單 6 次
        for step in 0..6 {
            let done = step % 2 == 1;
            upsert_day_record(
                dir.path(),
                date,
                UpsertDayRecordRequest {
                    routine_tasks: vec![RoutineTaskItem {
                        id: "r1".to_string(),
                        template_id: None,
                        title: "喝水".to_string(),
                        category: None,
                        done,
                    }],
                    work_tasks: vec![crate::calendar::WorkTaskItem {
                        id: "wk-1".to_string(),
                        title: "[IEINBUIS-1973] 測試任務".to_string(),
                        done,
                        priority: "medium".to_string(),
                        estimated_minutes: None,
                        definition_of_done: String::new(),
                        subtasks: vec![],
                        grill_summary: None,
                        grill_transcript: vec![],
                        jira_key: Some("IEINBUIS-1973".to_string()),
                        jira_status: Some(if done { "Done" } else { "In Progress" }.to_string()),
                        relations: vec![],
                        created_at: String::new(),
                    }],
                    ..Default::default()
                },
            )
            .unwrap();
        }

        let month = get_gcal_month(dir.path(), Some("2026-12"));
        let routine_evs: Vec<_> = month
            .events
            .iter()
            .filter(|e| e.date == date && e.calendar_id == CAT_NINA_ROUTINE)
            .collect();
        let work_evs: Vec<_> = month
            .events
            .iter()
            .filter(|e| e.date == date && e.calendar_id == CAT_NINA_WORK)
            .collect();
        assert_eq!(routine_evs.len(), 1, "同日固定任務不可重複");
        assert_eq!(work_evs.len(), 1, "同日工作清單不可重複");
        assert_eq!(month.events.iter().filter(|e| e.date == date).count(), 2);

        let routine_cat = month.categories.iter().find(|c| c.id == CAT_NINA_ROUTINE).unwrap();
        let work_cat = month.categories.iter().find(|c| c.id == CAT_NINA_WORK).unwrap();
        assert_eq!(routine_cat.color, COLOR_NINA_ROUTINE);
        assert_eq!(work_cat.color, COLOR_NINA_WORK);
    }
}
