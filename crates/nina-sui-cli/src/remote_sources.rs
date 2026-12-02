use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::process::Command;

use crate::settings::FolderGroup;
use crate::static_store::{
    detect_file_type, percent_encode, OutlineChapter, OutlineSubChapter, StaticFileResponse,
    StaticSearchHit, StaticTreeNode,
};

const CACHE_TTL_SECS: u64 = 60;
const SSH_CMD_TIMEOUT_SECS: u64 = 18;
const MAX_REMOTE_FILE_BYTES: usize = 25 * 1024 * 1024; // 25 MB
const MAX_REMOTE_ENTRIES: usize = 400;

/// 持久化儲存於 `.nina-sui/remote-sources.json` 的 SSH 遠端知識目錄設定
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSourceConfig {
    pub id: String,
    pub name: String,
    /// 遠端主機 IP、網域或 `~/.ssh/config` Host 別名
    pub host: String,
    /// SSH 連接埠（預設 22）
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    /// SSH 登入帳號（選填；留空時由本機 `~/.ssh/config` 或系統預設帳號決定）
    #[serde(default)]
    pub username: Option<String>,
    /// 遠端電腦上的知識目錄路徑（如 `~/.gemini/antigravity/zdoc` 或 `/srv/docs`）
    pub remote_path: String,
    /// 私鑰路徑（選填，如 `~/.ssh/id_ed25519`；留空自動使用 ssh-agent 與預設金鑰）
    #[serde(default)]
    pub identity_file: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

fn default_ssh_port() -> u16 {
    22
}

fn default_true() -> bool {
    true
}

/// 回傳給前端的 SSH 遠端來源狀態 DTO
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSourcePublic {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub kind_label: String,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub remote_path: String,
    pub identity_file: Option<String>,
    pub endpoint_display: String,
    pub enabled: bool,
    pub connected: bool,
    pub file_count: usize,
    pub last_synced_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 前端新增／更新／測試 SSH 連線的請求格式
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSourceInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    #[serde(default)]
    pub username: Option<String>,
    pub remote_path: String,
    #[serde(default)]
    pub identity_file: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteConnectionTestResult {
    pub ok: bool,
    pub kind: String,
    pub message: String,
    pub file_count: usize,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RemoteSourcesFile {
    #[serde(default)]
    sources: Vec<RemoteSourceConfig>,
}

#[derive(Debug, Clone)]
struct CachedSourceTree {
    root_node: StaticTreeNode,
    file_count: usize,
    fetched_at: Instant,
    fetched_at_iso: String,
    last_error: Option<String>,
    connected: bool,
}

#[derive(Debug, Clone)]
pub struct RemoteTreeBundle {
    pub groups: Vec<FolderGroup>,
    pub roots: Vec<StaticTreeNode>,
    pub sources: Vec<RemoteSourcePublic>,
    pub total_files: usize,
}

pub struct RemoteSourceManager {
    repo_root: PathBuf,
    ssh_binary: PathBuf,
    cache: RwLock<HashMap<String, CachedSourceTree>>,
}

impl RemoteSourceManager {
    pub fn new(repo_root: PathBuf) -> Arc<Self> {
        let ssh_bin = std::env::var("NINA_SUI_SSH_BIN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("ssh"));
        Self::with_ssh_binary(repo_root, ssh_bin)
    }

    pub fn with_ssh_binary(repo_root: PathBuf, ssh_binary: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            repo_root,
            ssh_binary,
            cache: RwLock::new(HashMap::new()),
        })
    }

    pub fn config_path(&self) -> PathBuf {
        self.repo_root.join(".nina-sui").join("remote-sources.json")
    }

    pub fn load_configs(&self) -> Vec<RemoteSourceConfig> {
        let path = self.config_path();
        if !path.is_file() {
            return Vec::new();
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            return Vec::new();
        };
        if let Ok(parsed) = serde_json::from_str::<RemoteSourcesFile>(&raw) {
            return parsed.sources;
        }
        // 若檔案內含舊版非 SSH 格式項目，逐筆容錯解析只保留合法 SSH 設定
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return Vec::new();
        };
        val.get("sources")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| serde_json::from_value::<RemoteSourceConfig>(item.clone()).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn save_configs(&self, sources: &[RemoteSourceConfig]) -> Result<(), String> {
        let path = self.config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("無法建立設定目錄：{e}"))?;
        }
        let payload = RemoteSourcesFile {
            sources: sources.to_vec(),
        };
        let json = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("序列化 SSH 遠端設定失敗：{e}"))?;
        fs::write(path, json).map_err(|e| format!("寫入 SSH 遠端設定失敗：{e}"))
    }

    pub fn list_public(&self) -> Vec<RemoteSourcePublic> {
        let configs = self.load_configs();
        let cache_guard = self.cache.read().unwrap();
        configs
            .iter()
            .map(|cfg| to_public_dto(cfg, cache_guard.get(&cfg.id)))
            .collect()
    }

    pub fn add_source(&self, input: RemoteSourceInput) -> Result<RemoteSourcePublic, String> {
        let mut configs = self.load_configs();
        let cfg = build_config_from_input(input, None, &configs)?;
        let public = to_public_dto(&cfg, None);
        configs.push(cfg);
        self.save_configs(&configs)?;
        Ok(public)
    }

    pub fn update_source(
        &self,
        id: &str,
        input: RemoteSourceInput,
    ) -> Result<RemoteSourcePublic, String> {
        let mut configs = self.load_configs();
        let idx = configs
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| format!("找不到 SSH 遠端來源：{id}"))?;
        let existing = configs[idx].clone();
        let updated = build_config_from_input(input, Some(&existing), &configs)?;
        configs[idx] = updated.clone();
        self.save_configs(&configs)?;
        self.cache.write().unwrap().remove(id);
        Ok(to_public_dto(&updated, None))
    }

    pub fn delete_source(&self, id: &str) -> Result<bool, String> {
        let mut configs = self.load_configs();
        let before = configs.len();
        configs.retain(|c| c.id != id);
        let removed = configs.len() != before;
        if removed {
            self.save_configs(&configs)?;
            self.cache.write().unwrap().remove(id);
        }
        Ok(removed)
    }

    pub async fn test_connection(&self, input: RemoteSourceInput) -> RemoteConnectionTestResult {
        let configs = self.load_configs();
        let existing = input
            .id
            .as_deref()
            .and_then(|id| configs.iter().find(|c| c.id == id));

        let cfg = match build_config_from_input(input, existing, &configs) {
            Ok(c) => c,
            Err(err) => {
                return RemoteConnectionTestResult {
                    ok: false,
                    kind: "ssh".to_string(),
                    message: err,
                    file_count: 0,
                    latency_ms: 0,
                };
            }
        };

        let start = Instant::now();
        match fetch_ssh_tree(&self.ssh_binary, &self.repo_root, &cfg).await {
            Ok((_node, count)) => RemoteConnectionTestResult {
                ok: true,
                kind: "ssh".to_string(),
                message: format!("SSH 連線成功！於遠端目錄共偵測到 {count} 個檔案"),
                file_count: count,
                latency_ms: start.elapsed().as_millis() as u64,
            },
            Err(err) => RemoteConnectionTestResult {
                ok: false,
                kind: "ssh".to_string(),
                message: err,
                file_count: 0,
                latency_ms: start.elapsed().as_millis() as u64,
            },
        }
    }

    pub async fn refresh_source(&self, id: &str) -> Result<RemoteSourcePublic, String> {
        let configs = self.load_configs();
        let cfg = configs
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("找不到 SSH 遠端來源：{id}"))?;

        let cached = self.fetch_and_store_cache(&cfg).await;
        Ok(to_public_dto(&cfg, Some(&cached)))
    }

    /// 並行透過 SSH 拉取所有已啟用遠端主機的知識目錄（含 60 秒記憶體快取）
    pub async fn fetch_tree_bundle(&self, force_refresh: bool) -> RemoteTreeBundle {
        let configs = self.load_configs();
        let mut to_fetch = Vec::new();
        {
            let guard = self.cache.read().unwrap();
            for cfg in &configs {
                if !cfg.enabled {
                    continue;
                }
                let stale = match guard.get(&cfg.id) {
                    Some(c) if !force_refresh => {
                        c.fetched_at.elapsed() >= Duration::from_secs(CACHE_TTL_SECS)
                    }
                    _ => true,
                };
                if stale {
                    to_fetch.push(cfg.clone());
                }
            }
        }

        let mut join_set = tokio::task::JoinSet::new();
        for cfg in to_fetch {
            let ssh_bin = self.ssh_binary.clone();
            let repo_root = self.repo_root.clone();
            join_set.spawn(async move {
                let res = fetch_ssh_tree(&ssh_bin, &repo_root, &cfg).await;
                (cfg, res)
            });
        }

        while let Some(joined) = join_set.join_next().await {
            if let Ok((cfg, res)) = joined {
                let entry = match res {
                    Ok((node, file_count)) => CachedSourceTree {
                        root_node: node,
                        file_count,
                        fetched_at: Instant::now(),
                        fetched_at_iso: Utc::now().to_rfc3339(),
                        last_error: None,
                        connected: true,
                    },
                    Err(err) => CachedSourceTree {
                        root_node: empty_error_root_node(&cfg, &err),
                        file_count: 0,
                        fetched_at: Instant::now(),
                        fetched_at_iso: Utc::now().to_rfc3339(),
                        last_error: Some(err),
                        connected: false,
                    },
                };
                self.cache.write().unwrap().insert(cfg.id.clone(), entry);
            }
        }

        let guard = self.cache.read().unwrap();
        let mut groups = Vec::new();
        let mut roots = Vec::new();
        let mut sources = Vec::new();
        let mut total_files = 0usize;

        for (idx, cfg) in configs.iter().enumerate() {
            let cached = guard.get(&cfg.id);
            sources.push(to_public_dto(cfg, cached));
            if !cfg.enabled {
                continue;
            }
            let group_id = format!("remote/{}", cfg.id);
            groups.push(FolderGroup {
                id: group_id,
                name: cfg.name.clone(),
                icon: "SSH".to_string(),
                color: "#0f766e".to_string(),
                order: 200 + idx,
            });
            if let Some(c) = cached {
                total_files += c.file_count;
                roots.push(c.root_node.clone());
            }
        }

        RemoteTreeBundle {
            groups,
            roots,
            sources,
            total_files,
        }
    }

    /// 將已連線的 SSH 遠端目錄轉為書本目錄章節
    pub async fn build_outline_chapters(
        &self,
        start_chapter_number: usize,
    ) -> (Vec<FolderGroup>, Vec<OutlineChapter>) {
        let bundle = self.fetch_tree_bundle(false).await;
        let mut chapters = Vec::new();

        for (idx, root) in bundle.roots.iter().enumerate() {
            let chapter_num = start_chapter_number + idx;
            let mut sub_chapters = Vec::new();
            for (sub_idx, child) in root.children.iter().enumerate() {
                if child.kind == "folder" {
                    sub_chapters.push(OutlineSubChapter {
                        number: format!("{chapter_num}.{}", sub_idx + 1),
                        id: child.path.clone(),
                        title: child.name.clone(),
                        path: child.path.clone(),
                        kind: "folder".to_string(),
                        file_type: None,
                        summary: format!(
                            "SSH 遠端目錄「{}」包含 {} 個檔案，可於左側展開瀏覽。",
                            child.name, child.file_count
                        ),
                        key_points: vec![format!(
                            "遠端主機：{}",
                            root.physical_path.as_deref().unwrap_or("SSH")
                        )],
                        word_count: 0,
                        modified_at: child.modified_at.clone(),
                    });
                } else {
                    sub_chapters.push(OutlineSubChapter {
                        number: format!("{chapter_num}.{}", sub_idx + 1),
                        id: child.path.clone(),
                        title: child.name.clone(),
                        path: child.path.clone(),
                        kind: "file".to_string(),
                        file_type: child.file_type.clone(),
                        summary: format!(
                            "透過 SSH 連線自遠端主機讀取（{}）。",
                            root.physical_path.as_deref().unwrap_or("SSH")
                        ),
                        key_points: vec![format!("遠端路徑：{}", child.path)],
                        word_count: 0,
                        modified_at: child.modified_at.clone(),
                    });
                }
            }

            let group_id = root
                .group_id
                .clone()
                .unwrap_or_else(|| format!("remote/{}", root.id));
            let group_name = root.group_name.clone().unwrap_or_else(|| root.name.clone());

            chapters.push(OutlineChapter {
                chapter_number: chapter_num,
                id: root.id.clone(),
                title: root.name.clone(),
                folder_path: root.path.clone(),
                source: "remote".to_string(),
                group_id,
                group_name,
                group_color: "#0f766e".to_string(),
                group_icon: "SSH".to_string(),
                overview: format!(
                    "透過 SSH 掛載的遠端電腦知識目錄（{}），共 {} 個檔案。",
                    root.physical_path.as_deref().unwrap_or("SSH 遠端主機"),
                    root.file_count
                ),
                item_count: sub_chapters.len(),
                sub_chapters,
            });
        }

        (bundle.groups, chapters)
    }

    /// 在已快取的 SSH 遠端目錄樹中搜尋檔名與路徑
    pub fn search_cached(&self, query: &str, limit: usize) -> Vec<StaticSearchHit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }
        let guard = self.cache.read().unwrap();
        let mut hits = Vec::new();
        for cached in guard.values() {
            let group_id = cached
                .root_node
                .group_id
                .clone()
                .unwrap_or_else(|| "remote".to_string());
            let group_name = cached
                .root_node
                .group_name
                .clone()
                .unwrap_or_else(|| cached.root_node.name.clone());
            collect_tree_search_hits(
                &cached.root_node.children,
                &q,
                &cached.root_node.id,
                &group_id,
                &group_name,
                limit,
                &mut hits,
            );
            if hits.len() >= limit {
                break;
            }
        }
        hits.truncate(limit);
        hits
    }

    /// 透過 SSH 讀取遠端檔案內容並包裝為 `StaticFileResponse`
    pub async fn read_file(&self, virtual_path: &str) -> Result<StaticFileResponse, String> {
        let (cfg, rel_path) = self.resolve_remote_vpath(virtual_path)?;
        let clean_vpath = format!("remote/{}/{rel_path}", cfg.id);

        let bytes = read_ssh_raw_bytes(&self.ssh_binary, &self.repo_root, &cfg, &rel_path).await?;
        let name = Path::new(&rel_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel_path)
            .to_string();
        let info = detect_file_type(Path::new(&name));
        let raw_url = format!("/api/static/raw?path={}", percent_encode(&clean_vpath));
        let content = if info.editable {
            Some(String::from_utf8_lossy(&bytes).to_string())
        } else {
            None
        };
        let title = if info.file_type == "markdown" {
            content.as_deref().and_then(extract_md_title)
        } else {
            None
        };

        Ok(StaticFileResponse {
            path: clean_vpath,
            name,
            chapter: format!("remote/{}", cfg.id),
            source: "remote".to_string(),
            file_type: info.file_type.to_string(),
            language: info.language.to_string(),
            mime_type: info.mime_type.to_string(),
            size: bytes.len() as u64,
            modified_at: Utc::now().to_rfc3339(),
            editable: false,
            content,
            raw_url,
            title,
            description: Some(format!("SSH 遠端來源：{} ({})", cfg.name, format_ssh_endpoint(&cfg))),
            tags: vec!["remote".to_string(), "SSH".to_string()],
        })
    }

    /// 透過 SSH 讀取遠端原始位元組與 MIME（支援圖片、PDF 與下載歸檔至 zdoc）
    pub async fn read_raw(&self, virtual_path: &str) -> Result<(Vec<u8>, String, String), String> {
        let (cfg, rel_path) = self.resolve_remote_vpath(virtual_path)?;
        let bytes = read_ssh_raw_bytes(&self.ssh_binary, &self.repo_root, &cfg, &rel_path).await?;
        let file_name = Path::new(&rel_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("remote-file")
            .to_string();
        let info = detect_file_type(Path::new(&file_name));
        Ok((bytes, info.mime_type.to_string(), file_name))
    }

    fn resolve_remote_vpath(&self, virtual_path: &str) -> Result<(RemoteSourceConfig, String), String> {
        let trimmed = virtual_path.trim().trim_start_matches('/');
        let rest = trimmed
            .strip_prefix("remote/")
            .ok_or_else(|| format!("不是合法的遠端路徑：{virtual_path}"))?;
        let (source_id, rel) = rest
            .split_once('/')
            .ok_or_else(|| format!("遠端路徑缺少檔案子路徑：{virtual_path}"))?;

        for seg in rel.split('/') {
            if seg.is_empty()
                || seg == "."
                || seg == ".."
                || seg.contains('\\')
                || seg.contains('\0')
                || seg.contains('\n')
                || seg.contains('\r')
            {
                return Err(format!("遠端路徑包含不合法字元：{virtual_path}"));
            }
        }

        let configs = self.load_configs();
        let cfg = configs
            .into_iter()
            .find(|c| c.id == source_id)
            .ok_or_else(|| format!("找不到 SSH 遠端來源設定：{source_id}"))?;
        Ok((cfg, rel.to_string()))
    }

    async fn fetch_and_store_cache(&self, cfg: &RemoteSourceConfig) -> CachedSourceTree {
        let entry = match fetch_ssh_tree(&self.ssh_binary, &self.repo_root, cfg).await {
            Ok((node, file_count)) => CachedSourceTree {
                root_node: node,
                file_count,
                fetched_at: Instant::now(),
                fetched_at_iso: Utc::now().to_rfc3339(),
                last_error: None,
                connected: true,
            },
            Err(err) => CachedSourceTree {
                root_node: empty_error_root_node(cfg, &err),
                file_count: 0,
                fetched_at: Instant::now(),
                fetched_at_iso: Utc::now().to_rfc3339(),
                last_error: Some(err),
                connected: false,
            },
        };
        self.cache
            .write()
            .unwrap()
            .insert(cfg.id.clone(), entry.clone());
        entry
    }
}

