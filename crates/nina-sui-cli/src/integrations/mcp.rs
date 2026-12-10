use chrono::{NaiveDate, Utc};
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tokio::process::Command;

use crate::antigravity::{
    check_google_account_status, discover_antigravity_home, find_agy_cli_oauth_email,
};
use crate::gcal::{
    apply_remote_calendar_sync, build_pending_calendar_sync, ApplyRemoteGCalSyncRequest,
    GCalCategory, GCalEvent, CAT_NINA_BASIC, CAT_NINA_ROUTINE, CAT_NINA_WORK,
};
use crate::gdrive_sync::{build_sync_plan, mark_synced, update_sync_config};
use crate::remote_sources::posix_shell_escape;
use crate::settings::WorkspaceSettings;
use crate::token_quota::compute_gemini_token_quota;

static SYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct SyncFlightGuard;
impl SyncFlightGuard {
    fn try_acquire() -> Option<Self> {
        if SYNC_IN_FLIGHT
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            Some(Self)
        } else {
            None
        }
    }
}
impl Drop for SyncFlightGuard {
    fn drop(&mut self) {
        SYNC_IN_FLIGHT.store(false, Ordering::SeqCst);
    }
}

pub const MCP_SERVER_NAME: &str = "nina-sui";
pub const BRIDGE_PROTOCOL_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyQuotaBucket {
    pub id: String,
    pub name: String,
    pub window: String,
    pub description: String,
    pub remaining_fraction: f64,
    pub remaining_percent: f64,
    pub reset_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyQuotaGroup {
    pub name: String,
    pub description: String,
    pub buckets: Vec<AgyQuotaBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyMcpServerInfo {
    pub name: String,
    pub status: String,
    pub raw: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyLiveStatus {
    pub ok: bool,
    pub signed_in: bool,
    pub driver: String,
    pub account_email: Option<String>,
    pub message: String,
    #[serde(default)]
    pub quota_groups: Vec<AgyQuotaGroup>,
    #[serde(default)]
    pub mcp_servers: Vec<AgyMcpServerInfo>,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpInstallStatus {
    pub installed: bool,
    pub config_path: String,
    pub server_name: String,
    pub command: Option<String>,
    pub agy_cli_path: Option<String>,
    pub one_click_ready: bool,
    #[serde(default)]
    pub bridge_version: u32,
    #[serde(default)]
    pub binary_mtime_secs: Option<u64>,
    #[serde(default)]
    pub bridge_connected: bool,
    #[serde(default)]
    pub mcp_servers: Vec<AgyMcpServerInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpSyncRunResult {
    pub ok: bool,
    pub target: String,
    pub driver: String,
    pub message: String,
    pub output_preview: Option<String>,
    pub conversation_id: Option<String>,
    pub synced_at: String,
}

pub fn resolve_mcp_config_paths() -> io::Result<Vec<PathBuf>> {
    let base = BaseDirs::new().ok_or_else(|| io::Error::other("無法取得家目錄"))?;
    let home = base.home_dir();
    let mut paths = vec![
        home.join(".gemini/config/mcp_config.json"),
        home.join(".gemini/antigravity/mcp_config.json"),
    ];
    if let Ok(agy_env) = std::env::var("ANTIGRAVITY_HOME") {
        let trimmed = agy_env.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed).join("mcp_config.json");
            if !paths.contains(&p) {
                paths.push(p);
            }
        }
    }
    Ok(paths)
}

pub fn resolve_mcp_config_path() -> io::Result<PathBuf> {
    let paths = resolve_mcp_config_paths()?;
    Ok(paths[0].clone())
}

pub fn find_agy_cli_binary() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("ANTIGRAVITY_CLI") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    if let Some(base) = BaseDirs::new() {
        let candidate = base.home_dir().join(".gemini/bin/agy");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let candidate = dir.join("agy");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn has_conversation_service_env() -> bool {
    std::env::var("ANTIGRAVITY_LS_ADDRESS")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .is_some()
        && std::env::var("ANTIGRAVITY_CSRF_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .is_some()
}

static STARTUP_BINARY_MTIME_SECS: OnceLock<Option<u64>> = OnceLock::new();

fn current_binary_mtime_secs() -> Option<u64> {
    *STARTUP_BINARY_MTIME_SECS.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| fs::metadata(p).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
    })
}

pub fn mcp_install_status() -> McpInstallStatus {
    let agy_cli = find_agy_cli_binary();
    let one_click_ready = agy_cli.is_some() || has_conversation_service_env();
    let agy_cli_path = agy_cli.map(|p| p.to_string_lossy().to_string());
    let binary_mtime_secs = current_binary_mtime_secs();

    let Ok(paths) = resolve_mcp_config_paths() else {
        return McpInstallStatus {
            installed: false,
            config_path: "~/.gemini/config/mcp_config.json".to_string(),
            server_name: MCP_SERVER_NAME.to_string(),
            command: None,
            agy_cli_path,
            one_click_ready,
            bridge_version: BRIDGE_PROTOCOL_VERSION,
            binary_mtime_secs,
            bridge_connected: false,
            mcp_servers: Vec::new(),
        };
    };

    for path in &paths {
        if path.is_file() {
            if let Some(entry) = fs::read_to_string(path)
                .ok()
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                .and_then(|v| v.pointer(&format!("/mcpServers/{MCP_SERVER_NAME}")).cloned())
            {
                let cmd = entry
                    .get("command")
                    .and_then(|c| c.as_str())
                    .map(ToString::to_string);
                return McpInstallStatus {
                    installed: true,
                    config_path: path.to_string_lossy().to_string(),
                    server_name: MCP_SERVER_NAME.to_string(),
                    command: cmd,
                    agy_cli_path,
                    one_click_ready,
                    bridge_version: BRIDGE_PROTOCOL_VERSION,
                    binary_mtime_secs,
                    bridge_connected: false,
                    mcp_servers: Vec::new(),
                };
            }
        }
    }

    McpInstallStatus {
        installed: false,
        config_path: paths[0].to_string_lossy().to_string(),
        server_name: MCP_SERVER_NAME.to_string(),
        command: None,
        agy_cli_path,
        one_click_ready,
        bridge_version: BRIDGE_PROTOCOL_VERSION,
        binary_mtime_secs,
        bridge_connected: false,
        mcp_servers: Vec::new(),
    }
}

fn write_mcp_entry_to_file(path: &Path, abs_bin: &Path, abs_repo: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut root: Value = if path.is_file() {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .filter(|v| v.is_object())
            .unwrap_or_else(|| json!({}))
    } else {
        json!({})
    };

    if root.get("mcpServers").and_then(|v| v.as_object()).is_none() {
        root["mcpServers"] = json!({});
    }

    root["mcpServers"][MCP_SERVER_NAME] = json!({
        "command": abs_bin.to_string_lossy(),
        "args": ["mcp", "--repo", abs_repo.to_string_lossy()],
    });

    let formatted = serde_json::to_string_pretty(&root).map_err(io::Error::other)?;
    fs::write(path, formatted)
}

pub fn install_mcp_config(binary_path: &Path, repo_root: &Path) -> io::Result<McpInstallStatus> {
    let abs_bin = if binary_path.is_absolute() {
        binary_path.to_path_buf()
    } else {
        std::env::current_dir()?.join(binary_path)
    };
    let abs_repo = repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf());
    let paths = resolve_mcp_config_paths()?;

    let mut last_err: Option<io::Error> = None;
    let mut wrote_any = false;
    for path in &paths {
        match write_mcp_entry_to_file(path, &abs_bin, &abs_repo) {
            Ok(()) => wrote_any = true,
            Err(e) => last_err = Some(e),
        }
    }
    if !wrote_any {
        return Err(last_err.unwrap_or_else(|| io::Error::other("寫入 mcp_config.json 失敗")));
    }
    Ok(mcp_install_status())
}

pub fn build_one_click_sync_prompt(
    repo_root: &Path,
    target: &str,
    month: Option<&str>,
    groups: Option<&[String]>,
) -> String {
    let zdoc_root = resolve_effective_zdoc_root(repo_root);
    let month_label = month
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());

    match target {
        "calendar" => format!(
            "請立即執行 nina-sui 月曆與 Google Calendar 的雙向同步（月份：{month_label}）：\n\
             1. 呼叫 nina-sui MCP 工具 `nina_calendar_get_pending`（month=\"{month_label}\"）取得待同步每日紀錄、本地新增行程與三個專屬分類（`nina-sui · 基本資訊`、`nina-sui · 固定任務`、`nina-sui · 工作清單`）。\n\
             2. 使用已授權的 Antigravity 官方 `gcalendar` 外掛：\n\
                - 確認上述三個專屬日曆是否存在，不存在則建立之。\n\
                - 將待同步的每日紀錄與本地行程新增／更新至對應日曆（依日期與標題避免重複建立）。\n\
                - 讀取該月份所有可見日曆的行程與目前登入的 Google 帳號 Email。\n\
             3. 呼叫 nina-sui MCP 工具 `nina_calendar_apply_remote` 將帳號 Email、日曆分類、當月行程與已同步日期寫回 nina-sui。\n\
             4. 最後用簡短一句繁體中文回報本次同步結果（上傳筆數與拉取筆數）。"
        ),
        "gdrive" => {
            let plan = build_sync_plan(repo_root, &zdoc_root, groups);
            let group_hint = match groups {
                Some(g) if !g.is_empty() => format!("指定類群：{}", g.join(", ")),
                _ => "全部 zdoc 類群".to_string(),
            };
            let folder_hint = match plan.remote_folder_id.as_deref() {
                Some(id) => format!("資料夾 `{}`（ID: `{id}`）", plan.remote_folder_name),
                None => format!("根目錄下資料夾 `{}`（若不存在請自動建立）", plan.remote_folder_name),
            };
            format!(
                "請立即執行 nina-sui zdoc 完整鏡像同步至 Google Drive（{group_hint}，目標：{folder_hint}）：\n\
                 1. 呼叫 nina-sui MCP 工具 `nina_zdoc_get_pending` 取得本地 zdoc 完整清單。\n\
                 2. 使用已授權的 Antigravity 官方 `gdrive` 外掛，遞迴比對雲端與本地資料夾，補傳缺少或修改的檔案，並將雲端多餘檔案移至垃圾桶（使用 trash，絕不清空垃圾桶）。\n\
                 3. 完成後呼叫 nina-sui MCP 工具 `nina_zdoc_mark_synced` 更新本機檔案指紋與雲端 remoteFolderId。\n\
                 4. 最後用簡短一句繁體中文回報本次上傳、更新與移至垃圾桶的筆數。"
            )
        }
        _ => format!(
            "請立即依序執行 nina-sui 的 Google Calendar 同步（月份：{month_label}）與 zdoc 手動上傳 Google Drive：\n\
             1. 透過 nina-sui MCP `nina_calendar_get_pending` + `gcalendar` + `nina_calendar_apply_remote` 同步月曆。\n\
             2. 透過 nina-sui MCP `nina_zdoc_get_pending` + `gdrive` + `nina_zdoc_mark_synced` 手動上傳待變更 zdoc 檔案（不刪遠端檔案）。\n\
             3. 最後用簡短繁體中文總結兩邊同步結果。"
        ),
    }
}

pub fn build_fast_exec_command_prompt(
    binary_path: &Path,
    repo_root: &Path,
    target: &str,
    month: Option<&str>,
    groups: Option<&[String]>,
) -> String {
    let abs_bin = posix_shell_escape(&binary_path.to_string_lossy());
    let abs_repo = posix_shell_escape(
        &repo_root
            .canonicalize()
            .unwrap_or_else(|_| repo_root.to_path_buf())
            .to_string_lossy(),
    );
    let month_label = month
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());

    // 重要：指令開頭先呼叫裸命令 `gcalendar` / `gdrive`，讓 Antigravity 掛載官方外掛 OAuth Proxy 至該 shell 工作階段
    let shell_cmd = match target {
        "calendar" => format!(
            "gcalendar --version >/dev/null && {abs_bin} mcp exec-gcal --repo {abs_repo} --month {}",
            posix_shell_escape(&month_label)
        ),
        "gdrive" => {
            if let Some(gs) = groups.filter(|g| !g.is_empty()) {
                format!(
                    "gdrive --version >/dev/null && {abs_bin} mcp exec-gdrive --repo {abs_repo} --groups {}",
                    posix_shell_escape(&gs.join(","))
                )
            } else {
                format!(
                    "gdrive --version >/dev/null && {abs_bin} mcp exec-gdrive --repo {abs_repo}"
                )
            }
        }
        "gdrive-restore" => format!(
            "gdrive --version >/dev/null && {abs_bin} mcp exec-gdrive-restore --repo {abs_repo}"
        ),
        "wiki" => format!(
            "gdrive --version >/dev/null && {abs_bin} mcp exec-wiki-sync --repo {abs_repo}"
        ),
        "wiki-pull" => format!(
            "gdrive --version >/dev/null && {abs_bin} mcp exec-wiki-pull-inbox --repo {abs_repo}"
        ),
        _ => format!(
            "gcalendar --version >/dev/null && gdrive --version >/dev/null && {abs_bin} mcp exec-gcal --repo {abs_repo} --month {} && {abs_bin} mcp exec-gdrive --repo {abs_repo}",
            posix_shell_escape(&month_label)
        ),
    };

    format!(
        "不要讀取任何 SKILL.md 或檔案，立刻呼叫 run_command 執行以下單一指令，並原樣回傳輸出：\n\
         {shell_cmd}"
    )
}

