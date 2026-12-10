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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GoogleApiProbeStatus {
    /// "enabled" | "disabled" | "no_scope" | "signed_out" | "unknown"
    pub status: String,
    pub api_name: String,
    pub service_id: String,
    #[serde(default)]
    pub activation_url: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub checked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GoogleApiHealthMap {
    pub drive: GoogleApiProbeStatus,
    pub calendar: GoogleApiProbeStatus,
    pub slides: GoogleApiProbeStatus,
    pub gemini: GoogleApiProbeStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiModelOption {
    pub id: String,
    pub display_name: String,
    /// "pro" | "flash" | "lite"
    pub tier: String,
    pub available: bool,
    #[serde(default)]
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiModelsListResponse {
    pub has_api_key: bool,
    pub default_model: String,
    pub models: Vec<GeminiModelOption>,
    #[serde(default)]
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGeminiKeyRequest {
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
    #[serde(default)]
    pub default_model: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GeminiCallOutput {
    pub text: String,
    pub model_used: String,
    pub fell_back_to_free: bool,
    pub fallback_notice: Option<String>,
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
    pub has_gemini_api_key: bool,
    #[serde(default)]
    pub masked_gemini_api_key: Option<String>,
    #[serde(default)]
    pub gemini_model: String,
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
    #[serde(default)]
    pub api_health: GoogleApiHealthMap,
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
    ApiDisabled {
        feature: String,
        service_id: String,
        activation_url: String,
        message: String,
    },
    ApiError(String),
}

impl GoogleAuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotSignedIn(_) => "GOOGLE_AUTH_REQUIRED",
            Self::MissingScope { .. } => "GOOGLE_SCOPE_MISSING",
            Self::ApiDisabled { .. } => "GOOGLE_API_DISABLED",
            Self::ApiError(_) => "GOOGLE_API_ERROR",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::NotSignedIn(m) => m,
            Self::MissingScope { message, .. } => message,
            Self::ApiDisabled { message, .. } => message,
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

    pub fn activation_url(&self) -> Option<&str> {
        match self {
            Self::ApiDisabled { activation_url, .. } => Some(activation_url.as_str()),
            _ => None,
        }
    }
}

static API_HEALTH_CACHE: OnceLock<Mutex<HashMap<PathBuf, (i64, GoogleApiHealthMap)>>> =
    OnceLock::new();

/// 記錄執行期遭 Google 拒絕（額度用盡／無付費資格／模型不存在）的 Gemini 模型，前端下拉選單立即鎖定禁止誤選
static UNAVAILABLE_GEMINI_MODELS: OnceLock<Mutex<HashMap<String, (i64, String)>>> =
    OnceLock::new();

fn unavailable_models_map() -> &'static Mutex<HashMap<String, (i64, String)>> {
    UNAVAILABLE_GEMINI_MODELS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn mark_gemini_model_unavailable(model_id: &str, ttl_secs: i64, reason: String) {
    let clean = model_id.trim().trim_start_matches("models/").to_string();
    if clean.is_empty() {
        return;
    }
    let expires_at = Utc::now().timestamp() + ttl_secs;
    if let Ok(mut guard) = unavailable_models_map().lock() {
        guard.insert(clean, (expires_at, reason));
    }
}

pub fn get_gemini_model_unavailable_reason(model_id: &str) -> Option<String> {
    let clean = model_id.trim().trim_start_matches("models/");
    let now = Utc::now().timestamp();
    if let Ok(mut guard) = unavailable_models_map().lock() {
        if let Some((exp, reason)) = guard.get(clean) {
            if *exp > now {
                return Some(reason.clone());
            }
            guard.remove(clean);
        }
    }
    None
}

pub fn clear_unavailable_gemini_models() {
    if let Ok(mut guard) = unavailable_models_map().lock() {
        guard.clear();
    }
}

fn gemini_key_config_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("calendar_gemini.json")
}

/// 讀取目前有效的 Google AI Studio Gemini API Key 與預設模型（支援本機設定檔與環境變數）
pub fn resolve_gemini_api_key_and_model(repo_root: &Path) -> (Option<String>, String) {
    let (file_key, file_model) = fs::read_to_string(gemini_key_config_path(repo_root))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .map(|v| {
            let k = v
                .get("apiKey")
                .or_else(|| v.get("api_key"))
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let m = v
                .get("model")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            (k, m)
        })
        .unwrap_or((None, None));

    let env_key = env_non_empty("NINA_GEMINI_API_KEY")
        .or_else(|| env_non_empty("GEMINI_API_KEY"));
    let key = file_key.or(env_key);
    let model = file_model
        .or_else(|| env_non_empty("NINA_GEMINI_MODEL"))
        .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());
    (key, model)
}

pub fn save_gemini_api_key_config(
    repo_root: &Path,
    req: UpdateGeminiKeyRequest,
) -> Result<GoogleAuthStatusPublic, String> {
    let path = gemini_key_config_path(repo_root);
    let (prev_key, prev_model) = resolve_gemini_api_key_and_model(repo_root);
    let next_key = if req.clear_api_key {
        None
    } else if let Some(k) = req.api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(k.to_string())
    } else {
        prev_key
    };
    let next_model = req
        .default_model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_start_matches("models/").to_string())
        .unwrap_or(prev_model);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立 .nina-sui 目錄失敗：{e}"))?;
    }
    let payload = json!({
        "apiKey": next_key,
        "model": next_model,
        "updatedAt": Utc::now().to_rfc3339()
    });
    let raw = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("序列化 Gemini 設定失敗：{e}"))?;
    fs::write(&path, raw).map_err(|e| format!("寫入 Gemini API Key 失敗：{e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    clear_unavailable_gemini_models();
    invalidate_api_health_cache(repo_root);
    let _ = crate::vault::sync_from_local_if_unlocked(repo_root);
    Ok(get_google_auth_status_public(repo_root))
}

/// 從 Google AI Studio 官方 `/v1beta/models` 動態拉取帳號真實可用的 Gemini Flash 模型清單，
/// 確保絕不出現全灰不可選，僅於實際呼叫受限（429/403/404）時才標記單一模型停用並自動降級
pub async fn list_available_gemini_models(repo_root: &Path) -> GeminiModelsListResponse {
    let (maybe_key, stored_default) = resolve_gemini_api_key_and_model(repo_root);
    let fallback_defaults = |has_key: bool, warn: Option<String>| -> GeminiModelsListResponse {
        let defaults = [
            ("gemini-2.5-flash", "Gemini 2.5 Flash"),
            ("gemini-2.5-flash-lite", "Gemini 2.5 Flash-Lite"),
            ("gemini-2.0-flash", "Gemini 2.0 Flash"),
        ];
        let models: Vec<GeminiModelOption> = defaults
            .iter()
            .map(|(id, name)| {
                let reason = get_gemini_model_unavailable_reason(id);
                GeminiModelOption {
                    id: (*id).to_string(),
                    display_name: (*name).to_string(),
                    tier: "flash".to_string(),
                    available: reason.is_none(),
                    unavailable_reason: reason,
                }
            })
            .collect();
        let def = if models.iter().any(|m| m.id == stored_default && m.available) {
            stored_default.clone()
        } else {
            models
                .iter()
                .find(|m| m.available)
                .map(|m| m.id.clone())
                .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string())
        };
        GeminiModelsListResponse {
            has_api_key: has_key,
            default_model: def,
            models,
            warning: warn,
        }
    };

    let Some(api_key) = maybe_key else {
        return fallback_defaults(
            false,
            Some("尚未設定 Google AI Studio Gemini API Key，請先於「設定 → Google 帳號與權限」填入。".to_string()),
        );
    };

    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    else {
        return fallback_defaults(true, None);
    };

    let url = "https://generativelanguage.googleapis.com/v1beta/models?pageSize=100";
    let resp = match client.get(url).header("x-goog-api-key", &api_key).send().await {
        Ok(r) if r.status().is_success() => r,
        _ => return fallback_defaults(true, None),
    };
    let Ok(val) = resp.json::<Value>().await else {
        return fallback_defaults(true, None);
    };

    let mut out: Vec<GeminiModelOption> = Vec::new();
    let mut seen = HashSet::new();
    if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            let methods_ok = item
                .get("supportedGenerationMethods")
                .and_then(|v| v.as_array())
                .map(|m| m.iter().any(|x| x.as_str() == Some("generateContent")))
                .unwrap_or(false);
            if !methods_ok {
                continue;
            }
            let raw_name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let id = raw_name.trim_start_matches("models/").trim().to_string();
            let low = id.to_ascii_lowercase();
            // 僅保留真實可用的 Gemini Flash 對話模型，排除生圖、語音、嵌入、過舊 1.0/1.5 與實驗垃圾模型
            if !low.starts_with("gemini-")
                || !low.contains("flash")
                || low.contains("embedding")
                || low.contains("imagen")
                || low.contains("image")
                || low.contains("veo")
                || low.contains("tts")
                || low.contains("audio")
                || low.contains("live")
                || low.contains("thinking")
                || low.contains("robotics")
                || low.contains("computer-use")
                || low.contains("latest")
                || low.starts_with("gemini-1.")
            {
                continue;
            }
            if !seen.insert(low.clone()) {
                continue;
            }
            let display = item
                .get("displayName")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&id)
                .to_string();
            let reason = get_gemini_model_unavailable_reason(&id);
            out.push(GeminiModelOption {
                id,
                display_name: display,
                tier: "flash".to_string(),
                available: reason.is_none(),
                unavailable_reason: reason,
            });
        }
    }

    if out.is_empty() {
        return fallback_defaults(true, None);
    }

    // 排序：可用優先，主力穩定 Flash 靠前
    out.sort_by(|a, b| {
        let score = |m: &GeminiModelOption| -> (u8, u8, String) {
            let avail = if m.available { 0 } else { 1 };
            let low = m.id.to_ascii_lowercase();
            let prio = if low == "gemini-2.5-flash" {
                0
            } else if low.starts_with("gemini-3") && !low.contains("lite") {
                1
            } else if low == "gemini-2.5-flash-lite" {
                2
            } else if low == "gemini-2.0-flash" {
                3
            } else {
                4
            };
            (avail, prio, m.id.clone())
        };
        score(a).cmp(&score(b))
    });

    // 若全部都被執行期快取封鎖，自動清空並復原至少主力模型可用
    if out.iter().all(|m| !m.available) {
        clear_unavailable_gemini_models();
        for m in &mut out {
            m.available = true;
            m.unavailable_reason = None;
        }
    }

    let def = if out.iter().any(|m| m.id == stored_default && m.available) {
        stored_default
    } else {
        out.iter()
            .find(|m| m.available)
            .map(|m| m.id.clone())
            .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string())
    };

    GeminiModelsListResponse {
        has_api_key: true,
        default_model: def,
        models: out,
        warning: None,
    }
}

