use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::static_store::path_modified_iso;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedFileRecord {
    pub size: u64,
    pub mtime_millis: u128,
    pub synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GDriveSyncState {
    #[serde(default = "default_remote_folder")]
    pub remote_folder_name: String,
    #[serde(default)]
    pub remote_folder_id: Option<String>,
    /// 自訂本機下載／同步根目錄（None 時使用預設 `NINA_DATA_DIR` 或 `<repo_root>/nina-sui-data`）
    #[serde(default)]
    pub local_sync_dir: Option<String>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
    /// Key 為相對於 zdoc_root 的路徑（如 `A/notes.md`）
    #[serde(default)]
    pub synced_files: HashMap<String, SyncedFileRecord>,
    /// 快取遠端子資料夾 ID（relative folder path -> Google Drive folder ID），避免重複 `ls` 浪費配額
    #[serde(default)]
    pub remote_folder_id_cache: HashMap<String, String>,
    /// 工作區可攜式單檔快照快取（避免每次重複上傳 10+ 檔觸發 403）
    #[serde(default)]
    pub workspace_folder_id: Option<String>,
    #[serde(default)]
    pub workspace_bundle_file_id: Option<String>,
    #[serde(default)]
    pub workspace_bundle_hash: Option<String>,
    /// 跨端共享知識庫 nina-sui-wiki 快取
    #[serde(default)]
    pub wiki_folder_id: Option<String>,
    #[serde(default)]
    pub wiki_file_hashes: HashMap<String, String>,
    #[serde(default)]
    pub wiki_file_ids: HashMap<String, String>,
    #[serde(default)]
    pub last_wiki_synced_at: Option<String>,
    /// 統一加密隱私保險箱 vault/secrets.vault.enc 快取
    #[serde(default)]
    pub vault_folder_id: Option<String>,
    #[serde(default)]
    pub vault_file_id: Option<String>,
    #[serde(default)]
    pub vault_file_hash: Option<String>,
}

pub fn default_remote_folder() -> String {
    #[cfg(not(test))]
    {
        if let Ok(raw) = std::env::var("NINA_DRIVE_REMOTE_FOLDER") {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    "nina-sui".to_string()
}

impl Default for GDriveSyncState {
    fn default() -> Self {
        Self {
            remote_folder_name: default_remote_folder(),
            remote_folder_id: None,
            local_sync_dir: None,
            last_synced_at: None,
            synced_files: HashMap::new(),
            remote_folder_id_cache: HashMap::new(),
            workspace_folder_id: None,
            workspace_bundle_file_id: None,
            workspace_bundle_hash: None,
            wiki_folder_id: None,
            wiki_file_hashes: HashMap::new(),
            wiki_file_ids: HashMap::new(),
            last_wiki_synced_at: None,
            vault_folder_id: None,
            vault_file_id: None,
            vault_file_hash: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GDriveFileEntry {
    pub group_id: String,
    pub relative_path: String,
    pub virtual_path: String,
    pub physical_path: String,
    pub size: u64,
    pub modified_at: String,
    /// "new" | "modified" | "synced"
    pub status: String,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GDriveGroupSummary {
    pub group_id: String,
    pub name: String,
    pub physical_path: String,
    pub total_files: usize,
    pub new_count: usize,
    pub modified_count: usize,
    pub synced_count: usize,
    pub pending_count: usize,
    pub files: Vec<GDriveFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GDriveSyncPlan {
    pub zdoc_root: String,
    pub local_sync_dir: String,
    pub default_local_sync_dir: String,
    pub default_remote_folder_name: String,
    pub in_docker: bool,
    pub remote_folder_name: String,
    pub remote_folder_id: Option<String>,
    pub last_synced_at: Option<String>,
    pub total_files: usize,
    pub new_count: usize,
    pub modified_count: usize,
    pub synced_count: usize,
    pub pending_count: usize,
    pub groups: Vec<GDriveGroupSummary>,
    pub antigravity_prompt: String,
}

fn state_file_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui/gdrive_sync_state.json")
}

pub fn load_sync_state(repo_root: &Path) -> GDriveSyncState {
    let path = state_file_path(repo_root);
    if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<GDriveSyncState>(&raw).ok())
            .unwrap_or_default()
    } else {
        GDriveSyncState::default()
    }
}

pub fn save_sync_state(repo_root: &Path, state: &GDriveSyncState) -> std::io::Result<()> {
    let path = state_file_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let formatted = serde_json::to_string_pretty(state)
        .map_err(|e| std::io::Error::other(format!("序列化 Google Drive 同步狀態失敗: {e}")))?;
    fs::write(path, formatted)
}

pub fn update_sync_config(
    repo_root: &Path,
    zdoc_root: &Path,
    remote_folder_name: &str,
    remote_folder_id: Option<&str>,
    local_sync_dir: Option<&str>,
) -> std::io::Result<GDriveSyncPlan> {
    let mut state = load_sync_state(repo_root);
    let clean_name = remote_folder_name.trim();
    let next_remote = if clean_name.is_empty() {
        default_remote_folder()
    } else {
        clean_name.to_string()
    };
    if state.remote_folder_name != next_remote {
        state.remote_folder_id_cache.clear();
        state.workspace_folder_id = None;
        state.workspace_bundle_file_id = None;
        state.wiki_folder_id = None;
        state.vault_folder_id = None;
        state.vault_file_id = None;
    }
    state.remote_folder_name = next_remote;
    state.remote_folder_id = remote_folder_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let local_changed = if let Some(raw_local) = local_sync_dir {
        let trimmed = raw_local.trim();
        let default_root = crate::settings::default_unified_data_root(repo_root);
        let next_local = if trimmed.is_empty() || trimmed == default_root.to_string_lossy() {
            None
        } else {
            Some(trimmed.to_string())
        };
        let changed = state.local_sync_dir != next_local;
        state.local_sync_dir = next_local;
        changed
    } else {
        false
    };
    save_sync_state(repo_root, &state)?;
    if local_changed {
        crate::settings::ensure_unified_data_layout(repo_root);
        let resolved_zdoc = crate::settings::unified_zdoc_dir(repo_root);
        Ok(build_sync_plan(repo_root, &resolved_zdoc, None))
    } else {
        Ok(build_sync_plan(repo_root, zdoc_root, None))
    }
}

pub fn build_sync_plan(
    repo_root: &Path,
    zdoc_root: &Path,
    selected_groups: Option<&[String]>,
) -> GDriveSyncPlan {
    let state = load_sync_state(repo_root);
    let canon_zdoc = zdoc_root
        .canonicalize()
        .unwrap_or_else(|_| zdoc_root.to_path_buf());

    let mut groups = Vec::new();
    let mut total_files = 0usize;
    let mut total_new = 0usize;
    let mut total_modified = 0usize;
    let mut total_synced = 0usize;

    if canon_zdoc.is_dir() {
        let mut subdirs: Vec<(String, PathBuf)> = Vec::new();
        let mut root_files: Vec<(String, PathBuf)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&canon_zdoc) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if path.is_dir() {
                    subdirs.push((name, path));
                } else if path.is_file() {
                    root_files.push((name, path));
                }
            }
        }
        subdirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        root_files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        if !root_files.is_empty() {
            let mut entries_out = Vec::with_capacity(root_files.len());
            let mut g_new = 0usize;
            let mut g_mod = 0usize;
            let mut g_sync = 0usize;
            for (rel_path, phys_path) in root_files {
                let (size, mtime_millis) = file_fingerprint(&phys_path);
                let modified_at = path_modified_iso(&phys_path);
                let (status, last_synced_at) = match state.synced_files.get(&rel_path) {
                    None => {
                        g_new += 1;
                        ("new".to_string(), None)
                    }
                    Some(prev) if prev.size != size || prev.mtime_millis != mtime_millis => {
                        g_mod += 1;
                        ("modified".to_string(), Some(prev.synced_at.clone()))
                    }
                    Some(prev) => {
                        g_sync += 1;
                        ("synced".to_string(), Some(prev.synced_at.clone()))
                    }
                };
                entries_out.push(GDriveFileEntry {
                    group_id: "zdoc".to_string(),
                    relative_path: rel_path.clone(),
                    virtual_path: format!("zdoc/{rel_path}"),
                    physical_path: phys_path.to_string_lossy().to_string(),
                    size,
                    modified_at,
                    status,
                    last_synced_at,
                });
            }
            total_files += entries_out.len();
            total_new += g_new;
            total_modified += g_mod;
            total_synced += g_sync;
            groups.push(GDriveGroupSummary {
                group_id: "zdoc".to_string(),
                name: "(根目錄檔案)".to_string(),
                physical_path: canon_zdoc.to_string_lossy().to_string(),
                total_files: entries_out.len(),
                new_count: g_new,
                modified_count: g_mod,
                synced_count: g_sync,
                pending_count: g_new + g_mod,
                files: entries_out,
            });
        }

        for (dir_name, dir_path) in subdirs {
            let group_id = format!("zdoc/{dir_name}");
            let mut raw_files = Vec::new();
            collect_files_recursive(&dir_path, &canon_zdoc, &mut raw_files);
            raw_files.sort_by(|a, b| a.0.cmp(&b.0));

            let mut entries_out = Vec::with_capacity(raw_files.len());
            let mut g_new = 0usize;
            let mut g_mod = 0usize;
            let mut g_sync = 0usize;

            for (rel_path, phys_path) in raw_files {
                let (size, mtime_millis) = file_fingerprint(&phys_path);
                let modified_at = path_modified_iso(&phys_path);
                let (status, last_synced_at) = match state.synced_files.get(&rel_path) {
                    None => {
                        g_new += 1;
                        ("new".to_string(), None)
                    }
                    Some(prev) if prev.size != size || prev.mtime_millis != mtime_millis => {
                        g_mod += 1;
                        ("modified".to_string(), Some(prev.synced_at.clone()))
                    }
                    Some(prev) => {
                        g_sync += 1;
                        ("synced".to_string(), Some(prev.synced_at.clone()))
                    }
                };

                entries_out.push(GDriveFileEntry {
                    group_id: group_id.clone(),
                    relative_path: rel_path.clone(),
                    virtual_path: format!("zdoc/{rel_path}"),
                    physical_path: phys_path.to_string_lossy().to_string(),
                    size,
                    modified_at,
                    status,
                    last_synced_at,
                });
            }

            total_files += entries_out.len();
            total_new += g_new;
            total_modified += g_mod;
            total_synced += g_sync;

            groups.push(GDriveGroupSummary {
                group_id,
                name: dir_name,
                physical_path: dir_path.to_string_lossy().to_string(),
                total_files: entries_out.len(),
                new_count: g_new,
                modified_count: g_mod,
                synced_count: g_sync,
                pending_count: g_new + g_mod,
                files: entries_out,
            });
        }
    }

    let prompt = render_antigravity_sync_prompt(
        &canon_zdoc,
        &state.remote_folder_name,
        state.remote_folder_id.as_deref(),
        &groups,
        selected_groups,
    );

    let effective_local = crate::settings::unified_data_root(repo_root);
    let default_local = crate::settings::default_unified_data_root(repo_root);
    let default_remote = default_remote_folder();
    let effective_remote = if state.remote_folder_name.trim().is_empty()
        || state.remote_folder_name.trim() == "zdoc"
    {
        default_remote.clone()
    } else {
        state.remote_folder_name
    };

    GDriveSyncPlan {
        zdoc_root: canon_zdoc.to_string_lossy().to_string(),
        local_sync_dir: effective_local.to_string_lossy().to_string(),
        default_local_sync_dir: default_local.to_string_lossy().to_string(),
        default_remote_folder_name: default_remote,
        in_docker: crate::settings::is_running_in_docker(),
        remote_folder_name: effective_remote,
        remote_folder_id: state.remote_folder_id,
        last_synced_at: state.last_synced_at,
        total_files,
        new_count: total_new,
        modified_count: total_modified,
        synced_count: total_synced,
        pending_count: total_new + total_modified,
        groups,
        antigravity_prompt: prompt,
    }
}

/// 標記指定類群或檔案（省略則標記目前所有 zdoc 檔案）為已同步至 Google Drive
pub fn mark_synced(
    repo_root: &Path,
    zdoc_root: &Path,
    groups_filter: Option<&[String]>,
    paths_filter: Option<&[String]>,
) -> std::io::Result<GDriveSyncPlan> {
    let mut state = load_sync_state(repo_root);
    let canon_zdoc = zdoc_root
        .canonicalize()
        .unwrap_or_else(|_| zdoc_root.to_path_buf());
    let now = Utc::now().to_rfc3339();

    let allowed_groups: Option<HashSet<String>> = groups_filter.map(|list| {
        list.iter()
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty())
            .collect()
    });
    let allowed_paths: Option<HashSet<String>> = paths_filter.map(|list| {
        list.iter()
            .map(|p| p.trim().trim_start_matches("zdoc/").to_string())
            .filter(|p| !p.is_empty())
            .collect()
    });

    if canon_zdoc.is_dir() {
        let mut all_files = Vec::new();
        if let Ok(entries) = fs::read_dir(&canon_zdoc) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if path.is_file() {
                    let root_allowed = match allowed_groups {
                        None => true,
                        Some(ref gset) => gset.contains("zdoc") || gset.contains("(根目錄檔案)"),
                    };
                    if root_allowed {
                        all_files.push((name, path));
                    }
                    continue;
                }
                if !path.is_dir() {
                    continue;
                }
                let gid = format!("zdoc/{name}");
                if let Some(ref gset) = allowed_groups {
                    if !gset.contains(&gid) && !gset.contains(&name) {
                        continue;
                    }
                }
                collect_files_recursive(&path, &canon_zdoc, &mut all_files);
            }
        }

        for (rel_path, phys_path) in all_files {
            if let Some(ref pset) = allowed_paths {
                if !pset.contains(&rel_path) {
                    continue;
                }
            }
            let (size, mtime_millis) = file_fingerprint(&phys_path);
            state.synced_files.insert(
                rel_path,
                SyncedFileRecord {
                    size,
                    mtime_millis,
                    synced_at: now.clone(),
                },
            );
        }

        // 清除本機已不存在的舊檔案指紋
        state
            .synced_files
            .retain(|rel, _| canon_zdoc.join(rel).is_file());
    }

    state.last_synced_at = Some(now);
    save_sync_state(repo_root, &state)?;
    Ok(build_sync_plan(repo_root, zdoc_root, groups_filter))
}