fn extract_nina_sync_marker(text: &str) -> Option<String> {
    let marker = "__NINA_SYNC_OK__:";
    let idx = text.find(marker)?;
    let rest = &text[idx + marker.len()..];
    let line = rest
        .lines()
        .next()
        .unwrap_or(rest)
        .trim()
        .trim_end_matches('\r')
        .to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

fn extract_nina_sync_err_marker(text: &str) -> Option<String> {
    let marker = "__NINA_SYNC_ERR__:";
    let idx = text.find(marker)?;
    let rest = &text[idx + marker.len()..];
    let line = rest
        .lines()
        .next()
        .unwrap_or(rest)
        .trim()
        .trim_end_matches('\r')
        .to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

pub fn resolve_effective_antigravity_home(repo_root: &Path) -> Option<PathBuf> {
    let settings = WorkspaceSettings::load_or_default(repo_root, None, None);
    if let Some(p) = settings.resolve_antigravity_home(None) {
        if p.is_dir() {
            return Some(p);
        }
    }
    discover_antigravity_home(None)
}

pub fn resolve_effective_zdoc_root(repo_root: &Path) -> PathBuf {
    let settings = WorkspaceSettings::load_or_default(repo_root, None, None);
    let configured = settings.resolve_zdoc_root(repo_root, None);
    if configured.is_dir() {
        return configured;
    }
    // 當 .nina-sui/settings.json 紀錄 Docker 路徑（例如 /antigravity/zdoc）而在本機 macOS 執行時，
    // 自動對應回本機 ~/.gemini/antigravity/zdoc
    if let Some(agy) = discover_antigravity_home(None) {
        let local_zdoc = agy.join("zdoc");
        if local_zdoc.is_dir() {
            return local_zdoc;
        }
    }
    configured
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GDriveStageManifest {
    #[serde(default)]
    dirty_paths: HashSet<String>,
    #[serde(default)]
    selected_groups: Option<Vec<String>>,
}

fn copy_dir_recursive_for_stage(src: &Path, dst: &Path) -> Result<usize, String> {
    fs::create_dir_all(dst).map_err(|e| format!("建立暫存目錄 {} 失敗：{e}", dst.display()))?;
    let mut copied = 0usize;
    let entries = fs::read_dir(src)
        .map_err(|e| format!("讀取 zdoc 目錄 {} 失敗：{e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let target = dst.join(&name);
        if path.is_dir() {
            copied += copy_dir_recursive_for_stage(&path, &target)?;
        } else if path.is_file() {
            fs::copy(&path, &target)
                .map_err(|e| format!("複製待同步檔案 {} 失敗：{e}", path.display()))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// 在啟動 agy 前，將完整本地 zdoc 目錄樹暫存於工作區 .nina-sui/gdrive_stage（已 gitignore），
/// 並於 gdrive_stage_manifest.json 標記本地實際變更檔案，確保雲端可 100% 完整比對鏡像且不誤判未修改檔
fn stage_full_zdoc_for_gdrive(
    repo_root: &Path,
    groups: Option<&[String]>,
) -> Result<(PathBuf, usize), String> {
    let zdoc_root = resolve_effective_zdoc_root(repo_root);
    if !zdoc_root.is_dir() {
        return Err(format!(
            "本機 zdoc 目錄不存在（{}），已中止同步以保護雲端資料",
            zdoc_root.display()
        ));
    }
    let plan = build_sync_plan(repo_root, &zdoc_root, groups);
    let stage_root = repo_root.join(".nina-sui/gdrive_stage");
    if stage_root.exists() {
        let _ = fs::remove_dir_all(&stage_root);
    }
    fs::create_dir_all(&stage_root).map_err(|e| format!("建立暫存目錄失敗：{e}"))?;

    let selected_set: Option<HashSet<&str>> = groups
        .filter(|g| !g.is_empty())
        .map(|g| g.iter().map(String::as_str).collect());

    let mut dirty_paths = HashSet::new();
    for grp in &plan.groups {
        if let Some(ref set) = selected_set {
            if !set.contains(grp.group_id.as_str()) && !set.contains(grp.name.as_str()) {
                continue;
            }
        }
        for f in &grp.files {
            if f.status != "synced" {
                dirty_paths.insert(f.relative_path.clone());
            }
        }
    }

    let mut staged_count = 0usize;
    let entries = fs::read_dir(&zdoc_root)
        .map_err(|e| format!("讀取 zdoc 根目錄失敗：{e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            let gid = format!("zdoc/{name}");
            if let Some(ref set) = selected_set {
                if !set.contains(gid.as_str()) && !set.contains(name.as_str()) {
                    continue;
                }
            }
            staged_count += copy_dir_recursive_for_stage(&path, &stage_root.join(&name))?;
        } else if path.is_file() {
            if let Some(ref set) = selected_set {
                if !set.contains("zdoc") && !set.contains("(根目錄檔案)") {
                    continue;
                }
            }
            fs::copy(&path, stage_root.join(&name))
                .map_err(|e| format!("複製待同步根目錄檔案 {} 失敗：{e}", name))?;
            staged_count += 1;
        }
    }

    let manifest = GDriveStageManifest {
        dirty_paths,
        selected_groups: groups
            .filter(|g| !g.is_empty())
            .map(|g| g.to_vec()),
    };
    let manifest_path = repo_root.join(".nina-sui/gdrive_stage_manifest.json");
    if let Ok(raw) = serde_json::to_string(&manifest) {
        let _ = fs::write(&manifest_path, raw);
    }

    Ok((stage_root, staged_count))
}

/// 一鍵直接驅動 Antigravity CLI（單輪低延遲 + stream-json 即時回傳，免等尾段 LLM 回覆）
pub async fn run_one_click_mcp_sync(
    repo_root: &Path,
    target: &str,
    month: Option<&str>,
    groups: Option<&[String]>,
) -> McpSyncRunResult {
    let now_iso = Utc::now().to_rfc3339();
    let Some(_flight_guard) = SyncFlightGuard::try_acquire() else {
        return McpSyncRunResult {
            ok: false,
            target: target.to_string(),
            driver: "busy".to_string(),
            message: "已有同步任務正在執行中，請稍候完成後再試".to_string(),
            output_preview: None,
            conversation_id: None,
            synced_at: now_iso,
        };
    };

    // Driver 1：優先使用本機官方 Antigravity CLI（stream-json 偵測 __NINA_SYNC_OK__ 立即回傳）
    if let Some(agy_bin) = find_agy_cli_binary() {
        use tokio::io::{AsyncBufReadExt, BufReader};

        // 若為 Google Drive 同步：先於本機將完整 zdoc 目錄樹暫存至工作區內 .nina-sui/gdrive_stage，
        // 絕不因本地狀態顯示 synced 就跳過，確保一定與 Google Drive 雲端做 100% 鏡像比對
        let mut staged_gdrive_dir: Option<PathBuf> = None;
        if target == "gdrive" || target == "all" {
            match stage_full_zdoc_for_gdrive(repo_root, groups) {
                Ok((stage_dir, _count)) => {
                    staged_gdrive_dir = Some(stage_dir);
                }
                Err(err) => {
                    return McpSyncRunResult {
                        ok: false,
                        target: target.to_string(),
                        driver: "agy-fast".to_string(),
                        message: format!("準備 zdoc 鏡像暫存失敗：{err}"),
                        output_preview: Some(err),
                        conversation_id: None,
                        synced_at: now_iso,
                    };
                }
            }
        }

        let exe = std::env::current_exe().unwrap_or_else(|_| repo_root.join("target/release/nina-sui"));
        let fast_prompt = build_fast_exec_command_prompt(&exe, repo_root, target, month, groups);
        let session_settings = json!({
            "permissions": {
                "allow": [
                    "mcp(nina-sui/*)",
                    "mcp(nina-sui)",
                    "read_file(*)",
                    "command(*)"
                ]
            }
        })
        .to_string();

        let is_drive_target = matches!(
            target,
            "gdrive" | "gdrive-restore" | "wiki" | "wiki-pull" | "all"
        );
        let print_timeout_arg = if is_drive_target { "240s" } else { "55s" };
        let wait_timeout_secs = if is_drive_target { 255 } else { 60 };

        let started = Instant::now();
        let mut cmd = Command::new(&agy_bin);
        cmd.current_dir(repo_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .arg("-p")
            .arg(&fast_prompt)
            .arg("--model")
            .arg("Gemini 4 Carbon (Low)")
            .arg("--disable-slash-commands")
            .arg("--settings")
            .arg(&session_settings)
            .arg("--output-format")
            .arg("stream-json")
            .arg("--print-timeout")
            .arg(print_timeout_arg);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                if let Some(ref dir) = staged_gdrive_dir {
                    let _ = fs::remove_dir_all(dir);
                }
                return McpSyncRunResult {
                    ok: false,
                    target: target.to_string(),
                    driver: "agy-fast".to_string(),
                    message: format!("無法啟動 Antigravity CLI ({}): {err}", agy_bin.display()),
                    output_preview: None,
                    conversation_id: None,
                    synced_at: now_iso,
                };
            }
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            if let Some(ref dir) = staged_gdrive_dir {
                let _ = fs::remove_dir_all(dir);
            }
            return McpSyncRunResult {
                ok: false,
                target: target.to_string(),
                driver: "agy-fast".to_string(),
                message: "無法讀取 Antigravity CLI 輸出串流".to_string(),
                output_preview: None,
                conversation_id: None,
                synced_at: now_iso,
            };
        };

        let mut reader = BufReader::new(stdout).lines();
        let mut final_response: Option<String> = None;
        let mut final_error: Option<String> = None;
        let mut fast_marker_msg: Option<String> = None;
        let mut fast_err_msg: Option<String> = None;

        let stream_future = async {
            while let Ok(Some(line)) = reader.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(ev) = serde_json::from_str::<Value>(trimmed) {
                    if let Some(tool_out) = ev
                        .pointer("/step_update/tool_info/output")
                        .and_then(|v| v.as_str())
                    {
                        if let Some(msg) = extract_nina_sync_marker(tool_out) {
                            fast_marker_msg = Some(msg);
                            break;
                        }
                        if let Some(err) = extract_nina_sync_err_marker(tool_out) {
                            fast_err_msg = Some(err);
                            break;
                        }
                    }
                    if ev.get("event").and_then(|v| v.as_str()) == Some("result") {
                        if let Some(resp) = ev
                            .pointer("/result/response")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.trim().is_empty())
                        {
                            final_response = Some(resp.trim().to_string());
                        }
                        if let Some(err) = ev
                            .pointer("/result/error")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.trim().is_empty())
                        {
                            final_error = Some(err.trim().to_string());
                        }
                        break;
                    }
                } else if let Some(msg) = extract_nina_sync_marker(trimmed) {
                    fast_marker_msg = Some(msg);
                    break;
                } else if let Some(err) = extract_nina_sync_err_marker(trimmed) {
                    fast_err_msg = Some(err);
                    break;
                }
            }
        };

        let timed_out = tokio::time::timeout(Duration::from_secs(wait_timeout_secs), stream_future)
            .await
            .is_err();
        let elapsed_s = started.elapsed().as_secs_f64();

        let cleanup_stage = || {
            if let Some(ref dir) = staged_gdrive_dir {
                let _ = fs::remove_dir_all(dir);
            }
            let _ = fs::remove_file(repo_root.join(".nina-sui/gdrive_stage_manifest.json"));
        };

        // 若 gdrive 同步有成功比對或上傳檔案，於本機以真實 zdoc_root 寫入正確檔案指紋並清除已刪檔案紀錄
        let finalize_gdrive_marks = || {
            if target == "gdrive" || target == "all" {
                let synced_marker = repo_root.join(".nina-sui/gdrive_last_uploaded.json");
                if let Ok(raw) = fs::read_to_string(&synced_marker) {
                    if let Ok(paths) = serde_json::from_str::<Vec<String>>(&raw) {
                        let host_zdoc = resolve_effective_zdoc_root(repo_root);
                        let _ = mark_synced(repo_root, &host_zdoc, groups, Some(&paths));
                    }
                    let _ = fs::remove_file(&synced_marker);
                }
            }
            cleanup_stage();
        };

        if let Some(msg) = fast_marker_msg {
            // 同步已完成並寫入本機檔案，立即結束 agy 子行程省下 10~15 秒尾段 LLM 總結耗時
            let _ = child.kill().await;
            let _ = child.wait().await;
            finalize_gdrive_marks();
            return McpSyncRunResult {
                ok: true,
                target: target.to_string(),
                driver: "agy-fast".to_string(),
                message: format!("{msg}（總耗時 {elapsed_s:.1}s）"),
                output_preview: Some(msg),
                conversation_id: None,
                synced_at: Utc::now().to_rfc3339(),
            };
        }

        if let Some(err_msg) = fast_err_msg {
            let _ = child.kill().await;
            let _ = child.wait().await;
            finalize_gdrive_marks();
            return McpSyncRunResult {
                ok: false,
                target: target.to_string(),
                driver: "agy-fast".to_string(),
                message: err_msg.clone(),
                output_preview: Some(err_msg),
                conversation_id: None,
                synced_at: now_iso,
            };
        }

        if timed_out {
            let _ = child.kill().await;
            let _ = child.wait().await;
            finalize_gdrive_marks();
            return McpSyncRunResult {
                ok: false,
                target: target.to_string(),
                driver: "agy-fast".to_string(),
                message: format!(
                    "同步逾時（超過 {wait_timeout_secs} 秒），請確認網路與 Google 外掛授權後再試"
                ),
                output_preview: None,
                conversation_id: None,
                synced_at: now_iso,
            };
        }

        let status = child.wait().await.ok();
        let ok = status.map(|s| s.success()).unwrap_or(false) && final_error.is_none();
        if ok {
            finalize_gdrive_marks();
            let raw = final_response.unwrap_or_else(|| "已完成一鍵同步".to_string());
            let clean = extract_nina_sync_marker(&raw).unwrap_or(raw);
            return McpSyncRunResult {
                ok: true,
                target: target.to_string(),
                driver: "agy-fast".to_string(),
                message: format!("{clean}（總耗時 {elapsed_s:.1}s）"),
                output_preview: Some(clean),
                conversation_id: None,
                synced_at: Utc::now().to_rfc3339(),
            };
        } else {
            finalize_gdrive_marks();
            let err_msg = final_error
                .or(final_response)
                .unwrap_or_else(|| "請確認 Antigravity 與官方外掛已登入授權".to_string());
            return McpSyncRunResult {
                ok: false,
                target: target.to_string(),
                driver: "agy-fast".to_string(),
                message: format!("Antigravity MCP 同步未完成：{err_msg}"),
                output_preview: Some(err_msg),
                conversation_id: None,
                synced_at: now_iso,
            };
        }
    }

    let prompt = build_one_click_sync_prompt(repo_root, target, month, groups);

    // Driver 2：備援使用 Antigravity 本地 ConversationService HTTP API
    if let (Ok(ls_addr), Ok(csrf)) = (
        std::env::var("ANTIGRAVITY_LS_ADDRESS"),
        std::env::var("ANTIGRAVITY_CSRF_TOKEN"),
    ) {
        let ls_addr = ls_addr.trim();
        let csrf = csrf.trim();
        if !ls_addr.is_empty() && !csrf.is_empty() {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build();
            if let Ok(client) = client {
                let mut body = json!({
                    "title": format!("nina-sui 一鍵同步 ({target})"),
                    "model": "flash",
                    "tags": ["nina-sui-sync"],
                    "prompt": [{ "text": prompt }]
                });
                if let Ok(pid) = std::env::var("ANTIGRAVITY_PROJECT_ID") {
                    if !pid.trim().is_empty() {
                        body["projectId"] = json!(pid.trim());
                    }
                }
                let url = format!(
                    "http://{ls_addr}/product.v1.ConversationService/CreateConversation"
                );
                match client
                    .post(&url)
                    .header("Content-Type", "application/json")
                    .header("Connect-Protocol-Version", "1")
                    .header("x-antigravity-csrf-token", csrf)
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        let conv_id = resp
                            .json::<Value>()
                            .await
                            .ok()
                            .and_then(|v| {
                                v.pointer("/conversation/id")
                                    .and_then(|x| x.as_str())
                                    .map(ToString::to_string)
                            });
                        return McpSyncRunResult {
                            ok: true,
                            target: target.to_string(),
                            driver: "conversation-service".to_string(),
                            message: "已一鍵觸發 Antigravity MCP 任務執行同步，請稍候數秒自動更新"
                                .to_string(),
                            output_preview: None,
                            conversation_id: conv_id,
                            synced_at: Utc::now().to_rfc3339(),
                        };
                    }
                    Ok(resp) => {
                        return McpSyncRunResult {
                            ok: false,
                            target: target.to_string(),
                            driver: "conversation-service".to_string(),
                            message: format!(
                                "Antigravity ConversationService 回傳 HTTP {}",
                                resp.status()
                            ),
                            output_preview: None,
                            conversation_id: None,
                            synced_at: now_iso,
                        };
                    }
                    Err(err) => {
                        return McpSyncRunResult {
                            ok: false,
                            target: target.to_string(),
                            driver: "conversation-service".to_string(),
                            message: format!("連線 Antigravity ConversationService 失敗：{err}"),
                            output_preview: None,
                            conversation_id: None,
                            synced_at: now_iso,
                        };
                    }
                }
            }
        }
    }

    // Driver 3：若在 Docker 容器內執行，透過共用 .nina-sui/bridge_token 轉發至宿主機 `nina-sui bridge`
    if let Ok(bridge_url) = std::env::var("NINA_SUI_HOST_BRIDGE") {
        let bridge_url = bridge_url.trim().trim_end_matches('/');
        if !bridge_url.is_empty() {
            let token_path = bridge_token_path(repo_root);
            let token = fs::read_to_string(&token_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            if let Some(tok) = token {
                if let Ok(client) = reqwest::Client::builder()
                    .timeout(Duration::from_secs(205))
                    .build()
                {
                    let endpoint = format!("{bridge_url}/bridge/mcp-sync");
                    let payload = json!({
                        "target": target,
                        "month": month,
                        "groups": groups,
                    });
                    match client
                        .post(&endpoint)
                        .header("x-nina-bridge-token", tok)
                        .json(&payload)
                        .send()
                        .await
                    {
                        Ok(resp) => {
                            if let Ok(parsed) = resp.json::<McpSyncRunResult>().await {
                                return parsed;
                            }
                        }
                        Err(err) => {
                            return McpSyncRunResult {
                                ok: false,
                                target: target.to_string(),
                                driver: "host-bridge".to_string(),
                                message: format!(
                                    "目前以 Docker 模式運行，但無法連上本機 MCP Bridge（{bridge_url}）：{err}。請在 Mac 終端機執行 `./target/release/nina-sui bridge`，或改在本機直接執行 `./target/release/nina-sui serve --port 4173`。"
                                ),
                                output_preview: None,
                                conversation_id: None,
                                synced_at: now_iso,
                            };
                        }
                    }
                }
            } else {
                return McpSyncRunResult {
                    ok: false,
                    target: target.to_string(),
                    driver: "host-bridge".to_string(),
                    message: "目前偵測到 Docker 容器環境：容器內無法直接執行 macOS 的 ~/.gemini/bin/agy。請在 Mac 終端機執行 `./target/release/nina-sui bridge` 開啟本機橋接，或停止 Docker 改在本機執行 `./target/release/nina-sui serve --port 4173`。".to_string(),
                    output_preview: None,
                    conversation_id: None,
                    synced_at: now_iso,
                };
            }
        }
    }

    McpSyncRunResult {
        ok: false,
        target: target.to_string(),
        driver: "unavailable".to_string(),
        message: "本機尚未偵測到 Antigravity CLI（~/.gemini/bin/agy）。若正在使用 Docker 容器，請在 Mac 終端機啟動 `./target/release/nina-sui bridge`，或改以本機模式執行 `./target/release/nina-sui serve --port 4173`。".to_string(),
        output_preview: None,
        conversation_id: None,
        synced_at: now_iso,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyAskResult {
    pub ok: bool,
    pub driver: String,
    pub model: String,
    pub response: String,
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub error: Option<String>,
}

static AGY_LIVE_CACHE: OnceLock<tokio::sync::RwLock<Option<(Instant, AgyLiveStatus)>>> =
    OnceLock::new();

fn agy_cli_disabled() -> bool {
    if cfg!(test) {
        return true;
    }
    matches!(
        std::env::var("NINA_SUI_DISABLE_AGY")
            .ok()
            .as_deref()
            .map(str::trim),
        Some("1" | "true" | "TRUE" | "yes")
    )
}

/// 解析官方 `agy usage --json` 輸出；若尚未登入回傳 `Err("NOT_SIGNED_IN")`
pub fn parse_agy_usage_json(raw: &str) -> Result<Vec<AgyQuotaGroup>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Antigravity CLI usage 未回傳資料".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("please sign in")
        || lower.contains("not signed in")
        || lower.contains("unauthenticated")
    {
        return Err("NOT_SIGNED_IN".to_string());
    }

    let json_slice = match trimmed.find('{') {
        Some(idx) => &trimmed[idx..],
        None => return Err(format!("無法解析 agy usage JSON：{}", trimmed.lines().next().unwrap_or(trimmed))),
    };
    let val: Value = serde_json::from_str(json_slice)
        .map_err(|e| format!("解析 agy usage JSON 失敗：{e}"))?;

    if let Some(err_str) = val
        .get("error")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        if err_str.to_ascii_lowercase().contains("sign in") {
            return Err("NOT_SIGNED_IN".to_string());
        }
        return Err(err_str.trim().to_string());
    }

    let groups_arr = val
        .pointer("/command/data/groups")
        .or_else(|| val.pointer("/data/groups"))
        .or_else(|| val.get("groups"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| "agy usage JSON 缺少 command.data.groups".to_string())?;

    let mut groups = Vec::new();
    for g in groups_arr {
        let name = g
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Models")
            .trim()
            .to_string();
        let description = g
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let mut buckets = Vec::new();
        if let Some(b_arr) = g.get("buckets").and_then(|v| v.as_array()) {
            for b in b_arr {
                let id = b
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let b_name = b
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&id)
                    .trim()
                    .to_string();
                let window = b
                    .get("window")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let b_desc = b
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let remaining_fraction = b
                    .get("remaining_fraction")
                    .or_else(|| b.get("remainingFraction"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                let remaining_percent = (remaining_fraction * 1000.0).round() / 10.0;
                let reset_time = b
                    .get("reset_time")
                    .or_else(|| b.get("resetTime"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.starts_with("1970-01-01"))
                    .map(ToString::to_string);
                buckets.push(AgyQuotaBucket {
                    id,
                    name: b_name,
                    window,
                    description: b_desc,
                    remaining_fraction,
                    remaining_percent,
                    reset_time,
                });
            }
        }
        groups.push(AgyQuotaGroup {
            name,
            description,
            buckets,
        });
    }

    Ok(groups)
}

/// 解析 `agy mcp list` 輸出為 MCP Server 清單
pub fn parse_agy_mcp_list(raw: &str) -> Vec<AgyMcpServerInfo> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    if let Some(start) = trimmed.find(['{', '[']) {
        if let Ok(val) = serde_json::from_str::<Value>(&trimmed[start..]) {
            let mut out = Vec::new();
            if let Some(obj) = val.get("mcpServers").and_then(|v| v.as_object()) {
                for (name, cfg) in obj {
                    let status = cfg
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("configured")
                        .to_string();
                    out.push(AgyMcpServerInfo {
                        name: name.clone(),
                        status,
                        raw: cfg.to_string(),
                    });
                }
                return out;
            }
            if let Some(arr) = val
                .as_array()
                .or_else(|| val.get("servers").and_then(|v| v.as_array()))
            {
                for item in arr {
                    if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                        let status = item
                            .get("status")
                            .and_then(|v| v.as_str())
                            .unwrap_or("configured")
                            .to_string();
                        out.push(AgyMcpServerInfo {
                            name: name.to_string(),
                            status,
                            raw: item.to_string(),
                        });
                    }
                }
                if !out.is_empty() {
                    return out;
                }
            }
        }
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in trimmed.lines() {
        let l = line.trim();
        if l.is_empty()
            || l.starts_with("---")
            || l.starts_with("===")
            || l.to_ascii_lowercase().starts_with("name ")
            || l.to_ascii_lowercase().starts_with("configured mcp")
            || l.to_ascii_lowercase().starts_with("no mcp")
        {
            continue;
        }
        let cleaned = l.trim_start_matches(['-', '*', '•', ' ']);
        let (name, status) = if let Some((left, right)) = cleaned.split_once(':') {
            (left.trim().to_string(), right.trim().to_string())
        } else {
            let mut parts = cleaned.split_whitespace();
            let first = parts.next().unwrap_or("").to_string();
            let rest = parts.collect::<Vec<_>>().join(" ");
            (
                first,
                if rest.is_empty() {
                    "configured".to_string()
                } else {
                    rest
                },
            )
        };
        if !name.is_empty() && seen.insert(name.clone()) {
            out.push(AgyMcpServerInfo {
                name,
                status,
                raw: l.to_string(),
            });
        }
    }
    out
}

static AGY_LIVE_REFRESHING: AtomicBool = AtomicBool::new(false);

/// 即時查詢 Antigravity 真實登入狀態、官方模型配額（Five Hour / Weekly Limit Remaining）與 MCP Server 清單
/// 採用 Stale-While-Revalidate (SWR) ＋ Singleflight：有快取時 0ms 立即回傳、過期改由背景非同步更新，消除刷新畫面延遲
pub async fn fetch_agy_live_status(repo_root: &Path, force_refresh: bool) -> AgyLiveStatus {
    let now_iso = Utc::now().to_rfc3339();
    if agy_cli_disabled() {
        return AgyLiveStatus {
            ok: false,
            signed_in: false,
            driver: "disabled".to_string(),
            account_email: None,
            message: "目前環境停用 Antigravity CLI 探測".to_string(),
            quota_groups: Vec::new(),
            mcp_servers: Vec::new(),
            checked_at: now_iso,
        };
    }

    let cache = AGY_LIVE_CACHE.get_or_init(|| tokio::sync::RwLock::new(None));
    if !force_refresh {
        if let Some((ts, cached)) = cache.read().await.as_ref() {
            let result = cached.clone();
            if ts.elapsed() >= Duration::from_secs(30) {
                // SWR：立即回傳舊快取，背景單一請求非同步刷新（Singleflight 避免併發重複啟動 agy）
                if AGY_LIVE_REFRESHING
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    let root_bg = repo_root.to_path_buf();
                    tokio::spawn(async move {
                        let fresh = fetch_agy_live_status_uncached(&root_bg, false).await;
                        let c = AGY_LIVE_CACHE.get_or_init(|| tokio::sync::RwLock::new(None));
                        *c.write().await = Some((Instant::now(), fresh));
                        AGY_LIVE_REFRESHING.store(false, Ordering::SeqCst);
                    });
                }
            }
            return result;
        }
    }

    let fresh = fetch_agy_live_status_uncached(repo_root, force_refresh).await;
    if fresh.ok || cache.read().await.is_none() {
        *cache.write().await = Some((Instant::now(), fresh.clone()));
    }
    fresh
}

async fn fetch_agy_live_status_uncached(repo_root: &Path, force_refresh: bool) -> AgyLiveStatus {
    let now_iso = Utc::now().to_rfc3339();

    // Driver 1: 本機直接執行 ~/.gemini/bin/agy usage --json 與 agy mcp list
    if let Some(agy_bin) = find_agy_cli_binary() {
        let usage_fut = async {
            let mut cmd = Command::new(&agy_bin);
            cmd.current_dir(repo_root)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .args(["usage", "--json"]);
            tokio::time::timeout(Duration::from_secs(18), cmd.output()).await
        };

        let mcp_fut = async {
            let mut cmd = Command::new(&agy_bin);
            cmd.current_dir(repo_root)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .args(["mcp", "list"]);
            tokio::time::timeout(Duration::from_secs(10), cmd.output()).await
        };

        let (usage_res, mcp_res) = tokio::join!(usage_fut, mcp_fut);

        let mcp_servers = match mcp_res {
            Ok(Ok(out)) => {
                let combined = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                parse_agy_mcp_list(&combined)
            }
            _ => Vec::new(),
        };

        let agy_home = resolve_effective_antigravity_home(repo_root);
        // 帳號 Email 精準優先序：
        // 1. 剛執行完 `agy usage --json` 所寫出的最新 OAuth 驗證紀錄（~/.gemini/antigravity-cli/cli.log）
        // 2. check_google_account_status（已排除內建 Chrome 瀏覽器 Profile）
        // 3. .nina-sui/gcal_store.json 中由官方 gcalendar 外掛回寫的 syncedAccount
        let gcal_synced_email = fs::read_to_string(repo_root.join(".nina-sui/gcal_store.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| {
                v.get("syncedAccount")
                    .and_then(|s| s.as_str())
                    .map(str::trim)
                    .filter(|s| s.contains('@') && !s.is_empty())
                    .map(ToString::to_string)
            });
        let resolved_email = find_agy_cli_oauth_email(agy_home.as_deref())
            .or_else(|| check_google_account_status(agy_home.as_deref(), false).account_email)
            .or(gcal_synced_email);

        let live = match usage_res {
            Ok(Ok(out)) => {
                let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                let combined = if stdout.trim().is_empty() {
                    stderr.clone()
                } else if stderr.trim().is_empty() {
                    stdout.clone()
                } else {
                    format!("{stdout}\n{stderr}")
                };
                match parse_agy_usage_json(&combined) {
                    Ok(groups) => AgyLiveStatus {
                        ok: true,
                        signed_in: true,
                        driver: "antigravity-agy".to_string(),
                        account_email: resolved_email,
                        message: "已即時連線 Antigravity，成功取得官方模型 5 小時 / 每週配額"
                            .to_string(),
                        quota_groups: groups,
                        mcp_servers,
                        checked_at: Utc::now().to_rfc3339(),
                    },
                    Err(err) if err == "NOT_SIGNED_IN" => AgyLiveStatus {
                        ok: true,
                        signed_in: false,
                        driver: "antigravity-agy".to_string(),
                        account_email: None,
                        message: "Antigravity 尚未登入 Google 帳號，請先在 Antigravity 完成登入"
                            .to_string(),
                        quota_groups: Vec::new(),
                        mcp_servers,
                        checked_at: Utc::now().to_rfc3339(),
                    },
                    Err(err) => AgyLiveStatus {
                        ok: false,
                        signed_in: false,
                        driver: "antigravity-agy".to_string(),
                        account_email: resolved_email,
                        message: format!("無法取得 Antigravity 即時狀態：{err}"),
                        quota_groups: Vec::new(),
                        mcp_servers,
                        checked_at: Utc::now().to_rfc3339(),
                    },
                }
            }
            Ok(Err(err)) => AgyLiveStatus {
                ok: false,
                signed_in: false,
                driver: "antigravity-agy".to_string(),
                account_email: resolved_email,
                message: format!("執行 agy usage 失敗：{err}"),
                quota_groups: Vec::new(),
                mcp_servers,
                checked_at: Utc::now().to_rfc3339(),
            },
            Err(_) => AgyLiveStatus {
                ok: false,
                signed_in: false,
                driver: "antigravity-agy".to_string(),
                account_email: resolved_email,
                message: "查詢 Antigravity 即時配額逾時（超過 18 秒）".to_string(),
                quota_groups: Vec::new(),
                mcp_servers,
                checked_at: Utc::now().to_rfc3339(),
            },
        };

        return live;
    }

    // Driver 2: Docker 容器透過宿主機 Host Bridge 查詢即時狀態
    if let Ok(bridge_url) = std::env::var("NINA_SUI_HOST_BRIDGE") {
        let bridge_url = bridge_url.trim().trim_end_matches('/');
        if !bridge_url.is_empty() {
            let token_path = bridge_token_path(repo_root);
            let token = fs::read_to_string(&token_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            if let Some(tok) = token {
                if let Ok(client) = reqwest::Client::builder()
                    .timeout(Duration::from_secs(22))
                    .build()
                {
                    let endpoint = if force_refresh {
                        format!("{bridge_url}/bridge/agy-status?force=1")
                    } else {
                        format!("{bridge_url}/bridge/agy-status")
                    };
                    match client
                        .get(&endpoint)
                        .header("x-nina-bridge-token", tok)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            if let Ok(mut parsed) = resp.json::<AgyLiveStatus>().await {
                                parsed.driver = "host-bridge".to_string();
                                return parsed;
                            }
                        }
                        Ok(resp) if resp.status() == reqwest::StatusCode::NOT_FOUND => {
                            return AgyLiveStatus {
                                ok: false,
                                signed_in: false,
                                driver: "host-bridge".to_string(),
                                account_email: None,
                                message: "本機 MCP Bridge 為舊版本（缺少 /bridge/agy-status），請在 Mac 執行 `just bridge-install` 更新重啟".to_string(),
                                quota_groups: Vec::new(),
                                mcp_servers: Vec::new(),
                                checked_at: now_iso,
                            };
                        }
                        Ok(resp) => {
                            return AgyLiveStatus {
                                ok: false,
                                signed_in: false,
                                driver: "host-bridge".to_string(),
                                account_email: None,
                                message: format!(
                                    "本機 MCP Bridge 回傳 HTTP {}",
                                    resp.status()
                                ),
                                quota_groups: Vec::new(),
                                mcp_servers: Vec::new(),
                                checked_at: now_iso,
                            };
                        }
                        Err(err) => {
                            return AgyLiveStatus {
                                ok: false,
                                signed_in: false,
                                driver: "host-bridge".to_string(),
                                account_email: None,
                                message: format!(
                                    "無法連上本機 Antigravity Bridge（{bridge_url}）：{err}。請在 Mac 執行 `just bridge-install`"
                                ),
                                quota_groups: Vec::new(),
                                mcp_servers: Vec::new(),
                                checked_at: now_iso,
                            };
                        }
                    }
                }
            }
            return AgyLiveStatus {
                ok: false,
                signed_in: false,
                driver: "host-bridge".to_string(),
                account_email: None,
                message: "Docker 模式下尚未啟動本機 Bridge，請在 Mac 執行 `just bridge-install`"
                    .to_string(),
                quota_groups: Vec::new(),
                mcp_servers: Vec::new(),
                checked_at: now_iso,
            };
        }
    }

    AgyLiveStatus {
        ok: false,
        signed_in: false,
        driver: "unavailable".to_string(),
        account_email: None,
        message: "未偵測到 Antigravity CLI（~/.gemini/bin/agy）或本機 Bridge".to_string(),
        quota_groups: Vec::new(),
        mcp_servers: Vec::new(),
        checked_at: now_iso,
    }
}

/// 透過本機 Antigravity CLI (`~/.gemini/bin/agy`) 或 Docker Host Bridge 直接向 Antigravity 的真實 Gemini 提問（支援多輪 conversationId 與 MCP 工具調用）
pub async fn ask_antigravity_gemini(
    repo_root: &Path,
    prompt: &str,
    model: Option<&str>,
    conversation_id: Option<&str>,
    enable_mcp: bool,
) -> AgyAskResult {
    use tokio::io::{AsyncBufReadExt, BufReader};

    let chosen_model = model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Gemini 4 Carbon (Low)")
        .to_string();
    let conv_id_arg = conversation_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if agy_cli_disabled() {
        return AgyAskResult {
            ok: false,
            driver: "disabled".to_string(),
            model: chosen_model,
            response: String::new(),
            conversation_id: conv_id_arg,
            error: Some("目前環境停用 Antigravity CLI".to_string()),
        };
    }

    // Driver 1: 直接在本機呼叫 ~/.gemini/bin/agy
    if let Some(agy_bin) = find_agy_cli_binary() {
        let mut cmd = Command::new(&agy_bin);
        cmd.current_dir(repo_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .arg("-p")
            .arg(prompt)
            .arg("--model")
            .arg(&chosen_model)
            .arg("--disable-slash-commands")
            .arg("--output-format")
            .arg("stream-json")
            .arg("--print-timeout")
            .arg(if enable_mcp { "120s" } else { "90s" });

        if let Some(ref cid) = conv_id_arg {
            cmd.arg("--conversation").arg(cid);
        }

        if enable_mcp {
            let session_settings = json!({
                "permissions": {
                    "allow": [
                        "mcp(*)",
                        "mcp(nina-sui/*)",
                        "mcp(nina-sui)",
                        "read_file(*)"
                    ]
                }
            })
            .to_string();
            cmd.arg("--settings").arg(session_settings);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                return AgyAskResult {
                    ok: false,
                    driver: "antigravity-agy".to_string(),
                    model: chosen_model,
                    response: String::new(),
                    conversation_id: conv_id_arg,
                    error: Some(format!("無法啟動 Antigravity CLI ({}): {err}", agy_bin.display())),
                };
            }
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            return AgyAskResult {
                ok: false,
                driver: "antigravity-agy".to_string(),
                model: chosen_model,
                response: String::new(),
                conversation_id: conv_id_arg,
                error: Some("無法讀取 Antigravity CLI 輸出串流".to_string()),
            };
        };

        let mut reader = BufReader::new(stdout).lines();
        let mut final_response: Option<String> = None;
        let mut final_error: Option<String> = None;
        let mut out_conversation_id: Option<String> = conv_id_arg.clone();
        let mut fallback_lines: Vec<String> = Vec::new();

        let stream_future = async {
            while let Ok(Some(line)) = reader.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(ev) = serde_json::from_str::<Value>(trimmed) {
                    if let Some(cid) = ev
                        .get("conversation_id")
                        .or_else(|| ev.pointer("/result/conversation_id"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                    {
                        out_conversation_id = Some(cid.trim().to_string());
                    }
                    if ev.get("event").and_then(|v| v.as_str()) == Some("result") {
                        if let Some(resp) = ev
                            .pointer("/result/response")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.trim().is_empty())
                        {
                            final_response = Some(resp.trim().to_string());
                        }
                        if let Some(err) = ev
                            .pointer("/result/error")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.trim().is_empty())
                        {
                            final_error = Some(err.trim().to_string());
                        }
                        break;
                    }
                    if let Some(delta) = ev
                        .pointer("/step_update/planner_response/response")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                    {
                        final_response = Some(delta.trim().to_string());
                    }
                } else {
                    fallback_lines.push(trimmed.to_string());
                }
            }
        };

        let wait_secs = if enable_mcp { 125 } else { 95 };
        let timed_out = tokio::time::timeout(Duration::from_secs(wait_secs), stream_future)
            .await
            .is_err();

        if timed_out {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return AgyAskResult {
                ok: false,
                driver: "antigravity-agy".to_string(),
                model: chosen_model,
                response: String::new(),
                conversation_id: out_conversation_id,
                error: Some(format!("Antigravity Gemini 回應逾時（超過 {wait_secs} 秒）")),
            };
        }

        let _ = child.wait().await;

        if let Some(resp) = final_response {
            return AgyAskResult {
                ok: true,
                driver: "antigravity-agy".to_string(),
                model: chosen_model,
                response: resp,
                conversation_id: out_conversation_id,
                error: None,
            };
        }
        if let Some(err) = final_error {
            return AgyAskResult {
                ok: false,
                driver: "antigravity-agy".to_string(),
                model: chosen_model,
                response: String::new(),
                conversation_id: out_conversation_id,
                error: Some(err),
            };
        }
        if !fallback_lines.is_empty() {
            return AgyAskResult {
                ok: true,
                driver: "antigravity-agy".to_string(),
                model: chosen_model,
                response: fallback_lines.join("\n"),
                conversation_id: out_conversation_id,
                error: None,
            };
        }
        return AgyAskResult {
            ok: false,
            driver: "antigravity-agy".to_string(),
            model: chosen_model,
            response: String::new(),
            conversation_id: out_conversation_id,
            error: Some("Antigravity CLI 未回傳有效回覆內容".to_string()),
        };
    }

    // Driver 2: Docker 容器內透過宿主機 Bridge 呼叫本機 Antigravity CLI
    if let Ok(bridge_url) = std::env::var("NINA_SUI_HOST_BRIDGE") {
        let bridge_url = bridge_url.trim().trim_end_matches('/');
        if !bridge_url.is_empty() {
            let token_path = bridge_token_path(repo_root);
            let token = fs::read_to_string(&token_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            if let Some(tok) = token {
                if let Ok(client) = reqwest::Client::builder()
                    .timeout(Duration::from_secs(if enable_mcp { 135 } else { 105 }))
                    .build()
                {
                    let endpoint = format!("{bridge_url}/bridge/agy-ask");
                    let payload = json!({
                        "prompt": prompt,
                        "model": chosen_model,
                        "conversationId": conv_id_arg,
                        "enableMcp": enable_mcp,
                    });
                    match client
                        .post(&endpoint)
                        .header("x-nina-bridge-token", tok)
                        .json(&payload)
                        .send()
                        .await
                    {
                        Ok(resp) => {
                            if let Ok(parsed) = resp.json::<AgyAskResult>().await {
                                return parsed;
                            }
                            return AgyAskResult {
                                ok: false,
                                driver: "host-bridge".to_string(),
                                model: chosen_model,
                                response: String::new(),
                                conversation_id: conv_id_arg,
                                error: Some(
                                    "本機 Bridge 版本較舊（尚無 /bridge/agy-ask），請在 Mac 執行 `just bridge-install` 更新重啟"
                                        .to_string(),
                                ),
                            };
                        }
                        Err(err) => {
                            return AgyAskResult {
                                ok: false,
                                driver: "host-bridge".to_string(),
                                model: chosen_model,
                                response: String::new(),
                                conversation_id: conv_id_arg,
                                error: Some(format!(
                                    "無法連上本機 Antigravity Bridge（{bridge_url}）：{err}。請在 Mac 執行 `just bridge-install`"
                                )),
                            };
                        }
                    }
                }
            }
            return AgyAskResult {
                ok: false,
                driver: "host-bridge".to_string(),
                model: chosen_model,
                response: String::new(),
                conversation_id: conv_id_arg,
                error: Some(
                    "Docker 模式下需先在 Mac 終端機執行 `just bridge-install` 才能直連 Antigravity Gemini"
                        .to_string(),
                ),
            };
        }
    }

    AgyAskResult {
        ok: false,
        driver: "unavailable".to_string(),
        model: chosen_model,
        response: String::new(),
        conversation_id: conv_id_arg,
        error: Some("未偵測到 Antigravity CLI（~/.gemini/bin/agy）或本機 Bridge".to_string()),
    }
}

pub fn bridge_token_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("bridge_token")
}

pub fn load_or_create_bridge_token(repo_root: &Path) -> io::Result<String> {
    let path = bridge_token_path(repo_root);
    if path.is_file() {
        if let Ok(existing) = fs::read_to_string(&path) {
            let trimmed = existing.trim();
            if trimmed.len() >= 16 {
                return Ok(trimmed.to_string());
            }
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut parts = String::new();
    for i in 0..4u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u64(Utc::now().timestamp_nanos_opt().unwrap_or(0) as u64);
        h.write_u32(std::process::id());
        parts.push_str(&format!("{:016x}", h.finish()));
    }
    fs::write(&path, &parts)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(parts)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeSyncRequest {
    target: String,
    #[serde(default)]
    month: Option<String>,
    #[serde(default)]
    groups: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeAgyAskRequest {
    prompt: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    conversation_id: Option<String>,
    #[serde(default)]
    enable_mcp: bool,
}

#[derive(Debug, Deserialize)]
struct BridgeAgyStatusQuery {
    #[serde(default)]
    force: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleSlidesReportRequest {
    pub mode: String,
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub target_slides_url: Option<String>,
    #[serde(default)]
    pub extra_instruction: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleSlidesReportResult {
    pub ok: bool,
    pub mode: String,
    pub presentation_id: Option<String>,
    pub presentation_url: Option<String>,
    pub title: String,
    pub message: String,
    pub output_preview: Option<String>,
    pub driver: String,
}

fn extract_slides_url_from_text(text: &str) -> Option<(String, String)> {
    for line in text.lines().rev() {
        if let Some(idx) = line.find("__SLIDES_URL__:") {
            let candidate = line[idx + "__SLIDES_URL__:".len()..].trim();
            if let Some(id) = crate::calendar::extract_google_slides_id(candidate) {
                return Some((
                    id.clone(),
                    format!("https://docs.google.com/presentation/d/{id}/edit"),
                ));
            }
        }
    }
    if let Some(idx) = text.rfind("https://docs.google.com/presentation/d/") {
        let rest = &text[idx..];
        if let Some(id) = crate::calendar::extract_google_slides_id(rest) {
            return Some((
                id.clone(),
                format!("https://docs.google.com/presentation/d/{id}/edit"),
            ));
        }
    }
    None
}

/// 產生或更新「區間工作進度報告」Google 簡報（支援固定模板新建 + 貼既有連結原地更新）
pub async fn run_google_slides_report(
    repo_root: &Path,
    req: GoogleSlidesReportRequest,
) -> GoogleSlidesReportResult {
    let mode = if req.mode.trim() == "update_existing" {
        "update_existing".to_string()
    } else {
        "create_from_template".to_string()
    };

    let report = match crate::calendar::build_calendar_interval_report(
        repo_root,
        &req.start_date,
        &req.end_date,
    ) {
        Ok(r) => r,
        Err(e) => {
            return GoogleSlidesReportResult {
                ok: false,
                mode,
                presentation_id: None,
                presentation_url: None,
                title: req.title.unwrap_or_default(),
                message: e,
                output_preview: None,
                driver: "validation".to_string(),
            };
        }
    };

    let title = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("工作進度報告 {} ～ {}", report.start_date, report.end_date));

    let cfg = crate::calendar::load_slides_report_config(repo_root);
    let (template_id_opt, target_id_opt) = if mode == "create_from_template" {
        let Some(tid) = cfg.template_id.clone() else {
            return GoogleSlidesReportResult {
                ok: false,
                mode,
                presentation_id: None,
                presentation_url: None,
                title,
                message: "尚未設定固定 Google 簡報模板網址，請先貼上您的模板簡報連結並儲存".to_string(),
                output_preview: None,
                driver: "validation".to_string(),
            };
        };
        (Some(tid), None)
    } else {
        let raw_url = req.target_slides_url.as_deref().unwrap_or("").trim();
        let Some(tid) = crate::calendar::extract_google_slides_id(raw_url) else {
            return GoogleSlidesReportResult {
                ok: false,
                mode,
                presentation_id: None,
                presentation_url: None,
                title,
                message: "請貼上有效的目標 Google 簡報連結（格式：https://docs.google.com/presentation/d/<ID>/edit）".to_string(),
                output_preview: None,
                driver: "validation".to_string(),
            };
        };
        (None, Some(tid))
    };

    let extra_note = req
        .extra_instruction
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n【使用者額外補充要求】\n{s}\n"))
        .unwrap_or_default();

    let prompt = if mode == "create_from_template" {
        let tpl_id = template_id_opt.as_deref().unwrap_or("");
        let folder_hint = cfg
            .target_folder_name
            .as_deref()
            .map(|f| format!("若可能，請將複製出的新簡報放到名為「{f}」的 Google Drive 資料夾（若無此資料夾則放於模板相同資料夾）。"))
            .unwrap_or_else(|| "請將複製出的新簡報放於與模板相同的資料夾或根目錄。".to_string());
        format!(
            "你正在協助使用者透過官方 `gdrive` 與 `gslides` CLI 工具，根據固定簡報模板自動產生一份 Google 簡報進度報告。\n\n\
            【執行步驟（請務必嚴格遵守）】\n\
            1. 先確認 `gdrive` 與 `gslides` 工具可用（可先執行 `gdrive --help` / `gslides --help` 確認子指令語法）。若發現 `gslides` 未安裝或未登入，請直接回報 `__SLIDES_ERR__:尚未安裝或登入 Google Slides (gslides) 外掛`。\n\
            2. 使用 `gdrive` 複製固定模板簡報（Presentation ID: `{tpl_id}`），新檔名設為「{title}」。{folder_hint}\n\
            3. 使用 `gslides` 讀取新複製簡報的每一頁投影片版型、文字框結構與視覺風格，**必須嚴格沿用模板本身的版面、字型、配色與結構**，將下方區間進度報告資料填入對應頁次（若項目較多可複製既有內容頁來容納，切勿破壞模板風格）。\n\
            4. 完成後，在回覆的最後一行**務必**輸出：`__SLIDES_URL__:https://docs.google.com/presentation/d/<新簡報ID>/edit`。\n\
            {extra_note}\n\
            【區間進度報告資料】\n\
            {md}",
            md = report.markdown
        )
    } else {
        let tgt_id = target_id_opt.as_deref().unwrap_or("");
        format!(
            "你正在協助使用者透過官方 `gslides` CLI 工具，**直接原地修改／更新**一份既有的 Google 簡報（Presentation ID: `{tgt_id}`）。\n\n\
            【執行步驟（請務必嚴格遵守）】\n\
            1. 先確認 `gslides` 工具可用（可先執行 `gslides --help` 確認子指令語法）。若發現 `gslides` 未安裝或未登入，請直接回報 `__SLIDES_ERR__:尚未安裝或登入 Google Slides (gslides) 外掛`。\n\
            2. **不要使用任何其他模板！** 直接使用 `gslides` 讀取目標簡報 `{tgt_id}` 的現有頁面、版面配置、母片與文字樣式。\n\
            3. **完全依照該既有簡報原本的版型與風格**，將下方最新區間（{start} ～ {end}）的工作進度報告更新進該簡報中（更新對應進度頁或依原簡報內容頁版型新增本區間進度頁，保留簡報其他既有內容）。\n\
            4. 完成後，在回覆的最後一行**務必**輸出：`__SLIDES_URL__:https://docs.google.com/presentation/d/{tgt_id}/edit`。\n\
            {extra_note}\n\
            【區間進度報告資料】\n\
            {md}",
            start = report.start_date,
            end = report.end_date,
            md = report.markdown
        )
    };

    // Driver 1: Local agy CLI
    if let Some(agy_bin) = find_agy_cli_binary() {
        let session_settings = json!({
            "permissions": {
                "allow": [
                    "command(*)",
                    "read_file(*)"
                ]
            }
        })
        .to_string();

        let mut cmd = Command::new(&agy_bin);
        cmd.current_dir(repo_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .arg("--print")
            .arg("--output-format")
            .arg("json")
            .arg("--print-timeout")
            .arg("180s")
            .arg("--settings")
            .arg(&session_settings)
            .arg(&prompt);

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                return GoogleSlidesReportResult {
                    ok: false,
                    mode,
                    presentation_id: None,
                    presentation_url: None,
                    title,
                    message: format!("啟動 Antigravity CLI 失敗：{e}"),
                    output_preview: None,
                    driver: "agy".to_string(),
                };
            }
        };

        let out = match tokio::time::timeout(Duration::from_secs(195), child.wait_with_output()).await
        {
            Ok(Ok(o)) => o,
            Ok(Err(e)) => {
                return GoogleSlidesReportResult {
                    ok: false,
                    mode,
                    presentation_id: None,
                    presentation_url: None,
                    title,
                    message: format!("執行 Antigravity CLI 失敗：{e}"),
                    output_preview: None,
                    driver: "agy".to_string(),
                };
            }
            Err(_) => {
                return GoogleSlidesReportResult {
                    ok: false,
                    mode,
                    presentation_id: None,
                    presentation_url: None,
                    title,
                    message: "產生 Google 簡報超時（195s），請稍後再試或檢查 Google Slides 外掛登入狀態".to_string(),
                    output_preview: None,
                    driver: "agy".to_string(),
                };
            }
        };

        let stdout_raw = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr_raw = String::from_utf8_lossy(&out.stderr).to_string();
        let reply_text = serde_json::from_str::<Value>(&stdout_raw)
            .ok()
            .and_then(|v| {
                v.get("response")
                    .or_else(|| v.get("text"))
                    .or_else(|| v.get("message"))
                    .and_then(|x| x.as_str())
                    .map(ToString::to_string)
            })
            .unwrap_or_else(|| {
                if !stdout_raw.trim().is_empty() {
                    stdout_raw.clone()
                } else {
                    stderr_raw.clone()
                }
            });

        if let Some(idx) = reply_text.find("__SLIDES_ERR__:") {
            let err_msg = reply_text[idx + "__SLIDES_ERR__:".len()..]
                .lines()
                .next()
                .unwrap_or("Google Slides 外掛尚未就緒")
                .trim()
                .to_string();
            return GoogleSlidesReportResult {
                ok: false,
                mode,
                presentation_id: None,
                presentation_url: None,
                title,
                message: err_msg,
                output_preview: Some(reply_text.chars().take(1200).collect()),
                driver: "agy".to_string(),
            };
        }

        let extracted = extract_slides_url_from_text(&reply_text).or_else(|| {
            if out.status.success() && mode == "update_existing" {
                target_id_opt.clone().map(|id| {
                    (
                        id.clone(),
                        format!("https://docs.google.com/presentation/d/{id}/edit"),
                    )
                })
            } else {
                None
            }
        });

        if let Some((pid, purl)) = extracted {
            let _ = crate::calendar::record_slides_report_history(
                repo_root,
                crate::calendar::SlidesReportHistoryItem {
                    presentation_id: pid.clone(),
                    url: purl.clone(),
                    title: title.clone(),
                    mode: mode.clone(),
                    start_date: report.start_date.clone(),
                    end_date: report.end_date.clone(),
                    updated_at: Utc::now().to_rfc3339(),
                },
            );
            let msg = if mode == "create_from_template" {
                format!("已依固定模板建立 Google 簡報「{title}」")
            } else {
                format!("已依原簡報版型更新 Google 簡報「{title}」")
            };
            return GoogleSlidesReportResult {
                ok: true,
                mode,
                presentation_id: Some(pid),
                presentation_url: Some(purl),
                title,
                message: msg,
                output_preview: Some(reply_text.chars().take(1200).collect()),
                driver: "agy".to_string(),
            };
        }

        let hint = if reply_text.to_lowercase().contains("gslides")
            && (reply_text.to_lowercase().contains("not found")
                || reply_text.to_lowercase().contains("sign in")
                || reply_text.to_lowercase().contains("auth"))
        {
            "尚未安裝或尚未登入官方 Google Slides (gslides) 外掛，請先在 Antigravity Plugins Manager 安裝並登入 Google Slides 後重試。".to_string()
        } else {
            format!(
                "Google 簡報流程未回傳簡報連結（exit {}），請展開下方記錄檢查。",
                out.status.code().unwrap_or(-1)
            )
        };
        return GoogleSlidesReportResult {
            ok: false,
            mode,
            presentation_id: None,
            presentation_url: None,
            title,
            message: hint,
            output_preview: Some(reply_text.chars().take(1500).collect()),
            driver: "agy".to_string(),
        };
    }

    // Driver 2: Host Bridge
    if let Some(bridge_base) = std::env::var("NINA_SUI_HOST_BRIDGE")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
    {
        let token = load_or_create_bridge_token(repo_root).unwrap_or_default();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(210))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let url = format!("{bridge_base}/bridge/slides-report");
        match client
            .post(&url)
            .header("x-nina-bridge-token", token)
            .json(&req)
            .send()
            .await
        {
            Ok(resp) => {
                if let Ok(mut parsed) = resp.json::<GoogleSlidesReportResult>().await {
                    if parsed.driver == "agy" {
                        parsed.driver = "host-bridge".to_string();
                    }
                    return parsed;
                }
            }
            Err(e) => {
                return GoogleSlidesReportResult {
                    ok: false,
                    mode,
                    presentation_id: None,
                    presentation_url: None,
                    title,
                    message: format!("無法連線本機 MCP Bridge 產生 Google 簡報（{e}），請先執行 bash ./scripts/bridge-agent.sh ensure"),
                    output_preview: None,
                    driver: "host-bridge".to_string(),
                };
            }
        }
    }

    GoogleSlidesReportResult {
        ok: false,
        mode,
        presentation_id: None,
        presentation_url: None,
        title,
        message: "目前環境未偵測到 Antigravity CLI 或本機 MCP Bridge，無法直接操作 Google 簡報".to_string(),
        output_preview: None,
        driver: "unavailable".to_string(),
    }
}

/// 啟動本機輕量 MCP Bridge（僅監聽 127.0.0.1），讓 Docker 版 nina-sui 可安全一鍵驅動本機 `agy` CLI
pub async fn start_host_bridge_server(
    repo_root: &Path,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    use axum::{
        extract::{Query, State},
        http::{HeaderMap, StatusCode},
        response::{IntoResponse, Json},
        routing::{get, post},
        Router,
    };
    use std::net::SocketAddr;
    use std::sync::Arc;

    let _ = current_binary_mtime_secs();
    let token = load_or_create_bridge_token(repo_root)?;
    let agy_cli = find_agy_cli_binary();

    #[derive(Clone)]
    struct BridgeState {
        repo_root: PathBuf,
        token: String,
    }

    let state = Arc::new(BridgeState {
        repo_root: repo_root.to_path_buf(),
        token,
    });

    async fn handle_health() -> impl IntoResponse {
        Json(mcp_install_status())
    }

    async fn handle_sync(
        State(st): State<Arc<BridgeState>>,
        headers: HeaderMap,
        Json(req): Json<BridgeSyncRequest>,
    ) -> impl IntoResponse {
        let provided = headers
            .get("x-nina-bridge-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != st.token {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ok": false, "message": "無效的 Bridge 驗證權杖" })),
            )
                .into_response();
        }
        let res = run_one_click_mcp_sync(
            &st.repo_root,
            &req.target,
            req.month.as_deref(),
            req.groups.as_deref(),
        )
        .await;
        if res.ok {
            Json(res).into_response()
        } else {
            (StatusCode::BAD_GATEWAY, Json(res)).into_response()
        }
    }

    async fn handle_agy_ask(
        State(st): State<Arc<BridgeState>>,
        headers: HeaderMap,
        Json(req): Json<BridgeAgyAskRequest>,
    ) -> impl IntoResponse {
        let provided = headers
            .get("x-nina-bridge-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != st.token {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ok": false, "error": "無效的 Bridge 驗證權杖" })),
            )
                .into_response();
        }
        let res = ask_antigravity_gemini(
            &st.repo_root,
            &req.prompt,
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

    async fn handle_agy_status(
        State(st): State<Arc<BridgeState>>,
        headers: HeaderMap,
        Query(q): Query<BridgeAgyStatusQuery>,
    ) -> impl IntoResponse {
        let provided = headers
            .get("x-nina-bridge-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != st.token {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ok": false, "message": "無效的 Bridge 驗證權杖" })),
            )
                .into_response();
        }
        let force = matches!(
            q.force.as_deref().map(str::trim),
            Some("1" | "true" | "TRUE" | "yes")
        );
        let live = fetch_agy_live_status(&st.repo_root, force).await;
        Json(live).into_response()
    }

    async fn handle_slides_report(
        State(st): State<Arc<BridgeState>>,
        headers: HeaderMap,
        Json(req): Json<GoogleSlidesReportRequest>,
    ) -> impl IntoResponse {
        let provided = headers
            .get("x-nina-bridge-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != st.token {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ok": false, "message": "無效的 Bridge 驗證權杖" })),
            )
                .into_response();
        }
        let res = run_google_slides_report(&st.repo_root, req).await;
        if res.ok {
            Json(res).into_response()
        } else {
            (StatusCode::BAD_GATEWAY, Json(res)).into_response()
        }
    }

    #[derive(Deserialize)]
    struct BridgeDispatchReq {
        prompt: String,
    }

    async fn handle_bridge_dispatch(
        State(st): State<Arc<BridgeState>>,
        headers: HeaderMap,
        Json(req): Json<BridgeDispatchReq>,
    ) -> axum::response::Response {
        let provided = headers
            .get("x-nina-bridge-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != st.token {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ok": false, "message": "無效的 Bridge 驗證權杖" })),
            )
                .into_response();
        }
        let Some(agy_bin) = find_agy_cli_binary() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "ok": false, "message": "宿主机未安裝 ~/.gemini/bin/agy" })),
            )
                .into_response();
        };
        let mut cmd = std::process::Command::new(&agy_bin);
        cmd.current_dir(&st.repo_root).arg(req.prompt.trim());
        match cmd.spawn() {
            Ok(child) => Json(json!({
                "ok": true,
                "pid": child.id(),
                "message": "已透過宿主机 Bridge 啟動 Antigravity 執行任務，請於右側「Antigravity 即時動態」追蹤進度。"
            }))
            .into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("啟動宿主机 agy 失敗：{e}") })),
            )
                .into_response(),
        }
    }

    let app = Router::new()
        .route("/health", get(handle_health))
        .route("/bridge/mcp-sync", post(handle_sync))
        .route("/bridge/agy-ask", post(handle_agy_ask))
        .route("/bridge/agy-status", get(handle_agy_status))
        .route("/bridge/slides-report", post(handle_slides_report))
        .route("/bridge/dispatch", post(handle_bridge_dispatch))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("🌉 nina-sui 本機 MCP Bridge 已啟動：http://127.0.0.1:{port}");
    println!("   專案目錄：{}", repo_root.display());
    println!(
        "   Antigravity CLI：{}",
        agy_cli
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "未偵測到 ~/.gemini/bin/agy".to_string())
    );
    println!("   Docker 容器現在可透過「一鍵更新 Google 月曆 / Google Drive」安全驅動本機 MCP！");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