fn api_health_cache() -> &'static Mutex<HashMap<PathBuf, (i64, GoogleApiHealthMap)>> {
    API_HEALTH_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_repo_key(repo_root: &Path) -> PathBuf {
    repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf())
}

pub fn invalidate_api_health_cache(repo_root: &Path) {
    let key = cache_repo_key(repo_root);
    if let Ok(mut guard) = api_health_cache().lock() {
        guard.remove(&key);
    }
}

pub fn extract_project_number_from_client_id(client_id: &str) -> Option<String> {
    let trimmed = client_id.trim();
    if !trimmed.ends_with(".apps.googleusercontent.com") {
        return None;
    }
    let prefix = trimmed.split('-').next()?;
    if prefix.len() >= 6 && prefix.len() <= 20 && prefix.chars().all(|c| c.is_ascii_digit()) {
        Some(prefix.to_string())
    } else {
        None
    }
}

pub fn effective_gcp_project(store: &GoogleAuthSecretStore) -> Option<String> {
    store
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_project_number_from_client_id(&store.client_id))
}

fn build_gcp_api_activation_url(service_id: &str, project: Option<&str>) -> String {
    match project.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => format!(
            "https://console.cloud.google.com/apis/library/{service_id}?project={}",
            percent_encode(p)
        ),
        None => format!("https://console.cloud.google.com/apis/library/{service_id}"),
    }
}

fn default_api_health_for_state(
    signed_in: bool,
    caps: &GoogleCapabilities,
    project: Option<&str>,
) -> GoogleApiHealthMap {
    let mk = |api_name: &str, service_id: &str, has_scope: bool| -> GoogleApiProbeStatus {
        let status = if !signed_in {
            "signed_out"
        } else if !has_scope {
            "no_scope"
        } else {
            "unknown"
        };
        GoogleApiProbeStatus {
            status: status.to_string(),
            api_name: api_name.to_string(),
            service_id: service_id.to_string(),
            activation_url: Some(build_gcp_api_activation_url(service_id, project)),
            message: None,
            checked_at: None,
        }
    };
    GoogleApiHealthMap {
        drive: mk("Google Drive API", "drive.googleapis.com", caps.drive),
        calendar: mk("Google Calendar API", "calendar-json.googleapis.com", caps.calendar),
        slides: mk("Google Slides API", "slides.googleapis.com", caps.slides),
        gemini: mk(
            "Generative Language API (Gemini)",
            "generativelanguage.googleapis.com",
            caps.gemini,
        ),
    }
}

fn record_api_health_override(
    repo_root: &Path,
    feature: &str,
    status: &str,
    activation_url: Option<String>,
    message: Option<String>,
) {
    let store = load_secret_store(repo_root);
    let signed_in = is_store_signed_in(&store);
    let caps = compute_capabilities(signed_in, &store.granted_scopes);
    let proj = effective_gcp_project(&store);
    let key = cache_repo_key(repo_root);
    let now = Utc::now().timestamp();
    let now_iso = Utc::now().to_rfc3339();
    if let Ok(mut guard) = api_health_cache().lock() {
        let entry = guard
            .entry(key)
            .or_insert_with(|| (now, default_api_health_for_state(signed_in, &caps, proj.as_deref())));
        entry.0 = now;
        let slot = match feature {
            "drive" => &mut entry.1.drive,
            "calendar" => &mut entry.1.calendar,
            "slides" => &mut entry.1.slides,
            "gemini" => &mut entry.1.gemini,
            _ => return,
        };
        slot.status = status.to_string();
        if activation_url.is_some() {
            slot.activation_url = activation_url;
        }
        slot.message = message;
        slot.checked_at = Some(now_iso);
    }
}

