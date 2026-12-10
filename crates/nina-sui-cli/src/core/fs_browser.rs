use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::settings::expand_tilde;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathBreadcrumb {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathShortcut {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseDirEntry {
    pub name: String,
    pub path: String,
    pub is_hidden: bool,
    #[serde(default = "default_folder_kind")]
    pub kind: String,
    #[serde(default)]
    pub size: u64,
}

fn default_folder_kind() -> String {
    "folder".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseFsResponse {
    pub current_path: String,
    pub parent_path: Option<String>,
    pub breadcrumbs: Vec<PathBreadcrumb>,
    pub shortcuts: Vec<PathShortcut>,
    pub entries: Vec<BrowseDirEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MkdirResponse {
    pub ok: bool,
    pub path: String,
    pub name: String,
}

/// 瀏覽本機／容器檔案系統中的資料夾，供前端視窗化選擇器使用
pub fn browse_directory(
    repo_root: &Path,
    zdoc_root: &Path,
    antigravity_home: Option<&Path>,
    requested_path: Option<&str>,
    show_hidden: bool,
) -> std::io::Result<BrowseFsResponse> {
    browse_directory_with_options(
        repo_root,
        zdoc_root,
        antigravity_home,
        requested_path,
        show_hidden,
        false,
    )
}

/// 瀏覽本機／容器檔案系統（支援 `include_files = true` 以供視覺化挑選 SSH 私鑰等檔案，絕不讀取檔案內容）
pub fn browse_directory_with_options(
    repo_root: &Path,
    zdoc_root: &Path,
    antigravity_home: Option<&Path>,
    requested_path: Option<&str>,
    show_hidden: bool,
    include_files: bool,
) -> std::io::Result<BrowseFsResponse> {
    let target = resolve_browse_target(repo_root, requested_path);
    let current = target.canonicalize().unwrap_or(target);

    if !current.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("找不到資料夾：{}", current.display()),
        ));
    }

    let parent_path = current
        .parent()
        .map(|p| p.to_string_lossy().to_string());

    let mut entries = Vec::new();
    for entry in fs::read_dir(&current)?.flatten() {
        let path = entry.path();
        let is_dir = path.is_dir();
        let is_file = !is_dir && path.is_file();
        if !is_dir && !(include_files && is_file) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let is_hidden = name.starts_with('.');
        if is_hidden && !show_hidden {
            continue;
        }
        let size = if is_file {
            fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        entries.push(BrowseDirEntry {
            name,
            path: path.to_string_lossy().to_string(),
            is_hidden,
            kind: if is_dir {
                "folder".to_string()
            } else {
                "file".to_string()
            },
            size,
        });
    }

    entries.sort_by(|a, b| {
        let a_is_file = a.kind != "folder";
        let b_is_file = b.kind != "folder";
        a_is_file
            .cmp(&b_is_file)
            .then_with(|| a.is_hidden.cmp(&b.is_hidden))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let breadcrumbs = build_breadcrumbs(&current);
    let shortcuts = build_shortcuts(repo_root, zdoc_root, antigravity_home, include_files);

    Ok(BrowseFsResponse {
        current_path: current.to_string_lossy().to_string(),
        parent_path,
        breadcrumbs,
        shortcuts,
        entries,
    })
}

/// 於指定完整路徑下建立新資料夾
pub fn create_directory_at(parent_path: &str, name: &str) -> std::io::Result<MkdirResponse> {
    let clean_name = name.trim();
    if clean_name.is_empty()
        || clean_name.contains('/')
        || clean_name.contains('\\')
        || clean_name.contains('\0')
        || clean_name == "."
        || clean_name == ".."
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("不合法的資料夾名稱：{name}"),
        ));
    }

    let parent = expand_tilde(parent_path);
    if !parent.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("父資料夾不存在：{}", parent.display()),
        ));
    }

    let canon_parent = parent.canonicalize().unwrap_or(parent);
    let target = canon_parent.join(clean_name);
    if target.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("資料夾已存在：{}", target.display()),
        ));
    }

    fs::create_dir(&target)?;
    let canon_target = target.canonicalize().unwrap_or(target);

    Ok(MkdirResponse {
        ok: true,
        path: canon_target.to_string_lossy().to_string(),
        name: clean_name.to_string(),
    })
}

fn resolve_browse_target(repo_root: &Path, requested: Option<&str>) -> PathBuf {
    if let Some(raw) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        let expanded = expand_tilde(raw);
        let candidate = if expanded.is_absolute() {
            expanded
        } else {
            repo_root.join(expanded)
        };
        if candidate.is_dir() {
            return candidate;
        }
        // 若目標尚未建立，回退至最深已存在的祖先目錄方便瀏覽
        let mut probe = candidate.parent();
        while let Some(ancestor) = probe {
            if ancestor.is_dir() {
                return ancestor.to_path_buf();
            }
            probe = ancestor.parent();
        }
    }
    repo_root.to_path_buf()
}

fn build_breadcrumbs(current: &Path) -> Vec<PathBreadcrumb> {
    let mut crumbs = Vec::new();
    let mut acc = PathBuf::new();

    for comp in current.components() {
        acc.push(comp.as_os_str());
        let label = match comp {
            std::path::Component::RootDir => "/".to_string(),
            other => other.as_os_str().to_string_lossy().to_string(),
        };
        crumbs.push(PathBreadcrumb {
            name: label,
            path: acc.to_string_lossy().to_string(),
        });
    }

    crumbs
}

fn build_shortcuts(
    repo_root: &Path,
    zdoc_root: &Path,
    antigravity_home: Option<&Path>,
    include_files: bool,
) -> Vec<PathShortcut> {
    let mut list = Vec::new();
    let mut seen = Vec::<PathBuf>::new();

    let mut push_if_dir = |label: &str, path: &Path| {
        if !path.is_dir() {
            return;
        }
        let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if seen.contains(&canon) {
            return;
        }
        seen.push(canon.clone());
        list.push(PathShortcut {
            label: label.to_string(),
            path: canon.to_string_lossy().to_string(),
        });
    };

    if include_files {
        if let Some(base) = BaseDirs::new() {
            let ssh_dir = base.home_dir().join(".ssh");
            push_if_dir("SSH 金鑰 (~/.ssh)", &ssh_dir);
        }
    }

    if let Some(agy) = antigravity_home {
        push_if_dir("Antigravity 目錄", agy);
    }
    push_if_dir("zdoc 文件庫", zdoc_root);
    push_if_dir("專案目錄", repo_root);

    if let Some(base) = BaseDirs::new() {
        let home = base.home_dir();
        push_if_dir("家目錄", home);
        let ssh_dir = home.join(".ssh");
        push_if_dir(".ssh", &ssh_dir);
        let gemini_dir = home.join(".gemini");
        push_if_dir(".gemini", &gemini_dir);
    }

    list
}