fn collect_files_recursive(dir: &Path, base_root: &Path, out: &mut Vec<(String, PathBuf)>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                collect_files_recursive(&path, base_root, out);
            } else if path.is_file() {
                if let Ok(rel) = path.strip_prefix(base_root) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    out.push((rel_str, path));
                }
            }
        }
    }
}

fn file_fingerprint(path: &Path) -> (u64, u128) {
    match fs::metadata(path) {
        Ok(meta) => {
            let size = meta.len();
            let mtime_millis = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            (size, mtime_millis)
        }
        Err(_) => (0, 0),
    }
}

fn render_antigravity_sync_prompt(
    zdoc_root: &Path,
    remote_folder_name: &str,
    remote_folder_id: Option<&str>,
    groups: &[GDriveGroupSummary],
    selected_groups: Option<&[String]>,
) -> String {
    let selected_set: Option<HashSet<&str>> = selected_groups
        .filter(|list| !list.is_empty())
        .map(|list| list.iter().map(String::as_str).collect());

    let mut pending_lines = Vec::new();
    let mut target_group_names = Vec::new();

    for grp in groups {
        if let Some(ref set) = selected_set {
            if !set.contains(grp.group_id.as_str()) && !set.contains(grp.name.as_str()) {
                continue;
            }
        }
        target_group_names.push(grp.group_id.as_str());
        for f in &grp.files {
            if f.status != "synced" {
                let tag = if f.status == "new" { "新增" } else { "更新" };
                pending_lines.push(format!(
                    "- [{}] `{}` → 雲端 `{}/{}`",
                    tag, f.physical_path, remote_folder_name, f.relative_path
                ));
            }
        }
    }

    let target_desc = match remote_folder_id {
        Some(id) => format!("Google Drive 資料夾 `{remote_folder_name}`（Folder ID: `{id}`）"),
        None => format!("Google Drive 根目錄下的 `{remote_folder_name}` 資料夾（若不存在請自動建立）"),
    };

    if pending_lines.is_empty() {
        format!(
            "請使用官方 Google Drive 外掛檢查 `{}`（類群：{}）與 {} 是否已保持最新同步；目前本地沒有新增或修改的待上傳檔案。",
            zdoc_root.display(),
            if target_group_names.is_empty() {
                "全部 zdoc".to_string()
            } else {
                target_group_names.join(", ")
            },
            target_desc
        )
    } else {
        format!(
            "請使用官方 Google Drive 外掛，將以下本地 zdoc 變更檔手動上傳更新到 {}（維持對應的子資料夾結構，不要刪除遠端其他檔案）：\n\n{}\n\n上傳完成後請回報各檔案的 Google Drive 連結。",
            target_desc,
            pending_lines.join("\n")
        )
    }
}