fn format_ssh_endpoint(cfg: &RemoteSourceConfig) -> String {
    let target = match cfg.username.as_deref() {
        Some(u) if !u.is_empty() => format!("{u}@{}", cfg.host),
        _ => cfg.host.clone(),
    };
    if cfg.port != 22 {
        format!("ssh://{target}:{}{}", cfg.port, ensure_leading_slash_for_display(&cfg.remote_path))
    } else {
        format!("{target}:{}", cfg.remote_path)
    }
}

fn ensure_leading_slash_for_display(p: &str) -> String {
    if p.starts_with('/') {
        p.to_string()
    } else {
        format!("/{p}")
    }
}

fn to_public_dto(
    cfg: &RemoteSourceConfig,
    cached: Option<&CachedSourceTree>,
) -> RemoteSourcePublic {
    RemoteSourcePublic {
        id: cfg.id.clone(),
        name: cfg.name.clone(),
        kind: "ssh".to_string(),
        kind_label: "SSH".to_string(),
        host: cfg.host.clone(),
        port: cfg.port,
        username: cfg.username.clone(),
        remote_path: cfg.remote_path.clone(),
        identity_file: cfg.identity_file.clone(),
        endpoint_display: format_ssh_endpoint(cfg),
        enabled: cfg.enabled,
        connected: cached.map(|c| c.connected).unwrap_or(false),
        file_count: cached.map(|c| c.file_count).unwrap_or(0),
        last_synced_at: cached.map(|c| c.fetched_at_iso.clone()),
        last_error: cached.and_then(|c| c.last_error.clone()),
        created_at: cfg.created_at.clone(),
        updated_at: cfg.updated_at.clone(),
    }
}

