use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SCOPE_OPENID: &str = "openid";
pub const SCOPE_USERINFO_EMAIL: &str = "https://www.googleapis.com/auth/userinfo.email";
pub const SCOPE_USERINFO_PROFILE: &str = "https://www.googleapis.com/auth/userinfo.profile";
pub const SCOPE_DRIVE: &str = "https://www.googleapis.com/auth/drive";
pub const SCOPE_DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";
pub const SCOPE_CALENDAR: &str = "https://www.googleapis.com/auth/calendar";
pub const SCOPE_PRESENTATIONS: &str = "https://www.googleapis.com/auth/presentations";
/// Google 官方授權呼叫 Gemini API (`generativelanguage.googleapis.com/v1beta/...:generateContent`) 的正式 OAuth Scope
/// （註：裸字串 `.../auth/generative-language` 會被 Google OAuth 同意畫面以 `400 invalid_scope` 拒絕）
pub const SCOPE_GENERATIVE_LANGUAGE: &str = "https://www.googleapis.com/auth/cloud-platform";

pub const DEFAULT_REDIRECT_URI: &str = "http://localhost:4173/api/google/oauth/callback";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
pub const UNIFIED_DRIVE_ROOT_FOLDER: &str = "nina-sui";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleScopeDescriptor {
    pub uri: String,
    pub label: String,
    pub feature: String, // "auth" | "drive" | "calendar" | "slides" | "gemini"
    pub description: String,
    pub required: bool,
    pub requested: bool,
    pub granted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GoogleCapabilities {
    pub drive: bool,
    pub calendar: bool,
    pub slides: bool,
    pub gemini: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAuthSecretStore {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default = "default_redirect_uri")]
    pub redirect_uri: String,
    #[serde(default = "default_requested_scopes")]
    pub requested_scopes: Vec<String>,
    #[serde(default)]
    pub granted_scopes: Vec<String>,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at_epoch: Option<i64>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

fn default_redirect_uri() -> String {
    DEFAULT_REDIRECT_URI.to_string()
}

pub fn default_requested_scopes() -> Vec<String> {
    vec![
        SCOPE_OPENID.to_string(),
        SCOPE_USERINFO_EMAIL.to_string(),
        SCOPE_USERINFO_PROFILE.to_string(),
        SCOPE_DRIVE.to_string(),
        SCOPE_CALENDAR.to_string(),
        SCOPE_PRESENTATIONS.to_string(),
        SCOPE_GENERATIVE_LANGUAGE.to_string(),
    ]
}

impl Default for GoogleAuthSecretStore {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            client_secret: None,
            project_id: None,
            redirect_uri: default_redirect_uri(),
            requested_scopes: default_requested_scopes(),
            granted_scopes: Vec::new(),
            access_token: None,
            refresh_token: None,
            expires_at_epoch: None,
            email: None,
            name: None,
            picture: None,
            updated_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAuthStatusPublic {
    pub signed_in: bool,
    pub configured: bool,
    #[serde(default)]
    pub configured_by_env: bool,
    pub client_id: String,
    pub has_client_secret: bool,
    pub masked_client_secret: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    pub redirect_uri: String,
    pub email: Option<String>,
    pub name: Option<String>,
    pub picture: Option<String>,
    pub requested_scopes: Vec<String>,
    pub granted_scopes: Vec<String>,
    pub scope_catalog: Vec<GoogleScopeDescriptor>,
    pub capabilities: GoogleCapabilities,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGoogleAuthConfigRequest {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub clear_client_secret: bool,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub clear_project_id: bool,
    #[serde(default)]
    pub redirect_uri: Option<String>,
    #[serde(default)]
    pub requested_scopes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartGoogleOAuthRequest {
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    pub redirect_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGoogleOAuthResponse {
    pub auth_url: String,
    pub state: String,
    pub scopes: Vec<String>,
    pub redirect_uri: String,
}

#[derive(Debug, Clone)]
pub enum GoogleAuthError {
    NotSignedIn(String),
    MissingScope {
        feature: String,
        required_scopes: Vec<String>,
        message: String,
    },
    ApiError(String),
}

impl GoogleAuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotSignedIn(_) => "GOOGLE_AUTH_REQUIRED",
            Self::MissingScope { .. } => "GOOGLE_SCOPE_MISSING",
            Self::ApiError(_) => "GOOGLE_API_ERROR",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::NotSignedIn(m) => m,
            Self::MissingScope { message, .. } => message,
            Self::ApiError(m) => m,
        }
    }

    pub fn required_scopes(&self) -> Vec<String> {
        match self {
            Self::MissingScope {
                required_scopes, ..
            } => required_scopes.clone(),
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct PendingOAuthSession {
    code_verifier: String,
    redirect_uri: String,
    requested_scopes: Vec<String>,
    created_at_epoch: i64,
}

static PENDING_OAUTH: OnceLock<Mutex<HashMap<String, PendingOAuthSession>>> = OnceLock::new();

fn pending_oauth_map() -> &'static Mutex<HashMap<String, PendingOAuthSession>> {
    PENDING_OAUTH.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleDriveSyncProgress {
    pub running: bool,
    pub operation: String, // "sync" | "restore" | "pull_inbox" | "idle"
    pub percent: u8,
    pub stage: String,
    pub current_item: String,
    pub completed_count: usize,
    pub total_count: usize,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub elapsed_secs: u64,
    pub message: Option<String>,
    pub error: Option<String>,
}

impl Default for GoogleDriveSyncProgress {
    fn default() -> Self {
        Self {
            running: false,
            operation: "idle".to_string(),
            percent: 0,
            stage: String::new(),
            current_item: String::new(),
            completed_count: 0,
            total_count: 0,
            started_at: None,
            finished_at: None,
            elapsed_secs: 0,
            message: None,
            error: None,
        }
    }
}

#[derive(Debug, Default)]
struct DriveProgressRuntime {
    progress: GoogleDriveSyncProgress,
    started_epoch: Option<u64>,
}

static DRIVE_PROGRESS: OnceLock<Mutex<DriveProgressRuntime>> = OnceLock::new();

fn drive_progress_lock() -> &'static Mutex<DriveProgressRuntime> {
    DRIVE_PROGRESS.get_or_init(|| Mutex::new(DriveProgressRuntime::default()))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn get_drive_sync_progress() -> GoogleDriveSyncProgress {
    let mut guard = drive_progress_lock().lock().unwrap();
    if guard.progress.running {
        if let Some(st) = guard.started_epoch {
            guard.progress.elapsed_secs = now_secs().saturating_sub(st);
        }
    }
    guard.progress.clone()
}

pub fn set_drive_sync_progress(
    running: bool,
    operation: &str,
    percent: u8,
    stage: impl Into<String>,
    current_item: impl Into<String>,
    completed_count: usize,
    total_count: usize,
    message: Option<String>,
    error: Option<String>,
) {
    let mut guard = drive_progress_lock().lock().unwrap();
    if running && guard.started_epoch.is_none() {
        guard.started_epoch = Some(now_secs());
        guard.progress.started_at = Some(Utc::now().to_rfc3339());
        guard.progress.finished_at = None;
    }
    let elapsed = guard
        .started_epoch
        .map(|st| now_secs().saturating_sub(st))
        .unwrap_or(0);
    guard.progress.running = running;
    guard.progress.operation = operation.to_string();
    guard.progress.percent = percent.min(100);
    guard.progress.stage = stage.into();
    guard.progress.current_item = current_item.into();
    guard.progress.completed_count = completed_count;
    guard.progress.total_count = total_count;
    guard.progress.elapsed_secs = elapsed;
    guard.progress.message = message;
    guard.progress.error = error;
    if !running {
        guard.progress.finished_at = Some(Utc::now().to_rfc3339());
        guard.started_epoch = None;
    }
}

pub fn secret_store_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("google_auth_secret.json")
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn parse_dotenv_file(path: &Path, key: &str) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        let Some((k, v)) = cleaned.split_once('=') else {
            continue;
        };
        if k.trim() == key {
            let val = v
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string();
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    None
}

fn resolve_oauth_env_var(repo_root: &Path, key: &str) -> Option<String> {
    if let Some(v) = env_non_empty(key) {
        return Some(v);
    }
    if let Some(v) = parse_dotenv_file(&repo_root.join(".env"), key) {
        return Some(v);
    }
    #[cfg(not(test))]
    {
        if let Some(base) = directories::BaseDirs::new() {
            if let Some(v) = parse_dotenv_file(&base.home_dir().join(".nina-sui/.env"), key) {
                return Some(v);
            }
        }
    }
    match key {
        "NINA_GOOGLE_CLIENT_ID" => option_env!("NINA_DEFAULT_GOOGLE_CLIENT_ID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        "NINA_GOOGLE_CLIENT_SECRET" => option_env!("NINA_DEFAULT_GOOGLE_CLIENT_SECRET")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        "NINA_GOOGLE_PROJECT_ID" => option_env!("NINA_DEFAULT_GOOGLE_PROJECT_ID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        _ => None,
    }
}

fn load_raw_secret_store(repo_root: &Path) -> GoogleAuthSecretStore {
    let path = secret_store_path(repo_root);
    if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<GoogleAuthSecretStore>(&raw).ok())
            .unwrap_or_default()
    } else {
        GoogleAuthSecretStore::default()
    }
}

pub fn load_secret_store(repo_root: &Path) -> GoogleAuthSecretStore {
    let mut store = load_raw_secret_store(repo_root);
    if store.client_id.trim().is_empty() {
        if let Some(env_id) = resolve_oauth_env_var(repo_root, "NINA_GOOGLE_CLIENT_ID") {
            store.client_id = env_id;
        }
    }
    if store
        .client_secret
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        if let Some(env_sec) = resolve_oauth_env_var(repo_root, "NINA_GOOGLE_CLIENT_SECRET") {
            store.client_secret = Some(env_sec);
        }
    }
    if store
        .project_id
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        if let Some(env_proj) = resolve_oauth_env_var(repo_root, "NINA_GOOGLE_PROJECT_ID") {
            store.project_id = Some(env_proj);
        }
    }
    if store.redirect_uri.trim().is_empty() || store.redirect_uri == DEFAULT_REDIRECT_URI {
        if let Some(env_uri) = resolve_oauth_env_var(repo_root, "NINA_GOOGLE_REDIRECT_URI") {
            store.redirect_uri = env_uri;
        }
    }
    if store.redirect_uri.trim().is_empty() {
        store.redirect_uri = default_redirect_uri();
    }
    if store.requested_scopes.is_empty() {
        store.requested_scopes = default_requested_scopes();
    }
    store.requested_scopes = normalize_scopes(&store.requested_scopes);
    store
}

pub fn save_secret_store(
    repo_root: &Path,
    store: &GoogleAuthSecretStore,
) -> Result<(), String> {
    let path = secret_store_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立 .nina-sui 目錄失敗：{e}"))?;
    }
    let raw = serde_json::to_string_pretty(store)
        .map_err(|e| format!("序列化 Google 驗證設定失敗：{e}"))?;
    fs::write(&path, raw).map_err(|e| format!("寫入 Google 驗證設定失敗：{e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn allowed_standard_scope_uris() -> [&'static str; 8] {
    [
        SCOPE_OPENID,
        SCOPE_USERINFO_EMAIL,
        SCOPE_USERINFO_PROFILE,
        SCOPE_DRIVE,
        SCOPE_DRIVE_FILE,
        SCOPE_CALENDAR,
        SCOPE_PRESENTATIONS,
        SCOPE_GENERATIVE_LANGUAGE,
    ]
}

/// 嚴格過濾僅保留 Google 官方內定標準 Scopes，並確保必選身分識別 Scope 存在
pub fn normalize_scopes(raw: &[String]) -> Vec<String> {
    let allowed: HashSet<&str> = allowed_standard_scope_uris().into_iter().collect();
    let mut out: Vec<String> = vec![
        SCOPE_OPENID.to_string(),
        SCOPE_USERINFO_EMAIL.to_string(),
        SCOPE_USERINFO_PROFILE.to_string(),
    ];
    let mut seen: HashSet<String> = out.iter().cloned().collect();
    for s in raw {
        let trimmed = s.trim();
        // 自動將舊版會觸發 400 invalid_scope 的裸字串遷移至官方 cloud-platform Scope
        let mapped = if trimmed == "https://www.googleapis.com/auth/generative-language" {
            SCOPE_GENERATIVE_LANGUAGE
        } else {
            trimmed
        };
        if allowed.contains(mapped) && seen.insert(mapped.to_string()) {
            out.push(mapped.to_string());
        }
    }
    // 若同時勾選 drive 與 drive.file，保留權限完整的 drive
    if out.iter().any(|s| s == SCOPE_DRIVE) {
        out.retain(|s| s != SCOPE_DRIVE_FILE);
    }
    out
}

fn mask_secret(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let head: String = chars.iter().take(4).collect();
    let tail: String = chars.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{head}••••{tail}")
}

fn compute_capabilities(signed_in: bool, granted: &[String]) -> GoogleCapabilities {
    if !signed_in {
        return GoogleCapabilities::default();
    }
    let set: HashSet<&str> = granted.iter().map(String::as_str).collect();
    let has_drive = set.contains(SCOPE_DRIVE) || set.contains(SCOPE_DRIVE_FILE);
    let has_calendar = set.contains(SCOPE_CALENDAR);
    let has_slides = set.contains(SCOPE_PRESENTATIONS) && has_drive;
    let has_gemini = set.contains(SCOPE_GENERATIVE_LANGUAGE);
    GoogleCapabilities {
        drive: has_drive,
        calendar: has_calendar,
        slides: has_slides,
        gemini: has_gemini,
    }
}

pub fn build_scope_catalog(requested: &[String], granted: &[String]) -> Vec<GoogleScopeDescriptor> {
    let req_set: HashSet<&str> = requested.iter().map(String::as_str).collect();
    let gr_set: HashSet<&str> = granted.iter().map(String::as_str).collect();
    let entries: &[(&str, &str, &str, &str, bool)] = &[
        (
            SCOPE_OPENID,
            "OpenID 身分驗證",
            "auth",
            "Google 官方 OpenID Connect 基本身分驗證（必選）",
            true,
        ),
        (
            SCOPE_USERINFO_EMAIL,
            "讀取 Google Email",
            "auth",
            "顯示已登入的 Google 帳號 Email 並確認跨裝置同帳號身分（必選）",
            true,
        ),
        (
            SCOPE_USERINFO_PROFILE,
            "讀取姓名與大頭貼",
            "auth",
            "於 nina-sui 頂欄與設定頁顯示您的 Google 個人資料（必選）",
            true,
        ),
        (
            SCOPE_DRIVE,
            "Google Drive 完整讀寫",
            "drive",
            "同步與還原雲端 nina-sui/ 統一資料夾（zdoc + wiki-doc + schema），供跨裝置 Gemini 共享",
            false,
        ),
        (
            SCOPE_DRIVE_FILE,
            "Google Drive 僅限本應用檔案（最小權限）",
            "drive",
            "僅允許讀寫由 nina-sui 自行建立的檔案與資料夾（可替代完整 drive 權限）",
            false,
        ),
        (
            SCOPE_CALENDAR,
            "Google Calendar 行事曆讀寫",
            "calendar",
            "月曆紀錄雙向同步 Google 行事曆事件與工作提醒",
            false,
        ),
        (
            SCOPE_PRESENTATIONS,
            "Google Slides 簡報建立與更新",
            "slides",
            "將月曆區間工作進度報告一鍵輸出至 Google 簡報模板",
            false,
        ),
        (
            SCOPE_GENERATIVE_LANGUAGE,
            "Gemini AI 對話與生成（Google Cloud）",
            "gemini",
            "以您的 Google 帳號原生呼叫 Google Gemini API（用於 Jira 建卡、皮克敏編輯、自訂分頁沙盒與月曆檢視）",
            false,
        ),
    ];

    entries
        .iter()
        .map(|(uri, label, feature, desc, required)| GoogleScopeDescriptor {
            uri: (*uri).to_string(),
            label: (*label).to_string(),
            feature: (*feature).to_string(),
            description: (*desc).to_string(),
            required: *required,
            requested: *required || req_set.contains(*uri),
            granted: gr_set.contains(*uri),
        })
        .collect()
}

pub fn is_store_signed_in(store: &GoogleAuthSecretStore) -> bool {
    let has_token = store
        .access_token
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
        || store
            .refresh_token
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
    has_token
        && store
            .email
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
}

pub fn get_google_auth_status_public(repo_root: &Path) -> GoogleAuthStatusPublic {
    let raw_store = load_raw_secret_store(repo_root);
    let store = load_secret_store(repo_root);
    let configured_by_env =
        raw_store.client_id.trim().is_empty() && !store.client_id.trim().is_empty();
    let signed_in = is_store_signed_in(&store);
    let capabilities = compute_capabilities(signed_in, &store.granted_scopes);
    let scope_catalog = build_scope_catalog(&store.requested_scopes, &store.granted_scopes);
    let masked = store
        .client_secret
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(mask_secret);

    GoogleAuthStatusPublic {
        signed_in,
        configured: !store.client_id.trim().is_empty(),
        configured_by_env,
        client_id: store.client_id,
        has_client_secret: masked.is_some(),
        masked_client_secret: masked,
        project_id: store.project_id,
        redirect_uri: store.redirect_uri,
        email: if signed_in { store.email } else { None },
        name: if signed_in { store.name } else { None },
        picture: if signed_in { store.picture } else { None },
        requested_scopes: store.requested_scopes,
        granted_scopes: if signed_in {
            store.granted_scopes
        } else {
            Vec::new()
        },
        scope_catalog,
        capabilities,
        updated_at: store.updated_at,
    }
}

pub fn update_google_auth_config(
    repo_root: &Path,
    req: UpdateGoogleAuthConfigRequest,
) -> Result<GoogleAuthStatusPublic, String> {
    let mut store = load_secret_store(repo_root);
    store.client_id = req.client_id.trim().to_string();
    if req.clear_client_secret {
        store.client_secret = None;
    } else if let Some(sec) = req.client_secret.as_deref().map(str::trim) {
        if !sec.is_empty() {
            store.client_secret = Some(sec.to_string());
        }
    }
    if req.clear_project_id {
        store.project_id = None;
    } else if let Some(proj) = req.project_id.as_deref().map(str::trim) {
        if proj.is_empty() {
            store.project_id = None;
        } else {
            store.project_id = Some(proj.to_string());
        }
    }
    if let Some(uri) = req.redirect_uri.as_deref().map(str::trim) {
        if !uri.is_empty() {
            store.redirect_uri = uri.to_string();
        }
    }
    if let Some(scopes) = req.requested_scopes {
        store.requested_scopes = normalize_scopes(&scopes);
    }
    store.updated_at = Some(Utc::now().to_rfc3339());
    save_secret_store(repo_root, &store)?;
    Ok(get_google_auth_status_public(repo_root))
}

/* =========================================================
   Zero-Dep RFC 7636 PKCE (SHA-256 + Base64URL + URL Encode)
   ========================================================= */

fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = fs::File::open("/dev/urandom") {
            if f.read_exact(&mut buf).is_ok() {
                return buf;
            }
        }
    }
    // Deterministic fallback only if /dev/urandom unavailable
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    for b in &mut buf {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *b = (seed >> 33) as u8;
    }
    buf
}

fn base64url_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };

        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        }
        if i + 2 < input.len() {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        }
        i += 3;
    }
    out
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (idx, word) in h.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn percent_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn start_google_oauth_flow(
    repo_root: &Path,
    req: StartGoogleOAuthRequest,
) -> Result<StartGoogleOAuthResponse, String> {
    let mut store = load_secret_store(repo_root);
    if store.client_id.trim().is_empty() {
        return Err(
            "請先於 Settings →「Google 帳號與權限」填入您的 Google OAuth Client ID（免費自建，完全獨立於 Antigravity）。"
                .to_string(),
        );
    }
    let scopes = match req.scopes {
        Some(list) if !list.is_empty() => {
            let norm = normalize_scopes(&list);
            store.requested_scopes = norm.clone();
            let _ = save_secret_store(repo_root, &store);
            norm
        }
        _ => normalize_scopes(&store.requested_scopes),
    };
    let redirect_uri = req
        .redirect_uri
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| store.redirect_uri.clone());

    let state = base64url_encode(&random_bytes(24));
    let code_verifier = base64url_encode(&random_bytes(48));
    let code_challenge = base64url_encode(&sha256(code_verifier.as_bytes()));

    {
        let mut map = pending_oauth_map().lock().unwrap();
        let now = Utc::now().timestamp();
        map.retain(|_, s| now - s.created_at_epoch < 900);
        map.insert(
            state.clone(),
            PendingOAuthSession {
                code_verifier,
                redirect_uri: redirect_uri.clone(),
                requested_scopes: scopes.clone(),
                created_at_epoch: now,
            },
        );
    }

    let scope_str = scopes.join(" ");
    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?\
         client_id={}&redirect_uri={}&response_type=code&\
         scope={}&state={}&code_challenge={}&code_challenge_method=S256&\
         access_type=offline&prompt=consent&include_granted_scopes=false",
        percent_encode(&store.client_id),
        percent_encode(&redirect_uri),
        percent_encode(&scope_str),
        percent_encode(&state),
        percent_encode(&code_challenge),
    );

    Ok(StartGoogleOAuthResponse {
        auth_url,
        state,
        scopes,
        redirect_uri,
    })
}

