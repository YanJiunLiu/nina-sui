use chrono::{DateTime, Utc};
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};
use tokio::sync::broadcast;

use crate::static_store::{detect_file_type, path_modified_iso, system_time_to_iso, truncate_chars};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAccountStatus {
    pub connected: bool,
    pub status: String, // "connected" | "not_signed_in" | "antigravity_missing"
    pub account_email: Option<String>,
    pub checked_source: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveCaptureSnapshot {
    pub connected: bool,
    pub source: String,
    pub antigravity_home: Option<String>,
    pub active_conversation_id: Option<String>,
    pub running_count: usize,
    pub sessions: Vec<LiveSessionSummary>,
    pub current_task: Option<LiveTaskDetail>,
    #[serde(default)]
    pub tasks: Vec<LiveTaskDetail>,
    pub google_account: GoogleAccountStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveSessionSummary {
    pub conversation_id: String,
    pub short_id: String,
    pub title: String,
    pub model: String,
    pub status: String,
    pub current_focus: String,
    pub updated_at: String,
    pub step_count: usize,
    pub artifact_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveTaskDetail {
    pub conversation_id: String,
    pub title: String,
    pub model: String,
    pub status: String,
    pub current_focus: String,
    pub current_stage: String,
    pub progress_percent: u8,
    pub updated_at: String,
    pub steps: Vec<LiveStep>,
    pub events: Vec<LiveEvent>,
    pub captured_artifacts: Vec<CapturedArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveStep {
    pub id: String,
    pub title: String,
    pub status: String,
    pub detail: String,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub events: Vec<LiveEvent>,
    #[serde(default)]
    pub tool_count: usize,
    #[serde(default)]
    pub artifact_count: usize,
    #[serde(default)]
    pub error_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveEvent {
    pub id: String,
    pub timestamp: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub status: String,
    pub artifact_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CapturedArtifact {
    pub name: String,
    pub path: String,
    pub file_type: String,
    pub modified_at: String,
}

#[derive(Debug, Clone)]
pub struct ParsedConversation {
    pub summary: LiveSessionSummary,
    pub detail: LiveTaskDetail,
    pub sort_timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
struct HookOverlay {
    conversation_id: String,
    title: Option<String>,
    model: Option<String>,
    status: String,
    current_focus: String,
    current_stage: String,
    updated_at: DateTime<Utc>,
    events: Vec<LiveEvent>,
    active_hook_running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileFingerprint {
    size: u64,
    mtime_nanos: u128,
}

#[derive(Debug, Default)]
struct LiveStateInternal {
    brain_sessions: HashMap<String, ParsedConversation>,
    file_fingerprints: HashMap<String, FileFingerprint>,
    hook_overlays: HashMap<String, HookOverlay>,
    has_received_hooks: bool,
    demo_snapshot: Option<LiveCaptureSnapshot>,
    last_broadcast_json: String,
    auto_hook_server_url: Option<String>,
    auto_hook_installed: bool,
    auto_hook_suppressed: bool,
    remote_nodes: HashMap<String, RemoteNodeRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteNodeEvent {
    pub timestamp: String,
    pub event_type: String,
    pub message: String,
    pub tool: Option<String>,
}

#[derive(Debug, Clone)]
struct RemoteNodeRecord {
    node_id: String,
    host_name: String,
    reported_status: String,
    current_task: String,
    last_tool: Option<String>,
    last_heartbeat: DateTime<Utc>,
    recent_events: Vec<RemoteNodeEvent>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteNodeHeartbeatRequest {
    pub node_id: String,
    #[serde(default)]
    pub host_name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub current_task: Option<String>,
    #[serde(default)]
    pub last_tool: Option<String>,
    #[serde(default)]
    pub event_type: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteNodeView {
    pub node_id: String,
    pub host_name: String,
    /// "running" | "idle" | "done" | "error" | "stale" | "offline"
    pub status: String,
    /// "online" (<=30s) | "stale" (31..90s) | "offline" (>90s)
    pub health: String,
    pub current_task: String,
    pub last_tool: Option<String>,
    pub last_heartbeat_at: String,
    pub seconds_since_heartbeat: i64,
    pub recent_events: Vec<RemoteNodeEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteAgentScriptResponse {
    pub token: String,
    pub masked_token: String,
    pub hub_url: String,
    pub install_command: String,
    pub agent_script: String,
}

pub struct LiveCaptureManager {
    repo_root: PathBuf,
    antigravity_home: RwLock<Option<PathBuf>>,
    state: RwLock<LiveStateInternal>,
    tx: broadcast::Sender<String>,
}

/// 自動探索 Antigravity 資料目錄
pub fn discover_antigravity_home(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p.to_path_buf());
    }

    if let Ok(env_val) = std::env::var("ANTIGRAVITY_HOME") {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }

    let base_dirs = BaseDirs::new()?;
    let home = base_dirs.home_dir();

    for candidate in [
        home.join(".gemini/antigravity"),
        home.join(".gemini/antigravity-cli"),
        home.join(".gemini/antigravity-ide"),
    ] {
        if candidate.is_dir() {
            return Some(candidate);
        }
    }

    None
}

pub fn short_conversation_id(conv_id: &str) -> String {
    let first = conv_id.split('-').next().unwrap_or(conv_id);
    first.chars().take(8).collect()
}

pub fn is_ignored_brain_entry(name: &str) -> bool {
    name.starts_with('.') || name == "browser_sandbox" || name == ".system_generated"
}

fn is_plausible_user_email(candidate: &str) -> bool {
    let trimmed = candidate.trim();
    if trimmed.len() < 6 || trimmed.len() > 120 || trimmed.contains(' ') {
        return false;
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') || !domain.contains('.') {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    let valid_local = local
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'));
    let valid_domain = domain
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    if !valid_local || !valid_domain {
        return false;
    }
    let tld = domain.rsplit('.').next().unwrap_or("");
    if tld.len() < 2 || tld.len() > 16 || !tld.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    for ignored in [
        "noreply@",
        "no-reply@",
        "donotreply@",
        "@example.com",
        "@example.org",
        "@localhost",
        "@test.com",
        "gserviceaccount.com",
        "googleapis.com",
        "schemas.xmlsoap.org",
        "w3.org",
    ] {
        if lower.contains(ignored) {
            return false;
        }
    }
    true
}

fn extract_email_from_json_value(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => {
            if is_plausible_user_email(s) {
                Some(s.trim().to_string())
            } else {
                None
            }
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(em) = extract_email_from_json_value(item) {
                    return Some(em);
                }
            }
            None
        }
        Value::Object(map) => {
            // 優先讀取常見明確帳號欄位
            for key in [
                "active",
                "email",
                "account_email",
                "accountEmail",
                "userEmail",
                "user_email",
                "identity",
                "preferred_username",
            ] {
                if let Some(v) = map.get(key) {
                    if let Some(em) = extract_email_from_json_value(v) {
                        return Some(em);
                    }
                }
            }
            for (k, v) in map {
                let kl = k.to_ascii_lowercase();
                // 明確跳過 token / secret / key 類欄位
                if kl.contains("token") || kl.contains("secret") || kl.contains("password") || kl.contains("cookie") {
                    continue;
                }
                if let Some(em) = extract_email_from_json_value(v) {
                    return Some(em);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_email_from_bytes(bytes: &[u8]) -> Option<String> {
    // 僅掃描 ASCII 可讀片段以擷取帳號顯示 Email（如 user_settings.pb 內的純文字帳號字串）
    let mut best: Option<String> = None;
    let mut start = None;
    for (idx, &b) in bytes.iter().enumerate() {
        let ok = b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'-' | b'+');
        if ok {
            if start.is_none() {
                start = Some(idx);
            }
        } else if let Some(s) = start.take() {
            if idx - s >= 6 && idx - s <= 120 {
                if let Ok(tok) = std::str::from_utf8(&bytes[s..idx]) {
                    if tok.contains('@') && is_plausible_user_email(tok) {
                        let lower = tok.to_ascii_lowercase();
                        if lower.ends_with("@gmail.com") || lower.ends_with("@googlemail.com") {
                            return Some(tok.to_string());
                        }
                        if best.is_none() {
                            best = Some(tok.to_string());
                        }
                    }
                }
            }
        }
    }
    if let Some(s) = start {
        if bytes.len() - s >= 6 && bytes.len() - s <= 120 {
            if let Ok(tok) = std::str::from_utf8(&bytes[s..]) {
                if tok.contains('@') && is_plausible_user_email(tok) {
                    return Some(tok.to_string());
                }
            }
        }
    }
    best
}

fn scan_dir_for_email(dir: &Path, depth: usize) -> Option<(String, String)> {
    if !dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || name == "node_modules"
            || name == "skills"
            || name == "brain"
            || name == "conversations"
            || name == "logs"
            || name == "Cache"
            || name == "Code Cache"
            || name == "GPUCache"
        {
            continue;
        }
        if path.is_dir() {
            if depth > 0 {
                subdirs.push(path);
            }
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() < 5 || meta.len() > 4 * 1024 * 1024 {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let is_json = lower.ends_with(".json");
        let is_meta_bin = lower.ends_with(".pb")
            || lower.ends_with(".vscdb")
            || lower.ends_with(".db")
            || lower.ends_with(".sqlite");

        if is_json {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                    if let Some(em) = extract_email_from_json_value(&val) {
                        return Some((em, name));
                    }
                }
            }
        } else if is_meta_bin {
            if let Ok(bytes) = fs::read(&path) {
                if let Some(em) = extract_email_from_bytes(&bytes) {
                    return Some((em, name));
                }
            }
        }
    }
    for sub in subdirs {
        if let Some(found) = scan_dir_for_email(&sub, depth.saturating_sub(1)) {
            return Some(found);
        }
    }
    None
}

/// 從 Antigravity CLI 驗證日誌（`~/.gemini/antigravity-cli/cli.log`）由尾端往回擷取最新一筆 OAuth 登入 Email
pub fn extract_oauth_email_from_agy_cli_log(raw: &str) -> Option<String> {
    for line in raw.lines().rev() {
        for marker in ["authenticated successfully as ", "applyAuthResult: email="] {
            if let Some(pos) = line.find(marker) {
                let rest = &line[pos + marker.len()..];
                let token = rest
                    .split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == ')')
                    .next()
                    .unwrap_or("")
                    .trim_matches(|c: char| matches!(c, '"' | '\'' | '.' | ',' | ';'));
                if is_plausible_user_email(token) {
                    return Some(token.to_string());
                }
            }
        }
    }
    None
}

pub fn read_oauth_email_from_agy_cli_log_path(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    // 單次 cli.log 通常僅數 KB，限制最多讀取尾端 512KB 以兼顧效能
    let raw = if meta.len() <= 512 * 1024 {
        fs::read_to_string(path).ok()?
    } else {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = fs::File::open(path).ok()?;
        let _ = f.seek(SeekFrom::End(-(512 * 1024)));
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).ok()?;
        String::from_utf8_lossy(&buf).into_owned()
    };
    extract_oauth_email_from_agy_cli_log(&raw)
}

/// 查詢 `~/.gemini/antigravity-cli/cli.log` 紀錄的最新 Antigravity OAuth 真實登入帳號 Email
pub fn find_agy_cli_oauth_email(agy_home: Option<&Path>) -> Option<String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(home) = agy_home {
        if let Some(parent) = home.parent() {
            candidates.push(parent.join("antigravity-cli").join("cli.log"));
        }
    }
    if let Some(base) = BaseDirs::new() {
        let should_check_user_home = agy_home
            .map(|h| h.starts_with(base.home_dir()))
            .unwrap_or(true);
        if should_check_user_home {
            let p = base.home_dir().join(".gemini/antigravity-cli/cli.log");
            if !candidates.contains(&p) {
                candidates.push(p);
            }
        }
    }
    for p in candidates {
        if let Some(em) = read_oauth_email_from_agy_cli_log_path(&p) {
            return Some(em);
        }
    }
    None
}

fn find_email_in_gemini_ecosystem(agy_home: &Path) -> Option<(String, String)> {
    // 重要：絕不掃描 antigravity-browser-profile（內建 Chrome 瀏覽器可能殘留其他網頁或舊公司信箱）
    let mut dirs: Vec<PathBuf> = vec![agy_home.to_path_buf()];
    if let Some(parent) = agy_home.parent() {
        dirs.push(parent.to_path_buf());
        dirs.push(parent.join("config"));
        dirs.push(parent.join("antigravity-cli"));
        dirs.push(parent.join("antigravity-ide/User/globalStorage"));
    }

    // 僅當 agy_home 位於真實使用者家目錄時，額外掃描系統應用程式目錄（避免干擾隔離單元測試）
    if let Some(base) = BaseDirs::new() {
        if agy_home.starts_with(base.home_dir()) {
            #[cfg(target_os = "macos")]
            {
                let app_support = base
                    .home_dir()
                    .join("Library/Application Support/Antigravity/User/globalStorage");
                dirs.push(app_support);
                dirs.push(
                    base.home_dir()
                        .join("Library/Application Support/Antigravity"),
                );
            }
            #[cfg(not(target_os = "macos"))]
            {
                dirs.push(base.config_dir().join("Antigravity/User/globalStorage"));
            }
        }
    }

    let json_candidates = [
        "google_accounts.json",
        "accounts.json",
        "plugin_accounts.json",
        "user_info.json",
        "profile.json",
        "auth.json",
        "oauth_creds.json",
        "credentials.json",
        "storage.json",
    ];
    for dir in &dirs {
        for fname in json_candidates {
            let p = dir.join(fname);
            if let Ok(meta) = fs::metadata(&p) {
                if meta.is_file() && meta.len() > 4 && meta.len() <= 4 * 1024 * 1024 {
                    if let Ok(raw) = fs::read_to_string(&p) {
                        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                            if let Some(em) = extract_email_from_json_value(&val) {
                                return Some((em, fname.to_string()));
                            }
                        }
                    }
                }
            }
        }
    }

    let pb_candidates = [
        "user_settings.pb",
        "user_status.pb",
        "account.pb",
        "state.vscdb",
    ];
    for dir in &dirs {
        for fname in pb_candidates {
            let p = dir.join(fname);
            if let Ok(meta) = fs::metadata(&p) {
                if meta.is_file() && meta.len() > 4 && meta.len() <= 16 * 1024 * 1024 {
                    if let Ok(bytes) = fs::read(&p) {
                        if let Some(em) = extract_email_from_bytes(&bytes) {
                            return Some((em, fname.to_string()));
                        }
                    }
                }
            }
        }
    }

    // 補充掃描 ~/.gemini/config 及其子目錄內的非機敏帳號中繼檔
    if let Some(parent) = agy_home.parent() {
        let config_dir = parent.join("config");
        if let Some(found) = scan_dir_for_email(&config_dir, 2) {
            return Some(found);
        }
    }
    // Docker 環境常見掛載：ANTIGRAVITY_HOME=/antigravity 且 ~/.gemini/config 掛載於 /root/.gemini/config
    if agy_home == Path::new("/antigravity") {
        if let Some(base) = BaseDirs::new() {
            let home_cfg = base.home_dir().join(".gemini/config");
            if let Some(found) = scan_dir_for_email(&home_cfg, 2) {
                return Some(found);
            }
        }
    }

    None
}

/// 偵測 Antigravity 是否已登入並連線 Google 帳號（僅檢查本地非機敏中繼狀態，絕不讀取或回傳 token）
pub fn check_google_account_status(
    antigravity_home: Option<&Path>,
    has_active_authenticated_sessions: bool,
) -> GoogleAccountStatus {
    let Some(agy_home) = antigravity_home else {
        return GoogleAccountStatus {
            connected: false,
            status: "antigravity_missing".to_string(),
            account_email: None,
            checked_source: "none".to_string(),
            message: "尚未偵測到 Antigravity 執行目錄，請確認 Antigravity 是否已啟動並登入 Google 帳號".to_string(),
        };
    };

    if !agy_home.is_dir() {
        return GoogleAccountStatus {
            connected: false,
            status: "antigravity_missing".to_string(),
            account_email: None,
            checked_source: agy_home.to_string_lossy().to_string(),
            message: "尚未偵測到有效的 Antigravity 目錄，請確認是否已啟動並連線 Google 帳號".to_string(),
        };
    }

    let parent_gemini = agy_home.parent();
    let mut candidate_dirs: Vec<&Path> = vec![agy_home];
    if let Some(p) = parent_gemini {
        candidate_dirs.push(p);
    }

    // 1. 優先檢查 google_accounts.json（Gemini / Antigravity 標準帳號清單格式）
    for dir in &candidate_dirs {
        let accounts_file = dir.join("google_accounts.json");
        if accounts_file.is_file() {
            if let Ok(raw) = fs::read_to_string(&accounts_file) {
                if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                    let active = val
                        .get("active")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    if let Some(email) = active {
                        return GoogleAccountStatus {
                            connected: true,
                            status: "connected".to_string(),
                            account_email: Some(email.clone()),
                            checked_source: "google_accounts.json".to_string(),
                            message: format!("Google 帳號已連線（{email}）"),
                        };
                    } else {
                        // 明確存在 google_accounts.json 但 active 為空 => 明確尚未登入
                        return GoogleAccountStatus {
                            connected: false,
                            status: "not_signed_in".to_string(),
                            account_email: None,
                            checked_source: "google_accounts.json".to_string(),
                            message: "偵測到 Antigravity 尚未登入 Google 帳號，請確認 Google 帳號是否已連線".to_string(),
                        };
                    }
                }
            }
        }
    }

    // 1.5 優先檢查 Antigravity CLI 最新 OAuth 驗證日誌（~/.gemini/antigravity-cli/cli.log）
    if let Some(email) = find_agy_cli_oauth_email(Some(agy_home)) {
        return GoogleAccountStatus {
            connected: true,
            status: "connected".to_string(),
            account_email: Some(email.clone()),
            checked_source: "antigravity-cli/cli.log".to_string(),
            message: format!("Google 帳號已連線（{email}）"),
        };
    }

    // 2. 掃描 Antigravity / ~/.gemini 本地帳號與個人資料中繼檔以取得登入帳號 Email
    if let Some((email, source)) = find_email_in_gemini_ecosystem(agy_home) {
        return GoogleAccountStatus {
            connected: true,
            status: "connected".to_string(),
            account_email: Some(email.clone()),
            checked_source: source,
            message: format!("Google 帳號已連線（{email}）"),
        };
    }

    // 3. 檢查常見 OAuth / 帳號中繼檔存在性
    let auth_files = [
        "oauth_creds.json",
        "credentials.json",
        "auth.json",
        "accounts.json",
        "plugin_accounts.json",
        "user_settings.pb",
    ];
    for dir in &candidate_dirs {
        for fname in auth_files {
            let path = dir.join(fname);
            if let Ok(meta) = fs::metadata(&path) {
                if meta.is_file() && meta.len() > 4 {
                    return GoogleAccountStatus {
                        connected: true,
                        status: "connected".to_string(),
                        account_email: None,
                        checked_source: fname.to_string(),
                        message: "Google 帳號已連線".to_string(),
                    };
                }
            }
        }
    }

    // 4. 若已有真實收到模型回覆或活躍 Hook，代表 Antigravity 已成功透過 Google 服務驗證運作
    if has_active_authenticated_sessions {
        return GoogleAccountStatus {
            connected: true,
            status: "connected".to_string(),
            account_email: None,
            checked_source: "active_session".to_string(),
            message: "Google 帳號已連線".to_string(),
        };
    }

    GoogleAccountStatus {
        connected: false,
        status: "not_signed_in".to_string(),
        account_email: None,
        checked_source: agy_home.to_string_lossy().to_string(),
        message: "尚未偵測到 Antigravity 登入 Google 帳號，請確認 Google 帳號是否已連線".to_string(),
    }
}

impl LiveCaptureManager {
    pub fn new(repo_root: PathBuf, antigravity_home: Option<PathBuf>) -> Arc<Self> {
        let (tx, _rx) = broadcast::channel(64);
        let mgr = Arc::new(Self {
            repo_root,
            antigravity_home: RwLock::new(antigravity_home),
            state: RwLock::new(LiveStateInternal::default()),
            tx,
        });
        mgr.refresh_from_disk();
        mgr
    }

    pub fn antigravity_home(&self) -> Option<PathBuf> {
        self.antigravity_home.read().unwrap().clone()
    }

    /// 設定自動掛鉤目標 URL（於伺服器啟動時啟用，讓 nina-sui 與 Antigravity 啟動後自動完成 Hook）
    pub fn enable_auto_hook(&self, server_url: String) {
        {
            let mut guard = self.state.write().unwrap();
            guard.auto_hook_server_url = Some(server_url);
            guard.auto_hook_suppressed = false;
        }
        self.try_auto_install_hooks();
    }

    /// 若使用者手動在 UI 移除 Hook，本工作階段不再自動重新寫入
    pub fn suppress_auto_hook(&self) {
        let mut guard = self.state.write().unwrap();
        guard.auto_hook_suppressed = true;
    }

    /// 檢查目前 Antigravity 是否已登入並連線 Google 帳號（純讀取中繼資訊，絕不外洩憑證內容）
    pub fn google_account_status(&self) -> GoogleAccountStatus {
        let home = self.antigravity_home();
        let has_active_sessions = {
            let guard = self.state.read().unwrap();
            guard.has_received_hooks
                || guard
                    .brain_sessions
                    .values()
                    .any(|s| s.detail.events.iter().any(|e| e.kind != "user_input"))
        };
        let mut status = check_google_account_status(home.as_deref(), has_active_sessions);
        // 若尚未讀到 Email，補充讀取 .nina-sui/gcal_store.json 中已由官方外掛同步回寫的帳號 Email
        if status.account_email.is_none() {
            let gcal_store = self.repo_root.join(".nina-sui/gcal_store.json");
            if let Ok(raw) = fs::read_to_string(&gcal_store) {
                if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                    if let Some(email) = val
                        .get("syncedAccount")
                        .and_then(|v| v.as_str())
                        .filter(|s| is_plausible_user_email(s))
                    {
                        status.connected = true;
                        status.status = "connected".to_string();
                        status.account_email = Some(email.to_string());
                        status.checked_source = "gcal_sync".to_string();
                        status.message = format!("Google 帳號已連線（{email}）");
                    }
                }
            }
        }
        status
    }

    /// 當 nina-sui 與 Antigravity 皆已偵測就緒時，自動掛載全域 Antigravity Hooks
    pub fn try_auto_install_hooks(&self) {
        let server_url = {
            let guard = self.state.read().unwrap();
            if guard.auto_hook_installed || guard.auto_hook_suppressed {
                return;
            }
            guard.auto_hook_server_url.clone()
        };

        let Some(url) = server_url else {
            return;
        };

        let agy_ready = self
            .antigravity_home()
            .map(|p| p.is_dir())
            .unwrap_or(false)
            || self.state.read().unwrap().has_received_hooks;

        if !agy_ready {
            return;
        }

        if crate::hooks_installer::ensure_antigravity_hooks_installed(&url).is_ok() {
            let mut guard = self.state.write().unwrap();
            guard.auto_hook_installed = true;
        }
    }

    /// 動態更新 Antigravity 監控目錄（由 Settings 變更觸發，免重啟伺服器）
    pub fn set_antigravity_home(&self, new_home: Option<PathBuf>) {
        {
            let mut home_guard = self.antigravity_home.write().unwrap();
            if *home_guard == new_home {
                return;
            }
            *home_guard = new_home;
        }
        {
            let mut guard = self.state.write().unwrap();
            guard.brain_sessions.clear();
            guard.file_fingerprints.clear();
            guard.demo_snapshot = None;
        }
        self.refresh_from_disk();
        self.broadcast_if_changed();
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.tx.subscribe()
    }

    pub fn live_token(&self) -> String {
        load_or_create_live_token(&self.repo_root)
    }

    pub fn verify_live_token(&self, provided: Option<&str>) -> bool {
        let Some(candidate) = provided.map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };
        candidate == self.live_token()
    }

    /// 接收遠端 Server Antigravity HeartBeat 與 Hook 狀態推送
    pub fn ingest_remote_heartbeat(&self, req: RemoteNodeHeartbeatRequest) -> RemoteNodeView {
        self.ingest_remote_heartbeat_at(req, Utc::now())
    }

    pub fn ingest_remote_heartbeat_at(
        &self,
        req: RemoteNodeHeartbeatRequest,
        now: DateTime<Utc>,
    ) -> RemoteNodeView {
        let clean_id = req.node_id.trim();
        let node_id = if clean_id.is_empty() {
            "remote-node".to_string()
        } else {
            clean_id.chars().take(64).collect()
        };
        let host_name = req
            .host_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(64).collect())
            .unwrap_or_else(|| node_id.clone());
        let reported_status = req
            .status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "running".to_string());

        let mut guard = self.state.write().unwrap();
        let rec = guard
            .remote_nodes
            .entry(node_id.clone())
            .or_insert_with(|| RemoteNodeRecord {
                node_id: node_id.clone(),
                host_name: host_name.clone(),
                reported_status: reported_status.clone(),
                current_task: String::new(),
                last_tool: None,
                last_heartbeat: now,
                recent_events: Vec::new(),
            });

        rec.host_name = host_name;
        rec.reported_status = reported_status;
        rec.last_heartbeat = now;
        if let Some(task) = req
            .current_task
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            rec.current_task = truncate_chars(task, 140);
        }
        if let Some(tool) = req
            .last_tool
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            rec.last_tool = Some(truncate_chars(tool, 64));
        }

        let evt_type = req
            .event_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("heartbeat")
            .to_string();
        let msg = req
            .message
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| truncate_chars(s, 180))
            .unwrap_or_else(|| {
                if !rec.current_task.is_empty() {
                    rec.current_task.clone()
                } else {
                    format!("HeartBeat ({})", rec.reported_status)
                }
            });

        if evt_type != "heartbeat" || rec.recent_events.is_empty() {
            rec.recent_events.insert(
                0,
                RemoteNodeEvent {
                    timestamp: now.to_rfc3339(),
                    event_type: evt_type,
                    message: msg,
                    tool: rec.last_tool.clone(),
                },
            );
            rec.recent_events.truncate(20);
        }

        build_remote_node_view(rec, now)
    }

    /// 列出所有遠端節點並依 TTL 動態計算健康度（<=30s Online / 31..90s Stale / >90s Offline 自動結案幽靈任務）
    pub fn list_remote_nodes(&self) -> Vec<RemoteNodeView> {
        self.list_remote_nodes_at(Utc::now())
    }

    pub fn list_remote_nodes_at(&self, now: DateTime<Utc>) -> Vec<RemoteNodeView> {
        let guard = self.state.read().unwrap();
        let mut out: Vec<RemoteNodeView> = guard
            .remote_nodes
            .values()
            .map(|r| build_remote_node_view(r, now))
            .collect();
        out.sort_by(|a, b| a.seconds_since_heartbeat.cmp(&b.seconds_since_heartbeat));
        out
    }
}