fn is_service_disabled_response(status_code: u16, raw: &str) -> bool {
    if status_code != 403 {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    lower.contains("service_disabled")
        || lower.contains("accessnotconfigured")
        || lower.contains("has not been used in project")
        || lower.contains("api has not been used")
}

fn extract_activation_url_from_error(raw: &str, fallback_service: &str, proj: Option<&str>) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        if let Some(details) = v.pointer("/error/details").and_then(|d| d.as_array()) {
            for item in details {
                if let Some(u) = item
                    .pointer("/metadata/activationUrl")
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.trim().is_empty())
                {
                    return u.to_string();
                }
            }
        }
    }
    build_gcp_api_activation_url(fallback_service, proj)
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
    let effective_granted = if signed_in {
        store.granted_scopes.clone()
    } else {
        Vec::new()
    };
    let scope_catalog = build_scope_catalog(&store.requested_scopes, &effective_granted);
    let proj = effective_gcp_project(&store);
    let api_health = if !signed_in {
        default_api_health_for_state(false, &capabilities, proj.as_deref())
    } else {
        let key = cache_repo_key(repo_root);
        let now = Utc::now().timestamp();
        api_health_cache()
            .lock()
            .ok()
            .and_then(|g| {
                g.get(&key)
                    .filter(|(ts, _)| now - *ts < 300)
                    .map(|(_, m)| m.clone())
            })
            .unwrap_or_else(|| default_api_health_for_state(true, &capabilities, proj.as_deref()))
    };
    let masked = store
        .client_secret
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(mask_secret);
    let (gemini_key_opt, gemini_model) = resolve_gemini_api_key_and_model(repo_root);
    let masked_gemini = gemini_key_opt.as_deref().map(mask_secret);

    GoogleAuthStatusPublic {
        signed_in,
        configured: !store.client_id.trim().is_empty(),
        configured_by_env,
        client_id: store.client_id,
        has_client_secret: masked.is_some(),
        masked_client_secret: masked,
        has_gemini_api_key: masked_gemini.is_some(),
        masked_gemini_api_key: masked_gemini,
        gemini_model,
        project_id: store.project_id,
        redirect_uri: store.redirect_uri,
        email: if signed_in { store.email } else { None },
        name: if signed_in { store.name } else { None },
        picture: if signed_in { store.picture } else { None },
        requested_scopes: store.requested_scopes,
        granted_scopes: effective_granted,
        scope_catalog,
        capabilities,
        api_health,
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
    invalidate_api_health_cache(repo_root);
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
    invalidate_api_health_cache(repo_root);
    Ok(get_google_auth_status_public(repo_root))
}

/// 並行探測 4 個 Google API（Drive / Calendar / Slides / Gemini）是否已於使用者的 GCP 專案啟用
pub async fn probe_google_apis(repo_root: &Path, force: bool) -> GoogleAuthStatusPublic {
    let store = load_secret_store(repo_root);
    let signed_in = is_store_signed_in(&store);
    if !signed_in {
        invalidate_api_health_cache(repo_root);
        return get_google_auth_status_public(repo_root);
    }
    let key = cache_repo_key(repo_root);
    let now = Utc::now().timestamp();
    if !force {
        if let Ok(guard) = api_health_cache().lock() {
            if let Some((ts, _)) = guard.get(&key) {
                if now - *ts < 300 {
                    return get_google_auth_status_public(repo_root);
                }
            }
        }
    }

    let caps = compute_capabilities(true, &store.granted_scopes);
    let proj = effective_gcp_project(&store);
    let mut map = default_api_health_for_state(true, &caps, proj.as_deref());
    let checked_at = Utc::now().to_rfc3339();

    let Ok(token) = require_google_access_token(repo_root, "auth").await else {
        return get_google_auth_status_public(repo_root);
    };
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    else {
        return get_google_auth_status_public(repo_root);
    };

    let probe_one = |url: String,
                     service_id: &'static str,
                     api_name: &'static str,
                     allow_404: bool,
                     has_scope: bool,
                     use_user_proj: bool| {
        let c = client.clone();
        let tok = token.clone();
        let p = proj.clone();
        let ts = checked_at.clone();
        async move {
            let default_act = build_gcp_api_activation_url(service_id, p.as_deref());
            if !has_scope {
                return GoogleApiProbeStatus {
                    status: "no_scope".to_string(),
                    api_name: api_name.to_string(),
                    service_id: service_id.to_string(),
                    activation_url: Some(default_act),
                    message: Some("尚未授權對應 Google Scope".to_string()),
                    checked_at: Some(ts),
                };
            }
            let mut req = c.get(&url).bearer_auth(&tok);
            if use_user_proj {
                if let Some(ref pv) = p {
                    req = req.header("x-goog-user-project", pv);
                }
            }
            match req.send().await {
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    let raw = resp.text().await.unwrap_or_default();
                    if (200..300).contains(&code) || (allow_404 && code == 404) {
                        GoogleApiProbeStatus {
                            status: "enabled".to_string(),
                            api_name: api_name.to_string(),
                            service_id: service_id.to_string(),
                            activation_url: Some(default_act),
                            message: None,
                            checked_at: Some(ts),
                        }
                    } else if is_service_disabled_response(code, &raw) {
                        let act = extract_activation_url_from_error(&raw, service_id, p.as_deref());
                        GoogleApiProbeStatus {
                            status: "disabled".to_string(),
                            api_name: api_name.to_string(),
                            service_id: service_id.to_string(),
                            activation_url: Some(act),
                            message: Some(format!("GCP 專案尚未開啟 {api_name}")),
                            checked_at: Some(ts),
                        }
                    } else if code == 403
                        && (raw.to_ascii_lowercase().contains("insufficient")
                            || raw.to_ascii_lowercase().contains("scope"))
                    {
                        GoogleApiProbeStatus {
                            status: "no_scope".to_string(),
                            api_name: api_name.to_string(),
                            service_id: service_id.to_string(),
                            activation_url: Some(default_act),
                            message: Some("權限不足，請重新授權".to_string()),
                            checked_at: Some(ts),
                        }
                    } else {
                        GoogleApiProbeStatus {
                            status: "unknown".to_string(),
                            api_name: api_name.to_string(),
                            service_id: service_id.to_string(),
                            activation_url: Some(default_act),
                            message: Some(format!("探測回應 HTTP {code}")),
                            checked_at: Some(ts),
                        }
                    }
                }
                Err(err) => GoogleApiProbeStatus {
                    status: "unknown".to_string(),
                    api_name: api_name.to_string(),
                    service_id: service_id.to_string(),
                    activation_url: Some(default_act),
                    message: Some(format!("探測連線失敗：{err}")),
                    checked_at: Some(ts),
                },
            }
        }
    };

    let (gemini_key_opt, _) = resolve_gemini_api_key_and_model(repo_root);
    let probe_gemini = {
        let c = client.clone();
        let ts = checked_at.clone();
        async move {
            let ai_studio_url = "https://aistudio.google.com/apikey".to_string();
            let Some(api_key) = gemini_key_opt else {
                return GoogleApiProbeStatus {
                    status: "missing_key".to_string(),
                    api_name: "Google AI Studio Gemini API".to_string(),
                    service_id: "generativelanguage.googleapis.com".to_string(),
                    activation_url: Some(ai_studio_url),
                    message: Some("尚未設定 Gemini API Key（免費取得）".to_string()),
                    checked_at: Some(ts),
                };
            };
            match c
                .get("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1")
                .header("x-goog-api-key", &api_key)
                .send()
                .await
            {
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    let raw = resp.text().await.unwrap_or_default();
                    if (200..300).contains(&code) {
                        GoogleApiProbeStatus {
                            status: "enabled".to_string(),
                            api_name: "Google AI Studio Gemini API".to_string(),
                            service_id: "generativelanguage.googleapis.com".to_string(),
                            activation_url: Some(ai_studio_url),
                            message: None,
                            checked_at: Some(ts),
                        }
                    } else {
                        let detail = serde_json::from_str::<Value>(&raw)
                            .ok()
                            .and_then(|v| v.pointer("/error/message").and_then(|m| m.as_str()).map(ToString::to_string))
                            .unwrap_or_else(|| format!("HTTP {code}"));
                        GoogleApiProbeStatus {
                            status: "disabled".to_string(),
                            api_name: "Google AI Studio Gemini API".to_string(),
                            service_id: "generativelanguage.googleapis.com".to_string(),
                            activation_url: Some(ai_studio_url),
                            message: Some(detail),
                            checked_at: Some(ts),
                        }
                    }
                }
                Err(err) => GoogleApiProbeStatus {
                    status: "unknown".to_string(),
                    api_name: "Google AI Studio Gemini API".to_string(),
                    service_id: "generativelanguage.googleapis.com".to_string(),
                    activation_url: Some(ai_studio_url),
                    message: Some(format!("探測連線失敗：{err}")),
                    checked_at: Some(ts),
                },
            }
        }
    };

    let (d, cal, sl, gem) = tokio::join!(
        probe_one(
            "https://www.googleapis.com/drive/v3/about?fields=user".to_string(),
            "drive.googleapis.com",
            "Google Drive API",
            false,
            caps.drive,
            false
        ),
        probe_one(
            "https://www.googleapis.com/calendar/v3/users/me/calendarList?maxResults=1".to_string(),
            "calendar-json.googleapis.com",
            "Google Calendar API",
            false,
            caps.calendar,
            false
        ),
        probe_one(
            "https://slides.googleapis.com/v1/presentations/__nina_sui_api_probe__".to_string(),
            "slides.googleapis.com",
            "Google Slides API",
            true,
            caps.slides,
            false
        ),
        probe_gemini
    );

    map.drive = d;
    map.calendar = cal;
    map.slides = sl;
    map.gemini = gem;

    if let Ok(mut guard) = api_health_cache().lock() {
        guard.insert(key, (Utc::now().timestamp(), map));
    }
    get_google_auth_status_public(repo_root)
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