fn validate_ssh_token(value: &str, field_name: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("請填寫{field_name}"));
    }
    if trimmed.starts_with('-')
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, ';' | '|' | '&' | '`' | '$'))
    {
        return Err(format!("{field_name}格式不合法：{trimmed}"));
    }
    Ok(trimmed.to_string())
}

fn build_config_from_input(
    input: RemoteSourceInput,
    existing: Option<&RemoteSourceConfig>,
    all_configs: &[RemoteSourceConfig],
) -> Result<RemoteSourceConfig, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("請輸入遠端知識目錄顯示名稱".to_string());
    }

    let host = validate_ssh_token(&input.host, "遠端主機（Host / IP）")?;
    let port = if input.port == 0 { 22 } else { input.port };

    let username = match input.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(u) => Some(validate_ssh_token(u, "SSH 登入帳號")?),
        None => None,
    };

    let remote_path = input.remote_path.trim().to_string();
    if remote_path.is_empty()
        || remote_path.contains('\0')
        || remote_path.contains('\n')
        || remote_path.contains('\r')
    {
        return Err("請填寫合法的遠端知識目錄路徑（如 ~/docs 或 /srv/knowledge）".to_string());
    }

    let identity_file = match input
        .identity_file
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(p) => {
            if p.starts_with('-') || p.contains('\0') || p.contains('\n') || p.contains('\r') {
                return Err("SSH 私鑰路徑格式不合法".to_string());
            }
            Some(p.to_string())
        }
        None => None,
    };

    let id = if let Some(ex) = existing {
        ex.id.clone()
    } else {
        let base_slug = slugify_id(&name);
        let mut candidate = base_slug.clone();
        let mut idx = 2usize;
        while all_configs.iter().any(|c| c.id == candidate) {
            candidate = format!("{base_slug}-{idx}");
            idx += 1;
        }
        candidate
    };

    let now = Utc::now().to_rfc3339();
    Ok(RemoteSourceConfig {
        id,
        name,
        host,
        port,
        username,
        remote_path,
        identity_file,
        enabled: input.enabled,
        created_at: existing
            .map(|e| e.created_at.clone())
            .unwrap_or_else(|| now.clone()),
        updated_at: now,
    })
}

