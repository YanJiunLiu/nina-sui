use chrono::Utc;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::pbkdf2::{self, PBKDF2_HMAC_SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const VAULT_SCHEMA_VERSION: u32 = 1;
const VAULT_AAD: &[u8] = b"nina-sui-vault-v1";
#[cfg(not(test))]
const DEFAULT_PBKDF2_ITERATIONS: u32 = 600_000;
#[cfg(test)]
const DEFAULT_PBKDF2_ITERATIONS: u32 = 10_000;

pub const VAULT_FILE_NAME: &str = "secrets.vault.enc";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultEnvelope {
    pub version: u32,
    pub kdf: String,
    pub iterations: u32,
    pub cipher: String,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VaultGoogleOAuth {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub redirect_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VaultCustomSecret {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub secret: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VaultPayload {
    #[serde(default)]
    pub google_oauth: Option<VaultGoogleOAuth>,
    /// Raw JSON snapshots of local credential configs (encrypted at rest in vault)
    #[serde(default)]
    pub jira_config_json: Option<Value>,
    #[serde(default)]
    pub gitlab_config_json: Option<Value>,
    #[serde(default)]
    pub gemini_config_json: Option<Value>,
    #[serde(default)]
    pub remote_sources_json: Option<Value>,
    #[serde(default)]
    pub live_token: Option<String>,
    #[serde(default)]
    pub custom_secrets: Vec<VaultCustomSecret>,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VaultServiceSummary {
    pub has_google_oauth: bool,
    pub has_jira: bool,
    pub has_gitlab: bool,
    pub has_gemini_key: bool,
    pub remote_host_count: usize,
    pub has_live_token: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatusPublic {
    pub initialized: bool,
    pub unlocked: bool,
    pub vault_file_path: String,
    pub updated_at: Option<String>,
    pub service_summary: Option<VaultServiceSummary>,
    pub custom_secrets_count: usize,
    pub custom_secrets: Vec<VaultCustomSecret>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultInitRequest {
    pub passphrase: String,
    #[serde(default = "default_true")]
    pub import_existing: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultUnlockRequest {
    pub passphrase: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultChangePassphraseRequest {
    pub current_passphrase: String,
    pub new_passphrase: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCustomSecretRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub label: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub secret: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub note: String,
}

fn default_true() -> bool {
    true
}

struct UnlockedVaultSession {
    passphrase: String,
    payload: VaultPayload,
}

static UNLOCKED_SESSIONS: OnceLock<Mutex<HashMap<PathBuf, UnlockedVaultSession>>> = OnceLock::new();

fn sessions_map() -> &'static Mutex<HashMap<PathBuf, UnlockedVaultSession>> {
    UNLOCKED_SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn canonical_key(repo_root: &Path) -> PathBuf {
    repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf())
}

pub fn vault_file_path(repo_root: &Path) -> PathBuf {
    crate::settings::unified_vault_dir(repo_root).join(VAULT_FILE_NAME)
}

/* =========================================================
   Zero-Dep Standard Base64 + AES-256-GCM + PBKDF2-HMAC-SHA256
   ========================================================= */

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn b64_decode(raw: &str) -> Result<Vec<u8>, String> {
    let bytes: Vec<u8> = raw.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if bytes.len() % 4 != 0 {
        return Err("Base64 長度不正確".to_string());
    }
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let v0 = b64_val(chunk[0]).ok_or_else(|| "無效 Base64 字元".to_string())?;
        let v1 = b64_val(chunk[1]).ok_or_else(|| "無效 Base64 字元".to_string())?;
        out.push((v0 << 2) | (v1 >> 4));
        if chunk[2] != b'=' {
            let v2 = b64_val(chunk[2]).ok_or_else(|| "無效 Base64 字元".to_string())?;
            out.push((v1 << 4) | (v2 >> 2));
            if chunk[3] != b'=' {
                let v3 = b64_val(chunk[3]).ok_or_else(|| "無效 Base64 字元".to_string())?;
                out.push((v2 << 6) | v3);
            }
        }
    }
    Ok(out)
}

pub fn encrypt_vault_payload(
    passphrase: &str,
    payload: &VaultPayload,
) -> Result<EncryptedVaultEnvelope, String> {
    if passphrase.len() < 4 {
        return Err("主密碼長度至少需要 4 個字元".to_string());
    }
    let rng = SystemRandom::new();
    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    rng.fill(&mut salt)
        .map_err(|_| "產生加密隨機 Salt 失敗".to_string())?;
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "產生加密隨機 Nonce 失敗".to_string())?;

    let mut key_bytes = [0u8; 32];
    pbkdf2::derive(
        PBKDF2_HMAC_SHA256,
        NonZeroU32::new(DEFAULT_PBKDF2_ITERATIONS).unwrap(),
        &salt,
        passphrase.as_bytes(),
        &mut key_bytes,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "初始化 AES-256-GCM 金鑰失敗".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    let mut plaintext = serde_json::to_vec(payload)
        .map_err(|e| format!("序列化保險箱資料失敗：{e}"))?;
    key.seal_in_place_append_tag(nonce, Aad::from(VAULT_AAD), &mut plaintext)
        .map_err(|_| "AES-256-GCM 加密失敗".to_string())?;

    Ok(EncryptedVaultEnvelope {
        version: VAULT_SCHEMA_VERSION,
        kdf: "PBKDF2-HMAC-SHA256".to_string(),
        iterations: DEFAULT_PBKDF2_ITERATIONS,
        cipher: "AES-256-GCM".to_string(),
        salt_b64: b64_encode(&salt),
        nonce_b64: b64_encode(&nonce_bytes),
        ciphertext_b64: b64_encode(&plaintext),
        updated_at: Utc::now().to_rfc3339(),
    })
}

pub fn decrypt_vault_payload(
    passphrase: &str,
    envelope: &EncryptedVaultEnvelope,
) -> Result<VaultPayload, String> {
    if envelope.version != VAULT_SCHEMA_VERSION {
        return Err(format!("不支援的保險箱版本：v{}", envelope.version));
    }
    let salt = b64_decode(&envelope.salt_b64)?;
    let nonce_vec = b64_decode(&envelope.nonce_b64)?;
    let mut ciphertext = b64_decode(&envelope.ciphertext_b64)?;
    if nonce_vec.len() != 12 {
        return Err("保險箱 Nonce 格式異常".to_string());
    }
    let mut nonce_arr = [0u8; 12];
    nonce_arr.copy_from_slice(&nonce_vec);

    let iters = NonZeroU32::new(envelope.iterations.max(10_000))
        .ok_or_else(|| "無效的 KDF 迭代次數".to_string())?;
    let mut key_bytes = [0u8; 32];
    pbkdf2::derive(
        PBKDF2_HMAC_SHA256,
        iters,
        &salt,
        passphrase.as_bytes(),
        &mut key_bytes,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "初始化 AES-256-GCM 解密金鑰失敗".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_arr);

    let plaintext = key
        .open_in_place(nonce, Aad::from(VAULT_AAD), &mut ciphertext)
        .map_err(|_| "主密碼錯誤或保險箱檔案已遭竄改".to_string())?;

    serde_json::from_slice::<VaultPayload>(plaintext)
        .map_err(|e| format!("解析解密後保險箱內容失敗：{e}"))
}

fn read_envelope(repo_root: &Path) -> Result<Option<EncryptedVaultEnvelope>, String> {
    let path = vault_file_path(repo_root);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("讀取加密保險箱失敗：{e}"))?;
    let env: EncryptedVaultEnvelope =
        serde_json::from_str(&raw).map_err(|e| format!("解析保險箱外殼失敗：{e}"))?;
    Ok(Some(env))
}

fn write_envelope(repo_root: &Path, env: &EncryptedVaultEnvelope) -> Result<(), String> {
    let path = vault_file_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立 vault 目錄失敗：{e}"))?;
    }
    let raw = serde_json::to_string_pretty(env)
        .map_err(|e| format!("序列化保險箱外殼失敗：{e}"))?;
    fs::write(&path, raw).map_err(|e| format!("寫入加密保險箱失敗：{e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn read_json_if_exists(path: &Path) -> Option<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
}

fn summarize_payload(payload: &VaultPayload) -> VaultServiceSummary {
    let has_google_oauth = payload
        .google_oauth
        .as_ref()
        .map(|g| !g.client_id.trim().is_empty())
        .unwrap_or(false);
    let has_jira = payload
        .jira_config_json
        .as_ref()
        .and_then(|v| v.get("apiToken").or_else(|| v.get("api_token")))
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_gitlab = payload
        .gitlab_config_json
        .as_ref()
        .and_then(|v| v.get("token"))
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_gemini_key = payload
        .gemini_config_json
        .as_ref()
        .and_then(|v| v.get("apiKey").or_else(|| v.get("api_key")))
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let remote_host_count = payload
        .remote_sources_json
        .as_ref()
        .and_then(|v| v.get("sources"))
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let has_live_token = payload
        .live_token
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    VaultServiceSummary {
        has_google_oauth,
        has_jira,
        has_gitlab,
        has_gemini_key,
        remote_host_count,
        has_live_token,
    }
}

/// 擷取本機現有所有敏感憑證並合併進 `VaultPayload`
fn collect_local_credentials_into(repo_root: &Path, payload: &mut VaultPayload) {
    let state_dir = repo_root.join(".nina-sui");

    let gstore = crate::google_auth::load_secret_store(repo_root);
    if !gstore.client_id.trim().is_empty() {
        payload.google_oauth = Some(VaultGoogleOAuth {
            client_id: gstore.client_id,
            client_secret: gstore.client_secret,
            project_id: gstore.project_id,
            redirect_uri: Some(gstore.redirect_uri),
        });
    }

    if let Some(j) = read_json_if_exists(&state_dir.join("jira_config.json")) {
        payload.jira_config_json = Some(j);
    }
    if let Some(gl) = read_json_if_exists(&state_dir.join("gitlab_config.json")) {
        payload.gitlab_config_json = Some(gl);
    }
    if let Some(gem) = read_json_if_exists(&state_dir.join("calendar_gemini.json")) {
        payload.gemini_config_json = Some(gem);
    }
    if let Some(rem) = read_json_if_exists(&state_dir.join("remote-sources.json")) {
        payload.remote_sources_json = Some(rem);
    }
    if let Ok(tok) = fs::read_to_string(state_dir.join("live_token")) {
        let trimmed = tok.trim().to_string();
        if !trimmed.is_empty() {
            payload.live_token = Some(trimmed);
        }
    }
    payload.updated_at = Utc::now().to_rfc3339();
}

/// 解鎖後將加密保險箱內的服務憑證安全投影至本機執行期檔案，讓 Jira/GitLab/Google/SSH 即刻無縫生效
fn project_vault_to_local_runtime(repo_root: &Path, payload: &VaultPayload) {
    let state_dir = repo_root.join(".nina-sui");
    let _ = fs::create_dir_all(&state_dir);

    if let Some(ref g) = payload.google_oauth {
        if !g.client_id.trim().is_empty() {
            let mut cur = crate::google_auth::load_secret_store(repo_root);
            cur.client_id = g.client_id.clone();
            if g.client_secret.is_some() {
                cur.client_secret = g.client_secret.clone();
            }
            if g.project_id.is_some() {
                cur.project_id = g.project_id.clone();
            }
            if let Some(ref ru) = g.redirect_uri {
                if !ru.trim().is_empty() {
                    cur.redirect_uri = ru.clone();
                }
            }
            let _ = crate::google_auth::save_secret_store(repo_root, &cur);
        }
    }

    let write_protected_json = |fname: &str, val: &Value| {
        let p = state_dir.join(fname);
        if let Ok(raw) = serde_json::to_string_pretty(val) {
            let _ = fs::write(&p, raw);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o600));
            }
        }
    };

    if let Some(ref j) = payload.jira_config_json {
        write_protected_json("jira_config.json", j);
    }
    if let Some(ref gl) = payload.gitlab_config_json {
        write_protected_json("gitlab_config.json", gl);
    }
    if let Some(ref gem) = payload.gemini_config_json {
        write_protected_json("calendar_gemini.json", gem);
    }
    if let Some(ref rem) = payload.remote_sources_json {
        write_protected_json("remote-sources.json", rem);
    }
    if let Some(ref tok) = payload.live_token {
        if !tok.trim().is_empty() {
            let p = state_dir.join("live_token");
            let _ = fs::write(&p, format!("{}\n", tok.trim()));
        }
    }
}

fn try_env_auto_unlock(repo_root: &Path) {
    #[cfg(test)]
    {
        let _ = repo_root;
        return;
    }
    #[cfg(not(test))]
    {
        let key = canonical_key(repo_root);
        if sessions_map().lock().unwrap().contains_key(&key) {
            return;
        }
        let Ok(pass) = std::env::var("NINA_VAULT_PASSPHRASE") else {
            return;
        };
        if pass.trim().is_empty() {
            return;
        }
        let _ = unlock_vault(repo_root, pass.trim());
    }
}

pub fn get_vault_status(repo_root: &Path) -> VaultStatusPublic {
    try_env_auto_unlock(repo_root);
    let path = vault_file_path(repo_root);
    let env_opt = read_envelope(repo_root).ok().flatten();
    let initialized = env_opt.is_some();
    let updated_at = env_opt.map(|e| e.updated_at);
    let key = canonical_key(repo_root);
    let map = sessions_map().lock().unwrap();
    if let Some(sess) = map.get(&key) {
        VaultStatusPublic {
            initialized: true,
            unlocked: true,
            vault_file_path: path.to_string_lossy().to_string(),
            updated_at: Some(sess.payload.updated_at.clone()).or(updated_at),
            service_summary: Some(summarize_payload(&sess.payload)),
            custom_secrets_count: sess.payload.custom_secrets.len(),
            custom_secrets: sess.payload.custom_secrets.clone(),
        }
    } else {
        VaultStatusPublic {
            initialized,
            unlocked: false,
            vault_file_path: path.to_string_lossy().to_string(),
            updated_at,
            service_summary: None,
            custom_secrets_count: 0,
            custom_secrets: Vec::new(),
        }
    }
}

pub fn init_vault(
    repo_root: &Path,
    req: VaultInitRequest,
) -> Result<VaultStatusPublic, String> {
    let pass = req.passphrase.trim();
    if pass.len() < 4 {
        return Err("主密碼長度至少需要 4 個字元".to_string());
    }
    let mut payload = VaultPayload {
        updated_at: Utc::now().to_rfc3339(),
        ..Default::default()
    };
    if req.import_existing {
        collect_local_credentials_into(repo_root, &mut payload);
    }
    let env = encrypt_vault_payload(pass, &payload)?;
    write_envelope(repo_root, &env)?;

    let key = canonical_key(repo_root);
    sessions_map().lock().unwrap().insert(
        key,
        UnlockedVaultSession {
            passphrase: pass.to_string(),
            payload,
        },
    );
    Ok(get_vault_status(repo_root))
}

pub fn unlock_vault(repo_root: &Path, passphrase: &str) -> Result<VaultStatusPublic, String> {
    let env = read_envelope(repo_root)?
        .ok_or_else(|| "尚未建立加密保險箱，請先設定主密碼建立".to_string())?;
    let payload = decrypt_vault_payload(passphrase.trim(), &env)?;
    project_vault_to_local_runtime(repo_root, &payload);

    let key = canonical_key(repo_root);
    sessions_map().lock().unwrap().insert(
        key,
        UnlockedVaultSession {
            passphrase: passphrase.trim().to_string(),
            payload,
        },
    );
    Ok(get_vault_status(repo_root))
}

pub fn lock_vault(repo_root: &Path) -> VaultStatusPublic {
    let key = canonical_key(repo_root);
    sessions_map().lock().unwrap().remove(&key);
    get_vault_status(repo_root)
}

pub fn change_vault_passphrase(
    repo_root: &Path,
    req: VaultChangePassphraseRequest,
) -> Result<VaultStatusPublic, String> {
    let new_pass = req.new_passphrase.trim();
    if new_pass.len() < 4 {
        return Err("新主密碼長度至少需要 4 個字元".to_string());
    }
    let env = read_envelope(repo_root)?
        .ok_or_else(|| "尚未建立加密保險箱".to_string())?;
    let mut payload = decrypt_vault_payload(req.current_passphrase.trim(), &env)?;
    payload.updated_at = Utc::now().to_rfc3339();
    let next_env = encrypt_vault_payload(new_pass, &payload)?;
    write_envelope(repo_root, &next_env)?;

    let key = canonical_key(repo_root);
    sessions_map().lock().unwrap().insert(
        key,
        UnlockedVaultSession {
            passphrase: new_pass.to_string(),
            payload,
        },
    );
    Ok(get_vault_status(repo_root))
}

/// 當保險箱處於解鎖狀態時，自動將本機最新憑證重新加密寫回 `secrets.vault.enc`
pub fn sync_from_local_if_unlocked(repo_root: &Path) -> Result<bool, String> {
    let key = canonical_key(repo_root);
    let mut map = sessions_map().lock().unwrap();
    let Some(sess) = map.get_mut(&key) else {
        return Ok(false);
    };
    collect_local_credentials_into(repo_root, &mut sess.payload);
    let env = encrypt_vault_payload(&sess.passphrase, &sess.payload)?;
    write_envelope(repo_root, &env)?;
    Ok(true)
}

pub fn import_local_into_unlocked_vault(repo_root: &Path) -> Result<VaultStatusPublic, String> {
    let synced = sync_from_local_if_unlocked(repo_root)?;
    if !synced {
        return Err("請先輸入主密碼解鎖保險箱再匯入本機憑證".to_string());
    }
    Ok(get_vault_status(repo_root))
}

pub fn upsert_custom_secret(
    repo_root: &Path,
    req: UpsertCustomSecretRequest,
) -> Result<VaultStatusPublic, String> {
    let label = req.label.trim().to_string();
    if label.is_empty() {
        return Err("請輸入項目名稱".to_string());
    }
    let key = canonical_key(repo_root);
    let mut map = sessions_map().lock().unwrap();
    let sess = map
        .get_mut(&key)
        .ok_or_else(|| "保險箱已鎖定，請先輸入主密碼解鎖".to_string())?;

    let now = Utc::now().to_rfc3339();
    let target_id = req
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("sec-{}", Utc::now().timestamp_millis()));

    let item = VaultCustomSecret {
        id: target_id.clone(),
        label,
        username: req.username.trim().to_string(),
        secret: req.secret,
        url: req.url.trim().to_string(),
        note: req.note.trim().to_string(),
        updated_at: now,
    };

    if let Some(existing) = sess
        .payload
        .custom_secrets
        .iter_mut()
        .find(|c| c.id == target_id)
    {
        *existing = item;
    } else {
        sess.payload.custom_secrets.push(item);
    }
    sess.payload.updated_at = Utc::now().to_rfc3339();
    let env = encrypt_vault_payload(&sess.passphrase, &sess.payload)?;
    write_envelope(repo_root, &env)?;
    drop(map);
    Ok(get_vault_status(repo_root))
}

pub fn delete_custom_secret(repo_root: &Path, id: &str) -> Result<VaultStatusPublic, String> {
    let key = canonical_key(repo_root);
    let mut map = sessions_map().lock().unwrap();
    let sess = map
        .get_mut(&key)
        .ok_or_else(|| "保險箱已鎖定，請先輸入主密碼解鎖".to_string())?;
    let before = sess.payload.custom_secrets.len();
    sess.payload.custom_secrets.retain(|c| c.id != id);
    if sess.payload.custom_secrets.len() == before {
        return Err(format!("找不到自訂金鑰：{id}"));
    }
    sess.payload.updated_at = Utc::now().to_rfc3339();
    let env = encrypt_vault_payload(&sess.passphrase, &sess.payload)?;
    write_envelope(repo_root, &env)?;
    drop(map);
    Ok(get_vault_status(repo_root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn vault_aes256_gcm_encrypt_decrypt_tamper_and_wrong_passphrase() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // Prepare mock local Jira & GitLab credentials
        fs::create_dir_all(root.join(".nina-sui")).unwrap();
        fs::write(
            root.join(".nina-sui/jira_config.json"),
            r#"{"baseUrl":"https://jira.local","email":"yan@local","apiToken":"SECRET-JIRA-PAT"}"#,
        )
        .unwrap();
        fs::write(
            root.join(".nina-sui/gitlab_config.json"),
            r#"{"baseUrl":"https://gitlab.local","token":"glpat-SUPER-SECRET"}"#,
        )
        .unwrap();

        // 1. Initialize encrypted vault and import existing credentials
        let st = init_vault(
            root,
            VaultInitRequest {
                passphrase: "my-strong-master-pass".to_string(),
                import_existing: true,
            },
        )
        .unwrap();
        assert!(st.initialized);
        assert!(st.unlocked);
        let sum = st.service_summary.unwrap();
        assert!(sum.has_jira);
        assert!(sum.has_gitlab);

        // Verify plaintext secrets do NOT appear anywhere in secrets.vault.enc!
        let enc_raw = fs::read_to_string(vault_file_path(root)).unwrap();
        assert!(!enc_raw.contains("SECRET-JIRA-PAT"));
        assert!(!enc_raw.contains("glpat-SUPER-SECRET"));
        assert!(enc_raw.contains("AES-256-GCM"));

        // 2. Add custom secret, lock, then verify wrong passphrase fails
        let st2 = upsert_custom_secret(
            root,
            UpsertCustomSecretRequest {
                id: None,
                label: "Test Server Root".to_string(),
                username: "root".to_string(),
                secret: "p@ssw0rd!".to_string(),
                url: "ssh://10.10.1.2".to_string(),
                note: "Lab box".to_string(),
            },
        )
        .unwrap();
        assert_eq!(st2.custom_secrets_count, 1);

        let locked = lock_vault(root);
        assert!(locked.initialized);
        assert!(!locked.unlocked);
        assert!(locked.custom_secrets.is_empty());

        assert!(unlock_vault(root, "wrong-password").is_err());

        // 3. Delete plaintext configs, unlock with right passphrase => restored cleanly!
        let _ = fs::remove_file(root.join(".nina-sui/jira_config.json"));
        let _ = fs::remove_file(root.join(".nina-sui/gitlab_config.json"));
        let unlocked = unlock_vault(root, "my-strong-master-pass").unwrap();
        assert!(unlocked.unlocked);
        assert_eq!(unlocked.custom_secrets.len(), 1);
        assert_eq!(unlocked.custom_secrets[0].secret, "p@ssw0rd!");
        assert!(fs::read_to_string(root.join(".nina-sui/jira_config.json"))
            .unwrap()
            .contains("SECRET-JIRA-PAT"));

        // 4. Tampering with ciphertext must fail AEAD authentication
        let mut env: EncryptedVaultEnvelope = serde_json::from_str(&enc_raw).unwrap();
        let mut ct = b64_decode(&env.ciphertext_b64).unwrap();
        ct[0] ^= 0xff;
        env.ciphertext_b64 = b64_encode(&ct);
        assert!(decrypt_vault_payload("my-strong-master-pass", &env).is_err());
    }
}