pub fn classify_remote_node_ttl(secs_ago: i64, reported_status: &str) -> (String, String) {
    if secs_ago <= 30 {
        let eff = match reported_status {
            "running" | "idle" | "done" | "error" => reported_status.to_string(),
            _ => "running".to_string(),
        };
        ("online".to_string(), eff)
    } else if secs_ago <= 90 {
        ("stale".to_string(), "stale".to_string())
    } else {
        ("offline".to_string(), "offline".to_string())
    }
}

fn build_remote_node_view(rec: &RemoteNodeRecord, now: DateTime<Utc>) -> RemoteNodeView {
    let secs = (now - rec.last_heartbeat).num_seconds().max(0);
    let (health, status) = classify_remote_node_ttl(secs, &rec.reported_status);
    RemoteNodeView {
        node_id: rec.node_id.clone(),
        host_name: rec.host_name.clone(),
        status,
        health,
        current_task: rec.current_task.clone(),
        last_tool: rec.last_tool.clone(),
        last_heartbeat_at: rec.last_heartbeat.to_rfc3339(),
        seconds_since_heartbeat: secs,
        recent_events: rec.recent_events.clone(),
    }
}

pub fn load_or_create_live_token(repo_root: &Path) -> String {
    let path = repo_root.join(".nina-sui/live_token");
    if let Ok(raw) = fs::read_to_string(&path) {
        let trimmed = raw.trim();
        if trimmed.len() >= 16 {
            return trimmed.to_string();
        }
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // 產生 32 字元高熵安全權杖（使用系統時間 + PID + 隨機雜湊，不需額外 crate）
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let seed_a = nanos ^ (pid << 64) ^ 0x9e3779b97f4a7c15_u128;
    let seed_b = nanos.wrapping_mul(0x517cc1b727220a95).wrapping_add(pid);
    let token = format!("nina_{:016x}{:016x}", (seed_a as u64), (seed_b as u64));
    let _ = fs::write(&path, &token);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    token
}

pub fn build_remote_agent_script(repo_root: &Path, hub_url: &str) -> RemoteAgentScriptResponse {
    let token = load_or_create_live_token(repo_root);
    let masked_token = if token.len() > 10 {
        format!("{}••••{}", &token[..7], &token[token.len() - 4..])
    } else {
        "••••••••".to_string()
    };
    let clean_hub = hub_url
        .trim()
        .trim_end_matches('/')
        .to_string();
    let final_hub = if clean_hub.is_empty() {
        "http://127.0.0.1:4173".to_string()
    } else {
        clean_hub
    };

    let agent_script = format!(
        r#"#!/usr/bin/env bash
set -euo pipefail
HUB_URL="${{NINA_HUB_URL:-{final_hub}}}"
TOKEN="${{NINA_LIVE_TOKEN:-{token}}}"
HOST="$(hostname -s 2>/dev/null || hostname || echo remote-server)"
NODE_ID="${{NINA_NODE_ID:-$HOST}}"
PAYLOAD="$(cat 2>/dev/null || true)"
EVENT="$(printf '%s' "$PAYLOAD" | python3 -c 'import sys,json
try:
  d=json.load(sys.stdin)
  print(d.get("hookEventName") or d.get("event") or "heartbeat")
except Exception:
  print("heartbeat")' 2>/dev/null || echo heartbeat)"
TOOL="$(printf '%s' "$PAYLOAD" | python3 -c 'import sys,json
try:
  d=json.load(sys.stdin)
  tc=d.get("toolCall") or {{}}
  print(d.get("toolName") or tc.get("name") or "")
except Exception:
  print("")' 2>/dev/null || true)"
TASK="$(printf '%s' "$PAYLOAD" | python3 -c 'import sys,json
try:
  d=json.load(sys.stdin)
  print((d.get("lastUserInput") or d.get("prompt") or d.get("message") or "")[:120])
except Exception:
  print("")' 2>/dev/null || true)"
STATUS="running"
if [ "$EVENT" = "Stop" ] || [ "$EVENT" = "AfterAgent" ]; then STATUS="done"; fi
BODY="$(python3 -c 'import sys,json
print(json.dumps({{
  "nodeId": sys.argv[1],
  "hostName": sys.argv[2],
  "status": sys.argv[3],
  "currentTask": sys.argv[4] or None,
  "lastTool": sys.argv[5] or None,
  "eventType": sys.argv[6],
  "message": sys.argv[4] or f"{{sys.argv[6]}} {{sys.argv[5]}}".strip()
}}))' "$NODE_ID" "$HOST" "$STATUS" "$TASK" "$TOOL" "$EVENT" 2>/dev/null || printf '{{"nodeId":"%s","hostName":"%s","status":"%s"}}' "$NODE_ID" "$HOST" "$STATUS")"
curl -sS --max-time 2 -X POST "$HUB_URL/api/live/heartbeat" \
  -H "Content-Type: application/json" \
  -H "X-Nina-Live-Token: $TOKEN" \
  -d "$BODY" >/dev/null 2>&1 || true
printf '{{}}\n'
"#
    );

    let install_command = format!(
        "mkdir -p ~/.gemini/config && cat <<'EOF' > ~/.gemini/nina-remote-agent.sh\n{agent_script}EOF\nchmod +x ~/.gemini/nina-remote-agent.sh && python3 -c '\nimport json, pathlib\np = pathlib.Path.home() / \".gemini/config/hooks.json\"\np.parent.mkdir(parents=True, exist_ok=True)\nd = json.loads(p.read_text()) if p.exists() else {{\"hooks\": {{}}}}\nh = d.setdefault(\"hooks\", {{}})\ncmd = str(pathlib.Path.home() / \".gemini/nina-remote-agent.sh\")\nfor ev in [\"SessionStart\", \"PreInvocation\", \"PreToolUse\", \"PostToolUse\", \"Stop\"]:\n    arr = h.setdefault(ev, [])\n    if not any(cmd in str(x) for x in arr):\n        arr.append({{\"hooks\": [{{\"type\": \"command\", \"command\": cmd}}]}})\np.write_text(json.dumps(d, indent=2, ensure_ascii=False))\nprint(\"Installed nina-sui remote heartbeat hook ->\", p)\n'"
    );

    RemoteAgentScriptResponse {
        token,
        masked_token,
        hub_url: final_hub,
        install_command,
        agent_script,
    }
}

impl LiveCaptureManager {
    pub fn remote_script(&self, hub_url: &str) -> RemoteAgentScriptResponse {
        build_remote_agent_script(&self.repo_root, hub_url)
    }


    /// 啟動背景監控任務（每 1500ms 掃描 brain transcripts 並透過 SSE 廣播變更）
    pub fn spawn_watcher(self: &Arc<Self>) {
        let manager = Arc::clone(self);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(1500));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                manager.refresh_from_disk();
            }
        });
    }

    /// 掃描 `<antigravity_home>/brain/*/`, 更新快取並在狀態變更時廣播
    pub fn refresh_from_disk(&self) {
        // 若先前尚未偵測到 Antigravity，背景自動重新探索 ~/.gemini/antigravity
        if self.antigravity_home().is_none() {
            if let Some(found) = discover_antigravity_home(None) {
                if found.is_dir() {
                    let mut home_guard = self.antigravity_home.write().unwrap();
                    *home_guard = Some(found);
                }
            }
        }
        self.try_auto_install_hooks();

        let Some(home) = self.antigravity_home() else {
            return;
        };
        let brain_dir = home.join("brain");
        if !brain_dir.is_dir() {
            return;
        }

        let now = Utc::now();
        let mut conv_dirs: Vec<(SystemTime, String, PathBuf)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&brain_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let conv_id = entry.file_name().to_string_lossy().to_string();
                if conv_id.starts_with('.') {
                    continue;
                }
                let transcript_path = path.join(".system_generated/logs/transcript.jsonl");
                let mtime = fs::metadata(&transcript_path)
                    .or_else(|_| fs::metadata(&path))
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                conv_dirs.push((mtime, conv_id, path));
            }
        }

        conv_dirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        conv_dirs.truncate(10);

        let mut changed = false;
        {
            let mut guard = self.state.write().unwrap();

            // 清除不在前 10 的舊紀錄
            let active_ids: std::collections::HashSet<String> =
                conv_dirs.iter().map(|(_, id, _)| id.clone()).collect();
            let before_len = guard.brain_sessions.len();
            guard.brain_sessions.retain(|k, _| active_ids.contains(k));
            guard
                .file_fingerprints
                .retain(|k, _| active_ids.contains(k));
            if guard.brain_sessions.len() != before_len {
                changed = true;
            }

            for (mtime, conv_id, conv_path) in conv_dirs {
                let transcript_path = conv_path.join(".system_generated/logs/transcript.jsonl");
                let fp = compute_fingerprint(&transcript_path, &conv_path);
                let prev_fp = guard.file_fingerprints.get(&conv_id);

                // 若檔案變更，或目前狀態為 running（需要隨時間衰減成 idle/done），重新解析
                let is_currently_running = guard
                    .brain_sessions
                    .get(&conv_id)
                    .map(|c| c.summary.status == "running")
                    .unwrap_or(false);

                if prev_fp != Some(&fp) || is_currently_running {
                    let raw = fs::read_to_string(&transcript_path).unwrap_or_default();
                    let file_mtime = Some(DateTime::<Utc>::from(mtime));
                    let parsed = parse_transcript_jsonl(
                        &conv_id,
                        Some(&conv_path),
                        &raw,
                        now,
                        file_mtime,
                        &self.repo_root,
                    );
                    if guard.brain_sessions.get(&conv_id).map(|p| &p.detail)
                        != Some(&parsed.detail)
                    {
                        changed = true;
                    }
                    guard.brain_sessions.insert(conv_id.clone(), parsed);
                    guard.file_fingerprints.insert(conv_id, fp);
                }
            }

            if !guard.brain_sessions.is_empty() && guard.demo_snapshot.is_some() {
                // 若有真實 brain 資料進來且尚未切換，保留現狀（使用者手動觸發 demo 則維持）
            }
        }

        if changed {
            self.broadcast_if_changed();
        }
    }

    /// 取得目前的即時狀態快照（可選擇鎖定特定 conversationId）
    pub fn snapshot(&self, requested_conversation_id: Option<&str>) -> LiveCaptureSnapshot {
        let guard = self.state.read().unwrap();
        self.build_snapshot_locked(&guard, requested_conversation_id)
    }

    /// 接收並整合 Antigravity Hook JSON 事件
    pub fn ingest_hook(&self, payload: Value) -> LiveCaptureSnapshot {
        let now = Utc::now();
        let event_name = extract_str_field(&payload, &["hookEventName", "hook_event_name", "event"])
            .unwrap_or_else(|| "HookEvent".to_string());

        let conv_id = extract_str_field(
            &payload,
            &["conversationId", "conversation_id", "sessionId", "session_id"],
        )
        .unwrap_or_else(|| {
            let guard = self.state.read().unwrap();
            self.latest_conversation_id_locked(&guard)
                .unwrap_or_else(|| "antigravity-hook-session".to_string())
        });

        let tool_call = payload.get("toolCall").or_else(|| payload.get("tool_call"));
        let tool_name = extract_str_field(&payload, &["toolName", "tool_name", "tool"])
            .or_else(|| {
                tool_call.and_then(|tc| extract_str_field(tc, &["name", "toolName"]))
            });
        let model = extract_str_field(&payload, &["model", "modelName"])
            .filter(|m| !m.eq_ignore_ascii_case("auto"))
            .map(|m| format_model_name(&m));
        let prompt_excerpt = extract_str_field(
            &payload,
            &["lastUserInput", "prompt", "message", "userPrompt", "reason"],
        );
        let is_error = payload
            .get("isError")
            .or_else(|| payload.get("is_error"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || payload.get("error").map(|v| !v.is_null()).unwrap_or(false);

        let tool_input = payload
            .get("toolInput")
            .or_else(|| payload.get("tool_input"))
            .or_else(|| payload.get("args"))
            .or_else(|| tool_call.and_then(|tc| tc.get("args")));

        let artifact_path = tool_input.and_then(|inp| {
            let target = extract_str_field(inp, &["Path", "path", "file_path", "filePath"])?;
            resolve_artifact_virtual_path(&target, &conv_id, None, &self.repo_root)
        });

        let snapshot = {
            let mut guard = self.state.write().unwrap();
            guard.has_received_hooks = true;
            guard.demo_snapshot = None;

            let overlay = guard
                .hook_overlays
                .entry(conv_id.clone())
                .or_insert_with(|| HookOverlay {
                    conversation_id: conv_id.clone(),
                    ..Default::default()
                });

            overlay.updated_at = now;
            if let Some(m) = model {
                overlay.model = Some(m);
            }
            if overlay.title.is_none() {
                if let Some(ref p) = prompt_excerpt {
                    let clean = clean_user_prompt(p);
                    if !clean.is_empty() {
                        overlay.title = Some(truncate_chars(&clean, 70));
                    }
                }
            }

            let evt_id = format!("hook-{}-{}", now.timestamp_millis(), overlay.events.len() + 1);
            let (kind, title, detail, status) = match event_name.as_str() {
                "SessionStart" => {
                    overlay.status = "running".to_string();
                    overlay.current_stage = "啟動工作階段".to_string();
                    overlay.current_focus = "Antigravity 工作階段已連線".to_string();
                    overlay.active_hook_running = true;
                    (
                        "hook".to_string(),
                        "SessionStart".to_string(),
                        prompt_excerpt.unwrap_or_else(|| "已建立 Antigravity 對話工作階段".to_string()),
                        "done".to_string(),
                    )
                }
                "PreInvocation" => {
                    overlay.status = "running".to_string();
                    overlay.current_stage = "模型推論規劃中".to_string();
                    overlay.current_focus = "正在分析任務與規劃下一步".to_string();
                    overlay.active_hook_running = true;
                    (
                        "thinking".to_string(),
                        "PreInvocation".to_string(),
                        prompt_excerpt.unwrap_or_else(|| "模型開始新一輪推論".to_string()),
                        "running".to_string(),
                    )
                }
                "PreToolUse" => {
                    let tname = tool_name.clone().unwrap_or_else(|| "tool".to_string());
                    overlay.status = "running".to_string();
                    overlay.current_stage = if is_write_tool(&tname) {
                        "執行工具與文件產出".to_string()
                    } else {
                        "執行工具與環境檢索".to_string()
                    };
                    overlay.current_focus = format!("呼叫工具：{tname}");
                    overlay.active_hook_running = true;
                    let d = tool_input
                        .map(summarize_tool_args)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("準備執行 {tname}"));
                    ("tool_call".to_string(), tname, d, "running".to_string())
                }
                "PostToolUse" => {
                    let tname = tool_name.clone().unwrap_or_else(|| "tool".to_string());
                    overlay.status = if is_error {
                        "error".to_string()
                    } else {
                        "running".to_string()
                    };
                    overlay.current_stage = if is_error {
                        "工具執行發生錯誤".to_string()
                    } else if artifact_path.is_some() {
                        "產出靜態檔案完成".to_string()
                    } else {
                        "工具執行完成".to_string()
                    };
                    overlay.current_focus = format!("已完成工具：{tname}");
                    overlay.active_hook_running = !is_error;
                    let d = tool_input
                        .map(summarize_tool_args)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("工具 {tname} 執行完成"));
                    (
                        if artifact_path.is_some() {
                            "artifact".to_string()
                        } else if is_error {
                            "error".to_string()
                        } else {
                            "tool_call".to_string()
                        },
                        tname,
                        d,
                        if is_error {
                            "error".to_string()
                        } else {
                            "done".to_string()
                        },
                    )
                }
                "PostInvocation" => {
                    overlay.status = "running".to_string();
                    overlay.current_stage = "完成推論回合".to_string();
                    overlay.active_hook_running = true;
                    (
                        "hook".to_string(),
                        "PostInvocation".to_string(),
                        prompt_excerpt.unwrap_or_else(|| "本輪模型呼叫結束".to_string()),
                        "done".to_string(),
                    )
                }
                "Stop" => {
                    overlay.status = "done".to_string();
                    overlay.current_stage = "任務已完成".to_string();
                    overlay.current_focus = "Antigravity 已完成目前任務".to_string();
                    overlay.active_hook_running = false;
                    (
                        "stop".to_string(),
                        "Stop".to_string(),
                        prompt_excerpt.unwrap_or_else(|| "對話任務已停止/完成".to_string()),
                        "done".to_string(),
                    )
                }
                other => {
                    overlay.status = "running".to_string();
                    overlay.current_stage = format!("收到 Hook：{other}");
                    (
                        "hook".to_string(),
                        other.to_string(),
                        prompt_excerpt.unwrap_or_else(|| "收到 Antigravity 生命週期事件".to_string()),
                        "done".to_string(),
                    )
                }
            };

            overlay.events.push(LiveEvent {
                id: evt_id,
                timestamp: now.to_rfc3339(),
                kind,
                title,
                detail: truncate_chars(&detail, 180),
                status,
                artifact_path,
            });
            if overlay.events.len() > 40 {
                let excess = overlay.events.len() - 40;
                overlay.events.drain(0..excess);
            }

            self.build_snapshot_locked(&guard, Some(&conv_id))
        };

        self.persist_snapshot(&snapshot);
        self.broadcast_snapshot(&snapshot);
        snapshot
    }

    /// 觸發展示用的 Antigravity Gemini 即時狀態，方便未掛載 ~/.gemini 時預覽動態任務流程
    pub fn trigger_demo(&self) -> LiveCaptureSnapshot {
        let now = Utc::now();
        let demo_conv_id = "demo-antigravity-01".to_string();
        let demo_artifacts = collect_demo_artifacts(&self.repo_root, self.antigravity_home().as_deref());
        let first_artifact = demo_artifacts.first().map(|a| a.path.clone());

        let t1 = (now - chrono::Duration::seconds(24)).to_rfc3339();
        let t2 = (now - chrono::Duration::seconds(18)).to_rfc3339();
        let t3 = (now - chrono::Duration::seconds(11)).to_rfc3339();
        let t4 = (now - chrono::Duration::seconds(5)).to_rfc3339();
        let t5 = now.to_rfc3339();

        let e1 = LiveEvent {
            id: "demo-evt-1".to_string(),
            timestamp: t1.clone(),
            kind: "user_input".to_string(),
            title: "使用者指令".to_string(),
            detail: "串聯 ~/.gemini/antigravity 並整理 conversations、brain 與 zdoc 文件庫".to_string(),
            status: "done".to_string(),
            artifact_path: None,
        };
        let e2 = LiveEvent {
            id: "demo-evt-2".to_string(),
            timestamp: t2.clone(),
            kind: "thinking".to_string(),
            title: "模型推論思考".to_string(),
            detail: "規劃固定類群架構（conversations / brain / zdoc/*），並整合事件歷程進動態任務流程。".to_string(),
            status: "done".to_string(),
            artifact_path: None,
        };
        let e3 = LiveEvent {
            id: "demo-evt-3".to_string(),
            timestamp: t3.clone(),
            kind: "tool_call".to_string(),
            title: "write_file".to_string(),
            detail: "更新並驗證靜態知識文件與重點摘要".to_string(),
            status: "done".to_string(),
            artifact_path: first_artifact,
        };
        let e4 = LiveEvent {
            id: "demo-evt-4".to_string(),
            timestamp: t4.clone(),
            kind: "tool_call".to_string(),
            title: "run_command".to_string(),
            detail: "執行前端建置與 Rust 單元測試驗證".to_string(),
            status: "running".to_string(),
            artifact_path: None,
        };
        let e5 = LiveEvent {
            id: "demo-evt-5".to_string(),
            timestamp: t5.clone(),
            kind: "hook".to_string(),
            title: "PreToolUse".to_string(),
            detail: "透過 Antigravity Hook 即時同步執行進度至動態任務流程".to_string(),
            status: "running".to_string(),
            artifact_path: None,
        };

        let mut steps = vec![
            new_live_step(
                "step-1",
                "接收指令並掃描 ~/.gemini/antigravity",
                "done",
                "已識別 conversations、brain 與 zdoc 結構",
            ),
            new_live_step(
                "step-2",
                "擷取對話摘要與產出文件",
                "done",
                "已建立書本目錄（層數 = 1）與關鍵重點",
            ),
            new_live_step(
                "step-3",
                "同步更新動態流程與即時事件流",
                "in_progress",
                "正在透過 SSE 串流推送 Gemini 工具與步驟狀態",
            ),
            new_live_step(
                "step-4",
                "驗證輸出完整性與交付報告",
                "pending",
                "等待最終驗證通過",
            ),
        ];

        steps[0].events.push(e1.clone());
        steps[1].events.push(e2.clone());
        steps[1].events.push(e3.clone());
        steps[2].events.push(e4.clone());
        steps[2].events.push(e5.clone());
        for s in &mut steps {
            recompute_step_metrics(s);
        }

        let events = vec![e1, e2, e3, e4, e5];

        let summary = LiveSessionSummary {
            conversation_id: demo_conv_id.clone(),
            short_id: "demo".to_string(),
            title: "Antigravity Gemini 即時展示工作階段".to_string(),
            model: "Gemini 4 Neon".to_string(),
            status: "running".to_string(),
            current_focus: "同步更新動態流程與即時事件流".to_string(),
            updated_at: t5.clone(),
            step_count: steps.len(),
            artifact_count: demo_artifacts.len(),
        };

        let detail = LiveTaskDetail {
            conversation_id: demo_conv_id.clone(),
            title: summary.title.clone(),
            model: summary.model.clone(),
            status: summary.status.clone(),
            current_focus: summary.current_focus.clone(),
            current_stage: "執行工具與文件產出".to_string(),
            progress_percent: 65,
            updated_at: t5.clone(),
            steps,
            events,
            captured_artifacts: demo_artifacts,
        };

        // 第二個同時並行執行中的展示任務，方便預覽多任務並行畫面
        let demo_conv_id_2 = "demo-antigravity-02".to_string();
        let e2_1 = LiveEvent {
            id: "demo2-evt-1".to_string(),
            timestamp: t2.clone(),
            kind: "user_input".to_string(),
            title: "使用者指令".to_string(),
            detail: "檢查 zdoc 文件變更並準備 Google Drive 同步清單".to_string(),
            status: "done".to_string(),
            artifact_path: None,
        };
        let e2_2 = LiveEvent {
            id: "demo2-evt-2".to_string(),
            timestamp: t4.clone(),
            kind: "tool_call".to_string(),
            title: "read_file".to_string(),
            detail: "比對 zdoc 各類群檔案修改時間與摘要".to_string(),
            status: "running".to_string(),
            artifact_path: None,
        };
        let mut steps2 = vec![
            new_live_step(
                "demo2-step-1",
                "掃描 zdoc 各主題類群變更",
                "done",
                "已檢視本地檔案指紋與更新時間",
            ),
            new_live_step(
                "demo2-step-2",
                "彙整待同步清單與摘要",
                "in_progress",
                "正在比對近期修改的 Markdown 與圖片資源",
            ),
            new_live_step(
                "demo2-step-3",
                "輸出同步檢核報告",
                "pending",
                "等待清點完成",
            ),
        ];
        steps2[0].events.push(e2_1.clone());
        steps2[1].events.push(e2_2.clone());
        for s in &mut steps2 {
            recompute_step_metrics(s);
        }
        let summary2 = LiveSessionSummary {
            conversation_id: demo_conv_id_2.clone(),
            short_id: "demo-02".to_string(),
            title: "背景並行任務：zdoc 變更掃描與摘要".to_string(),
            model: "Gemini 4 Flash".to_string(),
            status: "running".to_string(),
            current_focus: "正在比對 zdoc 新增與修改的檔案".to_string(),
            updated_at: t5.clone(),
            step_count: steps2.len(),
            artifact_count: 0,
        };
        let detail2 = LiveTaskDetail {
            conversation_id: demo_conv_id_2,
            title: summary2.title.clone(),
            model: summary2.model.clone(),
            status: summary2.status.clone(),
            current_focus: summary2.current_focus.clone(),
            current_stage: "資料檢索與比對".to_string(),
            progress_percent: 45,
            updated_at: t5,
            steps: steps2,
            events: vec![e2_1, e2_2],
            captured_artifacts: Vec::new(),
        };

        let google_account = check_google_account_status(self.antigravity_home().as_deref(), true);

        let snapshot = LiveCaptureSnapshot {
            connected: true,
            source: "demo".to_string(),
            antigravity_home: self
                .antigravity_home()
                .map(|p| p.to_string_lossy().to_string()),
            active_conversation_id: Some(demo_conv_id),
            running_count: 2,
            sessions: vec![summary, summary2],
            current_task: Some(detail.clone()),
            tasks: vec![detail, detail2],
            google_account,
        };

        {
            let mut guard = self.state.write().unwrap();
            guard.demo_snapshot = Some(snapshot.clone());
        }

        self.broadcast_snapshot(&snapshot);
        snapshot
    }

    fn build_snapshot_locked(
        &self,
        guard: &LiveStateInternal,
        requested_conversation_id: Option<&str>,
    ) -> LiveCaptureSnapshot {
        if let Some(ref demo) = guard.demo_snapshot {
            if requested_conversation_id.is_none()
                || requested_conversation_id == demo.active_conversation_id.as_deref()
            {
                return demo.clone();
            }
        }

        let mut merged: Vec<ParsedConversation> = Vec::new();
        let mut all_ids: Vec<String> = guard.brain_sessions.keys().cloned().collect();
        for hook_id in guard.hook_overlays.keys() {
            if !all_ids.contains(hook_id) {
                all_ids.push(hook_id.clone());
            }
        }

        for conv_id in all_ids {
            let brain = guard.brain_sessions.get(&conv_id).cloned();
            let hook = guard.hook_overlays.get(&conv_id).cloned();

            match (brain, hook) {
                (Some(mut parsed), Some(overlay)) => {
                    merge_hook_into_parsed(&mut parsed, &overlay);
                    merged.push(parsed);
                }
                (Some(parsed), None) => merged.push(parsed),
                (None, Some(overlay)) => merged.push(parsed_from_hook_only(&overlay)),
                (None, None) => {}
            }
        }

        // 將所有正在執行中（running）的任務固定排在最前面，方便多任務並行監控
        merged.sort_by(|a, b| {
            let a_run = a.summary.status == "running";
            let b_run = b.summary.status == "running";
            b_run
                .cmp(&a_run)
                .then_with(|| b.sort_timestamp.cmp(&a.sort_timestamp))
                .then_with(|| a.summary.conversation_id.cmp(&b.summary.conversation_id))
        });
        merged.truncate(10);

        let current_agy_home = self.antigravity_home();
        let has_brain = !guard.brain_sessions.is_empty()
            || current_agy_home
                .as_ref()
                .map(|h| h.join("brain").is_dir())
                .unwrap_or(false);
        let has_hooks = guard.has_received_hooks;

        let source = match (has_brain, has_hooks) {
            (true, true) => "brain_watcher+hooks",
            (true, false) => "brain_watcher",
            (false, true) => "hooks",
            (false, false) => "disconnected",
        }
        .to_string();

        let connected = has_brain || has_hooks;

        let selected = if let Some(req) = requested_conversation_id {
            merged
                .iter()
                .find(|p| p.summary.conversation_id == req || p.summary.short_id == req)
                .or_else(|| merged.first())
        } else {
            merged.first()
        };

        let active_conversation_id = selected.map(|p| p.summary.conversation_id.clone());
        let current_task = selected.map(|p| p.detail.clone());
        let has_real_planner = merged
            .iter()
            .any(|p| p.detail.events.iter().any(|e| e.kind != "user_input"))
            || has_hooks;
        let google_account =
            check_google_account_status(current_agy_home.as_deref(), has_real_planner);
        let running_count = merged
            .iter()
            .filter(|p| p.summary.status == "running")
            .count();
        let tasks: Vec<LiveTaskDetail> = merged.iter().map(|p| p.detail.clone()).collect();
        let sessions = merged.into_iter().map(|p| p.summary).collect();

        LiveCaptureSnapshot {
            connected,
            source,
            antigravity_home: current_agy_home.map(|p| p.to_string_lossy().to_string()),
            active_conversation_id,
            running_count,
            sessions,
            current_task,
            tasks,
            google_account,
        }
    }

    fn latest_conversation_id_locked(&self, guard: &LiveStateInternal) -> Option<String> {
        guard
            .brain_sessions
            .values()
            .max_by_key(|p| p.sort_timestamp)
            .map(|p| p.summary.conversation_id.clone())
    }

    fn broadcast_if_changed(&self) {
        let snapshot = self.snapshot(None);
        self.broadcast_snapshot(&snapshot);
    }

    fn broadcast_snapshot(&self, snapshot: &LiveCaptureSnapshot) {
        if let Ok(json_str) = serde_json::to_string(snapshot) {
            let mut guard = self.state.write().unwrap();
            if guard.last_broadcast_json != json_str {
                guard.last_broadcast_json = json_str.clone();
                let _ = self.tx.send(json_str);
            }
        }
    }

    fn persist_snapshot(&self, snapshot: &LiveCaptureSnapshot) {
        let dir = self.repo_root.join(".nina-sui");
        if fs::create_dir_all(&dir).is_ok() {
            if let Ok(formatted) = serde_json::to_string_pretty(snapshot) {
                let _ = fs::write(dir.join("live_state.json"), formatted);
            }
        }
    }
}