pub fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "nina_get_sync_status",
            "description": "查詢 nina-sui 月曆待同步筆數、zdoc 待手動上傳 Google Drive 檔案數，以及目前 Gemini Token 盈餘摘要。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "month": { "type": "string", "description": "選填，月份 YYYY-MM（預設當月）" }
                }
            }
        },
        {
            "name": "nina_calendar_get_pending",
            "description": "取得 nina-sui 尚未同步至 Google Calendar 的每日紀錄（依 nina-sui · 基本資訊、nina-sui · 固定任務、nina-sui · 工作清單三個分類格式化）與本地新增行程。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "month": { "type": "string", "description": "選填，月份 YYYY-MM（預設當月）" }
                }
            }
        },
        {
            "name": "nina_calendar_apply_remote",
            "description": "將 Antigravity Gemini 透過官方 Google Calendar 外掛讀取的日曆分類、行程與已同步日期寫回 nina-sui。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "month": { "type": "string" },
                    "syncedAccount": { "type": "string" },
                    "categories": { "type": "array", "items": { "type": "object" } },
                    "events": { "type": "array", "items": { "type": "object" } },
                    "syncedDates": { "type": "array", "items": { "type": "string" } },
                    "replaceRemoteEventsForMonth": { "type": "boolean" }
                }
            }
        },
        {
            "name": "nina_zdoc_get_pending",
            "description": "列出本地 zdoc 待手動同步至 Google Drive 的新增與修改檔案清單、實體路徑與目標雲端資料夾。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "groups": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "選填，只篩選指定 zdoc 類群（如 ['zdoc/A']）"
                    }
                }
            }
        },
        {
            "name": "nina_zdoc_mark_synced",
            "description": "於官方 Google Drive 外掛手動上傳完成後，更新 nina-sui 本地 zdoc 檔案指紋與雲端 Folder ID。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "remoteFolderName": { "type": "string" },
                    "remoteFolderId": { "type": "string" },
                    "groups": { "type": "array", "items": { "type": "string" } },
                    "paths": { "type": "array", "items": { "type": "string" } }
                }
            }
        },
        {
            "name": "nina_get_token_quota",
            "description": "取得目前 Gemini Token 盈餘、今日／本月已用量、快取命中率與下次重置倒數資訊。",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }
    ])
}

