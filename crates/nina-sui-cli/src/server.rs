use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path as AxumPath, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json, Response,
    },
    routing::{delete, get, patch, post, put},
    Router,
};
use futures_core::Stream;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::fs;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::sync::broadcast;

use crate::antigravity::{discover_antigravity_home, GoogleAccountStatus, LiveCaptureManager};
use crate::calendar::{
    delete_day_record, get_gemini_config_public, get_month_records, run_gemini_grill,
    sync_jira_issues_to_day, update_gemini_config, update_routine_templates, upsert_day_record,
    GrillWorkTaskRequest, UpdateGeminiConfigRequest, UpdateRoutinesRequest, UpsertDayRecordRequest,
};
use crate::fs_browser::{browse_directory_with_options, create_directory_at};
use crate::gcal::{
    apply_remote_calendar_sync, build_pending_calendar_sync, create_gcal_event,
    delete_gcal_category, delete_gcal_event, get_gcal_month, upsert_gcal_category,
    ApplyRemoteGCalSyncRequest, CreateGCalEventRequest, UpsertGCalCategoryRequest,
};
use crate::gdrive_sync::{build_sync_plan, mark_synced, update_sync_config};
use crate::hooks_installer::{
    antigravity_hooks_status, install_antigravity_hooks, uninstall_antigravity_hooks,
};
use crate::jira::{
    add_jira_comment, create_jira_issue, create_jira_issues_batch, delete_jira_comment,
    execute_jira_plan, get_jira_config_public, get_jira_issue, load_jira_drafts,
    run_jira_gemini_discuss, save_jira_draft, sync_jira_to_calendar_day,
    test_jira_connection, update_jira_comment, update_jira_config, update_jira_description,
    update_jira_issue_subtasks, BatchCreateJiraIssuesRequest, CreateJiraIssueRequest,
    ExecuteJiraPlanRequest, JiraAddCommentRequest, JiraGeminiDiscussRequest, JiraIssueSummary,
    JiraUpdateCommentRequest, JiraUpdateDescriptionRequest, JiraUpdateSubtasksRequest,
    SaveJiraDraftRequest, UpdateJiraConfigRequest,
};
use crate::mcp::{
    ask_antigravity_gemini, fetch_agy_live_status, install_mcp_config, mcp_install_status,
};
use crate::pikmin::{load_pikmin_data, reset_pikmin_data, save_pikmin_data, PikminHubData};
use crate::remote_sources::{RemoteSourceInput, RemoteSourceManager};
use crate::settings::WorkspaceSettings;
use crate::static_store::{StaticStore, StaticStoreError};
use crate::token_quota::{
    apply_live_agy_quota, compute_gemini_token_quota, save_quota_config, TokenQuotaConfig,
};

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
pub struct WebAssets;

#[derive(Clone)]
pub struct AppState {
    pub repo_root: PathBuf,
    pub static_store: Arc<StaticStore>,
    pub live: Arc<LiveCaptureManager>,
    pub remote_sources: Arc<RemoteSourceManager>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct TreeQuery {
    #[serde(default)]
    refresh: bool,
}

#[derive(Debug, Deserialize)]
struct PathQuery {
    path: String,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default = "default_search_limit")]
    limit: usize,
}