pub const PORTABLE_WORKSPACE_DRIVE_FOLDER: &str = "nina-sui-workspace-data";
pub const PORTABLE_WORKSPACE_BUNDLE_FILENAME: &str = "nina-sui-workspace-bundle.json";
pub const NINA_WIKI_DRIVE_FOLDER: &str = "nina-sui-wiki";

const PORTABLE_DATA_FILES: &[&str] = &[
    "calendar.json",
    "gcal_store.json",
    "pikmin.json",
    "jira_drafts.json",
    "slides_report_config.json",
    "remote-sources.json",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableWorkspaceBundle {
    pub schema_version: u32,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub custom_tabs: BTreeMap<String, String>,
    #[serde(default)]
    pub jira_profile: Option<crate::jira::JiraProfilePortable>,
    #[serde(default)]
    pub gitlab_profile: Option<crate::gitlab::GitLabProfilePortable>,
}

pub fn content_fingerprint(bytes: &[u8]) -> String {
    // 確定性 FNV-1a 64-bit + 長度雜湊，免外部依賴即可做精準增量比對
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{}:{hash:016x}", bytes.len())
}

fn collect_text_tree_btreemap(
    dir: &Path,
    base: &Path,
    out: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("讀取目錄失敗：{e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            collect_text_tree_btreemap(&p, base, out)?;
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                let rel_key = rel.to_string_lossy().replace('\\', "/");
                if let Ok(content) = fs::read_to_string(&p) {
                    out.insert(rel_key, content);
                }
            }
        }
    }
    Ok(())
}

pub const BUILTIN_OPTIONAL_MODULES: &[&str] = &["calendar", "gitlab", "jira", "pikmin"];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceModulesState {
    #[serde(default)]
    pub enabled_modules: Vec<String>,
    #[serde(default)]
    pub synced_from_drive: bool,
}

pub fn enabled_modules_path(repo_root: &Path) -> PathBuf {
    crate::settings::unified_schema_dir(repo_root).join("enabled-modules.json")
}

fn normalize_module_ids(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        let low = item.trim().to_lowercase();
        if BUILTIN_OPTIONAL_MODULES.contains(&low.as_str()) && !out.contains(&low) {
            out.push(low);
        }
    }
    out
}

/// 讀取目前啟用的擴充分頁模組（全新 git clone 預設為空 `[]`，僅顯示書本目錄與閱讀器；其餘由 Drive 下載還原）
pub fn load_workspace_modules(repo_root: &Path) -> WorkspaceModulesState {
    let path = enabled_modules_path(repo_root);
    if path.is_file() {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut st) = serde_json::from_str::<WorkspaceModulesState>(&raw) {
                st.enabled_modules = normalize_module_ids(&st.enabled_modules);
                return st;
            }
        }
    }
    // 相容本機既有工作區（若 .nina-sui/ 已有資料檔則自動保留對應分頁；全新 git clone 無這些檔案則回傳空陣列）
    let state_dir = repo_root.join(".nina-sui");
    let mut detected = Vec::new();
    if state_dir.join("calendar.json").is_file() || state_dir.join("gcal_store.json").is_file() {
        detected.push("calendar".to_string());
    }
    if state_dir.join("gitlab_config.json").is_file() {
        detected.push("gitlab".to_string());
    }
    if state_dir.join("jira_config.json").is_file() {
        detected.push("jira".to_string());
    }
    if state_dir.join("pikmin.json").is_file() {
        detected.push("pikmin".to_string());
    }
    WorkspaceModulesState {
        enabled_modules: detected,
        synced_from_drive: false,
    }
}