pub async fn complete_google_oauth_callback(
    repo_root: &Path,
    code: &str,
    state: &str,
) -> Result<GoogleAuthStatusPublic, String> {
    let session = {
        let mut map = pending_oauth_map().lock().unwrap();
        map.remove(state)
    }
    .ok_or_else(|| "OAuth state 無效或已逾時（15 分鐘），請重新點擊「登入 Google」".to_string())?;

    let mut store = load_secret_store(repo_root);
    if store.client_id.trim().is_empty() {
        return Err("找不到 Google OAuth Client ID，請重新於設定中填寫".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("建立 HTTP Client 失敗：{e}"))?;

    let mut form: Vec<(&str, String)> = vec![
        ("code", code.to_string()),
        ("client_id", store.client_id.clone()),
        ("code_verifier", session.code_verifier),
        ("redirect_uri", session.redirect_uri.clone()),
        ("grant_type", "authorization_code".to_string()),
    ];
    if let Some(ref secret) = store.client_secret {
        if !secret.trim().is_empty() {
            form.push(("client_secret", secret.clone()));
        }
    }

    let resp = client
        .post("https://oauth2.googleapis.com/token")
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("向 Google 換取 Token 失敗：{e}"))?;

    let status = resp.status();
    let body_txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Google OAuth 換取 Token 遭拒（HTTP {status}）：{body_txt}"));
    }

    let token_json: Value = serde_json::from_str(&body_txt)
        .map_err(|e| format!("解析 Google Token 回應失敗：{e}"))?;

    let access_token = token_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .ok_or_else(|| "Google 回應缺少 access_token".to_string())?;
    let refresh_token = token_json
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let expires_in = token_json
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600);
    let granted_scopes: Vec<String> = token_json
        .get("scope")
        .and_then(|v| v.as_str())
        .map(|s| {
            s.split_whitespace()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| session.requested_scopes.clone());

    // Fetch Google UserInfo profile
    let uinfo_resp = client
        .get("https://www.googleapis.com/oauth2/v3/userinfo")
        .bearer_auth(&access_token)
        .send()
        .await
        .map_err(|e| format!("讀取 Google 帳號資料失敗：{e}"))?;
    let uinfo_val: Value = uinfo_resp.json().await.unwrap_or_else(|_| json!({}));

    let email = uinfo_val
        .get("email")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .or_else(|| store.email.clone())
        .ok_or_else(|| "無法取得 Google 帳號 Email，請確認已授權 userinfo.email".to_string())?;
    let name = uinfo_val
        .get("name")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let picture = uinfo_val
        .get("picture")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    store.access_token = Some(access_token);
    if let Some(rt) = refresh_token {
        store.refresh_token = Some(rt);
    }
    store.expires_at_epoch = Some(Utc::now().timestamp() + expires_in);
    store.granted_scopes = granted_scopes;
    store.requested_scopes = session.requested_scopes;
    store.redirect_uri = session.redirect_uri;
    store.email = Some(email);
    store.name = name;
    store.picture = picture;
    store.updated_at = Some(Utc::now().to_rfc3339());
    save_secret_store(repo_root, &store)?;

    Ok(get_google_auth_status_public(repo_root))
}