fn slugify_id(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        format!("ssh-{}", Utc::now().timestamp() % 100000)
    } else {
        trimmed.chars().take(32).collect()
    }
}

/// POSIX 安全單引號跳脫，避免遠端路徑含空白或特殊符號造成命令注入
pub fn posix_shell_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('\'');
    for ch in raw.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// 組合遠端 shell 用的目錄表達式（支援 `~` 與 `~/...` 在遠端正確展開為 `$HOME`）
pub fn remote_dir_shell_expr(remote_path: &str) -> String {
    let trimmed = remote_path.trim();
    if trimmed == "~" {
        "\"$HOME\"".to_string()
    } else if let Some(rest) = trimmed.strip_prefix("~/") {
        format!("\"$HOME\"/{}", posix_shell_escape(rest))
    } else {
        posix_shell_escape(trimmed)
    }
}

fn expand_local_tilde(path_str: &str) -> String {
    if let Some(rest) = path_str.strip_prefix("~/") {
        if let Some(base) = directories::BaseDirs::new() {
            return base.home_dir().join(rest).to_string_lossy().to_string();
        }
    }
    path_str.to_string()
}

#[cfg(unix)]
fn prepare_safe_identity_file(raw_path: &str) -> String {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let expanded = expand_local_tilde(raw_path);
    let src = Path::new(&expanded);
    let Ok(meta) = fs::metadata(src) else {
        return expanded;
    };
    if !meta.is_file() {
        return expanded;
    }

    // 在 Docker 唯讀掛載 macOS ~/.ssh 時，權限常顯示為 0644 或非 root 擁有者；
    // OpenSSH 會拒用權限過寬的私鑰，因此安全複製一份 0600 權限至暫存私有目錄供本次執行使用
    let mode = meta.permissions().mode();
    let too_open = (mode & 0o077) != 0;
    let is_root_with_foreign_owner = unsafe_is_uid_zero_mismatch(meta.uid());
    if !too_open && !is_root_with_foreign_owner {
        return expanded;
    }

    let tmp_dir = std::env::temp_dir().join("nina-sui-ssh-keys");
    if fs::create_dir_all(&tmp_dir).is_err() {
        return expanded;
    }
    let _ = fs::set_permissions(&tmp_dir, fs::Permissions::from_mode(0o700));

    let fname = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("identity_key");
    let dst = tmp_dir.join(format!("{}_{}", meta.ino(), fname));
    if fs::copy(src, &dst).is_ok() && fs::set_permissions(&dst, fs::Permissions::from_mode(0o600)).is_ok() {
        return dst.to_string_lossy().to_string();
    }
    expanded
}