/// 透過 Google 帳號登入守門 + Google AI Studio API Key 呼叫官方 Gemini API（支援多輪對話、即時指定 Model、高階模型額度不足自動切換免費 Flash！）
pub async fn call_gemini_chat_with_model(
    repo_root: &Path,
    system_prompt: Option<&str>,
    messages: &[(String, String)],
    requested_model: Option<&str>,
    force_json_output: bool,
    enable_google_search: bool,
    timeout_secs: u64,
) -> Result<GeminiCallOutput, GoogleAuthError> {
    // 第 1 層：嚴格確認已登入 Google 帳號
    let _store = check_google_feature_guard(repo_root, "auth")?;
    let (maybe_key, default_model) = resolve_gemini_api_key_and_model(repo_root);
    let Some(api_key) = maybe_key else {
        return Err(GoogleAuthError::ApiDisabled {
            feature: "gemini".to_string(),
            service_id: "generativelanguage.googleapis.com".to_string(),
            activation_url: "https://aistudio.google.com/apikey".to_string(),
            message: "尚未設定免費 Gemini API Key（AIza...），請至「設定 → Google 帳號與權限 → Gemini API Key」填入後即可使用。".to_string(),
        });
    };

    let chosen_model = requested_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_start_matches("models/").to_string())
        .unwrap_or(default_model);

    let mut contents: Vec<Value> = Vec::new();
    for (role, text) in messages {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let g_role = if role == "user" { "user" } else { "model" };
        if let Some(last) = contents.last_mut() {
            if last.get("role").and_then(|v| v.as_str()) == Some(g_role) {
                if let Some(parts) = last.get_mut("parts").and_then(|v| v.as_array_mut()) {
                    parts.push(json!({ "text": trimmed }));
                    continue;
                }
            }
        }
        contents.push(json!({
            "role": g_role,
            "parts": [{ "text": trimmed }]
        }));
    }
    while contents
        .first()
        .and_then(|v| v.get("role"))
        .and_then(|v| v.as_str())
        == Some("model")
    {
        contents.remove(0);
    }
    if contents.is_empty() {
        contents.push(json!({
            "role": "user",
            "parts": [{ "text": "請協助我規劃任務。" }]
        }));
    }

    let mut body = json!({ "contents": contents });
    if let Some(sys) = system_prompt.map(str::trim).filter(|s| !s.is_empty()) {
        body["systemInstruction"] = json!({
            "parts": [{ "text": sys }]
        });
    }
    if force_json_output && !enable_google_search {
        body["generationConfig"] = json!({
            "temperature": 0.35,
            "responseMimeType": "application/json"
        });
    }
    if enable_google_search {
        body["tools"] = json!([{ "google_search": {} }]);
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.max(30)))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 Gemini HTTP Client 失敗：{e}")))?;

    let send_once = |target_model: &str| {
        let c = client.clone();
        let k = api_key.clone();
        let b = body.clone();
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{target_model}:generateContent"
        );
        async move {
            let resp = c
                .post(&url)
                .header("x-goog-api-key", &k)
                .json(&b)
                .send()
                .await
                .map_err(|e| format!("連線 Google Gemini API 失敗：{e}"))?;
            let code = resp.status().as_u16();
            let raw = resp.text().await.unwrap_or_default();
            Ok::<(u16, String), String>((code, raw))
        }
    };

    let (mut status_code, mut raw) = send_once(&chosen_model)
        .await
        .map_err(GoogleAuthError::ApiError)?;
    let mut final_model = chosen_model.clone();
    let mut fell_back = false;
    let mut fallback_notice: Option<String> = None;

    // 若使用者選用高階／非免費模型，且 Google 明確回報額度用盡、需要付費、或模型不可用 → 標記該模型不可用並自動降級免費 Flash
    let is_model_unavailable_err = |code: u16, txt: &str| -> bool {
        let low = txt.to_ascii_lowercase();
        code == 429
            || code == 404
            || (code == 403
                && (low.contains("billing")
                    || low.contains("quota")
                    || low.contains("limit: 0")
                    || low.contains("not available")
                    || low.contains("permission")))
    };

    if !(200..300).contains(&status_code) && is_model_unavailable_err(status_code, &raw) {
        let reason_short = if status_code == 429 {
            "目前配額用盡 (429)".to_string()
        } else if status_code == 404 {
            "此模型已停用或不存在 (404)".to_string()
        } else {
            "目前帳號無法使用此模型 (403)".to_string()
        };
        let ttl = if status_code == 429 { 900 } else { 3600 };
        mark_gemini_model_unavailable(&chosen_model, ttl, reason_short.clone());

        let free_candidates = [
            "gemini-2.5-flash",
            "gemini-2.5-flash-lite",
            "gemini-2.0-flash",
        ];
        for cand in free_candidates {
            if cand.eq_ignore_ascii_case(&chosen_model) {
                continue;
            }
            if let Ok((fc, fr)) = send_once(cand).await {
                if (200..300).contains(&fc) {
                    status_code = fc;
                    raw = fr;
                    final_model = cand.to_string();
                    fell_back = true;
                    fallback_notice = Some(format!(
                        "模型 `{chosen_model}` 無法使用（{reason_short}），已自動切換為免費模型 `{cand}`。"
                    ));
                    break;
                }
            }
        }
    }

    if !(200..300).contains(&status_code) {
        let detail = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|v| {
                v.pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .map(ToString::to_string)
            })
            .unwrap_or_else(|| raw.chars().take(320).collect());
        return Err(GoogleAuthError::ApiError(format!(
            "Google Gemini API（{final_model}）回傳錯誤（HTTP {status_code}）：{detail}"
        )));
    }

    record_api_health_override(repo_root, "gemini", "enabled", None, None);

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
    Ok(GeminiCallOutput {
        text: combined,
        model_used: final_model,
        fell_back_to_free: fell_back,
        fallback_notice,
    })
}