pub async fn logout_google_account(repo_root: &Path) -> Result<GoogleAuthStatusPublic, String> {
    let mut store = load_secret_store(repo_root);
    let token_to_revoke = store
        .refresh_token
        .clone()
        .or_else(|| store.access_token.clone());

    if let Some(tok) = token_to_revoke {
        if let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
        {
            let _ = client
                .post("https://oauth2.googleapis.com/revoke")
                .form(&[("token", tok)])
                .send()
                .await;
        }
    }

    store.access_token = None;
    store.refresh_token = None;
    store.expires_at_epoch = None;
    store.granted_scopes.clear();
    store.email = None;
    store.name = None;
    store.picture = None;
    store.updated_at = Some(Utc::now().to_rfc3339());
    save_secret_store(repo_root, &store)?;
    Ok(get_google_auth_status_public(repo_root))
}

/// 全站 Google 服務統一守門檢查（絕不 fallback 至 Antigravity）
pub fn check_google_feature_guard(
    repo_root: &Path,
    feature: &str,
) -> Result<GoogleAuthSecretStore, GoogleAuthError> {
    let store = load_secret_store(repo_root);
    if !is_store_signed_in(&store) {
        return Err(GoogleAuthError::NotSignedIn(
            "此功能需要登入您的 Google 帳號，請前往「設定 → Google 帳號與權限」完成登入。".to_string(),
        ));
    }
    let granted: HashSet<&str> = store.granted_scopes.iter().map(String::as_str).collect();
    let has_drive = granted.contains(SCOPE_DRIVE) || granted.contains(SCOPE_DRIVE_FILE);
    match feature {
        "drive" => {
            if !has_drive {
                return Err(GoogleAuthError::MissingScope {
                    feature: "drive".to_string(),
                    required_scopes: vec![SCOPE_DRIVE.to_string()],
                    message: "您的 Google 帳號尚未授權 Google Drive 權限，請於設定中勾選並更新權限。".to_string(),
                });
            }
        }
        "calendar" => {
            if !granted.contains(SCOPE_CALENDAR) {
                return Err(GoogleAuthError::MissingScope {
                    feature: "calendar".to_string(),
                    required_scopes: vec![SCOPE_CALENDAR.to_string()],
                    message: "您的 Google 帳號尚未授權 Google Calendar 權限，請於設定中勾選並更新權限。".to_string(),
                });
            }
        }
        "slides" => {
            let mut missing = Vec::new();
            if !granted.contains(SCOPE_PRESENTATIONS) {
                missing.push(SCOPE_PRESENTATIONS.to_string());
            }
            if !has_drive {
                missing.push(SCOPE_DRIVE.to_string());
            }
            if !missing.is_empty() {
                return Err(GoogleAuthError::MissingScope {
                    feature: "slides".to_string(),
                    required_scopes: missing,
                    message: "建立 Google Slides 簡報需要 presentations 與 drive 權限，請於設定中勾選並更新權限。".to_string(),
                });
            }
        }
        "gemini" => {
            if !granted.contains(SCOPE_GENERATIVE_LANGUAGE) {
                return Err(GoogleAuthError::MissingScope {
                    feature: "gemini".to_string(),
                    required_scopes: vec![SCOPE_GENERATIVE_LANGUAGE.to_string()],
                    message: "您的 Google 帳號尚未授權 Gemini AI（cloud-platform）權限，請於「設定 → Google 帳號與權限」勾選並更新權限。".to_string(),
                });
            }
        }
        _ => {}
    }
    Ok(store)
}

/// 取得有效 Access Token（過期時自動透過 Refresh Token 換發）
pub async fn require_google_access_token(
    repo_root: &Path,
    feature: &str,
) -> Result<String, GoogleAuthError> {
    let mut store = check_google_feature_guard(repo_root, feature)?;
    let now = Utc::now().timestamp();
    let still_valid = store
        .access_token
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
        && store.expires_at_epoch.map(|exp| exp > now + 120).unwrap_or(false);

    if still_valid {
        return Ok(store.access_token.unwrap());
    }

    let Some(rt) = store.refresh_token.clone().filter(|s| !s.trim().is_empty()) else {
        if let Some(tok) = store.access_token.filter(|s| !s.trim().is_empty()) {
            return Ok(tok);
        }
        return Err(GoogleAuthError::NotSignedIn(
            "Google 登入憑證已過期且缺少 Refresh Token，請重新登入 Google 帳號。".to_string(),
        ));
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 HTTP Client 失敗：{e}")))?;

    let mut form: Vec<(&str, String)> = vec![
        ("client_id", store.client_id.clone()),
        ("refresh_token", rt),
        ("grant_type", "refresh_token".to_string()),
    ];
    if let Some(ref sec) = store.client_secret {
        if !sec.trim().is_empty() {
            form.push(("client_secret", sec.clone()));
        }
    }

    let resp = client
        .post("https://oauth2.googleapis.com/token")
        .form(&form)
        .send()
        .await
        .map_err(|e| GoogleAuthError::ApiError(format!("更新 Google Token 失敗：{e}")))?;

    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(GoogleAuthError::NotSignedIn(format!(
            "Google Token 自動續期失敗（HTTP {status}），請重新登入 Google 帳號：{txt}"
        )));
    }
    let val: Value = serde_json::from_str(&txt)
        .map_err(|e| GoogleAuthError::ApiError(format!("解析續期回應失敗：{e}")))?;
    let new_tok = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .ok_or_else(|| GoogleAuthError::ApiError("Google 續期回應缺少 access_token".to_string()))?;
    let expires_in = val.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);

    store.access_token = Some(new_tok.clone());
    store.expires_at_epoch = Some(now + expires_in);
    store.updated_at = Some(Utc::now().to_rfc3339());
    let _ = save_secret_store(repo_root, &store);
    Ok(new_tok)
}

