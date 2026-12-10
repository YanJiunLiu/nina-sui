use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;
use thiserror::Error;

use crate::antigravity::{
    clean_user_prompt, format_model_name, is_ignored_brain_entry, short_conversation_id,
};
use crate::settings::{
    color_for_zdoc_group, resolve_user_path, FolderGroup, SettingsResponse, WorkspaceSettings,
    GROUP_CONVERSATIONS, GROUP_ZDOC_PREFIX,
};

static TEMP_WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Error, Debug)]
pub enum StaticStoreError {
    #[error("不合法的虛擬路徑: {0}")]
    InvalidPath(String),

    #[error("找不到指定的靜態檔案或目錄: {0}")]
    NotFound(String),

    #[error("目標檔案已存在: {0}")]
    AlreadyExists(String),

    #[error("該檔案類型不支援文字編輯: {0}")]
    NotEditable(String),

    #[error("受保護的系統目錄無法直接刪除: {0}")]
    Protected(String),

    #[error("IO 錯誤: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticTreeResponse {
    pub roots: Vec<StaticTreeNode>,
    pub groups: Vec<FolderGroup>,
    pub zdoc_groups: Vec<String>,
    pub total_files: usize,
    pub antigravity_home: Option<String>,
    pub zdoc_root: String,
    #[serde(default)]
    pub unified_data_root: String,
    pub antigravity_connected: bool,
    #[serde(default)]
    pub remote_sources: Vec<crate::remote_sources::RemoteSourcePublic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticTreeNode {
    pub id: String,
    pub name: String,
    pub path: String,
    pub physical_path: Option<String>,
    pub kind: String,
    pub source: String,
    pub file_type: Option<String>,
    pub size: u64,
    pub modified_at: String,
    pub file_count: usize,
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    pub deletable: bool,
    pub children: Vec<StaticTreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticOutlineResponse {
    pub book_title: String,
    pub generated_at: String,
    pub groups: Vec<FolderGroup>,
    pub chapters: Vec<OutlineChapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineChapter {
    pub chapter_number: usize,
    pub id: String,
    pub title: String,
    pub folder_path: String,
    pub source: String,
    pub group_id: String,
    pub group_name: String,
    pub group_color: String,
    pub group_icon: String,
    pub overview: String,
    pub item_count: usize,
    pub sub_chapters: Vec<OutlineSubChapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineSubChapter {
    pub number: String,
    pub id: String,
    pub title: String,
    pub path: String,
    pub kind: String,
    pub file_type: Option<String>,
    pub summary: String,
    pub key_points: Vec<String>,
    pub word_count: usize,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticFileResponse {
    pub path: String,
    pub name: String,
    pub chapter: String,
    pub source: String,
    pub file_type: String,
    pub language: String,
    pub mime_type: String,
    pub size: u64,
    pub modified_at: String,
    pub editable: bool,
    pub content: Option<String>,
    pub raw_url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticWriteResponse {
    pub ok: bool,
    pub path: String,
    pub size: u64,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyToZdocResponse {
    pub ok: bool,
    pub source_path: String,
    pub target_path: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticDeleteResponse {
    pub ok: bool,
    pub path: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticBatchDeleteFailure {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticBatchDeleteResponse {
    pub ok: bool,
    pub deleted: Vec<String>,
    pub failed: Vec<StaticBatchDeleteFailure>,
    pub deleted_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFolderResponse {
    pub ok: bool,
    pub path: String,
    pub name: String,
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticRenameResponse {
    pub ok: bool,
    pub old_path: String,
    pub new_path: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticSearchHit {
    pub path: String,
    pub name: String,
    pub title: String,
    pub chapter: String,
    pub group_id: String,
    pub group_name: String,
    pub file_type: String,
    pub snippet: String,
    pub match_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticSearchResponse {
    pub query: String,
    pub hits: Vec<StaticSearchHit>,
}

#[derive(Debug, Default, Deserialize)]
struct SimpleFrontmatter {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

fn parse_simple_frontmatter(raw: &str) -> (Option<SimpleFrontmatter>, &str) {
    let trimmed = raw.trim_start_matches('\u{feff}');
    let Some(rest) = trimmed
        .strip_prefix("---\r\n")
        .or_else(|| trimmed.strip_prefix("---\n"))
    else {
        return (None, raw);
    };

    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        let stripped = line.trim();
        if stripped == "---" {
            let yaml_part = &rest[..offset];
            let body = &rest[offset + line.len()..];
            let parsed = serde_yaml::from_str::<SimpleFrontmatter>(yaml_part).ok();
            return (parsed, body);
        }
        offset += line.len();
    }

    (None, raw)
}

#[derive(Debug, Clone, Copy)]
pub struct FileTypeInfo {
    pub file_type: &'static str,
    pub language: &'static str,
    pub mime_type: &'static str,
    pub editable: bool,
}

#[derive(Debug, Clone)]
struct RootSpec {
    id: String,
    name: String,
    virtual_path: String,
    physical_dir: PathBuf,
    source: String,
    direct_files_only: bool,
    is_antigravity_brain: bool,
    deletable: bool,
    group_id: String,
    group_name: String,
    group_color: String,
    group_icon: String,
}

#[derive(Debug, Clone)]
pub struct StaticStore {
    repo_root: PathBuf,
    fallback_antigravity_home: Option<PathBuf>,
    settings: Arc<RwLock<WorkspaceSettings>>,
    tree_cache: Arc<RwLock<Option<(std::time::Instant, StaticTreeResponse)>>>,
    outline_cache: Arc<RwLock<Option<(std::time::Instant, StaticOutlineResponse)>>>,
}

impl StaticStore {
    pub fn new(
        repo_root: PathBuf,
        antigravity_home: Option<PathBuf>,
        custom_static_dir: Option<PathBuf>,
    ) -> Self {
        let settings = WorkspaceSettings::load_or_default(
            &repo_root,
            antigravity_home.as_deref(),
            custom_static_dir.as_deref(),
        );
        Self {
            repo_root,
            fallback_antigravity_home: antigravity_home,
            settings: Arc::new(RwLock::new(settings)),
            tree_cache: Arc::new(RwLock::new(None)),
            outline_cache: Arc::new(RwLock::new(None)),
        }
    }

    /// 清除記憶體中的目錄樹與書本大綱快取（任何檔案異動或手動刷新時呼叫）
    pub fn invalidate_cache(&self) {
        if let Ok(mut g) = self.tree_cache.write() {
            *g = None;
        }
        if let Ok(mut g) = self.outline_cache.write() {
            *g = None;
        }
    }

    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }

    pub fn settings(&self) -> WorkspaceSettings {
        self.settings.read().unwrap().clone()
    }

    pub fn settings_response(&self) -> SettingsResponse {
        let guard = self.settings.read().unwrap();
        guard.build_response(&self.repo_root, self.fallback_antigravity_home.as_deref())
    }

    /// 更新工作區設定（包含 Antigravity 目錄、zdoc 路徑與自訂資料夾）
    pub fn update_settings(
        &self,
        mut new_settings: WorkspaceSettings,
    ) -> Result<SettingsResponse, StaticStoreError> {
        new_settings.save(&self.repo_root, self.fallback_antigravity_home.as_deref())?;
        let response =
            new_settings.build_response(&self.repo_root, self.fallback_antigravity_home.as_deref());
        {
            let mut guard = self.settings.write().unwrap();
            *guard = new_settings;
        }
        self.invalidate_cache();
        Ok(response)
    }

    /// 快速指派單一資料夾至指定類群
    pub fn set_folder_group(
        &self,
        folder_id: &str,
        group_id: &str,
    ) -> Result<SettingsResponse, StaticStoreError> {
        let clean_folder = folder_id.trim();
        let clean_group = group_id.trim();
        if clean_folder.is_empty() || clean_group.is_empty() {
            return Err(StaticStoreError::InvalidPath(
                "資料夾 ID 與類群 ID 不可為空".to_string(),
            ));
        }

        let mut updated = self.settings();
        updated
            .folder_group_map
            .insert(clean_folder.to_string(), clean_group.to_string());
        self.update_settings(updated)
    }

    pub fn antigravity_home(&self) -> Option<PathBuf> {
        let guard = self.settings.read().unwrap();
        guard.resolve_antigravity_home(self.fallback_antigravity_home.as_deref())
    }

    pub fn zdoc_root(&self) -> PathBuf {
        let guard = self.settings.read().unwrap();
        guard.resolve_zdoc_root(&self.repo_root, self.fallback_antigravity_home.as_deref())
    }

    pub fn is_antigravity_connected(&self) -> bool {
        self.antigravity_home()
            .as_ref()
            .map(|p| WorkspaceSettings::is_valid_antigravity_home(p))
            .unwrap_or(false)
    }

    /// 建立固定類群結構樹（附 10 秒記憶體快取，大幅加速 Docker VirtioFS 刷新）
    pub fn build_tree(&self) -> StaticTreeResponse {
        if !cfg!(test) {
            if let Ok(guard) = self.tree_cache.read() {
                if let Some((ts, cached)) = guard.as_ref() {
                    if ts.elapsed() < std::time::Duration::from_secs(10) {
                        return cached.clone();
                    }
                }
            }
        }
        let built = self.build_tree_uncached();
        if !cfg!(test) {
            if let Ok(mut guard) = self.tree_cache.write() {
                *guard = Some((std::time::Instant::now(), built.clone()));
            }
        }
        built
    }

    fn build_tree_uncached(&self) -> StaticTreeResponse {
        let settings = self.settings();
        let (groups, zdoc_groups, conversations, root_specs) =
            self.collect_all_with(&settings);
        let mut roots = Vec::new();
        let mut total_files = 0usize;

        for conv in conversations {
            total_files += 1;
            roots.push(StaticTreeNode {
                id: conv.virtual_path.clone(),
                name: conv.display_name.clone(),
                path: conv.virtual_path.clone(),
                physical_path: Some(conv.physical_path.to_string_lossy().to_string()),
                kind: "file".to_string(),
                source: "conversation".to_string(),
                file_type: Some("markdown".to_string()),
                size: conv.size,
                modified_at: conv.modified_at.clone(),
                file_count: 1,
                group_id: Some(GROUP_CONVERSATIONS.to_string()),
                group_name: Some("conversations（對話紀錄）".to_string()),
                deletable: true,
                children: Vec::new(),
            });
        }

        for spec in root_specs {
            let node = self.build_root_tree_node(&spec);
            total_files += node.file_count;
            roots.push(node);
        }

        let resolved_agy =
            settings.resolve_antigravity_home(self.fallback_antigravity_home.as_deref());
        let agy_connected = resolved_agy
            .as_ref()
            .map(|p| WorkspaceSettings::is_valid_antigravity_home(p))
            .unwrap_or(false);
        let resolved_zdoc =
            settings.resolve_zdoc_root(&self.repo_root, self.fallback_antigravity_home.as_deref());
        let resolved_zdoc_str = resolved_zdoc
            .canonicalize()
            .unwrap_or(resolved_zdoc)
            .to_string_lossy()
            .to_string();
        let unified_root = crate::settings::unified_data_root(&self.repo_root);
        let unified_root_str = unified_root
            .canonicalize()
            .unwrap_or(unified_root)
            .to_string_lossy()
            .to_string();

        StaticTreeResponse {
            roots,
            groups,
            zdoc_groups,
            total_files,
            antigravity_home: resolved_agy.map(|p| {
                p.canonicalize()
                    .unwrap_or(p)
                    .to_string_lossy()
                    .to_string()
            }),
            zdoc_root: resolved_zdoc_str,
            unified_data_root: unified_root_str,
            antigravity_connected: agy_connected,
            remote_sources: Vec::new(),
        }
    }

    /// 建立書本目錄大綱（附 10 秒記憶體快取，大幅加速 F5 刷新）
    pub fn build_outline(&self) -> StaticOutlineResponse {
        if !cfg!(test) {
            if let Ok(guard) = self.outline_cache.read() {
                if let Some((ts, cached)) = guard.as_ref() {
                    if ts.elapsed() < std::time::Duration::from_secs(10) {
                        return cached.clone();
                    }
                }
            }
        }
        let built = self.build_outline_uncached();
        if !cfg!(test) {
            if let Ok(mut guard) = self.outline_cache.write() {
                *guard = Some((std::time::Instant::now(), built.clone()));
            }
        }
        built
    }

    fn build_outline_uncached(&self) -> StaticOutlineResponse {
        let settings = self.settings();
        let (groups, _zdoc_groups, conversations, root_specs) =
            self.collect_all_with(&settings);
        let mut chapters = Vec::new();
        let mut chapter_number = 0usize;

        // 固定第一章：conversations（對話紀錄）
        if !conversations.is_empty() {
            chapter_number += 1;
            let conv_grp = groups
                .iter()
                .find(|g| g.id == GROUP_CONVERSATIONS)
                .cloned()
                .unwrap_or_else(|| FolderGroup {
                    id: GROUP_CONVERSATIONS.to_string(),
                    name: "conversations（對話紀錄）".to_string(),
                    icon: "💬".to_string(),
                    color: "#0891b2".to_string(),
                    order: 1,
                });
            let mut sub_chapters = Vec::new();
            for (sub_idx, conv) in conversations.iter().enumerate() {
                let mut key_points = vec![format!("模型：{}", conv.model)];
                if conv.turn_count > 0 {
                    key_points.push(format!("共 {} 輪提問", conv.turn_count));
                }
                sub_chapters.push(OutlineSubChapter {
                    number: format!("{chapter_number}.{}", sub_idx + 1),
                    id: conv.virtual_path.clone(),
                    title: conv.title.clone(),
                    path: conv.virtual_path.clone(),
                    kind: "file".to_string(),
                    file_type: Some("markdown".to_string()),
                    summary: conv.summary.clone(),
                    key_points,
                    word_count: conv.word_count,
                    modified_at: conv.modified_at.clone(),
                });
            }
            let item_count = sub_chapters.len();
            chapters.push(OutlineChapter {
                chapter_number,
                id: GROUP_CONVERSATIONS.to_string(),
                title: "conversations（對話紀錄）".to_string(),
                folder_path: GROUP_CONVERSATIONS.to_string(),
                source: "conversation".to_string(),
                group_id: conv_grp.id,
                group_name: conv_grp.name,
                group_color: conv_grp.color,
                group_icon: conv_grp.icon,
                overview: format!(
                    "自動串聯 ~/.gemini/antigravity 最近 {} 筆對話紀錄，點擊即可閱讀完整提問、思考與回覆脈絡。",
                    item_count
                ),
                item_count,
                sub_chapters,
            });
        }

        for spec in &root_specs {
            chapter_number += 1;
            let entries = list_direct_entries(
                &spec.physical_dir,
                spec.direct_files_only,
                spec.is_antigravity_brain,
            );

            let mut sub_chapters = Vec::new();
            for (sub_idx, entry_path) in entries.iter().enumerate() {
                let file_name = entry_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let vpath = format!("{}/{}", spec.virtual_path, file_name);
                let number = format!("{chapter_number}.{}", sub_idx + 1);
                let modified_at = path_modified_iso(entry_path);

                if entry_path.is_dir() {
                    let (summary, key_points, word_count) =
                        summarize_subfolder(entry_path, spec.is_antigravity_brain);
                    sub_chapters.push(OutlineSubChapter {
                        number,
                        id: vpath.clone(),
                        title: file_name,
                        path: vpath,
                        kind: "folder".to_string(),
                        file_type: None,
                        summary,
                        key_points,
                        word_count,
                        modified_at,
                    });
                } else {
                    let info = detect_file_type(entry_path);
                    let (title, summary, key_points, word_count) =
                        summarize_file(entry_path, &file_name, info);
                    sub_chapters.push(OutlineSubChapter {
                        number,
                        id: vpath.clone(),
                        title,
                        path: vpath,
                        kind: "file".to_string(),
                        file_type: Some(info.file_type.to_string()),
                        summary,
                        key_points,
                        word_count,
                        modified_at,
                    });
                }
            }

            let item_count = sub_chapters.len();
            let total_nested = count_files_in_root(spec);
            let overview = build_chapter_overview(spec, &sub_chapters, total_nested);

            chapters.push(OutlineChapter {
                chapter_number,
                id: spec.id.clone(),
                title: spec.name.clone(),
                folder_path: spec.virtual_path.clone(),
                source: spec.source.clone(),
                group_id: spec.group_id.clone(),
                group_name: spec.group_name.clone(),
                group_color: spec.group_color.clone(),
                group_icon: spec.group_icon.clone(),
                overview,
                item_count,
                sub_chapters,
            });
        }

        StaticOutlineResponse {
            book_title: "nina-sui · Antigravity 知識與 zdoc 目錄".to_string(),
            generated_at: Utc::now().to_rfc3339(),
            groups,
            chapters,
        }
    }

    /// 讀取單一靜態檔案或虛擬對話紀錄內容與中繼資料
    pub fn read_file(&self, virtual_path: &str) -> Result<StaticFileResponse, StaticStoreError> {
        let clean = sanitize_virtual_path(virtual_path)?;
        if clean.starts_with("conversations/") {
            return self.read_conversation_file(&clean);
        }

        let (spec, physical_path, clean_vpath) = self.resolve_existing_path(&clean)?;
        if !physical_path.is_file() {
            return Err(StaticStoreError::NotFound(clean_vpath));
        }

        let metadata = fs::metadata(&physical_path)?;
        let size = metadata.len();
        let modified_at = metadata
            .modified()
            .ok()
            .map(system_time_to_iso)
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        let name = physical_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let info = detect_file_type(&physical_path);
        let raw_url = format!("/api/static/raw?path={}", percent_encode(&clean_vpath));

        let content = if info.editable {
            match fs::read(&physical_path) {
                Ok(bytes) => Some(String::from_utf8_lossy(&bytes).to_string()),
                Err(e) => return Err(StaticStoreError::Io(e)),
            }
        } else {
            None
        };

        let mut title: Option<String> = None;
        let mut description: Option<String> = None;
        let mut tags: Vec<String> = Vec::new();

        if info.file_type == "markdown" {
            if let Some(ref text) = content {
                let (fm_opt, body) = parse_simple_frontmatter(text);
                if let Some(fm) = fm_opt {
                    if let Some(t) = fm.title.filter(|s| !s.trim().is_empty()) {
                        title = Some(t.trim().to_string());
                    }
                    if let Some(d) = fm.description.filter(|s| !s.trim().is_empty()) {
                        description = Some(d.trim().to_string());
                    }
                    tags = fm.tags;
                }
                if title.is_none() {
                    title = extract_first_h1(body);
                }
            }
        }

        Ok(StaticFileResponse {
            path: clean_vpath,
            name,
            chapter: spec.id,
            source: spec.source,
            file_type: info.file_type.to_string(),
            language: info.language.to_string(),
            mime_type: info.mime_type.to_string(),
            size,
            modified_at,
            editable: info.editable,
            content,
            raw_url,
            title,
            description,
            tags,
        })
    }

    /// 讀取原始位元組（圖片、PDF、檔案下載，或虛擬對話紀錄 Markdown 下載）
    pub fn read_raw_file(&self, virtual_path: &str) -> Result<(Vec<u8>, String), StaticStoreError> {
        let clean = sanitize_virtual_path(virtual_path)?;
        if clean.starts_with("conversations/") {
            let doc = self.read_conversation_file(&clean)?;
            return Ok((
                doc.content.unwrap_or_default().into_bytes(),
                "text/markdown; charset=utf-8".to_string(),
            ));
        }

        let (_spec, physical_path, clean_vpath) = self.resolve_existing_path(&clean)?;
        if !physical_path.is_file() {
            return Err(StaticStoreError::NotFound(clean_vpath));
        }

        let bytes = fs::read(&physical_path)?;
        let info = detect_file_type(&physical_path);
        Ok((bytes, info.mime_type.to_string()))
    }

    /// 原子覆寫已存在的靜態文字檔
    pub fn write_file(
        &self,
        virtual_path: &str,
        content: &str,
    ) -> Result<StaticWriteResponse, StaticStoreError> {
        let (_spec, physical_path, clean_vpath) = self.resolve_existing_path(virtual_path)?;
        if !physical_path.is_file() {
            return Err(StaticStoreError::NotFound(clean_vpath));
        }

        let info = detect_file_type(&physical_path);
        if !info.editable {
            return Err(StaticStoreError::NotEditable(clean_vpath));
        }

        atomic_write(&physical_path, content.as_bytes())?;
        let meta = fs::metadata(&physical_path)?;
        let modified_at = meta
            .modified()
            .ok()
            .map(system_time_to_iso)
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        Ok(StaticWriteResponse {
            ok: true,
            path: clean_vpath,
            size: meta.len(),
            modified_at,
        })
    }

    /// 在靜態資料夾內建立新檔案
    pub fn create_file(
        &self,
        virtual_path: &str,
        content: &str,
    ) -> Result<StaticWriteResponse, StaticStoreError> {
        let (physical_path, clean_vpath) = self.resolve_create_path(virtual_path)?;

        if physical_path.exists() {
            return Err(StaticStoreError::AlreadyExists(clean_vpath));
        }

        let info = detect_file_type(&physical_path);
        if !info.editable {
            return Err(StaticStoreError::NotEditable(clean_vpath));
        }

        if let Some(parent) = physical_path.parent() {
            fs::create_dir_all(parent)?;
        }

        atomic_write(&physical_path, content.as_bytes())?;
        let meta = fs::metadata(&physical_path)?;
        let modified_at = meta
            .modified()
            .ok()
            .map(system_time_to_iso)
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        Ok(StaticWriteResponse {
            ok: true,
            path: clean_vpath,
            size: meta.len(),
            modified_at,
        })
    }

    /// 上傳任意檔案或圖片（PNG/JPG/WebP/PDF/MD/JSON/一般二進位檔等）至 zdoc 或可寫入資料夾
    pub fn upload_binary_file(
        &self,
        target_dir: &str,
        file_name: &str,
        bytes: &[u8],
        overwrite: bool,
    ) -> Result<StaticWriteResponse, StaticStoreError> {
        let clean_dir = sanitize_virtual_path(target_dir)?;
        let clean_name = sanitize_single_filename(file_name)?;
        if clean_dir == "zdoc" {
            return Err(StaticStoreError::InvalidPath(
                "請選擇或先建立一個 zdoc 類群資料夾（如 zdoc/A）再上傳檔案".to_string(),
            ));
        }

        let initial_vpath = format!("{clean_dir}/{clean_name}");
        let (mut physical_path, mut final_vpath) = self.resolve_create_path(&initial_vpath)?;

        if physical_path.exists() && !overwrite {
            // 自動附加遞增編號避免覆蓋既有檔案（例如 photo.png -> photo-2.png）
            let stem = Path::new(&clean_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&clean_name);
            let ext = Path::new(&clean_name)
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| format!(".{e}"))
                .unwrap_or_default();

            let mut found = false;
            for idx in 2..=999 {
                let candidate_name = format!("{stem}-{idx}{ext}");
                let candidate_vpath = format!("{clean_dir}/{candidate_name}");
                let (cand_phys, cand_clean) = self.resolve_create_path(&candidate_vpath)?;
                if !cand_phys.exists() {
                    physical_path = cand_phys;
                    final_vpath = cand_clean;
                    found = true;
                    break;
                }
            }
            if !found {
                return Err(StaticStoreError::AlreadyExists(initial_vpath));
            }
        }

        if let Some(parent) = physical_path.parent() {
            fs::create_dir_all(parent)?;
        }

        atomic_write(&physical_path, bytes)?;
        let meta = fs::metadata(&physical_path)?;
        let modified_at = meta
            .modified()
            .ok()
            .map(system_time_to_iso)
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        Ok(StaticWriteResponse {
            ok: true,
            path: final_vpath,
            size: meta.len(),
            modified_at,
        })
    }

    /// 刪除靜態檔案、zdoc/brain 資料夾或 conversations 對話紀錄（含安全路徑邊界驗證）
    pub fn delete_entry(&self, virtual_path: &str) -> Result<StaticDeleteResponse, StaticStoreError> {
        let raw_clean = sanitize_virtual_path(virtual_path)?;
        let clean = if let Some(rest) = raw_clean.strip_prefix("antigravity-brain/") {
            format!("brain/{rest}")
        } else {
            raw_clean
        };
        let settings = self.settings();

        // 0. 刪除 conversations 對話紀錄（移除 .pb 檔與 brain/<id>/.system_generated 對話日誌）
        if clean.starts_with("conversations/") {
            let (_groups, _zdoc, conversations, _roots) = self.collect_all_with(&settings);
            let conv = conversations
                .into_iter()
                .find(|c| c.virtual_path == clean)
                .ok_or_else(|| StaticStoreError::NotFound(clean.clone()))?;

            if let Some(ref pb) = conv.pb_path {
                if pb.is_file() {
                    fs::remove_file(pb)?;
                }
            }
            if let Some(ref tpath) = conv.transcript_path {
                if let Some(sys_dir) = tpath.parent().and_then(|p| p.parent()) {
                    if sys_dir.file_name().and_then(|n| n.to_str()) == Some(".system_generated")
                        && sys_dir.is_dir()
                    {
                        fs::remove_dir_all(sys_dir)?;
                    }
                } else if tpath.is_file() {
                    fs::remove_file(tpath)?;
                }
                // 若該 brain/<conv_id> 已完全為空，一併清理空目錄
                if let Some(conv_dir) = tpath
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.parent())
                {
                    if conv_dir.is_dir()
                        && fs::read_dir(conv_dir)
                            .map(|mut it| it.next().is_none())
                            .unwrap_or(false)
                    {
                        let _ = fs::remove_dir(conv_dir);
                    }
                }
            }

            return Ok(StaticDeleteResponse {
                ok: true,
                path: clean,
                kind: "file".to_string(),
            });
        }

        let roots = self.collect_roots_with(&settings);

        // 1. 檢查是否為某個主資料夾根節點本身（含 zdoc/*、brain/* 與自訂資料夾）
        if let Some(root_spec) = roots.iter().find(|r| r.virtual_path == clean) {
            if !root_spec.deletable {
                return Err(StaticStoreError::Protected(format!(
                    "受保護的根目錄不可直接刪除: {clean}"
                )));
            }

            let canon_target = root_spec.physical_dir.canonicalize()?;
            let canon_repo = self.repo_root.canonicalize()?;
            if canon_target == canon_repo {
                return Err(StaticStoreError::Protected("專案根目錄不可刪除".to_string()));
            }
            if let Some(agy) = self.antigravity_home() {
                let canon_agy = agy.canonicalize().unwrap_or(agy);
                if canon_target == canon_agy || canon_target == canon_agy.join("brain") {
                    return Err(StaticStoreError::Protected(
                        "Antigravity 系統根目錄不可刪除".to_string(),
                    ));
                }
            }

            if canon_target.is_dir() {
                fs::remove_dir_all(&canon_target)?;
            } else if canon_target.is_file() {
                fs::remove_file(&canon_target)?;
            } else {
                return Err(StaticStoreError::NotFound(clean));
            }

            // 順便移除設定中對該資料夾的群組指派（不中斷刪除流程）
            if settings.folder_group_map.contains_key(&root_spec.id) {
                let mut next = settings.clone();
                next.folder_group_map.remove(&root_spec.id);
                let _ = self.update_settings(next);
            }

            return Ok(StaticDeleteResponse {
                ok: true,
                path: clean,
                kind: "folder".to_string(),
            });
        }

        // 2. 一般巢狀檔案或子資料夾
        let (_spec, physical_path, clean_vpath) = self.resolve_existing_path(&clean)?;
        let kind = if physical_path.is_dir() {
            fs::remove_dir_all(&physical_path)?;
            "folder".to_string()
        } else if physical_path.is_file() {
            fs::remove_file(&physical_path)?;
            "file".to_string()
        } else {
            return Err(StaticStoreError::NotFound(clean_vpath));
        };

        Ok(StaticDeleteResponse {
            ok: true,
            path: clean_vpath,
            kind,
        })
    }

    /// 批量刪除 brain 與 conversations 下的項目（嚴格限制於 brain/* 與 conversations/* 範圍內）
    pub fn batch_delete_entries(&self, paths: &[String]) -> StaticBatchDeleteResponse {
        let mut deleted = Vec::new();
        let mut failed = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for raw in paths {
            let trimmed = raw.trim();
            if trimmed.is_empty() || !seen.insert(trimmed.to_string()) {
                continue;
            }
            let normalized = if let Some(rest) = trimmed.strip_prefix("antigravity-brain/") {
                format!("brain/{rest}")
            } else {
                trimmed.to_string()
            };
            let allowed = (normalized.starts_with("brain/") && normalized != "brain/")
                || (normalized.starts_with("conversations/") && normalized != "conversations/");
            if !allowed {
                failed.push(StaticBatchDeleteFailure {
                    path: trimmed.to_string(),
                    error: "批量刪除僅限於 brain 或 conversations 目錄下的子項目".to_string(),
                });
                continue;
            }
            match self.delete_entry(&normalized) {
                Ok(resp) => deleted.push(resp.path),
                Err(err) => failed.push(StaticBatchDeleteFailure {
                    path: trimmed.to_string(),
                    error: err.to_string(),
                }),
            }
        }

        let deleted_count = deleted.len();
        let failed_count = failed.len();
        StaticBatchDeleteResponse {
            ok: failed_count == 0,
            deleted,
            failed,
            deleted_count,
            failed_count,
        }
    }

    /// 重新命名靜態檔案或資料夾（同步更新類群指派並套用安全路徑檢查）
    pub fn rename_entry(
        &self,
        virtual_path: &str,
        new_name: &str,
    ) -> Result<StaticRenameResponse, StaticStoreError> {
        let clean = sanitize_virtual_path(virtual_path)?;
        let trimmed_name = new_name.trim();
        if trimmed_name.is_empty()
            || trimmed_name.contains('/')
            || trimmed_name.contains('\\')
            || trimmed_name.contains('\0')
            || trimmed_name == "."
            || trimmed_name == ".."
            || trimmed_name.starts_with('.')
        {
            return Err(StaticStoreError::InvalidPath(format!(
                "不合法的新名稱: {new_name}"
            )));
        }

        let settings = self.settings();
        let roots = self.collect_roots_with(&settings);

        // 1. 若為某個主資料夾根節點
        if let Some(root_spec) = roots.iter().find(|r| r.virtual_path == clean) {
            if !root_spec.deletable || root_spec.is_antigravity_brain {
                return Err(StaticStoreError::Protected(format!(
                    "系統根目錄不可重新命名: {clean}"
                )));
            }
            let canon_old = root_spec.physical_dir.canonicalize()?;
            let Some(parent_dir) = canon_old.parent() else {
                return Err(StaticStoreError::Protected(clean));
            };
            let new_phys = parent_dir.join(trimmed_name);
            if new_phys.exists() {
                return Err(StaticStoreError::AlreadyExists(trimmed_name.to_string()));
            }
            fs::rename(&canon_old, &new_phys)?;

            let new_vpath = match clean.rsplit_once('/') {
                Some((prefix, _)) => format!("{prefix}/{trimmed_name}"),
                None => trimmed_name.to_string(),
            };

            if let Some(gid) = settings.folder_group_map.get(&root_spec.id).cloned() {
                let mut next = settings.clone();
                next.folder_group_map.remove(&root_spec.id);
                next.folder_group_map.insert(new_vpath.clone(), gid);
                let _ = self.update_settings(next);
            }

            return Ok(StaticRenameResponse {
                ok: true,
                old_path: clean,
                new_path: new_vpath,
                name: trimmed_name.to_string(),
                kind: "folder".to_string(),
            });
        }

        // 2. 一般巢狀檔案或子資料夾
        let (_spec, canon_old, clean_vpath) = self.resolve_existing_path(&clean)?;
        let Some(parent_dir) = canon_old.parent() else {
            return Err(StaticStoreError::InvalidPath(clean_vpath));
        };
        let new_phys = parent_dir.join(trimmed_name);
        if new_phys.exists() {
            return Err(StaticStoreError::AlreadyExists(trimmed_name.to_string()));
        }

        let kind = if canon_old.is_dir() {
            "folder".to_string()
        } else {
            "file".to_string()
        };

        fs::rename(&canon_old, &new_phys)?;
        let new_vpath = match clean_vpath.rsplit_once('/') {
            Some((prefix, _)) => format!("{prefix}/{trimmed_name}"),
            None => trimmed_name.to_string(),
        };

        Ok(StaticRenameResponse {
            ok: true,
            old_path: clean_vpath,
            new_path: new_vpath,
            name: trimmed_name.to_string(),
            kind,
        })
    }

    /// 全域搜尋所有靜態檔案（檔名、Markdown 標題與文字內文片段）
    pub fn search_entries(&self, raw_query: &str, limit: usize) -> StaticSearchResponse {
        let query = raw_query.trim();
        if query.is_empty() {
            return StaticSearchResponse {
                query: String::new(),
                hits: Vec::new(),
            };
        }

        let q_lower = query.to_lowercase();
        let max_hits = limit.clamp(1, 50);
        let settings = self.settings();
        let (_groups, _zdoc_groups, conversations, roots) = self.collect_all_with(&settings);
        let mut hits: Vec<(u8, StaticSearchHit)> = Vec::new();

        // 0. 搜尋對話紀錄（conversations）
        for conv in conversations {
            let title_match = conv.title.to_lowercase().contains(&q_lower)
                || conv.short_id.to_lowercase().contains(&q_lower);
            let summary_match = conv.summary.to_lowercase().contains(&q_lower);
            if title_match || summary_match {
                hits.push((
                    if title_match { 0 } else { 2 },
                    StaticSearchHit {
                        path: conv.virtual_path,
                        name: conv.display_name,
                        title: conv.title,
                        chapter: "conversations（對話紀錄）".to_string(),
                        group_id: GROUP_CONVERSATIONS.to_string(),
                        group_name: "conversations（對話紀錄）".to_string(),
                        file_type: "markdown".to_string(),
                        snippet: truncate_chars(&conv.summary, 120),
                        match_type: if title_match {
                            "title".to_string()
                        } else {
                            "content".to_string()
                        },
                    },
                ));
            }
        }

        for spec in roots {
            let mut stack = vec![(spec.physical_dir.clone(), spec.virtual_path.clone(), true)];
            while let Some((dir, vprefix, is_root_level)) = stack.pop() {
                let entries = list_direct_entries(
                    &dir,
                    is_root_level && spec.direct_files_only,
                    spec.is_antigravity_brain,
                );
                for entry_path in entries {
                    let name = entry_path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let vpath = format!("{vprefix}/{name}");
                    if entry_path.is_dir() {
                        stack.push((entry_path, vpath, false));
                        continue;
                    }

                    let info = detect_file_type(&entry_path);
                    let name_match = name.to_lowercase().contains(&q_lower)
                        || vpath.to_lowercase().contains(&q_lower);

                    let mut title = file_stem_or_name(&name);
                    let mut snippet = String::new();
                    let mut rank: Option<(u8, &str)> = None;

                    if info.editable {
                        if let Ok(bytes) = fs::read(&entry_path) {
                            if bytes.len() <= 512 * 1024 {
                                let text = String::from_utf8_lossy(&bytes);
                                let body_for_search = if info.file_type == "markdown" {
                                    let (fm_opt, body) = parse_simple_frontmatter(&text);
                                    if let Some(fm) = fm_opt {
                                        if let Some(t) = fm.title.filter(|s| !s.trim().is_empty()) {
                                            title = t.trim().to_string();
                                        }
                                    } else if let Some(h1) = extract_first_h1(body) {
                                        title = h1;
                                    }
                                    body
                                } else {
                                    text.as_ref()
                                };

                                if title.to_lowercase().contains(&q_lower) {
                                    rank = Some((0, "title"));
                                    snippet = extract_first_markdown_paragraph(body_for_search)
                                        .unwrap_or_else(|| truncate_chars(body_for_search.trim(), 100));
                                } else if name_match {
                                    rank = Some((1, "filename"));
                                    snippet = extract_first_markdown_paragraph(body_for_search)
                                        .unwrap_or_else(|| truncate_chars(body_for_search.trim(), 100));
                                } else if let Some(found_snip) =
                                    extract_match_snippet(body_for_search, &q_lower)
                                {
                                    rank = Some((2, "content"));
                                    snippet = found_snip;
                                }
                            }
                        }
                    } else if name_match {
                        rank = Some((1, "filename"));
                        snippet = format!("{} 檔案", info.file_type.to_uppercase());
                    }

                    if let Some((score, match_type)) = rank {
                        hits.push((
                            score,
                            StaticSearchHit {
                                path: vpath,
                                name,
                                title,
                                chapter: spec.name.clone(),
                                group_id: spec.group_id.clone(),
                                group_name: spec.group_name.clone(),
                                file_type: info.file_type.to_string(),
                                snippet: truncate_chars(&snippet, 120),
                                match_type: match_type.to_string(),
                            },
                        ));
                    }
                }
            }
        }

        hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
        hits.truncate(max_hits);

        StaticSearchResponse {
            query: query.to_string(),
            hits: hits.into_iter().map(|(_, h)| h).collect(),
        }
    }

    /// 在 `zdoc`（或指定父目錄）建立新的類群資料夾或子資料夾
    pub fn create_folder(
        &self,
        folder_name: &str,
        parent_path: Option<&str>,
        group_id: Option<&str>,
    ) -> Result<CreateFolderResponse, StaticStoreError> {
        let clean_name = sanitize_virtual_path(folder_name)?;
        if clean_name.contains('/') || clean_name.starts_with('.') {
            return Err(StaticStoreError::InvalidPath(format!(
                "資料夾名稱不可包含斜線或以點開頭: {folder_name}"
            )));
        }

        let settings = self.settings();
        let zdoc_root =
            settings.resolve_zdoc_root(&self.repo_root, self.fallback_antigravity_home.as_deref());

        let (target_dir, virtual_path, is_top_zdoc_group) =
            if let Some(parent_raw) = parent_path.filter(|s| !s.trim().is_empty()) {
                let clean_parent = sanitize_virtual_path(parent_raw)?;
                if clean_parent == "zdoc" {
                    (
                        zdoc_root.join(&clean_name),
                        format!("zdoc/{clean_name}"),
                        true,
                    )
                } else {
                    let roots = self.collect_roots_with(&settings);
                    if let Some(root_spec) = roots.iter().find(|r| r.virtual_path == clean_parent) {
                        if root_spec.is_antigravity_brain {
                            return Err(StaticStoreError::Protected(
                                "Antigravity brain 目錄無法直接建立子資料夾，請建立在 zdoc 類群中"
                                    .to_string(),
                            ));
                        }
                        (
                            root_spec.physical_dir.join(&clean_name),
                            format!("{clean_parent}/{clean_name}"),
                            false,
                        )
                    } else {
                        let (spec, phys_parent, _) = self.resolve_existing_path(&clean_parent)?;
                        if spec.is_antigravity_brain {
                            return Err(StaticStoreError::Protected(
                                "Antigravity brain 目錄無法直接建立子資料夾".to_string(),
                            ));
                        }
                        if !phys_parent.is_dir() {
                            return Err(StaticStoreError::InvalidPath(clean_parent));
                        }
                        (
                            phys_parent.join(&clean_name),
                            format!("{clean_parent}/{clean_name}"),
                            false,
                        )
                    }
                }
            } else {
                // 預設在 zdoc/ 下建立新類群（例如 zdoc/A、zdoc/B）
                (
                    zdoc_root.join(&clean_name),
                    format!("zdoc/{clean_name}"),
                    true,
                )
            };

        if target_dir.exists() {
            return Err(StaticStoreError::AlreadyExists(virtual_path));
        }

        fs::create_dir_all(&target_dir)?;

        let assigned_group = if is_top_zdoc_group {
            Some(virtual_path.clone())
        } else {
            group_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        };

        Ok(CreateFolderResponse {
            ok: true,
            path: virtual_path,
            name: clean_name,
            group_id: assigned_group,
        })
    }

    /// 將 `conversations` 對話紀錄或 `brain` 產出檔複製歸檔至指定 `zdoc/<類群>`
    pub fn copy_to_zdoc(
        &self,
        source_virtual_path: &str,
        target_zdoc_group: &str,
        custom_filename: Option<&str>,
    ) -> Result<CopyToZdocResponse, StaticStoreError> {
        let clean_src = sanitize_virtual_path(source_virtual_path)?;
        let raw_group = target_zdoc_group
            .trim()
            .trim_start_matches("zdoc/")
            .trim_matches('/');
        if raw_group.is_empty()
            || raw_group.contains('/')
            || raw_group.contains('\\')
            || raw_group.starts_with('.')
            || raw_group == ".."
        {
            return Err(StaticStoreError::InvalidPath(format!(
                "不合法的 zdoc 類群名稱: {target_zdoc_group}"
            )));
        }

        let zdoc_root = self.zdoc_root();
        let target_dir = zdoc_root.join(raw_group);
        fs::create_dir_all(&target_dir)?;

        let (bytes, default_name) = if clean_src.starts_with("conversations/") {
            let doc = self.read_conversation_file(&clean_src)?;
            let name = doc.name;
            (doc.content.unwrap_or_default().into_bytes(), name)
        } else {
            let (_spec, phys, _) = self.resolve_existing_path(&clean_src)?;
            if !phys.is_file() {
                return Err(StaticStoreError::NotFound(clean_src));
            }
            let name = phys
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            (fs::read(&phys)?, name)
        };

        let final_name = custom_filename
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or(default_name);

        if final_name.contains('/')
            || final_name.contains('\\')
            || final_name.contains('\0')
            || final_name.starts_with('.')
            || final_name == ".."
        {
            return Err(StaticStoreError::InvalidPath(format!(
                "不合法的檔名: {final_name}"
            )));
        }

        let dest_phys = target_dir.join(&final_name);
        atomic_write(&dest_phys, &bytes)?;

        Ok(CopyToZdocResponse {
            ok: true,
            source_path: clean_src,
            target_path: format!("zdoc/{raw_group}/{final_name}"),
            file_name: final_name,
        })
    }

    /// 解析並驗證已存在的虛擬路徑（防止路徑穿越與符號連結逃逸）
    pub fn resolve_virtual_path(&self, virtual_path: &str) -> Result<PathBuf, StaticStoreError> {
        let (_spec, path, _clean) = self.resolve_existing_path(virtual_path)?;
        Ok(path)
    }

    fn resolve_existing_path(
        &self,
        virtual_path: &str,
    ) -> Result<(RootSpec, PathBuf, String), StaticStoreError> {
        let raw_clean = sanitize_virtual_path(virtual_path)?;
        // 相容舊版 antigravity-brain/<shortId>/... 路徑，透明映射至 brain/<shortId>/...
        let clean = if let Some(rest) = raw_clean.strip_prefix("antigravity-brain/") {
            format!("brain/{rest}")
        } else {
            raw_clean
        };
        let roots = self.collect_roots();

        // 最長前綴匹配
        let mut matched: Option<(RootSpec, String)> = None;
        for spec in roots {
            if let Some(rest) = strip_virtual_prefix(&clean, &spec.virtual_path) {
                if !rest.is_empty() {
                    let is_better = matched
                        .as_ref()
                        .map(|(m, _)| spec.virtual_path.len() > m.virtual_path.len())
                        .unwrap_or(true);
                    if is_better {
                        matched = Some((spec, rest.to_string()));
                    }
                }
            }
        }

        let (spec, rel) = matched.ok_or_else(|| StaticStoreError::NotFound(clean.clone()))?;

        // 驗證相對區段（禁止隱藏檔或 browser_sandbox）
        for seg in rel.split('/') {
            if seg.is_empty()
                || seg == "."
                || seg == ".."
                || seg.starts_with('.')
                || (spec.is_antigravity_brain && is_ignored_brain_entry(seg))
            {
                return Err(StaticStoreError::InvalidPath(clean));
            }
        }

        let candidate = spec.physical_dir.join(&rel);
        if !candidate.exists() {
            return Err(StaticStoreError::NotFound(clean));
        }

        let canon_root = spec.physical_dir.canonicalize()?;
        let canon_target = candidate.canonicalize()?;
        if !canon_target.starts_with(&canon_root) {
            return Err(StaticStoreError::InvalidPath(clean));
        }

        Ok((spec, canon_target, clean))
    }

    fn resolve_create_path(&self, virtual_path: &str) -> Result<(PathBuf, String), StaticStoreError> {
        let clean = sanitize_virtual_path(virtual_path)?;
        let settings = self.settings();
        let roots = self.collect_roots_with(&settings);
        let zdoc_root =
            settings.resolve_zdoc_root(&self.repo_root, self.fallback_antigravity_home.as_deref());

        // 1. 先嘗試匹配現有主資料夾
        let mut matched: Option<(RootSpec, String)> = None;
        for spec in roots {
            if let Some(rest) = strip_virtual_prefix(&clean, &spec.virtual_path) {
                if !rest.is_empty() {
                    let is_better = matched
                        .as_ref()
                        .map(|(m, _)| spec.virtual_path.len() > m.virtual_path.len())
                        .unwrap_or(true);
                    if is_better {
                        matched = Some((spec, rest.to_string()));
                    }
                }
            }
        }

        let (base_dir, rel, is_brain) = if let Some((spec, rel)) = matched {
            (spec.physical_dir, rel, spec.is_antigravity_brain)
        } else if let Some(rest) = clean.strip_prefix(GROUP_ZDOC_PREFIX) {
            if rest.is_empty() {
                return Err(StaticStoreError::InvalidPath(clean));
            }
            (zdoc_root.clone(), rest.to_string(), false)
        } else {
            return Err(StaticStoreError::InvalidPath(format!(
                "檔案必須建立在有效的 zdoc 類群或自訂資料夾內: {clean}"
            )));
        };

        for seg in rel.split('/') {
            if seg.is_empty()
                || seg == "."
                || seg == ".."
                || seg.starts_with('.')
                || (is_brain && is_ignored_brain_entry(seg))
            {
                return Err(StaticStoreError::InvalidPath(clean));
            }
        }

        // 驗證最深已存在祖先不逃逸出 base_dir / zdoc_root / repo_root
        let target = base_dir.join(&rel);
        let anchor_root = if base_dir.exists() {
            base_dir.canonicalize()?
        } else if let Some(parent) = base_dir.parent().filter(|p| p.exists()) {
            parent.canonicalize()?
        } else {
            self.repo_root.canonicalize()?
        };

        let mut probe = target.parent();
        while let Some(ancestor) = probe {
            if ancestor.exists() {
                let canon_ancestor = ancestor.canonicalize()?;
                if !canon_ancestor.starts_with(&anchor_root) {
                    return Err(StaticStoreError::InvalidPath(clean));
                }
                break;
            }
            probe = ancestor.parent();
        }

        Ok((target, clean))
    }

    fn collect_roots(&self) -> Vec<RootSpec> {
        let settings = self.settings();
        self.collect_roots_with(&settings)
    }

    fn collect_roots_with(&self, settings: &WorkspaceSettings) -> Vec<RootSpec> {
        let (_groups, _zdoc_groups, _convs, specs) = self.collect_all_with(settings);
        specs
    }

    /// 統一收集固定類群與節點：
    /// 1. `conversations`（對話紀錄）
    /// 2. `brain`（產出文件）
    /// 3. `zdoc/<類群>`（由 `zdoc_root` 第一層子資料夾動態建立）
    /// 4. 額外自訂靜態資料夾（若使用者於設定添加）
    fn collect_all_with(
        &self,
        settings: &WorkspaceSettings,
    ) -> (
        Vec<FolderGroup>,
        Vec<String>,
        Vec<ConversationEntry>,
        Vec<RootSpec>,
    ) {
        let mut groups = Vec::new();
        let conversations = Vec::new();
        let mut specs = Vec::new();
        let mut zdoc_groups = Vec::new();
        let mut seen_physical = Vec::<PathBuf>::new();

        // 1. zdoc/* 類群（與 Google Drive `nina-sui/zdoc/` 同步對應）
        let zdoc_root =
            settings.resolve_zdoc_root(&self.repo_root, self.fallback_antigravity_home.as_deref());
        if zdoc_root.is_dir() {
            if let Ok(canon) = zdoc_root.canonicalize() {
                seen_physical.push(canon);
            }
            let mut subdirs: Vec<(String, PathBuf)> = Vec::new();
            let mut has_direct_files = false;
            if let Ok(entries) = fs::read_dir(&zdoc_root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    if path.is_dir() {
                        subdirs.push((name, path));
                    } else if path.is_file() {
                        has_direct_files = true;
                    }
                }
            }
            subdirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

            if has_direct_files {
                let gid = "zdoc".to_string();
                let color = "#2563eb".to_string();
                zdoc_groups.push(gid.clone());
                groups.push(FolderGroup {
                    id: gid.clone(),
                    name: "zdoc".to_string(),
                    icon: "📚".to_string(),
                    color: color.clone(),
                    order: 9,
                });
                specs.push(RootSpec {
                    id: gid.clone(),
                    name: "zdoc".to_string(),
                    virtual_path: gid.clone(),
                    physical_dir: zdoc_root.clone(),
                    source: "zdoc".to_string(),
                    direct_files_only: true,
                    is_antigravity_brain: false,
                    deletable: false,
                    group_id: gid.clone(),
                    group_name: "zdoc".to_string(),
                    group_color: color,
                    group_icon: "📚".to_string(),
                });
            }

            for (idx, (dir_name, dir_path)) in subdirs.into_iter().enumerate() {
                if let Ok(canon) = dir_path.canonicalize() {
                    seen_physical.push(canon);
                }
                let gid = format!("zdoc/{dir_name}");
                let color = settings
                    .find_group(&gid)
                    .map(|g| g.color)
                    .unwrap_or_else(|| color_for_zdoc_group(&dir_name, idx));
                zdoc_groups.push(gid.clone());
                groups.push(FolderGroup {
                    id: gid.clone(),
                    name: gid.clone(),
                    icon: "📚".to_string(),
                    color: color.clone(),
                    order: 10 + idx,
                });
                specs.push(RootSpec {
                    id: gid.clone(),
                    name: dir_name,
                    virtual_path: gid.clone(),
                    physical_dir: dir_path,
                    source: "zdoc".to_string(),
                    direct_files_only: false,
                    is_antigravity_brain: false,
                    deletable: true,
                    group_id: gid.clone(),
                    group_name: gid,
                    group_color: color,
                    group_icon: "📚".to_string(),
                });
            }
        }

        // 2. wiki-doc（統一於 `<repo_root>/nina-sui-data/wiki-doc/`，並相容舊 `.nina-sui/wiki/`）
        let unified_wiki = crate::settings::unified_wiki_dir(&self.repo_root);
        let legacy_wiki = self.repo_root.join(".nina-sui").join("wiki");
        let has_wiki_content = |dir: &Path| -> bool {
            dir.is_dir()
                && fs::read_dir(dir)
                    .ok()
                    .map(|it| {
                        it.flatten().any(|e| {
                            let name = e.file_name().to_string_lossy().to_string();
                            !name.starts_with('.') && name != "manifest.json"
                        })
                    })
                    .unwrap_or(false)
        };
        let wiki_root = if has_wiki_content(&unified_wiki) {
            Some(unified_wiki)
        } else if has_wiki_content(&legacy_wiki) {
            Some(legacy_wiki)
        } else {
            None
        };
        if let Some(wiki_root) = wiki_root {
            if let Ok(canon) = wiki_root.canonicalize() {
                seen_physical.push(canon);
            }
            let gid = "wiki-doc".to_string();
            let color = "#0f766e".to_string();
            groups.push(FolderGroup {
                id: gid.clone(),
                name: "wiki-doc".to_string(),
                icon: "🌐".to_string(),
                color: color.clone(),
                order: 50,
            });
            specs.push(RootSpec {
                id: gid.clone(),
                name: "wiki-doc".to_string(),
                virtual_path: gid.clone(),
                physical_dir: wiki_root,
                source: "wiki-doc".to_string(),
                direct_files_only: false,
                is_antigravity_brain: false,
                deletable: false,
                group_id: gid.clone(),
                group_name: "wiki-doc".to_string(),
                group_color: color,
                group_icon: "🌐".to_string(),
            });
        }

        // 3. 統一 Drive 同步資料夾（nina-sui-data/）內的所有其他資料夾與檔案（顯示全部檔案供閱讀器與程式碼分頁開啟）
        let unified_root = crate::settings::unified_data_root(&self.repo_root);
        if unified_root.is_dir() {
            let mut extra_dirs: Vec<(String, PathBuf)> = Vec::new();
            let mut has_root_files = false;
            if let Ok(entries) = fs::read_dir(&unified_root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    if path.is_dir() {
                        if let Ok(canon) = path.canonicalize() {
                            if seen_physical.contains(&canon) {
                                continue;
                            }
                            seen_physical.push(canon);
                        }
                        extra_dirs.push((name, path));
                    } else if path.is_file() {
                        has_root_files = true;
                    }
                }
            }
            extra_dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

            if has_root_files {
                let root_label = unified_root
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("nina-sui-data")
                    .to_string();
                let gid = "drive-root".to_string();
                let color = "#2563eb".to_string();
                groups.push(FolderGroup {
                    id: gid.clone(),
                    name: root_label.clone(),
                    icon: "📁".to_string(),
                    color: color.clone(),
                    order: 1,
                });
                specs.push(RootSpec {
                    id: gid.clone(),
                    name: root_label.clone(),
                    virtual_path: gid.clone(),
                    physical_dir: unified_root.clone(),
                    source: "drive".to_string(),
                    direct_files_only: true,
                    is_antigravity_brain: false,
                    deletable: false,
                    group_id: gid.clone(),
                    group_name: root_label,
                    group_color: color,
                    group_icon: "📁".to_string(),
                });
            }

            for (idx, (dir_name, dir_path)) in extra_dirs.into_iter().enumerate() {
                let gid = format!("drive/{dir_name}");
                let color = color_for_zdoc_group(&dir_name, idx + 3);
                groups.push(FolderGroup {
                    id: gid.clone(),
                    name: dir_name.clone(),
                    icon: "📁".to_string(),
                    color: color.clone(),
                    order: 3 + idx,
                });
                specs.push(RootSpec {
                    id: gid.clone(),
                    name: dir_name.clone(),
                    virtual_path: gid.clone(),
                    physical_dir: dir_path,
                    source: "drive".to_string(),
                    direct_files_only: false,
                    is_antigravity_brain: false,
                    deletable: true,
                    group_id: gid.clone(),
                    group_name: dir_name,
                    group_color: color,
                    group_icon: "📁".to_string(),
                });
            }
        }

        // 4. 額外自訂靜態資料夾（若使用者於設定手動加入其他路徑）
        let mut has_custom_group = false;
        for dir_cfg in &settings.static_dirs {
            if !dir_cfg.enabled {
                continue;
            }
            let phys = resolve_user_path(&self.repo_root, &dir_cfg.path);
            if !phys.is_dir() {
                continue;
            }
            let already_seen = phys
                .canonicalize()
                .map(|c| seen_physical.contains(&c))
                .unwrap_or(false);
            if already_seen {
                continue;
            }
            if let Ok(canon) = phys.canonicalize() {
                seen_physical.push(canon);
            }

            let raw_prefix = if dir_cfg.id.is_empty() {
                dir_cfg.label.clone()
            } else {
                dir_cfg.id.clone()
            };
            let prefix = if matches!(
                raw_prefix.as_str(),
                "conversations" | "brain" | "zdoc" | "antigravity-brain"
            ) {
                format!("custom-{raw_prefix}")
            } else {
                raw_prefix
            };

            let target_gid = dir_cfg
                .group_id
                .as_deref()
                .filter(|g| groups.iter().any(|existing| existing.id == *g))
                .unwrap_or("custom-folders")
                .to_string();

            if target_gid == "custom-folders" && !has_custom_group {
                has_custom_group = true;
                groups.push(FolderGroup {
                    id: "custom-folders".to_string(),
                    name: "其他自訂資料夾".to_string(),
                    icon: "📁".to_string(),
                    color: "#64748b".to_string(),
                    order: 90,
                });
            }

            let grp_info = groups
                .iter()
                .find(|g| g.id == target_gid)
                .cloned()
                .unwrap_or_else(|| FolderGroup {
                    id: "custom-folders".to_string(),
                    name: "其他自訂資料夾".to_string(),
                    icon: "📁".to_string(),
                    color: "#64748b".to_string(),
                    order: 90,
                });

            specs.push(RootSpec {
                id: prefix.clone(),
                name: dir_cfg.label.clone(),
                virtual_path: prefix,
                physical_dir: phys,
                source: "workspace".to_string(),
                direct_files_only: false,
                is_antigravity_brain: false,
                deletable: true,
                group_id: grp_info.id,
                group_name: grp_info.name,
                group_color: grp_info.color,
                group_icon: grp_info.icon,
            });
        }

        (groups, zdoc_groups, conversations, specs)
    }

    fn read_conversation_file(
        &self,
        clean_vpath: &str,
    ) -> Result<StaticFileResponse, StaticStoreError> {
        let settings = self.settings();
        let (_groups, _zdoc, conversations, _specs) = self.collect_all_with(&settings);
        let conv = conversations
            .into_iter()
            .find(|c| c.virtual_path == clean_vpath)
            .ok_or_else(|| StaticStoreError::NotFound(clean_vpath.to_string()))?;

        let markdown = if let Some(ref tpath) = conv.transcript_path {
            let raw = fs::read_to_string(tpath)?;
            render_conversation_markdown(&conv, &raw)
        } else {
            format!(
                "# {}\n\n- **對話 ID**：`{}`\n- **檔案位置**：`{}`\n- **更新時間**：{}\n\n> 此對話目前僅存在二進位狀態檔（`.pb`），尚無純文字 `transcript.jsonl` 紀錄。\n",
                conv.title,
                conv.conv_id,
                conv.physical_path.display(),
                conv.modified_at
            )
        };
        let size = markdown.len() as u64;
        let file_name = format!("{}.md", conv.short_id);
        let raw_url = format!("/api/static/raw?path={}", percent_encode(&conv.virtual_path));

        Ok(StaticFileResponse {
            path: conv.virtual_path,
            name: file_name,
            chapter: GROUP_CONVERSATIONS.to_string(),
            source: "conversation".to_string(),
            file_type: "markdown".to_string(),
            language: "markdown".to_string(),
            mime_type: "text/markdown; charset=utf-8".to_string(),
            size,
            modified_at: conv.modified_at,
            editable: false,
            content: Some(markdown),
            raw_url,
            title: Some(conv.title),
            description: Some(conv.summary),
            tags: vec![conv.model, "conversation".to_string()],
        })
    }

    fn build_root_tree_node(&self, spec: &RootSpec) -> StaticTreeNode {
        let mut children = Vec::new();
        let entries = list_direct_entries(
            &spec.physical_dir,
            spec.direct_files_only,
            spec.is_antigravity_brain,
        );

        let mut total_count = 0usize;
        for entry_path in entries {
            let name = entry_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let vpath = format!("{}/{}", spec.virtual_path, name);
            let child = build_tree_node_recursive(
                &entry_path,
                &vpath,
                &spec.source,
                spec.is_antigravity_brain,
            );
            if child.kind == "folder" {
                total_count += child.file_count;
            } else {
                total_count += 1;
            }
            children.push(child);
        }

        let phys_str = spec
            .physical_dir
            .canonicalize()
            .unwrap_or_else(|_| spec.physical_dir.clone())
            .to_string_lossy()
            .to_string();

        StaticTreeNode {
            id: spec.id.clone(),
            name: spec.name.clone(),
            path: spec.virtual_path.clone(),
            physical_path: Some(phys_str),
            kind: "folder".to_string(),
            source: spec.source.clone(),
            file_type: None,
            size: 0,
            modified_at: path_modified_iso(&spec.physical_dir),
            file_count: total_count,
            group_id: Some(spec.group_id.clone()),
            group_name: Some(spec.group_name.clone()),
            deletable: spec.deletable,
            children,
        }
    }
}

#[derive(Debug, Clone)]
struct ConversationEntry {
    conv_id: String,
    short_id: String,
    virtual_path: String,
    display_name: String,
    title: String,
    summary: String,
    model: String,
    turn_count: usize,
    word_count: usize,
    size: u64,
    modified_at: String,
    physical_path: PathBuf,
    transcript_path: Option<PathBuf>,
    pb_path: Option<PathBuf>,
}

#[allow(dead_code)]
fn collect_conversation_entries(brain_dir: &Path, conv_pb_dir: &Path) -> Vec<ConversationEntry> {
    let mut by_id: HashMap<String, (SystemTime, Option<PathBuf>, Option<PathBuf>)> = HashMap::new();

    // 1. 掃描 brain/<conv_id>/.system_generated/logs/transcript.jsonl
    if brain_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(brain_dir) {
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
                if !transcript_path.is_file() {
                    continue;
                }
                let mtime = fs::metadata(&transcript_path)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                by_id.insert(conv_id, (mtime, Some(transcript_path), None));
            }
        }
    }

    // 2. 掃描 conversations/<conv_id>.pb，補齊僅有 .pb 的對話並關聯刪除路徑
    if conv_pb_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(conv_pb_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let is_pb = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("pb"))
                    .unwrap_or(false);
                if !is_pb {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if stem.starts_with('.') || stem.is_empty() {
                    continue;
                }
                let pb_mtime = fs::metadata(&path)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                let entry_slot = by_id
                    .entry(stem.to_string())
                    .or_insert((pb_mtime, None, None));
                if pb_mtime > entry_slot.0 {
                    entry_slot.0 = pb_mtime;
                }
                entry_slot.2 = Some(path);
            }
        }
    }

    let mut candidates: Vec<(SystemTime, String, Option<PathBuf>, Option<PathBuf>)> = by_id
        .into_iter()
        .map(|(id, (mtime, tp, pb))| (mtime, id, tp, pb))
        .collect();

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let mut used_ids: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::with_capacity(candidates.len());

    for (mtime, conv_id, transcript_path, pb_path) in candidates {
        let base_short = short_conversation_id(&conv_id);
        let cnt = used_ids.entry(base_short.clone()).or_insert(0);
        *cnt += 1;
        let short_id = if *cnt == 1 {
            base_short
        } else {
            format!("{base_short}-{}", *cnt)
        };

        let (meta, size, physical_path) = if let Some(ref tp) = transcript_path {
            let raw = fs::read_to_string(tp).unwrap_or_default();
            let meta = summarize_transcript_quick(&raw, &short_id);
            let sz = fs::metadata(tp).map(|m| m.len()).unwrap_or(0);
            (meta, sz, tp.clone())
        } else {
            let pb = pb_path.clone().unwrap_or_else(|| conv_pb_dir.join(format!("{conv_id}.pb")));
            let sz = fs::metadata(&pb).map(|m| m.len()).unwrap_or(0);
            let meta = QuickTranscriptMeta {
                title: conv_id.clone(),
                summary: format!("Antigravity 對話狀態檔（{conv_id}.pb）"),
                model: "Gemini".to_string(),
                turn_count: 0,
                word_count: 0,
            };
            (meta, sz, pb)
        };

        let modified_at = system_time_to_iso(mtime);
        let virtual_path = format!("conversations/{short_id}.md");
        // 保留完整標題供前端懸停提示顯示（不預先截斷為 30 字）
        let display_name = if meta.title == conv_id {
            conv_id.clone()
        } else {
            format!("{} ({short_id})", meta.title)
        };

        out.push(ConversationEntry {
            conv_id,
            short_id,
            virtual_path,
            display_name,
            title: meta.title,
            summary: meta.summary,
            model: meta.model,
            turn_count: meta.turn_count,
            word_count: meta.word_count,
            size,
            modified_at,
            physical_path,
            transcript_path,
            pb_path,
        });
    }

    out
}

#[allow(dead_code)]
struct QuickTranscriptMeta {
    title: String,
    summary: String,
    model: String,
    turn_count: usize,
    word_count: usize,
}

#[allow(dead_code)]
fn summarize_transcript_quick(raw: &str, short_id: &str) -> QuickTranscriptMeta {
    let mut title = format!("Antigravity 對話 ({short_id})");
    let mut found_title = false;
    let mut last_prompt = String::new();
    let mut model = "Gemini".to_string();
    let mut turn_count = 0usize;
    let mut word_count = 0usize;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let kind = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "USER_INPUT" => {
                turn_count += 1;
                let content = val.get("content").and_then(|v| v.as_str()).unwrap_or("");
                let clean = clean_user_prompt(content);
                if !clean.is_empty() {
                    word_count += clean.chars().count();
                    if !found_title {
                        let single_line = clean
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ");
                        title = truncate_chars(&single_line, 180);
                        found_title = true;
                    }
                    last_prompt = clean;
                }
            }
            "PLANNER_RESPONSE" => {
                if let Some(m) = val.get("model").and_then(|v| v.as_str()) {
                    if !m.trim().is_empty() {
                        model = format_model_name(m);
                    }
                }
                if let Some(resp) = val
                    .get("response")
                    .or_else(|| val.get("content"))
                    .and_then(|v| v.as_str())
                {
                    word_count += resp.chars().count();
                }
            }
            _ => {}
        }
    }

    let summary = if !last_prompt.is_empty() {
        truncate_chars(&last_prompt, 140)
    } else {
        format!("Antigravity 對話紀錄（{model} · {turn_count} 輪提問）")
    };

    QuickTranscriptMeta {
        title,
        summary,
        model,
        turn_count,
        word_count,
    }
}

fn render_conversation_markdown(conv: &ConversationEntry, raw_jsonl: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", conv.title));
    out.push_str(&format!("- **對話 ID**：`{}`\n", conv.conv_id));
    out.push_str(&format!("- **模型**：{}\n", conv.model));
    out.push_str(&format!("- **更新時間**：{}\n", conv.modified_at));
    out.push_str(&format!("- **提問輪次**：{} 輪\n\n---\n\n", conv.turn_count));

    let mut turn_idx = 0usize;
    let mut tool_buf: Vec<String> = Vec::new();

    let flush_tools = |buf: &mut Vec<String>, dst: &mut String| {
        if !buf.is_empty() {
            dst.push_str("### 工具執行紀錄\n\n");
            for item in buf.drain(..) {
                dst.push_str(&format!("- {item}\n"));
            }
            dst.push('\n');
        }
    };

    for line in raw_jsonl.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let kind = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "USER_INPUT" => {
                flush_tools(&mut tool_buf, &mut out);
                turn_idx += 1;
                let content = val.get("content").and_then(|v| v.as_str()).unwrap_or("");
                let clean = clean_user_prompt(content);
                if !clean.is_empty() {
                    out.push_str(&format!("## 回合 {turn_idx} · 使用者提問\n\n"));
                    for l in clean.lines() {
                        out.push_str(&format!("> {l}\n"));
                    }
                    out.push('\n');
                }
            }
            "PLANNER_RESPONSE" => {
                if let Some(tcs) = val.get("tool_calls").and_then(|v| v.as_array()) {
                    for tc in tcs {
                        if let Some(name) = tc.get("name").and_then(|v| v.as_str()) {
                            tool_buf.push(format!("`{name}`"));
                        }
                    }
                }
                if let Some(resp) = val
                    .get("response")
                    .or_else(|| val.get("content"))
                    .and_then(|v| v.as_str())
                {
                    let trimmed_resp = resp.trim();
                    if !trimmed_resp.is_empty() {
                        flush_tools(&mut tool_buf, &mut out);
                        out.push_str("### Antigravity 回覆\n\n");
                        out.push_str(trimmed_resp);
                        out.push_str("\n\n---\n\n");
                    }
                }
            }
            _ => {}
        }
    }
    flush_tools(&mut tool_buf, &mut out);
    out
}

fn build_tree_node_recursive(
    path: &Path,
    virtual_path: &str,
    source: &str,
    is_brain: bool,
) -> StaticTreeNode {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let modified_at = path_modified_iso(path);

    if path.is_dir() {
        let entries = list_direct_entries(path, false, is_brain);
        let mut children = Vec::new();
        let mut file_count = 0usize;

        for entry_path in entries {
            let child_name = entry_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let child_vpath = format!("{virtual_path}/{child_name}");
            let child = build_tree_node_recursive(&entry_path, &child_vpath, source, is_brain);
            if child.kind == "folder" {
                file_count += child.file_count;
            } else {
                file_count += 1;
            }
            children.push(child);
        }

        StaticTreeNode {
            id: virtual_path.to_string(),
            name,
            path: virtual_path.to_string(),
            physical_path: Some(path.to_string_lossy().to_string()),
            kind: "folder".to_string(),
            source: source.to_string(),
            file_type: None,
            size: 0,
            modified_at,
            file_count,
            group_id: None,
            group_name: None,
            deletable: true,
            children,
        }
    } else {
        let info = detect_file_type(path);
        let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        StaticTreeNode {
            id: virtual_path.to_string(),
            name,
            path: virtual_path.to_string(),
            physical_path: Some(path.to_string_lossy().to_string()),
            kind: "file".to_string(),
            source: source.to_string(),
            file_type: Some(info.file_type.to_string()),
            size,
            modified_at,
            file_count: 1,
            group_id: None,
            group_name: None,
            deletable: true,
            children: Vec::new(),
        }
    }
}

/// 列出目錄下直屬的可見項目：資料夾優先（字母排序），再列檔案（字母排序）
fn list_direct_entries(dir: &Path, files_only: bool, is_brain: bool) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if is_brain && is_ignored_brain_entry(&name) {
                continue;
            }
            if path.is_dir() {
                if !files_only {
                    dirs.push((name, path));
                }
            } else if path.is_file() {
                files.push((name, path));
            }
        }
    }

    dirs.sort_by(|a, b| a.0.cmp(&b.0));
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut result = Vec::with_capacity(dirs.len() + files.len());
    result.extend(dirs.into_iter().map(|(_, p)| p));
    result.extend(files.into_iter().map(|(_, p)| p));
    result
}