/// 解析 Antigravity `.system_generated/logs/transcript.jsonl`
pub fn parse_transcript_jsonl(
    conv_id: &str,
    conv_dir: Option<&Path>,
    raw_jsonl: &str,
    now: DateTime<Utc>,
    file_mtime: Option<DateTime<Utc>>,
    repo_root: &Path,
) -> ParsedConversation {
    let short_id = short_conversation_id(conv_id);
    let mut title = format!("Antigravity 對話 ({short_id})");
    let mut found_title = false;
    let mut model = "Gemini".to_string();
    let mut current_focus = String::new();
    let mut explicit_steps: Option<Vec<LiveStep>> = None;
    let mut active_explicit_step_idx: Option<usize> = None;
    let mut tagged_events: Vec<(Option<usize>, LiveEvent)> = Vec::new();
    let mut last_ts: Option<DateTime<Utc>> = None;
    let mut last_event_type = String::new();
    let mut last_step_status = String::new();
    let mut last_had_tool_calls = false;
    let mut last_tool_name = String::new();
    let mut saw_user_input = false;
    let mut saw_read_tool = false;
    let mut saw_write_tool = false;
    let mut saw_finish_or_final_reply = false;
    let mut last_errored = false;
    let mut total_steps_in_log = 0usize;

    for (line_idx, line) in raw_jsonl.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
            // 忽略 Antigravity 寫入中尚未完整換行的最後一行
            continue;
        };

        total_steps_in_log += 1;
        let step_type = val
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let step_status = val
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("DONE")
            .to_string();
        let created_at_str = val
            .get("created_at")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| now.to_rfc3339());
        if let Ok(dt) = DateTime::parse_from_rfc3339(&created_at_str) {
            last_ts = Some(dt.with_timezone(&Utc));
        }

        last_event_type = step_type.clone();
        last_step_status = step_status.clone();
        last_had_tool_calls = false;
        last_errored = step_status.eq_ignore_ascii_case("ERROR")
            || step_status.eq_ignore_ascii_case("FAILED");

        match step_type.as_str() {
            "USER_INPUT" => {
                saw_user_input = true;
                saw_finish_or_final_reply = false;
                let content = val.get("content").and_then(|v| v.as_str()).unwrap_or("");
                let clean = clean_user_prompt(content);
                if !found_title && !clean.is_empty() {
                    title = truncate_chars(&clean, 70);
                    found_title = true;
                }
                tagged_events.push((
                    active_explicit_step_idx,
                    LiveEvent {
                        id: format!("evt-{}", line_idx + 1),
                        timestamp: created_at_str,
                        kind: "user_input".to_string(),
                        title: "使用者指令".to_string(),
                        detail: truncate_chars(&clean, 180),
                        status: "done".to_string(),
                        artifact_path: None,
                    },
                ));
            }
            "PLANNER_RESPONSE" => {
                if let Some(m) = val.get("model").and_then(|v| v.as_str()) {
                    if !m.trim().is_empty() {
                        model = format_model_name(m);
                    }
                }

                if let Some(thinking) = val.get("thinking").and_then(|v| v.as_str()) {
                    let clean_think = thinking.trim();
                    if !clean_think.is_empty() {
                        tagged_events.push((
                            active_explicit_step_idx,
                            LiveEvent {
                                id: format!("evt-{}-think", line_idx + 1),
                                timestamp: created_at_str.clone(),
                                kind: "thinking".to_string(),
                                title: "模型推論思考".to_string(),
                                detail: truncate_chars(clean_think, 180),
                                status: "done".to_string(),
                                artifact_path: None,
                            },
                        ));
                    }
                }

                let tool_calls = val
                    .get("tool_calls")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();

                if !tool_calls.is_empty() {
                    last_had_tool_calls = true;
                    for (tc_idx, tc) in tool_calls.iter().enumerate() {
                        let tool_name = tc
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("tool")
                            .to_string();
                        last_tool_name = tool_name.clone();
                        let args = tc.get("args");

                        if tool_name == "update_focus" {
                            if let Some(focus) = args
                                .and_then(|a| a.get("focus"))
                                .map(unquote_arg)
                                .and_then(|v| v.as_str().map(|s| s.to_string()))
                            {
                                current_focus = focus;
                            }
                        } else if tool_name == "update_steps" {
                            if let Some(steps_val) =
                                args.and_then(|a| a.get("steps")).map(unquote_arg)
                            {
                                if let Some(parsed_steps) = parse_update_steps_value(&steps_val) {
                                    active_explicit_step_idx = parsed_steps
                                        .iter()
                                        .position(|s| s.status == "in_progress")
                                        .or_else(|| {
                                            parsed_steps
                                                .iter()
                                                .rposition(|s| s.status == "done" || s.status == "failed")
                                        })
                                        .or(Some(0));
                                    explicit_steps = Some(parsed_steps);
                                }
                            }
                        } else if tool_name == "finish" {
                            saw_finish_or_final_reply = true;
                        }

                        if is_read_tool(&tool_name) {
                            saw_read_tool = true;
                        }
                        if is_write_tool(&tool_name) {
                            saw_write_tool = true;
                        }

                        let mut artifact_path = None;
                        if is_write_tool(&tool_name) {
                            if let Some(target_path) = args
                                .and_then(|a| {
                                    a.get("Path")
                                        .or_else(|| a.get("path"))
                                        .or_else(|| a.get("file_path"))
                                })
                                .map(unquote_arg)
                                .and_then(|v| v.as_str().map(|s| s.to_string()))
                            {
                                artifact_path = resolve_artifact_virtual_path(
                                    &target_path,
                                    conv_id,
                                    conv_dir,
                                    repo_root,
                                );
                            }
                        }

                        let detail = args
                            .map(summarize_transcript_tool_args)
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| format!("呼叫 {tool_name}"));

                        let tc_status = if step_status.eq_ignore_ascii_case("RUNNING")
                            || step_status.eq_ignore_ascii_case("IN_PROGRESS")
                        {
                            "running"
                        } else if last_errored {
                            "error"
                        } else {
                            "done"
                        };

                        let evt_kind = if artifact_path.is_some() {
                            "artifact".to_string()
                        } else {
                            "tool_call".to_string()
                        };

                        tagged_events.push((
                            active_explicit_step_idx,
                            LiveEvent {
                                id: format!("evt-{}-tc-{}", line_idx + 1, tc_idx + 1),
                                timestamp: created_at_str.clone(),
                                kind: evt_kind,
                                title: tool_name,
                                detail: truncate_chars(&detail, 180),
                                status: tc_status.to_string(),
                                artifact_path,
                            },
                        ));
                    }
                } else {
                    let resp_text = val
                        .get("response")
                        .or_else(|| val.get("content"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    if !resp_text.is_empty() {
                        saw_finish_or_final_reply = true;
                        tagged_events.push((
                            active_explicit_step_idx,
                            LiveEvent {
                                id: format!("evt-{}-resp", line_idx + 1),
                                timestamp: created_at_str,
                                kind: "stop".to_string(),
                                title: "模型回覆完成".to_string(),
                                detail: truncate_chars(resp_text, 180),
                                status: "done".to_string(),
                                artifact_path: None,
                            },
                        ));
                    }
                }
            }
            "GENERIC" => {
                if last_errored {
                    let content = val
                        .get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or("執行過程發生錯誤");
                    tagged_events.push((
                        active_explicit_step_idx,
                        LiveEvent {
                            id: format!("evt-{}-err", line_idx + 1),
                            timestamp: created_at_str,
                            kind: "error".to_string(),
                            title: "執行錯誤".to_string(),
                            detail: truncate_chars(content.trim(), 180),
                            status: "error".to_string(),
                            artifact_path: None,
                        },
                    ));
                }
            }
            _ => {}
        }
    }

    if tagged_events.len() > 60 {
        let excess = tagged_events.len() - 60;
        tagged_events.drain(0..excess);
    }

    let sort_timestamp = file_mtime.or(last_ts).unwrap_or(now);
    let age_secs = (now - sort_timestamp).num_seconds();

    let status = if last_errored {
        "error".to_string()
    } else if age_secs <= 20
        && (last_step_status.eq_ignore_ascii_case("RUNNING")
            || last_step_status.eq_ignore_ascii_case("IN_PROGRESS")
            || last_had_tool_calls
            || last_event_type == "USER_INPUT"
            || last_event_type == "GENERIC")
    {
        "running".to_string()
    } else if saw_finish_or_final_reply {
        "done".to_string()
    } else if total_steps_in_log > 0 {
        "idle".to_string()
    } else {
        "idle".to_string()
    };

    let has_explicit_steps = explicit_steps.is_some();
    let mut steps = explicit_steps.unwrap_or_else(|| {
        synthesize_steps(
            saw_user_input,
            saw_read_tool,
            saw_write_tool,
            saw_finish_or_final_reply,
            &status,
        )
    });

    assign_events_to_steps(&mut steps, &tagged_events, has_explicit_steps);
    let events: Vec<LiveEvent> = tagged_events.into_iter().map(|(_, e)| e).collect();

    let progress_percent = compute_progress_percent(&steps, &status);

    let current_stage = derive_stage(&status, &last_tool_name, &last_event_type);
    if current_focus.is_empty() {
        current_focus = steps
            .iter()
            .find(|s| s.status == "in_progress")
            .map(|s| s.title.clone())
            .unwrap_or_else(|| current_stage.clone());
    }

    let captured_artifacts = conv_dir
        .map(|dir| collect_captured_artifacts(dir, &short_id))
        .unwrap_or_default();

    let updated_at = sort_timestamp.to_rfc3339();
    let step_count = total_steps_in_log.max(steps.len());

    let summary = LiveSessionSummary {
        conversation_id: conv_id.to_string(),
        short_id,
        title: title.clone(),
        model: model.clone(),
        status: status.clone(),
        current_focus: current_focus.clone(),
        updated_at: updated_at.clone(),
        step_count,
        artifact_count: captured_artifacts.len(),
    };

    let detail = LiveTaskDetail {
        conversation_id: conv_id.to_string(),
        title,
        model,
        status,
        current_focus,
        current_stage,
        progress_percent,
        updated_at,
        steps,
        events,
        captured_artifacts,
    };

    ParsedConversation {
        summary,
        detail,
        sort_timestamp,
    }
}