pub fn save_workspace_modules(
    repo_root: &Path,
    modules: &[String],
    synced_from_drive: bool,
) -> Result<WorkspaceModulesState, String> {
    let st = WorkspaceModulesState {
        enabled_modules: normalize_module_ids(modules),
        synced_from_drive,
    };
    let path = enabled_modules_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立 schema 目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&st)
        .map_err(|e| format!("序列化模組設定失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("寫入 enabled-modules.json 失敗：{e}"))?;
    Ok(st)
}

/// 將可攜式工作區資料打包為單一 JSON 快照與內容指紋（嚴格排除所有 PAT / Secret）
pub fn export_portable_workspace_bundle(repo_root: &Path) -> Result<(String, String, usize), String> {
    let state_dir = repo_root.join(".nina-sui");
    let mut files = BTreeMap::new();
    let mut item_count = 0usize;

    for fname in PORTABLE_DATA_FILES {
        let src = state_dir.join(fname);
        if src.is_file() {
            let raw = fs::read_to_string(&src)
                .map_err(|e| format!("讀取 {fname} 失敗：{e}"))?;
            files.insert((*fname).to_string(), raw);
            item_count += 1;
        }
    }

    let mut custom_tabs = BTreeMap::new();
    let custom_tabs_dir = state_dir.join("custom_tabs");
    if custom_tabs_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&custom_tabs_dir) {
            for entry in entries.flatten() {
                let tab_path = entry.path();
                if !tab_path.is_dir() {
                    continue;
                }
                let tab_name = entry.file_name().to_string_lossy().to_string();
                if tab_name.starts_with('.') {
                    continue;
                }
                // 嚴格尊重「是否需要 Google Drive 備份」開關（預設 true 相容既有分頁）
                let should_backup = fs::read_to_string(tab_path.join("manifest.json"))
                    .ok()
                    .and_then(|raw| serde_json::from_str::<crate::custom_tabs::CustomTabManifest>(&raw).ok())
                    .map(|m| m.backup_to_gdrive)
                    .unwrap_or(true);
                if !should_backup {
                    continue;
                }
                collect_text_tree_btreemap(&tab_path, &custom_tabs_dir, &mut custom_tabs)?;
            }
        }
        item_count += custom_tabs.len();
    }

    // 一併備份可擴充統一 Wiki-Doc 選擇清單（.nina-sui/wiki/manifest.json，絕不含 Token）
    let wiki_manifest = crate::wiki_hub::wiki_manifest_path(repo_root);
    if wiki_manifest.is_file() {
        if let Ok(raw) = fs::read_to_string(&wiki_manifest) {
            files.insert("wiki/manifest.json".to_string(), raw);
            item_count += 1;
        }
    }

    // 一併備份啟用的擴充分頁模組清單（供新機器 git clone 後透過 Drive 還原分頁）
    let modules_state = load_workspace_modules(repo_root);
    if !modules_state.enabled_modules.is_empty() {
        if let Ok(raw) = serde_json::to_string(&modules_state) {
            files.insert("schema/enabled-modules.json".to_string(), raw);
            item_count += 1;
        }
    }

    let jira_prof = crate::jira::export_jira_profile_portable(repo_root);
    let jira_profile = if !jira_prof.base_url.is_empty() {
        item_count += 1;
        Some(jira_prof)
    } else {
        None
    };

    let gitlab_prof = crate::gitlab::export_gitlab_profile_portable(repo_root);
    let gitlab_profile = if !gitlab_prof.base_url.is_empty() {
        item_count += 1;
        Some(gitlab_prof)
    } else {
        None
    };

    let bundle = PortableWorkspaceBundle {
        schema_version: 1,
        files,
        custom_tabs,
        jira_profile,
        gitlab_profile,
    };
    // 使用 Compact JSON 縮小體積並加速讀寫與 Google Drive 傳輸
    let payload = serde_json::to_string(&bundle)
        .map_err(|e| format!("序列化工作區單檔快照失敗：{e}"))?;
    let hash = content_fingerprint(payload.as_bytes());
    // 1:1 鏡像寫入統一本地目錄 `<repo_root>/nina-sui-data/schema/workspace-schema.json`
    let local_schema_dir = crate::settings::unified_schema_dir(repo_root);
    let _ = fs::create_dir_all(&local_schema_dir);
    let _ = fs::write(local_schema_dir.join("workspace-schema.json"), &payload);
    Ok((payload, hash, item_count))
}

/// 從單檔工作區快照安全還原至 `.nina-sui/`（還原前自動先備份，且絕不覆寫本機既有 PAT）
pub fn import_portable_workspace_bundle(repo_root: &Path, raw_json: &str) -> Result<usize, String> {
    let bundle: PortableWorkspaceBundle = serde_json::from_str(raw_json)
        .map_err(|e| format!("解析工作區單檔快照失敗：{e}"))?;
    let state_dir = repo_root.join(".nina-sui");
    fs::create_dir_all(&state_dir).map_err(|e| format!("建立 .nina-sui 目錄失敗：{e}"))?;

    // 先備份本機舊檔
    let ts = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let backup_dir = state_dir.join(format!("backup-{ts}"));
    let mut backed_up_any = false;
    for fname in PORTABLE_DATA_FILES {
        let local = state_dir.join(fname);
        if local.is_file() {
            if !backed_up_any {
                let _ = fs::create_dir_all(&backup_dir);
                backed_up_any = true;
            }
            let _ = fs::copy(&local, backup_dir.join(fname));
        }
    }
    if state_dir.join("custom_tabs").is_dir() {
        if !backed_up_any {
            let _ = fs::create_dir_all(&backup_dir);
        }
        let _ = copy_dir_recursive_safe(
            &state_dir.join("custom_tabs"),
            &backup_dir.join("custom_tabs"),
        );
    }

    let mut restored = 0usize;
    let mut restored_modules_explicit = false;
    let allowed: HashSet<&str> = PORTABLE_DATA_FILES.iter().copied().collect();
    for (fname, content) in &bundle.files {
        if fname == "schema/enabled-modules.json" {
            if let Ok(parsed) = serde_json::from_str::<WorkspaceModulesState>(content) {
                let _ = save_workspace_modules(repo_root, &parsed.enabled_modules, true);
                restored_modules_explicit = true;
                restored += 1;
            }
            continue;
        }
        if fname == "wiki/manifest.json" {
            let wm = crate::wiki_hub::wiki_manifest_path(repo_root);
            if let Some(parent) = wm.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&wm, content).map_err(|e| format!("還原 wiki/manifest.json 失敗：{e}"))?;
            restored += 1;
            continue;
        }
        if !allowed.contains(fname.as_str()) {
            continue;
        }
        fs::write(state_dir.join(fname), content)
            .map_err(|e| format!("還原 {fname} 失敗：{e}"))?;
        restored += 1;
    }

    if !bundle.custom_tabs.is_empty() {
        let ct_root = state_dir.join("custom_tabs");
        fs::create_dir_all(&ct_root).map_err(|e| format!("建立 custom_tabs 失敗：{e}"))?;
        for (rel_key, content) in &bundle.custom_tabs {
            let clean = rel_key.trim_start_matches('/');
            if clean.is_empty() || clean.contains("..") {
                continue;
            }
            let dst = ct_root.join(clean);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("建立 custom_tabs 子目錄失敗：{e}"))?;
            }
            fs::write(&dst, content).map_err(|e| format!("還原 custom_tabs/{clean} 失敗：{e}"))?;
            restored += 1;
        }
    }

    if let Some(ref prof) = bundle.jira_profile {
        crate::jira::merge_jira_profile_portable(repo_root, prof)?;
        restored += 1;
    }
    if let Some(ref prof) = bundle.gitlab_profile {
        crate::gitlab::merge_gitlab_profile_portable(repo_root, prof)?;
        restored += 1;
    }

    if !restored_modules_explicit {
        // 向下相容舊版 Drive 快照：依據還原出的工作區資料自動啟用對應分頁
        let mut inferred = Vec::new();
        if bundle.files.contains_key("calendar.json") || bundle.files.contains_key("gcal_store.json") {
            inferred.push("calendar".to_string());
        }
        if bundle.gitlab_profile.is_some() {
            inferred.push("gitlab".to_string());
        }
        if bundle.jira_profile.is_some() {
            inferred.push("jira".to_string());
        }
        if bundle.files.contains_key("pikmin.json") {
            inferred.push("pikmin".to_string());
        }
        if !inferred.is_empty() {
            let _ = save_workspace_modules(repo_root, &inferred, true);
        }
    }

    Ok(restored)
}