fn default_search_limit() -> usize {
    25
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiveStateQuery {
    conversation_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FileWriteRequest {
    path: String,
    content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CopyToZdocRequest {
    source_path: String,
    target_group: String,
    file_name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GDrivePlanQuery {
    groups: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GDriveConfigRequest {
    remote_folder_name: String,
    remote_folder_id: Option<String>,
    #[serde(default)]
    local_sync_dir: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GDriveMarkSyncedRequest {
    groups: Option<Vec<String>>,
    paths: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateFolderRequest {
    name: String,
    parent_path: Option<String>,
    group_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FolderGroupAssignRequest {
    folder_id: String,
    group_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenameEntryRequest {
    path: String,
    new_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowseFsQuery {
    path: Option<String>,
    #[serde(default)]
    show_hidden: bool,
    #[serde(default)]
    include_files: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MkdirRequest {
    parent_path: String,
    name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct HooksActionRequest {
    #[serde(default)]
    project: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadFileQuery {
    dir: String,
    name: String,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CalendarMonthQuery {
    month: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct JiraSearchQuery {
    jql: Option<String>,
    #[serde(default = "default_jira_limit")]
    max_results: usize,
    #[serde(default)]
    force: Option<String>,
}

fn default_jira_limit() -> usize {
    50
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CalendarSyncJiraRequest {
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    issues: Option<Vec<JiraIssueSummary>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JiraExportZdocRequest {
    content: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    filename: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct McpSyncCalendarRequest {
    #[serde(default)]
    month: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct McpSyncGDriveRequest {
    #[serde(default)]
    groups: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchDeleteRequest {
    paths: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ForceRefreshQuery {
    #[serde(default)]
    force: Option<String>,
}

impl ForceRefreshQuery {
    fn is_force(&self) -> bool {
        matches!(
            self.force.as_deref().map(str::trim),
            Some("1" | "true" | "TRUE" | "yes")
        )
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AntigravityChatRequest {
    prompt: String,
    #[serde(default)]
    conversation_id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    enable_mcp: bool,
}

/// 建立 Axum Router（供伺服器與整合測試共用）
pub fn build_router(
    repo_root: &Path,
    antigravity_home: Option<PathBuf>,
    static_dir: Option<PathBuf>,
    spawn_watcher: bool,
) -> (Router, Arc<AppState>) {
    let resolved_agy = discover_antigravity_home(antigravity_home.as_deref());
    let static_store = Arc::new(StaticStore::new(
        repo_root.to_path_buf(),
        resolved_agy.clone(),
        static_dir,
    ));
    let effective_agy = static_store.antigravity_home().or(resolved_agy);
    let live = LiveCaptureManager::new(repo_root.to_path_buf(), effective_agy);
    if spawn_watcher {
        live.spawn_watcher();
    }
    let remote_sources = RemoteSourceManager::new(repo_root.to_path_buf());

    let state = Arc::new(AppState {
        repo_root: repo_root.to_path_buf(),
        static_store,
        live,
        remote_sources,
    });

    let app = Router::new()
        // 靜態檔案、資料夾管理、分群、搜尋與書本目錄 API
        .route("/api/static/tree", get(handle_static_tree))
        .route("/api/static/outline", get(handle_static_outline))
        .route("/api/static/search", get(handle_static_search))
        .route(
            "/api/static/file",
            get(handle_static_file_get)
                .put(handle_static_file_put)
                .post(handle_static_file_post)
                .delete(handle_static_delete),
        )
        .route("/api/static/entry", delete(handle_static_delete))
        .route("/api/static/batch-delete", post(handle_static_batch_delete))
        .route("/api/static/rename", patch(handle_static_rename))
        .route("/api/static/folder", post(handle_static_create_folder))
        .route("/api/static/folder-group", patch(handle_static_folder_group))
        .route("/api/static/raw", get(handle_static_raw))
        .route("/api/static/copy-to-zdoc", post(handle_static_copy_to_zdoc))
        .route(
            "/api/static/upload",
            post(handle_static_upload).layer(DefaultBodyLimit::max(50 * 1024 * 1024)),
        )
        // 遠端多來源知識目錄連線 API（nina-sui / GitHub / GitLab / WebDAV）
        .route(
            "/api/remote-sources",
            get(handle_remote_sources_list).post(handle_remote_sources_add),
        )
        .route(
            "/api/remote-sources/test",
            post(handle_remote_sources_test),
        )
        .route(
            "/api/remote-sources/browse",
            post(handle_remote_sources_browse),
        )
        .route(
            "/api/remote-sources/:id",
            put(handle_remote_sources_update).delete(handle_remote_sources_delete),
        )
        .route(
            "/api/remote-sources/:id/refresh",
            post(handle_remote_sources_refresh),
        )
        // 月曆紀錄 API（個人基本資訊、三餐物件、固定任務、每日工作 + Gemini Grill Me）
        .route("/api/calendar", get(handle_calendar_month))
        .route("/api/calendar/routines", put(handle_calendar_routines_put))
        .route("/api/calendar/grill", post(handle_calendar_grill))
        .route("/api/calendar/sync-jira", post(handle_calendar_sync_jira))
        .route("/api/calendar/report", get(handle_calendar_report))
        .route(
            "/api/calendar/slides-config",
            get(handle_calendar_slides_config_get).put(handle_calendar_slides_config_put),
        )
        .route(
            "/api/calendar/report/slides",
            post(handle_calendar_report_slides),
        )
        .route(
            "/api/calendar/gemini-config",
            get(handle_calendar_gemini_config_get).put(handle_calendar_gemini_config_put),
        )
        .route(
            "/api/calendar/:date",
            put(handle_calendar_upsert).delete(handle_calendar_delete),
        )
        // 公司自架 GitLab Dashboard 全功能 API
        .route(
            "/api/gitlab/config",
            get(handle_gitlab_config_get).put(handle_gitlab_config_put),
        )
        .route("/api/gitlab/test", post(handle_gitlab_test))
        .route("/api/gitlab/dashboard", get(handle_gitlab_dashboard))
        .route("/api/gitlab/todos", get(handle_gitlab_todos))
        .route("/api/gitlab/todos/:id/done", post(handle_gitlab_todo_done))
        .route("/api/gitlab/events", get(handle_gitlab_events))
        .route("/api/gitlab/groups", get(handle_gitlab_groups))
        .route("/api/gitlab/snippets", get(handle_gitlab_snippets))
        .route("/api/gitlab/projects", get(handle_gitlab_projects))
        .route("/api/gitlab/projects/:id/tree", get(handle_gitlab_tree))
        .route("/api/gitlab/projects/:id/blob", get(handle_gitlab_blob))
        .route(
            "/api/gitlab/projects/:id/branches",
            get(handle_gitlab_branches),
        )
        .route(
            "/api/gitlab/projects/:id/commits",
            get(handle_gitlab_commits),
        )
        .route(
            "/api/gitlab/projects/:id/pipelines",
            get(handle_gitlab_pipelines),
        )
        .route(
            "/api/gitlab/projects/:id/pipelines/:pid/jobs",
            get(handle_gitlab_pipeline_jobs),
        )
        .route(
            "/api/gitlab/merge-requests",
            get(handle_gitlab_merge_requests),
        )
        .route(
            "/api/gitlab/projects/:id/merge-requests/:iid",
            get(handle_gitlab_mr_detail),
        )
        .route(
            "/api/gitlab/projects/:id/merge-requests/:iid/notes",
            post(handle_gitlab_mr_note_add),
        )
        .route("/api/gitlab/issues", get(handle_gitlab_issues))
        // 動態沙盒自訂分頁（「＋」按鈕 Gemini 4 階段建立與 0 秒即時渲染）
        .route("/api/custom-tabs", get(handle_custom_tabs_list))
        .route(
            "/api/custom-tabs/gemini-discuss",
            post(handle_custom_tabs_gemini_discuss),
        )
        .route(
            "/api/custom-tabs/plan/execute",
            post(handle_custom_tabs_plan_execute),
        )
        .route(
            "/api/custom-tabs/:id",
            get(handle_custom_tabs_get).delete(handle_custom_tabs_delete),
        )
        .route(
            "/api/custom-tabs/:id/data",
            get(handle_custom_tabs_data_get).put(handle_custom_tabs_data_put),
        )
        // 皮克敏最新資訊 API（當月活動、活動香菇、飾品排行、詢問 Gemini 4 階段改版）
        .route(
            "/api/pikmin",
            get(handle_pikmin_get).put(handle_pikmin_put),
        )
        .route("/api/pikmin/reset", post(handle_pikmin_reset))
        .route(
            "/api/pikmin/gemini-refresh",
            post(handle_pikmin_gemini_refresh),
        )
        .route(
            "/api/pikmin/gemini-discuss",
            post(handle_pikmin_gemini_discuss),
        )
        .route(
            "/api/pikmin/plan/execute",
            post(handle_pikmin_plan_execute),
        )
        // 公司自架 Jira 連線與卡片整理／回寫 API
        .route(
            "/api/jira/config",
            get(handle_jira_config_get).put(handle_jira_config_put),
        )
        .route("/api/jira/test", post(handle_jira_test))
        .route("/api/jira/meta", get(handle_jira_meta))
        .route("/api/jira/gemini-discuss", post(handle_jira_gemini_discuss))
        .route("/api/jira/plan/execute", post(handle_jira_plan_execute))
        .route(
            "/api/jira/issues",
            get(handle_jira_issues).post(handle_jira_issue_create),
        )
        .route("/api/jira/issues/batch", post(handle_jira_issues_batch_create))
        .route("/api/jira/issues/:key", get(handle_jira_issue_get))
        .route(
            "/api/jira/issues/:key/subtasks",
            put(handle_jira_issue_subtasks),
        )
        .route(
            "/api/jira/issues/:key/comment",
            post(handle_jira_issue_comment),
        )
        .route(
            "/api/jira/issues/:key/comment/:comment_id",
            put(handle_jira_issue_comment_update).delete(handle_jira_issue_comment_delete),
        )
        .route(
            "/api/jira/issues/:key/description",
            put(handle_jira_issue_description),
        )
        .route(
            "/api/jira/issues/:key/export-zdoc",
            post(handle_jira_issue_export_zdoc),
        )
        .route("/api/jira/drafts", get(handle_jira_drafts_list))
        .route("/api/jira/drafts/:key", put(handle_jira_draft_save))
        // Google Calendar 統一連動 API（以 Antigravity Gemini + MCP + 官方外掛為中心）
        .route("/api/gcal", get(handle_gcal_month))
        .route("/api/gcal/pending", get(handle_gcal_pending))
        .route("/api/gcal/apply-sync", post(handle_gcal_apply_sync))
        .route("/api/gcal/categories", post(handle_gcal_category_upsert))
        .route("/api/gcal/categories/:id", delete(handle_gcal_category_delete))
        .route("/api/gcal/events", post(handle_gcal_event_create))
        .route("/api/gcal/events/:id", delete(handle_gcal_event_delete))
        // 獨立原生 Google OAuth 2.0 登入、官方權限表、API 啟用探測、Gemini Key 與動態模型 API
        .route("/api/google/auth/status", get(handle_google_auth_status_get))
        .route("/api/google/auth/check-apis", post(handle_google_auth_check_apis))
        .route("/api/google/auth/config", put(handle_google_auth_config_put))
        .route("/api/google/gemini-key", put(handle_google_gemini_key_put))
        .route("/api/google/gemini-models", get(handle_google_gemini_models_get))
        .route("/api/google/slides/list", get(handle_google_slides_list))
        .route("/api/google/oauth/start", post(handle_google_oauth_start))
        .route("/api/google/oauth/callback", get(handle_google_oauth_callback))
        .route("/api/google/auth/logout", post(handle_google_auth_logout))
        .route("/api/gdrive/sync/progress", get(handle_gdrive_sync_progress))
        // 領域隔離 AI 對話 History API（jira / pikmin / code_antigravity / calendar_slides）
        .route("/api/ai-history/:scope", get(handle_ai_history_list).post(handle_ai_history_upsert))
        .route("/api/ai-history/:scope/:id", delete(handle_ai_history_delete))
        // 月曆「更新既有簡報」Gemini Plan 與 Docker 本機簡報上傳 API
        .route("/api/calendar/report/slides/gemini-discuss", post(handle_calendar_slides_gemini_discuss))
        .route("/api/calendar/slides/local-templates", get(handle_calendar_slides_local_templates_list))
        .route("/api/calendar/slides/upload-local", post(handle_calendar_slides_upload_local))
        // 程式碼閱讀分析（動畫流程圖）與 Antigravity 模型／專案交辦（限定於「程式碼」分頁，用完即鎖）
        .route("/api/code/analyze", post(handle_code_analyze))
        .route("/api/antigravity/models", get(handle_antigravity_models_get))
        .route("/api/antigravity/dispatch", post(handle_antigravity_dispatch))
        // 工作區擴充分頁模組清單（全新 git clone 為空，由 Google Drive 下載還原）
        .route("/api/workspace/modules", get(handle_workspace_modules_get).put(handle_workspace_modules_put))
        // 統一加密隱私金鑰保險箱 API（AES-256-GCM + PBKDF2，隨 Google Drive 1:1 加密同步）
        .route("/api/vault/status", get(handle_vault_status))
        .route("/api/vault/init", post(handle_vault_init))
        .route("/api/vault/unlock", post(handle_vault_unlock))
        .route("/api/vault/lock", post(handle_vault_lock))
        .route("/api/vault/change-passphrase", post(handle_vault_change_passphrase))
        .route("/api/vault/import-local", post(handle_vault_import_local))
        .route("/api/vault/secrets", post(handle_vault_upsert_secret))
        .route("/api/vault/secrets/:id", delete(handle_vault_delete_secret))
        // Google Drive 統一同步 API（nina-sui/{zdoc, wiki-doc, schema}，純手動＋嚴格 Google 登入守門）
        .route("/api/gdrive/plan", get(handle_gdrive_plan))
        .route("/api/gdrive/config", put(handle_gdrive_config))
        .route("/api/gdrive/mark-synced", post(handle_gdrive_mark_synced))
        // nina-sui 本機 MCP Server 狀態與 Google 同步 API（改由原生 Google OAuth 守門執行）
        .route("/api/mcp/status", get(handle_mcp_status))
        .route("/api/mcp/install", post(handle_mcp_install))
        .route("/api/mcp/sync/calendar", post(handle_mcp_sync_calendar))
        .route("/api/mcp/sync/gdrive", post(handle_mcp_sync_gdrive))
        .route(
            "/api/mcp/sync/gdrive-bidirectional",
            post(handle_mcp_sync_gdrive_bidirectional),
        )
        .route(
            "/api/mcp/sync/gdrive-restore",
            post(handle_mcp_sync_gdrive_restore),
        )
        .route("/api/mcp/sync/all", post(handle_mcp_sync_all))
        // 跨端統一 Wiki-Doc API（可擴充架構：本次實作 GitLab Provider，預留 Jira Provider）
        .route("/api/wiki/templates", get(handle_wiki_templates))
        .route("/api/wiki/sync", post(handle_wiki_sync))
        .route("/api/wiki/pull-inbox", post(handle_wiki_pull_inbox))
        .route("/api/wiki/gitlab/status", get(handle_wiki_gitlab_status))
        .route("/api/wiki/gitlab/selection", put(handle_wiki_gitlab_selection))
        .route("/api/wiki/gitlab/build", post(handle_wiki_gitlab_build))
        .route("/api/wiki/gitlab/progress", get(handle_wiki_gitlab_progress))
        .route("/api/wiki/gitlab/doc/:slug", get(handle_wiki_gitlab_doc))
        // Gemini Token 盈餘與倒數統計 API
        .route("/api/gemini/token-quota", get(handle_gemini_token_quota_get))
        .route(
            "/api/gemini/token-quota/config",
            put(handle_gemini_token_quota_config_put),
        )
        // 設定與檔案系統視窗瀏覽 API
        .route(
            "/api/settings",
            get(handle_settings_get).put(handle_settings_put),
        )
        .route("/api/fs/browse", get(handle_fs_browse))
        .route("/api/fs/mkdir", post(handle_fs_mkdir))
        .route("/api/hooks/status", get(handle_hooks_status))
        .route("/api/hooks/install", post(handle_hooks_install))
        .route("/api/hooks/uninstall", post(handle_hooks_uninstall))
        // Antigravity Google 帳號、即時配額狀態、直接對話與即時動態捕捉 API
        .route(
            "/api/antigravity/account-status",
            get(handle_google_account_status),
        )
        .route(
            "/api/antigravity/live-status",
            get(handle_antigravity_live_status),
        )
        .route("/api/antigravity/chat", post(handle_antigravity_chat))
        .route("/api/live/state", get(handle_live_state))
        .route("/api/live/stream", get(handle_live_stream))
        .route("/api/live/hook", post(handle_live_hook))
        .route("/api/live/demo", post(handle_live_demo))
        .route("/api/live/heartbeat", post(handle_live_heartbeat))
        .route("/api/live/nodes", get(handle_live_nodes))
        .route("/api/live/remote-script", get(handle_live_remote_script))
        .fallback(static_handler)
        .with_state(Arc::clone(&state));

    (app, state)
}

/// 啟動嵌入式 Axum Web Server（向後相容預設介面）
pub async fn start_web_server(repo_root: &Path, port: u16) -> Result<(), Box<dyn std::error::Error>> {
    start_web_server_with_options(repo_root, port, None, None).await
}

/// 啟動嵌入式 Axum Web Server（支援自訂 Antigravity 目錄與靜態輸出主資料夾）
pub async fn start_web_server_with_options(
    repo_root: &Path,
    port: u16,
    antigravity_home: Option<PathBuf>,
    static_dir: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    // 確保 `<repo_root>/nina-sui-data/{zdoc,wiki-doc,schema,vault}` 存在並無痛遷移舊資料
    crate::settings::ensure_unified_data_layout(repo_root);
    let (app, state) = build_router(repo_root, antigravity_home, static_dir, true);

    // 當 nina-sui 與 Antigravity 皆已啟動／就緒時自動掛載 Hooks，後續背景監控也會持續自動偵測
    let server_url = format!("http://127.0.0.1:{port}");
    state.live.enable_auto_hook(server_url);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("🌐 nina-sui 已啟動：http://127.0.0.1:{port}");
    println!("   工作目錄：{}", repo_root.display());
    println!(
        "   統一同步目錄：{}",
        crate::settings::unified_data_root(repo_root).display()
    );
    if let Some(agy) = state.static_store.antigravity_home() {
        println!("   Antigravity 目錄：{}", agy.display());
    }
    println!("   zdoc 文件庫：{}", state.static_store.zdoc_root().display());
    let hook_status = antigravity_hooks_status(Some(repo_root));
    if hook_status.installed {
        println!("   Antigravity Hooks：已自動掛鉤 ({})", hook_status.config_path);
    }
    let acct = state.live.google_account_status();
    if !acct.connected {
        println!("   ⚠️ Google 帳號提示：{}", acct.message);
    }

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

/// GET /api/static/tree?refresh=false
async fn handle_static_tree(
    Query(query): Query<TreeQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    if query.refresh {
        state.static_store.invalidate_cache();
    }
    let mut tree = state.static_store.build_tree();
    let remote = state.remote_sources.fetch_tree_bundle(query.refresh).await;
    tree.groups.extend(remote.groups);
    tree.roots.extend(remote.roots);
    tree.total_files += remote.total_files;
    tree.remote_sources = remote.sources;
    Json(tree)
}

/// GET /api/static/outline
async fn handle_static_outline(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut outline = state.static_store.build_outline();
    let start_num = outline.chapters.len() + 1;
    let (remote_groups, remote_chapters) = state
        .remote_sources
        .build_outline_chapters(start_num)
        .await;
    outline.groups.extend(remote_groups);
    outline.chapters.extend(remote_chapters);
    Json(outline)
}

/// GET /api/static/search?q=...&limit=25
async fn handle_static_search(
    Query(query): Query<SearchQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let mut resp = state.static_store.search_entries(&query.q, query.limit);
    if resp.hits.len() < query.limit {
        let remain = query.limit - resp.hits.len();
        let remote_hits = state.remote_sources.search_cached(&query.q, remain);
        resp.hits.extend(remote_hits);
    }
    Json(resp)
}

/// GET /api/static/file?path=<encoded_path>
async fn handle_static_file_get(
    Query(query): Query<PathQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    if query.path.trim_start_matches('/').starts_with("remote/") {
        return match state.remote_sources.read_file(&query.path).await {
            Ok(file) => Json(file).into_response(),
            Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
        };
    }
    match state.static_store.read_file(&query.path) {
        Ok(file) => Json(file).into_response(),
        Err(err) => static_error_response(err),
    }
}

fn remote_op_error_response((code, msg): (u16, String)) -> Response {
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY);
    (status, Json(json!({ "error": msg }))).into_response()
}

/// PUT /api/static/file
async fn handle_static_file_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FileWriteRequest>,
) -> Response {
    if req.path.trim_start_matches('/').starts_with("remote/") {
        return match state.remote_sources.write_file(&req.path, &req.content).await {
            Ok(resp) => Json(resp).into_response(),
            Err(err) => remote_op_error_response(err),
        };
    }
    match state.static_store.write_file(&req.path, &req.content) {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => static_error_response(err),
    }
}

/// POST /api/static/file
async fn handle_static_file_post(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FileWriteRequest>,
) -> Response {
    if req.path.trim_start_matches('/').starts_with("remote/") {
        return match state.remote_sources.create_file(&req.path, &req.content).await {
            Ok(resp) => (StatusCode::CREATED, Json(resp)).into_response(),
            Err(err) => remote_op_error_response(err),
        };
    }
    match state.static_store.create_file(&req.path, &req.content) {
        Ok(resp) => {
            state.static_store.invalidate_cache();
            (StatusCode::CREATED, Json(resp)).into_response()
        }
        Err(err) => static_error_response(err),
    }
}

/// DELETE /api/static/entry?path=... (以及 DELETE /api/static/file?path=...)
async fn handle_static_delete(
    Query(query): Query<PathQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    if query.path.trim_start_matches('/').starts_with("remote/") {
        return match state.remote_sources.delete_entry(&query.path).await {
            Ok(resp) => Json(resp).into_response(),
            Err(err) => remote_op_error_response(err),
        };
    }
    match state.static_store.delete_entry(&query.path) {
        Ok(resp) => {
            state.static_store.invalidate_cache();
            Json(resp).into_response()
        }
        Err(err) => static_error_response(err),
    }
}

/// POST /api/static/batch-delete（支援本地與 SSH 遠端 brain / conversations 子項目批量刪除）
async fn handle_static_batch_delete(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BatchDeleteRequest>,
) -> impl IntoResponse {
    let mut local_paths = Vec::new();
    let mut remote_paths = Vec::new();
    for p in req.paths {
        if p.trim_start_matches('/').starts_with("remote/") {
            remote_paths.push(p);
        } else {
            local_paths.push(p);
        }
    }

    let mut combined = if local_paths.is_empty() {
        crate::static_store::StaticBatchDeleteResponse {
            ok: true,
            deleted: Vec::new(),
            failed: Vec::new(),
            deleted_count: 0,
            failed_count: 0,
        }
    } else {
        state.static_store.batch_delete_entries(&local_paths)
    };

    if !remote_paths.is_empty() {
        let remote_res = state.remote_sources.batch_delete_entries(&remote_paths).await;
        combined.deleted.extend(remote_res.deleted);
        combined.failed.extend(remote_res.failed);
        combined.deleted_count = combined.deleted.len();
        combined.failed_count = combined.failed.len();
        combined.ok = combined.failed_count == 0;
    }

    Json(combined)
}

/// PATCH /api/static/rename
async fn handle_static_rename(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RenameEntryRequest>,
) -> Response {
    if req.path.trim_start_matches('/').starts_with("remote/") {
        return match state
            .remote_sources
            .rename_entry(&req.path, &req.new_name)
            .await
        {
            Ok(resp) => Json(resp).into_response(),
            Err(err) => remote_op_error_response(err),
        };
    }
    match state.static_store.rename_entry(&req.path, &req.new_name) {
        Ok(resp) => {
            state.static_store.invalidate_cache();
            Json(resp).into_response()
        }
        Err(err) => static_error_response(err),
    }
}

/// POST /api/static/folder
async fn handle_static_create_folder(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateFolderRequest>,
) -> Response {
    if let Some(parent) = req.parent_path.as_deref() {
        if parent.trim_start_matches('/').starts_with("remote/") {
            return match state.remote_sources.create_folder(&req.name, parent).await {
                Ok(resp) => (StatusCode::CREATED, Json(resp)).into_response(),
                Err(err) => remote_op_error_response(err),
            };
        }
    }
    match state.static_store.create_folder(
        &req.name,
        req.parent_path.as_deref(),
        req.group_id.as_deref(),
    ) {
        Ok(resp) => {
            state.static_store.invalidate_cache();
            (StatusCode::CREATED, Json(resp)).into_response()
        }
        Err(err) => static_error_response(err),
    }
}

/// PATCH /api/static/folder-group
async fn handle_static_folder_group(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FolderGroupAssignRequest>,
) -> Response {
    match state
        .static_store
        .set_folder_group(&req.folder_id, &req.group_id)
    {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => static_error_response(err),
    }
}

/// GET /api/settings
async fn handle_settings_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.static_store.settings_response())
}

/// PUT /api/settings（儲存設定並即時連動 Antigravity 監控與產出路徑規則）
async fn handle_settings_put(
    State(state): State<Arc<AppState>>,
    Json(new_settings): Json<WorkspaceSettings>,
) -> Response {
    match state.static_store.update_settings(new_settings) {
        Ok(resp) => {
            let effective_agy = state.static_store.antigravity_home();
            state.live.set_antigravity_home(effective_agy);
            Json(resp).into_response()
        }
        Err(err) => static_error_response(err),
    }
}

/// GET /api/fs/browse?path=...&showHidden=false
async fn handle_fs_browse(
    Query(query): Query<BrowseFsQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let zdoc_dir = state.static_store.zdoc_root();
    let agy_home = state.static_store.antigravity_home();
    match browse_directory_with_options(
        &state.repo_root,
        &zdoc_dir,
        agy_home.as_deref(),
        query.path.as_deref(),
        query.show_hidden,
        query.include_files,
    ) {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// POST /api/fs/mkdir
async fn handle_fs_mkdir(Json(req): Json<MkdirRequest>) -> Response {
    match create_directory_at(&req.parent_path, &req.name) {
        Ok(resp) => (StatusCode::CREATED, Json(resp)).into_response(),
        Err(err) => {
            let code = match err.kind() {
                std::io::ErrorKind::AlreadyExists => StatusCode::CONFLICT,
                std::io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
                _ => StatusCode::BAD_REQUEST,
            };
            (code, Json(json!({ "error": err.to_string() }))).into_response()
        }
    }
}

/// GET /api/hooks/status
async fn handle_hooks_status(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(antigravity_hooks_status(Some(&state.repo_root)))
}

/// POST /api/hooks/install（提供介面一鍵安裝 Antigravity Hooks）
async fn handle_hooks_install(State(state): State<Arc<AppState>>, body: Bytes) -> Response {
    let req: HooksActionRequest = if body.is_empty() {
        HooksActionRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };

    let Ok(exe) = std::env::current_exe() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "無法取得目前執行檔路徑" })),
        )
            .into_response();
    };
    let project_root = if req.project {
        Some(state.repo_root.as_path())
    } else {
        None
    };

    match install_antigravity_hooks(&exe, project_root, None) {
        Ok(_) => Json(antigravity_hooks_status(Some(&state.repo_root))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// POST /api/hooks/uninstall（提供介面一鍵移除 Antigravity Hooks）
async fn handle_hooks_uninstall(State(state): State<Arc<AppState>>, body: Bytes) -> Response {
    let req: HooksActionRequest = if body.is_empty() {
        HooksActionRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };
    let project_root = if req.project {
        Some(state.repo_root.as_path())
    } else {
        None
    };

    state.live.suppress_auto_hook();
    match uninstall_antigravity_hooks(project_root) {
        Ok(_) => Json(antigravity_hooks_status(Some(&state.repo_root))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// POST /api/static/upload?dir=zdoc/A&name=photo.png&overwrite=false
async fn handle_static_upload(
    Query(query): Query<UploadFileQuery>,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "上傳檔案不可為空" })),
        )
            .into_response();
    }
    if query.dir.trim_start_matches('/').starts_with("remote/") {
        return match state
            .remote_sources
            .upload_binary_file(&query.dir, &query.name, &body, query.overwrite)
            .await
        {
            Ok(res) => (StatusCode::CREATED, Json(res)).into_response(),
            Err(err) => remote_op_error_response(err),
        };
    }
    match state
        .static_store
        .upload_binary_file(&query.dir, &query.name, &body, query.overwrite)
    {
        Ok(res) => (StatusCode::CREATED, Json(res)).into_response(),
        Err(e) => static_error_response(e),
    }
}

fn json_with_etag<T: serde::Serialize>(headers: &axum::http::HeaderMap, value: &T) -> Response {
    let Ok(bytes) = serde_json::to_vec(value) else {
        return Json(value).into_response();
    };
    let tag = format!("\"{}\"", crate::gdrive_sync::content_fingerprint(&bytes));
    let etag_val = HeaderValue::from_str(&tag).unwrap_or_else(|_| HeaderValue::from_static("\"0\""));
    if let Some(inm) = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) {
        if inm.trim() == tag {
            return (
                StatusCode::NOT_MODIFIED,
                [
                    (header::ETAG, etag_val),
                    (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
                ],
            )
                .into_response();
        }
    }
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
            (header::ETAG, etag_val),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        ],
        bytes,
    )
        .into_response()
}

/// GET /api/calendar?month=YYYY-MM
async fn handle_calendar_month(
    headers: axum::http::HeaderMap,
    Query(query): Query<CalendarMonthQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match get_month_records(&state.repo_root, query.month.as_deref()) {
        Ok(resp) => json_with_etag(&headers, &resp),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// PUT /api/calendar/{date}
async fn handle_calendar_upsert(
    AxumPath(date): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpsertDayRecordRequest>,
) -> Response {
    match upsert_day_record(&state.repo_root, &date, req) {
        Ok(record) => Json(record).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// DELETE /api/calendar/{date}
async fn handle_calendar_delete(
    AxumPath(date): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match delete_day_record(&state.repo_root, &date) {
        Ok(deleted) => Json(json!({ "ok": true, "deleted": deleted, "date": date })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// PUT /api/calendar/routines
async fn handle_calendar_routines_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateRoutinesRequest>,
) -> Response {
    match update_routine_templates(&state.repo_root, req.templates) {
        Ok(templates) => Json(json!({ "ok": true, "templates": templates })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/calendar/grill（統一由 nina-sui Google 帳號 + generative-language Scope 守門）
async fn handle_calendar_grill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<GrillWorkTaskRequest>,
) -> Response {
    if let Err(err) = crate::google_auth::check_google_feature_guard(&state.repo_root, "gemini") {
        return google_auth_error_response(err);
    }
    Json(run_gemini_grill(&state.repo_root, req).await).into_response()
}

/// POST /api/calendar/sync-jira（將 In Progress Jira 單卡與關聯同步至每日工作清單，Done 單卡自動打勾）
async fn handle_calendar_sync_jira(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    let req: CalendarSyncJiraRequest = if body.is_empty() {
        CalendarSyncJiraRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };

    if let Some(issues) = req.issues {
        let date_key = req
            .date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
        return match sync_jira_issues_to_day(&state.repo_root, &date_key, &issues) {
            Ok(res) => Json(res).into_response(),
            Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
        };
    }

    match sync_jira_to_calendar_day(&state.repo_root, req.date.as_deref()).await {
        Ok(res) => Json(res).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/calendar/gemini-config
async fn handle_calendar_gemini_config_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(get_gemini_config_public(&state.repo_root))
}

/// PUT /api/calendar/gemini-config
async fn handle_calendar_gemini_config_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateGeminiConfigRequest>,
) -> Response {
    match update_gemini_config(&state.repo_root, req) {
        Ok(cfg) => Json(cfg).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/pikmin
async fn handle_pikmin_get(
    headers: axum::http::HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    let data = load_pikmin_data(&state.repo_root);
    json_with_etag(&headers, &data)
}

/// PUT /api/pikmin
async fn handle_pikmin_put(
    State(state): State<Arc<AppState>>,
    Json(data): Json<PikminHubData>,
) -> Response {
    match save_pikmin_data(&state.repo_root, data) {
        Ok(saved) => Json(saved).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/pikmin/reset
async fn handle_pikmin_reset(State(state): State<Arc<AppState>>) -> Response {
    match reset_pikmin_data(&state.repo_root) {
        Ok(data) => Json(data).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err })),
        )
            .into_response(),
    }
}

/// POST /api/pikmin/gemini-refresh（直接透過已登入 Google 帳號呼叫 Gemini API 更新皮克敏資料）
async fn handle_pikmin_gemini_refresh(
    State(state): State<Arc<AppState>>,
    body: Option<Json<crate::pikmin::PikminGeminiRefreshRequest>>,
) -> Response {
    if let Err(err) = crate::google_auth::check_google_feature_guard(&state.repo_root, "gemini") {
        return google_auth_error_response(err);
    }
    let req = body.map(|Json(v)| v).unwrap_or_default();
    match crate::pikmin::refresh_pikmin_monthly_with_gemini(&state.repo_root, req).await {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/pikmin/gemini-discuss（參考 Jira 4 階段討論 → Implementation Plan）
async fn handle_pikmin_gemini_discuss(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::pikmin::PikminGeminiDiscussRequest>,
) -> Response {
    if let Err(err) = crate::google_auth::check_google_feature_guard(&state.repo_root, "gemini") {
        return google_auth_error_response(err);
    }
    Json(crate::pikmin::run_pikmin_gemini_discuss(&state.repo_root, req).await).into_response()
}

/// POST /api/pikmin/plan/execute（確認並執行皮克敏 Implementation Plan）
async fn handle_pikmin_plan_execute(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::pikmin::ExecutePikminPlanRequest>,
) -> Response {
    match crate::pikmin::execute_pikmin_plan(&state.repo_root, req) {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/jira/config
async fn handle_jira_config_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(get_jira_config_public(&state.repo_root))
}

/// PUT /api/jira/config
async fn handle_jira_config_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateJiraConfigRequest>,
) -> Response {
    match update_jira_config(&state.repo_root, req) {
        Ok(cfg) => {
            let _ = crate::vault::sync_from_local_if_unlocked(&state.repo_root);
            Json(cfg).into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/jira/test
async fn handle_jira_test(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(test_jira_connection(&state.repo_root).await)
}

/// POST /api/jira/gemini-discuss
async fn handle_jira_gemini_discuss(
    State(state): State<Arc<AppState>>,
    Json(req): Json<JiraGeminiDiscussRequest>,
) -> Response {
    if let Err(err) = crate::google_auth::check_google_feature_guard(&state.repo_root, "gemini") {
        return google_auth_error_response(err);
    }
    Json(run_jira_gemini_discuss(&state.repo_root, req).await).into_response()
}

#[derive(Deserialize)]
struct JiraMetaQuery {
    project: Option<String>,
}

/// GET /api/jira/meta?project=IEINBUIS（取得該專案允許的 Issue Types、優先級如 P1..P5、與必填日期欄位如 Finish ETA）
async fn handle_jira_meta(
    Query(q): Query<JiraMetaQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let project = q
        .project
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("IEINBUIS");
    match crate::jira::get_project_create_meta(&state.repo_root, project).await {
        Ok(meta) => Json(meta).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/jira/plan/execute（執行經使用者確認的 Jira Implementation Plan）
async fn handle_jira_plan_execute(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ExecuteJiraPlanRequest>,
) -> Response {
    match execute_jira_plan(&state.repo_root, req).await {
        Ok(res) => Json(res).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// PUT /api/jira/issues/:key/subtasks（直接更新單張 Jira 卡片的 Sub-tasks 並同步月曆工作清單）
async fn handle_jira_issue_subtasks(
    AxumPath(key): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<JiraUpdateSubtasksRequest>,
) -> Response {
    match update_jira_issue_subtasks(&state.repo_root, &key, req).await {
        Ok(detail) => Json(detail).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/jira/issues（經使用者確認後建立 Jira 卡片並自動轉為 In Progress）
async fn handle_jira_issue_create(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateJiraIssueRequest>,
) -> Response {
    match create_jira_issue(&state.repo_root, req).await {
        Ok(res) => (StatusCode::CREATED, Json(res)).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/jira/issues?jql=...&maxResults=50
async fn handle_jira_issues(
    Query(query): Query<JiraSearchQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let force = matches!(
        query.force.as_deref().map(str::trim),
        Some("1" | "true" | "TRUE" | "yes")
    );
    match crate::jira::search_jira_issues_cached(
        &state.repo_root,
        query.jql.as_deref(),
        query.max_results,
        force,
    )
    .await
    {
        Ok(res) => Json(res).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/jira/issues/:key
async fn handle_jira_issue_get(
    AxumPath(key): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match get_jira_issue(&state.repo_root, &key).await {
        Ok(detail) => Json(detail).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/jira/issues/batch
async fn handle_jira_issues_batch_create(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BatchCreateJiraIssuesRequest>,
) -> Response {
    match create_jira_issues_batch(&state.repo_root, req).await {
        Ok(res) => (StatusCode::CREATED, Json(res)).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/jira/issues/:key/comment
async fn handle_jira_issue_comment(
    AxumPath(key): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<JiraAddCommentRequest>,
) -> Response {
    match add_jira_comment(&state.repo_root, &key, req).await {
        Ok(comment) => (StatusCode::CREATED, Json(comment)).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// PUT /api/jira/issues/:key/comment/:comment_id
async fn handle_jira_issue_comment_update(
    AxumPath((key, comment_id)): AxumPath<(String, String)>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<JiraUpdateCommentRequest>,
) -> Response {
    match update_jira_comment(&state.repo_root, &key, &comment_id, req).await {
        Ok(comment) => Json(comment).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// DELETE /api/jira/issues/:key/comment/:comment_id
async fn handle_jira_issue_comment_delete(
    AxumPath((key, comment_id)): AxumPath<(String, String)>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match delete_jira_comment(&state.repo_root, &key, &comment_id).await {
        Ok(()) => Json(json!({ "ok": true, "deletedCommentId": comment_id })).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// PUT /api/jira/issues/:key/description
async fn handle_jira_issue_description(
    AxumPath(key): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<JiraUpdateDescriptionRequest>,
) -> Response {
    match update_jira_description(&state.repo_root, &key, req).await {
        Ok(detail) => Json(detail).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/jira/issues/:key/export-zdoc
async fn handle_jira_issue_export_zdoc(
    AxumPath(key): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<JiraExportZdocRequest>,
) -> Response {
    let clean_key = key.trim().to_uppercase();
    if clean_key.is_empty()
        || !clean_key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Jira 單號格式錯誤" })),
        )
            .into_response();
    }
    let _ = state.static_store.create_folder("jira", Some("zdoc"), None);
    let raw_fname = req
        .filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains('\\') && !s.contains(".."))
        .map(|s| {
            if s.ends_with(".md") {
                s.to_string()
            } else {
                format!("{s}.md")
            }
        })
        .unwrap_or_else(|| format!("{clean_key}.md"));
    let path = format!("zdoc/jira/{raw_fname}");
    let heading = req
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("# {clean_key}: {s}\n\n"))
        .unwrap_or_else(|| format!("# {clean_key}\n\n"));
    let full_md = format!("{heading}{}\n", req.content.trim());
    match state.static_store.write_file(&path, &full_md) {
        Ok(saved) => Json(saved).into_response(),
        Err(_) => match state.static_store.create_file(&path, &full_md) {
            Ok(saved) => (StatusCode::CREATED, Json(saved)).into_response(),
            Err(err) => static_error_response(err),
        },
    }
}

/// GET /api/jira/drafts
async fn handle_jira_drafts_list(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(json!({ "drafts": load_jira_drafts(&state.repo_root) }))
}

/// PUT /api/jira/drafts/:key
async fn handle_jira_draft_save(
    AxumPath(key): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<SaveJiraDraftRequest>,
) -> Response {
    match save_jira_draft(&state.repo_root, &key, &req.content) {
        Ok(draft) => Json(draft).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/gcal?month=YYYY-MM
async fn handle_gcal_month(
    Query(query): Query<CalendarMonthQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    Json(get_gcal_month(&state.repo_root, query.month.as_deref()))
}

/// GET /api/gcal/pending?month=YYYY-MM
async fn handle_gcal_pending(
    Query(query): Query<CalendarMonthQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    Json(build_pending_calendar_sync(
        &state.repo_root,
        query.month.as_deref(),
    ))
}

/// POST /api/gcal/apply-sync
async fn handle_gcal_apply_sync(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ApplyRemoteGCalSyncRequest>,
) -> Response {
    match apply_remote_calendar_sync(&state.repo_root, req) {
        Ok(res) => Json(res).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/gcal/categories
async fn handle_gcal_category_upsert(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpsertGCalCategoryRequest>,
) -> Response {
    match upsert_gcal_category(&state.repo_root, req) {
        Ok(categories) => Json(json!({ "ok": true, "categories": categories })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// DELETE /api/gcal/categories/:id
async fn handle_gcal_category_delete(
    AxumPath(id): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match delete_gcal_category(&state.repo_root, &id) {
        Ok(categories) => Json(json!({ "ok": true, "categories": categories })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/gcal/events
async fn handle_gcal_event_create(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateGCalEventRequest>,
) -> Response {
    match create_gcal_event(&state.repo_root, req) {
        Ok(ev) => (StatusCode::CREATED, Json(ev)).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// DELETE /api/gcal/events/:id
async fn handle_gcal_event_delete(
    AxumPath(id): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match delete_gcal_event(&state.repo_root, &id) {
        Ok(deleted) => Json(json!({ "ok": true, "deleted": deleted })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/mcp/status
async fn handle_mcp_status(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut status = mcp_install_status();
    let live = fetch_agy_live_status(&state.repo_root, false).await;
    if live.ok {
        status.bridge_connected = true;
        status.one_click_ready = true;
        status.mcp_servers = live.mcp_servers;
    }
    Json(status)
}

/// POST /api/mcp/install
async fn handle_mcp_install(State(state): State<Arc<AppState>>) -> Response {
    let Ok(exe) = std::env::current_exe() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "無法取得目前執行檔路徑" })),
        )
            .into_response();
    };
    match install_mcp_config(&exe, &state.repo_root) {
        Ok(status) => Json(status).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// POST /api/mcp/sync/calendar（獨立原生 Google Calendar v3 API ＋ 嚴格 Google 登入與權限守門）
async fn handle_mcp_sync_calendar(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    let req: McpSyncCalendarRequest = if body.is_empty() {
        McpSyncCalendarRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };
    match crate::google_auth::run_native_google_calendar_sync(
        &state.repo_root,
        req.month.as_deref(),
    )
    .await
    {
        Ok(res) => Json(res).into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

/// POST /api/mcp/sync/gdrive（統一同步 nina-sui/{zdoc, wiki-doc, schema} 至 Google Drive，嚴格守門）
async fn handle_mcp_sync_gdrive(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    let req: McpSyncGDriveRequest = if body.is_empty() {
        McpSyncGDriveRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };
    let zdoc_root = state.static_store.zdoc_root();
    match crate::google_auth::run_unified_google_drive_sync(
        &state.repo_root,
        &zdoc_root,
        req.groups.as_deref(),
    )
    .await
    {
        Ok(res) => Json(res).into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

/// POST /api/mcp/sync/all（同步 Google Calendar ＋ 統一 Google Drive）
async fn handle_mcp_sync_all(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    let req: McpSyncCalendarRequest = if body.is_empty() {
        McpSyncCalendarRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };
    if let Err(err) = crate::google_auth::run_native_google_calendar_sync(
        &state.repo_root,
        req.month.as_deref(),
    )
    .await
    {
        return google_auth_error_response(err);
    }
    let zdoc_root = state.static_store.zdoc_root();
    match crate::google_auth::run_unified_google_drive_sync(&state.repo_root, &zdoc_root, None).await
    {
        Ok(res) => Json(res).into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

/// GET /api/gemini/token-quota
async fn handle_gemini_token_quota_get(
    Query(query): Query<ForceRefreshQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let agy = state.static_store.antigravity_home();
    let mut quota = compute_gemini_token_quota(&state.repo_root, agy.as_deref());
    let live = fetch_agy_live_status(&state.repo_root, query.is_force()).await;
    if live.ok && live.signed_in && !live.quota_groups.is_empty() {
        apply_live_agy_quota(&mut quota, &live.quota_groups);
    }
    Json(quota)
}

/// PUT /api/gemini/token-quota/config
async fn handle_gemini_token_quota_config_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TokenQuotaConfig>,
) -> Response {
    match save_quota_config(&state.repo_root, req) {
        Ok(_) => {
            let agy = state.static_store.antigravity_home();
            let mut quota = compute_gemini_token_quota(&state.repo_root, agy.as_deref());
            let live = fetch_agy_live_status(&state.repo_root, false).await;
            if live.ok && live.signed_in && !live.quota_groups.is_empty() {
                apply_live_agy_quota(&mut quota, &live.quota_groups);
            }
            Json(quota).into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/antigravity/account-status
async fn handle_google_account_status(
    Query(query): Query<ForceRefreshQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    state.live.refresh_from_disk();
    let disk_status = state.live.google_account_status();
    let live = fetch_agy_live_status(&state.repo_root, query.is_force()).await;
    if live.ok {
        if live.signed_in {
            return Json(GoogleAccountStatus {
                connected: true,
                status: "connected".to_string(),
                account_email: live.account_email.or(disk_status.account_email),
                checked_source: live.driver,
                message: live.message,
            });
        }
        return Json(GoogleAccountStatus {
            connected: false,
            status: "not_signed_in".to_string(),
            account_email: None,
            checked_source: live.driver,
            message: live.message,
        });
    }
    Json(disk_status)
}

/// GET /api/antigravity/live-status
async fn handle_antigravity_live_status(
    Query(query): Query<ForceRefreshQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let live = fetch_agy_live_status(&state.repo_root, query.is_force()).await;
    Json(live)
}

/// POST /api/antigravity/chat（直接與 Antigravity Gemini 對話，支援多輪 conversationId 與 MCP 工具）
async fn handle_antigravity_chat(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AntigravityChatRequest>,
) -> Response {
    if req.prompt.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "prompt 不可為空" })),
        )
            .into_response();
    }
    let res = ask_antigravity_gemini(
        &state.repo_root,
        req.prompt.trim(),
        req.model.as_deref(),
        req.conversation_id.as_deref(),
        req.enable_mcp,
    )
    .await;
    if res.ok {
        Json(res).into_response()
    } else {
        (StatusCode::BAD_GATEWAY, Json(res)).into_response()
    }
}

/// GET /api/static/raw?path=<encoded_path>
async fn handle_static_raw(
    Query(query): Query<PathQuery>,
    State(state): State<Arc<AppState>>,
) -> Response {
    if query.path.trim_start_matches('/').starts_with("remote/") {
        return match state.remote_sources.read_raw(&query.path).await {
            Ok((bytes, mime_type, _)) => {
                let content_type = HeaderValue::from_str(&mime_type)
                    .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
                ([(header::CONTENT_TYPE, content_type)], Body::from(bytes)).into_response()
            }
            Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
        };
    }
    match state.static_store.read_raw_file(&query.path) {
        Ok((bytes, mime_type)) => {
            let content_type = HeaderValue::from_str(&mime_type)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
            ([(header::CONTENT_TYPE, content_type)], Body::from(bytes)).into_response()
        }
        Err(err) => static_error_response(err),
    }
}

/// POST /api/static/copy-to-zdoc（支援本地 conversations / brain 與遠端 remote/* 歸檔至 zdoc）
async fn handle_static_copy_to_zdoc(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CopyToZdocRequest>,
) -> Response {
    if req.source_path.trim_start_matches('/').starts_with("remote/") {
        return match state.remote_sources.read_raw(&req.source_path).await {
            Ok((bytes, _mime, detected_name)) => {
                let file_name = req
                    .file_name
                    .as_deref()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&detected_name);
                match state
                    .static_store
                    .upload_binary_file(&req.target_group, file_name, &bytes, false)
                {
                    Ok(saved) => (
                        StatusCode::CREATED,
                        Json(json!({
                            "ok": true,
                            "sourcePath": req.source_path,
                            "targetPath": saved.path,
                            "fileName": file_name
                        })),
                    )
                        .into_response(),
                    Err(err) => static_error_response(err),
                }
            }
            Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
        };
    }
    match state.static_store.copy_to_zdoc(
        &req.source_path,
        &req.target_group,
        req.file_name.as_deref(),
    ) {
        Ok(resp) => (StatusCode::CREATED, Json(resp)).into_response(),
        Err(err) => static_error_response(err),
    }
}

/// GET /api/remote-sources
async fn handle_remote_sources_list(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let sources = state.remote_sources.list_public();
    Json(json!({ "sources": sources }))
}

/// POST /api/remote-sources
async fn handle_remote_sources_add(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RemoteSourceInput>,
) -> Response {
    match state.remote_sources.add_source(req) {
        Ok(created) => {
            // 立即背景預熱一次或即時拉取該來源快取
            let refreshed = state
                .remote_sources
                .refresh_source(&created.id)
                .await
                .unwrap_or(created);
            (StatusCode::CREATED, Json(refreshed)).into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// PUT /api/remote-sources/{id}
async fn handle_remote_sources_update(
    AxumPath(id): AxumPath<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<RemoteSourceInput>,
) -> Response {
    match state.remote_sources.update_source(&id, req) {
        Ok(updated) => {
            let refreshed = if updated.enabled {
                state
                    .remote_sources
                    .refresh_source(&updated.id)
                    .await
                    .unwrap_or(updated)
            } else {
                updated
            };
            Json(refreshed).into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response(),
    }
}

/// DELETE /api/remote-sources/{id}
async fn handle_remote_sources_delete(
    AxumPath(id): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match state.remote_sources.delete_source(&id) {
        Ok(deleted) => Json(json!({ "ok": true, "deleted": deleted, "id": id })).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/remote-sources/test
async fn handle_remote_sources_test(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RemoteSourceInput>,
) -> impl IntoResponse {
    Json(state.remote_sources.test_connection(req).await)
}

/// POST /api/remote-sources/browse（SSH 遠端資料夾視窗化瀏覽）
async fn handle_remote_sources_browse(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::remote_sources::RemoteBrowseRequest>,
) -> Response {
    match state.remote_sources.browse_remote_dir(req).await {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

/// POST /api/remote-sources/{id}/refresh
async fn handle_remote_sources_refresh(
    AxumPath(id): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    match state.remote_sources.refresh_source(&id).await {
        Ok(updated) => Json(updated).into_response(),
        Err(err) => (StatusCode::NOT_FOUND, Json(json!({ "error": err }))).into_response(),
    }
}

/// GET /api/gdrive/plan?groups=zdoc/A,zdoc/B
async fn handle_gdrive_plan(
    Query(query): Query<GDrivePlanQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let zdoc_root = state.static_store.zdoc_root();
    let selected: Option<Vec<String>> = query.groups.map(|raw| {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    });
    Json(build_sync_plan(
        &state.repo_root,
        &zdoc_root,
        selected.as_deref(),
    ))
}

/// PUT /api/gdrive/config
async fn handle_gdrive_config(
    State(state): State<Arc<AppState>>,
    Json(req): Json<GDriveConfigRequest>,
) -> Response {
    let zdoc_root = state.static_store.zdoc_root();
    match update_sync_config(
        &state.repo_root,
        &zdoc_root,
        &req.remote_folder_name,
        req.remote_folder_id.as_deref(),
        req.local_sync_dir.as_deref(),
    ) {
        Ok(plan) => Json(plan).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// POST /api/gdrive/mark-synced
async fn handle_gdrive_mark_synced(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    let req: GDriveMarkSyncedRequest = if body.is_empty() {
        GDriveMarkSyncedRequest::default()
    } else {
        serde_json::from_slice(&body).unwrap_or_default()
    };
    let zdoc_root = state.static_store.zdoc_root();
    match mark_synced(
        &state.repo_root,
        &zdoc_root,
        req.groups.as_deref(),
        req.paths.as_deref(),
    ) {
        Ok(plan) => Json(plan).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// GET /api/live/state (optional ?conversationId=<id>)
async fn handle_live_state(
    Query(query): Query<LiveStateQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    Json(state.live.snapshot(query.conversation_id.as_deref()))
}

/// GET /api/live/stream (SSE)
async fn handle_live_stream(
    Query(query): Query<LiveStateQuery>,
    State(state): State<Arc<AppState>>,
) -> Sse<LiveSseStream> {
    let initial_snapshot = state.live.snapshot(query.conversation_id.as_deref());
    let initial_json = serde_json::to_string(&initial_snapshot).ok();
    let rx = state.live.subscribe();

    let stream = LiveSseStream {
        initial: initial_json,
        state: BroadcastStreamState::Idle(Some(rx)),
    };

    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// POST /api/live/hook
async fn handle_live_hook(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    state.live.ingest_hook(payload);
    Json(json!({ "ok": true }))
}

/// POST /api/live/demo
async fn handle_live_demo(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.live.trigger_demo())
}

fn static_error_response(err: StaticStoreError) -> Response {
    let status = match &err {
        StaticStoreError::InvalidPath(_) | StaticStoreError::NotEditable(_) => {
            StatusCode::BAD_REQUEST
        }
        StaticStoreError::Protected(_) => StatusCode::FORBIDDEN,
        StaticStoreError::NotFound(_) => StatusCode::NOT_FOUND,
        StaticStoreError::AlreadyExists(_) => StatusCode::CONFLICT,
        StaticStoreError::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, Json(json!({ "error": err.to_string() }))).into_response()
}

struct LiveSseStream {
    initial: Option<String>,
    state: BroadcastStreamState,
}

type RecvFuture = Pin<
    Box<
        dyn Future<
                Output = (
                    Result<String, broadcast::error::RecvError>,
                    broadcast::Receiver<String>,
                ),
            > + Send,
    >,
>;

enum BroadcastStreamState {
    Idle(Option<broadcast::Receiver<String>>),
    Waiting(RecvFuture),
    Closed,
}

impl Stream for LiveSseStream {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(first) = self.initial.take() {
            return Poll::Ready(Some(Ok(Event::default().data(first))));
        }

        loop {
            match &mut self.state {
                BroadcastStreamState::Idle(rx_opt) => {
                    let Some(mut rx) = rx_opt.take() else {
                        self.state = BroadcastStreamState::Closed;
                        return Poll::Ready(None);
                    };
                    let fut: RecvFuture = Box::pin(async move {
                        let res = rx.recv().await;
                        (res, rx)
                    });
                    self.state = BroadcastStreamState::Waiting(fut);
                }
                BroadcastStreamState::Waiting(fut) => match fut.as_mut().poll(cx) {
                    Poll::Pending => return Poll::Pending,
                    Poll::Ready((Ok(msg), rx)) => {
                        self.state = BroadcastStreamState::Idle(Some(rx));
                        return Poll::Ready(Some(Ok(Event::default().data(msg))));
                    }
                    Poll::Ready((Err(broadcast::error::RecvError::Lagged(_)), rx)) => {
                        self.state = BroadcastStreamState::Idle(Some(rx));
                    }
                    Poll::Ready((Err(broadcast::error::RecvError::Closed), _)) => {
                        self.state = BroadcastStreamState::Closed;
                        return Poll::Ready(None);
                    }
                },
                BroadcastStreamState::Closed => return Poll::Ready(None),
            }
        }
    }
}

/// 靜態前端資源處理（支援 SPA index.html 回退；未匹配的 /api/* 明確回傳 404 JSON）
async fn static_handler(uri: axum::http::Uri) -> impl IntoResponse {
    let path = uri.path().trim_start_matches('/');

    if path.starts_with("api/") || path == "api" {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("API 路徑不存在：/{path}") })),
        )
            .into_response();
    }

    if let Some(file) = WebAssets::get(path) {
        let mime = match path.rsplit('.').next() {
            Some("html") => "text/html; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("js") => "application/javascript; charset=utf-8",
            Some("json") => "application/json",
            Some("svg") => "image/svg+xml",
            Some("png") => "image/png",
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("wasm") => "application/wasm",
            _ => "application/octet-stream",
        };
        return (
            [(header::CONTENT_TYPE, HeaderValue::from_static(mime))],
            Body::from(file.data),
        )
            .into_response();
    }

    if let Some(index) = WebAssets::get("index.html") {
        return (
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            )],
            Body::from(index.data),
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "404 Not Found").into_response()
}

/// 匯出純靜態網站（將 WebAssets 與靜態目錄/大綱序列化為靜態 JSON）
pub fn export_static_site(repo_root: &Path, export_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(export_dir)?;

    for file_path in WebAssets::iter() {
        let file = WebAssets::get(file_path.as_ref()).unwrap();
        let target = export_dir.join(file_path.as_ref());
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(target, file.data)?;
    }

    let static_api_dir = export_dir.join("api/static");
    fs::create_dir_all(&static_api_dir)?;
    let store = StaticStore::new(repo_root.to_path_buf(), None, None);
    fs::write(
        static_api_dir.join("tree"),
        serde_json::to_string_pretty(&store.build_tree())?,
    )?;
    fs::write(
        static_api_dir.join("outline"),
        serde_json::to_string_pretty(&store.build_outline())?,
    )?;

    println!("✅ 已成功匯出靜態網站至: {}", export_dir.display());
    Ok(())
}


// ── Calendar Interval Report & Google Slides Handlers ──────────────────────

#[derive(Debug, Deserialize)]
struct CalendarReportQuery {
    #[serde(alias = "startDate")]
    start: String,
    #[serde(alias = "endDate")]
    end: String,
}

async fn handle_calendar_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<CalendarReportQuery>,
) -> impl IntoResponse {
    match crate::calendar::build_calendar_interval_report(&state.repo_root, &q.start, &q.end) {
        Ok(report) => Json(report).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_calendar_slides_config_get(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    Json(crate::calendar::load_slides_report_config(&state.repo_root))
}

async fn handle_calendar_slides_config_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::calendar::UpdateSlidesReportConfigRequest>,
) -> impl IntoResponse {
    match crate::calendar::save_slides_report_config(&state.repo_root, req) {
        Ok(cfg) => Json(cfg).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_calendar_report_slides(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::mcp::GoogleSlidesReportRequest>,
) -> impl IntoResponse {
    match crate::google_auth::run_native_google_slides_report(&state.repo_root, &req).await {
        Ok(res) => Json(res).into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

// ── Self-Hosted Corporate GitLab Handlers ──────────────────────────────────

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GitLabListQuery {
    search: Option<String>,
    scope: Option<String>,
    state: Option<String>,
    per_page: Option<usize>,
    group_id: Option<u64>,
    starred: Option<bool>,
    #[serde(rename = "ref")]
    ref_name: Option<String>,
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GitLabNoteRequest {
    body: String,
}

async fn handle_gitlab_config_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::gitlab::get_gitlab_config_public(&state.repo_root))
}

async fn handle_gitlab_config_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::gitlab::UpdateGitLabConfigRequest>,
) -> impl IntoResponse {
    match crate::gitlab::update_gitlab_config(&state.repo_root, req) {
        Ok(cfg) => {
            let _ = crate::vault::sync_from_local_if_unlocked(&state.repo_root);
            Json(cfg).into_response()
        }
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_test(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::gitlab::test_gitlab_connection(&state.repo_root).await)
}

async fn handle_gitlab_dashboard(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match crate::gitlab::get_gitlab_dashboard(&state.repo_root).await {
        Ok(summary) => Json(summary).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_todos(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_todos(&state.repo_root, q.state.as_deref()).await {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_todo_done(
    State(state): State<Arc<AppState>>,
    AxumPath(todo_id): AxumPath<u64>,
) -> impl IntoResponse {
    match crate::gitlab::mark_gitlab_todo_done(&state.repo_root, todo_id).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_events(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_events(&state.repo_root, q.per_page.unwrap_or(25)).await {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_groups(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_groups(&state.repo_root).await {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_snippets(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_snippets(&state.repo_root).await {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_projects(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_projects_filtered(
        &state.repo_root,
        q.search.as_deref(),
        q.per_page.unwrap_or(50),
        q.group_id,
        q.starred.unwrap_or(false),
    )
    .await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_tree(
    State(state): State<Arc<AppState>>,
    AxumPath(project_id): AxumPath<u64>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_tree(
        &state.repo_root,
        project_id,
        q.ref_name.as_deref(),
        q.path.as_deref(),
    )
    .await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_blob(
    State(state): State<Arc<AppState>>,
    AxumPath(project_id): AxumPath<u64>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    let Some(path) = q.path.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "缺少檔案路徑 path 參數" })),
        )
            .into_response();
    };
    match crate::gitlab::get_gitlab_blob_raw(
        &state.repo_root,
        project_id,
        path,
        q.ref_name.as_deref(),
    )
    .await
    {
        Ok(blob) => Json(blob).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_branches(
    State(state): State<Arc<AppState>>,
    AxumPath(project_id): AxumPath<u64>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_branches(&state.repo_root, project_id).await {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_commits(
    State(state): State<Arc<AppState>>,
    AxumPath(project_id): AxumPath<u64>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_commits(
        &state.repo_root,
        project_id,
        q.ref_name.as_deref(),
        q.per_page.unwrap_or(25),
    )
    .await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_pipeline_jobs(
    State(state): State<Arc<AppState>>,
    AxumPath((project_id, pipeline_id)): AxumPath<(u64, u64)>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_pipeline_jobs(&state.repo_root, project_id, pipeline_id).await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_mr_detail(
    State(state): State<Arc<AppState>>,
    AxumPath((project_id, mr_iid)): AxumPath<(u64, u64)>,
) -> impl IntoResponse {
    match crate::gitlab::get_gitlab_mr_detail(&state.repo_root, project_id, mr_iid).await {
        Ok(detail) => Json(detail).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_mr_note_add(
    State(state): State<Arc<AppState>>,
    AxumPath((project_id, mr_iid)): AxumPath<(u64, u64)>,
    Json(req): Json<GitLabNoteRequest>,
) -> impl IntoResponse {
    match crate::gitlab::add_gitlab_mr_note(&state.repo_root, project_id, mr_iid, &req.body).await {
        Ok(note) => (StatusCode::CREATED, Json(note)).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_merge_requests(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_merge_requests(
        &state.repo_root,
        q.scope.as_deref(),
        q.state.as_deref(),
        q.search.as_deref(),
    )
    .await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_pipelines(
    State(state): State<Arc<AppState>>,
    AxumPath(project_id): AxumPath<u64>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_pipelines(
        &state.repo_root,
        project_id,
        q.per_page.unwrap_or(20),
    )
    .await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gitlab_issues(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GitLabListQuery>,
) -> impl IntoResponse {
    match crate::gitlab::list_gitlab_issues(
        &state.repo_root,
        q.scope.as_deref(),
        q.state.as_deref(),
        q.search.as_deref(),
    )
    .await
    {
        Ok(list) => Json(list).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": msg }))).into_response(),
    }
}

// ── Dynamic Sandbox Custom Tabs Handlers ───────────────────────────────────

async fn handle_custom_tabs_list(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::custom_tabs::list_custom_tabs(&state.repo_root))
}

async fn handle_custom_tabs_get(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    match crate::custom_tabs::get_custom_tab(&state.repo_root, &id) {
        Ok(tab) => Json(tab).into_response(),
        Err(msg) => (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_custom_tabs_delete(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    match crate::custom_tabs::delete_custom_tab(&state.repo_root, &id) {
        Ok(deleted) => Json(json!({ "deleted": deleted })).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_custom_tabs_data_get(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    match crate::custom_tabs::get_custom_tab_data(&state.repo_root, &id) {
        Ok(data) => Json(data).into_response(),
        Err(msg) => (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_custom_tabs_data_put(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(data): Json<serde_json::Value>,
) -> impl IntoResponse {
    match crate::custom_tabs::save_custom_tab_data(&state.repo_root, &id, data) {
        Ok(saved) => Json(saved).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_custom_tabs_gemini_discuss(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::custom_tabs::CustomTabGeminiDiscussRequest>,
) -> Response {
    if let Err(err) = crate::google_auth::check_google_feature_guard(&state.repo_root, "gemini") {
        return google_auth_error_response(err);
    }
    Json(crate::custom_tabs::run_custom_tab_gemini_discuss(&state.repo_root, req).await)
        .into_response()
}

async fn handle_custom_tabs_plan_execute(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::custom_tabs::ExecuteCustomTabPlanRequest>,
) -> Response {
    if let Err(err) = crate::google_auth::check_google_feature_guard(&state.repo_root, "gemini") {
        return google_auth_error_response(err);
    }
    match crate::custom_tabs::execute_custom_tab_plan(&state.repo_root, req).await {
        Ok(resp) => Json(resp).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

// ── Google Drive Pull Restore & Unified Wiki-Doc Handlers ──────────────────

fn google_auth_error_response(err: crate::google_auth::GoogleAuthError) -> Response {
    let status = match err {
        crate::google_auth::GoogleAuthError::NotSignedIn(_) => StatusCode::UNAUTHORIZED,
        crate::google_auth::GoogleAuthError::MissingScope { .. } => StatusCode::FORBIDDEN,
        crate::google_auth::GoogleAuthError::ApiDisabled { .. } => StatusCode::FORBIDDEN,
        crate::google_auth::GoogleAuthError::ApiError(_) => StatusCode::BAD_GATEWAY,
    };
    (
        status,
        Json(json!({
            "ok": false,
            "code": err.code(),
            "error": err.message(),
            "message": err.message(),
            "requiredScopes": err.required_scopes(),
            "activationUrl": err.activation_url(),
        })),
    )
        .into_response()
}

async fn handle_google_auth_status_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::google_auth::get_google_auth_status_public(
        &state.repo_root,
    ))
}

async fn handle_google_auth_check_apis(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::google_auth::probe_google_apis(&state.repo_root, true).await)
}

async fn handle_google_gemini_key_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::google_auth::UpdateGeminiKeyRequest>,
) -> impl IntoResponse {
    match crate::google_auth::save_gemini_api_key_config(&state.repo_root, req) {
        Ok(status) => Json(status).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_google_gemini_models_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::google_auth::list_available_gemini_models(&state.repo_root).await)
}

async fn handle_code_analyze(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::code_flow::CodeFlowAnalyzeRequest>,
) -> impl IntoResponse {
    if req.use_gemini {
        Json(
            crate::code_flow::analyze_code_with_gemini(
                &state.repo_root,
                &req.path,
                &req.content,
                req.model.as_deref(),
            )
            .await,
        )
    } else {
        Json(crate::code_flow::analyze_code_local(&req.path, &req.content))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlidesListQuery {
    #[serde(default)]
    q: Option<String>,
}

async fn handle_google_slides_list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SlidesListQuery>,
) -> impl IntoResponse {
    match crate::google_auth::list_google_slides_files(&state.repo_root, query.q.as_deref()).await {
        Ok(files) => Json(json!({ "ok": true, "files": files })).into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

async fn handle_mcp_sync_gdrive_bidirectional(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let zdoc_root = state.static_store.zdoc_root();
    match crate::google_auth::run_bidirectional_google_drive_sync(&state.repo_root, &zdoc_root).await
    {
        Ok(res) => {
            state.static_store.invalidate_cache();
            Json(res).into_response()
        }
        Err(err) => google_auth_error_response(err),
    }
}

async fn handle_ai_history_list(
    State(state): State<Arc<AppState>>,
    AxumPath(scope): AxumPath<String>,
) -> impl IntoResponse {
    match crate::ai_history::list_history(&state.repo_root, &scope) {
        Ok(sessions) => Json(json!({ "ok": true, "scope": scope, "sessions": sessions })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err }))).into_response(),
    }
}

async fn handle_ai_history_upsert(
    State(state): State<Arc<AppState>>,
    AxumPath(scope): AxumPath<String>,
    Json(req): Json<crate::ai_history::UpsertAiHistoryRequest>,
) -> impl IntoResponse {
    match crate::ai_history::upsert_history_session(&state.repo_root, &scope, req) {
        Ok(session) => Json(json!({ "ok": true, "session": session })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err }))).into_response(),
    }
}

async fn handle_ai_history_delete(
    State(state): State<Arc<AppState>>,
    AxumPath((scope, id)): AxumPath<(String, String)>,
) -> impl IntoResponse {
    match crate::ai_history::delete_history_session(&state.repo_root, &scope, &id) {
        Ok(sessions) => Json(json!({ "ok": true, "sessions": sessions })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err }))).into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadLocalSlideRequest {
    file_name: String,
    content_base64: String,
}

async fn handle_calendar_slides_local_templates_list(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let dir = crate::settings::unified_data_root(&state.repo_root).join("templates");
    let mut files: Vec<Value> = Vec::new();
    if dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if !p.is_file() {
                    continue;
                }
                let name = ent.file_name().to_string_lossy().to_string();
                let low = name.to_ascii_lowercase();
                if !(low.ends_with(".pptx") || low.ends_with(".odp") || low.ends_with(".ppt")) {
                    continue;
                }
                let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                files.push(json!({
                    "name": name,
                    "path": p.to_string_lossy(),
                    "size": size,
                }));
            }
        }
    }
    Json(json!({ "ok": true, "files": files }))
}

fn decode_base64_standard(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return Err(format!("包含無效 Base64 字元 (0x{b:02x})")),
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

async fn handle_calendar_slides_upload_local(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UploadLocalSlideRequest>,
) -> impl IntoResponse {
    let raw_name = req.file_name.trim();
    let safe_name: String = Path::new(raw_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("template.pptx")
        .chars()
        .map(|c| if c == '/' || c == '\\' || c == '\0' { '_' } else { c })
        .collect();
    let low = safe_name.to_ascii_lowercase();
    if !(low.ends_with(".pptx") || low.ends_with(".odp") || low.ends_with(".ppt")) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "僅支援 .pptx、.odp 或 .ppt 簡報檔案" })),
        )
            .into_response();
    }
    let clean_b64 = req
        .content_base64
        .split_once(",")
        .map(|(_, b)| b)
        .unwrap_or(&req.content_base64)
        .trim();
    let bytes = match decode_base64_standard(clean_b64) {
        Ok(b) if !b.is_empty() => b,
        Ok(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": "上傳的簡報檔案內容為空" })),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": format!("解碼簡報檔失敗：{e}") })),
            )
                .into_response();
        }
    };
    let dir = crate::settings::unified_data_root(&state.repo_root).join("templates");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("建立 templates 目錄失敗：{e}") })),
        )
            .into_response();
    }
    let dest = dir.join(&safe_name);
    if let Err(e) = std::fs::write(&dest, &bytes) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("儲存簡報檔失敗：{e}") })),
        )
            .into_response();
    }
    Json(json!({
        "ok": true,
        "name": safe_name,
        "path": dest.to_string_lossy(),
        "size": bytes.len(),
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlidesGeminiDiscussRequest {
    start_date: String,
    end_date: String,
    #[serde(default)]
    target_slides_label: Option<String>,
    #[serde(default)]
    messages: Vec<crate::calendar::GrillMessage>,
    #[serde(default)]
    current_plan: Option<String>,
    #[serde(default)]
    model: Option<String>,
}

async fn handle_calendar_slides_gemini_discuss(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SlidesGeminiDiscussRequest>,
) -> impl IntoResponse {
    let report = match crate::calendar::build_calendar_interval_report(
        &state.repo_root,
        &req.start_date,
        &req.end_date,
    ) {
        Ok(r) => r,
        Err(e) => {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response();
        }
    };

    let target_name = req
        .target_slides_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("目標 Google 簡報");
    let sys = format!(
        "你是專業的工作進度簡報顧問。請根據下方區間（{} ~ {}）的工作進度資料與使用者的補充提示，\
         產出一份清楚、可直接套用至「{target_name}」的繁體中文 **簡報更新 Implementation Plan**。\n\
         請包含：\n\
         1. **預計新增／更新的投影片大綱**（每頁標題與精簡條列重點）\n\
         2. **重點摘要與進度亮點**（依使用者補充提示調整語氣、對象或重點）\n\
         3. **執行方式**（將自動新增／更新至目標 Google 簡報中）\n\n\
         【區間工作進度摘要】\n{}",
        report.start_date, report.end_date, report.markdown
    );

    let mut turns: Vec<(String, String)> = req
        .messages
        .iter()
        .map(|m| (m.role.clone(), m.content.clone()))
        .collect();
    if let Some(prev) = req.current_plan.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        turns.push((
            "user".to_string(),
            format!("請根據以上最新修改意見，重新整理下列既有簡報更新 Plan：\n\n{prev}"),
        ));
    }

    match crate::google_auth::call_gemini_chat_with_model(
        &state.repo_root,
        Some(&sys),
        &turns,
        req.model.as_deref(),
        false,
        false,
        45,
    )
    .await
    {
        Ok(out) => Json(json!({
            "ok": true,
            "mode": "gemini_api",
            "model": out.model_used,
            "reply": out.text,
            "plan": out.text,
            "warning": out.fallback_notice,
        }))
        .into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

/// GET /api/antigravity/models — 由本機 Antigravity（agy usage）動態提供可用模型清單
async fn handle_antigravity_models_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let live = fetch_agy_live_status(&state.repo_root, false).await;
    let mut models: Vec<Value> = vec![json!({
        "id": "inherit",
        "displayName": "Antigravity 預設模型（自動）",
        "available": true,
        "remainingPercent": null,
    })];
    let mut seen = std::collections::HashSet::new();
    seen.insert("inherit".to_string());
    if live.ok && live.signed_in {
        for grp in &live.quota_groups {
            let rem = grp
                .buckets
                .first()
                .map(|b| b.remaining_percent)
                .unwrap_or(100.0);
            let avail = rem > 0.0;
            let id = grp.name.trim().to_string();
            if !id.is_empty() && seen.insert(id.clone()) {
                models.push(json!({
                    "id": id,
                    "displayName": format!("{} ({:.0}%)", grp.name, rem.max(0.0)),
                    "available": avail,
                    "remainingPercent": rem,
                }));
            }
        }
    }
    Json(json!({
        "ok": true,
        "connected": live.ok && live.signed_in,
        "models": models,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AntigravityDispatchRequest {
    /// "learn" | "modify"
    mode: String,
    prompt: String,
    #[serde(default)]
    open_files: Vec<String>,
    #[serde(default)]
    model: Option<String>,
    /// "plan" | "execute"（預設 "execute" 相容舊呼叫）
    #[serde(default)]
    phase: Option<String>,
    #[serde(default)]
    current_plan: Option<String>,
}

async fn handle_antigravity_dispatch(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AntigravityDispatchRequest>,
) -> impl IntoResponse {
    let prompt_trimmed = req.prompt.trim();
    if prompt_trimmed.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "請輸入要交辦給 Antigravity 的任務內容" })),
        )
            .into_response();
    }

    // 1. 嚴格檢查本機 Antigravity 官方即時額度（用完直接鎖定，回傳 429）
    let agy_home = state.static_store.antigravity_home();
    let mut quota = compute_gemini_token_quota(&state.repo_root, agy_home.as_deref());
    let live = fetch_agy_live_status(&state.repo_root, false).await;
    if live.ok && live.signed_in && !live.quota_groups.is_empty() {
        apply_live_agy_quota(&mut quota, &live.quota_groups);
    }
    let exhausted = quota.status == "exhausted" || quota.five_hour_remaining_percent <= 0.0;
    if exhausted {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "ok": false,
                "code": "ANTIGRAVITY_QUOTA_EXHAUSTED",
                "error": format!(
                    "Antigravity 額度已用盡（5 小時剩餘 {:.0}%），功能已鎖定，請等待重置後再使用。",
                    quota.five_hour_remaining_percent.max(0.0)
                ),
            })),
        )
            .into_response();
    }

    let phase = req.phase.as_deref().unwrap_or("execute").trim();
    let mode_label = if req.mode == "modify" {
        "【自動修改專案（Vibe Coding / 內部 MCP）】"
    } else {
        "【學習與釐清專案架構（唯讀講解）】"
    };
    let files_ctx = if req.open_files.is_empty() {
        String::new()
    } else {
        format!("\n目前在 nina-sui「程式碼」分頁開啟的檔案：\n- {}\n", req.open_files.join("\n- "))
    };
    let model_label = req
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("inherit");

    // 階段 A（phase == "plan"）：產出結構化 Implementation Plan（明確說明接下來打算做什麼 ＋ 最後如何驗證正確與否）
    if phase.eq_ignore_ascii_case("plan") {
        let mut plan_md = String::new();
        plan_md.push_str("# Implementation Plan（Antigravity 任務規劃）\n\n");
        plan_md.push_str(&format!("- **執行模式**：{mode_label}\n"));
        plan_md.push_str(&format!("- **指定模型**：`{model_label}`\n"));
        if !req.open_files.is_empty() {
            plan_md.push_str(&format!("- **涵蓋檔案**：{}\n", req.open_files.join("、`")));
        }
        plan_md.push_str("\n## 1. 目標與預計執行內容（Proposed Changes）\n");
        plan_md.push_str(&format!("依據您的需求：「{prompt_trimmed}」\n\n"));
        if let Some(prev) = req.current_plan.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            plan_md.push_str("> 已納入上一版 Plan 並依您最新補充意見重新整理。\n\n");
            let _ = prev;
        }
        if req.mode == "modify" {
            plan_md.push_str("1. **讀取與分析目標檔案**：精準定位相關函式、資料結構與相依呼叫點。\n");
            plan_md.push_str("2. **實作程式碼修改**：依需求完成改動，保持既有介面相容並避免引入冗餘碼。\n");
            plan_md.push_str("3. **同步更新測試**：補充或調整對應單元／整合測試涵蓋新行為。\n");
        } else {
            plan_md.push_str("1. **靜態與呼叫鏈追蹤**：逐層解析開啟檔案的進入點、資料流與狀態機。\n");
            plan_md.push_str("2. **架構重點與關鍵行號整理**：以繁體中文標註核心邏輯與潛在邊界條件（唯讀不改檔）。\n");
        }
        plan_md.push_str("\n## 2. 驗證方案（Verification Plan）\n");
        if req.mode == "modify" {
            plan_md.push_str("- **編譯檢查**：執行對應建置指令（如 `cargo check` / `pnpm build`），確認 0 errors、0 warnings。\n");
            plan_md.push_str("- **自動化測試**：執行單元與整合測試（如 `cargo test --workspace`），確認所有既有與新增測試全數通過。\n");
            plan_md.push_str("- **差異審查**：檢查 `git diff` 確認僅修改計畫範圍內檔案，無非預期副作用。\n");
        } else {
            plan_md.push_str("- **程式碼對照驗證**：核對每個流程步驟引用的檔案路徑與行號皆真實存在。\n");
            plan_md.push_str("- **唯讀保證**：驗證 `git status` 無任何檔案被修改。\n");
        }
        return Json(json!({
            "ok": true,
            "phase": "plan_ready",
            "model": model_label,
            "plan": plan_md,
            "reply": "已產出 Antigravity Implementation Plan（包含「預計執行內容」與「驗證方案」）。您可於左側補充意見並點「重新整理 Plan」，確認無誤後點右側「確認並執行 Plan」正式派發給 Antigravity。",
        }))
        .into_response();
    }

    let model_hint = if model_label != "inherit" {
        format!("\n偏好模型：{model_label}")
    } else {
        String::new()
    };
    let confirmed_plan_ctx = req
        .current_plan
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| format!("\n\n已確認之 Implementation Plan（請嚴格依此執行並完成其中的驗證方案）：\n{p}"))
        .unwrap_or_default();
    let full_prompt = format!("{mode_label}{files_ctx}{model_hint}\n\n任務需求：\n{prompt_trimmed}{confirmed_plan_ctx}");

    // 2. 若在 Docker 內：僅於實際派發時檢查並透過 NINA_SUI_HOST_BRIDGE 轉發至宿主机
    if crate::settings::is_running_in_docker() {
        let bridge_url = std::env::var("NINA_SUI_HOST_BRIDGE")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());
        let Some(burl) = bridge_url else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "ok": false,
                    "error": "目前執行於 Docker 容器且未設定 NINA_SUI_HOST_BRIDGE，無法呼叫宿主机 Antigravity。"
                })),
            )
                .into_response();
        };
        let token_path = state.repo_root.join(".nina-sui").join("bridge_token");
        let tok = std::fs::read_to_string(&token_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let Some(tok) = tok else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "ok": false,
                    "error": "尚未在宿主机啟動 nina-sui bridge（請在宿主机終端執行 `./target/release/nina-sui bridge --port 4174` 後重試）。"
                })),
            )
                .into_response();
        };
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let health_ok = client
            .get(format!("{burl}/health"))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);
        if !health_ok {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "ok": false,
                    "error": format!("宿主机 Bridge（{burl}）目前未啟動。請於宿主机執行 `./target/release/nina-sui bridge --port 4174` 後重試。")
                })),
            )
                .into_response();
        }
        // 透過 Bridge 轉發至宿主机執行 agy
        let resp = client
            .post(format!("{burl}/bridge/dispatch"))
            .header("x-nina-bridge-token", tok)
            .json(&json!({
                "prompt": full_prompt,
                "model": req.model,
                "mode": req.mode,
            }))
            .send()
            .await;
        return match resp {
            Ok(r) if r.status().is_success() => {
                let body: Value = r.json().await.unwrap_or_else(|_| json!({ "ok": true }));
                Json(json!({
                    "ok": true,
                    "driver": "host-bridge",
                    "message": body.get("message").and_then(|v| v.as_str()).unwrap_or("已透過宿主机 Bridge 派發任務給 Antigravity，請於右側「Antigravity 即時動態」檢視進度。")
                }))
                .into_response()
            }
            Ok(r) => {
                let st = r.status();
                let txt = r.text().await.unwrap_or_default();
                (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({
                        "ok": false,
                        "error": format!("宿主机 Bridge 回傳 HTTP {st}（若宿主机為舊版 Bridge 請重啟最新編譯之 nina-sui bridge）：{txt}")
                    })),
                )
                    .into_response()
            }
            Err(e) => (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "ok": false, "error": format!("連線宿主机 Bridge 失敗：{e}") })),
            )
                .into_response(),
        };
    }

    // 3. 本機模式：直接以非阻塞背景啟動 `agy` CLI
    let Some(agy_bin) = crate::mcp::find_agy_cli_binary() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": "此主機未安裝 Antigravity CLI（~/.gemini/bin/agy），無法派發本機任務。"
            })),
        )
            .into_response();
    };
    let mut cmd = std::process::Command::new(&agy_bin);
    cmd.current_dir(&state.repo_root).arg(&full_prompt);
    match cmd.spawn() {
        Ok(child) => Json(json!({
            "ok": true,
            "driver": "local-agy",
            "pid": child.id(),
            "message": "已派發任務給本機 Antigravity，請於右側「Antigravity 即時動態」追蹤執行進度。"
        }))
        .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("啟動本機 Antigravity 失敗：{e}") })),
        )
            .into_response(),
    }
}

async fn handle_workspace_modules_get(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::gdrive_sync::load_workspace_modules(&state.repo_root))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateWorkspaceModulesRequest {
    enabled_modules: Vec<String>,
}

async fn handle_workspace_modules_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateWorkspaceModulesRequest>,
) -> impl IntoResponse {
    match crate::gdrive_sync::save_workspace_modules(&state.repo_root, &req.enabled_modules, false) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_google_auth_config_put(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::google_auth::UpdateGoogleAuthConfigRequest>,
) -> impl IntoResponse {
    match crate::google_auth::update_google_auth_config(&state.repo_root, req) {
        Ok(status) => Json(status).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

// ── Unified Encrypted Privacy Vault Handlers ────────────────────────────────

async fn handle_vault_status(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::vault::get_vault_status(&state.repo_root))
}

async fn handle_vault_init(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::vault::VaultInitRequest>,
) -> impl IntoResponse {
    match crate::vault::init_vault(&state.repo_root, req) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_vault_unlock(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::vault::VaultUnlockRequest>,
) -> impl IntoResponse {
    match crate::vault::unlock_vault(&state.repo_root, &req.passphrase) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::UNAUTHORIZED, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_vault_lock(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::vault::lock_vault(&state.repo_root))
}

async fn handle_vault_change_passphrase(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::vault::VaultChangePassphraseRequest>,
) -> impl IntoResponse {
    match crate::vault::change_vault_passphrase(&state.repo_root, req) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_vault_import_local(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match crate::vault::import_local_into_unlocked_vault(&state.repo_root) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_vault_upsert_secret(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::vault::UpsertCustomSecretRequest>,
) -> impl IntoResponse {
    match crate::vault::upsert_custom_secret(&state.repo_root, req) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_vault_delete_secret(
    AxumPath(id): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    match crate::vault::delete_custom_secret(&state.repo_root, &id) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_google_oauth_start(
    State(state): State<Arc<AppState>>,
    body: Option<Json<crate::google_auth::StartGoogleOAuthRequest>>,
) -> impl IntoResponse {
    let req = body.map(|Json(v)| v).unwrap_or_default();
    match crate::google_auth::start_google_oauth_flow(&state.repo_root, req) {
        Ok(resp) => Json(resp).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

#[derive(Deserialize)]
struct GoogleOAuthCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

async fn handle_google_oauth_callback(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GoogleOAuthCallbackQuery>,
) -> impl IntoResponse {
    let render_html = |ok: bool, title: &str, detail: &str| {
        let color = if ok { "#059669" } else { "#dc2626" };
        let html = format!(
            "<!doctype html><html lang=\"zh-Hant\"><head><meta charset=\"utf-8\"/><title>{title}</title>\
             <style>body{{font-family:system-ui,-apple-system,sans-serif;background:#faf7f2;color:#26211d;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;padding:24px;}}\
             .card{{background:#fff;border:1px solid #e6dfd5;border-radius:16px;padding:28px 32px;max-width:480px;box-shadow:0 12px 30px rgba(0,0,0,.06);}}\
             h1{{font-size:20px;margin:0 0 10px;color:{color};}}p{{font-size:14px;line-height:1.6;margin:0 0 18px;color:#57534e;}}\
             a{{display:inline-block;padding:8px 16px;border-radius:10px;background:#a04a2a;color:#fff;text-decoration:none;font-size:13px;font-weight:600;}}</style></head>\
             <body><div class=\"card\"><h1>{title}</h1><p>{detail}</p><a href=\"/\">返回 nina-sui</a></div>\
             <script>try{{if(window.opener){{window.opener.postMessage({{type:'nina-google-auth-updated',ok:{}}},'*');setTimeout(()=>window.close(),1200);}}}}catch(e){{}}</script></body></html>",
            if ok { "true" } else { "false" }
        );
        (
            if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST },
            [(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"))],
            html,
        )
    };

    if let Some(err) = q.error.filter(|s| !s.trim().is_empty()) {
        return render_html(false, "Google 授權已取消或失敗", &format!("Google 回傳錯誤：{err}"));
    }
    let (Some(code), Some(st)) = (q.code, q.state) else {
        return render_html(false, "缺少 OAuth 參數", "缺少授權碼（code）或 state，請重新由 nina-sui 設定發起登入。");
    };

    match crate::google_auth::complete_google_oauth_callback(&state.repo_root, &code, &st).await {
        Ok(status) => {
            let email = status.email.unwrap_or_else(|| "您的 Google 帳號".to_string());
            render_html(
                true,
                "✓ 已成功登入 Google 帳號",
                &format!("已連結 {email}（授權 {} 項官方權限），此視窗將自動關閉並更新 nina-sui。", status.granted_scopes.len()),
            )
        }
        Err(msg) => render_html(false, "完成 Google 登入失敗", &msg),
    }
}

async fn handle_google_auth_logout(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match crate::google_auth::logout_google_account(&state.repo_root).await {
        Ok(status) => Json(status).into_response(),
        Err(msg) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_gdrive_sync_progress() -> impl IntoResponse {
    Json(crate::google_auth::get_drive_sync_progress())
}

async fn handle_mcp_sync_gdrive_restore(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let zdoc_root = state.static_store.zdoc_root();
    match crate::google_auth::run_unified_google_drive_restore(&state.repo_root, &zdoc_root).await {
        Ok(res) => {
            state.static_store.invalidate_cache();
            Json(res).into_response()
        }
        Err(err) => google_auth_error_response(err),
    }
}

// ── Cross-Device nina-sui-wiki & Extensible Wiki-Doc Hub Handlers ──────────

async fn handle_wiki_templates(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::gdrive_sync::build_wiki_templates(&state.repo_root))
}

async fn handle_wiki_sync(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let zdoc_root = state.static_store.zdoc_root();
    match crate::google_auth::run_unified_google_drive_sync(&state.repo_root, &zdoc_root, None)
        .await
    {
        Ok(res) => Json(res).into_response(),
        Err(err) => google_auth_error_response(err),
    }
}

async fn handle_wiki_pull_inbox(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let zdoc_root = state.static_store.zdoc_root();
    match crate::google_auth::run_pull_wiki_inbox_native(&state.repo_root, &zdoc_root).await {
        Ok(res) => {
            state.static_store.invalidate_cache();
            Json(res).into_response()
        }
        Err(err) => google_auth_error_response(err),
    }
}

async fn handle_wiki_gitlab_status(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(crate::wiki_hub::get_gitlab_wiki_status(&state.repo_root))
}

async fn handle_wiki_gitlab_selection(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::wiki_hub::UpdateGitLabWikiSelectionRequest>,
) -> impl IntoResponse {
    match crate::wiki_hub::update_gitlab_wiki_selection(&state.repo_root, req.projects) {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_wiki_gitlab_build(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match crate::wiki_hub::build_gitlab_wiki_docs(&state.repo_root).await {
        Ok(st) => Json(st).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_wiki_gitlab_progress() -> impl IntoResponse {
    Json(crate::wiki_hub::get_gitlab_wiki_progress())
}

async fn handle_wiki_gitlab_doc(
    State(state): State<Arc<AppState>>,
    AxumPath(slug): AxumPath<String>,
) -> impl IntoResponse {
    match crate::wiki_hub::read_gitlab_wiki_project_doc(&state.repo_root, &slug) {
        Ok(content) => Json(json!({ "slug": slug, "content": content })).into_response(),
        Err(msg) => (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response(),
    }
}

// ── Remote Server HeartBeat & Multi-Node Live Activity Handlers ────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteScriptQuery {
    hub_url: Option<String>,
}

async fn handle_live_heartbeat(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<crate::antigravity::RemoteNodeHeartbeatRequest>,
) -> impl IntoResponse {
    let token_hdr = headers
        .get("x-nina-live-token")
        .and_then(|v| v.to_str().ok());
    if !state.live.verify_live_token(token_hdr) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "無效或缺少 X-Nina-Live-Token 權杖" })),
        )
            .into_response();
    }
    let view = state.live.ingest_remote_heartbeat(req);
    Json(view).into_response()
}

async fn handle_live_nodes(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.live.list_remote_nodes())
}

async fn handle_live_remote_script(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RemoteScriptQuery>,
) -> impl IntoResponse {
    let hub = q
        .hub_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:4173");
    Json(state.live.remote_script(hub))
}