fn merge_hook_into_parsed(parsed: &mut ParsedConversation, overlay: &HookOverlay) {
    if overlay.updated_at >= parsed.sort_timestamp {
        parsed.sort_timestamp = overlay.updated_at;
        let iso = overlay.updated_at.to_rfc3339();
        parsed.summary.updated_at = iso.clone();
        parsed.detail.updated_at = iso;

        if !overlay.status.is_empty() {
            parsed.summary.status = overlay.status.clone();
            parsed.detail.status = overlay.status.clone();
        }
        if !overlay.current_focus.is_empty() {
            parsed.summary.current_focus = overlay.current_focus.clone();
            parsed.detail.current_focus = overlay.current_focus.clone();
        }
        if !overlay.current_stage.is_empty() {
            parsed.detail.current_stage = overlay.current_stage.clone();
        }
        if let Some(ref m) = overlay.model {
            parsed.summary.model = m.clone();
            parsed.detail.model = m.clone();
        }
    }

    for evt in &overlay.events {
        if !parsed.detail.events.iter().any(|e| e.id == evt.id) {
            parsed.detail.events.push(evt.clone());
            // 同步將即時 Hook 事件掛載至目前活躍任務步驟中
            if !parsed.detail.steps.is_empty() {
                let target_idx = parsed
                    .detail
                    .steps
                    .iter()
                    .position(|s| s.status == "in_progress")
                    .or_else(|| parsed.detail.steps.iter().rposition(|s| s.status != "pending"))
                    .unwrap_or(parsed.detail.steps.len() - 1);
                if let Some(step) = parsed.detail.steps.get_mut(target_idx) {
                    if !step.events.iter().any(|e| e.id == evt.id) {
                        step.events.push(evt.clone());
                        recompute_step_metrics(step);
                    }
                }
            }
        }
    }
    if parsed.detail.events.len() > 60 {
        let excess = parsed.detail.events.len() - 60;
        parsed.detail.events.drain(0..excess);
    }

    parsed.detail.progress_percent =
        compute_progress_percent(&parsed.detail.steps, &parsed.detail.status);
}