fn count_files_in_root(spec: &RootSpec) -> usize {
    if spec.direct_files_only {
        list_direct_entries(&spec.physical_dir, true, spec.is_antigravity_brain).len()
    } else {
        count_visible_files(&spec.physical_dir, spec.is_antigravity_brain)
    }
}

fn count_visible_files(dir: &Path, is_brain: bool) -> usize {
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || (is_brain && is_ignored_brain_entry(&name)) {
                continue;
            }
            if path.is_dir() {
                count += count_visible_files(&path, is_brain);
            } else if path.is_file() {
                count += 1;
            }
        }
    }
    count
}

#[allow(dead_code)]
fn latest_artifact_mtime(dir: &Path, is_brain: bool) -> Option<SystemTime> {
    let mut latest: Option<SystemTime> = None;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || (is_brain && is_ignored_brain_entry(&name)) {
                continue;
            }
            let mtime = if path.is_dir() {
                latest_artifact_mtime(&path, is_brain)
            } else {
                fs::metadata(&path).ok().and_then(|m| m.modified().ok())
            };
            if let Some(t) = mtime {
                latest = Some(match latest {
                    Some(prev) if prev >= t => prev,
                    _ => t,
                });
            }
        }
    }
    latest
}

/// 偵測檔案型別、語法語言、MIME Type 與是否可文字編輯
pub fn detect_file_type(path: &Path) -> FileTypeInfo {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "md" | "mdx" => FileTypeInfo {
            file_type: "markdown",
            language: "markdown",
            mime_type: "text/markdown; charset=utf-8",
            editable: true,
        },
        "json" | "jsonl" => FileTypeInfo {
            file_type: "json",
            language: "json",
            mime_type: "application/json; charset=utf-8",
            editable: true,
        },
        "csv" | "tsv" => FileTypeInfo {
            file_type: "csv",
            language: "csv",
            mime_type: "text/csv; charset=utf-8",
            editable: true,
        },
        "html" | "htm" => FileTypeInfo {
            file_type: "html",
            language: "html",
            mime_type: "text/html; charset=utf-8",
            editable: true,
        },
        "svg" => FileTypeInfo {
            file_type: "image",
            language: "svg",
            mime_type: "image/svg+xml",
            editable: true,
        },
        "png" => FileTypeInfo {
            file_type: "image",
            language: "png",
            mime_type: "image/png",
            editable: false,
        },
        "jpg" | "jpeg" => FileTypeInfo {
            file_type: "image",
            language: "jpeg",
            mime_type: "image/jpeg",
            editable: false,
        },
        "gif" => FileTypeInfo {
            file_type: "image",
            language: "gif",
            mime_type: "image/gif",
            editable: false,
        },
        "webp" => FileTypeInfo {
            file_type: "image",
            language: "webp",
            mime_type: "image/webp",
            editable: false,
        },
        "pdf" => FileTypeInfo {
            file_type: "pdf",
            language: "pdf",
            mime_type: "application/pdf",
            editable: false,
        },
        "rs" => FileTypeInfo {
            file_type: "code",
            language: "rust",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "ts" => FileTypeInfo {
            file_type: "code",
            language: "typescript",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "tsx" => FileTypeInfo {
            file_type: "code",
            language: "tsx",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "js" => FileTypeInfo {
            file_type: "code",
            language: "javascript",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "jsx" => FileTypeInfo {
            file_type: "code",
            language: "jsx",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "py" => FileTypeInfo {
            file_type: "code",
            language: "python",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "go" => FileTypeInfo {
            file_type: "code",
            language: "go",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "sh" | "bash" | "zsh" => FileTypeInfo {
            file_type: "code",
            language: "bash",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "toml" => FileTypeInfo {
            file_type: "code",
            language: "toml",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "yaml" | "yml" => FileTypeInfo {
            file_type: "code",
            language: "yaml",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "css" => FileTypeInfo {
            file_type: "code",
            language: "css",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "scss" => FileTypeInfo {
            file_type: "code",
            language: "scss",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "sql" => FileTypeInfo {
            file_type: "code",
            language: "sql",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        "xml" => FileTypeInfo {
            file_type: "code",
            language: "xml",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
        _ => FileTypeInfo {
            file_type: "text",
            language: "text",
            mime_type: "text/plain; charset=utf-8",
            editable: true,
        },
    }
}

fn summarize_subfolder(dir: &Path, is_brain: bool) -> (String, Vec<String>, usize) {
    let mut files = Vec::new();
    let mut types = BTreeSet::new();
    let mut total_words = 0usize;

    collect_subfolder_stats(dir, dir, is_brain, &mut files, &mut types, &mut total_words);
    files.sort();

    let count = files.len();
    let sample: Vec<String> = files.iter().take(4).cloned().collect();
    let types_vec: Vec<String> = types.into_iter().collect();

    let summary = if count == 0 {
        "空白子資料夾，目前尚未包含靜態產出檔案。".to_string()
    } else {
        let type_str = if types_vec.is_empty() {
            "混合檔案".to_string()
        } else {
            types_vec.join(" / ")
        };
        format!(
            "子資料夾共收錄 {count} 個檔案（{type_str}），主要項目包含 {}。",
            sample.join("、")
        )
    };

    let mut key_points: Vec<String> = files.into_iter().take(3).collect();
    if key_points.is_empty() {
        key_points.push("尚無檔案".to_string());
    }

    (summary, key_points, total_words)
}

fn collect_subfolder_stats(
    base: &Path,
    dir: &Path,
    is_brain: bool,
    files: &mut Vec<String>,
    types: &mut BTreeSet<String>,
    total_words: &mut usize,
) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || (is_brain && is_ignored_brain_entry(&name)) {
                continue;
            }
            if path.is_dir() {
                collect_subfolder_stats(base, &path, is_brain, files, types, total_words);
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let info = detect_file_type(&path);
                types.insert(info.file_type.to_string());
                if info.editable && files.len() < 40 {
                    if let Ok(text) = fs::read_to_string(&path) {
                        *total_words += count_words(&text);
                    }
                }
                files.push(rel);
            }
        }
    }
}

fn summarize_file(
    path: &Path,
    file_name: &str,
    info: FileTypeInfo,
) -> (String, String, Vec<String>, usize) {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    if !info.editable {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or(info.file_type)
            .to_ascii_uppercase();
        let human = format_bytes(size);
        let summary = match info.file_type {
            "image" => format!("圖像靜態資源（{ext} 格式，大小 {human}）。"),
            "pdf" => format!("PDF 靜態文件（大小 {human}）。"),
            _ => format!("二進位檔案（{ext}，大小 {human}）。"),
        };
        let key_points = vec![format!("格式：{ext}"), format!("檔案大小：{human}")];
        return (file_name.to_string(), summary, key_points, 0);
    }

    let raw = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
        Err(_) => {
            return (
                file_name.to_string(),
                format!("無法讀取檔案內容（大小 {}）。", format_bytes(size)),
                vec![format!("檔案大小：{}", format_bytes(size))],
                0,
            );
        }
    };

    let word_count = count_words(&raw);

    match info.file_type {
        "markdown" => summarize_markdown(&raw, file_name, word_count),
        "json" => summarize_json(&raw, path, file_name, size, word_count),
        "csv" => summarize_csv(&raw, path, file_name, word_count),
        "code" => summarize_code(&raw, file_name, info.language, word_count),
        "html" => summarize_html(&raw, file_name, word_count),
        _ => summarize_text(&raw, file_name, size, word_count),
    }
}

fn summarize_markdown(
    raw: &str,
    file_name: &str,
    word_count: usize,
) -> (String, String, Vec<String>, usize) {
    let mut title: Option<String> = None;
    let mut description: Option<String> = None;
    let body: String;

    let (fm_opt, body_slice) = parse_simple_frontmatter(raw);
    if let Some(fm) = fm_opt {
        if let Some(t) = fm.title.filter(|s| !s.trim().is_empty()) {
            title = Some(t.trim().to_string());
        }
        if let Some(d) = fm.description.filter(|s| !s.trim().is_empty()) {
            description = Some(d.trim().to_string());
        }
        body = body_slice.to_string();
    } else {
        body = strip_raw_frontmatter(raw).to_string();
    }
    if title.is_none() {
        title = extract_first_h1(&body);
    }

    let mut key_points = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("## ") || t.starts_with("### ") {
            let heading = t
                .trim_start_matches('#')
                .trim()
                .trim_end_matches('#')
                .trim();
            let clean = strip_inline_markdown(heading);
            if !clean.is_empty() && !key_points.contains(&clean) {
                key_points.push(truncate_chars(&clean, 60));
                if key_points.len() >= 3 {
                    break;
                }
            }
        }
    }

    let summary = if let Some(desc) = description {
        truncate_chars(&strip_inline_markdown(&desc), 140)
    } else if let Some(para) = extract_first_markdown_paragraph(&body) {
        truncate_chars(&para, 140)
    } else {
        format!("Markdown 文件，共約 {word_count} 字。")
    };

    if key_points.is_empty() {
        key_points.push(format!("全文約 {word_count} 字"));
    }

    let final_title = title.unwrap_or_else(|| file_stem_or_name(file_name));
    (final_title, summary, key_points, word_count)
}

fn summarize_json(
    raw: &str,
    path: &Path,
    file_name: &str,
    size: u64,
    word_count: usize,
) -> (String, String, Vec<String>, usize) {
    let is_jsonl = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.eq_ignore_ascii_case("jsonl"))
        .unwrap_or(false);

    if is_jsonl {
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        let count = lines.len();
        let mut key_points = vec![format!("共 {count} 筆 JSONL 紀錄")];
        if let Some(first) = lines.first() {
            if let Ok(serde_json::Value::Object(map)) = serde_json::from_str(first) {
                let keys: Vec<String> = map.keys().take(4).cloned().collect();
                for k in keys.iter().take(2) {
                    key_points.push(format!("欄位：{k}"));
                }
                let summary = format!(
                    "JSONL 串流資料檔，共 {count} 筆紀錄，主要欄位包含 {}。",
                    keys.join("、")
                );
                return (file_name.to_string(), summary, key_points, word_count);
            }
        }
        return (
            file_name.to_string(),
            format!("JSONL 結構化紀錄檔，共 {count} 筆資料（{}）。", format_bytes(size)),
            key_points,
            word_count,
        );
    }

    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(serde_json::Value::Object(map)) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            let preview: Vec<String> = keys.iter().take(5).cloned().collect();
            let summary = format!(
                "JSON 物件設定/資料檔，包含 {} 個頂層欄位：{}。",
                keys.len(),
                preview.join("、")
            );
            let mut key_points: Vec<String> = keys.into_iter().take(3).collect();
            if key_points.is_empty() {
                key_points.push("空白 JSON 物件".to_string());
            }
            (file_name.to_string(), summary, key_points, word_count)
        }
        Ok(serde_json::Value::Array(arr)) => {
            let mut key_points = vec![format!("共 {} 筆陣列項目", arr.len())];
            if let Some(serde_json::Value::Object(map)) = arr.first() {
                for k in map.keys().take(2) {
                    key_points.push(format!("元素欄位：{k}"));
                }
            }
            let summary = format!(
                "JSON 陣列資料檔，共收錄 {} 筆元素（{}）。",
                arr.len(),
                format_bytes(size)
            );
            (file_name.to_string(), summary, key_points, word_count)
        }
        _ => (
            file_name.to_string(),
            format!("JSON 資料檔（大小 {}）。", format_bytes(size)),
            vec![format!("檔案大小：{}", format_bytes(size))],
            word_count,
        ),
    }
}

fn summarize_csv(
    raw: &str,
    path: &Path,
    file_name: &str,
    word_count: usize,
) -> (String, String, Vec<String>, usize) {
    let sep = if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.eq_ignore_ascii_case("tsv"))
        .unwrap_or(false)
    {
        '\t'
    } else {
        ','
    };

    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return (
            file_name.to_string(),
            "空白 CSV 表格檔案。".to_string(),
            vec!["0 筆資料列".to_string()],
            0,
        );
    }

    let headers: Vec<String> = lines[0]
        .split(sep)
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let row_count = lines.len().saturating_sub(1);
    let col_preview: Vec<String> = headers.iter().take(5).cloned().collect();

    let summary = format!(
        "結構化表格資料，共 {row_count} 筆資料列、{} 個欄位（{}）。",
        headers.len(),
        col_preview.join("、")
    );
    let mut key_points: Vec<String> = headers.into_iter().take(3).collect();
    if key_points.is_empty() {
        key_points.push(format!("共 {row_count} 列"));
    }

    (file_name.to_string(), summary, key_points, word_count)
}

fn summarize_code(
    raw: &str,
    file_name: &str,
    language: &str,
    word_count: usize,
) -> (String, String, Vec<String>, usize) {
    let line_count = raw.lines().count();
    let mut doc_lines = Vec::new();
    let mut symbols = Vec::new();

    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if idx < 15 {
            if let Some(c) = trimmed
                .strip_prefix("///")
                .or_else(|| trimmed.strip_prefix("//!"))
                .or_else(|| trimmed.strip_prefix("//"))
                .or_else(|| {
                    if matches!(language, "python" | "bash" | "yaml" | "toml") {
                        trimmed.strip_prefix('#')
                    } else {
                        None
                    }
                })
            {
                let clean = c.trim();
                if !clean.is_empty() && !clean.starts_with('!') {
                    doc_lines.push(clean.to_string());
                }
            }
        }

        if symbols.len() < 3 {
            if let Some(sym) = extract_code_symbol(trimmed, language) {
                if !symbols.contains(&sym) {
                    symbols.push(sym);
                }
            }
        }
    }

    let summary = if !doc_lines.is_empty() {
        truncate_chars(&doc_lines.join(" "), 140)
    } else if !symbols.is_empty() {
        format!(
            "{language} 程式碼/設定檔（共 {line_count} 行），主要定義：{}。",
            symbols.join("、")
        )
    } else {
        format!("{language} 程式碼/設定檔，共 {line_count} 行。")
    };

    let mut key_points = symbols;
    if key_points.is_empty() {
        key_points.push(format!("語言：{language}"));
        key_points.push(format!("總行數：{line_count} 行"));
    }

    (file_name.to_string(), summary, key_points, word_count)
}

fn extract_code_symbol(trimmed: &str, language: &str) -> Option<String> {
    if matches!(language, "toml") && trimmed.starts_with('[') && trimmed.ends_with(']') {
        return Some(trimmed.to_string());
    }
    if matches!(language, "yaml")
        && !trimmed.starts_with('#')
        && !trimmed.starts_with('-')
        && trimmed.contains(':')
    {
        if let Some((key, _)) = trimmed.split_once(':') {
            let k = key.trim();
            if !k.is_empty() && !k.contains(' ') {
                return Some(format!("{k}:"));
            }
        }
    }

    for prefix in [
        "pub async fn ",
        "pub fn ",
        "async fn ",
        "fn ",
        "pub struct ",
        "struct ",
        "pub enum ",
        "enum ",
        "pub trait ",
        "trait ",
        "export default function ",
        "export async function ",
        "export function ",
        "export interface ",
        "export type ",
        "export class ",
        "export const ",
        "function ",
        "class ",
        "def ",
        "async def ",
        "func ",
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let ident: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if !ident.is_empty() {
                return Some(format!("{}{}", prefix.trim(), format!(" {ident}")));
            }
        }
    }
    None
}

fn summarize_html(
    raw: &str,
    file_name: &str,
    word_count: usize,
) -> (String, String, Vec<String>, usize) {
    let title = extract_html_tag(raw, "title").unwrap_or_else(|| file_name.to_string());
    let mut key_points = Vec::new();
    for tag in ["h1", "h2", "h3"] {
        if let Some(val) = extract_html_tag(raw, tag) {
            if !val.is_empty() && !key_points.contains(&val) {
                key_points.push(truncate_chars(&val, 60));
            }
        }
    }
    let plain = strip_html_tags(raw);
    let summary = if !plain.is_empty() {
        truncate_chars(&plain, 140)
    } else {
        format!("HTML 靜態網頁文件（{title}）。")
    };
    if key_points.is_empty() {
        key_points.push(format!("網頁標題：{title}"));
    }
    (title, summary, key_points, word_count)
}

fn summarize_text(
    raw: &str,
    file_name: &str,
    size: u64,
    word_count: usize,
) -> (String, String, Vec<String>, usize) {
    let non_empty: Vec<String> = raw
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let summary = if !non_empty.is_empty() {
        truncate_chars(&non_empty.iter().take(3).cloned().collect::<Vec<_>>().join(" "), 140)
    } else {
        format!("純文字檔案（大小 {}）。", format_bytes(size))
    };

    let mut key_points: Vec<String> = non_empty
        .into_iter()
        .take(3)
        .map(|l| truncate_chars(&l, 60))
        .collect();
    if key_points.is_empty() {
        key_points.push(format!("大小：{}", format_bytes(size)));
    }

    (file_name.to_string(), summary, key_points, word_count)
}

fn build_chapter_overview(
    spec: &RootSpec,
    sub_chapters: &[OutlineSubChapter],
    total_files: usize,
) -> String {
    let source_label = if spec.source == "antigravity" {
        "Antigravity 對話產出章節"
    } else {
        "靜態知識與產出章節"
    };

    if sub_chapters.is_empty() {
        return format!("{source_label}，目前尚未包含子項目。");
    }

    let titles: Vec<&str> = sub_chapters
        .iter()
        .take(3)
        .map(|s| s.title.as_str())
        .collect();
    format!(
        "{source_label}，包含 {} 個直屬子章節（共 {total_files} 個檔案），涵蓋 {} 等主題。",
        sub_chapters.len(),
        titles.join("、")
    )
}

fn extract_match_snippet(text: &str, q_lower: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.to_lowercase().contains(q_lower) {
            return Some(strip_inline_markdown(trimmed));
        }
    }
    None
}

