use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::antigravity::discover_antigravity_home;

pub const GROUP_CONVERSATIONS: &str = "conversations";
pub const GROUP_BRAIN: &str = "brain";
pub const GROUP_ZDOC_PREFIX: &str = "zdoc/";
pub const UNIFIED_DATA_DIR_NAME: &str = "nina-sui-data";

/// 偵測是否執行於 Docker 容器內
pub fn is_running_in_docker() -> bool {
    #[cfg(not(test))]
    {
        if std::env::var("NINA_IN_DOCKER")
            .ok()
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false)
        {
            return true;
        }
        if Path::new("/.dockerenv").exists() {
            return true;
        }
    }
    false
}

/// 預設本地同步根目錄（未套用使用者自訂路徑覆寫前）：優先 `NINA_DATA_DIR`（Docker 預設 `/data/nina-sui-data`），否則 `<repo_root>/nina-sui-data`
pub fn default_unified_data_root(repo_root: &Path) -> PathBuf {
    #[cfg(not(test))]
    {
        if let Ok(raw) = std::env::var("NINA_DATA_DIR") {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return resolve_user_path(repo_root, trimmed);
            }
        }
    }
    repo_root.join(UNIFIED_DATA_DIR_NAME)
}

/// 統一本地同步根目錄（1:1 對應 Google Drive 目標資料夾）：
/// 優先順序：1) Drive 設定自訂 `local_sync_dir` -> 2) 環境變數 `NINA_DATA_DIR` -> 3) `<repo_root>/nina-sui-data`
pub fn unified_data_root(repo_root: &Path) -> PathBuf {
    if let Some(custom) = crate::gdrive_sync::load_sync_state(repo_root)
        .local_sync_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return resolve_user_path(repo_root, custom);
    }
    default_unified_data_root(repo_root)
}

pub fn unified_zdoc_dir(repo_root: &Path) -> PathBuf {
    unified_data_root(repo_root).join("zdoc")
}

pub fn unified_wiki_dir(repo_root: &Path) -> PathBuf {
    unified_data_root(repo_root).join("wiki-doc")
}

pub fn unified_schema_dir(repo_root: &Path) -> PathBuf {
    unified_data_root(repo_root).join("schema")
}

pub fn unified_vault_dir(repo_root: &Path) -> PathBuf {
    unified_data_root(repo_root).join("vault")
}

fn dir_has_non_hidden_entries(dir: &Path) -> bool {
    fs::read_dir(dir)
        .ok()
        .map(|it| {
            it.flatten().any(|e| {
                !e.file_name().to_string_lossy().starts_with('.')
            })
        })
        .unwrap_or(false)
}

fn copy_dir_non_destructive(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let s = entry.path();
        let d = dst.join(&name);
        if s.is_dir() {
            copy_dir_non_destructive(&s, &d);
        } else if s.is_file() && !d.exists() {
            let _ = fs::copy(&s, &d);
        }
    }
}

/// 確保統一本機同步根目錄 `<repo_root>/nina-sui-data/` 存在（遵循零空資料夾原則：僅在有檔案需遷移時才建立子資料夾）
pub fn ensure_unified_data_layout(repo_root: &Path) {
    let root = unified_data_root(repo_root);
    let _ = fs::create_dir_all(&root);

    // 遷移舊版 .nina-sui/wiki -> nina-sui-data/wiki-doc（僅在來源有檔時建立）
    let wiki_dir = unified_wiki_dir(repo_root);
    let legacy_wiki = repo_root.join(".nina-sui").join("wiki");
    if !dir_has_non_hidden_entries(&wiki_dir) && dir_has_non_hidden_entries(&legacy_wiki) {
        copy_dir_non_destructive(&legacy_wiki, &wiki_dir);
    }

    // 遷移舊版 zdoc -> nina-sui-data/（僅在來源有檔時安全複製）
    let zdoc_dir = unified_zdoc_dir(repo_root);
    if !dir_has_non_hidden_entries(&zdoc_dir) {
        let legacy_repo_zdoc = repo_root.join("zdoc");
        if dir_has_non_hidden_entries(&legacy_repo_zdoc) {
            copy_dir_non_destructive(&legacy_repo_zdoc, &zdoc_dir);
        }
    }
}
pub const DEFAULT_GROUP_UNCATEGORIZED: &str = "uncategorized";