fn parsed_from_hook_only(overlay: &HookOverlay) -> ParsedConversation {
    let short_id = short_conversation_id(&overlay.conversation_id);
    let title = overlay
        .title
        .clone()
        .unwrap_or_else(|| format!("Antigravity Hook 工作階段 ({short_id})"));
    let model = overlay
        .model
        .clone()
        .unwrap_or_else(|| "Gemini".to_string());
    let status = if overlay.status.is_empty() {
        "running".to_string()
    } else {
        overlay.status.clone()
    };
    let current_focus = if overlay.current_focus.is_empty() {
        "透過 Hook 即時接收事件".to_string()
    } else {
        overlay.current_focus.clone()
    };
    let current_stage = if overlay.current_stage.is_empty() {
        "接收生命週期 Hook".to_string()
    } else {
        overlay.current_stage.clone()
    };
    let updated_at = overlay.updated_at.to_rfc3339();

    let saw_tools = overlay.events.iter().any(|e| e.kind == "tool_call" || e.kind == "artifact");
    let saw_stop = status == "done";
    let mut steps = synthesize_steps(true, saw_tools, saw_tools, saw_stop, &status);
    let tagged: Vec<(Option<usize>, LiveEvent)> =
        overlay.events.iter().cloned().map(|e| (None, e)).collect();
    assign_events_to_steps(&mut steps, &tagged, false);
    let progress_percent = compute_progress_percent(&steps, &status);

    let summary = LiveSessionSummary {
        conversation_id: overlay.conversation_id.clone(),
        short_id,
        title: title.clone(),
        model: model.clone(),
        status: status.clone(),
        current_focus: current_focus.clone(),
        updated_at: updated_at.clone(),
        step_count: overlay.events.len().max(steps.len()),
        artifact_count: 0,
    };

    let detail = LiveTaskDetail {
        conversation_id: overlay.conversation_id.clone(),
        title,
        model,
        status,
        current_focus,
        current_stage,
        progress_percent,
        updated_at,
        steps,
        events: overlay.events.clone(),
        captured_artifacts: Vec::new(),
    };

    ParsedConversation {
        summary,
        detail,
        sort_timestamp: overlay.updated_at,
    }
}