/* =========================================================
   Native Google Gemini API via User Google OAuth 2.0
   ========================================================= */

/// 直接以使用者登入的 Google OAuth 2.0 Bearer Token 呼叫 Google 官方 Gemini API
/// （完全不依賴 Antigravity / `agy` CLI）。
pub async fn call_gemini_with_google_oauth(
    repo_root: &Path,
    system_prompt: Option<&str>,
    user_prompt: &str,
    enable_google_search: bool,
    timeout_secs: u64,
) -> Result<String, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "gemini").await?;
    let store = load_secret_store(repo_root);
    let model = env_non_empty("NINA_GEMINI_MODEL")
        .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );

    let mut body = json!({
        "contents": [
            {
                "role": "user",
                "parts": [
                    { "text": user_prompt }
                ]
            }
        ]
    });

    if let Some(sys) = system_prompt.map(str::trim).filter(|s| !s.is_empty()) {
        body["systemInstruction"] = json!({
            "parts": [{ "text": sys }]
        });
    }
    if enable_google_search {
        body["tools"] = json!([{ "google_search": {} }]);
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.max(30)))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 Gemini HTTP Client 失敗：{e}")))?;

    let mut req = client.post(&url).bearer_auth(&token).json(&body);
    if let Some(proj) = store
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        req = req.header("x-goog-user-project", proj);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| GoogleAuthError::ApiError(format!("連線 Google Gemini API 失敗：{e}")))?;

    let status = resp.status();
    let raw = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let lower = raw.to_ascii_lowercase();
        if status.as_u16() == 401 {
            return Err(GoogleAuthError::NotSignedIn(
                "Google 登入憑證已失效，請重新點選「登入 Google」完成驗證。".to_string(),
            ));
        }
        if status.as_u16() == 403 {
            if lower.contains("insufficient") || lower.contains("scope") {
                return Err(GoogleAuthError::MissingScope {
                    feature: "gemini".to_string(),
                    required_scopes: vec![SCOPE_GENERATIVE_LANGUAGE.to_string()],
                    message: "您的 Google 帳號尚未授權 Gemini AI（generative-language）權限，請前往設定更新權限。".to_string(),
                });
            }
            if lower.contains("not been used in project") || lower.contains("service_disabled") {
                return Err(GoogleAuthError::ApiError(
                    "Google Cloud 專案尚未啟用「Generative Language API」，請至 Google Cloud Console 啟用該 API 後重試。".to_string(),
                ));
            }
        }
        if status.as_u16() == 429 {
            return Err(GoogleAuthError::ApiError(
                "Google Gemini API 目前達到免費層每分鐘請求配額上限（429），請稍候數十秒後重試。".to_string(),
            ));
        }
        let detail = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|v| {
                v.pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .map(ToString::to_string)
            })
            .unwrap_or_else(|| raw.chars().take(320).collect());
        return Err(GoogleAuthError::ApiError(format!(
            "Google Gemini API 回傳錯誤（HTTP {status}）：{detail}"
        )));
    }

    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|e| GoogleAuthError::ApiError(format!("解析 Gemini API 回應失敗：{e}")))?;

    let mut chunks: Vec<String> = Vec::new();
    if let Some(parts) = parsed
        .pointer("/candidates/0/content/parts")
        .and_then(|v| v.as_array())
    {
        for p in parts {
            if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                if !t.is_empty() {
                    chunks.push(t.to_string());
                }
            }
        }
    }

    let combined = chunks.join("\n").trim().to_string();
    if combined.is_empty() {
        return Err(GoogleAuthError::ApiError(
            "Google Gemini API 未回傳任何文字內容，請稍後再試或簡化提問。".to_string(),
        ));
    }
    Ok(combined)
}

/* =========================================================
   Native Google Drive v3 REST API（統一 nina-sui/{zdoc,wiki-doc,schema}）
   ========================================================= */

fn escape_drive_query(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

async fn drive_find_child(
    client: &reqwest::Client,
    token: &str,
    parent_id: Option<&str>,
    name: &str,
    folder_only: bool,
) -> Result<Option<String>, String> {
    let mut q = format!("name = '{}' and trashed = false", escape_drive_query(name));
    if let Some(pid) = parent_id {
        q.push_str(&format!(" and '{}' in parents", escape_drive_query(pid)));
    } else {
        q.push_str(" and 'root' in parents");
    }
    if folder_only {
        q.push_str(" and mimeType = 'application/vnd.google-apps.folder'");
    }
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name,mimeType)&pageSize=5",
        percent_encode(&q)
    );
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("查詢 Google Drive 失敗：{e}"))?;
    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Google Drive 查詢失敗（HTTP {status}）：{txt}"));
    }
    let val: Value = serde_json::from_str(&txt).map_err(|e| format!("解析 Drive JSON 失敗：{e}"))?;
    Ok(val
        .get("files")
        .and_then(|f| f.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("id"))
        .and_then(|id| id.as_str())
        .map(ToString::to_string))
}

async fn drive_ensure_folder(
    client: &reqwest::Client,
    token: &str,
    parent_id: Option<&str>,
    name: &str,
    cache: &mut HashMap<String, String>,
    cache_key: &str,
) -> Result<String, String> {
    if let Some(id) = cache.get(cache_key) {
        return Ok(id.clone());
    }
    if let Some(found) = drive_find_child(client, token, parent_id, name, true).await? {
        cache.insert(cache_key.to_string(), found.clone());
        return Ok(found);
    }
    let mut body = json!({
        "name": name,
        "mimeType": "application/vnd.google-apps.folder"
    });
    if let Some(pid) = parent_id {
        body["parents"] = json!([pid]);
    }
    let resp = client
        .post("https://www.googleapis.com/drive/v3/files?fields=id")
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("建立 Drive 資料夾 {name} 失敗：{e}"))?;
    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("建立 Drive 資料夾失敗（HTTP {status}）：{txt}"));
    }
    let val: Value = serde_json::from_str(&txt).map_err(|e| format!("解析建立資料夾回應失敗：{e}"))?;
    let id = val
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("建立 Drive 資料夾 {name} 未回傳 ID"))?
        .to_string();
    cache.insert(cache_key.to_string(), id.clone());
    Ok(id)
}

async fn drive_ensure_nested_folder(
    client: &reqwest::Client,
    token: &str,
    base_id: &str,
    base_key: &str,
    rel_dir: &str,
    cache: &mut HashMap<String, String>,
) -> Result<String, String> {
    let mut current_id = base_id.to_string();
    let mut current_key = base_key.to_string();
    for seg in rel_dir.split('/').filter(|s| !s.trim().is_empty()) {
        current_key = format!("{current_key}/{seg}");
        current_id =
            drive_ensure_folder(client, token, Some(&current_id), seg, cache, &current_key).await?;
    }
    Ok(current_id)
}

fn guess_mime_type(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.ends_with(".md") {
        "text/markdown"
    } else if lower.ends_with(".json") {
        "application/json"
    } else if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html"
    } else if lower.ends_with(".txt") {
        "text/plain"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else {
        "application/octet-stream"
    }
}

async fn drive_upsert_bytes(
    client: &reqwest::Client,
    token: &str,
    parent_id: &str,
    filename: &str,
    existing_file_id: Option<&str>,
    bytes: &[u8],
) -> Result<String, String> {
    let resolved_id = match existing_file_id {
        Some(id) if !id.trim().is_empty() => Some(id.to_string()),
        _ => drive_find_child(client, token, Some(parent_id), filename, false).await?,
    };

    let mime = guess_mime_type(filename);
    let boundary = "nina_sui_drive_boundary_7f3a";

    let (method_is_patch, url, metadata) = if let Some(fid) = resolved_id {
        (
            true,
            format!(
                "https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=multipart&fields=id",
                percent_encode(&fid)
            ),
            json!({ "name": filename }),
        )
    } else {
        (
            false,
            "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id"
                .to_string(),
            json!({ "name": filename, "parents": [parent_id] }),
        )
    };

    let mut body = Vec::with_capacity(bytes.len() + 512);
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Type: application/json; charset=UTF-8\r\n\r\n");
    body.extend_from_slice(metadata.to_string().as_bytes());
    body.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
    body.extend_from_slice(format!("Content-Type: {mime}\r\n\r\n").as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let req = if method_is_patch {
        client.patch(&url)
    } else {
        client.post(&url)
    };
    let resp = req
        .bearer_auth(token)
        .header(
            "Content-Type",
            format!("multipart/related; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("上傳檔案 {filename} 至 Google Drive 失敗：{e}"))?;

    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("上傳 {filename} 遭拒（HTTP {status}）：{txt}"));
    }
    let val: Value = serde_json::from_str(&txt).map_err(|e| format!("解析上傳回應失敗：{e}"))?;
    val.get("id")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .ok_or_else(|| format!("上傳 {filename} 未取得檔案 ID"))
}

async fn drive_list_children(
    client: &reqwest::Client,
    token: &str,
    folder_id: &str,
) -> Result<Vec<(String, String, String)>, String> {
    let q = format!("'{}' in parents and trashed = false", escape_drive_query(folder_id));
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name,mimeType)&pageSize=200",
        percent_encode(&q)
    );
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("列出 Drive 目錄失敗：{e}"))?;
    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("列出 Drive 目錄失敗（HTTP {status}）：{txt}"));
    }
    let val: Value = serde_json::from_str(&txt).map_err(|e| format!("解析 Drive 目錄失敗：{e}"))?;
    let mut out = Vec::new();
    if let Some(arr) = val.get("files").and_then(|v| v.as_array()) {
        for item in arr {
            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mime = item.get("mimeType").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !id.is_empty() && !name.is_empty() {
                out.push((id, name, mime));
            }
        }
    }
    Ok(out)
}