pub const ZDOC_PALETTE: &[&str] = &[
    "#2563eb", // blue
    "#059669", // emerald
    "#d97706", // amber
    "#db2777", // pink
    "#0891b2", // cyan
    "#7c3aed", // violet
    "#ea580c", // orange
    "#4f46e5", // indigo
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderGroup {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StaticDirConfig {
    pub id: String,
    pub label: String,
    pub path: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub group_id: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettings {
    #[serde(default = "default_true")]
    pub show_antigravity_conversations: bool,
    #[serde(default = "default_true")]
    pub show_antigravity_brain: bool,
    /// Antigravity 系統主目錄（None 時自動偵測 ~/.gemini/antigravity 或 $ANTIGRAVITY_HOME）
    #[serde(default)]
    pub antigravity_home: Option<String>,
    /// zdoc 根目錄（None 時自動對應 <ANTIGRAVITY_HOME>/zdoc）
    #[serde(default)]
    pub zdoc_root: Option<String>,
    #[serde(default)]
    pub onboarding_dismissed: bool,
    #[serde(default)]
    pub static_dirs: Vec<StaticDirConfig>,
    #[serde(default = "default_groups")]
    pub groups: Vec<FolderGroup>,
    #[serde(default)]
    pub folder_group_map: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsResponse {
    pub settings: WorkspaceSettings,
    pub resolved_antigravity_home: Option<String>,
    pub resolved_zdoc_root: String,
    pub resolved_static_dir_paths: Vec<String>,
    pub antigravity_connected: bool,
    pub settings_file_path: String,
    pub repo_root_path: String,
}

pub fn default_groups() -> Vec<FolderGroup> {
    vec![
        FolderGroup {
            id: GROUP_CONVERSATIONS.to_string(),
            name: "conversations（對話紀錄）".to_string(),
            icon: "💬".to_string(),
            color: "#0891b2".to_string(),
            order: 1,
        },
        FolderGroup {
            id: GROUP_BRAIN.to_string(),
            name: "brain（產出文件）".to_string(),
            icon: "🧠".to_string(),
            color: "#7c3aed".to_string(),
            order: 2,
        },
    ]
}

pub fn color_for_zdoc_group(name: &str, idx: usize) -> String {
    let hash: usize = name
        .bytes()
        .fold(idx, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    ZDOC_PALETTE[hash % ZDOC_PALETTE.len()].to_string()
}

impl Default for WorkspaceSettings {
    fn default() -> Self {
        Self {
            show_antigravity_conversations: true,
            show_antigravity_brain: true,
            antigravity_home: None,
            zdoc_root: None,
            onboarding_dismissed: false,
            static_dirs: Vec::new(),
            groups: default_groups(),
            folder_group_map: HashMap::new(),
        }
    }
}

impl WorkspaceSettings {
    pub fn settings_file(repo_root: &Path) -> PathBuf {
        repo_root.join(".nina-sui/settings.json")
    }

    /// 載入 `.nina-sui/settings.json`；若尚未建立則套用預設與 CLI 初始參數
    pub fn load_or_default(
        repo_root: &Path,
        cli_antigravity_home: Option<&Path>,
        cli_static_dir: Option<&Path>,
    ) -> Self {
        let path = Self::settings_file(repo_root);
        let mut settings = if path.is_file() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|raw| serde_json::from_str::<WorkspaceSettings>(&raw).ok())
                .unwrap_or_default()
        } else {
            let mut defaults = Self::default();
            if let Some(agy) = cli_antigravity_home {
                defaults.antigravity_home = Some(agy.to_string_lossy().to_string());
            }
            defaults
        };

        // 若 CLI 明確指定了 --antigravity-home 且設定檔內為空，補上作為初始值
        if settings
            .antigravity_home
            .as_deref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(true)
        {
            if let Some(agy) = cli_antigravity_home {
                settings.antigravity_home = Some(agy.to_string_lossy().to_string());
            }
        }

        // 若 CLI 明確指定了 --static-dir 且尚未加入，加入自訂資料夾清單
        if let Some(sd) = cli_static_dir {
            let sd_str = sd.to_string_lossy().to_string();
            let resolved_cli = resolve_user_path(repo_root, &sd_str);
            if !settings
                .static_dirs
                .iter()
                .any(|d| resolve_user_path(repo_root, &d.path) == resolved_cli)
            {
                let label = sd
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "custom-static".to_string());
                settings.static_dirs.push(StaticDirConfig {
                    id: slugify_id(&label, "dir"),
                    label,
                    path: sd_str,
                    enabled: true,
                    group_id: None,
                });
            }
        }

        settings.normalize();
        settings
    }

    /// 清理並補齊固定類群與欄位
    pub fn normalize(&mut self) {
        self.antigravity_home = self
            .antigravity_home
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        self.zdoc_root = self
            .zdoc_root
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        // 保留固定系統類群（conversations、brain）並移除舊版預設殘留類群（若無明確使用）
        let mut seen_group_ids = HashSet::new();
        let mut cleaned_groups = Vec::new();

        // 1. 確保兩個固定系統類群始終存在於最前方
        for fixed in default_groups() {
            let existing = self.groups.iter().find(|g| g.id == fixed.id);
            let mut merged = fixed.clone();
            if let Some(ex) = existing {
                if !ex.color.trim().is_empty() {
                    merged.color = ex.color.clone();
                }
            }
            seen_group_ids.insert(merged.id.clone());
            cleaned_groups.push(merged);
        }

        // 2. 保留使用者自訂額外類群（排除舊版 learning/irm_project/antigravity/uncategorized 若未出現在 folder_group_map）
        let legacy_ids: HashSet<&str> = ["learning", "irm_project", "antigravity", "uncategorized"]
            .into_iter()
            .collect();
        let used_group_ids: HashSet<&str> = self
            .folder_group_map
            .values()
            .map(String::as_str)
            .chain(self.static_dirs.iter().filter_map(|d| d.group_id.as_deref()))
            .collect();

        for (idx, mut g) in self.groups.drain(..).enumerate() {
            g.name = g.name.trim().to_string();
            if g.name.is_empty() {
                continue;
            }
            if seen_group_ids.contains(&g.id) {
                continue;
            }
            if legacy_ids.contains(g.id.as_str()) && !used_group_ids.contains(g.id.as_str()) {
                continue;
            }
            let raw_id = if g.id.trim().is_empty() {
                slugify_id(&g.name, &format!("group-{}", idx + 1))
            } else {
                g.id.trim().to_string()
            };
            if seen_group_ids.contains(&raw_id) {
                continue;
            }
            seen_group_ids.insert(raw_id.clone());
            g.id = raw_id;
            if g.color.trim().is_empty() {
                g.color = "#64748b".to_string();
            }
            if g.order < 10 {
                g.order = 50 + idx;
            }
            cleaned_groups.push(g);
        }

        cleaned_groups.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
        self.groups = cleaned_groups;

        // 清理自訂靜態資料夾
        let mut seen_dir_ids = HashSet::new();
        let mut cleaned_dirs = Vec::new();
        for (idx, mut d) in self.static_dirs.drain(..).enumerate() {
            d.path = d.path.trim().to_string();
            if d.path.is_empty() {
                continue;
            }
            d.label = d.label.trim().to_string();
            if d.label.is_empty() {
                d.label = Path::new(&d.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("folder-{}", idx + 1));
            }
            let raw_id = if d.id.trim().is_empty() {
                slugify_id(&d.label, &format!("dir-{}", idx + 1))
            } else {
                slugify_id(&d.id, &format!("dir-{}", idx + 1))
            };
            let mut unique_id = raw_id.clone();
            let mut suffix = 2usize;
            while seen_dir_ids.contains(&unique_id) {
                unique_id = format!("{raw_id}-{suffix}");
                suffix += 1;
            }
            seen_dir_ids.insert(unique_id.clone());
            d.id = unique_id;
            cleaned_dirs.push(d);
        }
        self.static_dirs = cleaned_dirs;
    }

    /// 持久化設定至 `.nina-sui/settings.json`，並確保 `zdoc` 根目錄存在（保持空白不建範例資料夾）
    pub fn save(
        &mut self,
        repo_root: &Path,
        fallback_cli_agy: Option<&Path>,
    ) -> std::io::Result<()> {
        self.normalize();

        let file_path = Self::settings_file(repo_root);
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let formatted = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::other(format!("序列化設定失敗: {e}")))?;
        fs::write(&file_path, formatted)?;

        // 確保 zdoc 根目錄存在（不建立任何範例資料夾，維持乾淨）
        let zdoc_dir = self.resolve_zdoc_root(repo_root, fallback_cli_agy);
        let _ = fs::create_dir_all(&zdoc_dir);

        Ok(())
    }

    pub fn resolve_antigravity_home(&self, fallback_cli: Option<&Path>) -> Option<PathBuf> {
        if let Some(ref raw) = self.antigravity_home {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return Some(expand_tilde(trimmed));
            }
        }
        discover_antigravity_home(fallback_cli)
    }

    /// 偵測指定的 Antigravity 目錄是否真實包含 Antigravity IDE 狀態（避免單純因存在 zdoc 目錄而誤判）
    pub fn is_valid_antigravity_home(path: &Path) -> bool {
        if !path.is_dir() {
            return false;
        }
        path.join("brain").is_dir()
            || path.join("conversations").is_dir()
            || path.join("daemon").is_dir()
            || path.join("code_tracker").is_dir()
            || path.join("config").is_dir()
    }

    /// 解析 `zdoc/` 根目錄：預設統一於 `<repo_root>/nina-sui-data/zdoc`（與 Google Drive `nina-sui/zdoc` 1:1 對應）
    pub fn resolve_zdoc_root(
        &self,
        repo_root: &Path,
        fallback_cli: Option<&Path>,
    ) -> PathBuf {
        if let Some(ref raw) = self.zdoc_root {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return resolve_user_path(repo_root, trimmed);
            }
        }
        if let Some(cli_agy) = fallback_cli {
            if cli_agy.join("zdoc").is_dir() {
                return cli_agy.join("zdoc");
            }
        }
        unified_zdoc_dir(repo_root)
    }

    pub fn find_group(&self, group_id: &str) -> Option<FolderGroup> {
        self.groups.iter().find(|g| g.id == group_id).cloned()
    }

    pub fn build_response(
        &self,
        repo_root: &Path,
        fallback_cli_agy: Option<&Path>,
    ) -> SettingsResponse {
        let resolved_home = self.resolve_antigravity_home(fallback_cli_agy);
        let agy_connected = resolved_home
            .as_ref()
            .map(|p| Self::is_valid_antigravity_home(p))
            .unwrap_or(false);
        let resolved_zdoc = self.resolve_zdoc_root(repo_root, fallback_cli_agy);
        let resolved_zdoc_canon = resolved_zdoc.canonicalize().unwrap_or(resolved_zdoc);
        let resolved_static_dir_paths: Vec<String> = self
            .static_dirs
            .iter()
            .map(|d| {
                let p = resolve_user_path(repo_root, &d.path);
                p.canonicalize()
                    .unwrap_or(p)
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        let repo_canon = repo_root
            .canonicalize()
            .unwrap_or_else(|_| repo_root.to_path_buf());

        SettingsResponse {
            settings: self.clone(),
            resolved_antigravity_home: resolved_home.map(|p| {
                p.canonicalize()
                    .unwrap_or(p)
                    .to_string_lossy()
                    .to_string()
            }),
            resolved_zdoc_root: resolved_zdoc_canon.to_string_lossy().to_string(),
            resolved_static_dir_paths,
            antigravity_connected: agy_connected,
            settings_file_path: Self::settings_file(repo_root).to_string_lossy().to_string(),
            repo_root_path: repo_canon.to_string_lossy().to_string(),
        }
    }
}

pub fn expand_tilde(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        if let Some(base) = BaseDirs::new() {
            return base.home_dir().to_path_buf();
        }
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(base) = BaseDirs::new() {
            return base.home_dir().join(rest);
        }
    }
    PathBuf::from(trimmed)
}

pub fn resolve_user_path(repo_root: &Path, raw: &str) -> PathBuf {
    let expanded = expand_tilde(raw);
    if expanded.is_absolute() {
        expanded
    } else {
        repo_root.join(expanded)
    }
}

pub fn slugify_id(input: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if ch == '-' || ch.is_whitespace() || ch == '/' {
            if !prev_dash && !out.is_empty() {
                out.push('-');
                prev_dash = true;
            }
        } else if !ch.is_control() {
            out.push(ch);
            prev_dash = false;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}