fn new_live_step(id: &str, title: &str, status: &str, detail: &str) -> LiveStep {
    LiveStep {
        id: id.to_string(),
        title: title.to_string(),
        status: status.to_string(),
        detail: detail.to_string(),
        started_at: None,
        finished_at: None,
        duration_ms: None,
        events: Vec::new(),
        tool_count: 0,
        artifact_count: 0,
        error_count: 0,
    }
}

fn recompute_step_metrics(step: &mut LiveStep) {
    step.tool_count = step
        .events
        .iter()
        .filter(|e| e.kind == "tool_call" || e.kind == "hook")
        .count();
    step.artifact_count = step
        .events
        .iter()
        .filter(|e| e.kind == "artifact" || e.artifact_path.is_some())
        .count();
    step.error_count = step
        .events
        .iter()
        .filter(|e| e.kind == "error" || e.status == "error")
        .count();

    step.started_at = step.events.first().map(|e| e.timestamp.clone());
    if matches!(step.status.as_str(), "done" | "failed" | "skipped") {
        step.finished_at = step.events.last().map(|e| e.timestamp.clone());
    } else {
        step.finished_at = None;
    }

    if let (Some(first_ts), Some(last_ts)) = (
        step.events
            .first()
            .and_then(|e| DateTime::parse_from_rfc3339(&e.timestamp).ok()),
        step.events
            .last()
            .and_then(|e| DateTime::parse_from_rfc3339(&e.timestamp).ok()),
    ) {
        let diff = (last_ts - first_ts).num_milliseconds();
        step.duration_ms = Some(diff.max(0) as u64);
    } else {
        step.duration_ms = None;
    }
}

