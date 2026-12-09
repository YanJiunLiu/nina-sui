use chrono::{Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn default_auth_mode() -> String {
    "pat".to_string()
}

fn default_jql() -> String {
    "assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC".to_string()
}

fn default_api_version() -> String {
    "2".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraConfig {
    #[serde(default)]
    pub base_url: String,
    /// "pat" | "cookie" | "basic"
    #[serde(default = "default_auth_mode")]
    pub auth_mode: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
    #[serde(default = "default_jql")]
    pub default_jql: String,
    #[serde(default)]
    pub ignore_tls_errors: bool,
    /// Self-hosted Jira Server / Data Center defaults to REST API v2
    #[serde(default = "default_api_version")]
    pub api_version: String,
}

impl Default for JiraConfig {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            auth_mode: default_auth_mode(),
            username: None,
            secret: None,
            default_jql: default_jql(),
            ignore_tls_errors: false,
            api_version: default_api_version(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraConfigPublic {
    pub configured: bool,
    pub base_url: String,
    pub auth_mode: String,
    pub username: Option<String>,
    pub has_secret: bool,
    pub masked_secret: Option<String>,
    pub default_jql: String,
    pub ignore_tls_errors: bool,
    pub api_version: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateJiraConfigRequest {
    pub base_url: String,
    #[serde(default = "default_auth_mode")]
    pub auth_mode: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
    #[serde(default)]
    pub clear_secret: bool,
    #[serde(default)]
    pub default_jql: Option<String>,
    #[serde(default)]
    pub ignore_tls_errors: bool,
    #[serde(default)]
    pub api_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraConnectionTestResult {
    pub ok: bool,
    pub display_name: Option<String>,
    pub email_address: Option<String>,
    pub username: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraCommentItem {
    pub id: String,
    pub author: String,
    pub body: String,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JiraRelatedIssue {
    pub key: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub link_type: String,
}

fn default_subtask_source() -> String {
    "description".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JiraSubtaskItem {
    pub id: String,
    pub title: String,
    pub done: bool,
    #[serde(default = "default_subtask_source")]
    pub source: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JiraPlanSubtask {
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraIssueSummary {
    pub key: String,
    pub summary: String,
    pub status: String,
    pub status_category: String,
    pub priority: String,
    pub issue_type: String,
    pub assignee: Option<String>,
    pub reporter: Option<String>,
    pub labels: Vec<String>,
    pub updated: String,
    pub created: String,
    pub description: String,
    pub comment_count: usize,
    pub browse_url: String,
    #[serde(default)]
    pub related_issues: Vec<JiraRelatedIssue>,
    #[serde(default)]
    pub subtasks: Vec<JiraSubtaskItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraIssueDetail {
    pub issue: JiraIssueSummary,
    pub comments: Vec<JiraCommentItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraSearchResponse {
    pub total: usize,
    pub jql: String,
    pub issues: Vec<JiraIssueSummary>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraAddCommentRequest {
    pub body: String,
    #[serde(default)]
    pub convert_markdown: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraUpdateDescriptionRequest {
    pub content: String,
    /// "append" | "replace"
    #[serde(default = "default_desc_mode")]
    pub mode: String,
    #[serde(default)]
    pub convert_markdown: bool,
}

fn default_desc_mode() -> String {
    "append".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct JiraDraftStore {
    #[serde(default)]
    pub drafts: BTreeMap<String, JiraIssueDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraIssueDraft {
    pub key: String,
    pub content: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveJiraDraftRequest {
    pub content: String,
}

fn default_true_bool() -> bool {
    true
}

pub const DEFAULT_FINISH_ETA: &str = "2030-01-01";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraRequiredDateField {
    pub field_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraProjectCreateMeta {
    pub project_key: String,
    pub issue_types: Vec<String>,
    pub allowed_priorities: Vec<String>,
    pub required_date_fields: Vec<JiraRequiredDateField>,
    pub default_finish_eta: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJiraIssueRequest {
    pub project_key: String,
    #[serde(default)]
    pub issue_type: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub finish_eta: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub link_issue_key: Option<String>,
    #[serde(default = "default_true_bool")]
    pub transition_to_in_progress: bool,
    #[serde(default = "default_true_bool")]
    pub convert_markdown: bool,
    #[serde(default = "default_true_bool")]
    pub sync_to_today_work: bool,
    #[serde(default)]
    pub sync_date: Option<String>,
    #[serde(default)]
    pub subtasks: Vec<JiraPlanSubtask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJiraIssueResponse {
    pub issue: JiraIssueSummary,
    pub transitioned_to_in_progress: bool,
    pub transition_note: Option<String>,
    pub linked_issue_key: Option<String>,
    pub synced_to_calendar: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraUpdateCommentRequest {
    pub body: String,
    #[serde(default = "default_true_bool")]
    pub convert_markdown: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchCreateJiraIssuesRequest {
    pub cards: Vec<CreateJiraIssueRequest>,
    #[serde(default)]
    pub sync_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchCreateJiraIssueError {
    pub summary: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchCreateJiraIssuesResponse {
    pub created: Vec<CreateJiraIssueResponse>,
    pub failed: Vec<BatchCreateJiraIssueError>,
    pub synced_to_calendar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraPlanAction {
    /// "create_issue" | "update_issue"
    pub kind: String,
    #[serde(default)]
    pub issue_key: Option<String>,
    #[serde(default)]
    pub project_key: Option<String>,
    #[serde(default)]
    pub issue_type: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// "replace" | "append" | "keep" (for update_issue)
    #[serde(default)]
    pub description_mode: Option<String>,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub finish_eta: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub link_issue_key: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub transition_status: Option<String>,
    #[serde(default)]
    pub subtasks: Vec<JiraPlanSubtask>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraImplementationPlan {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub actions: Vec<JiraPlanAction>,
}

pub const MANDATORY_FINAL_MR_SUBTASK: &str = "已提出 MR，並等待 Approve";

/// 確保每張 Jira 卡片 Sub-tasks 的最後一步必定為「已提出 MR，並等待 Approve」
pub fn ensure_final_mr_subtask(subtasks: &mut Vec<JiraPlanSubtask>) {
    let mut existing_mr: Option<JiraPlanSubtask> = None;
    subtasks.retain(|s| {
        let t = s.title.trim();
        let is_mr = t == MANDATORY_FINAL_MR_SUBTASK
            || (t.contains("MR") && (t.contains("Approve") || t.contains("approve")) && t.contains("提出"));
        if is_mr && existing_mr.is_none() {
            existing_mr = Some(JiraPlanSubtask {
                title: MANDATORY_FINAL_MR_SUBTASK.to_string(),
                done: s.done,
                completed_at: s.completed_at.clone(),
            });
            false
        } else {
            !is_mr
        }
    });
    subtasks.push(existing_mr.unwrap_or(JiraPlanSubtask {
        title: MANDATORY_FINAL_MR_SUBTASK.to_string(),
        done: false,
        completed_at: None,
    }));
}

fn parse_jira_key_sort_tuple(raw: &str) -> (u8, String, u64) {
    let trimmed = raw.trim().to_uppercase();
    // 支援純單號 "IEINBUIS-1973" 或標題內含 "[IEINBUIS-1973] ..."
    let candidate = if let (Some(lb), Some(rb)) = (trimmed.find('['), trimmed.find(']')) {
        if rb > lb + 1 {
            trimmed[lb + 1..rb].trim()
        } else {
            trimmed.as_str()
        }
    } else {
        trimmed.as_str()
    };

    if let Some((prefix, num_str)) = candidate.split_once('-') {
        let digits: String = num_str.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !prefix.is_empty() && !digits.is_empty() {
            if let Ok(num) = digits.parse::<u64>() {
                let tier = if prefix == "IEINBUIS" { 0 } else { 1 };
                return (tier, prefix.to_string(), num);
            }
        }
    }
    (2, trimmed, 0)
}

/// 依 `IEINBUIS-*` 編號由大到小排序（IEINBUIS- 優先、數字降冪；其餘單號依數字降冪排於後方）
pub fn compare_jira_keys_desc(a: &str, b: &str) -> std::cmp::Ordering {
    let (ta, pa, na) = parse_jira_key_sort_tuple(a);
    let (tb, pb, nb) = parse_jira_key_sort_tuple(b);
    ta.cmp(&tb)
        .then_with(|| pa.cmp(&pb))
        .then_with(|| nb.cmp(&na))
        .then_with(|| a.cmp(b))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraGeminiDiscussRequest {
    #[serde(default)]
    pub messages: Vec<crate::calendar::GrillMessage>,
    #[serde(default)]
    pub existing_project_keys: Vec<String>,
    #[serde(default)]
    pub existing_issues: Vec<JiraIssueSummary>,
    #[serde(default)]
    pub selected_issue_detail: Option<JiraIssueDetail>,
    #[serde(default)]
    pub selected_gitlab_project_ids: Vec<u64>,
    #[serde(default)]
    pub current_plan: Option<JiraImplementationPlan>,
    #[serde(default)]
    pub force_plan: bool,
    #[serde(default)]
    pub prefer_local_only: bool,
    #[serde(default)]
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraGeminiDiscussResponse {
    pub mode: String, // "antigravity_agy" | "gemini_api" | "guided_local"
    pub model: String,
    pub reply: String,
    /// "discuss" | "plan_ready"
    pub phase: String,
    #[serde(default)]
    pub plan: Option<JiraImplementationPlan>,
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteJiraPlanRequest {
    pub plan: JiraImplementationPlan,
    #[serde(default)]
    pub sync_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteJiraPlanItemResult {
    pub kind: String,
    pub issue_key: Option<String>,
    pub summary: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteJiraPlanResponse {
    pub results: Vec<ExecuteJiraPlanItemResult>,
    pub succeeded_count: usize,
    pub failed_count: usize,
    pub synced_to_calendar: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraUpdateSubtasksRequest {
    pub subtasks: Vec<JiraPlanSubtask>,
    #[serde(default)]
    pub sync_date: Option<String>,
}

pub fn jira_config_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("jira_config.json")
}

pub fn jira_drafts_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("jira_drafts.json")
}

fn normalize_base_url(raw: &str) -> String {
    raw.trim().trim_end_matches('/').to_string()
}

fn normalize_issue_key(raw: &str) -> Result<String, String> {
    let key = raw.trim().to_uppercase();
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' || c == '_')
        || !key.contains('-')
    {
        return Err(format!("Jira 單號格式不正確（範例：PROJ-123）：{raw}"));
    }
    Ok(key)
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

pub fn load_jira_config(repo_root: &Path) -> JiraConfig {
    let path = jira_config_path(repo_root);
    let mut cfg = if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<JiraConfig>(&raw).ok())
            .unwrap_or_default()
    } else {
        JiraConfig::default()
    };

    cfg.base_url = normalize_base_url(&cfg.base_url);
    cfg.auth_mode = match cfg.auth_mode.trim().to_lowercase().as_str() {
        "cookie" => "cookie".to_string(),
        "basic" => "basic".to_string(),
        _ => "pat".to_string(),
    };
    cfg.api_version = match cfg.api_version.trim() {
        "3" => "3".to_string(),
        _ => "2".to_string(),
    };
    if cfg.default_jql.trim().is_empty() {
        cfg.default_jql = default_jql();
    }
    cfg.username = cfg
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    cfg.secret = cfg
        .secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    cfg
}

/// 跨電腦 Google Drive 同步用之去敏 Jira 設定檔（絕不包含 secret / PAT / Cookie）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct JiraProfilePortable {
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub auth_mode: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub default_jql: String,
    #[serde(default)]
    pub ignore_tls_errors: bool,
    #[serde(default)]
    pub api_version: String,
}

pub fn export_jira_profile_portable(repo_root: &Path) -> JiraProfilePortable {
    let cfg = load_jira_config(repo_root);
    JiraProfilePortable {
        base_url: cfg.base_url,
        auth_mode: cfg.auth_mode,
        username: cfg.username,
        default_jql: cfg.default_jql,
        ignore_tls_errors: cfg.ignore_tls_errors,
        api_version: cfg.api_version,
    }
}

pub fn merge_jira_profile_portable(
    repo_root: &Path,
    profile: &JiraProfilePortable,
) -> Result<(), String> {
    let mut cfg = load_jira_config(repo_root);
    if !profile.base_url.trim().is_empty() {
        cfg.base_url = normalize_base_url(&profile.base_url);
    }
    if !profile.auth_mode.trim().is_empty() {
        cfg.auth_mode = profile.auth_mode.trim().to_string();
    }
    if profile.username.is_some() {
        cfg.username = profile.username.clone();
    }
    if !profile.default_jql.trim().is_empty() {
        cfg.default_jql = profile.default_jql.trim().to_string();
    }
    cfg.ignore_tls_errors = profile.ignore_tls_errors;
    if !profile.api_version.trim().is_empty() {
        cfg.api_version = profile.api_version.trim().to_string();
    }
    let path = jira_config_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("寫入 Jira 設定失敗：{e}"))?;
    Ok(())
}

pub fn get_jira_config_public(repo_root: &Path) -> JiraConfigPublic {
    let cfg = load_jira_config(repo_root);
    let has_secret = cfg.secret.is_some();
    let configured = !cfg.base_url.is_empty() && has_secret;
    JiraConfigPublic {
        configured,
        base_url: cfg.base_url,
        auth_mode: cfg.auth_mode,
        username: cfg.username,
        has_secret,
        masked_secret: cfg.secret.as_deref().map(mask_secret),
        default_jql: cfg.default_jql,
        ignore_tls_errors: cfg.ignore_tls_errors,
        api_version: cfg.api_version,
    }
}

pub fn update_jira_config(
    repo_root: &Path,
    req: UpdateJiraConfigRequest,
) -> Result<JiraConfigPublic, String> {
    let mut cfg = load_jira_config(repo_root);
    let base = normalize_base_url(&req.base_url);
    if !base.is_empty() && !base.starts_with("http://") && !base.starts_with("https://") {
        return Err("Jira 網址需以 http:// 或 https:// 開頭".to_string());
    }
    cfg.base_url = base;
    cfg.auth_mode = match req.auth_mode.trim().to_lowercase().as_str() {
        "cookie" => "cookie".to_string(),
        "basic" => "basic".to_string(),
        _ => "pat".to_string(),
    };
    cfg.username = req
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if req.clear_secret {
        cfg.secret = None;
    } else if let Some(sec) = req.secret.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        cfg.secret = Some(sec.to_string());
    }

    if let Some(jql) = req.default_jql.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        cfg.default_jql = jql.to_string();
    }
    cfg.ignore_tls_errors = req.ignore_tls_errors;
    if let Some(ver) = req.api_version.as_deref().map(str::trim) {
        cfg.api_version = if ver == "3" {
            "3".to_string()
        } else {
            "2".to_string()
        };
    }

    let path = jira_config_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立設定目錄失敗：{e}"))?;
    }
    let formatted =
        serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化 Jira 設定失敗：{e}"))?;
    fs::write(&path, formatted).map_err(|e| format!("寫入 Jira 設定失敗：{e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }

    invalidate_jira_search_cache();
    Ok(get_jira_config_public(repo_root))
}

static JIRA_HTTP_STRICT: OnceLock<reqwest::Client> = OnceLock::new();
static JIRA_HTTP_INSECURE: OnceLock<reqwest::Client> = OnceLock::new();

fn build_http_client(cfg: &JiraConfig) -> Result<reqwest::Client, String> {
    let slot = if cfg.ignore_tls_errors {
        &JIRA_HTTP_INSECURE
    } else {
        &JIRA_HTTP_STRICT
    };
    if let Some(existing) = slot.get() {
        return Ok(existing.clone());
    }
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(cfg.ignore_tls_errors)
        .redirect(reqwest::redirect::Policy::none())
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(8)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("建立 HTTP 用戶端失敗：{e}"))?;
    let _ = slot.set(client.clone());
    Ok(client)
}

const JIRA_SEARCH_CACHE_TTL: Duration = Duration::from_secs(30);
static JIRA_SEARCH_CACHE: OnceLock<Mutex<HashMap<String, (Instant, JiraSearchResponse)>>> =
    OnceLock::new();

const JIRA_META_CACHE_TTL: Duration = Duration::from_secs(600);
static JIRA_META_CACHE: OnceLock<Mutex<HashMap<String, (Instant, JiraProjectCreateMeta)>>> =
    OnceLock::new();

pub fn invalidate_jira_search_cache() {
    if let Some(m) = JIRA_SEARCH_CACHE.get() {
        if let Ok(mut guard) = m.lock() {
            guard.clear();
        }
    }
    if let Some(m) = JIRA_META_CACHE.get() {
        if let Ok(mut guard) = m.lock() {
            guard.clear();
        }
    }
}

pub fn normalize_finish_eta(raw: Option<&str>) -> String {
    raw.and_then(normalize_ymd)
        .unwrap_or_else(|| DEFAULT_FINISH_ETA.to_string())
}

pub fn resolve_jira_issue_type(raw: Option<&str>, allowed: &[String]) -> String {
    let requested = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Task");
    if allowed.is_empty() {
        return requested.to_string();
    }
    if let Some(found) = allowed.iter().find(|t| t.eq_ignore_ascii_case(requested)) {
        return found.clone();
    }
    if let Some(task) = allowed.iter().find(|t| t.eq_ignore_ascii_case("Task")) {
        return task.clone();
    }
    allowed
        .iter()
        .find(|t| !t.to_ascii_lowercase().contains("sub"))
        .cloned()
        .unwrap_or_else(|| allowed[0].clone())
}

pub fn resolve_jira_priority(raw: Option<&str>, allowed: &[String]) -> Option<String> {
    let requested = raw.map(str::trim).filter(|s| !s.is_empty())?;
    if allowed.is_empty() {
        return Some(requested.to_string());
    }
    if let Some(found) = allowed.iter().find(|p| p.eq_ignore_ascii_case(requested)) {
        return Some(found.clone());
    }
    let has_p_scheme = allowed
        .iter()
        .any(|p| p.eq_ignore_ascii_case("P1") || p.eq_ignore_ascii_case("P3"));
    if has_p_scheme {
        let lower = requested.to_ascii_lowercase();
        let mapped = match lower.as_str() {
            "highest" | "critical" | "blocker" | "urgent" | "p0" => "P1",
            "high" | "major" => "P2",
            "medium" | "normal" | "mid" => "P3",
            "minor" => "P4",
            "low" | "lowest" | "trivial" => "P5",
            _ => "P3",
        };
        if let Some(found) = allowed.iter().find(|p| p.eq_ignore_ascii_case(mapped)) {
            return Some(found.clone());
        }
    }
    None
}

fn parse_fields_meta_into(
    fields_val: &Value,
    allowed_priorities: &mut Vec<String>,
    required_date_fields: &mut Vec<JiraRequiredDateField>,
) {
    // 支援 Jira DC 9+ (`values: [...]` 陣列) 與 Jira 8 (`fields: { key: obj }` 物件)
    let mut field_entries: Vec<(String, &Value)> = Vec::new();
    if let Some(arr) = fields_val.get("values").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(fid) = item
                .get("fieldId")
                .or_else(|| item.get("key"))
                .and_then(|v| v.as_str())
            {
                field_entries.push((fid.to_string(), item));
            }
        }
    } else if let Some(obj) = fields_val.as_object() {
        for (k, v) in obj {
            field_entries.push((k.clone(), v));
        }
    }

    for (fid, meta) in field_entries {
        if fid == "priority" {
            if let Some(vals) = meta.get("allowedValues").and_then(|v| v.as_array()) {
                for av in vals {
                    if let Some(name) = av.get("name").and_then(|v| v.as_str()) {
                        if !allowed_priorities.iter().any(|p| p == name) {
                            allowed_priorities.push(name.to_string());
                        }
                    }
                }
            }
        }
        let is_req = meta
            .get("required")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let schema_type = meta
            .pointer("/schema/type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_req && schema_type == "date" && fid.starts_with("customfield_") {
            let name = meta
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(&fid)
                .to_string();
            if !required_date_fields.iter().any(|f| f.field_id == fid) {
                required_date_fields.push(JiraRequiredDateField {
                    field_id: fid,
                    name,
                });
            }
        }
    }
}

/// 查詢並快取專案的 createmeta（允許的 Issue Types、優先級清單如 P1..P5、以及必填日期欄位如 Finish ETA）
pub async fn get_project_create_meta(
    repo_root: &Path,
    project_key: &str,
) -> Result<JiraProjectCreateMeta, String> {
    let proj = project_key.trim().to_uppercase();
    if proj.is_empty() {
        return Err("Project Key 不可為空".to_string());
    }
    let cfg = ensure_ready_config(repo_root)?;
    let cache_key = format!("{}|{}", cfg.base_url, proj);
    let cache = JIRA_META_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((ts, cached)) = guard.get(&cache_key) {
            if ts.elapsed() < JIRA_META_CACHE_TTL {
                return Ok(cached.clone());
            }
        }
    }

    let client = build_http_client(&cfg)?;
    let mut issue_types: Vec<String> = Vec::new();
    let mut allowed_priorities: Vec<String> = Vec::new();
    let mut required_date_fields: Vec<JiraRequiredDateField> = Vec::new();

    // 1. 優先嘗試 Jira Data Center 9+ API: /issue/createmeta/{proj}/issuetypes
    let dc_types_url = format!(
        "{}/rest/api/{}/issue/createmeta/{proj}/issuetypes",
        cfg.base_url, cfg.api_version
    );
    let mut dc_ok = false;
    if let Ok(resp) = apply_auth(client.get(&dc_types_url), &cfg).send().await {
        if let Ok(val) = parse_jira_json_response(resp).await {
            if let Some(arr) = val
                .get("values")
                .or_else(|| val.get("issueTypes"))
                .and_then(|v| v.as_array())
            {
                dc_ok = true;
                let mut target_type_id: Option<String> = None;
                for it in arr {
                    let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let is_sub = it.get("subtask").and_then(|v| v.as_bool()).unwrap_or(false);
                    if !name.is_empty() && !is_sub && !issue_types.iter().any(|t| t == name) {
                        issue_types.push(name.to_string());
                    }
                    if name.eq_ignore_ascii_case("Task") {
                        target_type_id = it.get("id").and_then(|v| v.as_str()).map(ToString::to_string);
                    } else if target_type_id.is_none() && !is_sub {
                        target_type_id = it.get("id").and_then(|v| v.as_str()).map(ToString::to_string);
                    }
                }
                if let Some(tid) = target_type_id {
                    let fields_url = format!(
                        "{}/rest/api/{}/issue/createmeta/{proj}/issuetypes/{tid}",
                        cfg.base_url, cfg.api_version
                    );
                    if let Ok(fresp) = apply_auth(client.get(&fields_url), &cfg).send().await {
                        if let Ok(fval) = parse_jira_json_response(fresp).await {
                            parse_fields_meta_into(
                                &fval,
                                &mut allowed_priorities,
                                &mut required_date_fields,
                            );
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback: Jira 8 / Cloud legacy createmeta
    if !dc_ok {
        let legacy_url = format!(
            "{}/rest/api/{}/issue/createmeta",
            cfg.base_url, cfg.api_version
        );
        if let Ok(resp) = apply_auth(client.get(&legacy_url), &cfg)
            .query(&[
                ("projectKeys", proj.as_str()),
                ("expand", "projects.issuetypes.fields"),
            ])
            .send()
            .await
        {
            if let Ok(val) = parse_jira_json_response(resp).await {
                if let Some(projs) = val.get("projects").and_then(|v| v.as_array()) {
                    if let Some(first_proj) = projs.first() {
                        if let Some(types) = first_proj.get("issuetypes").and_then(|v| v.as_array())
                        {
                            let mut picked_fields: Option<&Value> = None;
                            for it in types {
                                let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                let is_sub =
                                    it.get("subtask").and_then(|v| v.as_bool()).unwrap_or(false);
                                if !name.is_empty() && !is_sub {
                                    issue_types.push(name.to_string());
                                    if name.eq_ignore_ascii_case("Task") || picked_fields.is_none()
                                    {
                                        picked_fields = it.get("fields");
                                    }
                                }
                            }
                            if let Some(fv) = picked_fields {
                                parse_fields_meta_into(
                                    fv,
                                    &mut allowed_priorities,
                                    &mut required_date_fields,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    let meta = JiraProjectCreateMeta {
        project_key: proj,
        issue_types,
        allowed_priorities,
        required_date_fields,
        default_finish_eta: DEFAULT_FINISH_ETA.to_string(),
    };
    if let Ok(mut guard) = cache.lock() {
        guard.insert(cache_key, (Instant::now(), meta.clone()));
    }
    Ok(meta)
}

fn ensure_ready_config(repo_root: &Path) -> Result<JiraConfig, String> {
    let cfg = load_jira_config(repo_root);
    if cfg.base_url.is_empty() {
        return Err("尚未設定公司 Jira 網址，請先在連線設定填入".to_string());
    }
    if cfg.secret.is_none() {
        return Err("尚未設定 Jira 認證憑證（PAT、瀏覽器 Cookie 或密碼）".to_string());
    }
    if cfg.auth_mode == "basic" && cfg.username.is_none() {
        return Err("使用帳號密碼登入時必須填寫帳號（Username / Email）".to_string());
    }
    Ok(cfg)
}

fn apply_auth(req: reqwest::RequestBuilder, cfg: &JiraConfig) -> reqwest::RequestBuilder {
    let secret = cfg.secret.as_deref().unwrap_or("");
    let req = req.header("Accept", "application/json");
    match cfg.auth_mode.as_str() {
        "cookie" => req
            .header("Cookie", secret)
            .header("X-Atlassian-Token", "no-check"),
        "basic" => req.basic_auth(cfg.username.as_deref().unwrap_or(""), Some(secret)),
        _ => req.bearer_auth(secret),
    }
}

async fn parse_jira_json_response(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();

    if status.is_redirection() {
        let loc = resp
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("SSO 登入頁");
        return Err(format!(
            "偵測到公司 SSO／手機 App 認證轉跳（{loc}）。請優先改用 Personal Access Token (PAT)，或於瀏覽器完成手機認證後貼上 Session Cookie。"
        ));
    }

    let text = resp.text().await.unwrap_or_default();

    if content_type.contains("text/html") || text.trim_start().starts_with("<!DOCTYPE") || text.trim_start().starts_with("<html") {
        return Err(
            "Jira 回傳了登入網頁而非 API JSON（通常因公司 SSO／手機 App 認證攔截）。請改用 Personal Access Token (PAT) 或更新瀏覽器 Session Cookie。"
                .to_string(),
        );
    }

    if !status.is_success() {
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(format!(
                "認證失敗（HTTP {status}）：請確認 PAT／Cookie 未過期，或帳號具備存取此 Jira 卡片的權限。"
            ));
        }
        let detail = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| {
                v.get("errorMessages")
                    .and_then(|arr| arr.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|m| m.as_str())
                    .map(ToString::to_string)
                    .or_else(|| {
                        v.get("errors")
                            .and_then(|o| o.as_object())
                            .map(|o| {
                                o.iter()
                                    .map(|(k, val)| format!("{k}: {}", val.as_str().unwrap_or(&val.to_string())))
                                    .collect::<Vec<_>>()
                                    .join("; ")
                            })
                    })
            })
            .unwrap_or_else(|| text.chars().take(200).collect());
        return Err(format!("Jira API 錯誤（HTTP {status}）：{detail}"));
    }

    if text.trim().is_empty() {
        return Ok(json!({}));
    }

    serde_json::from_str::<Value>(&text).map_err(|e| format!("解析 Jira JSON 失敗：{e}"))
}

fn extract_text_field(val: Option<&Value>) -> String {
    let Some(v) = val else {
        return String::new();
    };
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    // Support Atlassian Document Format (ADF) fallback if API v3 is selected
    let mut out = Vec::new();
    collect_adf_text(v, &mut out);
    out.join("\n")
}

fn collect_adf_text(v: &Value, out: &mut Vec<String>) {
    if let Some(text) = v.get("text").and_then(|t| t.as_str()) {
        out.push(text.to_string());
    }
    if let Some(content) = v.get("content").and_then(|c| c.as_array()) {
        for item in content {
            collect_adf_text(item, out);
        }
    }
}

fn is_subtasks_heading(line: &str) -> bool {
    let t = line.trim();
    let lower = t.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "h2. sub-tasks"
            | "h3. sub-tasks"
            | "h2. subtasks"
            | "h3. subtasks"
            | "## sub-tasks"
            | "### sub-tasks"
            | "## subtasks"
            | "### subtasks"
            | "h2. 子任務"
            | "h3. 子任務"
            | "## 子任務"
            | "### 子任務"
    )
}

fn is_section_boundary(line: &str) -> bool {
    let t = line.trim();
    t.starts_with("h1. ")
        || t.starts_with("h2. ")
        || t.starts_with("h3. ")
        || t.starts_with("# ")
        || t.starts_with("## ")
        || t.starts_with("### ")
        || t == "----"
        || t == "---"
}

fn normalize_ymd(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() == 10 {
        if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
            return Some(d.format("%Y-%m-%d").to_string());
        }
    }
    None
}

/// 從子任務行尾剝離完成日期標記，例如 `(2026-12-08)`、`（完成 2026-12-08）`、`[2026-12-08]`、`[done:2026-12-08]`
fn extract_trailing_date(raw: &str) -> (String, Option<String>) {
    let trimmed = raw.trim();
    for (open, close) in [('(', ')'), ('（', '）'), ('[', ']')] {
        if let Some(without_close) = trimmed.strip_suffix(close) {
            if let Some(open_idx) = without_close.rfind(open) {
                let inner = without_close[open_idx + open.len_utf8()..].trim();
                let candidate = inner
                    .strip_prefix("完成")
                    .or_else(|| inner.strip_prefix("done:"))
                    .or_else(|| inner.strip_prefix("DONE:"))
                    .unwrap_or(inner)
                    .trim();
                if let Some(ymd) = normalize_ymd(candidate) {
                    let clean_title = without_close[..open_idx].trim();
                    if !clean_title.is_empty() {
                        return (clean_title.to_string(), Some(ymd));
                    }
                }
            }
        }
    }
    (trimmed.to_string(), None)
}

fn parse_checklist_line(line: &str) -> Option<(String, bool, Option<String>)> {
    let t = line.trim();
    // Jira Wiki: `* (/) Title (2026-12-08)`, `* ( ) Title`
    if let Some(rest) = t.strip_prefix("* ").or_else(|| t.strip_prefix("- ")) {
        let r = rest.trim_start();
        for done_prefix in ["(/) ", "(/)", "[x] ", "[X] ", "[已完成] ", "[已完成]"] {
            if let Some(title) = r.strip_prefix(done_prefix) {
                let (clean, completed_at) = extract_trailing_date(title);
                if !clean.is_empty() {
                    return Some((clean, true, completed_at));
                }
            }
        }
        for todo_prefix in ["( ) ", "( )", "(-) ", "(-)", "[ ] ", "[ ]", "[進行中] ", "[進行中]", "[待辦] ", "[待辦]"] {
            if let Some(title) = r.strip_prefix(todo_prefix) {
                let (clean, _) = extract_trailing_date(title);
                if !clean.is_empty() {
                    return Some((clean, false, None));
                }
            }
        }
    }
    None
}

/// 從 Jira Description 解析結構化 Sub-tasks（同時支援 Jira Wiki `* (/) / * ( )` 與 Markdown `- [x] / - [ ]`，並解析完成日期）
pub fn parse_subtasks_from_description(desc: &str) -> Vec<JiraSubtaskItem> {
    let lines: Vec<&str> = desc.lines().collect();
    let mut section_items: Vec<(String, bool, Option<String>)> = Vec::new();
    let mut in_section = false;
    let mut found_section = false;

    for line in &lines {
        if is_subtasks_heading(line) {
            in_section = true;
            found_section = true;
            continue;
        }
        if in_section {
            if is_section_boundary(line) {
                in_section = false;
                continue;
            }
            if let Some(item) = parse_checklist_line(line) {
                section_items.push(item);
            }
        }
    }

    let raw_items = if found_section {
        section_items
    } else {
        lines
            .iter()
            .filter_map(|l| parse_checklist_line(l))
            .collect()
    };

    raw_items
        .into_iter()
        .enumerate()
        .map(|(idx, (title, done, completed_at))| JiraSubtaskItem {
            id: format!("sub-desc-{}", idx + 1),
            title,
            done,
            source: "description".to_string(),
            key: None,
            completed_at: if done { completed_at } else { None },
        })
        .collect()
}

/// 將 Sub-tasks 清單寫入或原地更新於 Jira Description 的 `Sub-tasks` 區塊：
/// - 完整保留其他正文內容
/// - 已完成項目於行尾附加乾淨日期 `(YYYY-MM-DD)`，並自動保留既有原完成日期
pub fn upsert_subtasks_in_description(
    existing_desc: &str,
    subtasks: &[JiraPlanSubtask],
    use_jira_wiki: bool,
) -> String {
    let existing_dates: HashMap<String, String> = parse_subtasks_from_description(existing_desc)
        .into_iter()
        .filter_map(|s| {
            if s.done {
                s.completed_at
                    .map(|d| (s.title.trim().to_lowercase(), d))
            } else {
                None
            }
        })
        .collect();
    let today_ymd = Local::now().format("%Y-%m-%d").to_string();

    let cleaned: Vec<&JiraPlanSubtask> = subtasks
        .iter()
        .filter(|s| !s.title.trim().is_empty())
        .collect();

    let mut rendered_block = Vec::new();
    if !cleaned.is_empty() {
        rendered_block.push(if use_jira_wiki {
            "h3. Sub-tasks".to_string()
        } else {
            "### Sub-tasks".to_string()
        });
        for s in &cleaned {
            let (clean_title, inline_date) = extract_trailing_date(&s.title);
            let line = if s.done {
                let date_str = s
                    .completed_at
                    .as_deref()
                    .and_then(normalize_ymd)
                    .or(inline_date)
                    .or_else(|| existing_dates.get(&clean_title.to_lowercase()).cloned())
                    .unwrap_or_else(|| today_ymd.clone());
                if use_jira_wiki {
                    format!("* (/) {clean_title} ({date_str})")
                } else {
                    format!("- [x] {clean_title} ({date_str})")
                }
            } else if use_jira_wiki {
                format!("* ( ) {clean_title}")
            } else {
                format!("- [ ] {clean_title}")
            };
            rendered_block.push(line);
        }
    }

    let lines: Vec<&str> = existing_desc.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut replaced = false;

    while i < lines.len() {
        if !replaced && is_subtasks_heading(lines[i]) {
            replaced = true;
            if !rendered_block.is_empty() {
                out.extend(rendered_block.clone());
            }
            i += 1;
            while i < lines.len() && !is_section_boundary(lines[i]) {
                i += 1;
            }
            if i < lines.len() && !rendered_block.is_empty() {
                out.push(String::new());
            }
            continue;
        }
        out.push(lines[i].to_string());
        i += 1;
    }

    if !replaced && !rendered_block.is_empty() {
        while out.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
            out.pop();
        }
        if !out.is_empty() {
            out.push(String::new());
        }
        out.extend(rendered_block);
    }

    out.join("\n").trim().to_string()
}

fn parse_issue_summary(raw: &Value, base_url: &str) -> Option<JiraIssueSummary> {
    let key = raw.get("key")?.as_str()?.to_string();
    let fields = raw.get("fields")?;
    let summary = fields
        .get("summary")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let status = fields
        .pointer("/status/name")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let status_category = fields
        .pointer("/status/statusCategory/key")
        .and_then(|v| v.as_str())
        .unwrap_or("undefined")
        .to_string();
    let priority = fields
        .pointer("/priority/name")
        .and_then(|v| v.as_str())
        .unwrap_or("Medium")
        .to_string();
    let issue_type = fields
        .pointer("/issuetype/name")
        .and_then(|v| v.as_str())
        .unwrap_or("Task")
        .to_string();
    let assignee = fields
        .pointer("/assignee/displayName")
        .or_else(|| fields.pointer("/assignee/name"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let reporter = fields
        .pointer("/reporter/displayName")
        .or_else(|| fields.pointer("/reporter/name"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let labels = fields
        .get("labels")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();
    let updated = fields
        .get("updated")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let created = fields
        .get("created")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let description = extract_text_field(fields.get("description"));
    let comment_count = fields
        .pointer("/comment/total")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .or_else(|| {
            fields
                .pointer("/comment/comments")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
        })
        .unwrap_or(0);

    let mut related_issues: Vec<JiraRelatedIssue> = Vec::new();
    if let Some(parent_key) = fields.pointer("/parent/key").and_then(|v| v.as_str()) {
        let psum = fields
            .pointer("/parent/fields/summary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        related_issues.push(JiraRelatedIssue {
            key: parent_key.to_string(),
            summary: psum,
            link_type: "Parent".to_string(),
        });
    }
    if let Some(links) = fields.get("issuelinks").and_then(|v| v.as_array()) {
        for link in links {
            let link_name = link
                .pointer("/type/name")
                .and_then(|v| v.as_str())
                .unwrap_or("Relates")
                .to_string();
            for side in ["outwardIssue", "inwardIssue"] {
                if let Some(target) = link.get(side) {
                    if let Some(rk) = target.get("key").and_then(|v| v.as_str()) {
                        if !related_issues.iter().any(|r| r.key.eq_ignore_ascii_case(rk)) {
                            let rsum = target
                                .pointer("/fields/summary")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            related_issues.push(JiraRelatedIssue {
                                key: rk.to_string(),
                                summary: rsum,
                                link_type: link_name.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    // 同時解析 Jira 原生 fields.subtasks（含 Done 狀態）與 Description 中的結構化 Sub-tasks（永不隱藏已完成項目）
    let mut subtasks: Vec<JiraSubtaskItem> = Vec::new();
    if let Some(native_subs) = fields.get("subtasks").and_then(|v| v.as_array()) {
        for sub in native_subs {
            let skey = sub
                .get("key")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let ssum = sub
                .pointer("/fields/summary")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if ssum.is_empty() && skey.is_none() {
                continue;
            }
            let st_cat = sub
                .pointer("/fields/status/statusCategory/key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let st_name = sub
                .pointer("/fields/status/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let is_done = st_cat == "done"
                || matches!(
                    st_name.as_str(),
                    "done" | "closed" | "resolved" | "complete" | "completed" | "完成" | "已完成" | "結案"
                );
            let title = match skey.as_deref() {
                Some(k) if !ssum.is_empty() => format!("[{k}] {ssum}"),
                Some(k) => format!("[{k}]"),
                None => ssum,
            };
            let id = skey
                .as_deref()
                .map(|k| format!("sub-jira-{}", k.to_lowercase()))
                .unwrap_or_else(|| format!("sub-jira-{}", subtasks.len() + 1));
            let native_completed = if is_done {
                sub.pointer("/fields/resolutiondate")
                    .or_else(|| sub.pointer("/fields/updated"))
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.get(..10))
                    .and_then(normalize_ymd)
            } else {
                None
            };
            subtasks.push(JiraSubtaskItem {
                id,
                title,
                done: is_done,
                source: "jira_native".to_string(),
                key: skey,
                completed_at: native_completed,
            });
        }
    }
    for desc_sub in parse_subtasks_from_description(&description) {
        if !subtasks
            .iter()
            .any(|s| s.title.trim().eq_ignore_ascii_case(desc_sub.title.trim()))
        {
            subtasks.push(desc_sub);
        }
    }

    Some(JiraIssueSummary {
        browse_url: format!("{base_url}/browse/{key}"),
        key,
        summary,
        status,
        status_category,
        priority,
        issue_type,
        assignee,
        reporter,
        labels,
        updated,
        created,
        description,
        comment_count,
        related_issues,
        subtasks,
    })
}

/// 將常用 Markdown 語法轉換為 Jira Server / Data Center Wiki Markup
pub fn markdown_to_jira_wiki(md: &str) -> String {
    let mut out = Vec::new();
    let mut in_code_block = false;
    for line in md.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_code_block {
                let lang = rest.trim();
                if lang.is_empty() {
                    out.push("{code}".to_string());
                } else {
                    out.push(format!("{{code:{lang}}}"));
                }
                in_code_block = true;
            } else {
                out.push("{code}".to_string());
                in_code_block = false;
            }
            continue;
        }
        if in_code_block {
            out.push(line.to_string());
            continue;
        }
        let converted = if let Some(h) = trimmed.strip_prefix("### ") {
            format!("h3. {h}")
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            format!("h2. {h}")
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            format!("h1. {h}")
        } else if let Some(item) = trimmed.strip_prefix("- [x] ").or_else(|| trimmed.strip_prefix("- [X] ")) {
            format!("* (/) {item}")
        } else if let Some(item) = trimmed.strip_prefix("- [ ] ") {
            format!("* ( ) {item}")
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            format!("* {item}")
        } else {
            line.to_string()
        };
        let converted = convert_inline_markdown(&converted);
        out.push(converted);
    }
    if in_code_block {
        out.push("{code}".to_string());
    }
    out.join("\n")
}

fn convert_inline_markdown(input: &str) -> String {
    // Convert **bold** -> *bold* and `code` -> {{code}}
    let mut result = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut in_inline_code = false;
    while i < chars.len() {
        if chars[i] == '`' {
            if !in_inline_code {
                result.push_str("{{");
                in_inline_code = true;
            } else {
                result.push_str("}}");
                in_inline_code = false;
            }
            i += 1;
            continue;
        }
        if !in_inline_code && i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            result.push('*');
            i += 2;
            continue;
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

pub async fn test_jira_connection(repo_root: &Path) -> JiraConnectionTestResult {
    let cfg = match ensure_ready_config(repo_root) {
        Ok(c) => c,
        Err(msg) => {
            return JiraConnectionTestResult {
                ok: false,
                display_name: None,
                email_address: None,
                username: None,
                message: msg,
            };
        }
    };
    let client = match build_http_client(&cfg) {
        Ok(c) => c,
        Err(msg) => {
            return JiraConnectionTestResult {
                ok: false,
                display_name: None,
                email_address: None,
                username: None,
                message: msg,
            };
        }
    };

    let url = format!("{}/rest/api/{}/myself", cfg.base_url, cfg.api_version);
    let resp = match apply_auth(client.get(&url), &cfg).send().await {
        Ok(r) => r,
        Err(e) => {
            return JiraConnectionTestResult {
                ok: false,
                display_name: None,
                email_address: None,
                username: None,
                message: format!("無法連線至公司 Jira（請確認 VPN／內網連線與 TLS 設定）：{e}"),
            };
        }
    };

    match parse_jira_json_response(resp).await {
        Ok(val) => {
            let display_name = val
                .get("displayName")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let email = val
                .get("emailAddress")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let username = val
                .get("name")
                .or_else(|| val.get("accountId"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            JiraConnectionTestResult {
                ok: true,
                display_name: display_name.clone(),
                email_address: email,
                username,
                message: format!(
                    "已成功連線至公司 Jira（登入身分：{}）",
                    display_name.unwrap_or_else(|| "已驗證使用者".to_string())
                ),
            }
        }
        Err(msg) => JiraConnectionTestResult {
            ok: false,
            display_name: None,
            email_address: None,
            username: None,
            message: msg,
        },
    }
}

pub async fn search_jira_issues(
    repo_root: &Path,
    jql_override: Option<&str>,
    max_results: usize,
) -> Result<JiraSearchResponse, String> {
    search_jira_issues_cached(repo_root, jql_override, max_results, false).await
}

/// 查詢 Jira 卡片清單：移除清單不必要的 `comment` 全文欄位以大幅降低 Jira 伺服器負載，並內建 30 秒記憶體快取（`force=true` 強制重撈）
pub async fn search_jira_issues_cached(
    repo_root: &Path,
    jql_override: Option<&str>,
    max_results: usize,
    force: bool,
) -> Result<JiraSearchResponse, String> {
    let cfg = ensure_ready_config(repo_root)?;
    let jql = jql_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&cfg.default_jql)
        .to_string();
    let max_res = max_results.clamp(1, 100);
    let cache_key = format!("{}|{}|{}", cfg.base_url, jql, max_res);

    let cache = JIRA_SEARCH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if !force {
        if let Ok(guard) = cache.lock() {
            if let Some((ts, cached)) = guard.get(&cache_key) {
                if ts.elapsed() < JIRA_SEARCH_CACHE_TTL {
                    return Ok(cached.clone());
                }
            }
        }
    }

    let client = build_http_client(&cfg)?;
    let url = format!("{}/rest/api/{}/search", cfg.base_url, cfg.api_version);
    let resp = apply_auth(client.get(&url), &cfg)
        .query(&[
            ("jql", jql.as_str()),
            ("maxResults", &max_res.to_string()),
            (
                "fields",
                "summary,status,priority,issuetype,updated,created,assignee,reporter,labels,description,issuelinks,parent,subtasks",
            ),
        ])
        .send()
        .await
        .map_err(|e| format!("查詢 Jira 卡片失敗：{e}"))?;

    let val = parse_jira_json_response(resp).await?;
    let total = val
        .get("total")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let mut issues = val
        .get("issues")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| parse_issue_summary(item, &cfg.base_url))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    // 依 IEINBUIS-* 編號由大到小排序
    issues.sort_by(|a, b| compare_jira_keys_desc(&a.key, &b.key));

    let result = JiraSearchResponse { total, jql, issues };
    if let Ok(mut guard) = cache.lock() {
        guard.insert(cache_key, (Instant::now(), result.clone()));
    }
    Ok(result)
}

pub async fn get_jira_issue(repo_root: &Path, issue_key: &str) -> Result<JiraIssueDetail, String> {
    let key = normalize_issue_key(issue_key)?;
    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;

    let url = format!(
        "{}/rest/api/{}/issue/{key}",
        cfg.base_url, cfg.api_version
    );
    let resp = apply_auth(client.get(&url), &cfg)
        .query(&[(
            "fields",
            "summary,status,priority,issuetype,updated,created,assignee,reporter,labels,description,comment,issuelinks,parent,subtasks",
        )])
        .send()
        .await
        .map_err(|e| format!("讀取 Jira 卡片 {key} 失敗：{e}"))?;

    let val = parse_jira_json_response(resp).await?;
    let issue = parse_issue_summary(&val, &cfg.base_url)
        .ok_or_else(|| format!("無法解析 Jira 卡片 {key}"))?;

    let comments = val
        .pointer("/fields/comment/comments")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| JiraCommentItem {
                    id: c.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    author: c
                        .pointer("/author/displayName")
                        .or_else(|| c.pointer("/author/name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown")
                        .to_string(),
                    body: extract_text_field(c.get("body")),
                    created: c
                        .get("created")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    updated: c
                        .get("updated")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(JiraIssueDetail { issue, comments })
}

pub async fn add_jira_comment(
    repo_root: &Path,
    issue_key: &str,
    req: JiraAddCommentRequest,
) -> Result<JiraCommentItem, String> {
    let key = normalize_issue_key(issue_key)?;
    let raw_body = req.body.trim();
    if raw_body.is_empty() {
        return Err("留言內容不可為空".to_string());
    }
    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;

    let body_text = if req.convert_markdown {
        markdown_to_jira_wiki(raw_body)
    } else {
        raw_body.to_string()
    };

    let url = format!(
        "{}/rest/api/{}/issue/{key}/comment",
        cfg.base_url, cfg.api_version
    );
    let payload = if cfg.api_version == "3" {
        json!({
            "body": {
                "type": "doc",
                "version": 1,
                "content": [{
                    "type": "paragraph",
                    "content": [{ "type": "text", "text": body_text }]
                }]
            }
        })
    } else {
        json!({ "body": body_text })
    };

    let resp = apply_auth(client.post(&url), &cfg)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("上傳留言到 {key} 失敗：{e}"))?;

    let val = parse_jira_json_response(resp).await?;
    Ok(JiraCommentItem {
        id: val.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        author: val
            .pointer("/author/displayName")
            .and_then(|v| v.as_str())
            .unwrap_or("Me")
            .to_string(),
        body: extract_text_field(val.get("body")),
        created: val
            .get("created")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        updated: val
            .get("updated")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub async fn update_jira_comment(
    repo_root: &Path,
    issue_key: &str,
    comment_id: &str,
    req: JiraUpdateCommentRequest,
) -> Result<JiraCommentItem, String> {
    let key = normalize_issue_key(issue_key)?;
    let cid = comment_id.trim();
    if cid.is_empty() || !cid.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("留言 ID 格式不合法：{comment_id}"));
    }
    let raw_body = req.body.trim();
    if raw_body.is_empty() {
        return Err("更新的留言內容不可為空".to_string());
    }

    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;
    let body_text = if req.convert_markdown {
        markdown_to_jira_wiki(raw_body)
    } else {
        raw_body.to_string()
    };

    let url = format!(
        "{}/rest/api/{}/issue/{key}/comment/{cid}",
        cfg.base_url, cfg.api_version
    );
    let payload = if cfg.api_version == "3" {
        json!({
            "body": {
                "type": "doc",
                "version": 1,
                "content": [{
                    "type": "paragraph",
                    "content": [{ "type": "text", "text": body_text }]
                }]
            }
        })
    } else {
        json!({ "body": body_text })
    };

    let resp = apply_auth(client.put(&url), &cfg)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("更新 {key} 留言 #{cid} 失敗：{e}"))?;

    let val = parse_jira_json_response(resp).await?;
    Ok(JiraCommentItem {
        id: val
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or(cid)
            .to_string(),
        author: val
            .pointer("/author/displayName")
            .and_then(|v| v.as_str())
            .unwrap_or("Me")
            .to_string(),
        body: extract_text_field(val.get("body")),
        created: val
            .get("created")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        updated: val
            .get("updated")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub async fn delete_jira_comment(
    repo_root: &Path,
    issue_key: &str,
    comment_id: &str,
) -> Result<(), String> {
    let key = normalize_issue_key(issue_key)?;
    let cid = comment_id.trim();
    if cid.is_empty() || !cid.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("留言 ID 格式不合法：{comment_id}"));
    }

    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;
    let url = format!(
        "{}/rest/api/{}/issue/{key}/comment/{cid}",
        cfg.base_url, cfg.api_version
    );

    let resp = apply_auth(client.delete(&url), &cfg)
        .send()
        .await
        .map_err(|e| format!("刪除 {key} 留言 #{cid} 失敗：{e}"))?;

    let _ = parse_jira_json_response(resp).await?;
    Ok(())
}

pub async fn update_jira_description(
    repo_root: &Path,
    issue_key: &str,
    req: JiraUpdateDescriptionRequest,
) -> Result<JiraIssueDetail, String> {
    let key = normalize_issue_key(issue_key)?;
    let raw_content = req.content.trim();
    if raw_content.is_empty() {
        return Err("上傳描述內容不可為空".to_string());
    }

    let formatted = if req.convert_markdown {
        markdown_to_jira_wiki(raw_content)
    } else {
        raw_content.to_string()
    };

    let final_desc = if req.mode.trim().eq_ignore_ascii_case("replace") {
        formatted
    } else {
        // Append mode: fetch existing description first so we never clobber existing content
        let existing = get_jira_issue(repo_root, &key).await?;
        let prev = existing.issue.description.trim();
        if prev.is_empty() {
            formatted
        } else {
            format!("{prev}\n\n----\n{formatted}")
        }
    };

    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;
    let url = format!(
        "{}/rest/api/{}/issue/{key}",
        cfg.base_url, cfg.api_version
    );

    let payload = if cfg.api_version == "3" {
        json!({
            "fields": {
                "description": {
                    "type": "doc",
                    "version": 1,
                    "content": [{
                        "type": "paragraph",
                        "content": [{ "type": "text", "text": final_desc }]
                    }]
                }
            }
        })
    } else {
        json!({
            "fields": {
                "description": final_desc
            }
        })
    };

    let resp = apply_auth(client.put(&url), &cfg)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("更新 {key} 描述失敗：{e}"))?;

    let _ = parse_jira_json_response(resp).await?;
    invalidate_jira_search_cache();
    get_jira_issue(repo_root, &key).await
}

pub fn load_jira_drafts(repo_root: &Path) -> BTreeMap<String, JiraIssueDraft> {
    let path = jira_drafts_path(repo_root);
    if !path.is_file() {
        return BTreeMap::new();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<JiraDraftStore>(&raw).ok())
        .map(|s| s.drafts)
        .unwrap_or_default()
}

pub fn save_jira_draft(
    repo_root: &Path,
    issue_key: &str,
    content: &str,
) -> Result<JiraIssueDraft, String> {
    let key = normalize_issue_key(issue_key)?;
    let mut store = JiraDraftStore {
        drafts: load_jira_drafts(repo_root),
    };
    let draft = JiraIssueDraft {
        key: key.clone(),
        content: content.to_string(),
        updated_at: Utc::now().to_rfc3339(),
    };
    if content.trim().is_empty() {
        store.drafts.remove(&key);
    } else {
        store.drafts.insert(key, draft.clone());
    }
    let path = jira_drafts_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立資料目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&store).map_err(|e| format!("序列化草稿失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("寫入 Jira 草稿失敗：{e}"))?;
    Ok(draft)
}

/// 建立新 Jira 卡片、自動指派給目前使用者、轉為 In Progress、建立關聯並同步至今日工作清單
pub async fn create_jira_issue(
    repo_root: &Path,
    req: CreateJiraIssueRequest,
) -> Result<CreateJiraIssueResponse, String> {
    let project_key = req.project_key.trim().to_uppercase();
    if project_key.is_empty()
        || !project_key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(format!("Jira Project Key 格式不合法（範例：IEINBUIS）：{}", req.project_key));
    }
    let summary = req.summary.trim().to_string();
    if summary.is_empty() {
        return Err("Jira 卡片標題（Summary）不可為空".to_string());
    }

    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;

    // 自動探測專案 createmeta（取得允許的 Issue Type、P1..P5 優先級、以及必填日期欄位如 Finish ETA）
    let create_meta = get_project_create_meta(repo_root, &project_key).await.ok();
    let issue_type = match create_meta.as_ref() {
        Some(m) => resolve_jira_issue_type(req.issue_type.as_deref(), &m.issue_types),
        None => req
            .issue_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Task")
            .to_string(),
    };
    let resolved_priority = match create_meta.as_ref() {
        Some(m) => resolve_jira_priority(req.priority.as_deref(), &m.allowed_priorities),
        None => req
            .priority
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
    };
    let resolved_eta = normalize_finish_eta(req.finish_eta.as_deref());

    let raw_desc = req.description.trim();
    let formatted_base = if req.convert_markdown && !raw_desc.is_empty() {
        markdown_to_jira_wiki(raw_desc)
    } else {
        raw_desc.to_string()
    };
    let formatted_desc = if !req.subtasks.is_empty() {
        upsert_subtasks_in_description(&formatted_base, &req.subtasks, cfg.api_version != "3")
    } else {
        formatted_base
    };

    // 1. 取得目前使用者以自動指派給自己（失敗不阻斷建卡）
    let myself_url = format!("{}/rest/api/{}/myself", cfg.base_url, cfg.api_version);
    let mut assignee_field: Option<Value> = None;
    if let Ok(resp) = apply_auth(client.get(&myself_url), &cfg).send().await {
        if let Ok(val) = parse_jira_json_response(resp).await {
            if cfg.api_version == "3" {
                if let Some(aid) = val.get("accountId").and_then(|v| v.as_str()) {
                    assignee_field = Some(json!({ "accountId": aid }));
                }
            } else if let Some(uname) = val.get("name").and_then(|v| v.as_str()) {
                assignee_field = Some(json!({ "name": uname }));
            }
        }
    }

    let mut fields = serde_json::Map::new();
    fields.insert("project".to_string(), json!({ "key": project_key }));
    fields.insert("issuetype".to_string(), json!({ "name": issue_type }));
    fields.insert("summary".to_string(), json!(summary));

    if !formatted_desc.is_empty() {
        if cfg.api_version == "3" {
            fields.insert(
                "description".to_string(),
                json!({
                    "type": "doc",
                    "version": 1,
                    "content": [{
                        "type": "paragraph",
                        "content": [{ "type": "text", "text": formatted_desc }]
                    }]
                }),
            );
        } else {
            fields.insert("description".to_string(), json!(formatted_desc));
        }
    }

    if let Some(ref prio) = resolved_priority {
        fields.insert("priority".to_string(), json!({ "name": prio }));
    }
    if let Some(ref m) = create_meta {
        for rdf in &m.required_date_fields {
            fields.insert(rdf.field_id.clone(), json!(resolved_eta));
        }
    }
    if let Some(assignee) = assignee_field {
        fields.insert("assignee".to_string(), assignee);
    }
    let clean_labels: Vec<String> = req
        .labels
        .iter()
        .map(|s| s.trim().replace(' ', "_"))
        .filter(|s| !s.is_empty())
        .collect();
    if !clean_labels.is_empty() {
        fields.insert("labels".to_string(), json!(clean_labels));
    }

    // 2. POST /rest/api/{ver}/issue
    let create_url = format!("{}/rest/api/{}/issue", cfg.base_url, cfg.api_version);
    let create_resp = apply_auth(client.post(&create_url), &cfg)
        .json(&json!({ "fields": Value::Object(fields) }))
        .send()
        .await
        .map_err(|e| format!("建立 Jira 卡片失敗：{e}"))?;
    let created_val = parse_jira_json_response(create_resp).await?;
    let new_key = created_val
        .get("key")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Jira 回應缺少新卡片單號 (key)".to_string())?
        .to_string();

    // 3. 自動切換狀態為 In Progress
    let mut transitioned = false;
    let mut transition_note: Option<String> = None;
    if req.transition_to_in_progress {
        let trans_url = format!(
            "{}/rest/api/{}/issue/{new_key}/transitions",
            cfg.base_url, cfg.api_version
        );
        match apply_auth(client.get(&trans_url), &cfg).send().await {
            Ok(resp) => match parse_jira_json_response(resp).await {
                Ok(val) => {
                    let target_id = val
                        .get("transitions")
                        .and_then(|t| t.as_array())
                        .and_then(|arr| {
                            arr.iter().find_map(|tr| {
                                let tid = tr.get("id").and_then(|v| v.as_str())?;
                                let tname = tr
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_lowercase();
                                let to_name = tr
                                    .pointer("/to/name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_lowercase();
                                let to_cat = tr
                                    .pointer("/to/statusCategory/key")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_lowercase();
                                if to_name == "in progress"
                                    || tname.contains("in progress")
                                    || to_name.contains("進行中")
                                    || tname.contains("進行中")
                                    || to_cat == "indeterminate"
                                {
                                    Some(tid.to_string())
                                } else {
                                    None
                                }
                            })
                        });

                    if let Some(tid) = target_id {
                        match apply_auth(client.post(&trans_url), &cfg)
                            .json(&json!({ "transition": { "id": tid } }))
                            .send()
                            .await
                        {
                            Ok(tr_resp) => {
                                if parse_jira_json_response(tr_resp).await.is_ok() {
                                    transitioned = true;
                                } else {
                                    transition_note =
                                        Some("卡片已建立，但切換至 In Progress 遭工作流拒絕".to_string());
                                }
                            }
                            Err(e) => {
                                transition_note = Some(format!("卡片已建立，但切換狀態失敗：{e}"));
                            }
                        }
                    } else {
                        transition_note = Some(
                            "卡片已建立，但在該專案工作流中找不到 In Progress 轉換步驟".to_string(),
                        );
                    }
                }
                Err(e) => transition_note = Some(format!("讀取可用狀態轉換失敗：{e}")),
            },
            Err(e) => transition_note = Some(format!("查詢狀態轉換失敗：{e}")),
        }
    }

    // 4. 若指定關聯單號，嘗試建立 Issue Link（失敗不阻斷）
    let mut linked_issue_key: Option<String> = None;
    if let Some(raw_link) = req.link_issue_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(clean_link) = normalize_issue_key(raw_link) {
            let link_url = format!("{}/rest/api/{}/issueLink", cfg.base_url, cfg.api_version);
            let link_payload = json!({
                "type": { "name": "Relates" },
                "inwardIssue": { "key": new_key },
                "outwardIssue": { "key": clean_link }
            });
            if let Ok(resp) = apply_auth(client.post(&link_url), &cfg)
                .json(&link_payload)
                .send()
                .await
            {
                if resp.status().is_success() {
                    linked_issue_key = Some(clean_link);
                }
            }
        }
    }

    // 5. 讀回最新完整卡片
    let mut issue = get_jira_issue(repo_root, &new_key)
        .await
        .map(|d| d.issue)
        .unwrap_or(JiraIssueSummary {
            key: new_key.clone(),
            summary,
            status: if transitioned {
                "In Progress".to_string()
            } else {
                "Open".to_string()
            },
            status_category: if transitioned {
                "indeterminate".to_string()
            } else {
                "new".to_string()
            },
            priority: resolved_priority.unwrap_or_else(|| "P3".to_string()),
            issue_type,
            assignee: None,
            reporter: None,
            labels: clean_labels,
            updated: Utc::now().to_rfc3339(),
            created: Utc::now().to_rfc3339(),
            description: formatted_desc.clone(),
            comment_count: 0,
            browse_url: format!("{}/browse/{new_key}", cfg.base_url),
            related_issues: Vec::new(),
            subtasks: parse_subtasks_from_description(&formatted_desc),
        });

    if let Some(ref lk) = linked_issue_key {
        if !issue
            .related_issues
            .iter()
            .any(|r| r.key.eq_ignore_ascii_case(lk))
        {
            issue.related_issues.push(JiraRelatedIssue {
                key: lk.clone(),
                summary: String::new(),
                link_type: "Relates".to_string(),
            });
        }
    }

    // 6. 自動追加至今日每日工作清單（僅限 IEINBUIS-* 且 In Progress，避免清掉既有其他進行中卡片）
    let mut synced_to_calendar = false;
    if req.sync_to_today_work {
        let sync_date = req
            .sync_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
        if let Ok(added) = crate::calendar::append_jira_issue_to_day(repo_root, &sync_date, &issue) {
            synced_to_calendar = added;
        }
    }

    invalidate_jira_search_cache();
    Ok(CreateJiraIssueResponse {
        issue,
        transitioned_to_in_progress: transitioned,
        transition_note,
        linked_issue_key,
        synced_to_calendar,
    })
}

/// 一次批次建立多張 Jira 卡片（每張皆自動指派給自己並轉為 In Progress），完成後統一同步今日工作清單
pub async fn create_jira_issues_batch(
    repo_root: &Path,
    req: BatchCreateJiraIssuesRequest,
) -> Result<BatchCreateJiraIssuesResponse, String> {
    if req.cards.is_empty() {
        return Err("請至少提供一張要建立的 Jira 卡片".to_string());
    }
    let sync_date = req
        .sync_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());

    let mut created = Vec::new();
    let mut failed = Vec::new();

    for mut card in req.cards {
        let title_snapshot = card.summary.clone();
        card.sync_to_today_work = false;
        card.sync_date = Some(sync_date.clone());
        match create_jira_issue(repo_root, card).await {
            Ok(resp) => created.push(resp),
            Err(err) => failed.push(BatchCreateJiraIssueError {
                summary: title_snapshot,
                error: err,
            }),
        }
    }

    let mut synced_to_calendar = false;
    if !created.is_empty() {
        for c in &created {
            if let Ok(true) =
                crate::calendar::append_jira_issue_to_day(repo_root, &sync_date, &c.issue)
            {
                synced_to_calendar = true;
            }
        }
    }

    Ok(BatchCreateJiraIssuesResponse {
        created,
        failed,
        synced_to_calendar,
    })
}

fn extract_first_jira_key(text: &str) -> Option<String> {
    for token in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let parts: Vec<&str> = token.split('-').collect();
        if parts.len() == 2
            && parts[0].len() >= 2
            && parts[0].len() <= 14
            && parts[0].chars().all(|c| c.is_ascii_uppercase())
            && !parts[1].is_empty()
            && parts[1].chars().all(|c| c.is_ascii_digit())
        {
            return Some(token.to_string());
        }
    }
    None
}

fn parse_multi_task_lines(text: &str) -> Vec<String> {
    let mut items = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches(|c: char| matches!(c, '-' | '*' | '•' | '●'))
            .trim();
        // Strip leading "1." / "2)" style numbering
        let cleaned = if let Some((num, rest)) = cleaned.split_once('.') {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                rest.trim()
            } else {
                cleaned
            }
        } else if let Some((num, rest)) = cleaned.split_once(')') {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                rest.trim()
            } else {
                cleaned
            }
        } else {
            cleaned
        };
        if cleaned.chars().count() >= 3 {
            items.push(cleaned.to_string());
        }
    }
    items
}

/// 直接更新單張 Jira 卡片的 Description Sub-tasks（方案 A），寫回 Jira 並立即同步今日月曆工作清單
pub async fn update_jira_issue_subtasks(
    repo_root: &Path,
    issue_key: &str,
    req: JiraUpdateSubtasksRequest,
) -> Result<JiraIssueDetail, String> {
    let key = normalize_issue_key(issue_key)?;
    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;

    let existing = get_jira_issue(repo_root, &key).await?;
    let next_desc = upsert_subtasks_in_description(
        &existing.issue.description,
        &req.subtasks,
        cfg.api_version != "3",
    );

    let url = format!("{}/rest/api/{}/issue/{key}", cfg.base_url, cfg.api_version);
    let payload = if cfg.api_version == "3" {
        json!({
            "fields": {
                "description": {
                    "type": "doc",
                    "version": 1,
                    "content": [{
                        "type": "paragraph",
                        "content": [{ "type": "text", "text": next_desc }]
                    }]
                }
            }
        })
    } else {
        json!({ "fields": { "description": next_desc } })
    };

    let resp = apply_auth(client.put(&url), &cfg)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("更新 {key} Sub-tasks 失敗：{e}"))?;
    let _ = parse_jira_json_response(resp).await?;
    invalidate_jira_search_cache();

    let updated = get_jira_issue(repo_root, &key).await?;
    let sync_date = req
        .sync_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string());
    let _ = crate::calendar::sync_single_jira_issue_to_day(repo_root, &sync_date, &updated.issue);
    Ok(updated)
}

async fn transition_jira_issue_by_name(
    client: &reqwest::Client,
    cfg: &JiraConfig,
    issue_key: &str,
    target_status: &str,
) -> Result<bool, String> {
    let want = target_status.trim().to_lowercase();
    if want.is_empty() {
        return Ok(false);
    }
    let trans_url = format!(
        "{}/rest/api/{}/issue/{issue_key}/transitions",
        cfg.base_url, cfg.api_version
    );
    let resp = apply_auth(client.get(&trans_url), cfg)
        .send()
        .await
        .map_err(|e| format!("查詢 {issue_key} 狀態轉換失敗：{e}"))?;
    let val = parse_jira_json_response(resp).await?;
    let target_id = val
        .get("transitions")
        .and_then(|t| t.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|tr| {
                let tid = tr.get("id").and_then(|v| v.as_str())?;
                let tname = tr
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let to_name = tr
                    .pointer("/to/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let to_cat = tr
                    .pointer("/to/statusCategory/key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let matched = to_name == want
                    || tname == want
                    || to_name.contains(&want)
                    || tname.contains(&want)
                    || ((want.contains("progress") || want.contains("進行"))
                        && to_cat == "indeterminate")
                    || ((want.contains("done") || want.contains("完成") || want.contains("close"))
                        && to_cat == "done");
                if matched {
                    Some(tid.to_string())
                } else {
                    None
                }
            })
        });

    let Some(tid) = target_id else {
        return Ok(false);
    };
    let tr_resp = apply_auth(client.post(&trans_url), cfg)
        .json(&json!({ "transition": { "id": tid } }))
        .send()
        .await
        .map_err(|e| format!("切換 {issue_key} 狀態失敗：{e}"))?;
    let _ = parse_jira_json_response(tr_resp).await?;
    Ok(true)
}

/// 執行使用者確認後的 Jira Implementation Plan（支援建立單卡／多卡與修改特定卡，自動寫入 Sub-tasks 並同步月曆工作清單）
pub async fn execute_jira_plan(
    repo_root: &Path,
    req: ExecuteJiraPlanRequest,
) -> Result<ExecuteJiraPlanResponse, String> {
    if req.plan.actions.is_empty() {
        return Err("Implementation Plan 中沒有任何要執行的 Jira 動作".to_string());
    }

    let sync_date = req
        .sync_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());

    let mut results: Vec<ExecuteJiraPlanItemResult> = Vec::new();
    let mut succeeded_count = 0usize;
    let mut failed_count = 0usize;

    for action in req.plan.actions {
        let kind = action.kind.trim().to_lowercase();
        if kind == "update_issue" {
            let raw_key = action.issue_key.as_deref().unwrap_or("").trim();
            let title_label = action
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(raw_key)
                .to_string();

            let key = match normalize_issue_key(raw_key) {
                Ok(k) => k,
                Err(e) => {
                    failed_count += 1;
                    results.push(ExecuteJiraPlanItemResult {
                        kind: "update_issue".to_string(),
                        issue_key: None,
                        summary: title_label,
                        ok: false,
                        message: e,
                    });
                    continue;
                }
            };

            let update_res: Result<String, String> = async {
                let cfg = ensure_ready_config(repo_root)?;
                let client = build_http_client(&cfg)?;
                let existing = get_jira_issue(repo_root, &key).await?;

                let mut fields = serde_json::Map::new();
                if let Some(new_sum) = action
                    .summary
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != existing.issue.summary.trim())
                {
                    fields.insert("summary".to_string(), json!(new_sum));
                }
                let update_proj = key.split('-').next().unwrap_or("");
                let update_meta = if !update_proj.is_empty() {
                    get_project_create_meta(repo_root, update_proj).await.ok()
                } else {
                    None
                };
                if let Some(raw_prio) = action
                    .priority
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let mapped_prio = match update_meta.as_ref() {
                        Some(m) => resolve_jira_priority(Some(raw_prio), &m.allowed_priorities),
                        None => Some(raw_prio.to_string()),
                    };
                    if let Some(prio) = mapped_prio {
                        fields.insert("priority".to_string(), json!({ "name": prio }));
                    }
                }
                if let Some(valid_eta) = action.finish_eta.as_deref().and_then(normalize_ymd) {
                    if let Some(ref m) = update_meta {
                        for rdf in &m.required_date_fields {
                            fields.insert(rdf.field_id.clone(), json!(valid_eta));
                        }
                    }
                }

                // 計算更新後的 Description（正文 ＋ 結構化 Sub-tasks 區塊）
                let mut desc_changed = false;
                let mut next_desc = existing.issue.description.clone();
                let mode = action
                    .description_mode
                    .as_deref()
                    .unwrap_or("keep")
                    .trim()
                    .to_lowercase();

                if let Some(raw_d) = action
                    .description
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let formatted = if cfg.api_version != "3" {
                        markdown_to_jira_wiki(raw_d)
                    } else {
                        raw_d.to_string()
                    };
                    if mode == "replace" {
                        next_desc = formatted;
                        desc_changed = true;
                    } else if mode == "append" {
                        let prev = next_desc.trim();
                        next_desc = if prev.is_empty() {
                            formatted
                        } else {
                            format!("{prev}\n\n----\n{formatted}")
                        };
                        desc_changed = true;
                    }
                }

                if !action.subtasks.is_empty() {
                    next_desc = upsert_subtasks_in_description(
                        &next_desc,
                        &action.subtasks,
                        cfg.api_version != "3",
                    );
                    desc_changed = true;
                }

                if desc_changed {
                    if cfg.api_version == "3" {
                        fields.insert(
                            "description".to_string(),
                            json!({
                                "type": "doc",
                                "version": 1,
                                "content": [{
                                    "type": "paragraph",
                                    "content": [{ "type": "text", "text": next_desc }]
                                }]
                            }),
                        );
                    } else {
                        fields.insert("description".to_string(), json!(next_desc));
                    }
                }

                if !fields.is_empty() {
                    let url = format!("{}/rest/api/{}/issue/{key}", cfg.base_url, cfg.api_version);
                    let resp = apply_auth(client.put(&url), &cfg)
                        .json(&json!({ "fields": Value::Object(fields) }))
                        .send()
                        .await
                        .map_err(|e| format!("更新 {key} 欄位失敗：{e}"))?;
                    let _ = parse_jira_json_response(resp).await?;
                }

                if let Some(cmt) = action
                    .comment
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let _ = add_jira_comment(
                        repo_root,
                        &key,
                        JiraAddCommentRequest {
                            body: cmt.to_string(),
                            convert_markdown: true,
                        },
                    )
                    .await?;
                }

                let mut extra_notes: Vec<String> = Vec::new();
                if let Some(st) = action
                    .transition_status
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    if let Ok(true) = transition_jira_issue_by_name(&client, &cfg, &key, st).await {
                        extra_notes.push(format!("狀態→{st}"));
                    }
                }
                if !action.subtasks.is_empty() {
                    extra_notes.push(format!("已更新 {} 項 Sub-tasks", action.subtasks.len()));
                }

                Ok(if extra_notes.is_empty() {
                    format!("已更新 {key}")
                } else {
                    format!("已更新 {key}（{}）", extra_notes.join("、"))
                })
            }
            .await;

            match update_res {
                Ok(msg) => {
                    succeeded_count += 1;
                    results.push(ExecuteJiraPlanItemResult {
                        kind: "update_issue".to_string(),
                        issue_key: Some(key),
                        summary: title_label,
                        ok: true,
                        message: msg,
                    });
                }
                Err(err) => {
                    failed_count += 1;
                    results.push(ExecuteJiraPlanItemResult {
                        kind: "update_issue".to_string(),
                        issue_key: Some(key),
                        summary: title_label,
                        ok: false,
                        message: err,
                    });
                }
            }
        } else {
            // Default: create_issue
            let proj = action
                .project_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("IEINBUIS")
                .to_uppercase();
            let sum = action
                .summary
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let mut action = action;
            ensure_final_mr_subtask(&mut action.subtasks);
            let sub_cnt = action.subtasks.len();
            let create_req = CreateJiraIssueRequest {
                project_key: proj,
                issue_type: action.issue_type.clone(),
                summary: sum.clone(),
                description: action.description.unwrap_or_default(),
                priority: action.priority.clone(),
                finish_eta: Some(normalize_finish_eta(action.finish_eta.as_deref())),
                labels: action.labels,
                link_issue_key: action.link_issue_key,
                transition_to_in_progress: true,
                convert_markdown: true,
                sync_to_today_work: false,
                sync_date: Some(sync_date.clone()),
                subtasks: action.subtasks,
            };

            match create_jira_issue(repo_root, create_req).await {
                Ok(created) => {
                    succeeded_count += 1;
                    let sub_note = if sub_cnt > 0 {
                        format!("（含 {sub_cnt} 項 Sub-tasks）")
                    } else {
                        String::new()
                    };
                    results.push(ExecuteJiraPlanItemResult {
                        kind: "create_issue".to_string(),
                        issue_key: Some(created.issue.key.clone()),
                        summary: created.issue.summary,
                        ok: true,
                        message: format!("已建立 {} · {}{}", created.issue.key, created.issue.status, sub_note),
                    });
                }
                Err(err) => {
                    failed_count += 1;
                    results.push(ExecuteJiraPlanItemResult {
                        kind: "create_issue".to_string(),
                        issue_key: None,
                        summary: sum,
                        ok: false,
                        message: err,
                    });
                }
            }
        }
    }

    let mut synced_to_calendar = false;
    if succeeded_count > 0 {
        if let Ok(sync_res) = sync_jira_to_calendar_day(repo_root, Some(&sync_date)).await {
            synced_to_calendar = sync_res.synced;
        }
    }

    invalidate_jira_search_cache();
    Ok(ExecuteJiraPlanResponse {
        results,
        succeeded_count,
        failed_count,
        synced_to_calendar,
    })
}

fn guided_local_jira_discuss(
    req: &JiraGeminiDiscussRequest,
    warning: Option<String>,
) -> JiraGeminiDiscussResponse {
    let user_msgs: Vec<&str> = req
        .messages
        .iter()
        .filter(|m| m.role == "user")
        .map(|m| m.content.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let round = user_msgs.len();
    let combined = user_msgs.join("\n");
    let latest_user = user_msgs.last().copied().unwrap_or("");

    let mentioned_key = extract_first_jira_key(latest_user)
        .or_else(|| extract_first_jira_key(&combined))
        .or_else(|| {
            req.selected_issue_detail
                .as_ref()
                .map(|d| d.issue.key.clone())
        });
    let default_proj = mentioned_key
        .as_deref()
        .and_then(|k| k.split('-').next())
        .map(ToString::to_string)
        .or_else(|| req.existing_project_keys.first().cloned())
        .unwrap_or_else(|| "IEINBUIS".to_string());

    if round == 0 {
        return JiraGeminiDiscussResponse {
            mode: "guided_local".to_string(),
            model: "jira-plan-guided".to_string(),
            reply: "嗨！請告訴我你要**建立哪些 Jira 卡片**（單張或多張），或要**修改哪一張特定 Jira 卡片**（含 Sub-tasks），討論清楚後我會產出 Implementation Plan，等你修改並確認後再開始執行！".to_string(),
            phase: "discuss".to_string(),
            plan: req.current_plan.clone(),
            conversation_id: None,
            warning,
        };
    }

    if !req.force_plan && round == 1 && req.current_plan.is_none() {
        return JiraGeminiDiscussResponse {
            mode: "guided_local".to_string(),
            model: "jira-plan-guided".to_string(),
            reply: format!(
                "收到！為了產出精準的 Jira Implementation Plan（預設專案 `{default_proj}`），請確認：\n1. 要**建立新卡**（單張或多張）還是**修改現有單卡**？\n2. 每張卡片底下要拆哪些 **Sub-tasks**？\n\n補充完或直接點擊「產生 Implementation Plan」即可檢視與修改計畫書！"
            ),
            phase: "discuss".to_string(),
            plan: None,
            conversation_id: None,
            warning,
        };
    }

    let lower = combined.to_lowercase();
    let wants_update = (lower.contains("修改")
        || lower.contains("更新")
        || lower.contains("補充")
        || lower.contains("加上 sub")
        || lower.contains("子任務"))
        && mentioned_key.is_some()
        && !lower.contains("建立新卡")
        && !lower.contains("建卡");

    let base_issue_type = if lower.contains("bug") || lower.contains("修復") || lower.contains("錯誤") {
        "Bug"
    } else {
        "Task"
    };
    let base_priority = if lower.contains("緊急") || lower.contains("高優先") || lower.contains("high") {
        "P2"
    } else if lower.contains("低優先") || lower.contains("low") {
        "P5"
    } else {
        "P3"
    };

    let actions: Vec<JiraPlanAction> = if wants_update {
        let target_key = mentioned_key.clone().unwrap_or_else(|| format!("{default_proj}-1"));
        let existing_match = req
            .selected_issue_detail
            .as_ref()
            .filter(|d| d.issue.key.eq_ignore_ascii_case(&target_key))
            .map(|d| &d.issue)
            .or_else(|| {
                req.existing_issues
                    .iter()
                    .find(|i| i.key.eq_ignore_ascii_case(&target_key))
            });
        let mut subtasks: Vec<JiraPlanSubtask> = existing_match
            .map(|iss| {
                iss.subtasks
                    .iter()
                    .map(|s| JiraPlanSubtask {
                        title: s.title.clone(),
                        done: s.done,
                        completed_at: s.completed_at.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        for line in parse_multi_task_lines(latest_user) {
            if !subtasks
                .iter()
                .any(|s| s.title.trim().eq_ignore_ascii_case(line.trim()))
            {
                subtasks.push(JiraPlanSubtask {
                    title: line,
                    done: false,
                    completed_at: None,
                });
            }
        }
        if subtasks.is_empty() {
            subtasks.push(JiraPlanSubtask {
                title: "完成核心實作與測試驗證".to_string(),
                done: false,
                completed_at: None,
            });
        }
        ensure_final_mr_subtask(&mut subtasks);
        vec![JiraPlanAction {
            kind: "update_issue".to_string(),
            issue_key: Some(target_key.clone()),
            project_key: None,
            issue_type: None,
            summary: existing_match.map(|i| i.summary.clone()),
            description: Some(format!("## 更新說明\n{}", latest_user)),
            description_mode: Some("append".to_string()),
            priority: None,
            finish_eta: None,
            labels: Vec::new(),
            link_issue_key: None,
            comment: None,
            transition_status: None,
            subtasks,
            reason: format!("依討論內容修改 {target_key} 並同步 Sub-tasks"),
        }]
    } else {
        let candidate_lines = parse_multi_task_lines(&combined);
        if candidate_lines.len() >= 2 {
            candidate_lines
                .into_iter()
                .take(8)
                .map(|line| {
                    let summary: String = line.chars().take(80).collect();
                    JiraPlanAction {
                        kind: "create_issue".to_string(),
                        issue_key: None,
                        project_key: Some(default_proj.clone()),
                        issue_type: Some(base_issue_type.to_string()),
                        summary: Some(summary.clone()),
                        description: Some(format!("## 任務目標\n{summary}")),
                        description_mode: None,
                        priority: Some(base_priority.to_string()),
                        finish_eta: Some(DEFAULT_FINISH_ETA.to_string()),
                        labels: Vec::new(),
                        link_issue_key: mentioned_key.clone(),
                        comment: None,
                        transition_status: Some("In Progress".to_string()),
                        subtasks: vec![
                            JiraPlanSubtask {
                                title: format!("設計與實作：{summary}"),
                                done: false,
                                completed_at: None,
                            },
                            JiraPlanSubtask {
                                title: "完成驗證並更新進度".to_string(),
                                done: false,
                                completed_at: None,
                            },
                        ],
                        reason: "從工作討論拆分為獨立 In Progress Jira 卡片".to_string(),
                    }
                })
                .collect()
        } else {
            let first_line = user_msgs
                .first()
                .and_then(|s| s.lines().next())
                .unwrap_or("新增工作任務")
                .trim();
            let summary: String = first_line.chars().take(80).collect();
            vec![JiraPlanAction {
                kind: "create_issue".to_string(),
                issue_key: None,
                project_key: Some(default_proj),
                issue_type: Some(base_issue_type.to_string()),
                summary: Some(summary.clone()),
                description: Some(format!("## 任務目標\n{summary}")),
                description_mode: None,
                priority: Some(base_priority.to_string()),
                finish_eta: Some(DEFAULT_FINISH_ETA.to_string()),
                labels: Vec::new(),
                link_issue_key: mentioned_key,
                comment: None,
                transition_status: Some("In Progress".to_string()),
                subtasks: vec![
                    JiraPlanSubtask {
                        title: "確認規格與實作範圍".to_string(),
                        done: false,
                        completed_at: None,
                    },
                    JiraPlanSubtask {
                        title: "完成核心開發與驗證".to_string(),
                        done: false,
                        completed_at: None,
                    },
                ],
                reason: "依討論產出 In Progress Jira 卡片與 Sub-tasks".to_string(),
            }]
        }
    };

    let mut actions = actions;
    for act in &mut actions {
        ensure_final_mr_subtask(&mut act.subtasks);
    }

    let plan = JiraImplementationPlan {
        title: format!("Jira 執行計畫（{} 項操作）", actions.len()),
        summary: "確認無誤後將直接寫入 Jira（含 Sub-tasks，最後一步必為「已提出 MR，並等待 Approve」），並自動同步至月曆工作清單。".to_string(),
        actions,
    };

    JiraGeminiDiscussResponse {
        mode: "guided_local".to_string(),
        model: "jira-plan-guided".to_string(),
        reply: format!(
            "已建立 **Implementation Plan**（共 **{}** 項 Jira 操作，每項皆已列出 Sub-tasks）。\n你可以在右側檢視或直接編輯計畫內容，也可以繼續在對話告訴我要怎麼修改 Plan；確認無誤後按下 **「確認並執行 Plan」** 即可開始執行！",
            plan.actions.len()
        ),
        phase: "plan_ready".to_string(),
        plan: Some(plan),
        conversation_id: None,
        warning,
    }
}

fn extract_json_object_slice(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find("```json") {
        let after = &trimmed[idx + 7..];
        if let Some(end) = after.find("```") {
            let block = after[..end].trim();
            if block.starts_with('{') && block.ends_with('}') {
                return Some(block);
            }
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            return Some(&trimmed[start..=end]);
        }
    }
    None
}

fn parse_llm_jira_response(
    raw_text: &str,
    mode: &str,
    model: String,
    conversation_id: Option<String>,
    warning: Option<String>,
) -> JiraGeminiDiscussResponse {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RawGeminiPlanResp {
        reply: String,
        #[serde(default)]
        phase: Option<String>,
        #[serde(default)]
        plan: Option<JiraImplementationPlan>,
    }

    let cleaned = raw_text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let parsed = serde_json::from_str::<RawGeminiPlanResp>(cleaned)
        .ok()
        .or_else(|| {
            extract_json_object_slice(raw_text)
                .and_then(|s| serde_json::from_str::<RawGeminiPlanResp>(s).ok())
        });

    match parsed {
        Some(mut parsed) => {
            if let Some(ref mut plan) = parsed.plan {
                for act in &mut plan.actions {
                    ensure_final_mr_subtask(&mut act.subtasks);
                }
            }
            let has_plan = parsed
                .plan
                .as_ref()
                .map(|p| !p.actions.is_empty())
                .unwrap_or(false);
            let phase = if has_plan {
                "plan_ready".to_string()
            } else {
                parsed.phase.unwrap_or_else(|| "discuss".to_string())
            };
            JiraGeminiDiscussResponse {
                mode: mode.to_string(),
                model,
                reply: parsed.reply,
                phase,
                plan: if has_plan { parsed.plan } else { None },
                conversation_id,
                warning,
            }
        }
        None => JiraGeminiDiscussResponse {
            mode: mode.to_string(),
            model,
            reply: if raw_text.trim().is_empty() {
                "請補充要建立或修改的 Jira 卡片需求，或點擊「產生 Implementation Plan」。".to_string()
            } else {
                raw_text.trim().to_string()
            },
            phase: "discuss".to_string(),
            plan: None,
            conversation_id,
            warning,
        },
    }
}

/// 精簡專注版 Jira「詢問 Gemini」：詢問 → 建立 Implementation Plan → 修改 Plan → 確認後執行
pub async fn run_jira_gemini_discuss(
    repo_root: &Path,
    req: JiraGeminiDiscussRequest,
) -> JiraGeminiDiscussResponse {
    if req.prefer_local_only {
        return guided_local_jira_discuss(&req, None);
    }

    let proj_hint = if req.existing_project_keys.is_empty() {
        "IEINBUIS".to_string()
    } else {
        req.existing_project_keys.join(", ")
    };

    let open_issues_summary = if req.existing_issues.is_empty() {
        "（目前無指派給使用者的未完成卡片）".to_string()
    } else {
        req.existing_issues
            .iter()
            .take(30)
            .map(|i| {
                let subs = if i.subtasks.is_empty() {
                    String::new()
                } else {
                    let s_list = i
                        .subtasks
                        .iter()
                        .map(|s| format!("{} {}", if s.done { "[已完成]" } else { "[進行中]" }, s.title))
                        .collect::<Vec<_>>()
                        .join("；");
                    format!(" | Sub-tasks: {s_list}")
                };
                format!("- [{}] {}（{} / {}）{}", i.key, i.summary, i.status, i.priority, subs)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let selected_detail_block = if let Some(ref detail) = req.selected_issue_detail {
        let iss = &detail.issue;
        let desc_snippet: String = iss.description.chars().take(1500).collect();
        let subs_block = if iss.subtasks.is_empty() {
            "（無 Sub-tasks）".to_string()
        } else {
            iss.subtasks
                .iter()
                .map(|s| format!("- [{}] {}", if s.done { "x" } else { " " }, s.title))
                .collect::<Vec<_>>()
                .join("\n")
        };
        format!(
            "目前選中單卡：{} | 標題：{} | 狀態：{} | 優先級：{}\n既有 Sub-tasks：\n{}\n原描述：\n{}",
            iss.key, iss.summary, iss.status, iss.priority, subs_block, desc_snippet
        )
    } else {
        "（目前未特別選取單卡）".to_string()
    };

    let current_plan_block = if let Some(ref p) = req.current_plan {
        format!(
            "\n=== 目前已有之 Implementation Plan（若使用者要求修改請在此基礎上修訂並回傳完整新版 plan） ===\n{}",
            serde_json::to_string_pretty(p).unwrap_or_default()
        )
    } else {
        String::new()
    };

    let gitlab_wiki_context = crate::wiki_hub::build_gemini_gitlab_context(
        repo_root,
        if req.selected_gitlab_project_ids.is_empty() {
            None
        } else {
            Some(&req.selected_gitlab_project_ids)
        },
    );

    let system_prompt = format!(
        "你是專屬於 Jira × GitLab 協作的 AI 規劃助理（繁體中文、精準務實）。\n\
        不要讀取任何檔案或執行任何工具，只依據以下資訊回答。\n\
        你的功能範圍「嚴格僅限於 Jira」：\n\
        1. 建立單張或多張 Jira 卡片（create_issue，建立後自動轉 In Progress）。\n\
        2. 修改特定既有 Jira 卡片（update_issue：修改標題、附加或覆寫描述、更新 Sub-tasks、新增進度留言或切換狀態）。\n\
        工作流程為：詢問討論（discuss）→ 產出 Implementation Plan（plan_ready）→ 依使用者意見修改 Plan → 由使用者確認後系統自動執行。\n\
        **重要規則（必須嚴格遵守）**：\n\
        - **GitLab 專案對應**：每張新建 Jira 卡片必對應至下方 GitLab 知識庫中的**至少一個 GitLab Project**，請在 `description` 最開頭清楚標註 `GitLab Project: <path_with_namespace>`，並**根據該專案實際架構、目錄與需求拆解具體可執行的完成步驟**。\n\
        - **必備最後一步 Sub-task**：每一張新建或修改的卡片，其 `subtasks` 陣列的**最後一項固定必須為** `{{\"title\":\"已提出 MR，並等待 Approve\",\"done\":false}}`。\n\
        - 產出或修改 Implementation Plan 時，必須明確列出具體可執行的 `subtasks` 陣列，以便寫入 Jira 並同步呈現於「月曆紀錄 → 工作清單」。\n\
        - 修改既有卡片的 `subtasks` 時，**絕不可刪除或隱藏已經 `done: true` 的子任務**，必須完整保留！\n\
        - 已知專案 Project Key：{proj_hint}。\n\n\
        === 關聯 GitLab 專案與 Wiki-Doc 知識庫 ===\n{gitlab_wiki_context}\n\n\
        === 目前指派給使用者的未完成 Jira 卡片 ===\n{open_issues_summary}\n\n\
        === 選中卡片詳情 ===\n{selected_detail_block}{current_plan_block}\n\n\
        請嚴格只回傳 JSON 物件（不要加上其他多餘前綴文字）：\n\
        {{\
          \"reply\": \"繁體中文回覆（支援 Markdown）\",\
          \"phase\": \"discuss\" | \"plan_ready\",\
          \"plan\": null | {{\
            \"title\": \"計畫標題\",\
            \"summary\": \"簡要說明本次將執行哪些 Jira 異動\",\
            \"actions\": [\
              {{\
                \"kind\": \"create_issue\" | \"update_issue\",\
                \"issueKey\": null | \"IEINBUIS-1973\",\
                \"projectKey\": \"IEINBUIS\",\
                \"issueType\": \"Task\" | \"Bug\",\
                \"summary\": \"卡片標題\",\
                \"description\": \"卡片描述（不含 Sub-tasks，Sub-tasks 請統一列在 subtasks 陣列）\",\
                \"descriptionMode\": \"keep\" | \"append\" | \"replace\",\
                \"priority\": \"P1\" | \"P2\" | \"P3\" | \"P4\" | \"P5\",\
                \"finishEta\": \"2030-01-01\",\
                \"labels\": [],\
                \"linkIssueKey\": null | \"IEINBUIS-1171\",\
                \"comment\": null | \"選填留言\",\
                \"transitionStatus\": null | \"In Progress\" | \"Done\",\
                \"subtasks\": [{{\"title\": \"具體子任務\", \"done\": false}}],\
                \"reason\": \"此步驟原因說明\"\
              }}\
            ]\
          }}\
        }}"
    );

    let mut transcript_lines: Vec<String> = req
        .messages
        .iter()
        .filter(|m| !m.content.trim().is_empty())
        .map(|m| {
            let speaker = if m.role == "user" { "使用者" } else { "Gemini" };
            format!("{speaker}：{}", m.content.trim())
        })
        .collect();
    if transcript_lines.is_empty() {
        transcript_lines.push("使用者：請協助我規劃 Jira 卡片與 Sub-tasks。".to_string());
    }
    if req.force_plan {
        transcript_lines.push(
            "使用者：請立即根據以上討論建立完整的 Implementation Plan（phase 設為 \"plan_ready\"，務必把每張卡的 subtasks 都列出來）。"
                .to_string(),
        );
    }

    // 1. 優先使用 nina-sui 已登入的 Google 帳號（原生 OAuth 2.0 + generative-language Scope）呼叫官方 Gemini API
    let oauth_user_prompt = format!("=== 對話紀錄 ===\n{}", transcript_lines.join("\n\n"));
    let oauth_model = std::env::var("NINA_GEMINI_MODEL")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| crate::google_auth::DEFAULT_GEMINI_MODEL.to_string());
    let oauth_res = crate::google_auth::call_gemini_with_google_oauth(
        repo_root,
        Some(&system_prompt),
        &oauth_user_prompt,
        false,
        65,
    )
    .await;
    let oauth_err = match oauth_res {
        Ok(text) if !text.trim().is_empty() => {
            return parse_llm_jira_response(
                &text,
                "google_oauth_gemini",
                format!("Google Gemini · {oauth_model}"),
                req.conversation_id.clone(),
                None,
            );
        }
        Ok(_) => Some("Google Gemini 未回傳文字內容".to_string()),
        Err(err) => Some(err.message().to_string()),
    };

    // 2. 次選：若使用者另有自備 Gemini API Key，直接呼叫 Gemini API
    let (maybe_key, model, _source) =
        crate::calendar::resolve_gemini_credentials(repo_root, None, None);

    let Some(api_key) = maybe_key else {
        return guided_local_jira_discuss(&req, oauth_err);
    };

    let mut contents: Vec<Value> = req
        .messages
        .iter()
        .filter(|m| !m.content.trim().is_empty())
        .map(|m| {
            let role = if m.role == "user" { "user" } else { "model" };
            json!({ "role": role, "parts": [{ "text": m.content.trim() }] })
        })
        .collect();
    if contents.is_empty() {
        contents.push(json!({
            "role": "user",
            "parts": [{ "text": transcript_lines.join("\n") }]
        }));
    } else if req.force_plan {
        contents.push(json!({
            "role": "user",
            "parts": [{ "text": "請立即根據以上討論建立完整的 Implementation Plan（phase=\"plan_ready\"，務必列出每張卡的 subtasks）。" }]
        }));
    }

    let endpoint = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );
    let body = json!({
        "systemInstruction": { "parts": [{ "text": system_prompt }] },
        "contents": contents,
        "generationConfig": { "temperature": 0.35, "responseMimeType": "application/json" }
    });

    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
    else {
        return guided_local_jira_discuss(&req, Some("建立 HTTP 連線失敗，已改用本機引導模式".to_string()));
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
            return guided_local_jira_discuss(
                &req,
                Some(format!("連線 Gemini API 失敗，已切換為本機引導模式：{e}")),
            );
        }
    };

    if !resp.status().is_success() {
        let st = resp.status();
        return guided_local_jira_discuss(
            &req,
            Some(format!("Gemini API 回傳 HTTP {st}，已切換為本機引導模式")),
        );
    }

    let Ok(payload) = resp.json::<Value>().await else {
        return guided_local_jira_discuss(&req, Some("解析 Gemini 回應失敗，已切換為本機引導模式".to_string()));
    };

    let raw_text = payload
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    parse_llm_jira_response(raw_text, "gemini_api", model, None, None)
}

/// 查詢指派給目前使用者的未完成 Jira 卡片，並嚴格同步 IEINBUIS-* 且 In Progress 至指定日期的工作清單
pub async fn sync_jira_to_calendar_day(
    repo_root: &Path,
    date: Option<&str>,
) -> Result<crate::calendar::JiraWorkSyncResult, String> {
    let date_key = date
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());

    let cfg = load_jira_config(repo_root);
    if cfg.base_url.is_empty() || cfg.secret.is_none() {
        return Ok(crate::calendar::JiraWorkSyncResult {
            synced: false,
            date: date_key,
            message: "尚未設定 Jira 連線，略過自動同步".to_string(),
            ..Default::default()
        });
    }

    // 拉取指派給自己的未完成卡片 + 近 1 天內更新者（讓今日剛切換為 Done 的卡片也能保留在當日快照中）
    let jql = "assignee = currentUser() AND (resolution = Unresolved OR updated >= -1d) ORDER BY updated DESC";
    let search = search_jira_issues(repo_root, Some(jql), 60).await?;
    crate::calendar::sync_jira_issues_to_day(repo_root, &date_key, &search.issues)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn jira_config_masking_drafts_and_markdown_conversion() {
        let dir = tempdir().unwrap();

        let pub_cfg = update_jira_config(
            dir.path(),
            UpdateJiraConfigRequest {
                base_url: "https://jira.internal.corp/".to_string(),
                auth_mode: "pat".to_string(),
                username: None,
                secret: Some("super-secret-pat-token-1234".to_string()),
                clear_secret: false,
                default_jql: None,
                ignore_tls_errors: true,
                api_version: Some("2".to_string()),
            },
        )
        .unwrap();

        assert!(pub_cfg.configured);
        assert_eq!(pub_cfg.base_url, "https://jira.internal.corp");
        assert!(pub_cfg.has_secret);
        assert!(pub_cfg.ignore_tls_errors);
        assert_eq!(pub_cfg.masked_secret.as_deref(), Some("supe••••1234"));

        // Draft persistence
        let saved = save_jira_draft(dir.path(), "ops-42", "## 整理進度\n- [x] 完成測試").unwrap();
        assert_eq!(saved.key, "OPS-42");
        let drafts = load_jira_drafts(dir.path());
        assert_eq!(drafts.get("OPS-42").unwrap().content, "## 整理進度\n- [x] 完成測試");

        // Markdown to Jira Wiki conversion
        let wiki = markdown_to_jira_wiki("## 標題\n- **重點** 與 `code`\n- [x] 已完成\n```rust\nlet x = 1;\n```");
        assert!(wiki.contains("h2. 標題"));
        assert!(wiki.contains("* *重點* 與 {{code}}"));
        assert!(wiki.contains("* (/) 已完成"));
        assert!(wiki.contains("{code:rust}"));
    }

    #[test]
    fn jira_description_subtasks_upsert_and_parse_preserves_body_and_done_items() {
        let orig = "h2. 任務目標\n重構模組\n\nh2. 備註\n保留此段";
        let subs = vec![
            JiraPlanSubtask {
                title: "完成 API 設計".to_string(),
                done: true,
                completed_at: Some("2026-12-05".to_string()),
            },
            JiraPlanSubtask {
                title: "實作整合測試".to_string(),
                done: false,
                completed_at: None,
            },
        ];
        let updated = upsert_subtasks_in_description(orig, &subs, true);
        assert!(updated.contains("重構模組"));
        assert!(updated.contains("保留此段"));
        assert!(updated.contains("h3. Sub-tasks"));
        assert!(updated.contains("* (/) 完成 API 設計 (2026-12-05)"));
        assert!(updated.contains("* ( ) 實作整合測試"));

        let parsed = parse_subtasks_from_description(&updated);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].title, "完成 API 設計");
        assert!(parsed[0].done);
        assert_eq!(parsed[0].completed_at.as_deref(), Some("2026-12-05"));
        assert_eq!(parsed[1].title, "實作整合測試");
        assert!(!parsed[1].done);
        assert_eq!(parsed[1].completed_at, None);

        // 再次原地更新：未提供 completed_at 的已完成舊項應自動保留原完成日 2026-12-05
        let subs2 = vec![
            JiraPlanSubtask {
                title: "完成 API 設計".to_string(),
                done: true,
                completed_at: None,
            },
            JiraPlanSubtask {
                title: "實作整合測試".to_string(),
                done: true,
                completed_at: Some("2026-12-08".to_string()),
            },
        ];
        let updated2 = upsert_subtasks_in_description(&updated, &subs2, true);
        assert_eq!(updated2.matches("h3. Sub-tasks").count(), 1);
        let parsed2 = parse_subtasks_from_description(&updated2);
        assert_eq!(parsed2.iter().filter(|s| s.done).count(), 2);
        assert_eq!(parsed2[0].completed_at.as_deref(), Some("2026-12-05"));
        assert_eq!(parsed2[1].completed_at.as_deref(), Some("2026-12-08"));
    }

    #[test]
    fn jira_priority_issue_type_and_finish_eta_helpers_match_qnap_schema() {
        let p_scheme = vec![
            "P1".to_string(),
            "P2".to_string(),
            "P3".to_string(),
            "P4".to_string(),
            "P5".to_string(),
        ];
        assert_eq!(resolve_jira_priority(Some("High"), &p_scheme).as_deref(), Some("P2"));
        assert_eq!(resolve_jira_priority(Some("Medium"), &p_scheme).as_deref(), Some("P3"));
        assert_eq!(resolve_jira_priority(Some("Low"), &p_scheme).as_deref(), Some("P5"));
        assert_eq!(resolve_jira_priority(Some("P1"), &p_scheme).as_deref(), Some("P1"));

        let types = vec!["Task".to_string(), "Bug".to_string()];
        assert_eq!(resolve_jira_issue_type(Some("Story"), &types), "Task");
        assert_eq!(resolve_jira_issue_type(Some("Bug"), &types), "Bug");

        assert_eq!(normalize_finish_eta(None), "2030-01-01");
        assert_eq!(normalize_finish_eta(Some("invalid")), "2030-01-01");
        assert_eq!(normalize_finish_eta(Some("2026-12-31")), "2026-12-31");
    }
}