fn sanitize_virtual_path(input: &str) -> Result<String, StaticStoreError> {
    if input.is_empty() || input.contains('\0') || input.contains('\\') {
        return Err(StaticStoreError::InvalidPath(input.to_string()));
    }
    let trimmed = input.trim();
    if trimmed.starts_with('/') {
        return Err(StaticStoreError::InvalidPath(input.to_string()));
    }

    let path = Path::new(trimmed);
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(os) => {
                let s = os.to_string_lossy();
                if s.is_empty() || s == "." || s == ".." {
                    return Err(StaticStoreError::InvalidPath(input.to_string()));
                }
                parts.push(s.to_string());
            }
            _ => return Err(StaticStoreError::InvalidPath(input.to_string())),
        }
    }

    if parts.is_empty() {
        return Err(StaticStoreError::InvalidPath(input.to_string()));
    }
    Ok(parts.join("/"))
}

fn sanitize_single_filename(input: &str) -> Result<String, StaticStoreError> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('.')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(StaticStoreError::InvalidPath(format!(
            "不合法的檔名：{input}"
        )));
    }
    Ok(trimmed.to_string())
}

fn strip_virtual_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    if path == prefix {
        return Some("");
    }
    path.strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix('/'))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let counter = TEMP_WRITE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let temp_name = format!(".{file_name}.tmp.{}.{counter}", std::process::id());
    let temp_path = path.with_file_name(temp_name);
    fs::write(&temp_path, bytes)?;
    if let Err(e) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(e);
    }
    Ok(())
}