#[cfg(not(unix))]
fn prepare_safe_identity_file(raw_path: &str) -> String {
    expand_local_tilde(raw_path)
}

#[cfg(unix)]
fn unsafe_is_uid_zero_mismatch(file_uid: u32) -> bool {
    // 僅在容器常見的 /root 環境中檢查掛載檔是否非 root 擁有
    std::env::var("HOME").ok().as_deref() == Some("/root") && file_uid != 0
}

#[cfg(unix)]
fn should_ignore_bad_ssh_config() -> bool {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let Some(base) = directories::BaseDirs::new() else {
        return false;
    };
    let cfg_path = base.home_dir().join(".ssh/config");
    let Ok(meta) = fs::metadata(&cfg_path) else {
        return false;
    };
    let mode = meta.permissions().mode();
    (mode & 0o022) != 0 || unsafe_is_uid_zero_mismatch(meta.uid())
}

#[cfg(not(unix))]
fn should_ignore_bad_ssh_config() -> bool {
    false
}

fn build_ssh_command(
    ssh_bin: &Path,
    repo_root: &Path,
    cfg: &RemoteSourceConfig,
    remote_cmd: &str,
) -> Command {
    let known_hosts_dir = repo_root.join(".nina-sui");
    let _ = fs::create_dir_all(&known_hosts_dir);
    let known_hosts_path = known_hosts_dir.join("ssh_known_hosts");

    let mut cmd = Command::new(ssh_bin);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("ConnectTimeout=8")
        .arg("-o")
        .arg("StrictHostKeyChecking=accept-new")
        .arg("-o")
        .arg(format!("UserKnownHostsFile={}", known_hosts_path.display()))
        .arg("-p")
        .arg(cfg.port.to_string());

    if should_ignore_bad_ssh_config() {
        cmd.arg("-F").arg("/dev/null");
    }

    if let Some(ref key_path) = cfg.identity_file {
        if !key_path.trim().is_empty() {
            cmd.arg("-i").arg(prepare_safe_identity_file(key_path));
        }
    }

    let destination = match cfg.username.as_deref() {
        Some(u) if !u.is_empty() => format!("{u}@{}", cfg.host),
        _ => cfg.host.clone(),
    };
    cmd.arg("--").arg(destination).arg(remote_cmd);
    cmd
}

