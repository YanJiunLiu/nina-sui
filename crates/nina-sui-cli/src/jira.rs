use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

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

    Ok(get_jira_config_public(repo_root))
}

fn build_http_client(cfg: &JiraConfig) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .danger_accept_invalid_certs(cfg.ignore_tls_errors)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("建立 HTTP 用戶端失敗：{e}"))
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
    let cfg = ensure_ready_config(repo_root)?;
    let client = build_http_client(&cfg)?;
    let jql = jql_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&cfg.default_jql)
        .to_string();
    let max_res = max_results.clamp(1, 100);

    let url = format!("{}/rest/api/{}/search", cfg.base_url, cfg.api_version);
    let resp = apply_auth(client.get(&url), &cfg)
        .query(&[
            ("jql", jql.as_str()),
            ("maxResults", &max_res.to_string()),
            (
                "fields",
                "summary,status,priority,issuetype,updated,created,assignee,reporter,labels,description,comment",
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
    let issues = val
        .get("issues")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| parse_issue_summary(item, &cfg.base_url))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Ok(JiraSearchResponse { total, jql, issues })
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
            "summary,status,priority,issuetype,updated,created,assignee,reporter,labels,description,comment",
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
}