/// 處理單筆 MCP JSON-RPC 2.0 請求（可於 stdio server 與單元測試共用）
pub fn handle_mcp_request(repo_root: &Path, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = req.get("id").cloned();

    // JSON-RPC notifications (no id) do not expect a response
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }

    let id_val = id.unwrap_or(Value::Null);

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": MCP_SERVER_NAME,
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "tools": mcp_tool_definitions()
            }
        })),
        "tools/call" => {
            let tool_name = req
                .pointer("/params/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            match dispatch_mcp_tool(repo_root, tool_name, args) {
                Ok(payload) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string())
                        }]
                    }
                })),
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "isError": true,
                        "content": [{
                            "type": "text",
                            "text": err
                        }]
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

fn dispatch_mcp_tool(repo_root: &Path, tool_name: &str, args: Value) -> Result<Value, String> {
    let agy_home = resolve_effective_antigravity_home(repo_root);
    let zdoc_root = resolve_effective_zdoc_root(repo_root);

    match tool_name {
        "nina_get_sync_status" => {
            let month = args.get("month").and_then(|v| v.as_str());
            let cal_pending = build_pending_calendar_sync(repo_root, month);
            let drive_plan = build_sync_plan(repo_root, &zdoc_root, None);
            let quota = compute_gemini_token_quota(repo_root, agy_home.as_deref());
            Ok(json!({
                "calendar": {
                    "month": cal_pending.month,
                    "pendingDays": cal_pending.pending_day_count,
                    "pendingEvents": cal_pending.pending_event_count,
                },
                "zdocDrive": {
                    "zdocRoot": drive_plan.zdoc_root,
                    "remoteFolderName": drive_plan.remote_folder_name,
                    "remoteFolderId": drive_plan.remote_folder_id,
                    "pendingFiles": drive_plan.pending_count,
                    "lastSyncedAt": drive_plan.last_synced_at,
                },
                "tokenQuota": {
                    "fiveHourRemainingTokens": quota.five_hour_remaining_tokens,
                    "fiveHourRemainingPercent": quota.five_hour_remaining_percent,
                    "nextFiveHourResetAt": quota.next_five_hour_reset_at,
                    "dailyRemainingTokens": quota.daily_remaining_tokens,
                    "dailyRemainingPercent": quota.daily_remaining_percent,
                    "monthlyRemainingTokens": quota.monthly_remaining_tokens,
                    "monthlyRemainingPercent": quota.monthly_remaining_percent,
                    "nextDailyResetAt": quota.next_daily_reset_at,
                }
            }))
        }
        "nina_calendar_get_pending" => {
            let month = args.get("month").and_then(|v| v.as_str());
            let bundle = build_pending_calendar_sync(repo_root, month);
            serde_json::to_value(bundle).map_err(|e| e.to_string())
        }
        "nina_calendar_apply_remote" => {
            let parsed: ApplyRemoteGCalSyncRequest = serde_json::from_value(args)
                .map_err(|e| format!("參數格式錯誤：{e}"))?;
            let res = apply_remote_calendar_sync(repo_root, parsed)?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "nina_zdoc_get_pending" => {
            let groups: Option<Vec<String>> = args
                .get("groups")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect()
                });
            let plan = build_sync_plan(repo_root, &zdoc_root, groups.as_deref());
            serde_json::to_value(plan).map_err(|e| e.to_string())
        }
        "nina_zdoc_mark_synced" => {
            if let Some(fname) = args.get("remoteFolderName").and_then(|v| v.as_str()) {
                let fid = args.get("remoteFolderId").and_then(|v| v.as_str());
                let _ = update_sync_config(repo_root, &zdoc_root, fname, fid, None);
            } else if let Some(fid) = args.get("remoteFolderId").and_then(|v| v.as_str()) {
                let current = build_sync_plan(repo_root, &zdoc_root, None);
                let _ = update_sync_config(
                    repo_root,
                    &zdoc_root,
                    &current.remote_folder_name,
                    Some(fid),
                    None,
                );
            }
            let groups: Option<Vec<String>> = args
                .get("groups")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect()
                });
            let paths: Option<Vec<String>> = args
                .get("paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect()
                });
            let updated = mark_synced(
                repo_root,
                &zdoc_root,
                groups.as_deref(),
                paths.as_deref(),
            )
            .map_err(|e| e.to_string())?;
            serde_json::to_value(updated).map_err(|e| e.to_string())
        }
        "nina_get_token_quota" => {
            let quota = compute_gemini_token_quota(repo_root, agy_home.as_deref());
            serde_json::to_value(quota).map_err(|e| e.to_string())
        }
        _ => Err(format!("未知的 MCP 工具：{tool_name}")),
    }
}