async fn drive_download_bytes(
    client: &reqwest::Client,
    token: &str,
    file_id: &str,
) -> Result<Vec<u8>, String> {
    let url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?alt=media",
        percent_encode(file_id)
    );
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("下載 Drive 檔案失敗：{e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("下載 Drive 檔案失敗（HTTP {status}）：{txt}"));
    }
    resp.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| format!("讀取下載內容失敗：{e}"))
}

/// 統一同步 `nina-sui/{zdoc, wiki-doc, schema}` 至 Google Drive（附真實即時進度條）
pub async fn run_unified_google_drive_sync(
    repo_root: &Path,
    zdoc_root: &Path,
    selected_groups: Option<&[String]>,
) -> Result<crate::mcp::McpSyncRunResult, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "drive").await?;
    set_drive_sync_progress(
        true,
        "sync",
        5,
        "1/4 準備本地 zdoc、wiki-doc 與 schema 清單…",
        "",
        0,
        1,
        None,
        None,
    );

    let result: Result<String, String> = async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| format!("建立 HTTP Client 失敗：{e}"))?;

        let mut state = crate::gdrive_sync::load_sync_state(repo_root);
        let root_name = {
            let trimmed = state.remote_folder_name.trim();
            if trimmed.is_empty() || trimmed == "zdoc" {
                UNIFIED_DRIVE_ROOT_FOLDER.to_string()
            } else {
                trimmed.to_string()
            }
        };

        let mut folder_cache = state.remote_folder_id_cache.clone();
        let root_id = match state.remote_folder_id.clone().filter(|s| !s.trim().is_empty()) {
            Some(id) => id,
            None => {
                let id = drive_ensure_folder(
                    &client,
                    &token,
                    None,
                    &root_name,
                    &mut folder_cache,
                    &root_name,
                )
                .await?;
                state.remote_folder_id = Some(id.clone());
                id
            }
        };

        let zdoc_folder_id = drive_ensure_folder(
            &client,
            &token,
            Some(&root_id),
            "zdoc",
            &mut folder_cache,
            &format!("{root_name}/zdoc"),
        )
        .await?;
        let wiki_folder_id = drive_ensure_folder(
            &client,
            &token,
            Some(&root_id),
            "wiki-doc",
            &mut folder_cache,
            &format!("{root_name}/wiki-doc"),
        )
        .await?;
        let schema_folder_id = drive_ensure_folder(
            &client,
            &token,
            Some(&root_id),
            "schema",
            &mut folder_cache,
            &format!("{root_name}/schema"),
        )
        .await?;
        let vault_folder_id = drive_ensure_folder(
            &client,
            &token,
            Some(&root_id),
            "vault",
            &mut folder_cache,
            &format!("{root_name}/vault"),
        )
        .await?;
        let _inbox_folder_id = drive_ensure_folder(
            &client,
            &token,
            Some(&wiki_folder_id),
            "inbox-updates",
            &mut folder_cache,
            &format!("{root_name}/wiki-doc/inbox-updates"),
        )
        .await?;

        // 1. Collect pending zdoc files
        let plan = crate::gdrive_sync::build_sync_plan(repo_root, zdoc_root, selected_groups);
        let selected_set: Option<HashSet<&str>> = selected_groups
            .filter(|g| !g.is_empty())
            .map(|g| g.iter().map(String::as_str).collect());
        let mut zdoc_pending: Vec<(String, PathBuf)> = Vec::new();
        for grp in &plan.groups {
            if let Some(ref set) = selected_set {
                if !set.contains(grp.group_id.as_str()) && !set.contains(grp.name.as_str()) {
                    continue;
                }
            }
            for f in &grp.files {
                if f.status != "synced" {
                    zdoc_pending.push((f.relative_path.clone(), PathBuf::from(&f.physical_path)));
                }
            }
        }

        // 2. Build unified wiki-doc export (includes GitLab Wiki-Doc + Master Wiki!)
        let wiki_tmp = repo_root.join(".nina-sui/wiki_export_stage");
        let wiki_files =
            crate::gdrive_sync::build_nina_wiki_export(repo_root, zdoc_root, &wiki_tmp)?;

        // 3. Build schema bundle (strictly filters custom_tabs by backup_to_gdrive == true!)
        let (schema_json, schema_hash, schema_items) =
            crate::gdrive_sync::export_portable_workspace_bundle(repo_root)?;

        let total_steps = (zdoc_pending.len() + wiki_files.len() + 1).max(1);
        let mut done_steps = 0usize;
        let mut uploaded_zdoc = 0usize;
        let mut uploaded_wiki = 0usize;
        let mut uploaded_schema = false;

        // Upload zdoc files
        let mut synced_zdoc_paths = Vec::new();
        for (rel_path, phys_path) in &zdoc_pending {
            let pct = (10 + (done_steps * 80) / total_steps) as u8;
            set_drive_sync_progress(
                true,
                "sync",
                pct,
                "2/4 同步 zdoc 人類學習資料…",
                format!("zdoc/{rel_path}"),
                done_steps,
                total_steps,
                None,
                None,
            );
            let bytes = fs::read(phys_path)
                .map_err(|e| format!("讀取 zdoc/{rel_path} 失敗：{e}"))?;
            let (dir_part, file_name) = match rel_path.rsplit_once('/') {
                Some((d, f)) => (d, f),
                None => ("", rel_path.as_str()),
            };
            let target_parent = if dir_part.is_empty() {
                zdoc_folder_id.clone()
            } else {
                drive_ensure_nested_folder(
                    &client,
                    &token,
                    &zdoc_folder_id,
                    &format!("{root_name}/zdoc"),
                    dir_part,
                    &mut folder_cache,
                )
                .await?
            };
            let _ = drive_upsert_bytes(&client, &token, &target_parent, file_name, None, &bytes)
                .await?;
            synced_zdoc_paths.push(rel_path.clone());
            uploaded_zdoc += 1;
            done_steps += 1;
        }

        // Upload wiki-doc files (hash-deduplicated!)
        for (rel_wiki, phys_wiki, hash) in &wiki_files {
            let pct = (10 + (done_steps * 80) / total_steps) as u8;
            set_drive_sync_progress(
                true,
                "sync",
                pct,
                "3/4 同步跨裝置共享 wiki-doc（含 GitLab 知識庫）…",
                format!("wiki-doc/{rel_wiki}"),
                done_steps,
                total_steps,
                None,
                None,
            );
            let unchanged = state
                .wiki_file_hashes
                .get(rel_wiki)
                .map(|prev| prev == hash)
                .unwrap_or(false);
            if !unchanged {
                let bytes = fs::read(phys_wiki)
                    .map_err(|e| format!("讀取 wiki-doc/{rel_wiki} 失敗：{e}"))?;
                let (dir_part, file_name) = match rel_wiki.rsplit_once('/') {
                    Some((d, f)) => (d, f),
                    None => ("", rel_wiki.as_str()),
                };
                let target_parent = if dir_part.is_empty() {
                    wiki_folder_id.clone()
                } else {
                    drive_ensure_nested_folder(
                        &client,
                        &token,
                        &wiki_folder_id,
                        &format!("{root_name}/wiki-doc"),
                        dir_part,
                        &mut folder_cache,
                    )
                    .await?
                };
                let existing_id = state.wiki_file_ids.get(rel_wiki).map(String::as_str);
                let fid = drive_upsert_bytes(
                    &client,
                    &token,
                    &target_parent,
                    file_name,
                    existing_id,
                    &bytes,
                )
                .await?;
                state.wiki_file_ids.insert(rel_wiki.clone(), fid);
                state.wiki_file_hashes.insert(rel_wiki.clone(), hash.clone());
                uploaded_wiki += 1;
            }
            done_steps += 1;
        }

        // Upload unified schema bundle (hash-deduplicated!)
        set_drive_sync_progress(
            true,
            "sync",
            88,
            "4/5 同步 nina-sui 骨幹 schema 與勾選備份之自訂分頁…",
            "schema/workspace-schema.json",
            done_steps,
            total_steps,
            None,
            None,
        );
        let schema_unchanged = state
            .workspace_bundle_hash
            .as_deref()
            .map(|h| h == schema_hash)
            .unwrap_or(false);
        if !schema_unchanged {
            let fid = drive_upsert_bytes(
                &client,
                &token,
                &schema_folder_id,
                "workspace-schema.json",
                state.workspace_bundle_file_id.as_deref(),
                schema_json.as_bytes(),
            )
            .await?;
            state.workspace_folder_id = Some(schema_folder_id.clone());
            state.workspace_bundle_file_id = Some(fid);
            state.workspace_bundle_hash = Some(schema_hash);
            uploaded_schema = true;
        }

        // Upload encrypted privacy vault `vault/secrets.vault.enc` (AES-256-GCM ciphertext only, hash-deduplicated!)
        let mut uploaded_vault = false;
        let vault_path = crate::vault::vault_file_path(repo_root);
        if vault_path.is_file() {
            set_drive_sync_progress(
                true,
                "sync",
                95,
                "5/5 同步端到端加密隱私保險箱（vault/secrets.vault.enc）…",
                "vault/secrets.vault.enc",
                done_steps,
                total_steps,
                None,
                None,
            );
            let vault_bytes = fs::read(&vault_path)
                .map_err(|e| format!("讀取加密保險箱失敗：{e}"))?;
            let vault_hash = crate::gdrive_sync::content_fingerprint(&vault_bytes);
            let vault_unchanged = state
                .vault_file_hash
                .as_deref()
                .map(|h| h == vault_hash)
                .unwrap_or(false);
            if !vault_unchanged {
                let vfid = drive_upsert_bytes(
                    &client,
                    &token,
                    &vault_folder_id,
                    crate::vault::VAULT_FILE_NAME,
                    state.vault_file_id.as_deref(),
                    &vault_bytes,
                )
                .await?;
                state.vault_folder_id = Some(vault_folder_id.clone());
                state.vault_file_id = Some(vfid);
                state.vault_file_hash = Some(vault_hash);
                uploaded_vault = true;
            }
        }

        state.remote_folder_name = root_name.clone();
        state.remote_folder_id_cache = folder_cache;
        state.wiki_folder_id = Some(wiki_folder_id);
        state.last_synced_at = Some(Utc::now().to_rfc3339());
        state.last_wiki_synced_at = Some(Utc::now().to_rfc3339());
        crate::gdrive_sync::save_sync_state(repo_root, &state)
            .map_err(|e| format!("寫入同步狀態失敗：{e}"))?;

        if !synced_zdoc_paths.is_empty() {
            let _ = crate::gdrive_sync::mark_synced(
                repo_root,
                zdoc_root,
                None,
                Some(&synced_zdoc_paths),
            );
        }

        let summary = format!(
            "已完成統一同步至 Google Drive「{root_name}/」：zdoc 上傳 {uploaded_zdoc} 檔、wiki-doc 更新 {uploaded_wiki} 檔、schema（含 {schema_items} 項）{}、加密保險箱{}。",
            if uploaded_schema {
                "已更新"
            } else {
                "無變動已略過"
            },
            if !vault_path.is_file() {
                "尚未建立"
            } else if uploaded_vault {
                "已加密更新"
            } else {
                "無變動已略過"
            }
        );
        Ok(summary)
    }
    .await;

    match result {
        Ok(msg) => {
            set_drive_sync_progress(
                false,
                "sync",
                100,
                "統一同步完成",
                "",
                1,
                1,
                Some(msg.clone()),
                None,
            );
            Ok(crate::mcp::McpSyncRunResult {
                ok: true,
                target: "gdrive-unified".to_string(),
                driver: "google_oauth_v3".to_string(),
                message: msg,
                output_preview: None,
                conversation_id: None,
                synced_at: Utc::now().to_rfc3339(),
            })
        }
        Err(err) => {
            set_drive_sync_progress(
                false,
                "sync",
                0,
                "同步失敗",
                "",
                0,
                1,
                None,
                Some(err.clone()),
            );
            Err(GoogleAuthError::ApiError(err))
        }
    }
}