fn copy_dir_recursive_safe(src: &Path, dst: &Path) -> Result<usize, String> {
    if !src.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(dst).map_err(|e| format!("建立目錄失敗（{}）：{e}", dst.display()))?;
    let mut count = 0usize;
    let entries = fs::read_dir(src).map_err(|e| format!("讀取目錄失敗：{e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        let target = dst.join(&name);
        if p.is_dir() {
            count += copy_dir_recursive_safe(&p, &target)?;
        } else if p.is_file() {
            fs::copy(&p, &target).map_err(|e| format!("複製檔案失敗（{name_str}）：{e}"))?;
            count += 1;
        }
    }
    Ok(count)
}

/// 匯出可攜式工作區資料至指定暫存目錄（嚴格排除任何 PAT / Secret / Bridge Token）
pub fn export_portable_workspace_data(repo_root: &Path, dst_dir: &Path) -> Result<usize, String> {
    if dst_dir.exists() {
        let _ = fs::remove_dir_all(dst_dir);
    }
    fs::create_dir_all(dst_dir).map_err(|e| format!("建立可攜式暫存目錄失敗：{e}"))?;

    let state_dir = repo_root.join(".nina-sui");
    let mut count = 0usize;

    for fname in PORTABLE_DATA_FILES {
        let src = state_dir.join(fname);
        if src.is_file() {
            fs::copy(&src, dst_dir.join(fname))
                .map_err(|e| format!("匯出 {fname} 失敗：{e}"))?;
            count += 1;
        }
    }

    let custom_tabs_src = state_dir.join("custom_tabs");
    if custom_tabs_src.is_dir() {
        count += copy_dir_recursive_safe(&custom_tabs_src, &dst_dir.join("custom_tabs"))?;
    }

    // 去敏後的 Jira / GitLab Profile（絕不寫入任何 secret / token）
    let jira_prof = crate::jira::export_jira_profile_portable(repo_root);
    if !jira_prof.base_url.is_empty() {
        let raw = serde_json::to_string_pretty(&jira_prof).map_err(|e| e.to_string())?;
        fs::write(dst_dir.join("jira_profile.json"), raw)
            .map_err(|e| format!("寫入 jira_profile.json 失敗：{e}"))?;
        count += 1;
    }

    let gitlab_prof = crate::gitlab::export_gitlab_profile_portable(repo_root);
    if !gitlab_prof.base_url.is_empty() {
        let raw = serde_json::to_string_pretty(&gitlab_prof).map_err(|e| e.to_string())?;
        fs::write(dst_dir.join("gitlab_profile.json"), raw)
            .map_err(|e| format!("寫入 gitlab_profile.json 失敗：{e}"))?;
        count += 1;
    }

    Ok(count)
}

/// 從已下載的可攜式目錄安全還原至本機 `.nina-sui/`（還原前自動先備份本機舊檔，且絕不覆寫本機既有 PAT）
pub fn import_portable_workspace_data(repo_root: &Path, src_dir: &Path) -> Result<usize, String> {
    if !src_dir.is_dir() {
        return Ok(0);
    }
    let state_dir = repo_root.join(".nina-sui");
    fs::create_dir_all(&state_dir).map_err(|e| format!("建立 .nina-sui 目錄失敗：{e}"))?;

    // 先建立本機備份快照 .nina-sui/backup-YYYYMMDD-HHMMSS/
    let ts = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let backup_dir = state_dir.join(format!("backup-{ts}"));
    let mut backed_up_any = false;
    for fname in PORTABLE_DATA_FILES {
        let local = state_dir.join(fname);
        if local.is_file() {
            if !backed_up_any {
                let _ = fs::create_dir_all(&backup_dir);
                backed_up_any = true;
            }
            let _ = fs::copy(&local, backup_dir.join(fname));
        }
    }
    if state_dir.join("custom_tabs").is_dir() {
        if !backed_up_any {
            let _ = fs::create_dir_all(&backup_dir);
        }
        let _ = copy_dir_recursive_safe(&state_dir.join("custom_tabs"), &backup_dir.join("custom_tabs"));
    }

    let mut restored = 0usize;
    for fname in PORTABLE_DATA_FILES {
        let src = src_dir.join(fname);
        if src.is_file() {
            fs::copy(&src, state_dir.join(fname))
                .map_err(|e| format!("還原 {fname} 失敗：{e}"))?;
            restored += 1;
        }
    }

    let custom_tabs_in = src_dir.join("custom_tabs");
    if custom_tabs_in.is_dir() {
        restored += copy_dir_recursive_safe(&custom_tabs_in, &state_dir.join("custom_tabs"))?;
    }

    // 安全合併非機敏設定（保留本機既有 PAT/secret）
    let jira_prof_path = src_dir.join("jira_profile.json");
    if jira_prof_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&jira_prof_path) {
            if let Ok(prof) = serde_json::from_str::<crate::jira::JiraProfilePortable>(&raw) {
                crate::jira::merge_jira_profile_portable(repo_root, &prof)?;
                restored += 1;
            }
        }
    }

    let gitlab_prof_path = src_dir.join("gitlab_profile.json");
    if gitlab_prof_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&gitlab_prof_path) {
            if let Ok(prof) = serde_json::from_str::<crate::gitlab::GitLabProfilePortable>(&raw) {
                crate::gitlab::merge_gitlab_profile_portable(repo_root, &prof)?;
                restored += 1;
            }
        }
    }

    Ok(restored)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiTemplatesResponse {
    pub wiki_folder_name: String,
    pub wiki_folder_id: Option<String>,
    pub last_wiki_synced_at: Option<String>,
    pub gem_instructions: String,
    pub mobile_shortcut_text: String,
    pub remote_skill_md: String,
}

