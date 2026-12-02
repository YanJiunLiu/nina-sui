use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const ANTIGRAVITY_HOOK_KEY: &str = "nina-sui-capture";
pub const DEFAULT_HOOK_SERVER_URL: &str = "http://127.0.0.1:4173";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HooksInstallStatus {
    pub installed: bool,
    pub config_path: String,
    pub scope: String,
}

/// 取得目標 hooks.json 路徑（project=true 時寫入 `<project>/.agents/hooks.json`，否則 `~/.gemini/config/hooks.json`）
pub fn resolve_hooks_config_path(project_root: Option<&Path>) -> std::io::Result<PathBuf> {
    if let Some(root) = project_root {
        return Ok(root.join(".agents/hooks.json"));
    }
    let base_dirs =
        BaseDirs::new().ok_or_else(|| std::io::Error::other("無法取得使用者家目錄"))?;
    Ok(base_dirs.home_dir().join(".gemini/config/hooks.json"))
}

/// 安裝 Antigravity 生命週期 Hooks，主動將 Gemini 任務進度與靜態產出推送至 nina-sui
pub fn install_antigravity_hooks(
    binary_path: &Path,
    project_root: Option<&Path>,
    server_url: Option<&str>,
) -> std::io::Result<PathBuf> {
    let abs_bin = if binary_path.is_absolute() {
        binary_path.to_path_buf()
    } else {
        std::env::current_dir()?.join(binary_path)
    };
    let hooks_path = resolve_hooks_config_path(project_root)?;
    let url = server_url.unwrap_or(DEFAULT_HOOK_SERVER_URL);
    update_hooks_config_file(&hooks_path, ANTIGRAVITY_HOOK_KEY, &abs_bin, url)?;
    Ok(hooks_path)
}

/// 在 nina-sui 與 Antigravity 皆已啟動／就緒時，自動確保全域 Hooks 已掛載並指向目前的 server_url
pub fn ensure_antigravity_hooks_installed(server_url: &str) -> std::io::Result<PathBuf> {
    let current_exe = std::env::current_exe()?;
    install_antigravity_hooks(&current_exe, None, Some(server_url))
}

/// 移除已安裝的 Antigravity Hooks
pub fn uninstall_antigravity_hooks(project_root: Option<&Path>) -> std::io::Result<(PathBuf, bool)> {
    let hooks_path = resolve_hooks_config_path(project_root)?;
    let removed = remove_hooks_entry(&hooks_path, ANTIGRAVITY_HOOK_KEY)?;
    Ok((hooks_path, removed))
}

/// 檢查目前 Antigravity Hooks 安裝狀態（優先檢查專案，再檢查全域）
pub fn antigravity_hooks_status(project_root: Option<&Path>) -> HooksInstallStatus {
    if let Some(root) = project_root {
        let proj_path = root.join(".agents/hooks.json");
        if is_hook_installed_in(&proj_path, ANTIGRAVITY_HOOK_KEY) {
            return HooksInstallStatus {
                installed: true,
                config_path: proj_path.to_string_lossy().to_string(),
                scope: "project".to_string(),
            };
        }
    }

    if let Ok(global_path) = resolve_hooks_config_path(None) {
        let installed = is_hook_installed_in(&global_path, ANTIGRAVITY_HOOK_KEY);
        return HooksInstallStatus {
            installed,
            config_path: global_path.to_string_lossy().to_string(),
            scope: "global".to_string(),
        };
    }

    HooksInstallStatus {
        installed: false,
        config_path: "~/.gemini/config/hooks.json".to_string(),
        scope: "global".to_string(),
    }
}

pub fn is_hook_installed_in(path: &Path, hook_name: &str) -> bool {
    if !path.is_file() {
        return false;
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| v.get(hook_name).cloned())
        .is_some()
}

pub fn update_hooks_config_file(
    path: &Path,
    hook_name: &str,
    binary_path: &Path,
    server_url: &str,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut root_val: Value = if path.is_file() {
        let content = fs::read_to_string(path)?;
        serde_json::from_str(&content).unwrap_or_else(|_| json!({}))
    } else {
        json!({})
    };

    if !root_val.is_object() {
        root_val = json!({});
    }

    let bin_str = binary_path.to_string_lossy();
    let command = if bin_str.contains(' ') {
        format!("\"{bin_str}\" hook-ingest --url {server_url}")
    } else {
        format!("{bin_str} hook-ingest --url {server_url}")
    };

    let handler = json!({
        "type": "command",
        "command": command,
        "timeout": 5
    });

    let hook_spec = json!({
        "enabled": true,
        "SessionStart": [handler.clone()],
        "PreInvocation": [handler.clone()],
        "PreToolUse": [
            {
                "matcher": "*",
                "hooks": [handler.clone()]
            }
        ],
        "PostToolUse": [
            {
                "matcher": "*",
                "hooks": [handler.clone()]
            }
        ],
        "PostInvocation": [handler.clone()],
        "Stop": [handler]
    });

    root_val
        .as_object_mut()
        .unwrap()
        .insert(hook_name.to_string(), hook_spec);

    let formatted = serde_json::to_string_pretty(&root_val)
        .map_err(|e| std::io::Error::other(format!("序列化 hooks.json 失敗: {e}")))?;
    fs::write(path, formatted)?;
    Ok(())
}

pub fn remove_hooks_entry(path: &Path, hook_name: &str) -> std::io::Result<bool> {
    if !path.is_file() {
        return Ok(false);
    }

    let content = fs::read_to_string(path)?;
    let mut root_val: Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };

    let removed = root_val
        .as_object_mut()
        .and_then(|obj| obj.remove(hook_name))
        .is_some();

    if removed {
        let formatted = serde_json::to_string_pretty(&root_val)
            .map_err(|e| std::io::Error::other(format!("序列化 hooks.json 失敗: {e}")))?;
        fs::write(path, formatted)?;
    }

    Ok(removed)
}