/// 直接以使用者登入狀態 + Gemini API Key 呼叫官方 Gemini API（支援多輪 `contents` 對話）
pub async fn call_gemini_chat_with_google_oauth(
    repo_root: &Path,
    system_prompt: Option<&str>,
    messages: &[(String, String)],
    force_json_output: bool,
    enable_google_search: bool,
    timeout_secs: u64,
) -> Result<String, GoogleAuthError> {
    call_gemini_chat_with_model(
        repo_root,
        system_prompt,
        messages,
        None,
        force_json_output,
        enable_google_search,
        timeout_secs,
    )
    .await
    .map(|o| o.text)
}

/// 單輪包裝呼叫（相容既有呼叫點）
pub async fn call_gemini_with_google_oauth(
    repo_root: &Path,
    system_prompt: Option<&str>,
    user_prompt: &str,
    enable_google_search: bool,
    timeout_secs: u64,
) -> Result<String, GoogleAuthError> {
    let msgs = vec![("user".to_string(), user_prompt.to_string())];
    call_gemini_chat_with_google_oauth(
        repo_root,
        system_prompt,
        &msgs,
        false,
        enable_google_search,
        timeout_secs,
    )
    .await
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

        // 遵循「零空資料夾原則」：不再預先建立 zdoc / wiki-doc / schema / vault / inbox-updates 空資料夾，
        // 僅在該分類實際有 ≥ 1 個檔案要上傳時才建立對應子資料夾！

        // 1. Collect pending user files in local sync dir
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

        // 2. Collect physical custom-tabs files (only tabs with backup_to_gdrive == true!)
        let mut custom_tab_files: Vec<(String, PathBuf)> = Vec::new();
        let custom_tabs_root = repo_root.join(".nina-sui/custom_tabs");
        let unified_custom_tabs_dir = crate::settings::unified_data_root(repo_root).join("custom-tabs");
        if custom_tabs_root.is_dir() {
            if let Ok(entries) = fs::read_dir(&custom_tabs_root) {
                for ent in entries.flatten() {
                    let tab_dir = ent.path();
                    if !tab_dir.is_dir() {
                        continue;
                    }
                    let tab_id = ent.file_name().to_string_lossy().to_string();
                    if tab_id.starts_with('.') {
                        continue;
                    }
                    let should_backup = fs::read_to_string(tab_dir.join("manifest.json"))
                        .ok()
                        .and_then(|raw| serde_json::from_str::<crate::custom_tabs::CustomTabManifest>(&raw).ok())
                        .map(|m| m.backup_to_gdrive)
                        .unwrap_or(true);
                    if !should_backup {
                        continue;
                    }
                    for fname in ["manifest.json", "app.html", "data.json"] {
                        let fp = tab_dir.join(fname);
                        if fp.is_file() {
                            // Mirror locally into nina-sui-data/custom-tabs/<id>/
                            let mirror_dir = unified_custom_tabs_dir.join(&tab_id);
                            let _ = fs::create_dir_all(&mirror_dir);
                            let _ = fs::copy(&fp, mirror_dir.join(fname));
                            custom_tab_files.push((format!("{tab_id}/{fname}"), fp));
                        }
                    }
                }
            }
        }

        // 3. Collect non-empty AI history files
        let mut history_files: Vec<(String, PathBuf)> = Vec::new();
        let history_dir = repo_root.join(".nina-sui/ai_history");
        if history_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&history_dir) {
                for ent in entries.flatten() {
                    let fp = ent.path();
                    if fp.is_file() {
                        let name = ent.file_name().to_string_lossy().to_string();
                        if !name.starts_with('.') && name.ends_with(".json") {
                            let has_items = fs::read_to_string(&fp)
                                .ok()
                                .and_then(|raw| serde_json::from_str::<Vec<Value>>(&raw).ok())
                                .map(|v| !v.is_empty())
                                .unwrap_or(false);
                            if has_items {
                                history_files.push((name, fp));
                            }
                        }
                    }
                }
            }
        }

        // 4. Build unified wiki-doc export (includes GitLab Wiki-Doc + Master Wiki!)
        let wiki_tmp = repo_root.join(".nina-sui/wiki_export_stage");
        let wiki_files =
            crate::gdrive_sync::build_nina_wiki_export(repo_root, zdoc_root, &wiki_tmp)?;

        // 5. Build schema bundle (strictly filters custom_tabs by backup_to_gdrive == true!)
        let (schema_json, schema_hash, schema_items) =
            crate::gdrive_sync::export_portable_workspace_bundle(repo_root)?;

        let total_steps = (zdoc_pending.len() + custom_tab_files.len() + history_files.len() + wiki_files.len() + 1).max(1);
        let mut done_steps = 0usize;
        let mut uploaded_zdoc = 0usize;
        let mut uploaded_custom_tabs = 0usize;
        let mut uploaded_history = 0usize;
        let mut uploaded_wiki = 0usize;
        let mut uploaded_schema = false;

        // Upload user files (lazy folder creation: only create if non-empty!)
        let mut synced_zdoc_paths = Vec::new();
        if !zdoc_pending.is_empty() {
            let docs_folder_id = drive_ensure_folder(
                &client,
                &token,
                Some(&root_id),
                "files",
                &mut folder_cache,
                &format!("{root_name}/files"),
            )
            .await?;
            for (rel_path, phys_path) in &zdoc_pending {
                let pct = (10 + (done_steps * 80) / total_steps) as u8;
                set_drive_sync_progress(
                    true,
                    "sync",
                    pct,
                    "同步本機資料夾檔案…",
                    rel_path.clone(),
                    done_steps,
                    total_steps,
                    None,
                    None,
                );
                let bytes = fs::read(phys_path)
                    .map_err(|e| format!("讀取 {rel_path} 失敗：{e}"))?;
                let (dir_part, file_name) = match rel_path.rsplit_once('/') {
                    Some((d, f)) => (d, f),
                    None => ("", rel_path.as_str()),
                };
                let target_parent = if dir_part.is_empty() {
                    docs_folder_id.clone()
                } else {
                    drive_ensure_nested_folder(
                        &client,
                        &token,
                        &docs_folder_id,
                        &format!("{root_name}/files"),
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
        }

        // Upload physical custom-tabs/<id>/* files (only if non-empty!)
        if !custom_tab_files.is_empty() {
            let ct_folder_id = drive_ensure_folder(
                &client,
                &token,
                Some(&root_id),
                "custom-tabs",
                &mut folder_cache,
                &format!("{root_name}/custom-tabs"),
            )
            .await?;
            for (rel_ct, phys_ct) in &custom_tab_files {
                let pct = (10 + (done_steps * 80) / total_steps) as u8;
                set_drive_sync_progress(
                    true,
                    "sync",
                    pct,
                    "同步客製化分頁實體程式碼…",
                    format!("custom-tabs/{rel_ct}"),
                    done_steps,
                    total_steps,
                    None,
                    None,
                );
                let bytes = fs::read(phys_ct)
                    .map_err(|e| format!("讀取 custom-tabs/{rel_ct} 失敗：{e}"))?;
                let (dir_part, file_name) = match rel_ct.rsplit_once('/') {
                    Some((d, f)) => (d, f),
                    None => ("", rel_ct.as_str()),
                };
                let target_parent = if dir_part.is_empty() {
                    ct_folder_id.clone()
                } else {
                    drive_ensure_nested_folder(
                        &client,
                        &token,
                        &ct_folder_id,
                        &format!("{root_name}/custom-tabs"),
                        dir_part,
                        &mut folder_cache,
                    )
                    .await?
                };
                let _ = drive_upsert_bytes(&client, &token, &target_parent, file_name, None, &bytes)
                    .await?;
                uploaded_custom_tabs += 1;
                done_steps += 1;
            }
        }

        // Upload physical ai-history/*.json files (only if non-empty!)
        if !history_files.is_empty() {
            let hist_folder_id = drive_ensure_folder(
                &client,
                &token,
                Some(&root_id),
                "ai-history",
                &mut folder_cache,
                &format!("{root_name}/ai-history"),
            )
            .await?;
            for (fname, phys_fp) in &history_files {
                let pct = (10 + (done_steps * 80) / total_steps) as u8;
                set_drive_sync_progress(
                    true,
                    "sync",
                    pct,
                    "同步各分頁 AI 對話歷史紀錄…",
                    format!("ai-history/{fname}"),
                    done_steps,
                    total_steps,
                    None,
                    None,
                );
                let bytes = fs::read(phys_fp)
                    .map_err(|e| format!("讀取 ai-history/{fname} 失敗：{e}"))?;
                let _ = drive_upsert_bytes(&client, &token, &hist_folder_id, fname, None, &bytes)
                    .await?;
                uploaded_history += 1;
                done_steps += 1;
            }
        }

        // Upload wiki-doc files (hash-deduplicated & lazy folder creation!)
        let mut wiki_folder_id_opt: Option<String> = state.wiki_folder_id.clone();
        if !wiki_files.is_empty() {
            let wiki_folder_id = drive_ensure_folder(
                &client,
                &token,
                Some(&root_id),
                "wiki-doc",
                &mut folder_cache,
                &format!("{root_name}/wiki-doc"),
            )
            .await?;
            wiki_folder_id_opt = Some(wiki_folder_id.clone());
            for (rel_wiki, phys_wiki, hash) in &wiki_files {
                let pct = (10 + (done_steps * 80) / total_steps) as u8;
                set_drive_sync_progress(
                    true,
                    "sync",
                    pct,
                    "同步跨裝置共享 wiki-doc…",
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
        }

        // Upload unified schema bundle (hash-deduplicated!)
        set_drive_sync_progress(
            true,
            "sync",
            88,
            "同步非原生模組設定與狀態（schema/workspace-schema.json）…",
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
            let schema_folder_id = drive_ensure_folder(
                &client,
                &token,
                Some(&root_id),
                "schema",
                &mut folder_cache,
                &format!("{root_name}/schema"),
            )
            .await?;
            let fid = drive_upsert_bytes(
                &client,
                &token,
                &schema_folder_id,
                "workspace-schema.json",
                state.workspace_bundle_file_id.as_deref(),
                schema_json.as_bytes(),
            )
            .await?;
            state.workspace_folder_id = Some(schema_folder_id);
            state.workspace_bundle_file_id = Some(fid);
            state.workspace_bundle_hash = Some(schema_hash);
            uploaded_schema = true;
        }

        // Upload encrypted privacy vault `vault/secrets.vault.enc` (lazy folder creation: ONLY if vault file exists!)
        let mut uploaded_vault = false;
        let vault_path = crate::vault::vault_file_path(repo_root);
        if vault_path.is_file() {
            set_drive_sync_progress(
                true,
                "sync",
                95,
                "同步加密設定（vault/secrets.vault.enc）…",
                "vault/secrets.vault.enc",
                done_steps,
                total_steps,
                None,
                None,
            );
            let vault_bytes = fs::read(&vault_path)
                .map_err(|e| format!("讀取加密設定失敗：{e}"))?;
            let vault_hash = crate::gdrive_sync::content_fingerprint(&vault_bytes);
            let vault_unchanged = state
                .vault_file_hash
                .as_deref()
                .map(|h| h == vault_hash)
                .unwrap_or(false);
            if !vault_unchanged {
                let vault_folder_id = drive_ensure_folder(
                    &client,
                    &token,
                    Some(&root_id),
                    "vault",
                    &mut folder_cache,
                    &format!("{root_name}/vault"),
                )
                .await?;
                let vfid = drive_upsert_bytes(
                    &client,
                    &token,
                    &vault_folder_id,
                    crate::vault::VAULT_FILE_NAME,
                    state.vault_file_id.as_deref(),
                    &vault_bytes,
                )
                .await?;
                state.vault_folder_id = Some(vault_folder_id);
                state.vault_file_id = Some(vfid);
                state.vault_file_hash = Some(vault_hash);
                uploaded_vault = true;
            }
        }

        state.remote_folder_name = root_name.clone();
        state.remote_folder_id_cache = folder_cache;
        if let Some(wfid) = wiki_folder_id_opt {
            state.wiki_folder_id = Some(wfid);
        }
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
            "已同步至 Google Drive「{root_name}/」：本機檔案 {uploaded_zdoc} 檔、客製化分頁 {uploaded_custom_tabs} 檔、對話歷史 {uploaded_history} 檔、wiki-doc {uploaded_wiki} 檔、模組 schema（{schema_items} 項）{}、加密設定{}。",
            if uploaded_schema {
                "已更新"
            } else {
                "無變動"
            },
            if !vault_path.is_file() {
                "未啟用（未建空夾）"
            } else if uploaded_vault {
                "已更新"
            } else {
                "無變動"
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

/// 合併「從 Drive 下載」與「上傳至 Drive」為單一「雙向智慧同步 Drive」
pub async fn run_bidirectional_google_drive_sync(
    repo_root: &Path,
    zdoc_root: &Path,
) -> Result<crate::mcp::McpSyncRunResult, GoogleAuthError> {
    // 1. 先從雲端安全合併下載（若雲端尚未建立資料夾，略過不報錯）
    let pull_msg = match run_unified_google_drive_restore(repo_root, zdoc_root).await {
        Ok(res) => format!("雲端下載：{}", res.message),
        Err(GoogleAuthError::ApiError(msg)) if msg.contains("找不到") => {
            "雲端首次同步（尚未建立遠端目錄，直接上傳本機資料）".to_string()
        }
        Err(e) => return Err(e),
    };

    // 2. 再將本機最新非原生骨架檔案、客製化分頁實體檔、AI 歷史與 wiki-doc 上傳至 Drive（零空資料夾）
    let push_res = run_unified_google_drive_sync(repo_root, zdoc_root, None).await?;
    Ok(crate::mcp::McpSyncRunResult {
        ok: true,
        target: "gdrive-bidirectional".to_string(),
        driver: "google_oauth_v3".to_string(),
        message: format!("雙向同步完成！\n• {pull_msg}\n• {}", push_res.message),
        conversation_id: None,
        output_preview: None,
        synced_at: Utc::now().to_rfc3339(),
    })
}

/// 從 Google Drive `nina-sui/` 一鍵還原至本機（附進度條）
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

    // 先取得該月時間區間並拉取現有 Google Calendar 事件，以便「原地更新 (PATCH) + 清除舊重複」而非每次 POST 重複建立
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
        "https://www.googleapis.com/calendar/v3/calendars/primary/events?singleEvents=true&orderBy=startTime&timeMin={}&timeMax={}&maxResults=250",
        percent_encode(&time_min),
        percent_encode(&time_max)
    );
    let fetch_remote_items = |c: reqwest::Client, tok: String, url: String| async move {
        let resp = c
            .get(&url)
            .bearer_auth(&tok)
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
        Ok(val
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default())
    };

    let existing_items = fetch_remote_items(client.clone(), token.clone(), list_url.clone()).await?;

    // 建立 `[nina-sui:<role>:<date>]` -> 遠端 event IDs 清單（用來原地 PATCH 並刪除歷史重複）
    let mut remote_tag_ids: HashMap<String, Vec<String>> = HashMap::new();
    for it in &existing_items {
        let rid = it.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
        let desc = it.get("description").and_then(|v| v.as_str()).unwrap_or("");
        if rid.is_empty() {
            continue;
        }
        if let Some(start_idx) = desc.find("[nina-sui:") {
            if let Some(end_off) = desc[start_idx..].find(']') {
                let tag = desc[start_idx..=start_idx + end_off].to_string();
                remote_tag_ids.entry(tag).or_default().push(rid.to_string());
            }
        }
    }

    // 1. Push pending local events to primary calendar (PATCH in-place for daily routine/work to avoid duplicates)
    let pending = crate::gcal::build_pending_calendar_sync(repo_root, Some(&month_str));
    let mut pushed_count = 0usize;
    let mut synced_dates: Vec<String> = Vec::new();
    for ev in &pending.pending_custom_events {
        let end_all_day = chrono::NaiveDate::parse_from_str(
            ev.end_date.as_deref().unwrap_or(&ev.date),
            "%Y-%m-%d",
        )
        .map(|d| (d + chrono::Duration::days(1)).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| ev.date.clone());
        let body = if ev.all_day {
            json!({
                "summary": ev.summary,
                "location": ev.location,
                "description": ev.description,
                "start": { "date": ev.date },
                "end": { "date": end_all_day }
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
        // 固定任務 = 藍色 (colorId "9")；工作清單 = 紅色 (colorId "11")
        let color_id: Option<&str> = match day_ev.category_id.as_str() {
            crate::gcal::CAT_NINA_ROUTINE => Some("9"),
            crate::gcal::CAT_NINA_WORK => Some("11"),
            _ => None,
        };
        let end_date = chrono::NaiveDate::parse_from_str(&day_ev.date, "%Y-%m-%d")
            .map(|d| (d + chrono::Duration::days(1)).format("%Y-%m-%d").to_string())
            .unwrap_or_else(|_| day_ev.date.clone());
        let mut body = json!({
            "summary": day_ev.summary,
            "description": day_ev.description,
            "start": { "date": day_ev.date },
            "end": { "date": end_date }
        });
        if let Some(cid) = color_id {
            body["colorId"] = json!(cid);
        }

        let tag_key = day_ev
            .description
            .lines()
            .next()
            .map(str::trim)
            .filter(|l| l.starts_with("[nina-sui:") && l.ends_with(']'))
            .map(ToString::to_string);

        let existing_rids = tag_key
            .as_ref()
            .and_then(|k| remote_tag_ids.get(k))
            .cloned()
            .unwrap_or_default();

        let ok = if let Some(first_rid) = existing_rids.first() {
            // 原地 PATCH 更新，避免重複產生多筆相同任務事件
            let patch_url = format!(
                "https://www.googleapis.com/calendar/v3/calendars/primary/events/{}",
                percent_encode(first_rid)
            );
            let patched = client
                .patch(&patch_url)
                .bearer_auth(&token)
                .json(&body)
                .send()
                .await
                .map(|r| r.status().is_success())
                .unwrap_or(false);
            // 順手清理過去殘留的同日重複遠端事件
            for dup_rid in existing_rids.iter().skip(1) {
                let del_url = format!(
                    "https://www.googleapis.com/calendar/v3/calendars/primary/events/{}",
                    percent_encode(dup_rid)
                );
                let _ = client.delete(&del_url).bearer_auth(&token).send().await;
            }
            patched
        } else {
            let url = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
            client
                .post(url)
                .bearer_auth(&token)
                .json(&body)
                .send()
                .await
                .map(|r| r.status().is_success())
                .unwrap_or(false)
        };
        if ok {
            pushed_count += 1;
            if !synced_dates.contains(&day_ev.date) {
                synced_dates.push(day_ev.date.clone());
            }
        }
    }

    // 2. Re-pull updated events from primary calendar for the target month (only if we pushed/patched)
    let final_items = if pushed_count > 0 {
        fetch_remote_items(client.clone(), token.clone(), list_url).await?
    } else {
        existing_items
    };

    let mut remote_events: Vec<crate::gcal::GCalEvent> = Vec::new();
    for it in &final_items {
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
        let description = it
            .get("description")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let mapped_cal_id = if description
            .as_deref()
            .map(|d| d.contains("[nina-sui:routine:"))
            .unwrap_or(false)
        {
            crate::gcal::CAT_NINA_ROUTINE.to_string()
        } else if description
            .as_deref()
            .map(|d| d.contains("[nina-sui:work:"))
            .unwrap_or(false)
        {
            crate::gcal::CAT_NINA_WORK.to_string()
        } else {
            "primary".to_string()
        };
        remote_events.push(crate::gcal::GCalEvent {
            id: format!("gcal-{}", rid),
            calendar_id: mapped_cal_id,
            summary,
            date,
            end_date,
            start_time,
            end_time,
            all_day,
            location: it.get("location").and_then(|v| v.as_str()).map(ToString::to_string),
            description,
            source: "gcal_plugin".to_string(),
            html_link: it.get("htmlLink").and_then(|v| v.as_str()).map(ToString::to_string),
            remote_event_id: Some(rid),
            synced: true,
        });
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleSlidesFileItem {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub web_view_link: String,
    pub modified_time: Option<String>,
    pub is_google_slides: bool,
}

/// 列出使用者 Google Drive 中所有可使用的簡報檔（Google 簡報 + .pptx）
pub async fn list_google_slides_files(
    repo_root: &Path,
    query: Option<&str>,
) -> Result<Vec<GoogleSlidesFileItem>, GoogleAuthError> {
    let token = require_google_access_token(repo_root, "drive").await?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 HTTP Client 失敗：{e}")))?;

    let mut q = "(mimeType='application/vnd.google-apps.presentation' or mimeType='application/vnd.openxmlformats-officedocument.presentationml.presentation') and trashed=false".to_string();
    if let Some(kw) = query.map(str::trim).filter(|s| !s.is_empty()) {
        let escaped = kw.replace('\'', "\\'");
        q.push_str(&format!(" and name contains '{escaped}'"));
    }

    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&orderBy=modifiedTime%20desc&pageSize=40&fields=files(id,name,mimeType,webViewLink,modifiedTime)",
        percent_encode(&q)
    );
    let resp = client
        .get(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| GoogleAuthError::ApiError(format!("查詢 Google 簡報清單失敗：{e}")))?;
    let st = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !st.is_success() {
        return Err(GoogleAuthError::ApiError(format!(
            "查詢 Google 簡報清單失敗（HTTP {st}）：{txt}"
        )));
    }
    let val: Value = serde_json::from_str(&txt).unwrap_or(json!({}));
    let mut out = Vec::new();
    if let Some(arr) = val.get("files").and_then(|v| v.as_array()) {
        for f in arr {
            let Some(id) = f.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
                continue;
            };
            let name = f
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("未命名簡報")
                .to_string();
            let mime = f
                .get("mimeType")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let link = f
                .get("webViewLink")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("https://docs.google.com/presentation/d/{id}/edit"));
            let modified = f
                .get("modifiedTime")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            out.push(GoogleSlidesFileItem {
                id: id.to_string(),
                name,
                is_google_slides: mime == "application/vnd.google-apps.presentation",
                mime_type: mime,
                web_view_link: link,
                modified_time: modified,
            });
        }
    }
    Ok(out)
}

/// 將本機 `.pptx` / `.odp` / `.ppt` 透過 Google Drive Multipart Upload 自動轉換為 Google 簡報並回傳 Presentation ID
async fn upload_local_presentation_as_google_slide(
    client: &reqwest::Client,
    token: &str,
    local_path: &Path,
    title: &str,
) -> Result<String, GoogleAuthError> {
    if !local_path.is_file() {
        return Err(GoogleAuthError::ApiError(format!(
            "找不到本機簡報檔案：{}",
            local_path.display()
        )));
    }
    let bytes = fs::read(local_path)
        .map_err(|e| GoogleAuthError::ApiError(format!("讀取本機簡報檔失敗：{e}")))?;
    let ext = local_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let src_mime = match ext.as_str() {
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "ppt" => "application/vnd.ms-powerpoint",
        _ => "application/octet-stream",
    };

    let boundary = "nina_sui_slides_convert_boundary";
    let meta = json!({
        "name": title,
        "mimeType": "application/vnd.google-apps.presentation"
    })
    .to_string();

    let mut body = Vec::with_capacity(bytes.len() + 512);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: {src_mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let resp = client
        .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id")
        .bearer_auth(token)
        .header(
            "Content-Type",
            format!("multipart/related; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| GoogleAuthError::ApiError(format!("上傳本機簡報轉為 Google 簡報失敗：{e}")))?;
    let st = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !st.is_success() {
        return Err(GoogleAuthError::ApiError(format!(
            "本機簡報轉換 Google 簡報失敗（HTTP {st}）：{txt}"
        )));
    }
    serde_json::from_str::<Value>(&txt)
        .ok()
        .and_then(|v| v.get("id").and_then(|x| x.as_str()).map(ToString::to_string))
        .ok_or_else(|| GoogleAuthError::ApiError("上傳轉換未回傳 Google 簡報 ID".to_string()))
}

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
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| GoogleAuthError::ApiError(format!("建立 HTTP Client 失敗：{e}")))?;

    let resolve_local_path = |raw: &str| -> Option<PathBuf> {
        let trimmed = raw.trim();
        let stripped = trimmed.strip_prefix("local:").unwrap_or(trimmed);
        if stripped.starts_with("http://") || stripped.starts_with("https://") {
            return None;
        }
        let p = PathBuf::from(stripped);
        if p.is_file() {
            Some(p)
        } else {
            None
        }
    };

    let is_update = req.mode.trim().eq_ignore_ascii_case("update_existing");
    let presentation_id = if is_update {
        let raw_target = req.target_slides_url.as_deref().unwrap_or("").trim();
        if let Some(local_fp) = resolve_local_path(raw_target) {
            upload_local_presentation_as_google_slide(&client, &token, &local_fp, &title).await?
        } else {
            crate::calendar::extract_google_slides_id(raw_target).ok_or_else(|| {
                GoogleAuthError::ApiError(
                    "更新模式必須選擇有效的 Google 簡報或本機 .pptx / .odp 檔案".to_string(),
                )
            })?
        }
    } else if let Some(local_tpl) = resolve_local_path(&cfg.template_url) {
        // 本機模板 (.pptx / .odp) → 自動上傳並轉換輸出為全新 Google 簡報！
        upload_local_presentation_as_google_slide(&client, &token, &local_tpl, &title).await?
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

    // 先透過 Gemini 依據「① 進度摘要 ＋ ② 補充指示」產出結構化投影片內容，再寫入 Google 簡報
    let extra_note = req
        .extra_instruction
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("（無額外補充指示，請精煉條列重點）");
    let gemini_prompt = format!(
        "你是專業簡報撰寫助手。請根據以下「區間進度摘要」與「補充指示」，\
         以繁體中文產出 1～3 頁精簡、適合直接放入 Google 簡報的投影片內容。\n\
         嚴格只回傳 JSON 陣列（不要加 markdown 圍欄或多餘文字），格式如下：\n\
         [{{\"title\":\"投影片標題\",\"body\":\"• 重點 1\\n• 重點 2\\n• 重點 3\"}}]\n\n\
         【簡報主題】{title}\n\
         【進度摘要（{} ~ {}）】\n{}\n\n\
         【補充指示】\n{extra_note}",
        report.start_date, report.end_date, report.markdown
    );

    let mut generated_slides: Vec<(String, String)> = Vec::new();
    if let Ok(gem_out) = call_gemini_chat_with_model(
        repo_root,
        None,
        &[("user".to_string(), gemini_prompt)],
        None,
        true,
        false,
        40,
    )
    .await
    {
        let raw_txt = gem_out.text.trim();
        let cleaned = raw_txt
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();
        if let Ok(arr) = serde_json::from_str::<Vec<Value>>(cleaned) {
            for item in arr.into_iter().take(6) {
                let stitle = item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&title)
                    .to_string();
                let sbody = item
                    .get("body")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string();
                if !sbody.is_empty() {
                    generated_slides.push((stitle, sbody));
                }
            }
        } else if !raw_txt.is_empty() {
            generated_slides.push((title.clone(), raw_txt.to_string()));
        }
    }

    if generated_slides.is_empty() {
        let fallback_body = if report.copy_text.trim().is_empty() {
            format!("區間 {} ~ {} 無工作項目紀錄。", report.start_date, report.end_date)
        } else {
            report.copy_text.clone()
        };
        generated_slides.push((title.clone(), fallback_body));
    }

    let base_ts = Utc::now().timestamp_millis();
    let mut requests: Vec<Value> = Vec::new();
    for (idx, (stitle, sbody)) in generated_slides.iter().enumerate() {
        let slide_id = format!("nina_slide_{base_ts}_{idx}");
        let title_box_id = format!("{slide_id}_title");
        let body_box_id = format!("{slide_id}_body");
        requests.push(json!({
            "createSlide": {
                "objectId": slide_id,
                "slideLayoutReference": { "predefinedLayout": "TITLE_AND_BODY" },
                "placeholderIdMappings": [
                    { "layoutPlaceholder": { "type": "TITLE", "index": 0 }, "objectId": title_box_id },
                    { "layoutPlaceholder": { "type": "BODY", "index": 0 }, "objectId": body_box_id }
                ]
            }
        }));
        requests.push(json!({ "insertText": { "objectId": title_box_id, "text": stitle } }));
        requests.push(json!({ "insertText": { "objectId": body_box_id, "text": sbody } }));
    }
    let batch = json!({ "requests": requests });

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