pub fn build_wiki_templates(repo_root: &Path) -> WikiTemplatesResponse {
    let state = load_sync_state(repo_root);
    let gem_instructions = format!(
        "你是我的個人工程知識與工作脈絡助理（Nina Wiki）。\n\
         每次回答我的問題前，請務必優先使用 @Google Drive 搜尋並閱讀 `{}` 資料夾中的 `00-MASTER-WIKI.md`。\n\
         若需要更詳細的任務進度、GitLab 資訊或技術筆記，請接著讀取同一資料夾內的：\n\
         - `01-WORK-TRACKER.md`（近期工作清單、Jira 卡片與 Sub-tasks 完成度）\n\
         - `02-GITLAB-DEV.md`（公司 GitLab 伺服器與開發專案資訊）\n\
         - `03-ZDOC-INDEX.md`（zdoc 技術筆記索引與摘要）\n\
         - `04-INBOX-UPDATES/`（其他遠端 Server Antigravity 近期回寫的測試與維運紀錄）\n\
         回答時請以繁體中文精簡列出結論、單號與來源檔名；若知識庫尚未收錄，請明確說明不要臆測。",
        NINA_WIKI_DRIVE_FOLDER
    );

    let mobile_shortcut_text = format!(
        "請用 @Google Drive 查 {}/00-MASTER-WIKI.md 回答：",
        NINA_WIKI_DRIVE_FOLDER
    );

    let remote_skill_md = format!(
        "---\n\
         name: nina-sui-wiki\n\
         description: 跨主機查詢與回寫 nina-sui 整理之個人工作知識庫（Google Drive `nina-sui-wiki/`）\n\
         ---\n\n\
         # nina-sui 跨機共用知識庫（Google Drive）\n\n\
         ## 查詢脈絡（Read）\n\
         1. 使用 Google Drive 工具搜尋資料夾 `{folder}`，優先讀取 `00-MASTER-WIKI.md` 掌握目前進行中工作、Jira 單號與專案脈絡。\n\
         2. 視需求進一步讀取 `01-WORK-TRACKER.md`、`02-GITLAB-DEV.md`、`03-ZDOC-INDEX.md` 或 `zdoc/` 原始筆記。\n\n\
         ## 補充回寫（Append-Only Write-Back）\n\
         完成跨系統測試、SSH 排錯或專案調整後，若產生值得長期留存的結論：\n\
         1. **嚴禁直接覆蓋** `00-MASTER-WIKI.md`（避免與主機同步衝突）。\n\
         2. 請在 `{folder}/04-INBOX-UPDATES/` 新增一份獨立 Markdown 檔：\n\
            `YYYY-MM-DD-<hostname>-<topic>.md`\n\
         3. 檔案開頭簡明記載：日期、主機名稱、相關 Jira/MR 單號、結論與後續建議。\n\
         4. **嚴禁寫入任何 PAT、密碼、Private Key 或內部 Token**。\n",
        folder = NINA_WIKI_DRIVE_FOLDER
    );

    WikiTemplatesResponse {
        wiki_folder_name: NINA_WIKI_DRIVE_FOLDER.to_string(),
        wiki_folder_id: state.wiki_folder_id,
        last_wiki_synced_at: state.last_wiki_synced_at,
        gem_instructions,
        mobile_shortcut_text,
        remote_skill_md,
    }
}

fn extract_markdown_summary(path: &Path) -> (String, String) {
    let Ok(raw) = fs::read_to_string(path) else {
        return (String::new(), String::new());
    };
    let mut heading = String::new();
    let mut snippet_lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if heading.is_empty() && trimmed.starts_with('#') {
            heading = trimmed.trim_start_matches('#').trim().to_string();
            continue;
        }
        if !trimmed.starts_with("```") && !trimmed.starts_with("---") {
            snippet_lines.push(trimmed);
            if snippet_lines.len() >= 2 {
                break;
            }
        }
    }
    let snippet: String = snippet_lines.join(" ").chars().take(160).collect();
    (heading, snippet)
}

