use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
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
    #[serde(default)]
    pub last_synced_at: Option<String>,
    /// Key 為相對於 zdoc_root 的路徑（如 `A/notes.md`）
    #[serde(default)]
    pub synced_files: HashMap<String, SyncedFileRecord>,
}

fn default_remote_folder() -> String {
    "zdoc".to_string()
}

impl Default for GDriveSyncState {
    fn default() -> Self {
        Self {
            remote_folder_name: default_remote_folder(),
            remote_folder_id: None,
            last_synced_at: None,
            synced_files: HashMap::new(),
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
) -> std::io::Result<GDriveSyncPlan> {
    let mut state = load_sync_state(repo_root);
    let clean_name = remote_folder_name.trim();
    state.remote_folder_name = if clean_name.is_empty() {
        default_remote_folder()
    } else {
        clean_name.to_string()
    };
    state.remote_folder_id = remote_folder_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    save_sync_state(repo_root, &state)?;
    Ok(build_sync_plan(repo_root, zdoc_root, None))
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
        if let Ok(entries) = fs::read_dir(&canon_zdoc) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || !path.is_dir() {
                    continue;
                }
                subdirs.push((name, path));
            }
        }
        subdirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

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

    GDriveSyncPlan {
        zdoc_root: canon_zdoc.to_string_lossy().to_string(),
        remote_folder_name: state.remote_folder_name,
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
                if name.starts_with('.') || !path.is_dir() {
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