/// 啟動 stdio MCP Server（一行一筆 JSON-RPC 2.0 訊息）
pub fn run_stdio_mcp_server(repo_root: &Path) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_mcp_request(repo_root, &req) {
            let serialized = serde_json::to_string(&resp).map_err(io::Error::other)?;
            writeln!(out, "{serialized}")?;
            out.flush()?;
        }
    }
    Ok(())
}

async fn run_plugin_cli(tool: &str, args: &[String]) -> Result<String, String> {
    let run_once = |bin: String, argv: Vec<String>| async move {
        let mut cmd = Command::new(&bin);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .args(&argv);
        tokio::time::timeout(Duration::from_secs(12), cmd.output())
            .await
            .map_err(|_| format!("{bin} 執行逾時（超過 12 秒）"))?
            .map_err(|e| format!("無法執行 {bin}：{e}"))
    };

    match run_once(tool.to_string(), args.to_vec()).await {
        Ok(out) => {
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).to_string())
            } else {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                Err(if !err.is_empty() { err } else { stdout })
            }
        }
        Err(_) => {
            // 首次嘗試透過官方外掛腳本自我註冊 shim，隨後仍執行裸命令以沿用 Antigravity 驗證
            if let Some(base) = BaseDirs::new() {
                let script = base.home_dir().join(format!(
                    ".gemini/config/plugins/{tool}/skills/{tool}/scripts/{tool}"
                ));
                if script.is_file() {
                    let _ = run_once(
                        script.to_string_lossy().to_string(),
                        vec!["--version".to_string()],
                    )
                    .await;
                }
            }
            let out = run_once(tool.to_string(), args.to_vec()).await?;
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).to_string())
            } else {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                Err(if !err.is_empty() { err } else { stdout })
            }
        }
    }
}

fn extract_json_array(raw: &str, keys: &[&str]) -> Vec<Value> {
    let trimmed = raw.trim();
    let val: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => {
            // 若前方混有非 JSON 提示行，嘗試從第一個 `[` 或 `{` 解析
            let start = trimmed.find(['[', '{']).unwrap_or(0);
            serde_json::from_str(&trimmed[start..]).unwrap_or(Value::Null)
        }
    };
    if let Some(arr) = val.as_array() {
        return arr.clone();
    }
    for k in keys {
        if let Some(arr) = val.get(*k).and_then(|v| v.as_array()) {
            return arr.clone();
        }
    }
    Vec::new()
}

fn month_bounds_rfc3339(month_str: &str) -> Result<(String, String), String> {
    let parts: Vec<&str> = month_str.split('-').collect();
    if parts.len() != 2 {
        return Err(format!("月份格式錯誤：{month_str}"));
    }
    let year: i32 = parts[0].parse().map_err(|_| format!("年份錯誤：{month_str}"))?;
    let month: u32 = parts[1].parse().map_err(|_| format!("月份錯誤：{month_str}"))?;
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    Ok((
        format!("{year:04}-{month:02}-01T00:00:00Z"),
        format!("{ny:04}-{nm:02}-01T00:00:00Z"),
    ))
}

fn next_day_ymd(date: &str) -> String {
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.succ_opt())
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| date.to_string())
}

fn extract_nina_tag(desc: Option<&str>) -> Option<(String, String)> {
    let text = desc?;
    let start = text.find("[nina-sui:")?;
    let rest = &text[start + 10..];
    let end = rest.find(']')?;
    let body = &rest[..end];
    let mut parts = body.splitn(2, ':');
    let role = parts.next()?.trim();
    let date = parts.next()?.trim();
    if matches!(role, "basic" | "routine" | "work") && date.len() == 10 {
        Some((role.to_string(), date.to_string()))
    } else {
        None
    }
}