/// 從 Google Drive `nina-sui/{zdoc, schema}` 一鍵還原至本機（附進度條）
pub async fn run_unified_google_drive_restore(
    repo_root: &Path,
    zdoc_root: &Path,
) -> Result<crate::mcp::McpSyncRunResult, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "drive").await?;
    set_drive_sync_progress(
        true,
        "restore",
        10,
        "1/3 定位 Google Drive 雲端 nina-sui/ 目錄…",
        "",
        0,
        3,
        None,
        None,
    );

    let result: Result<String, String> = async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| format!("建立 HTTP Client 失敗：{e}"))?;

        let state = crate::gdrive_sync::load_sync_state(repo_root);
        let root_name = {
            let t = state.remote_folder_name.trim();
            if t.is_empty() || t == "zdoc" {
                UNIFIED_DRIVE_ROOT_FOLDER.to_string()
            } else {
                t.to_string()
            }
        };

        let root_id = match state.remote_folder_id.clone().filter(|s| !s.trim().is_empty()) {
            Some(id) => id,
            None => drive_find_child(&client, &token, None, &root_name, true)
                .await?
                .ok_or_else(|| format!("Google Drive 找不到根資料夾「{root_name}」，請先執行一次同步"))?,
        };

        // Restore schema bundle
        set_drive_sync_progress(
            true,
            "restore",
            45,
            "2/3 下載並還原 nina-sui 骨幹 schema 與客製化自訂分頁…",
            "schema/workspace-schema.json",
            1,
            3,
            None,
            None,
        );
        let mut restored_schema_count = 0usize;
        if let Some(schema_fid) = drive_find_child(&client, &token, Some(&root_id), "schema", true).await? {
            if let Some(bundle_id) =
                drive_find_child(&client, &token, Some(&schema_fid), "workspace-schema.json", false)
                    .await?
            {
                let bytes = drive_download_bytes(&client, &token, &bundle_id).await?;
                let raw = String::from_utf8(bytes)
                    .map_err(|e| format!("解析 workspace-schema.json 編碼失敗：{e}"))?;
                restored_schema_count =
                    crate::gdrive_sync::import_portable_workspace_bundle(repo_root, &raw)?;
            }
        }

        // Restore zdoc files recursively
        set_drive_sync_progress(
            true,
            "restore",
            60,
            "3/4 下載並還原 zdoc 人類學習筆記…",
            "zdoc/",
            2,
            4,
            None,
            None,
        );
        let mut restored_zdoc_count = 0usize;
        if let Some(zdoc_fid) = drive_find_child(&client, &token, Some(&root_id), "zdoc", true).await? {
            let mut stack: Vec<(String, PathBuf)> = vec![(zdoc_fid, zdoc_root.to_path_buf())];
            while let Some((dir_id, local_dir)) = stack.pop() {
                fs::create_dir_all(&local_dir).map_err(|e| format!("建立目錄失敗：{e}"))?;
                let children = drive_list_children(&client, &token, &dir_id).await?;
                for (cid, cname, cmime) in children {
                    if cmime == "application/vnd.google-apps.folder" {
                        stack.push((cid, local_dir.join(&cname)));
                    } else if !cmime.starts_with("application/vnd.google-apps.") {
                        let data = drive_download_bytes(&client, &token, &cid).await?;
                        fs::write(local_dir.join(&cname), data)
                            .map_err(|e| format!("寫入 zdoc/{cname} 失敗：{e}"))?;
                        restored_zdoc_count += 1;
                    }
                }
            }
        }

        // Restore wiki-doc files recursively into unified `<repo_root>/nina-sui-data/wiki-doc/`
        set_drive_sync_progress(
            true,
            "restore",
            78,
            "4/5 下載並還原 wiki-doc 共享知識庫…",
            "wiki-doc/",
            3,
            5,
            None,
            None,
        );
        let mut restored_wiki_count = 0usize;
        let local_wiki_root = crate::settings::unified_wiki_dir(repo_root);
        if let Some(wiki_fid) =
            drive_find_child(&client, &token, Some(&root_id), "wiki-doc", true).await?
        {
            let mut stack: Vec<(String, PathBuf)> = vec![(wiki_fid, local_wiki_root)];
            while let Some((dir_id, local_dir)) = stack.pop() {
                fs::create_dir_all(&local_dir).map_err(|e| format!("建立 wiki 目錄失敗：{e}"))?;
                let children = drive_list_children(&client, &token, &dir_id).await?;
                for (cid, cname, cmime) in children {
                    if cmime == "application/vnd.google-apps.folder" {
                        stack.push((cid, local_dir.join(&cname)));
                    } else if !cmime.starts_with("application/vnd.google-apps.") {
                        let data = drive_download_bytes(&client, &token, &cid).await?;
                        fs::write(local_dir.join(&cname), data)
                            .map_err(|e| format!("寫入 wiki-doc/{cname} 失敗：{e}"))?;
                        restored_wiki_count += 1;
                    }
                }
            }
        }

        // Restore encrypted privacy vault `vault/secrets.vault.enc` into `<repo_root>/nina-sui-data/vault/`
        set_drive_sync_progress(
            true,
            "restore",
            92,
            "5/5 下載並還原加密隱私保險箱（vault/secrets.vault.enc）…",
            "vault/secrets.vault.enc",
            4,
            5,
            None,
            None,
        );
        let mut restored_vault = false;
        if let Some(vault_fid) =
            drive_find_child(&client, &token, Some(&root_id), "vault", true).await?
        {
            if let Some(vfid) = drive_find_child(
                &client,
                &token,
                Some(&vault_fid),
                crate::vault::VAULT_FILE_NAME,
                false,
            )
            .await?
            {
                let bytes = drive_download_bytes(&client, &token, &vfid).await?;
                let dst = crate::vault::vault_file_path(repo_root);
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("建立 vault 目錄失敗：{e}"))?;
                }
                fs::write(&dst, bytes).map_err(|e| format!("寫入加密保險箱失敗：{e}"))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o600));
                }
                restored_vault = true;
            }
        }

        Ok(format!(
            "已從 Google Drive「{root_name}/」完成還原：schema {restored_schema_count} 項、zdoc {restored_zdoc_count} 檔、wiki-doc {restored_wiki_count} 檔{}。",
            if restored_vault {
                "、加密保險箱已還原（請至設定輸入主密碼解鎖）"
            } else {
                ""
            }
        ))
    }
    .await;

    match result {
        Ok(msg) => {
            set_drive_sync_progress(
                false,
                "restore",
                100,
                "還原完成",
                "",
                3,
                3,
                Some(msg.clone()),
                None,
            );
            Ok(crate::mcp::McpSyncRunResult {
                ok: true,
                target: "gdrive-restore".to_string(),
                driver: "google_oauth_v3".to_string(),
                message: msg,
                output_preview: None,
                conversation_id: None,
                synced_at: Utc::now().to_rfc3339(),
            })
        }
        Err(err) => {
            set_drive_sync_progress(
                false,
                "restore",
                0,
                "還原失敗",
                "",
                0,
                3,
                None,
                Some(err.clone()),
            );
            Err(GoogleAuthError::ApiError(err))
        }
    }
}