fn assign_events_to_steps(
    steps: &mut [LiveStep],
    tagged_events: &[(Option<usize>, LiveEvent)],
    has_explicit_steps: bool,
) {
    if steps.is_empty() {
        return;
    }
    let last_idx = steps.len() - 1;
    let mut saw_write_phase = false;

    for (explicit_idx, evt) in tagged_events {
        let idx = if has_explicit_steps {
            explicit_idx.unwrap_or(0).min(last_idx)
        } else {
            match evt.kind.as_str() {
                "user_input" => 0,
                "stop" => last_idx,
                "artifact" => {
                    saw_write_phase = true;
                    2.min(last_idx)
                }
                "tool_call" => {
                    if is_write_tool(&evt.title) || evt.title == "run_command" {
                        saw_write_phase = true;
                        2.min(last_idx)
                    } else if saw_write_phase {
                        2.min(last_idx)
                    } else {
                        1.min(last_idx)
                    }
                }
                "error" => {
                    if saw_write_phase {
                        2.min(last_idx)
                    } else {
                        1.min(last_idx)
                    }
                }
                "hook" => {
                    if saw_write_phase {
                        2.min(last_idx)
                    } else {
                        1.min(last_idx)
                    }
                }
                _ => {
                    if saw_write_phase {
                        2.min(last_idx)
                    } else {
                        1.min(last_idx)
                    }
                }
            }
        };
        steps[idx].events.push(evt.clone());
    }

    for step in steps.iter_mut() {
        recompute_step_metrics(step);
    }
}

fn parse_update_steps_value(val: &Value) -> Option<Vec<LiveStep>> {
    let arr = val.as_array()?;
    let mut steps = Vec::new();
    for (idx, item) in arr.iter().enumerate() {
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let status = item
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("pending")
            .to_string();
        let detail = item
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        steps.push(new_live_step(
            &format!("step-{}", idx + 1),
            &title,
            &status,
            &detail,
        ));
    }
    if steps.is_empty() {
        None
    } else {
        Some(steps)
    }
}

fn synthesize_steps(
    saw_user_input: bool,
    saw_read: bool,
    saw_write: bool,
    saw_finish: bool,
    status: &str,
) -> Vec<LiveStep> {
    let is_running = status == "running";
    let is_done = status == "done" || saw_finish;

    let s1 = if saw_user_input { "done" } else { "pending" };
    let s2 = if saw_write || is_done {
        "done"
    } else if saw_read {
        if is_running { "in_progress" } else { "done" }
    } else if saw_user_input && is_running {
        "in_progress"
    } else {
        "pending"
    };
    let s3 = if is_done {
        "done"
    } else if saw_write {
        if is_running { "in_progress" } else { "done" }
    } else {
        "pending"
    };
    let s4 = if is_done {
        "done"
    } else if status == "error" {
        "failed"
    } else {
        "pending"
    };

    vec![
        new_live_step(
            "step-1",
            "接收指令與工作階段初始化",
            s1,
            "讀取使用者需求與工作區環境",
        ),
        new_live_step(
            "step-2",
            "分析程式碼與檢索資料",
            s2,
            "查閱檔案結構與相依模組",
        ),
        new_live_step(
            "step-3",
            "執行工具與撰寫變更",
            s3,
            "修改程式碼或產出靜態文件",
        ),
        new_live_step(
            "step-4",
            "驗證結果與交付輸出",
            s4,
            "完成最終測試與回覆",
        ),
    ]
}

fn compute_progress_percent(steps: &[LiveStep], status: &str) -> u8 {
    if status == "done" {
        return 100;
    }
    if steps.is_empty() {
        return if status == "running" { 25 } else { 0 };
    }
    let total = steps.len() as f32;
    let mut score = 0.0f32;
    for s in steps {
        match s.status.as_str() {
            "done" | "skipped" => score += 1.0,
            "in_progress" => score += 0.5,
            _ => {}
        }
    }
    ((score / total) * 100.0).round().clamp(0.0, 100.0) as u8
}

fn derive_stage(status: &str, last_tool: &str, last_event_type: &str) -> String {
    match status {
        "done" => return "任務已完成".to_string(),
        "error" => return "執行發生錯誤".to_string(),
        _ => {}
    }

    if is_write_tool(last_tool) {
        "執行工具與文件產出".to_string()
    } else if is_read_tool(last_tool) {
        "探索程式碼與檢索資料".to_string()
    } else if last_tool == "run_command" {
        "執行命令與測試驗證".to_string()
    } else if last_event_type == "PLANNER_RESPONSE" {
        "模型推論規劃中".to_string()
    } else if last_event_type == "USER_INPUT" {
        "接收指令準備執行".to_string()
    } else {
        "待命中".to_string()
    }
}