fn strip_raw_frontmatter(raw: &str) -> &str {
    let trimmed = raw.trim_start();
    if let Some(after_first) = trimmed.strip_prefix("---") {
        if let Some(end_idx) = after_first.find("\n---") {
            let rest = &after_first[end_idx + 4..];
            return rest.trim_start_matches(['\r', '\n']);
        }
    }
    raw
}

fn extract_first_h1(body: &str) -> Option<String> {
    for line in body.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("# ") {
            let clean = strip_inline_markdown(rest.trim());
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

fn extract_first_markdown_paragraph(body: &str) -> Option<String> {
    let mut in_code_block = false;
    let mut para_lines = Vec::new();

    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }
        if t.is_empty() {
            if !para_lines.is_empty() {
                break;
            }
            continue;
        }
        if t.starts_with('#')
            || t.starts_with("---")
            || t.starts_with("![")
            || t.starts_with('|')
            || t.starts_with("<!--")
        {
            if !para_lines.is_empty() {
                break;
            }
            continue;
        }

        let cleaned = t
            .trim_start_matches(['>', '-', '*', '+'])
            .trim();
        let cleaned = strip_inline_markdown(cleaned);
        if !cleaned.is_empty() {
            para_lines.push(cleaned);
        }
    }

    if para_lines.is_empty() {
        None
    } else {
        Some(para_lines.join(" "))
    }
}

