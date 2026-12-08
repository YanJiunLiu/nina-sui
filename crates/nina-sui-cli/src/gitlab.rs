use reqwest::header::{HeaderMap, HeaderValue, ACCEPT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

pub const DEFAULT_GITLAB_BASE_URL: &str = "https://gitlab.ieisw3.com:8000";

fn default_base_url() -> String {
    DEFAULT_GITLAB_BASE_URL.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabConfig {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default = "default_true")]
    pub ignore_tls_errors: bool,
    #[serde(default)]
    pub default_group: String,
}

fn default_true() -> bool {
    true
}

impl Default for GitLabConfig {
    fn default() -> Self {
        Self {
            base_url: default_base_url(),
            token: None,
            ignore_tls_errors: true,
            default_group: String::new(),
        }
    }
}

/// 跨電腦 Google Drive 同步用的去敏設定檔（絕不含 PAT Token）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitLabProfilePortable {
    #[serde(default)]
    pub base_url: String,
    #[serde(default = "default_true")]
    pub ignore_tls_errors: bool,
    #[serde(default)]
    pub default_group: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabConfigPublic {
    pub configured: bool,
    pub base_url: String,
    pub has_token: bool,
    pub masked_token: Option<String>,
    pub ignore_tls_errors: bool,
    pub default_group: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGitLabConfigRequest {
    pub base_url: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub clear_token: bool,
    #[serde(default = "default_true")]
    pub ignore_tls_errors: bool,
    #[serde(default)]
    pub default_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabConnectionTestResult {
    pub ok: bool,
    pub username: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabProjectSummary {
    pub id: u64,
    pub name: String,
    pub path_with_namespace: String,
    pub description: String,
    pub default_branch: String,
    pub web_url: String,
    pub last_activity_at: String,
    pub visibility: String,
    pub open_issues_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabMergeRequestSummary {
    pub id: u64,
    pub iid: u64,
    pub project_id: u64,
    pub project_name: String,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub source_branch: String,
    pub target_branch: String,
    pub author_name: String,
    pub web_url: String,
    pub updated_at: String,
    pub pipeline_status: Option<String>,
    pub has_conflicts: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabPipelineSummary {
    pub id: u64,
    pub iid: Option<u64>,
    pub project_id: u64,
    pub status: String,
    pub ref_name: String,
    pub sha: String,
    pub web_url: String,
    pub updated_at: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabIssueSummary {
    pub id: u64,
    pub iid: u64,
    pub project_id: u64,
    pub project_name: String,
    pub title: String,
    pub state: String,
    pub author_name: String,
    pub web_url: String,
    pub updated_at: String,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabTodoItem {
    pub id: u64,
    pub action_name: String,
    pub target_type: String,
    pub target_title: String,
    pub target_url: String,
    pub project_name: String,
    pub author_name: String,
    pub body: String,
    pub state: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabEventItem {
    pub id: u64,
    pub action_name: String,
    pub target_type: String,
    pub target_title: String,
    pub author_name: String,
    pub project_id: Option<u64>,
    pub push_ref: Option<String>,
    pub push_commit_title: Option<String>,
    pub push_commit_count: Option<u64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabGroupSummary {
    pub id: u64,
    pub name: String,
    pub full_path: String,
    pub description: String,
    pub web_url: String,
    pub visibility: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabTreeEntry {
    pub id: String,
    pub name: String,
    /// "tree" | "blob"
    pub entry_type: String,
    pub path: String,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabBlobContent {
    pub path: String,
    pub ref_name: String,
    pub content: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabBranchSummary {
    pub name: String,
    pub default: bool,
    pub protected: bool,
    pub merged: bool,
    pub commit_short_id: String,
    pub commit_title: String,
    pub commit_author: String,
    pub committed_date: String,
    pub web_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabCommitSummary {
    pub id: String,
    pub short_id: String,
    pub title: String,
    pub author_name: String,
    pub authored_date: String,
    pub web_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabJobSummary {
    pub id: u64,
    pub name: String,
    pub stage: String,
    pub status: String,
    pub duration: Option<f64>,
    pub web_url: String,
    pub runner_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabMrChange {
    pub old_path: String,
    pub new_path: String,
    pub new_file: bool,
    pub deleted_file: bool,
    pub renamed_file: bool,
    pub diff: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabNoteItem {
    pub id: u64,
    pub body: String,
    pub author_name: String,
    pub author_username: String,
    pub system: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabMrDetail {
    pub summary: GitLabMergeRequestSummary,
    pub description: String,
    pub merge_status: String,
    pub changes_count: String,
    pub changes: Vec<GitLabMrChange>,
    pub notes: Vec<GitLabNoteItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabSnippetSummary {
    pub id: u64,
    pub title: String,
    pub file_name: String,
    pub description: String,
    pub visibility: String,
    pub author_name: String,
    pub web_url: String,
    pub raw_url: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabDashboardSummary {
    pub open_mrs_count: usize,
    pub pending_todos_count: usize,
    pub open_issues_count: usize,
    pub projects_count: usize,
    pub groups_count: usize,
    pub recent_mrs: Vec<GitLabMergeRequestSummary>,
    pub todos: Vec<GitLabTodoItem>,
    pub events: Vec<GitLabEventItem>,
    pub groups: Vec<GitLabGroupSummary>,
}

pub fn gitlab_config_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("gitlab_config.json")
}

fn mask_secret(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}••••{suffix}")
}

fn normalize_base_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

pub fn load_gitlab_config(repo_root: &Path) -> GitLabConfig {
    let path = gitlab_config_path(repo_root);
    let mut cfg: GitLabConfig = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if cfg.base_url.is_empty() {
        if let Ok(env_url) = std::env::var("GITLAB_BASE_URL") {
            cfg.base_url = normalize_base_url(&env_url);
        }
    }
    if cfg.base_url.is_empty() {
        cfg.base_url = default_base_url();
    }
    if cfg.token.is_none() {
        if let Ok(env_tok) = std::env::var("GITLAB_TOKEN") {
            let trimmed = env_tok.trim();
            if !trimmed.is_empty() {
                cfg.token = Some(trimmed.to_string());
            }
        }
    }
    cfg.base_url = normalize_base_url(&cfg.base_url);
    cfg
}

pub fn export_gitlab_profile_portable(repo_root: &Path) -> GitLabProfilePortable {
    let cfg = load_gitlab_config(repo_root);
    GitLabProfilePortable {
        base_url: cfg.base_url,
        ignore_tls_errors: cfg.ignore_tls_errors,
        default_group: cfg.default_group,
    }
}

pub fn merge_gitlab_profile_portable(
    repo_root: &Path,
    profile: &GitLabProfilePortable,
) -> Result<(), String> {
    let mut cfg = load_gitlab_config(repo_root);
    if !profile.base_url.trim().is_empty() {
        cfg.base_url = normalize_base_url(&profile.base_url);
    }
    cfg.ignore_tls_errors = profile.ignore_tls_errors;
    cfg.default_group = profile.default_group.trim().to_string();
    let path = gitlab_config_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("寫入 GitLab 設定失敗：{e}"))?;
    Ok(())
}

pub fn get_gitlab_config_public(repo_root: &Path) -> GitLabConfigPublic {
    let cfg = load_gitlab_config(repo_root);
    let has_token = cfg
        .token
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    GitLabConfigPublic {
        configured: !cfg.base_url.is_empty() && has_token,
        base_url: cfg.base_url,
        has_token,
        masked_token: cfg.token.as_deref().map(mask_secret),
        ignore_tls_errors: cfg.ignore_tls_errors,
        default_group: cfg.default_group,
    }
}

pub fn update_gitlab_config(
    repo_root: &Path,
    req: UpdateGitLabConfigRequest,
) -> Result<GitLabConfigPublic, String> {
    let mut cfg = load_gitlab_config(repo_root);
    let next_url = normalize_base_url(&req.base_url);
    cfg.base_url = if next_url.is_empty() {
        default_base_url()
    } else {
        next_url
    };
    cfg.ignore_tls_errors = req.ignore_tls_errors;
    if let Some(grp) = req.default_group {
        cfg.default_group = grp.trim().to_string();
    }
    if req.clear_token {
        cfg.token = None;
    } else if let Some(tok) = req.token {
        let trimmed = tok.trim();
        if !trimmed.is_empty() {
            if trimmed.starts_with("glft-") {
                return Err("您貼上的是 GitLab Feed Token（glft-...），僅供訂閱 RSS，無法呼叫 REST API。請至 GitLab「Edit profile → Access Tokens」建立 glpat-... 開頭且含 read_api 權限的 Personal Access Token。".to_string());
            }
            if trimmed.starts_with("glim-") {
                return Err("您貼上的是 GitLab Incoming Mail Token（glim-...），無法呼叫 API，請改用 glpat-... 開頭的 Personal Access Token。".to_string());
            }
            cfg.token = Some(trimmed.to_string());
        }
    }
    let path = gitlab_config_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立設定目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化設定失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("儲存 GitLab 設定失敗：{e}"))?;
    Ok(get_gitlab_config_public(repo_root))
}

static GITLAB_HTTP_STRICT: OnceLock<reqwest::Client> = OnceLock::new();
static GITLAB_HTTP_INSECURE: OnceLock<reqwest::Client> = OnceLock::new();

fn shared_gitlab_http_client(ignore_tls: bool) -> Result<reqwest::Client, String> {
    let slot = if ignore_tls {
        &GITLAB_HTTP_INSECURE
    } else {
        &GITLAB_HTTP_STRICT
    };
    if let Some(existing) = slot.get() {
        return Ok(existing.clone());
    }
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(ignore_tls)
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(6)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("建立 HTTP 用戶端失敗：{e}"))?;
    let _ = slot.set(client.clone());
    Ok(client)
}

fn build_gitlab_client(cfg: &GitLabConfig) -> Result<(reqwest::Client, String, HeaderMap), String> {
    if cfg.base_url.is_empty() {
        return Err("尚未設定公司 GitLab 伺服器網址".to_string());
    }
    let token = cfg
        .token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "尚未設定 GitLab Personal Access Token (PAT)".to_string())?;
    if token.starts_with("glft-") {
        return Err("目前儲存的是 Feed Token（glft-...），無法呼叫 GitLab REST API；請改用 Access Tokens 產生的 glpat-...（含 read_api 權限）。".to_string());
    }

    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    let tok_val = HeaderValue::from_str(token).map_err(|_| "GitLab PAT 包含無效字元".to_string())?;
    headers.insert("PRIVATE-TOKEN", tok_val);

    let client = shared_gitlab_http_client(cfg.ignore_tls_errors)?;
    Ok((client, format!("{}/api/v4", cfg.base_url), headers))
}

async fn parse_gitlab_json(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("讀取 GitLab 回應失敗：{e}"))?;
    if !status.is_success() {
        let detail = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| {
                v.get("message")
                    .or_else(|| v.get("error"))
                    .and_then(|x| x.as_str())
                    .map(ToString::to_string)
            })
            .unwrap_or_else(|| text.chars().take(240).collect());
        return Err(format!("GitLab API 錯誤（HTTP {}）：{detail}", status.as_u16()));
    }
    serde_json::from_str::<Value>(&text).map_err(|e| format!("解析 GitLab JSON 失敗：{e}"))
}

pub async fn test_gitlab_connection(repo_root: &Path) -> GitLabConnectionTestResult {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = match build_gitlab_client(&cfg) {
        Ok(triple) => triple,
        Err(msg) => {
            return GitLabConnectionTestResult {
                ok: false,
                username: None,
                name: None,
                email: None,
                message: msg,
            };
        }
    };

    let url = format!("{api_base}/user");
    match client.get(&url).headers(headers).send().await {
        Ok(resp) => match parse_gitlab_json(resp).await {
            Ok(val) => {
                let username = val
                    .get("username")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                let name = val
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                let email = val
                    .get("email")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                GitLabConnectionTestResult {
                    ok: true,
                    username: username.clone(),
                    name: name.clone(),
                    email,
                    message: format!(
                        "連線成功：{} (@{})",
                        name.as_deref().unwrap_or("GitLab 使用者"),
                        username.as_deref().unwrap_or("unknown")
                    ),
                }
            }
            Err(e) => GitLabConnectionTestResult {
                ok: false,
                username: None,
                name: None,
                email: None,
                message: e,
            },
        },
        Err(e) => GitLabConnectionTestResult {
            ok: false,
            username: None,
            name: None,
            email: None,
            message: format!("無法連線至 GitLab 伺服器：{e}"),
        },
    }
}

pub async fn list_gitlab_projects(
    repo_root: &Path,
    search: Option<&str>,
    per_page: usize,
) -> Result<Vec<GitLabProjectSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let limit = per_page.clamp(1, 100);
    let mut query = vec![
        ("membership", "true".to_string()),
        ("order_by", "last_activity_at".to_string()),
        ("sort", "desc".to_string()),
        ("simple", "false".to_string()),
        ("per_page", limit.to_string()),
    ];
    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("search", q.to_string()));
    }
    let url = format!("{api_base}/projects");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("查詢 GitLab 專案失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();

    let group_filter = cfg.default_group.trim().to_lowercase();
    let mut out: Vec<GitLabProjectSummary> = arr
        .into_iter()
        .filter_map(|p| {
            let id = p.get("id")?.as_u64()?;
            let path_with_namespace = p
                .get("path_with_namespace")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !group_filter.is_empty()
                && search.map(str::trim).unwrap_or("").is_empty()
                && !path_with_namespace.to_lowercase().contains(&group_filter)
            {
                return None;
            }
            Some(GitLabProjectSummary {
                id,
                name: p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                path_with_namespace,
                description: p
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                default_branch: p
                    .get("default_branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("main")
                    .to_string(),
                web_url: p
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                last_activity_at: p
                    .get("last_activity_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                visibility: p
                    .get("visibility")
                    .and_then(|v| v.as_str())
                    .unwrap_or("private")
                    .to_string(),
                open_issues_count: p
                    .get("open_issues_count")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0),
            })
        })
        .collect();
    out.sort_by(|a, b| b.last_activity_at.cmp(&a.last_activity_at));
    Ok(out)
}

fn project_name_from_web_url(web_url: &str) -> String {
    if let Some(idx) = web_url.find("/-/") {
        let prefix = &web_url[..idx];
        let parts: Vec<&str> = prefix.split('/').collect();
        if parts.len() >= 2 {
            return format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1]);
        }
    }
    String::new()
}

pub async fn list_gitlab_merge_requests(
    repo_root: &Path,
    scope: Option<&str>,
    state: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<GitLabMergeRequestSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;

    let req_scope = scope.map(str::trim).unwrap_or("assigned_to_me");
    let req_state = state.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("opened");

    let mut query = vec![
        ("state", req_state.to_string()),
        ("order_by", "updated_at".to_string()),
        ("sort", "desc".to_string()),
        ("per_page", "50".to_string()),
    ];

    if req_scope == "reviewer" {
        // 先取目前使用者 username，再用 reviewer_username 查詢
        let user_resp = client
            .get(format!("{api_base}/user"))
            .headers(headers.clone())
            .send()
            .await
            .map_err(|e| format!("讀取目前 GitLab 使用者失敗：{e}"))?;
        let user_val = parse_gitlab_json(user_resp).await?;
        let uname = user_val
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        query.push(("scope", "all".to_string()));
        if !uname.is_empty() {
            query.push(("reviewer_username", uname));
        }
    } else {
        query.push(("scope", req_scope.to_string()));
    }

    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("search", q.to_string()));
    }

    let url = format!("{api_base}/merge_requests");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("查詢 Merge Requests 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();

    let out = arr
        .into_iter()
        .filter_map(|m| {
            let id = m.get("id")?.as_u64()?;
            let iid = m.get("iid")?.as_u64()?;
            let project_id = m.get("project_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let web_url = m
                .get("web_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let project_name = m
                .pointer("/references/full")
                .and_then(|v| v.as_str())
                .and_then(|s| s.split('!').next())
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| project_name_from_web_url(&web_url));
            let labels = m
                .get("labels")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect()
                })
                .unwrap_or_default();
            Some(GitLabMergeRequestSummary {
                id,
                iid,
                project_id,
                project_name,
                title: m.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                state: m.get("state").and_then(|v| v.as_str()).unwrap_or("opened").to_string(),
                draft: m
                    .get("draft")
                    .or_else(|| m.get("work_in_progress"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                source_branch: m
                    .get("source_branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                target_branch: m
                    .get("target_branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                author_name: m
                    .pointer("/author/name")
                    .or_else(|| m.pointer("/author/username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                web_url,
                updated_at: m
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                pipeline_status: m
                    .pointer("/head_pipeline/status")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                has_conflicts: m
                    .get("has_conflicts")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                labels,
            })
        })
        .collect();
    Ok(out)
}

pub async fn list_gitlab_pipelines(
    repo_root: &Path,
    project_id: u64,
    per_page: usize,
) -> Result<Vec<GitLabPipelineSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let limit = per_page.clamp(1, 50);
    let url = format!("{api_base}/projects/{project_id}/pipelines");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("per_page", limit.to_string())])
        .send()
        .await
        .map_err(|e| format!("查詢 CI/CD Pipelines 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();

    let out = arr
        .into_iter()
        .filter_map(|p| {
            let id = p.get("id")?.as_u64()?;
            Some(GitLabPipelineSummary {
                id,
                iid: p.get("iid").and_then(|v| v.as_u64()),
                project_id,
                status: p
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                ref_name: p
                    .get("ref")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                sha: p
                    .get("sha")
                    .and_then(|v| v.as_str())
                    .map(|s| s.chars().take(8).collect())
                    .unwrap_or_default(),
                web_url: p
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                updated_at: p
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                source: p
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

pub async fn list_gitlab_issues(
    repo_root: &Path,
    scope: Option<&str>,
    state: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<GitLabIssueSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let req_scope = scope
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("assigned_to_me");
    let req_state = state
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("opened");

    let mut query = vec![
        ("scope", req_scope.to_string()),
        ("state", req_state.to_string()),
        ("order_by", "updated_at".to_string()),
        ("sort", "desc".to_string()),
        ("per_page", "50".to_string()),
    ];
    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("search", q.to_string()));
    }

    let url = format!("{api_base}/issues");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("查詢 GitLab Issues 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();

    let out = arr
        .into_iter()
        .filter_map(|it| {
            let id = it.get("id")?.as_u64()?;
            let iid = it.get("iid")?.as_u64()?;
            let project_id = it.get("project_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let web_url = it
                .get("web_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let project_name = it
                .pointer("/references/full")
                .and_then(|v| v.as_str())
                .and_then(|s| s.split('#').next())
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| project_name_from_web_url(&web_url));
            let labels = it
                .get("labels")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect()
                })
                .unwrap_or_default();
            Some(GitLabIssueSummary {
                id,
                iid,
                project_id,
                project_name,
                title: it.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                state: it.get("state").and_then(|v| v.as_str()).unwrap_or("opened").to_string(),
                author_name: it
                    .pointer("/author/name")
                    .or_else(|| it.pointer("/author/username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                web_url,
                updated_at: it
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                labels,
            })
        })
        .collect();
    Ok(out)
}

fn encode_gitlab_path_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    for b in raw.as_bytes() {
        let ch = *b as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub async fn list_gitlab_projects_filtered(
    repo_root: &Path,
    search: Option<&str>,
    per_page: usize,
    group_id: Option<u64>,
    starred: bool,
) -> Result<Vec<GitLabProjectSummary>, String> {
    if group_id.is_none() && !starred {
        return list_gitlab_projects(repo_root, search, per_page).await;
    }
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let limit = per_page.clamp(1, 100);
    let mut query = vec![
        ("order_by", "last_activity_at".to_string()),
        ("sort", "desc".to_string()),
        ("per_page", limit.to_string()),
    ];
    if starred {
        query.push(("starred", "true".to_string()));
    } else {
        query.push(("include_subgroups", "true".to_string()));
    }
    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("search", q.to_string()));
    }
    let url = match group_id {
        Some(gid) => format!("{api_base}/groups/{gid}/projects"),
        None => format!("{api_base}/projects"),
    };
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("查詢 GitLab 專案失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let mut out: Vec<GitLabProjectSummary> = arr
        .into_iter()
        .filter_map(|p| {
            let id = p.get("id")?.as_u64()?;
            Some(GitLabProjectSummary {
                id,
                name: p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                path_with_namespace: p
                    .get("path_with_namespace")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: p
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                default_branch: p
                    .get("default_branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("main")
                    .to_string(),
                web_url: p
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                last_activity_at: p
                    .get("last_activity_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                visibility: p
                    .get("visibility")
                    .and_then(|v| v.as_str())
                    .unwrap_or("private")
                    .to_string(),
                open_issues_count: p
                    .get("open_issues_count")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0),
            })
        })
        .collect();
    out.sort_by(|a, b| b.last_activity_at.cmp(&a.last_activity_at));
    Ok(out)
}

pub async fn list_gitlab_todos(
    repo_root: &Path,
    state: Option<&str>,
) -> Result<Vec<GitLabTodoItem>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let req_state = state
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("pending");
    let url = format!("{api_base}/todos");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("state", req_state), ("per_page", "50")])
        .send()
        .await
        .map_err(|e| format!("查詢 GitLab To-Do 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|t| {
            let id = t.get("id")?.as_u64()?;
            Some(GitLabTodoItem {
                id,
                action_name: t
                    .get("action_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                target_type: t
                    .get("target_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                target_title: t
                    .pointer("/target/title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                target_url: t
                    .get("target_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                project_name: t
                    .pointer("/project/path_with_namespace")
                    .or_else(|| t.pointer("/project/name_with_namespace"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                author_name: t
                    .pointer("/author/name")
                    .or_else(|| t.pointer("/author/username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                body: t
                    .get("body")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                state: t
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("pending")
                    .to_string(),
                created_at: t
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

pub async fn mark_gitlab_todo_done(repo_root: &Path, todo_id: u64) -> Result<(), String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let url = format!("{api_base}/todos/{todo_id}/mark_as_done");
    let resp = client
        .post(&url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("標記 To-Do 完成失敗：{e}"))?;
    let _ = parse_gitlab_json(resp).await?;
    Ok(())
}

pub async fn list_gitlab_events(
    repo_root: &Path,
    per_page: usize,
) -> Result<Vec<GitLabEventItem>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let limit = per_page.clamp(1, 50);
    let url = format!("{api_base}/events");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("per_page", limit.to_string())])
        .send()
        .await
        .map_err(|e| format!("查詢 GitLab 活動時間軸失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|e| {
            let id = e.get("id")?.as_u64()?;
            Some(GitLabEventItem {
                id,
                action_name: e
                    .get("action_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                target_type: e
                    .get("target_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                target_title: e
                    .get("target_title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                author_name: e
                    .pointer("/author/name")
                    .or_else(|| e.get("author_username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                project_id: e.get("project_id").and_then(|v| v.as_u64()),
                push_ref: e
                    .pointer("/push_data/ref")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                push_commit_title: e
                    .pointer("/push_data/commit_title")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                push_commit_count: e
                    .pointer("/push_data/commit_count")
                    .and_then(|v| v.as_u64()),
                created_at: e
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

pub async fn list_gitlab_groups(repo_root: &Path) -> Result<Vec<GitLabGroupSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let url = format!("{api_base}/groups");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("per_page", "50"), ("order_by", "name"), ("sort", "asc")])
        .send()
        .await
        .map_err(|e| format!("查詢 GitLab Groups 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|g| {
            let id = g.get("id")?.as_u64()?;
            Some(GitLabGroupSummary {
                id,
                name: g.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                full_path: g
                    .get("full_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: g
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                web_url: g
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                visibility: g
                    .get("visibility")
                    .and_then(|v| v.as_str())
                    .unwrap_or("private")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

pub async fn list_gitlab_tree(
    repo_root: &Path,
    project_id: u64,
    ref_name: Option<&str>,
    path: Option<&str>,
) -> Result<Vec<GitLabTreeEntry>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let mut query = vec![("per_page", "100".to_string())];
    if let Some(r) = ref_name.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("ref", r.to_string()));
    }
    if let Some(p) = path.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("path", p.to_string()));
    }
    let url = format!("{api_base}/projects/{project_id}/repository/tree");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("查詢專案檔案樹失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let mut out: Vec<GitLabTreeEntry> = arr
        .into_iter()
        .filter_map(|item| {
            Some(GitLabTreeEntry {
                id: item.get("id")?.as_str()?.to_string(),
                name: item.get("name")?.as_str()?.to_string(),
                entry_type: item
                    .get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("blob")
                    .to_string(),
                path: item.get("path")?.as_str()?.to_string(),
                mode: item
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        let a_dir = a.entry_type != "tree";
        let b_dir = b.entry_type != "tree";
        a_dir
            .cmp(&b_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

pub async fn get_gitlab_blob_raw(
    repo_root: &Path,
    project_id: u64,
    file_path: &str,
    ref_name: Option<&str>,
) -> Result<GitLabBlobContent, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let encoded_path = encode_gitlab_path_component(file_path.trim().trim_start_matches('/'));
    let branch = ref_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("main");
    let url = format!("{api_base}/projects/{project_id}/repository/files/{encoded_path}/raw");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("ref", branch)])
        .send()
        .await
        .map_err(|e| format!("讀取檔案內容失敗：{e}"))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("讀取檔案內容失敗：{e}"))?;
    if !status.is_success() {
        return Err(format!("讀取檔案失敗（HTTP {}）", status.as_u16()));
    }
    const MAX_PREVIEW_BYTES: usize = 160_000;
    let truncated = text.len() > MAX_PREVIEW_BYTES;
    let content = if truncated {
        text.chars().take(120_000).collect()
    } else {
        text
    };
    Ok(GitLabBlobContent {
        path: file_path.to_string(),
        ref_name: branch.to_string(),
        content,
        truncated,
    })
}

pub async fn list_gitlab_branches(
    repo_root: &Path,
    project_id: u64,
) -> Result<Vec<GitLabBranchSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let url = format!("{api_base}/projects/{project_id}/repository/branches");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("per_page", "50")])
        .send()
        .await
        .map_err(|e| format!("查詢分支清單失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|b| {
            let name = b.get("name")?.as_str()?.to_string();
            Some(GitLabBranchSummary {
                name,
                default: b.get("default").and_then(|v| v.as_bool()).unwrap_or(false),
                protected: b
                    .get("protected")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                merged: b.get("merged").and_then(|v| v.as_bool()).unwrap_or(false),
                commit_short_id: b
                    .pointer("/commit/short_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                commit_title: b
                    .pointer("/commit/title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                commit_author: b
                    .pointer("/commit/author_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                committed_date: b
                    .pointer("/commit/committed_date")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                web_url: b
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

pub async fn list_gitlab_commits(
    repo_root: &Path,
    project_id: u64,
    ref_name: Option<&str>,
    per_page: usize,
) -> Result<Vec<GitLabCommitSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let limit = per_page.clamp(1, 50);
    let mut query = vec![("per_page", limit.to_string())];
    if let Some(r) = ref_name.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(("ref_name", r.to_string()));
    }
    let url = format!("{api_base}/projects/{project_id}/repository/commits");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("查詢 Commits 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|c| {
            Some(GitLabCommitSummary {
                id: c.get("id")?.as_str()?.to_string(),
                short_id: c
                    .get("short_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                title: c.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                author_name: c
                    .get("author_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                authored_date: c
                    .get("authored_date")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                web_url: c
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

pub async fn list_gitlab_pipeline_jobs(
    repo_root: &Path,
    project_id: u64,
    pipeline_id: u64,
) -> Result<Vec<GitLabJobSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let url = format!("{api_base}/projects/{project_id}/pipelines/{pipeline_id}/jobs");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("per_page", "50")])
        .send()
        .await
        .map_err(|e| format!("查詢 Pipeline Jobs 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|j| {
            let id = j.get("id")?.as_u64()?;
            Some(GitLabJobSummary {
                id,
                name: j.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                stage: j
                    .get("stage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                status: j
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                duration: j.get("duration").and_then(|v| v.as_f64()),
                web_url: j
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                runner_description: j
                    .pointer("/runner/description")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
            })
        })
        .collect();
    Ok(out)
}

pub async fn get_gitlab_mr_detail(
    repo_root: &Path,
    project_id: u64,
    mr_iid: u64,
) -> Result<GitLabMrDetail, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;

    let changes_url = format!("{api_base}/projects/{project_id}/merge_requests/{mr_iid}/changes");
    let notes_url = format!("{api_base}/projects/{project_id}/merge_requests/{mr_iid}/notes");

    let (ch_res, notes_res) = tokio::join!(
        client.get(&changes_url).headers(headers.clone()).send(),
        client
            .get(&notes_url)
            .headers(headers)
            .query(&[("per_page", "50"), ("sort", "asc")])
            .send()
    );

    let m = parse_gitlab_json(ch_res.map_err(|e| format!("讀取 MR 詳情失敗：{e}"))?).await?;
    let notes_val = match notes_res {
        Ok(r) => parse_gitlab_json(r).await.unwrap_or(Value::Array(Vec::new())),
        Err(_) => Value::Array(Vec::new()),
    };

    let web_url = m
        .get("web_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let project_name = m
        .pointer("/references/full")
        .and_then(|v| v.as_str())
        .and_then(|s| s.split('!').next())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| project_name_from_web_url(&web_url));
    let labels = m
        .get("labels")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let summary = GitLabMergeRequestSummary {
        id: m.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
        iid: m.get("iid").and_then(|v| v.as_u64()).unwrap_or(mr_iid),
        project_id,
        project_name,
        title: m.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        state: m
            .get("state")
            .and_then(|v| v.as_str())
            .unwrap_or("opened")
            .to_string(),
        draft: m
            .get("draft")
            .or_else(|| m.get("work_in_progress"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        source_branch: m
            .get("source_branch")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        target_branch: m
            .get("target_branch")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        author_name: m
            .pointer("/author/name")
            .or_else(|| m.pointer("/author/username"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        web_url,
        updated_at: m
            .get("updated_at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        pipeline_status: m
            .pointer("/head_pipeline/status")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        has_conflicts: m
            .get("has_conflicts")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        labels,
    };

    let changes = m
        .get("changes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .take(60)
                .map(|ch| GitLabMrChange {
                    old_path: ch
                        .get("old_path")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    new_path: ch
                        .get("new_path")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    new_file: ch.get("new_file").and_then(|v| v.as_bool()).unwrap_or(false),
                    deleted_file: ch
                        .get("deleted_file")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    renamed_file: ch
                        .get("renamed_file")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    diff: ch
                        .get("diff")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .chars()
                        .take(12_000)
                        .collect(),
                })
                .collect()
        })
        .unwrap_or_default();

    let notes = notes_val
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|n| {
                    let id = n.get("id")?.as_u64()?;
                    Some(GitLabNoteItem {
                        id,
                        body: n
                            .get("body")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        author_name: n
                            .pointer("/author/name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        author_username: n
                            .pointer("/author/username")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        system: n.get("system").and_then(|v| v.as_bool()).unwrap_or(false),
                        created_at: n
                            .get("created_at")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(GitLabMrDetail {
        summary,
        description: m
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        merge_status: m
            .get("detailed_merge_status")
            .or_else(|| m.get("merge_status"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        changes_count: m
            .get("changes_count")
            .and_then(|v| v.as_str())
            .unwrap_or("0")
            .to_string(),
        changes,
        notes,
    })
}

pub async fn add_gitlab_mr_note(
    repo_root: &Path,
    project_id: u64,
    mr_iid: u64,
    body: &str,
) -> Result<GitLabNoteItem, String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("留言內容不可為空".to_string());
    }
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let url = format!("{api_base}/projects/{project_id}/merge_requests/{mr_iid}/notes");
    let resp = client
        .post(&url)
        .headers(headers)
        .json(&serde_json::json!({ "body": trimmed }))
        .send()
        .await
        .map_err(|e| format!("發送 MR 留言失敗：{e}"))?;
    let n = parse_gitlab_json(resp).await?;
    Ok(GitLabNoteItem {
        id: n.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
        body: n
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or(trimmed)
            .to_string(),
        author_name: n
            .pointer("/author/name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        author_username: n
            .pointer("/author/username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        system: false,
        created_at: n
            .get("created_at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub async fn list_gitlab_snippets(repo_root: &Path) -> Result<Vec<GitLabSnippetSummary>, String> {
    let cfg = load_gitlab_config(repo_root);
    let (client, api_base, headers) = build_gitlab_client(&cfg)?;
    let url = format!("{api_base}/snippets");
    let resp = client
        .get(&url)
        .headers(headers)
        .query(&[("per_page", "50")])
        .send()
        .await
        .map_err(|e| format!("查詢 Snippets 失敗：{e}"))?;
    let val = parse_gitlab_json(resp).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let out = arr
        .into_iter()
        .filter_map(|s| {
            let id = s.get("id")?.as_u64()?;
            Some(GitLabSnippetSummary {
                id,
                title: s.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                file_name: s
                    .get("file_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: s
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                visibility: s
                    .get("visibility")
                    .and_then(|v| v.as_str())
                    .unwrap_or("private")
                    .to_string(),
                author_name: s
                    .pointer("/author/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                web_url: s
                    .get("web_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                raw_url: s
                    .get("raw_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                updated_at: s
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    Ok(out)
}

/// 平行彙整 GitLab 總覽 Dashboard（KPI + 待辦 To-Do + 近期 MR + 活動時間軸 + 群組清單）
pub async fn get_gitlab_dashboard(repo_root: &Path) -> Result<GitLabDashboardSummary, String> {
    let (mrs_res, todos_res, issues_res, projects_res, events_res, groups_res) = tokio::join!(
        list_gitlab_merge_requests(repo_root, Some("all"), Some("opened"), None),
        list_gitlab_todos(repo_root, Some("pending")),
        list_gitlab_issues(repo_root, Some("assigned_to_me"), Some("opened"), None),
        list_gitlab_projects(repo_root, None, 50),
        list_gitlab_events(repo_root, 20),
        list_gitlab_groups(repo_root)
    );

    let mrs = mrs_res?;
    let todos = todos_res.unwrap_or_default();
    let issues = issues_res.unwrap_or_default();
    let projects = projects_res.unwrap_or_default();
    let events = events_res.unwrap_or_default();
    let groups = groups_res.unwrap_or_default();

    Ok(GitLabDashboardSummary {
        open_mrs_count: mrs.len(),
        pending_todos_count: todos.len(),
        open_issues_count: issues.len(),
        projects_count: projects.len(),
        groups_count: groups.len(),
        recent_mrs: mrs.into_iter().take(8).collect(),
        todos,
        events,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn gitlab_config_masks_token_and_strips_secret_for_portable_profile() {
        let dir = tempdir().unwrap();
        let pub_cfg = update_gitlab_config(
            dir.path(),
            UpdateGitLabConfigRequest {
                base_url: "gitlab.corp.local/".to_string(),
                token: Some("glpat-super-secret-token-9876".to_string()),
                clear_token: false,
                ignore_tls_errors: true,
                default_group: Some("platform".to_string()),
            },
        )
        .unwrap();

        assert!(pub_cfg.configured);
        assert_eq!(pub_cfg.base_url, "https://gitlab.corp.local");
        assert!(pub_cfg.has_token);
        assert_eq!(pub_cfg.masked_token.as_deref(), Some("glpa••••9876"));
        assert_eq!(pub_cfg.default_group, "platform");

        let portable = export_gitlab_profile_portable(dir.path());
        let portable_json = serde_json::to_string(&portable).unwrap();
        assert!(!portable_json.contains("glpat-super-secret-token-9876"));
        assert!(portable_json.contains("gitlab.corp.local"));
    }
}