async fn run_ssh_output(
    ssh_bin: &Path,
    repo_root: &Path,
    cfg: &RemoteSourceConfig,
    remote_cmd: &str,
) -> Result<Vec<u8>, String> {
    let mut cmd = build_ssh_command(ssh_bin, repo_root, cfg, remote_cmd);
    let output = tokio::time::timeout(Duration::from_secs(SSH_CMD_TIMEOUT_SECS), cmd.output())
        .await
        .map_err(|_| format!("SSH 連線逾時（超過 {SSH_CMD_TIMEOUT_SECS} 秒）"))?
        .map_err(|e| format!("無法執行本機 ssh 指令（請確認已安裝 OpenSSH）：{e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.contains("__NINA_ERR_NOT_FOUND__") {
            return Err(format!("遠端目錄不存在：{}", cfg.remote_path));
        }
        if stderr.contains("Permission denied") {
            return Err(
                "SSH 金鑰驗證失敗（Permission denied），請確認已設定 SSH 金鑰或 ssh-agent"
                    .to_string(),
            );
        }
        if stderr.contains("Could not resolve hostname") {
            return Err(format!("無法解析遠端主機名稱：{}", cfg.host));
        }
        if stderr.contains("Connection refused") {
            return Err(format!("遠端主機拒絕連線（{}:{}）", cfg.host, cfg.port));
        }
        let clean = if stderr.is_empty() {
            format!("SSH 結束代碼 {:?}", output.status.code())
        } else {
            stderr.lines().take(3).collect::<Vec<_>>().join(" | ")
        };
        return Err(format!("SSH 連線失敗：{clean}"));
    }

    Ok(output.stdout)
}

