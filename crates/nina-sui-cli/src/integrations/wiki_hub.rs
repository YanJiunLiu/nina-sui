use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GitLabWikiSelectedProject {
    pub id: u64,
    pub name: String,
    pub path_with_namespace: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default_branch: String,
    #[serde(default)]
    pub web_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabWikiProjectDocSummary {
    pub id: u64,
    pub name: String,
    pub path_with_namespace: String,
    pub slug: String,
    pub file_rel_path: String,
    pub tech_stack: Vec<String>,
    pub open_mr_count: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitLabWikiDomainState {
    #[serde(default)]
    pub selected_projects: Vec<GitLabWikiSelectedProject>,
    #[serde(default)]
    pub generated_docs: Vec<GitLabWikiProjectDocSummary>,
    #[serde(default)]
    pub last_updated_at: Option<String>,
}

/// 預留未來 Jira 專屬 Wiki-Doc 擴充介面（共用同一套 manifest／進度條／Google Drive 備份／Gemini 注入契約）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct JiraWikiDomainState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub tracked_project_keys: Vec<String>,
    #[serde(default)]
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedWikiManifest {
    pub schema_version: u32,
    pub updated_at: String,
    #[serde(default)]
    pub gitlab: GitLabWikiDomainState,
    #[serde(default)]
    pub jira: JiraWikiDomainState,
}

impl Default for UnifiedWikiManifest {
    fn default() -> Self {
        Self {
            schema_version: 1,
            updated_at: Utc::now().to_rfc3339(),
            gitlab: GitLabWikiDomainState::default(),
            jira: JiraWikiDomainState::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WikiBuildProgress {
    pub domain: String, // "gitlab" | "jira"
    pub running: bool,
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

impl Default for WikiBuildProgress {
    fn default() -> Self {
        Self {
            domain: "gitlab".to_string(),
            running: false,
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGitLabWikiSelectionRequest {
    pub projects: Vec<GitLabWikiSelectedProject>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabWikiStatusResponse {
    pub selected_projects: Vec<GitLabWikiSelectedProject>,
    pub generated_docs: Vec<GitLabWikiProjectDocSummary>,
    pub last_updated_at: Option<String>,
    pub index_markdown: String,
    pub progress: WikiBuildProgress,
}

#[derive(Debug, Default)]
struct WikiProgressRuntime {
    progress: WikiBuildProgress,
    started_epoch: Option<u64>,
}

static GITLAB_WIKI_PROGRESS: OnceLock<Mutex<WikiProgressRuntime>> = OnceLock::new();

fn gitlab_progress_lock() -> &'static Mutex<WikiProgressRuntime> {
    GITLAB_WIKI_PROGRESS.get_or_init(|| Mutex::new(WikiProgressRuntime::default()))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn get_gitlab_wiki_progress() -> WikiBuildProgress {
    let mut guard = gitlab_progress_lock().lock().unwrap();
    if guard.progress.running {
        if let Some(st) = guard.started_epoch {
            guard.progress.elapsed_secs = now_secs().saturating_sub(st);
        }
    }
    guard.progress.clone()
}

fn update_gitlab_wiki_progress(
    running: bool,
    percent: u8,
    stage: impl Into<String>,
    current_item: impl Into<String>,
    completed_count: usize,
    total_count: usize,
    message: Option<String>,
    error: Option<String>,
) {
    let mut guard = gitlab_progress_lock().lock().unwrap();
    if running && guard.started_epoch.is_none() {
        guard.started_epoch = Some(now_secs());
        guard.progress.started_at = Some(Utc::now().to_rfc3339());
        guard.progress.finished_at = None;
    }
    let elapsed = guard
        .started_epoch
        .map(|st| now_secs().saturating_sub(st))
        .unwrap_or(0);
    guard.progress.domain = "gitlab".to_string();
    guard.progress.running = running;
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

pub fn wiki_root_dir(repo_root: &Path) -> PathBuf {
    crate::settings::unified_wiki_dir(repo_root)
}

pub fn wiki_manifest_path(repo_root: &Path) -> PathBuf {
    wiki_root_dir(repo_root).join("manifest.json")
}

pub fn gitlab_wiki_dir(repo_root: &Path) -> PathBuf {
    wiki_root_dir(repo_root).join("gitlab")
}

pub fn slugify_project_path(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let clean = out.trim_matches('-').to_string();
    if clean.is_empty() {
        "project".to_string()
    } else {
        clean.chars().take(64).collect()
    }
}

pub fn load_wiki_manifest(repo_root: &Path) -> UnifiedWikiManifest {
    let path = wiki_manifest_path(repo_root);
    if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<UnifiedWikiManifest>(&raw).ok())
            .unwrap_or_default()
    } else {
        UnifiedWikiManifest::default()
    }
}

pub fn save_wiki_manifest(
    repo_root: &Path,
    manifest: &mut UnifiedWikiManifest,
) -> Result<(), String> {
    manifest.updated_at = Utc::now().to_rfc3339();
    let dir = wiki_root_dir(repo_root);
    fs::create_dir_all(dir.join("gitlab").join("projects"))
        .map_err(|e| format!("建立 .nina-sui/wiki/gitlab 目錄失敗：{e}"))?;
    fs::create_dir_all(dir.join("jira"))
        .map_err(|e| format!("建立 .nina-sui/wiki/jira 目錄失敗：{e}"))?;
    let json = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("序列化 Wiki Manifest 失敗：{e}"))?;
    fs::write(wiki_manifest_path(repo_root), json)
        .map_err(|e| format!("寫入 Wiki Manifest 失敗：{e}"))?;
    write_master_catalog(repo_root, manifest);
    Ok(())
}

fn write_master_catalog(repo_root: &Path, manifest: &UnifiedWikiManifest) {
    let gitlab_cnt = manifest.gitlab.generated_docs.len();
    let gitlab_time = manifest
        .gitlab
        .last_updated_at
        .as_deref()
        .unwrap_or("尚未產生");
    let jira_time = manifest
        .jira
        .last_updated_at
        .as_deref()
        .unwrap_or("預留擴充（待啟用）");

    let mut md = format!(
        "# nina-sui 統一知識庫總目錄（Wiki-Doc Catalog）\n\n\
         - 更新時間：{}\n\
         - GitLab 專屬知識庫：`gitlab/00-GITLAB-INDEX.md`（已收錄 {gitlab_cnt} 個專案 · 上次更新：{gitlab_time}）\n\
         - Jira 專屬知識庫：`jira/`（{jira_time}）\n\n",
        Utc::now().format("%Y-%m-%d %H:%M UTC")
    );
    if !manifest.gitlab.generated_docs.is_empty() {
        md.push_str("## 已建立之 GitLab 專案知識庫\n\n");
        for d in &manifest.gitlab.generated_docs {
            let stack = if d.tech_stack.is_empty() {
                String::new()
            } else {
                format!(" · 技術棧：`{}`", d.tech_stack.join(", "))
            };
            md.push_str(&format!(
                "- **{}**（`{}`）→ `gitlab/{}`{stack} · 開啟中 MR：{}\n",
                d.name, d.path_with_namespace, d.file_rel_path, d.open_mr_count
            ));
        }
    }
    let _ = fs::write(wiki_root_dir(repo_root).join("00-WIKI-CATALOG.md"), md);
}

pub fn update_gitlab_wiki_selection(
    repo_root: &Path,
    projects: Vec<GitLabWikiSelectedProject>,
) -> Result<GitLabWikiStatusResponse, String> {
    let mut manifest = load_wiki_manifest(repo_root);
    let mut seen = HashSet::new();
    let mut deduped = Vec::new();
    for p in projects {
        if seen.insert(p.id) {
            deduped.push(p);
        }
    }
    manifest.gitlab.selected_projects = deduped;
    save_wiki_manifest(repo_root, &mut manifest)?;
    Ok(get_gitlab_wiki_status(repo_root))
}

pub fn get_gitlab_wiki_status(repo_root: &Path) -> GitLabWikiStatusResponse {
    let manifest = load_wiki_manifest(repo_root);
    let index_path = gitlab_wiki_dir(repo_root).join("00-GITLAB-INDEX.md");
    let index_markdown = fs::read_to_string(&index_path).unwrap_or_default();
    GitLabWikiStatusResponse {
        selected_projects: manifest.gitlab.selected_projects,
        generated_docs: manifest.gitlab.generated_docs,
        last_updated_at: manifest.gitlab.last_updated_at,
        index_markdown,
        progress: get_gitlab_wiki_progress(),
    }
}

pub fn read_gitlab_wiki_project_doc(repo_root: &Path, slug: &str) -> Result<String, String> {
    let clean = slug.trim();
    if clean.is_empty()
        || clean.contains("..")
        || clean.contains('/')
        || clean.contains('\\')
    {
        return Err("無效的專案 Wiki 檔名".to_string());
    }
    let path = gitlab_wiki_dir(repo_root)
        .join("projects")
        .join(format!("{clean}.md"));
    fs::read_to_string(&path).map_err(|_| "尚未建立此專案的 Wiki-Doc，請點擊「立即更新Wiki」".to_string())
}

fn detect_tech_stack(entries: &[crate::gitlab::GitLabTreeEntry]) -> Vec<String> {
    let names: HashSet<String> = entries
        .iter()
        .map(|e| e.name.to_lowercase())
        .collect();
    let mut stack = Vec::new();
    if names.contains("cargo.toml") {
        stack.push("Rust".to_string());
    }
    if names.contains("package.json") || names.contains("tsconfig.json") {
        stack.push("Node/TypeScript".to_string());
    }
    if names.contains("go.mod") {
        stack.push("Go".to_string());
    }
    if names.contains("pyproject.toml") || names.contains("requirements.txt") {
        stack.push("Python".to_string());
    }
    if names.contains("cmakelists.txt") || names.contains("makefile") {
        stack.push("C/C++/Make".to_string());
    }
    if names.contains("dockerfile") || names.contains("docker-compose.yml") {
        stack.push("Docker".to_string());
    }
    if names.contains(".gitlab-ci.yml") {
        stack.push("GitLab CI".to_string());
    }
    if names.contains("pom.xml") || names.contains("build.gradle") {
        stack.push("Java".to_string());
    }
    stack
}

/// 手動觸發更新 GitLab 專屬 Wiki-Doc（僅掃描使用者搜尋勾選的專案，附真實進度條回報）
pub async fn build_gitlab_wiki_docs(
    repo_root: &Path,
) -> Result<GitLabWikiStatusResponse, String> {
    {
        let cur = get_gitlab_wiki_progress();
        if cur.running {
            return Err("GitLab Wiki 正在更新中，請稍候完成".to_string());
        }
    }

    let mut manifest = load_wiki_manifest(repo_root);
    let selected = manifest.gitlab.selected_projects.clone();
    if selected.is_empty() {
        return Err("請先透過搜尋框勾選至少 1 個「納入 Wiki」的 GitLab 專案，再點擊「立即更新Wiki」。".to_string());
    }

    let total = selected.len();
    update_gitlab_wiki_progress(
        true,
        5,
        "準備掃描已選取的 GitLab 專案…",
        "",
        0,
        total,
        None,
        None,
    );

    let gl_dir = gitlab_wiki_dir(repo_root);
    let proj_dir = gl_dir.join("projects");
    if let Err(e) = fs::create_dir_all(&proj_dir) {
        let msg = format!("建立 GitLab Wiki 目錄失敗：{e}");
        update_gitlab_wiki_progress(false, 0, "更新失敗", "", 0, total, None, Some(msg.clone()));
        return Err(msg);
    }

    // Fetch open MRs once to match per project
    let all_open_mrs = crate::gitlab::list_gitlab_merge_requests(
        repo_root,
        Some("all"),
        Some("opened"),
        None,
    )
    .await
    .unwrap_or_default();

    let now_str = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let now_iso = Utc::now().to_rfc3339();
    let mut generated_docs: Vec<GitLabWikiProjectDocSummary> = Vec::new();
    let mut index_lines: Vec<String> = Vec::new();

    for (idx, proj) in selected.iter().enumerate() {
        let pct = (10 + (idx * 82) / total.max(1)) as u8;
        update_gitlab_wiki_progress(
            true,
            pct,
            format!("正在掃描專案 {}/{}…", idx + 1, total),
            &proj.path_with_namespace,
            idx,
            total,
            None,
            None,
        );

        let branch = if proj.default_branch.trim().is_empty() {
            None
        } else {
            Some(proj.default_branch.as_str())
        };

        let tree = crate::gitlab::list_gitlab_tree(repo_root, proj.id, None, branch)
            .await
            .unwrap_or_default();
        let tech_stack = detect_tech_stack(&tree);

        // Try README.md / readme.md
        let readme_path = tree
            .iter()
            .find(|e| e.entry_type == "blob" && e.name.to_lowercase().starts_with("readme"))
            .map(|e| e.path.clone());
        let readme_snippet = if let Some(rp) = readme_path {
            crate::gitlab::get_gitlab_blob_raw(repo_root, proj.id, &rp, branch)
                .await
                .ok()
                .map(|b| b.content.chars().take(1800).collect::<String>())
                .unwrap_or_default()
        } else {
            String::new()
        };

        let commits = crate::gitlab::list_gitlab_commits(repo_root, proj.id, branch, 5)
            .await
            .unwrap_or_default();

        let proj_mrs: Vec<&crate::gitlab::GitLabMergeRequestSummary> = all_open_mrs
            .iter()
            .filter(|m| m.project_id == proj.id)
            .collect();

        let slug = slugify_project_path(&proj.path_with_namespace);
        let rel_file = format!("projects/{slug}.md");

        let mut doc = format!(
            "# {} (`{}`)\n\n\
             - 專案 ID：`{}`\n\
             - 預設分支：`{}`\n\
             - GitLab 網址：{}\n\
             - 技術棧：{}\n\
             - 最後更新：{now_str}\n\n",
            proj.name,
            proj.path_with_namespace,
            proj.id,
            if proj.default_branch.is_empty() {
                "main"
            } else {
                &proj.default_branch
            },
            proj.web_url,
            if tech_stack.is_empty() {
                "一般專案".to_string()
            } else {
                tech_stack.join(", ")
            }
        );

        if !proj.description.trim().is_empty() {
            doc.push_str(&format!("## 專案說明\n\n{}\n\n", proj.description.trim()));
        }

        if !tree.is_empty() {
            doc.push_str("## 頂層目錄與關鍵檔案\n\n");
            for entry in tree.iter().take(35) {
                let icon = if entry.entry_type == "tree" { "📁" } else { "📄" };
                doc.push_str(&format!("- {icon} `{}`\n", entry.path));
            }
            doc.push('\n');
        }

        if !readme_snippet.trim().is_empty() {
            doc.push_str("## README 核心摘要\n\n");
            doc.push_str(readme_snippet.trim());
            doc.push_str("\n\n");
        }

        if !proj_mrs.is_empty() {
            doc.push_str("## 目前開啟中的 Merge Requests\n\n");
            for mr in &proj_mrs {
                doc.push_str(&format!(
                    "- !{} **{}** (`{}` → `{}` · 作者：{})\n",
                    mr.iid, mr.title, mr.source_branch, mr.target_branch, mr.author_name
                ));
            }
            doc.push('\n');
        }

        if !commits.is_empty() {
            doc.push_str("## 近期 Commits\n\n");
            for c in &commits {
                doc.push_str(&format!(
                    "- `{}` {}（{} · {}）\n",
                    c.short_id,
                    c.title,
                    c.author_name,
                    c.authored_date.chars().take(10).collect::<String>()
                ));
            }
            doc.push('\n');
        }

        fs::write(proj_dir.join(format!("{slug}.md")), &doc)
            .map_err(|e| format!("寫入 {rel_file} 失敗：{e}"))?;

        let stack_tag = if tech_stack.is_empty() {
            "一般".to_string()
        } else {
            tech_stack.join(" / ")
        };
        index_lines.push(format!(
            "- **{}**（`{}`）｜技術棧：{}｜開啟中 MR：{}｜檔案：`{}`",
            proj.name,
            proj.path_with_namespace,
            stack_tag,
            proj_mrs.len(),
            rel_file
        ));

        generated_docs.push(GitLabWikiProjectDocSummary {
            id: proj.id,
            name: proj.name.clone(),
            path_with_namespace: proj.path_with_namespace.clone(),
            slug,
            file_rel_path: rel_file,
            tech_stack,
            open_mr_count: proj_mrs.len(),
            updated_at: now_iso.clone(),
        });
    }

    // Remove stale markdown files for unselected projects
    let active_slugs: HashSet<String> = generated_docs.iter().map(|d| format!("{}.md", d.slug)).collect();
    if let Ok(entries) = fs::read_dir(&proj_dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.ends_with(".md") && !active_slugs.contains(&fname) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    let index_md = format!(
        "# GitLab 專案知識庫總覽（GitLab Wiki-Doc）\n\n\
         - 更新時間：{now_str}\n\
         - 收錄專案數：{}\n\n\
         > 本知識庫由使用者於 nina-sui GitLab 畫面搜尋勾選產生，專供 Jira「詢問 Gemini」拆解開發步驟，並可經由右上角 `Drive` 按鈕同步至 Google Drive `nina-sui/wiki-doc/gitlab/`。\n\n\
         ## 已收錄專案列表\n\n{}\n",
        generated_docs.len(),
        index_lines.join("\n")
    );
    fs::write(gl_dir.join("00-GITLAB-INDEX.md"), &index_md)
        .map_err(|e| format!("寫入 00-GITLAB-INDEX.md 失敗：{e}"))?;

    manifest.gitlab.generated_docs = generated_docs;
    manifest.gitlab.last_updated_at = Some(now_iso);
    save_wiki_manifest(repo_root, &mut manifest)?;

    let msg = format!(
        "已完成更新 {} 個 GitLab 專案 Wiki-Doc（如需備份至雲端，請點右上角「Drive」按鈕）。",
        total
    );
    update_gitlab_wiki_progress(false, 100, "更新完成", "", total, total, Some(msg), None);
    Ok(get_gitlab_wiki_status(repo_root))
}

/// 產生給 Jira「詢問 Gemini」使用的 GitLab 專案 Wiki-Doc 脈絡（優先注入使用者指定的專案細節）
pub fn build_gemini_gitlab_context(
    repo_root: &Path,
    selected_project_ids: Option<&[u64]>,
) -> String {
    let manifest = load_wiki_manifest(repo_root);
    if manifest.gitlab.selected_projects.is_empty() && manifest.gitlab.generated_docs.is_empty() {
        return "（使用者尚未於 GitLab 畫面勾選專案建立 GitLab Wiki-Doc）".to_string();
    }

    let mut out = String::new();
    out.push_str("可用的 GitLab 專案清單（每張 Jira 卡片必對應至少一個 GitLab Project）：\n");
    for p in &manifest.gitlab.selected_projects {
        out.push_str(&format!(
            "- [id:{}] {}（`{}` · {}）\n",
            p.id, p.name, p.path_with_namespace, p.web_url
        ));
    }

    let target_set: HashSet<u64> = selected_project_ids
        .unwrap_or(&[])
        .iter()
        .copied()
        .collect();

    let docs_to_embed: Vec<&GitLabWikiProjectDocSummary> = if !target_set.is_empty() {
        manifest
            .gitlab
            .generated_docs
            .iter()
            .filter(|d| target_set.contains(&d.id))
            .collect()
    } else {
        manifest.gitlab.generated_docs.iter().take(4).collect()
    };

    if !docs_to_embed.is_empty() {
        out.push_str("\n=== 對應 GitLab 專案 Wiki-Doc 詳細架構 ===\n");
        for d in docs_to_embed {
            let p = gitlab_wiki_dir(repo_root).join(&d.file_rel_path);
            if let Ok(raw) = fs::read_to_string(&p) {
                let snippet: String = raw.chars().take(2400).collect();
                out.push_str(&format!("\n---\n{}\n", snippet));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn wiki_hub_selection_persists_and_generates_gemini_context() {
        let dir = tempdir().unwrap();
        let proj = GitLabWikiSelectedProject {
            id: 42,
            name: "nina-firmware".to_string(),
            path_with_namespace: "ieisw/nina-firmware".to_string(),
            description: "Embedded firmware service".to_string(),
            default_branch: "main".to_string(),
            web_url: "https://gitlab.ieisw3.com:8000/ieisw/nina-firmware".to_string(),
        };
        let status = update_gitlab_wiki_selection(dir.path(), vec![proj.clone(), proj]).unwrap();
        assert_eq!(status.selected_projects.len(), 1);
        assert!(wiki_root_dir(dir.path()).join("jira").is_dir());
        assert!(wiki_root_dir(dir.path()).join("00-WIKI-CATALOG.md").is_file());

        let ctx = build_gemini_gitlab_context(dir.path(), Some(&[42]));
        assert!(ctx.contains("ieisw/nina-firmware"));
    }
}