fn parse_remote_gcal_event(ev: &Value, default_cat_id: &str) -> Option<GCalEvent> {
    let id = ev.get("id").and_then(|v| v.as_str())?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let summary = ev
        .get("summary")
        .and_then(|v| v.as_str())
        .unwrap_or("（無標題）")
        .to_string();
    let description = ev
        .get("description")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let location = ev
        .get("location")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string);
    let html_link = ev
        .get("htmlLink")
        .or_else(|| ev.get("html_link"))
        .or_else(|| ev.get("link"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    let start_obj = ev.get("start");
    let end_obj = ev.get("end");
    let (date, start_time, end_time, all_day) = if let Some(sdate) = start_obj
        .and_then(|s| s.get("date"))
        .and_then(|v| v.as_str())
        .filter(|s| s.len() >= 10)
    {
        (sdate[..10].to_string(), None, None, true)
    } else if let Some(sdt) = start_obj
        .and_then(|s| s.get("dateTime").or_else(|| s.get("date_time")))
        .and_then(|v| v.as_str())
        .filter(|s| s.len() >= 16)
    {
        let date_part = sdt[..10].to_string();
        let st_part = sdt.get(11..16).map(ToString::to_string);
        let et_part = end_obj
            .and_then(|e| e.get("dateTime").or_else(|| e.get("date_time")))
            .and_then(|v| v.as_str())
            .and_then(|s| s.get(11..16))
            .map(ToString::to_string);
        (date_part, st_part, et_part, false)
    } else if let Some(s_str) = start_obj.and_then(|v| v.as_str()).filter(|s| s.len() >= 10) {
        let is_dt = s_str.contains('T') && s_str.len() >= 16;
        (
            s_str[..10].to_string(),
            if is_dt {
                s_str.get(11..16).map(ToString::to_string)
            } else {
                None
            },
            end_obj
                .and_then(|v| v.as_str())
                .filter(|s| s.contains('T') && s.len() >= 16)
                .and_then(|s| s.get(11..16))
                .map(ToString::to_string),
            !is_dt,
        )
    } else {
        return None;
    };

    let calendar_id = match extract_nina_tag(description.as_deref()) {
        Some((role, _)) if role == "basic" => CAT_NINA_BASIC.to_string(),
        Some((role, _)) if role == "routine" => CAT_NINA_ROUTINE.to_string(),
        Some((role, _)) if role == "work" => CAT_NINA_WORK.to_string(),
        _ => default_cat_id.to_string(),
    };

    Some(GCalEvent {
        id: id.clone(),
        calendar_id,
        summary,
        date,
        end_date: None,
        start_time,
        end_time,
        all_day,
        location,
        description,
        source: "gcal_plugin".to_string(),
        html_link,
        remote_event_id: Some(id),
        synced: true,
    })
}

/// 純 Rust 並行執行 Google Calendar 雙向同步（在 agy 已驗證環境內 1~2 秒完成）
pub async fn exec_gcal_sync_fast(repo_root: &Path, month: Option<&str>) -> Result<String, String> {
    let t0 = Instant::now();
    let month_str = month
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
    let (start_rfc, end_rfc) = month_bounds_rfc3339(&month_str)?;

    // 1. 取得所有遠端 Google Calendar 清單與帳號 Email
    let cals_raw = run_plugin_cli(
        "gcalendar",
        &[
            "readonly".to_string(),
            "calendars".to_string(),
            "--json".to_string(),
        ],
    )
    .await?;
    let cals_ms = t0.elapsed().as_millis();
    let cals_json = extract_json_array(&cals_raw, &["calendars", "items"]);

    let mut synced_account: Option<String> = None;
    let mut remote_cals: Vec<(String, String, String, bool)> = Vec::new(); // (id, summary, color, primary)
    let mut role_to_remote_cal: HashMap<String, String> = HashMap::new();

    for c in &cals_json {
        let cid = c
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if cid.is_empty() {
            continue;
        }
        let summary = c
            .get("summary")
            .and_then(|v| v.as_str())
            .unwrap_or(&cid)
            .to_string();
        let color = c
            .get("backgroundColor")
            .or_else(|| c.get("background_color"))
            .or_else(|| c.get("color"))
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with('#'))
            .unwrap_or("#1a73e8")
            .to_string();
        let is_primary = c
            .get("primary")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if is_primary && cid.contains('@') {
            synced_account = Some(cid.clone());
        }
        if summary == "nina-sui · 基本資訊" {
            role_to_remote_cal.insert(CAT_NINA_BASIC.to_string(), cid.clone());
        } else if summary == "nina-sui · 固定任務" {
            role_to_remote_cal.insert(CAT_NINA_ROUTINE.to_string(), cid.clone());
        } else if summary == "nina-sui · 工作清單" {
            role_to_remote_cal.insert(CAT_NINA_WORK.to_string(), cid.clone());
        }
        remote_cals.push((cid, summary, color, is_primary));
    }

    if remote_cals.is_empty() {
        remote_cals.push((
            "primary".to_string(),
            "主要日曆".to_string(),
            "#1a73e8".to_string(),
            true,
        ));
    }

    // 2. 並行抓取該月份所有日曆行程（限最多 8 個日曆避免無謂延遲）
    let t_ev = Instant::now();
    let mut fetch_set = tokio::task::JoinSet::new();
    for (cid, _summary, _color, is_primary) in remote_cals.iter().take(8).cloned() {
        let s = start_rfc.clone();
        let e = end_rfc.clone();
        fetch_set.spawn(async move {
            let local_cat_id = if is_primary {
                "primary".to_string()
            } else {
                cid.clone()
            };
            let raw = run_plugin_cli(
                "gcalendar",
                &[
                    "readonly".to_string(),
                    "events".to_string(),
                    "--cal".to_string(),
                    cid,
                    "--start".to_string(),
                    s,
                    "--end".to_string(),
                    e,
                    "--max".to_string(),
                    "250".to_string(),
                    "--json".to_string(),
                ],
            )
            .await;
            (local_cat_id, raw)
        });
    }

    let mut fetched_events: Vec<GCalEvent> = Vec::new();
    let mut existing_by_tag: HashMap<(String, String), String> = HashMap::new(); // (role, date) -> remote_event_id
    let mut existing_by_sig: HashSet<(String, String)> = HashSet::new(); // (date, summary)

    while let Some(joined) = fetch_set.join_next().await {
        if let Ok((local_cat_id, Ok(raw))) = joined {
            for ev_val in extract_json_array(&raw, &["events", "items"]) {
                if let Some(ev) = parse_remote_gcal_event(&ev_val, &local_cat_id) {
                    if let Some((role, dt)) = extract_nina_tag(ev.description.as_deref()) {
                        existing_by_tag.insert((role, dt), ev.id.clone());
                    }
                    existing_by_sig.insert((ev.date.clone(), ev.summary.clone()));
                    fetched_events.push(ev);
                }
            }
        }
    }

    let events_ms = t_ev.elapsed().as_millis();
    // 3. 讀取本地待同步每日紀錄與自訂行程，並以並行方式新增／更新至 Google Calendar
    let t_mut = Instant::now();
    let pending = build_pending_calendar_sync(repo_root, Some(&month_str));
    let mut mutate_set = tokio::task::JoinSet::new();
    let mut synced_dates: HashSet<String> = HashSet::new();

    for item in pending.pending_daily_events {
        let role = match item.category_id.as_str() {
            CAT_NINA_BASIC => "basic",
            CAT_NINA_ROUTINE => "routine",
            CAT_NINA_WORK => "work",
            _ => "general",
        };
        let color_id = match role {
            "basic" => "2",
            "routine" => "3",
            "work" => "11",
            _ => "9",
        };
        let target_cal = role_to_remote_cal
            .get(&item.category_id)
            .cloned()
            .unwrap_or_else(|| "primary".to_string());
        let existing_id = existing_by_tag
            .get(&(role.to_string(), item.date.clone()))
            .cloned();
        let cat_id = item.category_id.clone();
        let date_str = item.date.clone();
        let summary = item.summary.clone();
        let description = item.description.clone();
        let next_day = next_day_ymd(&date_str);

        mutate_set.spawn(async move {
            let res = if let Some(ev_id) = existing_id {
                run_plugin_cli(
                    "gcalendar",
                    &[
                        "mutate".to_string(),
                        "update".to_string(),
                        ev_id.clone(),
                        "--cal".to_string(),
                        target_cal,
                        "--summary".to_string(),
                        summary.clone(),
                        "--description".to_string(),
                        description.clone(),
                        "--color".to_string(),
                        color_id.to_string(),
                        "--send-updates".to_string(),
                        "none".to_string(),
                    ],
                )
                .await
                .map(|_| {
                    Some(GCalEvent {
                        id: ev_id.clone(),
                        calendar_id: cat_id,
                        summary,
                        date: date_str.clone(),
                        end_date: None,
                        start_time: None,
                        end_time: None,
                        all_day: true,
                        location: None,
                        description: Some(description),
                        source: "gcal_plugin".to_string(),
                        html_link: None,
                        remote_event_id: Some(ev_id),
                        synced: true,
                    })
                })
            } else {
                run_plugin_cli(
                    "gcalendar",
                    &[
                        "mutate".to_string(),
                        "create".to_string(),
                        "--cal".to_string(),
                        target_cal,
                        "--summary".to_string(),
                        summary.clone(),
                        "--description".to_string(),
                        description.clone(),
                        "--all-day".to_string(),
                        "--start".to_string(),
                        date_str.clone(),
                        "--end".to_string(),
                        next_day,
                        "--color".to_string(),
                        color_id.to_string(),
                        "--send-updates".to_string(),
                        "none".to_string(),
                        "--json".to_string(),
                    ],
                )
                .await
                .map(|raw| {
                    let parsed = serde_json::from_str::<Value>(raw.trim()).ok();
                    let new_id = parsed
                        .as_ref()
                        .and_then(|v| v.get("id").and_then(|x| x.as_str()))
                        .unwrap_or("")
                        .to_string();
                    let link = parsed
                        .as_ref()
                        .and_then(|v| {
                            v.get("htmlLink")
                                .or_else(|| v.get("link"))
                                .and_then(|x| x.as_str())
                        })
                        .map(ToString::to_string);
                    let id_final = if new_id.is_empty() {
                        format!("gcal-{cat_id}-{date_str}")
                    } else {
                        new_id
                    };
                    Some(GCalEvent {
                        id: id_final.clone(),
                        calendar_id: cat_id,
                        summary,
                        date: date_str.clone(),
                        end_date: None,
                        start_time: None,
                        end_time: None,
                        all_day: true,
                        location: None,
                        description: Some(description),
                        source: "gcal_plugin".to_string(),
                        html_link: link,
                        remote_event_id: Some(id_final),
                        synced: true,
                    })
                })
            };
            (Some(date_str), res)
        });
    }

    for ev in pending.pending_custom_events {
        if existing_by_sig.contains(&(ev.date.clone(), ev.summary.clone())) {
            continue;
        }
        let target_cal = role_to_remote_cal
            .get(&ev.calendar_id)
            .cloned()
            .unwrap_or_else(|| "primary".to_string());
        let date_str = ev.date.clone();
        let next_day = next_day_ymd(&date_str);
        mutate_set.spawn(async move {
            let mut args = vec![
                "mutate".to_string(),
                "create".to_string(),
                "--cal".to_string(),
                target_cal,
                "--summary".to_string(),
                ev.summary.clone(),
                "--send-updates".to_string(),
                "none".to_string(),
                "--json".to_string(),
            ];
            if ev.all_day || ev.start_time.is_none() {
                args.extend([
                    "--all-day".to_string(),
                    "--start".to_string(),
                    date_str.clone(),
                    "--end".to_string(),
                    next_day,
                ]);
            } else {
                let st = ev.start_time.as_deref().unwrap_or("09:00");
                let et = ev.end_time.as_deref().unwrap_or("10:00");
                args.extend([
                    "--start".to_string(),
                    format!("{date_str}T{st}:00+08:00"),
                    "--end".to_string(),
                    format!("{date_str}T{et}:00+08:00"),
                ]);
            }
            if let Some(ref desc) = ev.description {
                args.extend(["--description".to_string(), desc.clone()]);
            }
            if let Some(ref loc) = ev.location {
                args.extend(["--location".to_string(), loc.clone()]);
            }
            let res = run_plugin_cli("gcalendar", &args).await.map(|raw| {
                let parsed = serde_json::from_str::<Value>(raw.trim()).ok();
                let new_id = parsed
                    .as_ref()
                    .and_then(|v| v.get("id").and_then(|x| x.as_str()))
                    .map(ToString::to_string)
                    .unwrap_or_else(|| ev.id.clone());
                Some(GCalEvent {
                    id: new_id.clone(),
                    remote_event_id: Some(new_id),
                    source: "gcal_plugin".to_string(),
                    synced: true,
                    ..ev
                })
            });
            (None, res)
        });
    }

    let mut uploaded_count = 0usize;
    let mut mutated_map: HashMap<String, GCalEvent> = HashMap::new();
    while let Some(joined) = mutate_set.join_next().await {
        if let Ok((opt_date, Ok(opt_ev))) = joined {
            uploaded_count += 1;
            if let Some(d) = opt_date {
                synced_dates.insert(d);
            }
            if let Some(ev) = opt_ev {
                mutated_map.insert(ev.id.clone(), ev);
            }
        }
    }

    // 合併最新遠端與剛剛寫入的行程（避免重複）
    let mut merged_events: Vec<GCalEvent> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    for ev in mutated_map.into_values() {
        seen_ids.insert(ev.id.clone());
        merged_events.push(ev);
    }
    for ev in fetched_events {
        if seen_ids.insert(ev.id.clone()) {
            merged_events.push(ev);
        }
    }

    // 組裝遠端日曆分類（保留 nina-sui 專屬 3 分類 + 主要日曆 + 遠端訂閱日曆）
    let mut categories_out = Vec::new();
    for (cid, summary, color, is_primary) in remote_cals {
        if summary == "nina-sui · 基本資訊"
            || summary == "nina-sui · 固定任務"
            || summary == "nina-sui · 工作清單"
        {
            continue;
        }
        categories_out.push(GCalCategory {
            id: if is_primary {
                "primary".to_string()
            } else {
                cid.clone()
            },
            summary: if is_primary {
                "主要日曆".to_string()
            } else {
                summary
            },
            color,
            primary: is_primary,
            visible: true,
            ics_url: None,
            remote_calendar_id: Some(cid),
            role: "general".to_string(),
        });
    }

    let pulled_count = merged_events.len();
    apply_remote_calendar_sync(
        repo_root,
        ApplyRemoteGCalSyncRequest {
            month: Some(month_str.clone()),
            synced_account,
            categories: categories_out,
            events: merged_events,
            synced_dates: synced_dates.into_iter().collect(),
            replace_remote_events_for_month: true,
        },
    )?;

    let mut_ms = t_mut.elapsed().as_millis();
    let total_ms = t0.elapsed().as_millis();
    Ok(format!(
        "__NINA_SYNC_OK__:已完成 {month_str} Google 月曆同步（更新 {uploaded_count} 筆紀錄、同步 {pulled_count} 筆行程；API {total_ms}ms [日曆 {cals_ms}ms / 拉取 {events_ms}ms / 寫入 {mut_ms}ms]）"
    ))
}

fn extract_gdrive_id_from_output(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(start) = trimmed.find(['{', '[']) {
        if let Ok(val) = serde_json::from_str::<Value>(&trimmed[start..]) {
            for ptr in ["/id", "/file/id", "/folder/id", "/data/id", "/0/id"] {
                if let Some(id) = val.pointer(ptr).and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                    return Some(id.to_string());
                }
            }
        }
    }
    // `gdrive mutate mkdir / upload` 即使帶 --json 也可能輸出純文字：
    // 例如 `Created folder: nina-sui (ID: 14T-kDQEm8vxj72BXXitdMhfzE8hOS7b8)`
    for marker in ["(ID:", "ID:", "id:"] {
        if let Some(pos) = trimmed.find(marker) {
            let rest = trimmed[pos + marker.len()..].trim_start();
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if id.len() >= 10 {
                return Some(id);
            }
        }
    }
    None
}

fn is_gdrive_rate_limit_err(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("rate_limit_exceeded")
        || lower.contains("ratelimitexceeded")
        || lower.contains("quota exceeded")
        || lower.contains("error 429")
}

fn format_gdrive_err(err: &str) -> String {
    if is_gdrive_rate_limit_err(err) {
        return "Google Drive API 目前暫時達到 Antigravity 共用專案每分鐘請求上限（403 RATE_LIMIT_EXCEEDED），請稍候 30~60 秒後再試一次".to_string();
    }
    err.lines().next().unwrap_or(err).trim().to_string()
}

static GDRIVE_LAST_CALL: OnceLock<tokio::sync::Mutex<Option<Instant>>> = OnceLock::new();

async fn pace_gdrive_request() {
    let lock = GDRIVE_LAST_CALL.get_or_init(|| tokio::sync::Mutex::new(None));
    let mut guard = lock.lock().await;
    if let Some(prev) = *guard {
        let min_gap = Duration::from_millis(400);
        let elapsed = prev.elapsed();
        if elapsed < min_gap {
            tokio::time::sleep(min_gap - elapsed).await;
        }
    }
    *guard = Some(Instant::now());
}

async fn run_gdrive_cli_with_retry(args: &[String]) -> Result<String, String> {
    let delays = [6u64, 15u64, 30u64, 45u64];
    let mut attempt = 0usize;
    loop {
        pace_gdrive_request().await;
        match run_plugin_cli("gdrive", args).await {
            Ok(out) => return Ok(out),
            Err(err) => {
                if is_gdrive_rate_limit_err(&err) && attempt < delays.len() {
                    tokio::time::sleep(Duration::from_secs(delays[attempt])).await;
                    attempt += 1;
                    continue;
                }
                return Err(format_gdrive_err(&err));
            }
        }
    }
}

#[derive(Clone, Debug)]
struct DriveChildEntry {
    id: String,
    name: String,
    is_folder: bool,
    size: Option<u64>,
}

async fn gdrive_list_children(folder_id: &str) -> Result<Vec<DriveChildEntry>, String> {
    let raw = run_gdrive_cli_with_retry(&[
        "readonly".to_string(),
        "ls".to_string(),
        folder_id.to_string(),
        "--json".to_string(),
    ])
    .await?;
    let mut entries = Vec::new();
    for item in extract_json_array(&raw, &["files", "items"]) {
        let Some(id) = item.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(name) = item
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let is_folder = item
            .get("mimeType")
            .and_then(|v| v.as_str())
            .map(|m| m == "application/vnd.google-apps.folder")
            .unwrap_or(false);
        let size = item.get("size").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
        });
        entries.push(DriveChildEntry {
            id: id.to_string(),
            name: name.to_string(),
            is_folder,
            size,
        });
    }
    Ok(entries)
}

async fn gdrive_mkdir(name: &str, parent_id: Option<&str>) -> Result<String, String> {
    let mut mk_args = vec![
        "mutate".to_string(),
        "mkdir".to_string(),
        name.to_string(),
        "--json".to_string(),
    ];
    if let Some(pid) = parent_id {
        mk_args.extend(["--parent".to_string(), pid.to_string()]);
    }
    let mk_raw = run_gdrive_cli_with_retry(&mk_args).await?;
    extract_gdrive_id_from_output(&mk_raw)
        .ok_or_else(|| format!("建立 Google Drive 資料夾「{name}」未回傳 ID：{mk_raw}"))
}

async fn gdrive_trash(item_id: &str) -> Result<(), String> {
    run_gdrive_cli_with_retry(&[
        "mutate".to_string(),
        "trash".to_string(),
        item_id.to_string(),
        "--json".to_string(),
    ])
    .await?;
    Ok(())
}

async fn gdrive_find_or_mkdir_root(
    name: &str,
    existing_id: Option<&str>,
    children_cache: &mut HashMap<String, Vec<DriveChildEntry>>,
) -> Result<String, String> {
    if let Some(id) = existing_id.map(str::trim).filter(|s| !s.is_empty()) {
        match gdrive_list_children(id).await {
            Ok(children) => {
                children_cache.insert(id.to_string(), children);
                return Ok(id.to_string());
            }
            Err(err) if is_gdrive_rate_limit_err(&err) => return Err(err),
            Err(_) => {
                // Folder ID 可能已被刪除或失效，改依名稱重新搜尋
            }
        }
    }

    let search_args = vec![
        "readonly".to_string(),
        "search".to_string(),
        "--name-exact".to_string(),
        name.to_string(),
        "--type".to_string(),
        "folder".to_string(),
        "--parent-id".to_string(),
        "root".to_string(),
        "--json".to_string(),
    ];
    let raw = run_gdrive_cli_with_retry(&search_args).await?;
    for item in extract_json_array(&raw, &["files", "items"]) {
        if let Some(id) = item.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            return Ok(id.to_string());
        }
    }

    let created_id = gdrive_mkdir(name, None).await?;
    children_cache.insert(created_id.clone(), Vec::new());
    Ok(created_id)
}

fn collect_local_rel_files_for_skip(dir: &Path, base_root: &Path, out: &mut Vec<String>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                collect_local_rel_files_for_skip(&path, base_root, out);
            } else if path.is_file() {
                if let Ok(rel) = path.strip_prefix(base_root) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
}

