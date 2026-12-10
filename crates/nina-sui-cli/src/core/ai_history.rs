use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const ALLOWED_SCOPES: &[&str] = &["jira", "pikmin", "code_antigravity", "calendar_slides"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiHistoryTurn {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiHistorySession {
    pub id: String,
    pub scope: String,
    pub title: String,
    #[serde(default)]
    pub model: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub turns: Vec<AiHistoryTurn>,
    #[serde(default)]
    pub plan_json: Option<Value>,
    #[serde(default = "default_status")]
    pub status: String,
}

fn default_status() -> String {
    "draft".to_string()
}

pub fn validate_scope(scope: &str) -> Result<&'static str, String> {
    let clean = scope.trim().to_ascii_lowercase();
    ALLOWED_SCOPES
        .iter()
        .copied()
        .find(|s| *s == clean)
        .ok_or_else(|| format!("不支援的歷史紀錄領域：{scope}"))
}

fn history_file_path(repo_root: &Path, scope: &str) -> PathBuf {
    repo_root
        .join(".nina-sui")
        .join("ai_history")
        .join(format!("{scope}.json"))
}

fn unified_mirror_file_path(repo_root: &Path, scope: &str) -> PathBuf {
    crate::settings::unified_data_root(repo_root)
        .join("ai-history")
        .join(format!("{scope}.json"))
}

pub fn list_history(repo_root: &Path, scope: &str) -> Result<Vec<AiHistorySession>, String> {
    let valid = validate_scope(scope)?;
    let path = history_file_path(repo_root, valid);
    if !path.is_file() {
        // Fallback: if restored from Drive into unified_data_root/ai-history/<scope>.json
        let mirror = unified_mirror_file_path(repo_root, valid);
        if mirror.is_file() {
            if let Ok(raw) = fs::read_to_string(&mirror) {
                if let Ok(mut items) = serde_json::from_str::<Vec<AiHistorySession>>(&raw) {
                    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                    return Ok(items);
                }
            }
        }
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("讀取歷史紀錄失敗：{e}"))?;
    let mut items: Vec<AiHistorySession> = serde_json::from_str(&raw).unwrap_or_default();
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

fn persist_history(
    repo_root: &Path,
    valid_scope: &str,
    items: &[AiHistorySession],
) -> Result<(), String> {
    let path = history_file_path(repo_root, valid_scope);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立歷史紀錄目錄失敗：{e}"))?;
    }
    let formatted = serde_json::to_string_pretty(items)
        .map_err(|e| format!("序列化歷史紀錄失敗：{e}"))?;
    fs::write(&path, &formatted).map_err(|e| format!("寫入歷史紀錄失敗：{e}"))?;

    // Lazy mirror to unified_data_root/ai-history/<scope>.json (Zero Empty Folders!)
    let mirror = unified_mirror_file_path(repo_root, valid_scope);
    if items.is_empty() {
        let _ = fs::remove_file(&mirror);
    } else {
        if let Some(parent) = mirror.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&mirror, &formatted);
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertAiHistoryRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub turns: Vec<AiHistoryTurn>,
    #[serde(default)]
    pub plan_json: Option<Value>,
    #[serde(default)]
    pub status: Option<String>,
}

pub fn upsert_history_session(
    repo_root: &Path,
    scope: &str,
    req: UpsertAiHistoryRequest,
) -> Result<AiHistorySession, String> {
    let valid = validate_scope(scope)?;
    let mut items = list_history(repo_root, valid)?;
    let now = Utc::now().to_rfc3339();
    let id = req
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("{valid}-{}", Utc::now().timestamp_millis()));

    let clean_title = req.title.trim();
    let title = if clean_title.is_empty() {
        format!("對話紀錄 {}", &now[..16])
    } else {
        clean_title.chars().take(80).collect()
    };

    let created_at = items
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.created_at.clone())
        .unwrap_or_else(|| now.clone());

    let session = AiHistorySession {
        id: id.clone(),
        scope: valid.to_string(),
        title,
        model: req.model,
        created_at,
        updated_at: now,
        turns: req.turns,
        plan_json: req.plan_json,
        status: req.status.unwrap_or_else(|| "draft".to_string()),
    };

    items.retain(|s| s.id != id);
    items.insert(0, session.clone());
    // Keep up to 50 recent sessions per scope
    items.truncate(50);

    persist_history(repo_root, valid, &items)?;
    Ok(session)
}

pub fn delete_history_session(
    repo_root: &Path,
    scope: &str,
    id: &str,
) -> Result<Vec<AiHistorySession>, String> {
    let valid = validate_scope(scope)?;
    let mut items = list_history(repo_root, valid)?;
    items.retain(|s| s.id != id);
    persist_history(repo_root, valid, &items)?;
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn ai_history_is_strictly_isolated_per_scope_and_mirrors_lazily() {
        let dir = tempdir().unwrap();
        let jira_s = upsert_history_session(
            dir.path(),
            "jira",
            UpsertAiHistoryRequest {
                id: None,
                title: "規劃 IEINBUIS-2001".to_string(),
                model: Some("gemini-3.5-flash".to_string()),
                turns: vec![AiHistoryTurn {
                    role: "user".to_string(),
                    content: "建立新卡".to_string(),
                    timestamp: None,
                }],
                plan_json: None,
                status: Some("plan_ready".to_string()),
            },
        )
        .unwrap();

        let jira_list = list_history(dir.path(), "jira").unwrap();
        let pikmin_list = list_history(dir.path(), "pikmin").unwrap();
        let code_list = list_history(dir.path(), "code_antigravity").unwrap();

        assert_eq!(jira_list.len(), 1);
        assert_eq!(jira_list[0].id, jira_s.id);
        assert!(pikmin_list.is_empty());
        assert!(code_list.is_empty());

        // Mirror exists only for jira, NOT for empty pikmin
        assert!(unified_mirror_file_path(dir.path(), "jira").is_file());
        assert!(!unified_mirror_file_path(dir.path(), "pikmin").exists());

        // Deleting removes mirror cleanly
        let after = delete_history_session(dir.path(), "jira", &jira_s.id).unwrap();
        assert!(after.is_empty());
        assert!(!unified_mirror_file_path(dir.path(), "jira").exists());
    }
}