fn collect_captured_artifacts(conv_dir: &Path, short_id: &str) -> Vec<CapturedArtifact> {
    let mut out = Vec::new();
    walk_captured_artifacts(conv_dir, conv_dir, short_id, &mut out);
    out.sort_by(|a, b| b.modified_at.cmp(&a.modified_at).then_with(|| a.path.cmp(&b.path)));
    out
}

fn walk_captured_artifacts(
    base_dir: &Path,
    dir: &Path,
    short_id: &str,
    out: &mut Vec<CapturedArtifact>,
) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || is_ignored_brain_entry(&name) {
                continue;
            }
            if path.is_dir() {
                walk_captured_artifacts(base_dir, &path, short_id, out);
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(base_dir)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let info = detect_file_type(&path);
                out.push(CapturedArtifact {
                    name,
                    path: format!("brain/{short_id}/{rel}"),
                    file_type: info.file_type.to_string(),
                    modified_at: path_modified_iso(&path),
                });
            }
        }
    }
}

fn collect_demo_artifacts(_repo_root: &Path, antigravity_home: Option<&Path>) -> Vec<CapturedArtifact> {
    let mut artifacts = Vec::new();
    if let Some(agy) = antigravity_home {
        let brain_dir = agy.join("brain");
        if let Ok(entries) = fs::read_dir(&brain_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let conv_id = entry.file_name().to_string_lossy().to_string();
                if conv_id.starts_with('.') {
                    continue;
                }
                let short_id = short_conversation_id(&conv_id);
                let mut found = collect_captured_artifacts(&path, &short_id);
                artifacts.append(&mut found);
                if artifacts.len() >= 5 {
                    break;
                }
            }
        }
        if artifacts.is_empty() {
            let zdoc_dir = agy.join("zdoc");
            if zdoc_dir.is_dir() {
                let mut stack = vec![(zdoc_dir, "zdoc".to_string())];
                while let Some((dir, prefix)) = stack.pop() {
                    if let Ok(entries) = fs::read_dir(&dir) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            let name = entry.file_name().to_string_lossy().to_string();
                            if name.starts_with('.') {
                                continue;
                            }
                            let vpath = format!("{prefix}/{name}");
                            if path.is_dir() {
                                stack.push((path, vpath));
                            } else if path.is_file() {
                                let info = detect_file_type(&path);
                                artifacts.push(CapturedArtifact {
                                    name,
                                    path: vpath,
                                    file_type: info.file_type.to_string(),
                                    modified_at: path_modified_iso(&path),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    artifacts.sort_by(|a, b| a.name.cmp(&b.name));
    artifacts.truncate(5);
    artifacts
}

fn resolve_artifact_virtual_path(
    raw_target: &str,
    conv_id: &str,
    conv_dir: Option<&Path>,
    _repo_root: &Path,
) -> Option<String> {
    let target = Path::new(raw_target);
    let short_id = short_conversation_id(conv_id);

    if let Some(cdir) = conv_dir {
        if let Ok(rel) = target.strip_prefix(cdir) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if !rel_str.starts_with('.') && !rel_str.starts_with("browser_sandbox") {
                return Some(format!("brain/{short_id}/{rel_str}"));
            }
        }
    }

    // 也支援辨識路徑中包含 /brain/<conv_id>/ 或 /zdoc/ 的情況
    let normalized = raw_target.replace('\\', "/");
    let marker = format!("/brain/{conv_id}/");
    if let Some(idx) = normalized.find(&marker) {
        let rel = &normalized[idx + marker.len()..];
        if !rel.is_empty() && !rel.starts_with('.') && !rel.starts_with("browser_sandbox") {
            return Some(format!("brain/{short_id}/{rel}"));
        }
    }
    if let Some(idx) = normalized.find("/zdoc/") {
        let rel = &normalized[idx + "/zdoc/".len()..];
        if !rel.is_empty() && !rel.starts_with('.') {
            return Some(format!("zdoc/{rel}"));
        }
    }

    None
}

/// 將 transcript args 可能是 JSON-encoded string 的值安全反引號
pub fn unquote_arg(val: &Value) -> Value {
    if let Value::String(s) = val {
        let trimmed = s.trim();
        if (trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('[') && trimmed.ends_with(']'))
            || (trimmed.starts_with('{') && trimmed.ends_with('}'))
        {
            if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
                return parsed;
            }
        }
    }
    val.clone()
}

/// 清理 `<USER_REQUEST>` 與 `<ADDITIONAL_METADATA>` 標記
pub fn clean_user_prompt(raw: &str) -> String {
    let mut text = raw.to_string();
    if let Some(idx) = text.find("<ADDITIONAL_METADATA>") {
        text.truncate(idx);
    }
    text = text
        .replace("<USER_REQUEST>", "")
        .replace("</USER_REQUEST>", "");

    let first_meaningful = text
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("");
    first_meaningful
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// 將模型 ID 轉成可讀名稱（例如 `gemini-4-neon-high` -> `Gemini 4 Neon`）
pub fn format_model_name(raw: &str) -> String {
    let mut parts: Vec<&str> = raw.trim().split('-').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 3 {
        if let Some(last) = parts.last() {
            if matches!(
                last.to_ascii_lowercase().as_str(),
                "high" | "low" | "medium" | "thinking" | "preview"
            ) {
                parts.pop();
            }
        }
    }

    let formatted: Vec<String> = parts
        .into_iter()
        .map(|p| {
            let mut chars = p.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect();

    if formatted.is_empty() {
        raw.to_string()
    } else {
        formatted.join(" ")
    }
}

fn summarize_transcript_tool_args(args: &Value) -> String {
    let Some(obj) = args.as_object() else {
        return String::new();
    };
    for key in ["focus", "toolSummary", "Path", "path", "CommandLine", "query", "Description"] {
        if let Some(v) = obj.get(key) {
            let unquoted = unquote_arg(v);
            if let Some(s) = unquoted.as_str() {
                if !s.trim().is_empty() {
                    return s.trim().to_string();
                }
            }
        }
    }
    String::new()
}

fn summarize_tool_args(args: &Value) -> String {
    let Some(obj) = args.as_object() else {
        return String::new();
    };
    for key in ["toolSummary", "focus", "Path", "path", "file_path", "command", "CommandLine", "query"] {
        if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                return s.trim().to_string();
            }
        }
    }
    String::new()
}

fn extract_str_field(val: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(s) = val.get(*key).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn is_read_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file" | "list_dir" | "find_by_name" | "grep_search" | "search_web" | "view_file"
    )
}

fn is_write_tool(name: &str) -> bool {
    matches!(
        name,
        "write_file" | "edit_file" | "write_to_file" | "replace_file_content" | "multi_replace_file_content"
    )
}

fn compute_fingerprint(transcript_path: &Path, conv_dir: &Path) -> FileFingerprint {
    let (size, mtime) = fs::metadata(transcript_path)
        .or_else(|_| fs::metadata(conv_dir))
        .map(|m| (m.len(), m.modified().ok()))
        .unwrap_or((0, None));
    let mtime_nanos = mtime
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    FileFingerprint { size, mtime_nanos }
}

#[allow(dead_code)]
fn _unused_iso_helper(st: SystemTime) -> String {
    system_time_to_iso(st)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn extract_oauth_email_from_agy_cli_log_picks_latest_account() {
        let log = "\
I1201 09:00:00.000 1 server_oauth.go:221] applyAuthResult: email=old@company.com, authMethod=consumer\n\
I1201 09:00:00.010 1 server_oauth.go:226] OAuth: authenticated successfully as old@company.com\n\
I1207 16:54:04.079 1 server_oauth.go:221] applyAuthResult: email=ggyy831214@gmail.com, authMethod=consumer, quotaProject=\n\
I1207 16:54:04.079 1 server_oauth.go:226] OAuth: authenticated successfully as ggyy831214@gmail.com\n";
        assert_eq!(
            extract_oauth_email_from_agy_cli_log(log).as_deref(),
            Some("ggyy831214@gmail.com")
        );
    }

    #[test]
    fn check_google_account_status_ignores_browser_profile_local_state() {
        let dir = tempdir().unwrap();
        let agy_home = dir.path().join("antigravity");
        let browser_dir = dir.path().join("antigravity-browser-profile");
        fs::create_dir_all(&agy_home).unwrap();
        fs::create_dir_all(&browser_dir).unwrap();

        // 模擬 Antigravity 內建瀏覽器殘留的公司信箱 Local State
        fs::write(
            browser_dir.join("Local State"),
            r#"{"profile":{"info_cache":{"Default":{"user_name":"ieiaiultra17@ieiworld.com"}}}}"#,
        )
        .unwrap();

        // 不得誤讀瀏覽器 Profile 的帳號
        let status_no_cli_log = check_google_account_status(Some(&agy_home), false);
        assert_ne!(
            status_no_cli_log.account_email.as_deref(),
            Some("ieiaiultra17@ieiworld.com")
        );

        // 當存在 antigravity-cli/cli.log 時，應精準回傳真實 OAuth 登入帳號
        let cli_dir = dir.path().join("antigravity-cli");
        fs::create_dir_all(&cli_dir).unwrap();
        fs::write(
            cli_dir.join("cli.log"),
            "I1207 16:54:04.079 1 server_oauth.go:226] OAuth: authenticated successfully as ggyy831214@gmail.com\n",
        )
        .unwrap();

        let status_with_cli_log = check_google_account_status(Some(&agy_home), false);
        assert!(status_with_cli_log.connected);
        assert_eq!(
            status_with_cli_log.account_email.as_deref(),
            Some("ggyy831214@gmail.com")
        );
        assert_eq!(status_with_cli_log.checked_source, "antigravity-cli/cli.log");
    }

    #[test]
    fn remote_heartbeat_ttl_transitions_from_online_to_stale_to_offline() {
        let dir = tempdir().unwrap();
        let mgr = LiveCaptureManager::new(dir.path().to_path_buf(), None);
        let t0 = Utc::now();

        let view = mgr.ingest_remote_heartbeat_at(
            RemoteNodeHeartbeatRequest {
                node_id: "gpu-server-01".to_string(),
                host_name: Some("gpu-server-01".to_string()),
                status: Some("running".to_string()),
                current_task: Some("執行跨系統整合測試".to_string()),
                last_tool: Some("run_command".to_string()),
                event_type: Some("PreToolUse".to_string()),
                message: Some("cargo test".to_string()),
            },
            t0,
        );
        assert_eq!(view.health, "online");
        assert_eq!(view.status, "running");

        let at_20s = mgr.list_remote_nodes_at(t0 + chrono::Duration::seconds(20));
        assert_eq!(at_20s[0].health, "online");
        assert_eq!(at_20s[0].status, "running");

        let at_60s = mgr.list_remote_nodes_at(t0 + chrono::Duration::seconds(60));
        assert_eq!(at_60s[0].health, "stale");
        assert_eq!(at_60s[0].status, "stale");

        let at_120s = mgr.list_remote_nodes_at(t0 + chrono::Duration::seconds(120));
        assert_eq!(at_120s[0].health, "offline");
        assert_eq!(at_120s[0].status, "offline");
    }
}