/// 產出結構化跨端共享知識庫 `nina-sui-wiki/`（絕不包含任何 PAT / Secret）
pub fn build_nina_wiki_export(
    repo_root: &Path,
    zdoc_root: &Path,
    out_dir: &Path,
) -> Result<Vec<(String, PathBuf, String)>, String> {
    if out_dir.exists() {
        let _ = fs::remove_dir_all(out_dir);
    }
    fs::create_dir_all(out_dir.join("04-INBOX-UPDATES"))
        .map_err(|e| format!("建立 Wiki 匯出目錄失敗：{e}"))?;

    let now_str = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();

    // 1. 整理近期工作紀錄（calendar.json，取最近 14 天有內容的日期）
    let cal_path = repo_root.join(".nina-sui/calendar.json");
    let mut recent_days_md = Vec::new();
    let mut latest_work_bullets = Vec::new();
    if let Ok(raw) = fs::read_to_string(&cal_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(records) = val.get("records").and_then(|v| v.as_object()) {
                let mut dates: Vec<&String> = records.keys().collect();
                dates.sort();
                dates.reverse();
                for date in dates.into_iter().take(14) {
                    let Some(rec) = records.get(date) else {
                        continue;
                    };
                    let mut day_lines = Vec::new();
                    if let Some(items) = rec.get("workItems").and_then(|v| v.as_array()) {
                        for it in items {
                            let title = it.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                            if title.is_empty() {
                                continue;
                            }
                            let done = it.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
                            let subs = it.get("subtasks").and_then(|v| v.as_array());
                            let sub_info = match subs {
                                Some(arr) if !arr.is_empty() => {
                                    let done_n = arr
                                        .iter()
                                        .filter(|s| {
                                            s.get("done").and_then(|v| v.as_bool()).unwrap_or(false)
                                        })
                                        .count();
                                    format!("（Sub-tasks {done_n}/{}）", arr.len())
                                }
                                _ => String::new(),
                            };
                            let line = format!(
                                "- [{}] {}{}",
                                if done { "x" } else { " " },
                                title,
                                sub_info
                            );
                            if latest_work_bullets.len() < 12 {
                                latest_work_bullets.push(format!("[{date}] {title}{sub_info}"));
                            }
                            day_lines.push(line);
                            if let Some(arr) = subs {
                                for s in arr {
                                    let st = s.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                                    let sd = s.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
                                    if !st.is_empty() {
                                        day_lines.push(format!(
                                            "  - [{}] {}",
                                            if sd { "x" } else { " " },
                                            st
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    if !day_lines.is_empty() {
                        recent_days_md.push(format!("## {date}\n\n{}", day_lines.join("\n")));
                    }
                }
            }
        }
    }

    // 2. 整理去敏 Jira / GitLab 開發脈絡（絕不含 PAT / Secret）
    let jira_prof = crate::jira::export_jira_profile_portable(repo_root);
    let gitlab_prof = crate::gitlab::export_gitlab_profile_portable(repo_root);

    // 3. 掃描 zdoc 目錄樹與摘要
    let canon_zdoc = zdoc_root
        .canonicalize()
        .unwrap_or_else(|_| zdoc_root.to_path_buf());
    let mut zdoc_files = Vec::new();
    if canon_zdoc.is_dir() {
        collect_files_recursive(&canon_zdoc, &canon_zdoc, &mut zdoc_files);
        zdoc_files.sort_by(|a, b| a.0.cmp(&b.0));
    }

    let mut zdoc_index_lines = Vec::new();
    for (rel, phys) in &zdoc_files {
        let lower = rel.to_lowercase();
        if lower.ends_with(".md") || lower.ends_with(".txt") {
            let (heading, snippet) = extract_markdown_summary(phys);
            let title_part = if heading.is_empty() {
                String::new()
            } else {
                format!(" — **{heading}**")
            };
            let snip_part = if snippet.is_empty() {
                String::new()
            } else {
                format!("\n  > {snippet}")
            };
            zdoc_index_lines.push(format!("- `{rel}`{title_part}{snip_part}"));
        } else {
            zdoc_index_lines.push(format!("- `{rel}`"));
        }
    }

    let work_tracker_md = format!(
        "# 01 · 工作追蹤與近期進度（Work Tracker）\n\n\
         - 更新時間：{now_str}\n\
         - Jira 伺服器：{}\n\
         - 預設查詢 JQL：`{}`\n\n\
         {}\n",
        if jira_prof.base_url.is_empty() {
            "（尚未設定）"
        } else {
            &jira_prof.base_url
        },
        jira_prof.default_jql,
        if recent_days_md.is_empty() {
            "（尚無近期工作清單紀錄）".to_string()
        } else {
            recent_days_md.join("\n\n")
        }
    );

    let gitlab_dev_md = format!(
        "# 02 · GitLab 開發環境與專案指引\n\n\
         - 更新時間：{now_str}\n\
         - 自架 GitLab 伺服器：{}\n\
         - 預設群組篩選：{}\n\n\
         > 本檔案已自動去敏，絕不包含任何 Personal Access Token 或密碼。\n",
        if gitlab_prof.base_url.is_empty() {
            "（尚未設定）"
        } else {
            &gitlab_prof.base_url
        },
        if gitlab_prof.default_group.is_empty() {
            "全部群組"
        } else {
            &gitlab_prof.default_group
        }
    );

    let zdoc_index_md = format!(
        "# 03 · zdoc 技術筆記目錄索引（共 {} 檔）\n\n\
         - 更新時間：{now_str}\n\n\
         {}\n",
        zdoc_files.len(),
        if zdoc_index_lines.is_empty() {
            "（目前 zdoc 目錄尚無文件）".to_string()
        } else {
            zdoc_index_lines.join("\n")
        }
    );

    let inbox_readme_md = "# 04 · 遠端 Antigravity 回寫收件匣（Append-Only Inbox）\n\n\
        遠端 Server 上的 Antigravity 完成測試、排錯或專案變更後，請在此資料夾新增獨立的 Markdown 紀錄檔：\n\n\
        - 命名規則：`YYYY-MM-DD-<hostname>-<topic>.md`\n\
        - 原則：只新增、不覆寫既有的 `00-MASTER-WIKI.md`，徹底避免跨機同步衝突。\n\
        - 主機端可隨時在 nina-sui 點擊「拉取遠端回寫 Inbox」，將本目錄新檔匯入本地 `zdoc/inbox/`。\n\
        - 安全規範：嚴禁寫入任何 Token、PAT、密碼或金鑰。\n"
        .to_string();

    let master_wiki_md = format!(
        "# nina-sui 跨端知識庫總覽（Master Wiki）\n\n\
         > 專為手機 Gemini App（`@Google Drive` / `Nina Wiki` Gem）與遠端 Server Antigravity 設計的精簡總覽檔。\n\
         > 最後同步時間：{now_str}\n\n\
         ## 一、開發與追蹤系統\n\
         - **Jira**：{}\n\
         - **GitLab**：{}\n\
         - **zdoc 筆記總數**：{} 檔（詳見 `03-ZDOC-INDEX.md`）\n\n\
         ## 二、近期工作清單與進度焦點\n\
         {}\n\n\
         ## 三、知識庫檔案導覽\n\
         - `00-MASTER-WIKI.md`：本總覽頁（手機 Gemini 優先閱讀）\n\
         - `01-WORK-TRACKER.md`：近 14 天工作項目與 Sub-tasks 詳細紀錄\n\
         - `02-GITLAB-DEV.md`：公司 GitLab 環境與群組設定\n\
         - `03-ZDOC-INDEX.md`：所有 zdoc 技術筆記標題與摘要索引\n\
         - `04-INBOX-UPDATES/`：遠端 Antigravity 新增結論回寫收件匣\n",
        if jira_prof.base_url.is_empty() {
            "未設定"
        } else {
            &jira_prof.base_url
        },
        if gitlab_prof.base_url.is_empty() {
            "未設定"
        } else {
            &gitlab_prof.base_url
        },
        zdoc_files.len(),
        if latest_work_bullets.is_empty() {
            "- 尚無近期工作項目紀錄".to_string()
        } else {
            latest_work_bullets
                .into_iter()
                .map(|b| format!("- {b}"))
                .collect::<Vec<_>>()
                .join("\n")
        }
    );

    let mut files_to_write: Vec<(String, String)> = vec![
        ("00-MASTER-WIKI.md".to_string(), master_wiki_md),
        ("01-WORK-TRACKER.md".to_string(), work_tracker_md),
        ("02-GITLAB-DEV.md".to_string(), gitlab_dev_md),
        ("03-ZDOC-INDEX.md".to_string(), zdoc_index_md),
        ("04-INBOX-UPDATES/README.md".to_string(), inbox_readme_md),
    ];

    // 自動匯入可擴充統一 Wiki-Doc（.nina-sui/wiki/{00-WIKI-CATALOG.md, gitlab/*, jira/*}）
    let local_wiki_root = crate::wiki_hub::wiki_root_dir(repo_root);
    if local_wiki_root.is_dir() {
        let mut wiki_tree = BTreeMap::new();
        let _ = collect_text_tree_btreemap(&local_wiki_root, &local_wiki_root, &mut wiki_tree);
        for (rel, content) in wiki_tree {
            if rel.ends_with(".md") {
                files_to_write.push((rel, content));
            }
        }
    }

    let mut out = Vec::with_capacity(files_to_write.len());
    for (rel, content) in files_to_write {
        let p = out_dir.join(&rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("建立 Wiki 子目錄失敗：{e}"))?;
        }
        // 計算指紋時忽略「更新時間 / 最後同步時間」行，讓內容未變動時 hash 保持穩定（0 API 呼叫）
        let normalized_for_hash: String = content
            .lines()
            .filter(|l| {
                !l.starts_with("- 更新時間：")
                    && !l.starts_with("> 最後同步時間：")
                    && !l.starts_with("- 最後更新：")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let hash = content_fingerprint(normalized_for_hash.as_bytes());
        fs::write(&p, &content).map_err(|e| format!("寫入 Wiki 檔 {rel} 失敗：{e}"))?;
        out.push((rel, p, hash));
    }

    Ok(out)
}

#[cfg(test)]
mod portable_sync_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn portable_export_strips_secrets_and_restore_preserves_local_pats() {
        let src_repo = tempdir().unwrap();
        let staging = tempdir().unwrap();
        let dst_repo = tempdir().unwrap();

        crate::jira::update_jira_config(
            src_repo.path(),
            crate::jira::UpdateJiraConfigRequest {
                base_url: "https://jira.corp.internal".to_string(),
                auth_mode: "pat".to_string(),
                username: Some("yan".to_string()),
                secret: Some("JIRA-SUPER-SECRET-TOKEN".to_string()),
                clear_secret: false,
                default_jql: None,
                ignore_tls_errors: true,
                api_version: Some("2".to_string()),
            },
        )
        .unwrap();
        crate::gitlab::update_gitlab_config(
            src_repo.path(),
            crate::gitlab::UpdateGitLabConfigRequest {
                base_url: "https://gitlab.corp.internal".to_string(),
                token: Some("GLPAT-SUPER-SECRET-9999".to_string()),
                clear_token: false,
                ignore_tls_errors: true,
                default_group: Some("ieinbuis".to_string()),
            },
        )
        .unwrap();
        fs::write(
            src_repo.path().join(".nina-sui/calendar.json"),
            r#"{"records":{}}"#,
        )
        .unwrap();

        let exported = export_portable_workspace_data(src_repo.path(), staging.path()).unwrap();
        assert!(exported >= 3);
        assert!(!staging.path().join("jira_config.json").exists());
        assert!(!staging.path().join("gitlab_config.json").exists());
        let jira_prof_raw = fs::read_to_string(staging.path().join("jira_profile.json")).unwrap();
        let gitlab_prof_raw =
            fs::read_to_string(staging.path().join("gitlab_profile.json")).unwrap();
        assert!(!jira_prof_raw.contains("JIRA-SUPER-SECRET-TOKEN"));
        assert!(!gitlab_prof_raw.contains("GLPAT-SUPER-SECRET-9999"));

        crate::gitlab::update_gitlab_config(
            dst_repo.path(),
            crate::gitlab::UpdateGitLabConfigRequest {
                base_url: String::new(),
                token: Some("LOCAL-NEW-MACHINE-PAT".to_string()),
                clear_token: false,
                ignore_tls_errors: false,
                default_group: None,
            },
        )
        .unwrap();

        let restored = import_portable_workspace_data(dst_repo.path(), staging.path()).unwrap();
        assert!(restored >= 3);
        assert!(dst_repo.path().join(".nina-sui/calendar.json").is_file());
        let dst_gl = crate::gitlab::load_gitlab_config(dst_repo.path());
        assert_eq!(dst_gl.base_url, "https://gitlab.corp.internal");
        assert_eq!(dst_gl.token.as_deref(), Some("LOCAL-NEW-MACHINE-PAT"));
    }

    #[test]
    fn workspace_bundle_is_deterministic_strips_secrets_and_restores_cleanly() {
        let src_repo = tempdir().unwrap();
        let dst_repo = tempdir().unwrap();

        crate::gitlab::update_gitlab_config(
            src_repo.path(),
            crate::gitlab::UpdateGitLabConfigRequest {
                base_url: "https://gitlab.ieisw3.com:8000".to_string(),
                token: Some("glpat-NEVER-UPLOAD-ME-1234".to_string()),
                clear_token: false,
                ignore_tls_errors: true,
                default_group: Some("ieinbuis".to_string()),
            },
        )
        .unwrap();
        fs::write(
            src_repo.path().join(".nina-sui/calendar.json"),
            r#"{"records":{"2026-12-08":{"workItems":[{"title":"測試單檔快照"}]}}}"#,
        )
        .unwrap();

        let (raw1, hash1, cnt1) = export_portable_workspace_bundle(src_repo.path()).unwrap();
        let (_raw2, hash2, cnt2) = export_portable_workspace_bundle(src_repo.path()).unwrap();
        assert_eq!(hash1, hash2);
        assert_eq!(cnt1, cnt2);
        assert!(cnt1 >= 2);
        assert!(!raw1.contains("glpat-NEVER-UPLOAD-ME-1234"));

        let restored = import_portable_workspace_bundle(dst_repo.path(), &raw1).unwrap();
        assert!(restored >= 2);
        let cal = fs::read_to_string(dst_repo.path().join(".nina-sui/calendar.json")).unwrap();
        assert!(cal.contains("測試單檔快照"));
        let dst_gl = crate::gitlab::load_gitlab_config(dst_repo.path());
        assert_eq!(dst_gl.base_url, "https://gitlab.ieisw3.com:8000");
        assert!(dst_gl.token.is_none());
    }

    #[test]
    fn wiki_export_builds_structured_docs_without_secrets() {
        let repo = tempdir().unwrap();
        let zdoc = tempdir().unwrap();
        let out = tempdir().unwrap();

        fs::create_dir_all(zdoc.path().join("nina-sui")).unwrap();
        fs::write(
            zdoc.path().join("nina-sui/guide.md"),
            "# 架構說明\n這是一份測試筆記。\n",
        )
        .unwrap();
        crate::gitlab::update_gitlab_config(
            repo.path(),
            crate::gitlab::UpdateGitLabConfigRequest {
                base_url: "https://gitlab.ieisw3.com:8000".to_string(),
                token: Some("glpat-SECRET-DO-NOT-LEAK".to_string()),
                clear_token: false,
                ignore_tls_errors: true,
                default_group: None,
            },
        )
        .unwrap();

        let files = build_nina_wiki_export(repo.path(), zdoc.path(), out.path()).unwrap();
        assert_eq!(files.len(), 5);
        for (_rel, phys, _hash) in &files {
            let text = fs::read_to_string(phys).unwrap();
            assert!(!text.contains("glpat-SECRET-DO-NOT-LEAK"));
        }
        let idx = fs::read_to_string(out.path().join("03-ZDOC-INDEX.md")).unwrap();
        assert!(idx.contains("nina-sui/guide.md"));
        assert!(idx.contains("架構說明"));
    }
}