/// 透過 SSH 掃描遠端目錄（自動忽略隱藏檔、.git 與 node_modules）
async fn fetch_ssh_tree(
    ssh_bin: &Path,
    repo_root: &Path,
    cfg: &RemoteSourceConfig,
) -> Result<(StaticTreeNode, usize), String> {
    let dir_expr = remote_dir_shell_expr(&cfg.remote_path);
    let remote_cmd = format!(
        "ROOT={dir_expr}; \
         if [ ! -d \"$ROOT\" ]; then echo '__NINA_ERR_NOT_FOUND__' >&2; exit 2; fi; \
         cd \"$ROOT\" && find . -maxdepth 6 \\( \\( -name '.*' ! -name '.' \\) -o -name 'node_modules' -o -name 'target' \\) -prune -o -type f -print | head -n {MAX_REMOTE_ENTRIES}"
    );

    let stdout = run_ssh_output(ssh_bin, repo_root, cfg, &remote_cmd).await?;
    let listing = String::from_utf8_lossy(&stdout);
    let flat_files = parse_find_output(&listing);
    let count = flat_files.len();
    let children = build_tree_from_flat_files(&cfg.id, &flat_files);
    Ok((make_remote_root_node(cfg, children, count), count))
}

async fn read_ssh_raw_bytes(
    ssh_bin: &Path,
    repo_root: &Path,
    cfg: &RemoteSourceConfig,
    rel_path: &str,
) -> Result<Vec<u8>, String> {
    let dir_expr = remote_dir_shell_expr(&cfg.remote_path);
    let rel_escaped = posix_shell_escape(rel_path);
    let remote_cmd = format!(
        "ROOT={dir_expr}; \
         if [ ! -d \"$ROOT\" ]; then echo '__NINA_ERR_NOT_FOUND__' >&2; exit 2; fi; \
         cd \"$ROOT\" && cat -- {rel_escaped}"
    );

    let bytes = run_ssh_output(ssh_bin, repo_root, cfg, &remote_cmd).await?;
    if bytes.len() > MAX_REMOTE_FILE_BYTES {
        return Err("遠端檔案超過 25 MB 大小限制".to_string());
    }
    Ok(bytes)
}

pub fn parse_find_output(listing: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    for line in listing.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rel = trimmed.strip_prefix("./").unwrap_or(trimmed).trim_start_matches('/');
        if rel.is_empty()
            || rel.split('/').any(|seg| seg.is_empty() || seg == "." || seg == ".." || seg.starts_with('.'))
        {
            continue;
        }
        out.push((rel.to_string(), 0));
        if out.len() >= MAX_REMOTE_ENTRIES {
            break;
        }
    }
    out
}