/// 拉取其他裝置 Gemini 寫入 `nina-sui/wiki-doc/inbox-updates/` 的補充檔案至本地 `zdoc/wiki-inbox/`
pub async fn run_pull_wiki_inbox_native(
    repo_root: &Path,
    zdoc_root: &Path,
) -> Result<crate::mcp::McpSyncRunResult, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "drive").await?;
    set_drive_sync_progress(
        true,
        "pull_inbox",
        25,
        "連線 Google Drive 檢查 wiki-doc/inbox-updates/…",
        "",
        0,
        1,
        None,
        None,
    );

    let result: Result<String, String> = async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("建立 HTTP Client 失敗：{e}"))?;
        let state = crate::gdrive_sync::load_sync_state(repo_root);
        let root_name = {
            let t = state.remote_folder_name.trim();
            if t.is_empty() || t == "zdoc" {
                UNIFIED_DRIVE_ROOT_FOLDER.to_string()
            } else {
                t.to_string()
            }
        };
        let Some(root_id) = drive_find_child(&client, &token, None, &root_name, true).await? else {
            return Ok("雲端尚無 nina-sui/ 資料夾，目前沒有遠端補充檔。".to_string());
        };
        let Some(wiki_id) = drive_find_child(&client, &token, Some(&root_id), "wiki-doc", true).await?
        else {
            return Ok("雲端尚無 wiki-doc/ 資料夾。".to_string());
        };
        let Some(inbox_id) =
            drive_find_child(&client, &token, Some(&wiki_id), "inbox-updates", true).await?
        else {
            return Ok("目前沒有遠端補充檔案。".to_string());
        };

        let out_dir = zdoc_root.join("wiki-inbox");
        fs::create_dir_all(&out_dir).map_err(|e| format!("建立 wiki-inbox 目錄失敗：{e}"))?;
        let files = drive_list_children(&client, &token, &inbox_id).await?;
        let mut count = 0usize;
        for (fid, fname, fmime) in files {
            if fmime == "application/vnd.google-apps.folder" {
                continue;
            }
            let bytes = drive_download_bytes(&client, &token, &fid).await?;
            fs::write(out_dir.join(&fname), bytes)
                .map_err(|e| format!("寫入 wiki-inbox/{fname} 失敗：{e}"))?;
            count += 1;
        }
        Ok(format!("已匯入 {count} 份遠端 Gemini 補充筆記至 zdoc/wiki-inbox/"))
    }
    .await;

    match result {
        Ok(msg) => {
            set_drive_sync_progress(
                false,
                "pull_inbox",
                100,
                "匯入完成",
                "",
                1,
                1,
                Some(msg.clone()),
                None,
            );
            Ok(crate::mcp::McpSyncRunResult {
                ok: true,
                target: "wiki-pull".to_string(),
                driver: "google_oauth_v3".to_string(),
                message: msg,
                output_preview: None,
                conversation_id: None,
                synced_at: Utc::now().to_rfc3339(),
            })
        }
        Err(err) => {
            set_drive_sync_progress(
                false,
                "pull_inbox",
                0,
                "匯入失敗",
                "",
                0,
                1,
                None,
                Some(err.clone()),
            );
            Err(GoogleAuthError::ApiError(err))
        }
    }
}

/* =========================================================
   Native Google Calendar v3 REST API Sync（不綁定 Antigravity）
   ========================================================= */