fn strip_inline_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // [label](url) -> label
        if chars[i] == '[' {
            if let Some(close_bracket) = chars[i + 1..].iter().position(|&c| c == ']') {
                let cb_idx = i + 1 + close_bracket;
                if cb_idx + 1 < chars.len() && chars[cb_idx + 1] == '(' {
                    if let Some(close_paren) = chars[cb_idx + 2..].iter().position(|&c| c == ')') {
                        for ch in &chars[i + 1..cb_idx] {
                            out.push(*ch);
                        }
                        i = cb_idx + 2 + close_paren + 1;
                        continue;
                    }
                }
            }
        }
        if matches!(chars[i], '*' | '`' | '~') {
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_html_tag(raw: &str, tag: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = lower.find(&open)?;
    let after_open = raw[start..].find('>')? + start + 1;
    let end = lower[after_open..].find(&close)? + after_open;
    let text = strip_html_tags(&raw[after_open..end]);
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn strip_html_tags(raw: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn count_words(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_ascii_word = false;

    for ch in text.chars() {
        if is_cjk(ch) {
            if in_ascii_word {
                count += 1;
                in_ascii_word = false;
            }
            count += 1;
        } else if ch.is_alphanumeric() || ch == '_' {
            in_ascii_word = true;
        } else if in_ascii_word {
            count += 1;
            in_ascii_word = false;
        }
    }
    if in_ascii_word {
        count += 1;
    }
    count
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
    )
}

fn file_stem_or_name(file_name: &str) -> String {
    Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(file_name)
        .to_string()
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut iter = s.chars();
    let collected: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

pub fn percent_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            b => encoded.push_str(&format!("%{b:02X}")),
        }
    }
    encoded
}

pub fn path_modified_iso(path: &Path) -> String {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .map(system_time_to_iso)
        .unwrap_or_else(|| Utc::now().to_rfc3339())
}

pub fn system_time_to_iso(st: SystemTime) -> String {
    let dt: DateTime<Utc> = st.into();
    dt.to_rfc3339()
}