fn build_tree_from_flat_files(source_id: &str, files: &[(String, u64)]) -> Vec<StaticTreeNode> {
    #[derive(Default)]
    struct DirBuilder {
        dirs: BTreeMap<String, DirBuilder>,
        files: Vec<(String, String, u64)>,
    }

    let mut root = DirBuilder::default();
    for (full_rel, size) in files {
        let parts: Vec<&str> = full_rel.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            continue;
        }
        let mut curr = &mut root;
        for seg in &parts[..parts.len() - 1] {
            curr = curr.dirs.entry((*seg).to_string()).or_default();
        }
        curr.files
            .push((parts[parts.len() - 1].to_string(), full_rel.clone(), *size));
    }

    fn convert(
        builder: DirBuilder,
        source_id: &str,
        folder_vpath_prefix: &str,
        now_iso: &str,
    ) -> Vec<StaticTreeNode> {
        let mut nodes = Vec::new();
        for (dir_name, sub) in builder.dirs {
            let vpath = format!("{folder_vpath_prefix}/{dir_name}");
            let children = convert(sub, source_id, &vpath, now_iso);
            let count: usize = children.iter().map(count_node_files).sum();
            nodes.push(StaticTreeNode {
                id: format!("remote-dir-{vpath}"),
                name: dir_name,
                path: vpath,
                physical_path: None,
                kind: "folder".to_string(),
                source: "remote".to_string(),
                file_type: None,
                size: 0,
                modified_at: now_iso.to_string(),
                file_count: count,
                deletable: false,
                group_id: Some(format!("remote/{source_id}")),
                group_name: None,
                children,
            });
        }

        let mut files = builder.files;
        files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        for (file_name, full_rel, size) in files {
            let info = detect_file_type(Path::new(&file_name));
            let vpath = format!("remote/{source_id}/{full_rel}");
            nodes.push(StaticTreeNode {
                id: format!("remote-file-{vpath}"),
                name: file_name,
                path: vpath,
                physical_path: None,
                kind: "file".to_string(),
                source: "remote".to_string(),
                file_type: Some(info.file_type.to_string()),
                size,
                modified_at: now_iso.to_string(),
                file_count: 1,
                deletable: false,
                group_id: Some(format!("remote/{source_id}")),
                group_name: None,
                children: Vec::new(),
            });
        }
        nodes
    }

    let now_iso = Utc::now().to_rfc3339();
    convert(root, source_id, &format!("remote/{source_id}"), &now_iso)
}

fn make_remote_root_node(
    cfg: &RemoteSourceConfig,
    children: Vec<StaticTreeNode>,
    file_count: usize,
) -> StaticTreeNode {
    StaticTreeNode {
        id: format!("remote-{}", cfg.id),
        name: cfg.name.clone(),
        path: format!("remote/{}", cfg.id),
        physical_path: Some(format_ssh_endpoint(cfg)),
        kind: "folder".to_string(),
        source: "remote".to_string(),
        file_type: None,
        size: 0,
        modified_at: Utc::now().to_rfc3339(),
        file_count,
        deletable: false,
        group_id: Some(format!("remote/{}", cfg.id)),
        group_name: Some(cfg.name.clone()),
        children,
    }
}

fn empty_error_root_node(cfg: &RemoteSourceConfig, err: &str) -> StaticTreeNode {
    let mut node = make_remote_root_node(cfg, Vec::new(), 0);
    node.physical_path = Some(format!("SSH 連線異常：{err}"));
    node
}

fn count_node_files(node: &StaticTreeNode) -> usize {
    if node.kind == "file" {
        1
    } else {
        node.children.iter().map(count_node_files).sum()
    }
}

fn collect_tree_search_hits(
    nodes: &[StaticTreeNode],
    query_lower: &str,
    chapter: &str,
    group_id: &str,
    group_name: &str,
    limit: usize,
    out: &mut Vec<StaticSearchHit>,
) {
    for node in nodes {
        if out.len() >= limit {
            return;
        }
        if node.kind == "folder" {
            collect_tree_search_hits(
                &node.children,
                query_lower,
                chapter,
                group_id,
                group_name,
                limit,
                out,
            );
        } else if node.name.to_lowercase().contains(query_lower)
            || node.path.to_lowercase().contains(query_lower)
        {
            out.push(StaticSearchHit {
                path: node.path.clone(),
                name: node.name.clone(),
                title: node.name.clone(),
                chapter: chapter.to_string(),
                group_id: group_id.to_string(),
                group_name: group_name.to_string(),
                file_type: node.file_type.clone().unwrap_or_else(|| "text".to_string()),
                snippet: format!("SSH 遠端檔案：{}", node.path),
                match_type: "filename".to_string(),
            });
        }
    }
}

fn extract_md_title(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(h1) = trimmed.strip_prefix("# ") {
            let t = h1.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}