pub async fn run_native_google_calendar_sync(
    repo_root: &Path,
    month: Option<&str>,
) -> Result<crate::mcp::McpSyncRunResult, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "calendar").await?;
    let store = load_secret_store(repo_root);
    let month_str = month
        .map(str::trim)
        .filter(|s| s.len() >= 7)
        .map(|s| s[..7].to_string())
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m").to_string());

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 HTTP Client 失敗：{e}")))?;

    // 1. Push pending local events to primary calendar
    let pending = crate::gcal::build_pending_calendar_sync(repo_root, Some(&month_str));
    let mut pushed_count = 0usize;
    let mut synced_dates: Vec<String> = Vec::new();
    for ev in &pending.pending_custom_events {
        let body = if ev.all_day {
            json!({
                "summary": ev.summary,
                "location": ev.location,
                "description": ev.description,
                "start": { "date": ev.date },
                "end": { "date": ev.end_date.as_deref().unwrap_or(&ev.date) }
            })
        } else {
            let st = ev.start_time.as_deref().unwrap_or("09:00");
            let et = ev.end_time.as_deref().unwrap_or("10:00");
            json!({
                "summary": ev.summary,
                "location": ev.location,
                "description": ev.description,
                "start": { "dateTime": format!("{}T{}:00+08:00", ev.date, st) },
                "end": { "dateTime": format!("{}T{}:00+08:00", ev.end_date.as_deref().unwrap_or(&ev.date), et) }
            })
        };
        let url = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
        if let Ok(resp) = client.post(url).bearer_auth(&token).json(&body).send().await {
            if resp.status().is_success() {
                pushed_count += 1;
            }
        }
    }
    for day_ev in &pending.pending_daily_events {
        let body = json!({
            "summary": day_ev.summary,
            "description": day_ev.description,
            "start": { "date": day_ev.date },
            "end": { "date": day_ev.date }
        });
        let url = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
        if let Ok(resp) = client.post(url).bearer_auth(&token).json(&body).send().await {
            if resp.status().is_success() {
                pushed_count += 1;
                if !synced_dates.contains(&day_ev.date) {
                    synced_dates.push(day_ev.date.clone());
                }
            }
        }
    }

    // 2. Pull events from primary calendar for the target month
    let time_min = format!("{month_str}-01T00:00:00Z");
    let parts: Vec<i32> = month_str
        .split('-')
        .filter_map(|p| p.parse::<i32>().ok())
        .collect();
    let (ny, nm) = if parts.len() == 2 {
        if parts[1] >= 12 {
            (parts[0] + 1, 1)
        } else {
            (parts[0], parts[1] + 1)
        }
    } else {
        (2027, 1)
    };
    let time_max = format!("{ny:04}-{nm:02}-01T00:00:00Z");

    let list_url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/primary/events?singleEvents=true&orderBy=startTime&timeMin={}&timeMax={}&maxResults=150",
        percent_encode(&time_min),
        percent_encode(&time_max)
    );
    let resp = client
        .get(&list_url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| GoogleAuthError::ApiError(format!("拉取 Google 行事曆事件失敗：{e}")))?;
    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(GoogleAuthError::ApiError(format!(
            "Google Calendar API 錯誤（HTTP {status}）：{txt}"
        )));
    }
    let val: Value = serde_json::from_str(&txt)
        .map_err(|e| GoogleAuthError::ApiError(format!("解析 Calendar 回應失敗：{e}")))?;

    let mut remote_events: Vec<crate::gcal::GCalEvent> = Vec::new();
    if let Some(items) = val.get("items").and_then(|v| v.as_array()) {
        for it in items {
            let rid = it.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let summary = it
                .get("summary")
                .and_then(|v| v.as_str())
                .unwrap_or("(無標題事件)")
                .to_string();
            let start = it.get("start");
            let end = it.get("end");
            let (date, start_time, all_day) = if let Some(d) =
                start.and_then(|s| s.get("date")).and_then(|v| v.as_str())
            {
                (d.to_string(), None, true)
            } else if let Some(dt) =
                start.and_then(|s| s.get("dateTime")).and_then(|v| v.as_str())
            {
                let d = dt.chars().take(10).collect::<String>();
                let t = dt.get(11..16).map(ToString::to_string);
                (d, t, false)
            } else {
                continue;
            };
            let end_time = end
                .and_then(|s| s.get("dateTime"))
                .and_then(|v| v.as_str())
                .and_then(|dt| dt.get(11..16))
                .map(ToString::to_string);
            let end_date = end
                .and_then(|s| s.get("date"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            remote_events.push(crate::gcal::GCalEvent {
                id: format!("gcal-{}", rid),
                calendar_id: "primary".to_string(),
                summary,
                date,
                end_date,
                start_time,
                end_time,
                all_day,
                location: it.get("location").and_then(|v| v.as_str()).map(ToString::to_string),
                description: it
                    .get("description")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                source: "gcal_plugin".to_string(),
                html_link: it.get("htmlLink").and_then(|v| v.as_str()).map(ToString::to_string),
                remote_event_id: Some(rid),
                synced: true,
            });
        }
    }

    let pulled_count = remote_events.len();
    crate::gcal::apply_remote_calendar_sync(
        repo_root,
        crate::gcal::ApplyRemoteGCalSyncRequest {
            month: Some(month_str.clone()),
            synced_account: store.email.clone(),
            categories: vec![crate::gcal::GCalCategory {
                id: "primary".to_string(),
                summary: store.email.unwrap_or_else(|| "主要日曆".to_string()),
                color: "#1a73e8".to_string(),
                primary: true,
                visible: true,
                ics_url: None,
                remote_calendar_id: Some("primary".to_string()),
                role: "general".to_string(),
            }],
            events: remote_events,
            synced_dates,
            replace_remote_events_for_month: true,
        },
    )
    .map_err(GoogleAuthError::ApiError)?;

    Ok(crate::mcp::McpSyncRunResult {
        ok: true,
        target: "gcal".to_string(),
        driver: "google_oauth_v3".to_string(),
        message: format!(
            "已透過您的 Google 帳號完成 {month_str} 行事曆同步（拉取 {pulled_count} 筆、上傳 {pushed_count} 筆）。"
        ),
        output_preview: None,
        conversation_id: None,
        synced_at: Utc::now().to_rfc3339(),
    })
}

/* =========================================================
   Native Google Slides v1 + Drive Copy REST API
   ========================================================= */

pub async fn run_native_google_slides_report(
    repo_root: &Path,
    req: &crate::mcp::GoogleSlidesReportRequest,
) -> Result<crate::mcp::GoogleSlidesReportResult, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "slides").await?;
    let report = crate::calendar::build_calendar_interval_report(
        repo_root,
        &req.start_date,
        &req.end_date,
    )
    .map_err(GoogleAuthError::ApiError)?;
    let cfg = crate::calendar::load_slides_report_config(repo_root);

    let title = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("工作進度報告 {} ~ {}", report.start_date, report.end_date));

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 HTTP Client 失敗：{e}")))?;

    let is_update = req.mode.trim().eq_ignore_ascii_case("update_existing");
    let presentation_id = if is_update {
        req.target_slides_url
            .as_deref()
            .and_then(crate::calendar::extract_google_slides_id)
            .ok_or_else(|| {
                GoogleAuthError::ApiError("更新模式必須提供有效的 Google Slides 網址或 ID".to_string())
            })?
    } else if let Some(tpl_id) = cfg.template_id.as_deref().filter(|s| !s.trim().is_empty()) {
        // Copy user template via Drive v3
        let copy_url = format!(
            "https://www.googleapis.com/drive/v3/files/{}/copy?fields=id",
            percent_encode(tpl_id)
        );
        let resp = client
            .post(&copy_url)
            .bearer_auth(&token)
            .json(&json!({ "name": title }))
            .send()
            .await
            .map_err(|e| GoogleAuthError::ApiError(format!("複製簡報模板失敗：{e}")))?;
        let st = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        if !st.is_success() {
            return Err(GoogleAuthError::ApiError(format!(
                "複製簡報模板失敗（HTTP {st}）：{txt}"
            )));
        }
        serde_json::from_str::<Value>(&txt)
            .ok()
            .and_then(|v| v.get("id").and_then(|x| x.as_str()).map(ToString::to_string))
            .ok_or_else(|| GoogleAuthError::ApiError("複製模板未取得簡報 ID".to_string()))?
    } else {
        // Create blank presentation via Slides v1
        let resp = client
            .post("https://slides.googleapis.com/v1/presentations")
            .bearer_auth(&token)
            .json(&json!({ "title": title }))
            .send()
            .await
            .map_err(|e| GoogleAuthError::ApiError(format!("建立 Google 簡報失敗：{e}")))?;
        let st = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        if !st.is_success() {
            return Err(GoogleAuthError::ApiError(format!(
                "建立 Google 簡報失敗（HTTP {st}）：{txt}"
            )));
        }
        serde_json::from_str::<Value>(&txt)
            .ok()
            .and_then(|v| {
                v.get("presentationId")
                    .and_then(|x| x.as_str())
                    .map(ToString::to_string)
            })
            .ok_or_else(|| GoogleAuthError::ApiError("建立簡報未取得 presentationId".to_string()))?
    };

    // Append summary slide with formatted work progress text
    let slide_id = format!("nina_slide_{}", Utc::now().timestamp_millis());
    let title_box_id = format!("{slide_id}_title");
    let body_box_id = format!("{slide_id}_body");
    let body_text = if report.copy_text.trim().is_empty() {
        format!("區間 {} ~ {} 無工作項目紀錄。", report.start_date, report.end_date)
    } else {
        report.copy_text.clone()
    };

    let batch = json!({
        "requests": [
            {
                "createSlide": {
                    "objectId": slide_id,
                    "slideLayoutReference": { "predefinedLayout": "TITLE_AND_BODY" },
                    "placeholderIdMappings": [
                        { "layoutPlaceholder": { "type": "TITLE", "index": 0 }, "objectId": title_box_id },
                        { "layoutPlaceholder": { "type": "BODY", "index": 0 }, "objectId": body_box_id }
                    ]
                }
            },
            { "insertText": { "objectId": title_box_id, "text": title } },
            { "insertText": { "objectId": body_box_id, "text": body_text } }
        ]
    });

    let batch_url = format!(
        "https://slides.googleapis.com/v1/presentations/{}:batchUpdate",
        percent_encode(&presentation_id)
    );
    let bresp = client
        .post(&batch_url)
        .bearer_auth(&token)
        .json(&batch)
        .send()
        .await
        .map_err(|e| GoogleAuthError::ApiError(format!("寫入 Google 簡報頁面失敗：{e}")))?;
    if !bresp.status().is_success() {
        let st = bresp.status();
        let txt = bresp.text().await.unwrap_or_default();
        return Err(GoogleAuthError::ApiError(format!(
            "寫入 Google 簡報頁面失敗（HTTP {st}）：{txt}"
        )));
    }

    let presentation_url = format!("https://docs.google.com/presentation/d/{presentation_id}/edit");
    let _ = crate::calendar::record_slides_report_history(
        repo_root,
        crate::calendar::SlidesReportHistoryItem {
            presentation_id: presentation_id.clone(),
            url: presentation_url.clone(),
            title: title.clone(),
            mode: if is_update {
                "update_existing".to_string()
            } else {
                "create_from_template".to_string()
            },
            start_date: report.start_date,
            end_date: report.end_date,
            updated_at: Utc::now().to_rfc3339(),
        },
    );

    Ok(crate::mcp::GoogleSlidesReportResult {
        ok: true,
        mode: req.mode.clone(),
        presentation_id: Some(presentation_id),
        presentation_url: Some(presentation_url),
        title,
        message: "已透過您的 Google 帳號完成 Google Slides 工作進度簡報！".to_string(),
        output_preview: None,
        driver: "google_oauth_v1".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn google_auth_guard_locks_when_signed_out_and_checks_official_scopes() {
        let dir = tempdir().unwrap();

        // 1. Not signed in => strictly locked (no Antigravity fallback!)
        let pub_status = get_google_auth_status_public(dir.path());
        assert!(!pub_status.signed_in);
        assert!(!pub_status.capabilities.drive);
        assert!(!pub_status.capabilities.calendar);
        assert!(!pub_status.capabilities.slides);
        assert!(!pub_status.capabilities.gemini);
        let err = check_google_feature_guard(dir.path(), "drive").unwrap_err();
        assert_eq!(err.code(), "GOOGLE_AUTH_REQUIRED");
        let gemini_err = check_google_feature_guard(dir.path(), "gemini").unwrap_err();
        assert_eq!(gemini_err.code(), "GOOGLE_AUTH_REQUIRED");

        // 2. Signed in with Drive only => drive passes, calendar & slides & gemini blocked with GOOGLE_SCOPE_MISSING
        let mut store = load_secret_store(dir.path());
        store.client_id = "test-client.apps.googleusercontent.com".to_string();
        store.access_token = Some("ya29.test".to_string());
        store.email = Some("dev@example.com".to_string());
        store.granted_scopes = vec![
            SCOPE_OPENID.to_string(),
            SCOPE_USERINFO_EMAIL.to_string(),
            SCOPE_DRIVE.to_string(),
        ];
        save_secret_store(dir.path(), &store).unwrap();

        let status = get_google_auth_status_public(dir.path());
        assert!(status.signed_in);
        assert!(status.capabilities.drive);
        assert!(!status.capabilities.calendar);
        assert!(!status.capabilities.slides);
        assert!(!status.capabilities.gemini);
        assert!(check_google_feature_guard(dir.path(), "drive").is_ok());
        assert_eq!(
            check_google_feature_guard(dir.path(), "calendar")
                .unwrap_err()
                .code(),
            "GOOGLE_SCOPE_MISSING"
        );
        assert_eq!(
            check_google_feature_guard(dir.path(), "slides")
                .unwrap_err()
                .code(),
            "GOOGLE_SCOPE_MISSING"
        );
        assert_eq!(
            check_google_feature_guard(dir.path(), "gemini")
                .unwrap_err()
                .code(),
            "GOOGLE_SCOPE_MISSING"
        );

        // 3. Granting generative-language unlocks gemini capability
        store.granted_scopes.push(SCOPE_GENERATIVE_LANGUAGE.to_string());
        save_secret_store(dir.path(), &store).unwrap();
        let status2 = get_google_auth_status_public(dir.path());
        assert!(status2.capabilities.gemini);
        assert!(check_google_feature_guard(dir.path(), "gemini").is_ok());
    }

    #[test]
    fn normalize_scopes_only_allows_google_builtin_scopes_and_pkce_builds_auth_url() {
        let dir = tempdir().unwrap();
        let norm = normalize_scopes(&[
            "https://evil.example/custom".to_string(),
            SCOPE_CALENDAR.to_string(),
            SCOPE_DRIVE.to_string(),
            SCOPE_DRIVE_FILE.to_string(),
            SCOPE_GENERATIVE_LANGUAGE.to_string(),
        ]);
        assert!(norm.contains(&SCOPE_OPENID.to_string()));
        assert!(norm.contains(&SCOPE_DRIVE.to_string()));
        assert!(norm.contains(&SCOPE_GENERATIVE_LANGUAGE.to_string()));
        assert!(!norm.contains(&SCOPE_DRIVE_FILE.to_string()));
        assert!(!norm.iter().any(|s| s.contains("evil")));

        update_google_auth_config(
            dir.path(),
            UpdateGoogleAuthConfigRequest {
                client_id: "12345.apps.googleusercontent.com".to_string(),
                client_secret: Some("GOCSPX-secret-value".to_string()),
                clear_client_secret: false,
                project_id: Some("my-gcp-project".to_string()),
                clear_project_id: false,
                redirect_uri: None,
                requested_scopes: Some(vec![
                    SCOPE_DRIVE.to_string(),
                    SCOPE_CALENDAR.to_string(),
                    SCOPE_GENERATIVE_LANGUAGE.to_string(),
                ]),
            },
        )
        .unwrap();

        let status = get_google_auth_status_public(dir.path());
        assert_eq!(status.project_id.as_deref(), Some("my-gcp-project"));

        let started = start_google_oauth_flow(dir.path(), StartGoogleOAuthRequest::default()).unwrap();
        assert!(started.auth_url.contains("accounts.google.com/o/oauth2/v2/auth"));
        assert!(started.auth_url.contains("code_challenge_method=S256"));
        assert!(started.auth_url.contains("prompt=consent"));
        assert!(started.scopes.contains(&SCOPE_GENERATIVE_LANGUAGE.to_string()));
    }
}