/// 純 Rust 執行 zdoc → Google Drive 完整雲端鏡像同步（新增缺檔、更新異動／大小不符檔、移至垃圾桶清理雲端多餘與重複項）
pub async fn exec_gdrive_sync_fast(
    repo_root: &Path,
    groups: Option<&[String]>,
) -> Result<String, String> {
    use std::collections::VecDeque;

    let t0 = Instant::now();
    let stage_root = repo_root.join(".nina-sui/gdrive_stage");
    let use_stage = stage_root.is_dir();
    let effective_root = if use_stage {
        stage_root.clone()
    } else {
        resolve_effective_zdoc_root(repo_root)
    };

    if !effective_root.is_dir() {
        return Ok(format!(
            "__NINA_SYNC_ERR__:本機 zdoc 目錄不存在（{}），已中止同步以保護雲端資料",
            effective_root.display()
        ));
    }

    let manifest_path = repo_root.join(".nina-sui/gdrive_stage_manifest.json");
    let stage_manifest: Option<GDriveStageManifest> = if use_stage && manifest_path.is_file() {
        fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<GDriveStageManifest>(&raw).ok())
    } else {
        None
    };

    let plan = build_sync_plan(repo_root, &effective_root, groups);
    let dirty_paths: HashSet<String> = if let Some(ref m) = stage_manifest {
        m.dirty_paths.clone()
    } else {
        plan.groups
            .iter()
            .flat_map(|g| g.files.iter())
            .filter(|f| f.status != "synced")
            .map(|f| f.relative_path.clone())
            .collect()
    };

    let effective_groups: Option<Vec<String>> = groups
        .filter(|g| !g.is_empty())
        .map(|g| g.to_vec())
        .or_else(|| stage_manifest.as_ref().and_then(|m| m.selected_groups.clone()));
    let selected_set: Option<HashSet<String>> = effective_groups
        .as_ref()
        .filter(|g| !g.is_empty())
        .map(|g| g.iter().cloned().collect());

    let mut sync_state = crate::gdrive_sync::load_sync_state(repo_root);
    let mut children_cache: HashMap<String, Vec<DriveChildEntry>> = HashMap::new();

    // 計算哪些資料夾路徑下確實有新增/修改/刪除的檔案（無異動且有快取 ID 的子資料夾直接跳過 ls，節省大量配額）
    let mut dirty_folder_prefixes: HashSet<String> = HashSet::new();
    for dp in &dirty_paths {
        dirty_folder_prefixes.insert(String::new());
        let parts: Vec<&str> = dp.split('/').collect();
        if parts.len() > 1 {
            let mut acc = String::new();
            for seg in &parts[..parts.len() - 1] {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(seg);
                dirty_folder_prefixes.insert(acc.clone());
            }
        }
    }
    // 若本機有刪檔（曾經同步過但現在不在 effective_root），也標記對應資料夾需要檢查
    for prev_rel in sync_state.synced_files.keys() {
        if !effective_root.join(prev_rel).is_file() {
            dirty_folder_prefixes.insert(String::new());
            let parts: Vec<&str> = prev_rel.split('/').collect();
            if parts.len() > 1 {
                let mut acc = String::new();
                for seg in &parts[..parts.len() - 1] {
                    if !acc.is_empty() {
                        acc.push('/');
                    }
                    acc.push_str(seg);
                    dirty_folder_prefixes.insert(acc.clone());
                }
            }
        }
    }

    let root_folder_id = match gdrive_find_or_mkdir_root(
        &plan.remote_folder_name,
        plan.remote_folder_id.as_deref(),
        &mut children_cache,
    )
    .await
    {
        Ok(id) => id,
        Err(err) => return Ok(format!("__NINA_SYNC_ERR__:{err}")),
    };

    sync_state.remote_folder_id = Some(root_folder_id.clone());
    sync_state
        .remote_folder_id_cache
        .insert(String::new(), root_folder_id.clone());
    let _ = crate::gdrive_sync::save_sync_state(repo_root, &sync_state);

    let mut uploaded_count = 0usize;
    let mut updated_count = 0usize;
    let mut created_dirs_count = 0usize;
    let mut trashed_count = 0usize;
    let mut matched_count = 0usize;
    let mut reconciled_paths: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let marker_file = repo_root.join(".nina-sui/gdrive_last_uploaded.json");

    // 遞迴廣度優先比對本地與雲端每一個資料夾
    // tuple: (local_dir, rel_prefix, remote_folder_id, is_root)
    let mut queue: VecDeque<(PathBuf, String, String, bool)> = VecDeque::new();
    queue.push_back((effective_root.clone(), String::new(), root_folder_id.clone(), true));

    let mut hit_rate_limit = false;
    while let Some((local_dir, rel_prefix, remote_dir_id, is_root)) = queue.pop_front() {
        if hit_rate_limit {
            break;
        }

        let remote_children = if let Some(cached) = children_cache.remove(&remote_dir_id) {
            cached
        } else {
            match gdrive_list_children(&remote_dir_id).await {
                Ok(list) => list,
                Err(e) => {
                    errors.push(format!(
                        "{}: 無法讀取雲端目錄：{e}",
                        if rel_prefix.is_empty() { "zdoc" } else { &rel_prefix }
                    ));
                    if is_gdrive_rate_limit_err(&e) {
                        hit_rate_limit = true;
                    }
                    continue;
                }
            }
        };

        let mut remote_by_name: HashMap<String, Vec<DriveChildEntry>> = HashMap::new();
        for entry in remote_children {
            remote_by_name
                .entry(entry.name.clone())
                .or_default()
                .push(entry);
        }

        let mut local_dirs: Vec<(String, PathBuf)> = Vec::new();
        let mut local_files: Vec<(String, PathBuf)> = Vec::new();
        if let Ok(read_dir) = fs::read_dir(&local_dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if path.is_dir() {
                    if is_root {
                        if let Some(ref set) = selected_set {
                            let gid = format!("zdoc/{name}");
                            if !set.contains(&gid) && !set.contains(&name) {
                                continue;
                            }
                        }
                    }
                    local_dirs.push((name, path));
                } else if path.is_file() {
                    if is_root {
                        if let Some(ref set) = selected_set {
                            if !set.contains("zdoc") && !set.contains("(根目錄檔案)") {
                                continue;
                            }
                        }
                    }
                    local_files.push((name, path));
                }
            }
        }
        local_dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        local_files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        let mut handled_names: HashSet<String> = HashSet::new();

        // 1. 處理本機子資料夾（對齊現有雲端資料夾、清掉同名重複/衝突檔、缺少則建立）
        for (dir_name, dir_path) in local_dirs {
            handled_names.insert(dir_name.clone());
            let sub_rel = if rel_prefix.is_empty() {
                dir_name.clone()
            } else {
                format!("{rel_prefix}/{dir_name}")
            };

            let mut keep_folder_id: Option<String> = None;
            if let Some(existing_list) = remote_by_name.remove(&dir_name) {
                for item in existing_list {
                    if item.is_folder && keep_folder_id.is_none() {
                        keep_folder_id = Some(item.id);
                    } else {
                        // 重複資料夾或同名檔案衝突 → 移至垃圾桶
                        match gdrive_trash(&item.id).await {
                            Ok(()) => trashed_count += 1,
                            Err(e) => {
                                errors.push(format!("{sub_rel}（清理重複項）: {e}"));
                                if is_gdrive_rate_limit_err(&e) {
                                    hit_rate_limit = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if hit_rate_limit {
                break;
            }

            let target_dir_id = match keep_folder_id {
                Some(fid) => fid,
                None => match gdrive_mkdir(&dir_name, Some(&remote_dir_id)).await {
                    Ok(fid) => {
                        created_dirs_count += 1;
                        children_cache.insert(fid.clone(), Vec::new());
                        fid
                    }
                    Err(e) => {
                        errors.push(format!("{sub_rel}: {e}"));
                        if is_gdrive_rate_limit_err(&e) {
                            hit_rate_limit = true;
                            break;
                        }
                        continue;
                    }
                },
            };
            let was_cached = sync_state.remote_folder_id_cache.contains_key(&sub_rel);
            sync_state
                .remote_folder_id_cache
                .insert(sub_rel.clone(), target_dir_id.clone());

            // 增量快路徑：此子資料夾已建立過雲端快取，且其下沒有任何新增/修改/刪除的檔案 → 跳過 ls 節省配額
            if was_cached && !dirty_folder_prefixes.contains(&sub_rel) {
                let mut skipped_files: Vec<String> = Vec::new();
                collect_local_rel_files_for_skip(&dir_path, &effective_root, &mut skipped_files);
                if skipped_files
                    .iter()
                    .all(|rel| sync_state.synced_files.contains_key(rel))
                {
                    matched_count += skipped_files.len();
                    reconciled_paths.extend(skipped_files);
                    continue;
                }
            }
            queue.push_back((dir_path, sub_rel, target_dir_id, false));
        }

        if hit_rate_limit {
            break;
        }

        // 2. 處理本機檔案（缺少則上傳、有異動或檔案大小不符則覆寫更新、其餘標記已一致；清掉同名重複項）
        for (file_name, file_path) in local_files {
            handled_names.insert(file_name.clone());
            let rel_path = if rel_prefix.is_empty() {
                file_name.clone()
            } else {
                format!("{rel_prefix}/{file_name}")
            };
            let local_size = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);

            let mut keep_file: Option<DriveChildEntry> = None;
            if let Some(existing_list) = remote_by_name.remove(&file_name) {
                for item in existing_list {
                    if !item.is_folder && keep_file.is_none() {
                        keep_file = Some(item);
                    } else {
                        match gdrive_trash(&item.id).await {
                            Ok(()) => trashed_count += 1,
                            Err(e) => {
                                errors.push(format!("{rel_path}（清理重複項）: {e}"));
                                if is_gdrive_rate_limit_err(&e) {
                                    hit_rate_limit = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if hit_rate_limit {
                break;
            }

            let phys_str = file_path.to_string_lossy().to_string();
            let op_res = if let Some(existing) = keep_file {
                let size_mismatch = existing.size.map(|s| s != local_size).unwrap_or(true);
                let is_dirty = dirty_paths.contains(&rel_path);
                if is_dirty || size_mismatch {
                    match run_gdrive_cli_with_retry(&[
                        "mutate".to_string(),
                        "update".to_string(),
                        existing.id,
                        phys_str,
                        "--json".to_string(),
                    ])
                    .await
                    {
                        Ok(_) => {
                            updated_count += 1;
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                } else {
                    matched_count += 1;
                    Ok(())
                }
            } else {
                match run_gdrive_cli_with_retry(&[
                    "mutate".to_string(),
                    "upload".to_string(),
                    phys_str,
                    "--parent".to_string(),
                    remote_dir_id.clone(),
                    "--json".to_string(),
                ])
                .await
                {
                    Ok(_) => {
                        uploaded_count += 1;
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            };

            match op_res {
                Ok(()) => {
                    reconciled_paths.push(rel_path);
                    if use_stage {
                        let _ = fs::write(
                            &marker_file,
                            serde_json::to_string(&reconciled_paths).unwrap_or_default(),
                        );
                    }
                }
                Err(e) => {
                    errors.push(format!("{rel_path}: {e}"));
                    if is_gdrive_rate_limit_err(&e) {
                        hit_rate_limit = true;
                        break;
                    }
                }
            }
        }

        if hit_rate_limit {
            break;
        }

        // 3. 清理雲端多餘項目（本機已刪除或更名者 → 移至 Google Drive 垃圾桶，可隨時救回）
        for (orphan_name, entries) in remote_by_name {
            if handled_names.contains(&orphan_name) {
                continue;
            }
            if is_root {
                if let Some(ref set) = selected_set {
                    // 僅同步部分類群時，不動未勾選的其他頂層類群
                    let gid = format!("zdoc/{orphan_name}");
                    let is_root_file = entries.iter().all(|e| !e.is_folder);
                    let in_scope = if is_root_file {
                        set.contains("zdoc") || set.contains("(根目錄檔案)")
                    } else {
                        set.contains(&gid) || set.contains(&orphan_name)
                    };
                    if !in_scope {
                        continue;
                    }
                }
            }
            for item in entries {
                let orphan_rel = if rel_prefix.is_empty() {
                    orphan_name.clone()
                } else {
                    format!("{rel_prefix}/{orphan_name}")
                };
                match gdrive_trash(&item.id).await {
                    Ok(()) => trashed_count += 1,
                    Err(e) => {
                        errors.push(format!("{orphan_rel}（移至垃圾桶）: {e}"));
                        if is_gdrive_rate_limit_err(&e) {
                            hit_rate_limit = true;
                            break;
                        }
                    }
                }
            }
            if hit_rate_limit {
                break;
            }
        }
    }

    // 先儲存更新後的遠端資料夾快取
    let _ = crate::gdrive_sync::save_sync_state(repo_root, &sync_state);

    if use_stage {
        let _ = fs::write(
            &marker_file,
            serde_json::to_string(&reconciled_paths).unwrap_or_default(),
        );
    } else if errors.is_empty() || !reconciled_paths.is_empty() {
        let _ = mark_synced(repo_root, &effective_root, groups, Some(&reconciled_paths));
        // 重新載入並保留 folder cache
        sync_state = crate::gdrive_sync::load_sync_state(repo_root);
    }

    // 同步可攜式工作區單檔快照（nina-sui-workspace-bundle.json）：未變更 0 次 API、有變更僅 1 次 API
    let mut ws_suffix = String::new();
    if !hit_rate_limit {
        if let Ok((bundle_json, bundle_hash, item_count)) =
            crate::gdrive_sync::export_portable_workspace_bundle(repo_root)
        {
            if item_count > 0 {
                let unchanged = sync_state.workspace_bundle_hash.as_deref()
                    == Some(bundle_hash.as_str())
                    && sync_state.workspace_bundle_file_id.is_some();
                if unchanged {
                    ws_suffix = format!(" + 工作區設定未變更（0 API，涵蓋 {item_count} 項）");
                } else {
                    let bundle_tmp = repo_root
                        .join(".nina-sui")
                        .join(crate::gdrive_sync::PORTABLE_WORKSPACE_BUNDLE_FILENAME);
                    if fs::write(&bundle_tmp, &bundle_json).is_ok() {
                        let tmp_str = bundle_tmp.to_string_lossy().to_string();
                        let mut uploaded_or_updated_id: Option<String> = None;

                        // 1. 若有快取 file_id，直接 1 次 API 原地更新
                        if let Some(existing_fid) = sync_state.workspace_bundle_file_id.clone() {
                            match run_gdrive_cli_with_retry(&[
                                "mutate".to_string(),
                                "update".to_string(),
                                existing_fid.clone(),
                                tmp_str.clone(),
                                "--json".to_string(),
                            ])
                            .await
                            {
                                Ok(_) => {
                                    uploaded_or_updated_id = Some(existing_fid);
                                }
                                Err(e) if is_gdrive_rate_limit_err(&e) => {
                                    errors.push(format!("工作區快照更新: {e}"));
                                    hit_rate_limit = true;
                                }
                                Err(_) => {
                                    // 檔案 ID 可能已被雲端移除，改走資料夾尋找/上傳流程
                                }
                            }
                        }

                        // 2. 尚未更新成功且未觸發限流：尋找/建立工作區資料夾並上傳或更新單檔快照
                        if uploaded_or_updated_id.is_none() && !hit_rate_limit {
                            let mut ws_cache: HashMap<String, Vec<DriveChildEntry>> =
                                HashMap::new();
                            if let Ok(ws_folder_id) = gdrive_find_or_mkdir_root(
                                crate::gdrive_sync::PORTABLE_WORKSPACE_DRIVE_FOLDER,
                                sync_state.workspace_folder_id.as_deref(),
                                &mut ws_cache,
                            )
                            .await
                            {
                                sync_state.workspace_folder_id = Some(ws_folder_id.clone());
                                let ws_children = if let Some(c) = ws_cache.remove(&ws_folder_id) {
                                    c
                                } else {
                                    gdrive_list_children(&ws_folder_id)
                                        .await
                                        .unwrap_or_default()
                                };
                                let existing_bundle = ws_children.into_iter().find(|c| {
                                    !c.is_folder
                                        && c.name
                                            == crate::gdrive_sync::PORTABLE_WORKSPACE_BUNDLE_FILENAME
                                });
                                let res = if let Some(existing) = existing_bundle {
                                    run_gdrive_cli_with_retry(&[
                                        "mutate".to_string(),
                                        "update".to_string(),
                                        existing.id.clone(),
                                        tmp_str.clone(),
                                        "--json".to_string(),
                                    ])
                                    .await
                                    .map(|_| existing.id)
                                } else {
                                    run_gdrive_cli_with_retry(&[
                                        "mutate".to_string(),
                                        "upload".to_string(),
                                        tmp_str.clone(),
                                        "--parent".to_string(),
                                        ws_folder_id.clone(),
                                        "--json".to_string(),
                                    ])
                                    .await
                                    .and_then(|raw| {
                                        extract_gdrive_id_from_output(&raw).ok_or_else(|| {
                                            "上傳工作區快照未回傳檔案 ID".to_string()
                                        })
                                    })
                                };
                                match res {
                                    Ok(fid) => {
                                        uploaded_or_updated_id = Some(fid);
                                    }
                                    Err(e) => {
                                        errors.push(format!("工作區快照同步: {e}"));
                                    }
                                }
                            }
                        }

                        if let Some(fid) = uploaded_or_updated_id {
                            sync_state.workspace_bundle_file_id = Some(fid);
                            sync_state.workspace_bundle_hash = Some(bundle_hash);
                            let _ = crate::gdrive_sync::save_sync_state(repo_root, &sync_state);
                            ws_suffix = format!(" + 工作區單檔快照（{item_count} 項）");
                        }
                        let _ = fs::remove_file(&bundle_tmp);
                    }
                }
            }
        }
    }

    let total_ms = t0.elapsed().as_millis();
    if errors.is_empty() {
        Ok(format!(
            "__NINA_SYNC_OK__:已完成 zdoc 雲端完全鏡像同步（上傳 {uploaded_count}、更新 {updated_count}、新建資料夾 {created_dirs_count}、移至垃圾桶 {trashed_count}、已一致 {matched_count}{ws_suffix}；目標「{}」，API {total_ms}ms）",
            plan.remote_folder_name
        ))
    } else if uploaded_count == 0 && updated_count == 0 && trashed_count == 0 && matched_count == 0 {
        Ok(format!(
            "__NINA_SYNC_ERR__:Google Drive 鏡像同步失敗：{}",
            errors[0]
        ))
    } else {
        Ok(format!(
            "__NINA_SYNC_OK__:Google Drive 鏡像同步部分完成（上傳 {uploaded_count}、更新 {updated_count}、移至垃圾桶 {trashed_count}、已一致 {matched_count}{ws_suffix}、錯誤 {}：{}）",
            errors.len(),
            errors[0]
        ))
    }
}

async fn download_gdrive_folder_recursive(
    remote_folder_id: &str,
    local_dir: &Path,
) -> Result<usize, String> {
    use std::collections::VecDeque;

    fs::create_dir_all(local_dir)
        .map_err(|e| format!("建立本機目錄失敗（{}）：{e}", local_dir.display()))?;
    let mut downloaded = 0usize;
    let mut q: VecDeque<(String, PathBuf)> = VecDeque::new();
    q.push_back((remote_folder_id.to_string(), local_dir.to_path_buf()));

    while let Some((cur_id, cur_local)) = q.pop_front() {
        let children = gdrive_list_children(&cur_id).await?;
        for child in children {
            let safe_name = child
                .name
                .trim()
                .replace(['/', '\\'], "_");
            if safe_name.is_empty() || safe_name.starts_with('.') {
                continue;
            }
            let target_path = cur_local.join(&safe_name);
            if child.is_folder {
                fs::create_dir_all(&target_path)
                    .map_err(|e| format!("建立子目錄失敗（{safe_name}）：{e}"))?;
                q.push_back((child.id, target_path));
            } else {
                let target_str = target_path.to_string_lossy().to_string();
                let res = run_gdrive_cli_with_retry(&[
                    "readonly".to_string(),
                    "download".to_string(),
                    child.id.clone(),
                    "-o".to_string(),
                    target_str,
                ])
                .await;
                if res.is_ok() {
                    downloaded += 1;
                }
            }
        }
    }
    Ok(downloaded)
}

/// 從 Google Drive 一鍵拉取還原 zdoc + 跨電腦可攜式工作區設定（還原前自動備份本機 .nina-sui/ 且保留本機 PAT）
pub async fn exec_gdrive_restore_fast(repo_root: &Path) -> Result<String, String> {
    let t0 = Instant::now();
    let effective_zdoc = resolve_effective_zdoc_root(repo_root);
    let plan = build_sync_plan(repo_root, &effective_zdoc, None);

    let mut cache: HashMap<String, Vec<DriveChildEntry>> = HashMap::new();
    let zdoc_folder_id = match gdrive_find_or_mkdir_root(
        &plan.remote_folder_name,
        plan.remote_folder_id.as_deref(),
        &mut cache,
    )
    .await
    {
        Ok(id) => id,
        Err(e) => {
            return Ok(format!(
                "__NINA_SYNC_ERR__:無法尋找 Google Drive 備份資料夾「{}」：{e}",
                plan.remote_folder_name
            ));
        }
    };

    let zdoc_downloaded = match download_gdrive_folder_recursive(&zdoc_folder_id, &effective_zdoc).await {
        Ok(n) => n,
        Err(e) => {
            return Ok(format!("__NINA_SYNC_ERR__:下載 zdoc 備份失敗：{e}"));
        }
    };

    // 拉取工作區可攜資料（優先讀取單檔快照 nina-sui-workspace-bundle.json，向後相容舊版多檔備份）
    let mut ws_restored = 0usize;
    if let Ok(root_list) = gdrive_list_children("root").await {
        if let Some(ws_entry) = root_list.into_iter().find(|e| {
            e.is_folder
                && e.name
                    .eq_ignore_ascii_case(crate::gdrive_sync::PORTABLE_WORKSPACE_DRIVE_FOLDER)
        }) {
            let ws_children = gdrive_list_children(&ws_entry.id).await.unwrap_or_default();
            if let Some(bundle_file) = ws_children.iter().find(|c| {
                !c.is_folder
                    && c.name == crate::gdrive_sync::PORTABLE_WORKSPACE_BUNDLE_FILENAME
            }) {
                let bundle_tmp = repo_root.join(".nina-sui/gdrive_restore_bundle.tmp.json");
                let dl = run_gdrive_cli_with_retry(&[
                    "readonly".to_string(),
                    "download".to_string(),
                    bundle_file.id.clone(),
                    "-o".to_string(),
                    bundle_tmp.to_string_lossy().to_string(),
                ])
                .await;
                if dl.is_ok() {
                    if let Ok(raw) = fs::read_to_string(&bundle_tmp) {
                        ws_restored = crate::gdrive_sync::import_portable_workspace_bundle(
                            repo_root, &raw,
                        )
                        .unwrap_or(0);
                    }
                }
                let _ = fs::remove_file(&bundle_tmp);
            } else {
                let ws_tmp = repo_root.join(".nina-sui/gdrive_restore_ws_tmp");
                let _ = fs::remove_dir_all(&ws_tmp);
                if download_gdrive_folder_recursive(&ws_entry.id, &ws_tmp)
                    .await
                    .is_ok()
                {
                    ws_restored =
                        crate::gdrive_sync::import_portable_workspace_data(repo_root, &ws_tmp)
                            .unwrap_or(0);
                }
                let _ = fs::remove_dir_all(&ws_tmp);
            }
        }
    }

    let _ = mark_synced(repo_root, &effective_zdoc, None, None);
    let total_ms = t0.elapsed().as_millis();
    Ok(format!(
        "__NINA_SYNC_OK__:已從 Google Drive 一鍵還原（zdoc {zdoc_downloaded} 檔、工作區設定 {ws_restored} 檔；本機舊檔已自動備份於 .nina-sui/backup-*，耗時 {total_ms}ms）"
    ))
}

/// 產出並增量同步跨端知識庫 `nina-sui-wiki/` 至 Google Drive（未變更檔 0 API 呼叫）
pub async fn exec_wiki_sync_fast(repo_root: &Path) -> Result<String, String> {
    let t0 = Instant::now();
    let effective_zdoc = resolve_effective_zdoc_root(repo_root);
    let stage_dir = repo_root.join(".nina-sui/wiki_stage");
    let exported = match crate::gdrive_sync::build_nina_wiki_export(
        repo_root,
        &effective_zdoc,
        &stage_dir,
    ) {
        Ok(list) => list,
        Err(e) => return Ok(format!("__NINA_SYNC_ERR__:產出 nina-sui-wiki 失敗：{e}")),
    };

    let mut sync_state = crate::gdrive_sync::load_sync_state(repo_root);
    let mut cache: HashMap<String, Vec<DriveChildEntry>> = HashMap::new();
    let wiki_root_id = match gdrive_find_or_mkdir_root(
        crate::gdrive_sync::NINA_WIKI_DRIVE_FOLDER,
        sync_state.wiki_folder_id.as_deref(),
        &mut cache,
    )
    .await
    {
        Ok(id) => id,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage_dir);
            return Ok(format!("__NINA_SYNC_ERR__:建立/讀取 nina-sui-wiki 資料夾失敗：{e}"));
        }
    };
    sync_state.wiki_folder_id = Some(wiki_root_id.clone());

    let root_children = if let Some(c) = cache.remove(&wiki_root_id) {
        c
    } else {
        gdrive_list_children(&wiki_root_id).await.unwrap_or_default()
    };

    // 確保 04-INBOX-UPDATES 子資料夾存在
    let inbox_folder_id = match root_children
        .iter()
        .find(|c| c.is_folder && c.name == "04-INBOX-UPDATES")
    {
        Some(existing) => existing.id.clone(),
        None => match gdrive_mkdir("04-INBOX-UPDATES", Some(&wiki_root_id)).await {
            Ok(id) => id,
            Err(e) => {
                let _ = fs::remove_dir_all(&stage_dir);
                return Ok(format!("__NINA_SYNC_ERR__:建立 04-INBOX-UPDATES 失敗：{e}"));
            }
        },
    };
    let inbox_children = gdrive_list_children(&inbox_folder_id)
        .await
        .unwrap_or_default();

    let mut uploaded = 0usize;
    let mut updated = 0usize;
    let mut skipped = 0usize;
    let mut errors: Vec<String> = Vec::new();

    for (rel_path, phys_path, content_hash) in exported {
        let unchanged = sync_state
            .wiki_file_hashes
            .get(&rel_path)
            .map(|h| h == &content_hash)
            .unwrap_or(false)
            && sync_state.wiki_file_ids.contains_key(&rel_path);
        if unchanged {
            skipped += 1;
            continue;
        }

        let (parent_id, file_name, parent_children) =
            if let Some(rest) = rel_path.strip_prefix("04-INBOX-UPDATES/") {
                (&inbox_folder_id, rest, &inbox_children)
            } else {
                (&wiki_root_id, rel_path.as_str(), &root_children)
            };

        let existing_id = sync_state
            .wiki_file_ids
            .get(&rel_path)
            .cloned()
            .or_else(|| {
                parent_children
                    .iter()
                    .find(|c| !c.is_folder && c.name == file_name)
                    .map(|c| c.id.clone())
            });

        let phys_str = phys_path.to_string_lossy().to_string();
        let res = if let Some(fid) = existing_id {
            match run_gdrive_cli_with_retry(&[
                "mutate".to_string(),
                "update".to_string(),
                fid.clone(),
                phys_str.clone(),
                "--json".to_string(),
            ])
            .await
            {
                Ok(_) => {
                    updated += 1;
                    Ok(fid)
                }
                Err(e) if is_gdrive_rate_limit_err(&e) => Err(e),
                Err(_) => {
                    // 舊 file_id 失效時改重新上傳
                    run_gdrive_cli_with_retry(&[
                        "mutate".to_string(),
                        "upload".to_string(),
                        phys_str,
                        "--parent".to_string(),
                        parent_id.clone(),
                        "--json".to_string(),
                    ])
                    .await
                    .and_then(|raw| {
                        uploaded += 1;
                        extract_gdrive_id_from_output(&raw)
                            .ok_or_else(|| format!("上傳 {rel_path} 未回傳 ID"))
                    })
                }
            }
        } else {
            run_gdrive_cli_with_retry(&[
                "mutate".to_string(),
                "upload".to_string(),
                phys_str,
                "--parent".to_string(),
                parent_id.clone(),
                "--json".to_string(),
            ])
            .await
            .and_then(|raw| {
                uploaded += 1;
                extract_gdrive_id_from_output(&raw)
                    .ok_or_else(|| format!("上傳 {rel_path} 未回傳 ID"))
            })
        };

        match res {
            Ok(fid) => {
                sync_state.wiki_file_ids.insert(rel_path.clone(), fid);
                sync_state
                    .wiki_file_hashes
                    .insert(rel_path.clone(), content_hash);
            }
            Err(e) => {
                errors.push(format!("{rel_path}: {e}"));
                if is_gdrive_rate_limit_err(&e) {
                    break;
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&stage_dir);
    sync_state.last_wiki_synced_at = Some(Utc::now().to_rfc3339());
    let _ = crate::gdrive_sync::save_sync_state(repo_root, &sync_state);

    let ms = t0.elapsed().as_millis();
    if errors.is_empty() {
        Ok(format!(
            "__NINA_SYNC_OK__:已完成 nina-sui-wiki 跨端知識庫同步（上傳 {uploaded}、更新 {updated}、未變更跳過 {skipped}；Folder ID: {wiki_root_id}，耗時 {ms}ms）"
        ))
    } else {
        Ok(format!(
            "__NINA_SYNC_ERR__:nina-sui-wiki 同步發生錯誤（成功 {}、錯誤 {}）：{}",
            uploaded + updated + skipped,
            errors.len(),
            errors[0]
        ))
    }
}

/// 從 Google Drive 拉取遠端 Antigravity 寫入的 `nina-sui-wiki/04-INBOX-UPDATES/*.md` 至本地 `zdoc/inbox/`
pub async fn exec_wiki_pull_inbox_fast(repo_root: &Path) -> Result<String, String> {
    let t0 = Instant::now();
    let effective_zdoc = resolve_effective_zdoc_root(repo_root);
    let local_inbox = effective_zdoc.join("inbox");
    let sync_state = crate::gdrive_sync::load_sync_state(repo_root);
    let mut cache: HashMap<String, Vec<DriveChildEntry>> = HashMap::new();

    let wiki_root_id = match gdrive_find_or_mkdir_root(
        crate::gdrive_sync::NINA_WIKI_DRIVE_FOLDER,
        sync_state.wiki_folder_id.as_deref(),
        &mut cache,
    )
    .await
    {
        Ok(id) => id,
        Err(e) => return Ok(format!("__NINA_SYNC_ERR__:找不到 nina-sui-wiki 資料夾：{e}")),
    };

    let root_children = if let Some(c) = cache.remove(&wiki_root_id) {
        c
    } else {
        gdrive_list_children(&wiki_root_id).await.unwrap_or_default()
    };

    let Some(inbox_entry) = root_children
        .into_iter()
        .find(|c| c.is_folder && c.name == "04-INBOX-UPDATES")
    else {
        return Ok("__NINA_SYNC_OK__:雲端尚無 04-INBOX-UPDATES 遠端回寫紀錄（0 檔）".to_string());
    };

    let inbox_files = match gdrive_list_children(&inbox_entry.id).await {
        Ok(list) => list,
        Err(e) => return Ok(format!("__NINA_SYNC_ERR__:讀取 04-INBOX-UPDATES 失敗：{e}")),
    };

    let _ = fs::create_dir_all(&local_inbox);
    let mut pulled = 0usize;
    for f in inbox_files {
        if f.is_folder || f.name.eq_ignore_ascii_case("README.md") || f.name.starts_with('.') {
            continue;
        }
        let safe_name = f.name.replace(['/', '\\'], "_");
        let dst = local_inbox.join(&safe_name);
        let res = run_gdrive_cli_with_retry(&[
            "readonly".to_string(),
            "download".to_string(),
            f.id,
            "-o".to_string(),
            dst.to_string_lossy().to_string(),
        ])
        .await;
        if res.is_ok() {
            pulled += 1;
        }
    }

    let ms = t0.elapsed().as_millis();
    Ok(format!(
        "__NINA_SYNC_OK__:已從 nina-sui-wiki/04-INBOX-UPDATES 拉取 {pulled} 份遠端回寫筆記至 zdoc/inbox/（耗時 {ms}ms）"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn mcp_initialize_list_and_call_tools_work() {
        let dir = tempdir().unwrap();

        let init = handle_mcp_request(
            dir.path(),
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "nina-sui");

        let list = handle_mcp_request(
            dir.path(),
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        )
        .unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 6);

        let status = handle_mcp_request(
            dir.path(),
            &json!({
                "jsonrpc":"2.0",
                "id":3,
                "method":"tools/call",
                "params":{"name":"nina_get_sync_status","arguments":{"month":"2026-12"}}
            }),
        )
        .unwrap();
        let text = status["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("tokenQuota"));
        assert!(text.contains("calendar"));
    }

    #[test]
    fn extract_gdrive_id_handles_json_and_plain_text() {
        assert_eq!(
            extract_gdrive_id_from_output("Created folder: nina-sui (ID: 14T-kDQEm8vxj72BXXitdMhfzE8hOS7b8)").as_deref(),
            Some("14T-kDQEm8vxj72BXXitdMhfzE8hOS7b8")
        );
        assert_eq!(
            extract_gdrive_id_from_output(r#"{"id":"1ejKX_JwWIFsp6ByNDyg7tK9zgA9yvMGe","name":"zdoc"}"#).as_deref(),
            Some("1ejKX_JwWIFsp6ByNDyg7tK9zgA9yvMGe")
        );
    }

    #[test]
    fn parse_agy_usage_json_extracts_live_five_hour_and_weekly_buckets() {
        let sample = r#"{
          "conversation_id": "",
          "status": "SUCCESS",
          "usage": { "total_tokens": 0 },
          "command": {
            "name": "usage",
            "data": {
              "groups": [
                {
                  "name": "Gemini Models",
                  "description": "Models within this group: Gemini 4 Neon, Gemini 4 Carbon",
                  "buckets": [
                    {
                      "id": "gemini-weekly",
                      "name": "Weekly Limit Remaining",
                      "description": "You have used some of your weekly limit.",
                      "window": "weekly",
                      "remaining_fraction": 0.8493934,
                      "reset_time": "2026-12-14T02:41:49Z"
                    },
                    {
                      "id": "gemini-5h",
                      "name": "Five Hour Limit Remaining",
                      "description": "You have used some of your 5-hour limit.",
                      "window": "5h",
                      "remaining_fraction": 0.8998,
                      "reset_time": "2026-12-07T12:41:49Z"
                    }
                  ]
                },
                {
                  "name": "Claude and GPT models",
                  "description": "",
                  "buckets": [
                    {
                      "id": "3p-5h",
                      "name": "Five Hour Limit Remaining",
                      "description": "",
                      "window": "5h",
                      "remaining_fraction": 1.0,
                      "reset_time": "1970-01-01T00:00:00Z"
                    }
                  ]
                }
              ]
            }
          }
        }"#;

        let groups = parse_agy_usage_json(sample).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "Gemini Models");
        assert_eq!(groups[0].buckets[0].remaining_percent, 84.9);
        assert_eq!(groups[0].buckets[1].id, "gemini-5h");
        assert_eq!(groups[0].buckets[1].remaining_percent, 90.0);
        assert_eq!(
            groups[0].buckets[1].reset_time.as_deref(),
            Some("2026-12-07T12:41:49Z")
        );
        // Epoch 1970-01-01 should be normalized to None
        assert_eq!(groups[1].buckets[0].remaining_percent, 100.0);
        assert_eq!(groups[1].buckets[0].reset_time, None);

        // Unauthenticated error detection
        let err = parse_agy_usage_json("Error: Please sign in to view account usage").unwrap_err();
        assert_eq!(err, "NOT_SIGNED_IN");
    }

    #[test]
    fn parse_agy_mcp_list_handles_text_and_json() {
        let text = "Configured MCP servers:\n- nina-sui: connected\n- github: enabled\n";
        let list = parse_agy_mcp_list(text);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "nina-sui");
        assert_eq!(list[0].status, "connected");
        assert_eq!(list[1].name, "github");
    }
}
